"""Branch ownership, from creation to a verified retirement.

The registry is the only thing that makes a branch ours. A name that looks
like ours, an old date or a closed pull request does not.
"""

from __future__ import annotations

import pathlib
import shutil
import subprocess

from .core import Blocked, Denied, EngError, Invalid, Policy
from .git import Git, valid_oid
from .scheduler import check_lease, host_id
from .store import Store

NAMESPACE = "refs/heads/ai/"
# Build output a worktree may hold when it is removed. Anything else that is
# ignored is somebody's data until proven otherwise.
REPRODUCIBLE = ("backend/target/", "target/", "node_modules/", "frontend/node_modules/", ".next/", "frontend/portal/.next/", "__pycache__/", "graphify-out/")


def branch_name(unit: dict) -> str:
    stem = f"{unit['issue'] or unit['id']}-{unit['slug']}"
    return f"ai/{unit['kind']}/{stem}-{unit['run_id']}"

LEAST_FREE = 4 * 2 ** 30  # what one more build of a few crates needs


class Branches:
    def __init__(self, store: Store, policy: Policy, git: Git, remote: str, root: pathlib.Path):
        self.store, self.policy, self.git, self.remote, self.root = store, policy, git, remote, root

    # --- creation ----------------------------------------------------------
    def prepare(self, unit: dict, generation: int) -> dict:
        """The unit's canonical branch and private worktree, created once and
        resumed after that."""
        check_lease(self.store, unit["id"], generation)
        target = f"refs/heads/{self.policy.repository['default_branch']}"
        row = self.store.one("select * from registry where unit_id=? and state='active'", unit["id"])
        if row:
            return self._resume(row, generation)
        name = self.git.check_ref(branch_name(unit))
        ref = f"refs/heads/{name}"
        if self.store.one("select ref from registry where ref=?", ref):
            raise Blocked(f"{name} was retired; a branch name is never reused")
        base = self.git.fetch(self.remote, target)
        if self.git.remote_oid(self.remote, ref) or self.git.local_oid(ref):
            raise Blocked(f"{name} already exists and is not registered; it is left alone")
        path = self._private_path(unit["run_id"])
        with self.store.tx() as db:
            check_lease(self.store, unit["id"], generation)
            db.execute("insert into registry values(?,?,?,?,?,?,null,?,?,null,?,?,null,'active',?,null,null)",
                       (ref, self.policy.repository["id"], unit["id"], unit["run_id"], generation, base, target, base, host_id(), str(path), self.store.clock.now()))
            db.execute("update units set base_oid=?, branch=?, worktree=? where id=?", (base, name, str(path), unit["id"]))
        self.git.run("worktree", "add", "--no-track", "-b", name, str(path), base)
        if self.git.at(path).status():
            raise Blocked(f"{path} is not clean after creation")
        return self.store.one("select * from registry where ref=?", ref)

    def _private_path(self, name: str) -> pathlib.Path:
        self.root.mkdir(parents=True, exist_ok=True, mode=0o700)
        path = (self.root / name).resolve()
        if path.parent != self.root.resolve():
            raise Denied(f"{path} is outside the private worktree root")
        if path.exists():
            raise Blocked(f"{path} exists and is not registered")
        return path

    def _resume(self, row: dict, generation: int) -> dict:
        local = self.git.local_oid(row["ref"])
        remote = self.git.remote_oid(self.remote, row["ref"])
        if remote and remote != row["expected_oid"]:
            raise Blocked(f"{row['ref']} has commits this controller did not make; they are kept")
        if local is None:
            head = self.store.one("select head_oid from units where id=?", row["unit_id"])["head_oid"] or row["expected_oid"]
            if head == remote:
                self.git.fetch(self.remote, row["ref"])
            elif head == row["base_oid"]:
                self.git.fetch(self.remote, row["target"])
            elif self.git.remote_oid(self.remote, self.saved_ref(row)) == head:
                self.git.fetch(self.remote, self.saved_ref(row))
            else:
                raise Blocked(f"{head[:12]}, the last commit of {row['ref']}, is neither here nor saved on the remote")
            path = self._private_path(f"{row['run_id']}-g{generation}")
            self.git.run("worktree", "add", "--no-track", "-b", row["ref"].removeprefix("refs/heads/"), str(path), head)
            row["worktree"] = str(path)
        elif local not in (row["expected_oid"], self.store.one("select head_oid from units where id=?", row["unit_id"])["head_oid"]):
            raise Blocked(f"{row['ref']} moved locally to an unrecorded commit; it is kept")
        elif row["host"] != host_id() and not pathlib.Path(row["worktree"]).is_dir():
            # The branch arrived here by bundle; its worktree is on the runner
            # that made it, which is gone.
            path = self._private_path(f"{row['run_id']}-g{generation}")
            self.git.run("worktree", "add", str(path), row["ref"].removeprefix("refs/heads/"))
            row["worktree"] = str(path)
        elif not pathlib.Path(row["worktree"]).is_dir():
            raise Blocked(f"{row['worktree']} is missing; it is not recreated over an unknown state")
        with self.store.tx() as db:
            check_lease(self.store, row["unit_id"], generation)
            db.execute("update registry set generation=?, worktree=?, host=? where ref=?", (generation, row["worktree"], host_id(), row["ref"]))
            db.execute("update units set worktree=? where id=?", (row["worktree"], row["unit_id"]))
        return self.store.one("select * from registry where ref=?", row["ref"])

    @staticmethod
    def saved_ref(row: dict) -> str:
        return f"refs/algorik/wip/{row['run_id']}"

    def save(self, unit_id: str) -> str | None:
        """Keep unpublished commits where a later runner can find them. The
        ref is outside refs/heads: it is no branch, opens nothing and starts
        no workflow."""
        row = self.store.one("select r.*, u.head_oid from registry r join units u on u.id=r.unit_id where r.unit_id=? and r.state='active'", unit_id)
        if not row or row["head_oid"] in (None, row["base_oid"]) or self.git.local_oid(row["ref"]) != row["head_oid"]:
            return None
        ref, old = self.saved_ref(row), self.git.remote_oid(self.remote, self.saved_ref(row))
        if old is None:
            self.git.publish_new(self.remote, ref, row["head_oid"])
        elif old != row["head_oid"]:
            if self.git.local_oid(old) is None or self.git.run("cat-file", "-e", old, check=False).returncode:
                self.git.fetch(self.remote, ref)
            self.git.publish_update(self.remote, ref, old, row["head_oid"])
        return ref

    def child(self, unit: dict, part_id: str, generation: int, base: str) -> pathlib.Path:
        """A detached worktree for one part. It never gets a branch, so there
        is nothing to push and nothing to clean up on the remote."""
        path = self._private_path(f"{unit['run_id']}-{part_id}-g{generation}")
        self.git.run("worktree", "add", "--detach", str(path), valid_oid(base))
        return path

    # --- publication ----------------------------------------------------------
    def publish(self, unit_id: str, generation: int, oid: str) -> str:
        row = self.store.one("select * from registry where unit_id=? and state='active'", unit_id)
        if not row:
            raise Denied(f"{unit_id} has no registered branch")
        check_lease(self.store, unit_id, generation)
        if row["generation"] != generation:
            raise Denied(f"{row['ref']} belongs to generation {row['generation']}")
        idem = f"{row['repository_id']}:{unit_id}:push:{oid}"
        intent = self.store.intend(idem, "push", row["ref"], {"oid": oid})
        remote = self.git.remote_oid(self.remote, row["ref"])
        if remote == oid:
            # The last attempt landed and only its answer was lost. The
            # journal says so, or, where the machine that kept the journal is
            # gone, the reviewed commit itself: nobody else has that commit.
            if not intent["replay"] and row["reviewed_oid"] != oid:
                raise Blocked(f"{row['ref']} already holds {oid} and no journal entry explains it")
        elif remote is None:
            if row["pr"]:
                raise Blocked(f"{row['ref']} was published before and is gone; it is not recreated")
            self.git.publish_new(self.remote, row["ref"], oid)
        elif remote != row["expected_oid"]:
            raise Blocked(f"{row['ref']} has commits this controller did not make; they are kept")
        else:
            self.git.publish_update(self.remote, row["ref"], remote, oid)
        self.store.settle_intent(idem, "done", {"oid": oid})
        with self.store.tx() as db:
            db.execute("update registry set expected_oid=? where ref=?", (oid, row["ref"]))
        return row["ref"]

    # --- retirement --------------------------------------------------------------
    def eligibility(self, row: dict, github) -> dict:
        """Every reason this branch must stay. An empty list means it may go.
        Reads GitHub and the remote afresh; events and cached rows are hints."""
        why: list[str] = []
        ref, branch = row["ref"], row["ref"].removeprefix("refs/heads/")
        if row["state"] != "active":
            return {"ref": ref, "eligible": False, "reasons": [f"registry state is {row['state']}"]}
        if not ref.startswith(NAMESPACE):
            why.append("outside the automation namespace")
        if row["repository_id"] != self.policy.repository["id"]:
            why.append("belongs to another repository")
        if row["hold"]:
            why.append(f"held: {row['hold']}")
        lease = self.store.one("select * from leases where unit_id=? and active=1", row["unit_id"])
        if lease:
            why.append("a worker still holds the unit")
        unit = self.store.one("select * from units where id=?", row["unit_id"])
        if unit and unit["state"] in ("Blocked", "In Progress", "Review", "Ready"):
            why.append(f"the unit is {unit['state']}")
        if not row["pr"]:
            why.append("no pull request was recorded")
            return {"ref": ref, "eligible": False, "reasons": why}
        pr = github.pull(row["pr"])
        if pr is None:
            why.append(f"pull request #{row['pr']} could not be read")
            return {"ref": ref, "eligible": False, "reasons": why}
        if not pr["merged"]:
            why.append(f"pull request #{pr['number']} is {pr['state']}, not merged")
        if pr["head_repo_id"] != row["repository_id"] or pr["base_repo_id"] != row["repository_id"]:
            why.append("the pull request crosses repositories")
        if pr["head_ref"] != branch:
            why.append("the pull request's head is another branch")
        if f"refs/heads/{pr['base_ref']}" != row["target"]:
            why.append(f"merged into {pr['base_ref']}, not {row['target']}")
        reviewed = row["reviewed_oid"]
        if not reviewed or pr["head_oid"] != reviewed or row["expected_oid"] != reviewed:
            why.append("the merged head is not the reviewed commit")
        if pr["merged"] and not self._integrated(pr, row):
            why.append("the integrated result could not be confirmed on the target")
        if github.is_protected(branch):
            why.append("the branch is protected")
        dependents = github.open_pulls_on(branch)
        if dependents is None:
            why.append("open pull requests could not be listed")
        elif dependents:
            why.append("base of open pull request " + ", ".join(f"#{n}" for n in dependents))
        if not row["recovery"]:
            why.append("no recovery record")
        remote = self.git.remote_oid(self.remote, ref)
        if remote is not None and remote != row["expected_oid"]:
            why.append("RETAINED_NEW_HEAD: the remote moved after review")
        return {"ref": ref, "eligible": not why, "reasons": why, "remote": remote, "pr": pr}

    def _integrated(self, pr: dict, row: dict) -> bool:
        """GitHub's merge commit is on the target now. After a squash or rebase
        the branch's own commits are not ancestors, so ancestry of the head is
        only extra evidence, never the test."""
        commit = pr.get("merge_commit")
        if not commit:
            return False
        try:
            tip = self.git.fetch(self.remote, row["target"])
            return self.git.is_ancestor(commit, tip)
        except (Blocked, Invalid, OSError):
            return False
        except Exception:  # an unreadable commit is ambiguity, and ambiguity keeps the branch
            return False

    def record_merge_evidence(self, ref: str, pr: dict) -> None:
        with self.store.tx() as db:
            db.execute("update registry set recovery=? where ref=? and expected_oid=?", (f"refs/pull/{pr['number']}/head@{pr['head_oid']}", ref, pr["head_oid"]))

    def cleanup(self, github, apply: bool) -> dict:
        """Preview, or retire what is eligible. Every refusal is logged."""
        live = apply and self.store.control("cleanup") == "owned-merged-only" and self.store.control("automation") != "stopped"
        counts = {"eligible": 0, "removed": 0, "already_absent": 0, "retained": 0, "retryable": 0}
        items = []
        for row in self.store.all("select * from registry where state='active' order by ref"):
            try:
                verdict = self.eligibility(row, github)
            except Exception as error:
                verdict = {"ref": row["ref"], "eligible": False, "reasons": [f"retryable: {error}"]}
                counts["retryable"] += 1
            item = {"ref": row["ref"], "owner": row["unit_id"], "reasons": verdict["reasons"], "outcome": "retained"}
            if verdict["eligible"]:
                counts["eligible"] += 1
                item["outcome"] = "would remove"
                if live:
                    item["outcome"] = self._retire(row, github)
            key = {"REMOVED": "removed", "ALREADY_ABSENT": "already_absent"}.get(item["outcome"])
            if key:
                counts[key] += 1
            elif not verdict["eligible"] or item["outcome"].startswith("RETAINED"):
                counts["retained"] += 1
                if apply:
                    self._log(row["ref"], "eligibility", "retained", "; ".join(verdict["reasons"]) or item["outcome"])
            items.append(item)
        return {"mode": "live" if live else "preview", "counts": counts, "items": items}

    # --- branches a person names ------------------------------------------------
    def named(self, github, names: list[str], apply: bool) -> dict:
        """Say whether the work on each branch is already on the default
        branch, and with `apply` remove the ones where it is.

        The registry knows only the engine's own branches, so a person's
        merged ones would stay for ever. Nothing but the exact name makes one
        of them a candidate: a branch somebody started a minute ago also has
        all its commits on the default branch. Without names this lists every
        branch and removes nothing."""
        if apply and not names:
            raise Invalid("name each branch to remove; nothing is removed by pattern")
        if apply and self.store.control("automation") == "stopped":
            raise Blocked("the engine is stopped; resume it before removing a branch")
        keep = f"refs/heads/{self.policy.repository['default_branch']}"
        tip = self.git.fetch(self.remote, keep)
        found = [line.split("\t")[1].removeprefix("refs/heads/") for line in self.git.out("ls-remote", "--heads", self.remote).splitlines()]
        items = []
        for name in dict.fromkeys(names or sorted(found)):
            ref = f"refs/heads/{self.git.check_ref(name)}"
            item = {"branch": name, "tip": None, "merged": None, "reasons": [], "outcome": "retained"}
            try:
                item |= self._named_verdict(github, name, ref, keep, tip)
                if not item["reasons"]:
                    item["outcome"] = self.git.delete_named(self.remote, ref, item["tip"], keep) if apply else "would remove"
            except (EngError, OSError) as error:
                item["reasons"] = [f"could not be checked: {error}"]
            if apply:
                self._log(ref, "named", item["outcome"], f"tip {item['tip']}; {item['merged'] or '; '.join(item['reasons'])}")
            items.append(item)
        return {"mode": "live" if apply else "preview", "items": items}

    def _named_verdict(self, github, name: str, ref: str, keep: str, default_tip: str) -> dict:
        oid = self.git.remote_oid(self.remote, ref)
        if oid is None:
            return {"reasons": ["not on the remote"]}
        why = []
        if ref == keep:
            why.append("the default branch")
        if self.store.one("select ref from registry where ref=? and state='active'", ref):
            why.append("the engine tracks it; `cleanup` retires it")
        if github.is_protected(name):
            why.append("protected")
        pulls = github.pulls_for(name)
        if any(p["state"] == "open" for p in pulls):
            why.append("its pull request is open")
        dependents = github.open_pulls_on(name)
        if dependents is None or dependents:
            why.append("an open pull request may still merge into it")
        if why:
            return {"tip": oid, "reasons": why}
        self.git.fetch(self.remote, ref)
        merged = self._merged_by(pulls, name, keep, oid, default_tip)
        return {"tip": oid, "merged": merged, "reasons": [] if merged else ["it holds work that is not on the default branch"]}

    def _merged_by(self, pulls: list[dict], name: str, keep: str, oid: str, default_tip: str) -> str | None:
        """Why this exact commit has nothing the default branch lacks."""
        if self.git.is_ancestor(oid, default_tip):
            return "every commit is on the default branch"
        for p in pulls:
            # A squash leaves the commits off the default branch, so the
            # proof is GitHub's merge of this very commit. A branch that got
            # one more commit afterwards has another tip and stays.
            if (p["merged"] and p["head_oid"] == oid and p["head_ref"] == name and f"refs/heads/{p['base_ref']}" == keep
                    and p["head_repo_id"] == p["base_repo_id"] == self.policy.repository["id"]
                    and p["merge_commit"] and self.git.is_ancestor(p["merge_commit"], default_tip)):
                return f"merged by pull request #{p['number']}"
        base = self.git.run("merge-base", oid, default_tip, check=False).stdout.strip()
        if base and all(self._entry(oid, path) == self._entry(default_tip, path) for path in self.git.changed_paths(base, oid)):
            return "the default branch already has every file as this branch leaves it"
        return None

    def _entry(self, commit: str, path: str) -> str:
        return self.git.run("ls-tree", "-z", valid_oid(commit), "--", f":(top,literal){path}").stdout

    def _log(self, ref: str, step: str, outcome: str, detail: str) -> None:
        with self.store.tx() as db:
            db.execute("insert into cleanup_log(ref,step,outcome,detail,at) values(?,?,?,?,?)", (ref, step, outcome, detail, self.store.clock.now()))

    def _retire(self, row: dict, github) -> str:
        # Read once more, right before the only irreversible step.
        again = self.eligibility(self.store.one("select * from registry where ref=?", row["ref"]), github)
        if not again["eligible"] or self.store.control("automation") == "stopped":
            return "RETAINED: " + ("; ".join(again["reasons"]) or "stopped")
        outcome = self.git.delete_remote(self.remote, row["ref"], row["expected_oid"])
        self._log(row["ref"], "remote", outcome, f"expected {row['expected_oid']}")
        if outcome not in ("REMOVED", "ALREADY_ABSENT"):
            return outcome
        local = self.remove_local(row)
        self._log(row["ref"], "local", local, row["worktree"] or "")
        # A tombstone, not a delete: the name is never reused, and a replayed
        # event finds the branch already retired.
        with self.store.tx() as db:
            db.execute("update registry set state='retired', retired_at=? where ref=?", (self.store.clock.now(), row["ref"]))
        return outcome

    def drop_builds(self, path: pathlib.Path) -> None:
        """Free what a finished session built. Rejected work stays for a
        person, and with its build it once filled the machine: an hour of
        commits was lost because the last files could not be written."""
        if path.is_symlink() or path.resolve().parent != self.root.resolve():
            return
        for name in ("backend/target", "frontend/node_modules", "frontend/landing/node_modules", "frontend/portal/.next", "frontend/landing/.next"):
            folder = path / name
            if folder.is_dir() and folder.resolve() == path.resolve() / name:
                shutil.rmtree(folder, ignore_errors=True)

    def room(self, busy: set[pathlib.Path]) -> bool:
        """Whether this machine can go on building. Builds nobody uses now go
        first. Two machines were lost with an hour of work on each because
        nothing looked before the disk was full."""
        def free() -> int:
            return shutil.disk_usage(self.root if self.root.is_dir() else pathlib.Path.home()).free
        if free() < LEAST_FREE and self.root.is_dir():
            for path in set(self.root.iterdir()) - busy:
                self.drop_builds(path)
        return free() >= LEAST_FREE

    def remove_worktree(self, path_text: str, host: str) -> str:
        """Remove a registered, clean worktree, or say why it stays."""
        if host != host_id():
            return "retained: on another host"
        path = pathlib.Path(path_text)
        root = self.root.resolve()
        if path.is_symlink() or path.resolve().parent != root:
            return "retained: not a direct child of the private root"
        listed = next((w for w in self.git.worktrees() if w["worktree"] == str(path.resolve())), None)
        if listed is None:
            return "retained: git does not list it" if path.exists() else "absent"
        if not path.is_dir():
            return "retained: the directory is missing"
        if "locked" in listed:
            return "retained: locked"
        for entry in self.git.at(path).status(ignored=True):
            code, name = entry[:2], entry[3:]
            if code != "!!":
                return f"retained: uncommitted {name}"
            if not any(name == r or name.startswith(r) or f"/{r}" in f"/{name}" for r in REPRODUCIBLE):
                return f"retained: ignored data {name}"
        if _in_use(path):
            return "retained: a process is using it"
        done = self.git.run("worktree", "remove", str(path), check=False)
        return "removed" if done.returncode == 0 and not path.exists() else f"retained: {done.stderr.strip()[:160]}"

    def remove_local(self, row: dict) -> str:
        if row["worktree"]:
            result = self.remove_worktree(row["worktree"], row["host"])
            if not result.startswith(("removed", "absent")):
                return result
        if self.git.local_oid(row["ref"]) is None:
            return "absent"
        if any(w.get("branch") == row["ref"] for w in self.git.worktrees()):
            return "retained: checked out in another worktree"
        done = self.git.run("update-ref", "--no-deref", "-d", row["ref"], valid_oid(row["expected_oid"]), check=False)
        return "removed" if done.returncode == 0 and self.git.local_oid(row["ref"]) is None else "retained: the local tip moved"

    def recover(self, oid: str, name: str) -> str:
        """Put a trusted commit back on a new recovery branch, locally."""
        branch = self.git.check_ref(f"recovery/{name}")
        ref = f"refs/heads/{branch}"
        if self.git.local_oid(ref):
            raise Blocked(f"{branch} exists; choose another name")
        self.git.run("cat-file", "-e", f"{valid_oid(oid)}^{{commit}}")
        self.git.run("update-ref", "--no-deref", ref, oid, "0" * len(oid))
        if self.git.out("rev-parse", f"{ref}^{{tree}}") != self.git.out("rev-parse", f"{oid}^{{tree}}"):
            raise Denied("the recovered tree differs from the recorded commit")
        return branch

    def audit(self, github=None) -> dict:
        """Read-only: what is on the remote, and which of it is ours."""
        remote = {}
        for line in self.git.out("ls-remote", "--heads", self.remote).splitlines():
            oid, ref = line.split("\t")
            remote[ref] = oid
        owned = {r["ref"]: r for r in self.store.all("select * from registry")}
        now, stale = self.store.clock.now(), self.policy.data["cleanup"]["stale_days"] * 86_400
        return {
            "owned": [{"ref": r, "on_remote": r in remote, "state": o["state"], "matches": remote.get(r) in (None, o["expected_oid"]),
                       "stale": o["state"] == "active" and now - o["created_at"] > stale} for r, o in sorted(owned.items())],
            "unowned_in_namespace": sorted(r for r in remote if r.startswith(NAMESPACE) and r not in owned),
            "other": sorted(r for r in remote if not r.startswith(NAMESPACE)),
        }


def _in_use(path: pathlib.Path) -> bool:
    """Whether a live process has its working directory or a file open there."""
    root = str(path.resolve())
    proc = pathlib.Path("/proc")
    if not proc.is_dir():
        return subprocess.run(["lsof", "+D", root], capture_output=True).returncode == 0
    for pid in proc.iterdir():
        if not pid.name.isdigit():
            continue
        links = [pid / "cwd"]
        try:
            links += list((pid / "fd").iterdir())
        except OSError:
            pass
        for link in links:
            try:
                target = str(link.readlink())
            except OSError:
                continue
            if target == root or target.startswith(root + "/"):
                return True
    return False

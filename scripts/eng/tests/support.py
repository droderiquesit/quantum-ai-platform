"""Disposable remotes, clones and stand-ins for GitHub and the model.

No fixture can reach a real service: the remote is a bare repository in a
temporary folder, and `gh` and `claude` on PATH are replaced by programs that
fail the test.
"""

from __future__ import annotations

import copy
import json
import os
import pathlib
import shutil
import stat
import subprocess
import tempfile
import threading
import unittest
import uuid

from engctl.core import ROOT, FakeClock, Policy, load_json
from engctl.cycle import Engine
from engctl.git import Git
from engctl.registry import Registry
from engctl.store import Store
from engctl import intake

A, B, SHARED = "backend/crates/libs/toy-a", "backend/crates/libs/toy-b", "backend/crates/libs/qip-events"
OWNER = "droderiquesit"


# Small enough that a test reaches a limit with toy sessions. The committed
# numbers have tests of their own, in test_handsoff.py.
TOY_LIMITS = {"issues_in_progress": 2, "cycle_minutes": 20, "worker_turns": 12, "worker_minutes": 15, "cycle_tokens": 100_000, "daily_tokens": 300_000, "objective_tokens": 300_000,
              "part_tokens": 40_000, "review_tokens": 15_000, "capacity_fresh_seconds": 300}


def make_policy(**limits) -> Policy:
    data = copy.deepcopy(load_json(ROOT / "scripts/eng/policy.json"))
    data["limits"].update({**TOY_LIMITS, **limits})
    data["allowance_thresholds"] = {"reduce_fanout_below": 20, "protect_review_below": 10}
    # A person merges, unless a test turns it on.
    data["publish"]["auto_merge"] = False
    return Policy(data, load_json(ROOT / "scripts/agent-policy.json"))


class Clock(FakeClock):
    """Moves by hand, and a hair per read so timestamps stay ordered."""


class FakeGitHub:
    def __init__(self, git: Git, remote: str, repo_id: int):
        self.git, self.remote, self.repo_id = git, remote, repo_id
        self.pulls: dict[int, dict] = {}
        self.check_results: dict[str, dict] = {}
        self.protected: set[str] = set()
        self.dispatched: list[tuple] = []
        self.merges: list[int] = []
        self.closed: dict[int, str] = {}
        self.trunk_is: dict = {}
        self.unlabelled: list[int] = []
        self.opened = 0
        self.down = False
        self.lose_open_answer = False

    def _refresh(self, p: dict) -> dict:
        if p["state"] == "open":
            p["head_oid"] = self.git.remote_oid(self.remote, f"refs/heads/{p['head_ref']}") or p["head_oid"]
        return dict(p)

    def pull(self, number):
        if self.down:
            raise OSError("HTTP 502")
        return self._refresh(self.pulls[number]) if number in self.pulls else None

    def open_pull(self, branch, base, title, body):
        for p in self.pulls.values():
            if p["head_ref"] == branch and p["state"] == "open":
                return self._refresh(p)
        n = 100 + len(self.pulls)
        self.opened += 1
        self.pulls[n] = {"number": n, "state": "open", "merged": False, "merge_commit": None, "head_oid": self.git.remote_oid(self.remote, f"refs/heads/{branch}"),
                         "head_ref": branch, "head_repo_id": self.repo_id, "base_ref": base, "base_repo_id": self.repo_id, "url": "", "title": title, "body": body}
        if self.lose_open_answer:
            self.lose_open_answer = False
            from engctl.core import EngError
            raise EngError("the answer was lost")
        return dict(self.pulls[n])

    def pulls_for(self, branch):
        return [self._refresh(p) for p in self.pulls.values() if p["head_ref"] == branch]

    def open_pulls_on(self, branch):
        return [n for n, p in self.pulls.items() if p["state"] == "open" and p["base_ref"] == branch]

    def is_protected(self, branch):
        return branch in self.protected

    def checks(self, oid):
        return self.check_results.get(oid, {})

    def reviews(self, number):
        return []

    def dispatch(self, workflow, ref, inputs=None):
        self.dispatched.append((workflow, ref))

    def merge(self, number, oid, method):
        if self._refresh(self.pulls[number])["head_oid"] != oid:
            from engctl.core import EngError
            raise EngError("HTTP 409")
        self.merges.append(number)
        return {"merged": True, "sha": self.squash(number)}

    def trunk(self, workflow, branch):
        return {"busy": False, "oid": self.git.remote_oid(self.remote, f"refs/heads/{branch}"), "result": "success", "tries": 1, "run": 7, **self.trunk_is}

    def open_pulls(self):
        if self.down:
            from engctl.core import EngError
            raise EngError("HTTP 502")
        return {n: self._refresh(p) for n, p in self.pulls.items() if p["state"] == "open"}

    def failed_jobs(self, run):
        return ["algorik-verify"]

    def unlabel(self, number, label):
        self.unlabelled.append(number)

    def close_issue(self, number, comment):
        self.closed[number] = comment

    def squash(self, number: int) -> str:
        """What GitHub does when the owner presses squash."""
        p = self._refresh(self.pulls[number])
        base = self.git.fetch(self.remote, f"refs/heads/{p['base_ref']}")
        self.git.run("fetch", "--no-tags", "--no-write-fetch-head", self.remote, f"refs/heads/{p['head_ref']}")
        tree = self.git.out("merge-tree", "--write-tree", base, p["head_oid"]).splitlines()[0]
        commit = self.git.out("commit-tree", tree, "-p", base, "-m", p["title"])
        self.git.run("push", self.remote, f"{commit}:refs/heads/{p['base_ref']}")
        self.pulls[number].update(state="closed", merged=True, merge_commit=commit, head_oid=p["head_oid"])
        return commit


class FakeWorker:
    """Plays scripted parts. The default writes one line in the part's scope;
    a review approves everything it was given."""

    def __init__(self):
        self.scripts: dict[str, list] = {}
        self.calls: list[dict] = []
        self.lock = threading.Lock()
        self.missing: str | None = None
        self.model: str | None = None

    def available(self, route=None):
        return self.missing

    def on(self, part: str, *steps) -> None:
        self.scripts[part] = list(steps)

    def run(self, packet, schema, cancelled=lambda: False):
        from engctl.worker import validate_packet
        validate_packet(packet)
        with self.lock:
            self.calls.append(packet)
            queue = self.scripts.get(packet["part_id"], [])
            step = queue.pop(0) if len(queue) > 1 else (queue[0] if queue else None)
        session = f"s-{uuid.uuid4().hex[:8]}"
        root = pathlib.Path(packet["worker_root"])
        review = "candidate" in schema["properties"]
        out = {"candidate": packet["base_oid"], "verdict": "approve", "acceptance": packet["acceptance_ids"], "findings": []} if review else None
        if step:
            made = step(packet, root, cancelled)
            if isinstance(made, dict):
                if made.get("raw"):
                    return made["raw"]
                out = {**(out or {}), **made} if review else out
                session = made.get("session", session)
                out and out.pop("session", None)
        elif not review:
            write(root, f"{packet['write_scope'][0].rstrip('*').rstrip('/')}/{packet['part_id']}.txt", f"{packet['part_id']}\n")
        if not review:
            git = Git(root)
            paths = sorted({x[3:] for x in git.status()})
            base = {"unit_id": packet["unit_id"], "part_id": packet["part_id"], "lease_generation": packet["lease_generation"], "base_oid": packet["base_oid"],
                    "status": "complete", "summary": f"did {packet['part_id']}", "changed_paths": paths, "acceptance": packet["acceptance_ids"], "tests": [], "risks": [], "blockers": [], "next": ""}
            out = {**base, **(made if step and isinstance(made, dict) else {})}
            out.pop("session", None)
        model = self.model or load_json(ROOT / "scripts/eng/models.json")["routes"][packet["model_route"]]["model"]
        return answer(out, model, session)


def answer(output, model: str, session: str, tokens: tuple = (3000, 1000, 0, 1000), ended: str = "exit") -> dict:
    result = {"type": "result", "session_id": session, "uuid": uuid.uuid4().hex, "is_error": False, "structured_output": output,
              "modelUsage": {model: {"inputTokens": tokens[0], "cacheReadInputTokens": tokens[1], "cacheCreationInputTokens": tokens[2], "outputTokens": tokens[3], "costUSD": 0}}}
    return {"result": result, "model": model, "limits": [], "denials": 0, "output": output, "is_error": False, "ended": ended, "code": 0, "seconds": 1.0, "observed_tokens": sum(tokens)}


def write(root, name: str, text: str) -> None:
    path = pathlib.Path(root) / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def passing(worktree, changed, head):
    return {"ok": True, "failures": [], "evidence": "toy checks passed", "skipped": []}


class Lab(unittest.TestCase):
    """One bare remote, one controller clone, one store."""

    limits: dict = {}

    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp(prefix="eng-test-"))
        self.addCleanup(shutil.rmtree, self.dir, ignore_errors=True)
        trap = self.dir / "bin"
        trap.mkdir()
        self.trap_log = self.dir / "trap.log"
        for name in ("gh", "claude", "gcloud", "kubectl"):
            f = trap / name
            f.write_text(f"#!/bin/sh\necho \"{name} $*\" >> {self.trap_log}\nexit 97\n")
            f.chmod(f.stat().st_mode | stat.S_IXUSR)
        old = os.environ["PATH"]
        os.environ["PATH"] = f"{trap}:{old}"
        self.addCleanup(os.environ.__setitem__, "PATH", old)
        self.addCleanup(self._no_real_service)
        self.bare = self.dir / "remote.git"
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", str(self.bare)], check=True)
        seed = self.dir / "seed"
        subprocess.run(["git", "init", "-q", "-b", "main", str(seed)], check=True)
        for name in (f"{A}/base.txt", f"{B}/base.txt", f"{SHARED}/base.txt", "README.md", "scripts/eng/policy.json"):
            write(seed, name, "base\n")
        g = Git(seed, isolated=True)
        g.run("add", "-A")
        g.run("commit", "-qm", "base")
        g.run("push", "-q", str(self.bare), "main")
        self.git = self.clone("controller")
        self.clock = Clock()
        self.policy = make_policy(**self.limits)
        self.store = Store(self.dir / "state/state.db", self.clock)
        self.addCleanup(self.store.close)
        self.registry = Registry(ROOT)
        self.github = FakeGitHub(self.git, "origin", self.policy.repository["id"])
        self.worker = FakeWorker()
        self.owner = intake.Actor(OWNER, "gh")
        self.root = self.dir / "worktrees"

    def _no_real_service(self):
        if self.trap_log.exists():
            raise AssertionError(f"a test reached for a real service: {self.trap_log.read_text()}")

    def clone(self, name: str) -> Git:
        subprocess.run(["git", "clone", "-q", str(self.bare), str(self.dir / name)], check=True)
        return Git(self.dir / name, isolated=True)

    def engine(self, verify=passing, store=None, git=None, root=None, **kw) -> Engine:
        kw.setdefault("require_qualified", False)
        kw.setdefault("poll", 0.02)
        kw.setdefault("machine", 4)
        return Engine(store or self.store, self.policy, self.registry, git or self.git, "origin", self.github, self.worker, verify, root or self.root, **kw)

    def objective(self, *units, scope: str = "delivery", store=None, **more) -> str:
        data = {"title": "toy objective", "units": list(units), "digest": uuid.uuid4().hex, "source": "test", **more}
        return intake.submit(store or self.store, self.policy, self.owner, scope, data)["id"]

    def start(self, objective: str, **kw):
        return intake.start(self.store, self.policy, self.owner, objective, "until-complete", **kw)

    def account(self, percent: float = 90.0):
        from engctl import capacity
        capacity.record(self.store, "account:five_hour", percent, "test", "account")

    def unit(self, uid: str) -> dict:
        return self.store.one("select * from units where id=?", uid)

    def remote_refs(self) -> dict:
        return dict(reversed(line.split("\t")) for line in self.git.out("ls-remote", str(self.bare)).splitlines())


def toy(uid: str = "u1", parts: list | None = None, **more) -> dict:
    return {"id": uid, "title": f"toy {uid}", "kind": "feat", "acceptance": ["A1"], "parts": parts or [part("one", [f"{A}/**"])], **more}


def part(pid: str, paths: list, **more) -> dict:
    return {"id": pid, "function": "implementer-backend", "objective": f"write {pid}", "paths": paths, "minutes": 20, **more}


def dumps(x) -> str:
    return json.dumps(x)

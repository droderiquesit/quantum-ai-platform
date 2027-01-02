"""Git, driven by argument arrays and exact object ids.

Nothing here builds a shell string, follows a branch name where an id is
known, or forces an update. The two leases used are the empty expectation on a
first publication and the exact old id on a deletion; neither can rewrite
history.
"""

from __future__ import annotations

import os
import pathlib
import re
import subprocess

from .core import Blocked, Denied, EngError, Invalid

OID = re.compile(r"^[0-9a-f]{40}$|^[0-9a-f]{64}$")


class GitError(EngError):
    pass


def valid_oid(value: str | None) -> str:
    if not value or not OID.match(value) or set(value) == {"0"}:
        raise Invalid(f"{value!r} is not a full object id")
    return value


# A worker shares this repository's configuration, which can name programs for
# git to start, so git gets none of the keys.
MODEL_KEYS = ("CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY", "OPENROUTER_API_KEY", "HF_TOKEN")


class Git:
    def __init__(self, path: pathlib.Path | str, isolated: bool = False):
        self.path, self.isolated = pathlib.Path(path), isolated

    def at(self, path: pathlib.Path | str) -> "Git":
        return Git(path, self.isolated)

    def run(self, *args: str, check: bool = True, stdin: str | None = None, timeout: int = 180) -> subprocess.CompletedProcess:
        env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_") and k not in MODEL_KEYS}
        env.update(GIT_TERMINAL_PROMPT="0", LC_ALL="C.UTF-8")
        # The identity agent-policy.json recognises as an agent's, so the
        # pull-request guard judges these commits as agent-authored.
        for who in ("AUTHOR", "COMMITTER"):
            env.update({f"GIT_{who}_NAME": "Claude", f"GIT_{who}_EMAIL": "noreply@anthropic.com"})
        if self.isolated:
            env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
        # Hooks off: a worktree shares the repository's hooks, and a hook a
        # worker wrote would otherwise run with the integrator's authority.
        command = ["git", "-c", f"core.hooksPath={os.devnull}", "-c", "core.fsmonitor=false", "-C", str(self.path), *args]
        try:
            done = subprocess.run(command, env=env, input=stdin, capture_output=True, text=True, timeout=timeout)
        except subprocess.TimeoutExpired as error:
            raise GitError(f"git {args[0]} did not finish in {timeout}s; inspect the remote before retrying") from error
        if check and done.returncode:
            raise GitError(f"git {args[0]} failed ({done.returncode}): {done.stderr.strip()[:400]}")
        return done

    def out(self, *args: str) -> str:
        return self.run(*args).stdout.strip()

    # --- refs ------------------------------------------------------------
    def check_ref(self, branch: str) -> str:
        if branch.startswith("-") or self.run("check-ref-format", "--branch", branch, check=False).returncode:
            raise Invalid(f"{branch!r} is not a valid branch name")
        return branch

    def remote_oid(self, remote: str, ref: str) -> str | None:
        """The remote's id for one full ref; None only when the remote answered
        and does not have it. An unreachable remote raises."""
        done = self.run("ls-remote", "--exit-code", remote, ref, check=False)
        if done.returncode == 2:
            return None
        if done.returncode:
            raise GitError(f"the remote did not answer for {ref}: {done.stderr.strip()[:300]}")
        rows = [line.split("\t") for line in done.stdout.splitlines()]
        exact = [oid for oid, name in rows if name == ref]
        return valid_oid(exact[0]) if exact else None

    def local_oid(self, ref: str) -> str | None:
        done = self.run("rev-parse", "--verify", "--quiet", ref, check=False)
        return done.stdout.strip() or None

    def fetch(self, remote: str, ref: str) -> str:
        """Fetch one ref and prove its tip did not move while it was read."""
        before = self.remote_oid(remote, ref)
        if before is None:
            raise Blocked(f"{ref} is not on the remote")
        self.run("fetch", "--no-tags", "--no-write-fetch-head", remote, ref)
        self.run("cat-file", "-e", f"{before}^{{commit}}")
        if self.remote_oid(remote, ref) != before:
            raise Blocked(f"{ref} moved during preparation; start again from the new tip")
        return before

    def verify_remote(self, remote: str, expected: str, hosts: list[str]) -> None:
        """Both URLs of the remote name the expected repository."""
        for kind in ("--push", None):
            url = self.out("remote", "get-url", *([kind] if kind else []), remote)
            if self.isolated:
                same = url == expected
            else:
                clean = re.sub(r"^(https?://)[^@/]*@", r"\1", url).removesuffix(".git").rstrip("/")
                m = re.match(r"^(?:https?://|ssh://git@|git@)([^/:]+)(?::\d+)?[:/](.+)$", clean)
                same = bool(m) and m.group(1) in hosts and m.group(2).lower() == expected.lower()
            if not same:
                raise Denied(f"remote {remote} does not point at the policy's repository for {'push' if kind else 'fetch'}")

    def is_ancestor(self, old: str, new: str) -> bool:
        return self.run("merge-base", "--is-ancestor", valid_oid(old), valid_oid(new), check=False).returncode == 0

    def changed_paths(self, base: str, head: str) -> list[str]:
        """Every path a range touches; a rename counts as both its names."""
        raw = self.run("diff", "--name-only", "--no-renames", "-z", valid_oid(base), valid_oid(head)).stdout
        return sorted(p for p in raw.split("\0") if p)

    # --- publication -------------------------------------------------------
    def publish_new(self, remote: str, ref: str, oid: str) -> None:
        """Create a remote branch only if nothing is there."""
        self.run("push", "--porcelain", f"--force-with-lease={ref}:", remote, f"{valid_oid(oid)}:{ref}")
        if self.remote_oid(remote, ref) != oid:
            raise GitError(f"{ref} does not hold the published commit; reconcile before retrying")

    def publish_update(self, remote: str, ref: str, old: str, new: str) -> None:
        """Advance a branch this controller owns, fast-forward only."""
        if self.remote_oid(remote, ref) != valid_oid(old):
            raise Denied(f"{ref} moved on the remote; its new commits are kept and this update is refused")
        if not self.is_ancestor(old, new):
            raise Denied(f"{ref}: the update is not a fast-forward")
        self.run("push", "--porcelain", remote, f"{valid_oid(new)}:{ref}")
        if self.remote_oid(remote, ref) != new:
            raise GitError(f"{ref} does not hold the update; reconcile before retrying")

    def delete_remote(self, remote: str, ref: str, old: str) -> str:
        """Compare-and-delete in one server transaction."""
        if not ref.startswith("refs/heads/ai/") or "*" in ref:
            raise Denied(f"{ref} is outside the automation namespace")
        return self._delete(remote, ref, old)

    def delete_named(self, remote: str, ref: str, old: str, keep: str) -> str:
        """The same, for a branch a person named. The caller has shown that
        its work is on `keep`, and `keep` itself never goes."""
        if not ref.startswith("refs/heads/") or "*" in ref or ref == keep:
            raise Denied(f"{ref} is not a branch that may be removed")
        return self._delete(remote, ref, old)

    def _delete(self, remote: str, ref: str, old: str) -> str:
        valid_oid(old)
        current = self.remote_oid(remote, ref)
        if current is None:
            return "ALREADY_ABSENT"
        if current != old:
            return "RETAINED_NEW_HEAD"
        done = self.run("push", "--porcelain", f"--force-with-lease={ref}:{old}", remote, f":{ref}", check=False)
        after = self.remote_oid(remote, ref)
        if after is None:
            return "REMOVED"
        if after != old:
            return "RETAINED_NEW_HEAD"
        return "RETAINED_REFUSED: " + (done.stderr.strip() or done.stdout.strip())[:200]

    # --- worktrees -----------------------------------------------------------
    def worktrees(self) -> list[dict]:
        out, current = [], {}
        for field in self.run("worktree", "list", "--porcelain", "-z").stdout.split("\0"):
            if not field:
                if current:
                    out.append(current)
                current = {}
                continue
            key, _, value = field.partition(" ")
            current[key] = value or True
        if current:
            out.append(current)
        return out

    def status(self, ignored: bool = False) -> list[str]:
        args = ["status", "--porcelain=v1", "-z", "--untracked-files=all"] + (["--ignored"] if ignored else [])
        return [x for x in self.run(*args).stdout.split("\0") if x]

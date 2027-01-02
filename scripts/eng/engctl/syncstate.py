"""Run state for runners whose disk does not survive.

A snapshot travels as a commit on `refs/algorik/state`, outside refs/heads so
it starts no workflow and appears in no branch list. The push is an ordinary
fast-forward from the commit that was read: if anybody wrote in between, git
refuses it, which is the compare-and-swap a shared claim needs. A Project
field, a cache or an artifact cannot give that.

The repository is public and so is this ref: the store holds ids, digests,
states and counts, and `guard` refuses a snapshot that looks like more.
"""

from __future__ import annotations

import json
import re

from .core import Denied, Raced
from .git import Git, valid_oid
from .store import Store

STATE = "refs/algorik/state"
CONTROL = "refs/algorik/control"
SECRET = re.compile(r"hf_[A-Za-z0-9]{24}|sk-or-v1-|gh[pousr]_[A-Za-z0-9]{16}|github_pat_|sk-ant-|npm_[A-Za-z0-9]{30}|ya29\.[\w-]{20}|-----BEGIN|AKIA[0-9A-Z]{16}|xox[abp]-|AIza[0-9A-Za-z_-]{20}")


def guard(text: str) -> str:
    if SECRET.search(text):
        raise Denied("the state snapshot holds something shaped like a credential; it is not published")
    return text


def refuse_added_secrets(diff: str) -> None:
    if SECRET.search("\n".join(x for x in diff.splitlines() if x.startswith("+"))):
        raise Denied("the change adds something shaped like a credential")


class StateRef:
    def __init__(self, git: Git, remote: str, ref: str = STATE):
        self.git, self.remote, self.ref = git, remote, ref
        self.seen: str | None = None

    def read(self) -> str | None:
        """The remote document, or None when none was ever written."""
        self.seen = self.git.remote_oid(self.remote, self.ref)
        if self.seen is None:
            return None
        self.git.run("fetch", "--no-tags", "--no-write-fetch-head", self.remote, self.ref)
        return self.git.run("show", f"{valid_oid(self.seen)}:state.json").stdout

    def read_more(self, name: str) -> str | None:
        """Another file of the commit `read` saw."""
        done = self.git.run("show", f"{valid_oid(self.seen)}:{name}", check=False)
        return done.stdout if done.returncode == 0 else None

    def write(self, text: str, message: str, more: dict[str, str] | None = None) -> str:
        """Replace the document read by `read`, or refuse because it changed."""
        entries = ""
        for name, body in sorted({**(more or {}), "state.json": text}.items()):
            blob = self.git.run("hash-object", "-w", "--stdin", stdin=guard(body)).stdout.strip()
            entries += f"100644 blob {blob}\t{name}\n"
        tree = self.git.run("mktree", stdin=entries).stdout.strip()
        parent = ["-p", self.seen] if self.seen else []
        current = self.git.remote_oid(self.remote, self.ref)
        if current != self.seen:
            raise Raced(f"{self.ref} changed since it was read; reload and try again")
        if self.seen and self.git.out("rev-parse", f"{self.seen}^{{tree}}") == tree:
            # A new commit for the same text would make a cycle in progress
            # look like it started from something older.
            return self.seen
        commit = self.git.out("commit-tree", tree, *parent, "-m", message)
        lease = [f"--force-with-lease={self.ref}:"] if self.seen is None else []
        done = self.git.run("push", "--porcelain", *lease, self.remote, f"{commit}:{self.ref}", check=False)
        if self.git.remote_oid(self.remote, self.ref) != commit:
            raise Raced(f"{self.ref} was not updated: {(done.stderr or done.stdout).strip()[:200]}")
        self.seen = commit
        return commit


def pull(store: Store, ref: StateRef) -> bool:
    text = ref.read()
    if text is None:
        return False
    store.load(text)
    return True


def push(store: Store, ref: StateRef, why: str) -> str:
    return ref.write(store.export(), why)


def remote_control(git: Git, remote: str) -> str | None:
    """The stop switch as set from anywhere. Unreadable is a stop: a switch
    nobody can read is not a switch that says go."""
    try:
        text = StateRef(git, remote, CONTROL).read()
        return json.loads(text)["automation"] if text else None
    except Exception:
        return "stopped"


def set_remote_control(git: Git, remote: str, automation: str, actor: str, at: float) -> str:
    ref = StateRef(git, remote, CONTROL)
    ref.read()
    return ref.write(json.dumps({"automation": automation, "actor": actor, "at": at}, sort_keys=True), f"automation: {automation}")

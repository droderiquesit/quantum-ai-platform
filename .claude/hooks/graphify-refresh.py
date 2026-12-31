#!/usr/bin/env python3
"""Keep graphify's knowledge graph in step with the checkout, without anyone
remembering to run ``graphify update .``.

Why a Claude Code hook. graphify keeps itself current through git hooks that
``graphify hook install`` writes into ``.git/hooks``, with a merge driver in
``.git/config``. This repository denies edits under ``.git/``, and a
``.git/hooks`` script lives in one clone only, so a fresh cloud container
would never have it. Registered in the committed ``.claude/settings.json``,
this hook runs in every session of every clone and is reviewed like any other
change.

When it runs. At the end of every turn, as the ``Stop`` hook, and at session
start, where ``.claude/hooks/session-start.sh`` runs it once graphify is
installed. Together they cover what graphify's git hooks would have: edits
made during a turn, and commits, merges and checkouts that arrived some other
way. A local session, where session-start.sh does nothing, catches up at the
end of its first turn.

How it rebuilds. ``graphify update .`` re-extracts code with tree-sitter, with
no LLM and no API cost. It runs in a process in its own session at the lowest
CPU priority, so neither the turn nor the session start waits for it, and a
build running in the foreground is not slowed by it. A rebuild costs about a
minute of CPU even when nothing changed (54 s and 64 s measured on
2026-12-31), and two to two and a half minutes when something did (126 s to
150 s), because a changed graph is re-clustered and its 109 MB graph.json is
rewritten whole. So it starts only when the checkout differs from the one the
last rebuild saw: HEAD, plus the size and modification time of every file that
differs from HEAD or is untracked.

One rebuild at a time. A rebuild holds a lock. A call that finds the lock held
leaves a marker, and the running rebuild goes round once more, so a change
made while it ran is not lost.

A refused rebuild is not retried every turn. ``graphify update`` keeps the old
graph when the new one has fewer nodes, which guards against losing a layer
that an LLM pass extracted and would cost tokens to redo. The fingerprint is
recorded whatever the outcome, and ``graphify-out/claude-refresh.log`` keeps
the last run's output. After deleting code on purpose, run
``graphify update . --force``.

Fails open, always exit 0. Each of these means do nothing:

- graphify is not on PATH;
- this is not a git checkout, or it has no commit;
- this is a linked worktree, whose graph belongs to the primary checkout
  (graphify's own hooks make the same call);
- ``GRAPHIFY_SKIP_HOOK=1`` is set (the switch graphify's own hooks read).

A Stop hook that exited 2 would keep Claude from stopping. This one cannot.
"""

from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
import sys
from pathlib import Path

OUT = "graphify-out"
STATE = "claude-refresh.state"  # fingerprint of the checkout the last rebuild saw
PENDING = "claude-refresh.pending"  # a request arrived while a rebuild held the lock
LOCK = "claude-refresh.lock"
LOG = "claude-refresh.log"  # the last rebuild's output, replaced by each run

GIT_TIMEOUT = 30  # seconds; git answers these in well under one on this tree
# The first full build took 133 s on 2026-12-31, and 150 s once the Terraform
# parser put the infrastructure into the graph. A rebuild still running after
# half an hour is wedged, and would hold the lock against every later request.
REBUILD_TIMEOUT = 1800


def git(cwd: Path, *args: str) -> bytes:
    # --no-optional-locks: never take index.lock, so a git command the session
    # runs at the same moment is not refused because of this one.
    return subprocess.run(
        ["git", "--no-optional-locks", *args],
        cwd=cwd,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        check=True,
        timeout=GIT_TIMEOUT,
    ).stdout


def primary_checkout(start: Path) -> Path | None:
    """The top of the checkout holding ``start``, or None for a linked worktree."""
    top = Path(os.fsdecode(git(start, "rev-parse", "--show-toplevel").strip()))
    git_dir = Path(os.fsdecode(git(top, "rev-parse", "--absolute-git-dir").strip()))
    # Relative to the directory git ran in, which is ``top``; joining an
    # absolute path onto it yields the absolute path unchanged.
    common = top / os.fsdecode(git(top, "rev-parse", "--git-common-dir").strip())
    if git_dir.resolve() != common.resolve():
        return None
    return top


def fingerprint(root: Path) -> str:
    """HEAD, and the size and mtime of every file that differs from it.

    graphify-out/ is left out by pathspec, not only by .gitignore: in a clone
    that does not ignore it, the state and log this hook writes would move the
    fingerprint they are compared with, and every turn would start a rebuild.
    """
    digest = hashlib.sha256(git(root, "rev-parse", "HEAD"))
    outside = ["--", ".", f":(exclude){OUT}"]
    changed = git(root, "diff", "--name-only", "-z", "HEAD", *outside)
    untracked = git(root, "ls-files", "--others", "--exclude-standard", "-z", *outside)
    for name in sorted(set(changed.split(b"\0")) | set(untracked.split(b"\0"))):
        if not name:
            continue
        digest.update(name + b"\0")
        try:
            st = os.lstat(root / os.fsdecode(name))
            digest.update(f"{st.st_size}:{st.st_mtime_ns}\0".encode())
        except OSError:
            digest.update(b"deleted\0")
    return digest.hexdigest()


def recorded(root: Path) -> str:
    try:
        return (root / OUT / STATE).read_text(encoding="utf-8").strip()
    except OSError:
        return ""


def request(root: Path) -> bool:
    """Start a detached rebuild if the checkout moved; True when one started."""
    if recorded(root) == fingerprint(root):
        return False
    subprocess.Popen(
        [sys.executable, os.path.abspath(__file__), "--rebuild", str(root)],
        cwd=root,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        start_new_session=True,
    )
    return True


def rebuild(root: Path) -> None:
    """The detached process: rebuild until the checkout holds still under it."""
    import fcntl  # POSIX only, and only this process needs it

    graphify = shutil.which("graphify")
    if graphify is None:
        return
    out = root / OUT
    out.mkdir(exist_ok=True)
    os.nice(19)
    # PYTHONHASHSEED=0 as graphify's own hooks set it: clustering iterates
    # string-keyed sets, and an unpinned seed reshuffles communities each run.
    env = dict(os.environ, PYTHONHASHSEED="0", GRAPHIFY_NO_TIPS="1")
    with open(out / LOCK, "a", encoding="utf-8") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            (out / PENDING).touch()
            return
        while True:
            (out / PENDING).unlink(missing_ok=True)
            seen = fingerprint(root)
            with open(out / LOG, "w", encoding="utf-8") as log:
                try:
                    code: object = subprocess.run(
                        [graphify, "update", "."],
                        cwd=root,
                        env=env,
                        stdin=subprocess.DEVNULL,
                        stdout=log,
                        stderr=subprocess.STDOUT,
                        timeout=REBUILD_TIMEOUT,
                    ).returncode
                except subprocess.TimeoutExpired:
                    code = f"nothing: killed after {REBUILD_TIMEOUT} s"
                log.write(f"\nclaude-refresh: graphify update exited {code}\n")
            (out / STATE).write_text(seen + "\n", encoding="utf-8")
            if not (out / PENDING).exists() or fingerprint(root) == seen:
                return


def main(argv: list[str]) -> int:
    try:
        if len(argv) == 3 and argv[1] == "--rebuild":
            rebuild(Path(argv[2]))
            return 0
        if os.environ.get("GRAPHIFY_SKIP_HOOK") == "1" or shutil.which("graphify") is None:
            return 0
        root = primary_checkout(Path(os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd()))
        if root is not None:
            request(root)
    except Exception:
        # Deliberately swallowed. A stale graph is a nuisance; a hook that
        # fails at the end of every turn is an outage.
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

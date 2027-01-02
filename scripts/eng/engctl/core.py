"""Policy, registry, clock, errors and path matching shared by every module."""

from __future__ import annotations

import datetime as dt
import json
import os
import pathlib
import re
import time

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parents[1]

# Exit codes are an interface: a workflow step branches on them.
OK, FAILED, USAGE, DENIED, BLOCKED, PAUSED = 0, 1, 2, 3, 4, 5


class EngError(Exception):
    """A refusal. The message says what to do instead."""

    code = FAILED


class Denied(EngError):
    code = DENIED


class Blocked(EngError):
    code = BLOCKED


class Stale(EngError):
    """A result from a lease generation that no longer owns the work."""

    code = DENIED


class Invalid(EngError):
    code = USAGE


class Lost(Invalid):
    """A machine handed over nothing. Machines die; that is no forgery."""


class Raced(Blocked):
    """Somebody else wrote the shared state first. Read it again and repeat;
    with many tickets in work this is ordinary and no fault."""


class Clock:
    def now(self) -> float:
        return time.time()


class FakeClock(Clock):
    def __init__(self, at: float = 1_800_000_000.0):
        self.at = at

    def now(self) -> float:
        return self.at

    def advance(self, seconds: float) -> None:
        self.at += seconds


def iso(at: float | None) -> str | None:
    if at is None:
        return None
    return dt.datetime.fromtimestamp(at, dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def load_json(path: pathlib.Path) -> dict:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise Invalid(f"{path} is unreadable: {error}") from error


# --- path globs -------------------------------------------------------------
# The same grammar as scripts/agent-guard.mjs's globToRegExp, so a path this
# planner admits is not one the pull-request guard reads differently.


def glob_regex(glob: str) -> re.Pattern[str]:
    out, i = "", 0
    while i < len(glob):
        if glob.startswith("**/", i):
            out, i = out + "(?:.*/)?", i + 3
        elif glob.startswith("**", i):
            out, i = out + ".*", i + 2
        elif glob[i] == "*":
            out, i = out + "[^/]*", i + 1
        elif glob[i] == "?":
            out, i = out + "[^/]", i + 1
        else:
            out, i = out + re.escape(glob[i]), i + 1
    return re.compile(f"^{out}$")


def matches(path: str, globs: list[str]) -> bool:
    return any(glob_regex(g).match(path) for g in globs)


def norm_scope(path: str) -> str:
    """A declared scope in one spelling, or a refusal.

    Case-folded, because two workers on a case-insensitive host would edit one
    file while the scheduler saw two.
    """
    text = path.strip()
    if not text or "\\" in text or "\0" in text or text.startswith(("/", "~", "-")):
        raise Invalid(f"path scope {path!r} must be a repository-relative path")
    parts = [p for p in text.split("/") if p not in ("", ".")]
    if ".." in parts or not parts:
        raise Invalid(f"path scope {path!r} leaves the repository or names all of it")
    if parts[0] == ".git":
        raise Invalid("a scope may not name .git")
    if parts[0].startswith("*"):
        raise Invalid(f"path scope {path!r} claims the whole tree; name directories")
    return "/".join(parts)


def scope_prefix(scope: str) -> str:
    """The literal directory a scope can reach: everything before a wildcard."""
    literal = []
    for part in scope.split("/"):
        if any(c in part for c in "*?["):
            break
        literal.append(part)
    return "/".join(literal).casefold()


# Cargo rewrites it on every build of a changed crate, so claiming it would put
# all Rust work in one queue. Two edits that do not combine are a merge
# conflict, and the engine rebuilds the later ticket on the earlier one.
GENERATED = ("backend/Cargo.lock",)


def scopes_collide(a: str, b: str) -> bool:
    """Whether two pieces of work in progress must take turns."""
    return a not in GENERATED and b not in GENERATED and scopes_overlap(a, b)


def scopes_overlap(a: str, b: str) -> bool:
    """Whether two scopes could touch one path. Errs towards yes."""
    x, y = scope_prefix(a), scope_prefix(b)
    return not x or not y or x == y or x.startswith(y + "/") or y.startswith(x + "/")


# --- policy -----------------------------------------------------------------


class Policy:
    """The validated policy. A value out of range is refused, never clamped."""

    def __init__(self, data: dict, agent_policy: dict | None = None):
        self.data = data
        self.agent_policy = agent_policy or {}
        self._validate()

    @classmethod
    def load(cls, root: pathlib.Path = ROOT) -> "Policy":
        return cls(load_json(root / "scripts/eng/policy.json"), load_json(root / "scripts/agent-policy.json"))

    def _validate(self) -> None:
        d = self.data
        if d.get("schema") != 1:
            raise Invalid("policy.json: schema must be 1")
        for key in ("repository", "trusted_actors", "publish", "release", "cleanup", "limits"):
            if key not in d:
                raise Invalid(f"policy.json: {key} is missing")
        if not d["trusted_actors"]:
            raise Invalid("policy.json: trusted_actors is empty, so nobody could stop the controller")
        for key, value in d["limits"].items():
            if key in ("retry_seconds", "comment"):
                continue
            if isinstance(value, bool) or not isinstance(value, (int, float)) or value < 0:
                raise Invalid(f"policy.json: limits.{key} must be a non-negative number")
        if not 0 < d["limits"]["verification_reserve_percent"] < 100:
            raise Invalid("policy.json: verification_reserve_percent must be between 0 and 100")
        if d["limits"]["lease_seconds"] < 2 * d["limits"]["heartbeat_seconds"]:
            raise Invalid("policy.json: a lease shorter than two heartbeats expires under a healthy worker")
        if d["limits"]["incremental_api_usd"] != 0:
            raise Invalid("policy.json: incremental_api_usd must be 0; nothing here meters paid calls across workers yet")
        if d["release"]["live"] is not False:
            raise Invalid("policy.json: release.live must be false; no live adapter exists")
        if "prod" not in d["release"]["refused"]:
            raise Invalid("policy.json: prod must stay refused (.claude/rules/02-change-management.md)")
        if d["cleanup"]["default"] != "preview":
            raise Invalid("policy.json: cleanup.default must be preview")
        if d["cleanup"]["namespace"] != "refs/heads/ai/":
            raise Invalid("policy.json: cleanup.namespace must be refs/heads/ai/")

    @property
    def limits(self) -> dict:
        return self.data["limits"]

    @property
    def repository(self) -> dict:
        return self.data["repository"]

    def risk_floor(self, risk: str, paths: list[str]) -> str:
        """Files where a small change can do great harm are never small work,
        whatever the ticket says: Claude writes them and security reviews."""
        globs = self.data["high_risk_paths"]["globs"]
        # A folder that merely has a manifest somewhere in it is no reason yet;
        # `_publish` asks again with the files that were really changed.
        risky = any(matches(p, globs) or any(scopes_overlap(p, g) for g in globs if "/**/" not in g) for p in paths)
        return "High" if risky and risk in ("Low", "Standard") else risk

    def protected_globs(self) -> list[str]:
        theirs = self.agent_policy.get("protected_paths", {}).get("globs", [])
        return sorted(set(theirs) | set(self.data["never_autonomous_paths"]["globs"]))

    def shared_assets(self, paths: list[str]) -> list[str]:
        """Semantic claims a set of scopes needs, whichever files they name.

        A directory scope claims an asset it overlaps, except one that is a
        file in every such directory (each crate's Cargo.toml): claiming that
        would put all Rust work in one queue. The integrator refuses a diff
        that touches an asset its part did not claim.
        """
        found = set()
        for name, globs in self.data["shared_assets"].items():
            if name == "comment":
                continue
            for scope in paths:
                exact = not any(c in scope for c in "*?[")
                if any(matches(scope, [g]) if exact else g.endswith("**") and scopes_overlap(scope, g) for g in globs):
                    found.add(name)
        return sorted(found)


def state_home() -> pathlib.Path:
    """Runtime state lives outside every checkout, so no worktree can commit it."""
    base = os.environ.get("ALGORIK_ENG_HOME")
    if base:
        return pathlib.Path(base)
    xdg = os.environ.get("XDG_STATE_HOME") or str(pathlib.Path.home() / ".local/state")
    return pathlib.Path(xdg) / "algorik-eng"

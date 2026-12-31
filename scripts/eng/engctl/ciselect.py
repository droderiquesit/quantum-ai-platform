"""Which checks a change needs, and whether they all really passed.

Selection reads the workspace's own manifests and each acceptance suite's own
source. It errs towards running more: an unknown base, an unreadable manifest
or an unclassified path selects everything.
"""

from __future__ import annotations

import json
import pathlib
import re
import tomllib

from .core import matches
from .git import Git

# Selected job names. algorik-ci.yml has one job for each, under this key.
JOBS = ("eng", "policy", "rust_lint", "rust_test", "acceptance", "portal", "landing", "infra", "scripts")

# A change here can alter what every other check means, so all of them run.
EVERYTHING = ["backend/Cargo.toml", "backend/Cargo.lock", "backend/rust-toolchain.toml", "backend/clippy.toml", "backend/deny.toml", "backend/.cargo/**", "backend/.config/**",
              ".github/workflows/algorik-ci.yml", "scripts/eng/engctl/ciselect.py", "scripts/eng/engctl/core.py", "scripts/eng/engctl/git.py",
              "scripts/eng/engctl/cli.py", "scripts/eng/engctl/verify.py", "scripts/eng/schema-gate.sh", "eng", "Makefile", "scripts/validate.sh"]
PATH_JOBS = [
    (["eng", "scripts/eng/**", ".claude/**", "CLAUDE.md", ".specify/**", ".github/**", "scripts/agent-policy.json", ".gitignore", ".graphifyignore"], ["eng", "scripts"]),
    (["scripts/check-manifests.py", "scripts/validate-attestations.sh", "scripts/check-terraform-providers.sh"], ["infra", "scripts"]),
    (["scripts/**"], ["scripts"]),
    (["infrastructure/**/*.tf", "infrastructure/**/*.tfvars", "infrastructure/**/*.hcl", "infrastructure/**"], ["infra"]),
    (["frontend/landing/**"], ["landing"]),
    (["frontend/**"], ["portal"]),
    (["backend/crates/**"], ["rust_lint", "rust_test"]),
    (["docs/**", "**/*.md", "archive/**", "vendor/**", "data/**", ".trunk/**", ".env.example", ".mcp.json"], []),
]
SUITES = "backend/crates/tests/qip-acceptance/tests"


def crates(root: pathlib.Path) -> dict[str, dict]:
    """Workspace packages: directory and the workspace packages they use,
    dev-dependencies included, because a test can break through one."""
    out = {}
    for path in sorted((root / "backend/crates").glob("*/*/Cargo.toml")):
        data = tomllib.loads(path.read_text(encoding="utf-8"))
        deps = set()
        tables = [data] + list((data.get("target") or {}).values())
        for table in tables:
            for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
                for key, value in (table.get(kind) or {}).items():
                    deps.add(value.get("package", key) if isinstance(value, dict) else key)
        out[data["package"]["name"]] = {"dir": str(path.parent.relative_to(root)), "deps": deps}
    for c in out.values():
        c["deps"] &= set(out)
    return out


def dependents(graph: dict[str, dict], names: set[str]) -> set[str]:
    found, todo = set(names), list(names)
    while todo:
        name = todo.pop()
        for other, c in graph.items():
            if name in c["deps"] and other not in found:
                found.add(other)
                todo.append(other)
    return found


def path_patterns(paths: list[str]) -> list[str]:
    """How a test names a path it reads: in full, or by one of its
    directories. A directory at the root counts only when quoted, or every
    prose mention of `docs` would match."""
    out = []
    for p in paths:
        out.append(r"(?<![\w./-])(?:\.\./)*" + re.escape(p))
        parts = p.split("/")
        if not p.startswith("backend/crates/"):
            out += [r"(?<![\w-])" + re.escape("/".join(parts[:i])) + r"(?:/?[\"'`{*]|/\\?$)" for i in range(1, len(parts))]
    return out


def node_tests(root: pathlib.Path, listed: list[str], paths: list[str] | None) -> list[str]:
    """Script tests beside a changed script, or whose code reads a changed
    path. `None` means all of them."""
    if paths is None:
        return listed
    patterns = path_patterns(paths)
    joined = re.compile("|".join(patterns), re.M) if patterns else None
    out = []
    for test in listed:
        stem = re.sub(r"\.(test|spec)\.mjs$", "", test)
        code = "\n".join(line for line in (root / test).read_text(encoding="utf-8").splitlines() if not line.lstrip().startswith(("//", "*", "/*")))
        if test in paths or f"{stem}.mjs" in paths or joined and joined.search(code):
            out.append(test)
    return out


def suites_reading(root: pathlib.Path, paths: list[str], changed_crates: set[str]) -> list[str]:
    """Acceptance suites whose code names a changed path, one of its
    directories, or a changed crate. Comments do not count: most suites cite
    the rule they hold without reading it."""
    patterns = path_patterns([p for p in paths if not p.startswith("backend/crates/tests/")])
    patterns += [rf"\b{re.escape(c.replace('-', '_'))}\b" for c in changed_crates if c != "qip-acceptance"]
    found = {pathlib.PurePath(p).stem for p in paths if p.startswith(SUITES + "/") and p.count("/") == SUITES.count("/") + 1 and p.endswith(".rs") and (root / p).is_file()}
    if any(p.endswith(".md") for p in paths) and (root / SUITES / "documentation.rs").is_file():
        found.add("documentation")
    if patterns:
        joined = re.compile("|".join(patterns), re.M)
        for suite in (root / SUITES).glob("*.rs"):
            code = "\n".join(line for line in suite.read_text(encoding="utf-8").splitlines() if not line.lstrip().startswith("//"))
            if joined.search(code):
                found.add(suite.stem)
    return sorted(found)


def select(root: pathlib.Path, changed: list[str] | None, why_all: str | None = None, head: str | None = None) -> dict:
    """The plan for one exact commit, with a reason for every job."""
    reasons: dict[str, list[str]] = {}
    plan = {"schema": 1, "head": head, "full": False, "changed": None if changed is None else len(changed), "crates": [], "suites": [], "paths": changed}

    def want(job: str, reason: str) -> None:
        reasons.setdefault(job, [])
        if len(reasons[job]) < 3:
            reasons[job].append(reason)

    want("policy", "every change")
    if changed is None:
        why_all = why_all or "the comparison base is unknown"
    if not why_all:
        for p in changed:
            if matches(p, EVERYTHING):
                why_all = f"{p} can change what every check means"
                break
    graph = {}
    if not why_all:
        try:
            graph = crates(root)
        except (OSError, tomllib.TOMLDecodeError, KeyError) as error:
            why_all = f"the workspace graph is unreadable: {error}"
    if not why_all:
        touched = set()
        for p in changed:
            rule = next((jobs for globs, jobs in PATH_JOBS if matches(p, globs)), None)
            if rule is None:
                why_all = f"{p} is not classified"
                break
            for job in rule:
                want(job, p)
            if p.startswith("backend/crates/"):
                owner = next((n for n, c in graph.items() if p.startswith(c["dir"] + "/")), None)
                if owner is None:
                    # A deleted crate has no manifest left to say who used it.
                    why_all = f"{p} belongs to no crate in this tree"
                    break
                touched.add(owner)
    if not why_all:
        affected = dependents(graph, touched) - {"qip-acceptance"}
        plan["crates"] = sorted(affected)
        plan["suites"] = suites_reading(root, changed, affected)
        shared = [p for p in changed if p.startswith("backend/crates/tests/qip-acceptance/") and not re.fullmatch(re.escape(SUITES) + r"/[^/]+\.rs", p)]
        if shared:
            plan["suites"] = sorted(s.stem for s in (root / SUITES).glob("*.rs"))
            want("acceptance", f"{shared[0]} is shared by every suite")
        if not plan["crates"]:
            reasons.pop("rust_test", None)
        if plan["suites"]:
            want("acceptance", f"{len(plan['suites'])} suites read a changed path or crate")
        elif "acceptance" in reasons:
            reasons.pop("acceptance")
    if why_all:
        plan.update(full=True, crates=[], suites=[])
        reasons = {job: [why_all] for job in JOBS}
    plan["jobs"] = {job: job in reasons for job in JOBS}
    plan["reasons"] = {job: reasons.get(job) or ["no changed path needs it"] for job in JOBS}
    return plan


def changed_for(git: Git, event: dict, name: str) -> tuple[list[str] | None, str | None, str | None]:
    """(changed paths, why unknown, head) for a GitHub event. The base differs
    by event, and a missing one is never guessed."""
    zero = "0" * 40
    if name == "pull_request":
        base, head = event["pull_request"]["base"]["sha"], event["pull_request"]["head"]["sha"]
    elif name == "merge_group":
        base, head = event["merge_group"]["base_sha"], event["merge_group"]["head_sha"]
    elif name == "push":
        base, head = event.get("before"), event["after"]
        if not base or base == zero or event.get("created") or event.get("forced"):
            branch = (event.get("repository") or {}).get("default_branch")
            base = git.local_oid(f"refs/remotes/origin/{branch}") if branch else None
            if not base:
                return None, "a new branch with no known base", head
    elif name == "workflow_dispatch" and str((event.get("inputs") or {}).get("full")).lower() != "true":
        # How a branch opened by the Actions token gets its checks.
        head, branch = git.local_oid("HEAD"), (event.get("repository") or {}).get("default_branch")
        base = git.local_oid(f"refs/remotes/origin/{branch}") if branch else None
        if not base or base == head:
            return None, "a dispatch on the default branch validates everything", head
    else:
        return None, f"{name} validates everything", git.local_oid("HEAD")
    for oid in (base, head):
        if git.run("cat-file", "-e", f"{oid}^{{commit}}", check=False).returncode:
            return None, f"commit {oid[:12]} is not in this clone", head
    fork = git.run("merge-base", base, head, check=False).stdout.strip()
    if not fork:
        return None, "no merge base in this clone", head
    return git.changed_paths(fork, head), None, head


def local_changes(git: Git, base_ref: str) -> tuple[list[str] | None, str | None]:
    base = git.run("merge-base", "HEAD", base_ref, check=False).stdout.strip()
    if not base:
        return None, f"no merge base with {base_ref}"
    listed = git.run("diff", "--name-only", "--no-renames", "-z", base).stdout + git.run("ls-files", "-z", "--others", "--exclude-standard").stdout
    return sorted({p for p in listed.split("\0") if p}), None


def escapes(selections: list[dict], failed: set[str]) -> list[str]:
    """Failed checks that no recent change had been asked to run. With no
    recent change the failure is older than the window, not a missed one."""
    if not selections:
        return []
    return sorted(j for j in failed & set(JOBS) if not any(p["jobs"][j] for p in selections))


def gate(plan_text: str, needs_text: str, head: str) -> dict:
    """The verdict of the aggregate check.

    A selected job must have succeeded and an unselected one must have been
    skipped. A cancelled job, a missing one, an unexpected skip or a plan that
    cannot be read all fail: silence is not a pass.
    """
    problems, rows = [], []
    try:
        plan, needs = json.loads(plan_text), json.loads(needs_text)
        jobs = plan["jobs"]
        if plan["schema"] != 1 or set(jobs) != set(JOBS) or not all(isinstance(v, bool) for v in jobs.values()):
            raise ValueError("unexpected jobs")
    except (ValueError, KeyError, TypeError) as error:
        return {"ok": False, "problems": [f"the selection evidence is unreadable: {error}"], "rows": []}
    if not head or plan.get("head") != head:
        problems.append(f"the selection is for {plan.get('head')}, this run is for {head}")
    if not jobs["policy"]:
        problems.append("the policy scan was not selected; it runs on every change")
    for job in ("select", *JOBS):
        result = (needs.get(job) or {}).get("result", "missing")
        expected = "success" if job == "select" or jobs[job] else "skipped"
        good = result == expected
        rows.append({"job": job, "expected": expected, "result": result, "ok": good, "why": "" if job == "select" else "; ".join(plan["reasons"][job])[:160]})
        if not good:
            problems.append(f"{job}: expected {expected}, got {result}")
    unknown = set(needs) - {"select", *JOBS}
    if unknown:
        problems.append(f"jobs the gate does not know: {sorted(unknown)}")
    return {"ok": not problems, "problems": problems, "rows": rows}

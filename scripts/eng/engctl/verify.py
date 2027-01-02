"""The commands behind each check, run the same way here and in CI.

algorik-ci.yml calls `./eng verify job <name>`, so a job cannot quietly run
less than the local command of the same name.
"""

from __future__ import annotations

import contextlib
import fcntl
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time
import uuid

from . import ciselect
from .core import ROOT, Blocked, Invalid
from .git import Git
from .worker import worker_env


# These tests commit in throwaway repositories, and a CI runner has no identity.
IDENTITY = {f"GIT_{who}_{what}": value for who in ("AUTHOR", "COMMITTER") for what, value in (("NAME", "eng test"), ("EMAIL", "eng@example.invalid"))}


class Step:
    def __init__(self, command: list[str], cwd: str = ".", needs: str | None = None, env: dict | None = None):
        self.command, self.cwd, self.needs, self.env = command, cwd, needs, env or {}


TF = "infrastructure/terraform"

# Seconds of processor time, measured on a hosted runner. They only decide which
# machine takes what: a wrong figure makes a run slower, never smaller.
TEST_BINARY = 6  # to build and link one
SLOW = {"qip-fastbrain": 1650, "qip-deepbrain": 500, "qip-kernel": 100}
PARTS = {"rust_test": (4, 1000), "acceptance": (2, 500), "infra": (2, 300)}  # most machines, and the work worth one more


def units(root: pathlib.Path, job: str, plan: dict) -> dict[str, int]:
    """What a job can share out between machines, with its cost."""
    if job == "rust_test":
        # qip-acceptance is the other job's. Its share here was one machine that
        # compiled four minutes to run no test but its examples.
        graph = ciselect.crates(root)
        return {c: TEST_BINARY * (1 + len(list((root / graph[c]["dir"] / "tests").glob("*.rs")))) + SLOW.get(c, 0) for c in (graph if plan["full"] else plan["crates"]) if c != "qip-acceptance"}
    if job == "acceptance":
        return dict.fromkeys(sorted(p.stem for p in (root / ciselect.SUITES).glob("*.rs")) if plan["full"] else plan["suites"], TEST_BINARY)
    out = {}
    for p in sorted((root / "infrastructure").rglob("*.tftest.hcl")):
        if ".terraform" in p.parts:
            continue
        d = p.parent.parent if p.parent.name == "tests" else p.parent
        runs = p.read_text(encoding="utf-8").count('\nrun "')
        # The root's tests plan the whole estate, so its files are shared out
        # one by one. A module is one unit.
        name = str(p.relative_to(root)) if d == root / TF else str(d.relative_to(root))
        out[name] = out.get(name, 5) + (2 if d == root / TF else 1) * runs
    return out


def machines(root: pathlib.Path, job: str, plan: dict) -> int:
    most, worth = PARTS[job]
    return max(1, min(most, -(-sum(units(root, job, plan).values()) // worth)))


def share(costs: dict[str, int], part: str | None) -> list[str]:
    """The units of one machine, `i/n`. Every machine works out the same
    split, so together they hold each unit once."""
    if part is None:
        return list(costs)
    try:
        i, n = map(int, part.split("/"))
    except ValueError:
        raise Invalid(f"a part is i/n, not {part!r}") from None
    if not 1 <= i <= n:
        raise Invalid(f"there is no part {part}")
    held: list[list[str]] = [[] for _ in range(n)]
    load = [0] * n
    for name in sorted(costs, key=lambda c: (-costs[c], c)):
        least = load.index(min(load))
        held[least].append(name)
        load[least] += costs[name]
    return sorted(held[i - 1])


def scans(changed: list[str]) -> list[Step]:
    """Known weaknesses, licences and sources of what a change brings in. Only
    a change to a manifest is asked: a weakness published today would otherwise
    stop every other change, and the nightly run finds that one."""
    out = []
    if any(ciselect.matches(p, ["backend/Cargo.lock", "backend/deny.toml", "backend/Cargo.toml", "backend/crates/**/Cargo.toml"]) for p in changed):
        out.append(Step(["cargo", "deny", "check"], "backend", needs="cargo-deny"))
    for folder in ("frontend/landing", "frontend"):
        mine = [p for p in changed if p.startswith(f"{folder}/") and not (folder == "frontend" and p.startswith("frontend/landing/"))]
        if any(p.endswith(("/package.json", "/package-lock.json")) for p in mine):
            out.append(Step(["npm", "audit", "--package-lock-only", "--omit=dev", "--audit-level=high"], folder, needs="npm"))
    return out


def commands(root: pathlib.Path, job: str, plan: dict, part: str | None = None) -> list[Step]:
    """Every step of one job, or of one machine's part of it. A full plan
    names no crates, so it runs all."""
    if part is not None and job not in PARTS:
        raise Invalid(f"{job} runs on one machine")
    first = part is None or part.startswith("1/")
    full, crates, suites = plan["full"], plan["crates"], plan["suites"]
    graph = ciselect.crates(root)
    packages = [x for c in crates for x in ("-p", c)]
    if job == "policy":
        return [Step(["./scripts/check-dependencies.sh"]), Step(["./scripts/check-secrets.sh"]), *scans(plan["paths"] or [])]
    if job == "eng":
        return [Step([sys.executable, "-m", "unittest", "discover", "-s", "scripts/eng/tests", "-t", "scripts/eng"]),
                Step([sys.executable, ".claude/hooks/test_hooks.py"], env=IDENTITY),
                Step(["./eng", "agents", "list"]),
                Step(["./eng", "doctor", "--mode", "setup", "--offline"])]
    if job == "scripts":
        listed = sorted(Git(root).out("ls-files", "scripts/*.test.mjs", "scripts/*.spec.mjs", "scripts/**/*.test.mjs", "scripts/**/*.spec.mjs").splitlines())
        tests = ciselect.node_tests(root, listed, None if full else plan["paths"])
        shells = [p for p in (plan["paths"] or []) if p.endswith(".sh") and (root / p).is_file()] if not full else []
        out = [Step(["node", "--test", *tests], needs="node")] if tests else []
        if (root / ".github/workflows").is_dir():
            out.append(Step(["actionlint"], needs="actionlint"))
        if shells:
            out.append(Step(["shellcheck", *shells], needs="shellcheck"))
        out.append(Step([sys.executable, "-m", "compileall", "-q", "scripts/eng"]))
        return out
    if job == "rust_lint":
        return [Step(["cargo", "fmt", "--all", "--check"], "backend"),
                Step(["cargo", "clippy", *(["--workspace"] if full else packages or ["-p", "qip-acceptance"]), "--all-targets", "--all-features"], "backend")]
    if job == "rust_test":
        mine = share(units(root, job, plan), part)
        chosen = ["--workspace", "--exclude", "qip-acceptance"] if full and part is None else [x for c in mine for x in ("-p", c)]
        libs = [c for c in sorted(mine) if (root / graph[c]["dir"] / "src/lib.rs").is_file()]
        steps = [Step(["cargo", "nextest", "run", *chosen, "--all-features", "--no-fail-fast", "--no-tests=pass"], "backend", needs="cargo-nextest")] if chosen else []
        if libs:
            steps.append(Step(["cargo", "test", *[x for c in libs for x in ("-p", c)], "--all-features", "--doc", "--no-fail-fast"], "backend"))
        if "qip-events" in mine:
            steps.append(Step(["./scripts/eng/schema-gate.sh"]))
        return steps
    if job == "acceptance":
        mine = share(units(root, job, plan), part)
        # Naming suites leaves out the crate's own unit tests.
        chosen = [] if full and part is None else [*(["--lib"] if full and first else []), *[x for s in mine for x in ("--test", s)]]
        if part is not None and not chosen:
            return []
        examples = [Step(["cargo", "test", "-p", "qip-acceptance", "--all-features", "--doc", "--no-fail-fast"], "backend")] if full and first else []
        return [Step(["cargo", "nextest", "run", "-p", "qip-acceptance", *chosen, "--all-features", "--no-fail-fast"], "backend", needs="cargo-nextest"), *examples]
    if job == "portal":
        fast = [Step(["npm", "ci", "--no-audit", "--no-fund"], "frontend"), Step(["npm", "run", "tokens:check"], "frontend"),
                Step(["npx", "tsc", "--noEmit"], "frontend/portal"), Step(["npm", "run", "lint", "--workspace", "portal"], "frontend")]
        return fast if plan.get("quick") else [*fast, Step(["npm", "run", "build", "--workspace", "portal"], "frontend"), Step(["npx", "playwright", "test"], "frontend/portal")]
    if job == "landing":
        fast = [Step(["npm", "ci", "--no-audit", "--no-fund"], "frontend/landing"), Step(["npm", "run", "build"], "frontend/landing")]
        return fast if plan.get("quick") else [*fast, Step(["npx", "playwright", "test"], "frontend/landing")]
    if job == "infra":
        tf = TF
        mine = share(units(root, job, plan), part)
        steps = [Step(["terraform", f"-chdir={tf}", "fmt", "-check", "-recursive"]), Step(["terraform", "fmt", "-check", "-recursive", "infrastructure/environments"]),
                 Step(["./scripts/check-manifests.py"]), Step(["./scripts/validate-attestations.sh"]),
                 Step(["./scripts/check-terraform-providers.sh"])] if first else []
        tested = {str(p.parent.parent if p.parent.name == "tests" else p.parent) for p in (root / "infrastructure").rglob("*.tftest.hcl") if ".terraform" not in p.parts}
        if not tested:
            raise Invalid("no terraform test harness under infrastructure/; its refusals would be checked as text only")
        for d in sorted({str(root / tf), str(root / "infrastructure/fleet"), str(root / "infrastructure/foundation")} | tested):
            name = str(pathlib.Path(d).relative_to(root))
            files = [m.removeprefix(f"{TF}/") for m in mine if name == TF and m.endswith(".tftest.hcl")]
            if not (files or name in mine or first and d not in tested):
                continue
            steps += [Step(["terraform", f"-chdir={d}", "init", "-backend=false", "-input=false"]), Step(["terraform", f"-chdir={d}", "validate"])]
            if d in tested:
                steps.append(Step(["terraform", f"-chdir={d}", "test", *([f"-filter={f}" for f in files] if part else [])]))
        return steps
    raise Invalid(f"no job {job}; one of {', '.join(ciselect.JOBS)}")


def isolation() -> list[str]:
    """A process namespace of its own for candidate code, so /proc does not
    show it the controller's environment. Required on a hosted runner."""
    prefix = ["bwrap", "--dev-bind", "/", "/", "--unshare-pid", "--proc", "/proc", "--die-with-parent", "--"]
    if shutil.which("bwrap") and subprocess.run([*prefix, "true"], capture_output=True).returncode == 0:
        return prefix
    if os.environ.get("GITHUB_ACTIONS") == "true":
        raise Blocked("bubblewrap does not work here, and candidate code would run beside the model credential")
    return []


@contextlib.contextmanager
def turn():
    """The checks of two tickets on one machine, one at a time. Side by side
    they want more memory than it has, and the browser tests of both would
    open the same port, so one ticket could be judged by the other's pages."""
    path = os.environ.get("ALGORIK_TURN")
    if not path:
        yield
        return
    with open(path, "a", encoding="utf-8") as held:
        fcntl.flock(held, fcntl.LOCK_EX)
        yield


def run_job(root: pathlib.Path, job: str, plan: dict, env: dict | None = None, log: pathlib.Path | None = None, strict: bool = False, prefix: list[str] = (), part: str | None = None) -> dict:
    """Run every step even after a failure, so one run shows all of them. A
    missing tool is `not_run`; `strict` (CI) makes that a failure."""
    steps, started = [], time.monotonic()
    for step in commands(root, job, plan, part):
        if step.needs and not shutil.which(step.needs):
            steps.append({"command": " ".join(step.command)[:200], "outcome": "not_run", "reason": f"{step.needs} is not installed", "seconds": 0})
            continue
        t = time.monotonic()
        full_env = {**(env if env is not None else os.environ), **step.env}
        try:
            if log:
                with log.open("ab") as f:
                    f.write(f"+ {' '.join(step.command)}\n".encode())
                    f.flush()
                    code = subprocess.run([*prefix, *step.command], cwd=root / step.cwd, env=full_env, stdout=f, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL).returncode
            else:
                print("+", " ".join(step.command)[:400], flush=True)
                code = subprocess.run(step.command, cwd=root / step.cwd, env=full_env, stdin=subprocess.DEVNULL).returncode
        except OSError as error:
            code = f"not started: {error}"
        steps.append({"command": " ".join(step.command)[:200], "outcome": "passed" if code == 0 else "failed", "code": code, "seconds": round(time.monotonic() - t, 1)})
    bad = [s for s in steps if s["outcome"] == "failed" or strict and s["outcome"] == "not_run"]
    outcome = "failed" if bad else "partial" if any(s["outcome"] == "not_run" for s in steps) else "passed"
    return {"job": job, "outcome": outcome, "steps": steps, "seconds": round(time.monotonic() - started, 1)}


def scrubbed(home: pathlib.Path) -> dict:
    """Candidate code gets no credential in its environment, the model's
    included. It is the same user as the controller, so `isolation` also hides
    the controller's process where the machine allows it."""
    env = worker_env(home)
    env.pop("CLAUDE_CODE_OAUTH_TOKEN", None)
    env.pop("ANTHROPIC_API_KEY", None)
    return env


def nearby(root: pathlib.Path, plan: dict, changed: list[str]) -> dict:
    """The changed crates and suites only. CI runs everything that depends on
    them on many machines, and no merge happens without it, so doing it here as
    well would cost each ticket half an hour and find nothing more."""
    graph = ciselect.crates(root)
    own = sorted(c for c, g in graph.items() if any(p.startswith(f"{g['dir']}/") for p in changed) and (root / g["dir"]).is_dir())
    suites = sorted({pathlib.Path(p).stem for p in changed if p.startswith(f"{ciselect.SUITES}/") and p.endswith(".rs") and (root / p).is_file() and p.count("/") == ciselect.SUITES.count("/") + 1})
    def under(*roots: str) -> bool:
        return any(p.startswith(roots) for p in changed)

    jobs = {**dict.fromkeys(plan["jobs"], False), "policy": True, "scripts": under("scripts/", ".github/"), "infra": under("infrastructure/"),
            "portal": under("frontend/") and not under("frontend/landing/") or under("frontend/portal/"), "landing": under("frontend/landing/"), "rust_lint": bool(own), "rust_test": bool([c for c in own if c != "qip-acceptance"]), "acceptance": bool(suites)}
    return {**plan, "full": False, "quick": True, "crates": own, "suites": suites, "jobs": jobs}


SHOWN = re.compile(r"(?:test result: \w+\. |^\s*)(\d+) passed", re.M)


def prove(logs: pathlib.Path):
    """Run a ticket's own proof and say whether it held. The engine runs it
    and not the worker, because "my test failed first" is a claim."""

    def run(worktree: pathlib.Path, command: str) -> dict:
        words, cargo = command.split(), command.startswith("cargo")
        home = logs / "home"
        home.mkdir(parents=True, exist_ok=True)
        log = logs / f"proof-{uuid.uuid4().hex[:8]}.log"
        prefix, env = isolation(), scrubbed(home)
        steps = [] if cargo or (worktree / "frontend/node_modules").is_dir() else [(["npm", "ci", "--no-audit", "--no-fund"], "frontend")]
        if not cargo and "PLAYWRIGHT_BROWSERS_PATH" not in env:
            steps.append((["npx", "playwright", "install", "chromium"], "frontend/portal"))
        for step, cwd in [*steps, (words, "backend" if cargo else "frontend/portal")]:
            with turn(), log.open("ab") as f:
                try:
                    code = subprocess.run([*prefix, *step], cwd=worktree / cwd, env=env, stdout=f, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, timeout=1800).returncode
                except (OSError, subprocess.TimeoutExpired) as error:
                    raise Blocked(f"{' '.join(step)[:80]} gave no answer: {str(error)[:200]}") from error
            if code and step is not words:
                raise Blocked(f"{' '.join(step)[:80]} failed, so the proof says nothing: {tail(log)}")
        text = log.read_text(encoding="utf-8", errors="replace")
        if code and not cargo and not re.search(r"^\s*\d+ failed", text, re.M):
            # No test failed, so the tool did: that is not a red test.
            raise Blocked(f"`{command[:80]}` ended without running its tests: {tail(log)}")
        return {"ok": code == 0, "ran": sum(int(n) for n in SHOWN.findall(text)), "tail": tail(log)}

    return run


def relock(logs: pathlib.Path):
    """Bring backend/Cargo.lock in line with the manifests. Cargo only reads
    here: it resolves, and runs no build script."""

    def run(worktree: pathlib.Path) -> None:
        home = logs / "home"
        home.mkdir(parents=True, exist_ok=True)
        try:
            done = subprocess.run([*isolation(), "cargo", "metadata", "--format-version", "1"], cwd=worktree / "backend", env=scrubbed(home), capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=600)
        except (OSError, subprocess.TimeoutExpired) as error:
            raise Blocked(f"cargo did not answer: {str(error)[:200]}") from error
        if done.returncode:
            raise Blocked(f"cargo could not bring the lockfile in line: {done.stderr[-300:]}")

    return run


def candidate_checks(logs: pathlib.Path):
    """The engine's own gate before a review: the changed code's jobs, on the exact
    tree, with a missing tool named and never counted as a pass."""

    def verify(worktree: pathlib.Path, changed: list[str], head: str) -> dict:
        plan = nearby(worktree, ciselect.select(worktree, changed, head=head), changed)
        prefix = isolation()
        home = logs / "home"
        home.mkdir(parents=True, exist_ok=True)
        results, failures, skipped = [], [], []
        for job in (j for j, on in plan["jobs"].items() if on):
            log = logs / f"{head[:12]}-{job}.log"
            with turn():
                r = run_job(worktree, job, plan, scrubbed(home), log, prefix=prefix)
            results.append(f"{job} {r['outcome']} in {r['seconds']}s")
            skipped += [f"{s['command']}: {s['reason']}" for s in r["steps"] if s["outcome"] == "not_run"]
            for s in r["steps"]:
                if s["outcome"] == "failed":
                    failures.append({"message": f"{s['command']} exited {s['code']}: {tail(log)}", "test": job, "path": next(iter(changed), ""), "input": s["command"]})
        return {"ok": not failures, "failures": failures, "evidence": "; ".join(results) or "no job selected", "skipped": skipped}

    return verify


def tail(log: pathlib.Path, limit: int = 500) -> str:
    lines = [x for x in log.read_text(encoding="utf-8", errors="replace").splitlines() if x.strip()]
    marked = [x for x in lines if any(m in x for m in ("FAILED", "FAIL:", "error[", "error:", "not ok", "panicked"))]
    return " | ".join((marked or lines)[-4:])[-limit:]

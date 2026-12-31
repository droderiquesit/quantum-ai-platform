"""The commands behind each check, run the same way here and in CI.

algorik-ci.yml calls `./eng verify job <name>`, so a job cannot quietly run
less than the local command of the same name.
"""

from __future__ import annotations

import os
import pathlib
import shutil
import subprocess
import sys
import time

from . import ciselect
from .core import ROOT, Blocked, Invalid
from .git import Git
from .worker import worker_env


# These tests commit in throwaway repositories, and a CI runner has no identity.
IDENTITY = {f"GIT_{who}_{what}": value for who in ("AUTHOR", "COMMITTER") for what, value in (("NAME", "eng test"), ("EMAIL", "eng@example.invalid"))}


class Step:
    def __init__(self, command: list[str], cwd: str = ".", needs: str | None = None, env: dict | None = None):
        self.command, self.cwd, self.needs, self.env = command, cwd, needs, env or {}


def commands(root: pathlib.Path, job: str, plan: dict) -> list[Step]:
    """Every step of one job. A full plan names no crates, so it runs all."""
    full, crates, suites = plan["full"], plan["crates"], plan["suites"]
    graph = ciselect.crates(root)
    packages = [x for c in crates for x in ("-p", c)]
    if job == "policy":
        return [Step(["./scripts/check-dependencies.sh"]), Step(["./scripts/check-secrets.sh"])]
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
        chosen = ["--workspace", "--exclude", "qip-acceptance"] if full else packages
        libs = [c for c in (sorted(graph) if full else crates) if (root / graph[c]["dir"] / "src/lib.rs").is_file()]
        steps = [Step(["cargo", "nextest", "run", *chosen, "--all-features", "--no-fail-fast", "--no-tests=pass"], "backend", needs="cargo-nextest")]
        if libs:
            steps.append(Step(["cargo", "test", *[x for c in libs for x in ("-p", c)], "--all-features", "--doc", "--no-fail-fast"], "backend"))
        if full or "qip-events" in crates:
            steps.append(Step(["./scripts/eng/schema-gate.sh"]))
        return steps
    if job == "acceptance":
        chosen = [] if full else [x for s in suites for x in ("--test", s)]
        return [Step(["cargo", "nextest", "run", "-p", "qip-acceptance", *chosen, "--all-features", "--no-fail-fast"], "backend", needs="cargo-nextest")]
    if job == "portal":
        return [Step(["npm", "ci", "--no-audit", "--no-fund"], "frontend"), Step(["npm", "run", "tokens:check"], "frontend"),
                Step(["npx", "tsc", "--noEmit"], "frontend/portal"), Step(["npm", "run", "lint", "--workspace", "portal"], "frontend"),
                Step(["npm", "run", "build", "--workspace", "portal"], "frontend"), Step(["npx", "playwright", "test"], "frontend/portal")]
    if job == "landing":
        return [Step(["npm", "ci", "--no-audit", "--no-fund"], "frontend/landing"), Step(["npm", "run", "build"], "frontend/landing"),
                Step(["npx", "playwright", "test"], "frontend/landing")]
    if job == "infra":
        tf = "infrastructure/terraform"
        steps = [Step(["terraform", f"-chdir={tf}", "fmt", "-check", "-recursive"]), Step(["terraform", "fmt", "-check", "-recursive", "infrastructure/environments"]),
                 Step(["./scripts/check-manifests.py"]), Step(["./scripts/validate-attestations.sh"]),
                 Step(["./scripts/check-terraform-providers.sh"])]
        tested = {str(p.parent.parent if p.parent.name == "tests" else p.parent) for p in (root / "infrastructure").rglob("*.tftest.hcl") if ".terraform" not in p.parts}
        if not tested:
            raise Invalid("no terraform test harness under infrastructure/; its refusals would be checked as text only")
        for d in sorted({str(root / tf), str(root / "infrastructure/fleet"), str(root / "infrastructure/foundation")} | tested):
            steps += [Step(["terraform", f"-chdir={d}", "init", "-backend=false", "-input=false"]), Step(["terraform", f"-chdir={d}", "validate"])]
            if d in tested:
                steps.append(Step(["terraform", f"-chdir={d}", "test"]))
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


def run_job(root: pathlib.Path, job: str, plan: dict, env: dict | None = None, log: pathlib.Path | None = None, strict: bool = False, prefix: list[str] = ()) -> dict:
    """Run every step even after a failure, so one run shows all of them. A
    missing tool is `not_run`; `strict` (CI) makes that a failure."""
    steps, started = [], time.monotonic()
    for step in commands(root, job, plan):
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


def candidate_checks(logs: pathlib.Path):
    """The engine's own gate before a review: the affected jobs, on the exact
    tree, with a missing tool named and never counted as a pass."""

    def verify(worktree: pathlib.Path, changed: list[str], head: str) -> dict:
        plan = ciselect.select(worktree, changed, head=head)
        prefix = isolation()
        home = logs / "home"
        home.mkdir(parents=True, exist_ok=True)
        results, failures, skipped = [], [], []
        for job in (j for j, on in plan["jobs"].items() if on):
            log = logs / f"{head[:12]}-{job}.log"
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

"""Whether the setup works, read without changing anything.

It separates what is installed here, what is configured on GitHub and what
has been activated. A paused controller is healthy; a missing credential for
the mode asked about is not. It never calls a model.
"""

from __future__ import annotations

import json
import os
import pathlib
import re
import shutil
import subprocess

from . import capacity
from .core import EngError, Policy, matches
from .git import Git
from .registry import Registry
from .store import Store

VERIFIED, SIMULATED, PENDING, BLOCKED, UNSUPPORTED, OPTIONAL = "verified", "verified in simulation", "configured, pending activation", "blocked", "unsupported", "optional, absent"
TOOLS = {"claude": ["--version"], "git": ["--version"], "python3": ["--version"], "node": ["--version"], "cargo": ["--version"], "cargo-nextest": ["nextest", "--version"], "gh": ["--version"],
         "graphify": ["--version"], "terraform": ["version"], "uv": ["--version"]}
NEEDED = {"git", "python3"}


def probe(name: str, args: list[str], root: pathlib.Path) -> str | None:
    if not shutil.which(name):
        return None
    try:
        done = subprocess.run([name, *args], capture_output=True, text=True, timeout=20, cwd=root)
        text = (done.stdout or done.stderr).strip().splitlines()
        return text[0][:80] if done.returncode == 0 and text else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def workflow_problems(root: pathlib.Path) -> list[str]:
    """Properties every workflow here must keep, read from the YAML itself."""
    out = []
    folder = root / ".github/workflows"
    files = sorted(folder.glob("*.yml")) if folder.is_dir() else []
    if not files:
        return ["no active workflow"]
    for f in files:
        text = f.read_text(encoding="utf-8")
        code = "\n".join(line for line in text.splitlines() if not line.lstrip().startswith("#"))
        for use in re.findall(r"uses:\s*(\S+)(.*)", code):
            if not use[0].startswith("./") and not (re.search(r"@[0-9a-f]{40}$", use[0]) and re.search(r"#\s*v\d", use[1])):
                out.append(f"{f.name}: {use[0]} is not pinned to a commit with its version")
        if not re.search(r"^permissions:", code, re.M):
            out.append(f"{f.name}: no top-level permissions")
        if re.search(r"\$\{\{\s*vars\.", code):
            out.append(f"{f.name}: reads a repository variable")
        if "pull_request_target" in code:
            out.append(f"{f.name}: pull_request_target would run with write authority on a contributor's event")
        if re.search(r"\|\s*tee\b", code) and not re.search(r"^\s*shell: bash$|pipefail", code, re.M):
            out.append(f"{f.name}: a pipe into tee hides the exit code without `shell: bash`")
        for ref in re.findall(r"(?:run:|&&|\s)\s*(\./(?:scripts/[\w./-]+|eng))\b", code):
            if not (root / ref).exists():
                out.append(f"{f.name}: {ref} does not exist")
        out += [f"{f.name}: untrusted text {x} inside a shell command" for x in inline_untrusted(code)]
    return out


def inline_untrusted(code: str) -> list[str]:
    """Event text pasted into `run:`, where it would be executed."""
    found, inside, indent = [], False, 0
    for line in code.splitlines():
        width = len(line) - len(line.lstrip())
        if re.match(r"\s*(?:- )?run:", line):
            inside, indent = True, width
        elif inside and line.strip() and width <= indent:
            inside = False
        if inside:
            found += re.findall(r"\$\{\{\s*(?:github\.event\.[\w.]*(?:title|body|ref|message|name|email)|github\.head_ref|inputs\.[\w-]+)\s*\}\}", line)
    return found


def check(root: pathlib.Path, policy: Policy, registry: Registry, store: Store | None, github, mode: str, offline: bool) -> dict:
    rows: list[dict] = []

    def add(area: str, item: str, status: str, detail: str = "", needed: bool = False) -> None:
        rows.append({"area": area, "item": item, "status": status, "detail": detail, "needed": needed})

    # In the control workflow the worker runs in another job, which installs
    # the CLI and alone receives the credential. That job reports only whether
    # the secret exists.
    hosted = os.environ.get("ALGORIK_HOSTED_CREDENTIAL")
    for name, args in TOOLS.items():
        if name == "claude" and hosted:
            add("local", name, PENDING, "installed by the job that runs workers")
            continue
        version = probe("cargo" if name == "cargo-nextest" else name, args, root)
        add("local", name, VERIFIED if version else BLOCKED if name in NEEDED else OPTIONAL, version or "not runnable here", name in NEEDED or mode == "unattended" and name in ("claude", "gh"))

    settings = root / ".claude/settings.json"
    try:
        data = json.loads(settings.read_text(encoding="utf-8"))
        hooks = [h["command"] for group in data.get("hooks", {}).values() for g in group for h in g["hooks"] if h.get("type") == "command"]
        add("local", "claude settings", VERIFIED, f"parses; {len(hooks)} hooks, {len(data.get('permissions', {}).get('deny', []))} deny rules", True)
    except (OSError, ValueError, KeyError, TypeError) as error:
        add("local", "claude settings", BLOCKED, str(error), True)

    report = registry.report()
    broken = [f"{r['function']}: {p}" for r in report for p in r["problems"]]
    add("local", "agents and skills", BLOCKED if broken else VERIFIED, "; ".join(broken) or f"{len(report)} functions resolve", True)

    instructions = len((root / "CLAUDE.md").read_text(encoding="utf-8").splitlines())
    add("local", "CLAUDE.md size", VERIFIED if instructions <= 150 else BLOCKED, f"{instructions} lines", True)

    graph = root / "graphify-out/graph.json"
    add("local", "graphify graph", VERIFIED if graph.is_file() else PENDING, f"{graph.stat().st_size >> 20} MB" if graph.is_file() else "built by ./eng graph refresh")

    spec = [p for p in (".specify/scripts/bash/common.sh", ".specify/templates/spec-template.md", ".claude/skills/speckit-specify/SKILL.md") if not (root / p).is_file()]
    add("local", "spec kit", BLOCKED if spec else VERIFIED, f"missing {', '.join(spec)}" if spec else "scripts, blank templates and skills present", True)
    constitution = (root / ".specify/memory/constitution.md").is_file()
    add("activation", "spec kit constitution", VERIFIED if constitution else PENDING, "present" if constitution else "a future bootstrap step: run speckit-constitution before the first specification")

    problems = workflow_problems(root)
    names = sorted(p.stem for p in (root / ".github/workflows").glob("*.yml"))
    add("local", "workflow files", BLOCKED if problems else VERIFIED, "; ".join(problems[:4]) or ", ".join(names), True)
    guarded = [p for p in ("eng", "scripts/eng/policy.json", ".github/workflows/algorik-ci.yml", ".claude/settings.json") if not matches(p, policy.protected_globs())]
    add("local", "protected paths", BLOCKED if guarded else VERIFIED, f"open to workers: {', '.join(guarded)}" if guarded else "workers cannot edit the controller, workflows or settings", True)

    if store:
        service = store.control("continuous")
        add("activation", "continuous service", VERIFIED if service == "active" else PENDING, "not installed" if service == "unset" else service)
        add("activation", "autonomous development", PENDING if store.control("automation") != "running" else VERIFIED, store.control("automation"))
        add("activation", "branch cleanup", PENDING if store.control("cleanup") == "preview" else VERIFIED, store.control("cleanup"))
    add("activation", "live delivery", PENDING, "disabled; the simulation adapter is the only one")

    token = bool(os.environ.get("CLAUDE_CODE_OAUTH_TOKEN")) or hosted == "true"
    add("remote", "unattended Claude credential", PENDING if token else BLOCKED, "present, tested by `./eng models qualify`" if token else "CLAUDE_CODE_OAUTH_TOKEN is not set (from `claude setup-token`)", mode == "unattended")
    models = sorted({r["model"] for r in registry.models["routes"].values() if r["provider"] == "claude"})
    missing = [m for m in models if m not in registry.models.get("qualified", {})]
    add("remote", "model qualification", BLOCKED if missing else VERIFIED, f"no evidence for {', '.join(missing)}" if missing else "every routed model has a dated result", mode == "unattended")
    if store:
        account = capacity.account_state(store, policy)["mode"]
        add("remote", "account capacity", PENDING if account == "unknown" else VERIFIED, f"{account}" + ("; one model call at a time until a reading exists" if account == "unknown" else ""))

    if offline:
        add("remote", "github", PENDING, "not checked (--offline)", mode == "unattended")
    else:
        remote_checks(root, policy, github, add, mode)
    short = [r for r in rows if r["needed"] and r["status"] in (BLOCKED, OPTIONAL) or mode == "unattended" and r["needed"] and r["status"] == PENDING and r["item"] in ("github",)]
    return {"mode": mode, "ready": not short, "blocking": [f"{r['item']}: {r['detail']}" for r in short], "checks": rows}


def remote_checks(root: pathlib.Path, policy: Policy, github, add, mode: str) -> None:
    unattended = mode == "unattended"
    try:
        r = github.repository()
        add("remote", "github", VERIFIED, f"{r['full_name']} #{r['id']}, {'private' if r['private'] else 'PUBLIC'}, default {r['default_branch']}", unattended)
    except (EngError, KeyError) as error:
        add("remote", "github", BLOCKED, str(error)[:200], unattended)
        return
    try:
        Git(root).verify_remote("origin", policy.repository["full_name"], policy.repository["remote_hosts"])
        add("remote", "origin", VERIFIED, "names the policy's repository", unattended)
    except EngError as error:
        # A sandboxed session reaches GitHub through a local git proxy.
        add("remote", "origin", PENDING, f"{error}; publishing is refused from here", False)
    default = policy.repository["default_branch"]
    try:
        on_main = github.call(f"repos/{github.repo}/contents/.github/workflows/algorik-control.yml?ref={default}", allow_missing=True)
        add("remote", "control workflow", VERIFIED if on_main else PENDING, f"on {default}" if on_main else f"dispatch and schedule start only once it is on {default}", unattended)
        if unattended and not on_main:
            add("remote", "unattended trigger", BLOCKED, f"algorik-control.yml is not on {default}", True)
    except EngError as error:
        add("remote", "control workflow", BLOCKED, str(error)[:200], unattended)


def render(result: dict) -> str:
    lines = []
    for area in ("local", "remote", "activation"):
        lines.append(area)
        lines += [f"  {r['status']:<31} {r['item']:<30} {r['detail']}" for r in result["checks"] if r["area"] == area]
    lines.append(f"{result['mode']}: " + ("ready" if result["ready"] else "NOT ready: " + "; ".join(result["blocking"])))
    return "\n".join(lines)



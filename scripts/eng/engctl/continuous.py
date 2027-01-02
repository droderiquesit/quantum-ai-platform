"""Continuous development: installed, watching, held or off.

The schedule in algorik-control.yml wakes the controller whether or not anyone
has a session open. This module answers what that wake may do. Two facts are
kept apart: whether the service is installed and healthy, and whether anyone
authorized product work. Neither implies the other.

`controls.continuous` holds the service's own state:

    (absent)   never installed; a wake does nothing
    setup      the guard: a wake may run the isolated fixture queue only
    active     a wake serves the product queue, under its own holds
    disabled   a wake does nothing and no claim is possible
"""

from __future__ import annotations

import datetime as dt
import hashlib
import json
import os
import pathlib
import re

from . import assignment, capacity, scheduler
from .core import Blocked, Clock, Denied, EngError, Policy, iso, load_json
from .registry import Registry
from .store import Store, dumps

WORKFLOW = "algorik-control.yml"
# GitHub's own identity for a run one of our jobs asked for.
BOT = "github-actions[bot]"
# Longer than the work and publish jobs' limits together, so only a cycle whose
# jobs are all gone can lose it.
LEASE_SECONDS = 100 * 60
# GitHub delays a schedule by hours on a busy day; past this, something is off.
LATE_SECONDS = 13 * 3600


# --- the installation ---------------------------------------------------------


MANAGED = ("eng", f".github/workflows/{WORKFLOW}", "scripts/eng/engctl", "scripts/eng/*.json", "scripts/eng/control.sh", ".claude/skills/algorik-deliver-next")


def digest(root: pathlib.Path) -> str:
    """One name for the controller, its policy, its instruction and its
    trigger. Evidence gathered for one digest says nothing about another."""
    files = [root / "eng", root / f".github/workflows/{WORKFLOW}", *sorted((root / "scripts/eng/engctl").glob("*.py")), *sorted((root / "scripts/eng").glob("*.json")),
             root / "scripts/eng/control.sh", *sorted((root / ".claude/skills/algorik-deliver-next").glob("*"))]
    h = hashlib.sha256()
    for f in files:
        h.update(f"{f.relative_to(root)}\0{hashlib.sha256(f.read_bytes()).hexdigest()}\n".encode())
    return h.hexdigest()[:16]


def record(store: Store) -> dict:
    row = store.control("installation")
    return json.loads(row) if row != "unset" else {}


def problems(root: pathlib.Path, registry: Registry) -> list[str]:
    """What would make this checkout's installation wrong, read only."""
    found = []
    try:
        registry.instruction()
    except EngError as error:
        found.append(str(error))
    found += [f"{r['function']}: {p}" for r in registry.report() for p in r["problems"]]
    drivers = []
    for f in sorted((root / ".github/workflows").glob("*.yml")):
        code = "\n".join(x for x in f.read_text(encoding="utf-8").splitlines() if not x.lstrip().startswith("#"))
        if re.search(r"\./eng (?:cycle (?:due|work)|start)\b", code):
            drivers.append(f.name)
    if drivers != [WORKFLOW]:
        found.append(f"the queue must have one scheduler, {WORKFLOW}; found {', '.join(drivers) or 'none'}")
    if not cron(root):
        found.append(f"{WORKFLOW} has no schedule, so nothing would wake it")
    # A hook that starts work would let opening a chat do what only a trusted
    # control may.
    settings = load_json(root / ".claude/settings.json")
    for event, groups in settings.get("hooks", {}).items():
        for h in (h for g in groups for h in g["hooks"]):
            script = re.search(r"[\w./-]*(?:\.claude/hooks|scripts)/[\w.-]+", h.get("command", ""))
            path = root / script[0].lstrip("/") if script else None
            text = h.get("command", "") + (path.read_text(encoding="utf-8") if path and path.is_file() else "")
            if re.search(r"(?:\./|\bbin/)?\beng\"? (?:start|resume|cycle|objective|continuous)\b|phase-3-Algorik", text):
                found.append(f"the {event} hook can start the engine or replay the installer")
    return found


def _baseline(store: Store) -> dict:
    """What installing must leave alone."""
    def count(sql: str) -> int:
        return store.one(sql)["c"]
    return {"automation": store.control("automation"), "cleanup": store.control("cleanup"),
            "leases": count("select coalesce(sum(generation),0) c from leases"), "attempts": count("select coalesce(sum(attempts),0) c from units"),
            "ledger": count("select count(*) c from ledger"), "objectives": count("select count(*) c from objectives"), "units": count("select count(*) c from units")}


def install(store: Store, actor, policy: Policy, registry: Registry, root: pathlib.Path, commit: str, evidence: dict, unproven=lambda: []) -> dict:
    """Raise the guard, or retire it once the fixture queue proved this exact
    installation. The same command does both, so repeating it is always safe.
    It never touches the automation control: a pause stays a pause."""
    actor.require(policy, "install continuous development")
    wrong = problems(root, registry)
    if wrong:
        raise Blocked("not installed: " + "; ".join(wrong))
    state, now, mine = store.control("continuous"), record(store), digest(root)
    if state == "active":
        return {"continuous": "active", "changed": False, "installed": now, "drift": now.get("digest") != mine}
    if owner := scheduler_held(store):
        raise Blocked(f"{owner} is still in a cycle; its spend would look like setup's own")
    missing = missing_evidence(evidence, mine) or unproven()
    with store.tx():
        if not missing:
            _complete(store, {**now, "revision": commit, "digest": mine}, actor.login)
            return {"continuous": "active", "changed": True, "installed": record(store)}
        if state == "setup" and now.get("digest") == mine:
            return {"continuous": "setup", "changed": False, "waiting_for": missing}
        store.set_control("installation", dumps({"revision": commit, "digest": mine, "started_at": iso(store.clock.now()), "started_by": actor.login, "baseline": now.get("baseline") if state == "setup" else _baseline(store)}), actor.login)
        store.set_control("continuous", "setup", actor.login)
    return {"continuous": "setup", "changed": True, "waiting_for": missing}


def _complete(store: Store, now: dict, by: str) -> None:
    """Retire the guard, and only the guard."""
    # What ran before the guard went up is no business of the guard.
    with store.tx():
        base, after = now.get("baseline") if store.control("continuous") == "setup" else None, _baseline(store)
        if base and any(base[k] != after[k] for k in ("leases", "attempts", "ledger")):
            raise Denied(f"product work ran while setup was in progress ({base} then {after}); the guard stays")
        kept = {k: v for k, v in now.items() if k != "again"}
        store.set_control("installation", dumps({**kept, "completed_at": iso(store.clock.now()), "completed_by": by, "baseline": base or after, "after": after}), by)
        store.set_control("continuous", "active", by)


def disable(store: Store, actor, policy: Policy) -> dict:
    """Turn the scheduling path off. Work in the queue keeps its checkpoints."""
    actor.require(policy, "disable continuous development")
    store.set_control("continuous", "disabled", actor.login)
    return {"continuous": "disabled"}


STEPS = ("recovered", "idle", "picked_up")


def missing_evidence(evidence: dict, mine: str) -> list[str]:
    """What the host has not shown yet. Each step is a run of its
    own, and the last one must be a wake that nobody asked for."""
    steps = evidence.get("steps", {}) if evidence.get("digest") == mine else {}
    out = []
    if not steps.get("interrupted", {}).get("run"):
        out.append("the scheduler starts a fixture worker and it is interrupted after a checkpoint")
    for name, text in zip(STEPS, ("a fresh process recovers it and finishes once", "the queue is idle with no worker started", "a later fixture is picked up by a wake nobody asked for")):
        if not steps.get(name, {}).get("run"):
            out.append(text)
    if not out:
        runs = [steps[n]["run"] for n in ("interrupted", *STEPS)]
        if len(set(runs)) != len(runs):
            out.append("each step in a process of its own")
        if steps["picked_up"]["event"] not in ("schedule", "workflow_run"):
            out.append("a later fixture is picked up by a wake nobody asked for")
    return out


def unconfirmed(evidence: dict, git, github, policy: Policy, final: bool = False) -> list[str]:
    """What GitHub does not confirm. A step's record is the process's own word,
    and a laptop can set the same variables a runner has; the run itself is
    GitHub's. With `final`, only what no later look can change: such a step
    would block the installation for good, so the proof begins again."""
    out = []
    for name, step in evidence.get("steps", {}).items():
        try:
            r = github.run(step["run"])
            same = git.run("diff", "--quiet", r["oid"], "HEAD", "--", *MANAGED, check=False).returncode == 0
        except (EngError, TypeError, ValueError, KeyError) as error:
            if not final:
                out.append(f"GitHub knows no run for {name}: {str(error)[:120]}")
            continue
        if r["path"] != f".github/workflows/{WORKFLOW}" or r["event"] != step["event"] or r["branch"] != policy.repository["default_branch"] or r["conclusion"] != "success" or not same:
            if final and not r["conclusion"]:
                continue
            out.append(f"run {step['run']} does not confirm {name}: {r['event']} of {r['path']} on {r['branch']}, {r['conclusion'] or 'not finished'}" + ("" if same else ", another controller"))
    return out


def prove_again(store: Store, root: pathlib.Path, commit: str) -> bool:
    """An edited controller has not been proven, so the guard goes back up and
    the fixture queue runs again. The person who installed the service asked
    for it to keep running, so the guard comes down by itself afterwards."""
    now, mine = record(store), digest(root)
    if store.control("continuous") != "active" or now.get("digest") == mine:
        return False
    with store.tx():
        store.set_control("installation", dumps({**now, "revision": commit, "digest": mine, "again": True, "started_at": iso(store.clock.now()), "baseline": _baseline(store)}), "scheduler")
        store.set_control("continuous", "setup", "scheduler")
    return True


def finish_again(store: Store, missing: list[str]) -> bool:
    """No spend is compared here as it is at the first installation: a cycle
    from before the edit may still be billed while the guard is up, and
    `claim_unit` refuses a new one."""
    now = record(store)
    if missing or store.control("continuous") != "setup" or not now.get("again"):
        return False
    _complete(store, {**now, "baseline": None}, "scheduler")
    return True


# --- one scheduler at a time ----------------------------------------------------


def take_scheduler(store: Store, owner: str) -> None:
    """Own the next cycle. A second event while one runs is thereby the same
    event. Where the state is shared, writing it back decides a tie."""
    with store.tx():
        if other := scheduler_held(store):
            raise Blocked(f"a cycle is already running: {other}")
        store.set_control("scheduler", dumps({"owner": owner, "until": store.clock.now() + LEASE_SECONDS}), "scheduler")


def scheduler_held(store: Store) -> str | None:
    row = store.control("scheduler")
    held = json.loads(row) if row != "unset" else {}
    return held["owner"] if held.get("until", 0) > store.clock.now() else None


def free_scheduler(store: Store, owner: str) -> bool:
    """Whether there was a lease of this run to give back."""
    with store.tx():
        row = store.control("scheduler")
        if row != "unset" and json.loads(row)["owner"] == owner and json.loads(row)["until"]:
            store.set_control("scheduler", dumps({"owner": owner, "until": 0}), "scheduler")
            return True
    return False


# --- what a wake may do --------------------------------------------------------------


def dormant(store: Store, remote: str | None) -> str | None:
    """Why this wake ends here, or None when the product queue may be read."""
    state = store.control("continuous")
    if state != "active":
        return "continuous development is not installed" if state == "unset" else f"continuous development is {state}"
    if remote in ("paused", "stopped"):
        return f"automation is {remote}"
    if store.control("automation") not in ("running", "draining"):
        return f"automation is {store.control('automation')}"
    return None


def held_by_label(github, policy: Policy, number: int) -> bool:
    """Whether a ticket is on hold. Anyone with triage rights can take a label
    off, so only a trusted person's removal counts; what cannot be read is
    held, and the next wake asks again."""
    try:
        if assignment.HOLD in github.issue(number)["labels"]:
            return True
        who = github.label_removed_by(number, assignment.HOLD)
    except EngError:
        return True
    return who is not None and who not in policy.data["trusted_actors"]


def read_holds(store: Store, policy: Policy, github) -> None:
    """Record which tickets are held. It covers work waiting for its review or
    its pull request too, and `claim_unit` refuses what is on the list."""
    held = [u["id"] for u in store.all("select u.id, u.issue from units u join objectives o on o.id=u.objective_id where u.issue is not null "
                                       "and (u.state='Ready' and o.status='active' or u.state='Review' or u.state='Validation' and u.pr is null) order by u.id") if held_by_label(github, policy, u["issue"])]
    if held != scheduler.on_hold(store):
        store.set_control("held_units", dumps(held), "scheduler")


def ready(store: Store, policy: Policy) -> tuple[list[str], str]:
    """What a worker could take up now, and why nothing when it is nothing. A
    runner is started for nothing if this says yes too easily."""
    units = scheduler.waiting(store)
    if not units:
        held = scheduler.on_hold(store)
        return [], f"{len(held)} on hold by label" if held else "no eligible work"
    busy = store.one(f"select count(*) c from units where state in ({','.join('?' * len(scheduler.ACTIVE))})", *scheduler.ACTIVE)["c"]
    why = ""
    out = []
    for u in units:
        if u["state"] == "Ready" and busy >= policy.limits["issues_in_progress"]:
            fits, limit = False, f"a merge: {busy} tickets are in progress, the limit"
        elif u["state"] == "Ready":
            room = scheduler.slots(store, policy, 1, 0, 0, False, "next", u["objective_id"], 1)
            fits, limit = room["slots"] > 0, f"{room['binding']} (account {room['account']})"
        elif u["state"] == "Review":
            free = min(d["verification"] for d in capacity.Budget(store, policy).dimensions("next", u["objective_id"]).values())
            account = capacity.account_state(store, policy)["mode"]
            fits, limit = account != "exhausted" and free >= policy.limits["review_tokens"], f"review allowance (account {account})"
        else:
            fits, limit = True, ""  # reviewed already; publishing calls no model
        out += [u["id"]] if fits else []
        why = why or limit
    return (out, f"{len(out)} ready") if out else ([], f"{len(units)} waiting on {why}")


def settle_drain(store: Store) -> bool:
    """A drain with nothing left in flight has become a pause."""
    with store.tx():
        busy = store.one("select 1 from units u join objectives o on o.id=u.objective_id where o.status='active' and u.state in ('In Progress','Review','Validation')")
        if store.control("automation") != "draining" or busy:
            return False
        store.set_control("automation", "paused", "drain finished")
    return True


def wake_allowed(policy: Policy, event: str, actor: str, trigger: str) -> None:
    """A wake carries no authority, so our own follow-up may send one. Anybody
    else who presses the button must be someone who may run the engine."""
    if event == "workflow_dispatch" and not (actor == trigger and actor in [BOT, *policy.data["trusted_actors"]]):
        raise Denied(f"{actor or 'nobody'} may not wake the engine")


# --- status -----------------------------------------------------------------------------


def cron(root: pathlib.Path) -> str | None:
    m = re.search(r'^\s*- cron: "([^"]+)"', (root / f".github/workflows/{WORKFLOW}").read_text(encoding="utf-8"), re.M)
    return m[1] if m else None


def next_wake(expression: str, now: float) -> float:
    """The next time a daily-or-faster cron line comes up, in UTC."""
    minute, hour, *rest = expression.split()
    if rest != ["*", "*", "*"]:
        raise Blocked(f"cannot read the schedule {expression!r}")

    def hits(field: str, value: int) -> bool:
        return any(part == "*" or part.startswith("*/") and value % int(part[2:]) == 0 or part.isdigit() and int(part) == value for part in field.split(","))

    at = dt.datetime.fromtimestamp(now, dt.timezone.utc).replace(second=0, microsecond=0)
    for _ in range(2 * 24 * 60):
        at += dt.timedelta(minutes=1)
        if hits(minute, at.minute) and hits(hour, at.hour):
            return at.timestamp()
    raise Blocked(f"the schedule {expression!r} never comes up")


def health(github, now: float) -> dict:
    """GitHub's record of the wakes, not ours: a scheduler that died cannot
    report that it did."""
    try:
        seen = github.runs(WORKFLOW)
    except EngError as error:
        return {"state": "unknown", "detail": str(error)[:160], "last_wake": None}
    own = [r for r in seen["runs"] if r["event"] in ("schedule", "workflow_run") or r["actor"] == BOT]
    scans = [r for r in own if r["event"] == "schedule"]
    last, scan = (own or [None])[0], (scans or [None])[0]
    age = now - dt.datetime.fromisoformat(scan["at"].replace("Z", "+00:00")).timestamp() if scan else None
    if seen["state"] != "active":
        # GitHub turns schedules off in a public repository after 60 quiet days.
        state, detail = "off", f"GitHub reports the workflow as {seen['state']}; enable it under Actions"
    elif age is None or age > LATE_SECONDS:
        state, detail = "late", "no scheduled wake in the last 13 hours"
    elif scan["conclusion"] not in ("success", None):
        state, detail = "failing", f"the last scheduled wake ended as {scan['conclusion']}: {scan['url']}"
    else:
        state, detail = "healthy", "the schedule is running"
    return {"state": state, "detail": detail, "last_wake": last, "last_scan": scan}


def status(store: Store, policy: Policy, root: pathlib.Path, github, remote: str | None, evidence: dict, wrong: list[str]) -> dict:
    now, mine, installed = store.clock.now(), digest(root), record(store)
    state = store.control("continuous")
    why = dormant(store, remote) or ("; ".join(wrong) or None)
    active = store.all("select id, title, scope from objectives where status='active' order by created_at")
    line = cron(root)
    try:
        wake = iso(next_wake(line, now)) if line else None
    except Blocked:
        wake = None
    return {
        "service": {"unset": "not installed", "setup": "pending setup", "disabled": "disabled"}.get(state) or ("held" if why else "watching"),
        "why": why,
        "installation": {k: installed.get(k) for k in ("revision", "digest", "completed_at", "completed_by")} | {"matches_this_checkout": installed.get("digest") == mine},
        "scheduler": {**health(github, now), "schedule": line, "next_wake": wake, "cycle_owner": scheduler_held(store)},
        "dispatch": {"automation": store.control("automation"), "stop_switch": remote or "not set"},
        "product_intake": {"authorized": bool(active), "objectives": active},
        "workers": [{"unit": x["unit_id"], "until": iso(x["expires_at"]), "expired": x["expires_at"] <= now} for x in store.all("select * from leases where active=1 order by unit_id")],
        "waits": [{"unit": u["id"], "state": u["state"], "for": (u["blocker"] or u["next_action"])[:160], "wake_at": iso(u["wake_at"])}
                  for u in store.all("select u.* from units u join objectives o on o.id=u.objective_id where o.status='active' and u.state in ('Blocked','Validation') order by u.id limit 10")],
        "recovery": {"unfinished_writes": store.one("select count(*) c from journal where status='intended'")["c"],
                     "expired_leases": store.one("select count(*) c from leases where active=1 and expires_at<=?", now)["c"]},
        "failures": [{"unit": f["unit_id"], "count": f["count"], "last": f["last"][:160], "at": iso(f["at"])} for f in store.all("select * from failures order by at desc limit 3")],
        "verification": {"waiting_for": [] if state == "active" else missing_evidence(evidence, mine), "steps": evidence.get("steps", {})},
    }


def render(s: dict) -> str:
    sched, inst, intake = s["scheduler"], s["installation"], s["product_intake"]
    last = sched.get("last_wake")
    lines = [f"service: {s['service']}" + (f" ({s['why']})" if s["why"] else ""),
             f"product work authorized: {', '.join(o['id'] for o in intake['objectives']) if intake['authorized'] else 'no'}",
             f"scheduler: {sched['state']}, {sched['detail']}",
             f"last wake: {last['at']} by {last['event']}, {last['conclusion'] or last['status']}" if last else "last wake: none seen",
             f"next scan: {sched['next_wake']} or later ({sched['schedule']} UTC; GitHub may be hours late)",
             f"dispatch: {s['dispatch']['automation']}, stop switch {s['dispatch']['stop_switch']}" + (f", cycle {sched['cycle_owner']}" if sched["cycle_owner"] else ""),
             f"installed: {(inst['revision'] or 'never')[:12]}" + ("" if inst["matches_this_checkout"] or not inst["revision"] else " (the controller changed since)"),
             f"workers: {len(s['workers'])} | waiting: {len(s['waits'])} | unfinished writes: {s['recovery']['unfinished_writes']}"]
    lines += [f"waiting: {w['unit']} {w['for']}" for w in s["waits"]]
    lines += [f"failed {f['count']}x: {f['unit']} {f['last']}" for f in s["failures"]]
    lines += [f"not proven yet: {m}" for m in s["verification"]["waiting_for"]]
    return "\n".join(lines)


def run_identity() -> dict:
    """Which process this is, as GitHub names it."""
    hosted = os.environ.get("GITHUB_ACTIONS") == "true"
    return {"run": os.environ.get("GITHUB_RUN_ID") if hosted else None, "event": os.environ.get("GITHUB_EVENT_NAME", "local") if hosted else "local",
            "actor": os.environ.get("GITHUB_ACTOR", "") if hosted else "local", "at": iso(Clock().now())}

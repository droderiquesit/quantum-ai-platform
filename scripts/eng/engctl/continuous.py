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

from . import assignment, backlog, capacity, scheduler
from .core import Blocked, Clock, Denied, EngError, Policy, iso, load_json
from .registry import Registry
from .states import move
from .store import Store, dumps

WORKFLOW = "algorik-control.yml"
# GitHub's own identity for a run one of our jobs asked for.
BOT = "github-actions[bot]"
# Longer than the limits of the jobs of one cycle together and two hours of
# waiting for machines, so only a cycle whose jobs are all gone can lose it.
LEASE_SECONDS = (175 + 60 + 15 + 120) * 60
# How many tickets a wake asks GitHub about before it has one to start and
# knows whether there is another.
LOOK_AHEAD = 3
# GitHub delays a schedule by hours on a busy day; past this, something is off.
LATE_SECONDS = 13 * 3600


# --- the installation ---------------------------------------------------------


MANAGED = ("eng", f".github/workflows/{WORKFLOW}", "scripts/eng/engctl", "scripts/eng/*.json", "scripts/eng/control.sh", "scripts/eng/lanes.sh", ".claude/skills/algorik-deliver-next")


def digest(root: pathlib.Path) -> str:
    """One name for the controller, its policy, its instruction and its
    trigger. Evidence gathered for one digest says nothing about another."""
    files = [root / "eng", root / f".github/workflows/{WORKFLOW}", *sorted((root / "scripts/eng/engctl").glob("*.py")), *sorted((root / "scripts/eng").glob("*.json")),
             root / "scripts/eng/control.sh", root / "scripts/eng/lanes.sh", *sorted((root / ".claude/skills/algorik-deliver-next").glob("*"))]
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


def missing_evidence(evidence: dict, mine: str, renewed: bool = False) -> list[str]:
    """What the host has not shown yet. Each step is a run of its
    own, and the last one must be a wake that nobody asked for. With `renewed`
    the engine's own wake counts, and `unconfirmed` asks GitHub whose it was."""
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
        if steps["picked_up"]["event"] not in ("schedule", "workflow_run") and not (renewed and steps["picked_up"].get("own")):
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
        elif step.get("own") and r["actor"] != BOT:
            out.append(f"run {step['run']} does not confirm {name}: {r['actor']} asked for it")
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
    store.set_control("stuck", "0", "scheduler")
    scheduler.reopen(store)
    return True


# --- one ticket to a run, many runs at a time -------------------------------------


def cycles(store: Store) -> dict[str, dict]:
    """The runs at work now and the ticket each was given. A run that died
    keeps its ticket until its lease ends."""
    row = store.control("scheduler")
    held = json.loads(row) if row != "unset" else {}
    return {owner: c for owner, c in held.items() if isinstance(c, dict) and c["until"] > store.clock.now()}


def lapsed(store: Store) -> list[str]:
    """Runs that never came back. Their tickets are free again, and what they
    spent is unknown, which the caller charges."""
    row = store.control("scheduler")
    gone = sorted(set(json.loads(row) if row != "unset" else {}) - set(cycles(store)))
    if gone:
        store.set_control("scheduler", dumps(cycles(store)), "scheduler")
    return gone


def machine(owner: str) -> str:
    """The run a lane belongs to: `run-7.2` shares a machine with `run-7`."""
    return owner.split(".")[0]


def take_ticket(store: Store, owner: str, unit: str, outside: list[str] = ()) -> None:
    """Give one run one ticket. A second event while it is worked on finds it
    taken. Where the state is shared, writing it back decides a tie."""
    with store.tx():
        held = cycles(store)
        if owner in held or any(c["unit"] == unit for c in held.values()):
            raise Blocked(f"{unit} or {owner} is already at work")
        store.set_control("scheduler", dumps({**held, owner: {"unit": unit, "outside": list(outside), "until": store.clock.now() + LEASE_SECONDS}}), "scheduler")


def scheduler_held(store: Store) -> str | None:
    return ", ".join(sorted(cycles(store))) or None


def free_scheduler(store: Store, owner: str) -> bool:
    """Whether there was a ticket of this run to give back."""
    with store.tx():
        held = cycles(store)
        if held.pop(owner, None) is None:
            return False
        store.set_control("scheduler", dumps(held), "scheduler")
    return True


def refused(store: Store, policy: Policy, unit: str | None, why: str) -> bool:
    """A cycle handed over something it may not. Its ticket is put aside for a
    day and the others go on; several in one day are no accident, so then
    everything pauses for a person. Returns whether it paused."""
    now = store.clock.now()
    with store.tx():
        row = store.control("refused_cycles")
        recent = [t for t in (json.loads(row) if row != "unset" else []) if now - t < capacity.DAY] + [now]
        store.set_control("refused_cycles", dumps(recent), "scheduler")
        found = store.one("select * from units where id=?", unit) if unit else None
        if found and found["state"] not in ("Blocked", "Done"):
            move(store, unit, "Blocked", "reconciler", {"reason": f"its cycle was refused: {why[:300]}", "wake_condition": "a day has passed", "wake_at": now + capacity.DAY}, found["version"])
        over = len(recent) >= policy.limits["refused_cycles_a_day"]
        if over:
            store.set_control("automation", "paused", f"{len(recent)} cycles were refused in a day")
    return over


def lost(store: Store, unit: str | None, why: str) -> None:
    """A machine died with a ticket on it. The ticket goes again soon, and
    after a second time within a day it waits for the next day: it may be what
    kills them. Many in a row pause everything through `note_end`."""
    now = store.clock.now()
    with store.tx():
        found = store.one("select * from units where id=?", unit) if unit else None
        if found and found["state"] not in ("Blocked", "Done"):
            again = store.one("select 1 from transitions where unit_id=? and dst='Blocked' and at>? and instr(evidence, ?)", unit, now - capacity.DAY, why)
            move(store, unit, "Blocked", "reconciler", {"reason": why, "wake_condition": "a new machine", "wake_at": now + (capacity.DAY if again else 600)}, found["version"])


def note_end(store: Store, policy: Policy, moved: bool) -> int:
    """How many tickets in a row ended with nothing to show. One says something
    about that ticket; many say that the engine or its runner is broken, and
    every further one would spend the plan on the same fault."""
    with store.tx():
        last = store.control("stuck")
        count = 0 if moved else (int(last) if last != "unset" else 0) + 1
        if str(count) != last:
            store.set_control("stuck", str(count), "scheduler")
        if count >= policy.limits["stuck_then_pause"]:
            store.set_control("automation", "paused", f"{count} tickets in a row ended with nothing to show")
            store.set_control("stuck", "0", "scheduler")
    return count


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


def held_by_label(github, policy: Policy, number: int, since: float | None = None) -> bool:
    """Whether a ticket is on hold. Anyone with triage rights can take a label
    off, so only a trusted person's removal counts, and ours; what cannot be
    read is held, and the next wake asks again. Every planned ticket was given
    the label to wait for the owner's start, so a label older than `since`, the
    start itself, no longer holds."""
    try:
        if assignment.HOLD in github.issue(number)["labels"]:
            put = github.label_set_at(number, assignment.HOLD) if since is not None else None
            return put is None or put > since
        who = github.label_removed_by(number, assignment.HOLD)
    except EngError:
        return True
    return who is not None and who not in [BOT, *policy.data["trusted_actors"]]


def on_hold_now(store: Store, policy: Policy, github, unit: dict) -> bool:
    began = backlog.authorized(store) if unit["objective_id"] == backlog.ID else None
    return unit["issue"] is not None and held_by_label(github, policy, unit["issue"], began and began["at"])


def read_holds(store: Store, policy: Policy, github) -> list[dict]:
    """The next tickets nobody holds, in order. It asks GitHub until it has
    enough and not about the whole backlog: the hourly allowance of requests
    would not last. `claim_unit` refuses what it found held."""
    free, held = [], []
    units, _ = available(store, [u for u in scheduler.waiting(store, holds=False)])
    for u in units:
        if len(free) == LOOK_AHEAD:
            break
        (held if on_hold_now(store, policy, github, u) else free).append(u)
    names = sorted(u["id"] for u in held)
    if names != scheduler.on_hold(store):
        store.set_control("held_units", dumps(names), "scheduler")
    return free


def available(store: Store, units: list[dict]) -> tuple[list[dict], str]:
    """Without what is on a machine already, and what would touch the files of
    a ticket in work or of a pull request that has not landed."""
    taken = {c["unit"] for c in cycles(store).values()}
    busy = scheduler.occupied(store, sorted(taken))
    out, why = [], ""
    for u in units:
        if u["id"] in taken:
            why = why or f"{u['id']}, already at work"
        elif u["id"].startswith(scheduler.REPAIR):
            out.append(u)  # what it would wait for waits for it
        elif other := scheduler.clash(scheduler.footprint(store, u["id"]), {k: v for k, v in busy.items() if k != u["id"]}):
            why = why or f"{other}, which changes the same files as {u['id']}"
        else:
            out.append(u)
    return out, why


def places(store: Store, policy: Policy, owner: str = "") -> tuple[int, str]:
    """How many more tickets may be worked on at once, by what the Claude
    account reports. None on another machine once all are in use; `owner` is a
    run that may have one already."""
    account, held = capacity.account_state(store, policy)["mode"], cycles(store)
    used = {machine(o) for o in held}
    full = len(used) >= policy.limits["machines"] and owner not in used
    return 0 if full else policy.data["tickets_by_account"][account] - len(held), account


def ready(store: Store, policy: Policy, free: list[dict] | None = None, owner: str = "") -> tuple[list[str], str]:
    """What a worker could take up now, and why nothing when it is nothing. A
    runner is started for nothing if this says yes too easily. `free` are the
    tickets whose holds were just read, and `owner` the run that asks."""
    queued = scheduler.waiting(store)
    if not queued:
        held = scheduler.on_hold(store)
        return [], f"{len(held)} on hold by label" if held else "no eligible work"
    units, blocked_by = available(store, queued) if free is None else (free, available(store, queued)[1])
    if not units:
        return [], f"{len(queued)} waiting on {blocked_by}" if blocked_by else f"{len(scheduler.on_hold(store))} on hold by label"
    room, mode = places(store, policy, owner)
    active = {u["id"] for u in store.all(f"select id from units where state in ({','.join('?' * len(scheduler.ACTIVE))})", *scheduler.ACTIVE)}
    busy = len(active | {c["unit"] for c in cycles(store).values()})
    why = ""
    out = []
    for u in units:
        if room < 1 and u["state"] != "Validation":
            why = why or f"a free machine: {len(cycles(store))} tickets are in work (account {mode})"
            continue
        if u["state"] == "Ready" and store.control("trunk").startswith("broken") and not u["id"].startswith(scheduler.REPAIR):
            fits, limit = False, "the repair of the integration branch"
        elif u["state"] == "Ready" and busy >= policy.limits["issues_in_progress"] and not u["id"].startswith(scheduler.REPAIR):
            fits, limit = False, f"a merge: {busy} tickets are in progress, the limit"
        elif u["state"] == "Ready":
            slot = scheduler.slots(store, policy, 1, 0, 0, False, "next", u["objective_id"], 1)
            fits, limit = slot["slots"] > 0, f"{slot['binding']} (account {slot['account']})"
        elif u["state"] == "Review":
            left = min(d["verification"] for d in capacity.Budget(store, policy).dimensions("next", u["objective_id"]).values())
            account = capacity.account_state(store, policy)["mode"]
            fits, limit = account != "exhausted" and left >= policy.limits["review_tokens"], f"review allowance (account {account})"
        else:
            fits, limit = True, ""  # reviewed already; publishing calls no model
        out += [u["id"]] if fits else []
        why = why or limit
    return (out, f"{len(out)} ready") if out else ([], f"{len(queued)} waiting on {why}")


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
        "verification": {"waiting_for": [] if state == "active" else missing_evidence(evidence, mine, bool(record(store).get("again"))), "steps": evidence.get("steps", {})},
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

"""Who works on what, and whether two at once is worth it.

Deterministic throughout. An empty queue, a cycle or a full budget is found
without a model call.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import socket
import uuid

from . import capacity
from .core import Blocked, Denied, Invalid, Policy, Stale, matches, norm_scope, scope_prefix, scopes_collide
from .states import ACTIVE, move
from .store import Store, dumps

# A ticket the engine gives itself when its merges broke the integration branch.
REPAIR = "repair-"
RISKS = ("Low", "Standard", "High", "Restricted")
KINDS = ("feat", "fix", "refactor", "test", "perf", "docs", "infra", "chore")
ACCEPTANCE_ID = re.compile(r"^[A-Z][A-Z0-9-]{0,31}$")


def host_id() -> str:
    """This machine. GitHub's carry the name of their image, so many share one:
    a reviewer that took the writer's machine for its own looked there for the
    first finished ticket's files and gave it up. On a runner the job counts."""
    job = [os.environ[k] for k in ("GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "GITHUB_JOB") if os.environ.get(k)]
    return os.environ.get("ALGORIK_ENG_HOST") or "-".join([socket.gethostname(), *job])


def slugify(text: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")[:40].strip("-")
    return slug or "work"


# --- cycles ---------------------------------------------------------------------


def find_cycle(edges: dict[str, list[str]]) -> list[str] | None:
    """The nodes of one dependency cycle, in order, or None."""
    done: set[str] = set()
    for root in sorted(edges):
        path: list[str] = []
        stack = [(root, iter(sorted(edges.get(root, []))))]
        if root in done:
            continue
        path.append(root)
        while stack:
            node, children = stack[-1]
            nxt = next(children, None)
            if nxt is None:
                stack.pop()
                done.add(path.pop())
            elif nxt in path:
                return path[path.index(nxt):] + [nxt]
            elif nxt not in done and nxt in edges:
                path.append(nxt)
                stack.append((nxt, iter(sorted(edges[nxt]))))
    return None


def cyclic_nodes(edges: dict[str, list[str]]) -> dict[str, list[str]]:
    """Every node on a cycle, with the cycle that holds it."""
    found: dict[str, list[str]] = {}
    left = {k: list(v) for k, v in edges.items()}
    while cycle := find_cycle(left):
        for node in cycle:
            found.setdefault(node, cycle)
        for node in set(cycle):
            left.pop(node, None)
    return found


# --- enrolling work ---------------------------------------------------------------


def protected_scope(policy: Policy, scope: str) -> bool:
    """Whether a scope names a protected file or sits inside a protected
    directory. A broad scope that merely contains one is admitted here; the
    integrator refuses the protected file in the resulting diff."""
    globs = policy.protected_globs()
    prefix = scope_prefix(scope)
    return matches(scope, globs) or bool(prefix) and matches(f"{prefix}/x", globs)


def validate_parts(policy: Policy, parts: list[dict], scope: str) -> list[dict]:
    """Normalize a plan's parts, refusing one that no worker may run."""
    if not parts:
        raise Invalid("a unit needs at least one part")
    ids = [p.get("id") for p in parts]
    if len(set(ids)) != len(ids) or not all(isinstance(i, str) and re.fullmatch(r"[a-z0-9][a-z0-9-]{0,30}", i) for i in ids):
        raise Invalid("part ids must be unique lowercase slugs")
    out = []
    for p in parts:
        paths = sorted({norm_scope(x) for x in p.get("paths", [])})
        if not paths:
            raise Invalid(f"part {p['id']} declares no paths")
        for path in paths:
            if protected_scope(policy, path):
                raise Denied(f"part {p['id']}: {path} is protected; a person changes it")
            allowed = policy.data["docs_scopes"].get(scope)
            if allowed and not any(matches(path, [g]) or path == g for g in allowed):
                raise Denied(f"part {p['id']}: a {scope} objective may write only {', '.join(allowed)}")
        unknown = set(p.get("depends", [])) - set(ids)
        if unknown:
            raise Invalid(f"part {p['id']} depends on unknown {sorted(unknown)}")
        out.append({"id": p["id"], "function": p.get("function") or "implementer-backend", "objective": str(p.get("objective") or ""),
                    "paths": paths, "depends": sorted(p.get("depends", [])), "minutes": float(p.get("minutes", 10)),
                    "resources": sorted(set(policy.shared_assets(paths)) | {str(r) for r in p.get("resources", [])})})
    cycle = find_cycle({p["id"]: p["depends"] for p in out})
    if cycle:
        raise Invalid("part dependency cycle: " + " -> ".join(cycle))
    return out


def enroll(store: Store, policy: Policy, objective_id: str, spec: dict, scope: str) -> str:
    """Add one independently mergeable unit. The same unit twice is one unit."""
    kind = spec.get("kind", "feat")
    if kind not in KINDS:
        raise Invalid(f"kind must be one of {', '.join(KINDS)}")
    risk = spec.get("risk", "Standard")
    if risk not in RISKS:
        raise Invalid(f"risk must be one of {', '.join(RISKS)}")
    priority = spec.get("priority", 2)
    if priority not in (0, 1, 2, 3):
        raise Invalid("priority must be 0 (critical) to 3 (low)")
    acceptance = list(spec.get("acceptance", []))
    if len(set(acceptance)) != len(acceptance) or not all(isinstance(a, str) and ACCEPTANCE_ID.match(a) for a in acceptance):
        raise Invalid("acceptance must be unique stable IDs such as A1")
    issue = spec.get("issue")
    if issue is not None and (not isinstance(issue, int) or issue <= 0):
        raise Invalid("issue must be a positive number")
    title = str(spec.get("title", "")).strip()
    if not title:
        raise Invalid("a unit needs a title")
    parts = validate_parts(policy, spec.get("parts", []), scope)
    unit_id = str(spec.get("id") or (f"i{issue}" if issue else "u-" + hashlib.sha256(f"{objective_id}{title}".encode()).hexdigest()[:8]))
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9-]{0,40}", unit_id):
        raise Invalid(f"unit id {unit_id!r} is not a slug")
    risk = policy.risk_floor(risk, [x for p in parts for x in p["paths"]])
    with store.tx() as db:
        if store.one("select id from units where id=?", unit_id):
            return unit_id
        run_id = hashlib.sha256(f"{objective_id}:{unit_id}:{uuid.uuid4()}".encode()).hexdigest()[:8]
        db.execute(
            "insert into units values(?,?,?,?,?,?,?,'Backlog',1,?,?,?,?,'[]',?,?,null,null,null,null,0,0,null,null,null,null,null,null,?,?)",
            (unit_id, objective_id, issue, title, kind, slugify(title), run_id, priority, risk, dumps(sorted(spec.get("depends", []))),
             dumps(acceptance), store.clock.now(), spec.get("spec_revision"), store.clock.now(), "elaborate"))
        for p in parts:
            db.execute("insert into parts values(?,?,?,?,?,?,?,'pending',0,null,null,null,null,?)",
                       (unit_id, p["id"], p["function"], p["objective"], dumps(p["paths"]), dumps(p["resources"]), dumps(p["depends"]), p["minutes"]))
    return unit_id


def replan(store: Store, policy: Policy, unit_id: str, spec: dict, scope: str) -> bool:
    """Give a ticket the text its specification has now while nothing is
    written for it, a try that left nothing included. Without this one edit of
    a shared spec.md would stop every ticket under it."""
    parts = validate_parts(policy, spec["parts"], scope)
    with store.tx() as db:
        unit = store.one("select * from units where id=?", unit_id)
        # The paths can change without the text: a crate that exists by now no
        # longer needs the workspace manifest, which only one ticket can hold.
        same = unit["spec_revision"] == spec["spec_revision"] and [(p["id"], p["paths"]) for p in unit_parts(store, unit_id)] == sorted((p["id"], p["paths"]) for p in parts)
        if unit["state"] != "Ready" or unit["head_oid"] != unit["base_oid"] or same:
            return False
        db.execute("update units set title=?, risk=?, depends=?, acceptance=?, spec_revision=? where id=?",
                   (spec["title"], policy.risk_floor(spec["risk"], [x for p in parts for x in p["paths"]]), dumps(sorted(spec["depends"])), dumps(spec["acceptance"]), spec["spec_revision"], unit_id))
        db.execute("delete from parts where unit_id=?", (unit_id,))
        for p in parts:
            db.execute("insert into parts values(?,?,?,?,?,?,?,'pending',0,null,null,null,null,?)",
                       (unit_id, p["id"], p["function"], p["objective"], dumps(p["paths"]), dumps(p["resources"]), dumps(p["depends"]), p["minutes"]))
    return True


def occupied(store: Store, running: list[str]) -> dict[str, tuple[set[str], set[str]]]:
    """The paths and shared assets of every ticket in work: on a machine now,
    or open as a pull request that has not landed, sent back or not."""
    units = {u["id"] for u in store.all(f"select id from units where state in ({','.join('?' * len(ACTIVE))}) or pr is not null and state!='Done' and coalesce(blocker, '') not like '%closed without a merge%'", *ACTIVE)} | set(running)
    return {u: footprint(store, u) for u in sorted(units)}


def footprint(store: Store, unit_id: str) -> tuple[set[str], set[str]]:
    parts = unit_parts(store, unit_id)
    return {x for p in parts for x in p["paths"]}, {x for p in parts for x in p["resources"]}


def clash(mine: tuple[set[str], set[str]], others: dict[str, tuple[set[str], set[str]]]) -> str | None:
    """The ticket this one must wait for, or None."""
    return next((u for u, (paths, assets) in others.items() if mine[1] & assets or any(scopes_collide(a, b) for a in mine[0] for b in paths)), None)


def promote(store: Store, unit_id: str, authority: str) -> dict:
    """Walk a fully specified unit to Ready, each step with its evidence. An
    incomplete one stops at the first state it cannot leave."""
    unit = store.one("select * from units where id=?", unit_id)
    objective = store.one("select * from objectives where id=?", unit["objective_id"])
    parts = store.all("select * from parts where unit_id=?", unit_id)
    if unit["state"] == "Backlog":
        unit = move(store, unit_id, "Requirements", "intake", {"objective": objective["id"], "authority": authority}, unit["version"])
    acceptance = json.loads(unit["acceptance"])
    if unit["state"] == "Requirements" and acceptance:
        evidence = {"acceptance": acceptance, "scope": [json.loads(p["paths"]) for p in parts], "tests": "acceptance IDs bound to parts"}
        if unit["spec_revision"]:
            unit = move(store, unit_id, "Specification", "intake", {"outcome": unit["title"], "acceptance": acceptance, "risk": unit["risk"]}, unit["version"])
        elif unit["risk"] in ("Low", "Standard"):
            unit = move(store, unit_id, "Ready", "intake", {**evidence, "skip_reason": f"{unit['risk']} risk with a bounded acceptance contract"}, unit["version"])
        if unit["state"] == "Specification":
            unit = move(store, unit_id, "Ready", "intake", evidence, unit["version"])
    return unit


# --- selection ----------------------------------------------------------------------


def _edges(store: Store) -> dict[str, list[str]]:
    return {u["id"]: json.loads(u["depends"]) for u in store.all("select id, depends from units")}


def reconcile_blocks(store: Store) -> list[dict]:
    """Block units on a dependency cycle, naming its edges; wake units whose
    timed condition has come. Everything else keeps moving."""
    out = []
    cycles = cyclic_nodes(_edges(store))
    now = store.clock.now()
    for u in store.all("select * from units where state='Ready' order by id"):
        if u["id"] in cycles:
            out.append(move(store, u["id"], "Blocked", "scheduler",
                            {"reason": "dependency cycle: " + " -> ".join(cycles[u["id"]]), "wake_condition": "a dependency edge is removed"}, u["version"]))
    for u in store.all("select * from units where state='Blocked' order by id"):
        if u["id"] in cycles:
            continue
        if (u["blocker"] or "").startswith("dependency cycle"):
            out.append(move(store, u["id"], "Ready", "scheduler", {"wake": "cycle removed"}, u["version"]))
        elif u["wake_at"] is not None and now >= u["wake_at"]:
            out.append(move(store, u["id"], "Ready", "scheduler", {"wake": "retry time reached"}, u["version"]))
    return out


def eligible(store: Store) -> list[dict]:
    """Ready, authorized, unblocked units: priority, then what unlocks the most
    work, then age, then a stable id. Age lifts priority one step per day
    waited, so low priority is late and not never."""
    edges = _edges(store)
    cycles = cyclic_nodes(edges)
    units = {u["id"]: u for u in store.all("select u.*, o.status ostatus from units u join objectives o on o.id=u.objective_id")}
    dependents = {k: 0 for k in edges}
    for node in edges:
        seen, todo = set(), list(edges[node])
        while todo:
            dep = todo.pop()
            if dep not in seen and dep in edges:
                seen.add(dep)
                dependents[dep] += 1
                todo += edges[dep]
    now = store.clock.now()
    ready = []
    for u in units.values():
        if u["state"] != "Ready" or u["ostatus"] != "active" or u["id"] in cycles:
            continue
        if any(units.get(d, {}).get("state") != "Done" for d in edges[u["id"]]):
            continue
        aged = max(0, u["priority"] - int((now - u["created_at"]) // 86_400))
        # Aging never outranks an authorized incident.
        rank = 0 if u["priority"] == 0 else max(1, aged)
        ready.append(((rank, -dependents[u["id"]], u["created_at"], u["issue"] or 0, u["id"]), u))
    return [u for _, u in sorted(ready, key=lambda x: x[0])]


def waiting(store: Store, holds: bool = True) -> list[dict]:
    """What a cycle could take up now: work stopped at or after its review,
    then what is Ready. Draining finishes the first and starts none of the
    second."""
    held = on_hold(store) if holds else []
    resumable = store.all("select u.* from units u join objectives o on o.id=u.objective_id where o.status='active' and "
                          "(u.state='Review' or (u.state='Validation' and u.pr is null)) order by u.priority, u.id")
    return [u for u in resumable + (eligible(store) if store.control("automation") == "running" else []) if u["id"] not in held]


def on_hold(store: Store) -> list[str]:
    """Units a person holds by a label on their ticket, as last read."""
    row = store.control("held_units")
    return json.loads(row) if row != "unset" else []


# --- leases and claims ------------------------------------------------------------------


def claim_unit(store: Store, policy: Policy, unit_id: str, owner: str) -> int:
    """Take a unit's lease or refuse. The generation only ever rises."""
    with store.tx() as db:
        mode, unit = store.control("automation"), store.one("select * from units where id=?", unit_id)
        # Work already past review, or reviewed and not yet published, is picked
        # up where it stopped; everything else starts from Ready.
        resuming = bool(unit) and (unit["state"] == "Review" or unit["state"] == "Validation" and not unit["pr"])
        # The setup guard and a disabled service refuse here, where every path
        # to a worker passes, so no event, restart or command gets round them.
        if store.control("continuous") in ("setup", "disabled"):
            raise Denied(f"continuous development is {store.control('continuous')}; nothing may be claimed")
        if unit_id in on_hold(store):
            raise Denied(f"{unit_id} is on hold by the label on its ticket")
        if mode != "running" and not (mode == "draining" and resuming):
            raise Denied(f"automation is {mode}; nothing may be claimed")
        if not unit or not (unit["state"] == "Ready" or resuming):
            raise Blocked(f"{unit_id} is not Ready")
        now = store.clock.now()
        lease = store.one("select * from leases where unit_id=?", unit_id)
        if lease and lease["active"] and lease["expires_at"] > now:
            raise Blocked(f"{unit_id} is held by another worker until its lease expires")
        active = store.one(f"select count(*) c from units where state in ({','.join('?' * len(ACTIVE))})", *ACTIVE)["c"]
        # The others may all be waiting for the repair.
        if not resuming and active >= policy.limits["issues_in_progress"] and not unit_id.startswith(REPAIR):
            raise Blocked(f"{active} issues are in progress, the limit is {policy.limits['issues_in_progress']}")
        generation = (lease["generation"] if lease else 0) + 1
        db.execute("insert or replace into leases values(?,?,?,?,?,?,1)",
                   (unit_id, owner, host_id(), generation, now + policy.limits["lease_seconds"], now))
        if not resuming:
            move(store, unit_id, "In Progress", "scheduler", {"lease_generation": generation, "owner": owner}, unit["version"])
            db.execute("update units set attempts=attempts+1 where id=?", (unit_id,))
    return generation


def check_lease(store: Store, unit_id: str, generation: int) -> dict:
    """Refuse unless this generation owns the unit now. Called before a write."""
    lease = store.one("select * from leases where unit_id=?", unit_id)
    if not lease or not lease["active"] or lease["generation"] != generation:
        raise Stale(f"{unit_id}: generation {generation} no longer owns this work")
    if lease["expires_at"] <= store.clock.now():
        raise Stale(f"{unit_id}: the lease expired; reconcile before writing")
    return lease


def renew(store: Store, policy: Policy, unit_id: str, generation: int) -> None:
    with store.tx() as db:
        check_lease(store, unit_id, generation)
        now = store.clock.now()
        db.execute("update leases set expires_at=?, heartbeat=? where unit_id=?", (now + policy.limits["lease_seconds"], now, unit_id))


def release(store: Store, unit_id: str, generation: int) -> None:
    with store.tx() as db:
        db.execute("update leases set active=0 where unit_id=? and generation=?", (unit_id, generation))
        db.execute("delete from claims where unit_id=? and generation=?", (unit_id, generation))


def expire(store: Store, policy: Policy) -> list[str]:
    """Fence workers whose lease ran out. Their work is kept and their budget
    stays charged; only their right to publish ends."""
    budget, out = capacity.Budget(store, policy), []
    with store.tx() as db:
        for lease in store.all("select * from leases where active=1 and expires_at<=? order by unit_id", store.clock.now()):
            unit = store.one("select * from units where id=?", lease["unit_id"])
            release(store, lease["unit_id"], lease["generation"])
            budget.abandon(lease["unit_id"], lease["generation"])
            db.execute("update parts set state='pending', session=null where unit_id=? and state='running'", (lease["unit_id"],))
            if unit["state"] == "In Progress":
                move(store, unit["id"], "Ready", "reconciler", {"reason": f"lease generation {lease['generation']} expired"}, unit["version"])
            out.append(unit["id"])
    return out


def claim_resources(store: Store, unit_id: str, part_id: str, generation: int, paths: list[str], resources: list[str]) -> list[str]:
    """All of a part's claims or none, in one order, so two parts cannot each
    hold half of what the other needs."""
    wanted = sorted({f"path:{norm_scope(p)}" for p in paths} | {f"asset:{r}" for r in resources})
    with store.tx() as db:
        for held in store.all("select * from claims"):
            if held["unit_id"] == unit_id and held["part_id"] == part_id and held["generation"] == generation:
                continue
            for want in wanted:
                kind, name = want.split(":", 1)
                other_kind, other = held["resource"].split(":", 1)
                if kind == other_kind and (scopes_collide(name, other) if kind == "path" else name == other):
                    raise Blocked(f"{want} conflicts with {held['resource']} held by {held['unit_id']}/{held['part_id']}")
        for want in wanted:
            db.execute("insert or replace into claims values(?,?,?,?)", (want, unit_id, part_id, generation))
    return wanted


def release_resources(store: Store, unit_id: str, part_id: str, generation: int) -> None:
    with store.tx() as db:
        db.execute("delete from claims where unit_id=? and part_id=? and generation=?", (unit_id, part_id, generation))


# --- fan-out -----------------------------------------------------------------------------------


def slots(store: Store, policy: Policy, ready: int, model_busy: int, writers_busy: int, verification_waiting: bool,
          cycle: str, objective_id: str | None, machine: int | None = None) -> dict:
    """How many more parts may start now, and which limit said so. Zero is an
    answer."""
    limits = policy.limits
    account = capacity.account_state(store, policy)
    ceiling = {"normal": limits["model_calls"], "reduced": 1, "unknown": 1, "review_only": 0, "exhausted": 0}[account["mode"]]
    reserve = limits["verification_slots"] if verification_waiting else 0
    dims = capacity.Budget(store, policy).dimensions(cycle, objective_id)
    bounds = {
        "ready parts": ready,
        "model calls": max(0, ceiling - model_busy - reserve),
        "writers": max(0, limits["writers"] - writers_busy),
        "token allowance": min(d["dispatchable"] for d in dims.values()) // limits["part_tokens"],
        "machine": machine if machine is not None else max(1, (os.cpu_count() or 2) // 2),
    }
    binding = min(bounds, key=lambda k: bounds[k])
    return {"slots": bounds[binding], "binding": binding, "bounds": bounds, "account": account["mode"]}


def critical_path(parts: list[dict]) -> tuple[float, list[str]]:
    by_id = {p["id"]: p for p in parts}
    best: dict[str, tuple[float, list[str]]] = {}

    def walk(pid: str) -> tuple[float, list[str]]:
        if pid not in best:
            before = max((walk(d) for d in by_id[pid]["depends"]), default=(0.0, []))
            best[pid] = (before[0] + by_id[pid]["minutes"], before[1] + [pid])
        return best[pid]

    return max((walk(p["id"]) for p in parts), default=(0.0, []))


def plan_parallel(policy: Policy, parts: list[dict], overhead_minutes: float = 2.0) -> dict:
    """Waves of parts that may run together, and whether that beats one worker
    in sequence by the margin the policy asks for."""
    waves, done, left = [], set(), {p["id"]: p for p in parts}
    longest, path = critical_path(parts)
    order = sorted(parts, key=lambda p: (p["id"] not in path, -p["minutes"], p["id"]))
    conflicts = []
    while left:
        wave: list[dict] = []
        for p in order:
            if p["id"] not in left or not set(p["depends"]) <= done or len(wave) >= policy.limits["writers"]:
                continue
            clash = next((w for w in wave if set(w["resources"]) & set(p["resources"])
                          or any(scopes_collide(a, b) for a in w["paths"] for b in p["paths"])), None)
            if clash:
                conflicts.append(f"{p['id']} waits for {clash['id']}: shared scope")
                continue
            wave.append(p)
        waves.append([p["id"] for p in wave])
        for p in wave:
            done.add(p["id"])
            left.pop(p["id"])
    serial = sum(p["minutes"] for p in parts)
    by_id = {p["id"]: p for p in parts}
    parallel = sum(max(by_id[i]["minutes"] for i in w) for w in waves) + overhead_minutes * max(0, len(parts) - 1)
    gain = 0.0 if serial == 0 else (serial - parallel) / serial * 100
    chosen = len(parts) > 1 and any(len(w) > 1 for w in waves) and gain >= policy.limits["parallel_gain_percent"]
    reason = f"saves {gain:.0f}% of {serial:.0f} serial minutes" if chosen else (
        "one part" if len(parts) == 1 else f"parallel gain {gain:.0f}% is under the {policy.limits['parallel_gain_percent']}% margin")
    return {"parallel": chosen, "reason": reason, "waves": waves if chosen else [[p["id"]] for p in _serial(parts)],
            "critical_path": path, "critical_minutes": longest, "serial_minutes": serial, "parallel_minutes": parallel, "conflicts": sorted(set(conflicts))}


def _serial(parts: list[dict]) -> list[dict]:
    done, out, left = set(), [], sorted(parts, key=lambda p: p["id"])
    while left:
        nxt = next(p for p in left if set(p["depends"]) <= done)
        left.remove(nxt)
        done.add(nxt["id"])
        out.append(nxt)
    return out


def unit_parts(store: Store, unit_id: str) -> list[dict]:
    rows = store.all("select * from parts where unit_id=? order by id", unit_id)
    for r in rows:
        for key in ("paths", "resources", "depends"):
            r[key] = json.loads(r[key])
    return rows


def reopen(store: Store) -> list[str]:
    """Give tickets whose circuit opened another go, because the engine itself
    has changed since. That is the changed input they wait for, and nobody else
    would tell them. So do those whose files were looked for on the wrong
    machine: what they made is saved on the remote. So do those whose cycle
    left nothing usable. One with a pull request still waits for a person."""
    out = []
    for u in store.all("select * from units where state='Blocked' and pr is null and (blocker like 'circuit open%' or blocker like '% is missing; it is not recreated %' or blocker like 'its cycle was refused%' or blocker like 'its machine was lost%') order by id"):
        move(store, u["id"], "Ready", "scheduler", {"wake": "the engine changed since it failed"}, u["version"])
        with store.tx() as db:
            db.execute("delete from failures where unit_id=?", (u["id"],))
            db.execute("update parts set state='pending' where unit_id=? and state='running'", (u["id"],))
        out.append(u["id"])
    return out


# --- circuit breaker ------------------------------------------------------------------------------


def signature(operation: str, error: str, test: str, inputs: str) -> str:
    """One name for one failure. Numbers, hashes and paths under /tmp vary
    between identical failures, so they are removed first."""
    text = re.sub(r"0x[0-9a-f]+|\b[0-9a-f]{7,64}\b|\d+|/tmp/\S+", "#", error.lower())
    return hashlib.sha256("\0".join([operation, " ".join(text.split())[:500], test, inputs]).encode()).hexdigest()[:16]


def note_failure(store: Store, policy: Policy, sig: str, unit_id: str, last: str) -> str:
    """repair, escalate or open: what the next attempt at this failure may be."""
    limits = policy.limits
    with store.tx() as db:
        db.execute("insert into failures values(?,?,1,null,?,?) on conflict(signature) do update set count=count+1, last=excluded.last, at=excluded.at",
                   (sig, unit_id, last[:400], store.clock.now()))
        count = store.one("select count from failures where signature=?", sig)["count"]
        if count <= limits["repair_attempts"]:
            return "repair"
        if count <= limits["repair_attempts"] + limits["escalations"]:
            return "escalate"
        db.execute("update failures set open_until=? where signature=?", (store.clock.now() + 86_400, sig))
        return "open"

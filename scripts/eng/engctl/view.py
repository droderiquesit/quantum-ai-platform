"""What an owner reads: one status, short enough for a phone."""

from __future__ import annotations

from . import capacity, scheduler
from .core import Policy, iso
from .store import Store


def status(store: Store, policy: Policy) -> dict:
    now = store.clock.now()
    units = store.all("select * from units order by priority, id")
    by_state: dict[str, int] = {}
    for u in units:
        by_state[u["state"]] = by_state.get(u["state"], 0) + 1
    leases = store.all("select l.*, u.title, u.branch from leases l join units u on u.id=l.unit_id where l.active=1")
    dims = capacity.Budget(store, policy).dimensions("", None)
    today = store.one("select coalesce(sum(input+cache_read+cache_create+output),0) t, coalesce(sum(case when measured=0 then 1 else 0 end),0) gaps from ledger where at>=?", now - capacity.DAY)
    return {
        "at": iso(now),
        "automation": store.control("automation"), "cleanup": store.control("cleanup"), "delivery": "disabled",
        "objectives": store.all("select id, scope, title, status, mode, token_ceiling from objectives order by created_at desc limit 5"),
        "units": by_state,
        "working": [{"unit": x["unit_id"], "title": x["title"], "lease_until": iso(x["expires_at"]), "stale": x["expires_at"] <= now} for x in leases],
        "blocked": [{"unit": u["id"], "title": u["title"], "reason": u["blocker"], "next": u["next_action"], "wake_at": iso(u["wake_at"])} for u in units if u["state"] == "Blocked"],
        "waiting": [{"unit": u["id"], "pr": u["pr"], "next": u["next_action"]} for u in units if u["state"] == "Validation"],
        "next": [{"unit": u["id"], "title": u["title"], "priority": u["priority"]} for u in scheduler.eligible(store)[:3]],
        "daily_tokens": {"used": today["t"], "limit": dims["daily"]["limit"], "reserved": dims["daily"]["outstanding"], "unmeasured_calls": today["gaps"]},
        "account": capacity.account_state(store, policy)["mode"],
        "cleanup_last": store.one("select ref, outcome, detail, at from cleanup_log order by id desc limit 1"),
    }


def compact(s: dict) -> str:
    d = s["daily_tokens"]
    lines = [f"automation {s['automation']} | cleanup {s['cleanup']} | delivery {s['delivery']}",
             "units: " + (", ".join(f"{k} {v}" for k, v in s["units"].items()) or "none"),
             f"tokens today: {d['used']:,} of {d['limit']:,}, {d['reserved']:,} reserved" + (f", {d['unmeasured_calls']} unmeasured" if d["unmeasured_calls"] else "") + f" | account {s['account']}"]
    lines += [f"working: {w['unit']} {w['title'][:50]}" + (" (lease expired)" if w["stale"] else "") for w in s["working"]]
    lines += [f"BLOCKED: {b['unit']} {(b['reason'] or '')[:90]} -> {b['next'][:60]}" for b in s["blocked"]]
    lines += [f"PR #{w['pr']}: {w['unit']} {w['next'][:80]}" if w["pr"] else f"reviewed: {w['unit']} not published yet" for w in s["waiting"]]
    lines += [f"next: {n['unit']} P{n['priority']} {n['title'][:60]}" for n in s["next"]]
    return "\n".join(lines)


def capacity_view(store: Store, policy: Policy, by_worker: bool) -> dict:
    account = capacity.account_state(store, policy)
    cycle = store.one("select cycle from reservations order by at desc limit 1")
    objective = store.one("select id from objectives where status='active' order by created_at desc limit 1")
    out = {
        "controller": capacity.Budget(store, policy).dimensions(cycle["cycle"] if cycle else "", objective["id"] if objective else None),
        "account": {"mode": account["mode"], "windows": account["readings"], "wake_at": account["wake_at"]},
        "contexts": [capacity.reading(store, r["name"], policy.limits["capacity_fresh_seconds"]) for r in store.all("select name from telemetry where scope='conversation' order by name")],
        "paid_usd": {"cap": policy.limits["incremental_api_usd"],
                     "spent": store.one("select coalesce(sum(l.usd_micro),0)/1e6 s from ledger l join reservations r on r.id=l.reservation_id where r.usd_micro>0")["s"]},
        "note": "these four are different quantities and are never added together",
    }
    if by_worker:
        out["workers"] = store.all("select unit_id unit, session, model, provider, sum(input) input, sum(cache_read) cache_read, sum(cache_create) cache_create, sum(output) output, "
                                   "min(measured) measured, max(seconds) seconds from ledger where at>=? group by unit_id, session, model, provider order by max(at) desc limit 50", store.clock.now() - capacity.DAY)
        out["reserved"] = store.all("select unit_id unit, purpose, tokens, status from reservations where status in ('held','uncertain') order by at")
    return out


def capacity_text(c: dict) -> str:
    lines = ["controller allowance (tokens)"]
    for name, d in c["controller"].items():
        lines.append(f"  {name:<10} limit {d['limit']:>9,}  used {d['settled']:>9,}  reserved {d['outstanding']:>7,}  kept for review {d['protected']:>7,}  free {d['dispatchable']:>9,}")
    lines.append(f"account windows: {c['account']['mode']}")
    lines += [f"  {r['name']:<20} {r['value']}% left ({r['label']}, {r.get('at')}, resets {r.get('resets_at')})" for r in c["account"]["windows"]]
    lines += ["context left"] + [f"  {r['name'][:28]:<28} {r['value']}% ({r['label']})" for r in c["contexts"]] if c["contexts"] else ["context left: unknown"]
    lines.append(f"paid API: ${c['paid_usd']['spent'] or 0:.2f} of ${c['paid_usd']['cap']:.2f}")
    for w in c.get("workers", []):
        total = w["input"] + w["cache_read"] + w["cache_create"] + w["output"]
        lines.append(f"  {w['unit'] or '-':<12} {w['model']:<20} {total:>9,} tokens ({w['cache_read']:,} cached){'' if w['measured'] else ' UNMEASURED, charged at its bound'}")
    for r in c.get("reserved", []):
        lines.append(f"  {r['unit']:<12} reserved {r['tokens']:,} for {r['purpose']} ({r['status']})")
    return "\n".join(lines)


def statusline(store: Store, policy: Policy, data: dict) -> str:
    capacity.ingest_statusline(store, data)
    window = data.get("context_window") or {}
    used = None if window.get("remaining_percentage") is None else 100 - window["remaining_percentage"]
    limits = data.get("rate_limits") or {}
    parts = [f"context {'?' if used is None else f'{used:.0f}%'} ({capacity.context_action(policy, used)})"]
    parts += [f"{k.replace('_', ' ')} {w['used_percentage']:.0f}%" for k, w in limits.items() if isinstance(w, dict) and isinstance(w.get("used_percentage"), (int, float))]
    parts.append(f"eng {store.control('automation')}")
    return " | ".join(parts)


def swarm(store: Store, policy: Policy, issue: int | None, data: dict | None) -> dict:
    """The fan-out a unit would get now. Claims nothing."""
    if data:
        specs = [(str(u.get("id") or u.get("title")), scheduler.validate_parts(policy, u.get("parts", []), "delivery")) for u in data.get("units", [])]
    else:
        specs = [(u["id"], scheduler.unit_parts(store, u["id"])) for u in store.all("select id from units where issue=?", issue)]
    room = scheduler.slots(store, policy, sum(len(p) for _, p in specs), 0, 0, False, "", None)
    return {"units": [{"unit": name, "parts": [{k: p[k] for k in ("id", "function", "paths", "resources", "depends", "minutes")} for p in parts], **scheduler.plan_parallel(policy, parts)} for name, parts in specs],
            "may_start_now": room["slots"], "limited_by": room["binding"], "account": room["account"], "note": None if specs else "no enrolled unit has this issue number"}

"""What may still be spent, and what was.

Four quantities stay apart here because adding them has no meaning: a
conversation's context, the account's usage windows, the controller's own
allowance, and money. An absent reading is `unknown`, never zero: a gap read as
"nothing spent" is a budget anybody passes by losing their telemetry.
"""

from __future__ import annotations

import json
import uuid

from .core import Blocked, Invalid, Policy, Stale, iso
from .store import Store, dumps

DAY = 86_400


def accounting_tokens(row: dict) -> int:
    """Gross input plus output, each cache category once."""
    return int(row["input"]) + int(row["cache_read"]) + int(row["cache_create"]) + int(row["output"])


class Budget:
    def __init__(self, store: Store, policy: Policy):
        self.store, self.policy = store, policy

    def _spent(self, where: str, *args) -> tuple[int, int]:
        """(all, verification) settled tokens under a filter."""
        row = self.store.one(
            "select coalesce(sum(l.input+l.cache_read+l.cache_create+l.output),0) t, "
            "coalesce(sum(case when r.purpose='verification' then l.input+l.cache_read+l.cache_create+l.output else 0 end),0) v "
            f"from ledger l left join reservations r on r.id=l.reservation_id where {where}", *args)
        return row["t"], row["v"]

    def _held(self, where: str, *args) -> tuple[int, int]:
        row = self.store.one(
            "select coalesce(sum(tokens),0) t, coalesce(sum(case when purpose='verification' then tokens else 0 end),0) v "
            f"from reservations where status in ('held','uncertain') and {where}", *args)
        return row["t"], row["v"]

    def dimensions(self, cycle: str, objective_id: str | None) -> dict[str, dict]:
        limits, now = self.policy.limits, self.store.clock.now()
        since = now - DAY
        out = {
            "cycle": (limits["cycle_tokens"], self._spent("l.cycle=?", cycle), self._held("cycle=?", cycle)),
            # A reservation still held from yesterday is still owed today.
            "daily": (limits["daily_tokens"], self._spent("l.at>=?", since), self._held("1=1")),
        }
        if objective_id:
            row = self.store.one("select token_ceiling from objectives where id=?", objective_id)
            ceiling = row["token_ceiling"] if row else limits["objective_tokens"]
            out["objective"] = (ceiling, self._spent("l.objective_id=?", objective_id), self._held("objective_id=?", objective_id))
        result = {}
        for name, (limit, (settled, v_settled), (held, v_held)) in out.items():
            reserve = limit * limits["verification_reserve_percent"] // 100
            # Verification spends the reserve first, so what it has used is no
            # longer also protected: that would hold the same tokens twice.
            protected = max(0, reserve - v_settled - v_held)
            result[name] = {"limit": limit, "settled": settled, "outstanding": held, "protected": protected,
                            "dispatchable": max(0, limit - settled - held - protected),
                            "verification": max(0, limit - settled - held)}
        return result

    def reserve(self, unit_id: str, objective_id: str, generation: int, cycle: str, tokens: int, purpose: str = "work", usd_micro: int = 0) -> str:
        if tokens <= 0:
            raise Invalid("a reservation needs a positive bound")
        cap = round(self.policy.limits["incremental_api_usd"] * 1_000_000)
        with self.store.tx() as db:
            paid = self.store.one("select coalesce(sum(usd_micro),0) s from reservations where status in ('held','uncertain')")["s"] \
                + self.store.one("select coalesce(sum(l.usd_micro),0) s from ledger l join reservations r on r.id=l.reservation_id where r.usd_micro>0")["s"]
            if usd_micro and paid + usd_micro > cap:
                raise Blocked(f"incremental paid spend is capped at ${cap / 1e6:.2f}; use an included or local route")
            for name, d in self.dimensions(cycle, objective_id).items():
                free = d["verification"] if purpose == "verification" else d["dispatchable"]
                if tokens > free:
                    raise Blocked(f"{name} allowance has {free} tokens free for {purpose}, {tokens} needed")
            rid = f"rsv-{uuid.uuid4().hex[:12]}"
            db.execute("insert into reservations values(?,?,?,?,?,?,?,?,'held',?)",
                       (rid, unit_id, objective_id, generation, purpose, cycle, tokens, usd_micro, self.store.clock.now()))
        return rid

    def settle(self, rid: str, generation: int, calls: list[dict] | None, provider: str = "claude", session: str | None = None, seconds: float | None = None) -> int:
        """Turn a reservation into spend. Settling twice changes nothing.

        `calls` is None when the run left no telemetry: the whole bound is then
        charged, because a crash is not a refund.
        """
        with self.store.tx() as db:
            r = self.store.one("select * from reservations where id=?", rid)
            if not r:
                raise Invalid(f"no reservation {rid}")
            if r["generation"] != generation:
                raise Stale(f"{rid} belongs to generation {r['generation']}, not {generation}")
            if r["status"] == "settled":
                return self._spent("l.reservation_id=?", rid)[0]
            now = self.store.clock.now()
            rows = calls if calls is not None else [{"id": "unmeasured", "model": "unknown", "input": r["tokens"], "cache_read": 0,
                                                     "cache_create": 0, "output": 0, "usd_micro": None, "measured": 0}]
            for c in rows:
                db.execute("insert or ignore into ledger values(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                           (f"{rid}:{c['id']}:{c['model']}", rid, r["unit_id"], r["objective_id"], r["cycle"], session, c.get("parent"),
                            c.get("provider", provider), c["model"], c["input"], c["cache_read"], c["cache_create"], c["output"],
                            c.get("usd_micro"), c.get("measured", 1), seconds, now))
            db.execute("update reservations set status='settled' where id=?", (rid,))
        return self._spent("l.reservation_id=?", rid)[0]

    def release_unused(self, rid: str, generation: int) -> None:
        """Only for a call that was never made."""
        with self.store.tx() as db:
            done = db.execute("update reservations set status='released' where id=? and generation=? and status='held'", (rid, generation)).rowcount
            if not done:
                raise Stale(f"{rid} is not held by generation {generation}")

    def abandon(self, unit_id: str, generation: int) -> int:
        """A dead worker's bounds stay counted until charged in full."""
        with self.store.tx() as db:
            return db.execute("update reservations set status='uncertain' where unit_id=? and generation<=? and status='held'", (unit_id, generation)).rowcount

    def reconcile_uncertain(self, unit_id: str) -> int:
        rows = self.store.all("select id, generation from reservations where unit_id=? and status='uncertain'", unit_id)
        for r in rows:
            self.settle(r["id"], r["generation"], None)
        return len(rows)


# --- models outside the Claude plan ----------------------------------------------


def outside_left(store: Store, pools: dict) -> dict[str, int]:
    """Sessions each outside pool may still start. What counts is a start, at
    the most one may cost, so neither a run that hides its usage nor eight at
    once can pass the month's amount."""
    now = store.clock.now()
    began = started(store)
    return {name: max(0, p["sessions"] - sum(1 for r in began if r["pool"] == name and now - r["at"] < p["hours"] * 3600)) for name, p in pools.items()}


def started(store: Store) -> list[dict]:
    row = store.control("outside_sessions")
    return json.loads(row) if row != "unset" else []


def grant_outside(store: Store, models: dict, wanted: int) -> list[str]:
    """Up to `wanted` outside routes for one ticket, free pools first, each
    written down before it is used. Models of a pool take turns."""
    left, routes, now = outside_left(store, models.get("pools", {})), [], store.clock.now()
    began = [r for r in started(store) if now - r["at"] < 32 * DAY]
    for pool in models.get("pools", {}):
        names = [n for n, r in models["routes"].items() if r.get("pool") == pool and r.get("enabled", True)]
        while names and left[pool] > 0 and len(routes) < wanted:
            routes.append(names[sum(1 for r in began if r["pool"] == pool) % len(names)])
            began.append({"pool": pool, "at": now})
            left[pool] -= 1
    if routes:
        store.set_control("outside_sessions", dumps(began), "scheduler")
    return routes


# --- usage read from a headless run ------------------------------------------


def usage_from_result(store: Store, result: dict) -> list[dict] | None:
    """Per-model increments from a `claude -p` result.

    `modelUsage` includes subagents and is cumulative for a session, so a
    resumed session reports its earlier turns again. The last total seen is
    kept per session and model, and only the increment is charged. Top-level
    `usage` is not read: it can leave a child's work out.
    """
    models = result.get("modelUsage")
    if models is None:
        models = result.get("model_usage")
    if not isinstance(models, dict):
        return None
    if not models:
        # Empty is a measurement only when the run says it spent nothing.
        return [] if result.get("total_cost_usd") == 0 and result.get("is_error") else None
    session = str(result.get("session_id") or "unknown")
    event = str(result.get("uuid") or f"{session}:{result.get('num_turns')}")
    out = []
    with store.tx() as db:
        for model, u in sorted(models.items()):
            total = {"input": u.get("inputTokens"), "cache_read": u.get("cacheReadInputTokens", 0),
                     "cache_create": u.get("cacheCreationInputTokens", 0), "output": u.get("outputTokens")}
            if any(not isinstance(v, int) or v < 0 for v in total.values()):
                return None
            total["usd_micro"] = round(float(u.get("costUSD") or 0) * 1_000_000)
            last = store.one("select * from sessions where session=? and model=?", session, model)
            # A counter below the last one means the session restarted its
            # count; the new total is then all new spend.
            fresh = last is None or any(total[k] < last[k] for k in ("input", "cache_read", "cache_create", "output"))
            delta = {k: total[k] - (0 if fresh else last[k]) for k in total}
            db.execute("insert or replace into sessions values(?,?,?,?,?,?,?)",
                       (session, model, total["input"], total["cache_read"], total["cache_create"], total["output"], total["usd_micro"]))
            out.append({"id": event, "model": model, "measured": 1, **delta})
    return out


# --- telemetry -----------------------------------------------------------------


def record(store: Store, name: str, value: float | None, source: str, scope: str, kind: str = "observed", resets_at: float | None = None) -> None:
    with store.tx() as db:
        db.execute("insert or replace into telemetry values(?,?,?,?,?,?,?)", (name, value, source, scope, kind, store.clock.now(), resets_at))


def reading(store: Store, name: str, fresh_seconds: float) -> dict:
    row = store.one("select * from telemetry where name=?", name)
    if row is None or row["value"] is None:
        return {"name": name, "value": None, "label": "unknown"}
    now = store.clock.now()
    # Past its reset a window's percentage describes a window that ended.
    over = row["resets_at"] is not None and now >= row["resets_at"]
    stale = over or now - row["at"] > fresh_seconds and not (row["source"] == "throttled" and row["resets_at"] is not None)
    return {"name": name, "value": row["value"], "label": "stale" if stale else row["kind"], "source": row["source"],
            "scope": row["scope"], "at": iso(row["at"]), "resets_at": iso(row["resets_at"])}


def ingest_statusline(store: Store, data: dict) -> None:
    """Store what Claude Code's status line input reports; absent stays absent."""
    session = str(data.get("session_id") or "session")
    remaining = (data.get("context_window") or {}).get("remaining_percentage")
    if isinstance(remaining, (int, float)):
        record(store, f"context:{session}", float(remaining), "statusline", "conversation")
    for window, w in (data.get("rate_limits") or {}).items():
        used = w.get("used_percentage") if isinstance(w, dict) else None
        if isinstance(used, (int, float)):
            record(store, f"account:{window}", min(100.0, max(0.0, 100.0 - used)), "statusline", "account", resets_at=w.get("resets_at"))


def ingest_rate_event(store: Store, info: dict) -> None:
    """A `rate_limit_event` from a headless stream. A rejection wins over any
    recent optimistic percentage."""
    window = str(info.get("rateLimitType") or "unknown")
    if info.get("status") == "rejected":
        # Binding until its reset, however old the reading gets.
        record(store, f"account:{window}", 0.0, "throttled", "account", resets_at=info.get("resetsAt"))
    elif isinstance(info.get("utilization"), (int, float)):
        used = info["utilization"] * (100 if info["utilization"] <= 1 else 1)
        record(store, f"account:{window}", max(0.0, 100.0 - used), "stream", "account", resets_at=info.get("resetsAt"))


def account_state(store: Store, policy: Policy) -> dict:
    """How far the shared account limits fan-out: normal, reduced, review_only,
    exhausted or unknown."""
    fresh = policy.limits["capacity_fresh_seconds"]
    names = [r["name"] for r in store.all("select name from telemetry where scope='account'")]
    readings = [reading(store, n, fresh) for n in names]
    live = [r for r in readings if r["label"] == "observed"]
    if not live:
        return {"mode": "unknown", "readings": readings, "wake_at": None}
    low = min(live, key=lambda r: r["value"])
    t = policy.data["allowance_thresholds"]
    mode = "exhausted" if low["value"] <= 0 else "review_only" if low["value"] < t["protect_review_below"] \
        else "reduced" if low["value"] < t["reduce_fanout_below"] else "normal"
    return {"mode": mode, "readings": readings, "wake_at": low["resets_at"]}


def context_action(policy: Policy, used_percent: float | None) -> str:
    t = policy.data["context_thresholds"]
    if used_percent is None:
        return "unknown"
    if used_percent >= t["handoff"]:
        return "handoff"
    if used_percent >= t["checkpoint"]:
        return "checkpoint"
    return "stop_loading" if used_percent >= t["stop_loading"] else "continue"

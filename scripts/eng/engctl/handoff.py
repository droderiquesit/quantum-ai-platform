"""Moving a hosted cycle's result from the job that ran a model to the job
that may write.

The first job holds no write token and may have run code a model wrote, so
nothing it says is taken as authority. The last job compares every table
with the state it read from GitHub itself, lets a cycle change only the
columns a cycle changes, and judges the commits against its own view of the
integration branch.

The review is no part of what the first job may say. It happens in a job of its
own, on a machine where no candidate code has run, and that job seals its record
with a digest that travels as a job output, which no other job can write. That
the tests passed is still only the first job's word, so nothing merges before
GitHub's required checks have run them again.

One thing nobody can recompute is spend. Code that took the model credential can use it and leave no
row here; only the account's own limits bound that.
"""

from __future__ import annotations

import base64
import hashlib
import json
import os
import pathlib

from .core import ROOT, Blocked, Clock, Denied, Invalid, Lost, Policy, matches, norm_scope
from .git import Git, valid_oid
from .registry import Registry
from .store import Store
from .syncstate import guard, refuse_added_secrets
from .worker import in_scope, refuse_links

# What a cycle may change, per table. Every other column must be what the
# trusted state says, so a column added later is pinned until it is listed.
MUTABLE = {
    "meta": set(),
    "controls": set(),
    "objectives": set(),
    "units": {"state", "version", "base_oid", "head_oid", "branch", "worktree", "attempts", "escalations", "blocker", "wake_at",
              "checks", "review", "accepted", "checkpoint_at", "next_action", "pr"},
    "parts": {"state", "generation", "base_oid", "result_oid", "session", "evidence"},
    "journal": set(),
    "cleanup_log": set(),
}
# History: a cycle adds rows and never edits or drops one.
APPEND = {"transitions": "id", "ledger": "id"}
IDENTITY = "Claude|noreply@anthropic.com|Claude|noreply@anthropic.com"


def pack(git: Git, store: Store, out: pathlib.Path, base: str | None = None) -> dict:
    """`base` is the state commit this cycle started from."""
    out.mkdir(parents=True, exist_ok=True)
    refs = [r["ref"] for r in store.all("select ref from registry where state='active' order by ref") if git.local_oid(r["ref"])]
    ahead = [r for r in refs if git.run("rev-list", "-n1", r, "--not", "--remotes").stdout.strip()]
    text = store.export()
    for ref in ahead:
        refuse_own_secrets(git.run("log", "-p", "--text", "--format=%an %ae %B", ref, "--not", "--remotes").stdout)
    refuse_own_secrets(text)
    # Whole or not there: a full disk once left an empty file, which read as
    # a forged one.
    (out / "state.part").write_text(guard(text), encoding="utf-8")
    (out / "state.part").replace(out / "state.json")
    (out / "base").write_text(base or "", encoding="utf-8")
    if ahead:
        git.run("bundle", "create", str(out / "commits.bundle"), *ahead, "--not", "--remotes")
    return {"refs": ahead}


def merge_spend(trusted: Store, folder: pathlib.Path) -> int:
    """Count what the cycle used, whatever becomes of its work. New rows only,
    and only ones that add spend, so the worst a forged row does is make the
    engine stop earlier. Called before anything can refuse the snapshot."""
    claimed = _load(folder)
    with trusted.tx() as db:
        have = {r["id"] for r in trusted.all("select id from ledger")}
        new = [r for r in claimed.all("select * from ledger") if r["id"] not in have]
        for r in new:
            if any(not isinstance(r[k], int) or r[k] < 0 for k in ("input", "cache_read", "cache_create", "output")):
                raise Denied("the cycle's ledger holds a negative amount")
            db.execute(f"insert into ledger values({','.join('?' * len(r))})", tuple({**r, "at": trusted.clock.now()}.values()))
    return len(new)


def charge_unknown(trusted: Store, policy: Policy, cycle: str, most: int | None = None) -> int:
    """The cycle left no readable record, so it is billed its whole limit, or
    `most`, and once however often this is tried."""
    now = trusted.clock.now()
    with trusted.tx() as db:
        return db.execute("insert or ignore into ledger(id, provider, model, input, cache_read, cache_create, output, measured, at) values(?,'claude','unknown',?,0,0,0,0,?)",
                   (f"unreadable:{cycle}", most or policy.limits["cycle_tokens"], now)).rowcount


def _load(folder: pathlib.Path) -> Store:
    claimed = Store(":memory:", Clock())
    if not (folder / "state.json").exists():
        raise Lost("its machine was lost before it handed anything over")
    try:
        claimed.load((folder / "state.json").read_text(encoding="utf-8"))
    except Exception as error:
        # Hostile text fails in more ways than a list of types foresees, and
        # each must reach the caller as a refusal: nesting, huge integers.
        raise Invalid(f"the cycle's snapshot does not load: {error}") from error
    return claimed


def judge_ticket(trusted: Store, policy: Policy, git: Git, folder: pathlib.Path, unit: str, at: str | None, reviewed: bool) -> tuple[Store, Store, list[str]]:
    """What a cycle hands over, judged against the state it started from. That
    is a commit of our own ref and never a copy the cycle brings along.
    `reviewed` says that the job which only reads vouches for it."""
    base = valid_oid((folder / "base").read_text(encoding="utf-8"))
    if at is None or not git.is_ancestor(base, at):
        raise Denied("the cycle names a starting state that was never ours")
    text = git.run("show", f"{base}:state.json").stdout
    before, result = Store(":memory:", trusted.clock), Store(":memory:", trusted.clock)
    before.load(text)
    result.load(text)
    refs = accept(result, policy, git, folder, base)
    for table, where in PER_TICKET.items():
        other = where.replace("=?", "!=?")
        if _rows(result, table, other, unit) != _rows(before, table, other, unit):
            raise Denied(f"the cycle changed {table} of a ticket it was not given")
    if not reviewed:
        _unreviewed(before, result, unit)
    return before, result, refs


def _unreviewed(before: Store, result: Store, unit: str) -> None:
    """Candidate code ran beside the record it came with, so a review in there
    may be its own work."""
    old, new = (s.one("select state, head_oid, review from units where id=?", unit) for s in (before, result))
    was, now = ({r["ref"]: r["reviewed_oid"] for r in s.all("select ref, reviewed_oid from registry where unit_id=?", unit)} for s in (before, result))
    if new["review"] and (new["review"], new["head_oid"]) != (old["review"], old["head_oid"]) or new["state"] == "Validation" != old["state"] \
            or any(oid not in (None, was.get(ref)) for ref, oid in now.items()):
        raise Denied("the job that ran the candidate's code claims a review of it")


def accept_ticket(trusted: Store, policy: Policy, git: Git, folder: pathlib.Path, unit: str, at: str | None, seal: str = "") -> list[str]:
    """Take over one ticket's result while others are in work: lay its rows over
    today's state, if nobody else changed them meanwhile. `seal` is what the
    review job said its record is, by a way no other job can write to."""
    if seal and seal != digest_of(folder):
        raise Denied("this is not the record the review job sealed")
    before, result, refs = judge_ticket(trusted, policy, git, folder, unit, at, bool(seal))
    lay(trusted, before, result, unit)
    return refs


def digest_of(folder: pathlib.Path) -> str:
    """One name for everything a job hands over."""
    h = hashlib.sha256()
    for name in ("base", "state.json", "commits.bundle"):
        data = (folder / name).read_bytes() if (folder / name).is_file() else b""
        h.update(f"{name} {len(data)}\n".encode() + data)
    return h.hexdigest()


def for_review(trusted: Store, policy: Policy, git: Git, folder: pathlib.Path, unit: str, at: str | None, path: pathlib.Path) -> Store:
    """The state a review starts from: the ticket as its workers left it, and
    the account readings as they were before candidate code ran."""
    before, result, _ = judge_ticket(trusted, policy, git, folder, unit, at, False)
    store = Store(path, trusted.clock)
    store.load(result.export())
    with store.tx() as db:
        db.execute("delete from telemetry")
        _insert(db, "telemetry", before.all("select * from telemetry"))
        _readings(db, store, result)
    return store


def _readings(db, trusted: Store, result: Store) -> None:
    """Newer account readings. Within one window what is left only shrinks, so
    a reading that says otherwise is no news; the worst a forged one does is
    stop new work until the window ends."""
    now = trusted.clock.now()
    for r in result.all("select * from telemetry"):
        old = trusted.one("select * from telemetry where name=?", r["name"])
        if r["at"] > now + 60 or (r["resets_at"] or 0) > now + 8 * 86_400 or old and old["at"] >= r["at"]:
            continue
        if old and old["value"] is not None and (old["resets_at"] or 0) > now and (r["value"] is None or r["value"] > old["value"]):
            continue
        db.execute("delete from telemetry where name=?", (r["name"],))
        _insert(db, "telemetry", [r])


def snapshot(store: Store) -> Store:
    copy = Store(":memory:", store.clock)
    copy.load(store.export())
    return copy


def lay(trusted: Store, before: Store, result: Store, unit: str) -> None:
    """Put one ticket's rows from `result` over today's state. Other runs write
    the same document all the time, and none of them touches this ticket; if
    one did, the newer record stands."""
    for table, where in PER_TICKET.items():
        if _rows(trusted, table, where, unit) != _rows(before, table, where, unit):
            raise Blocked(f"{unit} was changed while this cycle ran; its result is not laid over the newer one")
    with trusted.tx() as db:
        for table, where in PER_TICKET.items():
            db.execute(f"delete from {table} where {where}", (unit,))
            _insert(db, table, result.all(f"select * from {table} where {where}", unit))
        known = {r["idem"] for r in trusted.all("select idem from transitions")}
        for r in result.all("select * from transitions where unit_id=? order by id", unit):
            if r["idem"] not in known:
                db.execute("insert into transitions(unit_id,src,dst,actor,evidence,idem,at) values(?,?,?,?,?,?,?)", tuple(r[k] for k in ("unit_id", "src", "dst", "actor", "evidence", "idem", "at")))
        # A session belongs to one worker and an intent to one ticket, so
        # nobody else has written these rows.
        for table in ("sessions", "journal"):
            have = set(_rows(before, table, "?=?", unit, unit))
            _insert(db, table, [r for r in result.all(f"select * from {table}") if json.dumps(r, sort_keys=True, default=str) not in have])
        _readings(db, trusted, result)


# Every table with a ticket's own rows, and which are its.
PER_TICKET = {"units": "id=?", "parts": "unit_id=?", "leases": "unit_id=?", "claims": "unit_id=?", "registry": "unit_id=?", "reservations": "unit_id=?", "failures": "unit_id=?"}


def _rows(store: Store, table: str, where: str, *unit: str) -> list[str]:
    return sorted(json.dumps(r, sort_keys=True, default=str) for r in store.all(f"select * from {table} where {where}", *unit))


def _insert(db, table: str, rows: list[dict]) -> None:
    for r in rows:
        db.execute(f"insert or replace into {table}({','.join(r)}) values({','.join('?' * len(r))})", tuple(r.values()))


def accept(trusted: Store, policy: Policy, git: Git, folder: pathlib.Path, base: str | None = None) -> list[str]:
    """Load the cycle's state after checking it against the trusted one.
    Returns the refs whose commits were brought in."""
    text = (folder / "state.json").read_text(encoding="utf-8")
    claimed = _load(folder)
    if (folder / "base").read_text(encoding="utf-8") != (base or ""):
        raise Blocked("the shared state moved while this cycle ran; its result is not laid over the newer one")
    guard(text)
    for table, free in MUTABLE.items():
        _same(table, trusted, claimed, free)
    for table, key in APPEND.items():
        have = {r[key]: r for r in claimed.all(f"select * from {table}")}
        # The spend was merged first, at our clock, so `at` may differ there.
        if any({**have.get(r[key], {}), "at": 0} != {**r, "at": 0} for r in trusted.all(f"select * from {table}")):
            raise Denied(f"the cycle edited or dropped rows of {table}, which only grows")
    _spend(trusted, claimed)
    if claimed.one("select 1 from transitions where dst='Done' and id not in (select value from json_each(?))", json.dumps([t["id"] for t in trusted.all("select id from transitions")])):
        raise Denied("the cycle claims a merge it could not have made")
    units = {u["id"]: u for u in trusted.all("select * from units")}
    for u in claimed.all("select * from units"):
        old = units[u["id"]]
        if old["state"] == "Done" != u["state"] or u["attempts"] < old["attempts"]:
            raise Denied(f"{u['id']}: the cycle undid recorded work")
        if u["state"] == "Done" != old["state"]:
            raise Denied(f"{u['id']} is marked Done by a job that cannot merge")
        if u["pr"] != old["pr"] and u["pr"] is not None or u["pr"] and u["head_oid"] != old["head_oid"]:
            raise Denied(f"{u['id']}: its pull request changed in a job that cannot publish")
    _registry(trusted, claimed, policy, units)
    refs = _import(claimed, policy, git, folder)
    trusted.load(text)
    return refs


def _same(table: str, trusted: Store, claimed: Store, free: set[str]) -> None:
    def fixed(store: Store) -> list[str]:
        return sorted(json.dumps({k: v for k, v in r.items() if k not in free}, sort_keys=True, default=str) for r in store.all(f"select * from {table}"))

    if fixed(trusted) != fixed(claimed):
        raise Denied(f"the cycle changed {table} beyond what a cycle may change")


def _spend(trusted: Store, claimed: Store) -> None:
    """Spend and failures only accumulate; otherwise a limit could be reset."""
    held = {r["id"]: r for r in claimed.all("select * from reservations")}
    for r in trusted.all("select * from reservations"):
        now = held.get(r["id"])
        if now is None or {**now, "status": 0} != {**r, "status": 0} or r["status"] not in ("held", "uncertain") and now["status"] != r["status"]:
            raise Denied("the cycle rewrote a reservation")
    seen = {(r["session"], r["model"]): r for r in claimed.all("select * from sessions")}
    for r in trusted.all("select * from sessions"):
        now = seen.get((r["session"], r["model"]))
        if now is None or any(now[k] < r[k] for k in ("input", "cache_read", "cache_create", "output")):
            raise Denied("the cycle lowered a session's usage")
    counts = {r["signature"]: r["count"] for r in claimed.all("select * from failures")}
    if any(counts.get(r["signature"], 0) < r["count"] for r in trusted.all("select * from failures")):
        raise Denied("the cycle forgot a failure")


def _registry(trusted: Store, claimed: Store, policy: Policy, units: dict) -> None:
    before = {r["ref"]: r for r in trusted.all("select * from registry")}
    for row in claimed.all("select * from registry"):
        old, unit = before.pop(row["ref"], None), units.get(row["unit_id"])
        if unit is None or row["repository_id"] != policy.repository["id"] or not row["ref"].startswith("refs/heads/ai/") or not row["ref"].endswith(unit["run_id"]):
            raise Denied(f"{row['ref']} is not a branch of a known unit")
        if old:
            free = {"generation", "base_oid", "reviewed_oid", "host", "worktree"} | (set() if old["pr"] else {"expected_oid"})
            if any(old[k] != row[k] for k in row if k not in free):
                raise Denied(f"{row['ref']}: publication facts changed in a job that cannot publish")
        elif row["pr"] or row["recovery"] or row["hold"] or row["retired_at"] or row["state"] != "active" \
                or row["target"] != f"refs/heads/{policy.repository['default_branch']}" or any(r["unit_id"] == row["unit_id"] for r in before.values()):
            raise Denied(f"{row['ref']}: publication facts appeared in a job that cannot publish")
    if before:
        raise Denied("the cycle dropped branches from the registry")


def _import(claimed: Store, policy: Policy, git: Git, folder: pathlib.Path) -> list[str]:
    rows = {r["ref"]: r for r in claimed.all("select r.*, u.head_oid from registry r join units u on u.id=r.unit_id where r.state='active'")}
    # The branch this job just read, never a base the snapshot names: a base
    # equal to the head would make any commit look like no change at all.
    tip = git.fetch("origin", f"refs/heads/{policy.repository['default_branch']}")
    for ref, row in rows.items():
        if git.run("cat-file", "-e", row["base_oid"], check=False).returncode or not git.is_ancestor(row["base_oid"], tip):
            raise Denied(f"{ref}: its base is not on the integration branch")
        if row["reviewed_oid"] not in (None, row["head_oid"]) or not row["pr"] and row["expected_oid"] != (row["head_oid"] or row["base_oid"]):
            raise Denied(f"{ref}: the registry and the unit name different commits")
    bundle = folder / "commits.bundle"
    if not bundle.is_file():
        return []
    git.run("bundle", "verify", str(bundle))
    heads = dict(reversed(line.split(" ", 1)) for line in git.out("bundle", "list-heads", str(bundle)).splitlines())
    registry = Registry(ROOT)
    for ref, oid in sorted(heads.items()):
        if ref not in rows or rows[ref]["head_oid"] != oid:
            raise Denied(f"the bundle carries {ref} at {oid[:12]}, which the state does not name")
        git.run("fetch", "--no-tags", "--no-write-fetch-head", str(bundle), ref)
        _judge(git, policy, registry, claimed, ref, rows[ref], oid, tip)
        if git.local_oid(ref) not in (None, oid) and not git.is_ancestor(git.local_oid(ref), oid):
            raise Denied(f"{ref} is not a fast-forward")
    for ref, oid in heads.items():
        git.run("update-ref", "--no-deref", ref, oid)
    return sorted(heads)


def _judge(git: Git, policy: Policy, registry: Registry, claimed: Store, ref: str, row: dict, oid: str, tip: str) -> None:
    """The integrator's rules again, on the commits themselves: each one alone,
    so a later commit cannot hide an earlier, and the sum, so a merge cannot
    hide an edit."""
    parts = [([norm_scope(s) for s in json.loads(p["paths"])], registry.may_edit(p["function"])) for p in claimed.all("select function, paths from parts where unit_id=?", row["unit_id"])]

    def allowed(path: str) -> bool:
        return not matches(path, policy.protected_globs()) and any(in_scope(path, scope) and matches(path, role) for scope, role in parts)

    base = git.out("merge-base", tip, oid)
    spans = [(base, oid)]
    for commit in git.out("rev-list", oid, "--not", tip).split():
        parents = git.out("rev-list", "--parents", "-n1", commit).split()[1:]
        if git.out("log", "-1", "--format=%an|%ae|%cn|%ce", commit) != IDENTITY:
            raise Denied(f"{ref}: {commit[:12]} is not marked as the engine's")
        if len(parents) == 1:
            if not git.out("log", "-1", "--format=%(trailers:key=Co-Authored-By,valueonly)", commit).startswith("Claude"):
                raise Denied(f"{ref}: {commit[:12]} hides that an agent wrote it")
            spans.append((parents[0], commit))
        elif len(parents) != 2 or not git.is_ancestor(parents[1], tip):
            raise Denied(f"{ref}: {commit[:12]} merges something that is not the integration branch")
    for old, new in spans:
        bad = [p for p in git.changed_paths(old, new) if not allowed(p)]
        if bad:
            raise Denied(f"{ref} changes {', '.join(bad[:5])}, outside its scope")
        refuse_links(git.run("diff", "--raw", "--no-renames", "-z", old, new).stdout)
        refuse_added_secrets(git.run("diff", "--text", old, new).stdout)


def refuse_own_secrets(text: str) -> None:
    """This job's own credentials, in the forms a careless or hostile tool
    leaves them. It stops an accident and a simple theft; code that runs beside
    a credential and wants to disguise it still can."""
    for name in ("CLAUDE_CODE_OAUTH_TOKEN", "GH_TOKEN", "GITHUB_TOKEN", "ANTHROPIC_API_KEY", "OPENROUTER_API_KEY", "HF_TOKEN"):
        value = os.environ.get(name, "")
        if len(value) < 12:
            continue
        raw = value.encode()
        forms = [value, value[::-1], raw.hex(), raw.hex().upper()]
        for encode in (base64.b64encode, base64.urlsafe_b64encode):
            # Three alignments, without the characters a neighbour would alter.
            forms += [encode(b"\0" * n + raw)[4 if n else 0:-4].decode() for n in range(3)]
        if any(f in text for f in forms):
            raise Denied(f"the cycle's result contains this job's {name}; nothing was handed over. Rotate it.")

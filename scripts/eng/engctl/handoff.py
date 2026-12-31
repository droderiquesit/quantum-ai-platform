"""Moving a hosted cycle's result from the job that ran a model to the job
that may write.

The first job holds no write token and may have run code a model wrote, so
nothing it says is taken as authority. The second job starts from the state
ref, checks the commits themselves again, and accepts only the columns a cycle
is allowed to change.
"""

from __future__ import annotations

import json
import pathlib
import sqlite3

from .core import Clock, Denied, Invalid, Policy, matches, norm_scope
from .git import Git
from .store import Store
from .worker import in_scope

# What a cycle never changes. A difference here is a forged snapshot.
FIXED = {
    "controls": ("key", "value", "actor", "version"),
    "objectives": ("id", "scope", "digest", "acceptance", "exclusions", "risk", "sensitivity", "actor", "token_ceiling"),
    "units": ("id", "objective_id", "issue", "title", "kind", "slug", "run_id", "risk", "depends", "acceptance"),
    "parts": ("unit_id", "id", "function", "objective", "paths", "resources", "depends"),
}


def pack(git: Git, store: Store, out: pathlib.Path) -> dict:
    out.mkdir(parents=True, exist_ok=True)
    refs = [r["ref"] for r in store.all("select ref from registry where state='active' order by ref") if git.local_oid(r["ref"])]
    ahead = [r for r in refs if git.run("rev-list", "-n1", r, "--not", "--remotes").stdout.strip()]
    (out / "state.json").write_text(store.export(), encoding="utf-8")
    if ahead:
        git.run("bundle", "create", str(out / "commits.bundle"), *ahead, "--not", "--remotes")
    return {"refs": ahead}


def accept(trusted: Store, policy: Policy, git: Git, folder: pathlib.Path) -> list[str]:
    """Load the cycle's state after checking it against the trusted one.
    Returns the refs whose commits were brought in."""
    text = (folder / "state.json").read_text(encoding="utf-8")
    claimed = Store(":memory:", Clock())
    try:
        claimed.load(text)
    except (sqlite3.DatabaseError, KeyError, TypeError) as error:
        raise Invalid(f"the cycle's snapshot does not load: {error}") from error
    for table, cols in FIXED.items():
        query = f"select {','.join(cols)} from {table} order by 1,2"
        if trusted.all(query) != claimed.all(query):
            raise Denied(f"the cycle changed {table}, which only a control may do")
    before = {r["ref"]: r for r in trusted.all("select * from registry")}
    units = {u["id"]: u for u in trusted.all("select * from units")}
    for row in claimed.all("select * from registry"):
        old = before.pop(row["ref"], None)
        unit = units.get(row["unit_id"])
        if unit is None or row["repository_id"] != policy.repository["id"] or not row["ref"].startswith("refs/heads/ai/") or not row["ref"].endswith(unit["run_id"]):
            raise Denied(f"{row['ref']} is not a branch of a known unit")
        if old and any(old[k] != row[k] for k in ("pr", "state", "hold", "recovery", "retired_at", "target")) or not old and (row["pr"] or row["recovery"] or row["state"] != "active"):
            raise Denied(f"{row['ref']}: publication facts changed in a job that cannot publish")
    if before:
        raise Denied("the cycle dropped branches from the registry")
    done = {(t["idem"]) for t in claimed.all("select idem from transitions where dst='Done'")} - {t["idem"] for t in trusted.all("select idem from transitions where dst='Done'")}
    if done or claimed.all("select idem from journal order by 1") != trusted.all("select idem from journal order by 1"):
        raise Denied("the cycle claims a merge or an external write it could not have made")
    spent = "select coalesce(sum(input+cache_read+cache_create+output),0) t from ledger"
    if claimed.one(spent)["t"] < trusted.one(spent)["t"]:
        raise Denied("the cycle's ledger is smaller than before; spend is never removed")
    refs = _import(claimed, policy, git, folder)
    trusted.load(text)
    return refs


def _import(claimed: Store, policy: Policy, git: Git, folder: pathlib.Path) -> list[str]:
    bundle = folder / "commits.bundle"
    if not bundle.is_file():
        return []
    git.run("bundle", "verify", str(bundle))
    heads = dict(reversed(line.split(" ", 1)) for line in git.out("bundle", "list-heads", str(bundle)).splitlines())
    rows = {r["ref"]: r for r in claimed.all("select r.*, u.head_oid from registry r join units u on u.id=r.unit_id where r.state='active'")}
    for ref, oid in sorted(heads.items()):
        if ref not in rows or rows[ref]["head_oid"] != oid:
            raise Denied(f"the bundle carries {ref} at {oid[:12]}, which the state does not name")
        git.run("fetch", "--no-tags", "--no-write-fetch-head", str(bundle), ref)
        scope = [norm_scope(s) for p in claimed.all("select paths from parts where unit_id=?", rows[ref]["unit_id"]) for s in json.loads(p["paths"])]
        paths = git.changed_paths(rows[ref]["base_oid"], oid)
        bad = [p for p in paths if not in_scope(p, scope) or matches(p, policy.protected_globs())]
        if bad:
            raise Denied(f"{ref} changes {', '.join(bad[:5])}, outside its scope")
        if git.local_oid(ref) not in (None, oid) and not git.is_ancestor(git.local_oid(ref), oid):
            raise Denied(f"{ref} is not a fast-forward")
        git.run("update-ref", "--no-deref", ref, oid)
    return sorted(heads)

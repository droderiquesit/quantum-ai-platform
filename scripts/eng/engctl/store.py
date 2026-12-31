"""The durable run record: one SQLite file outside the source tree.

Every claim, reservation and external write goes through one transaction here.
That is what makes "two workers race, one wins" a property of the database
and not of timing. On an ephemeral runner the same tables travel as a snapshot
under a compare-and-swap ref (see syncstate.py).
"""

from __future__ import annotations

import contextlib
import json
import pathlib
import sqlite3
import threading

from .core import Blocked, Clock, Invalid

SCHEMA = """
create table if not exists meta(key text primary key, value text not null);
create table if not exists controls(key text primary key, value text not null, actor text not null, at real not null, version integer not null);
create table if not exists objectives(
  id text primary key, scope text not null, title text not null, digest text not null unique, source text not null,
  acceptance text not null, exclusions text not null, risk text not null, priority integer not null, sensitivity text not null,
  status text not null, mode text not null, actor text not null, created_at real not null, token_ceiling integer not null);
create table if not exists units(
  id text primary key, objective_id text not null, issue integer, title text not null, kind text not null, slug text not null, run_id text not null,
  state text not null, version integer not null, priority integer not null, risk text not null, depends text not null,
  acceptance text not null, accepted text not null, created_at real not null, spec_revision text,
  base_oid text, head_oid text, branch text, worktree text, attempts integer not null, escalations integer not null,
  blocker text, wake_at real, pr integer, checks text, review text, merge text, checkpoint_at real, next_action text not null);
create table if not exists parts(
  unit_id text not null, id text not null, function text not null, objective text not null, paths text not null, resources text not null,
  depends text not null, state text not null, generation integer not null, base_oid text, result_oid text, session text, evidence text, minutes real not null,
  primary key(unit_id, id));
create table if not exists leases(unit_id text primary key, owner text not null, host text not null, generation integer not null, expires_at real not null, heartbeat real not null, active integer not null);
create table if not exists claims(resource text primary key, unit_id text not null, part_id text not null, generation integer not null);
create table if not exists transitions(id integer primary key autoincrement, unit_id text not null, src text not null, dst text not null, actor text not null, evidence text not null, idem text not null unique, at real not null);
create table if not exists reservations(id text primary key, unit_id text not null, objective_id text not null, generation integer not null, purpose text not null, cycle text not null, tokens integer not null, usd_micro integer not null, status text not null, at real not null);
create table if not exists ledger(id text primary key, reservation_id text, unit_id text, objective_id text, cycle text, session text, parent text, provider text not null, model text not null, input integer not null, cache_read integer not null, cache_create integer not null, output integer not null, usd_micro integer, measured integer not null, seconds real, at real not null);
create table if not exists sessions(session text not null, model text not null, input integer not null, cache_read integer not null, cache_create integer not null, output integer not null, usd_micro integer not null, primary key(session, model));
create table if not exists journal(idem text primary key, action text not null, target text not null, payload text not null, status text not null, result text, at real not null);
create table if not exists registry(
  ref text primary key, repository_id integer not null, unit_id text not null, run_id text not null, generation integer not null, expected_oid text not null, reviewed_oid text,
  target text not null, base_oid text not null, pr integer, host text not null, worktree text, hold text, state text not null, created_at real not null, retired_at real, recovery text);
create table if not exists cleanup_log(id integer primary key autoincrement, ref text not null, step text not null, outcome text not null, detail text not null, at real not null);
create table if not exists failures(signature text primary key, unit_id text not null, count integer not null, open_until real, last text not null, at real not null);
create table if not exists telemetry(name text primary key, value real, source text not null, scope text not null, kind text not null, at real not null, resets_at real);
"""
TABLES = ["meta", "controls", "objectives", "units", "parts", "leases", "claims", "transitions", "reservations", "ledger",
          "sessions", "journal", "registry", "cleanup_log", "failures", "telemetry"]


def dumps(value) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


class Store:
    def __init__(self, path: pathlib.Path | str, clock: Clock | None = None):
        self.path = str(path)
        self.clock = clock or Clock()
        self._local = threading.local()
        self._all: list[sqlite3.Connection] = []
        if self.path != ":memory:":
            pathlib.Path(self.path).parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        try:
            self.db.executescript(SCHEMA)
        except sqlite3.DatabaseError as error:
            raise Blocked(f"run-state store {self.path} is unusable: {error}") from error

    @property
    def db(self) -> sqlite3.Connection:
        conn = getattr(self._local, "conn", None)
        if conn is None:
            conn = sqlite3.connect(self.path, timeout=30, isolation_level=None, check_same_thread=False)
            conn.row_factory = sqlite3.Row
            conn.execute("pragma busy_timeout=30000")
            if self.path != ":memory:":
                conn.execute("pragma journal_mode=wal")
                conn.execute("pragma synchronous=full")
            self._local.conn, self._local.depth = conn, 0
            self._all.append(conn)
        return conn

    def close(self) -> None:
        for conn in self._all:
            conn.close()
        self._all.clear()
        self._local = threading.local()

    @contextlib.contextmanager
    def tx(self):
        """One write transaction. IMMEDIATE, so two processes cannot both read
        "unclaimed" and then both write a claim."""
        db = self.db
        if self._local.depth:
            yield db
            return
        db.execute("begin immediate")
        self._local.depth = 1
        try:
            yield db
        except BaseException:
            db.execute("rollback")
            raise
        else:
            db.execute("commit")
        finally:
            self._local.depth = 0

    def one(self, sql: str, *args) -> dict | None:
        row = self.db.execute(sql, args).fetchone()
        return dict(row) if row else None

    def all(self, sql: str, *args) -> list[dict]:
        return [dict(r) for r in self.db.execute(sql, args).fetchall()]

    # --- controls: absent means the restrictive default -------------------
    DEFAULTS = {"automation": "paused", "cleanup": "preview"}

    def control(self, key: str) -> str:
        row = self.one("select value from controls where key=?", key)
        return row["value"] if row else self.DEFAULTS.get(key, "unset")

    def set_control(self, key: str, value: str, actor: str) -> None:
        with self.tx() as db:
            db.execute(
                "insert into controls values(?,?,?,?,1) on conflict(key) do update set "
                "value=excluded.value, actor=excluded.actor, at=excluded.at, version=version+1",
                (key, value, actor, self.clock.now()))

    # --- journal: intent before effect ------------------------------------
    def intend(self, idem: str, action: str, target: str, payload: dict) -> dict:
        """Record a write before making it. A `done` row is the answer to a
        replay; an `intended` row means the last attempt's outcome is unknown
        and the caller must look at the remote before trying again."""
        with self.tx() as db:
            row = self.one("select * from journal where idem=?", idem)
            if row:
                if row["payload"] != dumps(payload):
                    raise Invalid(f"idempotency key {idem} was reused for a different write")
                return {**row, "replay": True}
            db.execute("insert into journal values(?,?,?,?,'intended',null,?)",
                       (idem, action, target, dumps(payload), self.clock.now()))
        return {"idem": idem, "status": "intended", "replay": False, "result": None}

    def settle_intent(self, idem: str, status: str, result) -> None:
        with self.tx() as db:
            db.execute("update journal set status=?, result=?, at=? where idem=?",
                       (status, dumps(result), self.clock.now(), idem))

    # --- snapshot ---------------------------------------------------------
    def export(self) -> str:
        data = {t: [dict(r) for r in self.db.execute(f"select * from {t} order by 1,2")] for t in TABLES}
        return json.dumps({"schema": 1, "tables": data}, sort_keys=True, indent=0) + "\n"

    def load(self, text: str) -> None:
        data = json.loads(text)
        if data.get("schema") != 1 or set(data["tables"]) != set(TABLES):
            raise Invalid("state snapshot has an unknown schema; refusing to guess at a migration")
        with self.tx() as db:
            for table in TABLES:
                db.execute(f"delete from {table}")
                for row in data["tables"][table]:
                    cols = ",".join(row)
                    db.execute(f"insert into {table}({cols}) values({','.join('?' * len(row))})", tuple(row.values()))

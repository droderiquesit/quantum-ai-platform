"""Who may ask, and exactly what they asked for.

An objective is pinned by the digest of its text. Editing the file or the
issue afterwards does not edit the authorization.
"""

from __future__ import annotations

import hashlib
import json
import os
import pathlib
import re

from .core import Denied, Invalid, Policy
from .scheduler import RISKS, enroll, promote
from .store import Store, dumps

SCOPES = ("requirements", "specification", "delivery")
SENSITIVITY = ("public", "synthetic", "private")
PLAN = re.compile(r"^```json eng-plan\s*\n(.*?)^```\s*$", re.S | re.M)


class Actor:
    """The verified identity behind a command. The command's text never sets it."""

    def __init__(self, login: str, source: str):
        self.login, self.source = login, source

    @classmethod
    def current(cls, github) -> "Actor":
        if os.environ.get("ALGORIK_ENG_ROLE") == "worker":
            raise Denied("a worker session may not control the engine")
        if os.environ.get("GITHUB_ACTIONS") == "true":
            # Both, because a re-run keeps the first actor and names the person
            # who pressed the button in the second.
            actor, trigger = os.environ.get("GITHUB_ACTOR", ""), os.environ.get("GITHUB_TRIGGERING_ACTOR", "")
            if not actor or actor != trigger:
                raise Denied(f"this run was started by {actor or 'nobody'} and triggered by {trigger or 'nobody'}")
            if os.environ.get("GITHUB_EVENT_NAME") not in ("workflow_dispatch", "schedule"):
                raise Denied("controls run only from a dispatch or the schedule")
            return cls(actor, "actions")
        return cls(github.identity(), "gh")

    def require(self, policy: Policy, what: str) -> "Actor":
        if self.login not in policy.data["trusted_actors"]:
            raise Denied(f"{self.login} may not {what}")
        if self.source == "actions" and os.environ.get("GITHUB_EVENT_NAME") == "schedule":
            raise Denied(f"the schedule may not {what}")
        return self


def read_input(path: pathlib.Path) -> dict:
    """An objective file: JSON, or Markdown whose plan is in one
    ```json eng-plan block. The plan is data; nothing in it is executed."""
    text = path.read_text(encoding="utf-8")
    return parse_input(text, f"file:{path.name}", path.suffix == ".json")


def parse_input(text: str, source: str, is_json: bool = False, title: str | None = None) -> dict:
    if len(text) > 200_000 or not text.strip():
        raise Invalid("the objective text is empty or over 200 kB")
    try:
        if is_json:
            data = json.loads(text)
        else:
            blocks = PLAN.findall(text)
            if len(blocks) > 1:
                raise Invalid("more than one eng-plan block; keep one")
            data = json.loads(blocks[0]) if blocks else {}
            heading = re.search(r"^#\s+(.+)$", text, re.M)
            data.setdefault("title", title or (heading.group(1).strip() if heading else ""))
    except ValueError as error:
        raise Invalid(f"the plan is not valid JSON: {error}") from error
    if not isinstance(data, dict) or not str(data.get("title", "")).strip():
        raise Invalid("an objective needs a title")
    data["digest"] = hashlib.sha256(text.encode()).hexdigest()
    data["source"] = source
    return data


def submit(store: Store, policy: Policy, actor: Actor, scope: str, data: dict) -> dict:
    """Record an authorized objective and enroll its units. Starts nothing."""
    actor.require(policy, "submit an objective")
    if scope not in SCOPES:
        raise Invalid(f"scope must be one of {', '.join(SCOPES)}")
    sensitivity = data.get("sensitivity", "private")
    if sensitivity not in SENSITIVITY:
        raise Invalid(f"sensitivity must be one of {', '.join(SENSITIVITY)}")
    risk = data.get("risk", "Standard")
    if risk not in RISKS:
        raise Invalid(f"risk must be one of {', '.join(RISKS)}")
    # The scope is part of the identity: a request for a specification is not,
    # later, a request to deliver it.
    digest = hashlib.sha256(f"{scope}\0{data['digest']}".encode()).hexdigest()
    ceiling = min(int(data.get("token_ceiling", policy.limits["objective_tokens"])), policy.limits["objective_tokens"])
    if ceiling <= 0:
        raise Invalid("token_ceiling must be positive")
    units = data.get("units") or [_default_unit(scope, data)]
    with store.tx() as db:
        known = store.one("select * from objectives where digest=?", digest)
        if known:
            return {"id": known["id"], "status": known["status"], "duplicate": True, "units": [u["id"] for u in store.all("select id from units where objective_id=? order by id", known["id"])]}
        oid = f"o-{digest[:10]}"
        db.execute("insert into objectives values(?,?,?,?,?,?,?,?,?,?,'submitted','once',?,?,?)",
                   (oid, scope, data["title"].strip()[:200], digest, data["source"], dumps(data.get("acceptance", [])), dumps(data.get("exclusions", [])),
                    risk, int(data.get("priority", 2)), sensitivity, actor.login, store.clock.now(), ceiling))
        ids, states = [], {}
        for spec in units:
            spec = {"risk": risk, "priority": data.get("priority", 2), **spec}
            unit = enroll(store, policy, oid, spec, scope)
            owner = store.one("select objective_id from units where id=?", unit)["objective_id"]
            if owner != oid:
                raise Denied(f"unit {unit} already belongs to objective {owner}")
            ids.append(unit)
        known_ids = {u["id"] for u in store.all("select id from units")}
        for unit in ids:
            depends = json.loads(store.one("select depends from units where id=?", unit)["depends"])
            if set(depends) - known_ids:
                raise Invalid(f"{unit} depends on unknown {sorted(set(depends) - known_ids)}")
            states[unit] = promote(store, unit, f"{actor.login} via {actor.source}")["state"]
    return {"id": oid, "status": "submitted", "duplicate": False, "units": ids, "states": states}


def _default_unit(scope: str, data: dict) -> dict:
    """A request with no plan becomes one unit. Delivery needs a plan: guessing
    which files an objective may change is guessing at the authority."""
    if scope == "delivery":
        raise Invalid("a delivery objective needs an eng-plan with units, paths and acceptance IDs")
    slug = re.sub(r"[^a-z0-9]+", "-", data["title"].lower()).strip("-")[:40] or "request"
    return {"title": data["title"], "kind": "docs", "acceptance": data.get("acceptance") or ["A1"],
            "parts": [{"id": "write", "function": "requirements", "paths": [f"docs/product/{slug}/**"], "objective": f"write the {scope} for: {data['title']}"}]}


def start(store: Store, policy: Policy, actor: Actor, objective_id: str, mode: str, hold_cleanup: bool = False) -> dict:
    actor.require(policy, "start an objective")
    with store.tx() as db:
        o = store.one("select * from objectives where id=?", objective_id)
        if not o:
            raise Invalid(f"no objective {objective_id}")
        if store.control("automation") == "stopped":
            raise Denied("the engine is stopped; `./eng resume` after checking why, then start")
        if o["status"] == "complete":
            raise Invalid(f"{objective_id} is complete")
        if o["status"] == "withdrawn":
            raise Denied(f"{objective_id} was withdrawn; submit a new request instead")
        db.execute("update objectives set status='active', mode=? where id=?", (mode, objective_id))
        store.set_control("automation", "running", actor.login)
        # A delivery start turns on owned-merge cleanup unless it was held or
        # disabled on purpose. The smaller scopes never do.
        choice = store.control("cleanup")
        if o["scope"] == "delivery" and not hold_cleanup and choice == "preview":
            store.set_control("cleanup", "owned-merged-only", actor.login)
            choice = "owned-merged-only"
    return {"objective": objective_id, "mode": mode, "automation": "running", "cleanup": choice}


def withdraw(store: Store, policy: Policy, actor: Actor, objective_id: str) -> dict:
    """Give up a request nobody started. Closing its issue does not reach the
    store, so the board went on calling a deleted ticket Ready and a later
    start would have taken it up. The record stays; only its status moves. Work
    that did start has a branch or a charge to account for, so it is paused."""
    actor.require(policy, "withdraw an objective")
    with store.tx() as db:
        if not db.execute("update objectives set status='withdrawn' where id=? and status='submitted'", (objective_id,)).rowcount:
            found = store.one("select status from objectives where id=?", objective_id)
            raise Invalid(f"{objective_id} is {found['status']}; only a submitted objective that never started can be withdrawn" if found else f"no objective {objective_id}")
    return {"objective": objective_id, "status": "withdrawn"}


def pause(store: Store, policy: Policy, actor: Actor, objective_id: str | None) -> dict:
    actor.require(policy, "pause work")
    with store.tx() as db:
        if objective_id:
            if not db.execute("update objectives set status='paused' where id=? and status='active'", (objective_id,)).rowcount:
                raise Invalid(f"{objective_id} is not active")
        if not objective_id or not store.one("select 1 from objectives where status='active'"):
            store.set_control("automation", "paused", actor.login)
    return {"automation": store.control("automation"), "objective": objective_id}


def set_mode(store: Store, policy: Policy, actor: Actor, mode: str) -> dict:
    actor.require(policy, f"set the engine to {mode}")
    if store.control("automation") == "stopped" and mode == "draining":
        raise Denied("the engine is already stopped")
    store.set_control("automation", mode, actor.login)
    return {"automation": mode}


def resume(store: Store, policy: Policy, actor: Actor, objective_id: str | None, preflight) -> dict:
    """Clear a pause or a stop, only after the world is checked again. Without
    an objective it lifts the hold alone: nothing is authorized by it."""
    actor.require(policy, "resume work")
    problems = preflight()
    if problems:
        raise Denied("not resumed: " + "; ".join(problems))
    with store.tx() as db:
        if objective_id and not db.execute("update objectives set status='active' where id=? and status in ('paused','active','submitted')", (objective_id,)).rowcount:
            raise Invalid(f"no unfinished objective {objective_id}")
        store.set_control("automation", "running", actor.login)
        # A person has looked at these. Counted on, the next single one would
        # pause everything again.
        store.set_control("refused_cycles", "[]", actor.login)
    return {"automation": "running", "objective": objective_id}


def cleanup_mode(store: Store, policy: Policy, actor: Actor, enable: bool) -> dict:
    actor.require(policy, "change cleanup")
    store.set_control("cleanup", "owned-merged-only" if enable else "disabled", actor.login)
    return {"cleanup": store.control("cleanup")}

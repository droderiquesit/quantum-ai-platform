"""The whole planned backlog under one authorization.

The owner starts it once. From then on every trusted ticket with a work key is
taken in with the scope its specification gives it, tickets planned later join
by themselves, and what may not be built without a person is listed with the
reason and left alone.
"""

from __future__ import annotations

import functools
import json

from . import assignment, intake, scheduler
from .core import EngError, Policy
from .store import Store, dumps

ID = "backlog"


def authorized(store: Store) -> dict | None:
    """Who started the backlog and when, or None."""
    row = store.control("backlog")
    return json.loads(row) if row != "unset" else None


def begin(store: Store, policy: Policy, actor: intake.Actor) -> None:
    """The owner's one start. Repeating it changes nothing, so a label put on
    after the first start goes on holding its ticket."""
    actor.require(policy, "start the backlog")
    with store.tx() as db:
        if not store.one("select 1 from objectives where id=?", ID):
            db.execute("insert into objectives values(?,'delivery','The planned backlog',?,'backlog','[]','[]','Standard',2,'public','submitted','once',?,?,?)",
                       (ID, ID, actor.login, store.clock.now(), policy.limits["backlog_tokens"]))
        if not authorized(store):
            store.set_control("backlog", dumps({"at": store.clock.now(), "by": actor.login}), actor.login)
        intake.start(store, policy, actor, ID, "until-complete")


def refresh(store: Store, policy: Policy, registry, issues: list[dict], read, running: list[str] = ()) -> dict:
    """Take in what is planned and not known yet, and give tickets nobody has
    started the text their specification has now. One bad ticket is skipped
    with its reason; the others go on."""
    read = functools.lru_cache(maxsize=None)(read)
    have = {u["id"]: u for u in store.all("select * from units")}
    added, updated, skipped = [], [], {}
    for issue in issues:
        if issue["author"] not in policy.data["trusted_actors"] or not assignment.WORK_KEY.search(issue["body"]):
            continue
        try:
            spec = assignment.from_issue(issue, read, registry)
            spec["issue"] = issue["number"]
            known = have.get(spec["id"])
            if known and known["objective_id"] != ID:
                continue
            if known:
                if spec["id"] not in running and scheduler.replan(store, policy, spec["id"], spec, "delivery"):
                    updated.append(spec["id"])
                continue
            scheduler.enroll(store, policy, ID, spec, "delivery")
            scheduler.promote(store, spec["id"], "the owner's start of the backlog")
            added.append(spec["id"])
        except EngError as error:
            skipped[str(issue["number"])] = str(error)[:200]
    if dumps(skipped) != store.control("backlog_skipped"):
        store.set_control("backlog_skipped", dumps(skipped), "scheduler")
    if added:
        # Work planned after everything else was finished.
        with store.tx() as db:
            db.execute("update objectives set status='active' where id=? and status='complete'", (ID,))
    return {"added": added, "updated": updated, "skipped": skipped, **unreachable(store)}


def unreachable(store: Store) -> dict:
    """Tickets that wait for something no ticket here will ever finish."""
    edges = {u["id"]: json.loads(u["depends"]) for u in store.all("select id, depends from units")}
    dead: dict[str, str] = {}
    while True:
        more = {u: next(d for d in needs if d not in edges or d in dead) for u, needs in edges.items() if u not in dead and any(d not in edges or d in dead for d in needs)}
        if not more:
            return {"waiting_for_a_person": dead}
        dead |= more

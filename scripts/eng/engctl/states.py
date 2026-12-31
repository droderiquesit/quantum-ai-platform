"""The queue as a typed transition table.

A state changes only through `move`, which checks the edge exists, the actor
may take it, the evidence it needs is present, and the version is the one the
caller read. The board is a view of this; it is never the lock.
"""

from __future__ import annotations

import json

from .core import Denied, Invalid, Stale
from .store import Store, dumps

STATES = ["Backlog", "Requirements", "Specification", "Ready", "In Progress", "Review", "Validation", "Blocked", "Done"]
ACTIVE = ("In Progress", "Review", "Validation")

# (from, to): (actors, evidence keys that must be present and truthy)
EDGES: dict[tuple[str, str], tuple[set[str], tuple[str, ...]]] = {
    ("Backlog", "Requirements"): ({"intake", "scheduler"}, ("objective", "authority")),
    ("Requirements", "Specification"): ({"intake", "scheduler"}, ("outcome", "acceptance", "risk")),
    ("Specification", "Ready"): ({"intake", "scheduler"}, ("acceptance", "scope", "tests")),
    # The light path. The reason is recorded, not implied.
    ("Requirements", "Ready"): ({"intake", "scheduler"}, ("acceptance", "scope", "tests", "skip_reason")),
    ("Ready", "In Progress"): ({"scheduler"}, ("lease_generation",)),
    ("In Progress", "Review"): ({"integrator"}, ("candidate", "changed_paths", "tests")),
    ("Review", "Validation"): ({"verifier"}, ("candidate", "review")),
    ("Validation", "Done"): ({"integrator"}, ("merge", "acceptance")),
    # Rework, always carrying the evidence that sent it back.
    ("Review", "In Progress"): ({"verifier", "integrator"}, ("finding",)),
    ("Validation", "In Progress"): ({"verifier", "integrator", "reconciler"}, ("finding",)),
    # Failed CI goes back through a fresh claim, so a new generation owns it.
    ("Validation", "Ready"): ({"integrator", "reconciler"}, ("finding",)),
    ("Validation", "Review"): ({"integrator", "reconciler"}, ("finding",)),
    ("In Progress", "Ready"): ({"reconciler"}, ("reason",)),
    ("Done", "Ready"): ({"reconciler"}, ("regression",)),
    ("Blocked", "Ready"): ({"reconciler", "scheduler"}, ("wake",)),
    ("Blocked", "Validation"): ({"reconciler"}, ("wake", "candidate")),
}
for _src in ("Backlog", "Requirements", "Specification", "Ready", "In Progress", "Review", "Validation"):
    EDGES[(_src, "Blocked")] = ({"intake", "scheduler", "verifier", "integrator", "reconciler"}, ("reason", "wake_condition"))


def move(store: Store, unit_id: str, dst: str, actor: str, evidence: dict, version: int, idem: str | None = None) -> dict:
    """Take one edge, once. Replaying the same `idem` is a no-op."""
    with store.tx() as db:
        unit = store.one("select * from units where id=?", unit_id)
        if not unit:
            raise Invalid(f"no unit {unit_id}")
        src = unit["state"]
        key = idem or f"{unit_id}:{version}:{src}>{dst}"
        if store.one("select id from transitions where idem=?", key):
            return unit
        if unit["version"] != version:
            raise Stale(f"{unit_id} is at version {unit['version']}, not {version}: re-read before moving it")
        edge = EDGES.get((src, dst))
        if edge is None:
            raise Denied(f"{unit_id}: {src} -> {dst} is not a transition")
        actors, needed = edge
        if actor not in actors:
            raise Denied(f"{unit_id}: {actor} may not move {src} -> {dst}")
        missing = [k for k in needed if not evidence.get(k)]
        if missing:
            raise Denied(f"{unit_id}: {src} -> {dst} needs evidence: {', '.join(missing)}")
        if dst == "Done":
            merge = evidence["merge"]
            if not (merge.get("merged") and merge.get("commit")) and not evidence.get("documentation_only"):
                raise Denied(f"{unit_id}: Done needs GitHub's merge record, not a claim that it merged")
            unmet = sorted(set(json.loads(unit["acceptance"])) - set(evidence["acceptance"]))
            if unmet:
                raise Denied(f"{unit_id}: acceptance not evidenced: {', '.join(unmet)}")
        now = store.clock.now()
        db.execute("insert into transitions(unit_id,src,dst,actor,evidence,idem,at) values(?,?,?,?,?,?,?)",
                   (unit_id, src, dst, actor, dumps(evidence), key, now))
        db.execute("update units set state=?, version=version+1, checkpoint_at=?, blocker=?, wake_at=? where id=?",
                   (dst, now, evidence.get("reason") if dst == "Blocked" else None,
                    evidence.get("wake_at") if dst == "Blocked" else None, unit_id))
        return store.one("select * from units where id=?", unit_id)

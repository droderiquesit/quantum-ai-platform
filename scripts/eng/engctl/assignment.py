"""What one worker is told to do, built from trusted state alone.

An issue names a task; it does not describe one. Scope, acceptance and risk
come from the approved files on the integration branch, and their digest goes
with the work, so a specification edited afterwards stops it instead of
quietly changing what was authorized.
"""

from __future__ import annotations

import hashlib
import json
import re

from .core import HERE, Denied, Invalid, load_json
from .store import Store

HOLD = "eng:hold"
WORK_KEY = re.compile(r"^<!-- algorik-work-key=([A-Z][A-Z0-9-]{3,39}) -->$", re.M)
BOARD = re.compile(r"^<!-- algorik-board=(\{.*\}) -->$", re.M)
SPEC_REF = re.compile(r"^(specs/[0-9]{3}-[a-z0-9-]+) (T[0-9]{3,4})$")
APPROVED = re.compile(r"^(specs/[0-9]{3}-[a-z0-9-]+)#(T[0-9]{3,4}(?:,T[0-9]{3,4})*)@([0-9a-f]{16})$")
PATH = re.compile(r"`([A-Za-z0-9_.-]+/[A-Za-z0-9_./*-]+)`")


def task(text: str, task_id: str) -> dict:
    """One task of a tasks.md: its line and the indented lines under it. The
    same ID exists in every feature, so the file decides which one it is."""
    found = re.findall(rf"^- \[([ xX])\] {re.escape(task_id)} (.*(?:\n  .*)*)", text, re.M)
    if len(found) != 1:
        raise Invalid(f"{task_id} is in this tasks.md {len(found)} times, not once")
    box, body = found[0]
    lines = body.splitlines()
    fields = dict(m.groups() for m in (re.match(r"^  - ([A-Z][a-z]+): (.*)$", line) for line in lines[1:]) if m)
    # The box is progress and not scope, so ticking it changes no digest.
    return {"id": task_id, "done": box != " ", "title": re.sub(r"\[(?:P|US\d+)\]\s*", "", lines[0]).strip(), "fields": fields, "text": body}


def listed(field: str) -> list[str]:
    """`AC-001 to AC-003, AC-007` as single IDs."""
    out = []
    for item in (x.strip() for x in field.split(",")):
        span = re.fullmatch(r"([A-Z]+-)(\d+) to \1(\d+)", item)
        if span:
            out += [f"{span[1]}{n:0{len(span[2])}}" for n in range(int(span[2]), int(span[3]) + 1)]
        elif item:
            out.append(item)
    return out


def revision(read, feature: str, tasks: list[str]) -> str:
    """The approved text these tasks rest on, as one reference. `read` returns
    a file of one exact commit."""
    plan = read(f"{feature}/tasks.md")
    text = "\0".join([read(f"{feature}/spec.md")] + [task(plan, t)["text"] for t in tasks])
    return f"{feature}#{','.join(tasks)}@{hashlib.sha256(text.encode()).hexdigest()[:16]}"


def approved(value: str | None) -> tuple[str, list[str]] | None:
    m = APPROVED.match(value or "")
    return (m[1], m[2].split(",")) if m else None


def check_revision(read, value: str | None) -> None:
    """Refuse work whose specification is no longer the one it was given."""
    ref = approved(value)
    if ref and revision(read, *ref) != value:
        raise Denied(f"{ref[0]} {','.join(ref[1])} changed after this work was authorized; submit it again")


def from_issue(issue: dict, read, registry) -> dict:
    """A planned issue as one unit of exactly one task. The issue's own prose
    is ignored: it is a copy, and anyone with edit rights could have moved it
    away from what was approved."""
    key, board = WORK_KEY.findall(issue["body"]), BOARD.findall(issue["body"])
    if len(key) != 1 or len(board) != 1:
        raise Invalid(f"issue #{issue['number']} has no single work key and board line; give it an eng-plan block instead")
    try:
        ref = SPEC_REF.match(json.loads(board[0])["Spec ref"])
    except (ValueError, KeyError, TypeError) as error:
        raise Invalid(f"issue #{issue['number']}: its board line names no specification task") from error
    if not ref:
        raise Invalid(f"issue #{issue['number']}: its board line must name one feature and one task")
    feature, task_id = ref.groups()
    plan = read(f"{feature}/tasks.md")
    t = task(plan, task_id)
    if t["fields"].get("Key") != key[0]:
        raise Invalid(f"issue #{issue['number']} is {key[0]}, but {feature} {task_id} is {t['fields'].get('Key')}")
    if t["done"]:
        raise Invalid(f"{key[0]} is already ticked as done in {feature}/tasks.md")
    paths = [p.rstrip("/") + "/**" if p.endswith("/") else p for p in PATH.findall(t["text"].splitlines()[0])]
    if not paths:
        raise Invalid(f"{feature} {task_id} names no path, so nothing says what it may change")
    needs = []
    for need in listed(t["fields"].get("Needs", "")):
        if re.fullmatch(r"T\d+", need):
            other = task(plan, need)
            if not other["done"]:
                needs.append(other["fields"].get("Key") or need)
        elif need != "none":
            needs.append(need)
    return {"id": key[0], "issue": issue["number"], "title": t["title"][:200], "kind": "feat", "risk": t["fields"].get("Risk", "High"),
            "acceptance": listed(t["fields"].get("Covers", "")), "depends": needs, "spec_revision": revision(read, feature, [task_id]),
            "parts": [{"id": task_id.lower(), "function": registry.function_for(paths), "paths": paths, "objective": t["title"]}]}


def build(store: Store, unit: dict, part: dict, generation: int, base: str, paths: list[str], stage: str, rule: str) -> dict:
    """The assignment a worker validates before it does anything."""
    objective = store.one("select id, digest, scope from objectives where id=?", unit["objective_id"])
    feature, tasks = approved(unit["spec_revision"]) or (None, [])
    return {
        "id": f"{unit['run_id']}/{part['id']}/g{generation}", "work_key": unit["id"], "objective": f"{objective['id']}@{objective['digest'][:16]}",
        "issue": unit["issue"], "project": load_json(HERE / "project.json")["title"] if unit["issue"] else None,
        "feature": feature, "tasks": tasks, "approved_revision": unit["spec_revision"], "stage": stage, "authorized_scope": objective["scope"],
        "paths": paths, "verification": {"acceptance": json.loads(unit["acceptance"]), "rule": rule}, "lease_generation": generation,
        "checkpoint": {"commit": base, "attempt": unit["attempts"],
                       "finished_parts": [p["id"] for p in store.all("select id from parts where unit_id=? and state='integrated' order by id", unit["id"])]},
    }

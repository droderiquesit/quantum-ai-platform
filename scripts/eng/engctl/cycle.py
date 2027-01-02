"""One bounded cycle: claim, fan out, integrate, verify, review, publish.

The dispatcher is a plain loop. Two model calls may overlap in worker threads;
everything that changes a branch, the store or GitHub happens here, one step
at a time.
"""

from __future__ import annotations

import concurrent.futures as futures
import json
import pathlib
import re
import threading
import time
import uuid

from . import assignment, capacity, scheduler
from .branches import Branches
from .core import GENERATED, Blocked, Denied, EngError, Policy, Stale, iso
from .git import Git, GitError
from .registry import Registry
from .states import move
from .store import Store, dumps
from .worker import DENIED, READ_TOOLS, RESULT_SCHEMA, REVIEW_SCHEMA, SPEC_TOOLS, WRITE_TOOLS, accept_part, check_model, check_schema, in_scope, sweep


ASSERTS = re.compile(r"assert|expect\(|#\[(?:[a-z_]+::)*test|^\s*(?:async )?fn \w+\(\)|should_panic|\btest\(")


def test_lines(git: Git, base: str, head: str) -> dict[str, list[str]]:
    """What a commit added that makes a test one, by file."""
    out: dict[str, list[str]] = {}
    path = ""
    for line in git.run("diff", "--no-renames", "--unified=0", base, head).stdout.splitlines():
        if line.startswith("+++ "):
            path = line[6:]
        elif line.startswith("+") and path.endswith((".rs", ".ts", ".tsx", ".py", ".mjs")) and ASSERTS.search(line[1:]):
            out.setdefault(path, []).append(line[1:].strip())
    return out


def writers(parts: list[dict]) -> list[dict]:
    """The parts a failure goes back to. Code that fails a test is mended in
    the code, so the part that wrote the tests comes only when it is alone."""
    return [p for p in parts if p["id"] != "tests"] or parts


def reviews_needed(unit: dict) -> list[str]:
    return ["reviewer"] + (["security-reviewer"] if unit["risk"] in ("High", "Restricted") else [])


def plain(text: str) -> str:
    """Words a candidate's code may have chosen, for a public page: they name
    nobody and link nowhere."""
    return re.sub(r"@(?=\w)|://|\]\(", " ", str(text))[:3000]


class Engine:
    def __init__(self, store: Store, policy: Policy, registry: Registry, git: Git, remote: str, github, worker, verify, root: pathlib.Path,
                 publishing: bool = True, require_qualified: bool = True, prove=None, only: str | None = None, outside: list[str] = (), poll: float = 1.0, external_control=lambda: None, machine: int | None = None, share=lambda why: None,
                 stage: str = "all", relock=None):
        self.store, self.policy, self.registry, self.git, self.remote = store, policy, registry, git, remote
        self.github, self.worker, self.verify, self.root = github, worker, verify, root
        self.publishing, self.require_qualified, self.poll, self.external_control = publishing, require_qualified, poll, external_control
        self.machine, self.share = machine, share
        # `only`: this process works on one ticket; other machines have the rest.
        self.prove, self.only = prove, only
        # `work` writes and runs candidate code and leaves the review to another
        # machine; `review` only reads. What ran beside a candidate's code could
        # have been forged by it. `all` is a person's own machine.
        self.stage, self.relock, self.handed = stage, relock, set()
        # Models outside the Claude plan that this ticket was granted, one part each.
        self.outside = list(outside)
        self.budget = capacity.Budget(store, policy)
        self.branches = Branches(store, policy, git, remote, root)
        self.cycle_id = f"c-{uuid.uuid4().hex[:10]}"
        self.held: dict[str, int] = {}
        self.events: list[dict] = []
        self.spans: list[dict] = []
        self.progress = 0

    # --- control ------------------------------------------------------------
    def control(self) -> str:
        """The strictest of the local control and one set from elsewhere."""
        order = ["running", "draining", "paused", "stopped"]
        values = [self.store.control("automation"), self._elsewhere()]
        return max(values, key=lambda v: order.index(v) if v in order else 3)

    def _elsewhere(self) -> str:
        """The remote switch, asked at most every 15 seconds: workers poll this."""
        now = time.monotonic()
        if self._asked is None or now - self._asked[0] > 15:
            self._asked = (now, self.external_control() or "running")
        return self._asked[1]

    def cancelled(self) -> bool:
        return self.control() in ("paused", "stopped")

    def _may_write(self, unit_id: str) -> int:
        """Checked immediately before every external write."""
        self._asked = None
        if self.control() not in ("running", "draining"):
            raise Denied(f"automation is {self.control()}; no external write")
        generation = self.held.get(unit_id)
        if generation is None:
            raise Stale(f"{unit_id} is not held by this cycle")
        scheduler.check_lease(self.store, unit_id, generation)
        return generation

    def note(self, unit_id: str, what: str, **more) -> None:
        if "waiting" not in what:
            self.progress += 1
        self.events.append({"unit": unit_id, "event": what, "at": iso(self.store.clock.now()), **more})

    def _unit(self, unit_id: str) -> dict:
        return self.store.one("select * from units where id=?", unit_id)

    def _own(self, unit_id: str) -> None:
        """Inside a transaction: this cycle still holds the unit. A controller
        whose lease ran out keeps looping until it notices, and without this
        it could block or advance the unit its replacement is working on."""
        generation = self.held.get(unit_id)
        if generation is None:
            raise Stale(f"{unit_id} is not held by this cycle")
        scheduler.check_lease(self.store, unit_id, generation)

    def _move(self, unit_id: str, dst: str, actor: str, evidence: dict) -> dict:
        with self.store.tx():
            self._own(unit_id)
            return move(self.store, unit_id, dst, actor, evidence, self._unit(unit_id)["version"])

    def _set(self, unit_id: str, **cols) -> None:
        with self.store.tx() as db:
            if unit_id in self.held:
                self._own(unit_id)
            elif all(self._unit(unit_id)[c] == v for c, v in cols.items()):
                # Waiting is no news. A new time alone would be a new commit of
                # the shared state on every wake.
                return
            db.execute(f"update units set {','.join(f'{c}=?' for c in cols)}, checkpoint_at=? where id=?", (*cols.values(), self.store.clock.now(), unit_id))

    # --- the cycle --------------------------------------------------------------
    def run(self, objective_id: str | None = None) -> dict:
        """One cycle. Returns what happened and why it ended; it never waits
        for CI, a reset or a person."""
        state = self.control()
        if state in ("paused", "stopped"):
            return self._report(f"automation is {state}")
        if self.only is None:
            for unit_id in scheduler.expire(self.store, self.policy):
                self.note(unit_id, "lease expired, requeued")
            scheduler.reconcile_blocks(self.store)
        if self.publishing:
            self.follow_up()
        started = self.store.clock.now()
        limit = self.policy.limits["review_minutes" if self.stage == "review" else "cycle_minutes"] * 60
        running: dict[futures.Future, dict] = {}
        ended = "no eligible work"
        beating = threading.Event()
        threading.Thread(target=self._heartbeat, args=(beating,), daemon=True).start()
        pool = futures.ThreadPoolExecutor(max_workers=max(1, self.policy.limits["model_calls"]))
        try:
            while True:
                now = self.store.clock.now()
                state = self.control()
                if state in ("paused", "stopped"):
                    ended = f"automation is {state}"
                    break
                if now - started > limit:
                    ended = "cycle time limit; checkpointed"
                    break
                if self.stage != "review" and not self.branches.room({j["path"] for j in running.values() if "path" in j}):
                    ended = "this machine's disk is nearly full; checkpointed"
                    break
                self._claim_more(objective_id)
                before = self.progress
                reason = self._dispatch(pool, running)
                if not running:
                    # A failed check or a new review moved something without
                    # starting a worker; look again. Repeats of one failure
                    # open its circuit, so this ends.
                    if self.progress != before:
                        continue
                    ended = reason or ended
                    break
                done, _ = futures.wait(running, timeout=self.poll, return_when=futures.FIRST_COMPLETED)
                for future in done:
                    self._finish(running.pop(future), future)
        finally:
            # Workers poll `cancelled`; whatever they return now is not used.
            self._ending = True
            beating.set()
            pool.shutdown(wait=True, cancel_futures=True)
            for future, job in running.items():
                self._abandon(job, future)
            for unit_id in list(self.held):
                self._checkpoint(unit_id)
        return self._report(ended)

    _ending = False
    _asked: tuple[float, str] | None = None

    def publish_ready(self, hold: bool = False) -> dict:
        """Reconcile, then publish reviewed units. Starts no worker. With
        `hold` the commits are saved and nothing is published."""
        state = self.control()
        if state in ("paused", "stopped"):
            return self._report(f"automation is {state}")
        for unit in self.store.all("select id from units where branch is not null and pr is null and state!='Done' order by id"):
            if self.only not in (None, unit["id"]):
                continue
            try:
                self.branches.save(unit["id"])
            except EngError as error:
                self.note(unit["id"], "unpublished commits were not saved", reason=str(error)[:300])
        if hold:
            return self._report("on hold; its work is kept")
        if self.only is None:
            self.follow_up()
        # Of objectives still active: a paused one keeps its work and waits.
        for unit in self.store.all("select u.* from units u join objectives o on o.id=u.objective_id where o.status='active' and u.state='Validation' and u.pr is null order by u.id"):
            if self.only not in (None, unit["id"]):
                continue
            try:
                self.held[unit["id"]] = generation = scheduler.claim_unit(self.store, self.policy, unit["id"], self.cycle_id)
                self.branches.prepare(self._unit(unit["id"]), generation)
            except EngError as error:
                self.note(unit["id"], "not published", reason=str(error))
                self._drop(unit["id"])
                continue
            self.share(f"claim {unit['id']}")
            self._publish(unit["id"])
        return self._report("published what was reviewed")

    def _heartbeat(self, stop: threading.Event) -> None:
        """Keep leases alive while the main loop runs a long check."""
        while not stop.wait(self.policy.limits["heartbeat_seconds"]):
            for unit_id, generation in list(self.held.items()):
                try:
                    scheduler.renew(self.store, self.policy, unit_id, generation)
                except Exception as error:
                    # Any one failure is survivable; a dead heartbeat is not.
                    # If the lease did lapse, the next write refuses.
                    self.note(unit_id, "heartbeat missed", reason=str(error)[:200])

    def _report(self, ended: str) -> dict:
        overlaps = [(a, b) for i, a in enumerate(self.spans) for b in self.spans[i + 1:]
                    if a["worker"] != b["worker"] and a["start"] < b["end"] and b["start"] < a["end"]]
        return {"cycle": self.cycle_id, "ended": ended, "events": self.events, "model_calls": len(self.spans),
                "peak_concurrency": 2 if overlaps else (1 if self.spans else 0), "spans": self.spans}

    def _claim_more(self, objective_id: str | None) -> None:
        for unit in scheduler.waiting(self.store):
            if unit["id"] in self.held or objective_id and unit["objective_id"] != objective_id or self.only not in (None, unit["id"]):
                continue
            if unit["state"] == "Validation" and not self.publishing or unit["id"] in self.handed or self.stage == "review" and unit["state"] != "Review":
                continue
            try:
                generation = scheduler.claim_unit(self.store, self.policy, unit["id"], self.cycle_id)
            except (Blocked, Denied):
                continue
            self.held[unit["id"]] = generation
            self.budget.reconcile_uncertain(unit["id"])
            try:
                row = self.branches.prepare(self._unit(unit["id"]), generation)
            except EngError as error:
                self._block(unit["id"], str(error), "the branch state is reconciled")
                continue
            # What was made since the last push is the head; the registry names
            # what GitHub has.
            self._set(unit["id"], head_oid=self._unit(unit["id"])["head_oid"] or row["expected_oid"], next_action="dispatch parts")
            # Where several machines share one state ref, the claim is written
            # there before any model runs; losing that race ends this cycle.
            self.share(f"claim {unit['id']}")
            self.note(unit["id"], "claimed", generation=generation, branch=row["ref"].removeprefix("refs/heads/"))

    def _block(self, unit_id: str, reason: str, wake: str, wake_at: float | None = None) -> None:
        try:
            self._move(unit_id, "Blocked", "scheduler", {"reason": reason[:400], "wake_condition": wake, "wake_at": wake_at})
        except Stale as stale:
            self._lost(unit_id, stale)
            return
        self._set(unit_id, next_action=wake)
        self.note(unit_id, "blocked", reason=reason[:400], wake=wake)
        self._drop(unit_id)

    def _lost(self, unit_id: str, why: Exception) -> None:
        """Not ours to release. An expired lease stays marked active until
        `expire` finds it, and that is what puts the unit back in the queue."""
        self.note(unit_id, "lease lost", reason=str(why))
        self.held.pop(unit_id, None)

    def _drop(self, unit_id: str) -> None:
        generation = self.held.pop(unit_id, None)
        if generation is not None:
            scheduler.release(self.store, unit_id, generation)

    def _checkpoint(self, unit_id: str) -> None:
        """End of cycle with work left: keep every commit, give up the lease."""
        generation = self.held[unit_id]
        with self.store.tx() as db:
            try:
                self._own(unit_id)
            except Stale as stale:
                self._lost(unit_id, stale)
                return
            unit = self._unit(unit_id)
            db.execute("update parts set state='pending', session=null where unit_id=? and state='running'", (unit_id,))
            self._drop(unit_id)
            if unit["state"] == "In Progress":
                move(self.store, unit_id, "Ready", "reconciler", {"reason": f"checkpoint at generation {generation}"}, unit["version"])
        self.note(unit_id, "checkpointed", state=self._unit(unit_id)["state"])

    # --- dispatch ------------------------------------------------------------------
    def _dispatch(self, pool, running: dict) -> str | None:
        """Start what may start. Returns why nothing more did."""
        reason = None
        for unit_id in list(self.held):
            try:
                reason = self._dispatch_unit(pool, running, unit_id) or reason
            except Stale as stale:
                self._lost(unit_id, stale)
            except GitError as error:
                self._block(unit_id, str(error), "git answers again", self.store.clock.now() + 3600)
            except EngError as error:
                # One unit's trouble must not end the cycle for the others.
                self._block(unit_id, str(error), "a person resolves the refusal")
        return reason

    def _dispatch_unit(self, pool, running: dict, unit_id: str) -> str | None:
        reason = None
        with self.store.tx():
            self._own(unit_id)
            unit = self._unit(unit_id)
            parts = scheduler.unit_parts(self.store, unit_id)
        if any(j["unit"] == unit_id and j["kind"] == "review" for j in running.values()):
            return None
        if unit["state"] == "Validation":
            self._publish(unit_id)
            return None
        if self.stage == "review" and unit["state"] != "Review":
            self._checkpoint(unit_id)  # findings; the next run's writer takes them up
            return None
        if all(p["state"] == "integrated" for p in parts):
            if not any(j["unit"] == unit_id for j in running.values()):
                return self._to_review(pool, running, unit_id)
            return None
        done = {p["id"] for p in parts if p["state"] == "integrated"}
        plan = scheduler.plan_parallel(self.policy, [{**p, "depends": [d for d in p["depends"] if d not in done]} for p in parts if p["id"] not in done])
        for part in parts:
            if part["state"] != "pending" or not set(part["depends"]) <= done:
                continue
            if not plan["parallel"] and any(j["unit"] == unit_id for j in running.values()):
                break
            busy = len(running)
            writers = sum(1 for j in running.values() if j["kind"] == "part")
            waiting = any(self._unit(h)["state"] == "Review" for h in self.held)
            room = scheduler.slots(self.store, self.policy, 1, busy, writers, waiting, self.cycle_id, unit["objective_id"], self.machine)
            if room["slots"] < 1:
                reason = f"waiting on {room['binding']} (account {room['account']})"
                break
            try:
                self._start_part(pool, running, unit, part)
            except Blocked as error:
                reason = str(error)
                self.note(unit_id, "part waiting", part=part["id"], reason=reason)
            except Stale:
                raise
            except EngError as error:
                self._block(unit_id, str(error), "a person resolves the refusal")
                break
        return reason

    def _packet(self, unit: dict, function: str, part: dict, base: str, root: pathlib.Path, route: dict, tokens: int, expected: str, rule: str, refs: list[str], stage: str = "implementation") -> dict:
        objective = self.store.one("select * from objectives where id=?", unit["objective_id"])
        f = self.registry.resolve(function)
        limits = self.policy.limits
        return {
            "run_id": unit["run_id"], "unit_id": unit["id"], "part_id": part["id"], "attempt": unit["attempts"], "lease_generation": self.held[unit["id"]],
            "deadline": self.store.clock.now() + limits["worker_minutes"] * 60, "repository_id": self.policy.repository["id"], "base_oid": base,
            "contract_revision": unit["spec_revision"], "dependency_oids": [p["result_oid"] for p in scheduler.unit_parts(self.store, unit["id"]) if p["id"] in part["depends"]],
            "objective_ref": f"{objective['id']}@{objective['digest'][:16]}", "objective": f"{unit['title']}: {part['objective']}",
            "acceptance_ids": json.loads(unit["acceptance"]), "exclusions": json.loads(objective["exclusions"]), "risk": unit["risk"], "sensitivity": objective["sensitivity"],
            "function": function, "agent_id": f["agent_name"], "skill_ids": [s["name"] for s in f["skills"]], "model_route": route["name"],
            "permitted_tools": (WRITE_TOOLS + (SPEC_TOOLS if any(k["name"].startswith("speckit-") for k in f["skills"]) else [])) if f["writes"] else READ_TOOLS, "denied_actions": DENIED, "read_scope": ["**"], "write_scope": part["paths"] if f["writes"] else [],
            "resource_claims": part["resources"], "worker_root": str(root), "input_refs": refs, "test_commands": ["see CLAUDE.md, Commands"],
            "expected_output": expected, "verification_rule": rule, "turn_cap": f["turns"] or limits["worker_turns"], "input_cap": tokens * 4 // 5, "output_cap": tokens - tokens * 4 // 5,
            "cost_cap": limits["incremental_api_usd"], "time_cap": limits["worker_minutes"] * 60,
            "stop_conditions": ["acceptance holds", "a cap is reached", "an unresolved contract or permission question"],
            "assignment": assignment.build(self.store, unit, part, self.held[unit["id"]], base, part["paths"] if f["writes"] else [], stage, rule),
        }

    def _start_part(self, pool, running: dict, unit: dict, part: dict) -> None:
        generation = self.held[unit["id"]]
        objective = self.store.one("select * from objectives where id=?", unit["objective_id"])
        assignment.check_revision(lambda path: self.git.run("show", f"{unit['head_oid']}:{path}").stdout, unit["spec_revision"])
        finding = json.loads(part["evidence"]) if part["evidence"] else None
        route_name = self.registry.functions[part["function"]]["route"]
        if finding and finding.get("escalate"):
            route_name = self.registry.functions[part["function"]]["escalation"] or route_name
        route = (self._outside(unit, objective) if not finding else None) or self.registry.route(route_name, objective["sensitivity"], require_qualified=self.require_qualified)
        if missing := self.worker.available(route):
            raise Blocked(missing)
        scheduler.claim_resources(self.store, unit["id"], part["id"], generation, part["paths"], part["resources"])
        try:
            rid = self.budget.reserve(unit["id"], unit["objective_id"], generation, self.cycle_id, self.policy.limits["part_tokens"])
        except Blocked:
            scheduler.release_resources(self.store, unit["id"], part["id"], generation)
            raise
        base = unit["head_oid"]
        try:
            path = self.branches.child(unit, f"{part['id']}-{uuid.uuid4().hex[:4]}", generation, base)
        except EngError:
            self.budget.release_unused(rid, generation)
            scheduler.release_resources(self.store, unit["id"], part["id"], generation)
            raise
        refs = [f"finding: {json.dumps(finding)}"] if finding else []
        packet = self._packet(unit, part["function"], part, base, path, route, self.policy.limits["part_tokens"], self.registry.functions[part["function"]]["output"],
                              "diff inside write_scope, then the combined candidate's checks and an independent review", refs)
        with self.store.tx() as db:
            db.execute("update parts set state='running', generation=?, base_oid=? where unit_id=? and id=?", (generation, base, unit["id"], part["id"]))
        self._submit(pool, running, {"kind": "part", "unit": unit["id"], "part": part, "packet": packet, "rid": rid, "route": route, "path": path, "generation": generation}, RESULT_SCHEMA)

    def _outside(self, unit: dict, objective: dict) -> dict | None:
        """A free or low-cost model for a first attempt at ordinary work. Risky
        work, and anything that came back once, is Claude's."""
        while self.outside and unit["risk"] in ("Low", "Standard"):
            name = self.outside.pop(0)
            try:
                route = self.registry.route(name, objective["sensitivity"])
            except EngError:
                continue
            if not self.worker.available(route):
                return route
        return None

    def _submit(self, pool, running: dict, job: dict, schema: dict) -> None:
        job["worker"] = f"W-{uuid.uuid4().hex[:6]}"
        clock = self.store.clock

        def call():
            job["start"] = time.monotonic()
            try:
                return self.worker.run(job["packet"], schema, lambda: self._ending or self.cancelled())
            finally:
                job["end"] = time.monotonic()

        running[pool.submit(call)] = job
        self.note(job["unit"], f"{job['kind']} started", worker=job["worker"], part=job["packet"]["part_id"], route=job["route"]["name"], model=job["route"]["model"], at_clock=iso(clock.now()))

    # --- results --------------------------------------------------------------------
    def _account(self, job: dict, run: dict | None) -> None:
        result = (run or {}).get("result")
        calls = capacity.usage_from_result(self.store, result) if result else None
        if calls is None and (run or {}).get("observed_tokens"):
            # Killed before its result: charge what the stream showed, or the
            # bound if that is more, and never less than either.
            tokens = max(run["observed_tokens"], self.store.one("select tokens from reservations where id=?", job["rid"])["tokens"])
            calls = [{"id": "stream", "model": (run.get("model") or "unknown"), "input": tokens, "cache_read": 0, "cache_create": 0, "output": 0, "usd_micro": None, "measured": 0}]
        outside = job["route"]["provider"] != "claude"
        if outside and calls:
            # The CLI prices an unknown model by guess; this is what its seller asks.
            calls = [{**c, "usd_micro": round((run or {}).get("usd", 0) * 1_000_000) if i == 0 else 0} for i, c in enumerate(calls)]
        self.budget.settle(job["rid"], job["generation"], calls, provider=job["route"]["provider"], session=(result or {}).get("session_id"), seconds=(run or {}).get("seconds"))
        for info in [] if outside else (run or {}).get("limits", []):
            capacity.ingest_rate_event(self.store, info)
        if "end" in job:
            self.spans.append({"worker": job["worker"], "unit": job["unit"], "kind": job["kind"], "start": job["start"], "end": job["end"],
                               "route": job["route"]["name"], "model": (run or {}).get("model") or "unknown", "scope": job["packet"]["write_scope"]})

    def _abandon(self, job: dict, future) -> None:
        run = future.result() if future.done() and not future.cancelled() and future.exception() is None else None
        if "start" not in job:
            self.budget.release_unused(job["rid"], job["generation"])
        else:
            self._account(job, run)
        self.branches.drop_builds(job["path"])
        self._retire_child(job)
        self.note(job["unit"], "worker stopped", worker=job["worker"])

    def _retire_child(self, job: dict, integrated: bool = False) -> None:
        """Drop a scratch worktree only when its result is in the canonical
        branch or it holds nothing. Rejected work stays for a person."""
        git = self.git.at(job["path"])
        if integrated or (not git.status() and git.out("rev-parse", "HEAD") == job["packet"]["base_oid"]):
            self.branches.remove_worktree(str(job["path"]), scheduler.host_id())
        else:
            self.note(job["unit"], "scratch work kept", path=job["path"].name)

    def _finish(self, job: dict, future) -> None:
        unit_id = job["unit"]
        error = future.exception()
        run = None if error else future.result()
        self._account(job, run)
        self.branches.drop_builds(job["path"])
        try:
            scheduler.check_lease(self.store, unit_id, job["generation"])
            if self.held.get(unit_id) != job["generation"]:
                raise Stale(f"{unit_id} moved on")
        except Stale as stale:
            self.note(unit_id, "late result refused", reason=str(stale))
            self.held.pop(unit_id, None)
            self._retire_child(job)
            return
        try:
            if error:
                raise error if isinstance(error, EngError) else Blocked(f"worker failed: {error}")
            if run["ended"] != "exit" or run["is_error"] or run["output"] is None:
                raise Blocked(f"worker ended without a usable result ({run['ended']})")
            check_model(job["route"], run)
            if job["kind"] == "review":
                self._reviewed(job, run)
            else:
                self._integrate(job, run)
        except Stale as stale:
            self._retire_child(job)
            self._lost(unit_id, stale)
        except EngError as problem:
            self._retire_child(job)
            try:
                self._failed(job, str(problem))
            except Stale as stale:
                self._lost(unit_id, stale)

    def _failed(self, job: dict, problem: str, owner: str | None = None, test: str = "", detail: dict | None = None) -> None:
        """Send one failure back to the part that owns it, within its limits."""
        unit_id = job["unit"]
        part_id = owner or job["packet"]["part_id"]
        scheduler.release_resources(self.store, unit_id, job["packet"]["part_id"], job["generation"])
        sig = scheduler.signature(job["kind"], problem, test, f"{unit_id}/{part_id}")
        verdict = scheduler.note_failure(self.store, self.policy, sig, unit_id, problem)
        self.note(unit_id, "failed", part=part_id, reason=problem[:300], next=verdict)
        if verdict == "open":
            self._block(unit_id, f"circuit open after repeated failure {sig}: {problem}", "new evidence or a changed input")
            return
        if job["kind"] == "review" and owner is None:
            return
        evidence = dumps({"problem": problem[:600], "test": test, "escalate": verdict == "escalate", **(detail or {})})
        with self.store.tx() as db:
            self._own(unit_id)
            db.execute("update parts set state='pending', evidence=? where unit_id=? and id=?", (evidence, unit_id, part_id))

    def _integrate(self, job: dict, run: dict) -> None:
        """Bring one part's commit onto the canonical branch, or send it back."""
        unit_id, packet = job["unit"], job["packet"]
        done = accept_part(self.git.at(job["path"]), self.policy, self.registry, packet, run["output"])
        unit = self._unit(unit_id)
        canonical = self.git.at(unit["worktree"])
        if canonical.out("rev-parse", "HEAD") != unit["head_oid"] or canonical.status():
            raise Denied("the canonical worktree is not at its recorded head")
        picked = canonical.run("cherry-pick", "--allow-empty-message", done["oid"], check=False)
        if picked.returncode:
            canonical.run("cherry-pick", "--abort", check=False)
            raise Blocked("the result conflicts with a part already integrated")
        head = canonical.out("rev-parse", "HEAD")
        red = None
        if packet["part_id"] == "tests" and (command := self._proof(unit, head)):
            try:
                red = self._fails_first(canonical, packet["base_oid"], head, command)
            except EngError:
                # The canonical branch keeps only what was accepted.
                canonical.run("reset", "--hard", unit["head_oid"])
                raise
        self._advance(unit_id, job["generation"], head)
        with self.store.tx() as db:
            db.execute("update parts set state='integrated', result_oid=?, session=?, evidence=? where unit_id=? and id=?",
                       (head, (run["result"] or {}).get("session_id"), red and dumps({"red": red, "commit": head, "base": packet["base_oid"]}), unit_id, packet["part_id"]))
        scheduler.release_resources(self.store, unit_id, packet["part_id"], job["generation"])
        self._retire_child(job, integrated=True)
        self.note(unit_id, "integrated", part=packet["part_id"], head=head[:12], paths=done["paths"])

    def _proof(self, unit: dict, commit: str) -> str | None:
        if self.prove is None:
            return None
        return assignment.proof_of(lambda path: self.git.run("show", f"{commit}:{path}").stdout, unit["spec_revision"])

    def _fails_first(self, git: Git, base: str, head: str, command: str) -> str:
        """A test that passes before the work exists would pass without it."""
        if not test_lines(git, base, head):
            raise Blocked("the first part adds no test")
        seen = self.prove(git.path, command)
        if seen["ok"]:
            raise Blocked(f"`{command}` passes before the behaviour exists ({seen['ran']} tests ran); write tests that fail without it")
        return seen["tail"][:400]

    def _holds(self, unit: dict, git: Git, head: str) -> dict | None:
        """The same proof on the finished candidate, with every assertion of the
        first part still in place. Returns what is wrong, or None."""
        command = self._proof(unit, head)
        if not command:
            return None
        first = next((p for p in scheduler.unit_parts(self.store, unit["id"]) if p["id"] == "tests" and p["evidence"]), None)
        kept = json.loads(first["evidence"]) if first else {}
        if "red" in kept:
            for path, lines in test_lines(git, kept["base"], kept["commit"]).items():
                text = "".join(git.run("show", f"{head}:{path}", check=False).stdout.split())
                gone = [x for x in lines if "".join(x.split()) not in text]
                if gone:
                    return {"message": f"{path} no longer has what the first tests asserted: {gone[0][:200]}", "test": "tests first", "path": path}
        try:
            seen = self.prove(git.path, command)
        except Blocked as error:
            return {"message": str(error), "test": "proof", "path": ""}
        if seen["ok"] and seen["ran"]:
            return None
        return {"message": f"`{command}` " + ("ran no test" if seen["ok"] else f"fails: {seen['tail']}"), "test": "proof", "path": ""}

    def _advance(self, unit_id: str, generation: int, head: str) -> None:
        with self.store.tx() as db:
            scheduler.check_lease(self.store, unit_id, generation)
            # A new head is a new candidate: its checks, review and published
            # state all start again. The registry still holds the PR number.
            db.execute("update units set head_oid=?, checks=null, review=null, pr=null where id=?", (head, unit_id))
            db.execute("update registry set expected_oid=case when pr is null then ? else expected_oid end, reviewed_oid=null where unit_id=? and state='active'", (head, unit_id))

    # --- verification ----------------------------------------------------------------
    def _to_review(self, pool, running: dict, unit_id: str) -> str | None:
        """Combine with the current base, run the checks on that exact tree,
        then ask someone who did not write it."""
        unit = self._unit(unit_id)
        if self.stage != "review":
            try:
                self._sync_base(unit_id)
            except EngError as error:
                self._block(unit_id, str(error), "the conflict with the integration branch is resolved")
                return None
        unit = self._unit(unit_id)
        if any(p["state"] != "integrated" for p in scheduler.unit_parts(self.store, unit_id)):
            return None
        head = unit["head_oid"]
        changed = self.git.changed_paths(self._merge_base(unit), head)
        checks = json.loads(unit["checks"]) if unit["checks"] else None
        if self.stage == "review" and (not checks or checks["oid"] != head or not checks["ok"]):
            self._hand_over(unit_id)
            return "nothing checked to review"
        if not checks or checks["oid"] != head:
            wrong = self._holds(unit, self.git.at(unit["worktree"]), head)
            outcome = {"ok": False, "failures": [wrong], "evidence": "", "skipped": []} if wrong else self.verify(pathlib.Path(unit["worktree"]), changed, head)
            if not wrong and (command := self._proof(unit, head)):
                outcome["evidence"] = f"`{command}` passed; {outcome['evidence']}"
            checks = {"oid": head, **outcome}
            self._set(unit_id, checks=dumps(checks))
        if not checks["ok"]:
            failure = checks["failures"][0]
            owner = self._owner(unit_id, failure.get("path", ""))
            if unit["state"] == "Review":
                self._move(unit_id, "In Progress", "integrator", {"finding": failure})
            job = {"kind": "verify", "unit": unit_id, "packet": {"part_id": owner}, "generation": self.held[unit_id]}
            self._failed(job, failure["message"], owner=owner, test=failure.get("test", ""), detail={"input": failure.get("input"), "candidate": head})
            return None
        if unit["state"] == "In Progress":
            unit = self._move(unit_id, "Review", "integrator", {"candidate": head, "changed_paths": changed, "tests": checks["evidence"]})
        if self.stage == "work":
            self.note(unit_id, "ready for review", head=head[:12])
            self._hand_over(unit_id)
            return None
        done = json.loads(unit["review"]) if unit["review"] else None
        needed = reviews_needed(unit)
        have = {r["function"] for r in (done or {}).get("reviews", []) if r["candidate"] == head}
        function = next((f for f in needed if f not in have), None)
        if function is None:
            self._move(unit_id, "Validation", "verifier", {"candidate": head, "review": done["reviews"]})
            with self.store.tx() as db:
                db.execute("update registry set reviewed_oid=? where unit_id=? and state='active'", (head, unit_id))
            self.note(unit_id, "ready to publish", head=head[:12])
            if not self.publishing:
                self._drop(unit_id)
            return None
        return self._start_review(pool, running, unit, function, head)

    def _hand_over(self, unit_id: str) -> None:
        """This stage is done with it and must not claim it again."""
        self.handed.add(unit_id)
        self._drop(unit_id)

    def _start_review(self, pool, running: dict, unit: dict, function: str, head: str) -> str | None:
        account = capacity.account_state(self.store, self.policy)["mode"]
        if account == "exhausted" or len(running) >= (1 if account == "unknown" else self.policy.limits["model_calls"]):
            return f"review waits on model capacity (account {account})"
        objective = self.store.one("select * from objectives where id=?", unit["objective_id"])
        try:
            missing = self.worker.available()
            if missing:
                raise Blocked(missing)
            route = self.registry.route(self.registry.functions[function]["route"], objective["sensitivity"], require_qualified=self.require_qualified)
            rid = self.budget.reserve(unit["id"], unit["objective_id"], self.held[unit["id"]], self.cycle_id, self.policy.limits["review_tokens"], "verification")
        except EngError as error:
            self._set(unit["id"], next_action=f"review {head[:12]} when capacity returns")
            self.note(unit["id"], "review waiting", reason=str(error))
            return str(error)
        try:
            path = self.branches.child(unit, f"{function}-{uuid.uuid4().hex[:4]}", self.held[unit["id"]], head)
        except EngError:
            self.budget.release_unused(rid, self.held[unit["id"]])
            raise
        part = {"id": function, "objective": "independent review", "paths": [], "resources": [], "depends": []}
        packet = self._packet(unit, function, part, head, path, route, self.policy.limits["review_tokens"], "a verdict on exactly this candidate",
                              "approve only when every acceptance ID holds and no finding is high or critical",
                              [f"candidate: {head}", f"diff: git diff {self._merge_base(unit)} {head}"], stage="review")
        self._submit(pool, running, {"kind": "review", "unit": unit["id"], "function": function, "packet": packet, "rid": rid, "route": route, "path": path,
                                     "generation": self.held[unit["id"]]}, REVIEW_SCHEMA)
        return None

    def _reviewed(self, job: dict, run: dict) -> None:
        unit = self._unit(job["unit"])
        verdict = run["output"]
        check_schema(verdict, REVIEW_SCHEMA, "review")
        head = unit["head_oid"]
        if verdict["candidate"] != head or job["packet"]["base_oid"] != head:
            raise Denied("the review names another candidate")
        session = (run["result"] or {}).get("session_id")
        authors = {p["session"] for p in scheduler.unit_parts(self.store, unit["id"])}
        if not session or session in authors:
            raise Denied("an author's session cannot review its own work")
        sweep(self.git.at(job["path"]), [])
        if self.git.at(job["path"]).status():
            raise Denied("the reviewer changed the candidate's files")
        self._retire_child(job)
        serious = [f for f in verdict["findings"] if f["severity"] in ("critical", "high")]
        unmet = sorted(set(json.loads(unit["acceptance"])) - set(verdict["acceptance"]))
        if verdict["verdict"] != "approve" or serious or unmet:
            finding = (serious or verdict["findings"] or [{"location": "", "condition": f"acceptance not shown: {', '.join(unmet) or 'rejected'}", "suggested_test": "", "severity": "high"}])[0]
            owner = self._owner(unit["id"], finding["location"].split(":")[0])
            self._move(unit["id"], "In Progress", "verifier", {"finding": finding})
            self._failed(job, finding["condition"], owner=owner, test=finding["suggested_test"], detail={"location": finding["location"], "candidate": head})
            return
        reviews = json.loads(unit["review"])["reviews"] if unit["review"] else []
        reviews.append({"function": job["function"], "candidate": head, "session": session, "model": check_model(job["route"], run), "acceptance": sorted(verdict["acceptance"]),
                        "findings": len(verdict["findings"])})
        self._set(unit["id"], review=dumps({"reviews": reviews}), accepted=dumps(sorted(verdict["acceptance"])))
        self.note(unit["id"], "review approved", function=job["function"], candidate=head[:12])

    def _owner(self, unit_id: str, path: str) -> str:
        parts = writers(scheduler.unit_parts(self.store, unit_id))
        return next((p["id"] for p in parts if path and in_scope(path, p["paths"])), parts[-1]["id"])

    def _merge_base(self, unit: dict) -> str:
        row = self.store.one("select base_oid from registry where unit_id=? and state='active'", unit["id"])
        return row["base_oid"]

    def _sync_base(self, unit_id: str) -> None:
        """Merge a moved integration branch in. A merge keeps published
        history; the new head loses its old checks and review."""
        unit = self._unit(unit_id)
        target = f"refs/heads/{self.policy.repository['default_branch']}"
        tip = self.git.fetch(self.remote, target)
        base = self._merge_base(unit)
        if tip == base:
            return
        if not self.git.is_ancestor(base, tip):
            raise Blocked("the integration branch no longer contains this unit's base")
        canonical = self.git.at(unit["worktree"])
        locked = any(p in GENERATED for p in self.git.changed_paths(base, unit["head_oid"]))
        message = f"Merge {target.rsplit('/', 1)[1]} into {unit['branch']}"
        merged = canonical.run("merge", "--no-commit", "--no-ff", tip, check=False).returncode == 0
        if not merged:
            conflicts = set(canonical.out("diff", "--name-only", "--diff-filter=U").splitlines())
            # None at all means that the merge never began.
            merged = bool(conflicts) and conflicts <= set(GENERATED) and locked
        if merged and locked and self.relock:
            # Two lists of packages merged line by line can be wrong without a
            # conflict. Theirs, then the tool adds what this ticket needs.
            for path in sorted(GENERATED):
                canonical.run("checkout", tip, "--", path)
            try:
                self.relock(canonical.path)
            except EngError:
                merged = False
            canonical.run("add", "--", *sorted(GENERATED))
        if not merged or canonical.run("commit", "--no-edit", "-m", message, check=False).returncode:
            canonical.run("merge", "--abort", check=False)
            self._rebuild(unit, canonical, base, tip)
            return
        self._advance(unit_id, self.held[unit_id], canonical.out("rev-parse", "HEAD"))
        with self.store.tx() as db:
            db.execute("update registry set base_oid=? where unit_id=? and state='active'", (tip, unit_id))
            db.execute("update units set base_oid=? where id=?", (tip, unit_id))
        self.note(unit_id, "integration branch merged in", tip=tip[:12])

    def _rebuild(self, unit: dict, canonical: Git, base: str, tip: str) -> None:
        """Another ticket changed the same lines first. Nobody merges by hand
        here: the branch takes the integration branch's files in a merge
        commit, which rewrites no history, and every part is done again with
        the earlier version at hand."""
        old = unit["head_oid"]
        problem = f"another ticket changed the same lines first; see `git diff {base} {old}` for your earlier version and bring it back on the files as they are now"
        sig = scheduler.signature("conflict", "conflict", "", unit["id"])
        if scheduler.note_failure(self.store, self.policy, sig, unit["id"], problem) == "open":
            raise Blocked("the candidate conflicts with the integration branch again and again")
        merged = canonical.out("commit-tree", f"{tip}^{{tree}}", "-p", old, "-p", tip, "-m", f"Take {tip[:12]} into {unit['branch']} to rebuild on it")
        canonical.run("reset", "--hard", merged)
        if unit["state"] == "Review":
            self._move(unit["id"], "In Progress", "integrator", {"finding": {"message": problem}})
        self._advance(unit["id"], self.held[unit["id"]], merged)
        with self.store.tx() as db:
            db.execute("update registry set base_oid=? where unit_id=? and state='active'", (tip, unit["id"]))
            db.execute("update units set base_oid=? where id=?", (tip, unit["id"]))
            db.execute("update parts set state='pending', evidence=? where unit_id=?", (dumps({"problem": problem, "escalate": False}), unit["id"]))
        self.progress += 1
        self.note(unit["id"], "rebuilding on the integration branch", tip=tip[:12])

    # --- publication --------------------------------------------------------------------
    def _publish(self, unit_id: str) -> None:
        unit = self._unit(unit_id)
        head = unit["head_oid"]
        try:
            review = json.loads(unit["review"] or "{}").get("reviews", [])
            if any(r["candidate"] != head for r in review) or not set(reviews_needed(unit)) <= {r["function"] for r in review}:
                raise Denied("no review of this exact candidate")
            touched = self.git.changed_paths(self._merge_base(unit), head)
            if self.policy.risk_floor(unit["risk"], touched) != unit["risk"]:
                raise Denied("it changes a file that makes it High risk, and was written and reviewed as less")
            generation = self._may_write(unit_id)
            ref = self.branches.publish(unit_id, generation, head)
            branch = ref.removeprefix("refs/heads/")
            self._may_write(unit_id)
            idem = f"{self.policy.repository['id']}:{unit_id}:pull:{branch}"
            self.store.intend(idem, "open pull request", branch, {"branch": branch})
            # open_pull looks for an open one first, so a lost answer is found
            # and not repeated.
            pr = self.github.open_pull(branch, self.policy.repository["default_branch"], f"{unit['kind']}: {unit['title']}"[:120], self._body(unit, review))
            self.store.settle_intent(idem, "done", {"number": pr["number"]})
            with self.store.tx() as db:
                db.execute("update registry set pr=? where ref=?", (pr["number"], ref))
            self._set(unit_id, pr=pr["number"], next_action=f"wait for checks on {head[:12]}")
            self.note(unit_id, "published", pr=pr["number"], head=head[:12])
            self._ask_for_checks(unit_id, branch)
        except EngError as error:
            self._block(unit_id, str(error), "publication is reconciled")
            return
        self._drop(unit_id)

    def _ask_for_checks(self, unit_id: str, branch: str) -> None:
        """The pull request exists whatever happens here, so a refusal leaves
        the unit waiting; `_follow` asks again while no check has appeared."""
        try:
            self.github.dispatch("algorik-ci.yml", branch)
        except EngError as error:
            self.note(unit_id, "checks not started", reason=str(error)[:300])

    def _body(self, unit: dict, review: list[dict]) -> str:
        checks = json.loads(unit["checks"])
        link = f"Refs #{unit['issue']}" if unit["issue"] else f"Objective {unit['objective_id']}"
        skipped = "\n".join(f"- {s}" for s in checks.get("skipped", [])) or "- none"
        # `Refs`, never a closing keyword: a merge is not acceptance.
        return (f"## Originating Goal\n\n**Goal ID:** {unit['id']}\n\n**Goal Origin:** backlog item\n\n{link}\n\n## Rule Exceptions\n\n**Rule changed:** none\n\n"
                f"## Summary\n\n{unit['title']}\n\nRisk: {unit['risk']}. Acceptance: {', '.join(json.loads(unit['acceptance']))}.\n\n"
                f"## Test Plan\n\nCandidate `{unit['head_oid']}`: {plain(checks['evidence'])}\n\nNot run:\n{plain(skipped)}\n\n"
                f"## Verification\n\n" + "\n".join(f"- {r['function']} approved `{r['candidate'][:12]}` ({r['model']})" for r in review)
                + "\n\nRollback: revert the merge commit.\n\n🤖 Generated with [Claude Code](https://claude.com/claude-code)\n")

    def follow_up(self) -> None:
        """Compare every published unit with GitHub. Works from remote state
        alone, so a missed event costs a cycle and nothing else."""
        published = self.store.all("select * from units where state='Validation' and pr is not null order by priority, id")
        try:
            # One request instead of one for each; the hourly allowance is small.
            self._open = self.github.open_pulls() if len(published) > 2 else {}
        except EngError:
            self._open = {}
        for unit in published:
            try:
                self._follow(unit)
            except EngError as error:
                self.note(unit["id"], "could not be reconciled", reason=str(error)[:300])
        self._close_tickets()

    def _follow(self, unit: dict) -> None:
        row = self.store.one("select * from registry where unit_id=? and state='active'", unit["id"])
        pr = self._open.pop(unit["pr"], None) or self.github.pull(unit["pr"])
        if not pr or not row:
            raise Blocked(f"pull request #{unit['pr']} or its registry row is unreadable")
        if pr["merged"]:
            if pr["head_oid"] != row["reviewed_oid"] or not self.branches._integrated(pr, row):
                self._flag(unit, "the merged result is not the reviewed candidate", "a person confirms the merge")
                return
            self.branches.record_merge_evidence(row["ref"], pr)
            merge = {"merged": True, "commit": pr["merge_commit"], "pr": pr["number"], "head": pr["head_oid"]}
            self._set(unit["id"], merge=dumps(merge), next_action="none")
            move(self.store, unit["id"], "Done", "integrator", {"merge": merge, "acceptance": json.loads(unit["accepted"])}, unit["version"])
            self.note(unit["id"], "done", merge=pr["merge_commit"][:12])
            with self.store.tx() as db:
                db.execute("update objectives set status='complete' where id=? and not exists(select 1 from units where objective_id=? and state!='Done')", (unit["objective_id"],) * 2)
            return
        if pr["state"] != "open":
            self._flag(unit, f"pull request #{pr['number']} was closed without a merge", "a person reopens it or drops the unit")
            return
        if pr["head_oid"] != row["reviewed_oid"]:
            self._flag(unit, "the pull request has commits nobody reviewed here", "the new head is adopted or removed by a person")
            return
        branch = row["ref"].removeprefix("refs/heads/")
        if (pr["base_ref"], pr["head_ref"], pr["head_repo_id"]) != (self.policy.repository["default_branch"], branch, self.policy.repository["id"]):
            self._flag(unit, f"pull request #{pr['number']} was pointed somewhere else", "a person points it back")
            return
        checks = self.github.checks(pr["head_oid"])
        required = {c: checks.get(c, "missing") for c in self.policy.data["publish"]["required_checks"]}
        if self.publishing and all(v == "missing" for v in required.values()):
            self._ask_for_checks(unit["id"], branch)
        failed = [c for c, v in required.items() if v not in ("success", "pending", "missing")]
        if failed:
            self._rework(unit, "ci", {"problem": f"CI: {', '.join(failed)} on {pr['head_oid'][:12]}", "escalate": False}, ",".join(failed))
            return
        human = {c: checks.get(c, "missing") for c in self.policy.data["publish"]["human_checks"]}
        green = all(v == "success" for v in required.values())
        # A trusted reviewer's request on this exact head; one on an older head
        # was answered by the commits since. The text reaches the worker as a
        # finding, which is data.
        asked = next((r for r in self.github.reviews(pr["number"]) if r["state"] == "CHANGES_REQUESTED" and r["oid"] == pr["head_oid"]
                      and r["author"] in self.policy.data["trusted_actors"]), None) if green or not self.policy.data["publish"]["auto_merge"] else None
        if asked:
            self._rework(unit, "review", {"problem": f"changes requested on {pr['head_oid'][:12]}: {asked['body'][:500]}", "escalate": False}, "changes requested")
            return
        if green and self.publishing and self.policy.data["publish"]["auto_merge"] and all(v == "success" for v in human.values()) and self.control() == "running":
            idem = f"{self.policy.repository['id']}:{unit['id']}:merge:{pr['head_oid']}"
            if why := self._trunk_waits(unit["id"]):
                self._set(unit["id"], next_action=why)
                return
            self.store.intend(idem, "merge", str(pr["number"]), {"head": pr["head_oid"]})
            try:
                answer = self.github.merge(pr["number"], pr["head_oid"], self.policy.data["publish"]["merge_method"])
            except EngError as error:
                now = self.github.pull(unit["pr"]) or {}
                if not now.get("merged"):
                    if now.get("mergeable_state") == "dirty":
                        self._rework(unit, "merge", {"problem": f"GitHub could not merge {pr['head_oid'][:12]}; the integration branch moved", "escalate": False}, "merge refused", redo=False)
                        return
                    raise
                answer = {"merged": True}
            self.store.settle_intent(idem, "done", answer)
            self.merged += 1
            self._trunk = None
            # Recorded now: what waited for this merge can start in this wake.
            self._follow(self._unit(unit["id"]))
            return
        self._set(unit["id"], next_action="owner merges" if green else f"checks: {', '.join(f'{k} {v}' for k, v in required.items())}")

    merged = 0
    _trunk: dict | None = None
    _open: dict = {}

    def _look_at_trunk(self) -> dict:
        """What the full run last said about the integration branch, and which
        commits nothing has said anything about yet."""
        if self._trunk is None:
            branch = self.policy.repository["default_branch"]
            seen = self.github.trunk(self.policy.data["publish"]["trunk_check"], branch)
            tip = self.git.fetch(self.remote, f"refs/heads/{branch}")
            known = seen["oid"] is not None and not self.git.run("cat-file", "-e", seen["oid"], check=False).returncode and self.git.is_ancestor(seen["oid"], tip)
            if known and seen["result"] == "success" and self.store.control("trunk_green") != seen["oid"]:
                self.store.set_control("trunk_green", seen["oid"], "scheduler")
            green = self.store.control("trunk_green")
            since = self.git.out("rev-list", f"{green}..{tip}").split() if green != "unset" else None
            failed = known and seen["result"] not in ("success", None)
            self._trunk = {**seen, "tip": tip, "since": since, "failed": failed, "broken": failed and seen["oid"] == tip and seen["tries"] >= 2}
        return self._trunk

    def _trunk_waits(self, unit_id: str) -> str | None:
        """Two tickets can each be right and wrong together. So only a few are
        merged ahead of the full run, which keeps the suspects few, and once it
        failed only the repair is merged on top."""
        seen, watch = self._look_at_trunk(), self.policy.data["publish"]["trunk_check"]
        if seen["failed"]:
            return None if seen["broken"] and unit_id.startswith(scheduler.REPAIR) else f"{watch} failed on the integration branch; merging waits until it is green"
        if seen["since"] is None:
            return f"the first green {watch}"
        most = self.policy.data["publish"]["merges_ahead"]
        return f"{watch}: {len(seen['since'])} merges are not proven yet, the limit is {most}" if len(seen["since"]) >= most else None

    def check_trunk(self) -> None:
        """Ask for the full run on what is merged now. A merge made with the
        Actions token starts none by itself. One at a time, so a steady flow of
        merges cannot go on replacing it, and a failure is tried once more
        before it counts as real."""
        watch, branch = self.policy.data["publish"]["trunk_check"], self.policy.repository["default_branch"]
        try:
            seen = self._look_at_trunk()
            if not seen["busy"] and (seen["failed"] or seen["since"] != []) and not seen["broken"]:
                self.github.dispatch(watch, branch)
                self.note("-", "full run of the integration branch started", head=seen["tip"][:12])
            state = f"broken at {seen['tip'][:12]}" if seen["broken"] else "ok"
            if state != self.store.control("trunk") and (seen["broken"] or not seen["failed"]):
                self.store.set_control("trunk", state, "scheduler")
            if seen["broken"]:
                self._repair(seen)
        except EngError as error:
            self.note("-", "the integration branch was not checked", reason=str(error)[:200])

    def _repair(self, seen: dict) -> None:
        """One ticket for what the last merges broke together, in the files
        those merges were allowed to change. If a repair is among them, or none
        of them was ours, a person looks."""
        ours = [u for u in self.store.all("select * from units where state='Done' and merge is not null order by id") if json.loads(u["merge"])["commit"] in (seen["since"] or [])]
        unit_id = f"{scheduler.REPAIR}{seen['tip'][:12]}"
        if not ours or any(u["id"].startswith(scheduler.REPAIR) for u in ours) or self.store.one("select 1 from units where id=? or id like ? and state!='Done'", unit_id, f"{scheduler.REPAIR}%"):
            return
        jobs = self.github.failed_jobs(seen["run"])
        last, names = ours[-1], ", ".join(u["id"] for u in ours)
        problem = f"the full run on the integration branch fails since {names} were merged (last commit {seen['tip'][:12]}): {plain(', '.join(jobs))[:300]}. Find out which change broke which test, and mend the code and not the test"
        by_role: dict[str, set[str]] = {}
        for p in (p for u in ours for p in scheduler.unit_parts(self.store, u["id"])):
            by_role.setdefault(p["function"], set()).update(p["paths"])
        parts, before = [], []
        for role, paths in sorted(by_role.items()):
            parts.append({"id": f"mend-{len(parts) + 1}", "function": role, "objective": problem, "paths": sorted(paths), "depends": before})
            before = [parts[-1]["id"]]
        scheduler.enroll(self.store, self.policy, last["objective_id"], {
            "id": unit_id, "title": f"repair the integration branch after {names}"[:200], "kind": "fix", "risk": "High", "priority": 0, "acceptance": json.loads(last["acceptance"]), "spec_revision": last["spec_revision"], "parts": parts}, "delivery")
        scheduler.promote(self.store, unit_id, "the full run on the integration branch failed")
        with self.store.tx() as db:
            db.execute("update objectives set status='active' where id=? and status='complete'", (last["objective_id"],))
        self.note(unit_id, "repair of the integration branch planned", head=seen["tip"][:12])

    def _close_tickets(self) -> None:
        """Close the issue of finished work with its proof, once."""
        if not (self.publishing and self.policy.data["publish"]["close_issues"]):
            return
        for unit in self.store.all("select * from units where state='Done' and issue is not null and merge is not null and not exists(select 1 from journal where idem='close:'||units.id and status='done') order by id"):
            merge, checks = json.loads(unit["merge"]), json.loads(unit["checks"] or "{}")
            reviews = json.loads(unit["review"] or "{}").get("reviews", [])
            text = (f"Done in #{merge['pr']}, merged as {merge['commit']}.\n\n- Acceptance: {', '.join(json.loads(unit['accepted']))}\n- Checks: {plain(checks.get('evidence', 'see the pull request'))}\n"
                    + "".join(f"- {r['function']} approved {r['candidate'][:12]}\n" for r in reviews) + "\n---\n_Generated by [Claude Code](https://claude.ai/code)_")
            try:
                self.store.intend(f"close:{unit['id']}", "close issue", str(unit["issue"]), {"commit": merge["commit"]})
                self.github.close_issue(unit["issue"], text)
                self.store.settle_intent(f"close:{unit['id']}", "done", {})
                self.note(unit["id"], "ticket closed", issue=unit["issue"])
            except EngError as error:
                self.note(unit["id"], "ticket not closed yet", reason=str(error)[:200])

    def _rework(self, unit: dict, kind: str, finding: dict, what: str, redo: bool = True) -> None:
        """Send a published unit back through a fresh claim, within its limits.
        Without `redo` its parts stay finished and only the combination with
        the integration branch, its checks and its review run again."""
        sig = scheduler.signature(kind, finding["problem"] if kind == "ci" else what, what, unit["id"])
        if scheduler.note_failure(self.store, self.policy, sig, unit["id"], finding["problem"]) == "open":
            self._flag(unit, f"circuit open: {finding['problem']}", "new evidence or a changed input")
            return
        with self.store.tx() as db:
            last = writers(scheduler.unit_parts(self.store, unit["id"]))[-1]["id"]
            if redo:
                db.execute("update parts set state='pending', evidence=? where unit_id=? and id=?", (dumps(finding), unit["id"], last))
            move(self.store, unit["id"], "Ready", "reconciler", {"finding": finding}, unit["version"])
        self.note(unit["id"], "sent back", reason=finding["problem"][:300])

    def _flag(self, unit: dict, reason: str, wake: str) -> None:
        move(self.store, unit["id"], "Blocked", "reconciler", {"reason": reason, "wake_condition": wake}, unit["version"])
        self._set(unit["id"], next_action=wake)
        self.note(unit["id"], "blocked", reason=reason)

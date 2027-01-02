"""Whole cycles against a bare remote: the synthetic issue 417, races, stale
workers, repair, stop and restart."""

import json
import pathlib
import threading
import time
import unittest

from engctl import capacity, intake, scheduler
from engctl.core import Blocked, Denied, Stale
from tests.support import A, B, SHARED, Lab, answer, part, toy, write


class Issue417(Lab):
    def test_two_workers_overlap_and_one_reviewed_candidate_is_published(self):
        self.account()
        both = threading.Barrier(2, timeout=10)

        def step(name, folder):
            def run(packet, root, _):
                both.wait()  # neither can pass unless both are running
                write(root, f"{folder}/{name}.txt", name)
            return run

        self.worker.on("api", step("api", A))
        self.worker.on("ui", step("ui", B))
        o = self.objective(toy("i417", [part("api", [f"{A}/**"]), part("ui", [f"{B}/**"]), part("join", [f"{A}/join/**"], depends=["api", "ui"])], issue=417))
        self.start(o)
        report = self.engine().run()
        self.assertEqual(report["peak_concurrency"], 2, report)
        first = [s for s in report["spans"] if s["kind"] == "part"][:2]
        self.assertNotEqual(first[0]["scope"], first[1]["scope"])
        u = self.unit("i417")
        self.assertEqual((u["state"], u["pr"]), ("Validation", 100), report)
        # One branch, one pull request, one head, reviewed at that head.
        ai = {r: v for r, v in self.remote_refs().items() if r.startswith("refs/heads/ai/")}
        self.assertEqual(list(ai.values()), [u["head_oid"]])
        self.assertRegex(next(iter(ai)), r"^refs/heads/ai/feat/417-toy-i417-[0-9a-f]{8}$")
        self.assertEqual({r["candidate"] for r in json.loads(u["review"])["reviews"]}, {u["head_oid"]})
        self.assertEqual(self.github.opened, 1)
        self.assertEqual(self.github.dispatched, [("algorik-ci.yml", next(iter(ai)).removeprefix("refs/heads/"))])
        files = self.git.changed_paths(u["base_oid"], u["head_oid"])
        self.assertEqual(files, [f"{A}/api.txt", f"{A}/join/join.txt", f"{B}/ui.txt"])
        # Green checks alone do not finish it: a person merges.
        self.github.check_results[u["head_oid"]] = {"algorik-verify": "success"}
        self.engine().run()
        self.assertEqual(self.unit("i417")["state"], "Validation")
        self.github.squash(100)
        self.engine().run()
        self.assertEqual(self.unit("i417")["state"], "Done")
        self.assertEqual(self.store.one("select status from objectives")["status"], "complete")

    def test_the_whole_run_is_charged_once(self):
        o = self.objective(toy())
        self.start(o)
        self.engine().run()
        rows = self.store.all("select * from ledger")
        self.assertEqual(len(rows), 2)  # one part, one review
        self.assertEqual(capacity.Budget(self.store, self.policy).dimensions("", None)["daily"]["settled"], 10_000)
        self.assertFalse(self.store.all("select * from reservations where status='held'"))

    def test_unknown_account_capacity_runs_one_worker_at_a_time(self):
        o = self.objective(toy("u1", [part("a", [f"{A}/**"]), part("b", [f"{B}/**"])]))
        self.start(o)
        report = self.engine().run()
        self.assertEqual(report["peak_concurrency"], 1)
        self.assertEqual(self.unit("u1")["state"], "Validation")


class Contention(Lab):
    def test_writers_of_one_shared_contract_run_in_turn(self):
        self.account()
        # Different files, one semantic owner: the event schemas.
        o = self.objective(toy("u1", [part("a", [f"{SHARED}/one/**"]), part("b", [f"{SHARED}/two/**"])]))
        self.start(o)
        report = self.engine().run()
        parts = sorted((s["start"], s["end"]) for s in report["spans"] if s["kind"] == "part")
        self.assertEqual(len(parts), 2)
        self.assertLessEqual(parts[0][1], parts[1][0])

    def test_two_units_cannot_hold_one_shared_asset(self):
        self.objective(toy("u1"), toy("u2", [part("one", [f"{B}/**"])]))
        scheduler.claim_resources(self.store, "u1", "one", 1, [f"{SHARED}/x/**"], ["event-schemas"])
        with self.assertRaisesRegex(Blocked, "event-schemas"):
            scheduler.claim_resources(self.store, "u2", "one", 1, [f"{SHARED}/y/**"], ["event-schemas"])

    def test_two_processes_racing_for_one_unit_leave_one_owner(self):
        from engctl.store import Store
        o = self.objective(toy())
        self.start(o)
        gate, won, lost = threading.Barrier(8), [], []

        def race(n):
            store = Store(self.dir / "state/state.db", self.clock)
            gate.wait()
            try:
                won.append(scheduler.claim_unit(store, self.policy, "u1", f"w{n}"))
            except Blocked as e:
                lost.append(str(e))
            store.close()

        threads = [threading.Thread(target=race, args=(n,)) for n in range(8)]
        [t.start() for t in threads]
        [t.join() for t in threads]
        self.assertEqual((won, len(lost)), ([1], 7))

    def test_unrelated_units_progress_when_one_is_blocked(self):
        def stuck(packet, root, _):
            write(root, f"{A}/x.txt", "x")
            return {"status": "blocked", "blockers": ["needs a decision"]}

        self.worker.on("stuck", stuck)
        o = self.objective(toy("u1", [part("stuck", [f"{A}/**"])]), toy("u2", [part("fine", [f"{B}/**"])]))
        self.start(o)
        self.engine().run()
        self.assertEqual((self.unit("u1")["state"], self.unit("u2")["state"]), ("Blocked", "Validation"))
        self.assertIn("needs a decision", self.unit("u1")["blocker"])


class StaleWorkers(Lab):
    def test_a_late_result_from_an_expired_lease_changes_nothing(self):
        o = self.objective(toy())
        self.start(o)
        old = self.engine()
        entered, let_go = threading.Event(), threading.Event()

        def slow(packet, root, _):
            entered.set()
            let_go.wait(10)
            write(root, f"{A}/old.txt", "old")

        def fast(packet, root, _):
            write(root, f"{A}/new.txt", "new")

        self.worker.on("one", slow, fast)
        thread = threading.Thread(target=old.run)
        thread.start()
        self.assertTrue(entered.wait(10))
        self.clock.advance(self.policy.limits["lease_seconds"] + 1)
        report = self.engine().run()  # the replacement
        u = self.unit("u1")
        self.assertEqual(u["state"], "Validation", report)
        spent = self.store.one("select count(*) c from ledger")["c"]
        head, refs = u["head_oid"], self.remote_refs()
        let_go.set()
        thread.join(20)
        self.assertIn("late result refused", [e["event"] for e in old.events])
        self.assertEqual((self.unit("u1")["head_oid"], self.remote_refs()), (head, refs))
        self.assertEqual(self.git.changed_paths(u["base_oid"], head), [f"{A}/new.txt"])
        self.assertEqual(self.store.one("select active, generation from leases"), {"active": 0, "generation": 2})
        # Its bound was charged when the lease expired; the late answer adds nothing.
        self.assertEqual(self.store.one("select count(*) c from ledger")["c"], spent)

    def test_an_old_generation_cannot_publish_release_or_spend(self):
        o = self.objective(toy())
        self.start(o)
        budget = capacity.Budget(self.store, self.policy)
        first = scheduler.claim_unit(self.store, self.policy, "u1", "w1")
        self.clock.advance(self.policy.limits["lease_seconds"] + 1)
        scheduler.expire(self.store, self.policy)
        second = scheduler.claim_unit(self.store, self.policy, "u1", "w2")
        held = budget.reserve("u1", o, second, "c", 10_000)
        for attempt in (lambda: scheduler.check_lease(self.store, "u1", first), lambda: scheduler.renew(self.store, self.policy, "u1", first),
                        lambda: budget.settle(held, first, None), lambda: budget.release_unused(held, first)):
            with self.assertRaises(Stale):
                attempt()
        scheduler.release(self.store, "u1", first)
        scheduler.check_lease(self.store, "u1", second)
        branches = self.engine().branches
        with self.assertRaises((Stale, Denied)):
            branches.publish("u1", first, "a" * 40)

    def test_a_fenced_controller_cannot_move_or_block_its_replacements_unit(self):
        self.start(self.objective(toy()))
        old = self.engine()
        old.held["u1"] = scheduler.claim_unit(self.store, self.policy, "u1", "old")
        self.clock.advance(self.policy.limits["lease_seconds"] + 1)
        scheduler.expire(self.store, self.policy)
        scheduler.claim_unit(self.store, self.policy, "u1", "new")
        before = self.unit("u1")
        for step in (lambda: old._set("u1", next_action="x"), lambda: old._move("u1", "Blocked", "scheduler", {"reason": "r", "wake_condition": "w"})):
            with self.assertRaises(Stale):
                step()
        old._block("u1", "stale opinion", "never")
        self.assertEqual((self.unit("u1"), old.held), (before, {}))
        old.held["u1"] = 1
        old._checkpoint("u1")
        self.assertEqual(self.unit("u1"), before)

    def test_two_cycles_on_two_clones_do_not_both_publish(self):
        o = self.objective(toy())
        self.start(o)
        engines = [self.engine(), self.engine(git=self.clone("second"), root=self.dir / "wt2")]
        threads = [threading.Thread(target=e.run) for e in engines]
        [t.start() for t in threads]
        [t.join() for t in threads]
        self.assertEqual(self.github.opened, 1)
        self.assertEqual(len([r for r in self.remote_refs() if r.startswith("refs/heads/ai/")]), 1)


class Repair(Lab):
    def test_a_combined_failure_returns_to_its_owner_and_is_reviewed_again(self):
        self.account()

        def fix(packet, root, _):
            self.assertIn("finding", packet["input_refs"][0])
            write(root, f"{B}/fixed.txt", "ok")

        self.worker.on("b", lambda p, r, c: write(r, f"{B}/b.txt", "b"), fix)
        seen = []

        def verify(worktree, changed, head):
            seen.append(head)
            if (pathlib.Path(worktree) / f"{B}/fixed.txt").exists():
                return {"ok": True, "failures": [], "evidence": "ok", "skipped": []}
            return {"ok": False, "failures": [{"message": "a and b disagree", "test": "t::joined", "path": f"{B}/b.txt"}], "evidence": "red"}

        o = self.objective(toy("u1", [part("a", [f"{A}/**"]), part("b", [f"{B}/**"])]))
        self.start(o)
        self.engine(verify).run()
        ran = [c["part_id"] for c in self.worker.calls]
        self.assertEqual((ran.count("a"), ran.count("b"), ran.count("reviewer")), (1, 2, 1))
        u = self.unit("u1")
        self.assertEqual(u["state"], "Validation")
        self.assertEqual(len(set(seen)), 2)
        self.assertEqual([c["base_oid"] for c in self.worker.calls if c["part_id"] == "reviewer"], [u["head_oid"]])

    def test_a_rejected_review_repairs_then_a_new_review_covers_the_new_head(self):
        def reject(packet, root, _):
            return {"verdict": "reject", "acceptance": [], "findings": [{"location": f"{A}/one.txt:1", "severity": "high", "condition": "wrong", "suggested_test": "t"}]}

        self.worker.on("one", lambda p, r, c: write(r, f"{A}/one.txt", "1"), lambda p, r, c: write(r, f"{A}/one.txt", "2"))
        self.worker.on("reviewer", reject, lambda p, r, c: {})
        self.start(self.objective(toy()))
        self.engine().run()
        u = self.unit("u1")
        self.assertEqual(u["state"], "Validation")
        reviewed = [c["base_oid"] for c in self.worker.calls if c["part_id"] == "reviewer"]
        self.assertEqual(len(set(reviewed)), 2)
        self.assertEqual(reviewed[-1], u["head_oid"])

    def test_one_failure_that_repeats_opens_its_circuit(self):
        self.start(self.objective(toy()))
        verify = lambda w, c, h: {"ok": False, "failures": [{"message": f"boom at 0x{h[:8]}", "test": "t"}], "evidence": "red"}
        counter = iter(range(99))
        self.worker.on("one", lambda p, r, c: write(r, f"{A}/one.txt", str(next(counter))))
        report = self.engine(verify).run()
        limits = self.policy.limits
        self.assertEqual(sum(1 for c in self.worker.calls if c["part_id"] == "one"), 1 + limits["repair_attempts"] + limits["escalations"], report)
        self.assertEqual(self.unit("u1")["state"], "Blocked")
        self.assertIn("circuit open", self.unit("u1")["blocker"])
        routes = [c["model_route"] for c in self.worker.calls]
        self.assertEqual(routes, ["standard", "standard", "standard", "strong"])
        self.assertEqual(self.github.opened, 0)

    def test_an_author_session_cannot_approve_its_own_work(self):
        self.worker.on("one", lambda p, r, c: (write(r, f"{A}/one.txt", "1"), {"session": "same"})[1])
        self.worker.on("reviewer", lambda p, r, c: {"session": "same"})
        self.start(self.objective(toy()))
        report = self.engine().run()
        self.assertEqual(self.github.opened, 0)
        self.assertTrue(any("cannot review its own work" in e.get("reason", "") for e in report["events"]))
        self.assertNotEqual(self.unit("u1")["state"], "Validation")

    def test_a_reviewer_that_edits_the_candidate_is_refused(self):
        self.worker.on("reviewer", lambda p, r, c: (write(r, f"{A}/sneak.txt", "x"), {})[1])
        self.start(self.objective(toy()))
        self.engine().run()
        self.assertEqual(self.github.opened, 0)

    def test_an_approval_that_skips_an_acceptance_id_is_not_an_approval(self):
        self.worker.on("reviewer", lambda p, r, c: {"acceptance": ["A1"]})
        self.start(self.objective(toy(acceptance=["A1", "A2"])))
        self.engine().run()
        self.assertEqual(self.github.opened, 0)

    def test_failed_ci_goes_back_and_a_stale_green_run_unlocks_nothing(self):
        self.start(self.objective(toy()))
        self.engine().run()
        old = self.unit("u1")["head_oid"]
        self.github.check_results[old] = {"algorik-verify": "failure"}
        self.worker.on("one", lambda p, r, c: write(r, f"{A}/again.txt", "2"))
        self.engine().run()
        u = self.unit("u1")
        self.assertNotEqual(u["head_oid"], old)
        self.assertEqual((u["state"], self.github.opened), ("Validation", 1))
        self.github.check_results[old] = {"algorik-verify": "success"}
        self.engine().run()
        self.assertIn("missing", self.unit("u1")["next_action"])

    def test_a_moved_main_is_merged_in_and_the_result_reviewed(self):
        def moves(packet, root, _):
            write(root, f"{A}/one.txt", "1")
            other = self.clone("other")
            write(other.path, "README.md", "moved\n")
            other.run("commit", "-qam", "moved")
            other.run("push", "-q", "origin", "main")

        self.worker.on("one", moves)
        self.start(self.objective(toy()))
        self.engine().run()
        u = self.unit("u1")
        self.assertEqual(u["state"], "Validation")
        self.assertTrue(self.git.is_ancestor(self.git.remote_oid("origin", "refs/heads/main"), u["head_oid"]))


class Refusals(Lab):
    def outcome(self, step, **unit):
        self.worker.on("one", step)
        self.start(self.objective(toy(**unit)))
        report = self.engine().run()
        self.assertEqual(self.github.opened, 0)
        self.assertFalse([r for r in self.remote_refs() if r.startswith("refs/heads/ai/")])
        return " ".join(e.get("reason", "") for e in report["events"])

    def test_a_patch_outside_its_scope(self):
        self.assertIn("outside the assigned scope", self.outcome(lambda p, r, c: write(r, f"{B}/x.txt", "x")))

    def test_an_undeclared_file(self):
        self.assertIn("but git shows", self.outcome(lambda p, r, c: (write(r, f"{A}/x.txt", "x"), {"changed_paths": []})[1]))

    def test_a_shared_manifest_nobody_claimed(self):
        page = part("one", ["frontend/packages/ui/**"], function="implementer-frontend")
        self.assertIn("npm-manifests without claiming", self.outcome(lambda p, r, c: write(r, "frontend/packages/ui/package.json", "{}"), parts=[page]))

    def test_a_symlink_out_of_the_tree(self):
        def link(p, r, c):
            (r / A / "link").symlink_to("/etc/passwd")
        self.assertIn("symlink", self.outcome(link))

    def test_another_model_than_the_one_routed(self):
        self.worker.model = "some-other-model"
        self.assertIn("answered; the result is not used", self.outcome(None))

    def test_a_worker_that_commits_for_itself(self):
        def commit(p, r, c):
            from engctl.git import Git
            write(r, f"{A}/x.txt", "x")
            Git(r).run("add", "-A")
            Git(r).run("commit", "-qm", "mine")
        self.assertIn("moved HEAD", self.outcome(commit))

    def test_a_worker_killed_at_its_token_cap_is_charged_at_least_its_bound(self):
        raw = {"raw": {"result": None, "model": None, "limits": [], "denials": 0, "output": None, "is_error": True, "ended": "token_cap", "code": -15, "seconds": 1, "observed_tokens": 45_000}}
        self.assertIn("token_cap", self.outcome(lambda p, r, c: raw))
        self.assertGreaterEqual(self.store.one("select max(input) m from ledger")["m"], 45_000)
        self.assertEqual(self.store.one("select max(measured) m from ledger")["m"], 0)

    def test_protected_and_unauthorized_scopes_never_enroll(self):
        for path in (".github/workflows/x.yml", "scripts/eng/policy.json", ".claude/settings.json", "infrastructure/environments/dev/terraform.tfvars", "eng"):
            with self.assertRaises(Denied, msg=path):
                self.objective(toy("p", [part("one", [path])]))
        with self.assertRaises(Denied):
            self.objective(toy("s", [part("one", [f"{A}/**"])]), scope="specification")


class Controls(Lab):
    def test_nothing_starts_until_it_is_started(self):
        self.objective(toy())
        report = self.engine().run()
        self.assertEqual((report["ended"], report["model_calls"]), ("automation is paused", 0))
        self.assertEqual(self.unit("u1")["state"], "Ready")

    def test_an_empty_queue_uses_no_model(self):
        self.store.set_control("automation", "running", "t")
        report = self.engine().run()
        self.assertEqual((report["ended"], self.worker.calls), ("no eligible work", []))

    def test_stop_ends_a_running_worker_and_restart_resumes_without_repeating(self):
        def until_stopped(packet, root, cancelled):
            intake.set_mode(self.store, self.policy, self.owner, "stopped")
            end = time.time() + 10
            while not cancelled() and time.time() < end:
                time.sleep(0.01)
            return {"raw": answer(None, "m", "s", ended="stopped")}

        self.worker.on("b", until_stopped, lambda p, r, c: write(r, f"{B}/b.txt", "b"))
        o = self.objective(toy("u1", [part("a", [f"{A}/**"]), part("b", [f"{B}/**"], depends=["a"])]))
        self.start(o)
        report = self.engine().run()
        self.assertIn("stopped", report["ended"])
        self.assertEqual((self.unit("u1")["state"], self.github.opened), ("Ready", 0))
        self.assertFalse(self.store.all("select * from claims"))
        with self.assertRaises(Denied):
            self.start(o)
        with self.assertRaisesRegex(Denied, "no credential"):
            intake.resume(self.store, self.policy, self.owner, o, lambda: ["no credential"])
        intake.resume(self.store, self.policy, self.owner, o, lambda: [])
        self.engine().run()
        self.assertEqual(self.unit("u1")["state"], "Validation")
        self.assertEqual([c["part_id"] for c in self.worker.calls], ["a", "b", "b", "reviewer"])

    def test_a_remote_stop_wins_over_a_local_go(self):
        self.start(self.objective(toy()))
        report = self.engine(external_control=lambda: "stopped").run()
        self.assertEqual((report["ended"], self.worker.calls), ("automation is stopped", []))

    def test_a_stop_during_review_prevents_the_push(self):
        self.worker.on("reviewer", lambda p, r, c: (intake.set_mode(self.store, self.policy, self.owner, "stopped"), {})[1])
        self.start(self.objective(toy()))
        self.engine().run()
        self.assertFalse([r for r in self.remote_refs() if r.startswith("refs/heads/ai/")])

    def test_drain_finishes_what_is_claimed_and_claims_nothing_new(self):
        self.worker.on("one", lambda p, r, c: (write(r, f"{A}/one.txt", "1"), intake.set_mode(self.store, self.policy, self.owner, "draining"), None)[2])
        self.policy.limits["issues_in_progress"] = 1
        self.start(self.objective(toy("u1"), toy("u2", [part("two", [f"{B}/**"])])))
        self.engine().run()
        self.assertEqual((self.unit("u1")["state"], self.unit("u2")["state"]), ("Validation", "Ready"))

    def test_a_missing_credential_spends_nothing_and_keeps_the_work(self):
        self.worker.missing = "no unattended Claude credential"
        self.start(self.objective(toy()))
        report = self.engine().run()
        self.assertIn("credential", report["ended"])
        self.assertEqual((self.unit("u1")["state"], self.store.all("select * from ledger")), ("Ready", []))

    def test_only_a_trusted_person_controls_the_engine(self):
        for login, source in (("someone-else", "gh"), ("", "gh")):
            with self.assertRaises(Denied):
                intake.set_mode(self.store, self.policy, intake.Actor(login, source), "stopped")

    def test_a_worker_or_a_mismatched_rerun_has_no_authority(self):
        import os
        from unittest import mock
        with mock.patch.dict(os.environ, {"ALGORIK_ENG_ROLE": "worker"}), self.assertRaises(Denied):
            intake.Actor.current(None)
        base = {"GITHUB_ACTIONS": "true", "GITHUB_ACTOR": "droderiquesit", "GITHUB_EVENT_NAME": "workflow_dispatch"}
        with mock.patch.dict(os.environ, {**base, "GITHUB_TRIGGERING_ACTOR": "mallory"}), self.assertRaises(Denied):
            intake.Actor.current(None)
        with mock.patch.dict(os.environ, {**base, "GITHUB_TRIGGERING_ACTOR": "droderiquesit", "GITHUB_EVENT_NAME": "issue_comment"}), self.assertRaises(Denied):
            intake.Actor.current(None)
        with mock.patch.dict(os.environ, {**base, "GITHUB_TRIGGERING_ACTOR": "droderiquesit", "GITHUB_EVENT_NAME": "schedule"}), self.assertRaises(Denied):
            intake.Actor.current(None).require(self.policy, "start")

    def test_a_lost_pull_request_answer_does_not_open_a_second(self):
        self.github.lose_open_answer = True
        self.start(self.objective(toy()))
        self.engine().run()
        self.assertEqual(self.unit("u1")["state"], "Blocked")
        from engctl.states import move
        u = self.unit("u1")
        move(self.store, "u1", "Validation", "reconciler", {"wake": "answer reconciled", "candidate": u["head_oid"]}, u["version"])
        self.engine().run()
        self.assertEqual((self.unit("u1")["pr"], self.github.opened), (100, 1))


if __name__ == "__main__":
    unittest.main()

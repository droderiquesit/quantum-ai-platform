"""Allowances, telemetry and settlement against known totals."""

import threading
import unittest

from engctl import capacity, view
from engctl.core import Blocked, Invalid, Policy, Stale
from engctl.store import Store
from tests.support import Lab, make_policy


def result(session, uuid, turns=1, **models):
    return {"session_id": session, "uuid": uuid, "num_turns": turns, "modelUsage": {m: {"inputTokens": i, "cacheReadInputTokens": r, "cacheCreationInputTokens": c, "outputTokens": o, "costUSD": 0.0} for m, (i, r, c, o) in models.items()}}


class Reservations(Lab):
    def setUp(self):
        super().setUp()
        self.budget = capacity.Budget(self.store, self.policy)

    def worked_example(self):
        """100,000 limit, 32,000 settled, 18,000 outstanding, 15,000 kept."""
        r = self.budget.reserve("u", "o", 1, "c", 32_000)
        self.budget.settle(r, 1, [{"id": "x", "model": "m", "input": 32_000, "cache_read": 0, "cache_create": 0, "output": 0}])
        self.budget.reserve("u", "o", 1, "c", 18_000)

    def test_the_worked_example(self):
        self.worked_example()
        self.assertEqual(self.budget.dimensions("c", None)["cycle"], {"limit": 100_000, "settled": 32_000, "outstanding": 18_000, "protected": 15_000, "dispatchable": 35_000, "verification": 50_000})

    def test_of_three_racing_15k_reservations_exactly_two_fit(self):
        self.worked_example()
        gate, won, lost = threading.Barrier(3), [], []

        def race():
            store = Store(self.dir / "state/state.db", self.clock)
            gate.wait()
            try:
                won.append(capacity.Budget(store, self.policy).reserve("u", "o", 1, "c", 15_000))
            except Blocked:
                lost.append(1)
            store.close()

        threads = [threading.Thread(target=race) for _ in range(3)]
        [t.start() for t in threads]
        [t.join() for t in threads]
        self.assertEqual((len(won), len(lost)), (2, 1))
        self.assertEqual(self.budget.dimensions("c", None)["cycle"]["dispatchable"], 5_000)
        # The reserve is still there for the review that these two will need.
        self.budget.reserve("u", "o", 1, "c", 15_000, "verification")

    def test_settling_twice_charges_once_and_a_crash_is_not_a_refund(self):
        a = self.budget.reserve("u", "o", 1, "c", 10_000)
        calls = [{"id": "x", "model": "m", "input": 100, "cache_read": 0, "cache_create": 0, "output": 5}]
        self.assertEqual((self.budget.settle(a, 1, calls), self.budget.settle(a, 1, calls), self.budget.settle(a, 1, None)), (105, 105, 105))
        self.budget.reserve("u", "o", 1, "c", 10_000)
        self.assertEqual(self.budget.abandon("u", 1), 1)
        self.assertEqual(self.budget.dimensions("c", None)["cycle"]["outstanding"], 10_000)
        self.budget.reconcile_uncertain("u")
        self.assertEqual(self.budget.dimensions("c", None)["cycle"]["settled"], 10_105)

    def test_paid_work_is_refused_at_a_zero_cap(self):
        with self.assertRaisesRegex(Blocked, r"capped at \$0.00"):
            self.budget.reserve("u", "o", 1, "c", 10, usd_micro=1)

    def test_yesterdays_spend_leaves_the_daily_window_but_an_open_hold_does_not(self):
        a = self.budget.reserve("u", "o", 1, "old", 10_000)
        self.budget.settle(a, 1, None)
        self.budget.reserve("u", "o", 1, "old", 7_000)
        self.clock.advance(capacity.DAY + 1)
        d = self.budget.dimensions("new", None)["daily"]
        self.assertEqual((d["settled"], d["outstanding"]), (0, 7_000))

    def test_a_reservation_from_another_generation_is_refused(self):
        a = self.budget.reserve("u", "o", 2, "c", 10)
        with self.assertRaises(Stale):
            self.budget.settle(a, 1, None)


class Usage(Lab):
    def test_a_child_model_is_counted_once_beside_its_parent(self):
        calls = capacity.usage_from_result(self.store, result("s", "e1", big=(100, 1000, 50, 20), small=(10, 0, 0, 5)))
        self.assertEqual(sum(capacity.accounting_tokens(c) for c in calls), 1185)

    def test_a_resumed_session_is_charged_only_for_what_is_new(self):
        first = capacity.usage_from_result(self.store, result("s", "e1", m=(100, 0, 0, 10)))
        again = capacity.usage_from_result(self.store, result("s", "e2", 2, m=(150, 0, 0, 15)))
        replay = capacity.usage_from_result(self.store, result("s", "e2", 2, m=(150, 0, 0, 15)))
        fork = capacity.usage_from_result(self.store, result("s2", "e3", m=(100, 0, 0, 10)))
        self.assertEqual([sum(capacity.accounting_tokens(c) for c in x) for x in (first, again, replay, fork)], [110, 55, 0, 110])

    def test_missing_usage_is_unknown_and_never_free(self):
        self.assertIsNone(capacity.usage_from_result(self.store, {"session_id": "s"}))
        self.assertIsNone(capacity.usage_from_result(self.store, {"session_id": "s", "modelUsage": {}}))
        self.assertIsNone(capacity.usage_from_result(self.store, {"session_id": "s", "modelUsage": {"m": {"outputTokens": 4}}}))


class Telemetry(Lab):
    def test_missing_stale_zero_and_reset_are_four_different_things(self):
        self.assertEqual(capacity.account_state(self.store, self.policy)["mode"], "unknown")
        capacity.ingest_statusline(self.store, {"rate_limits": {"five_hour": {}, "seven_day": None}})
        self.assertEqual(capacity.account_state(self.store, self.policy)["mode"], "unknown")
        for used, mode in ((10, "normal"), (85, "reduced"), (95, "review_only"), (100, "exhausted")):
            capacity.ingest_statusline(self.store, {"rate_limits": {"five_hour": {"used_percentage": used, "resets_at": self.clock.now() + 1000}}})
            self.assertEqual(capacity.account_state(self.store, self.policy)["mode"], mode)
        self.clock.advance(self.policy.limits["capacity_fresh_seconds"] + 1)
        self.assertEqual(capacity.account_state(self.store, self.policy)["mode"], "unknown")
        self.assertEqual(capacity.reading(self.store, "account:five_hour", 300)["label"], "stale")
        capacity.ingest_statusline(self.store, {"rate_limits": {"five_hour": {"used_percentage": 100, "resets_at": self.clock.now() + 5}}})
        self.clock.advance(6)
        self.assertEqual(capacity.account_state(self.store, self.policy)["mode"], "unknown", "a window past its reset says nothing")

    def test_a_rejection_wins_over_an_optimistic_window(self):
        self.account(80)
        capacity.ingest_rate_event(self.store, {"status": "rejected", "rateLimitType": "seven_day", "resetsAt": self.clock.now() + 99})
        self.assertEqual(capacity.account_state(self.store, self.policy)["mode"], "exhausted")

    def test_context_thresholds(self):
        got = [capacity.context_action(self.policy, x) for x in (None, 0, 59, 60, 75, 85, 100)]
        self.assertEqual(got, ["unknown", "continue", "continue", "stop_loading", "checkpoint", "handoff", "handoff"])

    def test_after_compaction_context_falls_and_spend_does_not(self):
        line = view.statusline(self.store, self.policy, {"session_id": "s", "context_window": {"remaining_percentage": 10}})
        self.assertIn("context 90% (handoff)", line)
        spent = capacity.Budget(self.store, self.policy).dimensions("", None)["daily"]["settled"]
        line = view.statusline(self.store, self.policy, {"session_id": "s", "context_window": {"remaining_percentage": 80}})
        self.assertIn("context 20% (continue)", line)
        self.assertEqual(capacity.Budget(self.store, self.policy).dimensions("", None)["daily"]["settled"], spent)
        self.assertIn("context ?", view.statusline(self.store, self.policy, {}))


class PolicyFile(unittest.TestCase):
    def test_a_policy_that_relaxes_a_guard_does_not_load(self):
        for change in (lambda d: d["release"].update(live=True), lambda d: d["release"].update(refused=[]), lambda d: d["cleanup"].update(default="owned-merged-only"),
                       lambda d: d["cleanup"].update(namespace="refs/heads/"), lambda d: d.update(trusted_actors=[]), lambda d: d["limits"].update(lease_seconds=60),
                       lambda d: d["limits"].update(cycle_tokens=-1), lambda d: d["limits"].update(verification_reserve_percent=0)):
            good = make_policy()
            change(good.data)
            with self.assertRaises(Invalid):
                Policy(good.data)


if __name__ == "__main__":
    unittest.main()

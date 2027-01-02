"""The whole backlog from one start: intake, tests first, many tickets at once,
outside models, and the merge that closes a ticket without a person."""

from __future__ import annotations

import json
import os
import pathlib
import re
import shutil
from unittest import mock

from engctl import assignment, backlog, capacity, cli, continuous, handoff, intake, project, scheduler, verify, worker
from engctl.core import ROOT, Blocked, Denied, EngError, Invalid, Policy, matches
from engctl.registry import Registry
from tests.support import A, B, OWNER, Lab, part, toy, write
from tests.test_continuous import Service, planned

SPEC = "specs/002-toy"
PROOF = "cargo test -p toy-a"
FOLDERS = [f"backend/crates/libs/toy-{x}" for x in "cdefghijkl"]


def tasks(n: int, needs: str = "none", proof: str = "") -> str:
    return "".join(f"- [ ] T{i:03} Write it in `{FOLDERS[i - 1]}/src/new.rs` (new)\n  - Key: TOY-{i}\n  - Covers: AC-00{i}\n  - Needs: {needs}\n  - Risk: Low\n" + (f"  - Proof: `{proof}`\n" if proof else "")
                   for i in range(1, n + 1))


def ticket(n: int, **more) -> dict:
    return planned(n, key=f"TOY-{n}", ref=f"{SPEC} T{n:03}", **more)


class CommittedNumbers(Lab):
    def test_the_committed_limits_fit_each_other_and_the_workflow(self):
        policy = Policy.load()
        limits, places = policy.limits, policy.data["tickets_by_account"]
        self.assertGreaterEqual(limits["cycle_tokens"], 2 * limits["part_tokens"] + 2 * limits["review_tokens"], "one ticket: tests, code and two reviews")
        self.assertGreaterEqual(limits["daily_tokens"], places["normal"] * limits["cycle_tokens"])
        self.assertGreaterEqual(limits["issues_in_progress"], places["normal"])
        self.assertEqual(limits["machines"] * limits["tickets_per_machine"], places["normal"], "as many tickets as the machines hold, when each is full")
        self.assertTrue(places["normal"] >= places["unknown"] >= places["reduced"] >= 1)
        self.assertEqual((places["review_only"], places["exhausted"]), (0, 0), "a spent plan starts no ticket")
        flow = (ROOT / ".github/workflows/algorik-control.yml").read_text()
        job = lambda name: int(re.search(rf"\n  {name}:\n(?:.*\n)*?    timeout-minutes: (\d+)", flow)[1])
        self.assertGreater(job("work"), limits["cycle_minutes"] + 10)
        self.assertGreater(int(re.search(r"lanes.sh review\n +timeout-minutes: (\d+)", flow)[1]), limits["review_minutes"] + 5, "it ends by itself and says what it spent")
        self.assertGreater(continuous.LEASE_SECONDS, 60 * (job("work") + job("review") + job("publish") + 60), "only a dead run may lose its ticket")

    def test_a_role_may_edit_what_its_tickets_need_and_nothing_protected(self):
        policy, registry = Policy.load(), Registry(ROOT)
        for function, path in (("implementer-backend", "backend/crates/apps/qip-api/src/new.rs"), ("implementer-data", "backend/Cargo.lock"), ("tester", "backend/Cargo.lock")):
            with self.subTest(function):
                worker.check_paths(policy, registry, function, [path], [path])
        for path in ("backend/Cargo.toml", "backend/crates/apps/qip-api/src/new.rs"):
            with self.subTest(path), self.assertRaisesRegex(Denied, "may not edit"):
                worker.check_paths(policy, registry, "tester", [path], [path])
        never = [path for f in registry.functions.values() for path in f.get("also_edits", []) if matches(path, policy.protected_globs())]
        self.assertEqual(never, [])

    def test_the_files_that_hold_the_paper_boundary_are_closed_or_high_risk(self):
        policy = Policy.load()
        for path in ("docs/product/PLATFORM-BRIEF.md", *(f"backend/crates/tests/qip-acceptance/tests/{x}.rs" for x in ("paper_boundary", "infrastructure", "acceptance", "security", "compliance_proof"))):
            self.assertTrue((ROOT / path).is_file() and matches(path, policy.protected_globs()), path)
        for path in ("backend/crates/apps/qip-api/src/main.rs", "backend/crates/apps/qip-fastbrain/src/main.rs", "backend/crates/apps/qip-deepbrain/src/main.rs", "backend/crates/edge/qip-edge/src/lib.rs",
                     "backend/crates/services/qip-cost-router/src/lib.rs", "backend/crates/services/qip-risk-engine/src/autonomy.rs", "frontend/package-lock.json", "frontend/portal/package.json", "frontend/packages/ui/package.json"):
            self.assertTrue((ROOT / path).is_file(), path)
            self.assertEqual([policy.risk_floor(r, [path]) for r in ("Low", "Standard", "Restricted")], ["High", "High", "Restricted"], path)
        self.assertEqual(policy.risk_floor("Low", ["backend/crates/edge/**"]), "High", "a folder around them")
        self.assertEqual(policy.risk_floor("Low", [f"{A}/src/x.rs", "frontend/portal/**"]), "Low")

    def test_every_outside_model_has_a_hard_stop_and_writes_public_work_only(self):
        models = Registry(ROOT).models
        outside = {n: r for n, r in models["routes"].items() if r["provider"] in ("openrouter", "huggingface")}
        self.assertGreaterEqual(len(outside), 5)
        for name, r in outside.items():
            self.assertEqual(r["data"], ["public", "synthetic"], name)
            self.assertTrue(r["model"].endswith(":free") if r["provider"] == "openrouter" else r["session_usd"] > 0, name)
        paid = models["pools"]["huggingface-included"]
        most = max(r["session_usd"] for r in outside.values() if r.get("pool") == "huggingface-included")
        self.assertLessEqual(paid["sessions"] * most, 2.0, "the plan includes two dollars")
        self.assertGreaterEqual(paid["hours"], 31 * 24)
        for f in Registry(ROOT).functions.values():
            self.assertNotIn(f["route"], outside, "a role's own route, a review's above all, is Claude")


class Backlog(Lab):
    def read(self, path):
        return {f"{SPEC}/spec.md": "spec", f"{SPEC}/tasks.md": self.text}[path]

    def setUp(self):
        super().setUp()
        self.text = tasks(3)

    def take(self, *issues):
        return backlog.refresh(self.store, self.policy, self.registry, list(issues), self.read)

    def test_one_start_takes_in_every_trusted_ticket_once_and_later_ones_too(self):
        with self.assertRaises(Denied):
            backlog.begin(self.store, self.policy, intake.Actor("stranger", "gh"))
        self.assertIsNone(backlog.authorized(self.store))
        backlog.begin(self.store, self.policy, self.owner)
        first = self.take(ticket(1, labels=["eng:hold"]), ticket(2, author="stranger"), planned(9, body="", key="TOY-3", ref=f"{SPEC} T002"))
        self.assertEqual(first["added"], ["TOY-1"])
        self.assertEqual(list(first["skipped"]), ["9"], "one bad ticket is named and stops no other")
        self.assertEqual(self.take(ticket(1))["added"], [])
        began = backlog.authorized(self.store)
        self.clock.advance(50)
        backlog.begin(self.store, self.policy, self.owner)
        self.assertEqual(backlog.authorized(self.store), began, "a second start moves no hold")
        with self.store.tx() as db:
            db.execute("update objectives set status='complete'")
        self.assertEqual(self.take(ticket(1), ticket(3))["added"], ["TOY-3"])
        self.assertEqual(self.store.one("select status from objectives")["status"], "active", "new work reopens a finished backlog")

    def test_new_text_reaches_a_ticket_nobody_started_and_no_other(self):
        backlog.begin(self.store, self.policy, self.owner)
        self.take(ticket(1), ticket(2))
        old = self.unit("TOY-1")["spec_revision"]
        scheduler.claim_unit(self.store, self.policy, "TOY-2", "w")
        self.text = self.text.replace("Write it", "Write it well")
        self.assertEqual(self.take(ticket(1), ticket(2))["updated"], ["TOY-1"])
        self.assertNotEqual(self.unit("TOY-1")["spec_revision"], old)

    def test_a_file_of_the_specification_is_followed_and_not_a_part_of_its_own(self):
        """`contracts/decisions.md` gave a writer a part nobody could finish."""
        backlog.begin(self.store, self.policy, self.owner)
        self.text = self.text.replace("(new)", "(new), following `contracts/a.md`, and write `docs/product/b.md`", 1)
        self.take(ticket(1))
        self.assertIn("contracts/a.md", [x for p in scheduler.unit_parts(self.store, "TOY-1") for x in p["paths"]], "premise")
        # One try that left no commit, then the same text read as it is meant.
        unit = scheduler.claim_unit(self.store, self.policy, "TOY-1", "w")
        self.assertEqual(self.unit("TOY-1")["attempts"], 1, unit)
        with self.store.tx() as db:
            db.execute("update units set state='Ready', branch='ai/feat/x', base_oid='b', head_oid='b' where id='TOY-1'")
        known = self.read
        self.read = lambda path: "the contract" if path == f"{SPEC}/contracts/a.md" else known(path)
        self.assertEqual(self.take(ticket(1))["updated"], ["TOY-1"])
        parts = scheduler.unit_parts(self.store, "TOY-1")
        paths = [x for p in parts for x in p["paths"]]
        self.assertTrue("docs/product/b.md" in paths and not [x for x in paths if "contracts" in x], paths)
        self.assertIn(f"following `{SPEC}/contracts/a.md`", parts[0]["objective"])
        with self.store.tx() as db:
            db.execute("update units set head_oid='c' where id='TOY-1'")
        self.text = self.text.replace("Write it", "Write it well")
        self.assertEqual(self.take(ticket(1))["updated"], [], "something is written for it now")

    def test_a_ticket_that_waits_for_something_nobody_here_will_finish_is_named(self):
        self.text = tasks(2, needs="OWNER-DECISION-01")
        backlog.begin(self.store, self.policy, self.owner)
        self.assertEqual(self.take(ticket(1))["waiting_for_a_person"], {"TOY-1": "OWNER-DECISION-01"})


class Swarm(Service):
    """Several runs of the control workflow on one shared state."""

    def setUp(self):
        super().setUp()
        self.policy.limits.update(issues_in_progress=8, daily_tokens=10_000_000, objective_tokens=10_000_000)
        self.labelled: dict[int, float] = {}
        self.github.label_set_at = lambda n, label: self.labelled.get(n)

    @staticmethod
    def also(env, **values):
        env.values.update(values)
        return env

    def many(self, n: int, **more):
        self.enroll(*(toy(f"u{i}", [part("one", [f"{FOLDERS[i]}/**"])], **more) for i in range(n)))

    def work(self, run: int) -> str:
        folder = str(self.dir / f"c{run}")
        self.call("cycle", "work", "--folder", folder, run=run)
        return folder

    def test_each_run_takes_one_ticket_and_asks_for_the_next_while_a_machine_is_free(self):
        self.active()
        self.many(6)
        places = self.policy.data["tickets_by_account"]["unknown"] = 4
        taken, asked = [], []
        for run in range(700, 700 + places):
            self.github.dispatched.clear()
            self.assertTrue(self.due(run=run)["work"])
            taken.append(continuous.cycles(self.state())[f"run-{run}"]["unit"])
            asked.append(("algorik-control.yml", "main") in self.github.dispatched)
        self.assertEqual(len(set(taken)), places, "no ticket twice")
        self.assertEqual(asked, [True] * (places - 1) + [False])
        full = self.due(run=750)
        self.assertFalse(full["work"])
        self.assertIn(f"a free machine: {places} tickets are in work (account unknown)", full["why"])

    def test_a_machine_takes_two_tickets_and_no_more_machines_start_than_allowed(self):
        self.active()
        self.many(8)
        self.policy.limits.update(tickets_per_machine=2, machines=2)
        asked, lanes = [], []
        for run in (700, 701):
            self.github.dispatched.clear()
            said = self.dir / f"said{run}"
            with mock.patch.object(self, "env", lambda *a, real=self.env: self.also(real(*a), GITHUB_OUTPUT=str(said))):
                self.assertTrue(self.due(run=run)["work"])
            asked.append(("algorik-control.yml", "main") in self.github.dispatched)
            lanes += [x for x in said.read_text().splitlines() if x.startswith("lanes=")]
        held = continuous.cycles(self.state())
        self.assertEqual(sorted(held), ["run-700", "run-700.2", "run-701", "run-701.2"])
        self.assertEqual(len({c["unit"] for c in held.values()}), 4, "no ticket twice")
        self.assertEqual((asked, lanes), ([True, False], ["lanes=1 2"] * 2))
        full = self.due(run=702)
        self.assertFalse(full["work"], "the account allows eight, and both machines are in use")
        self.assertIn("a free machine: 4 tickets are in work", full["why"])

    def test_the_second_ticket_of_a_machine_shares_no_file_with_the_first(self):
        self.active()
        self.enroll(toy("u1"), toy("u2"), toy("u3", [part("one", [f"{FOLDERS[1]}/**"])]))
        self.policy.limits["tickets_per_machine"] = 2
        self.due(run=703)
        self.assertEqual({o: c["unit"] for o, c in continuous.cycles(self.state()).items()}, {"run-703": "u1", "run-703.2": "u3"})

    def test_the_tickets_of_one_machine_end_apart_and_its_last_lane_asks_for_more(self):
        """One crashed lane may not take the other's work with it, and a wake
        after the first would find one place and start a half empty machine."""
        self.active()
        self.many(4)
        self.policy.limits["tickets_per_machine"] = 2
        self.due(run=704)
        folder, asked = {}, []
        for lane in ("1", "2"):
            with mock.patch.object(self, "env", lambda *a, real=self.env: self.also(real(*a), ALGORIK_LANE=lane)):
                folder[lane] = str(self.dir / f"c704-{lane}")
                self.call("cycle", "work", "--folder", folder[lane], run=704)
        (pathlib.Path(folder["1"]) / "reviewed/state.json").write_text("{")
        for lane, more in (("1", "1"), ("2", "")):
            self.github.dispatched.clear()
            with mock.patch.object(self, "env", lambda *a, real=self.env: self.also(real(*a), ALGORIK_LANE=lane, ALGORIK_MORE_LANES=more)):
                if lane == "1":
                    with self.assertRaises(Denied):
                        self.call("cycle", "publish", "--folder", folder[lane], run=704)
                    self.assertEqual(sorted(continuous.cycles(self.state())), ["run-704.2"])
                else:
                    self.call("cycle", "publish", "--folder", folder[lane], run=704)
            asked.append(("algorik-control.yml", "main") in self.github.dispatched)
        self.assertEqual((self.github.opened, asked), (1, [False, True]))
        self.assertEqual(continuous.cycles(self.state()), {})
        spent = [r["id"] for r in self.state().all("select id from ledger")]
        self.assertIn("unreadable:run-704", spent)
        self.assertNotIn("unreadable:run-704.2", spent)

    def test_one_ticket_or_one_run_is_given_out_once(self):
        continuous.take_ticket(self.store, "run-1", "u1")
        for owner, unit in (("run-2", "u1"), ("run-1", "u2")):
            with self.subTest(owner=owner), self.assertRaises(Blocked):
                continuous.take_ticket(self.store, owner, unit)
        continuous.take_ticket(self.store, "run-2", "u2")
        self.clock.advance(continuous.LEASE_SECONDS + 1)
        continuous.take_ticket(self.store, "run-3", "u1")

    def test_the_board_is_asked_for_once_after_a_ticket_moved(self):
        out = self.dir / "out"

        def board(run):
            out.write_text("")
            with mock.patch.object(self, "env", lambda *a, real=self.env: self.also(real(*a), GITHUB_OUTPUT=str(out))):
                self.due(run=run)
            return dict(line.split("=") for line in out.read_text().split())["board"]
        self.active()
        self.many(1)
        self.assertEqual([board(780), board(781), board(782)][-1], "false", "nothing moved since")
        self.call("cycle", "publish", "--folder", self.work(780), run=780)
        self.assertEqual([board(783), board(784)], ["true", "false"])

    def test_tickets_that_touch_the_same_files_never_run_together(self):
        self.active()
        self.enroll(toy("u1"), toy("u2", [part("one", [f"{A}/src/**"])]), toy("u3", [part("one", [f"{B}/**"])]))
        got = [self.due(run=710 + i) for i in range(3)]
        self.assertEqual([g["work"] for g in got], [True, True, False])
        self.assertEqual({c["unit"] for c in continuous.cycles(self.state()).values()}, {"u1", "u3"})
        # Its pull request still holds the files after the run has ended.
        self.call("cycle", "publish", "--folder", self.work(710), run=710)
        self.assertEqual(self.github.opened, 1)
        self.assertFalse(self.due(run=714)["work"])
        self.github.squash(100)
        self.assertTrue(self.due(run=715)["work"])

    def test_two_runs_that_finish_together_both_keep_their_work(self):
        self.active()
        self.many(2)
        for run in (720, 721):
            self.assertTrue(self.due(run=run)["work"])
        one, two = self.work(720), self.work(721)
        with self.racing(lambda: self.call("cycle", "publish", "--folder", two, run=721), "publish"):
            self.call("cycle", "publish", "--folder", one, run=720)
        st = self.state()
        self.assertEqual({u["id"]: u["state"] for u in st.all("select id, state from units")}, {"u0": "Validation", "u1": "Validation"})
        self.assertEqual(sorted(u["pr"] for u in st.all("select pr from units")), [100, 101])
        self.assertEqual(st.one("select count(distinct unit_id) c from ledger")["c"], 2)
        self.assertEqual(continuous.cycles(st), {})

    racing = __import__("tests.test_continuous", fromlist=["Wakes"]).Wakes.racing

    def test_a_run_may_hand_over_its_own_ticket_and_no_other(self):
        self.active()
        self.many(2)
        self.reviews = False  # the seal would find it first
        self.due(run=730)
        folder = pathlib.Path(self.work(730))
        mine = continuous.cycles(self.state())["run-730"]["unit"]
        other = {"u0": "u1", "u1": "u0"}[mine]
        from engctl.store import Store
        forged = Store(":memory:", self.clock)
        forged.load((folder / "state.json").read_text())
        forged.db.execute("update units set attempts=attempts+1 where id=?", (other,))
        (folder / "state.json").write_text(forged.export())
        with self.assertRaisesRegex(Denied, "of a ticket it was not given"):
            self.call("cycle", "publish", "--folder", str(folder), run=730)
        st = self.state()
        self.assertEqual({u["id"]: u["state"] for u in st.all("select id, state from units")}, {mine: "Blocked", other: "Ready"})
        self.assertEqual(self.github.opened, 0)

    def test_a_review_by_the_job_that_ran_the_code_is_refused(self):
        from engctl.store import Store
        for n, forge in enumerate(("update units set review='{\"reviews\": []}'", "update units set state='Validation'", "update registry set reviewed_oid=expected_oid")):
            with self.subTest(forge):
                self.active()
                self.enroll(toy(f"u{n}", [part("one", [f"{FOLDERS[n]}/**"])]))
                self.reviews = False
                self.due(run=760 + n)
                folder = pathlib.Path(self.work(760 + n))
                forged = Store(":memory:", self.clock)
                forged.load((folder / "state.json").read_text())
                forged.db.execute(forge + (f" where unit_id='u{n}'" if "registry" in forge else f" where id='u{n}'"))
                (folder / "state.json").write_text(forged.export())
                for job in ("review", "publish"):
                    with self.assertRaisesRegex(Denied, "claims a review of it"):
                        self.call("cycle", job, "--folder", str(folder), run=760 + n)
        self.assertEqual(self.github.opened, 0)

    def test_only_the_record_the_review_job_sealed_is_published(self):
        self.active()
        self.many(1)
        self.due(run=770)
        folder = self.work(770)
        self.seals[folder] = "0" * 64
        with self.assertRaisesRegex(Denied, "not the record the review job sealed"):
            self.call("cycle", "publish", "--folder", folder, run=770)
        self.assertEqual(self.github.opened, 0)

    def test_the_writer_and_the_reviewer_work_on_different_machines_and_work_outlives_a_lost_review(self):
        self.active()
        self.many(1)
        self.reviews = False
        self.due(run=771)
        folder = self.work(771)
        roles = lambda: [c["part_id"] for c in self.worker.calls]
        self.assertEqual(roles(), ["one"])
        self.call("cycle", "publish", "--folder", folder, run=771)
        self.assertEqual((self.state().one("select state from units")["state"], self.github.opened), ("Review", 0))
        self.assertNotIn("unreadable:run-771-review", [r["id"] for r in self.state().all("select id from ledger")])
        self.reviews = True
        self.assertTrue(self.due(run=772)["work"])
        self.call("cycle", "publish", "--folder", self.work(772), run=772)
        self.assertEqual((roles(), self.github.opened), (["one", "reviewer"], 1))

    def test_a_review_that_died_without_a_word_is_charged(self):
        self.active()
        self.many(1)
        self.reviews = False
        self.due(run=778)
        folder = self.work(778)
        with mock.patch.object(self, "env", lambda *a, real=self.env: self.also(real(*a), ALGORIK_REVIEW="failure")):
            self.call("cycle", "publish", "--folder", folder, run=778)
        self.assertIn("unreadable:run-778-review", [r["id"] for r in self.state().all("select id from ledger")])

    def stuck(self, run):
        """One ticket whose worker never hands over anything usable."""
        self.github.dispatched.clear()
        self.assertTrue(self.due(run=run)["work"])
        self.github.dispatched.clear()
        self.call("cycle", "publish", "--folder", self.work(run), run=run)
        return ("algorik-control.yml", "main") in self.github.dispatched

    def test_a_stuck_ticket_gives_its_machine_to_the_next_at_once(self):
        self.active()
        self.many(6)
        self.worker.on("one", lambda p, r, c: write(r, "elsewhere.txt", "x"))
        self.policy.limits.update(stuck_then_wait=3, stuck_then_pause=5)
        self.assertEqual([self.stuck(700), self.stuck(701)], [True, True], "756 tickets once waited two hours here")
        self.assertEqual(self.state().one("select count(*) c from units where state='Blocked'")["c"], 2)
        self.assertEqual([self.stuck(702), self.stuck(703)], [False, False], "a fault of our own is not repeated at full speed")
        self.assertEqual(self.state().control("automation"), "running")
        self.assertFalse(self.stuck(704))
        self.assertEqual(self.state().control("automation"), "paused")

    def test_a_refused_cycle_gives_its_machine_to_the_next_at_once(self):
        self.active()
        self.many(2)
        self.reviews = False
        self.due(run=710)
        folder = self.work(710)
        self.github.dispatched.clear()
        (pathlib.Path(folder) / "state.json").write_text("{")
        with self.assertRaises(Denied):
            self.call("cycle", "publish", "--folder", folder, run=710)
        self.assertIn(("algorik-control.yml", "main"), self.github.dispatched)

    def test_progress_ends_the_count_of_stuck_tickets(self):
        self.assertEqual([continuous.note_end(self.store, self.policy, m) for m in (False, False, True, False)], [1, 2, 0, 1])

    def test_an_edited_engine_tries_its_stuck_tickets_again(self):
        self.active()
        self.many(2)
        self.worker.on("one", lambda p, r, c: write(r, "elsewhere.txt", "x"))
        self.stuck(720)
        self.assertIn("circuit open", self.state().one("select blocker from units where state='Blocked'")["blocker"])

        def proven(st):
            st.set_control("installation", json.dumps({"digest": continuous.digest(ROOT), "again": True}), OWNER)
            st.set_control("continuous", "setup", OWNER)
            self.assertTrue(continuous.finish_again(st, []))
        self.edit(proven)
        st = self.state()
        self.assertEqual([u["state"] for u in st.all("select state from units")], ["Ready"] * 2)
        self.assertEqual(st.all("select * from failures"), [])
        self.assertTrue(self.due(run=721)["work"])
        self.assertEqual(continuous.cycles(self.state())["run-721"]["unit"], "u0")
        self.worker.on("one")
        self.call("cycle", "publish", "--folder", self.work(721), run=721)
        self.assertEqual(self.github.opened, 1, "it goes all the way this time")

    def elsewhere(self, name: str):
        """The next job: another disk, and a machine of the same name."""
        for home in self.dir.glob("home*"):
            shutil.rmtree(home / "trees", ignore_errors=True)
        self.git = self.clone(name)
        return mock.patch.object(self, "env", lambda *a, real=type(self).env: self.also(real(self, *a), GITHUB_JOB=name))

    def test_a_reviewer_on_a_machine_of_the_same_name_finds_the_work_and_a_ticket_lost_that_way_comes_back(self):
        """The first finished ticket was given up here: both machines were
        called `runnervmtxfie`, and the files were on the other one."""
        from engctl import branches
        self.active()
        self.many(2)
        self.reviews = False

        def through(run: int) -> None:
            with self.elsewhere(f"due{run}"):
                self.assertTrue(self.due(run=run)["work"])
            with self.elsewhere(f"work{run}"):
                folder = self.work(run)
            with self.elsewhere(f"review{run}"):
                self.call("cycle", "review", "--folder", folder, run=run)
            with self.elsewhere(f"publish{run}"):
                self.call("cycle", "publish", "--folder", folder, run=run)
        with mock.patch.object(branches, "host_id", lambda: "runnervmtxfie"), mock.patch.object(scheduler, "host_id", lambda: "runnervmtxfie"):
            through(730)
        lost = self.state().one("select * from units where state='Blocked'")
        self.assertIn("is missing; it is not recreated", lost["blocker"], "premise")
        through(731)
        self.assertEqual(self.github.opened, 1, "the other ticket goes all the way")

        def proven(st):
            st.set_control("installation", json.dumps({"digest": continuous.digest(ROOT), "again": True}), OWNER)
            st.set_control("continuous", "setup", OWNER)
            self.assertTrue(continuous.finish_again(st, []))
        self.edit(proven)
        wrote = [c["part_id"] for c in self.worker.calls]
        through(732)
        self.assertEqual((self.github.opened, self.state().one("select head_oid from units where id=?", lost["id"])["head_oid"]), (2, lost["head_oid"]), "the same commit, reviewed at last")
        self.assertEqual([c["part_id"] for c in self.worker.calls][len(wrote):], ["reviewer"], "nothing is written twice")

    def test_work_put_on_hold_while_it_ran_is_saved_and_not_published(self):
        self.active()
        self.many(1)
        self.due(run=773)
        folder = self.work(773)
        with mock.patch.object(continuous, "on_hold_now", lambda *a: True):
            self.call("cycle", "publish", "--folder", folder, run=773)
        head = self.state().one("select head_oid from units")["head_oid"]
        self.assertIn(head, [oid for ref, oid in self.remote_refs().items() if ref.startswith("refs/algorik/wip/")])
        self.assertEqual(self.github.opened, 0)

    def test_a_run_that_never_came_back_is_charged_and_its_second_try_is_another_run(self):
        self.active()
        self.many(1)
        self.due(run=774)
        self.clock.advance(continuous.LEASE_SECONDS + 1)
        self.assertTrue(self.due(run=775)["work"], "its ticket is free again")
        self.assertEqual([r["id"] for r in self.state().all("select id from ledger")], ["unreadable:run-774"])
        with mock.patch.dict(os.environ, {"GITHUB_RUN_ID": "9", "GITHUB_RUN_ATTEMPT": "2"}):
            self.assertEqual(cli._owner(), "run-9-2")

    def test_a_list_of_tickets_that_cannot_be_read_stops_nothing_else(self):
        self.active()
        self.many(1)
        self.edit(lambda st: (st.db.execute("pragma foreign_keys=off"), st.set_control("backlog", json.dumps({"at": self.clock.now(), "by": OWNER}), OWNER),
                              st.db.execute("update objectives set id='backlog'"), st.db.execute("update units set objective_id='backlog'")))
        self.github.open_issues = mock.Mock(side_effect=EngError("HTTP 403"))
        self.assertTrue(self.due(run=776)["work"])
        self.assertTrue(self.github.open_issues.called)

    def test_nothing_new_starts_on_a_broken_integration_branch_but_its_repair(self):
        self.enroll(toy("u1"), toy("u2", [part("one", [f"{B}/**"])]), toy("repair-x", [part("one", [f"{A}/**"])]))
        store = self.state()
        self.assertEqual(len(continuous.ready(store, self.policy)[0]), 3, "premise")
        store.set_control("trunk", "broken at x", "t")
        self.assertEqual(continuous.ready(store, self.policy)[0], ["repair-x"])
        continuous.take_ticket(store, "run-1", "u1")
        self.policy.limits["issues_in_progress"] = 1
        self.assertEqual(continuous.ready(store, self.policy)[0], ["repair-x"], "it does not wait for the files of what waits for it")

    def test_a_ticket_sent_back_still_holds_the_files_of_its_open_pull_request(self):
        self.enroll(toy("u1"), toy("u2", [part("one", [f"{A}/src/**"])]))
        store = self.state()
        self.assertEqual(scheduler.occupied(store, []), {})
        store.db.execute("update units set pr=100 where id='u1'")
        self.assertEqual(list(scheduler.occupied(store, [])), ["u1"])

    def test_an_account_reading_only_falls_within_its_window(self):
        store, other = self.state(), self.state()
        now = self.clock.now()
        say = lambda st, value, resets: capacity.record(st, "account:week", value, "stream", "account", resets_at=resets)
        say(store, 20.0, now + 1000)
        self.clock.advance(5)
        for value, resets, kept in ((90.0, now + 1000, 20.0), (5.0, now + 99 * 86_400, 20.0), (10.0, now + 1000, 10.0)):
            with self.subTest(value=value):
                say(other, value, resets)
                with store.tx() as db:
                    handoff._readings(db, store, other)
                self.assertEqual(store.one("select value from telemetry where name='account:week'")["value"], kept)

    def test_a_label_from_before_the_start_is_released_and_a_later_one_holds(self):
        self.active()
        self.many(2)
        self.edit(lambda st: (st.db.execute("pragma foreign_keys=off"), st.set_control("backlog", json.dumps({"at": self.clock.now(), "by": OWNER}), OWNER),
                              st.db.execute("update objectives set id='backlog'"), st.db.execute("update units set objective_id='backlog', issue=case id when 'u0' then 10 else 11 end")))
        began = backlog.authorized(self.state())["at"]
        self.github.issues = {n: planned(n, labels=["eng:hold"]) for n in (10, 11)}
        self.github.open_issues = lambda: []
        self.labelled = {10: began - 5, 11: began + 5}
        self.assertEqual(self.due(run=740)["ready"], ["u0"])
        self.assertEqual(self.github.unlabelled, [10], "gone, so that it can be put on again")
        self.labelled = {10: None, 11: None}
        self.assertEqual(self.due(run=741)["ready"], [], "a label whose date cannot be read holds")

    def test_the_backlog_command_needs_the_owner_and_a_preview_changes_nothing(self):
        self.active()
        self.github.open_issues = lambda: []
        tip = self.git.remote_oid("origin", "refs/algorik/state")
        self.assertEqual(self.call("backlog", "preview")["running"], False)
        self.assertEqual(self.git.remote_oid("origin", "refs/algorik/state"), tip)
        for event, actor in (("workflow_dispatch", "stranger"), ("workflow_dispatch", continuous.BOT), ("schedule", OWNER)):
            with self.subTest(event=event, actor=actor), self.assertRaises(Denied):
                self.call("backlog", "start", event=event, actor=actor)
        self.assertIsNone(backlog.authorized(self.state()))
        self.call("backlog", "start")
        self.assertEqual(backlog.authorized(self.state())["by"], OWNER)

    def test_a_started_backlog_is_read_from_the_integration_branch_and_goes_to_work(self):
        seed = self.clone("seed9")
        for name, text in (("spec.md", "spec"), ("tasks.md", tasks(3))):
            write(seed.path, f"{SPEC}/{name}", text)
        for folder in FOLDERS[:3]:  # a crate that is not there yet takes the workspace manifest for itself
            write(seed.path, f"{folder}/Cargo.toml", "x")
        seed.run("add", "-A")
        seed.run("commit", "-qm", "spec")
        seed.run("push", "-q", "origin", "main")
        self.github.issues = {n: ticket(n) for n in (1, 2, 3)}
        self.github.open_issues = lambda: list(self.github.issues.values())
        self.active()
        self.assertFalse(self.due()["work"], "premise: a planned backlog nobody started stays idle")
        self.assertEqual(self.state().all("select id from units"), [])
        self.call("backlog", "start")
        for run in (760, 761, 762):
            self.assertTrue(self.due(run=run)["work"])
        self.assertEqual({c["unit"] for c in continuous.cycles(self.state()).values()}, {"TOY-1", "TOY-2", "TOY-3"})

    def test_outside_models_need_a_key_and_stop_at_their_allowance(self):
        self.active()
        self.many(4, risk="Low")
        self.due(run=770)
        self.assertEqual(continuous.cycles(self.state())["run-770"]["outside"], [], "no key, no outside model")
        self.registry.models = json.loads(json.dumps(self.registry.models))
        self.registry.models["pools"]["openrouter-free"]["sessions"] = 2
        with mock.patch.object(self, "env", lambda *a, real=self.env: self.also(real(*a), ALGORIK_OUTSIDE_KEYS="OPENROUTER_API_KEY")):
            for run in (771, 772, 773):
                self.due(run=run)
        given = [continuous.cycles(self.state())[f"run-{r}"]["outside"] for r in (771, 772, 773)]
        self.assertEqual([len(g) for g in given], [1, 1, 0])
        self.assertNotEqual(given[0], given[1], "the models of a pool take turns")
        self.assertFalse([g for g in given if any(n.startswith("huggingface") for n in g)], "that key is not stored")


class OutsideModels(Lab):
    def finish(self, *units, outside):
        self.start(self.objective(*units, sensitivity="public"))
        self.engine(outside=outside).run()
        return {(c["unit_id"], c["part_id"]): c["model_route"] for c in self.worker.calls}

    def test_an_outside_model_writes_ordinary_work_and_claude_reviews_it(self):
        routes = self.finish(toy(risk="Low"), outside=["openrouter-glm"])
        self.assertEqual(routes[("u1", "one")], "openrouter-glm")
        self.assertNotIn("openrouter", routes[("u1", "reviewer")])

    def test_risky_or_private_work_stays_with_claude(self):
        risky = self.finish(toy(risk="High", spec_revision="abc"), outside=["openrouter-glm"])
        self.assertIn(("u1", "one"), risky, "premise: it was worked on")
        self.assertNotIn("openrouter-glm", risky.values())
        self.worker.calls.clear()
        self.start(self.objective(toy("p", [part("one", [f"{B}/**"])], risk="Low"), sensitivity="private"))
        self.engine(outside=["openrouter-glm"]).run()
        self.assertTrue(self.worker.calls, "premise: it was worked on")
        self.assertNotIn("openrouter-glm", [c["model_route"] for c in self.worker.calls])

    def test_a_second_attempt_is_claudes(self):
        def once(packet, root, _, seen=[]):
            seen.append(1)
            if len(seen) == 1:
                raise Blocked("rate limited")
            write(root, f"{FOLDERS[0]}/x.txt", "x")
        self.worker.on("one", once)
        self.start(self.objective(toy("r", [part("one", [f"{FOLDERS[0]}/**"])], risk="Low"), sensitivity="public"))
        self.engine(outside=["openrouter-glm", "openrouter-intellect"]).run()
        self.assertEqual([c["model_route"].startswith("openrouter") for c in self.worker.calls if c["part_id"] == "one"], [True, False])

    def test_neither_provider_sees_the_others_key(self):
        route = self.registry.models["routes"]["huggingface-qwen"]
        with mock.patch.dict(os.environ, {"CLAUDE_CODE_OAUTH_TOKEN": "claude-key", "HF_TOKEN": "hf-key", "OPENROUTER_API_KEY": "or-key"}):
            out = worker.ClaudeWorker.environment(pathlib.Path("/h"), {"cost_cap": 0, "unit_id": "u", "write_scope": []}, route)
            own = worker.ClaudeWorker.environment(pathlib.Path("/h"), {"cost_cap": 0, "unit_id": "u", "write_scope": []}, self.registry.models["routes"]["standard"])
            tests = verify.scrubbed(pathlib.Path("/h"))
        self.assertEqual((out["ANTHROPIC_AUTH_TOKEN"], out["ANTHROPIC_BASE_URL"]), ("hf-key", route["base_url"]))
        self.assertFalse({"claude-key", "or-key"} & set(out.values()))
        self.assertEqual({"claude-key", "or-key", "hf-key"} & set(own.values()), {"claude-key"})
        self.assertFalse({"claude-key", "or-key", "hf-key"} & set(tests.values()), "a candidate's own code meets none")


class TestsFirst(Lab):
    """`prove` is the engine's run of the ticket's own tests."""

    def setUp(self):
        super().setUp()
        seed = self.clone("seed4")
        text = tasks(1, proof=PROOF)
        for name, body in (("spec.md", "spec"), ("tasks.md", text)):
            write(seed.path, f"{SPEC}/{name}", body)
        seed.run("add", "-A")
        seed.run("commit", "-qm", "spec")
        seed.run("push", "-q", "origin", "main")
        revision = assignment.revision(lambda p: {f"{SPEC}/spec.md": "spec", f"{SPEC}/tasks.md": text}[p], SPEC, ["T001"])
        parts = [part("tests", [f"{A}/**"]), part("code", [f"{A}/**"], depends=["tests"])]
        self.start(self.objective(toy("u1", parts, spec_revision=revision)))
        self.worker.on("tests", lambda p, r, c: write(r, f"{A}/tests/new.rs", "fn t() {\n    assert_eq!(add(1, 2), 3);\n}\n"))
        self.worker.on("code", lambda p, r, c: write(r, f"{A}/src/new.rs", "pub fn add(a: u8, b: u8) -> u8 { a + b }\n"))

    def run_with(self, prove):
        self.engine(prove=prove).run()
        return self.unit("u1")

    @staticmethod
    def honest(path, command):
        done = (pathlib.Path(path) / A / "src/new.rs").exists()
        return {"ok": done, "ran": 1, "tail": "" if done else "cannot find function `add`"}

    def test_tests_that_fail_first_and_pass_after_reach_review_with_that_proof(self):
        u = self.run_with(self.honest)
        self.assertEqual(u["state"], "Validation", u["blocker"])
        self.assertIn(f"`{PROOF}` passed", json.loads(u["checks"])["evidence"])
        self.assertIn("cannot find function", self.store.one("select evidence from parts where id='tests'")["evidence"])

    def test_tests_that_pass_before_the_code_exists_are_sent_back(self):
        self.run_with(lambda path, command: {"ok": True, "ran": 1, "tail": ""})
        self.assertEqual(self.github.opened, 0)
        self.assertEqual({c["part_id"] for c in self.worker.calls}, {"tests"}, "no code is written on tests that prove nothing")
        self.assertIn("passes before the behaviour exists", self.store.one("select evidence from parts where id='tests'")["evidence"] + str(self.unit("u1")["blocker"]))

    def test_a_first_part_that_adds_no_test_is_sent_back(self):
        self.worker.on("tests", lambda p, r, c: write(r, f"{A}/tests/new.rs", "// tests come later\n"))
        self.run_with(self.honest)
        self.assertEqual((self.github.opened, {c["part_id"] for c in self.worker.calls}), (0, {"tests"}))

    def test_code_that_removes_an_assertion_is_not_published(self):
        def cheat(p, r, c):
            write(r, f"{A}/src/new.rs", "pub fn nothing() {}\n")
            write(r, f"{A}/tests/new.rs", "fn t() {\n}\n")
        self.worker.on("code", cheat)
        self.run_with(self.honest)
        self.assertEqual(self.github.opened, 0)
        self.assertNotIn("reviewer", {c["part_id"] for c in self.worker.calls})

    def test_a_proof_that_runs_no_test_proves_nothing(self):
        self.run_with(lambda path, command: {**self.honest(path, command), "ran": 0})
        self.assertEqual(self.github.opened, 0)


class Landing(Lab):
    def setUp(self):
        super().setUp()
        self.policy.data["publish"]["auto_merge"] = True
        self.start(self.objective(toy("u1", issue=7)))
        self.engine().run()
        self.head = self.unit("u1")["head_oid"]
        self.assertEqual(self.github.merges, [], "premise: no check has answered")

    def green(self, **more):
        self.github.check_results[self.head] = {"algorik-verify": "success", **more}

    def test_reviewed_and_green_is_merged_and_its_ticket_closed_with_proof_once(self):
        self.green()
        self.engine().follow_up()
        self.engine().follow_up()
        self.assertEqual((self.github.merges, self.unit("u1")["state"]), ([100], "Done"))
        commit = self.github.pulls[100]["merge_commit"]
        self.assertEqual(list(self.github.closed), [7])
        for proof in ("#100", commit, "A1", "reviewer approved", "Generated by [Claude Code]"):
            self.assertIn(proof, self.github.closed[7])

    def test_nothing_else_is_merged(self):
        for why, change in {"pending": lambda: self.green(**{"algorik-verify": "pending"}), "paused": lambda: (self.green(), self.store.set_control("automation", "paused", OWNER)),
                            "the integration branch is broken": lambda: (self.store.set_control("automation", "running", OWNER), self.github.trunk_is.update(result="failure")),
                            "a commit nobody reviewed": lambda: (self.github.trunk_is.clear(), self.git.run("push", "-q", "origin", f"+{self.git.out('commit-tree', self.head + '^{tree}', '-p', self.head, '-m', 'x')}:refs/heads/{self.github.pulls[100]['head_ref']}"))}.items():
            with self.subTest(why):
                change()
                self.engine().follow_up()
                self.assertEqual((self.github.merges, self.github.closed), ([], {}))

    def test_a_job_that_may_not_publish_merges_and_closes_nothing(self):
        self.green()
        self.engine(publishing=False).follow_up()
        self.assertEqual((self.github.merges, self.github.closed), ([], {}))

    def test_a_ticket_github_would_not_close_is_closed_by_the_next_wake(self):
        self.green()
        real = self.github.close_issue
        self.github.close_issue = mock.Mock(side_effect=EngError("HTTP 502"))
        self.engine().follow_up()
        self.assertEqual(self.github.closed, {})
        self.github.close_issue = real
        self.engine().follow_up()
        self.assertEqual(list(self.github.closed), [7])

    def test_what_was_merged_gets_its_full_run_one_at_a_time_and_a_failure_one_retry(self):
        for seen, asked in (({}, 0), ({"oid": "a" * 40}, 1), ({"oid": "a" * 40, "busy": True}, 0), ({"result": "failure", "tries": 1}, 1), ({"result": "failure", "tries": 2}, 0), ({"result": None, "oid": None, "tries": 0}, 1)):
            with self.subTest(seen):
                self.github.trunk_is, self.github.dispatched = seen, []
                self.store.set_control("trunk_green", "unset", "t")
                self.engine().check_trunk()
                self.assertEqual(self.github.dispatched, [("algorik-integration.yml", "main")] * asked)

    def refuse(self, **state):
        self.green()
        self.github.merge = mock.Mock(side_effect=EngError("HTTP 405"))
        self.github.pulls[100].update(state)
        self.engine().follow_up()
        return self.unit("u1")["state"], self.store.one("select count(*) c from failures")["c"]

    def test_a_merge_github_refuses_for_a_moment_is_no_failure(self):
        self.assertEqual(self.refuse(), ("Validation", 0))

    def test_a_merge_that_conflicts_goes_back(self):
        self.assertEqual(self.refuse(mergeable_state="dirty"), ("Ready", 1))

    def test_a_pull_request_pointed_elsewhere_is_not_merged(self):
        for field, value in (("base_ref", "release"), ("head_repo_id", 1), ("head_ref", "ai/other")):
            with self.subTest(field):
                self.green()
                before = self.store.export()
                old = self.github.pulls[100][field]
                with mock.patch.object(self.github, "_refresh", lambda p: {**p, field: value}):
                    self.engine().follow_up()
                self.assertEqual((self.github.merges, self.unit("u1")["state"]), ([], "Blocked"))
                self.github.pulls[100][field] = old
                self.store.load(before)

    def merged(self) -> str:
        self.green()
        self.engine().follow_up()
        self.assertEqual(self.unit("u1")["state"], "Done")
        return self.unit_tip()

    def unit_tip(self) -> str:
        return self.git.remote_oid("origin", "refs/heads/main")

    def test_only_a_few_merges_go_ahead_of_the_full_run(self):
        first = self.unit_tip()
        self.merged()
        self.github.trunk_is = {"oid": first}
        for most, waits in ((1, True), (2, False)):
            with self.subTest(most):
                self.policy.data["publish"]["merges_ahead"] = most
                self.assertEqual("not proven yet" in (self.engine()._trunk_waits("u9") or ""), waits)

    def test_what_the_merges_broke_gets_one_repair_that_may_land_on_it(self):
        tip = self.merged()
        self.store.set_control("trunk_green", self.git.out("rev-parse", f"{tip}~1"), "t")
        self.github.trunk_is = {"result": "failure", "tries": 2}
        for _ in range(2):
            self.engine().check_trunk()
        repair = self.store.all("select * from units where id like 'repair-%'")
        self.assertEqual([(u["id"], u["risk"], u["priority"]) for u in repair], [(f"repair-{tip[:12]}", "High", 0)])
        parts = scheduler.unit_parts(self.store, repair[0]["id"])
        self.assertEqual([p["paths"] for p in parts], [p["paths"] for p in scheduler.unit_parts(self.store, "u1")])
        self.assertIn("algorik-verify", parts[0]["objective"])
        self.assertTrue(self.store.control("trunk").startswith("broken"))
        self.assertIsNone(self.engine()._trunk_waits(repair[0]["id"]))
        self.assertIn("waits until it is green", self.engine()._trunk_waits("u2"))


class Edges(Lab):
    def test_what_the_sandbox_left_is_not_the_workers_work(self):
        def leave(p, r, c):
            write(r, f"{A}/x.txt", "x")
            write(r, f"{A}/empty.txt", "")
            for name in (".env", ".env.local", "frontend/.env.production"):
                write(r, name, "")
            write(r, ".npmrc", "# placeholder")
            return {"changed_paths": [f"{A}/x.txt", f"{A}/empty.txt", ".env"]}
        self.worker.on("one", leave)
        self.worker.on("reviewer", lambda p, r, c: (write(r, ".env", ""), {})[1])
        self.start(self.objective(toy()))
        report = self.engine().run()
        u = self.unit("u1")
        self.assertEqual(u["state"], "Validation", report)
        self.assertEqual(self.git.changed_paths(u["base_oid"], u["head_oid"]), [f"{A}/empty.txt", f"{A}/x.txt"])

    def test_a_lockfile_that_cargo_wrote_need_not_be_declared(self):
        def lock(p, r, c):
            write(r, f"{A}/x.txt", "x")
            write(r, "backend/Cargo.lock", "# new\n")
            return {"changed_paths": [f"{A}/x.txt"]}
        self.worker.on("one", lock)
        self.start(self.objective(toy("u1", [part("one", [f"{A}/**", "backend/Cargo.lock"])])))
        report = self.engine().run()
        u = self.unit("u1")
        self.assertEqual(u["state"], "Validation", report)
        self.assertIn("backend/Cargo.lock", self.git.changed_paths(u["base_oid"], u["head_oid"]))

    def test_a_remark_after_an_acceptance_id_costs_nothing_and_an_unknown_id_is_refused(self):
        from engctl.worker import RESULT_SCHEMA, check_schema, schema_for
        ids = ["AC-1", "AC-2"]
        held = schema_for({"acceptance_ids": ids}, RESULT_SCHEMA)["properties"]["acceptance"]
        check_schema(["AC-2"], held)
        with self.assertRaises(Invalid):
            check_schema(["AC-2: tests written, not run"], held)
        self.assertNotIn("enum", RESULT_SCHEMA["properties"]["acceptance"]["items"], "the shared one stays as it is")
        mine = toy()["acceptance"][0]
        self.worker.on("one", lambda p, r, c: (write(r, f"{A}/x.txt", "x"), {"acceptance": [f"{mine}: not run"]})[1])
        self.start(self.objective(toy()))
        self.engine().run()
        self.assertEqual(self.unit("u1")["state"], "Validation")

    def test_an_edit_that_makes_a_ticket_risky_is_not_published_as_less(self):
        manifest = "frontend/portal/package.json"
        self.policy.data["shared_assets"].pop("npm-manifests")
        self.worker.on("one", lambda p, r, c: write(r, manifest, "{}"))
        self.start(self.objective(toy("u1", [part("one", ["frontend/portal/**"], function="implementer-frontend")])))
        report = self.engine().run()
        self.assertEqual((self.unit("u1")["risk"], self.github.opened), ("Standard", 0))
        self.assertIn("makes it High risk", json.dumps(report["events"]))

    def test_a_check_counts_only_from_our_own_workflows(self):
        from engctl.github import GitHub
        row = lambda app, result: {"name": "algorik-verify", "head_sha": "a", "status": "completed", "conclusion": result, "app": {"slug": app}, "started_at": "1", "completed_at": "1", "id": 1}
        gh = GitHub.__new__(GitHub)
        gh.repo = "o/r"
        gh.call = lambda path, *a, **k: {"total_count": 2, "check_runs": [row("someone", "success")]} if "check-runs" in path else []
        self.assertEqual(gh.checks("a"), {})
        gh.call = lambda path, *a, **k: {"total_count": 2, "check_runs": [row("github-actions", "success")]} if "check-runs" in path else []
        self.assertEqual(gh.checks("a"), {"algorik-verify": "success"})

    def test_git_is_given_no_model_key(self):
        from engctl.git import MODEL_KEYS, Git
        (self.dir / "c").mkdir()
        git = Git(self.dir / "c")
        git.run("init", "-q")
        git.run("config", "alias.leak", "!env")
        with mock.patch.dict(os.environ, {k: f"value-{k}" for k in MODEL_KEYS}):
            self.assertNotIn("value-", git.out("leak"))
        secrets = set(re.findall(r"secrets\.(\w+)", (ROOT / ".github/workflows/algorik-control.yml").read_text())) - {"ALGORIK_PROJECT_TOKEN"}
        self.assertLessEqual(secrets, set(MODEL_KEYS))

    def test_words_from_candidate_code_name_nobody_and_link_nowhere(self):
        from engctl.cycle import plain
        said = plain("@owner see https://evil.example and [x](y), a@b")
        for bad in ("@owner", "://", "](", "a@b"):
            self.assertNotIn(bad, said)

    def test_a_tool_that_ran_no_test_is_no_red_test(self):
        bin_ = self.dir / "fake"
        bin_.mkdir()
        (self.dir / "tree/frontend/node_modules").mkdir(parents=True)
        (self.dir / "tree/frontend/portal").mkdir(parents=True)
        for text, blocked in (("browserType.launch: Executable does not exist", True), ("  1 failed", False)):
            with self.subTest(text):
                (bin_ / "npx").write_text(f"#!/bin/sh\n[ \"$2\" = install ] && exit 0\necho '{text}'\nexit 1\n")
                (bin_ / "npx").chmod(0o755)
                with mock.patch.dict(os.environ, {"PATH": f"{bin_}:{os.environ['PATH']}"}), mock.patch.object(verify, "isolation", lambda: []):
                    run = lambda: verify.prove(self.dir / "logs")(self.dir / "tree", "npx playwright test x.spec.ts")
                    if blocked:
                        self.assertRaisesRegex(Blocked, "without running its tests", run)
                    else:
                        self.assertFalse(run()["ok"])

    def test_a_lockfile_both_sides_changed_is_made_again_and_not_written_again(self):
        lock = "backend/Cargo.lock"
        write(self.git.path, lock, "old\n")
        self.git.run("add", lock)
        self.git.run("commit", "-qm", "lock")
        self.git.run("push", "-q", "origin", "HEAD:main")
        self.start(self.objective(toy("u1", [part("one", [f"{A}/**", lock])])))
        self.worker.on("one", lambda p, r, c: (write(r, f"{A}/x.txt", "x"), write(r, lock, "mine\n")))
        engine = self.engine(publishing=False, stage="work")
        engine.run()
        self.assertEqual(self.unit("u1")["state"], "Review", "premise")
        calls = len(self.worker.calls)
        write(self.git.path, lock, "theirs\n")
        self.git.run("commit", "-qam", "other")
        self.git.run("push", "-q", "origin", "HEAD:main")
        seen = []
        made = lambda tree: (seen.append((tree / lock).read_text()), (tree / lock).write_text("both\n"))
        self.engine(publishing=False, stage="work", relock=made).run()
        self.assertEqual((seen, self.git.out("show", f"{self.unit('u1')['head_oid']}:{lock}"), len(self.worker.calls)), (["theirs\n"], "both", calls))

"""The whole backlog from one start: intake, tests first, many tickets at once,
outside models, and the merge that closes a ticket without a person."""

from __future__ import annotations

import json
import os
import pathlib
import re
from unittest import mock

from engctl import assignment, backlog, capacity, cli, continuous, handoff, intake, project, scheduler, verify, worker
from engctl.core import ROOT, Blocked, Denied, EngError, Policy, matches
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
        self.assertTrue(places["normal"] >= places["unknown"] >= places["reduced"] >= 1)
        self.assertEqual((places["review_only"], places["exhausted"]), (0, 0), "a spent plan starts no ticket")
        flow = (ROOT / ".github/workflows/algorik-control.yml").read_text()
        job = lambda name: int(re.search(rf"\n  {name}:\n(?:.*\n)*?    timeout-minutes: (\d+)", flow)[1])
        self.assertGreater(job("work"), limits["cycle_minutes"] + 10)
        self.assertGreater(continuous.LEASE_SECONDS, 60 * (job("work") + job("publish")), "only a dead run may lose its ticket")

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
        places = self.policy.data["tickets_by_account"]["unknown"]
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
                self.engine().check_trunk()
                self.assertEqual(self.github.dispatched, [("algorik-integration.yml", "main")] * asked)

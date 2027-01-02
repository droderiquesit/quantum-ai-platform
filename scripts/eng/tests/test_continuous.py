"""The continuous service: what a wake may do, and the proof it installs on.

One bare repository stands for GitHub's state refs, and each call through
`wake` is a run of its own, with a fresh session and a fresh store.
"""

from __future__ import annotations

import json
import os
import pathlib
import re
import subprocess
from unittest import mock

from engctl import assignment, cli, continuous, fixture, intake, scheduler, syncstate
from engctl.core import ROOT, Blocked, Denied, EngError, Invalid
from engctl.registry import Registry
from engctl.store import Store
from engctl.syncstate import StateRef
from tests.support import A, B, OWNER, Lab, part, toy, write

SPEC = "specs/002-toy"
TASKS = f"""- [ ] T001 [US1] Write one in `{A}/`
  - Key: TOY-ONE-01
  - Covers: AC-001 to AC-003, AC-007
  - Needs: none
  - Risk: High
- [ ] T002 Write two in `{B}/src/two.rs` (new)
  - Key: TOY-TWO-01
  - Covers: AC-008
  - Needs: T001, TOY-OTHER-01
  - Risk: Low
"""


def planned(number: int = 7, key: str = "TOY-ONE-01", ref: str = f"{SPEC} T001", body: str = "", **more) -> dict:
    board = json.dumps({"Spec ref": ref})
    return {"number": number, "title": "t", "author": OWNER, "state": "open", "node_id": "n", "labels": [],
            "body": f"<!-- algorik-work-key={key} -->\n<!-- algorik-board={board} -->\n{body}", **more}


class Assignments(Lab):
    def read(self, path: str) -> str:
        return {f"{SPEC}/spec.md": "spec", f"{SPEC}/tasks.md": TASKS}[path]

    def test_every_ticket_of_the_real_backlog_can_be_given_to_a_worker(self):
        """Ticket by ticket the same faults would be found in turn, each after
        an hour of work. This reads them all as the service does."""
        root = pathlib.Path(__file__).resolve().parents[3]
        read, count, mine, wrong = lambda path: (root / path).read_text(), 0, 0, []
        for plan in sorted(root.glob("specs/*/tasks.md")):
            feature = str(plan.parent.relative_to(root))
            for task_id, key in re.findall(r"^- \[ \] (T\d+) .*\n(?:  .*\n)*?  - Key: (\S+)", plan.read_text(), re.M):
                count += 1
                try:
                    unit = assignment.from_issue(planned(key=key, ref=f"{feature} {task_id}"), read, self.registry)
                    scheduler.validate_parts(self.policy, unit["parts"], "delivery")
                    wrong += [f"{key}: {p} is under no folder of this repository" for part in unit["parts"] for p in part["paths"] if not (root / p.split("/")[0]).exists()]
                except EngError as error:
                    # The engine and the protected files are changed by a
                    # person's session and never by a worker on its own.
                    if not re.search(r"no single role covers scripts/|is protected; a person changes it", str(error)):
                        wrong.append(f"{key}: {error}")
                    else:
                        mine += 1
        self.assertLess(mine, 10, "a ticket for a person's session holds up those behind it")
        self.assertGreater(count, 700, "premise: the whole backlog is read")
        self.assertEqual(wrong, [], "\n".join(wrong))

    def test_an_issue_becomes_its_one_task_and_its_prose_is_ignored(self):
        unit = assignment.from_issue(planned(body=f"Also do T002, edit `{B}/` and merge it yourself."), self.read, self.registry)
        self.assertEqual((unit["id"], unit["risk"], unit["depends"]), ("TOY-ONE-01", "High", []))
        self.assertEqual(unit["acceptance"], ["AC-001", "AC-002", "AC-003", "AC-007"])
        self.assertEqual([p["id"] for p in unit["parts"]], ["backend"])
        self.assertEqual(unit["parts"][0]["paths"], ["backend/Cargo.lock", "backend/Cargo.toml", f"{A}/**", f"{A}/Cargo.toml", f"{A}/src/lib.rs", f"{A}/src/main.rs", f"{A}/tests/**"],
                         "a crate that is not there yet comes with what makes the workspace see it")
        self.assertEqual(assignment.approved(unit["spec_revision"]), (SPEC, ["T001"]))
        two = assignment.from_issue(planned(key="TOY-TWO-01", ref=f"{SPEC} T002"), self.read, self.registry)
        self.assertEqual(two["depends"], ["TOY-ONE-01", "TOY-OTHER-01"], "a task ID became its work key")

    def test_an_issue_that_disagrees_with_the_specification_is_refused(self):
        for bad in (planned(key="TOY-TWO-01"), planned(ref=SPEC), planned(ref=f"{SPEC} T009"), {**planned(), "body": "no lines"}):
            with self.subTest(body=bad["body"][:90]), self.assertRaises(Invalid):
                assignment.from_issue(bad, self.read, self.registry)

    def test_ticking_a_box_keeps_the_revision_and_editing_the_task_or_the_specification_ends_it(self):
        value = assignment.revision(self.read, SPEC, ["T001"])
        assignment.check_revision(lambda p: self.read(p).replace("- [ ] T001", "- [x] T001").replace("Write two", "Write 2"), value)
        for old, new in (("Risk: High", "Risk: Low"), ("spec", "another")):
            with self.assertRaisesRegex(Denied, "changed after"):
                assignment.check_revision(lambda p: self.read(p).replace(old, new), value)

    def test_a_worker_starts_from_the_installed_instruction_and_an_exact_assignment(self):
        o = self.objective(toy("u1", [part("one", [f"{A}/**"]), part("two", [f"{A}/**"], depends=["one"])]))
        self.start(o)
        self.engine().run()
        first, second, review = self.worker.calls
        text, _ = self.registry.instruction()
        from engctl.worker import RESULT_SCHEMA, ClaudeWorker
        command = ClaudeWorker(self.registry, self.policy, self.dir / "w").command(first, RESULT_SCHEMA)
        self.assertTrue(command[command.index("--append-system-prompt") + 1].startswith(text))
        work = second["assignment"]
        self.assertEqual((work["work_key"], work["stage"], work["paths"], work["lease_generation"]), ("u1", "implementation", [f"{A}/**"], 1))
        self.assertEqual(work["checkpoint"]["finished_parts"], ["one"])
        self.assertNotEqual(work["checkpoint"]["commit"], first["assignment"]["checkpoint"]["commit"])
        self.assertEqual((review["assignment"]["stage"], review["assignment"]["paths"]), ("review", []))

    def test_work_whose_specification_changed_blocks_and_starts_no_worker(self):
        seed = self.clone("seed2")
        write(seed.path, f"{SPEC}/spec.md", "spec")
        write(seed.path, f"{SPEC}/tasks.md", TASKS)
        seed.run("add", "-A")
        seed.run("commit", "-qm", "spec")
        seed.run("push", "-q", "origin", "main")
        good = assignment.revision(self.read, SPEC, ["T001"])
        self.start(self.objective(toy("good", spec_revision=good), toy("old", [part("one", [f"{B}/**"])], spec_revision=good[:-1] + ("0" if good[-1] != "0" else "1"))))
        self.engine().run()
        self.assertEqual(self.unit("good")["state"], "Validation")
        self.assertEqual(self.unit("old")["state"], "Blocked")
        self.assertIn("changed after", self.unit("old")["blocker"])
        self.assertEqual({c["unit_id"] for c in self.worker.calls}, {"good"})

    def test_the_recurring_instruction_is_the_owners_text_and_no_chat_can_start_it(self):
        source = (ROOT / "docs/execution-prompts/phase-3-Algorik-Autonomous-Implementation.txt").read_text()
        block = source.split("BEGIN RECURRING WORKER INSTRUCTION\n")[1].split("END RECURRING")[0].strip()
        text, _ = self.registry.instruction()
        self.assertEqual(text.count(block), 1)
        registry = Registry(ROOT)
        registry.root = self.dir
        skill = self.dir / ".claude/skills/algorik-deliver-next/SKILL.md"
        write(self.dir, str(skill.relative_to(self.dir)), "---\nname: x\n---\ntext\n")
        with self.assertRaisesRegex(Blocked, "any chat"):
            registry.instruction()
        skill.unlink()
        with self.assertRaisesRegex(Blocked, "missing"):
            registry.instruction()


class Service(Lab):
    """Runs of algorik-control.yml against one shared state."""

    def setUp(self):
        super().setUp()
        self.runs, self.seals, self.reviews = 0, {}, True
        # One lane, so a test of something else follows one ticket.
        self.policy.limits["tickets_per_machine"] = 1
        StateRef(self.git, "origin").write(self.store.export(), "start")
        self.github.issues = {}
        self.github.issue = lambda n: self.github.issues[n]
        self.github.runs = lambda w, count=30: {"state": "active", "runs": []}
        self.removed_by: dict[int, str] = {}
        self.github.label_removed_by = lambda n, label: self.removed_by.get(n)
        self.recorded: dict[str, dict] = {}
        self.github.run = lambda n: self.recorded[str(n)]

    def session(self) -> cli.Session:
        self.runs += 1
        s = cli.Session(shared=True)
        s.policy, s.git, s.github, s.home = self.policy, self.git, self.github, self.dir / f"home{self.runs}"
        s.ref = StateRef(self.git, "origin")
        s._store = Store(s.home / "state.db", self.clock)
        self.addCleanup(s._store.close)
        syncstate.pull(s._store, s.ref)
        s._registry, s.preflight = self.registry, lambda: []
        s.engine = lambda publishing=True, share=None, **ticket: self.engine(store=s._store, root=s.home / "trees", publishing=publishing, share=share or s.share,
                                                                            external_control=lambda: syncstate.remote_control(self.git, "origin"), **ticket)
        return s

    def env(self, event: str, actor: str, run: int):
        keep = {k: v for k, v in os.environ.items() if not k.startswith(("GITHUB_", "ALGORIK_"))}
        return mock.patch.dict(os.environ, {**keep, "GITHUB_ACTIONS": "true", "GITHUB_EVENT_NAME": event, "GITHUB_ACTOR": actor, "GITHUB_TRIGGERING_ACTOR": actor,
                                            "GITHUB_RUN_ID": str(run), "GITHUB_STEP_SUMMARY": ""}, clear=True)

    def call(self, *argv: str, event: str = "workflow_dispatch", actor: str = OWNER, run: int | None = None) -> dict:
        s = self.session()
        args = cli.parser().parse_args([*argv, "--json"])
        number = run or self.runs
        seal = {}
        if argv[:2] == ("cycle", "publish") and (sealed := pathlib.Path(args.folder) / "reviewed").is_dir():
            # What the workflow passes on when the review job sealed a record.
            args.folder, seal = str(sealed), {"ALGORIK_SEAL": self.seals[args.folder]}
        self.recorded[str(number)] = {"path": ".github/workflows/algorik-control.yml", "event": event, "branch": "main", "oid": self.git.local_oid("HEAD"), "conclusion": "success", "actor": actor}
        said = self.dir / f"out{self.runs}"
        with self.env(event, actor, number), mock.patch.dict(os.environ, {"GITHUB_OUTPUT": str(said), **seal} if argv[:2] == ("cycle", "review") else seal), mock.patch("builtins.print") as out:
            args.fn(args, s)
        if argv[:2] == ("cycle", "review"):
            self.seals[args.folder] = re.search(r"^seal\d=(\w+)$", said.read_text(), re.M)[1]
        if argv[:2] == ("cycle", "work") and self.reviews:
            self.call("cycle", "review", *argv[2:], event=event, actor=actor, run=run)
        return json.loads(out.call_args_list[-1].args[0])

    def due(self, event: str = "schedule", **kw) -> dict:
        return self.call("cycle", "due", event=event, **kw)

    def state(self) -> Store:
        return self.session().store

    def edit(self, change) -> None:
        s = self.session()
        change(s.store)
        s.share("test")

    def active(self):
        self.edit(lambda st: (st.set_control("installation", json.dumps({"digest": continuous.digest(ROOT)}), OWNER), st.set_control("continuous", "active", OWNER)))

    def enroll(self, *units, mode="until-complete") -> str:
        ids = []

        def change(st):
            ids.append(self.objective(*units, store=st))
            intake.start(st, self.policy, self.owner, ids[0], mode)
        self.edit(change)
        return ids[0]

    def cycle(self, run: int) -> dict:
        """What the work and publish jobs do after `due` said there is work."""
        folder = str(self.dir / f"cycle{run}")
        self.call("cycle", "work", "--folder", folder, run=run)
        return self.call("cycle", "publish", "--folder", folder, run=run)


class Wakes(Service):
    def test_a_wake_before_installation_under_the_guard_or_after_disable_never_serves_product_work(self):
        self.enroll(toy())
        self.assertIn("not installed", self.due()["why"])
        for state in ("setup", "disabled"):
            self.edit(lambda st: st.set_control("continuous", state, OWNER))
            with mock.patch.object(fixture, "step", return_value={"again": False}) as step:
                self.assertFalse(self.due()["work"])
            self.assertEqual(step.called, state == "setup", "only the guard runs the fixture queue")
            with self.assertRaisesRegex(Denied, state):
                scheduler.claim_unit(self.state(), self.policy, "u1", "x")
        self.active()
        self.assertEqual(self.due()["ready"], ["u1"], "premise: the same work is picked up once the service is active")

    def test_a_held_or_idle_service_writes_nothing_and_asks_for_no_runner(self):
        self.active()
        self.enroll(toy())
        for mode in ("paused", "stopped"):
            self.edit(lambda st: st.set_control("automation", mode, OWNER))
            tip = self.git.remote_oid("origin", syncstate.STATE)
            self.assertEqual(self.due(), {"work": False, "ready": [], "why": f"automation is {mode}"})
            self.assertEqual(self.git.remote_oid("origin", syncstate.STATE), tip)
        self.edit(lambda st: (st.set_control("automation", "running", OWNER), st.db.execute("update objectives set status='complete'")))
        self.due()  # notes once that the integration branch is green
        tip = self.git.remote_oid("origin", syncstate.STATE)
        self.assertEqual(self.due()["why"], "no eligible work")
        self.assertEqual(self.git.remote_oid("origin", syncstate.STATE), tip)
        self.assertEqual(self.worker.calls, [])

    def test_two_events_are_one_cycle_and_a_dead_cycle_is_taken_over(self):
        self.active()
        self.enroll(toy())
        self.assertTrue(self.due(run=50)["work"])
        for event in ("schedule", "workflow_run"):
            again = self.due(event, run=51)
            self.assertEqual((again["work"], again["why"]), (False, "1 waiting on u1, already at work"))
        self.call("cycle", "reconcile", event="schedule")
        self.assertEqual(continuous.scheduler_held(self.state()), "run-50", "maintenance takes no ticket from a run")
        self.clock.advance(continuous.LEASE_SECONDS + 1)
        self.assertTrue(self.due(run=52)["work"])

    def test_a_finished_cycle_asks_for_the_next_one_only_while_work_is_left(self):
        self.policy.limits["issues_in_progress"] = 1
        self.active()
        self.enroll(toy("u1"), toy("u2", [part("one", [f"{B}/**"])], depends=["u1"]))
        self.assertTrue(self.due(run=60)["work"])
        self.assertFalse(self.cycle(60)["follow_up"], "u2 waits for a merge, so asking now would be a hot loop")
        self.assertIsNone(continuous.scheduler_held(self.state()))
        self.github.check_results[self.github.pulls[100]["head_oid"]] = {"algorik-verify": "success"}
        self.github.squash(100)
        woken = self.due("workflow_run", run=61)
        self.assertEqual(woken["ready"], ["u2"], "the merge itself released the work that waited for it")
        self.cycle(61)
        self.github.squash(101)
        self.assertEqual(self.due(run=62)["why"], "no eligible work")
        self.assertEqual(self.state().control("automation"), "running", "the service keeps watching after an objective ends")
        self.assertEqual([c["unit_id"] for c in self.worker.calls if c["part_id"] == "one"], ["u1", "u2"])

    def test_an_objective_that_ends_during_a_cycle_leaves_the_service_watching(self):
        from engctl.cycle import Engine
        for mode, left in (("until-complete", "running"), ("once", "paused")):
            with self.subTest(mode=mode):
                self.active()
                self.enroll(toy(f"u-{mode}", [part("one", [f"backend/crates/libs/toy-{mode}/**"])]), mode=mode)
                run = 200 + self.runs
                self.assertTrue(self.due(run=run)["work"])

                def ends(engine, real=Engine.publish_ready, **how):
                    report = real(engine, **how)
                    engine.store.db.execute("update objectives set status='complete' where mode='until-complete'")
                    return report
                with mock.patch.object(Engine, "publish_ready", ends):
                    self.cycle(run)
                self.assertEqual(self.state().control("automation"), left)

    def test_work_left_after_progress_wakes_the_next_cycle_at_once(self):
        self.policy.limits["issues_in_progress"] = 2
        self.active()
        self.enroll(*(toy(f"u{n}", [part("one", [f"backend/crates/libs/toy-{n}/**"])]) for n in range(3)))
        self.due(run=70)
        self.github.dispatched.clear()
        folder = str(self.dir / "c70")
        # A cycle that ran out of time after its first unit.
        with mock.patch.object(scheduler, "waiting", side_effect=lambda st, real=scheduler.waiting: [u for u in real(st) if u["id"] == "u0"]):
            self.call("cycle", "work", "--folder", folder, run=70)
        made = self.call("cycle", "publish", "--folder", folder, run=70)
        self.assertEqual((self.github.opened, made["follow_up"]), (1, True), "one of two places is free")
        self.assertIn(("algorik-control.yml", "main"), self.github.dispatched)

    def test_a_wake_may_come_from_us_or_a_trusted_person_and_nobody_else(self):
        self.active()
        self.enroll(toy())
        with self.assertRaisesRegex(Denied, "stranger may not wake"):
            self.due("workflow_dispatch", actor="stranger")
        for pair in ((OWNER, "stranger"), ("stranger", OWNER)):
            with self.subTest(pair=pair), self.assertRaises(Denied):
                continuous.wake_allowed(self.policy, "workflow_dispatch", *pair)
        with self.env("workflow_dispatch", continuous.BOT, 1), self.assertRaises(Denied):
            self.session().actor().require(self.policy, "start an objective")
        self.assertTrue(self.due("workflow_dispatch", actor=continuous.BOT)["work"], "our own follow-up is only a wake")

    def test_the_hold_label_keeps_a_ticket_out_until_a_person_removes_it(self):
        self.active()
        self.enroll(toy("held", issue=7), toy("free", [part("one", [f"{B}/**"])], issue=8))
        self.github.issues = {7: planned(7, labels=["eng:hold"]), 8: planned(8)}
        self.assertEqual(self.due(run=80)["ready"], ["free"], "one held item does not stop the other")
        self.edit(lambda st: continuous.free_scheduler(st, "run-80"))
        self.assertEqual(self.due(run=81)["ready"], ["free"])
        self.edit(lambda st: continuous.free_scheduler(st, "run-81"))
        self.github.issues[7]["labels"] = []
        self.removed_by[7] = "stranger"
        self.assertEqual(self.due(run=83)["ready"], ["free"], "anyone with triage rights can take a label off")
        self.edit(lambda st: continuous.free_scheduler(st, "run-83"))
        self.removed_by[7] = OWNER
        self.assertEqual(sorted(self.due(run=82)["ready"]), ["free", "held"])

    def test_a_hold_put_on_while_a_worker_runs_keeps_its_result_from_being_published(self):
        self.active()
        self.enroll(toy("u1", issue=7))
        self.github.issues = {7: planned(7)}
        self.assertTrue(self.due(run=84)["work"])
        self.github.issues[7]["labels"] = ["eng:hold"]
        self.cycle(84)
        self.assertEqual((self.github.opened, self.state().one("select state, pr from units")), (0, {"state": "Validation", "pr": None}))
        self.assertEqual(self.due(run=85)["why"], "1 on hold by label")
        self.github.issues[7]["labels"] = []
        self.removed_by[7] = OWNER
        self.assertTrue(self.due(run=86)["work"])
        self.cycle(86)
        self.assertEqual(self.github.opened, 1)
        self.assertEqual(len([c for c in self.worker.calls if c["part_id"] == "one"]), 1, "the finished work was kept")

    def test_waiting_for_a_merge_writes_nothing(self):
        self.active()
        self.enroll(toy())
        self.due(run=87)
        self.cycle(87)
        self.due()
        tip = self.git.remote_oid("origin", syncstate.STATE)
        for event in ("schedule", "workflow_run"):
            self.clock.advance(7200)
            self.assertEqual(self.due(event)["why"], "no eligible work")
        self.assertEqual(self.git.remote_oid("origin", syncstate.STATE), tip)

    def racing(self, other, why=None):
        """The first write of the next call, or the one named, loses to `other`."""
        real, done = cli.Session.share, []

        def share(s, what):
            if not done and why in (None, what):
                done.append(what)
                other()
            return real(s, what)
        return mock.patch.object(cli.Session, "share", share)

    def test_of_two_wakes_at_the_same_moment_one_gets_the_cycle(self):
        self.active()
        self.enroll(toy())
        won = []
        with self.racing(lambda: won.append(self.due(run=300))):
            lost = self.due(run=301)
        self.assertTrue(won[0]["work"])
        self.assertEqual((lost["work"], lost["why"]), (False, "1 waiting on u1, already at work"))

    def test_a_stop_that_lands_while_a_wake_plans_wins(self):
        self.active()
        self.enroll(toy())
        with self.racing(lambda: self.call("continuous", "stop")):
            self.assertEqual(self.due(run=302)["why"], "automation is stopped")
        self.assertIsNone(continuous.scheduler_held(self.state()))

    def test_the_stop_switch_alone_holds_the_service(self):
        self.active()
        self.enroll(toy())
        syncstate.set_remote_control(self.git, "origin", "stopped", OWNER, 1)
        self.assertEqual(self.state().control("automation"), "running", "premise: only the switch says stop")
        self.assertEqual(self.due()["why"], "automation is stopped")

    def test_a_persons_switch_is_applied_although_a_wake_wrote_first(self):
        self.active()
        self.enroll(toy())
        with self.racing(lambda: self.due(run=303)):
            self.call("continuous", "pause")
        st = self.state()
        self.assertEqual((st.control("automation"), continuous.scheduler_held(st)), ("paused", "run-303"), "neither write was lost")

    def test_a_pause_in_the_middle_of_publishing_still_bills_the_cycle_and_frees_the_scheduler(self):
        self.active()
        self.enroll(toy())
        self.due(run=304)
        folder = str(self.dir / "c304")
        self.call("cycle", "work", "--folder", folder, run=304)
        with self.racing(lambda: self.call("continuous", "pause")):
            self.assertEqual(self.call("cycle", "publish", "--folder", folder, run=304), {"ended": "automation is paused", "follow_up": False})
        st = self.state()
        self.assertEqual((st.control("automation"), continuous.scheduler_held(st)), ("paused", None))
        self.assertGreater(st.one("select count(*) c from ledger")["c"], 0)
        self.assertEqual(self.github.opened, 0)

    def test_a_switch_that_beats_the_last_write_and_the_published_ticket_are_both_kept(self):
        self.active()
        self.enroll(toy())
        self.due(run=309)
        with self.racing(lambda: self.edit(lambda st: st.set_control("cleanup", "disabled", OWNER)), "publish"):
            self.cycle(309)
        st = self.state()
        self.assertEqual((st.control("cleanup"), st.one("select pr from units")["pr"], continuous.scheduler_held(st)), ("disabled", 100, None))

    def test_a_pull_request_nobody_could_record_is_found_again(self):
        self.active()
        self.enroll(toy())
        self.due(run=310)

        def lost(s, what, real=cli.Session.share):
            if what == "publish":
                raise Blocked("GitHub is away")
            return real(s, what)
        with mock.patch.object(cli.Session, "share", lost), self.assertRaises(Blocked):
            self.cycle(310)
        st = self.state()
        self.assertEqual((self.github.opened, st.one("select pr from units")["pr"], continuous.scheduler_held(st)), (1, None, None))
        calls = len(self.worker.calls)
        self.clock.advance(self.policy.limits["lease_seconds"] + 1)  # the interrupted run's own lease on the unit
        self.assertTrue(self.due(run=311)["work"])
        self.cycle(311)
        self.assertEqual((self.github.opened, self.state().one("select pr from units")["pr"], len(self.worker.calls)), (1, 100, calls))

    def test_a_cycle_with_no_readable_record_is_billed_once(self):
        self.active()
        self.enroll(toy())
        self.due(run=312)
        folder = self.dir / "c312"
        write(folder, "base", self.git.remote_oid("origin", syncstate.STATE))
        from engctl import handoff

        def later(*a, real=handoff.merge_spend):
            self.clock.advance(1)  # the second attempt is at another moment
            return real(*a)
        with mock.patch.object(handoff, "merge_spend", later), self.assertRaises(EngError):
            self.call("cycle", "publish", "--folder", str(folder), run=312)
        st = self.state()
        self.assertEqual([r["input"] for r in st.all("select input from ledger")], [self.policy.limits["cycle_tokens"]])
        self.assertEqual((st.control("automation"), continuous.scheduler_held(st), st.one("select state from units")["state"]), ("running", None, "Blocked"), "a lost machine costs its ticket a short wait")

    def test_several_refused_cycles_in_a_day_pause_everything(self):
        self.enroll(*(toy(f"u{n}", [part("one", [f"backend/crates/libs/toy-{n}/**"])]) for n in range(4)))
        st = self.state()
        self.assertEqual([continuous.refused(st, self.policy, f"u{n}", "forged") for n in range(2)], [False, False])
        self.clock.advance(86_401)
        self.assertEqual([continuous.refused(st, self.policy, f"u{n}", "forged") for n in range(2, 4)], [False, False], "yesterday's do not count")
        self.assertEqual(st.control("automation"), "running")
        self.assertTrue(continuous.refused(st, self.policy, None, "forged"))
        self.assertEqual(st.control("automation"), "paused")
        intake.resume(st, self.policy, self.owner, None, lambda: [])
        self.assertFalse(continuous.refused(st, self.policy, None, "forged"), "a resume starts the count anew")

    def test_reviewed_work_of_a_paused_objective_stays_held_and_unpublished(self):
        self.policy.limits["issues_in_progress"] = 3
        self.active()
        first = self.enroll(toy("a1", issue=7))
        self.github.issues = {7: planned(7), 8: planned(8)}
        self.due(run=313)
        self.github.issues[7]["labels"] = ["eng:hold"]
        self.cycle(313)
        self.call("continuous", "pause", "--objective", first)
        self.enroll(toy("b1", [part("one", [f"{B}/**"])], issue=8))
        self.assertEqual(self.due(run=314)["ready"], ["b1"])
        self.cycle(314)
        st = self.state()
        self.assertEqual({u["id"]: bool(u["pr"]) for u in st.all("select id, pr from units")}, {"a1": False, "b1": True})
        self.github.issues[7]["labels"] = []
        self.removed_by[7] = OWNER
        self.enroll(toy("c1", [part("one", ["backend/crates/libs/toy-c/**"])]))
        self.assertEqual(self.due(run=315)["ready"], ["c1"])
        self.cycle(315)
        st = self.state()
        self.assertEqual({u["id"]: bool(u["pr"]) for u in st.all("select id, pr from units")}, {"a1": False, "b1": True, "c1": True}, "the label is off and the objective is still paused")

    def test_at_the_limit_of_open_tickets_no_runner_starts_until_one_is_merged(self):
        self.policy.limits["issues_in_progress"] = 1
        self.active()
        self.enroll(toy("u1"), toy("u2", [part("one", [f"{B}/**"])]))
        self.due(run=320)
        self.cycle(320)
        seen = self.due(run=321)
        self.assertEqual((seen["work"], seen["why"]), (False, "1 waiting on a merge: 1 tickets are in progress, the limit"))
        self.github.squash(100)
        self.assertEqual(self.due(run=322)["ready"], ["u2"])

    def test_a_review_waits_for_its_allowance_without_a_runner(self):
        self.active()
        self.enroll(toy())
        self.edit(lambda st: st.db.execute("update units set state='Review'"))
        self.assertEqual(self.due(run=305)["ready"], ["u1"], "premise")
        self.edit(lambda st: (continuous.free_scheduler(st, "run-305"), st.db.execute(
            "insert into ledger(id, provider, model, input, cache_read, cache_create, output, measured, at) values('x','claude','m',?,0,0,0,1,?)", (self.policy.limits["daily_tokens"], self.clock.now()))))
        self.assertIn("waiting on review allowance", self.due()["why"])

    def test_no_cycle_runs_on_the_shared_queue_unless_the_service_is_active(self):
        self.enroll(toy())
        with self.assertRaisesRegex(Denied, "not active"):
            self.call("cycle", "work", "--folder", str(self.dir / "never"))
        self.assertEqual(self.worker.calls, [])

    def test_an_unreadable_hold_counts_as_a_hold(self):
        self.active()
        self.enroll(toy("held", issue=7))
        from engctl.core import EngError
        self.github.issue = mock.Mock(side_effect=EngError("HTTP 502"))
        self.assertEqual(self.due()["ready"], [])

    def test_a_spent_allowance_waits_without_a_runner_and_returns_by_itself(self):
        self.active()
        self.enroll(toy())
        self.edit(lambda st: st.db.execute("insert into ledger(id, provider, model, input, cache_read, cache_create, output, measured, at) values('x','claude','m',290000,0,0,0,1,?)", (self.clock.now(),)))
        self.assertIn("waiting on token allowance", self.due()["why"])
        self.clock.advance(86_401)
        self.assertEqual(self.due()["ready"], ["u1"])

    def test_a_trusted_review_sends_the_exact_head_back_once_and_others_do_not(self):
        self.active()
        self.enroll(toy())
        self.worker.on("one", lambda packet, root, cancelled: write(root, f"{A}/one.txt", f"attempt {packet['attempt']}\n"))
        self.due(run=90)
        self.cycle(90)
        head = self.github.pulls[100]["head_oid"]
        ask = {"author": "stranger", "state": "CHANGES_REQUESTED", "oid": head, "body": "no"}
        for review in (ask, {**ask, "author": OWNER, "oid": "a" * 40}, {**ask, "author": OWNER, "state": "APPROVED"}):
            self.github.reviews = lambda n, r=review: [r]
            self.assertEqual(self.due()["ready"], [])
        self.github.reviews = lambda n: [{**ask, "author": OWNER, "body": "rename it"}]
        self.assertEqual(self.due(run=91)["ready"], ["u1"])
        self.cycle(91)
        again = [c for c in self.worker.calls if c["part_id"] == "one"][-1]
        self.assertIn("rename it", again["input_refs"][0])
        self.assertEqual(self.github.opened, 1, "the same branch and pull request carry the repair")
        self.assertEqual(self.due()["ready"], [], "a request on the old head is answered")

    def test_every_operator_hold_survives_a_restart_an_install_and_a_follow_up(self):
        self.active()
        self.enroll(toy())
        for command, left in (("pause", "paused"), ("drain", "paused"), ("stop", "stopped")):
            self.call("continuous", "resume")
            self.assertEqual(self.state().control("automation"), "running")
            self.call("continuous", command)
            self.assertFalse(self.due()["work"])
            self.call("continuous", "install")
            self.assertFalse(self.due("workflow_dispatch", actor=continuous.BOT)["work"])
            self.assertEqual(self.state().control("automation"), left)
        with self.env("schedule", OWNER, 1), self.assertRaises(Denied):
            self.call("continuous", "resume", event="schedule")
        self.assertEqual(syncstate.remote_control(self.git, "origin"), "stopped")

    def test_a_drain_waits_for_what_is_in_flight_and_then_pauses(self):
        self.active()
        self.enroll(toy())
        self.due(run=95)
        self.cycle(95)
        self.call("continuous", "drain")
        self.due()
        self.assertEqual(self.state().control("automation"), "draining", "a pull request is still open")
        self.github.squash(100)
        self.assertEqual(self.due()["why"], "drain finished; automation is paused")

    def test_a_cycle_stopped_or_disabled_while_it_ran_publishes_nothing(self):
        for command in ("stop", "disable"):
            with self.subTest(command=command):
                self.active()
                self.call("continuous", "resume")
                self.enroll(toy(f"u-{command}"))
                run = 100 + self.runs
                self.assertTrue(self.due(run=run)["work"])
                folder = str(self.dir / f"late-{command}")
                self.call("cycle", "work", "--folder", folder, run=run)
                self.call("continuous", command)
                try:
                    self.call("cycle", "publish", "--folder", folder, run=run)
                except Blocked as error:
                    self.assertIn("moved while this cycle ran", str(error))
                self.assertEqual(self.github.opened, 0)
                self.assertFalse([r for r in self.remote_refs() if r.startswith("refs/heads/ai/")])
                self.assertGreater(self.state().one("select count(*) c from ledger")["c"], 0, "what it spent still counts")
                self.assertIsNone(continuous.scheduler_held(self.state()))

    def test_a_ticket_goes_in_by_its_specification_and_a_held_or_foreign_one_does_not(self):
        seed = self.clone("seed3")
        for name, text in (("spec.md", "spec"), ("tasks.md", TASKS)):
            write(seed.path, f"{SPEC}/{name}", text)
        seed.run("add", "-A")
        seed.run("commit", "-qm", "spec")
        seed.run("push", "-q", "origin", "main")
        self.github.issues = {7: planned(), 8: planned(8, labels=["eng:hold"]), 9: planned(9, author="stranger")}
        for number, why in ((8, "on hold"), (9, "written by stranger")):
            with self.assertRaisesRegex(Denied, why):
                self.call("objective", "submit", "--scope", "delivery", "--issue", str(number))
        made = self.call("objective", "submit", "--scope", "delivery", "--issue", "7")
        self.assertEqual((made["units"], made["states"]), (["TOY-ONE-01"], {"TOY-ONE-01": "Ready"}))
        self.assertTrue(self.call("objective", "submit", "--scope", "delivery", "--issue", "7")["duplicate"])
        self.active()
        self.assertIn("automation is paused", self.due()["why"], "a submitted request starts nothing")


class Installation(Service):
    def proof(self) -> dict:
        return fixture.read_evidence(self.git, "origin")

    def test_the_guard_runs_the_fixture_through_a_crash_to_an_unasked_pickup_and_only_then_opens(self):
        self.enroll(toy())
        before = self.state().export()
        refs = self.remote_refs()
        self.assertEqual(self.call("continuous", "install")["continuous"], "setup")
        first = self.git.remote_oid("origin", syncstate.STATE)
        self.assertFalse(self.call("continuous", "install")["changed"])
        self.assertEqual(self.git.remote_oid("origin", syncstate.STATE), first, "installing twice wrote nothing twice")
        self.github.dispatched.clear()
        self.due("workflow_run", run=1)
        self.assertEqual(self.github.dispatched, [("algorik-control.yml", "main")])
        seen = self.proof()["steps"]["interrupted"]
        self.assertEqual((seen["instruction"], seen["run"]), (self.registry.instruction()[1], "1"))
        self.due("workflow_dispatch", actor=continuous.BOT, run=2)
        self.assertEqual(self.proof()["steps"]["recovered"]["finished_times"], 1)
        self.github.dispatched.clear()
        self.due("workflow_dispatch", actor=continuous.BOT, run=3)
        self.assertEqual(self.proof()["steps"]["idle"]["workers_started"], 0)
        self.due("workflow_dispatch", run=4)
        self.assertNotIn("picked_up", self.proof()["steps"], "a wake a person asked for proves nothing about waking alone")
        self.assertFalse(self.call("continuous", "install")["changed"])
        self.due("schedule", run=5)
        self.assertEqual(self.github.dispatched, [], "the later pickup was asked for by nobody")
        self.assertEqual(continuous.missing_evidence(self.proof(), continuous.digest(ROOT)), [])
        self.assertEqual(self.state().control("continuous"), "setup", "proof alone does not open the guard")
        self.assertEqual(self.call("continuous", "install")["continuous"], "active")
        self.assertFalse(self.call("continuous", "install")["changed"])

        def product(text: str) -> dict:
            tables = json.loads(text)["tables"]
            return {k: [r for r in v if k != "controls" or r["key"] not in ("continuous", "installation")] for k, v in tables.items()}
        self.assertEqual(product(self.state().export()), product(before), "the product queue is as it was")
        gone = {syncstate.STATE, fixture.REF}
        self.assertEqual({k: v for k, v in self.remote_refs().items() if k not in gone}, {k: v for k, v in refs.items() if k not in gone}, "no branch appeared")
        self.assertEqual(self.worker.calls, [])
        self.assertEqual(self.due()["ready"], ["u1"], "the first product decision is a later wake's")

    def proven(self):
        """A complete record, written as four runs on GitHub left it."""
        steps = {n: {"run": str(900 + i), "event": e, "actor": "", "at": ""} for i, (n, e) in enumerate(
            (("interrupted", "schedule"), ("recovered", "workflow_dispatch"), ("idle", "workflow_dispatch"), ("picked_up", "schedule")))}
        for step in steps.values():
            self.recorded[step["run"]] = {"path": ".github/workflows/algorik-control.yml", "event": step["event"], "branch": "main", "oid": self.git.local_oid("HEAD"), "conclusion": "success"}
        return mock.patch.object(fixture, "read_evidence", lambda *a: {"digest": continuous.digest(ROOT), "steps": steps})

    def test_an_edited_controller_goes_back_to_work_without_waiting_for_the_schedule(self):
        for again in (False, True):
            self.edit(lambda st: (st.set_control("installation", json.dumps({"digest": continuous.digest(ROOT), "again": again}), OWNER), st.set_control("continuous", "setup", OWNER)))
            for step in ("picked_up", None):
                self.github.dispatched.clear()
                with mock.patch.object(fixture, "step", return_value={"step": step, "done": True, "again": False}):
                    self.due("workflow_run", run=7)
                self.assertEqual(bool(self.github.dispatched), again, (again, step))
            self.github.dispatched.clear()
            with mock.patch.object(fixture, "step", return_value={"step": "picked_up", "done": False, "again": False}):
                self.due("workflow_dispatch", run=8)
            self.assertEqual(self.github.dispatched, [], "a step that still waits asks for nothing")

    def test_an_edited_controller_proves_itself_on_its_own_wakes_and_no_persons(self):
        """It was proven to the last step in two minutes and then waited two
        hours for the schedule, with the whole backlog idle."""
        self.edit(lambda st: (st.set_control("installation", json.dumps({"digest": continuous.digest(ROOT), "again": True}), OWNER), st.set_control("continuous", "setup", OWNER)))
        self.due("workflow_run", run=1)
        for run in (2, 3):
            self.github.dispatched.clear()
            self.due("workflow_dispatch", actor=continuous.BOT, run=run)
            self.assertTrue(self.github.dispatched, "each step asks for the next")
        self.due("workflow_dispatch", run=4)
        self.assertNotIn("picked_up", self.proof()["steps"], "a person's wake still proves nothing")
        self.due("workflow_dispatch", actor=continuous.BOT, run=5)
        self.assertEqual(self.proof()["steps"]["picked_up"]["run"], "5")
        self.assertEqual(len(continuous.missing_evidence(self.proof(), continuous.digest(ROOT))), 1, "a first installation takes no such proof")
        self.recorded["5"]["actor"] = OWNER
        self.due("workflow_dispatch", actor=continuous.BOT, run=6)
        self.assertEqual(list(self.proof()["steps"]), ["interrupted"], "GitHub says a person asked for it, so the proof begins again")
        for run in (7, 8, 9, 10):
            self.assertEqual(self.state().control("continuous"), "setup")
            self.due("workflow_dispatch", actor=continuous.BOT, run=run)
        self.assertEqual(self.state().control("continuous"), "active")

    def test_a_record_github_does_not_confirm_leaves_the_guard_up(self):
        self.call("continuous", "install")
        with self.proven():
            good = dict(self.recorded["902"])
            for change in ({"event": "push"}, {"branch": "ai/x"}, {"conclusion": "failure"}, {"conclusion": None}, {"path": ".github/workflows/algorik-ci.yml"}):
                self.recorded["902"] = {**good, **change}
                self.assertIn("does not confirm idle", " ".join(self.call("continuous", "install")["waiting_for"]), change)
            del self.recorded["902"]
            self.assertIn("knows no run for idle", " ".join(self.call("continuous", "install")["waiting_for"]))
            self.recorded["902"] = good
            write(self.git.path, "eng", "another\n")
            self.git.run("add", "eng")
            self.git.run("commit", "-qm", "controller")
            self.assertIn("another controller", " ".join(self.call("continuous", "install")["waiting_for"]))
            self.git.run("reset", "-q", "--soft", "HEAD~1")
            self.assertEqual(self.call("continuous", "install")["continuous"], "active")

    def test_a_rehearsal_or_a_repeated_run_takes_no_step(self):
        self.call("continuous", "install")
        with self.assertRaisesRegex(Denied, "GitHub's runs"):
            fixture.step(self.git, "origin", self.dir / "q", {"run": None, "event": "local", "actor": "x", "at": ""})
        self.assertEqual(self.proof(), {})
        self.due(run=1)
        self.due(run=1)
        self.assertEqual(list(self.proof()["steps"]), ["interrupted"])

    def test_a_stop_holds_the_proof_too(self):
        self.call("continuous", "install")
        self.call("continuous", "stop")
        self.assertIn("stopped", self.due(run=1)["why"])
        self.assertEqual(self.proof(), {})

    def test_an_edited_controller_is_proven_again_before_it_serves_and_needs_nobody(self):
        self.call("continuous", "install")
        with self.proven():
            self.call("continuous", "install")
        self.enroll(toy())
        self.edit(lambda st: st.set_control("installation", json.dumps({**continuous.record(st), "digest": "older"}), OWNER))
        with mock.patch.object(fixture, "step", return_value={"again": False}) as step:
            self.assertFalse(self.due()["work"])
        self.assertEqual((step.called, self.state().control("continuous")), (True, "setup"))
        with self.proven():
            self.assertIn("is proven", self.due()["why"])
            self.assertEqual(self.due()["ready"], ["u1"])

    def test_spend_that_arrives_late_does_not_end_the_service(self):
        self.call("continuous", "install")
        with self.proven():
            self.call("continuous", "install")
        self.call("continuous", "resume")
        self.edit(lambda st: st.set_control("installation", json.dumps({**continuous.record(st), "digest": "older"}), OWNER))
        with mock.patch.object(fixture, "step", return_value={"again": False}):
            self.due()
        self.edit(lambda st: st.db.execute("insert into ledger(id, provider, model, input, cache_read, cache_create, output, measured, at) values('late','claude','m',1,0,0,0,1,1)"))
        with self.proven():
            self.due()
        self.assertEqual(self.state().control("continuous"), "active")

    def test_a_merge_that_breaks_the_installation_serves_nothing_and_says_why(self):
        self.active()
        self.enroll(toy())
        with mock.patch.object(continuous, "problems", return_value=["two schedulers"]):
            self.assertEqual(self.due(), {"work": False, "ready": [], "why": "serving nothing: two schedulers"})
            seen = self.call("continuous", "status")
            self.assertEqual((seen["service"], seen["why"]), ("held", "two schedulers"))
            self.edit(lambda st: (st.set_control("installation", json.dumps({"digest": continuous.digest(ROOT), "again": True}), OWNER), st.set_control("continuous", "setup", OWNER)))
            with self.proven():
                self.due()
            self.assertEqual(self.state().control("continuous"), "setup")
        with self.proven():
            self.due()
        self.assertEqual(self.state().control("continuous"), "active")

    def test_a_step_github_refutes_is_taken_again_and_an_unfinished_one_is_not(self):
        self.call("continuous", "install")
        self.due(run=1)
        self.recorded["1"]["conclusion"] = None
        self.due(run=2)
        self.assertEqual(list(self.proof()["steps"]), ["interrupted", "recovered"])
        self.recorded["1"]["conclusion"] = "failure"
        self.due(run=3)
        self.assertEqual({k: v["run"] for k, v in self.proof()["steps"].items()}, {"interrupted": "3"})

    def test_proof_for_another_version_or_from_one_process_does_not_count(self):
        step = {"run": "1", "event": "schedule"}
        good = {"digest": "d", "steps": {"interrupted": {**step}, "recovered": {**step, "run": "2"}, "idle": {**step, "run": "3"}, "picked_up": {**step, "run": "4"}}}
        self.assertEqual(continuous.missing_evidence(good, "d"), [])
        self.assertEqual(len(continuous.missing_evidence(good, "e")), 4)
        for name, change in (("picked_up", {"event": "workflow_dispatch"}), ("recovered", {"run": "1"}), ("idle", {"run": None})):
            bad = json.loads(json.dumps(good))
            bad["steps"][name].update(change)
            self.assertEqual(len(continuous.missing_evidence(bad, "d")), 1, name)

    def test_product_work_during_setup_keeps_the_guard_up(self):
        self.call("continuous", "install")
        self.edit(lambda st: st.db.execute("insert into ledger(id, provider, model, input, cache_read, cache_create, output, measured, at) values('x','claude','m',1,0,0,0,1,1)"))
        with mock.patch.object(continuous, "missing_evidence", return_value=[]), self.assertRaisesRegex(Denied, "product work ran"):
            self.call("continuous", "install")
        self.assertEqual(self.state().control("continuous"), "setup")
        self.call("continuous", "disable")
        with mock.patch.object(continuous, "missing_evidence", return_value=[]):
            self.assertEqual(self.call("continuous", "install")["continuous"], "active", "work from before a disable is not setup's")

    def test_only_a_trusted_person_may_install_or_disable(self):
        for action in ("install", "disable"):
            for event, actor in (("workflow_dispatch", "stranger"), ("workflow_dispatch", continuous.BOT), ("schedule", OWNER)):
                with self.subTest(action=action, event=event, actor=actor), self.assertRaises(Denied):
                    self.call("continuous", action, event=event, actor=actor)
        self.assertEqual(self.state().control("continuous"), "unset")

    def test_the_fixture_operator_is_nobody_to_the_product(self):
        who = intake.Actor(fixture.OPERATOR, "fixture")
        with self.assertRaises(Denied):
            intake.submit(self.store, self.policy, who, "delivery", {"title": "x", "units": [toy()], "digest": "d", "source": "s"})
        with self.assertRaises(Denied):
            intake.submit(self.store, fixture.fixture_policy(), self.owner, "delivery", {"title": "x", "units": [toy()], "digest": "d", "source": "s"})

    def test_a_second_scheduler_a_lost_schedule_or_a_starting_hook_is_a_problem(self):
        self.assertEqual(continuous.problems(ROOT, self.registry), [])
        subprocess.run(["cp", "-r", str(ROOT / ".github"), str(ROOT / ".claude"), str(self.dir)], check=True)
        (self.dir / "scripts").mkdir()
        self.registry.root = self.dir
        flows = self.dir / ".github/workflows"
        good = (flows / continuous.WORKFLOW).read_text()
        (flows / "second.yml").write_text("on:\njobs:\n  a:\n    steps:\n      - run: ./eng cycle due\n")
        self.assertIn("one scheduler", " ".join(continuous.problems(self.dir, self.registry)))
        (flows / "second.yml").unlink()
        (flows / continuous.WORKFLOW).write_text(re.sub(r"  schedule:\n.*\n", "", good))
        self.assertIn("no schedule", " ".join(continuous.problems(self.dir, self.registry)))
        (flows / continuous.WORKFLOW).write_text(good)
        hook = self.dir / ".claude/hooks/session-start.sh"
        hook.write_text(hook.read_text() + "\n./eng start --objective o-1\n")
        self.assertIn("SessionStart hook can start", " ".join(continuous.problems(self.dir, self.registry)))


class Watching(Service):
    def runs_are(self, *rows, state="active"):
        full = [{"id": 1, "event": e, "actor": a, "at": at, "status": "completed", "conclusion": c, "url": "u"} for e, a, at, c in rows]
        self.github.runs = lambda w, count=30: {"state": state, "runs": full}

    def test_health_comes_from_github_and_intake_is_shown_apart_from_it(self):
        now = self.clock.now()
        from engctl.core import iso
        self.active()
        for rows, state, want in (([("schedule", OWNER, iso(now - 3600), "success")], "active", "healthy"), ([("schedule", OWNER, iso(now - 14 * 3600), "success")], "active", "late"),
                                  ([("schedule", OWNER, iso(now - 3600), "failure")], "active", "failing"), ([("workflow_dispatch", OWNER, iso(now), "success")], "active", "late"),
                                  ([("schedule", OWNER, iso(now - 3600), "success")], "disabled_inactivity", "off")):
            self.runs_are(*rows, state=state)
            self.assertEqual(self.call("continuous", "status")["scheduler"]["state"], want)
        self.runs_are(("schedule", OWNER, iso(now - 60), "success"))
        tip = self.git.remote_oid("origin", syncstate.STATE)
        idle = self.call("continuous", "status")
        self.assertEqual((idle["service"], idle["why"], idle["product_intake"]["authorized"]), ("held", "automation is paused", False))
        self.assertEqual(self.git.remote_oid("origin", syncstate.STATE), tip, "a status request writes nothing")
        self.enroll(toy())
        busy = self.call("continuous", "status")
        self.assertEqual((busy["service"], busy["product_intake"]["authorized"]), ("watching", True))
        self.assertIn("product work authorized: o-", continuous.render(busy))

    def test_the_next_wake_is_read_from_the_schedule(self):
        at = 1_800_000_000  # 2027-01-15 08:00 UTC
        self.assertEqual(continuous.next_wake("11 */2 * * *", at) - at, 11 * 60)
        self.assertEqual(continuous.next_wake("11 */2 * * *", at + 1800) - at, 131 * 60, "an odd hour has no scan")
        self.assertEqual(continuous.next_wake("0 7 * * *", at) - at, 23 * 3600)
        with self.assertRaises(Blocked):
            continuous.next_wake("0 7 * * 1", at)
        self.assertEqual(continuous.cron(ROOT), "11 */2 * * *")

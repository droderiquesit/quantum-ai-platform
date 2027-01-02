"""Selection, comparison bases, the aggregate gate and the workflow files."""

import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import types
import unittest
from unittest import mock

import yaml

from engctl import ciselect, cli, doctor, verify
from engctl.core import ROOT, Invalid, Policy
from engctl.git import Git
from tests.support import write

HEAD = "a" * 40


def pick(*paths):
    return ciselect.select(ROOT, list(paths), head=HEAD)


class Selection(unittest.TestCase):
    def test_documentation_runs_the_light_path_and_says_why(self):
        p = pick("docs/product/x.md")
        self.assertEqual({j for j, on in p["jobs"].items() if on}, {"policy", "acceptance"})
        self.assertIn("documentation", p["suites"])
        self.assertTrue(all(p["reasons"][j] for j in ciselect.JOBS))

    def test_one_backend_package_brings_everything_that_uses_it(self):
        leaf, shared = pick("backend/crates/apps/qip-cli/src/main.rs"), pick("backend/crates/libs/qip-core/src/lib.rs")
        self.assertIn("qip-cli", leaf["crates"])
        self.assertTrue(leaf["jobs"]["rust_test"] and leaf["jobs"]["rust_lint"])
        self.assertFalse(leaf["jobs"]["portal"] or leaf["jobs"]["infra"])
        graph = ciselect.crates(ROOT)
        users = {n for n, c in graph.items() if "qip-core" in c["deps"]} - {"qip-acceptance"}
        self.assertGreater(len(users), 5, "premise")
        self.assertLessEqual(users | {"qip-core"}, set(shared["crates"]))
        self.assertLess(len(leaf["crates"]), len(shared["crates"]))

    def test_a_dependent_suite_runs_when_only_its_dependency_changed(self):
        """`security` names the API and the kernel, never the risk engine they
        are built on, and it is the risk engine's required evidence."""
        name = "backend/crates/tests/qip-acceptance/tests/security.rs"
        code = [x for x in (ROOT / name).read_text().splitlines() if not x.lstrip().startswith("//")]
        self.assertNotIn("qip_risk_engine", "\n".join(code), "premise")
        self.assertIn("security", pick("backend/crates/services/qip-risk-engine/src/lib.rs")["suites"])

    def test_the_dependency_graph_agrees_with_cargo(self):
        """A missed edge would silently skip a dependent's tests."""
        done = subprocess.run(["cargo", "metadata", "--format-version=1", "--no-deps", "--offline"], cwd=ROOT / "backend", capture_output=True, text=True)
        if done.returncode:
            self.skipTest("cargo cannot read the workspace here")
        packages = json.loads(done.stdout)["packages"]
        names = {p["name"] for p in packages}
        theirs = {p["name"]: {d["name"] for d in p["dependencies"]} & names for p in packages}
        self.assertEqual({n: c["deps"] for n, c in ciselect.crates(ROOT).items()}, theirs)

    def test_frontend_infrastructure_and_workflow_changes(self):
        self.assertTrue(pick("frontend/portal/src/app/page.tsx")["jobs"]["portal"])
        landing = pick("frontend/landing/package.json")["jobs"]
        self.assertTrue(landing["landing"] and not landing["portal"])
        self.assertTrue(pick("infrastructure/terraform/main.tf")["jobs"]["infra"])
        w = pick(".github/workflows/algorik-delivery.yml")
        self.assertTrue(w["jobs"]["eng"] and w["jobs"]["scripts"] and w["jobs"]["acceptance"])

    def test_doubt_selects_everything(self):
        for reason, plan in (("unknown base", ciselect.select(ROOT, None, "unknown base")), ("Cargo.lock", pick("backend/Cargo.lock")), ("not classified", pick("some/new/place.xyz")),
                             ("algorik-ci.yml", pick(".github/workflows/algorik-ci.yml")), ("belongs to no crate", pick("backend/crates/libs/qip-deleted/src/lib.rs"))):
            with self.subTest(reason):
                self.assertTrue(plan["full"] and all(plan["jobs"].values()))
                self.assertIn(reason, " ".join(plan["reasons"]["rust_test"]))


class Bases(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = pathlib.Path(tmp.name)
        subprocess.run(["git", "init", "-q", "-b", "main", tmp.name], check=True)
        self.git = Git(tmp.name, isolated=True)
        self.base = self.commit("a.txt", "a")
        self.git.run("update-ref", "refs/remotes/origin/main", self.base)
        self.git.run("checkout", "-qb", "topic")
        self.mid = self.commit("b.txt", "b")
        self.git.run("mv", "a.txt", "c.txt")
        self.git.run("commit", "-qm", "rename")
        self.head = self.git.out("rev-parse", "HEAD")
        self.git.run("checkout", "-q", "main")
        self.main = self.commit("main-only.txt", "m")

    def commit(self, name, text):
        write(self.root, name, text)
        self.git.run("add", "-A")
        self.git.run("commit", "-qm", name)
        return self.git.out("rev-parse", "HEAD")

    def test_a_pull_request_compares_from_its_merge_base_and_a_rename_is_two_paths(self):
        event = {"pull_request": {"base": {"sha": self.main}, "head": {"sha": self.head}}}
        self.assertEqual(ciselect.changed_for(self.git, event, "pull_request"), (["a.txt", "b.txt", "c.txt"], None, self.head))

    def test_push_merge_group_and_new_branch(self):
        push = {"before": self.mid, "after": self.head, "repository": {"default_branch": "main"}}
        self.assertEqual(ciselect.changed_for(self.git, push, "push")[0], ["a.txt", "c.txt"])
        new = {**push, "before": "0" * 40, "created": True}
        self.assertEqual(ciselect.changed_for(self.git, new, "push")[0], ["a.txt", "b.txt", "c.txt"])
        group = {"merge_group": {"base_sha": self.base, "head_sha": self.mid}}
        self.assertEqual(ciselect.changed_for(self.git, group, "merge_group"), (["b.txt"], None, self.mid))

    def test_a_dispatch_selects_by_the_branch_and_full_means_full(self):
        event = {"repository": {"default_branch": "main"}, "inputs": {"full": False}}
        self.git.run("checkout", "-q", "topic")
        self.assertEqual(ciselect.changed_for(self.git, event, "workflow_dispatch"), (["a.txt", "b.txt", "c.txt"], None, self.head))
        for full in (True, "true"):
            self.assertIsNone(ciselect.changed_for(self.git, {**event, "inputs": {"full": full}}, "workflow_dispatch")[0])

    def test_missing_history_and_other_events_are_unknown(self):
        gone = {"before": "b" * 40, "after": self.head, "repository": {"default_branch": "main"}}
        self.assertIsNone(ciselect.changed_for(self.git, gone, "push")[0])
        self.assertIn("not in this clone", ciselect.changed_for(self.git, gone, "push")[1])
        self.assertIsNone(ciselect.changed_for(self.git, {}, "schedule")[0])

    def test_the_nightly_comparison_reads_every_recent_commit(self):
        # It once handed git a parent's nickname where a full id is asked for,
        # so every night ended red before anything was compared.
        github = types.SimpleNamespace(repo="o/r", call=lambda path: {"jobs": [{"name": "validate / rust_test (1)", "conclusion": "failure"}]})
        session = types.SimpleNamespace(git=self.git, github=github)
        picked = []
        real = ciselect.select
        with mock.patch.object(cli.ciselect, "select", lambda root, paths, head=None: picked.append((paths, head)) or real(root, paths, head=head)), \
             mock.patch.object(self.git, "out", lambda *a, out=self.git.out: self.main if a[0] == "log" else out(*a)):
            code = cli._compare(types.SimpleNamespace(run_id="1", json=True), session)
        self.assertEqual(picked, [(["main-only.txt"], self.main)])
        self.assertEqual(code, cli.OK if real(ROOT, ["main-only.txt"])["jobs"]["rust_test"] else cli.FAILED)


class Escapes(unittest.TestCase):
    def test_only_a_failure_every_recent_change_skipped_is_an_escape(self):
        docs, core = pick("docs/product/x.md"), pick("backend/crates/libs/qip-core/src/lib.rs")
        self.assertEqual(ciselect.escapes([docs], {"rust_test", "policy", "algorik-verify"}), ["rust_test"])
        self.assertEqual(ciselect.escapes([docs, core], {"rust_test"}), [])
        self.assertEqual(ciselect.escapes([], {"rust_test"}), [], "no change in the window")


class Gate(unittest.TestCase):
    def setUp(self):
        self.plan = pick("docs/product/x.md")
        self.needs = {"select": {"result": "success"}, **{j: {"result": "success" if on else "skipped"} for j, on in self.plan["jobs"].items()}}

    def verdict(self, plan=None, needs=None, head=HEAD):
        return ciselect.gate(json.dumps(plan or self.plan), json.dumps(needs or self.needs), head)["ok"]

    def test_only_complete_evidence_for_this_commit_passes(self):
        self.assertTrue(self.verdict())
        for result in ("failure", "cancelled", "skipped", "timed_out", ""):
            self.assertFalse(self.verdict(needs={**self.needs, "policy": {"result": result}}), result)
        self.assertFalse(self.verdict(needs={k: v for k, v in self.needs.items() if k != "policy"}), "a missing job")
        self.assertFalse(self.verdict(needs={**self.needs, "infra": {"result": "failure"}}), "an unselected job that failed")
        self.assertFalse(self.verdict(needs={**self.needs, "select": {"result": "failure"}}))
        self.assertFalse(self.verdict(head="b" * 40), "a green run of an older commit")
        self.assertFalse(self.verdict(head=""))
        self.assertFalse(self.verdict(needs={**self.needs, "extra": {"result": "success"}}))

    def test_unreadable_or_weakened_evidence_fails(self):
        for plan in ("", "{", "null", "[]", json.dumps({**self.plan, "jobs": {}}), json.dumps({**self.plan, "schema": 2}), json.dumps({**self.plan, "jobs": {**self.plan["jobs"], "eng": "no"}})):
            self.assertFalse(ciselect.gate(plan, json.dumps(self.needs), HEAD)["ok"], plan[:40])
        off = {**self.plan, "jobs": {**self.plan["jobs"], "policy": False}}
        self.assertFalse(self.verdict(plan=off, needs={**self.needs, "policy": {"result": "skipped"}}), "the policy scan can never be optional")
        self.assertFalse(ciselect.gate(json.dumps(self.plan), "", HEAD)["ok"])


class Workflows(unittest.TestCase):
    def setUp(self):
        self.files = {p.name: yaml.safe_load(p.read_text()) for p in (ROOT / ".github/workflows").glob("*.yml")}
        self.text = {p.name: p.read_text() for p in (ROOT / ".github/workflows").glob("*.yml")}

    def test_every_workflow_keeps_the_house_properties(self):
        self.assertGreaterEqual(len(self.files), 5)
        self.assertEqual(doctor.workflow_problems(ROOT), [])

    def test_the_gate_waits_for_every_job_and_runs_whatever_happened(self):
        jobs = self.files["algorik-ci.yml"]["jobs"]
        gate = jobs["verify"]
        self.assertEqual(gate["name"], "algorik-verify")
        self.assertEqual(set(gate["needs"]), {"select", *ciselect.JOBS})
        self.assertEqual(gate["if"], "${{ always() }}")
        for name in ciselect.JOBS:
            self.assertEqual(jobs[name]["if"], f"needs.select.outputs.{name} == 'true'")
            self.assertIn(f"./eng verify job {name}", json.dumps(jobs[name]))

    def test_no_job_that_runs_candidate_code_can_write(self):
        for file, wf in self.files.items():
            for name, job in wf["jobs"].items():
                granted = job.get("permissions", wf.get("permissions")) or {}
                writes = {k for k, v in granted.items() if v == "write"}
                body = json.dumps(job)
                if "verify job" in body or "lanes.sh work" in body or "cargo " in body or "npm " in body:
                    self.assertFalse(writes, f"{file}/{name} runs candidate code with {writes}")
                    self.assertNotIn("ALGORIK_PROJECT_TOKEN", body, f"{file}/{name}")
                    for step in job["steps"]:
                        if "actions/checkout" in str(step.get("uses")):
                            self.assertIs(step["with"]["persist-credentials"], False, f"{file}/{name}")

    def test_nothing_deploys_or_touches_a_cloud(self):
        for file, text in self.text.items():
            code = "\n".join(x for x in text.splitlines() if not x.lstrip().startswith("#"))
            for word in ("google-github-actions", "gcloud", "docker push", "terraform apply", "terraform destroy", "kubectl", "id-token: write", "packages: write", "vars."):
                self.assertNotIn(word, code, file)

    def test_one_push_does_not_start_two_validations(self):
        """`on: push` is main; `pull_request` is the rest."""
        on = {f: wf[True] for f, wf in self.files.items()}
        pushed = {f: o["push"]["branches"] for f, o in on.items() if isinstance(o, dict) and "push" in o}
        self.assertNotIn("algorik-ci.yml", pushed)
        self.assertEqual(pushed["algorik-integration.yml"], ["main"])
        self.assertEqual(sum("pull_request" in o for o in on.values() if isinstance(o, dict)), 1, "a pull request starts one workflow")

    def test_a_job_that_reads_a_secret_opens_the_environment_that_holds_it(self):
        """Without it the secret reads as empty: `start` said the credential
        was missing to an owner who had just stored it."""
        readers = [(f, n, j) for f, wf in self.files.items() for n, j in wf["jobs"].items() if "{{ secrets." in json.dumps(j)]
        self.assertEqual({n for _, n, _ in readers}, {"command", "due", "project", "work", "review"})
        for file, name, job in readers:
            self.assertEqual(job.get("environment"), "algorik-engine", f"{file}/{name}")

    def test_a_candidates_code_shares_a_machine_with_no_reviewer_and_replaces_no_program_that_gets_a_key(self):
        jobs = self.files["algorik-control.yml"]["jobs"]
        runs = {name: "\n".join(s.get("run", "") for s in jobs[name]["steps"]) for name in ("work", "review")}
        for name, text in runs.items():
            self.assertIn(f'PATH="/usr/lib/algorik/bin:/usr/bin:/bin:$PATH" ./scripts/eng/lanes.sh {name}', text.splitlines())
            self.assertIn("worker-cli/install.sh", text)
        self.assertIn("install -y -qq bubblewrap socat", (ROOT / "scripts/eng/worker-cli/install.sh").read_text())
        self.assertNotIn("ci-tools.sh", runs["review"], "it runs no checks, so it needs no tools for them")
        publish = jobs["publish"]
        self.assertEqual([s["env"] for s in publish["steps"] if "lanes.sh publish" in s.get("run", "")],
                         [{"LANES": "${{ needs.due.outputs.lanes }}", "WORKED": "${{ needs.work.outputs.done }}", "REVIEW": "${{ needs.review.result }}", "SEAL_1": "${{ needs.review.outputs.seal1 }}", "SEAL_2": "${{ needs.review.outputs.seal2 }}"}])
        self.assertEqual(jobs["review"]["outputs"], {f"seal{n}": "${{ steps.review.outputs.seal%d }}" % n for n in range(1, Policy.load().limits["tickets_per_machine"] + 1)}, "a lane whose seal is not passed on is never published")
        self.assertIn("needs.due.outputs.work == 'true'", publish["if"])
        self.assertNotIn("result", publish["if"], "a cycle that died is settled too")

    def test_every_script_a_job_runs_is_executable_and_a_change_to_it_selects_that_job(self):
        """validate-attestations.sh was added to a job without its execute bit,
        in a push that skipped the job, so the run was green."""
        full = {"full": True, "crates": [], "suites": [], "paths": None}
        ran = {(job, s.command[0][2:]) for job in ciselect.JOBS for s in verify.commands(ROOT, job, full) if s.command[0].startswith("./")}
        self.assertIn(("infra", "scripts/validate-attestations.sh"), ran)
        for job, script in ran:
            self.assertTrue(os.access(ROOT / script, os.X_OK), script)
            self.assertTrue(ciselect.select(ROOT, [script])["jobs"][job], f"{script} does not select {job}")
        self.assertTrue(ciselect.select(ROOT, ["scripts/eng/engctl/verify.py"])["full"])

    def test_the_machines_of_a_shared_job_run_together_exactly_what_one_would(self):
        """A crate, suite or file no machine holds is a test that stopped
        running with every check green."""
        full = {"full": True, "crates": [], "suites": [], "paths": None}
        names = lambda steps, flag: [b for s in steps if "nextest" in s.command for a, b in zip(s.command, s.command[1:]) if a == flag]
        for job, parts in (("rust_test", 4), ("acceptance", 2), ("infra", 2)):
            self.assertEqual(verify.machines(ROOT, job, full), parts)
            held = [verify.commands(ROOT, job, full, f"{i}/{parts}") for i in range(1, parts + 1)]
            steps = [s for h in held for s in h]
            self.assertTrue(all(held), "premise: no idle machine")
            if job == "rust_test":
                self.assertEqual(sorted(names(steps, "-p")), sorted(set(ciselect.crates(ROOT)) - {"qip-acceptance"}))
                doc = lambda ss: sorted(b for s in ss if "--doc" in s.command for a, b in zip(s.command, s.command[1:]) if a == "-p")
                self.assertEqual(doc(steps), doc(verify.commands(ROOT, job, full)))
                self.assertNotIn("qip-acceptance", doc(steps), "it would compile four minutes here for its examples alone")
                self.assertEqual(sum(s.command == ["./scripts/eng/schema-gate.sh"] for s in steps), 1)
            elif job == "acceptance":
                self.assertEqual(sorted(names(steps, "--test")), sorted(p.stem for p in (ROOT / ciselect.SUITES).glob("*.rs")))
                self.assertEqual(sum("--lib" in s.command for s in steps), 1)
                self.assertEqual(sum("--doc" in s.command for s in steps), 1)
            else:
                root = f"-chdir={ROOT / verify.TF}"
                filters = [a.removeprefix("-filter=") for s in steps if root in s.command for a in s.command if a.startswith("-filter=")]
                self.assertEqual(sorted(filters), sorted(f"tests/{p.name}" for p in (ROOT / verify.TF / "tests").glob("*.tftest.hcl")))
                rest = lambda ss: sorted(s.command for s in ss if root not in s.command)
                self.assertEqual(rest(steps), rest(verify.commands(ROOT, job, full)))

    def test_what_a_change_brings_in_is_scanned_before_it_merges_and_nothing_else_waits_for_it(self):
        """The scan ran only after the merge. Run on every change, a weakness
        published today would stop all of them."""
        scans = lambda *p: [(s.command[0], s.cwd) for s in verify.commands(ROOT, "policy", pick(*p))][2:]
        deny, portal, landing = ("cargo", "backend"), ("npm", "frontend"), ("npm", "frontend/landing")
        for path, wanted in (("backend/Cargo.lock", [deny]), ("backend/crates/libs/qip-core/Cargo.toml", [deny]), ("backend/deny.toml", [deny]), ("frontend/package-lock.json", [portal]),
                             ("frontend/portal/package.json", [portal]), ("frontend/landing/package-lock.json", [landing]), ("backend/crates/libs/qip-core/src/lib.rs", []), ("docs/product/x.md", [])):
            with self.subTest(path):
                self.assertEqual(scans(path), wanted)
        ci = "\n".join(s.get("run", "") for s in self.files["algorik-ci.yml"]["jobs"]["policy"]["steps"])
        self.assertIn("ci-tools.sh cargo-deny", ci, "a missing tool fails the job, so it has to be there")
        nightly = "\n".join(s.get("run", "") for s in self.files["algorik-comprehensive.yml"]["jobs"]["supply_chain"]["steps"])
        for known in ("cargo deny check", "--prefix frontend ", "--prefix frontend/landing "):
            self.assertIn(known, nightly)

    def test_a_small_change_takes_one_machine_and_an_impossible_part_is_refused(self):
        plan = pick("backend/crates/apps/qip-cli/src/main.rs")
        self.assertEqual((verify.machines(ROOT, "rust_test", plan), verify.machines(ROOT, "acceptance", pick("docs/product/x.md"))), (1, 1))
        self.assertEqual([s.command for s in verify.commands(ROOT, "rust_test", plan, "1/1")], [s.command for s in verify.commands(ROOT, "rust_test", plan)])
        for job, part in (("rust_test", "3/2"), ("rust_test", "0/2"), ("rust_test", "/2"), ("policy", "1/2")):
            with self.assertRaises(Invalid, msg=part):
                verify.commands(ROOT, job, plan, part)

    def test_a_shared_job_counts_its_machines_itself_and_shows_every_failure(self):
        """A count written by hand, and then changed in one place, drops the
        tests of the parts nobody starts."""
        jobs = self.files["algorik-ci.yml"]["jobs"]
        self.assertEqual({n for n, j in jobs.items() if "strategy" in j}, set(verify.PARTS))
        for name in verify.PARTS:
            self.assertEqual(jobs[name]["strategy"], {"fail-fast": False, "matrix": {"part": "${{ fromJSON(needs.select.outputs.parts).%s }}" % name}})
            self.assertEqual(jobs[name]["env"]["ALGORIK_PART"], "${{ matrix.part }}/${{ strategy.job-total }}")
        self.assertEqual(jobs["select"]["outputs"]["parts"], "${{ steps.select.outputs.parts }}")

    def test_a_newer_run_ends_the_older_checks_and_nothing_that_writes(self):
        """Three merges in half an hour queued on main, and the one that held
        all three waited for the first. What writes the engine's state or
        promotes a build is never cut off halfway."""
        rule = {f: wf["concurrency"] for f, wf in self.files.items() if "concurrency" in wf}
        self.assertEqual({f: c["cancel-in-progress"] for f, c in rule.items()}, {
            "algorik-ci.yml": True, "algorik-integration.yml": True, "algorik-comprehensive.yml": True,
            "algorik-delivery.yml": False, "algorik-maintenance.yml": False})
        self.assertIn("github.head_ref || github.ref_name", rule["algorik-ci.yml"]["group"], "another branch's run is left alone")
        # A called workflow whose group is its caller's would cancel its caller.
        self.assertIn("${{", rule["algorik-ci.yml"]["group"].split("-")[1])
        self.assertNotEqual(rule["algorik-ci.yml"]["group"].split("-")[0], "algorik")

    def test_a_stop_never_waits_behind_a_running_cycle(self):
        jobs = self.files["algorik-control.yml"]["jobs"]
        self.assertNotIn("concurrency", self.files["algorik-control.yml"])
        self.assertNotIn("concurrency", jobs["stop"])
        self.assertIs(jobs["work"]["concurrency"]["cancel-in-progress"], False)


class Properties(unittest.TestCase):
    def problems(self, text):
        with tempfile.TemporaryDirectory() as d:
            write(d, ".github/workflows/x.yml", text)
            return " ".join(doctor.workflow_problems(pathlib.Path(d)))

    def test_the_checks_themselves_fire(self):
        good = "on: push\npermissions: {}\njobs:\n  a:\n    steps:\n      - uses: actions/checkout@" + "a" * 40 + " # v4\n      - run: echo ok\n"
        self.assertEqual(self.problems(good), "")
        for bad, expect in ((good.replace("a" * 40, "v4"), "not pinned"), (good.replace(" # v4", ""), "not pinned"), (good.replace("permissions: {}\n", ""), "no top-level permissions"),
                            (good.replace("echo ok", "echo ${{ vars.X }}"), "repository variable"), (good.replace("on: push", "on: pull_request_target"), "pull_request_target"),
                            (good.replace("echo ok", "./eng x | tee y"), "hides the exit code"), (good.replace("echo ok", "./scripts/none.sh"), "does not exist"), (good.replace("echo ok", "echo ${{ github.event.issue.title }}"), "untrusted text"),
                            (good.replace("run: echo ok", "run: |\n          echo ${{ inputs.objective }}"), "untrusted text")):
            self.assertIn(expect, self.problems(bad))


class Lanes(unittest.TestCase):
    """lanes.sh with a stand-in for ./eng, which says what it was given."""

    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp(prefix="eng-lanes-"))
        self.addCleanup(shutil.rmtree, self.dir, ignore_errors=True)
        write(self.dir, "repo/scripts/eng/lanes.sh", (ROOT / "scripts/eng/lanes.sh").read_text())
        (self.dir / "temp").mkdir()
        write(self.dir, "output", "")
        # No artifact ever arrives, and nobody waits for one.
        for name, text in (("gh", 'echo "$*" >> "$RUNNER_TEMP/asked"\n'), ("sleep", "")):
            write(self.dir, f"bin/{name}", f"#!/bin/sh\n{text}")
            (self.dir / "bin" / name).chmod(0o755)

    def run_lanes(self, action: str, eng: str, **env) -> subprocess.CompletedProcess:
        write(self.dir, "repo/eng", f"#!/usr/bin/env bash\nset -eu\n{eng}")
        (self.dir / "repo/eng").chmod(0o755)
        return subprocess.run(["bash", "scripts/eng/lanes.sh", action], cwd=self.dir / "repo", capture_output=True, text=True, timeout=60,
                              env={"PATH": f"{self.dir / 'bin'}:/usr/bin:/bin", "HOME": str(self.dir), "RUNNER_TEMP": str(self.dir / "temp"), "GITHUB_WORKSPACE": str(self.dir / "repo"),
                                   "GITHUB_OUTPUT": str(self.dir / "output"), "GITHUB_RUN_ID": "7", "GITHUB_REPOSITORY": "o/r", **env})

    def test_a_lane_sees_neither_the_files_nor_the_processes_of_the_other(self):
        """Both run code a model wrote. One that could reach the other could
        change a ticket it was never given."""
        if os.environ.get("ALGORIK_REAL_WORKER") != "1" and not (shutil.which("bwrap") and os.getuid() == 0):
            self.skipTest("bwrap is not installed, or only root could build the wall")
        other = 'other=$((3 - ALGORIK_LANE)); mine="$(dirname "$RUNNER_TEMP")/_lanes/$ALGORIK_LANE"; theirs="$(dirname "$RUNNER_TEMP")/_lanes/$other"\n'
        done = self.run_lanes("work", other + """
            echo "$ALGORIK_LANE" > "$4/base"; echo mine > made; touch "$mine/up"
            # Both are at work before either looks.
            exec 9> "$ALGORIK_TURN.$ALGORIK_LANE"; for i in $(seq 100); do [ -e "$ALGORIK_TURN.$other" ] && break; /usr/bin/sleep 0.05; done
            [ -e "$ALGORIK_TURN.$other" ] && echo "side by side"
            echo "files: $(ls -A "$theirs" "$RUNNER_TEMP/cycle/$other" | grep -vc ':$\\|^$')"
            echo "processes: $(cat /proc/[0-9]*/environ 2>/dev/null | tr '\\0' '\\n' | grep -c "^ALGORIK_LANE=$other")"
            bwrap --dev-bind / / --unshare-pid --proc /proc --die-with-parent -- echo "checks run"
            echo no 2>/dev/null > "$theirs/planted" || true
            echo "user: $(id -u) $(sed -n 's/^NoNewPrivs:\\t//p' /proc/self/status) $SECRET $HOME"
        """, LANES="1 2", SECRET="kept")
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        for lane in "12":
            for line in ("side by side", "files: 0", "processes: 0", "checks run", f"user: {os.getuid()} 1 kept {self.dir}"):
                self.assertIn(f"[lane {lane}] {line}\n", done.stdout)
            self.assertEqual((self.dir / f"temp/cycle/{lane}/base").read_text(), f"{lane}\n")
            self.assertTrue((self.dir / f"_lanes/{lane}/repo/made").is_file(), "premise: each wrote in a repository of its own")
            self.assertFalse((self.dir / f"_lanes/{lane}/planted").exists())
        self.assertFalse((self.dir / "repo/made").exists())
        self.assertEqual((self.dir / "output").read_text(), "done=1 2\n")

    def test_no_lane_starts_before_root_is_gone(self):
        """The walls need root, and the agent must never have it."""
        steps = yaml.safe_load((ROOT / ".github/workflows/algorik-control.yml").read_text())["jobs"]["work"]["steps"]
        self.assertEqual(next(s for s in steps if s.get("id") == "work")["env"]["ALGORIK_GIVE_UP_ROOT"], "1")
        self.assertFalse([s for s in steps if "sudoers" in s.get("run", "")], "given up earlier, it could build no wall")
        if os.getuid():
            self.skipTest("only root can build the wall without sudo")
        for left, says, code in ((1, "started", 0), (0, "this runner still has root", 1)):
            with self.subTest(root_left=not left):
                for old in (self.dir / "_lanes", self.dir / "temp/cycle"):
                    shutil.rmtree(old, ignore_errors=True)
                write(self.dir, "asked", "")
                write(self.dir, "bin/sudo", f'#!/bin/sh\n/usr/bin/sleep 0.2; echo "$*" >> {self.dir}/asked\n[ "$1" != -n ] || exit {left}\n')
                (self.dir / "bin/sudo").chmod(0o755)
                done = self.run_lanes("work", f"grep -q '^-n true' {self.dir}/asked; echo started\n", LANES="1 2", ALGORIK_GIVE_UP_ROOT="1")
                self.assertEqual((done.returncode, says in done.stdout + done.stderr, "started" in done.stdout), (code, True, not code), done.stdout + done.stderr)
                self.assertIn("find /etc/sudoers.d -type f -exec truncate -s 0", (self.dir / "asked").read_text())

    def test_a_lane_that_fails_is_red_and_leaves_the_other_its_turn(self):
        done = self.run_lanes("review", 'mkdir -p "$4/reviewed"; echo "$ALGORIK_LANE" > "$4/reviewed/base"; [ "$ALGORIK_LANE" = 2 ]\n', LANES="1 2")
        self.assertEqual(done.returncode, 1)
        self.assertIn("::error::lane 1 failed in review", done.stdout)
        self.assertEqual((self.dir / "output").read_text(), "done=2\n")
        self.assertEqual([(self.dir / f"temp/reviewed/{n}/base").read_text() for n in "12"], ["1\n", "2\n"], "what a failed review sealed is kept too")

    def test_every_ticket_is_settled_with_its_own_record(self):
        says = 'echo "$ALGORIK_LANE ${4#"$RUNNER_TEMP/"} seal=$ALGORIK_SEAL review=$ALGORIK_REVIEW more=$ALGORIK_MORE_LANES"; [ "$ALGORIK_LANE" = 2 ]\n'
        done = self.run_lanes("publish", says, LANES="1 2", WORKED="2", REVIEW="failure", SEAL_2="abc")
        self.assertEqual(done.returncode, 1, "a lane that could not be published is red")
        self.assertEqual([x for x in done.stdout.splitlines() if "seal=" in x],
                         ["1 handed-over/cycle/1 seal= review= more=1", "2 handed-over/reviewed/2 seal=abc review=failure more="], "lane 1 reached no reviewer, so it pays for none")
        asked = (self.dir / "temp/asked").read_text()
        self.assertTrue("--name reviewed" in asked and "--name cycle" in asked, asked)

    def test_a_name_that_is_no_lane_starts_nothing(self):
        for lanes in ("", "1 ../2", "10", "a"):
            with self.subTest(lanes):
                done = self.run_lanes("publish", "echo started\n", LANES=lanes)
                self.assertEqual((done.returncode, "started" in done.stdout), (2, False))

    def test_heavy_checks_of_two_tickets_take_turns(self):
        path = self.dir / "turn"
        code = "import sys,time; sys.path.insert(0, 'scripts/eng'); from engctl import verify\nwith verify.turn(): print('in', flush=True); time.sleep(0.5); print('out', flush=True)"
        with (self.dir / "log").open("w") as log:
            runs = [subprocess.Popen([sys.executable, "-c", code], cwd=ROOT, stdout=log, env={**os.environ, "ALGORIK_TURN": str(path)}) for _ in range(2)]
            self.assertEqual([r.wait(30) for r in runs], [0, 0])
        self.assertEqual((self.dir / "log").read_text().split(), ["in", "out", "in", "out"])
        held = []
        with mock.patch.object(verify, "turn", lambda real=verify.turn: held.append(1) or real()), mock.patch.object(verify, "run_job", lambda *a, **k: {"outcome": "passed", "seconds": 0, "steps": []}), \
             mock.patch.object(verify, "isolation", lambda: []):
            verify.candidate_checks(self.dir / "logs")(ROOT, ["docs/product/x.md"], HEAD)
            self.assertEqual(len(held), 1, "the policy check alone")
            write(self.dir, "tree/backend/x", "")
            verify.prove(self.dir / "logs")(self.dir / "tree", "cargo --version")
            self.assertEqual(len(held), 2)


if __name__ == "__main__":
    unittest.main()

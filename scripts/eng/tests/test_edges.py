"""Release control, the Project, offload providers, shared state, hosted
hand-off, roles and Spec Kit isolation."""

import base64
import copy
import http.server
import json
import os
import pathlib
import re
import shutil
import subprocess
import threading
import unittest
from unittest import mock

from engctl import cli, continuous, handoff, intake, project, providers, release, scheduler, syncstate, worker
from engctl.core import HERE, ROOT, Blocked, Denied, EngError, Invalid, load_json, matches
from engctl.registry import Registry
from engctl.store import Store
from tests.support import A, B, OWNER, FakeWorker, Lab, make_policy, part, toy, write


class Release(unittest.TestCase):
    def setUp(self):
        self.policy = make_policy()
        self.good = {"sha": "b" * 40, "artifacts": {"toy": "sha256:" + "2" * 64}, "known_good": True}

    def test_the_rehearsal_tells_every_outcome_apart(self):
        r = release.rehearse(self.policy)
        self.assertTrue(r["ok"], [c for c in r["cases"] if not c["ok"]])
        self.assertEqual({c["outcome"] for c in r["cases"]}, {"promoted", "refused", "rolled_back", "needs_person"})

    def test_each_missing_piece_of_evidence_refuses_before_the_adapter_is_touched(self):
        for change in ({"repository_id": 1}, {"ref": "refs/heads/feature"}, {"tested_sha": "c" * 40}, {"checks": {"algorik-verify": "skipped"}}, {"artifacts": {}},
                       {"artifacts": {"toy": "latest"}}, {"observed": {}}, {"schema_change": "irreversible"}):
            adapter = release.Simulated()
            r = release.promote(self.policy, release.sample(self.policy, **change), "dev", adapter, self.good)
            self.assertEqual((r["outcome"], adapter.calls), ("refused", []), change)

    def test_a_rollback_serves_the_previous_digest_and_an_unhealthy_one_calls_a_person(self):
        adapter = release.Simulated(self.good["artifacts"], smoke=False)
        self.assertEqual(release.promote(self.policy, release.sample(self.policy), "dev", adapter, self.good)["outcome"], "rolled_back")
        self.assertEqual(adapter.serving, self.good["artifacts"])
        adapter = release.Simulated(self.good["artifacts"], healthy=False, rollback_healthy=False)
        self.assertEqual(release.promote(self.policy, release.sample(self.policy), "dev", adapter, self.good)["outcome"], "needs_person")

    def test_a_machine_a_stranger_or_an_old_approval_does_not_open_stage(self):
        base = {"environment": "stage", "sha": "a" * 40, "actor": "droderiquesit", "kind": "person"}
        for change in ({"kind": "agent"}, {"actor": "x"}, {"sha": "b" * 40}, {"environment": "dev"}):
            self.assertTrue(release.judge(self.policy, release.sample(self.policy, approvals=[{**base, **change}]), "stage"), change)
        self.assertEqual(release.judge(self.policy, release.sample(self.policy, approvals=[base]), "stage"), [])

    def test_evidence_is_read_from_the_run_and_the_files_not_from_the_manifest(self):
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            folder, sha, rid = pathlib.Path(d), "a" * 40, self.policy.repository["id"]
            write(folder, "qip-api", "binary")
            m = release.manifest([folder / "qip-api"], sha, "refs/heads/main", {"run_id": "7"}, rid)
            write(folder, "manifest.json", json.dumps(m))
            run = {"path": ".github/workflows/algorik-integration.yml", "event": "push", "conclusion": "success", "repository": {"id": rid}, "head_repository": {"id": rid}, "head_sha": sha, "head_branch": "main"}

            class Api:
                repo = "o/r"
                checks = staticmethod(lambda _: {"validate / algorik-verify": "success"})

                def call(self, _):
                    return run

            good = release.gather(self.policy, Api(), folder, 7, None)
            self.assertEqual(release.judge(self.policy, good, "dev"), [])
            for change in ({"event": "workflow_dispatch"}, {"conclusion": "failure"}, {"head_sha": "b" * 40}, {"head_repository": {"id": 1}}, {"path": ".github/workflows/x.yml"}):
                old = dict(run)
                run.update(change)
                with self.assertRaises(Denied, msg=change):
                    release.gather(self.policy, Api(), folder, 7, None)
                run.clear()
                run.update(old)
            write(folder, "qip-api", "swapped")
            self.assertIn("qip-api", release.judge(self.policy, release.gather(self.policy, Api(), folder, 7, None), "dev")[0])

    def test_a_live_adapter_is_refused(self):
        class Live(release.Simulated):
            live = True
        with self.assertRaises(Denied):
            release.promote(self.policy, release.sample(self.policy), "dev", Live(), None)


class Board:
    """GitHub's Projects API, as far as the reconciler uses it."""

    def __init__(self, repo_id, items=0):
        self.repo_id, self.items, self.projects, self.writes, self.n, self.board = repo_id, items, {}, [], 0, {}

    def new(self, **kw):
        self.n += 1
        fields = [{"id": "f0", "databaseId": 1, "name": "Status", "options": [{"id": "1", "name": x} for x in ("Todo", "In Progress", "Done")]}]
        p = {"id": f"P{self.n}", "number": self.n, "title": "Algorik Engineering", "url": f"u/{self.n}", "public": True, "closed": False, "repositories": {"nodes": []},
             "fields": {"nodes": fields}, "views": {"nodes": [{"name": "View 1"}]}, "workflows": {"nodes": [{"name": "Item closed", "enabled": True}]}, "owner": {"login": "droderiquesit"}, **kw}
        self.projects[p["id"]] = p
        return p

    def graphql(self, query, v):
        if query == project.READ:
            return {"user": {"id": "U", "databaseId": 9, "projectsV2": {"pageInfo": {"hasNextPage": False}, "nodes": list(self.projects.values())}}, "repository": {"id": "R", "databaseId": self.repo_id}}
        if query == project.DETAIL:
            return {"node": {**copy.deepcopy(self.projects[v["id"]]), "items": {"totalCount": self.items}}}
        if query == project.ITEMS:
            return {"node": {"items": {"pageInfo": {"hasNextPage": False}, "nodes": list(self.board.values())}}}
        if "w0:" in query:
            # Several cells in one request, each under its own alias.
            p, calls = self.projects[v["p"]], re.findall(r"w(\d+):updateProjectV2ItemFieldValue\(input:\{projectId:\$p,itemId:\$i\1,fieldId:\$f\1,value:\{(\w+):\$v\1\}\}\)", query)
            self.writes.append(f"{len(calls)} cells")
            assert len(calls) == query.count("updateProjectV2ItemFieldValue"), query
            for n, kind in calls:
                item = next(i for i in self.board.values() if i["id"] == v[f"i{n}"])
                f = next(f for f in p["fields"]["nodes"] if f["id"] == v[f"f{n}"])
                value = {"text": v[f"v{n}"]} if kind == "text" else {"name": next(o["name"] for o in f["options"] if o["id"] == v[f"v{n}"])}
                item["fieldValues"]["nodes"].append({"field": {"name": f["name"]}, **value})
            return {}
        self.writes.append(re.search(r"\{(\w+)\(input", query).group(1))
        p = self.projects.get(v.get("p"))
        if "addProjectV2ItemById" in query:
            self.board[v["c"]] = {"id": f"I{v['c']}", "content": {"id": v["c"], "number": v["c"], "repository": {"databaseId": self.repo_id}}, "fieldValues": {"nodes": []}}
            return {"addProjectV2ItemById": {"item": {"id": f"I{v['c']}"}}}
        if "updateProjectV2ItemFieldValue" in query:
            item = next(i for i in self.board.values() if i["id"] == v["i"])
            f = next(f for f in p["fields"]["nodes"] if f["id"] == v["f"])
            values = item["fieldValues"]["nodes"]
            values[:] = [x for x in values if x["field"]["name"] != f["name"]] + [{"field": {"name": f["name"]}, "name": next(o["name"] for o in f["options"] if o["id"] == v["o"])}]
            return {}
        if "createProjectV2(" in query:
            return {"createProjectV2": {"projectV2": {"id": self.new()["id"]}}}
        if "updateProjectV2(" in query:
            p["public"] = False
        elif "linkProjectV2" in query:
            p["repositories"]["nodes"].append({"databaseId": self.repo_id})
        elif "createProjectV2Field" in query:
            nodes = p["fields"]["nodes"]
            nodes.append({"id": f"f{len(nodes)}", "databaseId": 10 + len(nodes), "name": v["n"], "options": [{"id": o["name"], "name": o["name"]} for o in v.get("o", [])]})
        elif "updateProjectV2Field" in query:
            f = next(f for q in self.projects.values() for f in q["fields"]["nodes"] if f["id"] == v["f"])
            f["options"] = [{"id": o["name"], "name": o["name"]} for o in v["o"]]
        return {}

    def rest(self, method, path, body):
        self.writes.append(f"view {body['name']}")
        next(iter(self.projects.values()))["views"]["nodes"].append({"name": body["name"], **body})


class Projects(unittest.TestCase):
    def setUp(self):
        self.policy = make_policy()
        self.rid = self.policy.repository["id"]

    def test_the_first_run_builds_it_and_the_second_changes_nothing(self):
        board = Board(self.rid)
        p = project.Project(board, self.policy)
        self.assertIn("create private project", p.reconcile(False)["actions"][0])
        self.assertEqual(board.writes, [])
        made = p.reconcile(True)["project"]
        self.assertFalse(made["public"])
        spec = load_json(HERE / "project.json")
        self.assertLessEqual({*spec["fields"], *spec["text_fields"]}, set(made["fields"]))
        self.assertLessEqual({v["name"] for v in spec["views"]}, set(made["views"]))
        built = next(iter(board.projects.values()))
        self.assertEqual([o["name"] for o in built["fields"]["nodes"][0]["options"]], spec["fields"]["Status"])
        writes = list(board.writes)
        again = p.reconcile(True)
        self.assertEqual((again["actions"], board.writes, len(board.projects)), ([], writes, 1))
        self.assertIn("Item closed", again["warnings"][0])
        self.assertFalse([w for w in writes if "tem" in w or "ssue" in w], "setup adds no work items")

    def test_a_public_shared_or_ambiguous_project_is_left_alone(self):
        for make in (lambda b: b.new(public=True), lambda b: b.new(public=False, repositories={"nodes": [{"databaseId": 5}]}), lambda b: (b.new(public=False), b.new(public=False))):
            board = Board(self.rid)
            make(board)
            with self.assertRaises((Denied, Blocked)):
                project.Project(board, self.policy).reconcile(True)
            self.assertEqual(board.writes, [])

    def test_options_are_not_replaced_under_existing_items(self):
        board = Board(self.rid, items=3)
        board.new(public=False, repositories={"nodes": [{"databaseId": self.rid}]})
        r = project.Project(board, self.policy).reconcile(True)
        self.assertTrue(any(a.startswith("BLOCKED: add") for a in r["actions"]))
        self.assertNotIn("updateProjectV2Field", board.writes)

    def test_a_repository_that_only_shares_the_name_is_refused(self):
        with self.assertRaises(Denied):
            project.Project(Board(5), self.policy).reconcile(True)


    def test_a_refused_link_or_view_is_reported_and_the_rest_is_still_built(self):
        """A token with only `project` may not link a repository, and a refused
        view once stopped the labels and the work items behind it."""
        board, real = Board(self.rid), Board.graphql

        def graphql(query, v):
            if "linkProjectV2" in query:
                raise EngError("FORBIDDEN")
            return real(board, query, v)

        def rest(method, path, body):
            raise EngError("HTTP 404")
        board.graphql, board.rest = graphql, rest
        r = project.Project(board, self.policy).reconcile(True)
        self.assertLessEqual({"Priority", "Spec ref"}, set(r["project"]["fields"]))
        refused = [w for w in r["warnings"] if w.startswith("not done: ")]
        self.assertEqual(len(refused), 1 + len(load_json(HERE / "project.json")["views"]))
        self.assertIn("FORBIDDEN", refused[0])
        self.assertIn("HTTP 404", refused[1])

    def test_a_view_is_tried_on_the_next_route_only_after_a_404(self):
        """Any other failure may have created the view; a second try would
        make two."""
        documented, login, mine = (f"{o}/projectsV2/1/views" for o in ("users/9", "users/droderiquesit", "user/9"))
        views = load_json(HERE / "project.json")["views"]
        for answers, tried, made in (({documented: "HTTP 404"}, [documented, *[login] * len(views)], len(views)),
                                     ({documented: "HTTP 404", login: "HTTP 404"}, [documented, login, *[mine] * len(views)], len(views)),
                                     ({documented: "HTTP 502"}, [documented] * len(views), 0)):
            board, paths = Board(self.rid), []

            def rest(method, path, body, answers=answers, board=board, paths=paths):
                paths.append(path)
                if path in answers:
                    raise EngError(answers[path])
                Board.rest(board, method, path, body)
            board.rest = rest
            r = project.Project(board, self.policy).reconcile(True)
            self.assertEqual(paths, tried)
            self.assertEqual(len(r["project"]["views"]) - 1, made)
            self.assertEqual(len([w for w in r["warnings"] if w.startswith("not done: ")]), len(views) - made)

    def test_a_refusal_says_what_github_said(self):
        """Every 403 used to read as a missing scope."""
        for said, kind in (("gh: Must have admin rights (HTTP 403)", EngError), ("gh: Bad credentials (HTTP 401)", Blocked),
                           ("gh: Your token has not been granted the required scopes to execute this query.", Blocked)):
            done = subprocess.CompletedProcess([], 1, "", said)
            with mock.patch.object(project.subprocess, "run", return_value=done), self.assertRaises(EngError) as caught:
                project.Transport().rest("POST", "users/9/projectsV2/1/views", {})
            self.assertIs(type(caught.exception), kind)
            self.assertIn(said, str(caught.exception))


class BoardSync(Lab):
    def test_the_board_follows_the_store_and_a_board_edit_moves_no_work(self):
        board = Board(self.policy.repository["id"])
        p = project.Project(board, self.policy)
        p.reconcile(True)
        self.start(self.objective(toy("i417", issue=417, priority=1), toy("u2", [part("two", [f"{B}/**"])])))
        self.assertEqual(project.sync_items(p, self.store, int, False), ["#417: add to the board"])
        self.assertEqual(board.board, {})
        project.sync_items(p, self.store, int, True)

        def shown():
            return {v["field"]["name"]: v["name"] for v in board.board[417]["fieldValues"]["nodes"]}

        self.assertEqual(shown(), {"Status": "Ready", "Priority": "P1 High", "Risk": "Standard", "Automation": "Eligible"})
        self.assertEqual((project.sync_items(p, self.store, int, True), len(board.board)), ([], 1), "a second run writes nothing")
        next(v for v in board.board[417]["fieldValues"]["nodes"] if v["field"]["name"] == "Status")["name"] = "Done"
        self.assertEqual(project.sync_items(p, self.store, int, True), ["#417: Status -> Ready"])
        self.assertEqual(self.unit("i417")["state"], "Ready")

    def test_a_withdrawn_request_is_not_shown_as_ready(self):
        """Ticket #386 was closed and deleted from the plan, and each
        reconcile set its card back to Ready."""
        board = Board(self.policy.repository["id"])
        p = project.Project(board, self.policy)
        p.reconcile(True)
        o = self.objective(toy("i386", issue=386))
        project.sync_items(p, self.store, int, True)

        def shown():
            return {v["field"]["name"]: v["name"] for v in board.board[386]["fieldValues"]["nodes"]}

        self.assertEqual(shown()["Status"], "Ready", "premise")
        intake.withdraw(self.store, self.policy, self.owner, o)
        self.assertEqual(project.sync_items(p, self.store, int, True), ["#386: Status -> Backlog"])
        self.assertEqual((shown()["Status"], shown()["Automation"]), ("Backlog", "Unassigned"))
        self.assertEqual(project.sync_items(p, self.store, int, True), [])


class PlannedIssues(Lab):
    LINE = {"Status": "Specification", "Priority": "P1 High", "Automation": "Paused", "Spec ref": "specs/001 T001", "Blueprint ref": ""}

    def setUp(self):
        super().setUp()
        self.b = Board(self.policy.repository["id"])
        self.p = project.Project(self.b, self.policy)
        self.p.reconcile(True)

    def card(self, number, line=None, author="droderiquesit", labels=("eng:hold",), cells=()):
        body = f"<!-- algorik-work-key=K-{number} -->\n<!-- algorik-board={json.dumps(line or self.LINE) if not isinstance(line, str) else line} -->\n### Purpose"
        self.b.board[number] = {"id": f"I{number}", "fieldValues": {"nodes": [{}] + [{"field": {"name": f}, "name": v} for f, v in cells]}, "content": {
            "id": number, "number": number, "body": body, "author": {"login": author}, "labels": {"nodes": [{"name": x} for x in labels]}, "repository": {"databaseId": self.policy.repository["id"]}}}

    def shown(self, number):
        return project.shown(self.b.board[number])

    def test_a_planned_issue_gets_its_values_once_and_a_persons_edit_stays(self):
        self.card(500)
        self.card(501, cells=[("Status", "Backlog")])
        before = list(self.b.writes)
        self.assertEqual(project.fill_planned(self.p, self.store, False), (["#500: fill Status, Priority, Automation, Spec ref", "#501: fill Priority, Automation, Spec ref"], []))
        self.assertEqual(self.b.writes, before, "a preview writes nothing")
        project.fill_planned(self.p, self.store, True)
        self.assertEqual(self.shown(500), {k: v for k, v in self.LINE.items() if v})
        self.assertEqual(self.shown(501)["Status"], "Backlog")
        self.assertEqual(self.b.writes, before + ["7 cells"])
        self.assertEqual(project.fill_planned(self.p, self.store, True), ([], []), "a second run finds nothing to do")

    def test_more_cells_than_one_request_holds_are_all_written(self):
        for number in range(500, 511):
            self.card(number)
        with mock.patch.object(project.time, "sleep") as slept:
            project.fill_planned(self.p, self.store, True)
        self.assertEqual(self.b.writes[-3:], ["20 cells", "20 cells", "4 cells"])
        self.assertEqual(slept.call_count, 2)
        self.assertEqual({len(self.shown(n)) for n in range(500, 511)}, {4})

    def test_a_strangers_line_or_one_without_the_hold_label_is_ignored(self):
        self.card(500, author="someone-else")
        self.card(501, labels=())
        self.card(502)
        self.assertEqual(project.fill_planned(self.p, self.store, True)[0], ["#502: fill Status, Priority, Automation, Spec ref"])
        self.assertEqual((self.shown(500), self.shown(501)), ({}, {}))

    def test_a_line_that_claims_work_or_names_no_option_fills_nothing_and_is_reported(self):
        self.card(500, {**self.LINE, "Automation": "Eligible"})
        self.card(501, {**self.LINE, "Status": "Shipped"})
        self.card(502, "{broken}")
        self.card(503, {**self.LINE, "Title": "x"})
        self.card(504)
        actions, refused = project.fill_planned(self.p, self.store, True)
        self.assertEqual(actions, ["#504: fill Status, Priority, Automation, Spec ref"])
        self.assertEqual([r.split(":")[0] for r in refused], ["#500", "#501", "#502", "#503"])
        for said, line in zip(("may not set Automation to Eligible", "no Status option 'Shipped'", "not JSON", "unusable Title"), refused, strict=True):
            self.assertIn(said, line)
        self.assertEqual([self.shown(n) for n in range(500, 504)], [{}] * 4)

    def test_an_issue_the_store_tracks_keeps_the_stores_values(self):
        self.start(self.objective(toy("i417", issue=417, priority=1), toy("u2", [part("two", [f"{B}/**"])])))
        self.card(417)
        self.card(500)
        self.assertEqual(project.fill_planned(self.p, self.store, False)[0], ["#500: fill Status, Priority, Automation, Spec ref"])


class Local(http.server.BaseHTTPRequestHandler):
    tags, chat, status, delay = [], {}, 200, 0

    def _send(self, body):
        self.server.seen.append(self.path)
        if self.status == 302:
            self.send_response(302)
            self.send_header("Location", "http://example.com/")
            self.end_headers()
            return
        if self.delay:
            threading.Event().wait(self.delay)
        self.send_response(self.status)
        self.end_headers()
        try:
            self.wfile.write(json.dumps(body).encode())
        except OSError:
            pass

    def do_GET(self):
        self._send({"models": self.tags, "data": self.tags})

    def do_POST(self):
        self.rfile.read(int(self.headers["Content-Length"]))
        self._send(self.chat)

    def log_message(self, *_):
        pass


class Offload(unittest.TestCase):
    def server(self, **kw):
        handler = type("H", (Local,), kw)
        s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
        s.seen = []
        threading.Thread(target=s.serve_forever, daemon=True).start()
        self.addCleanup(s.server_close)
        self.addCleanup(s.shutdown)
        return s, f"http://127.0.0.1:{s.server_port}"

    def ollama(self, digest="d1", timeout=5, **kw):
        base = {"tags": [{"name": "m:1", "digest": "d1"}], "chat": {"model": "m:1", "message": {"content": '{"kind": "flaky"}'}}}
        s, url = self.server(**{**base, **kw})
        return s, providers.Ollama(url, "m:1", digest, timeout)

    def test_a_qualified_local_model_answers_in_its_schema(self):
        _, o = self.ollama()
        self.assertEqual(o.invoke("classify", ["kind"])["answer"], {"kind": "flaky"})

    def test_local_refusals(self):
        call = {"model": "m:1", "message": {"content": '{"kind": 1}'}}
        for name, kw, expect in (("unknown digest", {"digest": "other"}, Denied), ("cloud behind loopback", {"tags": [{"name": "m:1", "digest": "d1", "remote_host": "https://x"}]}, Denied),
                                 ("renamed", {"tags": [{"name": "m:2", "digest": "d1"}]}, Blocked), ("another model answers", {"chat": {**call, "model": "z"}}, Denied),
                                 ("tool request", {"chat": {"model": "m:1", "message": {"content": "", "tool_calls": [{"function": {"name": "sh"}}]}}}, Denied),
                                 ("not the schema", {"chat": {"model": "m:1", "message": {"content": '{"kind": 1, "run": "rm"}'}}}, Invalid),
                                 ("slow", {"delay": 1, "timeout": 0.2}, Blocked), ("redirect", {"status": 302}, Denied), ("rate limit", {"status": 429}, Blocked)):
            with self.subTest(name), self.assertRaises(expect):
                self.ollama(**kw)[1].invoke("x", ["kind"])
        with self.assertRaises(Blocked):
            providers.Ollama("http://127.0.0.1:9", "m:1", "d1").discover()
        for url in ("http://example.com:11434", "http://10.0.0.5:11434", "https://127.0.0.1", "http://localhost.evil.example"):
            with self.assertRaises(Denied, msg=url):
                providers.Ollama(url)

    def free(self, price="0", used="v/m:free", cost=0, **kw):
        s, url = self.server(tags=[{"id": "v/m:free", "pricing": {"prompt": price, "completion": "0"}}], chat={"model": used, "usage": {"cost": cost}, "choices": [{"message": {"content": '{"k": 1}'}}]}, **kw)
        return s, providers.OpenRouterFree("v/m:free", "test-key", url, enabled=True)

    def test_the_free_route_refuses_any_price_any_other_model_and_any_private_text(self):
        self.assertEqual(self.free()[1].invoke("toy", ["k"], "synthetic")["answer"], {"k": 1})
        for name, kw in (("priced", {"price": "0.01"}), ("paid fallback", {"used": "v/m", "cost": 0.2}), ("another model", {"used": "w/x"}), ("unreadable price", {"price": "?"})):
            with self.subTest(name), self.assertRaises(Denied):
                self.free(**kw)[1].invoke("toy", ["k"], "synthetic")
        for text, kind in (("toy", "private"), ("fix qip-core please", "synthetic"), ("sk-ant-abc", "synthetic")):
            s, p = self.free()
            with self.assertRaises(Denied):
                p.invoke(text, ["k"], kind)
            self.assertEqual(s.seen, [], "nothing left the machine")
        with self.assertRaises(Denied):
            providers.OpenRouterFree("v/m:free", "k").invoke("toy", ["k"], "synthetic")

    def test_freebuff_has_no_automatic_route(self):
        with self.assertRaisesRegex(Denied, "a person present"):
            providers.Freebuff().invoke("x")
        with self.assertRaises(Denied):
            Registry(ROOT).route("attended-export", "synthetic")


class Shared(Lab):
    def ref(self, git=None, name=syncstate.STATE):
        return syncstate.StateRef(git or self.git, "origin", name)

    def test_of_two_machines_writing_from_one_reading_the_second_is_refused(self):
        first, second = self.ref(), self.ref(self.clone("other"))
        first.read(), second.read()
        first.write(self.store.export(), "one")
        with self.assertRaises(Blocked):
            second.write(self.store.export(), "two")
        self.assertIsNotNone(second.read())
        self.store.set_control("automation", "draining", OWNER)
        second.write(self.store.export(), "two")
        with self.assertRaises(Blocked):
            first.write(self.store.export(), "stale")

    def test_the_state_survives_the_machine(self):
        o = self.objective(toy())
        self.start(o)
        syncstate.push(self.store, self.ref(), "x")
        other = Store(self.dir / "s2.db", self.clock)
        self.addCleanup(other.close)
        self.assertTrue(syncstate.pull(other, self.ref(self.clone("other"))))
        self.assertEqual(other.export(), self.store.export())

    def test_a_snapshot_with_a_credential_is_not_published(self):
        with self.assertRaises(Denied):
            self.ref().write('{"x": "sk-ant-abc"}', "x")
        self.assertNotIn(syncstate.STATE, self.remote_refs())

    def test_an_unreadable_stop_switch_is_a_stop(self):
        self.assertIsNone(syncstate.remote_control(self.git, "origin"))
        syncstate.set_remote_control(self.git, "origin", "stopped", "o", 1.0)
        self.assertEqual(syncstate.remote_control(self.clone("other"), "origin"), "stopped")
        self.assertEqual(syncstate.remote_control(self.git, str(self.dir / "gone")), "stopped")


class Hosted(Lab):
    """Two jobs, two machines: one runs the model and cannot write."""

    def setUp(self):
        super().setUp()
        self.start(self.objective(toy()))
        self.trusted = self.store.export()
        self.job1 = Store(self.dir / "job1.db", self.clock)
        self.addCleanup(self.job1.close)
        self.job1.load(self.trusted)
        self.git1 = self.clone("job1")

    def work(self):
        with mock.patch.dict(os.environ, {"ALGORIK_ENG_HOST": "job1"}):
            before = self.remote_refs()
            self.engine(store=self.job1, git=self.git1, root=self.dir / "wt1", publishing=False).run()
            self.assertEqual(self.remote_refs(), before, "the first job wrote nothing")
            return handoff.pack(self.git1, self.job1, self.dir / "cycle")

    def test_the_second_job_publishes_what_the_first_produced(self):
        self.work()
        handoff.merge_spend(self.store, self.dir / "cycle")
        with mock.patch.dict(os.environ, {"ALGORIK_ENG_HOST": "job2"}):
            refs = handoff.accept(self.store, self.policy, self.git, self.dir / "cycle")
            self.assertEqual(len(refs), 1)
            calls = len(self.worker.calls)
            report = self.engine().publish_ready()
        u = self.unit("u1")
        self.assertEqual((u["state"], u["pr"], len(self.worker.calls)), ("Validation", 100, calls), report)
        self.assertEqual(self.remote_refs()[refs[0]], u["head_oid"])

    def test_unfinished_work_survives_the_runner(self):
        """The first runner integrates one of two parts and dies; the second
        runner starts from an empty disk and does only the other part."""
        o = self.objective(toy("u2", [part("a", [f"{A}/two/**"]), part("b", [f"{B}/two/**"], depends=["a"])]))
        self.start(o)
        self.job1.load(self.store.export())

        def out_of_time(packet, root, cancelled):
            self.clock.advance(1)
            self.job1.set_control("automation", "paused", "t")
            while not cancelled():
                pass

        self.worker.on("b", out_of_time)
        with mock.patch.dict(os.environ, {"ALGORIK_ENG_HOST": "job1"}):
            self.engine(store=self.job1, git=self.git1, root=self.dir / "wt1", publishing=False).run(o)
        self.job1.set_control("automation", "running", "droderiquesit")
        with self.job1.tx() as db:
            db.execute("update controls set version=?, actor=?, at=? where key='automation'", tuple(self.store.one("select version, actor, at from controls where key='automation'").values()))
        self.assertEqual(self.job1.one("select state from units where id='u2'")["state"], "Ready")
        handoff.pack(self.git1, self.job1, self.dir / "cycle")
        with mock.patch.dict(os.environ, {"ALGORIK_ENG_HOST": "job2"}):
            handoff.accept(self.store, self.policy, self.git, self.dir / "cycle")
            self.engine().publish_ready()
        self.assertFalse([r for r in self.remote_refs() if r.startswith("refs/heads/ai/feat/u2")], "unreviewed work is no branch")
        self.assertTrue([r for r in self.remote_refs() if r.startswith("refs/algorik/wip/")])
        self.worker.on("b", lambda p, r, c: write(r, f"{B}/two/b.txt", "b"))
        ran = len(self.worker.calls)
        with mock.patch.dict(os.environ, {"ALGORIK_ENG_HOST": "job3"}):
            self.engine(git=self.clone("job3"), root=self.dir / "wt3").run(o)
        self.assertEqual([c["part_id"] for c in self.worker.calls[ran:]], ["b", "reviewer"])
        self.assertEqual(self.unit("u2")["state"], "Validation", self.unit("u2")["blocker"])

    def test_rejected_work_is_kept_without_what_it_built(self):
        """Every kept worktree held a whole build, and the machine was full
        before the finished commits could be handed over."""
        def builds(packet, root, cancelled):
            write(root, "backend/target/debug/big", "x")
            write(root, "elsewhere.txt", "x")
        self.worker.on("one", builds)
        write(self.git1.path, ".git/info/exclude", "backend/target/\n")
        self.work()
        kept = [p for p in (self.dir / "wt1").iterdir() if (p / "elsewhere.txt").exists()]
        self.assertTrue(kept, "premise: a person can still look at it")
        self.assertFalse([p for p in kept if (p / "backend/target").exists()])
        outside = self.dir / "elsewhere"
        write(outside, "backend/target/x", "x")
        self.engine(store=self.job1, git=self.git1, root=self.dir / "wt1").branches.drop_builds(outside)
        self.assertTrue((outside / "backend/target/x").exists(), "only under its own root")

    def test_a_forged_snapshot_is_refused_and_the_trusted_state_kept(self):
        self.work()
        good = (self.dir / "cycle/state.json").read_text()
        forgeries = {
            "a control": ("insert into controls values('cleanup','owned-merged-only','x',1,1) on conflict(key) do update set value='disabled'",),
            "a wider scope": ("update parts set paths='[\"infrastructure/**\"]'",),
            "a merge": ("insert into transitions(unit_id,src,dst,actor,evidence,idem,at) values('u1','Validation','Done','integrator','{}','forged',1)",),
            "a pull request": ("update registry set pr=1",),
            "a branch outside the namespace": ("update registry set ref='refs/heads/main'",),
            "erased spend": ("delete from ledger",),
            "edited history": ("update transitions set actor='someone'",),
            "a write that never happened": ("insert into journal values('i','push','t','{}','done',null,1)",),
        }
        spent = self.store
        with spent.tx() as db:
            db.execute("insert into ledger values('l',null,null,null,null,null,null,'claude','m',99999,0,0,0,null,1,null,1)")
        base = json.loads(good)
        for name, statements in forgeries.items():
            with self.subTest(name):
                s = Store(self.dir / f"f-{len(name)}.db", self.clock)
                s.load(json.dumps(base))
                if name != "erased spend":
                    with s.tx() as db:
                        db.execute("insert into ledger values('l',null,null,null,null,null,null,'claude','m',99999,0,0,0,null,1,null,1)")
                with s.tx() as db:
                    for sql in statements:
                        db.execute(sql)
                (self.dir / "cycle/state.json").write_text(s.export())
                s.close()
                before = self.store.export()
                with self.assertRaises(Denied):
                    handoff.accept(self.store, self.policy, self.git, self.dir / "cycle")
                self.assertEqual(self.store.export(), before)

    def reforge(self, *statements):
        with self.job1.tx() as db:
            for sql in statements:
                db.execute(*sql if isinstance(sql, tuple) else (sql,))
        (self.dir / "cycle/state.json").write_text(self.job1.export())

    def refused(self, why: str):
        before, refs = self.store.export(), self.remote_refs()
        with self.assertRaisesRegex(Denied, why):
            handoff.accept(self.store, self.policy, self.git, self.dir / "cycle")
        self.assertEqual((self.store.export(), self.remote_refs()), (before, refs))

    def test_only_the_columns_a_cycle_changes_are_taken_from_it(self):
        self.work()
        good = json.loads((self.dir / "cycle/state.json").read_text())
        elsewhere = self.git.out("commit-tree", "origin/main^{tree}", "-m", "a commit this clone has and nobody merged")
        forgeries = {
            "a second cycle": ("changed objectives", "update objectives set mode='until-complete', status='active', title='x'"),
            "a new acceptance list": ("changed units", "update units set acceptance='[]'"),
            "a forgotten attempt": ("undid recorded work", "update units set attempts=-1"),
            "a finished unit": ("marked Done", "update units set state='Done'"),
            "a pull request of its choice": ("its pull request changed", "update units set pr=381"),
            "a pull request on an unchanged head": ("its pull request changed", "update units set pr=381, head_oid=null"),
            "a base nobody has": ("not on the integration branch", "update registry set base_oid=(select head_oid from units)"),
            "a base nobody merged": ("not on the integration branch", ("update registry set base_oid=?", (elsewhere,))),
            "a review of another commit": ("different commits", "update registry set reviewed_oid=base_oid"),
            "a dropped branch": ("does not name", "delete from registry"),
            "a second repository": ("not a branch of a known unit", "update registry set repository_id=1"),
        }
        for name, (why, sql) in forgeries.items():
            with self.subTest(name):
                self.job1.load(json.dumps(good))
                self.reforge(sql)
                self.refused(why)
        self.job1.load(json.dumps(good))
        self.reforge("update units set updated_at=updated_at" if "updated_at" in self.unit("u1") else "update units set state=state")
        self.assertEqual(len(handoff.accept(self.store, self.policy, self.git, self.dir / "cycle")), 1, "the honest snapshot still passes")

    def test_commits_are_judged_by_the_job_that_may_write(self):
        self.work()
        good = json.loads((self.dir / "cycle/state.json").read_text())
        ref = self.job1.one("select ref from registry")["ref"]
        g = self.git1.at(self.job1.one("select worktree w from registry")["w"])
        clean = g.out("rev-parse", "HEAD")
        engine, person = [], ["--author=Someone <s@example.com>"]
        trailer = "x\n\nCo-Authored-By: Claude <noreply@anthropic.com>"

        def link():
            (g.path / A / "link").symlink_to("/etc/passwd")

        def undone():
            write(g.path, ".github/workflows/x.yml", "x")
            g.run("add", "-A")
            g.run("commit", "-qm", trailer)
            (g.path / ".github/workflows/x.yml").unlink()

        cases = {
            "another path": ("outside its scope", lambda: write(g.path, ".github/workflows/x.yml", "x"), engine, trailer),
            "a path added and removed again": ("outside its scope", undone, engine, trailer),
            "a symlink": ("symlink", link, engine, trailer),
            "a credential": ("credential", lambda: write(g.path, f"{A}/k.txt", "ghs_" + "a1B2" * 9), engine, trailer),
            "a person's name": ("not marked as the engine", lambda: write(g.path, f"{A}/k.txt", "x"), person, trailer),
            "no trailer": ("hides that an agent wrote it", lambda: write(g.path, f"{A}/k.txt", "x"), engine, "x"),
        }
        for name, (why, change, who, message) in cases.items():
            with self.subTest(name):
                self.job1.load(json.dumps(good))
                g.run("reset", "-q", "--hard", clean)
                change()
                g.run("add", "-A")
                g.run("commit", *who, "-qm", message)
                head = g.out("rev-parse", "HEAD")
                self.git1.run("bundle", "create", str(self.dir / "cycle/commits.bundle"), ref, "--not", "--remotes")
                (self.dir / "cycle/state.json").write_text(json.dumps(good))
                self.refused("does not name")
                self.reforge(("update units set head_oid=?", (head,)), ("update registry set expected_oid=?, reviewed_oid=null", (head,)))
                self.refused(why)

    def test_a_result_is_not_laid_over_newer_state_but_its_spend_counts(self):
        with mock.patch.dict(os.environ, {"ALGORIK_ENG_HOST": "job1"}):
            self.engine(store=self.job1, git=self.git1, root=self.dir / "wt1", publishing=False).run()
        handoff.pack(self.git1, self.job1, self.dir / "cycle", "a" * 40)
        used = self.job1.one("select count(*) c from ledger")["c"]
        self.assertGreater(used, 0)
        self.assertEqual(handoff.merge_spend(self.store, self.dir / "cycle"), used)
        self.assertEqual(handoff.merge_spend(self.store, self.dir / "cycle"), 0, "counted once")
        with self.assertRaisesRegex(Blocked, "moved while this cycle ran"):
            handoff.accept(self.store, self.policy, self.git, self.dir / "cycle", "b" * 40)
        self.assertEqual(self.store.one("select count(*) c from ledger")["c"], used)
        self.assertEqual(len(handoff.accept(self.store, self.policy, self.git, self.dir / "cycle", "a" * 40)), 1)

    def test_a_refused_cycle_pauses_automation(self):
        self.policy.limits["refused_cycles_a_day"] = 1
        continuous.take_ticket(self.store, cli._owner(), "u1")
        self.work()
        self.reforge("update units set state='Done'")
        shared = []
        session = mock.Mock(store=self.store, policy=self.policy, git=self.git, engine=lambda **kw: self.engine(), share=shared.append)
        session.ref.seen = None
        with self.assertRaisesRegex(Denied, "its ticket is put aside and automation is paused"):
            cli.cmd_cycle(mock.Mock(action="publish", folder=str(self.dir / "cycle")), session)
        self.assertEqual(self.store.control("automation"), "paused")
        self.assertEqual(shared, ["cycle spend", "refused cycle", "cycle settled"])

    def test_a_lost_machine_is_charged_and_its_ticket_goes_again_without_a_pause(self):
        """Three machines died on full disks and the engine stopped for a
        person, as it must for three forged results."""
        self.policy.limits["refused_cycles_a_day"] = 1
        session = mock.Mock(store=self.store, policy=self.policy, git=self.git, engine=lambda **kw: self.engine())
        session.ref.seen = None
        for wait in (600, 86_400):
            continuous.take_ticket(self.store, cli._owner(), "u1")
            with self.store.tx() as db:
                db.execute("delete from ledger")
            with self.assertRaisesRegex(EngError, "its machine was lost"):
                cli.cmd_cycle(mock.Mock(action="publish", folder=str(self.dir / "nothing")), session)
            self.assertEqual(self.store.control("automation"), "running")
            self.assertEqual(self.store.one("select sum(input) t from ledger")["t"], self.policy.limits["cycle_tokens"])
            unit = self.store.one("select * from units where id='u1'")
            self.assertEqual((unit["state"], unit["wake_at"] - self.clock.now()), ("Blocked", wait))
            self.clock.advance(wait)
            scheduler.reconcile_blocks(self.store)
            self.assertEqual(self.store.one("select state from units where id='u1'")["state"], "Ready")

    def test_a_cycle_ends_and_hands_over_before_its_disk_is_full(self):
        from engctl import branches
        idle, asked = self.dir / "wt1/idle", []
        def disk(path):
            asked.append(path)
            return mock.Mock(free=branches.LEAST_FREE - (idle / "backend/target").exists() - self.full)
        for self.full in (0, 1):
            with self.subTest(full=self.full), mock.patch.object(branches.shutil, "disk_usage", disk):
                write(idle, "backend/target/x", "x")
                with mock.patch.dict(os.environ, {"ALGORIK_ENG_HOST": "job1"}):
                    report = self.engine(store=self.job1, git=self.git1, root=self.dir / "wt1", publishing=False).run()
                self.assertFalse((idle / "backend/target").exists(), "an idle build goes first")
                self.assertEqual("disk is nearly full" in report["ended"], bool(self.full), report)
        self.assertTrue(asked)

    def test_an_unreadable_result_is_charged_in_full_and_pauses(self):
        """Any other ending would let the schedule pay for the same crash."""
        self.policy.limits["refused_cycles_a_day"] = 1
        self.work()
        good = json.loads((self.dir / "cycle/state.json").read_text())
        huge = copy.deepcopy(good)
        huge["tables"]["ledger"][0]["input"] = 2 ** 70
        negative = copy.deepcopy(good)
        negative["tables"]["ledger"][0]["input"] = -5
        for name, text in {"huge": json.dumps(huge), "negative": json.dumps(negative), "nested": "[" * 200_000}.items():
            with self.subTest(name):
                self.store.set_control("automation", "running", OWNER)
                continuous.take_ticket(self.store, cli._owner(), "u1")
                with self.store.tx() as db:
                    db.execute("delete from ledger")
                path = self.dir / "cycle/state.json"
                path.write_text(text)
                session = mock.Mock(store=self.store, policy=self.policy, git=self.git, engine=lambda **kw: self.engine())
                session.ref.seen = None
                with self.assertRaisesRegex(Denied, "its ticket is put aside and automation is paused"):
                    cli.cmd_cycle(mock.Mock(action="publish", folder=str(self.dir / "cycle")), session)
                self.assertEqual(self.store.control("automation"), "paused")
                self.assertEqual(self.store.one("select sum(input) t from ledger")["t"], self.policy.limits["cycle_tokens"])

    def test_saving_an_unchanged_state_moves_nothing(self):
        """A reconcile that found nothing must not outdate a running cycle."""
        ref = syncstate.StateRef(self.git, "origin")
        ref.read()
        first = syncstate.push(self.store, ref, "one")
        self.assertEqual(syncstate.push(self.store, ref, "two"), first)
        self.store.set_control("automation", "paused", OWNER)
        self.assertNotEqual(syncstate.push(self.store, ref, "three"), first)

    def test_a_cycle_that_holds_its_own_token_is_not_handed_over(self):
        self.work()
        token = "tok-" + "".join(chr(97 + i * 7 % 26) for i in range(40))
        raw = token.encode()
        for name, text in {"raw": token, "hex": raw.hex(), "reversed": token[::-1], "base64": base64.b64encode(b"x" + raw + b"yy").decode()}.items():
            with self.subTest(name), mock.patch.dict(os.environ, {"CLAUDE_CODE_OAUTH_TOKEN": token}):
                shutil.rmtree(self.dir / "cycle")
                self.reforge_note(text)
                with self.assertRaisesRegex(Denied, "Rotate it") as caught:
                    handoff.pack(self.git1, self.job1, self.dir / "cycle")
                self.assertNotIn(token, str(caught.exception))
                self.assertFalse((self.dir / "cycle/state.json").exists())

    def reforge_note(self, text: str):
        with self.job1.tx() as db:
            db.execute("update units set next_action=?", (text,))

    def test_starting_a_cycle_by_hand_needs_a_trusted_person(self):
        session = mock.Mock(store=self.store, policy=self.policy, shared=False, actor=lambda: intake.Actor("someone", "actions"))
        # Both places are set in full: CI runs this as a trusted person's run,
        # and that person would be let through.
        hosted = {"GITHUB_ACTIONS": "true", "GITHUB_RUN_ID": "1", "GITHUB_EVENT_NAME": "workflow_dispatch", "GITHUB_ACTOR": "someone", "GITHUB_TRIGGERING_ACTOR": "someone"}
        for where in (hosted, dict.fromkeys(hosted, "")):
            with self.subTest(hosted=where is hosted), mock.patch.dict(os.environ, where), self.assertRaisesRegex(Denied, "someone may not"):
                cli.cmd_cycle(mock.Mock(action="due"), session)


class Recovery(Lab):
    """Each of these left a unit where nothing would pick it up again."""

    def test_a_lease_that_lapsed_under_its_own_controller_is_requeued(self):
        self.start(self.objective(toy()))
        e = self.engine()
        e.held["u1"] = scheduler.claim_unit(self.store, self.policy, "u1", e.cycle_id)
        self.clock.advance(self.policy.limits["lease_seconds"] + 1)
        e._checkpoint("u1")
        self.assertEqual((self.unit("u1")["state"], e.held), ("In Progress", {}))
        self.assertEqual(scheduler.expire(self.store, self.policy), ["u1"])
        self.assertEqual(self.unit("u1")["state"], "Ready")

    def test_a_unit_stopped_in_review_is_due_and_drains(self):
        self.start(self.objective(toy()))
        self.worker.on("reviewer", lambda *a: self.clock.advance(self.policy.limits["cycle_minutes"] * 60 + 1), lambda *a: None)
        self.engine(publishing=False).run()
        self.assertEqual(self.unit("u1")["state"], "Review")
        self.assertEqual(scheduler.eligible(self.store), [])
        self.assertEqual([u["id"] for u in scheduler.waiting(self.store)], ["u1"])
        self.store.set_control("automation", "draining", OWNER)
        self.engine().run()
        self.assertEqual((self.unit("u1")["state"], self.unit("u1")["pr"]), ("Validation", 100), self.unit("u1")["blocker"])

    def test_draining_starts_nothing_new(self):
        self.start(self.objective(toy()))
        self.store.set_control("automation", "draining", OWNER)
        self.assertEqual(scheduler.waiting(self.store), [])
        with self.assertRaises(Denied):
            scheduler.claim_unit(self.store, self.policy, "u1", "x")

    def test_one_broken_unit_does_not_end_the_cycle_for_the_others(self):
        def verify(worktree, changed, head):
            if any(p.startswith(A) for p in changed):
                raise Invalid("no test harness")
            return {"ok": True, "failures": [], "evidence": "x", "skipped": []}

        self.start(self.objective(toy(), toy("u2", [part("one", [f"{B}/**"])])))
        self.engine(verify=verify).run()
        self.assertEqual((self.unit("u1")["state"], self.unit("u2")["state"]), ("Blocked", "Validation"))

    def test_a_worktree_that_cannot_be_made_gives_its_budget_back(self):
        self.start(self.objective(toy()))
        e = self.engine()
        with mock.patch.object(e.branches, "child", side_effect=EngError("disk full")):
            e.run()
        rows = self.store.all("select status from reservations")
        self.assertTrue(rows, "it did reserve")
        self.assertEqual({r["status"] for r in rows}, {"released"})

    def test_a_push_whose_record_was_lost_is_recognised_by_the_reviewed_commit(self):
        self.start(self.objective(toy()))
        self.engine(publishing=False).run()
        kept, head = self.store.export(), self.unit("u1")["head_oid"]
        self.engine().publish_ready()
        self.assertEqual(self.unit("u1")["pr"], 100)
        self.store.load(kept)
        self.engine().publish_ready()
        self.assertEqual((self.unit("u1")["state"], self.unit("u1")["pr"], self.github.opened), ("Validation", 100, 1), self.unit("u1")["blocker"])
        self.assertIn(head, self.remote_refs().values())

    def test_checks_that_never_started_are_asked_for_again(self):
        self.start(self.objective(toy()))
        with mock.patch.object(self.github, "dispatch", side_effect=EngError("HTTP 500")):
            self.engine().run()
        self.assertEqual((self.unit("u1")["state"], self.unit("u1")["pr"], self.github.dispatched), ("Validation", 100, []))
        self.engine().follow_up()
        self.assertEqual(len(self.github.dispatched), 1)

    def test_a_policy_that_would_pay_is_refused(self):
        with self.assertRaisesRegex(Invalid, "incremental_api_usd"):
            make_policy(incremental_api_usd=5)


# Per critical role: a task it takes, a near miss that belongs elsewhere, and
# an operation it is refused.
ROLES = {
    "implementer-backend": ("backend/crates/libs/qip-core/src/x.rs", "implementer-frontend", ".github/workflows/x.yml"),
    "implementer-frontend": ("frontend/portal/src/x.tsx", "implementer-backend", "frontend/CLAUDE.md"),
    "implementer-platform": ("infrastructure/terraform/main.tf", "implementer-backend", "infrastructure/environments/prod/terraform.tfvars"),
    "implementer-docs": ("docs/operations/x.md", "implementer-frontend", "docs/adr/0999-x.md"),
    "tester": ("backend/crates/libs/qip-core/tests/x.rs", "implementer-docs", "backend/crates/tests/qip-acceptance/tests/paper_boundary.rs"),
    "requirements": ("docs/product/x.md", "implementer-platform", "scripts/eng/policy.json"),
}


class Roles(unittest.TestCase):
    def setUp(self):
        self.registry, self.policy = Registry(ROOT), make_policy()

    def test_each_writer_takes_its_own_task_and_neither_the_near_miss_nor_the_protected_path(self):
        for name, (own, other, protected) in ROLES.items():
            with self.subTest(name):
                worker.check_paths(self.policy, self.registry, name, [own], [own])
                with self.assertRaises(Denied):
                    worker.check_paths(self.policy, self.registry, other, [own], [own])
                with self.assertRaisesRegex(Denied, "protected"):
                    worker.check_paths(self.policy, self.registry, name, [protected], [protected])

    def test_every_function_resolves_and_a_missing_or_user_only_skill_is_a_failure(self):
        self.assertEqual([p for r in self.registry.report() for p in r["problems"]], [])
        broken = copy.deepcopy(load_json(HERE / "registry.json"))
        broken["functions"]["reviewer"]["skills"] = ["does-not-exist"]
        self.assertEqual(Registry(ROOT, broken).resolve("reviewer")["problems"], ["skill does-not-exist is missing"])
        broken["functions"]["reviewer"].update(skills=[], writes=True)
        self.assertIn("may edit nothing", Registry(ROOT, broken).resolve("reviewer")["problems"][0])

    def packet(self, function):
        f = self.registry.resolve(function)
        return {"function": function, "model_route": f["route"], "skill_ids": [s["name"] for s in f["skills"]], "permitted_tools": worker.WRITE_TOOLS if f["writes"] else worker.READ_TOOLS, "turn_cap": 5, "cost_cap": 0}

    def test_the_session_a_role_gets_names_its_model_and_holds_no_wider_tool(self):
        w = worker.ClaudeWorker(self.registry, self.policy, pathlib.Path("/nonexistent"))
        for name in (*ROLES, "reviewer", "security-reviewer"):
            c = w.command(self.packet(name), worker.RESULT_SCHEMA)
            allowed = c[c.index("--allowedTools") + 1]
            self.assertEqual(c[c.index("--model") + 1], self.registry.models["routes"][self.registry.functions[name]["route"]]["model"])
            for refused in ("git push", "gh ", "gcloud", "terraform apply", "WebFetch", "./eng"):
                self.assertNotIn(refused, allowed)
                self.assertIn(refused, c[c.index("--disallowedTools") + 1])
            self.assertNotIn("bypassPermissions", c)
            self.assertNotIn("--dangerously-skip-permissions", c)
            if name in ("reviewer", "security-reviewer"):
                self.assertNotIn("Edit", c[c.index("--tools") + 1])
            self.assertIn(self.registry.resolve(name)["agent"]["path"].read_text().split("\n---\n", 1)[-1][:200], c[-1] if c[-2] == "--append-system-prompt" else " ".join(c))

    def test_unqualified_disabled_and_private_routes_are_refused(self):
        with self.assertRaisesRegex(Blocked, "no qualification"):
            self.registry.route("standard", "private")
        for name, data in (("openrouter-glm", "private"), ("huggingface-qwen", "private"), ("attended-export", "public")):
            with self.assertRaises(Denied):
                self.registry.route(name, data, attended=True, require_qualified=False)

    def test_a_worker_sees_no_credential_but_its_own(self):
        secrets = {"GH_TOKEN": "a", "GITHUB_TOKEN": "b", "ALGORIK_PROJECT_TOKEN": "c", "ANTHROPIC_API_KEY": "d", "CLAUDE_CODE_OAUTH_TOKEN": "e", "ACTIONS_ID_TOKEN_REQUEST_TOKEN": "f", "SOMETHING_NEW": "g"}
        with mock.patch.dict(os.environ, secrets):
            env = worker.worker_env(pathlib.Path("/h"))
            self.assertEqual(set(secrets) & set(env), {"CLAUDE_CODE_OAUTH_TOKEN"})
            from engctl.verify import scrubbed
            self.assertEqual(set(secrets) & set(scrubbed(pathlib.Path("/h"))), set())


class Headless(Lab):
    """ClaudeWorker against a program that speaks the CLI's stream format."""

    def fake(self, body: str) -> worker.ClaudeWorker:
        f = self.dir / "fake-claude"
        f.write_text(f"#!/usr/bin/env python3\nimport json,os,sys,time\npacket=json.loads(sys.stdin.read())\n{body}\n")
        f.chmod(0o755)
        return worker.ClaudeWorker(self.registry, self.policy, self.dir / "homes", str(f))

    def packet(self, **kw):
        self.start(self.objective(toy()))
        e = self.engine()
        e.held["u1"] = 1
        u = {**self.unit("u1")}
        p = e._packet(u, "implementer-backend", scheduler.unit_parts(self.store, "u1")[0], self.git.out("rev-parse", "HEAD"), self.git.path, {"name": "standard"}, 40_000, "x", "y", [])
        return {**p, **kw}

    def test_result_model_and_limit_events_are_read_from_the_stream(self):
        w = self.fake('''
print(json.dumps({"type":"system","subtype":"init","model":"m"}))
print("not json")
print(json.dumps({"type":"rate_limit_event","rate_limit_info":{"status":"allowed","utilization":0.4,"rateLimitType":"five_hour"}}))
print(json.dumps({"type":"result","is_error":False,"structured_output":{"role":os.environ["ALGORIK_ENG_ROLE"],"spec":os.environ["SPECIFY_FEATURE_DIRECTORY"],"gh":os.environ.get("GH_TOKEN")}}))''')
        with mock.patch.dict(os.environ, {"CLAUDE_CODE_OAUTH_TOKEN": "x", "GH_TOKEN": "leak"}):
            r = w.run(self.packet(), worker.RESULT_SCHEMA)
        self.assertEqual((r["ended"], r["model"], len(r["limits"])), ("exit", "m", 1))
        self.assertEqual(r["output"], {"role": "worker", "spec": "docs/product/specs/u1", "gh": None})

    def test_token_time_and_stop_limits_end_the_process(self):
        w = self.fake('''
for i in range(200):
    print(json.dumps({"type":"assistant","message":{"id":f"m{i}","usage":{"input_tokens":9000,"output_tokens":1000}}}),flush=True); time.sleep(0.05)''')
        with mock.patch.dict(os.environ, {"CLAUDE_CODE_OAUTH_TOKEN": "x"}):
            p = self.packet()
            r = w.run(p, worker.RESULT_SCHEMA)
            self.assertEqual(r["ended"], "token_cap")
            self.assertGreater(r["observed_tokens"], 40_000)
            self.assertEqual(w.run({**p, "input_cap": 10**9, "time_cap": 0.5}, worker.RESULT_SCHEMA)["ended"], "timeout")
            self.assertEqual(w.run({**p, "input_cap": 10**9}, worker.RESULT_SCHEMA, lambda: True)["ended"], "stopped")

    def test_no_credential_means_no_process(self):
        w = self.fake("sys.exit(1)")
        with mock.patch.dict(os.environ):
            os.environ.pop("CLAUDE_CODE_OAUTH_TOKEN", None)
            os.environ["ANTHROPIC_API_KEY"] = "billed-per-token"
            with self.assertRaisesRegex(Blocked, "CLAUDE_CODE_OAUTH_TOKEN"):
                w.run(self.packet(), worker.RESULT_SCHEMA)


class SpecKit(unittest.TestCase):
    def resolve(self, root, **env):
        done = subprocess.run(["bash", "-c", "source .specify/scripts/bash/common.sh; eval \"$(get_feature_paths)\"; echo $FEATURE_DIR"], cwd=root, capture_output=True, text=True, env={"PATH": os.environ["PATH"], "HOME": str(root), **env})
        return done.stdout.strip(), done.returncode

    def test_two_workers_resolve_two_specifications_and_leave_no_shared_pointer(self):
        import shutil
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            shutil.copytree(ROOT / ".specify", pathlib.Path(d) / ".specify")
            subprocess.run(["git", "init", "-q", d], check=True)
            got = []
            packets = [{"unit_id": u, "write_scope": [f"docs/product/{u}/**"]} for u in ("alpha", "beta")]
            for env in map(worker.spec_env, packets):
                (pathlib.Path(d) / env["SPECIFY_FEATURE_DIRECTORY"]).mkdir(parents=True)
                got.append(self.resolve(d, **env)[0])
            self.assertEqual([pathlib.Path(g).relative_to(pathlib.Path(d)).as_posix() for g in got], ["docs/product/alpha", "docs/product/beta"])
            self.assertFalse((pathlib.Path(d) / ".specify/feature.json").exists())
            shared = self.resolve(d, SPECIFY_FEATURE_DIRECTORY="docs/product/alpha")
            self.assertTrue((pathlib.Path(d) / ".specify/feature.json").exists(), f"premise: without the flag a pointer is written {shared}")

    def test_spec_kit_adds_no_branch_extension_and_commits_no_pointer(self):
        """A branch for each specification, or one shared pointer to "the
        current" one, would have parallel sessions overwrite each other."""
        tracked = subprocess.run(["git", "ls-files", ".specify", "specs"], cwd=ROOT, capture_output=True, text=True, check=True).stdout.split()
        self.assertTrue(tracked, "premise: Spec Kit's files are tracked")
        self.assertEqual([f for f in tracked if "extension" in f or f.endswith("feature.json")], [])

    def test_the_constitution_does_not_call_itself_ratified_before_the_owner_does(self):
        """Merging the draft is not ratifying it. By its own rule a version
        below 1.0.0 is unratified, and the line has to say so."""
        text = (ROOT / ".specify/memory/constitution.md").read_text()
        line = re.search(r"^\*\*Version\*\*: (\d+)\.\d+\.\d+ \| \*\*Ratified\*\*: (.+) \| \*\*Last Amended", text, re.M)
        self.assertIsNotNone(line, "the version line is missing")
        if line[1] == "0":
            self.assertTrue(line[2].startswith("TODO(RATIFICATION_DATE)"), line[2])
        else:
            self.assertRegex(line[2], r"^\d{4}-\d{2}-\d{2}$")


if __name__ == "__main__":
    unittest.main()

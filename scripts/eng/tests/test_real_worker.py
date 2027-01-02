"""The real Claude Code, as a worker is started, against a scripted model.

Every other test replaces the worker with a stand-in, and the first four real
tickets then failed on things only the real one does: it could run no command,
and its sandbox left files behind. No account and no token is used here.
"""

import json
import os
import pathlib
import shutil
import subprocess
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from unittest import mock

from engctl import worker
from engctl.core import ROOT, Policy
from engctl.git import Git
from engctl.registry import Registry
from tests.support import write

CRATE = "backend/crates/libs/toy-a"
NEEDS = ("claude", "bwrap", "socat", "cargo")
MISSING = [n for n in NEEDS if not shutil.which(n)]
SECRET = "not-a-real-credential"


class Scripted(BaseHTTPRequestHandler):
    """Answers the n-th turn of a session with the n-th step."""
    steps: list = []
    seen: list = []

    def log_message(self, *args):
        pass

    def do_HEAD(self):
        self.send_response(200)
        self.end_headers()

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        name, value = "text", "ok"
        if any(t["name"] == "Bash" for t in body.get("tools", [])):
            self.seen.append(body)
            turn = sum(m["role"] == "assistant" for m in body["messages"])
            name, value = self.steps[min(turn, len(self.steps) - 1)]
        said = name == "text"
        start = {"type": "text", "text": ""} if said else {"type": "tool_use", "id": f"toolu_{len(self.seen)}", "name": name, "input": {}}
        delta = {"type": "text_delta", "text": value} if said else {"type": "input_json_delta", "partial_json": json.dumps(value)}
        usage = {"input_tokens": 10, "output_tokens": 1, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.end_headers()
        for kind, data in (("message_start", {"message": {"id": f"msg_{len(self.seen)}", "type": "message", "role": "assistant", "model": body.get("model"), "content": [], "stop_reason": None, "stop_sequence": None, "usage": usage}}),
                           ("content_block_start", {"index": 0, "content_block": start}), ("content_block_delta", {"index": 0, "delta": delta}), ("content_block_stop", {"index": 0}),
                           ("message_delta", {"delta": {"stop_reason": "end_turn" if said else "tool_use", "stop_sequence": None}, "usage": {"output_tokens": 5}}), ("message_stop", {})):
            self.wfile.write(f"event: {kind}\ndata: {json.dumps({'type': kind, **data})}\n\n".encode())


@unittest.skipIf(MISSING and os.environ.get("ALGORIK_REAL_WORKER") != "1", f"needs {', '.join(MISSING)}; algorik-ci's eng job has them")
class RealWorker(unittest.TestCase):
    def setUp(self):
        self.dir = pathlib.Path(tempfile.mkdtemp(prefix="eng-real-"))
        self.addCleanup(shutil.rmtree, self.dir, ignore_errors=True)
        subprocess.run(["git", "init", "-q", "-b", "main", str(self.dir / "seed")], check=True)
        self.seed = Git(self.dir / "seed", isolated=True)

    def test_it_runs_its_tests_keeps_the_credential_from_them_and_hands_over_what_is_accepted(self):
        self.assertEqual(MISSING, [])
        write(self.seed.path, "backend/Cargo.toml", f'[workspace]\nmembers = ["{CRATE.removeprefix("backend/")}"]\nresolver = "3"\n')
        write(self.seed.path, f"{CRATE}/Cargo.toml", '[package]\nname = "toy"\nversion = "0.1.0"\nedition = "2024"\n')
        write(self.seed.path, f"{CRATE}/src/lib.rs", '#[test]\nfn hidden() { println!("credential seen: {}", std::env::var("CLAUDE_CODE_OAUTH_TOKEN").is_ok()); }\n')
        write(self.seed.path, ".gitignore", "/backend/target\n/backend/Cargo.lock\n")
        self.seed.run("add", "-A")
        self.seed.run("commit", "-qm", "toy crate")
        base, root = self.seed.out("rev-parse", "HEAD"), self.seed.path
        packet = {"run_id": "r1", "unit_id": "U1", "part_id": "one", "attempt": 1, "lease_generation": 1, "deadline": 9e9, "repository_id": 1, "base_oid": base, "contract_revision": None,
                  "dependency_oids": [], "objective_ref": "o", "objective": "o", "acceptance_ids": ["AC-1", "AC-2"], "exclusions": [], "risk": "Low", "sensitivity": "public",
                  "function": "implementer-backend", "agent_id": "backend-engineer", "skill_ids": [], "model_route": "standard", "permitted_tools": worker.WRITE_TOOLS, "denied_actions": worker.DENIED,
                  "read_scope": ["**"], "write_scope": [f"{CRATE}/**"], "resource_claims": [], "worker_root": str(root), "input_refs": [], "test_commands": [], "expected_output": "x",
                  "verification_rule": "x", "turn_cap": 20, "input_cap": 400_000, "output_cap": 100_000, "cost_cap": 0, "time_cap": 150, "stop_conditions": [], "assignment": {}}
        good = {"unit_id": "U1", "part_id": "one", "lease_generation": 1, "base_oid": base, "status": "complete", "summary": "wrote it", "changed_paths": [f"{CRATE}/src/new.rs"],
                "acceptance": ["AC-1"], "tests": [], "risks": [], "blockers": [], "next": ""}
        Scripted.seen = []
        Scripted.steps = [("Write", {"file_path": str(root / CRATE / "src/new.rs"), "content": "// new\n"}),
                          ("Read", {"file_path": str(root / CRATE / "src/lib.rs")}),
                          ("Bash", {"command": "cargo test --manifest-path backend/Cargo.toml -- --nocapture", "timeout": 120_000}),
                          ("StructuredOutput", {**good, "acceptance": ["AC-1", "AC-2: tests written, not run"]}), ("StructuredOutput", good), ("text", "done")]
        server = ThreadingHTTPServer(("127.0.0.1", 0), Scripted)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        policy, registry = Policy.load(), Registry()
        # Inside a lane's wall, as lanes.sh starts it: its own sandbox has to
        # work within that one, which Ubuntu refused to one of bubblewrap's.
        (self.dir / "other").mkdir()
        # In a lane already it stands behind one, and no root is left.
        walled = os.environ.get("ALGORIK_LANE")
        write(self.dir, "claude", f'#!/bin/sh\nexec {ROOT}/scripts/eng/lanes.sh wall {self.dir / "other"} -- {shutil.which("claude")} "$@"\n')
        (self.dir / "claude").chmod(0o755)
        cli = worker.ClaudeWorker(registry, policy, self.dir / "homes", shutil.which("claude") if walled else str(self.dir / "claude"))
        here = {"ANTHROPIC_BASE_URL": f"http://127.0.0.1:{server.server_port}", "NO_PROXY": "127.0.0.1", "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1"}
        with mock.patch.dict(os.environ, {"GITHUB_ACTIONS": "true", "CLAUDE_CODE_OAUTH_TOKEN": SECRET}), \
             mock.patch.object(cli, "environment", lambda *a, real=cli.environment: {**real(*a), **here}):
            run = cli.run(packet, worker.RESULT_SCHEMA)
        told = json.dumps([m["content"] for m in Scripted.seen[-1]["messages"] if m["role"] == "user"])
        self.assertIn("fn hidden()", told, "a worker can read its own checkout")
        self.assertIn("test result: ok. 1 passed", told, "a worker can run the tests it writes")
        self.assertIn("credential seen: false", told)
        self.assertEqual((run["ended"], run["output"]), ("exit", good), "a remark in the place of an ID is sent back at once, not after the session")
        # What a sandbox that ended at the wrong moment leaves behind.
        for name in (".env", ".env.local", ".bashrc"):
            write(root, name, "")
        self.assertEqual(worker.accept_part(self.seed, policy, registry, packet, run["output"])["paths"], [f"{CRATE}/src/new.rs"])


@unittest.skipUnless(os.environ.get("ALGORIK_ON_A_RUNNER") == "1", "it ends the machine's root; algorik-ci's eng job runs it last")
class OnARunner(unittest.TestCase):
    """lanes.sh as algorik-control starts it, on the same kind of machine. The
    job that tested it still had root and another folder, so a wall no ticket
    could have built, around files no worker could have read, was merged."""

    def test_two_real_workers_work_side_by_side_after_root_is_gone(self):
        tree = pathlib.Path(tempfile.mkdtemp(prefix="eng-runner-"))
        self.addCleanup(shutil.rmtree, tree, ignore_errors=True)
        output = tree / "output"
        write(tree, "repo/eng", f"""#!/usr/bin/env bash
            set -eu
            if sudo -n true 2> /dev/null; then echo "root is left"; exit 1; fi
            export TMPDIR="$ALGORIK_ENG_HOME/tmp"; mkdir -p "$TMPDIR"
            cd {ROOT}/scripts/eng
            exec python3 -B -W ignore -m unittest tests.test_real_worker.RealWorker
        """)
        (tree / "repo/eng").chmod(0o755)
        write(tree, "output", "")
        done = subprocess.run([str(ROOT / "scripts/eng/lanes.sh"), "work"], capture_output=True, text=True, timeout=400,
                              env={**os.environ, "LANES": "1 2", "ALGORIK_GIVE_UP_ROOT": "1", "ALGORIK_ON_A_RUNNER": "", "GITHUB_WORKSPACE": str(tree / "repo"), "GITHUB_OUTPUT": str(output)})
        self.assertEqual((done.returncode, output.read_text()), (0, "done=1 2\n"), done.stdout + done.stderr)
        self.assertEqual(done.stdout.count("] OK\n"), 2, done.stdout)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""A stand-in for the model in the isolated queue.

It is started by the real launcher with the real command line, and speaks the
same stream. It calls nothing. It refuses unless the installed instruction and
the exact assignment both arrived, so a pass says the launcher delivered them.
"""
import hashlib
import json
import os
import pathlib
import subprocess
import sys
import time


def main() -> None:
    args = sys.argv[1:]
    prompt, schema = args[args.index("--append-system-prompt") + 1], json.loads(args[args.index("--json-schema") + 1])
    packet = json.load(sys.stdin)
    work = packet["assignment"]
    skill = pathlib.Path(__file__).resolve().parents[3] / ".claude/skills/algorik-deliver-next/SKILL.md"
    text = skill.read_text(encoding="utf-8").split("\n---\n", 1)[1].strip()
    head = subprocess.run(["git", "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
    wrong = [what for what, bad in {
        "instruction": not prompt.startswith(text), "lease": work["lease_generation"] != packet["lease_generation"],
        "assignment id": work["id"] != f"{packet['run_id']}/{packet['part_id']}/g{packet['lease_generation']}",
        "checkpoint": work["checkpoint"]["commit"] != head, "task scope": work["feature"] != "specs/001-fixture" or len(work["tasks"]) != 1,
        "paths": bool(packet["write_scope"]) and work["paths"] != packet["write_scope"]}.items() if bad]
    if "candidate" in schema["properties"]:
        out = {"candidate": head, "verdict": "reject" if wrong else "approve", "acceptance": packet["acceptance_ids"],
               "findings": [{"location": "", "severity": "high", "condition": f"bad {w}", "suggested_test": ""} for w in wrong]}
    else:
        folder = pathlib.Path(next(s for s in packet["write_scope"] if s.endswith("/**")).removesuffix("/**"))
        folder.mkdir(parents=True, exist_ok=True)
        target = folder / f"{packet['part_id']}.txt"
        target.write_text(f"{work['id']}\n", encoding="utf-8")
        if "hold" in packet["objective"] and packet["attempt"] == 1:
            # Until the controller that started it is gone. Its death is the
            # test, and a process that outlived it would be a leak.
            parent = os.getppid()
            while os.getppid() == parent:
                time.sleep(0.2)
            return
        out = {"unit_id": packet["unit_id"], "part_id": packet["part_id"], "lease_generation": packet["lease_generation"], "base_oid": packet["base_oid"],
               "status": "blocked" if wrong else "complete", "summary": f"{hashlib.sha256(text.encode()).hexdigest()[:16]} {work['id']}",
               "changed_paths": [str(target)], "acceptance": packet["acceptance_ids"], "tests": [], "risks": [], "blockers": [f"bad {w}" for w in wrong], "next": ""}
    print(json.dumps({"type": "system", "subtype": "init", "model": "fixture"}))
    print(json.dumps({"type": "result", "session_id": f"f-{os.getpid()}-{time.time_ns()}", "is_error": False, "structured_output": out, "modelUsage": {}}))


main()

"""The command surface. Every command takes --json and --help.

Exit codes: 0 ok, 1 failed, 2 usage, 3 denied, 4 blocked, 5 automation paused.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import random
import sys
import tempfile
import time

from . import assignment, backlog, capacity, ciselect, continuous, doctor, fixture, handoff, intake, project, providers, release, scheduler, syncstate, verify, view
from .branches import Branches
from .core import FAILED, HERE, OK, PAUSED, ROOT, Blocked, Denied, EngError, Invalid, Lost, Policy, Raced, load_json, state_home
from .cycle import Engine
from .git import Git
from .github import GitHub
from .registry import Registry
from .store import Store
from .worker import ClaudeWorker

REMOTE = "origin"


class Session:
    """What a command needs, built once from this checkout's own policy."""

    def __init__(self, shared: bool = False):
        self.policy = Policy.load(ROOT)
        self.home = state_home()
        self.git = Git(ROOT)
        self.github = GitHub(self.policy)
        self._store = self._registry = None
        self.shared = shared
        self.ref = syncstate.StateRef(self.git, REMOTE)

    @property
    def store(self) -> Store:
        if self._store is None:
            # Apart, because reading the shared state replaces the file's rows
            # and this machine's own runs must survive a look at it.
            self._store = Store(self.home / ("shared.db" if self.shared else "state.db"))
            if self.shared:
                syncstate.pull(self._store, self.ref)
        return self._store

    @property
    def registry(self) -> Registry:
        if self._registry is None:
            models = load_json(HERE / "models.json")
            for row in self.store.all("select key, value from controls where key like 'qualified:%'"):
                models["qualified"][row["key"].split(":", 1)[1]] = json.loads(row["value"])
            self._registry = Registry(ROOT, models=models)
        return self._registry

    def reload(self) -> None:
        """Drop what this process changed and read the shared state again."""
        syncstate.pull(self.store, self.ref)

    def share(self, why: str) -> None:
        if self.shared:
            syncstate.push(self.store, self.ref, why)

    def share_ticket(self, unit: str):
        """A writer for one ticket's rows. Other runs write the same document
        meanwhile, so a lost race is read again and only this ticket is put on
        top, never everything this process remembers."""
        before = [handoff.snapshot(self.store)]

        def share(why: str) -> None:
            for attempt in range(8):
                try:
                    self.share(why)
                    before[0] = handoff.snapshot(self.store)
                    return
                except Raced:
                    if attempt == 7:
                        raise
                    mine = handoff.snapshot(self.store)
                    time.sleep(random.uniform(0, 1) * attempt)
                    self.reload()
                    theirs = handoff.snapshot(self.store)
                    handoff.lay(self.store, before[0], mine, unit)
                    before[0] = theirs

        return share

    def actor(self) -> intake.Actor:
        return intake.Actor.current(self.github)

    def branches(self) -> Branches:
        return Branches(self.store, self.policy, self.git, REMOTE, self.home / "worktrees")

    def engine(self, publishing: bool = True, share=None, **ticket) -> Engine:
        if publishing:
            self.git.verify_remote(REMOTE, self.policy.repository["full_name"], self.policy.repository["remote_hosts"])
        remote = (lambda: syncstate.remote_control(self.git, REMOTE)) if self.shared else (lambda: None)
        return Engine(self.store, self.policy, self.registry, self.git, REMOTE, self.github, ClaudeWorker(self.registry, self.policy, self.home / "workers"),
                      verify.candidate_checks(self.home / "logs"), self.home / "worktrees", publishing=publishing, external_control=remote,
                      share=share or self.share, prove=verify.prove(self.home / "logs"), relock=verify.relock(self.home / "logs"), **ticket)

    def preflight(self) -> list[str]:
        """What still prevents unattended work from here. A run on this machine
        does not need the hosted trigger."""
        found = doctor.check(ROOT, self.policy, self.registry, self.store, self.github, "unattended", False)["blocking"]
        if not self.shared:
            found = [b for b in found if not b.startswith("unattended trigger")]
        else:
            try:
                syncstate.StateRef(self.git, REMOTE, syncstate.CONTROL).read()
            except EngError as error:
                found.append(f"the shared stop switch cannot be read: {error}")
        return found


def emit(args, data, text: str | None = None) -> None:
    print(json.dumps(data, indent=1, default=str) if args.json or text is None else text)


# --- read-only ------------------------------------------------------------------


def cmd_doctor(args, s: Session) -> int:
    result = doctor.check(ROOT, s.policy, s.registry, s.store, s.github, args.mode, args.offline)
    emit(args, result, doctor.render(result))
    return OK if result["ready"] else Blocked.code


def cmd_status(args, s: Session) -> int:
    data = view.status(s.store, s.policy)
    emit(args, data, view.compact(data))
    return OK


def cmd_capacity(args, s: Session) -> int:
    data = view.capacity_view(s.store, s.policy, args.by_worker)
    emit(args, data, view.capacity_text(data))
    return OK


def cmd_agents(args, s: Session) -> int:
    rows = [{k: r[k] for k in ("function", "agent_name", "route", "writes", "checker", "trigger", "problems")} | {"skills": [x["name"] for x in r["skills"]]} for r in s.registry.report()]
    emit(args, rows, "\n".join(f"{r['function']:<22} {r['agent_name'] or '(no model)':<26} {r['route']:<14} {'write' if r['writes'] else 'read':<6} {', '.join(r['skills'])}"
                               + (f"  PROBLEM: {'; '.join(r['problems'])}" if r["problems"] else "") for r in rows))
    return FAILED if any(r["problems"] for r in rows) else OK


def cmd_models(args, s: Session) -> int:
    if args.action == "qualify":
        s.actor().require(s.policy, "spend model tokens on a qualification run")
        route = s.registry.models["routes"].get(args.route or "")
        if not route or route["provider"] != "claude":
            raise Invalid("name a Claude route: small, standard, review or strong")
        worker = ClaudeWorker(s.registry, s.policy, s.home / "workers")
        evidence = worker.qualify(s.store, route, s.home / "qualify")
        s.store.set_control(f"qualified:{route['model']}", json.dumps(evidence, sort_keys=True), "qualification")
        s.share(f"qualify {route['model']}")
        emit(args, evidence)
        return OK
    known = s.registry.models["qualified"]
    keys = _outside_keys(s)
    rows = [{"route": n, "key": None if not r.get("secret") else r["secret"] in keys, "requested": r["model"], "provider": r["provider"], "enabled": r.get("enabled", True), "qualified": known.get(r["model"])} for n, r in s.registry.models["routes"].items()]
    emit(args, rows, "\n".join(f"{r['route']:<16} {r['provider']:<11} {r['requested'] or '-':<22} " + ("disabled" if not r["enabled"] else "needs no model" if r["provider"] == "none" else "no local model configured" if not r["requested"]
                               else "its key is stored" if r["key"] else "waits for its key in the algorik-engine environment" if r["key"] is False
                               else f"qualified {r['qualified']['at']}" if r["qualified"] else "NOT qualified: ./eng models qualify --route " + r["route"]) for r in rows))
    return OK


def _outside_keys(s: Session) -> set[str]:
    """The names of the outside models' keys this process or its workflow has."""
    return set(os.environ.get("ALGORIK_OUTSIDE_KEYS", "").split()) | {p["secret"] for p in s.registry.models["pools"].values() if os.environ.get(p["secret"])}


def cmd_statusline(args, s: Session) -> int:
    try:
        print(view.statusline(s.store, s.policy, json.load(sys.stdin)))
    except (ValueError, EngError):
        print("eng: no status")
    return OK


def cmd_swarm(args, s: Session) -> int:
    data = intake.read_input(pathlib.Path(args.input)) if args.input else None
    if data is None and args.issue is None:
        raise Invalid("give --issue or --input")
    emit(args, view.swarm(s.store, s.policy, args.issue, data))
    return OK


def cmd_graph(args, s: Session) -> int:
    import subprocess
    if args.action == "check":
        graph = ROOT / "graphify-out/graph.json"
        emit(args, {"graph": str(graph), "exists": graph.is_file(), "bytes": graph.stat().st_size if graph.is_file() else 0})
        return OK if graph.is_file() else Blocked.code
    return subprocess.run(["graphify", "update", "."], cwd=ROOT).returncode


# --- validation -------------------------------------------------------------------


def cmd_verify(args, s: Session) -> int:
    import subprocess
    if args.what == "quick":
        return subprocess.run(["./scripts/validate.sh", "quick"], cwd=ROOT).returncode
    if args.what == "select":
        return _select(args, s)
    if args.what == "gate":
        verdict = ciselect.gate(os.environ.get("ALGORIK_PLAN", ""), os.environ.get("ALGORIK_NEEDS", ""), args.head or "")
        table = "| check | expected | result | why |\n|---|---|---|---|\n" + "\n".join(f"| {r['job']} | {r['expected']} | {'' if r['ok'] else '**'}{r['result']}{'' if r['ok'] else '**'} | {r['why']} |" for r in verdict["rows"])
        _summary(table + "\n\n" + ("\n".join(f"- {p}" for p in verdict["problems"]) or "every selected check passed on this commit"))
        emit(args, verdict)
        return OK if verdict["ok"] else FAILED
    if args.what == "compare":
        return _compare(args, s)
    if args.what == "job":
        plan = json.loads(os.environ["ALGORIK_PLAN"]) if os.environ.get("ALGORIK_PLAN") else ciselect.select(ROOT, None, "asked for one job in full")
        if not args.name:
            raise Invalid(f"name a job: {', '.join(ciselect.JOBS)}")
        part = os.environ.get("ALGORIK_PART")
        r = verify.run_job(ROOT, args.name, plan, strict=os.environ.get("GITHUB_ACTIONS") == "true", part=part)
        text = "\n".join(f"{x['outcome']:<8} {x['seconds']:>7}s  {x['command'][:140]}" + (f"  ({x['reason']})" if x.get("reason") else "") for x in r["steps"])
        cache = {None: "", "": "; no cache was restored", "true": "; cache: exact", "false": "; cache: partial"}.get(os.environ.get("ALGORIK_CACHE"), "")
        _summary(f"### {args.name}{f' part {part}' if part else ''}: {r['outcome']} in {r['seconds']}s{cache}\n\n```\n{text}\n```")
        emit(args, r, f"{text}\n{args.name}: {r['outcome']} in {r['seconds']}s")
        return OK if r["outcome"] == "passed" else FAILED if r["outcome"] == "failed" else Blocked.code
    if args.what == "affected":
        changed, why = ciselect.local_changes(s.git, args.base)
        plan = ciselect.select(ROOT, changed, why, s.git.local_oid("HEAD"))
    else:
        plan = ciselect.select(ROOT, None, f"{args.what} was asked for")
    results = []
    for job, on in plan["jobs"].items():
        print(f"{'run ' if on else 'skip'} {job:<11} {'; '.join(plan['reasons'][job])[:150]}", flush=True)
    logs = s.home / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    for job in (j for j, on in plan["jobs"].items() if on and not args.list):
        log = logs / f"verify-{job}.log"
        log.unlink(missing_ok=True)
        r = verify.run_job(ROOT, job, plan, log=log)
        results.append(r)
        print(f"{r['outcome']:<8} {job:<11} {r['seconds']}s  log {log}" + "".join(f"\n         {x['outcome']}: {x['command'][:110]} {x.get('reason', '')}" for x in r["steps"] if x["outcome"] != "passed"), flush=True)
    if args.what == "release" and not args.list:
        code = subprocess.run(["cargo", "build", "--workspace", "--release", "--locked"], cwd=ROOT / "backend").returncode
        results.append({"job": "release build", "outcome": "passed" if code == 0 else "failed"})
        print(f"{results[-1]['outcome']:<8} release build")
    if args.json:
        print(json.dumps(results, indent=1))
    bad, partial = [r for r in results if r["outcome"] == "failed"], [r for r in results if r["outcome"] == "partial"]
    if partial:
        print(f"not complete: {', '.join(r['job'] for r in partial)} could not run every step here")
    return FAILED if bad else Blocked.code if partial else OK


def _select(args, s: Session) -> int:
    """CI's first job: the plan for the exact commit under test."""
    name = os.environ.get("GITHUB_EVENT_NAME", "")
    event = load_json(pathlib.Path(os.environ["GITHUB_EVENT_PATH"])) if os.environ.get("GITHUB_EVENT_PATH") else {}
    changed, why, head = ciselect.changed_for(s.git, event, name)
    if name == "pull_request":
        # Checked out is the merge of the head into its base, so what is
        # tested is what would land. The plan names that commit.
        head = os.environ["GITHUB_SHA"]
    plan = ciselect.select(ROOT, changed, why, head)
    if plan["paths"] is not None and len(json.dumps(plan)) > 100_000:  # one environment variable holds at most 128 KiB
        plan = ciselect.select(ROOT, None, "the change is too large to pass between jobs", head)
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
            f.write(f"plan={json.dumps(plan, separators=(',', ':'))}\n")
            f.writelines(f"{job}={str(on).lower()}\n" for job, on in plan["jobs"].items())
            parts = {job: list(range(1, verify.machines(ROOT, job, plan) + 1)) for job in verify.PARTS}
            f.write(f"parts={json.dumps(parts)}\n")
    _summary(f"Selection for `{head}` ({name}), {plan['changed'] if plan['changed'] is not None else 'unknown'} changed paths\n\n"
             + "\n".join(f"- **{'run' if on else 'skip'}** {job}: {'; '.join(plan['reasons'][job])}" for job, on in plan["jobs"].items())
             + (f"\n\ncrates: {', '.join(plan['crates'])}" if plan["crates"] else "") + (f"\n\nsuites: {', '.join(plan['suites'])}" if plan["suites"] else ""))
    emit(args, plan)
    return OK


def _compare(args, s: Session) -> int:
    """The full run beside what each of the last day's commits would have run."""
    jobs = s.github.call(f"repos/{s.github.repo}/actions/runs/{int(args.run_id)}/jobs?per_page=100")["jobs"]
    failed = {j["name"].rsplit(" / ", 1)[-1].split(" (")[0] for j in jobs if j["conclusion"] in ("failure", "timed_out")}
    recent = s.git.out("log", "--first-parent", "--since=26 hours ago", "--format=%H", "HEAD").split()
    picked = [ciselect.select(ROOT, s.git.changed_paths(s.git.out("rev-parse", f"{c}^1"), c), head=c) for c in recent]
    missed = ciselect.escapes(picked, failed)
    text = f"{len(recent)} commits in the window; failed in the full run: {', '.join(sorted(failed & set(ciselect.JOBS))) or 'none'}; missed by every selection: {', '.join(missed) or 'none'}"
    _summary(text)
    emit(args, {"commits": recent, "failed": sorted(failed), "missed": missed}, text)
    return FAILED if missed else OK


def _summary(text: str) -> None:
    path = os.environ.get("GITHUB_STEP_SUMMARY")
    if path:
        with open(path, "a", encoding="utf-8") as f:
            f.write(text + "\n")


# --- project, branches, release -------------------------------------------------------


def cmd_project(args, s: Session) -> int:
    if args.action == "sync":
        # No person asks for this: it copies our record to the board, and a
        # card moves no work.
        emit(args, {"actions": project.sync_items(project.Project(project.Transport(), s.policy), s.store, lambda n: s.github.issue(n)["node_id"], True)})
        return OK
    s.actor().require(s.policy, "use the Project token")
    p = project.Project(project.Transport(), s.policy)
    result = p.reconcile(args.apply)
    result["actions"] += project.reconcile_labels(s.github, p.spec, args.apply)
    if result["project"]:
        result["actions"] += project.sync_items(p, s.store, lambda n: s.github.issue(n)["node_id"], args.apply)
        filled, refused = project.fill_planned(p, s.store, args.apply)
        result["actions"] += filled
        result["warnings"] += [f"not filled: {r}" for r in refused]
    result["applied"] = args.apply
    emit(args, result)
    return OK


def cmd_branches(args, s: Session) -> int:
    if args.action == "recover":
        s.actor().require(s.policy, "recover a branch")
        if not args.oid or not args.name:
            raise Invalid("recover needs --oid and --name")
        emit(args, {"branch": s.branches().recover(args.oid, args.name), "pushed": False})
        return OK
    if args.action == "merged":
        if args.apply:
            s.actor().require(s.policy, "remove a branch")
            s.git.verify_remote(REMOTE, s.policy.repository["full_name"], s.policy.repository["remote_hosts"])
        result = s.branches().named(s.github, args.branch or [], args.apply)
        if args.apply:
            s.share("named branches")
        emit(args, result, "\n".join(f"{i['outcome']}: {i['branch']} {i['tip'] or ''} ({i['merged'] or '; '.join(i['reasons'])})" for i in result["items"]))
        return OK if all(not args.apply or i["outcome"] in ("REMOVED", "ALREADY_ABSENT") for i in result["items"]) else FAILED
    data = s.branches().audit()
    emit(args, data, "\n".join([f"owned: {len(data['owned'])}"] + [f"  {o['ref']} {o['state']}{'' if o['matches'] else ' MOVED'}{' stale' if o['stale'] else ''}" for o in data["owned"]]
                               + [f"in ai/ but not ours: {len(data['unowned_in_namespace'])}"] + [f"  {r}" for r in data["unowned_in_namespace"]]
                               + [f"everyone else's, never touched: {len(data['other'])}"] + [f"  {r}" for r in data["other"]]))
    return OK


def cmd_cleanup(args, s: Session) -> int:
    if args.action:
        result = intake.cleanup_mode(s.store, s.policy, s.actor(), args.action == "enable")
        s.share(f"cleanup {args.action}")
        emit(args, result)
        return OK
    result = s.branches().cleanup(s.github, apply=args.apply and not args.dry_run)
    if args.apply:
        s.share("cleanup pass")
    emit(args, result)
    return OK


def cmd_release(args, s: Session) -> int:
    """Judge evidence, then rehearse it against the simulation adapter."""
    if args.action == "manifest":
        files = [f for f in pathlib.Path(args.input or ".").iterdir() if f.is_file()]
        run = {k: os.environ.get(f"GITHUB_{k.upper()}") for k in ("run_id", "run_attempt", "workflow", "event_name")}
        emit(args, release.manifest(files, os.environ.get("GITHUB_SHA") or s.git.local_oid("HEAD"), os.environ.get("GITHUB_REF", "local"), run, s.policy.repository["id"]))
        return OK
    if not args.dry_run:
        raise Denied("live delivery is disabled; add --dry-run")
    if args.run_id:
        actor = s.actor()
        approval = None
        if args.approve_sha:
            actor.require(s.policy, "approve a promotion")
            approval = {"environment": args.environment, "sha": args.approve_sha, "actor": actor.login, "kind": "person"}
        evidence = release.gather(s.policy, s.github, pathlib.Path(args.input or "."), args.run_id, approval)
        result = release.promote(s.policy, evidence, args.environment, release.Simulated(), None)
        _summary(f"### Rehearsal for {args.environment}: {result['outcome']}\n\n" + "\n".join(f"- {r}" for r in result["reasons"]) + "\n\nSimulation only. Nothing was deployed.")
        emit(args, result)
        return OK if result["outcome"] == "promoted" else Blocked.code
    result = release.rehearse(s.policy)
    emit(args, result, "\n".join(f"{'ok  ' if r['ok'] else 'FAIL'} {r['case']}: {r['outcome']}" for r in result["cases"]) + "\nsimulation only; nothing was deployed")
    return OK if result["ok"] else FAILED


def cmd_offload(args, s: Session) -> int:
    if args.action == "probe":
        try:
            found = providers.Ollama().discover()
        except EngError as error:
            emit(args, {"ollama": "unavailable", "reason": str(error), "fallback": "deterministic or included routes"})
            return OK
        emit(args, {"ollama": found})
        return OK
    if not args.input or not args.output:
        raise Invalid("export needs --input and --output")
    providers.export_exercise(pathlib.Path(args.input).read_text(encoding="utf-8"), pathlib.Path(args.output))
    emit(args, {"written": args.output, "note": "a person starts and watches Freebuff there; nothing returns automatically"})
    return OK


# --- controls -----------------------------------------------------------------------------


def cmd_objective(args, s: Session) -> int:
    actor = s.actor()
    if args.action == "withdraw":
        if not args.objective:
            raise Invalid("withdraw needs --objective")
        result = intake.withdraw(s.store, s.policy, actor, args.objective)
        s.share(f"withdraw {args.objective}")
        emit(args, result)
        return OK
    if not args.scope:
        raise Invalid("submit needs --scope")
    if args.issue:
        issue = s.github.issue(args.issue)
        # Anyone can open an issue on a public repository. Only its own
        # trusted author makes its text an objective.
        if issue["author"] not in s.policy.data["trusted_actors"]:
            raise Denied(f"issue #{args.issue} was written by {issue['author']}; copy what you accept into your own issue")
        if continuous.held_by_label(s.github, s.policy, args.issue):
            raise Denied(f"issue #{args.issue} is on hold ({assignment.HOLD}); a trusted person takes the label off first if it may be worked on")
        data = intake.parse_input(issue["body"] or issue["title"], f"issue:{args.issue}", title=issue["title"])
        if args.scope == "delivery" and not data.get("units") and assignment.WORK_KEY.search(issue["body"]):
            # Read from the integration branch, where the approved text is.
            tip = s.git.fetch(REMOTE, f"refs/heads/{s.policy.repository['default_branch']}")
            data["units"] = [assignment.from_issue(issue, lambda path: s.git.run("show", f"{tip}:{path}").stdout, s.registry)]
            data["risk"] = data["units"][0]["risk"]
        for unit in data.get("units", [])[:1]:
            unit.setdefault("issue", args.issue)
    elif args.input:
        data = intake.read_input(pathlib.Path(args.input))
    else:
        raise Invalid("give --input or --issue")
    result = intake.submit(s.store, s.policy, actor, args.scope, data)
    s.share(f"submit {result['id']}")
    emit(args, result)
    return OK


def cmd_start(args, s: Session) -> int:
    actor = s.actor()
    if s.shared and syncstate.remote_control(s.git, REMOTE) == "stopped":
        raise Denied("the shared stop switch is set; `./eng resume --shared` after checking why")
    if (not args.record_only or os.environ.get("ALGORIK_HOSTED_CREDENTIAL")) and (blocking := s.preflight()):
        raise Blocked("not started: " + "; ".join(blocking))
    if not s.shared and s.git.remote_oid(REMOTE, syncstate.STATE):
        raise Blocked("a shared run state exists on GitHub; add --shared so two machines do not work on one item")
    result = intake.start(s.store, s.policy, actor, args.objective, "until-complete" if args.until_complete else "once", args.hold_cleanup)
    s.share(f"start {args.objective}")
    if args.record_only:
        emit(args, {"started": result, "note": "recorded; the next scheduled cycle picks it up"})
        return OK
    report = s.engine().run(args.objective)
    if not args.until_complete:
        with s.store.tx() as db:
            db.execute("update objectives set status='paused' where id=? and status='active'", (args.objective,))
            if not s.store.one("select 1 from objectives where status='active'"):
                s.store.set_control("automation", "paused", "single cycle ended")
    s.share("cycle ended")
    emit(args, {"started": result, "cycle": report})
    return OK


def cmd_backlog(args, s: Session) -> int:
    """The whole planned backlog: what it would take in, and its one start."""
    if args.action == "start":
        actor = s.actor()
        actor.require(s.policy, "start the backlog")
        if syncstate.remote_control(s.git, REMOTE) == "stopped":
            raise Denied("the shared stop switch is set; `./eng resume --shared` after checking why")
        if blocking := s.preflight():
            raise Blocked("not started: " + "; ".join(blocking))
        _commit(s, "start the backlog", lambda: backlog.begin(s.store, s.policy, actor))
        emit(args, {"started": backlog.ID, "by": actor.login, "note": "the next wake takes the tickets in and starts the first ones"})
        return OK
    # A copy: looking at it enrolls nothing anywhere.
    with tempfile.TemporaryDirectory() as box:
        copy = Store(pathlib.Path(box) / "preview.db", s.store.clock)
        copy.load(s.store.export())
        if not backlog.authorized(copy):
            backlog.begin(copy, s.policy, intake.Actor(s.policy.repository["owner"], "preview"))
        seen = _refresh(s, copy)
        ready = [u["id"] for u in scheduler.waiting(copy, holds=False)]
        copy.close()
    data = {"would_take_in": len(seen["added"]), "ready_first": len(ready), "skipped": seen["skipped"], "waiting_for_a_person": seen["waiting_for_a_person"], "running": bool(backlog.authorized(s.store))}
    emit(args, data, "\n".join([f"tickets it would take in now: {data['would_take_in']}", f"ready to begin: {data['ready_first']}", f"waiting for something a person decides: {len(data['waiting_for_a_person'])}",
                                f"left alone: {len(data['skipped'])}"] + [f"  #{n}: {why}" for n, why in data["skipped"].items()]))
    return OK


def _refresh(s: Session, store: Store) -> dict:
    """Read from the integration branch, where the approved text is."""
    tip = s.git.fetch(REMOTE, f"refs/heads/{s.policy.repository['default_branch']}")
    running = [c["unit"] for c in continuous.cycles(store).values()]
    return backlog.refresh(store, s.policy, s.registry, s.github.open_issues(), lambda path: s.git.run("show", f"{tip}:{path}").stdout, running)


def cmd_cycle(args, s: Session) -> int:
    """One turn of the hosted loop, in the pieces its jobs run."""
    if args.action == "due":
        return _due(args, s)
    folder = pathlib.Path(args.folder)
    if args.action == "reconcile":
        # Reads GitHub and updates our own record; it publishes and merges nothing.
        engine = s.engine(publishing=False)
        engine.follow_up()
        s.share("reconcile")
        emit(args, {"events": engine.events, "status": view.status(s.store, s.policy)})
        return OK
    s.store  # reads the shared state, and so the commit it came from
    if args.action in ("work", "review") and s.shared and s.store.control("continuous") != "active":
        raise Denied("continuous development is not active; no cycle may run")
    mine = continuous.cycles(s.store).get(_owner())
    if mine is None and args.action in ("work", "review"):
        raise Denied("this run was given no ticket; only a wake hands one out")
    if args.action == "work":
        base = s.ref.seen
        # Written first, so a cycle killed halfway still hands something over
        # and the next job can tell that it ran.
        folder.mkdir(parents=True, exist_ok=True)
        (folder / "base").write_text(base or "", encoding="utf-8")
        try:
            report = s.engine(publishing=False, share=lambda why: None, only=mine["unit"], outside=mine["outside"], stage="work").run()
        finally:
            # After a crash too: tokens were spent and must be counted.
            packed = handoff.pack(s.git, s.store, folder, base)
        emit(args, {"cycle": report, **packed})
        return OK
    if args.action == "review":
        base, out = (folder / "base").read_text(encoding="utf-8"), folder / "reviewed"
        s._store = handoff.for_review(s.store, s.policy, s.git, folder, mine["unit"], s.ref.seen, folder / "review.db")
        try:
            report = s.engine(publishing=False, share=lambda why: None, only=mine["unit"], stage="review").run()
        finally:
            packed = handoff.pack(s.git, s.store, out, base)
            _output(f"seal{_lane()}={handoff.digest_of(out)}\n")
        emit(args, {"cycle": report, **packed})
        return OK
    unit, report = mine["unit"] if mine else None, {}
    try:
        code = _publish(args, s, unit, folder, report)
    finally:
        _settle_cycle(s, folder)
        report["follow_up"] = _next_ticket(s, unit, report.pop("moved", False))
    emit(args, report)
    return code


def _next_ticket(s: Session, unit: str | None, moved: bool) -> bool:
    """A machine is free: ask for the next ticket at once, however this one
    ended. The first four tickets all got stuck, and because a cycle asked for
    more only after progress, 756 others waited two hours for the schedule."""
    def remote():
        return syncstate.remote_control(s.git, REMOTE) if s.shared else None
    try:
        if unit is None or continuous.dormant(s.store, remote()) is not None:
            return False
        stuck = _commit(s, "a ticket ended", lambda: continuous.note_end(s.store, s.policy, moved))
        # The same ticket again at once, with nothing new, would be a hot loop.
        more = [u for u in continuous.ready(s.store, s.policy)[0] if moved or u != unit]
        if not more or stuck >= s.policy.limits["stuck_then_wait"] or continuous.dormant(s.store, remote()) is not None:
            return False
    except EngError as error:
        print(f"no follow-up wake ({error}); the schedule takes it up", file=sys.stderr)
        return False
    if os.environ.get("ALGORIK_MORE_LANES"):
        return False  # the last lane asks, or the next run would find one place
    _wake_again(s)
    return True


def _settle_cycle(s: Session, folder: pathlib.Path) -> None:
    """Whatever became of the cycle, its spend counts and its ticket need not
    wait out the lease. A pull request it could not record is found again by
    the next cycle, which starts no worker for it."""
    for attempt in range(8):
        try:
            if s.shared:
                s.reload()
            mine = continuous.cycles(s.store).get(_owner())
            try:
                changed = handoff.merge_spend(s.store, folder)
                if os.environ.get("ALGORIK_REVIEW") == "failure" and not os.environ.get("ALGORIK_SEAL"):
                    # It may have paid a model before it died without a word.
                    changed += handoff.charge_unknown(s.store, s.policy, f"{_owner()}-review", 2 * s.policy.limits["review_tokens"])
            except (Denied, Invalid) as error:
                changed = handoff.charge_unknown(s.store, s.policy, _owner())
                if changed and isinstance(error, Lost):
                    continuous.lost(s.store, mine and mine["unit"], str(error))
                elif changed:
                    continuous.refused(s.store, s.policy, mine and mine["unit"], str(error))
            if continuous.free_scheduler(s.store, _owner()) or changed:
                s.share("cycle settled")
            return
        except EngError as error:
            print(f"the cycle is not settled yet: {error}", file=sys.stderr)
            time.sleep(random.uniform(0, 1) * attempt)


def _owner() -> str:
    """A run started again is another worker, and its first try was paid too.
    Each lane of a run is one as well."""
    return _run() + (f".{_lane()}" if _lane() != "1" else "")


def _run() -> str:
    return f"run-{os.environ.get('GITHUB_RUN_ID', 'local')}" + (f"-{again}" if (again := os.environ.get("GITHUB_RUN_ATTEMPT", "1")) != "1" else "")


def _lane() -> str:
    """Which of the tickets on this machine this process works on."""
    return os.environ.get("ALGORIK_LANE") or "1"


def _output(text: str) -> None:
    """For the jobs after this one. No other job can write it."""
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
            f.write(text)


def _due(args, s: Session) -> int:
    """What this wake is for. Deterministic: no model is ever called here, and
    a service that is held or idle ends after reading."""
    who = continuous.run_identity()
    if who["run"]:
        continuous.wake_allowed(s.policy, who["event"], who["actor"], os.environ.get("GITHUB_TRIGGERING_ACTOR", ""))
    elif os.environ.get("GITHUB_ACTIONS") != "true":
        s.actor().require(s.policy, "start a cycle")
    ready: list[str] = []
    remote = syncstate.remote_control(s.git, REMOTE) if s.shared else None
    edited = s.store.control("continuous") == "active" and continuous.record(s.store).get("digest") != continuous.digest(ROOT)
    if s.shared and edited and not continuous.scheduler_held(s.store) and continuous.dormant(s.store, remote) is None and continuous.prove_again(s.store, ROOT, s.git.local_oid("HEAD")):
        s.share("the controller changed; prove it again")
        edited = False
    if s.store.control("continuous") == "setup" and "stopped" in (remote, s.store.control("automation")):
        text = "automation is stopped; the proof waits too"
    elif s.store.control("continuous") in ("setup", "active") and (wrong := continuous.problems(ROOT, s.registry)):
        # The same check a person's install makes, because a merge can break
        # what it found in order.
        text = "serving nothing: " + "; ".join(wrong)
    elif s.store.control("continuous") == "setup" and continuous.finish_again(s.store, _missing(s)):
        s.share("the edited controller is proven")
        text = "the edited controller is proven; the next wake serves the queue"
        _wake_again(s)
    elif s.store.control("continuous") == "setup":
        with tempfile.TemporaryDirectory(prefix="algorik-verify-", ignore_cleanup_errors=True) as box:
            fresh = bool(continuous.unconfirmed(fixture.read_evidence(s.git, REMOTE), s.git, s.github, s.policy, final=True))
            result = fixture.step(s.git, REMOTE, pathlib.Path(box) / "queue", who, fresh, bool(continuous.record(s.store).get("again")))
        text = f"setup guard is up; fixture queue: {json.dumps(result)}"
        # The last step is confirmed only once its own run has ended, so the
        # wake after it retires the guard. Nobody asked for that one, and 760
        # tickets waited for the schedule. A first install waits for a person.
        proven = result.get("done") and result.get("step") in (None, "picked_up") and continuous.record(s.store).get("again")
        if result["again"] or proven:
            _wake_again(s)
    elif edited and (busy := continuous.scheduler_held(s.store)) and continuous.dormant(s.store, remote) is None:
        # With many runs the queue is never idle by itself, so nothing new
        # starts until the edited controller could be proven.
        text = f"the controller changed; it is proven again when {busy} ended"
    else:
        text, ready = _plan_cycle(s)
    if os.environ.get("GITHUB_OUTPUT"):  # asking about the board writes
        lanes = sorted(o.partition(".")[2] or "1" for o in continuous.cycles(s.store) if ready and continuous.machine(o) == _run())
        _output(f"work={str(bool(ready)).lower()}\nlanes={' '.join(lanes)}\nboard={str(_board_is_behind(s)).lower()}\n")
    _summary(text)
    emit(args, {"work": bool(ready), "ready": ready, "why": text}, text)
    return OK


def _board_is_behind(s: Session) -> bool:
    """Whether a ticket moved since the last wake that asked for the board."""
    if s.store.control("continuous") != "active":
        return False
    seen = str(s.store.one("select coalesce(max(id), 0) m from transitions")["m"])
    if s.store.control("board_seen") == seen:
        return False
    try:
        _commit(s, "the board follows", lambda: s.store.set_control("board_seen", seen, "scheduler"))
    except EngError:
        return False
    return True


# How often the whole list of issues is read again while there is work anyway.
REFRESH_SECONDS = 3600


def _take_in(s: Session) -> None:
    """Tickets planned since the last look, and new text of untouched ones."""
    if not backlog.authorized(s.store) or not s.store.one("select 1 from objectives where id=? and status in ('active','complete')", backlog.ID):
        return
    last = s.store.control("backlog_read")
    if last != "unset" and s.store.clock.now() - float(last) < REFRESH_SECONDS and scheduler.waiting(s.store):
        return
    try:
        _refresh(s, s.store)
    except EngError as error:
        # What is known already can go on, and the next wake reads again.
        print(f"the list of tickets was not read: {error}", file=sys.stderr)
        return
    s.store.set_control("backlog_read", str(int(s.store.clock.now())), "scheduler")


def _grant(s: Session, unit: dict) -> list[str]:
    """Free and low-cost models for a ticket they may write: one for each part,
    if their keys exist and their allowance is not used up."""
    if unit["risk"] not in ("Low", "Standard") or unit["state"] != "Ready" or unit["attempts"]:
        return []
    models = s.registry.models
    have = _outside_keys(s)
    usable = {**models, "pools": {n: p for n, p in models["pools"].items() if p["secret"] in have}}
    return capacity.grant_outside(s.store, usable, len(scheduler.unit_parts(s.store, unit["id"])))


def _plan_cycle(s: Session) -> tuple[str, list[str]]:
    """Reconcile, then give this run a ticket for each lane of its machine. If
    another could start too, the next wake is asked for at once, so the machines
    fill up one run after the other. Two wakes at once write one ref, so one of them loses and reads
    again."""
    followed = False
    for attempt in range(6):
        # Each time round: the change that won may have been a stop.
        if why := continuous.dormant(s.store, syncstate.remote_control(s.git, REMOTE) if s.shared else None):
            return why, []
        try:
            engine = s.engine()
            scheduler.expire(s.store, s.policy)
            for owner in continuous.lapsed(s.store):
                handoff.charge_unknown(s.store, s.policy, owner)
            if not followed:
                engine.follow_up()
                # Written at once: a merge is a fact, whoever wins the next write.
                s.share("reconcile")
                followed = True
            engine.check_trunk()
            _take_in(s)
            scheduler.reconcile_blocks(s.store)
            free = continuous.read_holds(s.store, s.policy, s.github)
            drained = continuous.settle_drain(s.store)
            ready, why = continuous.ready(s.store, s.policy, free, _run())
            more, units, left = False, [], ready
            while left:
                unit = s.store.one("select u.*, o.mode omode from units u join objectives o on o.id=u.objective_id where u.id=?", left[0])
                continuous.take_ticket(s.store, _run() + (f".{len(units) + 1}" if units else ""), unit["id"], _grant(s, unit))
                units.append(unit)
                # `--once` is one cycle, so it asks for no second.
                more = unit["omode"] != "once" and len(left) > 1 and continuous.places(s.store, s.policy)[0] > 0
                if unit["omode"] == "once" or len(units) >= s.policy.limits["tickets_per_machine"]:
                    break
                # Read again: a ticket that shares files with the first is out.
                left = continuous.ready(s.store, s.policy, continuous.read_holds(s.store, s.policy, s.github), _run())[0]
            if units:
                why = "; ".join(f"{u['id']} (#{u['issue'] or '-'}) starts: {u['title'][:80]}" for u in units) + f"; {len(continuous.cycles(s.store))} tickets in work"
            s.share("plan a cycle" if ready else "reconcile")
        except Raced:
            if attempt == 5:
                raise
            time.sleep(random.uniform(0, 1) * attempt)
            s.reload()
            continue
        for unit in units:
            if not unit["issue"] or unit["objective_id"] != backlog.ID or unit["attempts"]:
                continue
            # The label it waited for the start with. Gone, it can be put on
            # again to mean what it says.
            try:
                s.github.unlabel(unit["issue"], assignment.HOLD)
            except EngError as error:
                print(f"the old hold label stays: {error}", file=sys.stderr)
        if more:
            _wake_again(s)
        return ("drain finished; automation is paused" if drained else why), ready
    raise AssertionError("unreachable")


def _missing(s: Session) -> list[str]:
    """What the installation still has to show, by GitHub's own record."""
    evidence = fixture.read_evidence(s.git, REMOTE)
    return continuous.missing_evidence(evidence, continuous.digest(ROOT), bool(continuous.record(s.store).get("again"))) or continuous.unconfirmed(evidence, s.git, s.github, s.policy)


def _commit(s: Session, why: str, change):
    """A person's switch, applied to the state as it is now. A wake may write
    at the same moment, and nobody should have to press twice."""
    for attempt in range(8):
        result = change()
        try:
            s.share(why)
            return result
        except Raced:
            if attempt == 7:
                raise
            time.sleep(random.uniform(0, 1) * attempt)
            s.reload()


def _wake_again(s: Session) -> None:
    """Ask for the next wake at once. It carries no authority: that wake reads
    the same controls. Losing it costs time only, until the schedule."""
    try:
        s.github.dispatch(continuous.WORKFLOW, s.policy.repository["default_branch"], {"command": "cycle"})
    except EngError as error:
        print(f"no follow-up wake ({error}); the schedule takes it up", file=sys.stderr)


def _publish(args, s: Session, unit: str | None, folder: pathlib.Path, out: dict) -> int:
    """Take over this run's one ticket and publish it if it was approved."""
    if unit is None:
        raise Denied("this run has no ticket any more; what it spent still counts")
    for attempt in range(8):
        try:
            try:
                handoff.merge_spend(s.store, folder)
            except (Denied, Invalid):
                handoff.charge_unknown(s.store, s.policy, _owner())
                s.share("cycle spend")
                raise
            s.share("cycle spend")
            if (state := s.engine(publishing=False).control()) in ("paused", "stopped"):
                out.update(ended=f"automation is {state}")
                return PAUSED
            refs = handoff.accept_ticket(s.store, s.policy, s.git, folder, unit, s.ref.seen, os.environ.get("ALGORIK_SEAL", ""))
            s.share("accept cycle")
            break
        except Raced:
            if attempt == 7:
                raise
            time.sleep(random.uniform(0, 1) * attempt)
            s.reload()
        except Lost as error:
            s.reload()
            _commit(s, "lost cycle", lambda: continuous.lost(s.store, unit, str(error)))
            raise
        except (Denied, Invalid) as error:
            s.reload()
            paused = _commit(s, "refused cycle", lambda: continuous.refused(s.store, s.policy, unit, str(error)))
            raise Denied(f"cycle refused, its ticket is put aside{' and automation is paused' if paused else ''}: {error}") from error
    before = s.store.one("select count(*) c from transitions")["c"]
    row = s.store.one("select * from units where id=?", unit)
    # A label put on while the worker ran: its work is kept and not published.
    share = s.share_ticket(unit)
    report = s.engine(share=share, only=unit).publish_ready(hold=continuous.on_hold_now(s.store, s.policy, s.github, row))
    share("publish")
    moved = bool(refs) or s.store.one("select count(*) c from transitions")["c"] > before

    def end() -> None:
        # `--once` meant one cycle. Its pull request is still followed. An
        # objective that simply finished leaves the service watching.
        with s.store.tx() as db:
            once = db.execute("update objectives set status='paused' where status='active' and mode='once' and id=?", (row["objective_id"],)).rowcount
            if once and not s.store.one("select 1 from objectives where status='active'"):
                s.store.set_control("automation", "paused", "single cycle ended")
            continuous.free_scheduler(s.store, _owner())

    _commit(s, "cycle ended", end)
    out.update(accepted=refs, cycle=report, moved=moved)
    return OK


def cmd_continuous(args, s: Session) -> int:
    """Install, watch and switch the continuous service."""
    if args.action in ("pause", "drain", "resume", "stop"):
        args.command, args.all = args.action, True
        args.objective = getattr(args, "objective", None)
        return cmd_control(args, s)
    if args.action == "status":
        data = continuous.status(s.store, s.policy, ROOT, s.github, syncstate.remote_control(s.git, REMOTE), fixture.read_evidence(s.git, REMOTE), continuous.problems(ROOT, s.registry))
        emit(args, data, continuous.render(data))
        return OK
    if args.action == "disable":
        actor = s.actor()
        emit(args, _commit(s, "disable", lambda: continuous.disable(s.store, actor, s.policy)))
        return OK
    found = continuous.problems(ROOT, s.registry) + s.preflight()
    if args.check:
        data = {"problems": found, "continuous": s.store.control("continuous"), "digest": continuous.digest(ROOT), "waiting_for": _missing(s)}
        emit(args, data, "\n".join([f"PROBLEM: {p}" for p in found] + [f"state: {data['continuous']}"] + [f"not proven yet: {m}" for m in data["waiting_for"]]))
        return Blocked.code if found else OK
    if found:
        raise Blocked("not installed: " + "; ".join(found))
    actor, evidence = s.actor(), fixture.read_evidence(s.git, REMOTE)
    emit(args, _commit(s, "install continuous development", lambda: continuous.install(
        s.store, actor, s.policy, s.registry, ROOT, s.git.local_oid("HEAD"), evidence, lambda: continuous.unconfirmed(evidence, s.git, s.github, s.policy))))
    return OK


def cmd_control(args, s: Session) -> int:
    actor = s.actor()
    if args.command == "pause":
        change = lambda: intake.pause(s.store, s.policy, actor, args.objective)
    elif args.command == "drain":
        change = lambda: intake.set_mode(s.store, s.policy, actor, "draining")
    elif args.command == "stop":
        if not args.all:
            raise Invalid("stop needs --all; to stop one objective use `pause --objective`")
        actor.require(s.policy, "stop the engine")
        if s.shared:
            # The switch first: a running cycle polls it, and the state ref
            # may be busy.
            syncstate.set_remote_control(s.git, REMOTE, "stopped", actor.login, s.store.clock.now())
        change = lambda: intake.set_mode(s.store, s.policy, actor, "stopped")
    else:
        def change():
            return intake.resume(s.store, s.policy, actor, args.objective, s.preflight)
    result = _commit(s, args.command, change)
    if args.command == "resume" and s.shared:
        # Last: until the state says so too, the switch keeps everything still.
        syncstate.set_remote_control(s.git, REMOTE, "running", actor.login, s.store.clock.now())
    emit(args, result)
    return OK


def parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="./eng", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--json", action="store_true", help="machine-readable output")
    common.add_argument("--shared", action="store_true", default=os.environ.get("ALGORIK_ENG_SHARED") == "1", help="use the run state on GitHub (refs/algorik/state)")
    sub = p.add_subparsers(dest="command", required=True, metavar="command")

    def add(name: str, fn, text: str):
        c = sub.add_parser(name, help=text, description=text, parents=[common])
        c.set_defaults(fn=fn)
        return c

    c = add("doctor", cmd_doctor, "check the setup without changing anything")
    c.add_argument("--mode", choices=["setup", "unattended"], default="setup")
    c.add_argument("--offline", action="store_true", help="skip GitHub")
    c = add("status", cmd_status, "what is running, blocked and next")
    c.add_argument("--compact", action="store_true", help="the default text form")
    add("capacity", cmd_capacity, "allowance, account windows, context and paid spend").add_argument("--by-worker", action="store_true")
    add("agents", cmd_agents, "resolve every role to its agent and skills").add_argument("action", choices=["list"])
    c = add("models", cmd_models, "model routes and their qualification evidence")
    c.add_argument("action", choices=["verify", "qualify"])
    c.add_argument("--offline", action="store_true", help="verify never calls a model; accepted for clarity")
    c.add_argument("--route")
    add("statusline", cmd_statusline, "read Claude Code's status line JSON on stdin")
    add("graph", cmd_graph, "the local code graph").add_argument("action", choices=["refresh", "check"])
    c = add("swarm", cmd_swarm, "how a unit would be split, without starting it")
    c.add_argument("action", choices=["plan"])
    c.add_argument("--issue", type=int)
    c.add_argument("--input")
    c = add("verify", cmd_verify, "run checks: quick, affected, full or release")
    c.add_argument("what", choices=["quick", "affected", "full", "release", "select", "job", "gate", "compare"])
    c.add_argument("name", nargs="?", help="job name for `verify job`")
    c.add_argument("--base", default="origin/main")
    c.add_argument("--head", help="the commit `verify gate` must hold evidence for")
    c.add_argument("--list", action="store_true", help="show the selection only")
    c.add_argument("--run-id", type=int, help="the full run `verify compare` reads")
    c = add("project", cmd_project, "compare the GitHub Project with project.json")
    c.add_argument("action", choices=["reconcile", "sync"])
    g = c.add_mutually_exclusive_group()
    g.add_argument("--dry-run", action="store_true", help="the default")
    g.add_argument("--apply", action="store_true")
    c = add("branches", cmd_branches, "list ownership, remove named merged branches, or restore a commit to a local recovery branch")
    c.add_argument("action", choices=["audit", "merged", "recover"])
    c.add_argument("--branch", action="append", help="merged: one exact branch name; repeat for more")
    c.add_argument("--apply", action="store_true", help="merged: remove the named branches whose work is on the default branch")
    c.add_argument("--oid")
    c.add_argument("--name")
    c = add("cleanup", cmd_cleanup, "preview or run retirement of owned, merged branches")
    c.add_argument("action", nargs="?", choices=["enable", "disable"])
    c.add_argument("--owned-merged-only", action="store_true", help="the only scope there is")
    c.add_argument("--dry-run", action="store_true", help="the default")
    c.add_argument("--apply", action="store_true", help="delete, if cleanup is enabled")
    c = add("release", cmd_release, "check delivery evidence and rehearse a promotion")
    c.add_argument("action", choices=["verify", "manifest"])
    c.add_argument("--dry-run", action="store_true")
    c.add_argument("--input")
    c.add_argument("--environment", default="dev")
    c.add_argument("--run-id", type=int, help="judge the artifacts of this integration run, downloaded into --input")
    c.add_argument("--approve-sha", help="the commit a person approves for this environment")
    c = add("offload", cmd_offload, "local model probe, or a sanitized export for a person")
    c.add_argument("action", choices=["probe", "export"])
    c.add_argument("--input")
    c.add_argument("--output")
    c = add("objective", cmd_objective, "record an authorized objective, or withdraw one that never started; starts nothing")
    c.add_argument("action", choices=["submit", "withdraw"])
    c.add_argument("--scope", choices=intake.SCOPES, help="submit: what it may produce")
    c.add_argument("--objective", help="withdraw: its id")
    c.add_argument("--input")
    c.add_argument("--issue", type=int)
    c = add("start", cmd_start, "work on a submitted objective")
    c.add_argument("--objective", required=True)
    g = c.add_mutually_exclusive_group()
    g.add_argument("--once", action="store_true", help="one cycle (the default)")
    g.add_argument("--until-complete", action="store_true", help="keep it active for later scheduled cycles")
    c.add_argument("--hold-cleanup", action="store_true", help="do not turn on cleanup with a delivery objective")
    c.add_argument("--record-only", action="store_true", help="activate without running a cycle here")
    c = add("backlog", cmd_backlog, "work through every planned ticket: preview it, or start it once")
    c.add_argument("action", choices=["preview", "start"])
    c = add("continuous", cmd_continuous, "the service that works without a session: install, status and switches")
    c.add_argument("action", choices=["install", "status", "pause", "drain", "resume", "stop", "disable"])
    c.add_argument("--check", action="store_true", help="install: report problems and change nothing")
    c.add_argument("--objective", help="pause, resume: one objective")
    c = add("cycle", cmd_cycle, "one piece of a hosted cycle (used by algorik-control.yml)")
    c.add_argument("action", choices=["due", "work", "review", "publish", "reconcile"])
    c.add_argument("--folder", default="cycle")
    for name, text in (("pause", "claim nothing new and stop workers"), ("drain", "finish what is claimed, claim nothing new"),
                       ("resume", "continue after a pause or stop, once readiness passes"), ("stop", "stop workers and refuse every external write")):
        c = add(name, cmd_control, text)
        if name in ("pause", "resume"):
            c.add_argument("--objective", help="resume: also make this one active; without it only the hold is lifted" if name == "resume" else None)
        if name == "stop":
            c.add_argument("--all", action="store_true")
    return p


def main(argv: list[str] | None = None) -> int:
    args = parser().parse_args(argv)
    try:
        # The service exists only in the shared state; a local copy of it would
        # answer "not installed" and mean nothing.
        return args.fn(args, Session(args.shared or args.command in ("continuous", "backlog")))
    except EngError as error:
        kind = type(error).__name__.lower()
        if args.json:
            print(json.dumps({"error": kind, "message": str(error)}))
        print(f"{kind}: {error}", file=sys.stderr)
        return error.code



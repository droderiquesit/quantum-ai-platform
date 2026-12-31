"""Whether a built artifact may move to an environment, decided without moving it.

Delivery belongs to Kargo and Argo CD (infrastructure/gitops). This module
checks the evidence a promotion needs and drives an adapter through deploy,
health and rollback. The only adapter that exists is a simulation; live
delivery is off in policy.json, which refuses to load with it on.
"""

from __future__ import annotations

import hashlib
import pathlib
import re

from .core import Denied, Invalid, Policy, load_json

DIGEST = re.compile(r"^sha256:[0-9a-f]{64}$")


def file_digest(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return f"sha256:{h.hexdigest()}"


def manifest(files: list[pathlib.Path], sha: str, ref: str, run: dict, repository_id: int) -> dict:
    """What was built, from which commit, by which run. Built once: later
    stages compare against these digests and never rebuild."""
    if not files:
        raise Invalid("no artifacts to record")
    return {"schema": 1, "repository_id": repository_id, "sha": sha, "ref": ref, "run": run,
            "artifacts": {f.name: file_digest(f) for f in sorted(files)}}


def judge(policy: Policy, evidence: dict, environment: str) -> list[str]:
    """Every reason this promotion is refused. Empty means it may proceed."""
    p, why = policy.data["release"], []
    if environment not in p["environments"]:
        return [f"{environment} is not an environment of this platform"]
    if environment in p["refused"]:
        why.append(f"{environment} is refused here on every trigger; a person promotes it through {p['promoter']}")
    if evidence.get("repository_id") != policy.repository["id"]:
        why.append("the artifact comes from another repository")
    if evidence.get("ref") != f"refs/heads/{policy.repository['default_branch']}":
        why.append(f"built from {evidence.get('ref')}, not the protected branch")
    sha = evidence.get("sha")
    if not sha or evidence.get("tested_sha") != sha:
        why.append("the tested commit is not the built commit")
    checks = evidence.get("checks") or {}
    for name in policy.data["publish"]["required_checks"]:
        if checks.get(name) != "success":
            why.append(f"check {name} is {checks.get(name, 'missing')}")
    artifacts = evidence.get("artifacts") or {}
    if not artifacts:
        why.append("no artifact digests")
    observed = evidence.get("observed") or {}
    for name, digest in sorted(artifacts.items()):
        if not DIGEST.match(str(digest)):
            why.append(f"{name} has no valid digest")
        elif observed.get(name) != digest:
            why.append(f"{name}: the file at hand is {observed.get(name, 'missing')}, the manifest says {digest}")
    if environment in p["approval_required"]:
        good = [a for a in evidence.get("approvals", []) if a.get("environment") == environment and a.get("sha") == sha
                and a.get("actor") in policy.data["trusted_actors"] and a.get("kind") == "person"]
        if not good:
            why.append(f"{environment} needs a person's approval of this commit; a machine review does not count")
    order = [e for e in p["environments"] if e not in p["refused"]]
    if environment in order and order.index(environment):
        before = order[order.index(environment) - 1]
        if (evidence.get("healthy_in") or {}).get(before) != sha:
            why.append(f"this commit has not been healthy in {before}")
    if evidence.get("schema_change") == "irreversible" and not evidence.get("migration_plan"):
        why.append("an irreversible schema change needs its own reviewed migration plan; rolling back the binary would not undo it")
    return why


def gather(policy: Policy, github, folder: pathlib.Path, run_id: int, approval: dict | None) -> dict:
    """Evidence for one integration run, read back from GitHub and from the
    downloaded files. The manifest's own claims are compared, not believed."""
    m = load_json(folder / "manifest.json")
    run = github.call(f"repos/{github.repo}/actions/runs/{int(run_id)}")
    if run["path"].split("@")[0] != ".github/workflows/algorik-integration.yml" or run["event"] != "push" or run["conclusion"] != "success":
        raise Denied(f"run {run_id} is {run['path']} on {run['event']}, {run['conclusion']}; a promotion needs a successful integration run")
    if run["repository"]["id"] != policy.repository["id"] or (run.get("head_repository") or {}).get("id") != policy.repository["id"]:
        raise Denied("the run belongs to another repository")
    if str(m["run"].get("run_id")) != str(run_id) or m["sha"] != run["head_sha"]:
        raise Denied("the manifest is not from that run")
    # The checks run inside the integration workflow under a prefixed name.
    checks = {name.rsplit(" / ", 1)[-1]: result for name, result in github.checks(run["head_sha"]).items() if " / " in name or name in policy.data["publish"]["required_checks"]}
    if any(name != pathlib.PurePath(name).name for name in m["artifacts"]):
        raise Denied("the manifest names a file outside its folder")
    return {"repository_id": m["repository_id"], "ref": f"refs/heads/{run['head_branch']}", "sha": m["sha"], "tested_sha": run["head_sha"], "checks": checks,
            "artifacts": m["artifacts"], "observed": {name: file_digest(folder / name) for name in m["artifacts"] if (folder / name).is_file()},
            "approvals": [approval] if approval else [], "healthy_in": {}}


class Simulated:
    """An environment held in memory. It records calls and contacts nothing."""

    live = False

    def __init__(self, serving: dict | None = None, healthy: bool = True, smoke: bool = True, rollback_healthy: bool = True):
        self.serving, self._healthy, self._smoke, self._rollback = dict(serving or {}), healthy, smoke, rollback_healthy
        self.calls: list[str] = []
        self.rolled_back = False

    def deploy(self, artifacts: dict) -> None:
        self.calls.append("deploy")
        self.serving = dict(artifacts)

    def healthy(self) -> bool:
        self.calls.append("health")
        return self._rollback if self.rolled_back else self._healthy

    def smoke(self) -> bool:
        self.calls.append("smoke")
        return self._rollback if self.rolled_back else self._smoke


def promote(policy: Policy, evidence: dict, environment: str, adapter, previous: dict | None) -> dict:
    """Run one promotion against an adapter. Refusals happen before it is touched."""
    if getattr(adapter, "live", True) or policy.data["release"]["live"]:
        raise Denied("live delivery is disabled; only the simulation adapter runs")
    why = judge(policy, evidence, environment)
    if why:
        return {"outcome": "refused", "environment": environment, "reasons": why, "simulated": True}
    adapter.deploy(evidence["artifacts"])
    if adapter.serving == evidence["artifacts"] and adapter.healthy() and adapter.smoke():
        return {"outcome": "promoted", "environment": environment, "sha": evidence["sha"], "reasons": [], "simulated": True}
    if evidence.get("schema_change") == "irreversible":
        return {"outcome": "needs_person", "environment": environment, "reasons": ["unhealthy after an irreversible change; an automatic rollback could lose data"], "simulated": True}
    if not previous or not previous.get("artifacts") or not previous.get("known_good"):
        return {"outcome": "needs_person", "environment": environment, "reasons": ["unhealthy, and no known-good artifact to return to"], "simulated": True}
    adapter.deploy(previous["artifacts"])
    adapter.rolled_back = True
    ok = adapter.serving == previous["artifacts"] and adapter.healthy()
    return {"outcome": "rolled_back" if ok else "needs_person", "environment": environment, "sha": previous.get("sha"),
            "reasons": ["the new artifact failed its health or smoke check"] + ([] if ok else ["and the previous artifact is unhealthy too"]), "simulated": True}


def sample(policy: Policy, **changes) -> dict:
    """Complete synthetic evidence for a promotion to dev."""
    sha, digest = "a" * 40, "sha256:" + "1" * 64
    return {"repository_id": policy.repository["id"], "ref": f"refs/heads/{policy.repository['default_branch']}", "sha": sha, "tested_sha": sha,
            "checks": {c: "success" for c in policy.data["publish"]["required_checks"]}, "artifacts": {"toy": digest}, "observed": {"toy": digest},
            "approvals": [], "healthy_in": {"dev": sha, "test": sha}, **changes}


def rehearse(policy: Policy) -> dict:
    """The control logic against every outcome it must tell apart."""
    actor = policy.data["trusted_actors"][0]
    good = {"sha": "b" * 40, "artifacts": {"toy": "sha256:" + "2" * 64}, "known_good": True}
    signed = [{"environment": "stage", "sha": "a" * 40, "actor": actor, "kind": "person"}]
    cases = [
        ("a tested artifact reaches dev", "dev", sample(policy), Simulated(), good, "promoted"),
        ("the registry holds another digest", "dev", sample(policy, observed={"toy": "sha256:" + "3" * 64}), Simulated(), good, "refused"),
        ("stage without a person's approval", "stage", sample(policy), Simulated(), good, "refused"),
        ("stage with a person's approval", "stage", sample(policy, approvals=signed), Simulated(), good, "promoted"),
        ("a failed health check rolls back", "dev", sample(policy), Simulated(good["artifacts"], healthy=False), good, "rolled_back"),
        ("no known-good artifact to return to", "dev", sample(policy), Simulated(healthy=False), None, "needs_person"),
        ("an irreversible change is not rolled back", "dev", sample(policy, schema_change="irreversible", migration_plan="plan"), Simulated(healthy=False), good, "needs_person"),
        ("production is refused even when approved", "prod", sample(policy, approvals=[{**signed[0], "environment": "prod"}]), Simulated(), good, "refused"),
        ("a missing check", "dev", sample(policy, checks={}), Simulated(), good, "refused"),
    ]
    rows = []
    for name, env, evidence, adapter, previous, expected in cases:
        r = promote(policy, evidence, env, adapter, previous)
        untouched = r["outcome"] != "refused" or not adapter.calls
        rows.append({"case": name, "outcome": r["outcome"], "expected": expected, "ok": r["outcome"] == expected and untouched, "reasons": r["reasons"]})
    return {"ok": all(r["ok"] for r in rows), "cases": rows, "simulated": True}

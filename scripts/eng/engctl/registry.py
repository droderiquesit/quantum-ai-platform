"""Which agent, skill and model each controller function resolves to.

A name that does not resolve is a readiness failure, not a smaller prompt: a
review whose skill silently went missing is a review that did not happen.
"""

from __future__ import annotations

import hashlib
import pathlib
import re

from .core import HERE, ROOT, Blocked, Denied, Invalid, load_json, matches

BRIEF = "docs/product/PLATFORM-BRIEF.md"


def frontmatter(path: pathlib.Path) -> dict:
    text = path.read_text(encoding="utf-8")
    m = re.match(r"^---\n(.*?)\n---\n", text, re.S)
    out = {}
    for line in (m.group(1).splitlines() if m else []):
        kv = re.match(r"^([A-Za-z-]+):\s*(.*)$", line)
        if kv:
            out[kv.group(1)] = kv.group(2).strip().strip('"')
    return out


class Registry:
    def __init__(self, root: pathlib.Path = ROOT, registry: dict | None = None, models: dict | None = None):
        self.root = root
        data = registry or load_json(HERE / "registry.json")
        self.functions, self.paths, self.instruction_name = data["functions"], data["path_functions"], data["worker_instruction"]
        self.models = models or load_json(HERE / "models.json")
        self.roles = load_json(root / "scripts/agent-policy.json")["roles"]

    def function_for(self, paths: list[str]) -> str:
        """The one function whose role may edit every path, or a refusal."""
        names = set()
        for path in paths:
            probe = path.replace("**", "x").replace("*", "x")
            names.add(next((name for glob, name in self.paths if matches(probe, [glob])), None))
        if len(names) != 1 or None in names:
            raise Invalid(f"no single role covers {', '.join(paths)}; split the part or name its function")
        return names.pop()

    def resolve(self, name: str) -> dict:
        f = self.functions.get(name)
        if f is None:
            raise Invalid(f"no function {name}")
        problems, skills, agent = [], [], None
        if f["agent"] and not f.get("builtin"):
            path = self.root / f".claude/agents/{f['agent']}.md"
            if not path.is_file():
                problems.append(f"agent {f['agent']} is missing")
            else:
                agent = {"name": f["agent"], "path": path, **frontmatter(path)}
                if f["agent"] not in self.roles:
                    problems.append(f"agent {f['agent']} has no role in scripts/agent-policy.json")
                elif f["writes"] and not self.roles[f["agent"]]["may_edit"]:
                    problems.append(f"{f['agent']} may edit nothing but {name} writes")
                elif not f["writes"] and self.roles[f["agent"]]["kind"] not in ("reviewer", "planner"):
                    problems.append(f"{name} is read-only but {f['agent']} is a coder")
        for skill in f["skills"] + f.get("spec_skills", []):
            path = self.root / f".claude/skills/{skill}/SKILL.md"
            if not path.is_file():
                problems.append(f"skill {skill} is missing")
                continue
            meta = frontmatter(path)
            if meta.get("disable-model-invocation") == "true":
                problems.append(f"skill {skill} is user-only and cannot be an unattended step")
            skills.append({"name": skill, "path": path})
        if f["route"] not in self.models["routes"]:
            problems.append(f"route {f['route']} is not in models.json")
        return {"function": name, "agent": agent, "agent_name": f["agent"], "skills": skills, "route": f["route"], "writes": f["writes"],
                "turns": f["turns"], "escalation": f["escalation"], "trigger": f["trigger"], "not_for": f["not_for"],
                "checker": f["checker"], "output": f["output"], "problems": problems}

    def instruction(self) -> tuple[str, str]:
        """The recurring instruction every worker starts from, and its digest.
        Only the launcher loads it: the skill is closed to model invocation, so
        an ordinary chat cannot pick it up and take itself for a worker."""
        path = self.root / f".claude/skills/{self.instruction_name}/SKILL.md"
        try:
            meta, text = frontmatter(path), path.read_text(encoding="utf-8").split("\n---\n", 1)[1].strip()
        except (OSError, IndexError) as error:
            raise Blocked(f"the worker instruction {self.instruction_name} is missing or has no frontmatter") from error
        if meta.get("disable-model-invocation") != "true":
            raise Blocked(f"{self.instruction_name} must set disable-model-invocation, or any chat could start it")
        return text, hashlib.sha256(text.encode()).hexdigest()[:16]

    def brief(self) -> str:
        """What the platform is, for every worker and reviewer. One ticket
        names one crate; without this its worker would invent the rest."""
        try:
            return (self.root / BRIEF).read_text(encoding="utf-8").strip()
        except OSError as error:
            raise Blocked(f"the platform brief {BRIEF} is missing") from error

    def may_edit(self, function: str) -> list[str]:
        """The role's globs, with the bare crate names agent-policy.json uses
        for services expanded to where those crates live, and what only an
        engine ticket needs besides: a new module changes the lockfile, and a
        program is wired where no lane of that file's own may edit. Protected
        paths stay refused whatever is listed here."""
        role = self.roles.get(self.functions[function]["agent"] or "", {"may_edit": []})
        return [f"backend/crates/services/{g}" if g.startswith("qip-") else g for g in role["may_edit"]] + self.functions[function].get("also_edits", [])

    def route(self, name: str, sensitivity: str, attended: bool = False, require_qualified: bool = True) -> dict:
        """A route this data may take, or a refusal. No silent substitution."""
        r = self.models["routes"].get(name)
        if r is None:
            raise Invalid(f"no route {name}")
        if r.get("enabled") is False:
            raise Denied(f"route {name} is disabled")
        if r.get("attended_only") and not attended:
            raise Denied(f"route {name} needs a person present")
        if sensitivity not in r["data"]:
            raise Denied(f"{sensitivity} data may not take route {name}")
        # An outside model is tried without a qualification run. It may only
        # write, its result passes the same checks and a Claude review, and a
        # failure sends the part to Claude.
        if r["provider"] == "claude" and require_qualified and r["model"] not in self.models.get("qualified", {}):
            raise Blocked(f"{r['model']} has no qualification result for unattended work: ./eng models verify")
        return {"name": name, **r}

    def report(self) -> list[dict]:
        return [self.resolve(name) for name in self.functions]

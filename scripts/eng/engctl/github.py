"""GitHub over REST through `gh api`, with every write journalled first.

An interface with one real and one in-memory implementation, so the merge and
cleanup rules are tested against the same calls they make.
"""

from __future__ import annotations

import json
import subprocess

from .core import Blocked, Denied, EngError, Policy


class GitHub:
    """`gh api` for one repository. Arguments are arrays; bodies go by stdin."""

    def __init__(self, policy: Policy):
        self.repo = policy.repository["full_name"]
        self.repo_id = policy.repository["id"]

    def call(self, path: str, method: str = "GET", body: dict | None = None, allow_missing: bool = False):
        command = ["gh", "api", "-X", method, path, "-H", "Accept: application/vnd.github+json"]
        if body is not None:
            command += ["--input", "-"]
        try:
            done = subprocess.run(command, input=json.dumps(body) if body is not None else None, capture_output=True, text=True, timeout=60)
        except (OSError, subprocess.TimeoutExpired) as error:
            raise EngError(f"gh api {path} did not answer: {error}") from error
        if done.returncode:
            if allow_missing and "HTTP 404" in done.stderr:
                return None
            raise EngError(f"gh api {method} {path} failed: {done.stderr.strip()[:300]}")
        return json.loads(done.stdout) if done.stdout.strip() else {}

    def identity(self) -> str:
        return self.call("user")["login"]

    def repository(self) -> dict:
        r = self.call(f"repos/{self.repo}")
        if r["id"] != self.repo_id:
            raise Denied(f"{self.repo} is repository {r['id']}, the policy names {self.repo_id}")
        return r

    def pull(self, number: int) -> dict | None:
        p = self.call(f"repos/{self.repo}/pulls/{int(number)}", allow_missing=True)
        return p and self._pull(p)

    @staticmethod
    def _pull(p: dict) -> dict:
        return {"number": p["number"], "state": p["state"], "merged": bool(p.get("merged") or p.get("merged_at")), # On an open pull request this field is a synthetic test merge.
                "merge_commit": p.get("merge_commit_sha") if p.get("merged_at") else None,
                "head_oid": p["head"]["sha"], "head_ref": p["head"]["ref"], "head_repo_id": (p["head"].get("repo") or {}).get("id"),
                "base_ref": p["base"]["ref"], "base_repo_id": p["base"]["repo"]["id"], "url": p.get("html_url")}

    def pulls_for(self, branch: str) -> list[dict]:
        owner = self.repo.split("/")[0]
        return [self._pull(p) for p in self.call(f"repos/{self.repo}/pulls?state=all&per_page=100&head={owner}:{branch}")]

    def open_pulls_on(self, branch: str) -> list[int] | None:
        found, page = [], 1
        while page <= 10:
            rows = self.call(f"repos/{self.repo}/pulls?state=open&per_page=100&page={page}")
            found += [p["number"] for p in rows if p["base"]["ref"] == branch]
            if len(rows) < 100:
                return found
            page += 1
        return None

    def is_protected(self, branch: str) -> bool:
        b = self.call(f"repos/{self.repo}/branches/{branch}", allow_missing=True)
        return bool(b and b.get("protected"))

    def open_pull(self, branch: str, base: str, title: str, body: str) -> dict:
        existing = [p for p in self.pulls_for(branch) if p["state"] == "open"]
        if existing:
            return existing[0]
        return self._pull(self.call(f"repos/{self.repo}/pulls", "POST", {"title": title, "head": branch, "base": base, "body": body}))

    def checks(self, oid: str) -> dict[str, str]:
        """The latest conclusion of each check on one exact commit."""
        rows = self.call(f"repos/{self.repo}/commits/{oid}/check-runs?per_page=100&filter=latest")["check_runs"]
        return {r["name"]: (r["conclusion"] or "pending") if r["status"] == "completed" else "pending" for r in rows if r["head_sha"] == oid}

    def merge(self, number: int, oid: str, method: str) -> dict:
        """Merge only the reviewed commit: GitHub refuses if the head moved."""
        return self.call(f"repos/{self.repo}/pulls/{int(number)}/merge", "PUT", {"sha": oid, "merge_method": method})

    def issue(self, number: int) -> dict:
        i = self.call(f"repos/{self.repo}/issues/{int(number)}")
        if "pull_request" in i:
            raise Blocked(f"#{number} is a pull request, not an issue")
        return {"number": i["number"], "title": i["title"], "body": i.get("body") or "", "author": i["user"]["login"], "state": i["state"], "node_id": i["node_id"]}

    def dispatch(self, workflow: str, ref: str, inputs: dict | None = None) -> None:
        """Start a workflow on a branch. A pull request opened with the
        Actions token starts no `pull_request` run, but it may dispatch one, so
        this is how a bot's candidate gets its checks without a broader token."""
        self.call(f"repos/{self.repo}/actions/workflows/{workflow}/dispatches", "POST", {"ref": ref, "inputs": inputs or {}})

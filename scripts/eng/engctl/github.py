"""GitHub over REST through `gh api`, with every write journalled first.

An interface with one real and one in-memory implementation, so the merge and
cleanup rules are tested against the same calls they make.
"""

from __future__ import annotations

import datetime as dt
import json
import subprocess
import urllib.parse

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
                "base_ref": p["base"]["ref"], "base_repo_id": p["base"]["repo"]["id"], "url": p.get("html_url"), "mergeable_state": p.get("mergeable_state")}

    def pulls_for(self, branch: str) -> list[dict]:
        owner = self.repo.split("/")[0]
        return [self._pull(p) for p in self.call(f"repos/{self.repo}/pulls?state=all&per_page=100&head={owner}:{branch}")]

    def open_pulls(self) -> dict[int, dict]:
        """The open pull requests, up to a hundred, in one request."""
        return {p["number"]: self._pull(p) for p in self.call(f"repos/{self.repo}/pulls?state=open&per_page=100")}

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
        """The latest conclusion of each check on one exact commit, as our own
        workflows gave it: any app could report a check of the same name."""
        rows = self.call(f"repos/{self.repo}/commits/{oid}/check-runs?per_page=100&filter=latest")["check_runs"]
        return {r["name"]: (r["conclusion"] or "pending") if r["status"] == "completed" else "pending" for r in rows if r["head_sha"] == oid and (r.get("app") or {}).get("slug") == "github-actions"}

    def merge(self, number: int, oid: str, method: str) -> dict:
        """Merge only the reviewed commit: GitHub refuses if the head moved."""
        return self.call(f"repos/{self.repo}/pulls/{int(number)}/merge", "PUT", {"sha": oid, "merge_method": method})

    def issue(self, number: int) -> dict:
        i = self.call(f"repos/{self.repo}/issues/{int(number)}")
        if "pull_request" in i:
            raise Blocked(f"#{number} is a pull request, not an issue")
        return {"number": i["number"], "title": i["title"], "body": i.get("body") or "", "author": i["user"]["login"], "state": i["state"], "node_id": i["node_id"],
                "labels": [x["name"] for x in i.get("labels", [])]}

    def label_removed_by(self, number: int, label: str) -> str | None:
        """Who took a label off last, or None while nobody did since it was
        put on. An issue that never had it answers None too."""
        last = None
        for page in range(1, 21):
            rows = self.call(f"repos/{self.repo}/issues/{int(number)}/events?per_page=100&page={page}")
            for e in rows:
                if e["event"] in ("labeled", "unlabeled") and (e.get("label") or {}).get("name") == label:
                    last = ((e.get("actor") or {}).get("login") or "nobody") if e["event"] == "unlabeled" else None
            if len(rows) < 100:
                return last
        raise Blocked(f"issue #{number} has more events than can be read")

    def label_set_at(self, number: int, label: str) -> float | None:
        """When a label was last put on."""
        last = None
        for page in range(1, 21):
            rows = self.call(f"repos/{self.repo}/issues/{int(number)}/events?per_page=100&page={page}")
            for e in rows:
                if e["event"] == "labeled" and (e.get("label") or {}).get("name") == label:
                    last = dt.datetime.fromisoformat(e["created_at"].replace("Z", "+00:00")).timestamp()
            if len(rows) < 100:
                return last
        raise Blocked(f"issue #{number} has more events than can be read")

    def open_issues(self) -> list[dict]:
        """Every open issue, without the pull requests GitHub lists as such."""
        out = []
        for page in range(1, 101):
            rows = self.call(f"repos/{self.repo}/issues?state=open&sort=created&direction=asc&per_page=100&page={page}")
            out += [{"number": i["number"], "title": i["title"], "body": i.get("body") or "", "author": i["user"]["login"], "state": i["state"],
                     "labels": [x["name"] for x in i.get("labels", [])]} for i in rows if "pull_request" not in i]
            if len(rows) < 100:
                return out
        raise Blocked("more open issues than can be read")

    def unlabel(self, number: int, label: str) -> None:
        self.call(f"repos/{self.repo}/issues/{int(number)}/labels/{urllib.parse.quote(label, safe='')}", "DELETE", allow_missing=True)

    def close_issue(self, number: int, comment: str) -> None:
        """Say why, then close. An issue already closed is left as it is, so a
        lost answer does not become a second comment."""
        if self.issue(number)["state"] == "closed":
            return
        self.call(f"repos/{self.repo}/issues/{int(number)}/comments", "POST", {"body": comment})
        self.call(f"repos/{self.repo}/issues/{int(number)}", "PATCH", {"state": "closed", "state_reason": "completed"})

    def trunk(self, workflow: str, branch: str) -> dict:
        """What a workflow last said about a branch. A cancelled run was
        replaced by a newer one and says nothing."""
        rows = self.call(f"repos/{self.repo}/actions/workflows/{workflow}/runs?branch={branch}&per_page=30")["workflow_runs"]
        ended = [r for r in rows if r["status"] == "completed" and r["conclusion"] not in ("cancelled", "skipped")]
        last = ended[0] if ended else None
        return {"busy": any(r["status"] != "completed" for r in rows), "oid": last and last["head_sha"], "result": last and last["conclusion"], "run": last and last["id"],
                "tries": sum(1 for r in ended if r["head_sha"] == last["head_sha"]) if last else 0}

    def failed_jobs(self, run: int) -> list[str]:
        rows = self.call(f"repos/{self.repo}/actions/runs/{int(run)}/jobs?per_page=100")["jobs"]
        return [r["name"] for r in rows if r["conclusion"] not in ("success", "skipped", None)]

    def run(self, number: str) -> dict:
        """What GitHub says one workflow run was."""
        r = self.call(f"repos/{self.repo}/actions/runs/{int(number)}")
        return {"path": r["path"].split("@")[0], "event": r["event"], "branch": r["head_branch"], "oid": r["head_sha"], "conclusion": r["conclusion"], "actor": (r.get("actor") or {}).get("login")}

    def reviews(self, number: int) -> list[dict]:
        """Each person's latest decision on a pull request, comments aside."""
        latest: dict[str, dict] = {}
        for r in self.call(f"repos/{self.repo}/pulls/{int(number)}/reviews?per_page=100"):
            if r["state"] in ("APPROVED", "CHANGES_REQUESTED", "DISMISSED") and r.get("user"):
                latest[r["user"]["login"]] = {"author": r["user"]["login"], "state": r["state"], "oid": r["commit_id"], "body": r.get("body") or ""}
        return list(latest.values())

    def runs(self, workflow: str, count: int = 30) -> dict:
        """What GitHub itself recorded about a workflow's recent wakes."""
        state = self.call(f"repos/{self.repo}/actions/workflows/{workflow}")["state"]
        rows = self.call(f"repos/{self.repo}/actions/workflows/{workflow}/runs?per_page={int(count)}")["workflow_runs"]
        return {"state": state, "runs": [{"id": r["id"], "event": r["event"], "actor": r["actor"]["login"], "at": r["run_started_at"], "status": r["status"],
                                          "conclusion": r["conclusion"], "url": r["html_url"]} for r in rows]}

    def dispatch(self, workflow: str, ref: str, inputs: dict | None = None) -> None:
        """Start a workflow on a branch. A pull request opened with the
        Actions token starts no `pull_request` run, but it may dispatch one, so
        this is how a bot's candidate gets its checks without a broader token."""
        self.call(f"repos/{self.repo}/actions/workflows/{workflow}/dispatches", "POST", {"ref": ref, "inputs": inputs or {}})

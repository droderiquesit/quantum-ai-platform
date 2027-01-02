"""The private GitHub Project, reconciled from project.json.

Matching is by owner, title and repository link, and an ambiguous match is a
refusal: two boards with one name are a question for a person. Existing
values, options and views are never removed.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import time

from .core import HERE, Blocked, Denied, EngError, Invalid, Policy, load_json
from .store import Store

COLORS = ["GRAY", "BLUE", "PURPLE", "GREEN", "YELLOW", "ORANGE", "PINK", "RED", "GRAY"]

READ = """query($owner:String!,$repo:String!){
 user(login:$owner){id databaseId projectsV2(first:100){pageInfo{hasNextPage} nodes{id number title url public closed
  repositories(first:20){nodes{databaseId nameWithOwner}}}}}
 repository(owner:$owner,name:$repo){id databaseId}}"""

DETAIL = """query($id:ID!){node(id:$id){... on ProjectV2{id number title url public shortDescription readme items{totalCount}
 owner{... on User{login}} repositories(first:20){nodes{databaseId}}
 fields(first:50){nodes{... on ProjectV2FieldCommon{id databaseId name dataType} ... on ProjectV2SingleSelectField{options{id name}}}}
 views(first:50){nodes{id name layout filter}} workflows(first:20){nodes{name enabled}}}}}"""


class Transport:
    """GraphQL and REST with the Project credential, which is not the
    repository token: GITHUB_TOKEN cannot see a Project at all."""

    def __init__(self):
        self.token = os.environ.get("ALGORIK_PROJECT_TOKEN")

    def _gh(self, args: list[str], body: dict) -> dict:
        env = dict(os.environ)
        if self.token:
            env["GH_TOKEN"] = env["GITHUB_TOKEN"] = self.token
        done = subprocess.run(["gh", "api", *args, "--input", "-"], input=json.dumps(body), env=env, capture_output=True, text=True, timeout=60)
        if done.returncode:
            text = done.stderr + done.stdout
            if "GraphQL is not available" in text or "not permitted through this proxy" in text or "sessions are bound" in text:
                raise Blocked("this environment's GitHub proxy does not allow the Projects API; run this from the algorik-control workflow or a normal terminal")
            # What GitHub said goes first. A refused view once read here as a
            # missing scope, for a token that had just created six fields.
            said = f"GitHub refused {' '.join(args[:3])}: {text.strip()[:300]}"
            if "required scopes" in text or "HTTP 401" in text:
                raise Blocked(f"{said}. ALGORIK_PROJECT_TOKEN has to be a live classic token with only `project`")
            raise EngError(said)
        return json.loads(done.stdout)

    def graphql(self, query: str, variables: dict) -> dict:
        answer = self._gh(["graphql"], {"query": query, "variables": variables})
        if answer.get("errors"):
            raise EngError(f"Projects API: {answer['errors'][0].get('message')}")
        return answer["data"]

    def rest(self, method: str, path: str, body: dict) -> dict:
        return self._gh(["-X", method, path, "-H", "X-GitHub-Api-Version: 2026-03-10"], body)


class Project:
    def __init__(self, transport, policy: Policy, spec: dict | None = None):
        self.t, self.policy = transport, policy
        self.spec = spec or load_json(HERE / "project.json")
        self.owner, self.repo = policy.repository["full_name"].split("/")

    def find(self) -> tuple[dict, dict | None]:
        data = self.t.graphql(READ, {"owner": self.owner, "repo": self.repo})
        if not data.get("user") or not data.get("repository"):
            raise Blocked("the owner or the repository is not visible to this credential")
        if data["repository"]["databaseId"] != self.policy.repository["id"]:
            raise Denied("the repository is not the one the policy names")
        projects = data["user"]["projectsV2"]
        if projects["pageInfo"]["hasNextPage"]:
            raise Blocked("over 100 projects; a duplicate cannot be ruled out")
        named = [p for p in projects["nodes"] if p["title"] == self.spec["title"] and not p["closed"]]
        if len(named) > 1:
            raise Blocked(f"{len(named)} projects are named {self.spec['title']}; keep one")
        if named:
            linked = {r["databaseId"] for r in named[0]["repositories"]["nodes"]}
            if named[0]["public"]:
                raise Denied(f"{named[0]['url']} is public; make it private or rename it")
            if linked - {self.policy.repository["id"]}:
                raise Denied(f"{named[0]['url']} is linked to other repositories; it is not repurposed")
        return data, named[0] if named else None

    def reconcile(self, apply: bool) -> dict:
        """What is missing, and with `apply`, the writes that add it."""
        data, found = self.find()
        actions: list[str] = []
        self.refused: list[str] = []
        if found is None:
            actions.append(f"create private project {self.spec['title']!r}")
            if not apply:
                return {"project": None, "actions": actions + ["then link, fields, views and labels"], "limits": self.spec["not_available_through_the_api"]}
            made = self.t.graphql("mutation($o:ID!,$t:String!){createProjectV2(input:{ownerId:$o,title:$t}){projectV2{id}}}", {"o": data["user"]["id"], "t": self.spec["title"]})
            pid = made["createProjectV2"]["projectV2"]["id"]
            self.t.graphql("mutation($p:ID!,$r:String!){updateProjectV2(input:{projectId:$p,public:false,readme:$r}){projectV2{id}}}", {"p": pid, "r": self.spec["readme"]})
        else:
            pid = found["id"]
        detail = self.detail(pid)
        if detail["public"]:
            raise Denied("the project is public; refusing to add anything to it")
        if self.policy.repository["id"] not in {r["databaseId"] for r in detail["repositories"]["nodes"]}:
            actions.append("link the repository")
            if apply:
                self._optional("link the repository (its Projects tab, Link a project, does the same)", lambda: self.t.graphql(
                    "mutation($p:ID!,$r:ID!){linkProjectV2ToRepository(input:{projectId:$p,repositoryId:$r}){repository{id}}}", {"p": pid, "r": data["repository"]["id"]}))
        actions += self._fields(detail, apply)
        if apply:
            detail = self.detail(pid)
        actions += self._views(detail, [f"users/{data['user']['databaseId']}", f"users/{self.owner}", f"user/{data['user']['databaseId']}"], apply)
        if apply:
            detail = self.detail(pid)
        risky = [w["name"] for w in detail["workflows"]["nodes"] if w["enabled"] and w["name"] in ("Item closed", "Pull request merged")]
        return {"project": {"id": pid, "number": detail["number"], "url": detail["url"], "public": detail["public"], "owner": detail["owner"].get("login"), "items": detail["items"]["totalCount"],
                            "fields": [f["name"] for f in detail["fields"]["nodes"] if f], "views": [v["name"] for v in detail["views"]["nodes"]]},
                "actions": actions, "warnings": self.refused + [f"built-in workflow {w!r} is on and can move an item to Done without acceptance" for w in risky],
                "limits": self.spec["not_available_through_the_api"]}

    def _optional(self, what: str, call) -> None:
        """The link and the views are how a person finds and reads the board.
        Without one the board still tracks work, so a refusal is reported and
        the rest goes on."""
        try:
            call()
        except EngError as error:
            self.refused.append(f"not done: {what}: {error}")

    def detail(self, pid: str) -> dict:
        return self.t.graphql(DETAIL, {"id": pid})["node"]

    def _fields(self, detail: dict, apply: bool) -> list[str]:
        actions, have = [], {f["name"]: f for f in detail["fields"]["nodes"] if f}
        for name, options in self.spec["fields"].items():
            wanted = [{"name": o, "color": COLORS[i % len(COLORS)], "description": ""} for i, o in enumerate(options)]
            field = have.get(name)
            if field is None:
                actions.append(f"create field {name}")
                if apply:
                    self.t.graphql("mutation($p:ID!,$n:String!,$o:[ProjectV2SingleSelectFieldOptionInput!]){createProjectV2Field(input:{projectId:$p,dataType:SINGLE_SELECT,name:$n,singleSelectOptions:$o}){projectV2Field{... on ProjectV2SingleSelectField{id}}}}",
                                   {"p": detail["id"], "n": name, "o": wanted})
                continue
            missing = [o for o in options if o not in {x["name"] for x in field.get("options") or []}]
            if not missing:
                continue
            if detail["items"]["totalCount"]:
                # The API replaces the whole option list, which clears the
                # value on every item that holds a replaced option.
                actions.append(f"BLOCKED: add {', '.join(missing)} to {name} by hand; the API would clear values on {detail['items']['totalCount']} items")
                continue
            actions.append(f"set options of {name}")
            if apply:
                extra = [{"name": x["name"], "color": "GRAY", "description": ""} for x in field.get("options") or [] if x["name"] not in options and name != "Status"]
                self.t.graphql("mutation($f:ID!,$o:[ProjectV2SingleSelectFieldOptionInput!]){updateProjectV2Field(input:{fieldId:$f,singleSelectOptions:$o}){projectV2Field{... on ProjectV2SingleSelectField{id}}}}",
                               {"f": field["id"], "o": wanted + extra})
        for name in self.spec["text_fields"]:
            if name not in have:
                actions.append(f"create field {name}")
                if apply:
                    self.t.graphql("mutation($p:ID!,$n:String!){createProjectV2Field(input:{projectId:$p,dataType:TEXT,name:$n}){projectV2Field{... on ProjectV2Field{id}}}}", {"p": detail["id"], "n": name})
        return actions

    def _create_view(self, owners: list[str], number: int, body: dict) -> None:
        """GitHub documents `users/{user_id}` and answered it with a 404. Its
        other Project routes take the login, or `user/{user_id}`, so those are
        tried next. A 404 created nothing, so the next try cannot make a second
        view; any other refusal is final. The one that works goes first after."""
        refusals = []
        for owner in list(owners):
            try:
                self.t.rest("POST", f"{owner}/projectsV2/{number}/views", body)
            except EngError as error:
                refusals.append(str(error))
                if "HTTP 404" not in str(error):
                    break
            else:
                owners.remove(owner)
                owners.insert(0, owner)
                return
        raise EngError("; then ".join(refusals))

    def _views(self, detail: dict, owners: list[str], apply: bool) -> list[str]:
        actions, have = [], {v["name"] for v in detail["views"]["nodes"]}
        ids = {f["name"]: f["databaseId"] for f in detail["fields"]["nodes"] if f}
        for view in self.spec["views"]:
            if view["name"] in have:
                continue
            actions.append(f"create view {view['name']}")
            if apply:
                body = {"name": view["name"], "layout": view["layout"], "filter": view["filter"]}
                if view.get("sort_by"):
                    body["sort_by"] = [[ids[f], "asc"] for f in view["sort_by"]]
                if view.get("group_by"):
                    body["group_by"] = [ids[view["group_by"]]]
                if view.get("columns"):
                    body["vertical_group_by"] = [ids[view["columns"]]]
                self._optional(f"create view {view['name']}", lambda body=body: self._create_view(owners, detail["number"], body))
        return actions


STATUS = {s: s for s in ("Backlog", "Requirements", "Specification", "Ready", "In Progress", "Review", "Validation", "Blocked", "Done")}
PRIORITY = ["P0 Critical", "P1 High", "P2 Normal", "P3 Low"]

ITEMS = """query($id:ID!,$after:String){node(id:$id){... on ProjectV2{items(first:100,after:$after){pageInfo{hasNextPage endCursor} nodes{id content{... on Issue{id number body author{login} labels(first:20){nodes{name}} repository{databaseId}}}
 fieldValues(first:30){nodes{... on ProjectV2ItemFieldSingleSelectValue{name field{... on ProjectV2FieldCommon{name}}}
  ... on ProjectV2ItemFieldTextValue{text field{... on ProjectV2FieldCommon{name}}}}}}}}}}"""


def wanted_fields(store: Store, unit: dict) -> dict[str, str]:
    objective = store.one("select status from objectives where id=?", unit["objective_id"])["status"]
    held = store.one("select 1 from leases where unit_id=? and active=1", unit["id"])
    automation = "Blocked" if unit["state"] == "Blocked" else "Claimed" if held else "Paused" if objective == "paused" else "Eligible" if objective == "active" else "Unassigned"
    status = "Backlog" if objective == "withdrawn" else STATUS[unit["state"]]
    return {"Status": status, "Priority": PRIORITY[unit["priority"]], "Risk": unit["risk"], "Automation": automation}


def board_items(p: "Project") -> tuple[dict, dict, dict]:
    """The Project, its fields by name, and this repository's issues on it."""
    _, found = p.find()
    if found is None:
        raise Blocked("the Project does not exist yet: `./eng project reconcile --apply`")
    fields = {f["name"]: f for f in p.detail(found["id"])["fields"]["nodes"] if f}
    items, after = {}, None
    while True:
        page = p.t.graphql(ITEMS, {"id": found["id"], "after": after})["node"]["items"]
        for item in page["nodes"]:
            content = item.get("content") or {}
            if (content.get("repository") or {}).get("databaseId") == p.policy.repository["id"]:
                items[content["number"]] = item
        if not page["pageInfo"]["hasNextPage"]:
            break
        after = page["pageInfo"]["endCursor"]
    return found, fields, items


def shown(item: dict) -> dict[str, str]:
    """What the board shows for an item, by field name."""
    return {v["field"]["name"]: v.get("name") or v.get("text") or "" for v in item["fieldValues"]["nodes"] if v}


def option_id(fields: dict, name: str, value: str) -> str | None:
    return next((o["id"] for o in (fields.get(name) or {}).get("options") or [] if o["name"] == value), None)


PLANNED = re.compile(r"^<!-- algorik-board=(\{.*\}) -->\s*$", re.M)
# Only the store may say that the engine can take, or has taken, an item.
UNCLAIMED = ("Unassigned", "Paused", "Blocked")
BATCH = 20


def planned_fields(p: "Project", fields: dict, issue: dict) -> dict[str, str] | None:
    """The values an issue carries for the board in its hidden line, or None
    when it has no line this credential should act on. Anyone may open an issue
    in a public repository, so the line counts only from a trusted author and
    under the hold label, which takes write access to set."""
    line = PLANNED.search(issue.get("body") or "")
    labels = {label["name"] for label in (issue.get("labels") or {}).get("nodes", [])}
    if not line or "eng:hold" not in labels or (issue.get("author") or {}).get("login") not in p.policy.data["trusted_actors"]:
        return None
    try:
        values = json.loads(line[1])
    except ValueError as error:
        raise Invalid("its board line is not JSON") from error
    for name, value in values.items():
        if not isinstance(value, str) or len(value) > 200 or name not in fields:
            raise Invalid(f"its board line has an unusable {name}")
        if name in p.spec["text_fields"]:
            continue
        if name not in p.spec["fields"] or option_id(fields, name, value) is None:
            raise Invalid(f"the board has no {name} option {value!r}")
        if name == "Automation" and value not in UNCLAIMED:
            raise Denied(f"an issue may not set Automation to {value}")
    return {name: value for name, value in values.items() if value}


def write_cells(p: "Project", board: str, fields: dict, writes: list[tuple[str, str, str]]) -> None:
    """(item, field, value) for many cells, a batch to a request."""
    for start in range(0, len(writes), BATCH):
        if start:
            # GitHub asks for a second between writes, and a hundred issues
            # written one cell at a time would run into its hourly limit.
            time.sleep(1)
        declared, body, variables = ["$p:ID!"], [], {"p": board}
        for n, (item_id, name, value) in enumerate(writes[start:start + BATCH]):
            text = name in p.spec["text_fields"]
            declared.append(f"$i{n}:ID!,$f{n}:ID!,$v{n}:String!")
            variables |= {f"i{n}": item_id, f"f{n}": fields[name]["id"], f"v{n}": value if text else option_id(fields, name, value)}
            body.append(f"w{n}:updateProjectV2ItemFieldValue(input:{{projectId:$p,itemId:$i{n},fieldId:$f{n},value:{{{'text' if text else 'singleSelectOptionId'}:$v{n}}}}}){{projectV2Item{{id}}}}")
        p.t.graphql(f"mutation({','.join(declared)}){{{' '.join(body)}}}", variables)


def fill_planned(p: "Project", store: Store, apply: bool) -> tuple[list[str], list[str]]:
    """Give a planned issue its starting values on the board. Only an empty
    cell is filled: what a person sets on the board stays, and a run that was
    cut short is finished by the next. An issue the store tracks is left to
    `sync_items`, or the two would undo each other for ever."""
    found, fields, items = board_items(p)
    tracked = {u["issue"] for u in store.all("select issue from units where issue is not null")}
    actions, refused, writes = [], [], []
    for number, item in sorted(items.items()):
        if number in tracked:
            continue
        try:
            planned = planned_fields(p, fields, item["content"])
        except EngError as error:
            refused.append(f"#{number}: {error}")
            continue
        have = shown(item)
        empty = {name: value for name, value in (planned or {}).items() if not have.get(name)}
        if empty:
            actions.append(f"#{number}: fill {', '.join(empty)}")
            writes += [(item["id"], name, value) for name, value in empty.items()]
    if apply:
        write_cells(p, found["id"], fields, writes)
    return actions, refused


def sync_items(p: "Project", store: Store, issue_node, apply: bool) -> list[str]:
    """Show each enrolled issue's state on the board. The store decides; an
    edit made on the board is overwritten and moves no work."""
    found, fields, items = board_items(p)
    actions, writes = [], []
    for unit in store.all("select * from units where issue is not null order by id"):
        item = items.get(unit["issue"])
        if item is None:
            actions.append(f"#{unit['issue']}: add to the board")
            if not apply:
                continue
            made = p.t.graphql("mutation($p:ID!,$c:ID!){addProjectV2ItemById(input:{projectId:$p,contentId:$c}){item{id}}}", {"p": found["id"], "c": issue_node(unit["issue"])})
            item = {"id": made["addProjectV2ItemById"]["item"]["id"], "fieldValues": {"nodes": []}}
        have = shown(item)
        for name, value in wanted_fields(store, unit).items():
            if have.get(name) == value:
                continue
            option = option_id(fields, name, value)
            if option is None:
                raise Blocked(f"the board has no {name} option {value}: `./eng project reconcile`")
            actions.append(f"#{unit['issue']}: {name} -> {value}")
            writes.append((item["id"], name, value))
    if apply:
        write_cells(p, found["id"], fields, writes)
    return actions


def reconcile_labels(github, spec: dict, apply: bool) -> list[str]:
    """Add the automation labels that are missing; change none that exist."""
    have = {label["name"] for label in github.call(f"repos/{github.repo}/labels?per_page=100")}
    actions = []
    for name, (color, description) in spec["labels"].items():
        if name not in have:
            actions.append(f"create label {name}")
            if apply:
                github.call(f"repos/{github.repo}/labels", "POST", {"name": name, "color": color, "description": description})
    return actions

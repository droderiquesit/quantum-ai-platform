#!/usr/bin/env python3
"""Measure the repository at one commit: the figures quoted in document 02.

    python3 docs/blueprint-v4-second-review/tools/measure.py [commit]

Reads tracked files only, through git, so a build directory or an unsaved edit
cannot change a figure. It writes nothing. The figures in the documents are a
dated snapshot; run this instead of trusting an old one.
"""
import collections
import io
import json
import re
import subprocess
import sys
import tarfile

REV = sys.argv[1] if len(sys.argv) > 1 else "HEAD"
REPO = subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True).stdout.strip()


def git(*args: str) -> bytes:
    return subprocess.run(["git", "-C", REPO, *args], capture_output=True, check=True).stdout


TREE: dict[str, bytes] = {}
with tarfile.open(fileobj=io.BytesIO(git("archive", "--format=tar", REV))) as tar:
    for member in tar:
        if member.isfile():
            TREE[member.name] = tar.extractfile(member).read()


def text(path: str) -> str:
    return TREE[path].decode("utf-8", "replace")


def lines(paths) -> int:
    return sum(TREE[p].count(b"\n") for p in paths)


def pick(pattern: str) -> list[str]:
    rx = re.compile(pattern)
    return sorted(p for p in TREE if rx.search(p))


def row(name: str, value) -> None:
    print(f"{name:<58} {value:,}" if isinstance(value, int) else f"{name:<58} {value}")


rust = pick(r"^backend/.*\.rs$")
manifests = pick(r"^backend/crates/.*/Cargo\.toml$")
crates = {re.search(r'^name\s*=\s*"([^"]+)"', text(m), re.M).group(1): m.rsplit("/", 1)[0] for m in manifests}
# A test is a line that is the attribute. The same words in a comment or a
# string are not one: counting those gave 50 too many.
TEST = re.compile(r"^\s*#\[test\]", re.M)
tests = {p: len(TEST.findall(text(p))) for p in rust}
suite = pick(r"^backend/crates/tests/qip-acceptance/tests/[^/]+\.rs$")

print(f"commit {git('rev-parse', '--short=12', REV).decode().strip()}")
row("Rust files", len(rust))
row("Rust lines", lines(rust))
row("crates", len(crates))
print("  by group:", dict(collections.Counter(p.split("/")[2] for p in crates.values()).most_common()))
size = {n: lines(p for p in rust if p.startswith(d + "/")) for n, d in crates.items()}
top = max(size, key=size.get)
row(f"largest crate, {top}, src", lines(p for p in rust if p.startswith(crates[top] + "/src/")))
row(f"largest crate, {top}, tests", lines(p for p in rust if p.startswith(crates[top] + "/tests/")))
row("lines under backend/crates/edge", lines(p for p in rust if p.startswith("backend/crates/edge/")))
row("test functions", sum(tests.values()))
row("  in the acceptance suites", sum(tests[p] for p in suite))
row("acceptance suites, files", len(suite))
row("acceptance suites, lines", lines(suite))
adr = pick(r"^docs/adr/0\d{3}-.*\.md$")
row("decision records", len(adr))
# A record can carry two of these words, so the three rows may sum to more.
for word in ("accepted", "proposed", "superseded"):
    row(f"  whose status line says {word}", sum(1 for p in adr if any(
        "status" in line.lower() and word in line.lower() for line in text(p)[:1500].splitlines())))
doc = pick(r"^docs/.*\.md$")
row("Markdown files under docs/", len(doc))
row("Markdown lines under docs/", lines(doc))
state, flags, rows = collections.Counter(), collections.Counter(), 0


def walk(node) -> None:
    global rows
    if isinstance(node, dict):
        if "id" in node and "status" in node:
            rows += 1
            state[node["status"]] += 1
            for f in ("implemented", "tested", "deployable"):
                flags[f] += node.get(f) is True
        for v in node.values():
            walk(v)
    elif isinstance(node, list):
        for v in node:
            walk(v)


for p in pick(r"^docs/blueprint/assessment/.*\.json$"):
    walk(json.loads(text(p)))
row("requirement register, rows", rows)
print("  by state:", dict(state.most_common()), "flags:", dict(flags))
row("Terraform modules", len({p.split("/")[3] for p in pick(r"^infrastructure/terraform/modules/[^/]+/")}))
row("Terraform lines, .tf files", lines(pick(r"^infrastructure/.*\.tf$")))
row("workflows", len(pick(r"^\.github/workflows/[^/]+\.ya?ml$")))
row("workflow lines", lines(pick(r"^\.github/workflows/[^/]+\.ya?ml$")))
row("TypeScript lines under frontend/", lines(pick(r"^frontend/.*\.tsx?$")))
row("portal pages", len(pick(r"^frontend/portal/.*/page\.tsx$")))
row("runbooks in docs/operations", len(pick(r"^docs/operations/[^/]+\.md$")))
row("tracked files under scripts/", len(pick(r"^scripts/")))
# Two words match however the code joins them: "double entry", double_entry and
# DoubleEntry are the same fact. The programme's initials match only as a word,
# because without that a stock ticker containing them was counted once.
print("Rust files that mention:")
for term in ("valuation", "spanner", "acquisition", "redis", "bigquery", "knowledge graph", "capital call", "double entry",
             "debt service", "due diligence", "vector store", "SBA", "private equity",
             "opentelemetry", "postgres", "lender"):
    rx = re.compile(r"\bSBA\b") if term == "SBA" else re.compile(term.replace(" ", r"[\s_-]*"), re.I)
    row(f"  {term}", sum(1 for p in rust if rx.search(text(p))))

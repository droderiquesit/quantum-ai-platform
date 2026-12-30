#!/usr/bin/env python3
"""Deterministic checks and generated views for docs/blueprint-v4.

Why this exists. The review brief names 2,300 list items across 52 sections and
ends with "do not claim completion while material requirements remain
unaddressed". A person cannot hold that many items in their head, and a
sentence in a summary saying "everything is covered" is exactly the kind of
assertion this repository refuses (.claude/rules/00-enterprise-governance.md).
So coverage is computed from the preserved brief, not remembered: every list
item the brief names must be named in the document its section maps to, and
this tool prints one evidence line per check.

What it proves and what it does not. It proves a term was addressed in the
mapped document, that files exist and have substance, that links resolve, that
generated numbers are the arithmetic of their stated inputs, and that service
names are consistent. It does not prove a design is good. That judgement is
the review's, and each document carries its own evidence classes.

Standard library only, by design: a checker that needs an install is a checker
that does not run on a phone-driven cloud session.

    python3 docs/blueprint-v4/tools/bp4.py check            # every gate
    python3 docs/blueprint-v4/tools/bp4.py items 17          # brief items for a section
    python3 docs/blueprint-v4/tools/bp4.py items --doc 46    # ...or for a document
    python3 docs/blueprint-v4/tools/bp4.py brief 17          # print a brief section
    python3 docs/blueprint-v4/tools/bp4.py matrix            # rewrite requirements-matrix.md
    python3 docs/blueprint-v4/tools/bp4.py finops            # rewrite the computed block in 93
    python3 docs/blueprint-v4/tools/bp4.py contracts         # rebuild the indexes in 103, 104, 105 and 113
    python3 docs/blueprint-v4/tools/bp4.py deal              # rewrite the computed block in 55
"""

from __future__ import annotations

import argparse
import hashlib
import json
import pathlib
import re
import sys
from decimal import ROUND_HALF_UP, Decimal

ROOT = pathlib.Path(__file__).resolve().parents[1]
REPO = ROOT.parents[1]
BRIEF = ROOT / "source" / "review-brief-2026-12-30.txt"
MAP = ROOT / "tools" / "coverage-map.json"
FINOPS_INPUTS = ROOT / "tools" / "finops-inputs.json"
MATRIX = ROOT / "requirements-matrix.md"
TRACKING = ["README.md", "audit-progress.md", "decision-register.md",
            "requirements-matrix.md", "next-session.md"]

# The repository's own documentation gate refuses these in any file under
# docs/ (qip-acceptance documentation.rs). Repeating the list here lets an
# author find the problem in a second instead of after a cargo build.
FORBIDDEN = ["production ready", "production-ready", "quantum advantage over",
             "guaranteed profit", "battle tested", "battle-tested"]

PLACEHOLDERS = ["lorem ipsum", "coming soon", "to be written", "tbd.", "todo:",
                "placeholder text", "content goes here"]

MERMAID_KINDS = ("flowchart", "graph", "sequenceDiagram", "stateDiagram-v2",
                 "stateDiagram", "erDiagram", "classDiagram", "gantt",
                 "timeline", "mindmap", "quadrantChart", "pie", "journey")

# Reference documents whose content is a register or a list; a diagram there
# would be decoration. Every other numbered document must carry one.
MERMAID_EXEMPT = {"108", "111", "112", "113"}

STOP = set("""a an and are as at be been being but by can could do does each
every for from has have how if in into is it its may more most must no not of
on or other should so such than that the their them then there these they this
those to under up use used using was were what when where whether which while
who why will with within without would you your all any both between also
across per via new include includes including provide provides ensure
support supports create maintain identify determine evaluate design""".split())


# ---------------------------------------------------------------- the brief

def read_brief() -> str:
    return BRIEF.read_text(encoding="utf-8")


def sections(text: str) -> list[dict]:
    """Split the brief at its `SECTION n — TITLE` banners. Section 0 is the
    preamble before the first banner."""
    lines = text.split("\n")
    out, cur, i = [], {"num": 0, "title": "PREAMBLE", "lines": []}, 0
    while i < len(lines):
        if (lines[i].startswith("=====") and i + 2 < len(lines)
                and lines[i + 1].startswith("SECTION ")
                and lines[i + 2].startswith("=====")):
            out.append(cur)
            m = re.match(r"SECTION (\d+) — (.*)", lines[i + 1])
            cur = {"num": int(m.group(1)), "title": m.group(2).strip(), "lines": []}
            i += 3
            continue
        cur["lines"].append(lines[i])
        i += 1
    out.append(cur)
    return out


def is_item(line: str) -> bool:
    s = line.strip()
    return bool(
        s.startswith("- ")
        or re.match(r"^\d+\.\s", s)
        or (re.match(r"^[A-Z][A-Z \-—/&0-9,]+$", s) and len(s) >= 3)
        or re.match(r"^\d+-[A-Za-z\-]+\.md$", s)
        or re.match(r"^[a-z\-]+\.md$", s)
        or re.match(r"^Phase \d+ — ", s)
        or re.match(r"^/[a-z\-]+$", s)
        or re.match(r"^\$[\d,]+$", s)
    )


def clean_item(line: str) -> str:
    s = line.strip()
    s = re.sub(r"^- ", "", s)
    s = re.sub(r"^\d+\.\s+", "", s)
    return s.rstrip(".").strip()


def requirements() -> list[dict]:
    """One requirement per directive paragraph and per list (with its lead-in).

    A single upper-case line standing alone is a label for what follows
    (`FINANCIAL DUE DILIGENCE`, `LEVEL 3 — LOW-RISK AUTOMATION`). A paragraph
    ending in a colon is the lead-in of the list after it. Section 51 is forty
    numbered questions, some wrapped over two lines, and each is one
    requirement."""
    reqs = []
    for sec in sections(read_brief()):
        blocks, cur = [], []
        for line in sec["lines"]:
            if line.strip() == "":
                if cur:
                    blocks.append(cur)
                    cur = []
            else:
                cur.append(line)
        if cur:
            blocks.append(cur)

        n, label, i = 0, "", 0

        def add(lead: str, items: list[str], question: int | None = None):
            nonlocal n
            n += 1
            reqs.append({
                "id": f"B{sec['num']:02d}.{n:02d}", "section": sec["num"],
                "section_title": sec["title"], "label": label, "lead": lead,
                "items": items, "question": question,
            })

        while i < len(blocks):
            b = blocks[i]
            joined = " ".join(x.strip() for x in b)
            all_items = all(is_item(x) for x in b)
            if sec["num"] == 51 and re.match(r"^\d+\.\s", b[0].strip()):
                # Forty questions. Consecutive single-line questions share a
                # block; a wrapped question is a block of its own.
                starts = [k for k, x in enumerate(b) if re.match(r"^\d+\.\s", x.strip())]
                for j, k in enumerate(starts):
                    end = starts[j + 1] if j + 1 < len(starts) else len(b)
                    q = " ".join(x.strip() for x in b[k:end])
                    num = int(re.match(r"^(\d+)\.", q).group(1))
                    add(clean_item(q), [], question=num)
                i += 1
                continue
            if all_items and len(b) == 1 and re.match(r"^[A-Z][A-Z \-—/&0-9,]+$", b[0].strip()) \
                    and i + 1 < len(blocks):
                label = b[0].strip()
                # A label followed by nothing listable is still a requirement
                # (`LEVEL 1 — OBSERVATION` then one sentence); the sentence
                # carries it on the next turn of the loop.
                i += 1
                continue
            if all_items:
                add("", [clean_item(x) for x in b])
                label = ""
                i += 1
                continue
            nxt = blocks[i + 1] if i + 1 < len(blocks) else None
            if joined.endswith(":") and nxt and all(is_item(x) for x in nxt) \
                    and not (sec["num"] == 51 and re.match(r"^\d+\.\s", nxt[0].strip())):
                add(joined, [clean_item(x) for x in nxt])
                label = ""
                i += 2
                continue
            add(joined, [])
            label = ""
            i += 1
    return reqs


# ---------------------------------------------------------------- documents

def doc_files() -> dict[str, pathlib.Path]:
    """Numbered documents by their number as written in the brief ('07', '116')."""
    out = {}
    for p in sorted(ROOT.glob("*.md")):
        m = re.match(r"^(\d+)-", p.name)
        if m:
            out[m.group(1)] = p
    return out


def required_names() -> list[str]:
    return [it for r in requirements() if r["section"] == 47
            for it in r["items"] if re.match(r"^\d+-.*\.md$", it)]


def norm(s: str) -> str:
    return re.sub(r"[^a-z0-9]+", " ", s.lower()).strip()


def sig_words(s: str) -> list[str]:
    return [w for w in norm(s).split() if len(w) > 2 and w not in STOP]


class Corpus:
    """Normalised text of a set of documents, built once per requirement."""

    def __init__(self, paths: list[pathlib.Path]):
        self.raw = "\n".join(p.read_text(encoding="utf-8") for p in paths if p.exists())
        self.norm = " " + norm(self.raw) + " "
        self.words = set(self.norm.split())

    def names(self, item: str, aliases: list[str] | None = None) -> bool:
        for cand in [item] + (aliases or []):
            if cand.startswith("/") or cand.startswith("$"):
                # `/build` and `$1,000` lose their meaning when normalised;
                # match them raw, and refuse `$1,000` inside `$10,000`.
                if re.search(r"(?<![\w$,])" + re.escape(cand) + r"(?![\w,]|\.\d)", self.raw):
                    return True
                continue
            n = norm(cand)
            if n and f" {n} " in self.norm:
                return True
            words = sig_words(cand)
            if len(words) >= 4:
                hit = sum(1 for w in words if w in self.words)
                if hit / len(words) >= 0.8:
                    return True
        return False

    def overlap(self, text: str) -> float:
        words = sig_words(text)
        if not words:
            return 1.0
        return sum(1 for w in words if w in self.words) / len(words)


def load_map() -> dict:
    return json.loads(MAP.read_text(encoding="utf-8"))


def docs_for(req: dict, cmap: dict) -> list[str]:
    return cmap.get("requirement_docs", {}).get(req["id"]) \
        or cmap["section_docs"].get(str(req["section"]), [])


def paths_for(keys: list[str]) -> list[pathlib.Path]:
    files = doc_files()
    out = []
    for k in keys:
        if k in files:
            out.append(files[k])
        elif (ROOT / k).exists():
            out.append(ROOT / k)
        elif (ROOT / f"{k}.md").exists():
            out.append(ROOT / f"{k}.md")
    return out


def assess(req: dict, cmap: dict) -> dict:
    keys = docs_for(req, cmap)
    paths = paths_for(keys)
    manual = cmap.get("status", {}).get(req["id"])
    res = {"docs": keys, "paths": paths, "missing": [], "named": 0,
           "total": len(req["items"]), "overlap": None, "manual": manual}
    if not paths:
        res["state"] = "OPEN"
        res["missing"] = list(req["items"])
        return res
    corpus = Corpus(paths)
    aliases = cmap.get("aliases", {})
    if req["section"] == 47 and req["items"] and re.match(r"^\d+-.*\.md$", req["items"][0]):
        for it in req["items"]:
            if (ROOT / it).exists():
                res["named"] += 1
            else:
                res["missing"].append(it)
    elif req["question"] is not None:
        res["total"] = 1
        if re.search(rf"\bQ{req['question']}\b", corpus.raw):
            res["named"] = 1
        else:
            res["missing"].append(f"Q{req['question']}")
    elif req["items"]:
        for k, it in enumerate(req["items"]):
            if corpus.names(it, aliases.get(f"{req['id']}#{k + 1}")):
                res["named"] += 1
            else:
                res["missing"].append(it)
    else:
        res["overlap"] = corpus.overlap(req["lead"])
    if res["missing"]:
        res["state"] = "PARTIAL"
    elif res["overlap"] is not None and res["overlap"] < 0.7:
        res["state"] = "REVIEW"
    else:
        res["state"] = "ADDRESSED"
    if manual:
        res["state"] = manual["status"]
    return res


# ---------------------------------------------------------------- checks

def md_files() -> list[pathlib.Path]:
    return sorted(ROOT.rglob("*.md"))


def check_files() -> tuple[bool, str, list[str]]:
    names = required_names()
    missing = [n for n in names + TRACKING if not (ROOT / n).exists()]
    return (not missing,
            f"{len(names) + len(TRACKING) - len(missing)}/{len(names) + len(TRACKING)} required files exist",
            missing)


def check_substance() -> tuple[bool, str, list[str]]:
    bad = []
    files = doc_files()
    for key, p in files.items():
        text = p.read_text(encoding="utf-8")
        body = [l for l in text.split("\n") if l.strip()]
        heads = [l for l in body if l.startswith("## ")]
        low = text.lower()
        if len(body) < 40:
            bad.append(f"{p.name}: {len(body)} non-blank lines (floor 40)")
        if len(heads) < 3:
            bad.append(f"{p.name}: {len(heads)} second-level headings (floor 3)")
        for ph in PLACEHOLDERS:
            if ph in low:
                bad.append(f"{p.name}: placeholder marker '{ph}'")
    return (not bad, f"{len(files)} numbered documents have substance", bad)


def check_links() -> tuple[bool, str, list[str]]:
    """The same rule as qip-acceptance `every_internal_link_resolves`: any
    `](target)` not starting with http or # must exist relative to the file."""
    bad, seen = [], 0
    for p in md_files():
        text = p.read_text(encoding="utf-8")
        for m in re.finditer(r"\]\(([^)]*)\)", text):
            target = m.group(1)
            if target.startswith("http") or target.startswith("#"):
                continue
            seen += 1
            rel = target.split("#")[0]
            if not (p.parent / rel).exists():
                bad.append(f"{p.relative_to(ROOT)}: {target}")
    return (not bad, f"{seen} internal links resolve", bad)


def check_phrases() -> tuple[bool, str, list[str]]:
    bad = []
    for p in md_files():
        low = p.read_text(encoding="utf-8").lower()
        for ph in FORBIDDEN:
            if ph in low:
                bad.append(f"{p.relative_to(ROOT)}: '{ph}'")
    return (not bad, f"{len(md_files())} files free of the {len(FORBIDDEN)} refused phrases", bad)


def mermaid_blocks(text: str) -> list[str]:
    return re.findall(r"```mermaid\n(.*?)```", text, flags=re.S)


def check_mermaid() -> tuple[bool, str, list[str]]:
    bad, count = [], 0
    for key, p in doc_files().items():
        text = p.read_text(encoding="utf-8")
        blocks = mermaid_blocks(text)
        count += len(blocks)
        if not blocks and key not in MERMAID_EXEMPT:
            bad.append(f"{p.name}: no mermaid diagram")
        for n, b in enumerate(blocks, 1):
            first = next((l.strip() for l in b.split("\n") if l.strip()), "")
            if not first.startswith(MERMAID_KINDS):
                bad.append(f"{p.name} diagram {n}: unknown kind '{first[:30]}'")
            stripped = re.sub(r'"[^"\n]*"', '""', b)
            # Entity-relationship cardinalities (||--o{, }o--o{, }|..|{) are
            # single tokens whose braces do not pair; drop them before
            # counting, or every correct erDiagram is reported as broken.
            if first.startswith("erDiagram"):
                stripped = re.sub(r"[|}o]{1,2}(?:--|\.\.)[|{o]{1,2}", " ", stripped)
            for o, c in ("()", "[]", "{}"):
                if stripped.count(o) != stripped.count(c):
                    bad.append(f"{p.name} diagram {n}: unbalanced {o}{c}")
            if first.startswith(("flowchart", "graph")):
                # An unquoted label with punctuation is the classic silent
                # render failure on GitHub. Quote every label that is not
                # plain words.
                for lab in re.findall(r"\[([^\]\[\"(/\\]*)\]", stripped):
                    if not re.match(r"^[A-Za-z0-9 _.,:&+%'\-]*$", lab):
                        bad.append(f"{p.name} diagram {n}: quote the label [{lab[:40]}]")
                for lab in re.findall(r"\|([^|\"\n]*)\|", stripped):
                    if not re.match(r"^[A-Za-z0-9 _.,:&+%'\-]*$", lab):
                        bad.append(f"{p.name} diagram {n}: quote the edge label |{lab[:40]}|")
    return (not bad, f"{count} mermaid diagrams pass the structural lint", bad)


def existing_crates() -> set[str]:
    return {p.parent.name for p in (REPO / "backend" / "crates").glob("*/*/Cargo.toml")}


def check_names() -> tuple[bool, str, list[str]]:
    """Every `qip-…` name used in the set is an existing crate or a service the
    catalogue (document 102) declares. A name invented in one document and
    spelled differently in the next is how a design set stops being one."""
    files = doc_files()
    catalogue = files.get("102")
    declared = set()
    if catalogue and catalogue.exists():
        declared = set(re.findall(r"`(qip-[a-z0-9\-]+)`", catalogue.read_text(encoding="utf-8")))
    known = existing_crates() | declared
    bad, used = [], set()
    for p in md_files():
        for name in set(re.findall(r"\bqip-[a-z0-9]+(?:-[a-z0-9]+)*\b", p.read_text(encoding="utf-8"))):
            used.add(name)
            if name not in known:
                bad.append(f"{p.relative_to(ROOT)}: {name}")
    return (not bad, f"{len(used)} qip-* names are existing crates or catalogued services "
                     f"({len(declared - existing_crates())} proposed)", sorted(bad))


def check_privacy() -> tuple[bool, str, list[str]]:
    """The repository is public. No address, phone number or account
    identifier belongs in a design document."""
    bad = []
    pats = [r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+\.[A-Za-z]{2,}",
            r"(?<!\d)\(?\d{3}\)?[-. ]\d{3}[-. ]\d{4}(?!\d)",
            r"\b[0-9A-F]{6}-[0-9A-F]{6}-[0-9A-F]{6}\b"]
    for p in md_files() + [BRIEF]:
        text = p.read_text(encoding="utf-8")
        for pat in pats:
            for m in re.finditer(pat, text):
                bad.append(f"{p.relative_to(ROOT)}: {m.group(0)[:6]}… matches {pat[:18]}")
    return (not bad, "no address, phone number or billing identifier in the set", bad)


def table_rows(text: str, marker: str) -> list[list[str]]:
    """Rows of the first markdown table after the line containing `marker`."""
    lines = text.split("\n")
    try:
        start = next(i for i, l in enumerate(lines) if marker in l)
    except StopIteration:
        return []
    rows, in_table = [], False
    for l in lines[start + 1:]:
        if l.startswith("|"):
            cells = [c.strip() for c in l.strip().strip("|").split("|")]
            if set("".join(cells)) <= set("-: "):
                in_table = True
                continue
            if in_table:
                rows.append(cells)
        elif in_table:
            break
    return rows


def check_scorecard() -> tuple[bool, str, list[str]]:
    p = doc_files().get("99")
    if not p:
        return (False, "scorecard document 99 missing", ["99-Architecture-Scorecard.md"])
    text = p.read_text(encoding="utf-8")
    rows = table_rows(text, "<!-- scorecard:dimensions -->")
    bad = []
    if len(rows) != 33:
        bad.append(f"{len(rows)} dimensions scored, the brief names 33")
    sums = [0, 0, 0, 0]
    for r in rows:
        try:
            vals = [int(r[i]) for i in (2, 3, 4, 5)]
        except (ValueError, IndexError):
            bad.append(f"row not numeric: {r[:2]}")
            continue
        for k, v in enumerate(vals):
            if not 0 <= v <= 100:
                bad.append(f"score out of range in {r[1]}")
            sums[k] += v
    if rows and not bad:
        means = [Decimal(s) / Decimal(len(rows)) for s in sums]
        stated = re.search(r"<!-- scorecard:means (\S+) (\S+) (\S+) (\S+) -->", text)
        want = [str(m.quantize(Decimal("0.1"), rounding=ROUND_HALF_UP)) for m in means]
        if not stated or list(stated.groups()) != want:
            bad.append(f"stated means do not equal the computed {' '.join(want)}")
        for w in want:
            if w not in text.replace(stated.group(0) if stated else "", ""):
                bad.append(f"computed mean {w} is not quoted in the text")
    return (not bad, f"{len(rows)} dimensions, means recomputed from the table", bad)


def check_failures() -> tuple[bool, str, list[str]]:
    p = doc_files().get("97")
    if not p:
        return (False, "failure-scenario document 97 missing", ["97-Failure-Scenarios.md"])
    text = p.read_text(encoding="utf-8")
    ids, bad = [], []
    for l in text.split("\n"):
        if re.match(r"^\| F\d{2,3} \|", l):
            cells = [c.strip() for c in l.strip().strip("|").split("|")]
            ids.append(cells[0])
            if len(cells) < 11:
                bad.append(f"{cells[0]}: {len(cells) - 1} attributes, the brief asks for ten")
            if any(c == "" for c in cells):
                bad.append(f"{cells[0]}: empty cell")
    if len(ids) < 75:
        bad.append(f"{len(ids)} scenarios, the brief asks for at least 75")
    if len(ids) != len(set(ids)):
        bad.append("duplicate scenario identifiers")
    m = re.search(r"<!-- failstats:begin -->\n(.*?)\n<!-- failstats:end -->", text, flags=re.S)
    if not m:
        bad.append("no computed summary block; run: bp4.py failures")
    elif m.group(1).strip() != failures_block(text).strip():
        bad.append("summary block differs from the rows; run: bp4.py failures")
    return (not bad, f"{len(ids)} failure scenarios, ten attributes each, summary equals the rows", bad)


PROB_ORDER = ("Rare", "Unlikely", "Possible", "Likely", "Expected")


def failures_block(text: str) -> str:
    """Counts by probability and severity, taken from the rows themselves.

    A hand-written "most scenarios are minor" would drift from the table the
    first time a row was edited; this cannot."""
    grid: dict[tuple[str, str], list[str]] = {}
    rows = 0
    for l in text.split("\n"):
        if not re.match(r"^\| F\d{2,3} \|", l):
            continue
        cells = [c.strip() for c in l.strip().strip("|").split("|")]
        if len(cells) < 4:
            continue
        pm = re.search(r"\b(" + "|".join(PROB_ORDER) + r")\b", cells[2])
        sm = re.search(r"\bS([1-5])\b", cells[3])
        if not pm or not sm:
            raise SystemExit(f"failures: {cells[0]} has no probability class or severity")
        grid.setdefault((pm.group(1), "S" + sm.group(1)), []).append(cells[0])
        rows += 1
    sev = [f"S{i}" for i in range(1, 6)]
    out = [f"{rows} scenarios. Each is counted at the first probability class and the first severity "
           "its row states, which is its state in Version A where a row gives two.",
           "",
           "| Probability | " + " | ".join(sev) + " | Total |",
           "|---|" + "---|" * (len(sev) + 1)]
    for p in PROB_ORDER:
        counts = [len(grid.get((p, s), [])) for s in sev]
        out.append(f"| {p} | " + " | ".join(str(c) for c in counts) + f" | {sum(counts)} |")
    totals = [sum(len(grid.get((p, s), [])) for p in PROB_ORDER) for s in sev]
    out.append("| Total | " + " | ".join(str(c) for c in totals) + f" | {sum(totals)} |")
    out.append("")
    worst = sorted(i for (p, s), ids in grid.items() if s == "S5" for i in ids)
    hot = sorted(i for (p, s), ids in grid.items()
                 if s in ("S4", "S5") and p in ("Likely", "Expected") for i in ids)
    out.append(f"Existential (S5): {', '.join(worst) if worst else 'none'}.")
    out.append("")
    out.append(f"Severe or existential and at least likely: {', '.join(hot) if hot else 'none'}.")
    return "\n".join(out)


def cmd_failures(_args) -> int:
    p = doc_files().get("97")
    if not p:
        print("document 97 not written yet")
        return 1
    text = p.read_text(encoding="utf-8")
    new, n = re.subn(r"(<!-- failstats:begin -->\n)(?:.*?\n)??(<!-- failstats:end -->)",
                     lambda m: m.group(1) + failures_block(text) + "\n" + m.group(2), text, flags=re.S)
    if not n:
        print(f"{p.name}: no failstats markers; nothing written")
        return 1
    p.write_text(new, encoding="utf-8")
    print(f"wrote the summary block in {p.name}")
    return 0


# ---------------------------------------------------------------- finops

def money(x: Decimal) -> str:
    q = x.quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)
    s = f"{q:,.2f}"
    return "$" + (s[:-3] if s.endswith(".00") else s)


def finops_block() -> str:
    """Scenario tables as arithmetic over finops-inputs.json. Nothing here is
    a price the review invented: every unit price carries its source class in
    the inputs file, and an allocation is the review's recommendation, shown
    as such."""
    d = json.loads(FINOPS_INPUTS.read_text(encoding="utf-8"))
    out = []
    prices = d["token_prices_usd_per_million"]
    out.append("| Budget / month | " + " | ".join(c["name"] for c in d["categories"]) + " | Sum |")
    out.append("|---|" + "---|" * (len(d["categories"]) + 1))
    for sc in d["scenarios"]:
        total = Decimal(sc["budget"])
        cells, s = [], Decimal(0)
        for c in d["categories"]:
            v = Decimal(str(sc["allocation"][c["key"]]))
            s += v
            cells.append(f"{money(v)} ({(v / total * 100).quantize(Decimal('1'), rounding=ROUND_HALF_UP)}%)")
        if s != total:
            raise SystemExit(f"finops: scenario {sc['budget']} allocates {s}, not {total}")
        out.append(f"| {money(total)} | " + " | ".join(cells) + f" | {money(s)} |")
    out.append("")
    out.append("| Budget / month | Model spend | " + " | ".join(
        f"{m['name']} tokens bought (M in + M out)" for m in d["mix_models"]) + " |")
    out.append("|---|---|" + "---|" * len(d["mix_models"]))
    ratio = Decimal(str(d["input_to_output_ratio"]))
    for sc in d["scenarios"]:
        spend = Decimal(str(sc["allocation"]["models"]))
        cells = []
        for m in d["mix_models"]:
            pin = Decimal(str(prices[m["key"]]["input"]))
            pout = Decimal(str(prices[m["key"]]["output"]))
            # spend = out_tokens * (ratio * pin + pout)  (millions)
            mout = spend / (ratio * pin + pout)
            cells.append(f"{(mout * ratio).quantize(Decimal('0.1'))} + {mout.quantize(Decimal('0.01'))}")
        out.append(f"| {money(Decimal(sc['budget']))} | {money(spend)} | " + " | ".join(cells) + " |")
    out.append("")
    out.append("| Budget / month | Annual cost | Capital that a 4.46% risk-free yield needs to cover it | "
               "Revenue needed at 70% gross margin |")
    out.append("|---|---|---|---|")
    rf = Decimal(str(d["risk_free_rate"]))
    gm = Decimal(str(d["gross_margin_assumption"]))
    for sc in d["scenarios"]:
        b = Decimal(sc["budget"])
        out.append(f"| {money(b)} | {money(b * 12)} | {money(b * 12 / rf)} | {money(b / gm)} / month |")
    sens = d.get("sensitivity")
    if sens:
        # How far the same dollars go depends more on the shape of the work
        # than on the tier: the share of input that is a cache read, whether
        # the call can wait for a batch, and how much is read per token
        # written. Cache writes are left out, so the cached columns flatter.
        sc = next(s for s in d["scenarios"] if s["budget"] == sens["scenario"])
        spend = Decimal(str(sc["allocation"]["models"]))
        pin = Decimal(str(prices[sens["model"]]["input"]))
        pout = Decimal(str(prices[sens["model"]]["output"]))
        share = Decimal(str(sens["cache_read_share"]))
        mult = Decimal(str(sens["cache_read_multiplier"]))
        batch = Decimal(str(sens["batch_discount"]))
        cached_in = pin * (share * mult + (1 - share))
        out.append("")
        out.append(f"| Input tokens per output token | Output tokens for {money(spend)} at list price (M) | "
                   f"With {int(share * 100)}% of input read from cache (M) | Cached and batched (M) |")
        out.append("|---|---|---|---|")
        q = Decimal("0.01")
        for r in sens["ratios"]:
            r = Decimal(str(r))
            a = spend / (r * pin + pout)
            b = spend / (r * cached_in + pout)
            c = spend / ((r * cached_in + pout) * batch)
            out.append(f"| {r} | {a.quantize(q)} | {b.quantize(q)} | {c.quantize(q)} |")
    return "\n".join(out)


def check_finops() -> tuple[bool, str, list[str]]:
    p = doc_files().get("93")
    if not p or not FINOPS_INPUTS.exists():
        return (False, "FinOps document 93 or its inputs missing", ["93-FinOps.md"])
    text = p.read_text(encoding="utf-8")
    m = re.search(r"<!-- finops:begin -->\n(.*?)\n<!-- finops:end -->", text, flags=re.S)
    if not m:
        return (False, "93-FinOps.md has no computed block", ["markers missing"])
    ok = m.group(1).strip() == finops_block().strip()
    return (ok, "FinOps scenario tables equal the arithmetic of finops-inputs.json",
            [] if ok else ["run: bp4.py finops"])


# ---------------------------------------------------------------- deal model

DEAL_INPUTS = ROOT / "tools" / "deal-inputs.json"


def _payment_factor(rate: Decimal, years: int) -> Decimal:
    """Monthly payment per dollar borrowed on a level-payment loan."""
    if years <= 0:
        return Decimal(0)
    m = rate / 12
    if m == 0:
        return Decimal(1) / (years * 12)
    return m / (1 - (1 + m) ** (-years * 12))


def _balance_after(principal: Decimal, rate: Decimal, years: int, paid_years: int) -> Decimal:
    m = rate / 12
    pay = principal * _payment_factor(rate, years)
    k = paid_years * 12
    if m == 0:
        return principal - pay * k
    return principal * (1 + m) ** k - pay * (((1 + m) ** k - 1) / m)


def deal_block() -> str:
    """Financing tables as arithmetic over deal-inputs.json.

    The point of computing these is that a coverage ratio written in prose is
    an opinion, and the commonest error in a small acquisition is a coverage
    ratio that forgot the owner has to be paid."""
    d = json.loads(DEAL_INPUTS.read_text(encoding="utf-8"))
    s = d["small_deal"]
    sde = Decimal(str(s["seller_discretionary_earnings"]["value"]))
    mult = Decimal(str(s["cash_flow_multiple"]["value"]))
    cov = Decimal(str(s["minimum_coverage"]["value"]))
    eq = Decimal(str(s["minimum_equity_share"]["value"]))
    term = int(s["term_years"]["value"])
    rates = [Decimal(str(r)) for r in s["rate_grid"]["value"]]
    pays = [Decimal(str(x)) for x in s["owner_pay_grid"]["value"]]
    base_rate = Decimal(str(s["base_rate"]))
    base_pay = Decimal(str(s["base_owner_pay"]))
    price = sde * mult
    loan = price * (1 - eq)
    q2, q0 = Decimal("0.01"), Decimal("1")

    def pct(x: Decimal) -> str:
        return f"{(x * 100).quantize(q0, rounding=ROUND_HALF_UP)}%"

    def ratio(x: Decimal) -> str:
        return f"{x.quantize(q2, rounding=ROUND_HALF_UP)}x"

    def usd(x: Decimal) -> str:
        x = x.quantize(q0, rounding=ROUND_HALF_UP)
        return f"-{money(-x)}" if x < 0 else money(x)

    out = []
    out.append("| Item | Value | Basis |")
    out.append("|---|---|---|")
    out.append(f"| Seller's discretionary earnings | {usd(sde)} | {s['seller_discretionary_earnings']['source']} |")
    out.append(f"| Purchase price at {mult} times earnings | {usd(price)} | {s['cash_flow_multiple']['source']} |")
    out.append(f"| Equity injection at {pct(eq)} | {usd(price * eq)} | {s['minimum_equity_share']['source']} |")
    out.append(f"| Senior loan at {pct(1 - eq)} | {usd(loan)} | the remainder |")
    out.append(f"| Term | {term} years, level monthly payments | {s['term_years']['source']} |")
    out.append("")
    out.append("| Rate (illustrative) | Monthly payment | Annual debt service | " + " | ".join(
        f"Coverage if the owner is paid {usd(p)}" for p in pays) + " |")
    out.append("|---|---|---|" + "---|" * len(pays))
    for r in rates:
        ads = loan * _payment_factor(r, term) * 12
        cells = []
        for p in pays:
            c = (sde - p) / ads
            cells.append(f"{ratio(c)}{'' if c >= cov else ' fails'}")
        out.append(f"| {pct(r)} | {usd(ads / 12)} | {usd(ads)} | " + " | ".join(cells) + " |")
    out.append("")
    out.append(f"| Rate (illustrative) | Largest annual debt service at {cov}x | Largest loan | "
               f"Maximum supportable purchase price | As a multiple of earnings |")
    out.append("|---|---|---|---|---|")
    for r in rates:
        max_ads = (sde - base_pay) / cov
        max_loan = max_ads / 12 / _payment_factor(r, term)
        max_price = max_loan / (1 - eq)
        out.append(f"| {pct(r)} | {usd(max_ads)} | {usd(max_loan)} | {usd(max_price)} | "
                   f"{(max_price / sde).quantize(q2, rounding=ROUND_HALF_UP)} |")
    out.append("")
    ads = loan * _payment_factor(base_rate, term) * 12
    out.append("| Earnings decline | Earnings | Coverage | Cash left after the owner's pay and the debt | Result |")
    out.append("|---|---|---|---|---|")
    for dec in s["earnings_declines"]:
        dec = Decimal(str(dec))
        e = sde * (1 - dec)
        c = (e - base_pay) / ads
        left = e - base_pay - ads
        res = "holds" if c >= cov else ("covenant breach, still pays" if left >= 0 else "cannot pay both")
        out.append(f"| {pct(dec)} | {usd(e)} | {ratio(c)} | {usd(left)} | {res} |")
    out.append("")
    out.append("| Scenario | Buyer cash | Outside equity | Senior debt | Seller note | Year-one debt service | "
               "Coverage | Cash to equity after pay and debt | Personally guaranteed |")
    out.append("|---|---|---|---|---|---|---|---|---|")
    for sc in d["scenarios"]:
        sh = [Decimal(str(sc[k])) for k in ("buyer", "investors", "senior", "seller")]
        if sum(sh) != 1:
            raise SystemExit(f"deal: scenario {sc['name']} shares sum to {sum(sh)}, not 1")
        b, inv, sen, sel = (price * x for x in sh)
        ds = sen * _payment_factor(base_rate, int(sc["senior_term"])) * 12
        if not sc["seller_standby"]:
            ds += sel * _payment_factor(base_rate, int(sc["seller_term"])) * 12
        cover = ratio((sde - base_pay) / ds) if ds else "no debt"
        left = sde - base_pay - ds
        name = sc["name"]
        out.append(f"| {name} | {usd(b)} | {usd(inv)} | {usd(sen)} | {usd(sel)}"
                   f"{' on standby' if sc['seller_standby'] else ''} | {usd(ds)} | {cover} | {usd(left)} | "
                   f"{usd(sen) if sc['guaranteed'] else 'none assumed'} |")
        rf = sc.get("refinance")
        if rf:
            bal = _balance_after(sel, base_rate, int(sc["seller_term"]), int(rf["after_years"]))
            ds2 = bal * _payment_factor(base_rate, int(rf["term"])) * 12
            out.append(f"| — after refinancing in year {rf['after_years']} | — | — | {usd(bal)} | $0 | {usd(ds2)} | "
                       f"{ratio((sde - base_pay) / ds2)} | {usd(sde - base_pay - ds2)} | {usd(bal)} |")
    out.append("")
    lg = d["large_deal"]
    rev = Decimal(str(lg["revenue"]["value"]))
    lm = Decimal(str(lg["multiple"]["value"]))
    cap = Decimal(str(lg["programme_loan_cap"]["value"]))
    lr = Decimal(str(lg["rate"]))
    lt = int(lg["term_years"])
    out.append("| Earnings margin (illustrative) | Earnings | Price at "
               f"{lm} times | Programme loan cap | Minimum {pct(eq)} equity | Still to fund | "
               "Debt service on the capped loan | Coverage before any other debt |")
    out.append("|---|---|---|---|---|---|---|---|")
    for mg in lg["margin_grid"]["value"]:
        mg = Decimal(str(mg))
        e = rev * mg
        pr = e * lm
        need = pr - cap - pr * eq
        ds = cap * _payment_factor(lr, lt) * 12
        out.append(f"| {pct(mg)} | {usd(e)} | {usd(pr)} | {usd(cap)} | {usd(pr * eq)} | "
                   f"{usd(need if need > 0 else Decimal(0))} | {usd(ds)} | {ratio(e / ds)} |")
    return "\n".join(out)


def valuation_block() -> str:
    """What stated earnings are worth once part of them fails to verify.

    Computed because the sentence "add-backs matter" persuades nobody, and a
    table showing that a tenth of the earnings failing to verify turns a deal
    that passed the lender's test into one that fails it does."""
    d = json.loads(DEAL_INPUTS.read_text(encoding="utf-8"))
    s = d["small_deal"]
    sde = Decimal(str(s["seller_discretionary_earnings"]["value"]))
    mult = Decimal(str(s["cash_flow_multiple"]["value"]))
    cov = Decimal(str(s["minimum_coverage"]["value"]))
    eq = Decimal(str(s["minimum_equity_share"]["value"]))
    term = int(s["term_years"]["value"])
    rate = Decimal(str(s["base_rate"]))
    pay = Decimal(str(s["base_owner_pay"]))
    asking = sde * mult
    ads_asking = asking * (1 - eq) * _payment_factor(rate, term) * 12
    q2, q0 = Decimal("0.01"), Decimal("1")

    def usd(x: Decimal) -> str:
        x = x.quantize(q0, rounding=ROUND_HALF_UP)
        return f"-{money(-x)}" if x < 0 else money(x)

    out = [f"Asking price: {usd(asking)}, which is {mult} times stated earnings of {usd(sde)}. "
           f"Financing as in [55](55-Acquisition-Financing.md): {int(eq * 100)}% equity, {term} years, "
           f"{int(rate * 100)}% (illustrative), owner paid {usd(pay)}.",
           "",
           "| Stated earnings that do not verify | Verified earnings | Value at the market multiple | "
           "Maximum supportable purchase price | Overpayment at the asking price | "
           "Coverage if bought at the asking price |",
           "|---|---|---|---|---|---|"]
    for sh in d["valuation"]["unverified_shares"]["value"]:
        sh = Decimal(str(sh))
        ver = sde * (1 - sh)
        val = ver * mult
        max_price = ((ver - pay) / cov) / 12 / _payment_factor(rate, term) / (1 - eq)
        c = (ver - pay) / ads_asking
        out.append(f"| {int(sh * 100)}% | {usd(ver)} | {usd(val)} | {usd(max_price)} | {usd(asking - val)} | "
                   f"{c.quantize(q2, rounding=ROUND_HALF_UP)}x{'' if c >= cov else ' fails'} |")
    return "\n".join(out)


def hurdle_block() -> str:
    """What a risky use of capital must return to match cash.

    A proposal is always compared with doing nothing, and "doing nothing"
    has a price: the bill rate. Without the table the comparison is made in
    adjectives, and adjectives always favour the exciting option."""
    d = json.loads(DEAL_INPUTS.read_text(encoding="utf-8"))
    fin = json.loads(FINOPS_INPUTS.read_text(encoding="utf-8"))
    h = Decimal(str(fin["risk_free_rate"]))
    probs = [Decimal(str(x)) for x in d["hurdle"]["probabilities"]["value"]]
    years = [int(x) for x in d["hurdle"]["years"]["value"]]
    q1, q0 = Decimal("0.1"), Decimal("1")
    out = [f"Hurdle: {(h * 100).quantize(Decimal('0.01'))}% a year (`R-33`). The use of capital either "
           "pays once, after the stated years, or returns nothing. The cell is the multiple of the money "
           "put in that the payoff must reach for the expected result to equal holding bills. A buyer who "
           "dislikes losses needs more.",
           "",
           "| Chance it pays | " + " | ".join(f"After {y} year{'s' if y > 1 else ''}" for y in years) + " |",
           "|---|" + "---|" * len(years)]
    for p in probs:
        cells = []
        for y in years:
            need = (1 + h) ** y / p
            cells.append(f"{need.quantize(Decimal('0.01'), rounding=ROUND_HALF_UP)} times")
        out.append(f"| {(p * 100).quantize(q0)}% | " + " | ".join(cells) + " |")
    out.append("")
    out.append("| Platform budget a month | Cost a year | Capital that earns the same at the hurdle |")
    out.append("|---|---|---|")
    for name in d["hurdle"]["platform_scenarios"]["value"]:
        m = Decimal(name)
        out.append(f"| {money(m)} | {money(m * 12)} | {money((m * 12 / h).quantize(q0, rounding=ROUND_HALF_UP))} |")
    return "\n".join(out)


COMPUTED_BLOCKS = (("55", "dealmodel", deal_block), ("49", "valuation", valuation_block),
                   ("73", "hurdle", hurdle_block))


def check_dealmodel() -> tuple[bool, str, list[str]]:
    if not DEAL_INPUTS.exists():
        return (False, "deal-inputs.json missing", ["tools/deal-inputs.json"])
    bad = []
    for key, marker, fn in COMPUTED_BLOCKS:
        p = doc_files().get(key)
        if not p:
            bad.append(f"document {key} missing")
            continue
        m = re.search(rf"<!-- {marker}:begin -->\n(.*?)\n<!-- {marker}:end -->",
                      p.read_text(encoding="utf-8"), flags=re.S)
        if not m:
            bad.append(f"{p.name}: no {marker} block")
        elif m.group(1).strip() != fn().strip():
            bad.append(f"{p.name}: {marker} block differs from the arithmetic; run: bp4.py deal")
    return (not bad, "financing, valuation and hurdle tables equal the arithmetic of their inputs", bad)


def cmd_deal(_args) -> int:
    rc = 0
    for key, marker, fn in COMPUTED_BLOCKS:
        p = doc_files().get(key)
        if not p:
            print(f"document {key} not written yet; skipped")
            continue
        text = p.read_text(encoding="utf-8")
        new, n = re.subn(rf"(<!-- {marker}:begin -->\n)(?:.*?\n)??(<!-- {marker}:end -->)",
                         lambda m, fn=fn: m.group(1) + fn() + "\n" + m.group(2), text, flags=re.S)
        if not n:
            print(f"{p.name}: no {marker} markers; nothing written")
            rc = 1
            continue
        p.write_text(new, encoding="utf-8")
        print(f"wrote the {marker} block in {p.name}")
    return rc


# ---------------------------------------------------------------- crates

CRATES_DIR = ROOT.parent.parent / "backend" / "crates"
CRATE_CLASSES = ROOT / "tools" / "crate-classes.json"
CLASS_ORDER = ("CORE", "SUPPORT", "DORMANT")


def crate_facts() -> dict[str, dict]:
    """Size, tests and dependencies of every crate, read from the tree.

    The document that classifies the crates quotes these, and a number that
    was typed instead of measured is how this repository's own instructions
    came to say "thirteen suites" when there were twenty-one."""
    facts: dict[str, dict] = {}
    for manifest in sorted(CRATES_DIR.glob("*/*/Cargo.toml")):
        lines = tests = 0
        for f in manifest.parent.rglob("*.rs"):
            if "target" in f.parts:
                continue
            body = f.read_text(encoding="utf-8", errors="replace")
            lines += body.count("\n")
            tests += sum(1 for line in body.split("\n") if "#[test]" in line)
        deps, section = set(), ""
        for l in manifest.read_text(encoding="utf-8").split("\n"):
            s = l.strip()
            m = re.match(r"^\[(.+)\]$", s)
            if m:
                section = m.group(1)
                continue
            m = re.match(r"^(qip-[a-z0-9\-]+)\s*[=.]", s)
            if m and "dependencies" in section and "dev-dependencies" not in section:
                deps.add(m.group(1))
        facts[manifest.parent.name] = {"group": manifest.parent.parent.name, "lines": lines,
                                       "tests": tests, "deps": deps}
    return facts


def _closure(facts: dict[str, dict], root: str) -> set[str]:
    seen, stack = set(), [root]
    while stack:
        for dep in facts.get(stack.pop(), {}).get("deps", ()):
            if dep not in seen:
                seen.add(dep)
                stack.append(dep)
    return seen


def crates_block() -> str:
    facts = crate_facts()
    classes = json.loads(CRATE_CLASSES.read_text(encoding="utf-8"))
    kernel = _closure(facts, "qip-kernel")
    dependents = {c: sum(1 for f in facts.values() if c in f["deps"]) for c in facts}
    total = sum(f["lines"] for f in facts.values())
    out = ["| Class | Crates | Lines | Share of lines | Tests |", "|---|---|---|---|---|"]
    for k in CLASS_ORDER:
        cs = [c for c in facts if classes.get(c, {}).get("class") == k]
        ln = sum(facts[c]["lines"] for c in cs)
        share = (Decimal(ln) * 100 / Decimal(total)).quantize(Decimal("0.1"), rounding=ROUND_HALF_UP)
        out.append(f"| {k} | {len(cs)} | {ln:,} | {share}% | {sum(facts[c]['tests'] for c in cs):,} |")
    out.append(f"| All | {len(facts)} | {total:,} | 100.0% | {sum(f['tests'] for f in facts.values()):,} |")
    out.append("")
    out.append("| Binary | Workspace crates it links |")
    out.append("|---|---|")
    for app in sorted(c for c, f in facts.items() if f["group"] == "apps"):
        out.append(f"| `{app}` | {len(_closure(facts, app))} |")
    for k in CLASS_ORDER:
        out.append("")
        out.append(f"**{k}**")
        out.append("")
        out.append("| Crate | Group | Lines | Tests | Kernel links it | Crates that depend on it | Disposition | Service | Note |")
        out.append("|---|---|---|---|---|---|---|---|---|")
        for c in sorted(facts, key=lambda c: (facts[c]["group"], c)):
            v = classes.get(c)
            if not v or v["class"] != k:
                continue
            out.append(f"| `{c}` | {facts[c]['group']} | {facts[c]['lines']:,} | {facts[c]['tests']:,} | "
                       f"{'yes' if c in kernel else 'no'} | {dependents[c]} | {v['disposition']} | "
                       f"{v['service'] if v['service'] != '—' else '—'} | {v['note'] or '—'} |")
    return "\n".join(out)


def check_crates() -> tuple[bool, str, list[str]]:
    """Every crate on disk is classified, and the document shows that class.

    Line counts are deliberately not compared: they change with every commit
    and a gate that failed on each one would be switched off within a week."""
    if not CRATE_CLASSES.exists():
        return (False, "crate-classes.json missing", ["tools/crate-classes.json"])
    classes = json.loads(CRATE_CLASSES.read_text(encoding="utf-8"))
    on_disk = {m.parent.name for m in CRATES_DIR.glob("*/*/Cargo.toml")}
    bad = [f"on disk, not classified: {c}" for c in sorted(on_disk - set(classes))]
    bad += [f"classified, not on disk: {c}" for c in sorted(set(classes) - on_disk)]
    bad += [f"{c}: unknown class {v['class']}" for c, v in classes.items() if v["class"] not in CLASS_ORDER]
    p = doc_files().get("106")
    if not p:
        bad.append("document 106 missing")
    else:
        text = p.read_text(encoding="utf-8")
        section = ""
        shown: dict[str, str] = {}
        for l in text.split("\n"):
            m = re.match(r"^\*\*(CORE|SUPPORT|DORMANT)\*\*$", l.strip())
            if m:
                section = m.group(1)
            m = re.match(r"^\| `(qip-[a-z0-9\-]+)` \|", l)
            if m and section:
                shown[m.group(1)] = section
        for c, v in classes.items():
            if shown.get(c) != v["class"]:
                bad.append(f"{c}: classified {v['class']}, document shows {shown.get(c, 'nothing')}")
    return (not bad, f"{len(on_disk)} crates on disk, each classified and shown in its class", bad)


def cmd_crates(_args) -> int:
    p = doc_files().get("106")
    if not p:
        print(crates_block())
        return 0
    text = p.read_text(encoding="utf-8")
    new, n = re.subn(r"(<!-- crates:begin -->\n)(?:.*?\n)??(<!-- crates:end -->)",
                     lambda m: m.group(1) + crates_block() + "\n" + m.group(2), text, flags=re.S)
    if not n:
        print(f"{p.name}: no crates markers; nothing written")
        return 1
    p.write_text(new, encoding="utf-8")
    print(f"wrote the crates block in {p.name}")
    return 0


# ---------------------------------------------------------------- matrix

def esc(s: str) -> str:
    return s.replace("|", "/").replace("\n", " ")


def matrix_text() -> str:
    cmap = load_map()
    reqs = requirements()
    files = doc_files()
    meta = cmap.get("section_meta", {})
    counts: dict[str, int] = {}
    body, cur = [], None
    items_total = items_named = 0
    for r in reqs:
        a = assess(r, cmap)
        counts[a["state"]] = counts.get(a["state"], 0) + 1
        items_total += a["total"]
        items_named += a["named"]
        if r["section"] != cur:
            cur = r["section"]
            m = meta.get(str(cur), {})
            body.append("")
            body.append(f"## Section {cur} — {r['section_title'].title() if cur else 'Preamble'}")
            body.append("")
            body.append(f"Implementation in the repository today: {m.get('implementation', 'see document 02')}. "
                        f"Depends on: {m.get('depends', 'nothing outside this set')}.")
            body.append("")
            body.append("| ID | Requirement | Status | Evidence | Document | Outstanding work | Validation |")
            body.append("|---|---|---|---|---|---|---|")
        text = (r["label"] + ": " if r["label"] else "") + (r["lead"] or "(list)")
        if len(text) > 150:
            text = text[:147] + "…"
        if r["items"]:
            text += f" ({len(r['items'])} items)"
        links = ", ".join(
            f"[{k}]({files[k].name})" if k in files else f"[{k}]({k if k.endswith('.md') else k + '.md'})"
            for k in a["docs"] if k in files or (ROOT / k).exists() or (ROOT / f"{k}.md").exists()
        ) or "none yet"
        if a["question"] if "question" in a else False:
            pass
        if r["question"] is not None:
            ev = f"answer Q{r['question']} present" if a["named"] else "answer missing"
            val = "checked: answer marker"
        elif r["items"]:
            ev = f"{a['named']}/{a['total']} items named"
            val = "checked: every item named" if not a["missing"] else "checked: items missing"
        else:
            ev = f"term overlap {int(a['overlap'] * 100)}%" if a["overlap"] is not None else "no document"
            val = "heuristic: term overlap" if a["overlap"] is not None and a["overlap"] >= 0.7 \
                else "heuristic below 70%: read by hand"
        out = m.get("outstanding", "Design only; build per roadmap (107)") if (m := meta.get(str(cur), {})) is not None else ""
        if a["missing"]:
            out = "Not yet named: " + "; ".join(a["missing"][:4]) + \
                  (f" (+{len(a['missing']) - 4})" if len(a["missing"]) > 4 else "")
        if a["manual"]:
            out = a["manual"].get("note", out)
            val = "manual: " + a["manual"].get("basis", "reviewed by hand")
        body.append(f"| {r['id']} | {esc(text)} | {a['state']} | {ev} | {links} | {esc(out)} | {val} |")
    digest = hashlib.sha256(BRIEF.read_bytes()).hexdigest()
    head = [
        "# Requirements matrix",
        "",
        "Generated by `tools/bp4.py matrix` from the preserved brief. **Do not edit by hand**: edit the",
        "documents or `tools/coverage-map.json` and regenerate. `bp4.py check` fails when this file is stale.",
        "",
        f"- Source: [`source/review-brief-2026-12-30.txt`](source/review-brief-2026-12-30.txt), SHA-256 `{digest}`.",
        f"- Requirements: **{len(reqs)}** (one per directive paragraph, per list with its lead-in, and per",
        f"  final-review question). List items inside them: **{items_total}**, of which **{items_named}** are named",
        "  in the document their section maps to.",
        "- Status counts: " + ", ".join(f"**{k}** {v}" for k, v in sorted(counts.items())) + ".",
        "",
        "## How to read a row",
        "",
        "| Column | Meaning |",
        "|---|---|",
        "| Status | `ADDRESSED`: the mapped document exists and names every item. `PARTIAL`: items are missing. "
        "`REVIEW`: a directive whose words overlap the mapped document by less than 70%, so a person must "
        "read it. `OPEN`: no document yet. `DECLINED`, `OWNER-DECISION` and `DEFERRED` are set by hand in "
        "the coverage map with a reason. |",
        "| Evidence | What the checker counted. It proves a term was addressed, not that the design is right. |",
        "| Outstanding work | What still has to happen. For an addressed requirement this is the build, which "
        "the roadmap in [107](107-Implementation-Roadmap.md) orders. |",
        "| Validation | `checked` rows are verified mechanically on every run. `heuristic` rows are a word "
        "overlap. `manual` rows were read by the reviewer and carry the basis. |",
        "",
        "Dependencies are stated once per section, above its table, with the state of the implementation.",
    ]
    return "\n".join(head + body) + "\n"


def check_matrix() -> tuple[bool, str, list[str]]:
    if not MATRIX.exists():
        return (False, "requirements-matrix.md missing", ["run: bp4.py matrix"])
    ok = MATRIX.read_text(encoding="utf-8") == matrix_text()
    return (ok, "requirements-matrix.md equals what the brief and the documents generate",
            [] if ok else ["stale: run bp4.py matrix"])


def check_coverage() -> tuple[bool, str, list[str]]:
    cmap = load_map()
    reqs = requirements()
    bad, named, total, states = [], 0, 0, {}
    for r in reqs:
        a = assess(r, cmap)
        named += a["named"]
        total += a["total"]
        states[a["state"]] = states.get(a["state"], 0) + 1
        if a["state"] in ("PARTIAL", "OPEN", "REVIEW"):
            what = "; ".join(a["missing"][:3]) if a["missing"] else \
                (f"overlap {int(a['overlap'] * 100)}%" if a["overlap"] is not None else "no document")
            bad.append(f"{r['id']} {a['state']} -> {','.join(a['docs']) or '?'}: {what}"
                       + (f" (+{len(a['missing']) - 3})" if len(a["missing"]) > 3 else ""))
    summary = ", ".join(f"{k} {v}" for k, v in sorted(states.items()))
    return (not bad, f"{len(reqs)} requirements ({summary}); {named}/{total} brief items named", bad)


# ---------------------------------------------------------------- harvest

SCHEMAS = "ctl|id|gov|data|know|res|ai|sim|fin|risk|acct|acq|ops|eng|obs"
ROW_KINDS = {
    "event": re.compile(r"^`(evt\.[a-z]+\.[a-z0-9\-]+\.v\d+)`$"),
    "api": re.compile(r"^`((?:GET|POST|PUT|PATCH|DELETE) /v1/[a-z0-9/\-{}_]+)`$"),
    "table": re.compile(rf"^`((?:{SCHEMAS})\.[a-z_0-9]+)`$"),
    "question": re.compile(r"^(Q-\d+)$"),
}
GENERATED = {"event": "104", "api": "103", "table": "105", "question": "113"}


def harvest(kind: str) -> list[tuple[str, list[str], str, str]]:
    """Rows of a kind, declared in the capability document that owns them.

    A capability document declares the events, paths and tables it owns in its
    own contracts section, and the three reference documents are indexes built
    from those rows. One owner per contract is the point: a path defined in
    two places is two paths the first time one of them changes."""
    rx, home = ROW_KINDS[kind], GENERATED[kind]
    out = []
    for key, p in doc_files().items():
        if key == home:
            continue
        for line in p.read_text(encoding="utf-8").split("\n"):
            if not line.startswith("|"):
                continue
            cells = [c.strip() for c in line.strip().strip("|").split("|")]
            m = rx.match(cells[0]) if cells else None
            if m:
                out.append((m.group(1), cells[1:], key, p.name))
    return out


def generated_block(kind: str) -> str:
    rows = harvest(kind)
    if kind == "api":
        rows.sort(key=lambda r: (r[0].split(" ", 1)[1], r[0]))
    elif kind == "question":
        rows.sort(key=lambda r: int(r[0].split("-")[1]))
    else:
        rows.sort(key=lambda r: r[0])
    head = {
        "event": "| Event | Emitted by | Payload | Consumers | Owning document |",
        "api": "| Method and path | Purpose | Level | Payload | Owning document |",
        "table": "| Table | Key columns | Owner | Classification | Owning document |",
        "question": "| ID | Question | Who answers | Blocks | Raised in |",
    }[kind]
    width = head.count("|") - 1
    out = [head, "|" + "---|" * width]
    for name, cells, key, fname in rows:
        cells = (cells + [""] * 3)[:3]
        first = name if kind == "question" else f"`{name}`"
        out.append(f"| {first} | " + " | ".join(esc(c) for c in cells) + f" | [{key}]({fname}) |")
    out.append("")
    out.append(f"{len(rows)} rows, harvested from {len({r[2] for r in rows})} documents.")
    return "\n".join(out)


def block_pattern(kind: str):
    return re.compile(rf"(<!-- {kind}s:begin -->\n)(?:.*?\n)??(<!-- {kind}s:end -->)", flags=re.S)


def check_contracts() -> tuple[bool, str, list[str]]:
    bad, n = [], 0
    files = doc_files()
    for kind, home in GENERATED.items():
        rows = harvest(kind)
        n += len(rows)
        names = [r[0] for r in rows]
        for dup in sorted({x for x in names if names.count(x) > 1}):
            owners = sorted({r[2] for r in rows if r[0] == dup})
            bad.append(f"{kind} {dup} declared {names.count(dup)} times (documents {', '.join(owners)})")
        p = files.get(home)
        if not p:
            bad.append(f"document {home} missing")
            continue
        m = block_pattern(kind).search(p.read_text(encoding="utf-8"))
        if not m:
            bad.append(f"{p.name}: no generated {kind} block")
        elif p.read_text(encoding="utf-8")[m.start():m.end()] != m.group(1) + generated_block(kind) + "\n" + m.group(2):
            bad.append(f"{p.name}: generated {kind} block is stale (run bp4.py contracts)")
    return (not bad, f"{n} events, paths, tables and questions each declared once and indexed", bad)


def check_refs() -> tuple[bool, str, list[str]]:
    """Every identifier cited anywhere is defined in its home document."""
    files = doc_files()

    def text_of(name: str) -> str:
        p = files.get(name) or (ROOT / name)
        return p.read_text(encoding="utf-8") if p and p.exists() else ""

    reg = text_of("decision-register.md")
    homes = {
        r"\bOD-\d{2}\b": set(re.findall(r"^\| (OD-\d{2}) \|", reg, flags=re.M)),
        r"\bBP4-D\d{2}\b": set(re.findall(r"^\| (BP4-D\d{2}) \|", reg, flags=re.M)),
        r"\bR-\d{2}\b": set(re.findall(r"^\| (R-\d{2}) \|", text_of("112"), flags=re.M)),
        r"\bF\d{2,3}\b": set(re.findall(r"^\| (F\d{2,3}) \|", text_of("97"), flags=re.M)),
        r"\bQ-\d+\b": {r[0] for r in harvest("question")}
        | set(re.findall(r"^\| (Q-\d+) \|", text_of("113"), flags=re.M)),
        r"\bsvc\.[a-z]+\.[a-z\-]+\b": set(re.findall(r"`(svc\.[a-z]+\.[a-z\-]+)`", text_of("102"))),
        r"\bevt\.[a-z]+\.[a-z0-9\-]+\.v\d+\b": {r[0] for r in harvest("event")},
    }
    bad, cited = [], 0
    for p in md_files():
        # The matrix is generated, and the authoring guide quotes example
        # identifiers that are deliberately not real ones.
        if p.name == "requirements-matrix.md" or p.parent.name == "tools":
            continue
        text = p.read_text(encoding="utf-8")
        for pat, known in homes.items():
            for tok in sorted(set(re.findall(pat, text))):
                cited += 1
                if tok not in known:
                    bad.append(f"{p.relative_to(ROOT)}: {tok} is not defined in its home document")
    return (not bad, f"{cited} identifier citations resolve to a definition", bad)



CHECKS = [("files", check_files), ("substance", check_substance), ("links", check_links),
          ("phrases", check_phrases), ("mermaid", check_mermaid), ("names", check_names),
          ("privacy", check_privacy), ("scorecard", check_scorecard),
          ("failures", check_failures), ("finops", check_finops),
          ("dealmodel", check_dealmodel), ("crates", check_crates), ("contracts", check_contracts), ("refs", check_refs),
          ("coverage", check_coverage), ("matrix", check_matrix)]


# ---------------------------------------------------------------- commands

def cmd_check(args) -> int:
    failed = 0
    for name, fn in CHECKS:
        if args.only and name not in args.only:
            continue
        ok, line, detail = fn()
        print(f"{'PASS' if ok else 'FAIL'}  {name:<10} {line}")
        if not ok:
            failed += 1
            limit = None if args.verbose else 12
            for d in detail[:limit]:
                print(f"        {d}")
            if limit and len(detail) > limit:
                print(f"        … {len(detail) - limit} more (use --verbose)")
    print(f"bp4 check: {len(CHECKS) - failed if not args.only else len(args.only) - failed} passed, {failed} failed")
    return 1 if failed else 0


def cmd_items(args) -> int:
    cmap = load_map()
    shown = 0
    for r in requirements():
        keys = docs_for(r, cmap)
        if args.doc and args.doc not in keys:
            continue
        if args.section is not None and r["section"] != args.section:
            continue
        a = assess(r, cmap)
        shown += 1
        print(f"\n{r['id']} [{a['state']}] docs={','.join(keys)}  {r['label']}")
        if r["lead"]:
            print(f"  {r['lead']}")
        for it in r["items"]:
            print(f"    {'MISSING' if it in a['missing'] else 'ok     '} {it}")
        if not r["items"] and a["overlap"] is not None:
            print(f"    overlap {int(a['overlap'] * 100)}%")
    print(f"\n{shown} requirements shown")
    return 0


def cmd_brief(args) -> int:
    for s in sections(read_brief()):
        if s["num"] == args.section:
            print(f"SECTION {s['num']} — {s['title']}")
            print("\n".join(s["lines"]).strip("\n"))
            return 0
    return 1


def cmd_matrix(_args) -> int:
    MATRIX.write_text(matrix_text(), encoding="utf-8")
    print(f"wrote {MATRIX.relative_to(REPO)}")
    return 0


def cmd_finops(_args) -> int:
    p = doc_files()["93"]
    text = p.read_text(encoding="utf-8")
    # An empty block (the two markers on adjacent lines) must be writable
    # too: the first run of a new document is exactly that case.
    new, n = re.subn(r"(<!-- finops:begin -->\n)(?:.*?\n)??(<!-- finops:end -->)",
                     lambda m: m.group(1) + finops_block() + "\n" + m.group(2), text, flags=re.S)
    if not n:
        print(f"{p.name}: no finops markers; nothing written")
        return 1
    p.write_text(new, encoding="utf-8")
    print(f"wrote the computed block in {p.name}")
    return 0


def cmd_contracts(_args) -> int:
    files = doc_files()
    for kind, home in GENERATED.items():
        p = files.get(home)
        if not p:
            print(f"document {home} missing; skipped")
            continue
        text = p.read_text(encoding="utf-8")
        new, n = block_pattern(kind).subn(lambda m: m.group(1) + generated_block(kind) + "\n" + m.group(2), text)
        if not n:
            print(f"{p.name}: no <!-- {kind}s:begin --> block; skipped")
            continue
        p.write_text(new, encoding="utf-8")
        print(f"wrote the generated {kind} index in {p.name}")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("check")
    c.add_argument("--only", nargs="*")
    c.add_argument("--verbose", action="store_true")
    c.set_defaults(fn=cmd_check)
    i = sub.add_parser("items")
    i.add_argument("section", nargs="?", type=int)
    i.add_argument("--doc")
    i.set_defaults(fn=cmd_items)
    b = sub.add_parser("brief")
    b.add_argument("section", type=int)
    b.set_defaults(fn=cmd_brief)
    sub.add_parser("matrix").set_defaults(fn=cmd_matrix)
    sub.add_parser("finops").set_defaults(fn=cmd_finops)
    sub.add_parser("contracts").set_defaults(fn=cmd_contracts)
    sub.add_parser("deal").set_defaults(fn=cmd_deal)
    sub.add_parser("failures").set_defaults(fn=cmd_failures)
    sub.add_parser("crates").set_defaults(fn=cmd_crates)
    args = ap.parse_args()
    return args.fn(args)


if __name__ == "__main__":
    sys.exit(main())

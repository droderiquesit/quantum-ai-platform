#!/usr/bin/env python3
"""Trace every line of the brief to a Blueprint v4 document, and check the set.

    python3 -I docs/blueprint-v4/tools/trace.py          # check, exit 1 on a fault
    python3 -I docs/blueprint-v4/tools/trace.py --write  # also rewrite the matrix
    python3 -I docs/blueprint-v4/tools/trace.py --open   # list what is not covered

What a match proves, and what it does not. A requirement is NAMED when every
significant word of it appears in one block (a paragraph, a table row or a list
item) of a document its section maps to. That proves the subject was dealt with
in one place. It does not prove that it was dealt with well: that is a reader's
job. A requirement whose words are only scattered is SPREAD, and one with a
word missing is OPEN. OPEN is a fault unless `WAIVED` gives a reason.
"""
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent.parent
BRIEF = HERE / "source-brief.txt"
MATRIX = HERE / "requirements-matrix.md"

# Which documents answer each section of the brief.
MAP = {
    0: "00 01 02 03 115 116 README", 1: "01 06 72",
    2: "02 03 04 05 06 99 102 111", 3: "07 08 09 10 11 12 13 63 29",
    4: "14 47 48", 5: "15 16 21", 6: "17 18 19 20", 7: "21", 8: "22 93",
    9: "23 24 38 100", 10: "25 26 100", 11: "27 28", 12: "30 31 100",
    13: "32 33 82", 14: "34", 15: "35 36 100", 16: "37 38 39", 17: "45 46 01",
    18: "47 48", 19: "49 50", 20: "50 51 52 53 54", 21: "55", 22: "56 57",
    23: "58 59", 24: "60", 25: "61", 26: "62", 27: "63 64 65", 28: "66",
    29: "67", 30: "68 69", 31: "70 71", 32: "72 73 41 44", 33: "42 43 44",
    34: "74 75 76 77 78", 35: "79 80", 36: "81", 37: "83 84 91 100",
    38: "85", 39: "86", 40: "87 88 89 90 91 92 100 05", 41: "93",
    42: "94", 43: "95", 44: "96", 45: "97 98", 46: "99", 47: "README 114 103 104 105 102 86",
    48: "107 108", 49: "05 107 87", 50: "README 112 111 audit-progress next-session",
    51: "115", 52: "01 98 115 75 mobile-summary",
}
# Requirements deliberately not met, each with its reason.
WAIVED = {}

# Sections that hold lists written as bare capitalised lines.
VERB_LISTS = (1, 5, 6, 9, 13, 18, 31, 35, 37)

STOP = set("""a an and or of the to for in on by with as is are be it its that this
where when what which who how why from at not no can could should would will do does
using use used appropriate relevant additional potential various into than then your
my we our their has have been being any all each every if there more most such
through available evaluate identify create design develop support include assess
""".split())


def stem(word):
    word = word.lower()
    for end in ("izations", "ization", "ations", "ation", "ments", "ment", "ically",
                "ings", "ing", "ives", "ive", "ities", "ity", "ies", "ers", "ors",
                "er", "or", "ed", "es", "al", "ly", "s", "e", "y"):
        if word.endswith(end) and len(word) - len(end) >= 3:
            return word[: -len(end)]
    return word


def words(text):
    out = []
    for w in re.findall(r"[A-Za-z0-9][A-Za-z0-9+&]*", text.replace("'", "")):
        if w.lower() not in STOP:
            out.append(stem(w))
    return set(out)


def parse():
    """(section, group, text) for every requirement line in the brief."""
    section, group, rows, prev_blank = 0, "Mandate", [], True
    lines = BRIEF.read_text().splitlines()
    i = 0
    while i < len(lines):
        line = lines[i].strip()
        head = re.match(r"SECTION (\d+) ", line)
        if head:
            section, group = int(head[1]), line.split("—", 1)[-1].strip().capitalize()
        elif re.match(r"(- |\d+\. |\d\d+-.*\.md$|/[a-z-]+$|Phase \d+ )", line):
            text = re.sub(r"^(- |\d+\. )", "", line)
            while i + 1 < len(lines) and re.match(r"\s{2,}\S", lines[i + 1]):
                i += 1
                text += " " + lines[i].strip()
            rows.append((section, group, text))
        elif line and not line.startswith("="):
            if line.endswith(":"):
                group = line[:-1]
            elif line.isupper() and len(line) > 3:
                following = lines[i + 1].strip() if i + 1 < len(lines) else ""
                listed = not prev_blank or (following.isupper() and len(following) > 3)
                if section in VERB_LISTS and listed:
                    rows.append((section, group, line.capitalize()))
                else:
                    group = line.capitalize()
        prev_blank = not line
        i += 1
    return rows


def blocks(path):
    out, current = [], []
    for line in path.read_text().splitlines():
        if not line.strip():
            if current:
                out.append(" ".join(current))
                current = []
        elif re.match(r"\s*(\||- |\d+\. )", line):
            if current:
                out.append(" ".join(current))
            current = [line]
        else:
            current.append(line)
    if current:
        out.append(" ".join(current))
    return [words(b) for b in out]


def files(keys):
    found = []
    for key in keys.split():
        found += sorted(HERE.glob(f"{key}-*.md")) if key.isdigit() else [HERE / f"{key}.md"]
    return [f for f in found if f.exists()]


def classify(rows):
    cache, result, counters = {}, [], {}
    for section, group, text in rows:
        counters[section] = counters.get(section, 0) + 1
        rid = f"B4-{section:02d}-{counters[section]:03d}"
        # A required file name is met by the file.
        if re.match(r"\d\d+-.*\.md$", text):
            ok = (HERE / text).exists()
            result.append((rid, group, text, "NAMED" if ok else "OPEN", text if ok else "-"))
            continue
        need, status, where = words(text), "OPEN", "-"
        if not need:  # a bare verb such as "Evaluate" that is also a stop word
            for f in files(MAP[section]):
                if re.search(rf"\b{re.escape(text)}\b", f.read_text(), re.I):
                    status, where = "NAMED", f.name
                    break
            result.append((rid, group, text, status, where))
            continue
        for f in files(MAP[section]):
            if f not in cache:
                bl = blocks(f)
                cache[f] = (bl, set().union(*bl) if bl else set())
            bl, whole = cache[f]
            if any(need <= b for b in bl):
                status, where = "NAMED", f.name
                break
            if status == "OPEN" and need <= whole:
                status, where = "SPREAD", f.name
        if status == "OPEN" and rid in WAIVED:
            status, where = "WAIVED", WAIVED[rid]
        result.append((rid, group, text, status, where))
    return result


def check_documents():
    faults = []
    numbered = [m for m in re.findall(r"^(\d\d+-.*\.md)$", BRIEF.read_text(), re.M)]
    for name in numbered:
        path = HERE / name
        if not path.exists():
            faults.append(f"missing document {name}")
            continue
        text = path.read_text()
        if len(text.split()) < 200:
            faults.append(f"{name} has {len(text.split())} words, under 200")
        if re.search(r"\b(TODO|TBD|lorem ipsum)\b", text):
            faults.append(f"{name} holds a placeholder")
        if text.count("```") % 2:
            faults.append(f"{name} has an unclosed code fence")
    index = (HERE / "README.md").read_text() if (HERE / "README.md").exists() else ""
    for path in sorted(HERE.glob("*.md")):
        if path.name != "README.md" and f"({path.name})" not in index:
            faults.append(f"README.md does not link {path.name}")
        for target in re.findall(r"\]\(([^)#]+)(?:#[^)]*)?\)", path.read_text()):
            if not target.startswith("http") and not (HERE / target).exists():
                faults.append(f"{path.name} links to {target}, which does not exist")
    return faults


def main():
    rows = classify(parse())
    tally = {}
    for row in rows:
        tally[row[3]] = tally.get(row[3], 0) + 1
    if "--open" in sys.argv:
        for row in rows:
            if row[3] == "OPEN":
                print(row[0], "|", row[1], "|", row[2])
    if "--write" in sys.argv:
        out = ["# Requirements matrix (generated)", "",
               "Generated by `tools/trace.py --write` from [the brief](source-brief.txt). Do not",
               "edit. NAMED means one block of the named document contains every significant word",
               "of the requirement, SPREAD means the words are there but not together. Neither",
               "says that anything is built: [document 111](111-Requirements-Traceability.md)",
               "gives design, build and authority status for each section.", "",
               "| Status | Count |", "|---|---:|"]
        out += [f"| {k} | {v} |" for k, v in sorted(tally.items())]
        out += ["", "| Id | Group | Requirement | Status | Where |", "|---|---|---|---|---|"]
        out += ["| " + " | ".join(c.replace("|", "/") for c in r) + " |" for r in rows]
        MATRIX.write_text("\n".join(out) + "\n")
    faults = check_documents()
    for fault in faults:
        print("FAULT", fault)
    print(f"{len(rows)} requirements: " + ", ".join(f"{v} {k}" for k, v in sorted(tally.items())))
    print(f"{len(faults)} document fault(s)")
    sys.exit(1 if faults or tally.get("OPEN") else 0)


if __name__ == "__main__":
    main()

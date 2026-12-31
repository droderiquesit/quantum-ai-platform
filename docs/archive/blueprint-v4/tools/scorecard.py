#!/usr/bin/env python3
"""Check the averages quoted from the scorecard in document 99.

    python3 -I docs/blueprint-v4/tools/scorecard.py

A hand-typed mean goes stale the first time a score is edited, and documents 00
and 116 quote it. This recomputes all three and fails if any page disagrees.
"""
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).resolve().parent.parent
CARD = (HERE / "99-Architecture-Scorecard.md").read_text()
rows = re.findall(r"^\| [^|*]+ \| (\d+) \| (\d+) \| (\d+) \|", CARD, re.M)
means = [round(sum(int(r[i]) for r in rows) / len(rows)) for i in range(3)]
faults = []
if len(rows) != 33:
    faults.append(f"{len(rows)} dimensions, expected 33")
mean_row = "| **Mean** | **{}** | **{}** | **{}** |".format(*means)
if mean_row not in CARD:
    faults.append(f"document 99 should hold: {mean_row}")
quoted = "| Mean of 33 dimensions | {} | {} | **{}** |".format(*means)
if quoted not in (HERE / "00-Executive-Summary.md").read_text():
    faults.append(f"document 00 should hold: {quoted}")
if f"| {means[2]} of 100 | Readiness today |" not in (HERE / "116-Master-Blueprint.md").read_text():
    faults.append(f"document 116 should give readiness {means[2]}")
print(f"{len(rows)} dimensions, means {means}")
for fault in faults:
    print("FAULT", fault)
sys.exit(1 if faults else 0)

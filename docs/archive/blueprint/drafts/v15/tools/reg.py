#!/usr/bin/env python3
"""Status counts from the requirement register, by domain prefix.
usage: reg.py R12-DATA R12-TICK ...   (no arguments: every domain)
Run from the repository root. Counts are measured from docs/blueprint/assessment/*.json."""
import json, glob, sys, collections
rows = []
for f in sorted(glob.glob('docs/blueprint/assessment/*.json')):
    d = json.load(open(f))
    rows += d if isinstance(d, list) else (d.get('requirements') or d.get('rows') or d.get('items') or [])
want = sys.argv[1:]
t = collections.defaultdict(collections.Counter)
for r in rows:
    dom = r['id'].rsplit('-', 1)[0]
    if want and dom not in want:
        continue
    s = r['status']
    done = 'done' if s in ('COMPLETE', 'DEPLOY-READY') else s
    t[dom][done] += 1
    t[dom]['rows'] += 1
    for k in ('integrated', 'e2e', 'deployable'):
        if r.get(k):
            t[dom][k] += 1
print('| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |')
print('|---|---|---|---|---|---|---|---|')
for dom in sorted(t):
    c = t[dom]
    print(f"| {dom} | {c['rows']} | {c['done']} | {c['PARTIAL']} | {c['MISSING']} | {c['BLOCKED']} | {c['integrated']} | {c['e2e']} |")

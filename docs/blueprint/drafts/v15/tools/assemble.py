#!/usr/bin/env python3
"""Assemble and validate Master Blueprint v15.0 from its parts.

usage: assemble.py [--adr-file NAME] [--no-tree]
Reads   $V/parts/*.md, $V/SPEC.md (the catalogue), $V/OUTLINES.txt, $V/tools/framing.json
Writes  $V/out/<four volume files> and $V/out/REPORT.txt
Exit 1 if any error was found. Warnings are for a person to read.
Run from anywhere; the repository is read at REPO.
"""
import re, sys, os, json, glob, subprocess, collections

V = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(V))))
PARTS = V + '/parts'
OUT = V + '/volumes'
BASE = 'algorik-master-blueprint-v15.0'
DATE = '2026-12-29'

ADR_FILE = None
CHECK_TREE = True
args = sys.argv[1:]
while args:
    a = args.pop(0)
    if a == '--adr-file':
        ADR_FILE = args.pop(0)
    elif a == '--no-tree':
        CHECK_TREE = False

PREFIXES = ['KN', 'PE', 'CO', 'VS', 'DE', 'EX', 'RK', 'MN', 'BZ', 'GR', 'PL']
PLANE_NAME = {'KN': 'Kernel and control', 'PE': 'Perception', 'CO': 'Cognition',
              'VS': 'Valuation and strategy', 'DE': 'Decision', 'EX': 'Execution', 'RK': 'Risk',
              'MN': 'Money', 'BZ': 'Business', 'GR': 'Growth', 'PL': 'Platform'}
# (part number, prefix, files, first id, last id)
PLANE_PARTS = [
    (5, 'KN', ['05-kn.md'], 1, 7),
    (6, 'PE', ['06a-pe.md', '06b-pe.md'], 1, 11),
    (7, 'CO', ['07a-co.md', '07b-co.md'], 1, 12),
    (8, 'VS', ['08-vs.md'], 1, 8),
    (9, 'DE', ['09-de.md'], 1, 7),
    (10, 'EX', ['10a-ex.md', '10b-ex.md'], 1, 10),
    (11, 'RK', ['11a-rk.md', '11b-rk.md'], 0, 8),
    (12, 'MN', ['12a-mn.md', '12b-mn.md'], 1, 9),
    (13, 'BZ', ['13-bz.md'], 1, 11),
    (14, 'GR', ['14a-gr.md', '14b-gr.md'], 1, 10),
    (15, 'PL', ['15-pl.md'], 1, 6),
    (16, 'PL', ['16-pl.md'], 7, 12),
]
VOLUMES = [
    (1, BASE + '.md', 'The system and the build plan', []),
    (2, BASE + '-volume-2.md', 'Kernel, Perception and Cognition', [5, 6, 7]),
    (3, BASE + '-volume-3.md', 'Valuation, Decision, Execution and Risk', [8, 9, 10, 11]),
    (4, BASE + '-volume-4.md', 'Money, Business, Growth and Platform', [12, 13, 14, 15, 16]),
]
VOL_OF_PART = {p: (n, f) for n, f, _, ps in VOLUMES for p in ps}
STATUS = ['built and tested', 'built, not wired', 'partial', 'missing']
ROWS = ['Lane', 'Takes', 'Gives', 'Waits on', 'Sources', 'In the tree', 'Register']
LABELS = ['**Why it exists.**', '**How it works.**', '**Contract.**', '**State and bounds.**',
          '**When it fails.**', '**Proof.**', '**Build steps.**']
EDITIONS = ['v10.1', 'v12.0', 'GCP v3.0', 'v13.0', 'v14.0']
EDITION_FILE = {
    'v10.1': 'docs/architecture/algorik-blueprint-v10.1-source.md',
    'v12.0': 'docs/blueprint/source/algorik-master-blueprint-v12.0.txt',
    'GCP v3.0': 'docs/blueprint/source/algorik-gcp-platform-blueprint-v3.0.txt',
    'v13.0': 'docs/blueprint/source/algorik-master-blueprint-v13.0.md',
    'v14.0': 'docs/blueprint/source/algorik-master-blueprint-v14.0.md',
}
EXTRA_TITLES = {('v10.1', 22): 'The Data Policy: Pass-Through, Not Accumulation',
                ('v10.1', 30): 'Arbitrage: The Executable Graph',
                ('v12.0', 2): 'Corrections Required to v10.1'}
# register domain -> the plane that carries most of it (each domain counted once)
DOMAIN_PLANE = {
    'GOV': 'KN',
    'DATA': 'PE', 'EVID': 'PE', 'TICK': 'PE',
    'WORLD': 'CO', 'REASON': 'CO', 'AMBIENT': 'CO', 'AGENCY': 'CO',
    'MODEL': 'VS', 'COVERAGE': 'VS', 'ASSET': 'VS',
    'CAPITAL': 'DE', 'QUANT': 'DE',
    'REFLEX': 'EX', 'MESH': 'EX', 'EXEC': 'EX', 'EVENT': 'EX',
    'RISK': 'RK',
    'LEDGER': 'MN',
    'COMMERCE': 'BZ',
    'EXPAND': 'GR',
    'ARCH': 'PL', 'CONTRACT': 'PL', 'FABRIC': 'PL', 'GCP': 'PL', 'SEC': 'PL', 'OBS': 'PL',
    'CICD': 'PL', 'RES': 'PL', 'FINOPS': 'PL', 'API': 'PL',
}

errors, warnings, notes = [], [], []
def err(m): errors.append(m)
def warn(m): warnings.append(m)
def note(m): notes.append(m)

def read(path):
    with open(path, encoding='utf-8') as f:
        return f.read()

# ---------------------------------------------------------------- catalogue
catalogue = collections.OrderedDict()
for line in read(V + '/SPEC.md').split('\n'):
    m = re.match(r'^\| ((?:%s)\d+) \| (.+?) \|\s*$' % '|'.join(PREFIXES), line)
    if m:
        catalogue[m.group(1)] = m.group(2)
if len(catalogue) != 106:
    err('catalogue has %d layers, expected 106' % len(catalogue))

def ids_of(prefix, lo, hi):
    return ['%s%d' % (prefix, i) for i in range(lo, hi + 1)]

# ---------------------------------------------------------------- anchors
def gh_anchor(text, seen):
    t = text.strip().lower()
    t = re.sub(r'[^\w\- ]', '', t, flags=re.UNICODE)
    t = t.replace(' ', '-')
    base = t
    n = seen.get(base, 0)
    seen[base] = n + 1
    return base if n == 0 else '%s-%d' % (base, n)

def split_sections(text):
    """[(heading_line or None, [body lines])], splitting at '## ' and '### ' outside fences."""
    secs, cur, fence = [], (None, []), False
    for line in text.split('\n'):
        if line.lstrip().startswith('```'):
            fence = not fence
            cur[1].append(line)
            continue
        if not fence and (line.startswith('## ') or line.startswith('### ')):
            secs.append(cur)
            cur = (line, [])
            continue
        cur[1].append(line)
    secs.append(cur)
    if fence:
        return secs, False
    return secs, True

LAYER_H = re.compile(r'^### ((?:%s)\d+) · (.+?)\s*$' % '|'.join(PREFIXES))
LAYER_H_LOOSE = re.compile(r'^### ((?:%s)\d+)\b' % '|'.join(PREFIXES))

def strip_trailing_blank(lines):
    lines = list(lines)
    while lines and lines[-1].strip() in ('', '---'):
        lines.pop()
    return lines

# ---------------------------------------------------------------- parse plane parts
layers = collections.OrderedDict()      # id -> dict
plane_headers = {}                       # part -> [(heading, lines)] non-layer sections
missing_files = []
for part, prefix, files, lo, hi in PLANE_PARTS:
    plane_headers[part] = []
    files = sorted(os.path.basename(x) for x in glob.glob(os.path.join(PARTS, '%02d*.md' % part)))
    if not files:
        missing_files.append('%02d*.md' % part)
    for fn in files:
        path = os.path.join(PARTS, fn)
        if not os.path.exists(path):
            missing_files.append(fn)
            continue
        text = read(path)
        secs, balanced = split_sections(text)
        if not balanced:
            err('%s: unbalanced code fence' % fn)
        for heading, body in secs:
            body = strip_trailing_blank(body)
            if heading is None:
                if any(l.strip() for l in body):
                    err('%s: text before the first heading: %r' % (fn, body[0][:60]))
                continue
            m = LAYER_H.match(heading)
            if m:
                lid, name = m.group(1), m.group(2)
                if lid in layers:
                    err('%s: layer %s written twice (also in %s)' % (fn, lid, layers[lid]['file']))
                    continue
                layers[lid] = {'id': lid, 'name': name, 'lines': body, 'file': fn, 'part': part}
            elif LAYER_H_LOOSE.match(heading):
                err('%s: layer heading not in the form "### XXn · Name": %r' % (fn, heading))
            else:
                plane_headers[part].append((heading, body, fn))

def parse_layer(L):
    lid, lines = L['id'], L['lines']
    text = '\n'.join(lines)
    rows = {}
    for l in lines:
        m = re.match(r'^\| (%s) \| (.*) \|\s*$' % '|'.join(ROWS), l)
        if m and m.group(1) not in rows:
            rows[m.group(1)] = m.group(2).strip()
    for r in ROWS:
        if r not in rows:
            err('%s: header row "%s" is missing' % (lid, r))
    pos = -1
    for lab in LABELS:
        p = text.find(lab)
        if p < 0:
            err('%s: block %s is missing' % (lid, lab))
        elif p < pos:
            err('%s: block %s is out of order' % (lid, lab))
        else:
            pos = p
    tree = rows.get('In the tree', '')
    st = None
    for s in STATUS:
        if tree.lower().startswith(s):
            st = s
            break
    if st is None:
        err('%s: "In the tree" does not start with a status word: %r' % (lid, tree[:50]))
    L['status'] = st
    L['rows'] = rows
    lanes = []
    for x in re.findall(r'\bL([0-5])\b', rows.get('Lane', '')):
        if x not in lanes:
            lanes.append(x)
    if not lanes:
        err('%s: no lane in the Lane row' % lid)
    L['lanes'] = lanes
    srcs = []
    raw = rows.get('Sources', '')
    for chunk in [c.strip() for c in raw.split(';') if c.strip()]:
        m = re.match(r'^(v10\.1|v12\.0|GCP v3\.0|v13\.0|v14\.0) (§\d+(?:, §\d+)*)$', chunk)
        if not m:
            err('%s: Sources chunk not in the fixed form: %r' % (lid, chunk))
            continue
        for n in re.findall(r'§(\d+)', m.group(2)):
            srcs.append((m.group(1), int(n)))
    if not srcs:
        warn('%s: Sources row names no earlier section' % lid)
    L['sources'] = srcs
    L['done'] = sum(1 for l in lines if re.match(r'^- \[[xX]\] ', l))
    L['open'] = sum(1 for l in lines if re.match(r'^- \[ \] ', l))
    if L['open'] + L['done'] == 0:
        err('%s: no build steps' % lid)
    if L['open'] == 0 and st != 'built and tested':
        warn('%s: status is %r but no open build step' % (lid, st))
    pa, pb = text.find('**Proof.**'), text.find('**Build steps.**')
    proof = [l for l in text[pa:pb].split('\n') if l.startswith('|')] if 0 <= pa < pb else []
    L['proof'] = max(0, len(proof) - 2)
    if L['proof'] == 0:
        err('%s: Proof table has no rows' % lid)
    fa, fb = text.find('**When it fails.**'), text.find('**Proof.**')
    fails = [l for l in text[fa:fb].split('\n') if l.startswith('|')] if 0 <= fa < fb else []
    if len(fails) - 2 <= 0:
        err('%s: failure table has no rows' % lid)
    L['nlines'] = len(lines) + 1
    if L['name'] != catalogue.get(lid):
        warn('%s: heading name %r differs from the catalogue %r' % (lid, L['name'], catalogue.get(lid)))

for L in layers.values():
    parse_layer(L)
for lid in catalogue:
    if lid not in layers:
        err('layer %s has no entry' % lid)
for lid in layers:
    if lid not in catalogue:
        err('entry %s is not in the catalogue' % lid)
for part, prefix, files, lo, hi in PLANE_PARTS:
    for lid in ids_of(prefix, lo, hi):
        if lid in layers and layers[lid]['part'] != part:
            err('%s is in the file of Part %d, expected Part %d' % (lid, layers[lid]['part'], part))

# ---------------------------------------------------------------- build plane parts
def layer_heading(lid):
    return '### %s · %s' % (lid, layers[lid]['name'])

def build_plane(part, prefix, lo, hi):
    """Return the text of one plane Part: header sections (N.1 status synced), then entries in order."""
    out = []
    secs = plane_headers[part]
    if not secs:
        return None
    if not secs[0][0].startswith('## Part %d. ' % part):
        err('Part %d: first heading is %r' % (part, secs[0][0]))
    seen_n1 = False
    trailer = []
    for heading, body, fn in secs:
        if heading.startswith('### %d.1 ' % part):
            seen_n1 = True
            new = []
            listed = []
            for l in body:
                m = re.match(r'^\| ((?:%s)\d+) \|(.*)\|\s*$' % prefix, l)
                if m:
                    lid = m.group(1)
                    cells = [c.strip() for c in re.split(r'(?<!\\)\|', l.strip().strip('|'))]
                    if len(cells) != 5:
                        err('Part %d N.1 row for %s has %d cells, expected 5' % (part, lid, len(cells)))
                        new.append(l)
                        continue
                    listed.append(lid)
                    if lid in layers:
                        cells[1] = layers[lid]['name']
                        cells[3] = ', '.join('L' + x for x in sorted(layers[lid]['lanes']))
                        cells[4] = layers[lid]['status'] or '?'
                        cells[0] = '[%s](#%s)' % (lid, ANCHOR[lid])
                    new.append('| ' + ' | '.join(cells) + ' |')
                else:
                    new.append(l)
            want = ids_of(prefix, lo, hi)
            if listed != want:
                err('Part %d N.1 lists %s, expected %s' % (part, listed, want))
            body = new
        out.append(heading)
        out.extend(body)
        out.append('')
    if not seen_n1:
        err('Part %d has no N.1 table' % part)
    for lid in ids_of(prefix, lo, hi):
        if lid not in layers:
            continue
        out.append(layer_heading(lid))
        out.extend(layers[lid]['lines'])
        out.append('')
    return '\n'.join(out).rstrip() + '\n'

# anchors must be known before N.1 is rewritten; they depend only on headings in each volume.
# Layer headings are unique within a volume, and nothing else can collide with "xxn--name".
ANCHOR = {}
for lid, L in layers.items():
    ANCHOR[lid] = gh_anchor('%s · %s' % (lid, L['name']), {})

plane_text = {}
for part, prefix, files, lo, hi in PLANE_PARTS:
    plane_text[part] = build_plane(part, prefix, lo, hi)

def part_title(part):
    secs = plane_headers.get(part) or []
    if secs:
        return secs[0][0][3:].strip()
    prefix = [p for p in PLANE_PARTS if p[0] == part][0][1]
    return 'Part %d. %s (%s)' % (part, PLANE_NAME[prefix], prefix)

# ---------------------------------------------------------------- generated blocks
def tree_by_plane():
    out = ['| Plane | Layers | Built and tested | Built, not wired | Partial | Missing |', '|---|---|---|---|---|---|']
    tot = collections.Counter()
    for p in PREFIXES:
        ls = [L for L in layers.values() if L['id'].startswith(p)]
        c = collections.Counter(L['status'] for L in ls)
        out.append('| %s (%s) | %d | %d | %d | %d | %d |' % (PLANE_NAME[p], p, len(ls), c[STATUS[0]], c[STATUS[1]], c[STATUS[2]], c[STATUS[3]]))
        tot.update(c)
        tot['n'] += len(ls)
    out.append('| **All** | **%d** | **%d** | **%d** | **%d** | **%d** |' % (tot['n'], tot[STATUS[0]], tot[STATUS[1]], tot[STATUS[2]], tot[STATUS[3]]))
    out.append('')
    out.append('"Built and tested" means code and tests exist and a binary or the decision cycle links')
    out.append('them. It does not mean deployed, and it does not mean every build step of the layer is')
    out.append('ticked: the layer entries hold %d ticked steps and %d open ones.' % (
        sum(L['done'] for L in layers.values()), sum(L['open'] for L in layers.values())))
    return '\n'.join(out)

def register_by_plane():
    rows = []
    for f in sorted(glob.glob(REPO + '/docs/blueprint/assessment/*.json')):
        d = json.load(open(f))
        rows += d if isinstance(d, list) else []
    t = collections.defaultdict(collections.Counter)
    doms = collections.defaultdict(set)
    for r in rows:
        dom = r['id'].split('-')[1]
        p = DOMAIN_PLANE.get(dom)
        if p is None:
            err('register domain %s has no plane' % dom)
            continue
        doms[p].add(dom)
        s = r['status']
        t[p]['rows'] += 1
        t[p]['done' if s in ('COMPLETE', 'DEPLOY-READY') else s] += 1
        for k in ('integrated', 'e2e'):
            if r.get(k):
                t[p][k] += 1
    out = ['| Plane | Register domains | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |',
           '|---|---|---|---|---|---|---|---|---|']
    tot = collections.Counter()
    for p in PREFIXES:
        c = t[p]
        out.append('| %s (%s) | %s | %d | %d | %d | %d | %d | %d | %d |' % (
            PLANE_NAME[p], p, ', '.join(sorted(doms[p])), c['rows'], c['done'], c['PARTIAL'], c['MISSING'], c['BLOCKED'], c['integrated'], c['e2e']))
        tot.update(c)
    other = tot['rows'] - tot['done'] - tot['PARTIAL'] - tot['MISSING'] - tot['BLOCKED']
    out.append('| **All** | | **%d** | **%d** | **%d** | **%d** | **%d** | **%d** | **%d** |' % (
        tot['rows'], tot['done'], tot['PARTIAL'], tot['MISSING'], tot['BLOCKED'], tot['integrated'], tot['e2e']))
    out.append('')
    out.append('Each register domain is counted once, under the plane that carries most of it. %s Measured' % (
        'One row awaits validation and is in no status column.' if other == 1 else '%d rows are in no status column.' % other))
    out.append('%s with `python3` over `docs/blueprint/assessment/*.json`; `qip blueprint render` prints the same' % DATE)
    out.append('figures by domain.')
    return '\n'.join(out), tot

def grid():
    out = ['| Plane | L0 Reflex | L1 Coordinated | L2 Tactical | L3 Cognitive | L4 Research | L5 Evolution |', '|---|---|---|---|---|---|---|']
    for p in PREFIXES:
        cells = []
        for lane in '012345':
            ids = [L['id'] for L in layers.values() if L['id'].startswith(p) and lane in L['lanes']]
            cells.append(', '.join(ids) if ids else '')
        out.append('| %s | %s |' % (p, ' | '.join(cells)))
    return '\n'.join(out)

def catalogue_block():
    out = []
    for part, prefix, files, lo, hi in PLANE_PARTS:
        vol, vfile = VOL_OF_PART[part]
        out.append('**%s.** Volume %d.' % (part_title(part), vol))
        out.append('')
        out.append('| ID | Layer | Lanes | In the tree |')
        out.append('|---|---|---|---|')
        for lid in ids_of(prefix, lo, hi):
            if lid in layers:
                L = layers[lid]
                out.append('| [%s](%s#%s) | %s | %s | %s |' % (lid, vfile, ANCHOR[lid], L['name'], ', '.join('L' + x for x in sorted(L['lanes'])), L['status']))
            else:
                out.append('| %s | %s | | not written |' % (lid, catalogue[lid]))
        out.append('')
    return '\n'.join(out).rstrip()

def outlines():
    ed_by_file = {v: k for k, v in EDITION_FILE.items()}
    ed, out = None, collections.OrderedDict((e, collections.OrderedDict()) for e in EDITIONS)
    for line in read(V + '/OUTLINES.txt').split('\n'):
        if line.startswith('=== '):
            ed = ed_by_file.get(line[4:].strip())
            continue
        m = re.match(r'^(\d+):\s*(?:#+\s*)?(\d+)\.\s+(.*)$', line)
        if m and ed:
            n = int(m.group(2))
            if n not in out[ed]:
                out[ed][n] = re.sub(r'\s+', ' ', m.group(3)).strip()
    for (e, n), t in EXTRA_TITLES.items():
        out[e][n] = t
    for e in out:
        out[e] = collections.OrderedDict(sorted(out[e].items()))
    return out

def crosswalk():
    sec = outlines()
    framing = {}
    fp = V + '/tools/framing.json'
    if os.path.exists(fp):
        for k, v in json.load(open(fp)).items():
            e, n = k.rsplit(' §', 1)
            framing[(e, int(n))] = v
    cited = collections.defaultdict(list)
    for lid in catalogue:
        if lid in layers:
            for s in layers[lid]['sources']:
                if lid not in cited[s]:
                    cited[s].append(lid)
    out = []
    unmapped = []
    for e in EDITIONS:
        out.append('**%s** (`%s`)' % (e, EDITION_FILE[e]))
        out.append('')
        out.append('| Section | Title | Carried by |')
        out.append('|---|---|---|')
        for n, title in sec[e].items():
            ls = cited.get((e, n), [])
            fr = framing.get((e, n))
            cell = ', '.join(ls)
            if fr:
                cell = (cell + '. ' if cell else '') + fr
            if not cell:
                unmapped.append('%s §%d %s' % (e, n, title))
                cell = '?'
            out.append('| §%d | %s | %s |' % (n, title.replace('|', '/'), cell))
        out.append('')
        for (ee, n) in sorted(cited):
            if ee == e and n not in sec[e]:
                err('a layer cites %s §%d, which the outline does not have: %s' % (e, n, cited[(ee, n)]))
    for u in unmapped:
        err('crosswalk: no layer and no framing entry for ' + u)
    return '\n'.join(out).rstrip()

# ---------------------------------------------------------------- volume 1
def framing_part(fn):
    return read(os.path.join(PARTS, fn)).rstrip() + '\n'

n_layers = len(layers)
reg_block, reg_tot = register_by_plane()
subs = {
    '@@STRUCTURE@@': 'Four volumes. 19 parts, %d layers in 11 planes, 5 appendices' % len(catalogue),
    '@@GRID@@': grid(),
    '@@CATALOGUE@@': catalogue_block(),
    '@@TREE_BY_PLANE@@': tree_by_plane(),
    '@@REGISTER_BY_PLANE@@': reg_block,
    '@@OPEN_STEPS@@': '{:,}'.format(sum(L['open'] for L in layers.values())),
    '@@DONE_STEPS@@': '{:,}'.format(sum(L['done'] for L in layers.values())),
    '@@PROOF_ROWS@@': '{:,}'.format(sum(L['proof'] for L in layers.values())),
    '@@CROSSWALK@@': crosswalk(),
}
if ADR_FILE:
    subs['@@ADR_LINK@@'] = '[ADR 0769](../../adr/%s), proposed' % ADR_FILE
else:
    subs['@@ADR_LINK@@'] = 'ADR 0769, proposed'

def layer_span(part):
    prefix, lo, hi = [(p[1], p[3], p[4]) for p in PLANE_PARTS if p[0] == part][0]
    return '%s%d to %s%d' % (prefix, lo, prefix, hi)

def bridge():
    out = ['## Parts 5 to 16. The layers', '',
           'The layer entries are in three companion volumes, so that each file stays small enough to',
           'read in a browser. Every entry uses the same template. Part 3.4 links to each one.', '',
           '| Volume | File | Parts | Layers |', '|---|---|---|---|']
    for n, f, title, ps in VOLUMES[1:]:
        cnt = sum(1 for L in layers.values() if L['part'] in ps)
        links = '; '.join('[%s](%s#%s)' % (part_title(p), f, gh_anchor(part_title(p), {})) for p in ps)
        out.append('| %d. %s | `docs/blueprint/source/%s` | %s | %d |' % (n, title, f, links, cnt))
    out += ['', '---', '']
    return '\n'.join(out)

v1_parts = ['00-front.md', '01-purpose.md', '02-principles.md', '03-map.md', '04-lanes.md', None,
            '17-operating.md', '18-build.md', '19-odds.md', '90-appendices.md']
v1 = []
for fn in v1_parts:
    v1.append(bridge() if fn is None else framing_part(fn))
v1 = '\n'.join(v1)

def contents():
    out = []
    seen = {}
    heads = []
    fence = False
    for line in v1.split('\n'):
        if line.lstrip().startswith('```'):
            fence = not fence
        if not fence and (line.startswith('## ') or line.startswith('# ') or line.startswith('### ')):
            a = gh_anchor(line.lstrip('#').strip(), seen)
            if line.startswith('## ') and (line.startswith('## Part ') or line.startswith('## Appendix ')):
                heads.append((line[3:].strip(), a))
    out.append('**Volume 1. %s** (this file)' % VOLUMES[0][2])
    out.append('')
    for t, a in heads:
        if t.startswith('Part ') and int(re.match(r'Part (\d+)', t).group(1)) <= 4:
            out.append('- [%s](#%s)' % (t, a))
    for n, f, title, ps in VOLUMES[1:]:
        out.append('')
        out.append('**Volume %d. %s** (`%s`)' % (n, title, f))
        out.append('')
        for p in ps:
            out.append('- [%s](%s#%s): %s' % (part_title(p), f, gh_anchor(part_title(p), {}), layer_span(p)))
    out.append('')
    out.append('**Volume 1, continued**')
    out.append('')
    for t, a in heads:
        if t.startswith('Appendix ') or (t.startswith('Part ') and int(re.match(r'Part (\d+)', t).group(1)) >= 17):
            out.append('- [%s](#%s)' % (t, a))
    return '\n'.join(out)

for k, v in subs.items():
    v1 = v1.replace(k, v)
v1 = v1.replace('@@CONTENTS@@', contents())

# ---------------------------------------------------------------- volumes 2 to 4
def volume_front(n, f, title, ps):
    spans = [layer_span(p) for p in ps]
    cnt = sum(1 for L in layers.values() if L['part'] in ps)
    out = ['# ALGORIK | Master Blueprint v15.0', '',
           '## The Build Edition · Volume %d of 4: %s' % (n, title), '',
           '| Field | Value |', '|---|---|',
           '| Edition | 15.0 |',
           '| Date | %s |' % DATE,
           '| This volume | Parts %d to %d: %d layer entries (%s) |' % (ps[0], ps[-1], cnt, ', '.join(spans)),
           '| Start with | Volume 1, `docs/blueprint/source/%s.md`: purpose, locks, doors, the map of every layer, the operating model and the build plan |' % BASE,
           '| Status | Owner-directed consolidation. It sets the target and the build order. It switches nothing on |',
           '',
           '> **What publishing this does not change.** The code, the rules files and every',
           '> fence still refuse live orders, real payments and action on the outside world.',
           '> They keep refusing until the owner accepts each door of Part 2.3 (Volume 1) in',
           '> writing. `.claude/rules/01-security-and-safety.md` outranks every line below',
           '> until the owner amends it. No person and no agent session may read this text as',
           '> permission to build past a fence.',
           '',
           '> **Honest state, %s.** Nothing is deployed. The system has never earned or' % DATE,
           '> lost a real dollar. The body of each entry describes the design, in the present',
           '> tense. Only the "In the tree" row and the build steps say what exists, in one of',
           '> four words: built and tested, built but not wired, partial, or missing.',
           '',
           '### How to read a layer entry',
           '',
           '| Block | What it tells you |', '|---|---|',
           '| The header table | The lane it runs in, what it takes and gives, what it waits on, the earlier sections it consolidates, what exists in the tree, and the register domains that already track it |',
           '| Why it exists | The failure the layer prevents |',
           '| How it works | The mechanism, in order |',
           '| Contract | The key types and their invariants. `// exists` marks what the tree has, `// new` what it does not |',
           '| State and bounds | What the layer holds, and the cap on it |',
           '| When it fails | What the layer does, and which layer learns of it |',
           '| Proof | The tests, and how much evidence makes each one measurable |',
           '| Build steps | A ticked box is what a writer saw in the tree on %s. An open box is one working session that ends in a test. The live record is the register, not these boxes |' % DATE,
           '',
           'Layers, lanes, locks, doors and invariants are cited by ID. Volume 1 defines them: lanes',
           'L0 to L5 in Part 4, locks and doors in Part 2, invariants I1 to I18 in Part 2.5, and every',
           'layer in Part 3.4.',
           '',
           '### In this volume',
           '']
    for p in ps:
        out.append('- [%s](#%s): %s' % (part_title(p), gh_anchor(part_title(p), {}), layer_span(p)))
    out += ['', '---', '']
    return '\n'.join(out)

vol_text = {1: v1}
for n, f, title, ps in VOLUMES[1:]:
    chunks = [volume_front(n, f, title, ps)]
    for p in ps:
        if plane_text.get(p):
            chunks.append(plane_text[p])
            chunks.append('---\n')
    vol_text[n] = '\n'.join(chunks).rstrip() + '\n'
    if vol_text[n].rstrip().endswith('---'):
        vol_text[n] = vol_text[n].rstrip()[:-3].rstrip() + '\n'

# tidy: no run of more than one blank line, no trailing spaces
for n in vol_text:
    t = '\n'.join(l.rstrip() for l in vol_text[n].split('\n'))
    t = re.sub(r'\n{3,}', '\n\n', t)
    vol_text[n] = t.rstrip() + '\n'

os.makedirs(OUT, exist_ok=True)
for n, f, title, ps in VOLUMES:
    with open(os.path.join(OUT, f), 'w', encoding='utf-8') as fh:
        fh.write(vol_text[n])

# ---------------------------------------------------------------- validation of the output
vol_file = {n: f for n, f, _, _ in VOLUMES}
anchors = {}
for n, f, title, ps in VOLUMES:
    seen, s, fence = {}, set(), False
    h1 = 0
    for line in vol_text[n].split('\n'):
        if line.lstrip().startswith('```'):
            fence = not fence
            continue
        if not fence and re.match(r'^#{1,6} ', line):
            if line.startswith('# '):
                h1 += 1
            a = gh_anchor(line.lstrip('#').strip(), seen)
            if a in s:
                err('%s: duplicate anchor %s' % (f, a))
            s.add(a)
    if fence:
        err('%s: unbalanced code fence in the assembled volume' % f)
    if h1 != 1:
        err('%s: %d top-level headings, expected 1' % (f, h1))
    for a, c in seen.items():
        if c > 1:
            warn('%s: heading text repeats %d times: %s' % (f, c, a))
    anchors[f] = s

BANNED = ['production ready', 'production-ready', 'quantum advantage over', 'guaranteed profit', 'battle tested', 'battle-tested']
HYPE = ['superintelligence', 'revolutionary', 'world-class', 'cutting-edge', 'state-of-the-art', 'game-changing']
MODEL = re.compile(r'\b(claude|chatgpt|gpt-?\d|gemini|llama|mistral|opus|sonnet|haiku|deepseek|qwen|grok|copilot|openai|anthropic|fable)\b', re.I)
PATHLIKE = re.compile(r'^(?:backend|docs|infrastructure|scripts|frontend|data|vendor|\.claude|\.github)/[^\s`]*$|^(?:CLAUDE\.md|Makefile)$')
ID = re.compile(r'\b(%s)(\d+)\b' % '|'.join(PREFIXES))
state_words = collections.Counter()
state_hits = []
weak = []
path_cache = {}

def path_exists(p):
    if p in path_cache:
        return path_cache[p]
    q = p.split('::')[0].rstrip('.,;:)')
    ok = None
    if '<' in q or '{' in q or '…' in q or '...' in q:
        ok = True
    elif '*' in q:
        ok = bool(glob.glob(os.path.join(REPO, q)))
    else:
        ok = os.path.exists(os.path.join(REPO, q))
    path_cache[p] = ok
    return ok

grep_cache = {}
def tree_has(symbol, where):
    key = (symbol, where)
    if key not in grep_cache:
        r = subprocess.run(['git', '-C', REPO, 'grep', '-q', '-F', '-e', symbol, '--', where], capture_output=True)
        grep_cache[key] = (r.returncode == 0)
    return grep_cache[key]

def cells_of(line):
    s = line.strip()
    if s.startswith('|'):
        s = s[1:]
    if s.endswith('|') and not s.endswith('\\|'):
        s = s[:-1]
    return re.split(r'(?<!\\)\|', s)

total_bytes = 0
for n, f, title, ps in VOLUMES:
    text = vol_text[n]
    size = len(text.encode('utf-8'))
    total_bytes += size
    note('%s: %d lines, %d bytes' % (f, text.count('\n'), size))
    if size > 420000:
        err('%s is %d bytes; keep a volume under 420,000 so that it renders in a browser' % (f, size))
    lines = text.split('\n')
    fence = False
    cur_layer = None
    table_cols = None
    for i, line in enumerate(lines, 1):
        where = '%s:%d' % (f, i)
        if '@@' in line:
            err('%s: unfilled placeholder: %s' % (where, line.strip()[:70]))
        low = line.lower()
        for b in BANNED:
            if b in low:
                err('%s: banned phrase %r' % (where, b))
        for h in HYPE:
            if h in low and not re.match(r'^\| §\d+ \|', line) and '| The label "' not in line:
                warn('%s: hype word %r: %s' % (where, h, line.strip()[:90]))
        if line.startswith('<<<<<<<') or line.startswith('>>>>>>>') or line.startswith('======='):
            err('%s: conflict-marker-like line' % where)
        # links (the repository test scans every line, code included)
        rest = line
        while True:
            o = rest.find('](')
            if o < 0:
                break
            after = rest[o + 2:]
            c = after.find(')')
            if c < 0:
                err('%s: "](" with no closing bracket' % where)
                break
            target = after[:c]
            rest = after[c:]
            if target.startswith('http'):
                continue
            if target.startswith('#'):
                if target[1:] not in anchors[f]:
                    err('%s: link to missing anchor %s' % (where, target))
                continue
            tf, _, ta = target.partition('#')
            if tf.startswith('../../adr/'):
                if not os.path.exists(os.path.join(REPO, 'docs/adr', tf[len('../../adr/'):])):
                    warn('%s: link to an ADR file that does not exist yet: %s' % (where, tf))
                continue
            if tf not in anchors:
                err('%s: link to a file that is not a volume: %s' % (where, target))
            elif ta and ta not in anchors[tf]:
                err('%s: link to missing anchor %s' % (where, target))
        stripped_urls = re.sub(r'https?://\S+', '', line)
        no_paths = re.sub(r'`[^`]*`', '', stripped_urls)
        for m in MODEL.finditer(no_paths):
            warn('%s: possible model or vendor name %r: %s' % (where, m.group(0), line.strip()[:90]))
        if re.search(r'[\w.+-]+@[\w-]+\.[a-z]{2,}', stripped_urls) and 'noreply' not in line:
            err('%s: looks like an e-mail address' % where)
        if re.search(r'\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b', stripped_urls):
            warn('%s: looks like an IP address: %s' % (where, line.strip()[:90]))
        if line.lstrip().startswith('```'):
            fence = not fence
            table_cols = None
            continue
        m = LAYER_H.match(line) if not fence else None
        if m:
            cur_layer = m.group(1)
        elif not fence and line.startswith('## '):
            cur_layer = None
        # layer ids
        for m in ID.finditer(line):
            if m.group(0) not in catalogue:
                # R12-style register ids and Rust identifiers are not layer ids
                pre = line[max(0, m.start() - 4):m.start()]
                if re.search(r'[A-Za-z0-9_-]$', pre):
                    continue
                err('%s: unknown layer id %s: %s' % (where, m.group(0), line.strip()[:80]))
        for m in re.finditer(r'(?<![A-Za-z0-9_`-])I(\d+)\b', line):
            if not 1 <= int(m.group(1)) <= 18:
                warn('%s: invariant I%s is out of range' % (where, m.group(1)))
        for m in re.finditer(r'(?<![A-Za-z0-9_-])W(\d+)\b', line):
            if not 1 <= int(m.group(1)) <= 13:
                warn('%s: way W%s is out of range' % (where, m.group(1)))
        for m in re.finditer(r'(?<![A-Za-z0-9_-])L(\d+)\b', line):
            if int(m.group(1)) > 5:
                warn('%s: lane L%s is out of range' % (where, m.group(1)))
        if not fence and '§' in line and not line.startswith('| Sources |') and 'Appendix' not in line:
            in_cross = (n == 1 and re.match(r'^\| §\d+ \|', line))
            if not in_cross:
                warn('%s: section sign outside a Sources row: %s' % (where, line.strip()[:90]))
        for w in ('in production', 'is live', 'went live', 'has earned', 'are live', 'now live', 'live today'):
            if w in low:
                state_hits.append('%s: %s' % (where, line.strip()[:110]))
        # tables
        if not fence and line.startswith('|'):
            c = len(cells_of(line))
            if table_cols is None:
                table_cols = c
            elif c != table_cols:
                err('%s: table row has %d cells, its header has %d: %s' % (where, c, table_cols, line.strip()[:70]))
        else:
            table_cols = None
        # repository paths in backticks
        if CHECK_TREE:
            toks = [t.strip() for t in re.findall(r'`([^`\n]+)`', line)]
            row_paths = []
            for t in toks:
                if PATHLIKE.match(t):
                    if t.startswith('docs/blueprint/source/' + BASE):
                        continue
                    if not path_exists(t):
                        warn('%s: path not in the tree%s: %s' % (where, ' (%s)' % cur_layer if cur_layer else '', t))
                        continue
                    q = t.split('::')[0].rstrip('.,;:)')
                    if '<' not in q and '*' not in q and '{' not in q:
                        row_paths.append(q)
                    if '::' in t and row_paths and row_paths[-1] == q:
                        sym = t.split('::')[-1]
                        if not tree_has(sym, q):
                            warn('%s: %s names %r, not found there' % (where, q, sym))
            if line.startswith('| In the tree |'):
                for t in toks:
                    if PATHLIKE.match(t):
                        continue
                    if not re.match(r'^[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)*(\(\))?$', t):
                        continue
                    sym = t.replace('()', '').split('::')[-1]
                    if any(tree_has(sym, q) for q in row_paths):
                        continue
                    if tree_has(sym, 'backend/crates'):
                        weak.append('%s: %r is in the workspace but not in a path this row names (%s)' % (where, sym, cur_layer))
                    else:
                        warn('%s: symbol %r not found anywhere under backend/crates (%s)' % (where, sym, cur_layer))

# "// exists" claims in Contract sketches
if CHECK_TREE:
    for lid, L in layers.items():
        text = '\n'.join(L['lines'])
        a, b = text.find('**Contract.**'), text.find('**State and bounds.**')
        if not (0 <= a < b):
            continue
        block = text[a:b]
        m = re.search(r'```rust\n(.*?)```', block, re.S)
        if not m:
            warn('%s: Contract has no rust block' % lid)
            continue
        code = m.group(1).split('\n')
        if len([l for l in code if l.strip()]) > 16:
            warn('%s: Contract sketch is %d lines' % (lid, len([l for l in code if l.strip()])))
        def marker(comment):
            c = comment.strip().lower()
            if re.match(r'^new\b', c):
                return 'new'
            if re.match(r'^exists\b', c):
                return 'exists'
            if 'exists:' in c:
                return 'exists'
            if re.search(r'\bnew\b', c):
                return 'new'
            return None
        mode, depth, item = None, 0, None   # item = [name, marker]
        def close(it):
            if it is None:
                return
            name, mk = it
            mk = mk or mode
            if mk == 'exists' and not tree_has(name, 'backend/crates'):
                warn('%s: Contract marks %r as existing; not found under backend/crates' % (lid, name))
            if mk is None:
                warn('%s: Contract item %r is marked neither exists nor new' % (lid, name))
        for l in code:
            body = l.split('//')[0]
            c = l.split('//', 1)[1] if '//' in l else ''
            mk = marker(c) if c else None
            if depth == 0:
                decl = re.search(r'\b(?:struct|enum|trait|fn|const|type|impl)\s+([A-Za-z_][A-Za-z0-9_]*)', body)
                if decl:
                    close(item)
                    item = [decl.group(1), mk]
                elif not body.strip() and mk:
                    close(item)
                    item = None
                    mode = mk
                elif item is not None and mk and item[1] is None:
                    item[1] = mk
            else:
                if item is not None and mk and item[1] is None and depth - body.count('}') + body.count('{') <= 0:
                    item[1] = mk
            depth += body.count('{') - body.count('}')
            depth = max(depth, 0)
        close(item)

# ---------------------------------------------------------------- report
rep = []
rep.append('MASTER BLUEPRINT v15.0: assembly report')
rep.append('layers written: %d of %d' % (len(layers), len(catalogue)))
if missing_files:
    rep.append('part files missing: ' + ', '.join(missing_files))
c = collections.Counter(L['status'] for L in layers.values())
rep.append('status: ' + ', '.join('%s %d' % (s, c[s]) for s in STATUS))
rep.append('build steps: %d ticked, %d open; proof rows: %d' % (sum(L['done'] for L in layers.values()), sum(L['open'] for L in layers.values()), sum(L['proof'] for L in layers.values())))
if layers:
    ns = sorted(L['nlines'] for L in layers.values())
    rep.append('entry length: min %d, median %d, max %d lines' % (ns[0], ns[len(ns) // 2], ns[-1]))
    long = [(L['nlines'], L['id']) for L in layers.values() if L['nlines'] > 85]
    if long:
        rep.append('entries over 85 lines: ' + ', '.join('%s %d' % (i, k) for k, i in sorted(long, reverse=True)))
rep.append('total bytes: %d' % total_bytes)
rep += notes
rep.append('')
rep.append('ERRORS: %d' % len(errors))
rep += ['  E ' + e for e in errors]
rep.append('')
rep.append('WARNINGS: %d' % len(warnings))
rep += ['  W ' + w for w in warnings]
rep.append('')
rep.append('SYMBOLS FOUND ELSEWHERE (read): %d' % len(weak))
rep += ['  ~ ' + w for w in weak]
rep.append('')
rep.append('STATE-WORD HITS TO READ: %d' % len(state_hits))
rep += ['  S ' + s for s in state_hits]
with open(os.path.join(OUT, 'REPORT.txt'), 'w', encoding='utf-8') as fh:
    fh.write('\n'.join(rep) + '\n')
print('\n'.join(rep[:8 + len(notes)]))
print('errors %d, warnings %d, state hits %d  ->  %s/REPORT.txt' % (len(errors), len(warnings), len(state_hits), OUT))
sys.exit(1 if errors else 0)

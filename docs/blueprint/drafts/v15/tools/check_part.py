#!/usr/bin/env python3
"""Check one part file of Master Blueprint v15.0 against the spec.
usage: python3 check_part.py /tmp/.../v15/parts/<file>.md
Prints every problem. "ERROR" lines must be fixed. "CHECK" lines must be read and either fixed
or explained in your report. Exit 0 when there is no ERROR.
"""
import re, sys, os, glob, subprocess

V = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(V))))
PREFIXES = ['KN', 'PE', 'CO', 'VS', 'DE', 'EX', 'RK', 'MN', 'BZ', 'GR', 'PL']
STATUS = ['built and tested', 'built, not wired', 'partial', 'missing']
ROWS = ['Lane', 'Takes', 'Gives', 'Waits on', 'Sources', 'In the tree', 'Register']
LABELS = ['**Why it exists.**', '**How it works.**', '**Contract.**', '**State and bounds.**',
          '**When it fails.**', '**Proof.**', '**Build steps.**']
BANNED = ['production ready', 'production-ready', 'quantum advantage over', 'guaranteed profit',
          'battle tested', 'battle-tested']
HYPE = ['superintelligence', 'revolutionary', 'world-class', 'cutting-edge', 'state-of-the-art']
MODEL = re.compile(r'\b(claude|chatgpt|gpt-?\d|gemini|llama|mistral|opus|sonnet|haiku|deepseek|qwen|grok|copilot|openai|anthropic)\b', re.I)
PATHLIKE = re.compile(r'^(?:backend|docs|infrastructure|scripts|frontend|data|vendor|\.claude|\.github)/[^\s`]*$|^(?:CLAUDE\.md|Makefile)$')

if len(sys.argv) != 2:
    print(__doc__)
    sys.exit(2)
path = sys.argv[1]
text = open(path, encoding='utf-8').read()
lines = text.split('\n')
catalogue = {}
for l in open(V + '/SPEC.md', encoding='utf-8').read().split('\n'):
    m = re.match(r'^\| ((?:%s)\d+) \| (.+?) \|\s*$' % '|'.join(PREFIXES), l)
    if m:
        catalogue[m.group(1)] = m.group(2)

errs, checks = [], []
def E(m): errs.append(m)
def C(m): checks.append(m)

_grep = {}
def tree_has(sym, where):
    k = (sym, where)
    if k not in _grep:
        r = subprocess.run(['git', '-C', REPO, 'grep', '-q', '-F', '-e', sym, '--', where], capture_output=True)
        _grep[k] = (r.returncode == 0)
    return _grep[k]

def path_ok(p):
    q = p.split('::')[0].rstrip('.,;:)')
    if '<' in q or '{' in q or '...' in q:
        return True
    if '*' in q:
        return bool(glob.glob(os.path.join(REPO, q)))
    return os.path.exists(os.path.join(REPO, q))

def cells(line):
    s = line.strip()
    s = s[1:] if s.startswith('|') else s
    s = s[:-1] if s.endswith('|') and not s.endswith('\\|') else s
    return re.split(r'(?<!\\)\|', s)

LAYER_H = re.compile(r'^### ((?:%s)\d+) · (.+?)\s*$' % '|'.join(PREFIXES))
LOOSE = re.compile(r'^### ((?:%s)\d+)\b' % '|'.join(PREFIXES))
ID = re.compile(r'\b(%s)(\d+)\b' % '|'.join(PREFIXES))

# split into entries
entries, cur, fence, nfence = [], None, False, 0
table_cols = None
for i, line in enumerate(lines, 1):
    low = line.lower()
    for b in BANNED:
        if b in low:
            E('line %d: banned phrase %r' % (i, b))
    for h in HYPE:
        if h in low:
            C('line %d: hype word %r' % (i, h))
    if line.startswith('<<<<<<<') or line.startswith('>>>>>>>') or line.startswith('======='):
        E('line %d: looks like a merge-conflict marker' % i)
    rest = line
    while True:
        o = rest.find('](')
        if o < 0:
            break
        after = rest[o + 2:]
        c = after.find(')')
        target = after[:c] if c >= 0 else after
        rest = after[c:] if c >= 0 else ''
        if not target.startswith('http'):
            E('line %d: "](" is only allowed in a link to http...; found target %r' % (i, target[:40]))
    bare = re.sub(r'`[^`]*`', '', re.sub(r'https?://\S+', '', line))
    for m in MODEL.finditer(bare):
        C('line %d: possible model or vendor name %r (write "a large rented model" instead)' % (i, m.group(0)))
    if line.lstrip().startswith('```'):
        fence = not fence
        nfence += 1
        table_cols = None
        if cur is not None:
            cur['lines'].append(line)
        continue
    if not fence and line.startswith('### '):
        m = LAYER_H.match(line)
        if m:
            cur = {'id': m.group(1), 'name': m.group(2), 'start': i, 'lines': []}
            entries.append(cur)
            continue
        if LOOSE.match(line):
            E('line %d: layer heading must be "### XXn · Name" with a middle dot: %r' % (i, line))
        cur = None
        continue
    if not fence and line.startswith('## '):
        cur = None
    if cur is not None:
        cur['lines'].append(line)
    for m in ID.finditer(line):
        if m.group(0) not in catalogue:
            pre = line[max(0, m.start() - 4):m.start()]
            if not re.search(r'[A-Za-z0-9_-]$', pre):
                E('line %d: %s is not a layer in the catalogue' % (i, m.group(0)))
    if not fence and '§' in line and not line.startswith('| Sources |'):
        C('line %d: a section sign outside the Sources row; cite layers by ID, not earlier sections' % i)
    if not fence and line.startswith('|'):
        n = len(cells(line))
        if table_cols is None:
            table_cols = n
        elif n != table_cols:
            E('line %d: table row has %d cells but its header has %d (escape a pipe inside a cell as \\|)' % (i, n, table_cols))
    else:
        table_cols = None
    for tok in re.findall(r'`([^`\n]+)`', line):
        t = tok.strip()
        if PATHLIKE.match(t) and not path_ok(t):
            C('line %d: path not in the tree: %s  (fine only if the text says it is new or missing)' % (i, t))
if nfence % 2:
    E('unbalanced ``` code fence')

for e in entries:
    lid, body = e['id'], '\n'.join(e['lines'])
    if lid not in catalogue:
        E('%s: not in the catalogue' % lid)
    elif e['name'] != catalogue[lid]:
        E('%s: heading name must be exactly %r' % (lid, catalogue[lid]))
    rows = {}
    for l in e['lines']:
        m = re.match(r'^\| (%s) \| (.*) \|\s*$' % '|'.join(ROWS), l)
        if m and m.group(1) not in rows:
            rows[m.group(1)] = m.group(2).strip()
    for r in ROWS:
        if r not in rows:
            E('%s: header row "%s" is missing' % (lid, r))
    pos = -1
    for lab in LABELS:
        p = body.find(lab)
        if p < 0:
            E('%s: block %s is missing' % (lid, lab))
        elif p < pos:
            E('%s: block %s is out of order' % (lid, lab))
        else:
            pos = p
    tree = rows.get('In the tree', '')
    if not any(tree.lower().startswith(s) for s in STATUS):
        E('%s: "In the tree" must start with one of: %s' % (lid, '; '.join(STATUS)))
    if not re.search(r'\bL[0-5]\b', rows.get('Lane', '')):
        E('%s: the Lane row names no lane L0..L5' % lid)
    for chunk in [c.strip() for c in rows.get('Sources', '').split(';') if c.strip()]:
        if not re.match(r'^(v10\.1|v12\.0|GCP v3\.0|v13\.0|v14\.0) (§\d+(?:, §\d+)*)$', chunk):
            E('%s: Sources chunk must look like "v10.1 §18, §25"; found %r' % (lid, chunk))
    if not rows.get('Sources', '').strip():
        E('%s: Sources row is empty' % lid)
    done = sum(1 for l in e['lines'] if re.match(r'^- \[[xX]\] ', l))
    opn = sum(1 for l in e['lines'] if re.match(r'^- \[ \] ', l))
    if done + opn == 0:
        E('%s: no build steps ("- [x] " or "- [ ] ")' % lid)
    pa, pb = body.find('**Proof.**'), body.find('**Build steps.**')
    if 0 <= pa < pb and len([l for l in body[pa:pb].split('\n') if l.startswith('|')]) < 3:
        E('%s: the Proof table has no rows' % lid)
    fa, fb = body.find('**When it fails.**'), body.find('**Proof.**')
    if 0 <= fa < fb and len([l for l in body[fa:fb].split('\n') if l.startswith('|')]) < 3:
        E('%s: the failure table has no rows' % lid)
    n = len(e['lines']) + 1
    if n > 80:
        C('%s: %d lines; aim for 55 to 75' % (lid, n))
    if n < 30:
        C('%s: only %d lines; this is thin' % (lid, n))
    # symbols in the tree row
    toks = [t.strip() for t in re.findall(r'`([^`\n]+)`', tree)]
    paths = [t.split('::')[0].rstrip('.,;:)') for t in toks if PATHLIKE.match(t) and path_ok(t) and '*' not in t and '<' not in t]
    for t in toks:
        if PATHLIKE.match(t):
            continue
        if not re.match(r'^[A-Za-z_][A-Za-z0-9_]*(::[A-Za-z_][A-Za-z0-9_]*)*(\(\))?$', t):
            continue
        sym = t.replace('()', '').split('::')[-1]
        if any(tree_has(sym, q) for q in paths):
            continue
        if tree_has(sym, 'backend/crates'):
            C('%s: `%s` exists in the workspace but not in a path the "In the tree" row names' % (lid, sym))
        else:
            C('%s: `%s` in the "In the tree" row is nowhere under backend/crates: fine only if the row says it is missing' % (lid, sym))
    # contract block
    a, b = body.find('**Contract.**'), body.find('**State and bounds.**')
    if 0 <= a < b:
        m = re.search(r'```rust\n(.*?)```', body[a:b], re.S)
        if not m:
            E('%s: Contract needs a ```rust block' % lid)
        else:
            code = m.group(1).split('\n')
            def marker(c):
                c = c.strip().lower()
                if re.match(r'^new\b', c): return 'new'
                if re.match(r'^exists\b', c) or 'exists:' in c: return 'exists'
                if re.search(r'\bnew\b', c): return 'new'
                return None
            mode, depth, item = None, 0, None
            def close(it):
                if it is None:
                    return
                name, mk = it
                mk = mk or mode
                if mk == 'exists' and not tree_has(name, 'backend/crates'):
                    E('%s: Contract marks `%s` as existing but it is not under backend/crates' % (lid, name))
                if mk is None:
                    C('%s: Contract item `%s` has neither "// exists: path" nor "// new"' % (lid, name))
            for l in code:
                bodyc = l.split('//')[0]
                c = l.split('//', 1)[1] if '//' in l else ''
                mk = marker(c) if c else None
                if depth == 0:
                    d = re.search(r'\b(?:struct|enum|trait|fn|const|type|impl)\s+([A-Za-z_][A-Za-z0-9_]*)', bodyc)
                    if d:
                        close(item)
                        item = [d.group(1), mk]
                    elif not bodyc.strip() and mk:
                        close(item)
                        item = None
                        mode = mk
                    elif item is not None and mk and item[1] is None:
                        item[1] = mk
                elif item is not None and mk and item[1] is None and depth - bodyc.count('}') + bodyc.count('{') <= 0:
                    item[1] = mk
                depth = max(0, depth + bodyc.count('{') - bodyc.count('}'))
            close(item)

print('%s: %d lines, %d layer entries: %s' % (os.path.basename(path), len(lines), len(entries), ' '.join(e['id'] for e in entries)))
for m in errs:
    print('ERROR  ' + m)
for m in checks:
    print('CHECK  ' + m)
print('%d error(s), %d thing(s) to check' % (len(errs), len(checks)))
sys.exit(1 if errs else 0)

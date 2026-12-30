#!/usr/bin/env python3
"""Copy the four v15.0 volumes into the repository and bring the three README
files into agreement with them. Run from the repository root, after
assemble.py ran clean with --adr-file. It changes docs/ only; the ADR and its
index row are separate commits."""
import hashlib, os, shutil, sys

V = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(V, 'volumes')
SRC = 'docs/blueprint/source'
ADR = '0769-master-blueprint-v15-consolidates-five-editions-into-one-build-edition-and-opens-no-door.md'
VOLS = [
    ('algorik-master-blueprint-v15.0.md',
     'Master Blueprint v15.0, "The Build Edition", volume 1: the system and the build plan — owner-directed '
     'consolidated edition written in-repo, 2026-12-30; a target that opens nothing (ADR 0769, proposed)'),
    ('algorik-master-blueprint-v15.0-volume-2.md',
     'v15.0 volume 2: the Kernel, Perception and Cognition layers'),
    ('algorik-master-blueprint-v15.0-volume-3.md',
     'v15.0 volume 3: the Valuation, Decision, Execution and Risk layers'),
    ('algorik-master-blueprint-v15.0-volume-4.md',
     'v15.0 volume 4: the Money, Business, Growth and Platform layers'),
]


def swap(path, old, new, count=1):
    s = open(path, encoding='utf-8').read()
    if s.count(old) != count:
        sys.exit('%s: expected %d occurrence(s) of %r, found %d' % (path, count, old[:60], s.count(old)))
    open(path, 'w', encoding='utf-8').write(s.replace(old, new))


if not os.path.isdir(SRC):
    sys.exit('run from the repository root')

rows = []
for name, what in VOLS:
    src = os.path.join(OUT, name)
    data = open(src, 'rb').read()
    if b'@@' in data:
        sys.exit('%s still holds a placeholder' % name)
    shutil.copyfile(src, os.path.join(SRC, name))
    rows.append('| `source/%s` | %s | — | `%s` |' % (name, what, hashlib.sha256(data).hexdigest()))
    print(name, len(data), hashlib.sha256(data).hexdigest())

R = 'docs/blueprint/README.md'
s = open(R, encoding='utf-8').read()

# 1. the opening paragraph
old_intro = s[s.index('Master Blueprint **v14.0** (2026-12-29, owner-directed), Master Blueprint'):s.index('**v14.0 changes the target')]
new_intro = '''Master Blueprint **v15.0** (2026-12-30, owner-directed consolidated build
edition, in four volumes), Master Blueprint **v14.0** (2026-12-29,
owner-directed), Master Blueprint **v13.0** (2026-12-23, owner-directed
additive edition), Master Blueprint **v12.0** and GCP Full Platform Blueprint
**v3.0**, held here so that every requirement can be traced to a page or
section someone else can open. Adoption is the subject of ADR 0101 and ADR
0107, of the proposed
[ADR 0768](../adr/0768-the-blueprint-targets-real-money-earned-before-it-is-traded-through-four-doors-only-the-owner-opens-and-five-locks-stay.md)
for v14.0 and of the proposed
[ADR 0769](../adr/%s)
for v15.0.

**v15.0 is the edition to build from.** It puts v10.1, v12.0, GCP v3.0, v13.0
and v14.0 into one document with one vocabulary: @@LAYERS@@ layers in eleven
planes, each written to one template (what it takes and gives, its contract,
its state and bounds, how it fails, how it is proved, its build steps), with
what the tree already holds checked against the tree. It adds a build plan:
the questions that order the work, the phases, the tracks parallel sessions
can take without colliding, and the decisions only the owner can make. Three
things are true of it at once:

- It opens nothing. It adds no door and accepts none: ADR 0768 and ADR 0769
  are both proposed, and the rules files and every fence govern as before.
- It does not replace the register. The R12 and R13 rows still say what is
  built. v15.0 has no rows of its own until the `M15` document code and the
  `R15` files its Part 18.7 describes are written.
- Where it and an earlier edition disagree, its Part 1.5 says which reading it
  takes and why. Those readings bind when the owner accepts ADR 0769.

''' % ADR
s = s.replace(old_intro, new_intro, 1)

# 2. the source rows, after the v14.0 row
lines = s.split('\n')
at = [i for i, l in enumerate(lines) if l.startswith('| `source/algorik-master-blueprint-v14.0.md`')]
if len(at) != 1:
    sys.exit('v14.0 source row not found exactly once')
lines[at[0] + 1:at[0] + 1] = rows
s = '\n'.join(lines)

# 3. how the Markdown sources are cited
old = 'PDF ever disagree, the PDF is the source. The v13.0 and v14.0 sources are\nMarkdown and are cited by section.'
new = ('PDF ever disagree, the PDF is the source. The v13.0, v14.0 and v15.0 sources\nare Markdown. v13.0 and v14.0 are '
       'cited by section; v15.0 is cited by Part\nand by layer ID.')
if s.count(old) != 1:
    sys.exit('citation sentence not found')
s = s.replace(old, new)

# 4. precedence
old = s[s.index('1. v14.0 states the target.'):s.index('## What lives here')]
body = old
for n in (5, 4, 3, 2, 1):
    body = body.replace('\n%d. ' % n, '\n%d. ' % (n + 1)) if n > 1 else body
body = '2. ' + body[len('1. '):]
new = '''1. v15.0 is the edition to build from. It states the same target as v14.0 in
   one vocabulary and adds the build plan. Where it settles a disagreement
   between earlier editions (its Part 1.5), that reading takes effect when the
   owner accepts ADR 0769. It opens no door, and until it has register rows of
   its own the R12 and R13 rows govern what is scored.
''' + body
s = s.replace(old, new, 1)

# 5. the file count
if s.count('`source/` — the seven files above.') != 1:
    sys.exit('file count sentence not found')
s = s.replace('`source/` — the seven files above.', '`source/` — the eleven files above.')
open(R, 'w', encoding='utf-8').write(s)

swap('docs/README.md',
     '   (Master Blueprint v14.0, which sets a real-money target and carries v13.0,\n   v12.0 and GCP v3.0), its source hashes',
     '   (Master Blueprint v15.0, the consolidated build edition, which carries\n   v14.0\'s real-money target and v13.0, v12.0 and GCP v3.0), its source hashes')
swap('docs/architecture/README.md',
     '   v14.0 (which carries v13.0, v12.0 and GCP v3.0), its sources, hashes and\n   register. v14.0 sets a target; it opens no fence this page describes.',
     '   v15.0 (the consolidated build edition, which carries v14.0, v13.0, v12.0\n   and GCP v3.0), its sources, hashes and register. v15.0 and v14.0 set a\n   target; neither opens a fence this page describes.')
print('README files updated; fill @@LAYERS@@ in', R)

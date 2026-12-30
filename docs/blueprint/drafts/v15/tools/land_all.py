#!/usr/bin/env python3
"""Everything the v15.0 landing changes outside the four volumes, in steps.
Run from the repository root after assemble.py --adr-file ran clean.

  land_all.py claim     the index row in its claimed form, after 0768, and the
                        one context hunk of the pending ADR 0767 patch that
                        anchors on the rows after 0768 (own commit, first)
  land_all.py volumes   land.py: the four volumes and the three README files,
                        then the layer count
  land_all.py adr       the ADR file, and the claimed row becomes the proposed
                        row in the index and in the patch's context

Tried in one piece on 2026-12-30 and reversed: the four document suites,
release_step_patches and `qip blueprint check` passed."""
import os, shutil, subprocess, sys

V = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ADR = '0769-master-blueprint-v15-consolidates-five-editions-into-one-build-edition-and-opens-no-door.md'
CLAIM = ('| 0769 | *Claimed 2026-12-30 for the record of Master Blueprint v15.0, the consolidated build '
         'edition* — taken before the body is written, so that no parallel lane reads the same next number |')
ROW = ('| [0769](%s) | *Proposed 2026-12-30, for the owner* — Master Blueprint v15.0 puts v10.1, v12.0, '
       'GCP v3.0, v13.0 and v14.0 into one build edition in four volumes: one vocabulary, one entry for every '
       'layer written to one template and checked against the tree, and a build plan with the decisions only '
       'the owner can make. Accepting the record accepts the document as the plan to build from. It accepts '
       'neither ADR 0768 nor any door, and ADR 0003 and every fence stand. Opens nothing |') % ADR
LAYERS = '106'
INDEX = 'docs/adr/README.md'
PATCH = 'docs/blueprint/lanes/wave1227-R12-TICK-2085-adr-0767-protected.patch'


def read(p):
    return open(p, encoding='utf-8').read()


def write(p, s):
    open(p, 'w', encoding='utf-8').write(s)


if not os.path.isdir('docs/blueprint/source'):
    sys.exit('run from the repository root')
if len(sys.argv) != 2 or sys.argv[1] not in ('claim', 'volumes', 'adr'):
    sys.exit(__doc__)
mode = sys.argv[1]

if mode == 'claim':
    lines = read(INDEX).split('\n')
    at = [i for i, l in enumerate(lines) if l.startswith('| [0768](')]
    if len(at) != 1 or any(l.startswith('| [0769](') or l.startswith('| 0769 ') for l in lines):
        sys.exit('0768 row not found exactly once, or 0769 is already taken: re-read the index')
    lines.insert(at[0] + 1, CLAIM)
    write(INDEX, '\n'.join(lines))
    L = read(PATCH).split('\n')
    h = [i for i, l in enumerate(L) if l.startswith('@@ -385,6 +385,7 @@')]
    if len(h) != 1:
        sys.exit('the index hunk of the 0767 patch moved: re-cut by hand')
    a = [i for i in range(h[0], h[0] + 9) if L[i].startswith(' | [0725](')]
    b = [i for i in range(h[0], h[0] + 9) if L[i].startswith(' | [0747](')]
    if len(a) != 1 or len(b) != 1 or b[0] != a[0] + 1:
        sys.exit('the 0767 patch no longer has 0725 and 0747 as trailing context: re-cut by hand')
    keep = L[a[0]]
    L[a[0]] = ' ' + CLAIM
    L[b[0]] = keep
    write(PATCH, '\n'.join(L))

if mode == 'volumes':
    subprocess.run([sys.executable, os.path.join(V, 'tools', 'land.py')], check=True)
    p = 'docs/blueprint/README.md'
    s = read(p)
    if s.count('@@LAYERS@@') != 1:
        sys.exit('layer placeholder not found exactly once')
    write(p, s.replace('@@LAYERS@@', LAYERS))

if mode == 'adr':
    shutil.copyfile(os.path.join(V, 'adr-0769.md'), os.path.join('docs/adr', ADR))
    for p, old, new in ((INDEX, CLAIM, ROW), (PATCH, ' ' + CLAIM, ' ' + ROW)):
        s = read(p)
        if s.count(old) != 1:
            sys.exit('%s: the claimed row is not there exactly once' % p)
        write(p, s.replace(old, new))

print('landed:', mode)

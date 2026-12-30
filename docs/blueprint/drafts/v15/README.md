# Master Blueprint v15.0, a draft that is not in force

**v14.0 governs.** [ADR 0769](../../../adr/0769-v14-governs-scope-and-architecture-the-full-vision-is-kept-and-building-is-separated-from-switching-on.md)
decided on 2026-12-30 that no new edition or parallel set is started. This draft
was begun before that record and is kept here so that the work is not lost. It
changes no rule, opens no door and replaces no register row. The folder is not
meant for `main` as it stands: what happens to its content is the owner's choice.

It puts v10.1, v12.0, GCP v3.0, v13.0 and v14.0 into one vocabulary, with one
entry for each layer of the system: what the layer takes and gives, how it works
step by step, its contract, its bounds, how it fails, how it is proved, and what
is left to build.

| Path | What it is |
|---|---|
| `volumes/` | The assembled text, in four files. Read this. Never edit it: it is written by the tool |
| `parts/` | The source of the volumes, one file for each group of layers. Edit here |
| `SPEC.md`, `OUTLINES.txt` | The template every entry follows, and the sections of the earlier editions the crosswalk is checked against |
| `tools/assemble.py` | Checks every part against the template and the tree, then writes `volumes/` and `volumes/REPORT.txt` |
| `tools/check_part.py` | The same checks for one part file |
| `tools/land.py`, `tools/land_all.py` | Written to land v15.0 as an edition of its own. Do not run them: ADR 0769 refuses that, and the number they use is taken |
| `decision-record-draft.md` | The record that landing would have needed. It has no number |

```
python3 docs/blueprint/drafts/v15/tools/assemble.py
```

## What a status word in it is worth

The entries say what the tree held on 2026-12-29 and 2026-12-30, before pull
request 370. Names and paths are checked by the tool on every run. Whether a
running path calls a function was checked by hand only for the layers called
built and tested. The live record is the register under
`docs/blueprint/assessment/` and the pages under `docs/blueprint/components/`.

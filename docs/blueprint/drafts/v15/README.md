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

```
python3 docs/blueprint/drafts/v15/tools/assemble.py
```

## What a status word in it is worth

The entries say what the tree held on 2026-12-29, corrected on 2026-12-31 where pull
request 370 changed it. Names and paths are checked by the tool on every run. Whether a
running path calls a function was checked by hand only for the layers called
built and tested. The live record is the register under
`docs/blueprint/assessment/` and the pages under `docs/blueprint/components/`.

## What was taken out

Two scripts that would have landed this text as an edition of its own, and the
decision record written for that, were removed on 2026-12-31. ADR 0769 refuses a new
edition, and the record carried a number that a merged record now holds. They are in
this branch's history at `a771e9ad0`, should the owner supersede ADR 0769.

# Master Blueprint v15.0, a draft that is not in force

**v14.0 governs.** [ADR 0769](../../../adr/0769-v14-governs-scope-and-architecture-the-full-vision-is-kept-and-building-is-separated-from-switching-on.md)
decided on 2026-12-30 that no new edition or parallel set is started. This draft
was begun before that record and is kept here so that the work is not lost. It
changes no rule, opens no door and replaces no register row.

It is in `main` because the owner asked on 2026-12-31 for the work of every open
session to be merged there. That keeps it; it does not adopt it. What its content
becomes is still the owner's choice: the detailed design under v14.0, a replacement
for v14.0, or a draft that stays a draft.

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

## Found while checking, still true on 2026-12-31

- `qip-fastbrain` and `qip-deepbrain` bind the health port before they read the autonomy
  ceiling. A live ceiling still stops them; the order differs from the one
  `.claude/rules/architecture/00-boundaries.md` states.
- No deployed program applies the joint tail reserve (R12-RISK-4116), so the survival
  reserve leaves that loss out. The comment on `Platform::set_joint_tail_reserve_applied`
  says three programs do. The call is in
  `docs/blueprint/lanes/wave1204-B25-R12-RISK-4116-joint-tail-reserve-roots-apps.patch`,
  which waits on the owner accepting ADR 0685.
- `NetIntent::split_fill` gives a seller part of a buy when both sides net (entry EX3).
- No register row exists for this text or for v14.0 (Part 18.7).

## What was taken out

Two scripts that would have landed this text as an edition of its own, and the
decision record written for that, were removed on 2026-12-31. ADR 0769 refuses a new
edition, and the record carried a number that a merged record now holds. They are in
this branch's history at `a771e9ad0`, should the owner supersede ADR 0769.

# Handoff: claude/blueprint-v15-1798614649879

State only. No credentials, account identifiers, customer data, transcript or
private reasoning: this file is committed to a public repository.

Updated: 2026-12-31 at 8f786089b

## Objective

Put blueprints v10.1, v12.0, GCP v3.0, v13.0 and v14.0 into one text a session can build
from, with one entry for each layer.

## Done

- The draft: 107 layers in 11 planes, four volumes, and the tool that checks and builds them.
- It agrees with ADR 0769 and with the tree after pull request 370.
- Each of the 32 shared contracts is named by its producer and its reader.

## Decisions

- Not landed as an edition: ADR 0769 keeps v14.0 as the one governing blueprint.
- The landing scripts and their record were removed. They are in history at `a771e9ad0`.

## Outstanding

- What the draft becomes is the owner's choice (Part 18.9, D2). No pull request before it.
- No register row exists yet for this text or for v14.0 (Part 18.7).

Found while checking, still true on 2026-12-31, and in no layer entry:

- `qip-fastbrain` and `qip-deepbrain` bind the health port before they read the autonomy
  ceiling. A live ceiling still stops them; the order differs from the one
  `.claude/rules/architecture/00-boundaries.md` states.
- No deployed program applies the joint tail reserve (R12-RISK-4116), so the survival reserve
  leaves that loss out. The comments on `Platform::set_joint_tail_reserve_applied` and
  `tail::joint_world` say three programs do, and name a test that is not in the tree. Both are in
  `docs/blueprint/lanes/wave1204-B25-R12-RISK-4116-joint-tail-reserve-roots-apps.patch`, which waits
  on the owner accepting ADR 0685.

Found and recorded in an entry, worth doing early:

- `NetIntent::split_fill` gives a seller part of a buy when both sides net (EX3).

## Validation

- `assemble.py`: "layers written: 107 of 107", "errors 0, warnings 2".
- `./scripts/validate.sh`: "validate quick: 3 passed, 0 failed, 8 skipped". Documents only: the
  code, Terraform and frontend gates did not run.

## Paths

- `docs/blueprint/drafts/v15/README.md`, then `volumes/`. Edit `parts/`, never `volumes/`.
- `python3 docs/blueprint/drafts/v15/tools/assemble.py` after every edit.

## Blockers

- The owner's answer on D2.
- Image pushes to the cloud development project are refused: billing is off there. Only the owner
  can turn it on. The last deploy run that succeeded was on 2026-11-14.

## Next action

On "detailed design under v14.0": move the volumes beside v14.0, point its sections at them, and
make the wording say so, in one pull request the owner approves.

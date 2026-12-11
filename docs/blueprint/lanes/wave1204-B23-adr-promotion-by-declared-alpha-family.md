# ADR (number to be assigned): Promotion is judged against the compliance register by the sweep's declared alpha family; a sweep that declares none is refused; every root that promotes arms the register from the committed seed

- **Status**: Proposed (wave 1204, lane B23; the orchestrator numbers it)
- **Amends**: ADR 0155 section 22
- **Rows**: R12-GOV-6116
- **Rests on**: owner ruling 2026-10-31 (decision 14, second pass,
  ADR_THEN_IMPLEMENT) and 2026-11-29 decision 11 as its verifier revised it.

## Context

ADR 0155 section 22 judged a promotion against the compliance register by the
candidate's strategy family, which is the sweep's minted lineage name
(`evo-{subject}`). The owner refused to grant lineages one by one: a register
entry per lineage would be written to pass whatever the roots happen to run.
No root armed the register, so every deployed promotion went unjudged.

## Decision

1. `StrategyFactory::promote`, when armed, judges the alpha family the
   candidate's sweep *declared* (`StrategyCandidate::alpha_family`), never the
   sweep's name. A candidate that declares none is refused, naming the fix.
2. The committed seed `data/datasets/paper-eligibility.json` is copied by the
   Dockerfile to `/etc/qip/eligibility/paper-eligibility.json`. No second copy
   of the seed exists anywhere in the tree.
3. `qip-api` and `qip-deepbrain` arm `CentralConfig::promotion_eligibility`
   from that path for the paper jurisdiction and the venues and product
   classes of the catalogue they size against. They read the repository copy
   only under `QIP_DEPLOYMENT=local`. An unreadable, empty or recordless seed
   stops either process with exit 78. `qip-fastbrain` builds no
   `CentralConfig` and promotes nothing, so it is not armed.

## What it costs

Foundry sweeps declare no alpha family today, so an armed deep brain refuses
their promotions until a sweep declares one truthfully. That is the intended
restriction; nothing is eased, and no family is assigned by label.

## What would make this wrong

A promotion path that bypasses `StrategyFactory::promote`, or a root that
promotes without arming the register.

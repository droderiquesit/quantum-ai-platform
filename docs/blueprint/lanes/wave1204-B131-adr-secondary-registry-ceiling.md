# ADR (number to be assigned by the orchestrator): the secondary image registry is dev's replica in us-central1, ceilinged at USD 10 per month

- **Status**: Proposed 2026-12-18, for the owner. Drafted by wave 1204 lane
  B131; the orchestrator numbers it and writes the index row and the
  `Accepted` line under decisions 33.42 and 33.47.
- **Derives from**: owner decisions 33.42 (set `secondary_region` and fund it)
  and 33.47 (accept an ADR stating the replica's ceiling), and owner decision 5
  of 2026-10-25, which held the replica off until a region was named.
- **Rows**: R12-CICD-10046, R12-RES-9177.

## Context

`infrastructure/terraform/modules/registry/secondary.tf` declares a second
DOCKER repository in another region, with its own customer-managed key, with
immutable tags, with cleanup in dry run and with the pipeline able to push and
not delete. `deploy.yml` copies each signed digest there and reads it back when
the build environment's tfvars name a region. Both have been in the tree and
tested since R12-RES-9177; `secondary_region` has been `null` in all four
environments because the replica bills and no ceiling had been stated.

## Decision

1. dev's `secondary_region` is `us-central1`. test, stage and prod stay
   `null`; turning any of them on is its own decision.
2. The replica's ceiling is **USD 10 per month**: about 20 GB of image storage
   at an assumed list price of USD 0.10 per GB-month (USD 2), the replica's
   key (USD 0.06 per key version per month, one active version), and the
   cross-region copy of each signed digest at an assumed USD 0.01 per GB. The
   figures are assumptions, to be re-priced in the deploy brief; the ceiling
   is the decision, not the arithmetic.
3. The replica is funded as storage only: no second execution region, no
   replicated runtime, no pulls from it by workloads. It is the copy of the
   release that survives a loss of the build registry's region.
4. A breach of the ceiling is a stop, not a warning: the owner is told and the
   replica is turned off by setting the line to `null` in a reviewed diff; the
   repository and its key are not deleted by that (the key has
   `prevent_destroy`, and a key ring cannot be deleted at all).

## What it costs

Up to USD 10 per month in dev, and one permanent key ring in `us-central1`.
The ring survives the replica being switched off, which is the price of a key
Google cannot read and this platform can disable.

## What would make it wrong

A release artifact larger than the 20 GB the ceiling assumes, which the
cleanup policy (dry run today) would have to bound; or a decision that a
second region's key ring is not worth its permanence, in which case the answer
is a different design for the replica and not this line set to `null`.

## Index row

| 00NN | *Proposed 2026-12-18, for the owner* — the secondary image registry is dev's replica in us-central1, ceilinged at USD 10 per month |

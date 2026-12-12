# NNNN. The ledger's per-cell tail keys are sharded by cell, beside the chain, journal and watermark keys

Status: Proposed (wave 1204, lane B28, R12-DATA-9185). The orchestrator
numbers it; no number is claimed here (decision 33.287).

## Context

Decision 33.98 requires the ledger's Spanner schema to eliminate hotspots
before any scaling, with the autoscaling floor at 1000 processing units
(min = max = 1000, `modules/data` refuses a smaller floor at plan).
R12-LEDGER-8137 sharded three monotonic key families in `qip-ledgerd`:
`journal/`, `watermark/` and `chain/`. It left `tail/<cell>` unsharded as a
stated choice, but every apply rewrites the applying cell's tail, so every
commit of every cell wrote into the one `tail/` key range.

## Decision

1. A cell's tail is keyed `tail/<shard>/<cell>`, with the shard a fixed
   FNV-1a mix of the cell's bytes over the same sixteen shards
   (`KEY_SHARDS`). A read stays a single point lookup.
2. A store written before this opens at its tails: `LedgerStore::tail` falls
   back to the unsharded key, and the next apply for that cell moves the tail
   to its sharded key and deletes the old one in the same commit, so a cell
   never holds two tails.
3. The ledger's health body names its key layout per family (`chain`,
   `journal`, `tail`, `watermark`), each read from the key function itself,
   so a running ledger shows `sharded:16` or `unsharded` for each.

Covered: `chain/`, `journal/`, `watermark/`, `tail/`. Not covered, and why:
`order/`, `cycle/`, `custody*/`, `pending/`, `park/`, `cursor/`, `lot/`,
`operation/` and `balance/` are keyed by entity, not by a growing sequence,
and are written in proportion to the entities, not on every commit.

## What it costs

One migration write per cell on its first apply after upgrade. Tail keys no
longer sort by cell name, and nothing read them in that order.

## What would make this wrong

A measured deployed load in which one tail shard takes a disproportionate
share of writes (a cell set whose names hash together) would show the cell
hash is the wrong shard key.

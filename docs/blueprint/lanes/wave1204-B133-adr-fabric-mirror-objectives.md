# ADR NNNN (unnumbered draft, lane B133): The mirror feeds two fabric objectives, and under-replication of the replication-factor-one broker is the records the second region has not acknowledged

Status: Proposed. The orchestrator numbers this (33.287).

## Context

R12-OBS-9160 lists seven fabric objectives. Two were declared `SourceRule::Unbuilt`
because nothing in the tree measured them: partition under-replication ("the
broker holds no replica set to count": one broker on one disk at replication
factor one cannot be under-replicated in the Kafka sense), and mirror lag
("no fabric mirror runs"). Both reasons have since moved. The mirror exists and
records `qip_fabric_mirror_lag_records` and `qip_fabric_mirror_lag_seconds` at
every pass (ADR 0119 §2, R12-OBS-9148); it is simply not started by any binary
yet, and `StreamPolicy` still refuses every mirroring policy but `none` (C8).

Decisions 33.174 and 33.208 ruled how to count under-replication for the
replication-factor-one broker: a committed record the second-region mirror has
not acknowledged is held in one region only, and that is what under-replicated
means here.

## Decision

1. `fabric-partition-under-replication` reads
   `qip_fabric_under_replication_checks_total{outcome}`, one reading per
   measured stream per mirror pass: `within` when no committed record was
   unacknowledged by the mirror, `over` when some was. Its declared ceiling is
   zero records, which is the definition and not a tolerance; the fraction of
   readings it may miss is the objective's target (99.9% over a day).
2. `fabric-mirror-lag` reads `qip_fabric_mirror_lag_checks_total{outcome}`,
   the same reading judged against a declared ceiling of records the mirror may
   trail by. ADR 0119 §2 says lag is bounded by a stated figure per stream and no
   stream has committed one, so the ceiling reuses the consumer-lag figure
   (1000 records) as a proposed ruling. **The owner replaces it with each
   stream's own bound when a stream commits one.**
3. Both are recorded in `FabricdTelemetry::mirror_lag`, where the lag is
   measured, through the existing `check`, which reads the ceiling from the
   declaration so the recorder and the objective cannot carry two figures. A
   broker that runs no mirror records neither series and publishes both
   objectives unmeasured, as before; the change is that a running mirror now makes
   them measured.

## Consequences

- The row stays PARTIAL on what is still not built: no `qip-fabricd` main starts
  the mirror role, the second region is not authorised (ADR 0035), and `StreamPolicy`
  refuses mirroring. The objectives are measured the day those land; until then
  they are honestly unmeasured, which is what an `Unbuilt` rule also said, but now
  the series, the recorder and the tests exist.
- An asynchronous mirror trails the source by some records at almost every
  reading, so under a steady write rate the under-replication objective will
  burn its budget. That is the finding the ruling asks the objective to make,
  not an artefact: a record not yet in a second region is not yet protected from
  the loss of the first.

## What would make this wrong

A synchronous second-region quorum (rejected by ADR 0119) would make zero
outstanding records the normal state and this a different objective; a Spanner
managed stream's replica health would belong to a different series (ADR 0111 §1).

# ADR 0764: A dedicated probe stream proves the broker's retry and archive path from a node

- **Status**: **Proposed** 2026-12-20, accepted under decision 33 by
  owner decision 33.503 (`docs/blueprint/owner-decisions-2026-12-10.md`).
  As decision 33.287 sets out for drafts, this line changes to Accepted in
  the release patch. Drafted by wave 1204 lane B130; numbered by the
  orchestrator, which claimed 0764 in the index first (b62d798ff).
- **Date**: 2026-12-20
- **Rows**: R12-FABRIC-8092.
- **Keeps**: ADR 0100 (the broker and its archive), ADR 0112 (the node's fabric
  link is mutually authenticated), ADR 0006 and 0003 (paper trading; nothing
  here touches an order path).

## Context

Decision 33.494 asks for a check, run on the execution node as the node's own
identity, that sends one batch, sends it again, and then finds exactly one
copy in the archive. Decision 33.499 chose to carry that probe on
`telemetry.local` provided P4 segments are archived.

They are not. `telemetry.local` is class `p4_telemetry` with retention
`derived_state`, and `RetentionClass::archive_required` returns false for
`DerivedState` (`qip-events/src/event_fabric/policy.rs`). The catalogue test
`p1_and_p2_are_archive_required_and_p4_is_the_only_sheddable_class` pins that
answer for `telemetry.local`. The stream also declares `ack_profile = none`,
so a producer is never told a record was kept, and no grant lets any identity
produce to it. A probe on it could send a record and would then find nothing
in the archive for a reason that says nothing about the broker.

Decision 33.499 forbids the probe from using P0, P1 or P2, which are the
streams the platform's decisions rest on. A probe record in them would be a
record in the evidence.

## Decision

Declare one stream, `probe.local`, for the probe and for nothing else.

- Class `p3_research` (backlog allowed, leader-only acknowledgement), the one
  class that is archived, not sheddable and not a decision record.
- Retention `episodic`, which `archive_required` marks true, so the archive
  copy is owed and the check has something to find.
- `seal_age_ms = 1000`, so a segment closes within a second of the last
  record and the check's poll bound can be seconds rather than minutes.
- Quotas of one probe a minute per producer: `byte_quota_per_producer = 4096`,
  `message_quota_per_producer = 8`, `peak_bytes_per_second = 4096`, replication
  factor 1, mirroring none, `overload_policy = throttle_with_gap`.
- One topic, `probe.recorded`, with a body that carries only the cell name, a
  nonce and a marker field; its schema is added to the body lock so the
  producer can name it.
- Grants: `reflex:<cell>` produce, `own_key`; the operator identity reads and
  isolates it as it does every stream. No other identity produces.

The probe mode sends the same batch twice through a transport wrapper that
repeats the request, then reads the archive for the nonce. It polls to a
stated bound (three times the seal age plus the archive's own write
deadline) and reports UNMEASURED, never failure and never a hang, if the
object has not appeared by then. It asks for the archive by key prefix, so it
can never read another stream's object.

## Consequences

- One more entry in `streams.local.json` and `streams.managed.json`, one
  topic in the body lock, and an update to every catalogue and ACL table test
  that enumerates streams, each of which fails until it names the new stream.
- The archive holds one tiny object a run for as long as the probe is run.
  The landing bucket's expiry and the archive's retention lock apply as for
  any stream; the archive copy is locked and cannot be deleted early, which
  is bounded by the one-record-a-minute quota.
- The probe is a producer on a production broker. It is refused on any cell
  whose broker has no `probe.local`, so it cannot be run against a catalogue
  that predates this decision.

## What it costs

- No dependency, no new resource and no order path. The stream lives on
  the brokers the region already runs.
- The probe's `peak_bytes_per_second` of 4,096 joins the catalogue sum that
  sizes the broker's journal (decision 33.137). That is under a hundredth
  of a percent of the default 140 MiB/s, so the headroom check does not
  move.
- One archived object of a few hundred bytes per probe run, held under the
  archive's retention lock for the lock's full term and not deletable early.
  The one-record-a-minute quota bounds this. Its storage charge rounds to
  nothing beside the platform's own records.
- Every catalogue, body-lock and ACL test that enumerates streams must name
  `probe.local`, and each fails until it does. That is a one-time edit, and
  it is how the catalogue stays the one list of streams.
- One more producer identity on a production broker. It holds produce on
  this stream only, under `own_key`.

## What would make this wrong

- If the broker accepts the repeated batch as a second record rather than
  deduplicating it, the check reports two copies and fails. That is the
  finding the check exists to produce, not a flaw in the stream.
- If a later decision archives P4, this stream is redundant and the probe
  should move to `telemetry.local`; the stream would then be removed under
  its own ADR.

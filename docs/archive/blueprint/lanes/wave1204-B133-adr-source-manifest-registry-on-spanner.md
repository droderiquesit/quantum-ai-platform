# ADR NNNN (unnumbered draft, lane B133): A source manifest the platform cannot persist stops ingestion, and the registry lives in the ledger's Spanner instance

Status: Proposed. The orchestrator numbers this; lanes do not allocate numbers.

## Context

R12-DATA-8014 asks for a queryable Source Manifest Registry on Spanner or
AlloyDB. `qip_storage::gcp::manifest_registry::SourceManifestRegistry` (ADR 0113's
store, one row per original keyed by canonical URI) existed with no caller; every
manifest a connector arm accepted lived only in the 256-entry queue
`EvolutionEngine::document_manifests`. Decision 33.121 accepts the Spanner design with
`enable_spanner` false, one instance, floor = ceiling = 1000 PU; decision 33.169
puts the ledger and fabric databases in one nam3 instance.

## Decisions

1. The registry is a table in the instance 33.169 names, not a second instance.
2. `qip-deepbrain` registers every manifest a connector arm drains, before it
   enters the bounded queue. A registry that cannot take one returns an error
   and the manifest is not queued: a manifest the platform could not persist is
   a Knowledge Persistence breach, and ingestion that continues past it
   reproduces the loss this row exists to close.
3. A revision (the same original, a different hash) is not an error: the
   registry keeps what was first read, ingestion continues, and the count is
   exposed (`EvolutionEngine::manifest_revisions`). The revision itself is
   journaled by `SourceRevisionDetected`.
4. Off unless `QIP_MANIFEST_SPANNER_{PROJECT,INSTANCE,DATABASE}` are all set; a
   subset is a refusal at start. With `enable_spanner` false there is no
   database and the registry is off.
5. The round trip against the deployed instance is `qip source-manifest
   round-trip`, which writes one probe row under the source
   `qip-post-deploy-probe`.

## Supersession

None. Decision 33.121 defers the billed backup schedule, so ADR 0684 (seven days
of version history, no billed schedule) stands unchanged; this lane drafts no
superseding record for it. ADR 0035 concerns the execution node and is not
touched by this decision.

## Consequences

Unlocked by the dev `enable_spanner` hunk (`wave1204-B80-R12-LEDGER-10041-enable-spanner-protected.patch`)
plus the deep brain's variables, which a deploy-time patch adds to its manifest.
A Spanner outage stops the deep brain's sensing; that is chosen, not accidental.

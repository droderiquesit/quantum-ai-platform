# ADR (unnumbered draft, lane B135): the ledger machine's Spanner route and the settings it reads

Status: Proposed. The orchestrator numbers it. Lanes do not allocate ADR
numbers.

## Context

`qip-ledgerd` refuses to start unless `LedgerConfig::parse` finds
`QIP_LEDGER_FABRIC_URL`, `_STREAM` and `_PARTITIONS`, and its Spanner client
(`qip_storage::gcp::spanner`) speaks plaintext HTTP/1.1 and reaches Spanner
only through `QIP_GCP_ENDPOINT`, a TLS-terminating proxy (the transport has no
TLS stack and refuses `https` by name). Until this lane `modules/ledgerd`
wrote none of the four, so a deployed ledger exited at start, and the one
committed egress bootstrap (`infrastructure/egress/envoy.yaml`) has no Spanner
listener.

## Decisions proposed

1. **The ledger machine runs its own loopback Envoy**, from its own bootstrap
   `infrastructure/egress/envoy-ledgerd.yaml`: one listener
   (`127.0.0.1:9101`, prefix `/v1/projects/`), one upstream
   (`spanner.googleapis.com:443`), 30 s route and 5 s connect timeouts, no
   identity and no secret. It is not added to the shared bootstrap, because
   that is every Cloud Run sidecar's and the execution node's allowlist and
   would hand each a route to the authoritative ledger database. This is
   decision 33.130's shape (a per-instance bootstrap naming the hosts that
   instance needs) applied to the ledger. Restrictive reading: the root's
   `egress_allowed_upstreams` and the egress acceptance suite do not move.
2. **One P1 partition.** Decision 33.138 leaves the count unstated. The ledger
   and the broker must agree, and a ledger that reads fewer partitions than
   the broker writes never books the rest. One is the count with no such
   mismatch to make. The broker's `QIP_EVENT_FABRIC_PARTITIONS` is the fabric
   rows' to state (R12-FABRIC-9182); until it is, the broker, not the ledger,
   refuses to start.
3. **The ledger reads the catalogue's one `p1_outcomes` stream**, derived in
   `fabric.tf` from `infrastructure/event-fabric/streams.local.json`, so the
   stream name is not typed twice.
4. **The broker token is the ledger's own secret**, `qip-fabric-token-ledgerd`,
   fetched to a 0400 file named by `QIP_LEDGER_FABRIC_TOKEN_FILE`. The one IAM
   grant added is `roles/secretmanager.secretAccessor` on that secret. Its
   first version and the sha256 line in the broker's `identities` are release
   acts.
5. **Without a declared broker the ledger's URL names a `.invalid` host**, so
   the ledger starts, cannot connect and reports not-ready, rather than
   guessing an address.
6. **Decision 33.5 is read restrictively for R12-LEDGER-5018**: no
   `QIP_FABRIC_*` endpoint is configured for `qip-deepbrain` until the owner
   rules that 33.5 concerns the research stream only. Nothing here configures
   one.

## What would make this wrong

- A measured need for another Google API on the ledger machine. It would be a
  second host in `envoy-ledgerd.yaml` and a second ADR.
- The broker declaring more than one partition for the P1 stream.

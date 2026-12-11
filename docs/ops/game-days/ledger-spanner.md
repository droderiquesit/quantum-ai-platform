# Ledger of record on Spanner: the post-deploy check and drill

Rows: R12-LEDGER-10041, 10163, 10179, 8132, 8137. Run **after** a person has
applied, in this order and each after reading its plan:

1. `docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-enable-spanner-protected.patch`
   (dev `enable_spanner = true`; decisions 33.169 and 33.170; a USD 2,705
   a month hard stop, re-priced for nam3 in the deploy brief first).
2. A qip-ledgerd boot image, baked (R12-LEDGER-7009), whose self-link
   replaces `qip-ledgerd-not-yet-baked` in
   `docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch`,
   then that patch.

Nothing in this file applies, dispatches or bills anything.

## What still stops the ledger committing, as of 2026-12-11

Read this before running anything: on the committed tree, with both patches
applied, qip-ledgerd **refuses to start**, and that is the designed failure,
not a defect to work around.

- **No route to Spanner.** The binary's Google client speaks plaintext to a
  TLS-terminating proxy. The one committed egress bootstrap
  (`infrastructure/egress/envoy.yaml`) has no listener for
  `spanner.googleapis.com`, the ledger machine runs no proxy, and
  `modules/ledgerd` therefore writes no `QIP_GCP_ENDPOINT`. Adding the host
  changes the dialled-upstream list `qip-acceptance`'s `egress` suite pins.
- **No fabric to read.** `QIP_LEDGER_FABRIC_URL`, `_STREAM` and
  `_PARTITIONS` are required by `qip-ledgerd/src/config.rs` and no
  environment declares an `event_fabric_broker`.

Until both land, check 3 below cannot pass, and the record says so.

## The check

```
node scripts/game-day/ledger-spanner-check.mjs \
  --project algorik-qip-dev --environment dev --since <RFC 3339 instant before the drill>
```

Read-only, under the caller's own credential. It prints a
`qip.post-deploy.ledger-spanner/v1` record and exits 0 only if all five
checks hold: `instance` (ENTERPRISE_PLUS, nam3, 1000..1000 processing
units), `isolation` (the database binds the ledger writer and no one else;
no BigQuery connection names it), `committed` (a posting row besides the
`meta/` rows), `fenced` (`meta/writer` exists) and `refused` (the drill
below). Commit the record as `docs/ops/game-days/results/<date>-ledger-spanner.json`.

## The refused-start drill

The ledger must refuse to start on a database it cannot reach rather than
post anywhere else (ADR 0113 §1).

1. Note the time as `--since`.
2. On the ledger machine, as root, edit `/etc/qip/ledgerd.env` so
   `QIP_LEDGER_SPANNER_DATABASE` names a database that does not exist, and
   `systemctl restart qip-ledgerd.service`.
3. Confirm the unit exited and the journal holds
   `qip-ledgerd: refusing to start.`.
4. Restore the file by rebooting the machine (the startup script rewrites
   it from metadata), and confirm the unit is running again.
5. Run the check.

The check's tests are `scripts/game-day/ledger-spanner-check.spec.mjs`,
run by the scripts job through `harness.test.mjs`. Both files, and the
import, are in
`docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-check-held-crate.patch`
until it is applied: `qip-acceptance`'s `blueprint_rules` suite refuses a new
non-Rust tool without its entry in the accepted set, the patch carries that
entry, and that crate is held by another lane.

## Phase 4 (financial truth) exit test — R12-LEDGER-10163

Phase 4's deliverables, each with the check that proves it in the tree, and
the one exit test that only a deployment can run. The exit test passes when
**both** halves pass on the same commit:

| Deliverable | In-tree check | Deployed check |
|---|---|---|
| Spanner ledger writer | `qip-ledgerd` `tests/spanner.rs`: `a_ledger_on_spanner_books_each_delivery_in_one_transaction_and_holds_what_the_local_store_holds`, `a_deployed_ledger_starts_only_on_a_spanner_database_it_can_reach` | `committed`, `refused` |
| Writer fencing | `tests/spanner.rs`: `a_second_writer_claiming_the_spanner_ledger_fences_the_first_out` | `fenced` |
| Idempotency (exactly once in effect) | `tests/store.rs` and `tests/operations_on_the_stream.rs` property tests (R12-LEDGER-10179) | `committed` |
| Hotspot-safe keys | `tests/store.rs`: `consecutive_deliveries_for_one_cell_never_write_chain_keys_that_sort_in_write_order_and_the_chain_reads_back_in_sequence_order`; `tests/operations_on_the_stream.rs`: `consecutive_commits_never_write_sequence_keys_that_sort_in_write_order` | — |
| Reconciliation | `tests/store.rs`: `a_custody_statement_on_the_stream_that_agrees_with_the_booked_fills_records_no_break` and its refusing neighbours | — |
| Capital and risk envelope contracts | `qip-contracts` `capital.rs`, `risk_envelope.rs` unit tests | — |
| The store itself | `infrastructure/terraform/tests/ledger-spanner.tftest.hcl` (Enterprise Plus, nam3, 1000..1000) | `instance`, `isolation` |

In-tree half: `cd backend && cargo test -p qip-ledgerd --no-fail-fast` and
`cargo test -p qip-contracts --no-fail-fast`; `terraform test` in
`infrastructure/terraform`. Deployed half: the check above, all five held.
Until the deployed half has run, the phase has not met its exit test, and
nothing later may claim it has.

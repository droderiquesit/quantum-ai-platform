# R12-CAPITAL-4086 — post-deploy series (answering the r64 and r68 refutations of step 6)

**Superseded in part by decision 33.351 (r68).** The custody-halt pull runs
only on a `/cycle` whose API holds a mesh. qip-api builds one only when
`QIP_MESH_CELLS` is set, and dev's `api.yaml` sets none. So step 6 in
`wave1210-release-step.md` now checks the start-up banner and the first
cycle's `ledger obligations` problem state. It defers the two custody-halt
counters to the first release that sets `QIP_MESH_CELLS` for dev's qip-api.
The step-6 patch below is withdrawn: the step is edited in the register
directly.

The qip-api patch is kept. It now also carries
`a_cycle_with_a_ledger_reader_and_a_mesh_serves_both_custody_halt_series_at_metrics`,
which drives `POST /cycle` and reads both series off `GET /metrics`.
`release_step_series` refuses a series whose only recording site is behind
a setting dev's manifest does not set
(`a_series_recorded_only_behind_the_mesh_needs_QIP_MESH_CELLS_in_dev`).
`the_mesh_gate_describes_the_source` reads the gate's premise from
`routes.rs`, `main.rs` and `mesh.rs`.

The text below is the record as it was before 33.351.

Lane B23, wave 1204. Two patches for the orchestrator to fold, and one suite
already in the tree.

## Why

The second callers reader (reader_2026_12_12_r64, tree 6eae995bc) refuted
R12-CAPITAL-4086 on release step 6. Step 6 closed by reading qip-ledgerd's
custody-halt age gauge, and nothing on the committed deployment can read it:

- qip-ledgerd serves `/metrics` only behind its mutual-TLS listener;
- `fabric.tf` admits qip-api's certificate name alone;
- `modules/ledgerd` runs no Ops Agent receiver;
- `workload_metrics_exist` is false.

The reader also found that a halt being raised could not be observed.

## The patches, in order

1. `wave1204-B23-R12-CAPITAL-4086-custody-halt-series-qip-api.patch`
   (apps/qip-api, under 33.333):
   - **`halt_intake.rs`.** `carry` takes the platform's `Metrics`. On every
     pull that read the outbox, zero included, it records
     `qip_api_custody_halts_pulled_total` and
     `qip_api_custody_halts_acknowledged_total`.
   - **`routes.rs`.** The `/cycle` call passes `platform.telemetry().metrics`,
     the registry `/api/v1/metrics` already serves.
   - **`tests/mesh.rs`.** The existing carry test asserts both series:
     three pulled, one acknowledged, and an unreadable outbox moving
     neither. It also asserts that the scrape text carries them.
2. `wave1204-B23-R12-CAPITAL-4086-step6-release-step.patch`. It rewrites
   step 6 of the R12-CAPITAL-4086 section of `wave1210-release-step.md`.
   The new step reads the two qip-api series with the Monitor token, beside
   the start-up banner and the first cycle's `ledger obligations` problem
   state. It no longer names the ledger gauge.

Both were made against the tree at this lane's head and applied on a scratch
worktree.

## Already in the tree

`backend/crates/tests/qip-acceptance/tests/release_step_series.rs` reads the
R12-CAPITAL-4086 `**Check.**` step, with the two patches applied, or as the
tree stands once they are folded. It fails if any `qip_*` series the step
names has no non-test recording site in a binary dev's RunService manifests
deploy, crate plus `qip-*` dependency closure. A second test holds the
premise that the ledger's gauge is recorded in qip-ledgerd and nowhere
deployed.

## Evidence

- **qip-api on the scratch tree**, both patches applied:
  `cargo test -p qip-api --no-fail-fast` ran 25 binaries, 319 passed and
  0 failed. `cargo clippy -p qip-api --all-targets` printed no warnings.
- **Four mutations on `halt_intake.rs`**, each failing
  `custody_halts_pulled_from_the_ledger_reach_their_one_cell_and_only_the_carried_are_acknowledged`
  and restored byte-for-byte:
  1. Drop the pulled increment. Pulled reads 0.
  2. Count every halt as acknowledged before it is carried.
     Acknowledged reads 4.
  3. Drop the acknowledged count. Acknowledged reads 0.
  4. Count a failed pull. The pair reads (4, 1).
- **Three mutations on the lane patches**, each failing
  `every_series_the_4086_check_step_names_is_recorded_by_a_deployed_binary`:
  1. Name the old ledger gauge in step 6. It is reported unrecorded.
  2. Rename the pulled constant's series.
  3. Rename the `increment` call so it records nothing.
- **The suite on the folded scratch tree**, where both patches go through
  the reverse branch: 2 passed.

One limit is stated plainly. The `routes.rs` hand-off of the platform's
registry has no test of its own. No qip-api route test drives `/cycle` with
a ledger reader. The acceptance suite proves that a recording site exists in
the deployed binary. It does not prove which registry `/cycle` passes.

## Paper boundary

Intact. A custody halt can only stop a cell, and these patches only count
halts. All three layers are untouched:

1. `variables.tf`'s live-ceiling refusal.
2. `AutonomyLevel::deployable` in qip-api, qip-fastbrain and qip-deepbrain.
3. The qip-edge `Cell` constructor and qip-cost-router's
   `Determinism::Required` arm.

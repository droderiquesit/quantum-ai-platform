# Handoff: claude/determined-dijkstra-1r9opo

State only. No credentials, account identifiers, customer data, transcript or
private reasoning: this file is committed to a public repository.

Updated: 2026-12-30. The full test run was on `d5886fbb`.

## Objective

Build the platform the owner directed on 2026-12-30: the full vision kept, built in
dependency order, every real-world effect switched off until the owner opens it.

## Done

- v14.0 governs scope and architecture (ADR 0769, sections 73 to 76).
- Component register, gap matrix, phases 0 to 18, backlog: `docs/blueprint/components/`.
- BL-001 venue address refused before its credential is read.
- BL-002, BL-004 paper profit at `GET /pnl`, net of fees and compute.
- BL-003 deep brain refuses an event log lost by omission.
- BL-008 `qip release check`. BL-014 `qip deal screen`.
- BL-006 closed with no change; the reason is in the backlog.

## Decisions

- Owner: the review is advice; P3, P4, P6, P7 and P11 are not accepted.
- Waiting for the owner: ADR 0768, v14.0 section 44.3 replacements, section 59 doors.
- Nothing is pushed or opened as a pull request without the owner's word.

## Outstanding

- The portal build can fail on the pinned Next.js version, which has a known
  vulnerability (BL-007, now first). `npm audit` also listed 12 findings, one critical.
- 57 of 66 v13.0 requirements are built and no binary reaches them.
- Five crates are linked by nothing: money-engine, web-trust, frontier-ai,
  quantum-profit, ingest-fabric (BL-009 to BL-012, BL-023).
- `event-prediction-analyst` has a manifest and no code (BL-024).
- Lending terms in the example deal come from a secondary source (BL-019).

## Validation

- `cargo nextest run --workspace --no-fail-fast`: 13282 passed, 0 skipped.
- `cargo clippy --workspace --all-targets --all-features`: no warnings.
- `terraform fmt -check` and `validate`: clean. Hook tests: 0 failures.
- Node script tests: 149 passed. Portal: 212 browser tests passed, lint
  clean. `npm run build` stopped on the first try over a known Next.js vulnerability
  and passed on the second; the same happened earlier.
- Not run: ShellCheck (not installed here), CI, any plan or deployment.

## Paths

`docs/blueprint/components/backlog.md`, `backend/crates/services/qip-private-markets/`,
`backend/crates/runtime/qip-kernel/src/daily_profit.rs`,
`backend/crates/apps/qip-cli/src/{components,release,deal}.rs`

## Blockers

None for the next task. Pending release patches fix the lines around the last ADR
index rows and `qip-cli/src/lib.rs`; run `release_step_patches` after touching either.

## Next action

BL-007: move `next` to the fixed release named by the vendor advisory, then rerun the
portal lint, build and browser tests. After it, BL-009: put `qip-ingest-fabric`'s lawful-fetch decision ahead of the connectors.
Read `src/legality.rs`, find where `qip-data-finder` approves a source, and refuse
there. Build with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`, or the
disk fills.

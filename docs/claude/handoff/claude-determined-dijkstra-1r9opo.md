# Handoff: claude/determined-dijkstra-1r9opo

State only. No credentials, account identifiers, customer data, transcript or
private reasoning: this file is committed to a public repository.

Updated: 2026-12-30. The BL-010 commit message carries the latest full run.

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
- BL-007 Next.js upgraded. BL-009 permission is decided before a page is requested.
- BL-010 takedown, correction and opt-out on the live path (ADR 0770, proposed).
- BL-006 closed with no change; the reason is in the backlog.

## Decisions

- Owner: the review is advice; P3, P4, P6, P7 and P11 are not accepted.
- Waiting for the owner: ADR 0768, v14.0 section 44.3 replacements, section 59 doors.
- Nothing is pushed or opened as a pull request without the owner's word.

## Outstanding

- One lint-only audit finding waits for 2027-01-05 (BL-025).
- A removal does not reach computed features, the news index or packs (BL-028).
- 57 of 66 v13.0 requirements are built and no binary reaches them.
- Five crates are linked by nothing: money-engine, web-trust, frontier-ai,
  quantum-profit, ingest-fabric (BL-011, BL-012, BL-023, BL-026, BL-027).
- `event-prediction-analyst` has a manifest and no code (BL-024).
- Lending terms in the example deal come from a secondary source (BL-019).

## Validation

- Read the counts in the BL-010 commit message, then rerun; do not quote them.
- Portal and landing checks were last run on the BL-007 commit, `354f4888`.
- Not run: ShellCheck (not installed here), CI, any plan or deployment.

## Paths

`docs/blueprint/components/backlog.md`, `backend/crates/services/qip-private-markets/`,
`backend/crates/runtime/qip-kernel/src/daily_profit.rs`,
`backend/crates/apps/qip-cli/src/{components,release,deal}.rs`

## Blockers

None for the next task. Pending release patches fix the lines around the last ADR
index rows and `qip-cli/src/lib.rs`; run `release_step_patches` after touching either.

## Next action

BL-011: read `qip-quantum-profit/src/benchmark.rs` and compare it with what
`qip-quantum` and `qip-optimization-engine` already check before a quantum result is
used. Link only what is missing. Build with `CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`, or the disk fills.

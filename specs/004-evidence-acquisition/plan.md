# Implementation Plan: Evidence Acquisition

**Branch**: none (package `004-evidence-acquisition`) | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The connector runtime, the licence gate, the quarantine and the sequence tracker already work for market data. This plan makes them general: a register that alone opens the way out, exact bytes kept where rights allow, one versioned mapping for every fact, and deletion that reaches copies. It connects two tested crates nobody uses and stops the finder from activating sources by itself.

## Technical Context

**Language/Version**: Rust 2024, toolchain 1.94.1

**Primary Dependencies**: workspace crates only. No new package

**Storage**: store port with a local implementation first (`SD-03`); the deployed store is open (`OD-STORE`)

**Testing**: `cargo test`; the connector test harness and emulator; a fixed corpus of corrupt and hostile inputs

**Target Platform**: Linux container

**Project Type**: libraries in existing programs

**Performance Goals**: `NFR-08`: freshness per class, missing items reported within twice their interval. Targets, not measured

**Constraints**: no fetch outside the register; bounded size, time and memory; every input is untrusted

**Scale/Scope**: about 100 sources, mostly daily or slower

## Constitution Check

| Principle | Before design | After design |
|---|---|---|
| I. No live order | Pass | Pass. Sources are read only |
| II. Evidence | Pass | Pass. Shadow results are labelled as shadow |
| III. Refuse, fail closed | Pass | Pass. Unread terms, lapsed rights and a missing check all stop collection |
| IV. Determinism | Pass | Pass. Mapping is versioned rules; discovery by a model ends in a proposal |
| V. Reproducible | Pass | Pass. Same bytes and mapping version give the same records |
| VI. Boundaries | Pass | Pass. No new crate; only the existing runtime opens connections |
| VII. Tests that can fail | Pass | Pass. Each task names the break that must make its test fail |
| VIII. Secrets, rights, privacy | Pass | Pass. Rights are checked at each use; bytes are kept only where a record permits it |

**Unratified proposals relied on**: `INV-05` and `INV-12`. They tighten existing rules. The owner ratifies them under `OD-CONSTITUTION`.

**Conflicts**: today's finder activates free sources by rule, which the blueprint does not allow. The stricter reading is planned behind a switch; `OD-AUTOSOURCE` is the owner's.

## Project Structure

### Documentation (this feature)

```text
specs/004-evidence-acquisition/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/evidence.md
└── checklists/
```

### Source Code (repository root)

```text
backend/crates/services/qip-data-finder/src/         # register, rights record, proposals, retention
backend/crates/services/qip-market-ingestion/src/connector/   # fetching, raw bytes, checks, mapping
backend/crates/services/qip-ingest-fabric/src/       # pace and budget; gains its first caller
backend/crates/services/qip-web-trust/src/poisoning.rs   # screening; gains its first caller
backend/crates/services/qip-streaming/src/           # pushed messages
backend/crates/edge/qip-sequencing/src/tracker.rs    # reused unchanged
backend/crates/tests/qip-acceptance/tests/evidence_journeys.rs   # new
```

**Structure Decision**: collection stays in the crates that do it today. The unused fabric and trust crates hold better rules for pace and screening than the runtime, so the runtime calls them and its own duplicates go.

## What is reused, and how it changes

| Existing | Use here | Change |
|---|---|---|
| Licence gate, robots rules and registration in `qip-data-finder` | The register and its rights | Twelve permissions instead of today's set; a person's reading is required |
| Connector runtime, limits, digests, harness | Every fetch | Keeps bytes when permitted; runs only from active records |
| Quarantine | Every input, not only market data | More checks; a reason and an exit by a person |
| `qip-ingest-fabric` frontier and budget (no users today) | Pace and limits | Connected; the finder's overlapping schedule code is removed |
| `qip-web-trust` screening (no users today) | Instruction and poisoning checks | Connected to the quarantine |
| Evidence removal in `qip-kernel` | Deletion | Extended to lists of derived items, with a certificate |

## Integration order

1. Register and rights (story 1).
2. Raw bytes and checks (story 2), then the common form (story 3).
3. Pace (story 5) and streams (story 4), separately.
4. Deletion (story 7), once lineage from `ALG-MEMORY` exists; discovery proposals (story 6) at any time after the register.

## Observability

Fetches by source and outcome, refusals by reason, quarantine size and age, mapping failures and unmapped fields, freshness against each interval, cost by source and the decisions it served, deletions open and their age. Alerts: a contact outside the register, an expected item missing, quarantine growing, a deletion older than 20 days.

## Migration, rollout and rollback

- **Off → shadow**: the register answers beside the present static list and differences are recorded. Bytes are kept only for sources whose record permits it.
- **Shadow → enforce**: collection runs from the register alone, when a week shows no wanted source refused.
- **Rollback**: the static list governs again. Kept bytes and records stay.
- Existing sources get a record marked *not read*. Each continues only after a person reads its terms, so the switch is made source by source.

## Complexity Tracking

| Added complexity | Why needed | Simpler alternative rejected because |
|---|---|---|
| Exact bytes in a store of their own | A reading error can only be repaired from the original | Keeping only a digest proves what was read but cannot correct it |
| Checks as a separate stage | A hostile file must not reach the code that trusts it | Checking inside the mapper runs the risk in the wrong place |

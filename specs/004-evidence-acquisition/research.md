# Research: Evidence Acquisition

Sources: blueprint chapters 11, 12 and 45.4; the component audit; the code named below. No terms of any source were read for this plan.

### R1. Keeping originals

- **Decision**: Keep the exact bytes when the rights record permits it, otherwise the digest and the reason
- **Rationale**: `EV-03`; today's digest-only rule came from a licensing choice
- **Alternatives**: Keep nothing (no repair); keep everything (breaks some terms)

### R2. What opens the way out

- **Decision**: The outbound list is generated from active records and signed; the last signed list survives an outage
- **Rationale**: `EV-01`
- **Alternatives**: A hand-kept list (drifts from the rights)

### R3. Two schedulers and two trust checkers exist

- **Decision**: Use the unused, more complete ones and remove the duplicate logic they replace
- **Rationale**: The audit found overlap between `lifecycle.rs`, `frontier.rs` and `budget.rs`
- **Alternatives**: Keep both (two answers about one limit)

### R4. Streams

- **Decision**: Keep the machinery for four kinds of signal only; poll everything else
- **Rationale**: Chapter 11 found no outside subject that needs one
- **Alternatives**: Stream all sources (cost without an earlier decision)

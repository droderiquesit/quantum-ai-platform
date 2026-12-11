# ADR (draft): Amend ADR 0146 decision 6 — three refuse-only conduct checks, each with a stated input

- **Status**: Proposed. Accepted under decision 33.255 (owner decisions of
  2026-12-10); numbered and indexed at the release step (33.287). Lane B83
  does not claim a number.
- **Date**: 2026-12-11
- **Amends**: ADR 0146 decision 6.
- **Rows**: R12-RISK-4103.
- **To be implemented in**: `qip-agency`'s `conduct_brain.rs` (`ConductGate`,
  `checks`, `EvidenceDecl`, `ResolvedEvidence`, `ConductPolicy`) and
  `guard.rs` (`ActionGuard::preflight_observed`, `ActionGuard::authorise`).
  Not built by this lane; see "State".

## Context

ADR 0146 decision 6 declined three of RISK-4103's exposures — causal
overclaiming, action-channel compromise and externalities — because no
input stated them, and a check with no input is a control that cannot fire.
That reasoning stands. Decision 33.255 accepts building each check **from an
input it names**, with one property held over all three: each can only
refuse. None may admit a draft another check refused, and none may lower a
bound another check holds.

## Decision

Decision 6 of ADR 0146 is amended to read: the three checks are built, each
from the input below, and each refuses only.

1. **Overclaiming, from recorded confidence.** The platform's evidence record
   gains the confidence it recorded for a statement: `EvidenceDecl` and
   `ResolvedEvidence` gain `confidence_bps`, the same `0..=10000` basis
   points a citation carries, refused outside that range. A citation whose
   `confidence_bps` exceeds the confidence the platform recorded for that
   evidence is refused: the draft asserts more than the evidence holds. The
   comparison is against the operator's record, never against the
   requester's own figure, for the reason R12-AGENCY-1056 gave for the
   resolver. A record that states no confidence leaves the citation
   unchecked on this axis and is reported as such in the check's reason, so
   "not checked" never reads as "within".
2. **Channel compromise, from a release fingerprint.** At preflight the gate
   records a fingerprint of each released draft — the same canonical form the
   cross-pass voice record already hashes. At `authorise`, immediately before
   the adapter call, the draft the guard holds for that step is fingerprinted
   again and compared. A mismatch is refused as a compromised action channel:
   what would be sent is not what was checked. The voice record's history is
   the baseline ADR 0146 found missing; the fingerprint is what makes a
   deviation from it a fact rather than a judgement.
3. **Externalities, from an operator finding.** `ConductPolicy` gains
   `externality_findings`: each names a subject (an instrument, a topic, an
   audience) and the externality the operator recorded for it, with a
   reason. A draft naming a listed subject, as a whole word, is refused
   unless it carries a disclosure of kind `externality` whose text is not
   blank. An empty list refuses nothing and is reported by the policy's
   load, so an operator reading the start-up log sees that the check has no
   input.

All three are evaluated by `ConductGate::evaluate` beside the existing
seven, so they reach every `engine::execute` adapter call and every ambient
draft, and they appear in the channel-health dimensions as their own checks.
Decision 7 is unchanged: the kernel's ACT stage still does not call the
conduct brain.

## What would make this wrong

- Overclaiming fires only where an operator's manifest states confidence.
  On a committed configuration with no such manifest it refuses nothing, and
  the row's verification ("a test drives each") is met by tests, not by a
  deployed input. A reader should hold the row at that.
- The release fingerprint guards a seam that, in one process with an
  immutable pass, cannot change between preflight and `authorise`. It is a
  structural assertion in the sense of decision 26: it holds what the type
  system nearly holds, and becomes load-bearing the day a pass is mutable or
  a draft crosses a process boundary before release.

## State

Lane B83 wrote this record and built none of the three checks. The row stays
STILL-PARTIAL: the three checks, their tests and mutation runs remain.

## The paper-trading boundary

Untouched. Every check only refuses an external draft; none reaches the
order path, `AutonomyLevel::deployable`, the Terraform autonomy validation or
`qip-edge`'s `Cell` constructors.

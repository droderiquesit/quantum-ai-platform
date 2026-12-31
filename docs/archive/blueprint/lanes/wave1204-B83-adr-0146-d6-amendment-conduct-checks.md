# ADR (draft): Amend ADR 0146 decision 6 — three refuse-only conduct checks, each with a stated input

- **Status**: Proposed. Accepted under decision 33.255 (owner decisions of
  2026-12-10); numbered and indexed at the release step (33.287). This draft
  does not claim a number.
- **Date**: 2026-12-11, revised after reader rounds r89-r94 and decisions
  33.417, 33.425, 33.432 and 33.434.
- **Amends**: ADR 0146 decision 6.
- **Rows**: R12-RISK-4103.
- **Built in**: `qip-agency`. `conduct_brain.rs` holds `ConductGate::evaluate`,
  `checks::check_overclaiming`, `checks::check_externality`,
  `checks::check_externality_computed`, `ExternalitySource`,
  `ExternalityFinding`, `ConfidenceRecord`, `EvidenceDecl` and
  `ResolvedEvidence`. `guard.rs` holds `release_fingerprint` and
  `ActionGuard::authorise`. `ambient_intake.rs` holds `IntakeConfig`,
  `AmbientIntake::open`, `AmbientIntake::open_with_externality` and
  `AmbientIntake::startup_notices`.

## Context

ADR 0146 decision 6 declined three of RISK-4103's exposures — causal
overclaiming, action-channel compromise and externalities — because no
input stated them, and a check with no input is a control that cannot fire.
That reasoning stands. Decision 33.255 accepts building each check **from an
input it names**, with one property held over all three: each can only
refuse. None may admit a draft another check refused, and none may lower a
bound another check holds.

Reader round r89 then showed that a check fed only by an empty committed
manifest is the `MaxExpectedShortfall` failure again, and decision 33.417
required each input to be computed, not hand-written. Decision 33.425 records
that the tree has no computing source for externality.

## Decision

Decision 6 of ADR 0146 is amended to read: the three checks are built, each
from the input below, and each refuses only.

1. **Overclaiming, from recorded confidence.** `EvidenceDecl` and
   `ResolvedEvidence` carry `confidence_bps: Option<i64>`, basis points
   `0..=10000`, refused outside that range and never clamped.
   `checks::check_overclaiming` refuses a citation whose `confidence_bps`
   exceeds the confidence the platform recorded for that evidence: the draft
   asserts more than the evidence holds. The comparison is against the
   operator's record, never against the requester's own figure, for the
   reason R12-AGENCY-1056 gave for the resolver. A record that states no
   confidence, an unresolved citation, or no attached record leaves the
   citation unchecked on this axis, and the passing result's reason says
   `unchecked: ...`, so "not checked" never reads as "within". The gate takes
   its record from `ConductGate::with_confidence_record` (a
   `ConfidenceRecord`) and falls back to the evidence resolver.
2. **Channel compromise, from a release fingerprint.** At preflight the guard
   records `release_fingerprint` of each released draft: channel, sender
   identity, audience and content, plus the disclosures, length-prefixed over
   the exact bytes. At `ActionGuard::authorise`, immediately before the
   adapter call, the draft the guard holds for that step is fingerprinted
   again and compared. A mismatch, or a step with no draft at release, is
   refused as a compromised action channel: what would be sent is not what
   was checked. This is stronger than `voice_fingerprint`, which normalises
   case and punctuation and so would miss a changed byline.
3. **Externalities, from a computed source, restrictive until one exists.**
   The input is `ExternalitySource::findings(&CommunicationDraft)`, evaluated
   by `checks::check_externality_computed(draft, findings, source,
   required)`. As built:
   - **No producer exists in the tree.** `ExternalitySource` is a trait; its
     only implementations are test doubles in `tests/conduct_brain.rs` and
     `tests/ambient_intake.rs` (decision 33.425).
   - **Restrictive read when there is no producer.** A gate built with
     `ConductGate::require_externality` and no source refuses every draft:
     absence of a producer is never read as absence of an externality.
     A gate that does not require it (the default, and
     `checks::check_externality` over operator findings alone) passes with
     `unchecked: no externality finding is stated` when it has nothing to
     fire on, rather than reading as a clean bill.
   - **Operator findings narrow only.** `ConductPolicy::externality_findings`
     and the intake manifest's `externality_findings` add subjects. A draft
     naming a listed subject, as a whole word, is refused unless it carries a
     disclosure of kind `externality` with non-blank text. Findings add to
     what a source computes and never replace it.
   - **Clearances are refused, never honoured.** The intake manifest type
     accepts `externality_clearances` so they can be refused by name.
     `IntakeConfig::validate` returns a denial naming the first cleared
     subject, through both `AmbientIntake::open` and
     `AmbientIntake::open_with_externality`. An operator statement may narrow
     the door and never widen it.
   - **The ambient door writes no draft until a producer exists.**
     `AmbientIntake::open` sets `require_externality` and attaches no source,
     so every draft is withheld on externality grounds. Only
     `AmbientIntake::open_with_externality` opens it, over a source.
     `AmbientIntake::startup_notices` says so at start-up: externality is
     unproduced and the door is held shut. Decision 33.432 applies the
     deep-brain patch at the release step regardless, because the restrictive
     side is the side decision 33.425 chose.
   - **The door does not author an externality disclosure** (decision
     33.434). The door builds its own `CommunicationDraft`, which carries
     only the `internal_draft` disclosure. A computed finding for the subject
     of the door's own draft therefore withholds it; a finding for another
     subject still drafts. The release path for a disclosed finding belongs
     to `ConductGate` and is proven there. Letting the door describe a risk
     to third parties in its own words is new behaviour and needs its own row
     and ADR.

Two of the three, the overclaiming and externality checks, are evaluated by
`ConductGate::evaluate` beside the existing seven, so the gate holds nine
per-draft checks. The third, the fingerprint comparison, runs in
`authorise`. Between them they reach every `engine::execute` adapter call and every
ambient draft. Decision 7 is unchanged: the kernel's ACT stage still does not
call the conduct brain.

## What would make this wrong

- Overclaiming is fed, at the ambient door, by the severity the platform
  recorded for the signal. `AmbientOpportunity::advise` copies
  `recorded_severity_bp` from the signal itself, never from the requester;
  the door builds a `ConfidenceRecord` per draft from it, lowered and never
  raised by the manifest's `recorded_confidence`. The draft's citations carry
  the router's `priority_bp`, so a priority above the recorded severity is
  refused. The router sets priority to severity, so an honest advisory sits
  exactly on the bound. This holds for every advised opportunity on the
  committed configuration, whose manifest is empty. Outside the ambient door
  the check fires only where an operator supplies a record with confidence
  (an `EvidenceManifest` or `ConfidenceRecord`); with none it refuses nothing
  and says `unchecked`. A reader should hold the row at that.
- The ambient door's evidence ids are detectors' own labels, not records of
  the evidence fabric, so factual support and provenance do not resolve
  against them. Overclaiming is the one evidence check the door can run.
- The release fingerprint guards a seam that, in one process with an
  immutable pass, cannot change between preflight and `authorise`. It is a
  structural assertion in the sense of decision 26: it holds what the type
  system nearly holds, and becomes load-bearing the day a pass is mutable or
  a draft crosses a process boundary before release.
- Externality is not computed anywhere. Until a producer is built, the
  ambient door releases nothing, and the platform has no externality
  coverage beyond what an operator narrows. Building a producer is its own
  row and is not a condition of R12-RISK-4103 (decision 33.432).

## State

All three checks are built and tested.

- Overclaiming: `checks::check_overclaiming`. Tests:
  `tests/conduct_brain.rs::overclaiming_refuses_only_against_a_recorded_bound_and_says_when_it_could_not_check`;
  `tests/ambient_intake.rs::a_signal_citing_more_confidence_than_recorded_is_withheld_at_the_ambient_door`,
  `::the_committed_configuration_alone_withholds_a_draft_claiming_more_than_the_signal_recorded`,
  `::advise_records_the_signals_own_severity_whatever_priority_the_event_states`.
- Channel compromise: `release_fingerprint` and `ActionGuard::authorise`.
  Test, in `guard.rs`:
  `a_draft_changed_between_the_check_and_the_send_is_refused_at_authorise`.
- Externality: `checks::check_externality` and
  `checks::check_externality_computed`. Tests:
  `tests/conduct_brain.rs::externality_findings_refuse_a_named_subject_without_the_disclosure_and_state_an_empty_input`,
  `::the_externality_check_reads_an_absent_producer_restrictively_only_when_one_is_required`,
  `::a_computed_externality_finding_is_released_by_the_gate_once_the_draft_discloses_it`;
  `tests/ambient_intake.rs::the_door_is_held_shut_with_no_externality_producer_even_with_every_other_input_permissive`,
  `::the_start_up_log_says_the_door_is_held_shut_until_externality_is_produced`,
  `::the_ambient_door_withholds_a_draft_naming_a_finding_subject_without_the_externality_disclosure`,
  `::a_computed_finding_for_the_signals_subject_withholds_because_the_doors_own_draft_discloses_no_externality`,
  `::a_directly_pushed_clearance_is_refused_by_both_constructors_naming_the_first_subject`.

What remains is the release step, not code: apply lane B83's deep-brain patch
(decision 33.432), and number and accept this ADR (33.287).

## The paper-trading boundary

Untouched. Every check only refuses an external draft; none reaches the
order path, `AutonomyLevel::deployable`, the Terraform autonomy validation or
`qip-edge`'s `Cell` constructors.

# ADR (draft): Credential expiry is a gauge and a narrowing halt under source `credential`

- **Status**: Proposed. Accepted under decision 33.253; numbered and indexed at
  the release step (33.287). Lane B83 does not claim a number.
- **Date**: 2026-12-18
- **Completes**: ADR 0155 sections 14 and 15. **Rows**: R12-RISK-4101.
- **Not built by this lane**; see "State".

## Context

ADR 0155 section 15 left credential expiry unbuilt because a paper platform
has no venue credential to expire (ADR 0003) and the cell cannot read Secret
Manager. Decision 33.253 accepts recording the design so the day a
credential exists it has a measurement and a deterministic limit.

## Decision

1. **Input.** A per-venue `not_after` instant in signed policy
   (`PolicyItem::VenueCredentialNotAfter`), produced by the centre from the
   operator's own record and never read from the venue or a secret. Unproduced
   on every paper deployment, and then absent from the wire and the signing
   string, as `acceptable_builds` is while unproduced.
2. **Measurement.** `qip_edge_credential_seconds_to_not_after{venue}`, a gauge
   of `not_after - now` on the cell's clock, written every pass including a
   halted one; absent, not zero, for a venue with no produced `not_after`.
3. **Limit.** A cell takes no new exposure at a venue whose `not_after` is at
   or before `now + lead`, and halts as `qip_edge_halted{source="credential"}`
   (a fifth source beside kill_switch, policy, polled and journal; deployment
   is the sixth by ADR 0155 section 14). The lead window is an operator value in
   the same policy item, refused at zero. Narrowing only: a rollback can
   neither release nor impose it, like the deployment halt.
4. **Refusal gate.** `GATE_CREDENTIAL_EXPIRY`, a `pub const`, so the
   `qip_edge_refusals_total{gate}` label stays bounded.

## What would make this wrong

On a paper platform nothing produces `not_after`, so the check fires on no
deployment; the row's measurement is proven by test, not by a deployed input.
A produced `not_after` the operator forgot to renew halts the venue, which is
the intended failure and an outage wearing a plan's clothes: the alert must say
so.

## State

Lane B83 wrote this record only. The policy item (a wire and signing-string
change), the gauge, the halt and their tests remain.

## The paper-trading boundary

Untouched: the Terraform layer (`infrastructure/terraform/variables.tf`
refusing `supervised_live`, `limited_autonomous_live` and `autonomous_live`),
`AutonomyLevel::deployable` in `qip-api`, `qip-fastbrain` and `qip-deepbrain`,
and `qip-edge`'s `Cell` constructors.

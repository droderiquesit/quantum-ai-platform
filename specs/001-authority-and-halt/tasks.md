# Tasks: Authority and Halt

**Input**: Design documents from `specs/001-authority-and-halt/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Required. Each task carries its own tests, because a change without them cannot be reviewed on its own. *Break* names the fault that must make those tests fail before the task is done.

**Organization**: One task is one reviewable change. Tasks are grouped by user story.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: may run at the same time as other open tasks, because files and contracts do not overlap
- **Key**: durable work key, also used by the issue. **Needs**: tasks or work keys that must be finished first

## Phase 1: Setup (Shared Infrastructure)

No separate setup. New crates are created by the first task that needs them.

## Phase 2: Foundational (Blocking Prerequisites)

- [ ] T001 Define the proposal, decision, approval, envelope, warrant and halt types with their digest in `backend/crates/libs/qip-warrant/` (new), following `contracts/decisions.md`
  - Key: ALG-AUTH-TYPES-01
  - Covers: AC-003, AC-016, AC-018
  - Fields: data-model.md `Proposal.digest`, `Proposal.baseline`, `Proposal.amount_at_risk`, `Policy decision.answer`, `Warrant.state`, `Halt.level`
  - Needs: none
  - Risk: High
  - Proof: `cargo test -p qip-warrant`; published canonical-form vectors, every altered field, forged signature, expired and not-yet-valid warrant; no value names a live financial effect
  - Break: leave one field out of the digest

## Phase 3: User Story 1 - Refuse what is not plainly allowed (Priority: P1) 🎯 MVP

**Goal**: a trustworthy answer to "may this happen?", with nothing able to happen yet.

**Independent Test**: synthetic proposals against a synthetic verified state, compared with known answers.

- [ ] T002 [US1] Evaluate signed rule data, derive level and class, and add up split proposals in `backend/crates/services/qip-authority/src/rules.rs` (new)
  - Key: ALG-AUTH-POLICY-01
  - Covers: AC-001, AC-002, AC-003, AC-007, AC-008, AC-047, AC-049
  - Fields: data-model.md `Policy decision.rule_version`, `Policy decision.missing`, `Limit.value`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-authority rules`; each rule has allow, deny and missing-data cases and loading refuses a rule without them; a planted contradiction; a rule, an envelope, a parameter and an approval that name a live effect
  - Break: return allow when no rule matches
- [ ] T003 [US1] Evaluate limits `RL-01` to `RL-24` and reserve headroom in one step behind a store port with a local implementation in `backend/crates/services/qip-authority/src/limits.rs` (new)
  - Key: ALG-AUTH-LIMITS-01
  - Covers: AC-004, AC-005, AC-006, AC-007, AC-039
  - Fields: data-model.md `Risk decision.results`, `Reservation.state`, `Limit.source`
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-authority limits`; 72 limit cases, 1,000 generated sequences, two parallel requests for the last headroom
  - Break: reserve after answering instead of together
- [ ] T004 [US1] Serve proposals, what-if checks and limits from `backend/crates/apps/qip-authorityd/` (new) in shadow mode, recording every answer, with no signing and no effect
  - Key: ALG-AUTH-SERVICE-01
  - Covers: AC-001, AC-002, AC-004
  - Needs: T002, T003
  - Risk: High
  - Proof: `cargo test -p qip-authorityd` and the first part of `backend/crates/tests/qip-acceptance/tests/authority_journeys.rs` (new); a restart reproduces every recorded answer; repeating a request returns the first answer
  - Break: drop the record of a refusal

## Phase 4: User Story 2 - Stop everything, and stay stopped (Priority: P1)

**Goal**: one halt state that holds without the message channel and survives a restart.

**Independent Test**: every allowed and forbidden transition with synthetic components, channel removed.

- [ ] T005 [US2] Hold the ordered halt state with its triggers, sequence, release rules and acknowledgments in `backend/crates/services/qip-authority/src/halt.rs` (new), following `contracts/halt.md`
  - Key: ALG-AUTH-HALT-01
  - Covers: AC-011, AC-012, AC-015, AC-038, AC-041, AC-042
  - Fields: data-model.md `Halt.level`, `Halt.sequence`, `Halt.technical`, `Halt.acknowledgments`, `Halt.release_approval`
  - Needs: T001
  - Risk: Restricted
  - Proof: `cargo test -p qip-authority halt`; every transition in the table, each trigger of section 35.7, state kept across a restart; 2, 3, 7 and 30 days of silence on a test clock; a program that never confirms
  - Break: let a later lower trigger replace a higher state
- [ ] T006 [US2] Give every program one halt reader that treats unreadable, old or backward state as `H2`, in `backend/crates/libs/qip-warrant/src/halt_reader.rs` (new), and serve direct reads from `backend/crates/apps/qip-authorityd/`
  - Key: ALG-AUTH-HALTREAD-01
  - Covers: AC-009, AC-010, AC-013, AC-014, AC-040, AC-050
  - Needs: T004, T005
  - Risk: Restricted
  - Proof: `cargo test -p qip-warrant halt_reader` and the halt journey in `backend/crates/tests/qip-acceptance/tests/authority_journeys.rs`, with the channel removed, with the service stopped, and with a drawdown at 50%, 75% and 100%; a program without the statement
  - Break: keep the last known state for ever
- [ ] T007 [US2] Carry the existing trading kill switch and incident halts into the one halt state, in shadow first, in `backend/crates/apps/qip-api/src/routes.rs` and `backend/crates/runtime/qip-kernel/src/platform.rs`
  - Key: ALG-AUTH-HALTJOIN-01
  - Covers: AC-009, AC-011
  - Needs: T006, T009
  - Risk: Restricted
  - Proof: `cargo test -p qip-api`, `cargo test -p qip-risk-engine`, `cargo test -p qip-acceptance --test security --test paper_boundary`; the existing halts still trip with no authority, and a tripped halt outlives a restart
  - Break: start with the halt cleared

## Phase 5: User Story 3 - Approve exactly this, once (Priority: P1)

**Goal**: the only path to a permitted effect.

**Independent Test**: approve a synthetic proposal and attack the warrant with a stand-in verifier.

- [ ] T008 [US3] Turn verified assertions into approvals and single-use warrants, with delays, second person, challenge, revocation and restore rules, in `backend/crates/services/qip-authority/src/warrants.rs` (new), using `backend/crates/libs/qip-compliance/src/attestation.rs` and `backend/crates/libs/qip-contracts/src/trust.rs`
  - Key: ALG-AUTH-WARRANT-01
  - Covers: AC-016, AC-017, AC-018, AC-019, AC-020, AC-021, AC-023, AC-024
  - Fields: data-model.md `Approval.assertion_digest`, `Approval.role`, `Warrant.state`, `Proposal.state`
  - Needs: T002, T003, T005
  - Risk: Restricted
  - Proof: `cargo test -p qip-authority warrants`; parallel consumption, forged, altered, replayed, expired, revoked and doubly consumed warrants, clock at each boundary, restore voids all
  - Break: mark a warrant consumed after the effect instead of with it
- [ ] T009 [US3] Serve challenge, approve, refuse, revoke and halt release from `backend/crates/apps/qip-authorityd/`, with spent challenges kept across a restart
  - Key: ALG-AUTH-APPROVE-01
  - Covers: AC-011, AC-019, AC-021, AC-022, AC-045, AC-046
  - Needs: T004, T005, T008
  - Risk: Restricted
  - Proof: `cargo test -p qip-authorityd approvals`; an assertion for one purpose is refused for another, and a replay after a restart is refused; a digest nobody confirmed; an answer in hour 71
  - Break: keep spent challenges in memory only
- [ ] T010 [US3] Build the approval console in `frontend/approvals/` (new) that renders proposals from records and signs with a passkey
  - Key: ALG-AUTH-CONSOLE-01
  - Covers: AC-021, AC-022, AC-025
  - Needs: T009
  - Risk: High
  - Proof: `npm run lint`, `npm run build`, `npx playwright test --trace off` in `frontend/approvals/`; the virtual authenticator approves one synthetic proposal, 200% text, screen reader names, no bulk control, a `PAPER TRADING` label
  - Break: render a field from the request instead of the record

## Phase 6: User Story 4 - Spend only inside numbers set beforehand (Priority: P2)

**Goal**: routine work without a decision each time, and no runaway spend.

**Independent Test**: a synthetic workload against a budget hierarchy.

- [ ] T011 [US4] Keep hierarchical budgets with reserve, settle, release and expiry in `backend/crates/services/qip-authority/src/budgets.rs` (new) and serve them from `backend/crates/apps/qip-authorityd/`
  - Key: ALG-AUTH-BUDGET-01
  - Covers: AC-029, AC-030, AC-031
  - Fields: data-model.md `Budget.parent`, `Budget.limit`, `Budget.reserved`, `Budget.spent`, `Reservation.expires_at`
  - Needs: T004, T009
  - Risk: High
  - Proof: `cargo test -p qip-authority budgets`; 50 parallel reservations, expiry, a parent with less room than its child
  - Break: check only the lowest level
- [ ] T012 [US4] Issue warrants automatically inside an approved envelope, narrow or revoke it at once, in `backend/crates/services/qip-authority/src/envelopes.rs` (new)
  - Key: ALG-AUTH-ENVELOPE-01
  - Covers: AC-026, AC-027, AC-028
  - Fields: data-model.md `Envelope.expires_at`, `Envelope.per_item_cap`, `Envelope.total_cap`, `Envelope.effect_types`, `Envelope.remaining`
  - Needs: T008
  - Risk: High
  - Proof: `cargo test -p qip-authority envelopes`; each excluded activity of section 36.5 is refused, and narrowing voids warrants outside the new bounds
  - Break: allow an envelope to be extended past twelve months

## Phase 7: User Story 5 - Change the rules slowly and openly (Priority: P2)

**Goal**: limits and objectives that cannot be loosened in a hurry.

**Independent Test**: a controllable clock across tightening, loosening and amendment.

- [ ] T013 [US5] Change limits, parameters and class bands through immediate tightening and delayed, twice-confirmed loosening in `backend/crates/services/qip-authority/src/changes.rs` (new)
  - Key: ALG-AUTH-CHANGE-01
  - Covers: AC-032, AC-033, AC-034, AC-037
  - Fields: data-model.md `Limit.effective_from`, `Limit.prior_version`, `Limit.author`
  - Needs: T008
  - Risk: Restricted
  - Proof: `cargo test -p qip-authority changes`; the old value governs until hour 24 and the second confirmation, and a software identity is refused
  - Break: start the delay at the second confirmation instead of the first
- [ ] T014 [US5] Hold the signed objective set, and its seven-step amendment, and answer what the signed set is, in `backend/crates/services/qip-authority/src/objectives.rs` (new)
  - Key: ALG-AUTH-OBJECTIVES-01
  - Covers: AC-035, AC-036
  - Fields: data-model.md `Objective set.digest`, `Objective set.signers`, `Objective set.amendment_steps`
  - Needs: T005, T008
  - Risk: Restricted
  - Proof: `cargo test -p qip-authority objectives`; each missing step is refused, and one changed character engages `H2`
  - Break: compare versions instead of digests

## Phase 8: Polish & Cross-Cutting Concerns

- [ ] T015 Add the deployed store, measure `NFR-04` to `NFR-06`, and write the run guide in `backend/crates/apps/qip-authorityd/src/` and `docs/product/` once `OD-STORE` is decided
  - Key: ALG-AUTH-STORE-01
  - Covers: AC-006, AC-009, AC-017, AC-024, AC-029
  - Needs: T009, T011, T012, OD-STORE
  - Risk: High
  - Proof: the shared store tests pass on both implementations; a measured report at 20 decisions a second, labelled with the environment it ran in
  - Break: weaken the isolation level of the consume step

## Phase 9: Additions from the coverage review

**Goal**: close gaps an independent reader found in the blueprint's examples, failure register and control matrix.

- [ ] T016 [US3] Write small models of the warrant, halt and reservation rules, check the five properties in every order of events, and replay their traces against the code, in `backend/crates/services/qip-authority/tests/protocol_model.rs` (new). A model checker is a new dependency and needs its own approval; an exhaustive search in plain Rust is the default
  - Key: ALG-AUTH-MODEL-01
  - Covers: AC-043
  - Needs: T005, T008
  - Risk: High
  - Proof: `cargo test -p qip-authority --test protocol_model`; each property broken on purpose is found, and the run prints how many states it visited
  - Break: let two requests use one warrant

- [ ] T017 [US4] Keep standing authorizations for notices, returns and changes that need no person, with fixed targets, content and rate, in `backend/crates/services/qip-authority/src/standing.rs` (new)
  - Key: ALG-AUTH-STANDING-01
  - Covers: AC-044
  - Fields: data-model.md `Standing authorization.targets`, `Standing authorization.content_digest`, `Standing authorization.rate`
  - Needs: T008
  - Risk: Restricted
  - Proof: `cargo test -p qip-authority standing`; another recipient, changed content, one notice above the rate, a revoked authorization, a payment offered under one
  - Break: accept changed content

- [ ] T018 [US4] Feed the limits with confirmed ledger balances and deny when a figure is missing or old, in `backend/crates/apps/qip-authorityd/src/balances.rs` (new)
  - Key: ALG-AUTH-BALANCES-01
  - Covers: AC-048
  - Needs: T004, ALG-LEDGER-BUCKETS-01
  - Risk: Restricted
  - Proof: `cargo test -p qip-authorityd balances`; a missing, an old and an unconfirmed balance, and a hold in both records that settles once
  - Break: use the last known balance when none arrives

## Phase 10: User Story 6 - Keep the working rules of earlier designs (Priority: P2)

**Goal**: no useful old rule is lost.

**Independent Test**: one made-up case for each rule.

- [ ] T019 [US6] Enforce 9 working rules, each with its own made-up case, in `backend/crates/services/qip-authority/src/working_rules.rs` (new)
  - Key: ALG-AUTH-KEPT-01
  - Covers: AC-051, AC-052
  - Needs: T001
  - Risk: High
  - Proof: `cargo test -p qip-authority working_rules`; rules `RR-R01`, `RR-R02`, `RR-R12`, `RR-R29`, `RR-A31`, `RR-R47`, `RR-W38`, `RR-R56`, `RR-A35`, each broken once and kept once
  - Break: skip one rule and answer as if it had been checked

## Phase 11: User Story 7 - Close what a full reading found missing (Priority: P2)

**Goal**: parts of the blueprint that no story above covers.

**Independent Test**: the made-up case named in each condition.

- [ ] T020 [US7] Give each authority part its own database role, and prove that nobody can rewrite history, in `backend/crates/services/qip-authority/src/database_roles.rs` (new)
  - Key: ALG-AUTH-ROLES-01
  - Covers: AC-053 to AC-055
  - Needs: ALG-AUTH-STORE-01
  - Risk: High
  - Proof: `cargo test -p qip-authority database_roles`; each condition with its made-up case, once kept and once broken
  - Break: give the permit role the right to post
- [ ] T021 [US7] Keep an offline list of how to freeze each provider by hand, and rehearse it on stand-ins, in `backend/crates/services/qip-authority/src/provider_freeze.rs` (new)
  - Key: ALG-AUTH-FREEZE-01
  - Covers: AC-056 to AC-058
  - Needs: ALG-AUTH-HALT-01, ALG-PLATFORM-ACCOUNTS-01
  - Risk: High
  - Proof: `cargo test -p qip-authority provider_freeze`; each condition with its made-up case, once kept and once broken
  - Break: open a new provider before its entry exists
- [ ] T022 [US7] Encode what is never done for money as refusals that no score can outweigh, in `backend/crates/services/qip-authority/src/never_for_money.rs` (new)
  - Key: ALG-AUTH-NEVER-01
  - Covers: AC-059 to AC-062
  - Needs: ALG-AUTH-POLICY-01
  - Risk: High
  - Proof: `cargo test -p qip-authority never_for_money`; each condition with its made-up case, once kept and once broken
  - Break: let a very large gain outweigh a refusal
- [ ] T023 [US7] Count independent bets and customers by size and stressed correlation, not by number, in `backend/crates/services/qip-authority/src/independent_bets.rs` (new)
  - Key: ALG-AUTH-BETS-01
  - Covers: AC-063 to AC-066
  - Needs: ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-authority independent_bets`; each condition with its made-up case, once kept and once broken
  - Break: count holdings by number
- [ ] T024 [US7] Apply ten signed stress scenarios to everything held and search for the weakest point, in `backend/crates/services/qip-authority/src/ten_scenarios.rs` (new)
  - Key: ALG-AUTH-TENSTRESS-01
  - Covers: AC-067 to AC-069
  - Needs: ALG-AUTH-LIMITS-01, ALG-AUTH-BALANCES-01
  - Risk: High
  - Proof: `cargo test -p qip-authority ten_scenarios`; each condition with its made-up case, once kept and once broken
  - Break: apply each shock to one holding at a time
- [ ] T025 [US7] Show what a looser limit would have allowed in the past before it is confirmed, in `backend/crates/services/qip-authority/src/limit_hindsight.rs` (new)
  - Key: ALG-AUTH-HINDSIGHT-01
  - Covers: AC-070 to AC-072
  - Needs: ALG-AUTH-CHANGE-01
  - Risk: High
  - Proof: `cargo test -p qip-authority limit_hindsight`; each condition with its made-up case, once kept and once broken
  - Break: show the gains allowed and not the losses
- [ ] T026 [US7] Compare every counterparty with the owner's declared conflicts before approval, in `backend/crates/services/qip-authority/src/conflicts.rs` (new)
  - Key: ALG-AUTH-CONFLICTS-01
  - Covers: AC-073 to AC-075
  - Needs: ALG-AUTH-POLICY-01
  - Risk: High
  - Proof: `cargo test -p qip-authority conflicts`; each condition with its made-up case, once kept and once broken
  - Break: treat an empty list as no conflict
- [ ] T027 [US7] Prove the form and extra condition of each of the seventeen protected activities, in `backend/crates/services/qip-authority/src/protected_activities.rs` (new)
  - Key: ALG-AUTH-SEVENTEEN-01
  - Covers: AC-076 to AC-079
  - Needs: ALG-AUTH-POLICY-01
  - Risk: High
  - Proof: `cargo test -p qip-authority protected_activities`; each condition with its made-up case, once kept and once broken
  - Break: refuse all of them for the same general reason
- [ ] T028 [US7] Handle a planned absence and keep a dormant enterprise safe, in `backend/crates/services/qip-authority/src/planned_absence.rs` (new)
  - Key: ALG-AUTH-ABSENCE-01
  - Covers: AC-080 to AC-084
  - Needs: ALG-AUTH-HALT-01, ALG-LEDGER-DUTIES-01
  - Risk: High
  - Proof: `cargo test -p qip-authority planned_absence`; each condition with its made-up case, once kept and once broken
  - Break: keep the longer waiting times after the last declared day

## Phase 12: User Story 8 - Bring its brains to life (Priority: P2)

**Goal**: each brain answers from its own inputs, keeps its own memory, is judged from outside and fails as written.

**Independent Test**: made-up inputs, a planted case and a switched-off brain.

- [ ] T029 [US8] Build the Risk brain, whose purpose is written as "Say what could go wrong, independently of who wants the trade", with the inputs "Exposures from the records, not from strategies", the outputs "Limits proposals, stress losses, vetoes" and a memory of its own: "Near misses and losses", in `backend/crates/services/qip-mesh/src/brains/risk.rs` (new)
  - Key: ALG-AUTH-BRAIN-18
  - Covers: AC-085 to AC-088
  - Needs: ALG-REGION-BRAINS-01, ALG-AUTH-LIMITS-01
  - Risk: High
  - Proof: `cargo test -p qip-mesh brains::risk`; the planted case, an input removed, the brain switched off, a case from its memory found again; measure: losses beyond forecast, missed concentrations; fastest path `EP-2`; first methods to try: Extreme-value models, stress libraries, graph contagion
  - Break: use the figure that the strategy sent

## Phase 13: User Story 9 - Prove this feature against the blueprint's own lists (Priority: P2)

**Goal**: failures are survived, forms and records keep their rules, and worked examples come out the same.

**Independent Test**: each entry of the lists once, with made-up data.

- [ ] T030 [US9] Test the interfaces `IF-03`, `IF-39`, `IF-40`, `IF-41`, `IF-42`, `IF-43`, `IF-44` and the record kinds `DE-46`, `DE-48`, `DE-49`, `DE-50`, `DE-51`, `DE-52`, `DE-53`, `DE-54`, `DE-101`, `DE-105` against Appendices B and C, in `backend/crates/tests/qip-acceptance/tests/forms_auth.rs` (new)
  - Key: ALG-AUTH-FORMS-01
  - Covers: AC-089, AC-090
  - Needs: T007, T010, T013, T014, T015, T016, T017, T018
  - Risk: High
  - Proof: `cargo test -p qip-acceptance --test forms_auth`; each message right, wrong, old and twice; each record kind written, changed and ended
  - Break: let a changed record overwrite the one before it
- [ ] T031 [US9] Run the figures of `WE-11`, `WE-29`, `WE-31` through the finished parts, in `backend/crates/tests/qip-acceptance/tests/examples_auth.rs` (new)
  - Key: ALG-AUTH-EXAMPLES-01
  - Covers: AC-091
  - Needs: ALG-AUTH-WARRANT-01
  - Risk: Standard
  - Proof: `cargo test -p qip-acceptance --test examples_auth`; every figure, every refusal and every waiting time of the example, on made-up data
  - Break: round a difference away

## Dependencies & Execution Order

T001 comes first. Then T002, T003 and T005 touch different files and may run together, two at a time. T004 needs T002 and T003. T008 needs T002, T003 and T005; T009 follows; T006, T007 and T010 come after the service they use. T011 needs only T004. T012, T013 and T014 follow T008. T015 waits for the owner's choice of store.

`backend/Cargo.toml` and `Cargo.lock` change in T001 to T004 when crates are created. Those merges are serial.

### Parallel Example

```text
After T001:  T003 (limits.rs, store.rs)  with  T005 (halt.rs)
```
- The rule tasks come last and need T001.
- The stories added by the full reading of the blueprint come after the tasks they name in *Needs*.

## Implementation Strategy

**First useful result**: T001 to T004. A person can ask whether an action is allowed and get a reasoned refusal, with nothing able to happen. It is shown by the two $400,000 proposals of AC-006 and by one action with an unset parameter.

Then the halt state, then approval. `ALG-EFFECT` starts after T008.

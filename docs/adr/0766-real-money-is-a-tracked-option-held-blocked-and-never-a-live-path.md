# ADR 0766: Real money is one tracked option, held blocked, and never a live path

- **Status**: **Proposed** 2026-12-23, for the owner. **Opens nothing.**
  [ADR 0003](0003-paper-trading-by-default.md) remains in force until the
  owner accepts an ADR that supersedes it in writing (ADR 0023 step 5).
  This record adds no code, configuration, credential, schema or order path.
  Numbered 0766 because 0765 is claimed for the Hedge Brain placement draft.
- **Date**: 2026-12-23
- **Related**: [ADR 0003](0003-paper-trading-by-default.md) (paper trading by
  default), [ADR 0021](0021-the-blueprint-expects-live-capital-and-this-platform-refuses-it.md)
  (no live capital or withdrawal path), [ADR 0023](0023-real-trading-is-the-destination-and-the-opening-is-gated.md)
  (real trading is the destination, the opening is gated),
  [ADR 0106](0106-the-ledger-refuses-any-fill-with-simulated-false-as-a-fourth-paper-trading-fence.md)
  (the ledger refuses a fill not marked simulated),
  [ADR 0108](0108-any-move-beyond-paper-trading-waits-on-named-preconditions-and-a-staged-rollout-and-adr-0003-holds-until-the-owner-accepts-in-writing.md)
  (preconditions for any move beyond paper trading),
  [ADR 0050](0050-what-an-option-quote-source-must-satisfy-before-the-volatility-surface-has-a-caller.md)
  (what an option quote source must satisfy),
  [ADR 0041](0041-venue-registration-is-one-operators-attributed-click-and-never-anonymous.md)
  (an account registration is attributed, never anonymous) and
  [ADR 0040](0040-the-owner-authorises-the-agent-to-apply-dev-and-what-that-authorisation-cannot-reach.md)
  (what an agent's authorisation cannot reach). The v13.0 Daily Profit Mandate
  (§43 of the architecture of record) counts only paper-ledger profit and does
  not move this option.

## Context

The owner asked for a record that makes the real-money path track an option,
not an assumed mode. The tree already says where real trading sits: it is the
accepted destination (ADR 0023) and the opening is gated by a ten-step sequence
that has not begun (ADR 0003, ADR 0108). What the tree did not have is one
record that names the real-money path as an **option the platform tracks**
rather than a path it can enter or a balance it can follow, and states what
"track" may and may not mean.

The boundary is structural in the tree, checked on 2026-12-23:

- `AutonomyLevel::deployable` returns `PaperTrading` when no ceiling is
  configured and refuses every live level
  (`qip-risk-engine/src/autonomy.rs`). The composition roots read their ceiling
  through it, and `paper_boundary.rs` holds that.
- `AdapterClass` has two variants, `Simulated` and `Sandbox`; `is_paper`
  returns true for both, and `AdapterClass::Live` does not compile
  (`qip-brokers/src/adapter.rs`).
- `Cell::new` stays paper-only (ADR 0108), and `GATE_LIVE_VENUE` refuses a
  live-class gateway.
- The ledger refuses any fill with `simulated=false` (ADR 0106).
- Terraform's plan-time validation refuses every live autonomy ceiling, and
  `security::no_signing_or_withdrawal_path_exists_for_capital_to_leave_the_platform`
  holds the refusal of signing and withdrawal.
- A real-money account credential does not exist. ADR 0041 puts any account
  registration with the owner, and ADR 0040 leaves the boundary outside an
  agent's authority.

Two readings of "track" would break that boundary if written into code, and
this record separates them:

1. **A live-money mode the platform follows.** Tracking a real account's
   balances, fills or positions — even read-only — needs a live credential, a
   live endpoint and an egress route. It would make real-money state look like
   platform state, which the console, the ledger and every report must never
   do.
2. **Real capital following or replicating an option contract.** Option
   contracts are catalogue records and a volatility surface is a research
   valuation with no order path (ADR 0050). "Track an option" cannot mean
   following, replicating or trading an option chain with real money; no such
   order path exists.

## Decision

1. **One option, held blocked.** The platform tracks exactly one real-money
   option: the repository owner's option to move beyond paper trading. Its
   state is `BLOCKED` in every deployment. This record is the option's register
   entry. The option is not a feature flag, configuration key, Terraform
   variable, environment variable, `Cell` parameter, API field or database row.

2. **Tracked means named conditions, not a switch.** The record tracks four
   things:
   - **Holder:** only the repository owner. No agent, lane, service, process or
     operator token holds or moves the option.
   - **Blocking state:** ADR 0003 is in force; ADR 0021 refuses signing and
     withdrawal; ADR 0106 refuses a fill not marked simulated;
     `AutonomyLevel::deployable` refuses every live ceiling; no live adapter
     class exists; ADR 0023 steps 1 to 5 have not closed; ADR 0108 is proposed
     and not accepted.
   - **What could exercise it:** the owner's written acceptance of an ADR that
     supersedes ADR 0003 and the rules-file amendment under ADR 0023 step 5,
     with the evidence ADR 0108 names for the named stage. Evidence earns the
     request for approval; it is never the approval.
   - **Review:** every change that touches a boundary fence cites this record;
     a change that would move the option changes its status line by a new ADR,
     never by code or configuration.

3. **Tracking real money live is refused.** No process of the platform reads,
   mirrors, follows or books real-money accounts, balances, fills, positions,
   prices or performance. Every fill, balance and profit figure the platform
   holds is simulated (ADR 0106), and the console states that no live orders
   are possible. A real-money tracking mode — read-only or otherwise — waits on
   the same owner-only record as a live order path and is not created here.

4. **No option contract is followed with real money.** Option valuation and the
   volatility surface stay paper-only under ADR 0050. No option is followed,
   replicated or traded with real capital, and this record is not authority to
   trade any option.

5. **The daily profit mandate does not move the option.** The §43 targets,
   misses, flat days and exploration quotas count only paper-ledger net profit
   after all costs. A missed target never opens, funds or tests the real-money
   option. A negative-expectation trade, a lowered gate, a raised limit, a
   faked fill or invented revenue to chase a target is refused (§43.3 and
   §43.5).

6. **What the option is not.** It is not permission to build a live path.
   Citing this record as authority to add a live adapter, a live ceiling, a
   credential, an egress route, an order route or a transfer route misreads it.
   ADR 0023's "What this does not do" stands unchanged.

## Alternatives rejected

- **A switch named for real money** (environment variable, Terraform flag,
  ConfigMap key or CLI flag). Rejected: it is one negation from live, and ADR
  0003 exists so that a forgotten or mistyped value leaves the platform safer.
- **A live read-only tracking account.** Rejected: reading a real account still
  needs a live credential and an egress route, which ADR 0041 leaves to the
  owner, and it would bring real-money state into the platform. Read-only does
  not make it paper.
- **A Rust type such as `RealMoneyOption` readable at a composition root.**
  Rejected for now: a value a composition root can read invites a condition on
  it, and prose plus the existing boundary tests state the refusal without
  creating a knob. Such a type can wait for the record that actually opens a
  stage.
- **Silence, leaving the gate only in ADR 0003, 0021, 0023, 0106 and 0108.**
  Rejected: those are the controls, but none says that real money is a tracked
  option the platform never follows. This record is that one place.
- **Importing real-money statements into the paper ledger as "tracking".**
  Rejected here: an external real-money record needs its own source record,
  licence and marking under the data rules and ADR 0050/0056, and it must
  still be refused or marked simulated. That is a separate decision.

## Check

- `every_decision_record_states_what_it_costs` and
  `every_numbered_adr_has_exactly_one_index_row_and_every_row_names_a_file`
  hold that this record states its cost and reversal condition and has one
  index row.
- `paper_boundary` holds that the composition roots read their ceiling through
  `AutonomyLevel::deployable`; `security`'s
  `no_signing_or_withdrawal_path_exists_for_capital_to_leave_the_platform`
  holds the refusal of signing and withdrawal; the ledger tests hold the
  `simulated=false` refusal.
- This record changes no code, Terraform, workflow, configuration or rules
  file. It creates, enables or eases no order path, live read path or money
  movement.

## What it costs

- **The platform has no real-money track record and cannot claim one.** Every
  performance figure stays simulated, and the live read-only data a real
  account could supply is refused.
- **The Daily Profit Mandate counts only paper profit.** No real-money revenue
  can satisfy §43, and a missed paper day cannot be answered for with real
  money.
- **One more gate to read.** A future live proposal must supersede ADR 0003
  and this record, two extra reads. That is cheap beside the fence it protects.
- **The option is tracked in prose, not by a running process.** No metric shows
  its state and no page reads it; the console banner keeps giving its own
  honest paper-trading statement. If a later need asks for a status display, it
  must be read-only, carry no order path and have its own ADR.

## What would make this wrong

- **This record being cited as permission to trade or to build a live path.**
  It opens nothing and authorises no step.
- **Any live-money switch, flag, variable, credential, egress route, live
  adapter class, live ceiling, live cell constructor or live fill record
  appearing in the tree.** That moves the option from `BLOCKED` without an
  accepted ADR and contradicts this record.
- **A "read-only" live account or live option-chain feed added as tracking
  only.** Reading real money or a live chain is still a live path that needs a
  credential and a source record; it needs its own ADR and amends ADR
  0021/0041/0050 parts, not this one.
- **An option position being followed, replicated or traded with real
  capital.** No such path exists; a proposal for one must come through ADR
  0023's steps and ADR 0108's preconditions.
- **The owner accepts a superseding ADR naming a stage.** Then this record is
  superseded for that stage only and stays in force everywhere else. Until
  then, it stands.

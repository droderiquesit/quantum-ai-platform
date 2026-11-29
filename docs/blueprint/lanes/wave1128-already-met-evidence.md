# wave1128: rows a triage judged already met — evidence

Branch `wave1128-already-met`, cut from `main` at `5cfecf9`. One section per
row. Each section reads the requirement, the register row and every owner
ruling, decides clause by clause whether a deployed path meets it under
committed configuration, and quotes what was run. A deployed path is a
composition root in `backend/crates/apps/{qip-api,qip-fastbrain,qip-deepbrain,qip-edge-node,qip-fabricd,qip-ledgerd,qip-web}/src/main.rs`
or a stage of the kernel cycle on `PlatformConfig::default`; a path only
tests or `qip-cli` reach does not count. This file grades nothing in the
register: the orchestrator regrades after two independent readers.

Every cargo command ran from `backend/` as `cargo +1.94.1 …` with
`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`.
Each mutation copied the production file aside, applied one exact-match
replacement, ran the named test, restored from the copy and confirmed the
restore with `cmp`.

## R12-AGENCY-1025 — NOT MET

**Requirement.** "Causal agency executes interventions only through
authorized action surfaces and learns which actions changed outcomes versus
what would have happened anyway." Check: "An action whose tool is not
registered/authorized is refused **and audited**; attribution compares to a
no-action counterfactual."

**Rulings read.** 2026-10-11 (integrate ToolRegistry/ExecutableScope through
the drafting adapter); 2026-10-31 REGRADE_TEXT (status-quo baseline stands
under ADR 0145; cite `InterventionPlan::no_action_baseline`).

**Clauses.**

1. *Executes only through an authorized surface* — met on the deployed path.
   `qip-deepbrain/src/main.rs` opens `AmbientAgency` (`AmbientAgency::open`)
   unconditionally; its only act is the outbox append in
   `qip-agency/src/ambient_intake.rs::through_guard`, made by
   `Adapter::call` only after `ActionGuard::preflight_observed` and
   `ActionGuard::authorise` clear. The door builds its one step itself, on
   the one registered tool `DRAFT_TOOL`, so no unregistered tool can reach
   the adapter on this path.
2. *An unauthorized action is refused* — met. A revoked drafting tool is
   withheld and nothing is written
   (`a_revoked_drafting_tool_withholds_every_draft_and_leaves_the_platform_log_identical`).
3. *…and audited* — **not met on the deployed path.** The refusal happens in
   `ActionGuard::preflight_observed`, at the read-only
   `ToolRegistry::admits_all` (`qip-agency/src/guard.rs`), which checks
   revocation, rate and budget **without writing a `ToolAudit`**. Only
   `ToolRegistry::authorise` pushes to the audit, and a refused draft never
   gets there. A probe test (added, run and removed; the file was restored
   and `cmp`-checked, and nothing of it is committed) revoked the door's tool
   and offered one draft:

   ```
   PROBE outcome=Withheld { reason: "action refused: outbox-draft: tool is revoked" } audit_before=0 audit_after=0 entries=[]
   ```

   The refusal's only trace is the `withheld` tally keyed by reason on the
   deep brain's stdout cycle line (`AgencyRound`'s `Display`); nothing is
   journaled, and a restarted door resumes its audit from the outbox, which
   holds only written drafts' `tool_decisions`. The contract-level test
   `an_unregistered_or_over_limit_tool_is_refused_and_every_decision_is_audited`
   proves `ToolRegistry::authorise` audits refusals, but the deployed door
   refuses before it calls that.
4. *Attribution against a no-action counterfactual* — met under the
   2026-10-31 ruling. `AmbientAgency::learn_stages` sets
   `no_action_counterfactual: Some(pending.reading)` (`ambient_agency.rs:709`),
   the subject's reading carried forward from the draft (ADR 0145), and runs
   `qip_agency::engine::learn`, recording NotIdentified at identifiability 0.

**What would close it.** A refusal at preflight on the door path written to
the audit (or journaled), with a deep-brain-path test asserting the entry.
That is new code and is not built here.

**Tests run (baseline, all green).**

```
cargo +1.94.1 test -p qip-contracts --no-fail-fast --test action
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cargo +1.94.1 test -p qip-agency --no-fail-fast --test ambient_intake
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
cargo +1.94.1 test -p qip-deepbrain --no-fail-fast --test ambient_agency
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s
```

**Mutations.**

| # | Production change | Test | Result |
|---|---|---|---|
| 1 | `qip-contracts/src/action.rs` `ToolRegistry::authorise`: pop the audit entry when the verdict is a refusal | `an_unregistered_or_over_limit_tool_is_refused_and_every_decision_is_audited` | **fired**: `panicked at crates/libs/qip-contracts/tests/action.rs:149:5`, `left: 3`, `right: 7` |
| 2 | `qip-deepbrain/src/ambient_agency.rs:709` `Some(pending.reading)` → `Some(observed)` | `ambient_agency` binary | **fired**: `a_draft_is_measured_against_the_reading_it_was_written_on_not_the_follow_up_reading` `panicked at crates/apps/qip-deepbrain/tests/ambient_agency.rs:819:5`, `left: Decimal(9)`, `right: Decimal(5)` |
| 3 | `qip-agency/src/ambient_intake.rs::through_guard`: ignore the `authorise` refusal (`let _ = self.guard.authorise(charged);`) | `a_revoked_drafting_tool_withholds_every_draft_and_leaves_the_platform_log_identical` | **survived** (`test result: ok. 1 passed`) — because preflight already refused, which is the finding in clause 3 |

Every restore printed `cmp` success.

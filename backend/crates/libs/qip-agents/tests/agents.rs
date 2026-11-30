//! Tests for the agent runtime.
//!
//! Most of these assert a *prohibition*. The value of this crate is that
//! certain things cannot happen, and a prohibition only holds if something
//! fails when you try to violate it.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_agents::budget::{Budget, BudgetLedger, BudgetLine};
use qip_agents::capability::{Capability, CapabilitySet};
use qip_agents::finding::{
    AgentBrief, AgentFinding, BriefPrecedent, Direction, FindingStatus, NumericFact,
    NumericProvenance,
};
use qip_agents::governance::{Roster, Severity};
use qip_agents::manifest::{AgentManifest, AgentRole, EscalationPolicy};
use qip_agents::memory::{Episode, EpisodeOutcome, Lesson, PromotionPolicy, ResearchMemory};
use qip_agents::runtime::{Agent, AgentContext, AgentHost, Gated, RunStatus, Upstream};
use qip_ai::language::{DeterministicModel, ModelRequest};
use qip_ai::memory::PrecedentDigest;
use qip_core::error::{Error, Result};
use qip_core::ids::{AgentRunId, LessonId};
use qip_core::lineage::{CorrelationId, Lineage};
use qip_core::testing::is_exactly_zero;
use qip_core::time::{Duration, Timestamp};
use std::sync::Arc;

fn now() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// The research shape with a competency boundary declared, since a manifest
/// that declares none is refused (EXPAND-053). Tests that want the bare
/// shape call `AgentManifest::research` directly.
fn researcher(
    id: impl Into<String>,
    name: impl Into<String>,
    purpose: impl Into<String>,
    reviewed_at: Timestamp,
) -> AgentManifest {
    AgentManifest::research(id, name, purpose, reviewed_at)
        .with_competencies(vec!["test fixture scope".to_string()])
}

fn run_id(n: u64) -> AgentRunId {
    AgentRunId::from_string(format!("run-{n}"))
}

fn lineage() -> Lineage {
    Lineage::root(CorrelationId::from_string("cor-7"), "test")
}

fn brief() -> AgentBrief {
    AgentBrief::new(
        "does the widening credit spread matter",
        now(),
        Duration::from_days(30),
    )
}

// --- capabilities -----------------------------------------------------------

#[test]
fn a_capability_set_refuses_what_it_does_not_grant() {
    let set = CapabilitySet::of([Capability::ReadMarketData, Capability::ReadNews]);
    assert!(set.require(Capability::ReadMarketData, "macro").is_ok());
    let denied = set.require(Capability::SubmitOrder, "macro").unwrap_err();
    assert!(denied.message().contains("submit_order"));
    assert!(
        denied.message().contains("macro"),
        "the denial must name the agent to fix"
    );
}

#[test]
fn read_only_is_actually_read_only() {
    let set = CapabilitySet::read_only();
    assert!(!set.is_empty());
    for capability in set.iter() {
        assert_eq!(capability.sensitivity(), 0, "{capability} is not read-only");
        assert!(!capability.touches_market());
    }
}

#[test]
fn capability_round_trips_through_its_string_form() {
    for capability in Capability::all() {
        assert_eq!(Capability::parse(capability.as_str()).unwrap(), capability);
    }
    assert!(Capability::parse("become_root").is_err());
}

#[test]
fn a_delegated_grant_cannot_exceed_its_delegator() {
    let delegator = CapabilitySet::of([Capability::ReadMarketData, Capability::ReadNews]);
    let ok = CapabilitySet::of([Capability::ReadNews]);
    let excessive = CapabilitySet::of([Capability::ReadNews, Capability::ProposeTrade]);
    assert!(ok.is_subset_of(&delegator));
    assert!(!excessive.is_subset_of(&delegator));
    assert_eq!(
        excessive.excess_over(&delegator),
        vec![Capability::ProposeTrade]
    );
}

// --- manifests: the separation of duties ------------------------------------

#[test]
fn a_research_agent_cannot_be_granted_order_submission() {
    let manifest = researcher("macro", "Macro", "reads the world", now())
        .with_capability(Capability::SubmitOrder);
    let error = manifest.validate().unwrap_err();
    assert!(
        error.message().contains("may not hold submit_order"),
        "unexpected message: {}",
        error.message()
    );
}

#[test]
fn a_specialist_without_a_declared_competency_boundary_is_refused_and_one_with_it_is_admitted() {
    // EXPAND-053. Asserting the premise first: the manifest below is valid
    // in every other respect, so the refusal is the competency rule and not
    // some other one that happens to fire on a bare fixture.
    let declared = AgentManifest::research("macro", "Macro", "reads the world", now())
        .with_competencies(vec!["macro regime".to_string()]);
    assert!(
        declared.validate().is_ok(),
        "premise: a boundary is admitted"
    );

    let undeclared = AgentManifest::research("macro", "Macro", "reads the world", now());
    let error = undeclared.validate().unwrap_err();
    assert!(
        error.message().contains("no competency boundary"),
        "unexpected message: {}",
        error.message()
    );

    // A list of blanks declares nothing and passes a bare emptiness check.
    let blank = AgentManifest::research("macro", "Macro", "reads the world", now())
        .with_competencies(vec!["  ".to_string()]);
    assert!(blank.validate().is_err());

    // And the roster's review reports it as an invalid manifest, so a
    // roster carrying one does not pass governance.
    let flagged = Roster::from_manifests(vec![undeclared]).review(now());
    assert!(
        flagged
            .iter()
            .any(|f| f.rule == "manifest-valid" && f.detail.contains("no competency boundary")),
        "{flagged:?}"
    );
    let clean = Roster::from_manifests(vec![declared]).review(now());
    assert!(
        clean.iter().all(|f| f.rule != "manifest-valid"),
        "premise: a declared boundary raises no manifest finding: {clean:?}"
    );
}

#[test]
fn proposing_and_approving_cannot_be_the_same_agent() {
    let manifest = researcher("pm", "PM", "builds the book", now())
        .with_role(AgentRole::Construction)
        .with_capability(Capability::ProposeTrade)
        .with_capability(Capability::ApproveProposal);
    let error = manifest.validate().unwrap_err();
    assert!(error.message().contains("proposing and approving"));
}

#[test]
fn a_proposer_cannot_hold_the_veto_that_checks_it() {
    let manifest = researcher("pm", "PM", "builds the book", now())
        .with_role(AgentRole::Construction)
        .with_capability(Capability::ProposeTrade)
        .with_capability(Capability::VetoProposal);
    assert!(manifest.validate().unwrap_err().message().contains("veto"));
}

#[test]
fn no_agent_may_change_its_own_autonomy_level() {
    // The most dangerous capability in the platform: an agent that can raise
    // the autonomy level can grant itself live trading.
    for role in [
        AgentRole::Research,
        AgentRole::Control,
        AgentRole::Execution,
        AgentRole::Coordination,
    ] {
        let manifest = researcher("any", "Any", "does a thing", now())
            .with_role(role)
            .with_capabilities(CapabilitySet::of([Capability::ChangeAutonomyLevel]));
        let error = manifest.validate().unwrap_err();
        assert!(
            error.message().contains("autonomy level"),
            "role {role} was allowed to change the autonomy level"
        );
    }
}

#[test]
fn only_a_control_agent_may_trigger_the_kill_switch() {
    let research = researcher("macro", "Macro", "reads the world", now())
        .with_capability(Capability::TriggerKillSwitch);
    assert!(research.validate().is_err());

    let control = researcher("risk", "Risk", "says no", now())
        .with_role(AgentRole::Control)
        .with_capabilities(
            CapabilitySet::read_only()
                .with(Capability::VetoProposal)
                .with(Capability::TriggerKillSwitch),
        );
    assert!(control.validate().is_ok());
}

#[test]
fn an_execution_agent_may_not_originate_the_theses_it_trades() {
    let manifest = researcher("exec", "Execution", "works orders", now())
        .with_role(AgentRole::Execution)
        .with_capabilities(
            CapabilitySet::read_only()
                .with(Capability::SubmitOrder)
                .with(Capability::PublishHypothesis),
        );
    assert!(
        manifest
            .validate()
            .unwrap_err()
            .message()
            .contains("must not originate")
    );
}

#[test]
fn an_adversarial_agent_challenges_rather_than_publishes() {
    let manifest =
        researcher("red", "Red Team", "attacks theses", now()).with_role(AgentRole::Adversarial);
    // The research constructor grants PublishHypothesis; the adversarial role
    // must reject it.
    assert!(
        manifest
            .validate()
            .unwrap_err()
            .message()
            .contains("does not publish")
    );
}

#[test]
fn an_agent_without_a_purpose_or_an_owner_does_not_validate() {
    let mut manifest = researcher("macro", "Macro", "reads the world", now());
    manifest.purpose = "  ".to_string();
    assert!(manifest.validate().is_err());

    let mut manifest = researcher("macro", "Macro", "reads the world", now());
    manifest.owner = String::new();
    assert!(manifest.validate().is_err());
}

#[test]
fn an_expired_authorisation_is_not_authorisation() {
    let manifest = researcher("macro", "Macro", "reads the world", now());
    let within = now().saturating_add(Duration::from_days(80));
    let beyond = now().saturating_add(Duration::from_days(100));
    assert!(manifest.authorisation(within).is_ok());
    let error = manifest.authorisation(beyond).unwrap_err();
    assert!(error.message().contains("expired"));
}

#[test]
fn delegation_must_name_a_delegate_and_not_be_self_referential() {
    let mut manifest = researcher("macro", "Macro", "reads the world", now());
    manifest.escalation = EscalationPolicy::Delegate;
    assert!(manifest.validate().is_err());

    let manifest = researcher("macro", "Macro", "reads the world", now()).escalating_to("macro");
    assert!(
        manifest
            .validate()
            .unwrap_err()
            .message()
            .contains("itself")
    );
}

// --- budgets ----------------------------------------------------------------

#[test]
fn the_ledger_refuses_the_call_that_would_exceed_the_budget() {
    let budget = Budget::research_default();
    let mut ledger = BudgetLedger::new(budget, "macro");
    for _ in 0..budget.tool_calls {
        ledger.charge_tool_call().unwrap();
    }
    let error = ledger.charge_tool_call().unwrap_err();
    assert!(error.message().contains("tool_calls"));
    assert_eq!(ledger.exhausted(), Some(BudgetLine::ToolCalls));
    assert!(!ledger.has_headroom());
}

#[test]
fn tokens_are_charged_before_the_call_not_after() {
    // The budget allows 12 calls but only 60k tokens; a 50k-token request
    // followed by another must fail on the second request, not after it.
    let mut ledger = BudgetLedger::new(Budget::research_default(), "macro");
    ledger.charge_language_model(50_000, 100).unwrap();
    let error = ledger.charge_language_model(50_000, 100).unwrap_err();
    assert!(error.message().contains("tokens"));
    assert_eq!(
        ledger.spend().tokens,
        50_000,
        "the refused call must not be billed"
    );
}

#[test]
fn a_fast_path_budget_forbids_language_models_entirely() {
    let budget = Budget::fast_path();
    assert_eq!(budget.language_model_calls, 0);
    let mut ledger = BudgetLedger::new(budget, "microstructure");
    assert!(ledger.charge_language_model(1, 0).is_err());
    // The fast path must still be able to read the book.
    assert!(ledger.charge_tool_call().is_ok());
}

#[test]
fn utilisation_reports_the_tightest_line() {
    let budget = Budget::research_default();
    let mut ledger = BudgetLedger::new(budget, "macro");
    ledger.charge_language_model(30_000, 0).unwrap();
    // 30k of 60k tokens is 0.5; one of 12 calls is 0.083. The tighter is 0.5.
    assert!((ledger.utilisation() - 0.5).abs() < 1e-9);
}

#[test]
fn an_overrun_is_an_error_rather_than_a_silent_truncation() {
    let mut ledger = BudgetLedger::new(Budget::research_default(), "macro");
    assert!(ledger.observe_elapsed(Duration::from_mins(4)).is_ok());
    let error = ledger.observe_elapsed(Duration::from_mins(6)).unwrap_err();
    assert!(error.message().contains("wall_time"));
}

// --- findings and numeric provenance ----------------------------------------

#[test]
fn every_number_an_agent_reports_carries_a_provenance() {
    let observed = NumericFact::observed("spread_bps", 42.0, "bps", "synthetic", now(), "q-1");
    assert!(observed.validate().is_ok());
    let computed = NumericFact::computed(
        "expected_move_bps",
        18.0,
        "bps",
        "credit-model-v3",
        vec!["spread_bps".into(), "duration".into()],
    );
    assert!(computed.validate().is_ok());
    assert!(matches!(
        computed.provenance,
        NumericProvenance::Computed { .. }
    ));
}

#[test]
fn a_number_computed_from_nothing_is_rejected() {
    // The shape a hallucinated number would have to take: a claim of
    // computation with no inputs to compute from.
    let fact = NumericFact::computed("target_price", 210.0, "usd", "analysis", Vec::new());
    assert!(
        fact.validate()
            .unwrap_err()
            .message()
            .contains("from nothing")
    );
}

#[test]
fn an_unlabelled_or_unitless_number_is_rejected() {
    let mut fact = NumericFact::observed("spread", 42.0, "bps", "s", now(), "r");
    fact.unit = String::new();
    assert!(fact.validate().is_err());
    fact.unit = "bps".into();
    fact.label = "  ".into();
    assert!(fact.validate().is_err());
    fact.label = "spread".into();
    fact.value = f64::NAN;
    assert!(fact.validate().is_err());
}

#[test]
fn a_directional_claim_without_a_falsifier_is_not_a_finding() {
    let finding = AgentFinding::new(run_id(1), "macro", now(), now(), "rates will fall")
        .with_direction(Direction::Positive, 0.7)
        .with_evidence(vec!["doc-1".into()]);
    let error = finding.validate().unwrap_err();
    assert!(error.message().contains("falsifier"));
}

#[test]
fn a_conviction_with_no_evidence_is_rejected() {
    let finding = AgentFinding::new(run_id(1), "macro", now(), now(), "rates will fall")
        .with_direction(Direction::Negative, 0.9)
        .with_falsifiers(vec!["the next CPI print comes in hot".into()]);
    assert!(
        finding
            .validate()
            .unwrap_err()
            .message()
            .contains("no evidence")
    );
}

#[test]
fn a_finding_cannot_be_produced_before_the_time_it_reasons_about() {
    let finding = AgentFinding::new(
        run_id(1),
        "macro",
        now(),
        now().saturating_add(Duration::from_days(1)),
        "rates will fall",
    );
    assert!(
        finding
            .validate()
            .unwrap_err()
            .message()
            .contains("in its future")
    );
}

#[test]
fn a_partial_finding_must_say_what_was_missing() {
    let finding = AgentFinding::new(run_id(1), "macro", now(), now(), "probably fine").partial();
    assert!(
        finding
            .validate()
            .unwrap_err()
            .message()
            .contains("what was missing")
    );

    let honest = AgentFinding::new(run_id(1), "macro", now(), now(), "probably fine")
        .with_missing_inputs(vec!["Q3 filings".into()]);
    assert_eq!(honest.status, FindingStatus::Partial);
    assert!(honest.validate().is_ok());
}

#[test]
fn a_deferred_finding_carries_no_weight() {
    // Ignorance must not be averaged in as a neutral vote — that would let an
    // agent with nothing to say dilute one with a strong view.
    let deferred = AgentFinding::deferred(run_id(1), "macro", now(), now(), "out of scope");
    assert!(!deferred.status.is_informative());
    assert!(is_exactly_zero(deferred.effective_conviction()));

    let partial = AgentFinding::new(run_id(2), "macro", now(), now(), "leaning positive")
        .with_direction(Direction::Positive, 1.0)
        .with_missing_inputs(vec!["Q3 filings".into()]);
    assert!((partial.effective_conviction() - 0.6).abs() < 1e-12);
}

#[test]
fn looking_and_finding_nothing_is_a_real_answer() {
    let finding = AgentFinding::no_view(run_id(1), "macro", now(), now(), "no macro angle here");
    assert_eq!(finding.status, FindingStatus::NoView);
    assert!(finding.status.is_informative());
    assert!(finding.validate().is_ok());
}

// --- the runtime: gated facilities ------------------------------------------

#[derive(Debug)]
struct MarketFeed {
    last: f64,
}

/// An agent that tries to read something it was not granted.
#[derive(Debug)]
struct Overreaching {
    manifest: AgentManifest,
    portfolio: Gated<MarketFeed>,
}

impl Agent for Overreaching {
    fn manifest(&self) -> &AgentManifest {
        &self.manifest
    }
    fn analyse(&self, ctx: &mut AgentContext, brief: &AgentBrief) -> Result<AgentFinding> {
        // Deliberately does not check its own permissions first.
        let feed = self.portfolio.get(ctx)?;
        Ok(AgentFinding::new(
            ctx.run_id().clone(),
            "overreach",
            ctx.now(),
            brief.as_of,
            "read it",
        )
        .with_fact(NumericFact::observed(
            "last",
            feed.last,
            "usd",
            "feed",
            brief.as_of,
            "r-1",
        )))
    }
}

#[test]
fn a_gated_facility_cannot_be_reached_without_its_capability() {
    let manifest = researcher("overreach", "Overreach", "tries", now())
        .with_capabilities(CapabilitySet::of([Capability::ReadMarketData]));
    let agent = Overreaching {
        manifest,
        portfolio: Gated::new(
            MarketFeed { last: 100.0 },
            Capability::ReadPortfolio,
            "portfolio",
        ),
    };
    let host = AgentHost::new(11);
    let record = host.run(&agent, &brief(), now(), lineage(), run_id(1));

    assert!(matches!(record.status, RunStatus::Failed { .. }));
    assert!(record.finding.is_none());
    // The attempt is recorded even though it was refused.
    let denied = record.denied_accesses();
    assert_eq!(denied.len(), 1);
    assert_eq!(denied[0].capability, Capability::ReadPortfolio);
    assert_eq!(denied[0].facility, "portfolio");
    // R12-OBS-9164: the tool-failure objective reads it as a denied call.
    assert_eq!(denied[0].outcome(), "denied");
}

#[test]
fn a_granted_facility_is_reachable_and_charged() {
    let manifest =
        researcher("reader", "Reader", "reads", now()).with_capabilities(CapabilitySet::of([
            Capability::ReadPortfolio,
            Capability::PublishHypothesis,
        ]));
    let agent = Overreaching {
        manifest,
        portfolio: Gated::new(
            MarketFeed { last: 100.0 },
            Capability::ReadPortfolio,
            "portfolio",
        ),
    };
    let host = AgentHost::new(11);
    let record = host.run(&agent, &brief(), now(), lineage(), run_id(2));

    assert!(record.status.is_success(), "{:?}", record.status);
    assert_eq!(record.spend.tool_calls, 1);
    assert_eq!(record.capabilities_used(), vec![Capability::ReadPortfolio]);
    assert!(record.denied_accesses().is_empty());
    let finding = record.finding.unwrap();
    assert!((finding.fact("last").unwrap().value - 100.0).abs() < 1e-12);
}

// --- the runtime: refusals and records --------------------------------------

#[derive(Debug)]
struct Trivial {
    manifest: AgentManifest,
}

impl Agent for Trivial {
    fn manifest(&self) -> &AgentManifest {
        &self.manifest
    }
    fn analyse(&self, ctx: &mut AgentContext, brief: &AgentBrief) -> Result<AgentFinding> {
        Ok(AgentFinding::no_view(
            ctx.run_id().clone(),
            "trivial",
            ctx.now(),
            brief.as_of,
            "nothing to add",
        ))
    }
}

#[test]
fn an_expired_agent_is_refused_before_it_runs() {
    let agent = Trivial {
        manifest: researcher("trivial", "Trivial", "does little", now()),
    };
    let host = AgentHost::new(3);
    let late = now().saturating_add(Duration::from_days(120));
    let record = host.run(&agent, &brief(), late, lineage(), run_id(3));
    match record.status {
        RunStatus::Refused { reason } => assert!(reason.contains("expired")),
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert!(record.accesses.is_empty(), "a refused run does nothing");
}

#[test]
fn an_agent_cannot_be_briefed_on_a_time_it_has_not_reached() {
    let agent = Trivial {
        manifest: researcher("trivial", "Trivial", "does little", now()),
    };
    let future = AgentBrief::new(
        "what happens tomorrow",
        now().saturating_add(Duration::from_days(1)),
        Duration::from_days(30),
    );
    let record = AgentHost::new(3).run(&agent, &future, now(), lineage(), run_id(4));
    match record.status {
        RunStatus::Refused { reason } => assert!(reason.contains("after the run start")),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn the_run_record_pins_the_manifest_it_ran_under() {
    let agent = Trivial {
        manifest: researcher("trivial", "Trivial", "does little", now()),
    };
    let host = AgentHost::new(3);
    let first = host.run(&agent, &brief(), now(), lineage(), run_id(5));

    let widened = Trivial {
        manifest: researcher("trivial", "Trivial", "does little", now())
            .with_capability(Capability::RunSimulation),
    };
    let second = host.run(&widened, &brief(), now(), lineage(), run_id(6));

    assert_ne!(
        first.manifest_digest, second.manifest_digest,
        "widening a grant must change the digest, or a past run's permissions could be rewritten"
    );
}

#[derive(Debug)]
struct Chatty {
    manifest: AgentManifest,
}

impl Agent for Chatty {
    fn manifest(&self) -> &AgentManifest {
        &self.manifest
    }
    fn analyse(&self, ctx: &mut AgentContext, brief: &AgentBrief) -> Result<AgentFinding> {
        for _ in 0..100 {
            let request = ModelRequest::new("you summarise", "summarise the situation");
            ctx.complete(&request)?;
        }
        Ok(AgentFinding::no_view(
            ctx.run_id().clone(),
            "chatty",
            ctx.now(),
            brief.as_of,
            "done",
        ))
    }
}

#[test]
fn an_agent_that_runs_out_of_budget_escalates_rather_than_lying() {
    let manifest = researcher("chatty", "Chatty", "talks a lot", now())
        .with_capability(Capability::CallLanguageModel);
    let agent = Chatty { manifest };
    let model = Arc::new(DeterministicModel::new());
    let host = AgentHost::new(5).with_language_model(model);
    let record = host.run(&agent, &brief(), now(), lineage(), run_id(7));

    match &record.status {
        RunStatus::Escalated { policy, .. } => {
            assert_eq!(*policy, EscalationPolicy::ReturnPartial);
        }
        other => panic!("expected escalation, got {other:?}"),
    }
    assert!(
        record.finding.is_none(),
        "a truncated run must not present a finding"
    );
    assert_eq!(
        record.spend.language_model_calls, 12,
        "the run must stop exactly at the allowance, not before or after"
    );
    assert!(record.utilisation >= 1.0);
}

#[derive(Debug)]
struct MisleadingFailure {
    manifest: AgentManifest,
    portfolio: Gated<MarketFeed>,
}

impl Agent for MisleadingFailure {
    fn manifest(&self) -> &AgentManifest {
        &self.manifest
    }
    fn analyse(&self, ctx: &mut AgentContext, _brief: &AgentBrief) -> Result<AgentFinding> {
        // Spends the run's one permitted tool call, then trips the budget on
        // a second call and discards that refusal — standing in for an agent
        // that retries or otherwise absorbs a budget denial instead of
        // propagating it immediately.
        let _ = self.portfolio.get(ctx);
        let _ = self.portfolio.get(ctx);
        // The failure the run actually ends on has nothing to do with the
        // budget it happened to exhaust earlier.
        Err(Error::numeric("the covariance matrix failed to invert"))
    }
}

#[test]
fn a_failure_unrelated_to_an_earlier_exhausted_budget_is_not_reported_as_an_escalation() {
    // Reproduces the failure mode this run status has to rule out: once
    // `BudgetLedger::exhausted()` is set it never clears, so keying the
    // escalation branch on that flag alone would relabel *any* later error
    // in the same run as "ran out of budget", even one the budget had
    // nothing to do with. The record must keep the real reason.
    let budget = Budget {
        wall_time: Duration::from_mins(5),
        tool_calls: 1,
        language_model_calls: 0,
        tokens: 0,
        cost_micros: 0,
    };
    let manifest = researcher("misleading", "Misleading", "fails oddly", now())
        .with_capabilities(CapabilitySet::of([Capability::ReadPortfolio]))
        .with_budget(budget);
    let agent = MisleadingFailure {
        manifest,
        portfolio: Gated::new(
            MarketFeed { last: 100.0 },
            Capability::ReadPortfolio,
            "portfolio",
        ),
    };
    let host = AgentHost::new(9);
    let record = host.run(&agent, &brief(), now(), lineage(), run_id(20));

    match &record.status {
        RunStatus::Failed { message, .. } => {
            assert!(
                message.contains("covariance matrix"),
                "the agent's real failure must survive the fact that it also \
                 exhausted its budget earlier in the run: {message}"
            );
        }
        other => panic!(
            "a failure unrelated to the exhausted budget must not be reported \
             as an escalation: {other:?}"
        ),
    }
}

// --- roster governance ------------------------------------------------------

fn viable_roster() -> Roster {
    let analyst =
        researcher("macro", "Macro", "reads the world", now()).with_owner("investment-research");
    let red = researcher("red-team", "Red Team", "attacks conclusions", now())
        .with_role(AgentRole::Adversarial)
        .with_capabilities(CapabilitySet::read_only().with(Capability::ChallengeHypothesis))
        .with_owner("independent-review");
    let pm = researcher("pm", "Portfolio Manager", "builds the book", now())
        .with_role(AgentRole::Construction)
        .with_capabilities(CapabilitySet::read_only().with(Capability::ProposeTrade))
        .with_owner("portfolio-management");
    let risk = researcher("risk", "Risk", "says no", now())
        .with_role(AgentRole::Control)
        .with_capabilities(
            CapabilitySet::read_only()
                .with(Capability::VetoProposal)
                .with(Capability::TriggerKillSwitch),
        )
        .with_owner("risk-management");
    let exec = researcher("execution", "Execution", "works orders", now())
        .with_role(AgentRole::Execution)
        .with_capabilities(
            CapabilitySet::read_only()
                .with(Capability::SubmitOrder)
                .with(Capability::CancelOrder),
        )
        .with_owner("trading");
    Roster::from_manifests(vec![analyst, red, pm, risk, exec])
}

#[test]
fn a_viable_roster_validates() {
    let roster = viable_roster();
    let findings = roster.validate(now()).unwrap();
    assert!(
        findings.iter().all(|f| f.severity == Severity::Warning),
        "unexpected errors: {findings:?}"
    );
}

#[test]
fn a_roster_that_proposes_trades_with_nobody_holding_a_veto_is_refused() {
    let mut manifests: Vec<AgentManifest> = viable_roster().iter().cloned().collect();
    manifests.retain(|m| m.id != "risk");
    let roster = Roster::from_manifests(manifests);
    let error = roster.validate(now()).unwrap_err();
    assert!(error.message().contains("veto"));
}

#[test]
fn a_roster_with_no_adversarial_function_is_refused() {
    let mut manifests: Vec<AgentManifest> = viable_roster().iter().cloned().collect();
    manifests.retain(|m| m.id != "red-team");
    let error = Roster::from_manifests(manifests)
        .validate(now())
        .unwrap_err();
    assert!(error.message().contains("attacking"));
}

#[test]
fn risk_and_trading_cannot_be_owned_by_the_same_team() {
    let manifests: Vec<AgentManifest> = viable_roster()
        .iter()
        .cloned()
        .map(|mut m| {
            if m.id == "risk" {
                m.owner = "trading".to_string();
            }
            m
        })
        .collect();
    let error = Roster::from_manifests(manifests)
        .validate(now())
        .unwrap_err();
    assert!(error.message().contains("share owner"));
}

#[test]
fn an_escalation_cycle_is_caught() {
    let a = researcher("a", "A", "first", now()).escalating_to("b");
    let b = researcher("b", "B", "second", now()).escalating_to("a");
    let findings = Roster::from_manifests(vec![a, b]).review(now());
    assert!(
        findings
            .iter()
            .any(|f| f.rule == "escalation-terminates" && f.severity == Severity::Error),
        "{findings:?}"
    );
}

#[test]
fn an_escalation_to_a_missing_agent_is_caught() {
    let a = researcher("a", "A", "first", now()).escalating_to("nobody");
    let findings = Roster::from_manifests(vec![a]).review(now());
    assert!(
        findings
            .iter()
            .any(|f| f.rule == "escalation-target-exists")
    );
}

#[test]
fn duplicate_agent_ids_are_caught() {
    let a = researcher("a", "A", "first", now());
    let b = researcher("a", "A again", "second", now());
    let findings = Roster::from_manifests(vec![a, b]).review(now());
    assert!(findings.iter().any(|f| f.rule == "unique-id"));
}

// --- memory -----------------------------------------------------------------

fn episode(n: u64, correct: bool, at: Timestamp) -> Episode {
    Episode {
        run_id: run_id(n),
        agent_id: "macro".to_string(),
        occurred_at: at,
        question: "will spreads widen".to_string(),
        conclusion: "yes".to_string(),
        evidence: vec!["doc-1".to_string()],
        conviction: 0.7,
        regime: None,
        outcome: Some(EpisodeOutcome {
            resolved_at: at.saturating_add(Duration::from_days(30)),
            correct,
            realised_bps: Some(if correct { 40.0 } else { -25.0 }),
            explanation: "the print landed".to_string(),
        }),
    }
}

#[test]
fn a_lesson_learned_tomorrow_cannot_inform_a_decision_today() {
    let mut memory = ResearchMemory::new();
    let later = now().saturating_add(Duration::from_days(10));
    for n in 1..=4 {
        memory.record_episode(episode(n, true, now()));
    }
    // R12-EXPAND-6023: `promote` is the only way a lesson enters memory.
    memory
        .promote(
            Lesson {
                lesson_id: LessonId::from_string("lesson-1"),
                learned_at: later,
                learned_by: "learning-engine".to_string(),
                applies_when: "regime=stressed".to_string(),
                statement: "credit leads equity by two days".to_string(),
                supporting_episodes: (1..=4).map(run_id).collect(),
                contradicting_episodes: Vec::new(),
                superseded_at: None,
            },
            PromotionPolicy::default(),
        )
        .unwrap();
    assert!(memory.lessons_as_of(now()).is_empty());
    assert_eq!(memory.lessons_as_of(later).len(), 1);
}

#[test]
fn a_superseded_lesson_stays_readable_for_the_dates_it_governed() {
    let mut memory = ResearchMemory::new();
    for n in 1..=4 {
        memory.record_episode(episode(n, true, now()));
    }
    let id = LessonId::from_string("lesson-1");
    memory
        .promote(
            Lesson {
                lesson_id: id.clone(),
                learned_at: now(),
                learned_by: "learning-engine".to_string(),
                applies_when: String::new(),
                statement: "old rule".to_string(),
                supporting_episodes: (1..=4).map(run_id).collect(),
                contradicting_episodes: Vec::new(),
                superseded_at: None,
            },
            PromotionPolicy::default(),
        )
        .unwrap();
    let retired = now().saturating_add(Duration::from_days(5));
    assert!(memory.supersede(&id, retired));
    assert_eq!(
        memory.lessons_as_of(now()).len(),
        1,
        "history must stay reconstructable"
    );
    assert!(memory.lessons_as_of(retired).is_empty());
}

#[test]
fn a_lesson_from_one_episode_is_not_promoted() {
    let mut memory = ResearchMemory::new();
    let thin = Lesson {
        lesson_id: LessonId::from_string("lesson-1"),
        learned_at: now(),
        learned_by: "learning-engine".to_string(),
        applies_when: String::new(),
        statement: "it always works".to_string(),
        supporting_episodes: vec![run_id(1)],
        contradicting_episodes: Vec::new(),
        superseded_at: None,
    };
    let refusal = memory
        .promote(thin, PromotionPolicy::default())
        .unwrap_err();
    assert!(refusal.contains("supporting episodes"));
    assert_eq!(memory.lesson_count(), 0);
}

#[test]
fn smoothing_stops_a_perfect_short_record_looking_like_certainty() {
    let three_for_three = Lesson {
        lesson_id: LessonId::from_string("lesson-1"),
        learned_at: now(),
        learned_by: "learning-engine".to_string(),
        applies_when: String::new(),
        statement: "works so far".to_string(),
        supporting_episodes: vec![run_id(1), run_id(2), run_id(3)],
        contradicting_episodes: Vec::new(),
        superseded_at: None,
    };
    assert!((three_for_three.support() - 1.0).abs() < 1e-12);
    assert!((three_for_three.smoothed_support() - 0.8).abs() < 1e-12);
}

/// R12-EXPAND-6023: promotion counts episodes the memory holds. A lesson
/// citing run ids nobody recorded cleared the policy's floor on strings alone
/// (ADR 0198 left this door open because the kernel's LEARN cited claim
/// resolution ids rather than run ids). A held episode resolves a cited id
/// either as its own run id or as the evidence it names, which is how the
/// kernel's analyst episodes carry the resolution they came from.
///
/// Mutation: delete the held-episode loop in `ResearchMemory::promote` — the
/// first `unwrap_err` below panics because the invented ids are promoted.
#[test]
fn a_lesson_citing_episodes_the_memory_does_not_hold_is_refused() {
    let lesson = |cited: Vec<AgentRunId>| Lesson {
        lesson_id: LessonId::from_string("lesson-cited"),
        learned_at: now(),
        learned_by: "learning-engine".to_string(),
        applies_when: String::new(),
        statement: "spreads lead".to_string(),
        supporting_episodes: cited,
        contradicting_episodes: Vec::new(),
        superseded_at: None,
    };
    let mut memory = ResearchMemory::new();
    // Premise: the policy's floor is cleared by count alone, so the refusal
    // below can only be the resolution check.
    let invented: Vec<AgentRunId> = (1..=4).map(run_id).collect();
    assert!(invented.len() >= PromotionPolicy::default().minimum_support());
    let refusal = memory
        .promote(lesson(invented), PromotionPolicy::default())
        .unwrap_err();
    assert!(refusal.contains("not held"), "{refusal}");
    assert_eq!(memory.lesson_count(), 0);

    // One held run among three invented ones is still refused.
    memory.record_episode(episode(1, true, now()));
    let mixed: Vec<AgentRunId> = (1..=4).map(run_id).collect();
    assert!(
        memory
            .promote(lesson(mixed), PromotionPolicy::default())
            .is_err()
    );

    // Held by run id: promoted.
    for n in 2..=4 {
        memory.record_episode(episode(n, true, now()));
    }
    let held: Vec<AgentRunId> = (1..=4).map(run_id).collect();
    assert!(
        memory
            .promote(lesson(held), PromotionPolicy::default())
            .is_ok()
    );

    // Held by the evidence an episode names (the kernel's shape): the cited
    // id is a resolution id, the held run ids are `<resolution>:<agent>`.
    let mut by_evidence = ResearchMemory::new();
    let resolutions: Vec<AgentRunId> = (1..=4)
        .map(|n| AgentRunId::from_string(format!("resolution-{n}")))
        .collect();
    for (n, resolution) in resolutions.iter().enumerate() {
        let mut held = episode(n as u64 + 1, true, now());
        held.run_id = AgentRunId::from_string(format!("{resolution}:macro"));
        held.evidence = vec![resolution.to_string()];
        by_evidence.record_episode(held);
    }
    assert!(
        by_evidence
            .promote(lesson(resolutions), PromotionPolicy::default())
            .is_ok()
    );
}

/// RM-P9-05: promotion is the step that consolidates episodic memory into
/// semantic memory, and the lesson it stores must still name every run it
/// was distilled from, and only those.
///
/// The ids are the lesson's provenance: the reviewer cites
/// `supporting_episodes.len()` beside the statement, and an audit follows a
/// lesson back to its runs through them. A promotion that trimmed the list
/// to the policy's minimum would discard evidence while the lesson still
/// read as supported; one that dropped the contradicting runs would make a
/// rule that mostly holds read as a law; one that added or repeated an id
/// would credit the lesson to a run that never supported it.
#[test]
fn consolidating_episodes_into_a_lesson_keeps_every_source_episode_id_and_no_other() {
    let mut memory = ResearchMemory::new();
    // Eight runs by one agent on one question, six right and two wrong, and
    // one run by another agent that the lesson does not draw on.
    for n in 1..=8 {
        memory.record_episode(episode(n, n <= 6, now()));
    }
    let mut unrelated = episode(99, true, now());
    unrelated.agent_id = "credit".to_string();
    memory.record_episode(unrelated);

    // The consolidation input, read from episodic memory rather than written
    // out by hand, split by how each run resolved.
    let source: Vec<Episode> = memory
        .episodes_as_of("macro", now())
        .into_iter()
        .cloned()
        .collect();
    let resolved = |correct: bool| -> Vec<AgentRunId> {
        source
            .iter()
            .filter(|e| e.outcome.as_ref().is_some_and(|o| o.correct == correct))
            .map(|e| e.run_id.clone())
            .collect()
    };
    let supporting = resolved(true);
    let contradicting = resolved(false);

    // Premise: there is something to keep and something to exclude. More
    // supporting runs than the policy's minimum, so a trim to the minimum
    // would show; contradicting runs, so dropping them would show; and a
    // recorded run outside the source, so admitting it would show.
    let policy = PromotionPolicy::default();
    assert_eq!(source.len(), 8, "premise: eight source episodes");
    assert_eq!(supporting.len(), 6, "premise: six runs support the lesson");
    assert_eq!(contradicting.len(), 2, "premise: two runs contradict it");
    // Every source run resolved one way or the other, so the two lists
    // together are the source, and the two equalities below say "every
    // source id and no other" between them.
    assert_eq!(
        supporting.len() + contradicting.len(),
        source.len(),
        "premise: the two lists partition the source episodes"
    );
    assert!(
        supporting.len() > policy.minimum_support(),
        "premise: more support than the policy's minimum"
    );
    assert_eq!(
        memory.episode_count(),
        9,
        "premise: an unrelated run is in memory"
    );

    let lesson_id = LessonId::from_string("lesson-credit-leads");
    let promoted = memory
        .promote(
            Lesson {
                lesson_id: lesson_id.clone(),
                learned_at: now(),
                learned_by: "learning-engine".to_string(),
                applies_when: "regime=stressed".to_string(),
                statement: "credit spreads lead equity by two days".to_string(),
                supporting_episodes: supporting.clone(),
                contradicting_episodes: contradicting.clone(),
                superseded_at: None,
            },
            policy,
        )
        .expect("premise: six of eight clears the default promotion policy");
    assert_eq!(promoted, lesson_id);
    assert_eq!(memory.lesson_count(), 1, "premise: one lesson stored");

    // Read back through the only read path semantic memory has.
    let live = memory.lessons_as_of(now());
    let stored = live
        .iter()
        .find(|lesson| lesson.lesson_id == lesson_id)
        .expect("the promoted lesson is readable as of its learning instant");

    // Every one, in order and once each: compared whole, not by membership,
    // so a dropped id, a foreign id and a repeated id all fail here.
    assert_eq!(
        stored.supporting_episodes, supporting,
        "the stored lesson does not name exactly the runs that supported it"
    );
    assert_eq!(
        stored.contradicting_episodes, contradicting,
        "the stored lesson does not name exactly the runs that contradicted it"
    );
}

#[test]
fn an_agent_with_no_track_record_has_no_hit_rate() {
    let mut memory = ResearchMemory::new();
    assert_eq!(memory.hit_rate("macro", now()), None);
    memory.record_episode(episode(1, true, now()));
    memory.record_episode(episode(2, false, now()));
    // `episode` grades each call thirty days after it was made, so the track
    // record exists from then and not before. This read `hit_rate(now())`
    // and expected 0.5 until the leak below was closed: it was asserting a
    // grade nobody had yet.
    let graded = now().saturating_add(Duration::from_days(30));
    assert_eq!(memory.hit_rate("macro", graded), Some(0.5));
}

#[test]
fn an_outcome_resolved_after_the_as_of_instant_does_not_count_in_the_hit_rate() {
    // A backtest replaying day 10 must read the analyst's record as it stood
    // on day 10. Until 2026-11-13 `hit_rate` filtered on when the call was
    // made and counted any outcome attached since, so a call made on day 0
    // and graded on day 30 scored the analyst on day 10 with a grade nobody
    // had: point-in-time leakage, and a backtest that reads it is fiction.
    let mut memory = ResearchMemory::new();
    let made = now();
    // A wrong call graded on day 5 and a right call graded on day 30.
    let mut early = episode(1, false, made);
    if let Some(outcome) = early.outcome.as_mut() {
        outcome.resolved_at = made.saturating_add(Duration::from_days(5));
    }
    let late = episode(2, true, made);
    // The premise: the late grade really is after the instant read below,
    // and the early one at or before it.
    let day_ten = made.saturating_add(Duration::from_days(10));
    assert!(
        late.outcome
            .as_ref()
            .is_some_and(|o| o.resolved_at > day_ten)
    );
    assert!(
        early
            .outcome
            .as_ref()
            .is_some_and(|o| o.resolved_at <= day_ten)
    );
    memory.record_episode(early);
    memory.record_episode(late);

    // On day 10 only the day-5 grade was known: one wrong call, rate 0.
    assert_eq!(memory.hit_rate("macro", day_ten), Some(0.0));
    assert_eq!(memory.resolved_as_of("macro", day_ten).len(), 1);
    // Before any grade, no record at all — not a rate over ungraded calls.
    assert_eq!(memory.hit_rate("macro", made), None);
    // On day 30 both grades are known.
    let day_thirty = made.saturating_add(Duration::from_days(30));
    assert_eq!(memory.hit_rate("macro", day_thirty), Some(0.5));
    assert_eq!(memory.resolved_as_of("macro", day_thirty).len(), 2);
}

#[test]
fn episodes_are_read_point_in_time() {
    let mut memory = ResearchMemory::new();
    memory.record_episode(episode(1, true, now()));
    memory.record_episode(episode(
        2,
        true,
        now().saturating_add(Duration::from_days(5)),
    ));
    assert_eq!(memory.episodes_as_of("macro", now()).len(), 1);
    assert_eq!(
        memory
            .episodes_as_of("macro", now().saturating_add(Duration::from_days(5)))
            .len(),
        2
    );
}

// --- the upstream: one writer, gated readers ---------------------------------

/// An agent that reads the feed and reports the last price it saw.
#[derive(Debug)]
struct Reader {
    manifest: AgentManifest,
    feed: Gated<MarketFeed>,
}

impl Agent for Reader {
    fn manifest(&self) -> &AgentManifest {
        &self.manifest
    }
    fn analyse(&self, ctx: &mut AgentContext, brief: &AgentBrief) -> Result<AgentFinding> {
        let feed = self.feed.get(ctx)?;
        Ok(AgentFinding::new(
            ctx.run_id().clone(),
            "reader",
            ctx.now(),
            brief.as_of,
            "read it",
        )
        .with_fact(NumericFact::observed(
            "last",
            feed.last,
            "usd",
            "feed",
            brief.as_of,
            "r-1",
        )))
    }
}

#[test]
fn a_gate_on_an_upstream_shows_what_the_upstream_has_written_and_a_cold_gate_does_not() {
    // The failure: a platform that absorbed every bar into its own copy of a
    // facility while the desk the agents read held a `Gated::new` of an
    // empty one taken at assembly. Every analyst answered `no_data` for the
    // whole life of the process. A gate built from an upstream reads the
    // upstream's slot; a gate built from a value reads that value forever.
    let upstream = Upstream::new(MarketFeed { last: 100.0 });
    let fed = upstream.gate(Capability::ReadPortfolio, "portfolio");
    let cold = Gated::new(
        MarketFeed { last: 100.0 },
        Capability::ReadPortfolio,
        "portfolio",
    );
    assert!(
        upstream.feeds(&fed),
        "the gate was not wired to its upstream"
    );
    assert!(!upstream.feeds(&cold), "a cold gate reported itself as fed");

    // The premise: before any write both gates agree, so a later difference
    // is the write and not the wiring.
    let manifest =
        researcher("reader", "Reader", "reads", now()).with_capabilities(CapabilitySet::of([
            Capability::ReadPortfolio,
            Capability::PublishHypothesis,
        ]));
    let host = AgentHost::new(11);
    let read = |gate: Gated<MarketFeed>, n: u64| -> f64 {
        let agent = Reader {
            manifest: manifest.clone(),
            feed: gate,
        };
        let record = host.run(&agent, &brief(), now(), lineage(), run_id(n));
        assert!(record.status.is_success(), "{:?}", record.status);
        record.finding.unwrap().fact("last").unwrap().value
    };
    // Gates onto the same slot are cheap to make; each read below uses a
    // fresh one so the closure can own it.
    assert!((read(upstream.gate(Capability::ReadPortfolio, "portfolio"), 1) - 100.0).abs() < 1e-12);

    upstream.update(|feed| feed.last = 101.5);

    assert!(
        (upstream.read().last - 101.5).abs() < 1e-12,
        "the owner's own read did not see the write"
    );
    assert!(
        (read(fed, 2) - 101.5).abs() < 1e-12,
        "an agent reading through the fed gate did not see the upstream's write"
    );
    assert!(
        (read(cold, 3) - 100.0).abs() < 1e-12,
        "a cold gate changed without an upstream, so something else can write it"
    );
}

#[test]
fn an_upstream_does_not_relax_the_gate_it_feeds() {
    // The guarantee `Gated` exists for, restated against the new wiring: the
    // capability check, the charge and the audit entry are still the only way
    // through, whether or not something upstream can write the slot.
    let upstream = Upstream::new(MarketFeed { last: 100.0 });
    let manifest = researcher("reader", "Reader", "reads", now())
        .with_capabilities(CapabilitySet::of([Capability::ReadMarketData]));
    let agent = Reader {
        manifest,
        feed: upstream.gate(Capability::ReadPortfolio, "portfolio"),
    };
    let host = AgentHost::new(11);
    let record = host.run(&agent, &brief(), now(), lineage(), run_id(4));

    assert!(
        matches!(record.status, RunStatus::Failed { .. }),
        "{:?}",
        record.status
    );
    assert!(record.finding.is_none());
    let denied = record.denied_accesses();
    assert_eq!(denied.len(), 1, "the refusal left no audit entry");
    assert_eq!(denied[0].capability, Capability::ReadPortfolio);
    assert_eq!(denied[0].facility, "portfolio");
}

// --- precedent ---------------------------------------------------------------

fn precedent() -> BriefPrecedent {
    BriefPrecedent::new(
        PrecedentDigest {
            nearest: 3,
            resolved: 2,
            agreeing: 1,
            agreement: Some(0.5),
            surprising: 0,
            worst_surprise_bps: None,
        },
        0.93,
        Some(false),
        Duration::from_days(12),
    )
    .expect("a valid precedent")
}

#[test]
fn a_precedent_attached_to_a_brief_leaves_the_context_the_lesson_matcher_reads_untouched() {
    // The leak this guards: `AgentBrief::context` is the string the
    // adversarial reviewer's lesson matcher substring-matches, so a
    // precedent folded into it as prose would change which lessons apply,
    // and through the objection count, a conviction. The typed channel
    // exists so that cannot happen; this proves attaching a precedent
    // writes the typed field and nothing else.
    let plain = brief()
        .with_context("credit spreads widened 40bp over the month")
        .asking(vec!["is the move idiosyncratic".to_string()]);
    let briefed = plain.clone().with_precedent(precedent());

    assert!(
        briefed.precedent.is_some(),
        "premise: the precedent was attached"
    );
    assert!(
        plain.precedent.is_none(),
        "premise: the control carries none"
    );
    let citation = precedent().cite();
    assert!(
        citation.contains("3 nearest episode(s)") && citation.contains("went against the claim"),
        "premise: the citation names the digest and the prior outcome: {citation}"
    );

    assert_eq!(
        briefed.context, plain.context,
        "attaching a precedent changed the substring-matched context"
    );
    assert_eq!(briefed.question, plain.question);
    assert_eq!(briefed.questions, plain.questions);
    assert!(
        !briefed.context.contains("precedent"),
        "the precedent reached the free-text context: {}",
        briefed.context
    );
}

#[test]
fn a_precedent_knowable_at_or_after_the_question_is_refused_rather_than_briefed() {
    // The store refuses `known_at >= now` at recall. A caller that builds a
    // precedent with a zero or negative age has gone around the store, and
    // the brief must say so rather than carry a record the panel would read
    // as knowledge it did not yet have.
    let digest = PrecedentDigest {
        nearest: 1,
        resolved: 1,
        agreeing: 1,
        agreement: Some(1.0),
        surprising: 0,
        worst_surprise_bps: None,
    };
    assert!(
        BriefPrecedent::new(digest.clone(), 0.5, Some(true), Duration::from_secs(1)).is_ok(),
        "premise: one second of age is knowledge"
    );
    for age in [Duration::ZERO, Duration::from_secs(-1)] {
        let refused = BriefPrecedent::new(digest.clone(), 0.5, Some(true), age)
            .expect_err("an age at or before the question must be refused");
        assert!(
            refused.message().contains("not yet knowledge"),
            "the refusal must name the point-in-time rule: {}",
            refused.message()
        );
    }
    let not_a_cosine = BriefPrecedent::new(digest, 1.5, Some(true), Duration::from_secs(1))
        .expect_err("a similarity outside [-1, 1] is not a cosine");
    assert!(not_a_cosine.message().contains("[-1, 1]"));
}

/// R12-OBS-9164, owner decision 13 of 2026-11-29: a tool call the manifest
/// grants but the run's budget refuses is a failed tool call, and the access
/// record says so, so the agent tool-failure objective counts it as bad. It
/// is not a permission violation: the manifest granted the capability, so
/// the record stays `granted` and `denied_accesses` stays empty.
///
/// Mutation: drop the `budget_refused = true` marking in
/// `AgentContext::authorise` and the second call reads `granted`.
#[test]
fn a_tool_call_the_budget_refuses_is_recorded_as_a_failed_call_and_not_as_a_permission_violation() {
    let budget = Budget {
        wall_time: Duration::from_mins(5),
        tool_calls: 1,
        language_model_calls: 0,
        tokens: 0,
        cost_micros: 0,
    };
    let manifest = researcher("misleading", "Misleading", "fails oddly", now())
        .with_capabilities(CapabilitySet::of([Capability::ReadPortfolio]))
        .with_budget(budget);
    let agent = MisleadingFailure {
        manifest,
        portfolio: Gated::new(
            MarketFeed { last: 100.0 },
            Capability::ReadPortfolio,
            "portfolio",
        ),
    };
    let record = AgentHost::new(9).run(&agent, &brief(), now(), lineage(), run_id(21));
    // Premise: the agent made two calls under a one-call budget.
    assert_eq!(record.accesses.len(), 2, "{:?}", record.accesses);
    let outcomes: Vec<&str> = record.accesses.iter().map(|a| a.outcome()).collect();
    assert_eq!(outcomes, vec!["granted", "budget_refused"]);
    assert!(
        record.denied_accesses().is_empty(),
        "a budget refusal was filed as a permission violation: {:?}",
        record.accesses
    );
}

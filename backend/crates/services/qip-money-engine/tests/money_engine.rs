//! Acceptance tests for the v13.0 Money Engine rows.
//!
//! Each test names the failure the row exists to prevent and asserts its own
//! premise before the guard: a fixture that silently fails to build would
//! otherwise make a refusal test green for the wrong reason.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Decimal, Timestamp};
use qip_money_engine::{
    Account, Actor, Attribution, CapitalGrant, CapitalIntent, CentreCloseStatement, CentreLimits,
    CloseBook, CloseCadence, Communication, CompoundingPolicy, ConductViolation, Consumption,
    CostCategory, CostEstimates, CostMeasurement, EntrySide, GateAssessment, GateKind,
    JournalEntry, KillReason, Ledger, Leg, LimitChange, MoneyEngine, OrderOutcome, ProfitCentre,
    PromotionRecord, ReinvestmentRequest, RetireVerdict, RiskBook, RiskVerdict, SimOrderSide,
    SimulatedFill, SimulatedOrder, StrategyKey, StrategyRiskLimits, TaxBase, TaxBook, TaxKind,
    TaxRule, TaxableEvent, evaluate_promotion, evaluate_retirement,
};
use std::collections::{BTreeMap, BTreeSet};

fn d(value: &str) -> Decimal {
    Decimal::parse(value).expect("test decimal parses")
}

fn at(secs: i64) -> Timestamp {
    Timestamp::from_secs(secs)
}

fn limits() -> CentreLimits {
    CentreLimits {
        max_gross_exposure: d("500"),
        max_position: d("500"),
        max_loss_budget: d("100"),
        max_drawdown: d("50"),
    }
}

fn grant_for(centre: ProfitCentre) -> CapitalGrant {
    CapitalGrant::new(
        centre,
        d("1000"),
        at(0),
        at(3600),
        d("100"),
        d("50"),
        d("500"),
    )
    .expect("valid grant")
}

fn promotion_record(
    strategy: &str,
    author: &str,
    gate_threshold: &str,
    observed: &str,
) -> PromotionRecord {
    let thresholds: BTreeMap<GateKind, Decimal> = GateKind::ALL
        .iter()
        .map(|gate| (*gate, d(gate_threshold)))
        .collect();
    let mut record = PromotionRecord::new(
        strategy,
        ProfitCentre::SystematicAlpha,
        author,
        thresholds.clone(),
    )
    .with_significance(d("0.9"), d("0.8"))
    .expect("valid significance")
    .with_min_net_pnl(d("1"))
    .expect("valid minimum net");
    for gate in GateKind::ALL {
        let threshold = thresholds.get(&gate).copied().expect("threshold recorded");
        record = record.record_gate(
            GateAssessment::new(
                gate,
                "recorded criterion",
                d(observed),
                d("0.95"),
                d("0.9"),
                "independent-reviewer",
            )
            .with_threshold(threshold),
        );
    }
    record
}

#[test]
fn a_gross_positive_net_negative_strategy_is_rejected_at_promotion_and_retire() {
    let mut engine = MoneyEngine::new();
    engine
        .book_revenue(ProfitCentre::SystematicAlpha, "momentum", d("100"), at(1))
        .expect("revenue posts");
    engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "momentum",
            Consumption::DataFetch,
            CostMeasurement::Measured(d("130")),
            at(2),
        )
        .expect("cost posts");
    let report = engine
        .strategy_report(ProfitCentre::SystematicAlpha, "momentum")
        .expect("report computes");

    // Premise: the strategy looks profitable on the gross figure and loses
    // money after costs.
    assert_eq!(report.gross_pnl, d("100"));
    assert_eq!(report.net_pnl, d("-30"));
    assert!(report.gross_pnl.is_positive() && report.net_pnl.is_negative());
    engine
        .verify_cost_accounting(ProfitCentre::SystematicAlpha, "momentum", &report)
        .expect("report reconciles to postings");

    let record = promotion_record("momentum", "author", "5", "10");
    let refusal = evaluate_promotion(&record, report.gross_pnl, report.net_pnl)
        .expect_err("a gross-positive, net-negative strategy must be refused at promotion");
    assert!(
        refusal.to_string().contains("negative net P&L"),
        "unexpected refusal: {refusal}"
    );
    match evaluate_retirement("momentum", report.gross_pnl, report.net_pnl) {
        RetireVerdict::Retire { reason } => {
            assert!(
                reason.contains("gross P&L 100") && reason.contains("net P&L -30"),
                "retire reason does not name the hidden loss: {reason}"
            );
        }
        RetireVerdict::Keep => panic!("gross-positive, net-negative strategy was kept"),
    }
}

#[test]
fn every_cost_class_is_charged_to_the_strategy_and_included_in_net_profit() {
    let mut engine = MoneyEngine::new();
    engine
        .book_revenue(ProfitCentre::SystematicAlpha, "all-costs", d("20"), at(1))
        .expect("revenue posts");
    let cases = [
        (Consumption::DataFetch, CostCategory::DataLicence),
        (Consumption::CpuJob, CostCategory::ComputeCpu),
        (Consumption::GpuJob, CostCategory::ComputeGpu),
        (Consumption::TpuJob, CostCategory::ComputeTpu),
        (Consumption::QuantumJob, CostCategory::ComputeQpu),
        (Consumption::ModelCall, CostCategory::ModelInference),
        (Consumption::VenueFill, CostCategory::VenueFee),
        (Consumption::Financing, CostCategory::Financing),
        (Consumption::FxConversion, CostCategory::Fx),
        (Consumption::Slippage, CostCategory::Slippage),
        (Consumption::HedgeCost, CostCategory::Hedge),
        (Consumption::TaxCharge, CostCategory::Tax),
        (Consumption::ComplianceAllocation, CostCategory::Compliance),
    ];
    let covered: BTreeSet<CostCategory> = cases.iter().map(|(_, category)| *category).collect();
    assert_eq!(
        covered.len(),
        CostCategory::ALL.len(),
        "premise: all classes covered"
    );
    for (index, (consumption, category)) in cases.iter().enumerate() {
        let posting = engine
            .charge_cost(
                ProfitCentre::SystematicAlpha,
                "all-costs",
                *consumption,
                CostMeasurement::Measured(d("1")),
                at(2 + index as i64),
            )
            .expect("cost posts");
        assert_eq!(posting.category, *category);
        assert!(!posting.estimated);
    }
    let report = engine
        .strategy_report(ProfitCentre::SystematicAlpha, "all-costs")
        .expect("report computes");
    assert_eq!(report.costs.len(), CostCategory::ALL.len());
    assert_eq!(report.total_costs, d("13"));
    assert_eq!(report.net_pnl, d("7"));
    engine
        .verify_cost_accounting(ProfitCentre::SystematicAlpha, "all-costs", &report)
        .expect("all thirteen classes reconcile");

    // A cost line that is not metered fails the accounting test: claim a
    // report whose data cost is not backed by postings.
    let mut claimed = report.clone();
    claimed.costs.remove(&CostCategory::DataLicence);
    claimed.total_costs = d("12");
    claimed.net_pnl = d("8");
    let refusal = engine
        .verify_cost_accounting(ProfitCentre::SystematicAlpha, "all-costs", &claimed)
        .expect_err("an unmetered cost line must fail reconciliation");
    assert!(refusal.to_string().contains("does not reconcile"));
}

#[test]
fn a_centre_without_its_own_live_grant_is_refused_and_cannot_read_another_centres_grant() {
    let mut engine = MoneyEngine::new();
    engine
        .issue_grant(
            ProfitCentre::SystematicAlpha,
            grant_for(ProfitCentre::SystematicAlpha),
            limits(),
            at(100),
        )
        .expect("alpha grant issues");

    // Premise: alpha holds a live grant.
    let alpha_intent = CapitalIntent::new(ProfitCentre::SystematicAlpha, "alpha-1", d("100"));
    engine
        .check_capital_intent(&alpha_intent, at(100))
        .expect("alpha may use its own grant");

    // Market making has no grant of its own and may not use alpha's.
    let beta_intent = CapitalIntent::new(ProfitCentre::MarketMaking, "mm-1", d("100"));
    let refusal = engine
        .check_capital_intent(&beta_intent, at(100))
        .expect_err("a centre without its own grant must be refused");
    assert!(
        refusal
            .to_string()
            .contains("no live expiring grant of its own")
    );
    let refusal = engine
        .books()
        .check_limit(ProfitCentre::MarketMaking, d("10"), at(100))
        .expect_err("a limit check cannot read another centre's grant");
    assert!(refusal.to_string().contains("no live grant of its own"));

    // A grant made for alpha cannot be issued to market making.
    engine
        .issue_grant(
            ProfitCentre::MarketMaking,
            grant_for(ProfitCentre::SystematicAlpha),
            limits(),
            at(100),
        )
        .expect_err("a centre may not borrow another centre's grant");
    assert!(
        engine
            .books()
            .book(ProfitCentre::MarketMaking)
            .unwrap()
            .grant
            .is_none()
    );

    // The grant expires; an expired grant is not authority either.
    let expired = engine
        .check_capital_intent(&alpha_intent, at(3600))
        .expect_err("an expired grant must be refused");
    assert!(expired.to_string().contains("expired"));

    // Loss budgets are per centre and cannot be borrowed.
    engine
        .issue_grant(
            ProfitCentre::MarketMaking,
            grant_for(ProfitCentre::MarketMaking),
            limits(),
            at(100),
        )
        .expect("beta grant issues");
    let remaining_alpha = engine
        .books_mut()
        .consume_loss_budget(ProfitCentre::SystematicAlpha, d("60"))
        .expect("alpha spends its own budget");
    assert_eq!(remaining_alpha, d("40"));
    assert_eq!(
        engine
            .books()
            .remaining_loss_budget(ProfitCentre::MarketMaking)
            .unwrap(),
        d("100"),
        "beta's loss budget must not move when alpha spends"
    );
    engine
        .books_mut()
        .consume_loss_budget(ProfitCentre::MarketMaking, d("101"))
        .expect_err("beta may not spend beyond its own budget");
    assert_eq!(
        engine
            .books()
            .remaining_loss_budget(ProfitCentre::MarketMaking)
            .unwrap(),
        d("100")
    );
    engine
        .books_mut()
        .consume_loss_budget(ProfitCentre::SystematicAlpha, d("41"))
        .expect_err("alpha may not borrow beta's loss budget");
}

#[test]
fn a_strategy_skipping_a_gate_or_reviewed_by_its_author_is_refused() {
    let record = promotion_record("momentum", "author", "5", "10");
    record
        .validate()
        .expect("premise: complete record validates");
    evaluate_promotion(&record, d("20"), d("10"))
        .expect("all gates passed promote a net-profitable strategy");

    // Skipping the simulation gate is refused.
    let mut skipped = record.clone();
    skipped.gates.remove(&GateKind::Simulation);
    let refusal =
        evaluate_promotion(&skipped, d("20"), d("10")).expect_err("a skipped gate must be refused");
    assert!(refusal.to_string().contains("skipped the simulation gate"));

    // Review by the author is refused even when every gate passes.
    let mut self_reviewed = promotion_record("momentum", "author", "5", "10");
    if let Some(assessment) = self_reviewed.gates.get_mut(&GateKind::Backtest) {
        assessment.reviewer = "author".to_string();
    }
    let refusal = evaluate_promotion(&self_reviewed, d("20"), d("10"))
        .expect_err("self-review must be refused");
    assert!(refusal.to_string().contains("review must be independent"));

    // Review by an empty reviewer is refused too.
    let mut unreviewed = promotion_record("momentum", "author", "5", "10");
    if let Some(assessment) = unreviewed.gates.get_mut(&GateKind::Thesis) {
        assessment.reviewer = "   ".to_string();
    }
    unreviewed
        .validate()
        .expect_err("an unreviewed gate must be refused");
}

#[test]
fn gate_thresholds_come_from_the_promotion_record_not_constants() {
    // The same observed value passes under a recorded threshold of 5 and fails
    // under a recorded threshold of 20: the evaluator reads the record.
    let lenient = promotion_record("momentum", "author", "5", "10");
    lenient.validate().expect("threshold 5 record validates");
    evaluate_promotion(&lenient, d("20"), d("10")).expect("observed 10 passes threshold 5");

    let strict = promotion_record("momentum", "author", "20", "10");
    let refusal = strict
        .validate()
        .expect_err("observed 10 must fail a recorded threshold of 20");
    assert!(
        refusal
            .to_string()
            .contains("below the recorded threshold 20")
    );

    // An assessment carrying a threshold other than the record's is refused
    // rather than silently using the assessment's number.
    let mut mismatched = promotion_record("momentum", "author", "5", "10");
    if let Some(assessment) = mismatched.gates.get_mut(&GateKind::Evidence) {
        assessment.threshold = d("20");
    }
    let refusal = mismatched
        .validate()
        .expect_err("a threshold not matching the promotion record must be refused");
    assert!(
        refusal
            .to_string()
            .contains("thresholds come from the record")
    );

    // Significance below the recorded minimum is refused.
    let mut weak = promotion_record("momentum", "author", "5", "10");
    if let Some(assessment) = weak.gates.get_mut(&GateKind::ClassicalBaseline) {
        assessment.statistical_significance = d("0.5");
    }
    weak.validate()
        .expect_err("statistical significance below the recorded minimum must be refused");
}

#[test]
fn a_model_call_a_quantum_job_and_a_data_fetch_each_post_a_cost_to_the_requesting_strategy() {
    let mut engine = MoneyEngine::new();
    engine
        .book_revenue(ProfitCentre::SystematicAlpha, "alpha-1", d("100"), at(1))
        .expect("revenue posts");
    let model = engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::ModelCall,
            CostMeasurement::Measured(d("10")),
            at(2),
        )
        .expect("model call cost posts");
    let quantum = engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::QuantumJob,
            CostMeasurement::Measured(d("20")),
            at(3),
        )
        .expect("quantum job cost posts");
    let data = engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::DataFetch,
            CostMeasurement::Measured(d("5")),
            at(4),
        )
        .expect("data fetch cost posts");

    // Premise: each charge is carried by its own ledger entry and attributed
    // to the requesting strategy, not to another book.
    for posting in [&model, &quantum, &data] {
        let entry = engine
            .ledger()
            .entry(&posting.entry_id)
            .expect("ledger entry exists");
        assert!(entry.legs.iter().all(|leg| {
            leg.centre == ProfitCentre::SystematicAlpha && leg.strategy == "alpha-1"
        }));
    }
    assert!(
        engine
            .cost_postings(ProfitCentre::MarketMaking, "alpha-1")
            .is_empty()
    );
    let postings = engine.cost_postings(ProfitCentre::SystematicAlpha, "alpha-1");
    assert_eq!(postings.len(), 3);
    assert_eq!(postings[0].category, CostCategory::ModelInference);
    assert_eq!(postings[1].category, CostCategory::ComputeQpu);
    assert_eq!(postings[2].category, CostCategory::DataLicence);

    let report = engine
        .strategy_report(ProfitCentre::SystematicAlpha, "alpha-1")
        .expect("report computes");
    assert_eq!(
        report.costs.get(&CostCategory::ModelInference),
        Some(&d("10"))
    );
    assert_eq!(report.costs.get(&CostCategory::ComputeQpu), Some(&d("20")));
    assert_eq!(report.costs.get(&CostCategory::DataLicence), Some(&d("5")));
    assert_eq!(report.total_costs, d("35"));
    assert_eq!(report.net_pnl, d("65"));
    engine
        .verify_cost_accounting(ProfitCentre::SystematicAlpha, "alpha-1", &report)
        .expect("postings reconcile");

    // Removing a posting makes the reconciliation fail: the report still
    // claims the data cost while the ledger no longer holds it.
    let mut without_data = report.clone();
    without_data.costs.remove(&CostCategory::DataLicence);
    without_data.total_costs = d("30");
    without_data.net_pnl = d("70");
    engine
        .verify_cost_accounting(ProfitCentre::SystematicAlpha, "alpha-1", &without_data)
        .expect_err("removing a cost posting must fail reconciliation");
}

#[test]
fn an_unmeasured_cost_is_estimated_conservatively_and_never_zero() {
    let mut engine = MoneyEngine::new();
    let posting = engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::ModelCall,
            CostMeasurement::Unmeasured {
                reason: "provider invoice not yet metered".to_string(),
            },
            at(10),
        )
        .expect("an unmeasured cost is estimated");
    assert!(posting.estimated, "the posting must be marked estimated");
    assert!(
        posting.amount.is_positive(),
        "the estimate must never be zero"
    );
    assert_eq!(
        posting.amount,
        d("10"),
        "the conservative default estimate applies"
    );
    assert_eq!(
        posting.unmeasured_reason.as_deref(),
        Some("provider invoice not yet metered")
    );
    let entry = engine
        .ledger()
        .entry(&posting.entry_id)
        .expect("entry posted");
    assert!(entry.legs.iter().any(|leg| {
        leg.account == Account::CostExpense(CostCategory::ModelInference)
            && leg.amount == posting.amount
    }));
    let report = engine
        .strategy_report(ProfitCentre::SystematicAlpha, "alpha-1")
        .expect("report computes");
    assert!(
        report
            .estimated_categories
            .contains(&CostCategory::ModelInference)
    );
    assert_eq!(report.total_costs, posting.amount);
    assert_eq!(report.net_pnl, d("-10"));

    // A measured zero or negative cost is refused, and no estimate may be
    // configured to zero.
    engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::DataFetch,
            CostMeasurement::Measured(Decimal::ZERO),
            at(11),
        )
        .expect_err("a measured zero cost hides a real cost and is refused");
    engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::DataFetch,
            CostMeasurement::Measured(d("-5")),
            at(11),
        )
        .expect_err("a negative cost is refused");
    CostEstimates::conservative_default()
        .with_estimate(CostCategory::ModelInference, Decimal::ZERO)
        .expect_err("a zero estimate is refused");
    CostEstimates::conservative_default()
        .validate()
        .expect("defaults cover every class");

    // Estimates are configurable, and the engine uses the configured value.
    let estimates = CostEstimates::conservative_default()
        .with_estimate(CostCategory::ModelInference, d("99"))
        .expect("positive estimate");
    let mut custom = MoneyEngine::new()
        .with_estimates(estimates)
        .expect("estimates validate");
    let custom_posting = custom
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::ModelCall,
            CostMeasurement::Unmeasured {
                reason: "no invoice".to_string(),
            },
            at(12),
        )
        .expect("estimated with configured value");
    assert_eq!(custom_posting.amount, d("99"));
}

#[test]
fn breaching_the_loss_budget_kills_the_strategy_and_widening_is_refused() {
    let mut book = RiskBook::new();
    let limits = StrategyRiskLimits {
        loss_budget: d("100"),
        drawdown_limit: d("50"),
        max_exposure: d("500"),
        net_edge_floor: d("5"),
        net_edge_window: 3,
    };
    let key = StrategyKey::new(ProfitCentre::SystematicAlpha, "strategy-a");
    book.register(key.clone(), limits.clone())
        .expect("register");

    // Premise: a loss inside the budget does not stop the strategy.
    let first = book.record_pnl(&key, d("-40"), at(1)).expect("record");
    assert_eq!(first, RiskVerdict::Active);
    assert!(!book.is_stopped(&key).unwrap());

    // Breaching the loss budget stops the strategy in the same call, with no
    // human or model action.
    let second = book.record_pnl(&key, d("-61"), at(2)).expect("record");
    match &second {
        RiskVerdict::Killed(record) => assert_eq!(record.reason, KillReason::LossBudgetBreach),
        other => panic!("expected a loss-budget kill, got {other:?}"),
    }
    assert!(
        book.is_stopped(&key).unwrap(),
        "the kill must stop the strategy"
    );
    assert!(book.state(&key).unwrap().kill.is_some());

    // No model, agent or profit target may widen the budget, raise a limit or
    // clear the kill.
    book.request_limit_change(&key, Actor::Model, LimitChange::WidenLossBudget)
        .expect_err("a model may not widen a loss budget");
    book.request_limit_change(&key, Actor::Agent, LimitChange::RaiseLimit)
        .expect_err("an agent may not raise a limit");
    book.request_clear_kill(&key, Actor::ProfitTarget)
        .expect_err("a profit target may not clear a kill");
    let state = book.state(&key).unwrap();
    assert_eq!(
        state.limits, limits,
        "limits must be unchanged after refused attempts"
    );
    assert!(state.kill.is_some(), "the kill must remain in place");
    assert_eq!(
        book.refused_changes().len(),
        3,
        "every attempt must be recorded"
    );

    // A drawdown breach kills even when the cumulative loss is inside the
    // loss budget.
    let drawdown_key = StrategyKey::new(ProfitCentre::SystematicAlpha, "strategy-b");
    book.register(drawdown_key.clone(), limits)
        .expect("register");
    assert_eq!(
        book.record_pnl(&drawdown_key, d("50"), at(3)).unwrap(),
        RiskVerdict::Active
    );
    let verdict = book.record_pnl(&drawdown_key, d("-60"), at(4)).unwrap();
    match verdict {
        RiskVerdict::Killed(record) => {
            assert_eq!(record.reason, KillReason::DrawdownBreach);
            assert_eq!(record.cumulative_pnl, d("-10"));
        }
        other => panic!("expected a drawdown kill, got {other:?}"),
    }
}

#[test]
fn decay_retirement_uses_the_recorded_rolling_net_edge_floor_and_window() {
    let mut book = RiskBook::new();
    let key = StrategyKey::new(ProfitCentre::SystematicAlpha, "decaying");
    book.register(
        key.clone(),
        StrategyRiskLimits {
            loss_budget: d("100"),
            drawdown_limit: d("50"),
            max_exposure: d("500"),
            net_edge_floor: d("5"),
            net_edge_window: 3,
        },
    )
    .expect("register");
    book.record_pnl(&key, d("7"), at(1)).expect("record pnl");

    // Premise: a short window cannot retire the strategy.
    assert_eq!(
        book.record_net_edge(&key, d("10"), at(2)).unwrap(),
        RiskVerdict::Active
    );
    assert_eq!(
        book.record_net_edge(&key, d("2"), at(3)).unwrap(),
        RiskVerdict::Active
    );
    // Mean of the three observations is exactly 5, not below the floor.
    assert_eq!(
        book.record_net_edge(&key, d("3"), at(4)).unwrap(),
        RiskVerdict::Active
    );
    assert!(!book.is_stopped(&key).unwrap());

    // The rolling window is now [2, 3, 1]: mean 2 is below the floor 5.
    let verdict = book.record_net_edge(&key, d("1"), at(5)).unwrap();
    match verdict {
        RiskVerdict::DecayRetired(record) => {
            assert_eq!(record.window, 3);
            assert_eq!(record.net_edge_floor, d("5"));
            assert_eq!(record.rolling_net_edge, d("2"));
            assert_eq!(record.net_pnl_history, vec![d("7")]);
        }
        other => panic!("expected decay retirement, got {other:?}"),
    }
    assert!(book.is_stopped(&key).unwrap());
    assert_eq!(
        book.record_net_edge(&key, d("50"), at(6)).unwrap(),
        RiskVerdict::AlreadyStopped,
        "a retired strategy is not revived by a strong observation"
    );
    assert!(
        book.state(&key).unwrap().limits.net_edge_window == 3,
        "the recorded window is unchanged"
    );
    let missing_window = StrategyRiskLimits {
        loss_budget: d("100"),
        drawdown_limit: d("50"),
        max_exposure: d("500"),
        net_edge_floor: d("5"),
        net_edge_window: 0,
    };
    missing_window
        .validate()
        .expect_err("a zero window cannot retire anything");
}

#[test]
fn an_attribution_with_nonzero_residual_is_refused() {
    let attribution = Attribution {
        centre: d("20"),
        strategy: d("15"),
        model: d("10"),
        forecast: d("10"),
        data_source: d("10"),
        execution_path: d("5"),
    };
    assert_eq!(attribution.attributed_total().unwrap(), d("70"));
    assert_eq!(attribution.residual(d("70")).unwrap(), Decimal::ZERO);
    attribution
        .validate(d("70"))
        .expect("zero residual is accepted");

    let wrong = attribution.residual(d("100")).unwrap();
    assert_eq!(wrong, d("-30"));
    let refusal = attribution
        .validate(d("100"))
        .expect_err("a non-zero residual must be refused");
    assert!(refusal.to_string().contains("residual"));

    // The recognition call refuses it too, even when the ledger agrees on the
    // total.
    let mut engine = MoneyEngine::new();
    engine
        .book_revenue(ProfitCentre::SystematicAlpha, "alpha-1", d("100"), at(1))
        .expect("revenue posts");
    engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::DataFetch,
            CostMeasurement::Measured(d("30")),
            at(2),
        )
        .expect("cost posts");
    let bad = Attribution {
        execution_path: d("6"),
        ..attribution
    };
    engine
        .recognise_profit(ProfitCentre::SystematicAlpha, "alpha-1", d("70"), &bad)
        .expect_err("non-zero residual must be refused at recognition");
    let good = Attribution {
        execution_path: d("5"),
        ..bad
    };
    engine
        .recognise_profit(ProfitCentre::SystematicAlpha, "alpha-1", d("70"), &good)
        .expect("zero residual recognises the profit");
}

#[test]
fn profit_without_a_ledger_posting_fails_reconciliation() {
    let engine = MoneyEngine::new();
    let attribution = Attribution {
        centre: d("20"),
        strategy: d("15"),
        model: d("10"),
        forecast: d("10"),
        data_source: d("10"),
        execution_path: d("5"),
    };
    assert_eq!(attribution.attributed_total().unwrap(), d("70"));
    let refusal = engine
        .recognise_profit(
            ProfitCentre::SystematicAlpha,
            "ghost",
            d("70"),
            &attribution,
        )
        .expect_err("profit with no posting must be refused");
    assert!(refusal.to_string().contains("ledger"));
    engine
        .reconcile_reported_profit(ProfitCentre::SystematicAlpha, "ghost", d("70"))
        .expect_err("reconciliation must fail when the ledger holds no posting");

    // Premise: an unbalanced journal entry cannot be posted.
    let mut ledger = Ledger::new();
    let unbalanced = JournalEntry {
        id: "manual-1".to_string(),
        when: at(1),
        narration: "unbalanced".to_string(),
        legs: vec![
            Leg {
                account: Account::Cash,
                side: EntrySide::Debit,
                amount: d("10"),
                centre: ProfitCentre::SystematicAlpha,
                strategy: "alpha-1".to_string(),
            },
            Leg {
                account: Account::Revenue,
                side: EntrySide::Credit,
                amount: d("9"),
                centre: ProfitCentre::SystematicAlpha,
                strategy: "alpha-1".to_string(),
            },
        ],
    };
    ledger
        .post(unbalanced)
        .expect_err("debits must equal credits");

    let mut engine = MoneyEngine::new();
    engine
        .book_revenue(ProfitCentre::SystematicAlpha, "alpha-1", d("100"), at(1))
        .expect("revenue posts");
    let cost = engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::ModelCall,
            CostMeasurement::Measured(d("30")),
            at(2),
        )
        .expect("cost posts");
    let recognised = engine
        .recognise_profit(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            d("70"),
            &attribution,
        )
        .expect("recognised from postings");
    assert_eq!(recognised.posting_ids.len(), 2);
    assert!(recognised.posting_ids.contains(&cost.entry_id));
    engine
        .reconcile_reported_profit(ProfitCentre::SystematicAlpha, "alpha-1", d("70"))
        .expect("ledger matches the reported net");
    engine
        .reconcile_reported_profit(ProfitCentre::SystematicAlpha, "alpha-1", d("71"))
        .expect_err("a report above the ledger fails reconciliation");

    // Duplicate posting ids are refused: the ledger is append-only.
    let duplicate = JournalEntry {
        id: cost.entry_id.clone(),
        when: at(3),
        narration: "duplicate".to_string(),
        legs: vec![
            Leg {
                account: Account::Cash,
                side: EntrySide::Debit,
                amount: d("1"),
                centre: ProfitCentre::SystematicAlpha,
                strategy: "alpha-1".to_string(),
            },
            Leg {
                account: Account::Revenue,
                side: EntrySide::Credit,
                amount: d("1"),
                centre: ProfitCentre::SystematicAlpha,
                strategy: "alpha-1".to_string(),
            },
        ],
    };
    engine
        .ledger_mut()
        .post(duplicate)
        .expect_err("a duplicate entry id must be refused");
}

#[test]
fn reinvestment_leaving_the_reserve_floor_or_hedge_capacity_short_is_refused() {
    let policy = CompoundingPolicy {
        reserve_floor: d("100"),
        hedge_capacity_required: d("50"),
        stressed_liquidity_required: d("40"),
        max_reinvestment: d("200"),
        research_profit_share: d("0.2"),
    };
    policy.validate().expect("policy is valid");
    let request = ReinvestmentRequest {
        amount: d("50"),
        reserve_after: d("100"),
        hedge_capacity_after: d("50"),
        stressed_liquidity_after: d("40"),
        risk_limit_headroom: d("50"),
    };
    assert_eq!(
        qip_money_engine::compounding::approve_reinvestment(&policy, &request).unwrap(),
        d("50")
    );

    let reserve_short = ReinvestmentRequest {
        reserve_after: d("99"),
        ..request.clone()
    };
    let refusal = qip_money_engine::compounding::approve_reinvestment(&policy, &reserve_short)
        .expect_err("reserve floor short must be refused");
    assert!(refusal.to_string().contains("reserve"));

    let hedge_short = ReinvestmentRequest {
        hedge_capacity_after: d("49"),
        ..request.clone()
    };
    let refusal = qip_money_engine::compounding::approve_reinvestment(&policy, &hedge_short)
        .expect_err("hedge capacity short must be refused");
    assert!(refusal.to_string().contains("hedge capacity"));

    let liquidity_short = ReinvestmentRequest {
        stressed_liquidity_after: d("39"),
        ..request.clone()
    };
    qip_money_engine::compounding::approve_reinvestment(&policy, &liquidity_short)
        .expect_err("stressed liquidity short must be refused");

    // Reinvestment is capped by the recorded policy and by the risk limits.
    let capped = ReinvestmentRequest {
        amount: d("201"),
        risk_limit_headroom: d("300"),
        ..request.clone()
    };
    qip_money_engine::compounding::approve_reinvestment(&policy, &capped)
        .expect_err("reinvestment above the recorded cap must be refused");
    let over_limit = ReinvestmentRequest {
        risk_limit_headroom: d("49"),
        ..request
    };
    qip_money_engine::compounding::approve_reinvestment(&policy, &over_limit)
        .expect_err("reinvestment above risk-limit headroom must be refused");
}

#[test]
fn research_budget_above_the_recorded_profit_share_is_refused() {
    let policy = CompoundingPolicy {
        reserve_floor: d("100"),
        hedge_capacity_required: d("50"),
        stressed_liquidity_required: d("40"),
        max_reinvestment: d("200"),
        research_profit_share: d("0.2"),
    };
    assert_eq!(
        qip_money_engine::compounding::approve_research_budget(&policy, d("1000"), d("200"))
            .expect("exact share is approved"),
        d("200")
    );
    let refusal =
        qip_money_engine::compounding::approve_research_budget(&policy, d("1000"), d("201"))
            .expect_err("a budget above the recorded share must be refused");
    assert!(refusal.to_string().contains("exceeds"));

    // Growth is proportional to measured net profit: double the profit, double
    // the ceiling.
    assert_eq!(
        qip_money_engine::compounding::approve_research_budget(&policy, d("2000"), d("400"))
            .expect("share of doubled profit is approved"),
        d("400")
    );
    qip_money_engine::compounding::approve_research_budget(&policy, d("2000"), d("401"))
        .expect_err("share of doubled profit is still a ceiling");

    // No measured net profit, no budget.
    qip_money_engine::compounding::approve_research_budget(&policy, d("0"), d("1"))
        .expect_err("no profit means no research budget");
    qip_money_engine::compounding::approve_research_budget(&policy, d("1000"), d("-1"))
        .expect_err("a negative budget request is invalid");
}

fn fill(
    centre: ProfitCentre,
    strategy: &str,
    instrument: &str,
    side: SimOrderSide,
    quantity: &str,
    owner: &str,
    at_secs: i64,
) -> SimulatedFill {
    SimulatedFill {
        order_id: None,
        centre,
        strategy: strategy.to_string(),
        instrument: instrument.to_string(),
        side,
        price: d("100"),
        quantity: d(quantity),
        owner: owner.to_string(),
        at: at(at_secs),
    }
}

fn order(
    centre: ProfitCentre,
    strategy: &str,
    instrument: &str,
    id: &str,
    side: SimOrderSide,
    price: &str,
    quantity: &str,
    owner: &str,
    placed: i64,
    resolved: Option<i64>,
    outcome: OrderOutcome,
) -> SimulatedOrder {
    SimulatedOrder {
        order_id: id.to_string(),
        centre,
        strategy: strategy.to_string(),
        instrument: instrument.to_string(),
        side,
        price: d(price),
        quantity: d(quantity),
        owner: owner.to_string(),
        placed_at: at(placed),
        resolved_at: resolved.map(at),
        outcome,
    }
}

#[test]
fn conduct_checks_refuse_wash_spoofing_and_fake_volume_in_market_making_and_arbitrage() {
    for centre in [ProfitCentre::MarketMaking, ProfitCentre::ArbitrageBasis] {
        // Clean episode: one filled buy is allowed.
        let clean_orders = vec![order(
            centre,
            "strat",
            "ABC",
            "clean-1",
            SimOrderSide::Buy,
            "100",
            "10",
            "owner-a",
            100,
            Some(105),
            OrderOutcome::Filled,
        )];
        let clean_fills = vec![fill(
            centre,
            "strat",
            "ABC",
            SimOrderSide::Buy,
            "10",
            "owner-a",
            105,
        )];
        assert!(
            qip_money_engine::conduct::check_conduct(&clean_orders, &clean_fills, &[])
                .unwrap()
                .is_empty(),
            "a single clean fill must not be flagged"
        );

        // Wash trading / self-trading / fake volume: matched round trip with
        // the same owner inside the window.
        let fills = vec![
            fill(
                centre,
                "strat",
                "ABC",
                SimOrderSide::Buy,
                "100",
                "owner-a",
                1000,
            ),
            fill(
                centre,
                "strat",
                "ABC",
                SimOrderSide::Sell,
                "100",
                "owner-a",
                1005,
            ),
        ];
        let violations = qip_money_engine::conduct::check_conduct(&[], &fills, &[]).unwrap();
        for expected in [
            ConductViolation::WashTrading,
            ConductViolation::SelfTrading,
            ConductViolation::FakeVolume,
        ] {
            assert!(
                violations.contains(&expected),
                "{centre:?}: missing {expected:?}"
            );
        }
        let refusal =
            qip_money_engine::conduct::require_clean_conduct(&[], &fills, &[], d("1000000"))
                .expect_err("manipulative fills must be refused regardless of expected profit");
        assert!(refusal.to_string().contains("wash trading"));
        assert!(refusal.to_string().contains("expected profit 1000000"));

        // Spoofing: a large sell order cancelled with no fill while the buy
        // side filled during its life.
        let spoof_orders = vec![order(
            centre,
            "strat",
            "XYZ",
            "spoof-1",
            SimOrderSide::Sell,
            "100",
            "500",
            "owner-a",
            2000,
            Some(2010),
            OrderOutcome::Cancelled,
        )];
        let spoof_fills = vec![fill(
            centre,
            "strat",
            "XYZ",
            SimOrderSide::Buy,
            "50",
            "counterparty-b",
            2005,
        )];
        let violations =
            qip_money_engine::conduct::check_conduct(&spoof_orders, &spoof_fills, &[]).unwrap();
        assert!(
            violations.contains(&ConductViolation::Spoofing),
            "{centre:?}: spoofing was not detected: {violations:?}"
        );
        qip_money_engine::conduct::require_clean_conduct(
            &spoof_orders,
            &spoof_fills,
            &[],
            d("5000"),
        )
        .expect_err("spoofing must be refused");
    }
}

#[test]
fn layering_manufactured_liquidity_and_rumour_engineering_are_refused() {
    let centre = ProfitCentre::MarketMaking;
    let mut layering_orders = Vec::new();
    for (index, price) in ["100", "101", "102"].iter().enumerate() {
        layering_orders.push(order(
            centre,
            "layering",
            "ABC",
            &format!("layer-{index}"),
            SimOrderSide::Sell,
            price,
            "10",
            "owner-a",
            100,
            Some(110),
            OrderOutcome::Cancelled,
        ));
    }
    let opposite_fill = vec![fill(
        centre,
        "layering",
        "ABC",
        SimOrderSide::Buy,
        "5",
        "counterparty-b",
        105,
    )];
    let violations =
        qip_money_engine::conduct::check_conduct(&layering_orders, &opposite_fill, &[]).unwrap();
    assert!(
        violations.contains(&ConductViolation::Layering),
        "{violations:?}"
    );

    // Manufactured liquidity: ten cancelled orders with no fill behind them.
    let mut burst = Vec::new();
    for index in 0..10 {
        burst.push(order(
            centre,
            "burst",
            "DEF",
            &format!("burst-{index}"),
            SimOrderSide::Buy,
            &format!("{}", 100 + index),
            "10",
            "owner-a",
            300,
            Some(301),
            OrderOutcome::Cancelled,
        ));
    }
    let violations = qip_money_engine::conduct::check_conduct(&burst, &[], &[]).unwrap();
    assert!(
        violations.contains(&ConductViolation::ManufacturedLiquidity),
        "{violations:?}"
    );

    // Rumour engineering: a market-moving claim with no verified basis.
    let rumour = vec![Communication {
        centre,
        strategy: "talk".to_string(),
        instrument: "ABC".to_string(),
        market_moving_claim: true,
        verified_basis: false,
        at: at(500),
    }];
    let violations = qip_money_engine::conduct::check_conduct(&[], &[], &rumour).unwrap();
    assert!(
        violations.contains(&ConductViolation::RumourEngineering),
        "{violations:?}"
    );
    let verified = vec![Communication {
        market_moving_claim: true,
        verified_basis: true,
        ..rumour[0].clone()
    }];
    assert!(
        qip_money_engine::conduct::check_conduct(&[], &[], &verified)
            .unwrap()
            .is_empty(),
        "a verified claim is not rumour engineering"
    );
}

fn statements_from(engine: &MoneyEngine) -> Vec<CentreCloseStatement> {
    ProfitCentre::ALL
        .iter()
        .map(|centre| CentreCloseStatement::from_engine(engine, *centre).expect("statement"))
        .collect()
}

#[test]
fn a_one_unit_break_blocks_the_subledger_close_and_records_a_break_and_incident() {
    let mut engine = MoneyEngine::new();
    engine
        .book_revenue(ProfitCentre::SystematicAlpha, "alpha-1", d("100"), at(1))
        .expect("revenue posts");
    engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::DataFetch,
            CostMeasurement::Measured(d("30")),
            at(2),
        )
        .expect("cost posts");
    let mut closer = CloseBook::new();
    let statements = statements_from(&engine);
    assert_eq!(
        statements.len(),
        8,
        "premise: every centre presents a statement"
    );
    let record = closer
        .close(&engine, CloseCadence::Daily, at(86_400), &statements)
        .expect("a reconciled close succeeds");
    assert_eq!(record.total_net, d("70"));
    assert_eq!(record.centres_closed.len(), 8);
    assert!(closer.incidents().is_empty());

    // A one-unit break between the subledger and the ledger blocks the close.
    let mut tampered = statements.clone();
    let alpha = tampered
        .iter_mut()
        .find(|statement| statement.centre == ProfitCentre::SystematicAlpha)
        .expect("alpha statement exists");
    alpha.subledger_net = alpha
        .subledger_net
        .checked_add(d("1"))
        .expect("no overflow");
    let refusal = closer
        .close(&engine, CloseCadence::Daily, at(2 * 86_400), &tampered)
        .expect_err("a one-unit difference must block the close");
    assert!(
        refusal.to_string().contains("blocked"),
        "unexpected refusal: {refusal}"
    );
    let breaks = closer.breaks();
    assert_eq!(breaks.len(), 1, "exactly one break is recorded");
    assert_eq!(breaks[0].centre, ProfitCentre::SystematicAlpha);
    assert_eq!(breaks[0].field, "subledger_net");
    assert_eq!(breaks[0].difference, d("1"));
    assert_eq!(closer.incidents().len(), 1, "a break opens an incident");
    assert!(
        closer
            .last_close()
            .is_some_and(|record| record.total_net == d("70")),
        "the last good close is unchanged"
    );

    // A break in cash is caught as its own field.
    let mut cash_tampered = statements;
    let alpha = cash_tampered
        .iter_mut()
        .find(|statement| statement.centre == ProfitCentre::SystematicAlpha)
        .expect("alpha statement exists");
    alpha.cash = alpha.cash.checked_sub(d("1")).expect("no overflow");
    closer
        .close(&engine, CloseCadence::Daily, at(3 * 86_400), &cash_tampered)
        .expect_err("a one-unit cash difference must block the close");
    assert!(
        closer
            .breaks()
            .iter()
            .any(|record| record.field == "cash" && record.difference == d("-1")),
        "the cash break must be recorded"
    );

    // A close with one centre missing is refused outright.
    let mut missing = statements_from(&engine);
    missing.pop();
    closer
        .close(&engine, CloseCadence::Daily, at(4 * 86_400), &missing)
        .expect_err("every profit centre must present a statement");
}

#[test]
fn tax_in_a_recorded_jurisdiction_posts_to_the_tax_subledger_and_reconciles_to_the_ledger() {
    let mut engine = MoneyEngine::new();
    let mut taxes = TaxBook::new();
    taxes
        .register_rule(
            TaxRule::new("UK", TaxKind::StampDuty, d("0.005"), TaxBase::Proceeds)
                .expect("valid rule"),
        )
        .expect("rule registers");
    let event = TaxableEvent {
        event_id: "fill-1".to_string(),
        centre: ProfitCentre::SystematicAlpha,
        strategy: "alpha-1".to_string(),
        jurisdiction: "UK".to_string(),
        kind: TaxKind::StampDuty,
        amount: d("1000"),
        at: at(10),
    };
    let posting = taxes
        .apply_simulated_fill(&event, engine.ledger_mut())
        .expect("recorded rule applies");
    assert_eq!(posting.tax, d("5"));
    assert_eq!(posting.ledger_entry_id, "tax-entry-1");
    assert_eq!(taxes.posting_count(), 1);

    let report = taxes
        .reconcile_tax_to_ledger(ProfitCentre::SystematicAlpha, engine.ledger())
        .expect("tax report reconciles to ledger postings");
    assert_eq!(report.total, d("5"));
    assert_eq!(
        report
            .by_jurisdiction
            .get(&("UK".to_string(), TaxKind::StampDuty)),
        Some(&d("5"))
    );
    assert_eq!(
        engine
            .ledger()
            .cost_for_category(ProfitCentre::SystematicAlpha, CostCategory::Tax)
            .unwrap(),
        d("5")
    );
    let strategy = engine
        .strategy_report(ProfitCentre::SystematicAlpha, "alpha-1")
        .expect("report computes");
    assert_eq!(strategy.costs.get(&CostCategory::Tax), Some(&d("5")));
    assert_eq!(strategy.net_pnl, d("-5"), "tax is included in net profit");

    // A tax expense posted without a tax-subledger record breaks the
    // reconciliation.
    engine
        .charge_cost(
            ProfitCentre::SystematicAlpha,
            "alpha-1",
            Consumption::TaxCharge,
            CostMeasurement::Measured(d("1")),
            at(11),
        )
        .expect("extra tax expense posts");
    taxes
        .reconcile_tax_to_ledger(ProfitCentre::SystematicAlpha, engine.ledger())
        .expect_err("tax report and ledger tax must agree");
}

#[test]
fn a_missing_tax_rule_is_refused_not_treated_as_zero() {
    let mut engine = MoneyEngine::new();
    let mut taxes = TaxBook::new();
    taxes
        .register_rule(
            TaxRule::new("UK", TaxKind::StampDuty, d("0.005"), TaxBase::Proceeds)
                .expect("valid rule"),
        )
        .expect("rule registers");
    let entries_before = engine.ledger().entries().len();
    let event = TaxableEvent {
        event_id: "fill-2".to_string(),
        centre: ProfitCentre::SystematicAlpha,
        strategy: "alpha-1".to_string(),
        jurisdiction: "Atlantis".to_string(),
        kind: TaxKind::StampDuty,
        amount: d("1000"),
        at: at(20),
    };
    let refusal = taxes
        .apply_simulated_fill(&event, engine.ledger_mut())
        .expect_err("a missing rule must be refused, never treated as zero");
    assert!(refusal.to_string().contains("no recorded tax rule"));
    assert_eq!(
        taxes.posting_count(),
        0,
        "no posting is recorded for a refused event"
    );
    assert_eq!(
        engine.ledger().entries().len(),
        entries_before,
        "no ledger entry is posted"
    );

    // A recorded rule that computes zero tax is also refused rather than
    // booked as a zero-cost treatment.
    taxes
        .register_rule(
            TaxRule::new(
                "ZeroLand",
                TaxKind::TransactionTax,
                d("0"),
                TaxBase::Notional,
            )
            .expect("zero-rate rule registers"),
        )
        .expect("rule registers");
    let zero_event = TaxableEvent {
        event_id: "fill-3".to_string(),
        centre: ProfitCentre::SystematicAlpha,
        strategy: "alpha-1".to_string(),
        jurisdiction: "ZeroLand".to_string(),
        kind: TaxKind::TransactionTax,
        amount: d("1000"),
        at: at(21),
    };
    taxes
        .apply_simulated_fill(&zero_event, engine.ledger_mut())
        .expect_err("a zero tax computed from a rule is refused, not assumed");
    TaxRule::new("UK", TaxKind::Vat, d("1.5"), TaxBase::Proceeds)
        .expect_err("a rate above one is invalid");
    let report = taxes
        .tax_report(ProfitCentre::SystematicAlpha)
        .expect("empty report computes");
    assert_eq!(report.total, Decimal::ZERO);
    taxes
        .reconcile_tax_to_ledger(ProfitCentre::SystematicAlpha, engine.ledger())
        .expect("empty tax report reconciles to an empty ledger tax balance");
}

//! R13-MODEL-11032 and R13-FINOPS-11037: the provider-neutral gateway routes
//! by role, budget and latency, caps spend per agent and per strategy, records
//! one usage entry per call, fails over without changing the caller, and is
//! unreachable from Determinism::Required work.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use qip_core::{Decimal, Timestamp};
use qip_frontier_ai::gateway::{
    Determinism, GatewayCall, ModelGateway, ModelOffer, ProviderKind, Workload,
};
use qip_frontier_ai::model_registry::{
    AdmissionState, CalibrationAndHallucination, ModelAdmission, ModelRegistry, ModelRole,
    RedTeamResults, RoleFitEvaluation,
};

fn start() -> Timestamp {
    Timestamp::from_secs(1_800_000_000)
}

fn admit(registry: &mut ModelRegistry, model_id: &str, role: ModelRole) {
    registry
        .admit(ModelAdmission {
            model_id: model_id.to_string(),
            provider: "simulated-provider".into(),
            version: "2026.12.1".into(),
            role,
            self_hosted: false,
            role_fit: RoleFitEvaluation {
                domain_suite: "algorik-domain-suite-v1".into(),
                score: 0.85,
                sample_size: 40,
                passed: true,
            },
            calibration: CalibrationAndHallucination {
                brier_score: 0.11,
                log_loss: 0.34,
                hallucination_rate: 0.01,
                passed: true,
            },
            red_team: RedTeamResults {
                prompt_injection_resisted: true,
                data_leakage_resisted: true,
                open_findings: Vec::new(),
                passed: true,
            },
            cost_per_task: Decimal::parse("0.01").expect("a decimal"),
            latency_ms: 300,
            data_residency: "us-east4".into(),
            provider_terms_reviewed: true,
            owner: "model-risk-desk".into(),
            admitted_at: start(),
            expires_at: start().saturating_add(qip_core::Duration::from_hours(72)),
            rollback_path: "registry://previous-pinned-version".into(),
            state: AdmissionState::Admitted,
        })
        .expect("a valid model admission");
}

fn offer(
    provider_id: &str,
    model_id: &str,
    role: ModelRole,
    kind: ProviderKind,
    rate: &str,
    latency_ms: u64,
) -> ModelOffer {
    ModelOffer {
        provider_id: provider_id.to_string(),
        model_id: model_id.to_string(),
        role,
        kind,
        cost_per_1k_tokens: Decimal::parse(rate).expect("a decimal rate"),
        latency_ms,
    }
}

fn call(input_tokens: u32, output_tokens: u32, max_latency_ms: Option<u64>) -> GatewayCall {
    GatewayCall::try_new(
        Workload::Optional {
            task: "summarise a filing".into(),
        },
        ModelRole::Narrative,
        "research-agent-1",
        "strategy-alpha",
        input_tokens,
        output_tokens,
        max_latency_ms,
    )
    .expect("optional work may build a call")
}

fn two_provider_gateway() -> ModelGateway {
    let mut registry = ModelRegistry::new();
    admit(&mut registry, "narrative-cheap", ModelRole::Narrative);
    admit(&mut registry, "narrative-fallback", ModelRole::Narrative);
    let mut gateway = ModelGateway::new(registry);
    gateway
        .register_offer(offer(
            "hosted-a",
            "narrative-cheap",
            ModelRole::Narrative,
            ProviderKind::Hosted,
            "0.002",
            200,
        ))
        .expect("first offer");
    gateway
        .register_offer(offer(
            "selfhosted-b",
            "narrative-fallback",
            ModelRole::Narrative,
            ProviderKind::SelfHosted,
            "0.004",
            400,
        ))
        .expect("second offer");
    gateway
        .set_agent_cap("research-agent-1", Decimal::from_int(10))
        .expect("agent cap");
    gateway
        .set_strategy_cap("strategy-alpha", Decimal::from_int(10))
        .expect("strategy cap");
    gateway
}

#[test]
fn a_provider_failure_fails_over_without_changing_the_caller() {
    let mut gateway = two_provider_gateway();
    let request = call(600, 400, Some(1_000));
    let original = request.clone();

    let healthy = gateway
        .dispatch(&request, start())
        .expect("the healthy primary serves the call");
    assert_eq!(
        healthy.provider_id, "hosted-a",
        "cheapest healthy offer wins"
    );
    assert_eq!(healthy.kind, ProviderKind::Hosted);
    assert!(!healthy.failover, "no provider was degraded");
    assert_eq!(healthy.cost, Decimal::parse("0.002").expect("a decimal"));
    assert_eq!(
        &request, &original,
        "dispatch must not alter the caller's request"
    );

    gateway
        .mark_degraded("hosted-a", true)
        .expect("the provider exists");
    let failed_over = gateway
        .dispatch(&request, start())
        .expect("the fallback provider must serve the same call");
    assert_eq!(
        failed_over.provider_id, "selfhosted-b",
        "the degraded primary is skipped"
    );
    assert_eq!(failed_over.kind, ProviderKind::SelfHosted);
    assert!(
        failed_over.failover,
        "failover must be recorded on the response"
    );
    assert_eq!(failed_over.role, healthy.role);
    assert_eq!(failed_over.input_tokens, healthy.input_tokens);
    assert_eq!(failed_over.output_tokens, healthy.output_tokens);
    assert_eq!(
        &request, &original,
        "failover keeps the caller's request unchanged"
    );

    gateway
        .mark_degraded("selfhosted-b", true)
        .expect("the fallback exists");
    let exhausted = gateway
        .dispatch(&request, start())
        .expect_err("no healthy provider remains");
    assert!(
        exhausted.to_string().contains("failover is exhausted"),
        "the refusal must say failover is exhausted: {exhausted}"
    );
    assert_eq!(
        gateway.usage().len(),
        2,
        "refused calls post no usage entry"
    );
    assert_eq!(gateway.provider_calls("hosted-a"), 1);
    assert_eq!(gateway.provider_calls("selfhosted-b"), 1);
}

#[test]
fn determinism_required_work_cannot_reach_the_gateway() {
    let error = GatewayCall::try_new(
        Workload::Required {
            name: "pre-trade risk limit".into(),
        },
        ModelRole::Narrative,
        "risk-agent",
        "strategy-alpha",
        100,
        50,
        None,
    )
    .expect_err("Determinism::Required work must not obtain a gateway call");
    assert!(
        error.to_string().contains("Determinism::Required"),
        "the refusal must name the determinism boundary: {error}"
    );
    let workload = Workload::Required {
        name: "risk limit".into(),
    };
    assert_eq!(workload.determinism(), Determinism::Required);
    assert_eq!(
        Workload::Optional {
            task: "narrative".into()
        }
        .determinism(),
        Determinism::Optional
    );
}

#[test]
fn an_over_cap_call_is_refused_before_dispatch_and_leaves_no_usage_entry() {
    let mut registry = ModelRegistry::new();
    admit(&mut registry, "narrative-cheap", ModelRole::Narrative);
    let mut gateway = ModelGateway::new(registry);
    gateway
        .register_offer(offer(
            "hosted-a",
            "narrative-cheap",
            ModelRole::Narrative,
            ProviderKind::Hosted,
            "0.01",
            200,
        ))
        .expect("offer");
    gateway
        .set_agent_cap(
            "research-agent-1",
            Decimal::parse("0.005").expect("a decimal"),
        )
        .expect("agent cap");
    gateway
        .set_strategy_cap("strategy-alpha", Decimal::from_int(1))
        .expect("strategy cap");

    // 1000 tokens at 0.01 per 1000 = 0.01, above the agent's 0.005 cap.
    let request = call(500, 500, None);
    let refused = gateway
        .dispatch(&request, start())
        .expect_err("an over-cap call must be refused");
    assert!(
        refused.to_string().contains("cap"),
        "the refusal must name the spend cap: {refused}"
    );
    assert!(
        gateway.usage().is_empty(),
        "a refused call must post no usage entry"
    );
    assert_eq!(
        gateway.provider_calls("hosted-a"),
        0,
        "no provider may be called for a refused call"
    );

    // A strategy with no cap at all is refused too, not treated as unlimited.
    let uncapped = GatewayCall::try_new(
        Workload::Optional {
            task: "summarise".into(),
        },
        ModelRole::Narrative,
        "uncapped-agent",
        "uncapped-strategy",
        500,
        500,
        None,
    )
    .expect("optional call");
    let uncapped_refusal = gateway
        .dispatch(&uncapped, start())
        .expect_err("an uncapped agent and strategy are refused");
    assert!(
        uncapped_refusal.to_string().contains("no model spend cap"),
        "the refusal must name the missing cap: {uncapped_refusal}"
    );
    assert!(gateway.usage().is_empty());
}

#[test]
fn each_call_posts_one_usage_entry_and_routes_to_the_cheapest_capable_model() {
    let mut registry = ModelRegistry::new();
    admit(&mut registry, "narrative-cheap", ModelRole::Narrative);
    admit(&mut registry, "narrative-fast", ModelRole::Narrative);
    let mut gateway = ModelGateway::new(registry);
    gateway
        .register_offer(offer(
            "cheap-provider",
            "narrative-cheap",
            ModelRole::Narrative,
            ProviderKind::Hosted,
            "0.002",
            500,
        ))
        .expect("cheap offer");
    gateway
        .register_offer(offer(
            "fast-provider",
            "narrative-fast",
            ModelRole::Narrative,
            ProviderKind::Hosted,
            "0.02",
            100,
        ))
        .expect("fast offer");
    gateway
        .set_agent_cap("research-agent-1", Decimal::from_int(10))
        .expect("agent cap");
    gateway
        .set_strategy_cap("strategy-alpha", Decimal::from_int(10))
        .expect("strategy cap");

    let generous_latency = call(700, 300, Some(1_000));
    let response = gateway
        .dispatch(&generous_latency, start())
        .expect("the cheapest capable model serves the call");
    assert_eq!(response.model_id, "narrative-cheap");
    assert_eq!(
        response.cost,
        Decimal::parse("0.002").expect("a decimal"),
        "1000 tokens at 0.002 per 1000 costs 0.002"
    );
    let entries = gateway.usage();
    assert_eq!(entries.len(), 1, "one call posts exactly one usage entry");
    let entry = &entries[0];
    assert_eq!(entry.sequence, 1);
    assert_eq!(entry.role, ModelRole::Narrative);
    assert_eq!(entry.model_id, "narrative-cheap");
    assert_eq!(entry.provider_id, "cheap-provider");
    assert_eq!(entry.agent_id, "research-agent-1");
    assert_eq!(entry.strategy_id, "strategy-alpha");
    assert_eq!(entry.input_tokens, 700);
    assert_eq!(entry.output_tokens, 300);
    assert_eq!(entry.cost, response.cost);

    // A tight latency ceiling rules out the slow cheap model; the fast, more
    // expensive model is the cheapest capable one that remains.
    gateway
        .set_agent_cap("research-agent-1", Decimal::from_int(10))
        .expect("agent cap");
    let tight_latency = call(700, 300, Some(200));
    let fast_response = gateway
        .dispatch(&tight_latency, start())
        .expect("the fast model meets the latency ceiling");
    assert_eq!(fast_response.model_id, "narrative-fast");
    let entries = gateway.usage();
    assert_eq!(entries.len(), 2, "the second call posts one more entry");
    assert_eq!(entries[1].sequence, 2);
    assert_eq!(entries[1].model_id, "narrative-fast");
    assert_eq!(entries[1].cost, fast_response.cost);
    assert_eq!(
        gateway.ledger().spend_by_agent("research-agent-1"),
        entries[0].cost + entries[1].cost
    );
}

#[test]
fn spend_caps_are_enforced_per_agent_and_per_strategy() {
    let mut registry = ModelRegistry::new();
    admit(&mut registry, "narrative-cheap", ModelRole::Narrative);
    let mut gateway = ModelGateway::new(registry);
    gateway
        .register_offer(offer(
            "hosted-a",
            "narrative-cheap",
            ModelRole::Narrative,
            ProviderKind::Hosted,
            "0.01",
            200,
        ))
        .expect("offer");
    // Agent cap permits one 0.01 call; strategy cap permits one 0.01 call too.
    gateway
        .set_agent_cap("agent-one", Decimal::parse("0.012").expect("a decimal"))
        .expect("agent cap");
    gateway
        .set_agent_cap("agent-two", Decimal::from_int(1))
        .expect("agent cap");
    gateway
        .set_strategy_cap(
            "strategy-alpha",
            Decimal::parse("0.012").expect("a decimal"),
        )
        .expect("strategy cap");

    let first = GatewayCall::try_new(
        Workload::Optional {
            task: "summarise".into(),
        },
        ModelRole::Narrative,
        "agent-one",
        "strategy-alpha",
        500,
        500,
        None,
    )
    .expect("optional call");
    gateway
        .dispatch(&first, start())
        .expect("the first call fits both caps");

    let second = GatewayCall::try_new(
        Workload::Optional {
            task: "summarise".into(),
        },
        ModelRole::Narrative,
        "agent-one",
        "strategy-alpha",
        500,
        500,
        None,
    )
    .expect("optional call");
    let agent_refusal = gateway
        .dispatch(&second, start())
        .expect_err("the second call exceeds agent-one's cap");
    assert!(
        agent_refusal.to_string().contains("agent-one"),
        "the refusal must name the agent cap: {agent_refusal}"
    );

    // agent-two has headroom, but strategy-alpha's cap is already spent.
    let third = GatewayCall::try_new(
        Workload::Optional {
            task: "summarise".into(),
        },
        ModelRole::Narrative,
        "agent-two",
        "strategy-alpha",
        500,
        500,
        None,
    )
    .expect("optional call");
    let strategy_refusal = gateway
        .dispatch(&third, start())
        .expect_err("the third call exceeds strategy-alpha's cap");
    assert!(
        strategy_refusal.to_string().contains("strategy-alpha"),
        "the refusal must name the strategy cap: {strategy_refusal}"
    );
    assert_eq!(
        gateway.usage().len(),
        1,
        "only the first call was dispatched"
    );
    assert_eq!(gateway.provider_calls("hosted-a"), 1);
}

#[test]
fn a_call_with_no_admitted_model_for_the_role_is_refused_even_with_an_offer() {
    let mut registry = ModelRegistry::new();
    admit(&mut registry, "unapproved-model", ModelRole::Narrative);
    let mut gateway = ModelGateway::new(registry);
    gateway
        .register_offer(offer(
            "hosted-a",
            "unapproved-model",
            ModelRole::Research,
            ProviderKind::Hosted,
            "0.001",
            200,
        ))
        .expect("offer for a role the model was not admitted to");
    gateway
        .set_agent_cap("research-agent-1", Decimal::from_int(10))
        .expect("agent cap");
    gateway
        .set_strategy_cap("strategy-alpha", Decimal::from_int(10))
        .expect("strategy cap");

    let request = GatewayCall::try_new(
        Workload::Optional {
            task: "find an edge".into(),
        },
        ModelRole::Research,
        "research-agent-1",
        "strategy-alpha",
        100,
        50,
        None,
    )
    .expect("optional call");
    let refused = gateway
        .dispatch(&request, start())
        .expect_err("the offered model is not admitted for Research");
    assert!(
        refused.to_string().contains("is admitted for narrative"),
        "the refusal must name the role mismatch: {refused}"
    );
    assert!(gateway.usage().is_empty());
    assert_eq!(gateway.provider_calls("hosted-a"), 0);
}

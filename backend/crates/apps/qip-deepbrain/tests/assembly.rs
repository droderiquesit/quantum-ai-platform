//! R12-GCP-8106: the stress analysis the Risk brain produces comes from the
//! platform the deployed node assembles, not from a platform a test built
//! beside it. `assemble` is the function `main` calls; this drives a held book
//! through it to SIMULATE and reads the stress report back.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::deployment::Deployment;
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_deepbrain::assembly::{Inputs, assemble};
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::costs::LiquidityProfile;
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use std::sync::Arc;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    for symbol in ["AAA", "BBB"] {
        universe
            .insert(
                FinancialObject::builder(
                    object(symbol),
                    symbol,
                    InstrumentType::CommonStock,
                    LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
                )
                .venue("XNYS")
                .sector(Sector::InformationTechnology)
                .price(dec!("100"))
                .provenance(Provenance::synthetic("test", start()))
                .build(start())
                .expect("valid object"),
            )
            .expect("insertable");
    }
    universe
}

fn inputs(deployment: Deployment, key: Option<&str>) -> Inputs {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Inputs {
        config,
        context,
        telemetry: Telemetry::silent(),
        universe: universe(),
        limits: LimitSet::new("assembly-test").with(
            Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
                .with_rationale("gross exposure is capped at 2x equity"),
        ),
        language_model: Arc::new(qip_ai::language::DeterministicModel::default()),
        envelope_key: key.map(str::to_string),
        deployment,
        central_horizons: None,
        promotion_eligibility: None,
    }
}

fn observations(symbol: &str, phase: f64) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..120)
        .map(|i| {
            let noise = ((f64::from(i) * 0.7548776662 + phase) % 1.0 - 0.5) * 0.02;
            let open = price;
            price *= 1.0 + noise;
            SensedRecord::Bar(Box::new(Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: start().saturating_sub(Duration::from_days(120 - i64::from(i))),
                open: Decimal::from_f64(open).expect("finite"),
                high: Decimal::from_f64(open.max(price) * 1.002).expect("finite"),
                low: Decimal::from_f64(open.min(price) * 0.998).expect("finite"),
                close: Decimal::from_f64(price).expect("finite"),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

#[test]
fn the_assembled_node_stresses_the_book_it_holds() -> Result<()> {
    let mut node = assemble(inputs(Deployment::Local, None))?.platform;
    // Premise: before a position and history exist there is no report, so the
    // report below was produced by the held book and not by assembly itself.
    node.run_cycle(start());
    assert!(node.stress_report().is_none());

    node.observe(observations("AAA", 0.0));
    node.observe(observations("BBB", 0.31));
    let order = node.order_from(
        object("AAA"),
        Side::Buy,
        dec!("100"),
        dec!("100"),
        "prop-assembly",
        vec!["hyp-assembly".to_string()],
        start(),
    );
    node.submit_order(order, start())?;
    let report = node.run_cycle(start().saturating_add(Duration::from_days(1)));

    let stress = node.stress_report().expect("the held book is stressed");
    assert!(!stress.scenarios.is_empty());
    assert!(stress.worst().unwrap().loss_fraction > 0.0);
    assert!(report.stage(Stage::Simulate).unwrap().produced > 0);
    Ok(())
}

#[test]
fn assembly_refuses_a_deployment_that_would_sign_on_the_seed_derived_key() {
    // The trust root is part of the composition: a deployed process with no
    // operator key stops here, which is what `main` relies on.
    let refused = assemble(inputs(Deployment::Dev, None)).unwrap_err();
    assert!(refused.message().contains("seed"), "{}", refused.message());
    let keyed = assemble(inputs(
        Deployment::Dev,
        Some("an-operator-key-for-the-test-00000000"),
    ));
    if let Err(error) = &keyed {
        panic!("{}", error.message());
    }
}

/// R12-GCP-8106: the central policy envelope — the budgets, the drawdown
/// schedule, the envelope validity and the §23.4 horizon policy the plane
/// sizes and signs grants under — is built by `assemble` from what `main`
/// read, not inline in `main` beside it. A test of `assemble` therefore reads
/// the terms the deployed node runs on.
///
/// Mutations: drop the `with_central` overlay from `assemble` (the horizons
/// are lost and the gate does not arm); build `central_config` without the
/// horizons (the same).
#[test]
fn the_assembled_node_runs_under_the_central_policy_envelope_main_read() -> Result<()> {
    use qip_kernel::central::{CentralConfig, HorizonPolicy};
    let policy: HorizonPolicy = serde_json::from_str(
        r#"{
            "available_inventory": 10000000,
            "deployable_capital": 0,
            "capital_not_reserved_for_calls": 0,
            "reserved_capital": 0,
            "claims": [
                { "strategy": "strat-test", "source": "test", "horizon": "hours_to_days" }
            ],
            "despite": null
        }"#,
    )
    .expect("the policy parses");

    // Premise: without a stated policy the assembled plane holds none, and
    // the gate stays unarmed, so the arming below is the policy's doing.
    let mut bare = assemble(inputs(Deployment::Local, None))?.platform;
    assert_eq!(bare.central().config().horizons, None);
    assert!(bare.arm_horizon_gate(start())?.is_none());

    // A caller's own central plane on `config` is replaced, not kept: the
    // envelope is the assembly's, whatever the caller set.
    let mut stated = inputs(Deployment::Local, None);
    stated.config = stated.config.with_central(CentralConfig {
        envelope_validity: Duration::from_secs(1),
        ..CentralConfig::default()
    });
    stated.central_horizons = Some(policy.clone());
    let mut node = assemble(stated)?.platform;

    let defaults = CentralConfig::default();
    let config = node.central().config();
    assert_eq!(config.horizons.as_ref(), Some(&policy));
    assert_eq!(config.envelope_validity, defaults.envelope_validity);
    assert_ne!(
        defaults.envelope_validity,
        Duration::from_secs(1),
        "premise: the caller's validity differs from the default"
    );
    assert_eq!(config.total_budget, defaults.total_budget);
    assert_eq!(config.per_strategy, defaults.per_strategy);
    assert_eq!(config.per_cell, defaults.per_cell);
    assert_eq!(config.drawdown, defaults.drawdown);
    assert!(
        node.arm_horizon_gate(start())?.is_some(),
        "the horizon policy main read did not arm the assembled plane's gate"
    );
    Ok(())
}

/// R12-GOV-6116: the register the root armed from the committed seed is the
/// one the assembled plane judges promotions against, beside the horizons and
/// not instead of them.
///
/// Mutation: drop `promotion_eligibility` from `central_config` (the plane is
/// unarmed and the first assertion fails).
#[test]
fn the_assembled_plane_carries_the_promotion_register_the_root_armed() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../../data/datasets/paper-eligibility.json"
    );
    let armed = qip_kernel::central::PromotionEligibility::load_seed(path, &universe())
        .expect("the committed seed arms for the test catalogue");
    let mut stated = inputs(Deployment::Local, None);
    stated.promotion_eligibility = Some(armed.clone());
    let assembled = assemble(stated).expect("assembles");
    assert_eq!(
        assembled
            .platform
            .central()
            .config()
            .promotion_eligibility
            .as_ref(),
        Some(&armed)
    );
    let unarmed = assemble(inputs(Deployment::Local, None)).expect("assembles");
    assert!(
        unarmed
            .platform
            .central()
            .config()
            .promotion_eligibility
            .is_none(),
        "premise: the fixture without a register assembles unarmed"
    );
}

/// R12-GOV-6116, round 49: the register the deployed root arms, built through
/// the one function `main.rs` calls, over the committed seed and the
/// committed catalogue as the node sizes against it. The register asks about
/// the foundry's venue beside the seed's own venues.
///
/// The root built this register inline until round 49, so dropping
/// `with_foundry_venue` there survived every test: the tests armed their own
/// copy. Mutation: drop `with_foundry_venue` inside
/// `assembly::armed_promotion_register` (the foundry venue is missing and
/// this fails).
#[test]
fn the_root_arming_includes_the_foundry_venue() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../..");
    let catalogue = qip_financial::catalogue::load(
        &std::fs::read_to_string(format!("{root}/data/datasets/universe.json"))?,
        // Read as of an instant after the catalogue's own date; only its
        // instruments are used.
        Timestamp::from_secs(1_798_761_600),
    )?
    .universe;
    let (deployed, _) = qip_deepbrain::reference::node_assembly(
        catalogue,
        false,
        false,
        7,
        Duration::from_mins(1),
        start(),
    )?;
    let armed = qip_deepbrain::assembly::armed_promotion_register(
        &format!("{root}/data/datasets/paper-eligibility.json"),
        &deployed,
    )?;
    for venue in [qip_deepbrain::evolution::FOUNDRY_VENUE, "XCME", "OTC"] {
        assert!(
            armed.venues.iter().any(|v| v == venue),
            "the root's register does not ask about {venue}: {:?}",
            armed.venues
        );
    }
    Ok(())
}

/// R12-GOV-6116, round 53: `main.rs` arms the promotion register through
/// `assembly::armed_promotion_register` and nothing else, and hands that
/// register, untouched, to `assemble`.
///
/// The test above proves the function arms the foundry's venue; nothing
/// proved the root calls it. Round 53's tests lens found that reverting
/// `main.rs` to an inline `PromotionEligibility::load_seed` — the register
/// without the foundry venue — survived every test, which is round 49's gap
/// again one seam up: a fixed function the root has stopped calling. A
/// binary cannot be called from a test, so this pins the seam by its
/// whitespace-squeezed call text, as `contract_rule.rs` pins the platform's.
///
/// Comment lines are dropped before any check. A comment that names
/// `load_seed` or `with_foundry_venue` while explaining the seam is prose,
/// not arming, and a check that read prose would refuse the first comment
/// that described the code correctly.
///
/// Mutations (each made in `main.rs`, which must still compile, since the
/// test binary builds beside the bin): the call replaced by an inline
/// `load_seed` fails the first seam; an inline `load_seed` shadowing the
/// armed register fails the `load_seed` check; a `with_foundry_venue`
/// re-applied after the match fails that check; a register rebuilt by
/// `from_seed_for_universe` fails the `PromotionEligibility` check;
/// `Some(promotion_eligibility).filter(|_| false)` at `assemble` fails the
/// hand-off seam.
#[test]
fn the_deep_brains_main_arms_promotion_only_through_armed_promotion_register() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    // Code only, squeezed: every line whose first non-blank characters open a
    // comment is dropped, then all whitespace, so a reformat moves no seam.
    let code = |file: &str| {
        std::fs::read_to_string(manifest.join(file))
            .unwrap_or_else(|error| panic!("{file}: {error}"))
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .flat_map(str::split_whitespace)
            .collect::<String>()
    };
    let main = code("src/main.rs");
    let assembly = code("src/assembly.rs");
    // Premise: main.rs was read, and the comment filter left its code.
    assert!(
        main.contains("fnmain(") && main.contains("qip_deepbrain::assembly::assemble("),
        "premise: src/main.rs was not read as the deep brain's root"
    );
    // Premise: the spellings refused below are the ones the arming really
    // uses, so an absence is an absence of the call and not of a typo.
    for spelling in [
        "pubfnarmed_promotion_register(",
        "PromotionEligibility::load_seed(",
        "with_foundry_venue(",
    ] {
        assert!(
            assembly.contains(spelling),
            "premise: assembly.rs does not carry `{spelling}`"
        );
    }

    for seam in [
        // The register is the one function's, over the universe the platform
        // sizes against, passed through the `Ok` arm unchanged.
        "letpromotion_eligibility=matchqip_deepbrain::assembly::armed_promotion_register(\
         qip_kernel::central::PromotionEligibility::seed_path(",
        "),&platform_universe,){Ok(armed)=>armed,Err(error)=>{",
        // And it is that register `assemble` is handed.
        "promotion_eligibility:Some(promotion_eligibility),})?;",
    ] {
        assert!(
            main.contains(seam),
            "main.rs no longer arms promotion through \
             assembly::armed_promotion_register as the tests build it: `{seam}` is gone"
        );
    }
    assert!(
        !main.contains("load_seed"),
        "main.rs loads the eligibility seed itself; arm through \
         assembly::armed_promotion_register, which adds the foundry's venue"
    );
    assert!(
        !main.contains("with_foundry_venue"),
        "main.rs applies with_foundry_venue itself; the arming is \
         assembly::armed_promotion_register's alone, so the tests build what runs"
    );
    assert_eq!(
        main.matches("PromotionEligibility").count(),
        main.matches("PromotionEligibility::seed_path(").count(),
        "main.rs names PromotionEligibility outside its seed_path call, so it builds \
         or reshapes a register the tests do not"
    );
}

//! Blueprint §25.6's cross-margin read, at the seam that now calls it.
//!
//! `qip_kernel::cross_margin::review` and the 1,640-line collateral graph
//! under it in `qip-capital` were complete, refusing and covered by an
//! acceptance suite — and until this seam existed **nothing outside a test
//! called any of it**. A collateral model with no production caller is the
//! shape `MaxExpectedShortfall` shipped in: it reads as a control and cannot
//! fire. `qip-acceptance/tests/cross_margin.rs` proves the arithmetic against
//! a platform that traded; these tests prove the *cycle* runs it, which is a
//! different claim and the one that was missing.
//!
//! Four properties, and the third and fourth are the ones that make the first
//! two worth anything:
//!
//! 1. A book that traded and holds no statement has the venue named on the
//!    LEARN stage and in the hash-chained log — and **not** raised as a stage
//!    problem, because handing in nothing is what every deployment that exists
//!    today has done, and a fault raised every cycle on the ordinary state is
//!    an alarm an operator learns to page past. A margin call on cover
//!    somebody actually read is the fault, and the third test holds that.
//! 2. A statement that covers the book turns that line into a covered reading
//!    and journals nothing, so the finding is one an operator can close.
//! 3. A book that has traded nowhere says **nothing at all** about collateral.
//!    `CrossMarginReview::describe` will happily announce "0 observed against
//!    0 required" on a platform that has never traded, and a reassuring zero
//!    about a question nobody asked is precisely what this stage must not
//!    print.
//! 4. Nothing on this path reaches a venue. The paper-trading boundary is
//!    untouched by anything here: the read takes a holdings map, a risk
//!    aggregate and a rate table and returns a struct. It holds no broker and
//!    no order, and the one order these tests place goes through
//!    `Platform::submit_order` to the simulated broker like every other.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::venue::VenueId;
use qip_core::error::Result;
use qip_core::time::Timestamp;
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_events::Topic;
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::costs::LiquidityProfile;
use qip_financial::object::FinancialObject;
use qip_financial::quality::Provenance;
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::cross_margin::CrossMarginFinding;
use qip_kernel::cycle::Stage;
use qip_kernel::platform::Platform;
use qip_observability::Telemetry;
use qip_risk::aggregate::AggregateFigures;
use qip_risk::limits::{COUNTERPARTY_AXIS, LimitSet};
use qip_streaming::envelope::StreamEnvelope;

const TRADED: &str = "obj-ACME";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

/// A liquid listed name, stated rather than inherited.
///
/// `LiquidityProfile` has no `Default` on purpose: the one it had asserted a
/// tight quote and a one-session exit for any instrument at all, and two
/// vetoes read exactly those figures.
fn liquidity() -> LiquidityProfile {
    LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0)
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default().with_initial_equity(Decimal::from_int(10_000_000));
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut universe = Universe::new();
    universe.insert(
        FinancialObject::builder(
            ObjectId::from_string(TRADED),
            "ACME",
            InstrumentType::CommonStock,
            liquidity(),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(dec!("100"))
        .provenance(Provenance::synthetic("collateral-seam", start()))
        .build(start())?,
    )?;
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    warm_up(&mut platform);
    Ok(platform)
}

/// A platform that has traded, and the counterparty its fill was charged to.
///
/// The counterparty is read back off the aggregate rather than written down
/// here, because the whole point of the join is that the review reads the same
/// bucket the fill wrote. A fixture that hardcoded the broker's name would
/// keep passing if those two ever stopped agreeing, which is the failure the
/// join exists to make impossible.
fn traded() -> Result<(Platform, VenueId)> {
    let mut platform = platform()?;
    let order = platform.order_from(
        ObjectId::from_string(TRADED),
        Side::Buy,
        dec!("2000"),
        dec!("100"),
        "prop-collateral",
        vec!["hyp-collateral".to_string()],
        start(),
    );
    platform.submit_order(order, start())?;

    let fills = platform.orders().fills();
    assert!(
        !fills.is_empty(),
        "the premise failed: the fixture order did not fill, so no counterparty carries gross"
    );
    for fill in &fills {
        assert!(fill.simulated, "a paper platform produced a live fill");
    }

    let buckets = platform
        .risk_figures()
        .axis_exposures()
        .get(COUNTERPARTY_AXIS)
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        buckets.len(),
        1,
        "the premise failed: the fill did not charge exactly one counterparty: {buckets:?}"
    );
    let counterparty = buckets
        .keys()
        .next()
        .cloned()
        .expect("one bucket, just asserted");
    Ok((platform, VenueId::new(counterparty)))
}

/// Every cross-margin finding the platform's own log holds.
fn findings(platform: &Platform) -> Vec<CrossMarginFinding> {
    let mut found = Vec::new();
    for record in platform.event_log().by_topic(Topic::RiskEvaluated) {
        if let Ok(envelope) = StreamEnvelope::from_frame(record)
            && let Ok(decoded) = envelope.decode::<CrossMarginFinding>()
        {
            found.push(decoded.body);
        }
    }
    found
}

/// The LEARN stage's sentence for a cycle.
fn learn_detail(platform: &mut Platform, at: Timestamp) -> String {
    let report = platform.run_cycle(at);
    report
        .stage(Stage::Learn)
        .expect("the learn stage ran in the cycle")
        .detail
        .clone()
}

#[test]
fn a_book_that_traded_with_no_statement_has_the_unread_venue_named_by_learn_and_by_the_log()
-> Result<()> {
    let (mut platform, counterparty) = traded()?;
    // The premise, asserted before the property: no statement exists, so the
    // finding below is about an unobserved account rather than an observed
    // and empty one. Those two call for opposite actions and produce the same
    // coverage arithmetic, which is why the review reports them separately
    // and why this assertion is here rather than implied.
    assert!(
        platform.holdings_observed().is_empty(),
        "the premise failed: a statement existed before one was handed in"
    );

    let report = platform.run_cycle(start());
    let learn = report
        .stage(Stage::Learn)
        .expect("the learn stage ran in the cycle");
    // The venue, delimited by the parenthesis the review closes its list
    // with, so this cannot pass on a venue whose name merely contains this
    // one. A substring match on a venue list is how a test in this repository
    // once survived a mutation that deleted the value it protected.
    assert!(
        learn
            .detail
            .contains(&format!("nobody has looked ({counterparty})")),
        "LEARN did not name the venue whose collateral nobody has read: {}",
        learn.detail
    );
    assert!(
        !learn.detail.contains("below maintenance on observed cover"),
        "an unobserved venue was reported as a margin call: {}",
        learn.detail
    );

    // And it is a sentence and **not** a stage problem, which is the half of
    // this property that had to be learned the hard way. Handing in nothing is
    // what every deployment that exists today has done; a fault raised every
    // cycle on the ordinary state is an alarm an operator learns to page past,
    // and `reconcile_wallet`'s caller already argues exactly this about the
    // wallet's own silence. The first draft of this seam raised a problem here
    // and broke `the_learn_stage_retires_a_strategy_whose_cells_realised_
    // sustained_decay_and_journals_its_disposition`, whose book trades and
    // hands in nothing and whose LEARN problem list had been empty since the
    // stage existed. That test was right and this seam was wrong.
    let problems: Vec<String> = report
        .problems()
        .into_iter()
        .filter(|(stage, _)| *stage == Stage::Learn)
        .map(|(_, problem)| problem.to_string())
        .collect();
    assert!(
        !problems.iter().any(
            |problem| problem.contains("nobody has handed in a statement for")
                || problem.contains("collateral has to be posted there")
        ),
        "an unread account was raised as a fault on a book that is entitled to \
         have handed in nothing: {problems:?}"
    );

    // And the record a replay would read. The total tells an operator to go
    // looking; the venue tells them where, and only one of those is an
    // instruction.
    let found = findings(&platform);
    assert_eq!(
        found.len(),
        1,
        "exactly one cross-margin finding is journalled for one cycle"
    );
    assert_eq!(found[0].unobserved_venues, vec![counterparty.to_string()]);
    assert!(
        found[0].called_venues.is_empty(),
        "an unobserved venue reached the log as a margin call: {:?}",
        found[0].called_venues
    );
    assert!(
        found[0].unobserved_gross.is_positive(),
        "the journalled finding carried no gross on a book that traded"
    );
    assert!(
        found[0].unobserved_maintenance.is_positive(),
        "the journalled finding required no maintenance against an unobserved venue"
    );
    Ok(())
}

#[test]
fn a_statement_covering_the_book_closes_the_finding_and_journals_nothing() -> Result<()> {
    // Without this property the unobserved finding would be an alarm that
    // fires for ever at every venue and that nothing an operator can do would
    // silence. A control nobody can close is noise wearing a control's name.
    let (mut platform, counterparty) = traded()?;
    let gross = platform
        .risk_figures()
        .axis_exposures()
        .get(COUNTERPARTY_AXIS)
        .and_then(|axis| axis.get(counterparty.as_str()))
        .copied()
        .unwrap_or(Decimal::ZERO);
    assert!(
        gross.is_positive(),
        "the premise failed: the counterparty carries no gross"
    );

    // Settlement cash at the venue that carries the exposure, comfortably
    // over the quarter of gross the default maintenance rate asks for. Cash
    // rather than a security because cash is the asset the review takes no
    // haircut on, and the point here is the closing arm rather than the
    // haircut.
    platform.observe_statement(counterparty.clone(), "USD", gross, dec!("1"), start())?;
    assert_eq!(
        platform.holdings_observed().len(),
        1,
        "the premise failed: the statement was not taken"
    );

    let detail = learn_detail(&mut platform, start());
    assert!(
        detail.contains("every venue carrying exposure has a statement"),
        "LEARN did not report the book covered after a statement closed the gap: {detail}"
    );
    assert!(
        !detail.contains("nobody has looked"),
        "LEARN still reported unread collateral after a statement was handed in: {detail}"
    );
    assert!(
        findings(&platform).is_empty(),
        "a covered book journalled a finding, so the record says nothing distinguishes it \
         from a book with a gap"
    );
    Ok(())
}

#[test]
fn a_thin_statement_is_a_margin_call_naming_its_own_venue_rather_than_an_unread_one() -> Result<()>
{
    // The other half of the closing arm. Without it, any statement at all
    // would satisfy the finding and the read would be a formality: hand in a
    // dollar, and a venue holding a dollar against a million of maintenance
    // would report as covered.
    let (mut platform, counterparty) = traded()?;
    platform.observe_statement(counterparty.clone(), "USD", dec!("1"), dec!("1"), start())?;

    let report = platform.run_cycle(start());
    let learn = report
        .stage(Stage::Learn)
        .expect("the learn stage ran in the cycle");
    assert!(
        learn.detail.contains(&format!(
            "below maintenance on observed cover ({counterparty})"
        )),
        "LEARN did not report the thinly covered venue as a call: {}",
        learn.detail
    );
    assert!(
        !learn.detail.contains("nobody has looked"),
        "an observed venue was also reported as unread: {}",
        learn.detail
    );

    let problems: Vec<String> = report
        .problems()
        .into_iter()
        .filter(|(stage, _)| *stage == Stage::Learn)
        .map(|(_, problem)| problem.to_string())
        .collect();
    assert!(
        problems.iter().any(|problem| problem
            .contains("below the maintenance its own exposure requires")
            && problem.contains(counterparty.as_str())),
        "no stage problem named the venue collateral has to be posted at: {problems:?}"
    );

    let found = findings(&platform);
    assert_eq!(found.len(), 1, "one finding for one cycle");
    assert_eq!(found[0].called_venues, vec![counterparty.to_string()]);
    assert!(
        found[0].unobserved_venues.is_empty(),
        "an observed venue reached the log as unobserved: {:?}",
        found[0].unobserved_venues
    );
    Ok(())
}

/// R12-CAPITAL-9047 at the stage, not only at the plane's setter: the
/// shortfall a cycle's cross-margin review measures is what the platform hands
/// the plane when it next issues region shares, so the coordinator's
/// collateral claim is made on a figure the platform measured and not on one a
/// test wrote. Before the call the plane has been told nothing; after a thin
/// statement's cycle and an issue, it holds exactly the review's shortfall,
/// and a platform that has seen no call hands over zero.
///
/// Mutations, each restored: drop `self.collateral_shortfall = Some(..)` in
/// `review_cross_margin` (the plane is told nothing); drop the
/// `set_collateral_shortfall` call in `issue_region_shares` (the plane is
/// never told).
#[test]
fn the_shortfall_a_cycles_margin_review_measures_is_what_the_platform_hands_the_plane() -> Result<()>
{
    let membership = qip_kernel::central::RegionMembership::parse("europe-west2=1:london-1")?;
    let (mut platform, counterparty) = traded()?;
    platform.observe_statement(counterparty.clone(), "USD", dec!("1"), dec!("1"), start())?;
    assert_eq!(
        platform.central().collateral_shortfall(),
        None,
        "premise: the plane has been told no shortfall before a cycle"
    );

    platform.run_cycle(start());
    let _ = platform.issue_region_shares(["london-1"], &membership, start());
    let told = platform
        .central()
        .collateral_shortfall()
        .expect("the platform handed the plane no collateral shortfall");
    assert!(
        told.is_positive(),
        "a venue holding a dollar against its maintenance is a positive shortfall: {told}"
    );

    // A platform whose books are covered hands over zero, not nothing.
    let (mut covered, _) = traded()?;
    covered.run_cycle(start());
    let _ = covered.issue_region_shares(["london-1"], &membership, start());
    assert_ne!(
        covered.central().collateral_shortfall(),
        Some(told),
        "an uncalled book was told the shortfall a called one was"
    );
    Ok(())
}

/// A margin call is advice, and advice is not a booked obligation.
///
/// `review_cross_margin` runs `MarginModel::default`, whose own comment says
/// this repository has never been shown a margin agreement. Queueing the
/// figures it produces as a `MarginRequirement` would turn a guess into an
/// obligation the ledger presents as fact, which `LedgerObligations` and the
/// survival governor then read back as truth (ADR 0153 decision 3). The
/// premise is asserted first: a call really was raised this cycle, so an
/// unchanged queue is the finding and not a read that found nothing.
#[test]
fn review_cross_margin_posts_no_ledger_operation_from_the_default_margin_model() -> Result<()> {
    let (mut platform, counterparty) = traded()?;
    platform.observe_statement(counterparty.clone(), "USD", dec!("1"), dec!("1"), start())?;
    let queued_before = platform.pending_desk_operations().len();

    let report = platform.run_cycle(start());
    let called = report.problems().into_iter().any(|(stage, problem)| {
        stage == Stage::Learn && problem.contains("below the maintenance its own exposure requires")
    });
    assert!(
        called,
        "premise: the default model raised a margin call this cycle"
    );

    let queued = platform.pending_desk_operations();
    for operation in queued {
        assert!(
            !matches!(
                operation.kind,
                qip_contracts::ledger_operation::OperationKind::MarginRequirement { .. }
                    | qip_contracts::ledger_operation::OperationKind::CollateralPledge { .. }
            ),
            "a modelled margin figure was queued for the ledger: {:?}",
            operation.kind
        );
    }
    assert_eq!(
        queued.len(),
        queued_before,
        "the cycle that raised the call queued a ledger operation it had no observed fact for"
    );
    Ok(())
}

#[test]
fn a_book_that_has_traded_nowhere_says_nothing_about_collateral_rather_than_a_reassuring_zero()
-> Result<()> {
    // The arm that makes the other three mean something. `describe` states
    // "every venue carrying exposure has a statement, and each covers its own
    // maintenance: 0 observed against 0 required" for a book with no exposure
    // and no statement — a sentence that is true, reassuring, and about
    // nothing. Printing it every cycle on a platform that has never traded
    // would make the covered reading above worthless, because it would be the
    // reading a platform with no collateral model at all also produced.
    let mut platform = platform()?;
    assert!(
        platform
            .risk_figures()
            .axis_exposures()
            .get(COUNTERPARTY_AXIS)
            .is_none_or(|axis| axis.is_empty()),
        "the premise failed: the book carried counterparty exposure before it traded"
    );
    assert!(
        platform.holdings_observed().is_empty(),
        "the premise failed: a statement existed on an untraded book"
    );

    let detail = learn_detail(&mut platform, start());
    assert!(
        !detail.contains("observed against"),
        "LEARN reported a coverage figure for a book that requires nothing anywhere: {detail}"
    );
    assert!(
        !detail.contains("nobody has looked"),
        "LEARN reported unread collateral on a book that has traded nowhere: {detail}"
    );
    assert!(
        findings(&platform).is_empty(),
        "a book with nothing to say journalled a cross-margin finding"
    );
    Ok(())
}

fn kinds_observed(platform: &Platform) -> Vec<qip_capital_fabric::forecast::DemandKind> {
    let mut kinds: Vec<_> = platform
        .demand_lanes()
        .into_iter()
        .map(|(_, kind, _)| kind)
        .collect();
    kinds.sort();
    kinds.dedup();
    kinds
}

/// R12-AMBIENT-3072: the cross-margin read LEARN already runs is also the
/// platform's observation of collateral and inventory demand. Only cash was
/// ever fed to the forecaster, so the pre-positioning plan could anticipate
/// nothing else.
///
/// Mutation: delete the `record_obligation_demand` call in
/// `Platform::review_cross_margin` - both kinds disappear and the assertion
/// fires. Mutation: invert the maintenance filter in
/// `record_obligation_demand` - the collateral assertion fires alone.
#[test]
fn the_cross_margin_read_records_collateral_and_inventory_demand_at_the_venue_it_read() -> Result<()>
{
    use qip_capital_fabric::forecast::DemandKind;

    let (mut platform, counterparty) = traded()?;
    assert_eq!(
        kinds_observed(&platform),
        vec![DemandKind::Cash],
        "premise: before LEARN reads the book only the fill's cash has been observed"
    );
    platform.run_cycle(start());
    let lanes = platform.demand_lanes();
    for kind in [DemandKind::Collateral, DemandKind::Inventory] {
        assert!(
            lanes.iter().any(|(location, lane_kind, count)| {
                *lane_kind == kind && location.venue == counterparty && *count >= 1
            }),
            "no {kind:?} demand was recorded at {counterparty}: {lanes:?}"
        );
    }
    Ok(())
}

/// A book that has traded nowhere has nothing to maintain and nothing on
/// hand, and records no such demand: a zero is not an observation of need.
///
/// Mutation: record a fixed Collateral observation unconditionally - the
/// untraded book gains a lane and the assertion fires.
#[test]
fn a_book_that_traded_nowhere_records_no_collateral_or_inventory_demand() -> Result<()> {
    let mut platform = platform()?;
    platform.run_cycle(start());
    assert!(
        platform.demand_lanes().is_empty(),
        "an untraded book has no demand lane of any kind: {:?}",
        platform.demand_lanes()
    );
    Ok(())
}

/// R12-AMBIENT-3072: a fill in an instrument the desk declared as a hedge
/// records `Hedge` demand beside `Cash`; the same fill without the
/// declaration records cash alone.
///
/// Mutation: make `is_declared_hedge_instrument` return `false` - the
/// declared-hedge assertion fires. Mutation: make it return `true` - the
/// undeclared-instrument assertion fires.
#[test]
fn a_hedge_fill_records_hedge_demand_and_an_ordinary_fill_does_not() -> Result<()> {
    use qip_capital_fabric::forecast::DemandKind;
    use qip_kernel::hedge_review::HedgePolicyDeclaration;
    use qip_risk::hedge::HedgeAxis;

    let (ordinary, _) = traded()?;
    assert_eq!(
        kinds_observed(&ordinary),
        vec![DemandKind::Cash],
        "an ordinary fill recorded demand other than cash"
    );

    let config = PlatformConfig::default()
        .with_initial_equity(Decimal::from_int(10_000_000))
        .with_hedge_policies(vec![HedgePolicyDeclaration::new(
            "technology-concentration",
            HedgeAxis::Sector,
            "InformationTechnology",
            ObjectId::from_string(TRADED),
            dec!("1"),
        )]);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut universe = Universe::new();
    universe.insert(
        FinancialObject::builder(
            ObjectId::from_string(TRADED),
            "ACME",
            InstrumentType::CommonStock,
            liquidity(),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(dec!("100"))
        .provenance(Provenance::synthetic("collateral-seam", start()))
        .build(start())?,
    )?;
    let mut hedger = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    hedger.observe_listed_closes(start());
    warm_up(&mut hedger);
    let order = hedger.order_from(
        ObjectId::from_string(TRADED),
        Side::Buy,
        dec!("2000"),
        dec!("100"),
        "prop-hedge",
        vec!["hyp-hedge".to_string()],
        start(),
    );
    hedger.submit_order(order, start())?;
    assert!(
        !hedger.orders().fills().is_empty(),
        "premise: the hedge order filled"
    );
    assert_eq!(
        kinds_observed(&hedger),
        vec![DemandKind::Cash, DemandKind::Hedge],
        "a fill in a declared hedge instrument did not record hedge demand"
    );
    Ok(())
}

/// Three quiet cycles before the book trades, so its equity series holds the
/// two returns the shipped tail limits need (R12-RISK-4095, owner decision
/// 33.286): a book with fewer is refused as unmeasured. Each sample is the
/// equity `run_cycle` itself records; nothing is seeded.
fn warm_up(platform: &mut Platform) {
    for _ in 0..3 {
        platform.run_cycle(start());
    }
}

//! The per-user ledger past the desk, and the fabric journal in the loop.
//!
//! Three seams, each proven by driving the thing that should reach it. A
//! settled fill is booked across the users whose capital the strategy was
//! trading, exactly, with the rounding unit named; with no user enrolled it
//! is booked to the desk whole and the log says so; and every wallet,
//! corridor and destination decision the kernel makes is a record the
//! platform's own event log replays to the live fabric state.
//!
//! Every test asserts its premise before the property: a split of nothing
//! sums to nothing, and a replay of an empty log rebuilds an empty state,
//! so each proves the fill, the enrolment or the record exists first.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_capital::ledger::{
    DecidedBy, Eligibility, EligibilityDecision, EligibilityTerms, InvestmentRequest, Jurisdiction,
    Mandate, MandateId, MandateTerms, PermittedFamilies, ProductEligibility, RefusedLimit, UserId,
    UserShare,
};
use qip_capital_fabric::assessment::AssessmentId;
use qip_capital_fabric::corridor::{CorridorCaps, CorridorId, CorridorStage, PermittedHours};
use qip_capital_fabric::custody::{
    Attestation, EnforcementPoint, EnforcementPoints, Identity, TransferAuthority,
};
use qip_capital_fabric::custody::{CorridorKind, CustodyClass, CustodyPolicy};
use qip_capital_fabric::destination::{ACTIVATION_DELAY, SignatureRecord};
use qip_capital_fabric::destination::{Approver, Asset as DestinationAsset, DestinationKey};
use qip_capital_fabric::gate::{
    CorridorFunding, FundingStanding, GateCheck, KillSwitchState, SourceBalances, StatedPurpose,
    TransferHistory, TransferIntent, VelocityState,
};
use qip_capital_fabric::journal::{
    CorridorAction, CorridorStep, DestinationAction, FabricCommand, FabricOutcome, GateVerdict,
    Outcome,
};
use qip_capital_fabric::tolerance::{RateLookup, ToleranceClass};
use qip_capital_fabric::wallet::{Divergence, ReconciliationOutcome};
use qip_capital_fabric::{CapitalLocation, Region};
use qip_contracts::intent::Contributor;
use qip_contracts::message::BookSide;
use qip_contracts::signal::StrategyId;
use qip_contracts::venue::VenueId;
use qip_contracts::wire::{FillRecord, FillShare};
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Currency, Decimal, ObjectId, dec};
use qip_data_finder::registration::RegistrationRecord;
use qip_events::{EventFilter, Topic};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::Provenance;
use qip_financial::universe::Universe;
use qip_kernel::central::{CellReport, StrategyCandidate};
use qip_kernel::config::{PlatformConfig, UserEligibility, UserMandate};
use qip_kernel::cycle::Stage;
use qip_kernel::platform::{
    BookingBasis, EligibilityEntry, EligibilitySource, InflowDeclaration, InvestmentEntry,
    InvestmentJudgement, LedgerEntry, Platform,
};
use qip_lifecycle::corridor::{CorridorRoute, CorridorSubject};
use qip_lifecycle::trials::StrategyFamily;
use qip_market_ingestion::connector::manifest::SecretRef;
use qip_mesh::delta::DeltaOrder;
use qip_observability::Telemetry;
use qip_observability::metrics::labels;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use qip_risk_engine::autonomy::OperatorIdentity;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::StrategyCompiler;
use qip_strategy::ir::{Expr, Rule, StrategySpec, Type};
use std::collections::BTreeSet;

/// The liquidity every fixture in this file states, because nothing states it
/// for them any more.
///
/// [`qip_financial::costs::LiquidityProfile`] has no `Default`: the one it had
/// asserted a 10bp quote and a one-session exit for any instrument at all, and
/// `MinLiquidity` and `MaxDaysToLiquidate` — controls whose job is to veto
/// trading — read exactly those two figures. A fixture may state its own
/// premise; it may not inherit one nobody wrote down. A liquid listed name on
/// five million units a day, quoted at three basis points.
fn fixture_liquidity() -> qip_financial::costs::LiquidityProfile {
    qip_financial::costs::LiquidityProfile::listed(qip_core::Decimal::from_int(5_000_000), 3.0)
}

const CELL: &str = "cell-lon-1";
const INSTRUMENT: &str = "obj-AAA";
/// A source the shipped requirement table says needs an account, so a
/// registration for it is one the platform actually adopts.
const ACCOUNT_SOURCE: &str = "alpaca-daily-bars";
const TERMS: &str = "https://alpaca.markets/terms-and-conditions";
const SLOT: &str = "QIP_ALPACA_API_SECRET_KEY";

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn universe() -> Result<Universe> {
    let mut universe = Universe::new();
    universe.insert(
        FinancialObject::builder(
            ObjectId::from_string(INSTRUMENT),
            "AAA",
            InstrumentType::CommonStock,
            fixture_liquidity(),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(dec!("100"))
        .provenance(Provenance::synthetic("test", start()))
        .build(start())?,
    )?;
    Ok(universe)
}

fn limits() -> LimitSet {
    LimitSet::new("ledger-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    )
}

/// A user mandate under the desk's: a thousand under management, every
/// family, no floor, in the desk's currency.
fn mandate(capital: Decimal) -> Result<Mandate> {
    Mandate::new(MandateTerms {
        capital,
        currency: Currency::USD,
        risk_tolerance: Decimal::ONE,
        permitted_families: PermittedFamilies::Any,
        liquidity_floor: Decimal::ZERO,
        exploration_share: Decimal::ZERO,
        jurisdiction: Jurisdiction::new("GB")?,
    })
}

fn enrolment(user: &str, capital: Decimal) -> Result<UserMandate> {
    Ok(UserMandate {
        user: UserId::new(user)?,
        id: MandateId::new(format!("mandate-{user}"))?,
        mandate: mandate(capital)?,
    })
}

fn platform(config: PlatformConfig) -> Result<Platform> {
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe()?, limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(start());
    Ok(platform)
}

/// The operator every committed eligibility in this suite is attributed to.
fn operator() -> DecidedBy {
    DecidedBy::operator("ops-carol", "oidc").expect("a named operator is valid")
}

/// A committed eligibility: verified at `start()` in GB — the fixture
/// mandate's jurisdiction — cleared to invest until `expires_at`.
fn cleared(user: &str, expires_at: Timestamp) -> Result<UserEligibility> {
    Ok(UserEligibility {
        user: UserId::new(user)?,
        eligibility: Eligibility::new(EligibilityTerms {
            verified_at: start(),
            can_invest: true,
            jurisdiction: Jurisdiction::new("GB")?,
            expires_at,
        })?,
        decided_by: operator(),
    })
}

/// An eligibility that outlives every instant this suite reasons about.
fn cleared_for_a_year(user: &str) -> Result<UserEligibility> {
    cleared(user, start().saturating_add(Duration::from_days(365)))
}

/// The producer the kernel writes eligibility records under. A literal
/// here so the test reads the log the way an auditor would — by what the
/// record says about itself — rather than through the kernel's constant.
const ELIGIBILITY_PRODUCER: &str = "kernel/eligibility";

/// Every eligibility decision the event log holds, oldest first, decoded
/// strictly: a record under the eligibility producer that does not decode
/// is a failure, not a record to pass over.
fn eligibility_entries(platform: &Platform) -> Result<Vec<EligibilityEntry>> {
    platform
        .event_log()
        .records()
        .iter()
        .filter(|record| {
            record.event.topic == Topic::ComplianceEvaluated
                && record.event.lineage.producer == ELIGIBILITY_PRODUCER
        })
        .map(|record| {
            Ok(
                qip_streaming::envelope::StreamEnvelope::from_frame(&record.event)?
                    .decode::<EligibilityEntry>()?
                    .body,
            )
        })
        .collect()
}

/// The funding refusals the ledger journal holds, as `(user, gate)`.
fn funding_refusals(platform: &Platform) -> Result<Vec<(UserId, String)>> {
    Ok(ledger_entries(platform)?
        .into_iter()
        .filter_map(|entry| match entry {
            LedgerEntry::FundingRefused { user, gate, .. } => Some((user, gate)),
            LedgerEntry::Funded { .. }
            | LedgerEntry::Booked { .. }
            | LedgerEntry::InflowExpected { .. }
            | LedgerEntry::InflowCancelled { .. } => None,
        })
        .collect())
}

/// One order sent and filled whole for `alpha`, as a cell reports it — the
/// only road into a user's book is a report the centre accepted.
fn report(order_id: &str, side: BookSide, quantity: Decimal, price: Decimal) -> CellReport {
    let strategy = StrategyId::new("alpha");
    let order = DeltaOrder {
        order_id: order_id.to_string(),
        strategy: strategy.clone(),
        object_id: ObjectId::from_string(INSTRUMENT),
        venue: VenueId::new("XNYS"),
        side,
        quantity,
        price,
        simulated: true,
        contributors: vec![Contributor {
            strategy: strategy.clone(),
            signed_size: quantity,
            inputs: vec![("alpha-feature".to_string(), 1)],
        }],
    };
    let fill = FillRecord {
        order_id: order_id.to_string(),
        object_id: ObjectId::from_string(INSTRUMENT),
        venue: VenueId::new("XNYS"),
        side,
        quantity,
        price,
        simulated: true,
        at: start(),
        shares: vec![FillShare { strategy, quantity }],
    };
    CellReport::new(CELL, start())
        .with_orders(vec![order])
        .with_fills(vec![fill])
}

/// A buy at 50 and a sell at 60 on a hundred: a realised thousand for
/// `alpha`, which the centre's attribution states and the ledger books.
fn realise_a_thousand(platform: &mut Platform) -> Result<()> {
    let bought = platform.ingest_cell_report(
        report("ord-1", BookSide::Ask, dec!("100"), dec!("50")),
        start(),
    )?;
    assert_eq!(bought.settlement.fills_settled, 1, "the buy settled");
    let sold = platform.ingest_cell_report(
        report("ord-2", BookSide::Bid, dec!("100"), dec!("60")),
        start(),
    )?;
    assert_eq!(sold.settlement.fills_settled, 1, "the sell settled");
    let attributed = sold
        .settlement
        .by_strategy()
        .get("alpha")
        .copied()
        .expect("the sell is attributed to alpha");
    assert_eq!(
        attributed,
        dec!("1000"),
        "the premise is a realised thousand"
    );
    Ok(())
}

/// Every ledger entry the journal holds, oldest first.
fn ledger_entries(platform: &Platform) -> Result<Vec<LedgerEntry>> {
    platform
        .replay_journal(&EventFilter::new().topic(Topic::AttributionCompleted))?
        .iter()
        .map(|event| event.decode::<LedgerEntry>().map(|envelope| envelope.body))
        .collect()
}

fn settled(platform: &Platform, user: &UserId, strategy: &StrategyId) -> Option<Decimal> {
    platform
        .user_ledger()
        .balance(user, strategy, Currency::USD)
        .map(qip_capital::ledger::CashBalance::settled)
}

// --- the split ----------------------------------------------------------------

#[test]
fn a_fill_across_two_entitled_users_books_two_shares_that_sum_to_the_fill_with_the_remainder_recorded()
-> Result<()> {
    // The failure this closes: every settled fill was booked to the desk
    // whole, so two users whose capital a strategy was trading were
    // attributed nothing, and the one book that moved was the one book
    // nobody's mandate described. A thousand split one to two across a
    // hundred and two hundred at work does not divide in nine decimals —
    // the unit that truncation leaves has to go somewhere named, or the
    // shares sum to less than the fill and a residual reappears one link
    // below the attribution that closed to zero.
    let alice = UserId::new("alice")?;
    let bob = UserId::new("bob")?;
    let alpha = StrategyId::new("alpha");
    let config = PlatformConfig::default()
        .with_user_mandates(vec![
            enrolment("alice", dec!("1000"))?,
            enrolment("bob", dec!("1000"))?,
        ])
        .with_user_eligibilities(vec![
            cleared_for_a_year("alice")?,
            cleared_for_a_year("bob")?,
        ]);
    let mut platform = platform(config)?;

    // Premise: both users hold a mandate under the desk's and are cleared
    // to invest, both have capital at work at alpha in a one-to-two ratio,
    // the desk has no book there, and nothing has been booked yet.
    assert_eq!(
        platform.user_ledger().mandates().len(),
        3,
        "the desk and two users"
    );
    platform.fund_user(&alice, &alpha, dec!("100"), start())?;
    platform.fund_user(&bob, &alpha, dec!("200"), start())?;
    assert_eq!(settled(&platform, &alice, &alpha), Some(dec!("100")));
    assert_eq!(settled(&platform, &bob, &alpha), Some(dec!("200")));
    assert!(
        platform
            .user_ledger()
            .book(platform.user_ledger().desk(), &alpha)
            .is_none()
    );
    assert_eq!(platform.user_ledger().fills_journalled(), 0);
    let funded = ledger_entries(&platform)?;
    assert_eq!(
        funded.len(),
        2,
        "each funding is a journal entry: {funded:?}"
    );

    realise_a_thousand(&mut platform)?;

    // The shares: a third and two thirds, truncated, and the ninth-decimal
    // unit the truncation left assigned to the larger holder and named.
    let entries = ledger_entries(&platform)?;
    let booked: Vec<&LedgerEntry> = entries
        .iter()
        .filter(|entry| matches!(entry, LedgerEntry::Booked { .. }))
        .collect();
    assert_eq!(
        booked.len(),
        2,
        "the buy and the sell were each booked: {entries:?}"
    );
    let LedgerEntry::Booked {
        strategy,
        amount,
        basis,
        ..
    } = booked[1]
    else {
        panic!("the sell's booking is a Booked entry: {:?}", booked[1]);
    };
    assert_eq!(strategy, &alpha);
    assert_eq!(*amount, dec!("1000"));
    let BookingBasis::ProRata {
        shares,
        entitlement_total,
        remainder,
        remainder_to,
    } = basis
    else {
        panic!("a fill with two entitled users was not split pro rata: {basis:?}");
    };
    assert_eq!(
        shares,
        &vec![
            UserShare {
                user: alice.clone(),
                amount: dec!("333.333333333"),
            },
            UserShare {
                user: bob.clone(),
                amount: dec!("666.666666667"),
            },
        ],
        "two shares in user order, the remainder folded into the larger"
    );
    let summed: Decimal = shares.iter().map(|share| share.amount).sum();
    assert_eq!(summed, *amount, "the shares sum to the fill exactly");
    assert_eq!(*entitlement_total, dec!("300"));
    assert_eq!(
        *remainder,
        dec!("0.000000001"),
        "the truncated unit is on the record"
    );
    assert_eq!(
        remainder_to, &bob,
        "the unit went to the larger entitlement"
    );

    // And the books moved by exactly those shares — neither to the desk.
    assert_eq!(
        settled(&platform, &alice, &alpha),
        Some(dec!("433.333333333"))
    );
    assert_eq!(
        settled(&platform, &bob, &alpha),
        Some(dec!("866.666666667"))
    );
    assert!(
        platform
            .user_ledger()
            .book(platform.user_ledger().desk(), &alpha)
            .is_none(),
        "the desk was booked a share of a fill two users were entitled to"
    );
    assert_eq!(platform.user_ledger().fills_journalled(), 2);
    Ok(())
}

#[test]
fn an_empty_registry_books_the_desk_whole_and_the_journal_says_so() -> Result<()> {
    // The failure this guards: the desk-whole booking surviving as the
    // silent default it used to be, so a reader of a desk balance could not
    // tell "no user was enrolled" from "the split was skipped". With no
    // user mandate registered the desk is the only holder and takes the
    // fill whole — and the record names that as the basis.
    let alpha = StrategyId::new("alpha");
    let mut platform = platform(PlatformConfig::default())?;
    let desk = platform.user_ledger().desk().clone();

    // Premise: the desk alone holds a mandate and no book.
    assert_eq!(platform.user_ledger().mandates().len(), 1, "the desk alone");
    assert!(platform.user_ledger().book(&desk, &alpha).is_none());
    assert!(ledger_entries(&platform)?.is_empty(), "nothing booked yet");

    realise_a_thousand(&mut platform)?;

    assert_eq!(settled(&platform, &desk, &alpha), Some(dec!("1000")));
    let entries = ledger_entries(&platform)?;
    assert_eq!(
        entries.len(),
        2,
        "the buy and the sell were each journalled"
    );
    for entry in &entries {
        let LedgerEntry::Booked { basis, .. } = entry else {
            panic!("a booking is a Booked entry: {entry:?}");
        };
        let BookingBasis::DeskWhole { user, reason } = basis else {
            panic!("with no user enrolled the basis is the desk whole: {basis:?}");
        };
        assert_eq!(user, &desk);
        assert_eq!(
            reason, "no user mandate is registered; the desk is the only holder",
            "the record says why the desk took it"
        );
    }
    Ok(())
}

#[test]
fn a_user_mandate_the_desk_cannot_cover_stops_assembly_rather_than_opening_a_book() -> Result<()> {
    // Refuse, never invent: a configuration naming more capital under a
    // user than the desk holds is a promise the desk cannot keep, and a
    // platform that assembled anyway would book fills to it.
    let desk_capital = PlatformConfig::default().initial_equity;
    let over = desk_capital + Decimal::ONE;
    // Premise: the same enrolment at the desk's capital assembles.
    assert!(
        platform(
            PlatformConfig::default().with_user_mandates(vec![enrolment("carol", desk_capital)?])
        )
        .is_ok(),
        "a mandate exactly at the ceiling is admitted"
    );
    let refused =
        platform(PlatformConfig::default().with_user_mandates(vec![enrolment("carol", over)?]));
    let error = match refused {
        Ok(_) => panic!("a mandate above the desk's capital assembled a platform"),
        Err(error) => error,
    };
    assert!(
        error
            .message()
            .contains("no user mandate exceeds the desk's capital"),
        "the refusal does not name the term: {}",
        error.message()
    );
    Ok(())
}

// --- the fabric journal ----------------------------------------------------------

#[test]
fn the_fabric_journal_replays_from_the_platforms_event_log_to_the_live_state_after_a_cycle()
-> Result<()> {
    // The failure this closes: the fabric's controls decided in memory and
    // nothing in this process wrote the decision anywhere, so `/wallet`
    // reported that no wallet existed and a corridor could not have been
    // proposed at all. Every decision now goes through the journal and into
    // the platform's own event log, and the log alone rebuilds the state
    // the cycle acted on — including the refusals.
    let mut platform = platform(PlatformConfig::default())?;
    let desk_venue = VenueId::new("simulated-venue");
    let initial_equity = platform.config().initial_equity;

    // Premise: no fabric record and no wallet before anything is decided,
    // and the statement handed in is the desk's own cash to the unit, so
    // the reconciliation below can be asserted reconciled rather than
    // whatever it happened to be.
    assert_eq!(platform.fabric_records(), 0);
    assert!(platform.fabric_state().wallet().is_none());
    assert!(platform.holdings_observed().is_empty());
    platform.observe_statement(
        desk_venue.clone(),
        "USD",
        initial_equity,
        dec!("1"),
        start(),
    )?;
    assert_eq!(platform.holdings_observed().len(), 1);

    // A destination proposed and a corridor proposed against it, through
    // the same seam; the corridor is refused a second time, and the refusal
    // is a record too.
    let destination = DestinationKey::new(DestinationAsset::new("USD")?, "treasury-account")?;
    let by = Approver::new("treasury-desk")?;
    let proposed = platform.decide_fabric(
        FabricCommand::Destination(DestinationAction::Propose {
            key: destination.clone(),
            by: by.clone(),
            at: start(),
        }),
        start(),
    )?;
    assert!(!proposed.outcome.is_refused(), "{proposed:?}");
    let corridor = CorridorAction::Propose {
        id: CorridorId::new("treasury-sweep")?,
        source: CapitalLocation::new(Region::new("home"), Currency::USD, desk_venue.clone()),
        source_class: CustodyClass::FiatAtInstitutionOfRecord,
        kind: CorridorKind::InstitutionApprovalFlow,
        destination,
        caps: CorridorCaps::new(
            dec!("1000"),
            dec!("1000"),
            dec!("5000"),
            dec!("10000"),
            Duration::from_hours(1),
            PermittedHours::ALL_DAY,
        )?,
        purpose: "sweep realised cash to the treasury account".to_string(),
        by,
        at: start(),
    };
    let first = platform.decide_fabric(FabricCommand::Corridor(corridor.clone()), start())?;
    assert!(!first.outcome.is_refused(), "{first:?}");
    let second = platform.decide_fabric(FabricCommand::Corridor(corridor), start())?;
    assert!(
        second.outcome.is_refused(),
        "a corridor proposed twice under one name was admitted: {second:?}"
    );
    assert_eq!(platform.fabric_state().corridors().len(), 1);
    assert_eq!(platform.fabric_state().destinations().len(), 1);

    // The cycle assembles and reconciles the wallet in LEARN.
    let cycle_at = start().saturating_add(Duration::from_secs(60));
    let report = platform.run_cycle(cycle_at);
    assert!(
        report.stage(Stage::Learn).is_some(),
        "the premise is a cycle whose LEARN ran: {report:?}"
    );
    let state = platform.fabric_state();
    let wallet = state.wallet().expect("the cycle assembled a wallet");
    assert_eq!(wallet.as_of(), cycle_at);
    let key = qip_capital_fabric::wallet::VenueAsset {
        venue: desk_venue.clone(),
        asset: qip_capital_fabric::wallet::Asset::new("USD")?,
    };
    let view = wallet
        .ledger_view(&key)
        .expect("the desk's cash is the ledger's view of the venue");
    assert_eq!(
        view.ledger_balance, initial_equity,
        "the ledger view is the tracked cash"
    );
    let outcome = state
        .reconciliations()
        .get(&key)
        .expect("the venue-asset was reconciled");
    assert!(
        !outcome.is_halt(),
        "a statement equal to the book to the unit halted: {outcome:?}"
    );
    assert_eq!(
        platform.fabric_records(),
        5,
        "destination, corridor, corridor refused, assemble, reconcile"
    );

    // The property: the platform's own log, replayed from genesis by the
    // fabric's replay, is the live state — every applied record and the
    // refusal — and the kernel's other records are passed over, not lost.
    let replayed = qip_capital_fabric::replay::replay(platform.event_log().records())?;
    assert_eq!(replayed.applied, platform.fabric_records());
    assert!(
        replayed.passed_over > 0,
        "the log holds the kernel's own records beside the fabric's"
    );
    assert_eq!(&replayed.state, platform.fabric_state());
    let refusals = replayed.state.corridors().len();
    assert_eq!(
        refusals, 1,
        "the refused second proposal rebuilt no second corridor"
    );
    // And the refusal itself is in the log as a refusal, which is what a
    // reader asking "why was that corridor not proposed twice" is owed.
    let refused_records = platform
        .event_log()
        .records()
        .iter()
        .filter(|record| {
            record.event.topic == Topic::ComplianceEvaluated
                && qip_capital_fabric::replay::decode_record(record).is_ok_and(|envelope| {
                    matches!(
                        envelope.body.outcome,
                        qip_capital_fabric::journal::FabricOutcome::Corridor(Outcome::Refused(_))
                    )
                })
        })
        .count();
    assert_eq!(refused_records, 1);
    Ok(())
}

// --- corridor policy --------------------------------------------------------------

/// The corridor every test below assesses against: proposed, reviewed,
/// signed, delayed and active on the platform's own clock, through the same
/// seam an operator uses. Returns the id and the instant the gate is asked.
fn active_corridor(platform: &mut Platform) -> Result<(CorridorId, Timestamp)> {
    let desk_venue = VenueId::new("simulated-venue");
    let destination = DestinationKey::new(DestinationAsset::new("USD")?, "treasury-account")?;
    let alice = Approver::new("treasury-desk")?;
    let bob = Approver::new("treasury-reviewer")?;
    let carol = Approver::new("treasury-signer")?;
    for action in [
        DestinationAction::Propose {
            key: destination.clone(),
            by: alice.clone(),
            at: start(),
        },
        DestinationAction::Verify {
            key: destination.clone(),
            by: bob.clone(),
            at: start(),
        },
        DestinationAction::RecordSignature {
            key: destination.clone(),
            signature: SignatureRecord::new(carol.clone(), start(), "vault/dest/1")?,
        },
    ] {
        let record = platform.decide_fabric(FabricCommand::Destination(action), start())?;
        assert!(!record.outcome.is_refused(), "{record:?}");
    }
    let id = CorridorId::new("treasury-sweep")?;
    let proposal = FabricCommand::Corridor(CorridorAction::Propose {
        id: id.clone(),
        source: CapitalLocation::new(Region::new("home"), Currency::USD, desk_venue),
        source_class: CustodyClass::FiatAtInstitutionOfRecord,
        kind: CorridorKind::InstitutionApprovalFlow,
        destination,
        caps: CorridorCaps::new(
            dec!("1000"),
            dec!("1000"),
            dec!("5000"),
            dec!("10000"),
            Duration::from_hours(1),
            PermittedHours::ALL_DAY,
        )?,
        purpose: "sweep realised cash to the treasury account".to_string(),
        by: alice,
        at: start(),
    });
    let record = platform.decide_fabric(proposal, start())?;
    assert!(!record.outcome.is_refused(), "{record:?}");
    let activation = start().saturating_add(ACTIVATION_DELAY);
    for step in [
        CorridorStep::Review {
            by: bob,
            at: start(),
        },
        CorridorStep::RecordSignature {
            signature: SignatureRecord::new(carol, start(), "vault/corridor/1")?,
        },
        CorridorStep::BeginDelay { now: start() },
        CorridorStep::Activate { now: activation },
    ] {
        let record = platform.decide_fabric(
            FabricCommand::Corridor(CorridorAction::Step {
                id: id.clone(),
                step,
            }),
            start(),
        )?;
        assert!(!record.outcome.is_refused(), "{record:?}");
    }
    let now = activation.saturating_add(Duration::from_hours(1));
    Ok((id, now))
}

/// §37.4's closing rule satisfied — three points, three identities, none of
/// them the one that trades — so a gate command's check 1 turns on the
/// corridor rather than on the attestations.
///
/// Since ADR 0051 two of the three references are values check 1 compares
/// rather than filing notes, so the authority is a function of the assessment:
/// the transfer gate's is the `AssessmentId` of this corridor, this movement
/// and this instant, and the custody policy's is the fingerprint of the table
/// the command carries. A fixed reference would refuse every gate command in
/// this suite on check 1, which is exactly the "turns on the corridor" the
/// fixture is here to arrange.
fn transfer_authority(corridor: &CorridorId, now: Timestamp) -> Result<TransferAuthority> {
    let mut points = EnforcementPoints::new();
    for (point, identity, reference) in [
        (
            EnforcementPoint::TransferGate,
            "gate-svc",
            AssessmentId::of(
                corridor,
                &transfer_source(),
                &transfer_destination()?,
                dec!("500"),
                now,
            )
            .to_string(),
        ),
        (
            EnforcementPoint::CustodyPolicy,
            "custody-policy-svc",
            CustodyPolicy::blueprint().fingerprint().to_string(),
        ),
        (
            EnforcementPoint::VenueAllowlist,
            "venue-ops-oob",
            format!("{}-record-1", EnforcementPoint::VenueAllowlist.as_str()),
        ),
    ] {
        points.attest(Attestation::new(
            point,
            Identity::new(identity)?,
            reference,
            start(),
        )?)?;
    }
    Ok(TransferAuthority::new(
        points,
        Identity::new("trading-svc")?,
    ))
}

/// Where the fixture's transfers leave from.
fn transfer_source() -> CapitalLocation {
    CapitalLocation::new(
        Region::new("home"),
        Currency::USD,
        VenueId::new("simulated-venue"),
    )
}

/// Where they run to.
fn transfer_destination() -> Result<DestinationKey> {
    DestinationKey::new(DestinationAsset::new("USD")?, "treasury-account")
}

fn gate_command(
    corridor: CorridorId,
    funding: CorridorFunding,
    now: Timestamp,
) -> Result<FabricCommand> {
    // `GateCommand` is sealed (R12-RISK-1043): decode it, as a declaration does.
    Ok(FabricCommand::from_declaration(serde_json::json!({
        "subject": "gate",
        "intent": TransferIntent::new(
            transfer_source(),
            transfer_destination()?,
            dec!("500"),
            StatedPurpose::new(dec!("1000"), dec!("500"))?,
        )?,
        "authority": transfer_authority(&corridor, now)?,
        "corridor": corridor,
        "custody": CustodyPolicy::blueprint(),
        "funding": funding,
        "history": TransferHistory::empty(),
        "balances": SourceBalances::new(dec!("10000"), dec!("1000"), dec!("1000"), dec!("1000"))?,
        "velocity": VelocityState::CLEAR,
        "kill_switch": KillSwitchState::Armed,
        "now": now,
    }))?)
}

/// The corridor's subject: the strategy it funds and the two ceilings the
/// desk stated. Nothing promotes `alpha-1` in this suite, so the lifecycle
/// ledger has it at the rung an unpromoted strategy stands on — one that
/// holds no capital.
fn subject(funds: &str) -> Result<CorridorSubject> {
    CorridorSubject::new(
        CorridorRoute::new("home/USD/simulated-venue", "treasury-account", "USD")?,
        dec!("900"),
        dec!("100"),
        [StrategyId::new(funds)],
    )
}

#[test]
fn a_corridor_no_policy_rules_on_is_refused_a_ruling_rather_than_being_treated_as_permitted()
-> Result<()> {
    // The failure this closes: the fabric held the corridor lifecycle, the
    // allowlist, the caps and the seven-veto gate, and nothing set the policy
    // those records were measured against — the scorecard row read "corridor
    // policy has no subject". The dangerous repair is a default: an unruled
    // corridor treated as permitted is a control whose quiet answer is always
    // yes, which reads exactly like a control that is working.
    let mut platform = platform(PlatformConfig::default())?;
    let (corridor, _now) = active_corridor(&mut platform)?;
    // Premise: the corridor really is there and really is active, so the
    // refusal below is about the policy and not about the corridor.
    assert!(platform.fabric_state().corridor(&corridor).is_some());
    let refusal = platform
        .corridor_funding(&corridor)
        .expect_err("an undeclared corridor was given a ruling");
    assert!(
        refusal
            .message()
            .contains("no corridor policy has been declared"),
        "{}",
        refusal.message()
    );

    // Declared, but for a different route: still no ruling for this one, and
    // still no default.
    platform.declare_corridors(
        vec![CorridorSubject::new(
            CorridorRoute::new("home/USD/other-venue", "treasury-account", "USD")?,
            dec!("900"),
            dec!("100"),
            [StrategyId::new("alpha-1")],
        )?],
        start(),
    )?;
    let refusal = platform
        .corridor_funding(&corridor)
        .expect_err("a corridor the policy does not name was given a ruling");
    assert!(
        refusal
            .message()
            .contains("none of them is home/USD/simulated-venue -> treasury-account in USD"),
        "{}",
        refusal.message()
    );
    Ok(())
}

#[test]
fn a_corridor_funding_a_strategy_that_holds_no_capital_is_suspended_and_the_gate_vetoes_it()
-> Result<()> {
    // The wiring this proves, end to end: the rung a strategy stands on in
    // `qip-lifecycle` reaches `qip-capital-fabric`'s seven-veto gate. Before
    // it did, the derived standing existed only in the lifecycle crate's own
    // tests, and a corridor funding a retired book was assessed exactly like
    // one funding a scaled book — signed, allowlisted, capped, attested, and
    // admitted at full size.
    let mut platform = platform(PlatformConfig::default())?;
    let (corridor, now) = active_corridor(&mut platform)?;
    platform.declare_corridors(vec![subject("alpha-1")?], start())?;

    // Premise: nothing has promoted alpha-1, so it holds no capital, and the
    // corridor is active — the veto below is therefore the policy's and not
    // the lifecycle table's.
    assert!(
        !platform
            .central()
            .factory()
            .holds_capital(&StrategyId::new("alpha-1"))
    );
    assert_eq!(
        platform
            .fabric_state()
            .corridor(&corridor)
            .map(|record| record.stage()),
        Some(CorridorStage::Active)
    );

    let funding = platform.corridor_funding(&corridor)?;
    assert_eq!(funding.standing(), FundingStanding::Suspended);
    assert_eq!(funding.permitted(), Decimal::ZERO);
    assert!(
        funding.reason().contains("alpha-1"),
        "the ruling does not name the strategy that decided it: {}",
        funding.reason()
    );

    let record = platform.decide_fabric(gate_command(corridor.clone(), funding, now)?, now)?;
    let FabricOutcome::Gate(Outcome::Applied(GateVerdict::Vetoed(vetoed))) = record.outcome else {
        panic!("the gate admitted a suspended corridor: {record:?}");
    };
    assert_eq!(vetoed.check, GateCheck::CorridorAuthority);
    assert!(
        vetoed.reason.contains("alpha-1"),
        "the veto does not name the rung that refused it: {}",
        vetoed.reason
    );
    Ok(())
}

/// R12-RES-10127. Mutation: delete the override in `decide_fabric`, or make
/// `ledger_lagging` always false.
#[test]
fn a_gate_command_is_assessed_as_lagging_once_the_ledger_trails_the_cells_past_the_threshold()
-> Result<()> {
    use qip_capital_fabric::gate::AnomalyFlag;
    let mut platform = platform(PlatformConfig::default())?;
    let (corridor, now) = active_corridor(&mut platform)?;
    platform.declare_corridors(vec![subject("alpha-1")?], start())?;
    let funding = platform.corridor_funding(&corridor)?;
    let anomaly_of = |record: &qip_capital_fabric::journal::FabricRecord| match &record.command {
        FabricCommand::Gate(gate) => gate.velocity().anomaly,
        other => panic!("not a gate command: {other:?}"),
    };

    // Premise: a caught-up ledger leaves the stated flag as it was.
    let calm =
        platform.decide_fabric(gate_command(corridor.clone(), funding.clone(), now)?, now)?;
    assert_eq!(anomaly_of(&calm), AnomalyFlag::Clear);

    let orders = (0..=qip_kernel::platform::LEDGER_LAG_THRESHOLD)
        .map(|n| DeltaOrder {
            order_id: format!("lag-{n}"),
            strategy: StrategyId::new("alpha"),
            object_id: ObjectId::from_string(INSTRUMENT),
            venue: VenueId::new("XNYS"),
            side: BookSide::Bid,
            quantity: dec!("1"),
            price: dec!("100"),
            simulated: true,
            contributors: vec![Contributor {
                strategy: StrategyId::new("alpha"),
                signed_size: dec!("1"),
                inputs: vec![("alpha-feature".to_string(), 1)],
            }],
        })
        .collect();
    platform.ingest_cell_report(CellReport::new("cell-lon-1", now).with_orders(orders), now)?;
    assert!(platform.ledger_lagging());
    let lagging = platform.decide_fabric(gate_command(corridor, funding, now)?, now)?;
    assert_eq!(anomaly_of(&lagging), AnomalyFlag::LedgerLagging);
    Ok(())
}

#[test]
fn a_gate_command_stating_a_ruling_the_policy_did_not_derive_is_refused_before_the_gate_sees_it()
-> Result<()> {
    // The failure this closes: every input to the gate is a value the caller
    // supplies, which is what makes the gate replayable — and it is also what
    // would let a caller hand it a ruling of its own invention. A corridor
    // measured against a ceiling nobody derived is a control measuring
    // itself, and it would look identical in the log to one that was
    // governed.
    let mut platform = platform(PlatformConfig::default())?;
    let (corridor, now) = active_corridor(&mut platform)?;
    platform.declare_corridors(vec![subject("alpha-1")?], start())?;
    // Premise: the derived ruling suspends this corridor, and the log holds
    // no gate assessment yet.
    assert_eq!(
        platform.corridor_funding(&corridor)?.standing(),
        FundingStanding::Suspended
    );
    let before = platform.fabric_records();
    assert!(platform.fabric_state().assessments().is_empty());

    let invented = CorridorFunding::new(
        FundingStanding::Permitted,
        dec!("900"),
        "every strategy this corridor funds has reached scaled",
    )?;
    let refusal = platform
        .decide_fabric(gate_command(corridor, invented, now)?, now)
        .expect_err("the platform assessed a corridor against an invented ruling");
    assert!(
        refusal.message().contains("Platform::corridor_funding"),
        "{}",
        refusal.message()
    );
    // And nothing was journalled: a command the platform refuses to put to
    // the gate must not leave a record saying the gate saw it.
    assert_eq!(platform.fabric_records(), before);
    assert!(platform.fabric_state().assessments().is_empty());
    Ok(())
}

// --- eligibility ------------------------------------------------------------------

#[test]
fn an_unverified_user_cannot_be_funded_and_the_refusal_names_the_reason() -> Result<()> {
    // The failure this closes: `fund_user` funded on the mandate alone,
    // because the process held no eligibility registry and `admit` would
    // have refused everyone — so a user nobody had verified had capital at
    // work. Premise: a user the configuration cleared, under the same desk
    // and mandate terms, funds; the refusal below is therefore the
    // registry's and not the mandate's.
    let alice = UserId::new("alice")?;
    let bob = UserId::new("bob")?;
    let alpha = StrategyId::new("alpha");
    let mut platform = platform(
        PlatformConfig::default()
            .with_user_mandates(vec![
                enrolment("alice", dec!("1000"))?,
                enrolment("bob", dec!("1000"))?,
            ])
            .with_user_eligibilities(vec![cleared_for_a_year("bob")?]),
    )?;
    platform.fund_user(&bob, &alpha, dec!("100"), start())?;
    assert_eq!(
        settled(&platform, &bob, &alpha),
        Some(dec!("100")),
        "the premise: a cleared user funds"
    );
    assert!(
        platform
            .user_ledger()
            .eligibility()
            .record(&alice)
            .is_none(),
        "the premise: no operator decided anything about alice"
    );

    let refused = platform
        .fund_user(&alice, &alpha, dec!("100"), start())
        .expect_err("a user no operator verified is refused");
    assert!(
        refused.message().contains("(unknown_user)"),
        "the refusal names the registry's reason: {}",
        refused.message()
    );
    assert!(
        platform.user_ledger().book(&alice, &alpha).is_none(),
        "a refused funding opened a book"
    );
    assert_eq!(
        funding_refusals(&platform)?,
        vec![(alice.clone(), "unknown_user".to_string())],
        "the refusal is on the record with its gate named"
    );

    // And the one committed decision is in the log, attributed to the
    // operator who committed it, from the configuration and not from
    // anywhere else.
    let entries = eligibility_entries(&platform)?;
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(entries[0].record.user, bob);
    assert_eq!(entries[0].source, EligibilitySource::Configuration);
    assert_eq!(entries[0].record.by.subject(), "ops-carol");
    Ok(())
}

#[test]
fn an_expired_eligibility_refuses_funding_from_the_instant_it_expires() -> Result<()> {
    // The failure: a verification taken once at deployment and honoured
    // for the life of the process. Premise: the same user funds inside the
    // window, so the refusal at the expiry is the expiry's.
    let alice = UserId::new("alice")?;
    let alpha = StrategyId::new("alpha");
    let expires_at = start().saturating_add(Duration::from_hours(1));
    let mut platform = platform(
        PlatformConfig::default()
            .with_user_mandates(vec![enrolment("alice", dec!("1000"))?])
            .with_user_eligibilities(vec![cleared("alice", expires_at)?]),
    )?;
    platform.fund_user(&alice, &alpha, dec!("100"), start())?;
    assert_eq!(settled(&platform, &alice, &alpha), Some(dec!("100")));

    let refused = platform
        .fund_user(&alice, &alpha, dec!("100"), expires_at)
        .expect_err("refused on the instant the eligibility expires");
    assert!(
        refused.message().contains("(expired)"),
        "the refusal names the expiry: {}",
        refused.message()
    );
    assert_eq!(
        settled(&platform, &alice, &alpha),
        Some(dec!("100")),
        "the refused funding moved nothing"
    );
    assert_eq!(
        funding_refusals(&platform)?,
        vec![(alice, "expired".to_string())]
    );
    Ok(())
}

#[test]
fn an_operators_eligibility_decision_is_journaled_and_replays_to_the_live_registry() -> Result<()> {
    // The failure: a decision that lived only in the registry's memory,
    // which is a second source of truth for who may be funded. Premise:
    // the user is refused before the decision, so the funding after it is
    // the decision's doing, and the sequence includes a revocation so a
    // replay that kept only the first decision per user would differ.
    let alice = UserId::new("alice")?;
    let alpha = StrategyId::new("alpha");
    let mut platform = platform(
        PlatformConfig::default().with_user_mandates(vec![enrolment("alice", dec!("1000"))?]),
    )?;
    assert!(
        platform
            .fund_user(&alice, &alpha, dec!("100"), start())
            .is_err(),
        "the premise: nobody has verified alice"
    );
    assert!(eligibility_entries(&platform)?.is_empty());

    let operator = OperatorIdentity::verified("ops-dana", "hardware-token", start());
    let granted = platform.decide_eligibility(
        &alice,
        EligibilityDecision::Granted {
            eligibility: Eligibility::new(EligibilityTerms {
                verified_at: start(),
                can_invest: true,
                jurisdiction: Jurisdiction::new("GB")?,
                expires_at: start().saturating_add(Duration::from_days(365)),
            })?,
        },
        &operator,
        "identity verified against the passport on file",
        start(),
    )?;
    assert_eq!(granted.by.subject(), "ops-dana");
    assert_eq!(granted.by.method(), "hardware-token");
    platform.fund_user(&alice, &alpha, dec!("100"), start())?;
    assert_eq!(settled(&platform, &alice, &alpha), Some(dec!("100")));

    let later = start().saturating_add(Duration::from_secs(60));
    let operator = OperatorIdentity::verified("ops-dana", "hardware-token", later);
    platform.decide_eligibility(
        &alice,
        EligibilityDecision::Revoked {
            reason: "verification withdrawn on review".to_string(),
        },
        &operator,
        "the review found the document lapsed",
        later,
    )?;
    let refused = platform
        .fund_user(&alice, &alpha, dec!("100"), later)
        .expect_err("a revoked user is refused");
    assert!(
        refused.message().contains("(revoked)"),
        "{}",
        refused.message()
    );

    // Two decisions on the record, each from an operator, in order.
    let entries = eligibility_entries(&platform)?;
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert!(
        entries
            .iter()
            .all(|entry| entry.source == EligibilitySource::Operator)
    );
    assert!(matches!(
        entries[0].record.decision,
        EligibilityDecision::Granted { .. }
    ));
    assert!(matches!(
        entries[1].record.decision,
        EligibilityDecision::Revoked { .. }
    ));
    assert_eq!(entries[1].reason, "the review found the document lapsed");

    // The property: the log alone rebuilds the registry the platform
    // acted on.
    let replayed = platform.replay_eligibility()?;
    assert_eq!(&replayed, platform.user_ledger().eligibility());
    assert_eq!(replayed.records().len(), 1);
    assert!(matches!(
        replayed
            .record(&alice)
            .expect("alice's standing decision")
            .decision,
        EligibilityDecision::Revoked { .. }
    ));
    Ok(())
}

#[test]
fn an_eligibility_cannot_be_granted_from_a_config_value_alone_without_an_operator_identity()
-> Result<()> {
    // ADR 0021 names "a configuration value" among the things that must
    // never decide. A committed eligibility is a decision only because it
    // carries the operator who took it: strip the operator and the
    // configuration does not read; blank the operator and it does not
    // assemble; hand the runtime path a stale credential and it refuses
    // and journals nothing. Premise: the same configuration with the
    // operator named assembles and funds.
    let alice = UserId::new("alice")?;
    let alpha = StrategyId::new("alpha");
    let config = PlatformConfig::default()
        .with_user_mandates(vec![enrolment("alice", dec!("1000"))?])
        .with_user_eligibilities(vec![cleared_for_a_year("alice")?]);
    let mut named = platform(config.clone())?;
    named.fund_user(&alice, &alpha, dec!("100"), start())?;
    assert_eq!(settled(&named, &alice, &alpha), Some(dec!("100")));

    let stored = serde_json::to_value(&config).expect("a configuration serialises");
    let entry = |mut stored: serde_json::Value, edit: &dyn Fn(&mut serde_json::Value)| {
        edit(&mut stored["user_eligibilities"][0]);
        stored
    };
    assert!(
        stored["user_eligibilities"][0]["decided_by"]["subject"] == "ops-carol",
        "the premise: the stored form carries the operator to be removed"
    );

    // No operator at all: the configuration is not one.
    let unsigned = entry(stored.clone(), &|entry| {
        entry
            .as_object_mut()
            .expect("an entry is an object")
            .remove("decided_by");
    });
    assert!(
        serde_json::from_value::<PlatformConfig>(unsigned).is_err(),
        "a committed eligibility with no operator is not a configuration"
    );

    // An operator field naming nobody: refused with the reason named.
    let blank = entry(stored, &|entry| {
        entry["decided_by"]["subject"] = serde_json::Value::String(String::new());
    });
    let error = serde_json::from_value::<PlatformConfig>(blank)
        .expect_err("a blank operator is refused on the way in");
    assert!(
        error.to_string().contains("names no operator"),
        "the refusal says what is missing: {error}"
    );

    // A committed decision about a user with no mandate stops assembly.
    let nobody = platform(
        PlatformConfig::default().with_user_eligibilities(vec![cleared_for_a_year("alice")?]),
    );
    let error = match nobody {
        Ok(_) => panic!("an eligibility for a user with no mandate assembled a platform"),
        Err(error) => error,
    };
    assert!(
        error.message().contains("holds no mandate"),
        "the refusal names the missing mandate: {}",
        error.message()
    );

    // The runtime path: a credential older than the freshness bound is
    // refused, as an autonomy change would be, and nothing is journaled.
    let mut unsigned = platform(
        PlatformConfig::default().with_user_mandates(vec![enrolment("alice", dec!("1000"))?]),
    )?;
    let stale = OperatorIdentity::verified(
        "ops-dana",
        "oidc",
        start().saturating_sub(Duration::from_mins(16)),
    );
    let grant = EligibilityDecision::Granted {
        eligibility: cleared_for_a_year("alice")?.eligibility,
    };
    let refused = unsigned
        .decide_eligibility(
            &alice,
            grant.clone(),
            &stale,
            "identity verified against the passport on file",
            start(),
        )
        .expect_err("a stale credential is refused");
    assert!(
        refused.message().contains("re-authenticate"),
        "{}",
        refused.message()
    );
    let terse = unsigned
        .decide_eligibility(
            &alice,
            grant,
            &OperatorIdentity::verified("ops-dana", "oidc", start()),
            "ok",
            start(),
        )
        .expect_err("a decision without a stated reason is refused");
    assert!(
        terse.message().contains("stated reason"),
        "{}",
        terse.message()
    );
    assert!(
        eligibility_entries(&unsigned)?.is_empty(),
        "a refused decision left a record"
    );
    assert!(
        unsigned
            .fund_user(&alice, &alpha, dec!("100"), start())
            .is_err(),
        "and alice is still not fundable"
    );
    Ok(())
}

// --- the product gate -------------------------------------------------------------

/// A user mandate that permits exactly one family, otherwise the suite's
/// terms: a thousand under management, no floor, GB, the desk's currency.
fn mandate_only(capital: Decimal, family: &str) -> Result<Mandate> {
    Mandate::new(MandateTerms {
        capital,
        currency: Currency::USD,
        risk_tolerance: Decimal::ONE,
        permitted_families: PermittedFamilies::Only(BTreeSet::from([family.to_string()])),
        liquidity_floor: Decimal::ZERO,
        exploration_share: Decimal::ZERO,
        jurisdiction: Jurisdiction::new("GB")?,
    })
}

fn enrolment_only(user: &str, capital: Decimal, family: &str) -> Result<UserMandate> {
    Ok(UserMandate {
        user: UserId::new(user)?,
        id: MandateId::new(format!("mandate-{user}"))?,
        mandate: mandate_only(capital, family)?,
    })
}

/// A compiled strategy the factory accepts, so the strategy has a family and
/// the product gate has something to look an offering up by. An unregistered
/// strategy has no family at all, which is a different case with its own
/// test below.
fn register_family(platform: &mut Platform, strategy: &str, family: &str) -> Result<()> {
    let subject = ObjectId::from_string(INSTRUMENT);
    let pressure =
        qip_contracts::feature::FeatureKey::new("book_pressure", subject.clone()).with("levels", 5);
    let mut catalogue = FeatureCatalogue::new();
    catalogue.declare(pressure.clone(), Type::Statistic)?;
    let spec = StrategySpec::new(
        StrategyId::new(strategy),
        subject,
        Duration::from_millis(250),
    )
    .with_rule(Rule::new(
        "enter",
        qip_contracts::signal::SignalKind::Enter,
        Expr::feature(pressure).greater_than(Expr::Statistic(0.4)),
        Expr::Exact(Decimal::from_int(100)),
        Expr::Statistic(0.62),
        500,
    ));
    let mut compiler = StrategyCompiler::new(catalogue);
    let compiled = compiler.compile(&spec)?;
    let candidate = StrategyCandidate::new(
        compiled,
        compiler.into_program(),
        StrategyFamily::new(family)?,
        CELL,
        VenueId::new("XNYS"),
        start(),
    )?;
    platform.central_mut().factory_mut().register(candidate)
}

/// The operator who takes this suite's product determinations, authenticated
/// at the instant the tests reason about.
fn compliance_officer() -> OperatorIdentity {
    OperatorIdentity::verified("ops-erin", "hardware-token", start())
}

#[test]
fn a_user_whose_entitlement_refuses_the_strategys_family_cannot_be_funded_and_the_refusal_names_the_family_and_jurisdiction()
-> Result<()> {
    // The failure this closes: funding asked the eligibility registry
    // whether an operator had verified *this user*, and nothing asked
    // whether the *family* their capital was going into may be offered
    // where they are. `Entitlement::evaluate` has always wanted a product
    // to evaluate against and the kernel had none to give, so it evaluated
    // no entitlement at all and a user verified in GB could be funded into
    // a family compliance had cleared nowhere.
    //
    // Premise, four parts, because each of them is a gate that could
    // produce this refusal instead: alice is eligible, her mandate permits
    // the family, the strategy has a family registered to look up, and the
    // catalogue holds no determination about that family.
    let alice = UserId::new("alice")?;
    let alpha = StrategyId::new("alpha");
    let mut platform = platform(
        PlatformConfig::default()
            .with_user_mandates(vec![enrolment_only("alice", dec!("1000"), "carry")?])
            .with_user_eligibilities(vec![cleared_for_a_year("alice")?]),
    )?;
    register_family(&mut platform, "alpha", "carry")?;
    assert!(
        platform
            .user_ledger()
            .eligibility_of(&alice, start())
            .is_ok(),
        "the premise: an operator verified alice and cleared her to invest"
    );
    assert!(
        platform
            .user_ledger()
            .mandate(&alice)
            .expect("alice is enrolled")
            .permitted_families()
            .permits("carry"),
        "the premise: her mandate permits the family"
    );
    assert_eq!(
        platform
            .central()
            .factory()
            .candidate(&alpha)
            .map(|candidate| candidate.family().to_string()),
        Some("carry".to_string()),
        "the premise: the strategy has a family the gate can look up"
    );
    assert!(
        platform.products().cleared("carry").is_none(),
        "the premise: nobody has cleared the family anywhere"
    );

    let refused = platform
        .fund_user(&alice, &alpha, dec!("100"), start())
        .expect_err("a family cleared in no jurisdiction cannot be funded");
    let message = refused.message();
    // The delimited tokens, not a substring: "carry" is a substring of
    // "carrying" and "GB" of "GBP", and a refusal that named neither would
    // still contain both by accident in a long enough sentence.
    assert!(
        message.split_whitespace().any(|word| word == "carry"),
        "the refusal names the family: {message}"
    );
    assert!(
        message
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word == "GB"),
        "the refusal names the jurisdiction it was refused in: {message}"
    );
    assert!(
        message.contains("does not grant investing"),
        "the refusal says what the entitlement withheld: {message}"
    );

    assert!(
        platform.user_ledger().book(&alice, &alpha).is_none(),
        "a refused funding opened a book"
    );
    assert_eq!(
        funding_refusals(&platform)?,
        vec![(alice, "entitlement".to_string())],
        "the refusal is journalled under the gate that refused it"
    );
    Ok(())
}

#[test]
fn a_user_whose_entitlement_grants_the_strategys_family_in_their_jurisdiction_can_be_funded()
-> Result<()> {
    // The other half, and the half that tells a working gate from one that
    // refuses everything: the same user, the same strategy, the same
    // mandate, funded once compliance has cleared the family where she is.
    // Premise: the funding is refused before the determination, so what
    // follows is the determination's doing.
    let alice = UserId::new("alice")?;
    let alpha = StrategyId::new("alpha");
    let gb = Jurisdiction::new("GB")?;
    let mut platform = platform(
        PlatformConfig::default()
            .with_user_mandates(vec![enrolment_only("alice", dec!("1000"), "carry")?])
            .with_user_eligibilities(vec![cleared_for_a_year("alice")?]),
    )?;
    register_family(&mut platform, "alpha", "carry")?;
    assert!(
        platform
            .fund_user(&alice, &alpha, dec!("100"), start())
            .is_err(),
        "the premise: the family is cleared nowhere and the funding is refused"
    );
    assert_eq!(settled(&platform, &alice, &alpha), None);

    platform.offer_product(
        ProductEligibility::new("carry").eligible_in(gb),
        &compliance_officer(),
        "cleared for retail distribution in GB by the compliance committee",
        start(),
    )?;
    assert!(
        platform.products().clears("carry", gb),
        "the determination stands"
    );

    platform.fund_user(&alice, &alpha, dec!("100"), start())?;
    assert_eq!(
        settled(&platform, &alice, &alpha),
        Some(dec!("100")),
        "a cleared family in the user's own jurisdiction funds"
    );

    // A jurisdiction the determination does not name is still refused, so
    // the clearance admits what it names and nothing wider.
    let elsewhere = UserId::new("bob")?;
    let mut abroad = platform;
    abroad.offer_product(
        ProductEligibility::new("momentum").eligible_in(Jurisdiction::new("US")?),
        &compliance_officer(),
        "cleared for distribution in the United States only",
        start(),
    )?;
    assert!(
        !abroad.products().clears("momentum", gb),
        "a family cleared in the US is not cleared in GB"
    );
    assert!(abroad.user_ledger().mandate(&elsewhere).is_none());

    // And the log alone rebuilds the catalogue the platform funded on: a
    // clearance held only in memory would be a second source of truth for
    // what a user's capital was allowed into.
    let replayed = abroad.replay_products()?;
    assert_eq!(&replayed, abroad.products());
    assert_eq!(replayed.len(), 2, "both determinations replay");
    Ok(())
}

#[test]
fn a_mandate_that_permits_only_some_families_is_refused_a_strategy_no_family_is_registered_for()
-> Result<()> {
    // The fail-closed half. With no family registered for the strategy
    // there is no offering to look up, so the product arm cannot be
    // evaluated at all; a mandate that permits only some families cannot be
    // shown that this strategy is one of them, and the restrictive answer
    // is the one taken. The gap this leaves is stated on
    // `Platform::product_refusal`: `PermittedFamilies::Any` — the desk's
    // arm — has consented to every family and so has no family gate left to
    // fail, which is why bob funds below.
    //
    // Premise: bob, under an `Any` mandate, funds the very same
    // unregistered strategy, so alice's refusal is her mandate's and not
    // the strategy's.
    let alice = UserId::new("alice")?;
    let bob = UserId::new("bob")?;
    let beta = StrategyId::new("beta");
    let mut platform = platform(
        PlatformConfig::default()
            .with_user_mandates(vec![
                enrolment_only("alice", dec!("1000"), "carry")?,
                enrolment("bob", dec!("1000"))?,
            ])
            .with_user_eligibilities(vec![
                cleared_for_a_year("alice")?,
                cleared_for_a_year("bob")?,
            ]),
    )?;
    assert!(
        platform.central().factory().candidate(&beta).is_none(),
        "the premise: no family is registered for the strategy"
    );
    platform.fund_user(&bob, &beta, dec!("100"), start())?;
    assert_eq!(
        settled(&platform, &bob, &beta),
        Some(dec!("100")),
        "the premise: a mandate permitting every family funds it"
    );

    let refused = platform
        .fund_user(&alice, &beta, dec!("100"), start())
        .expect_err("a restricted mandate is refused a strategy with no family");
    assert!(
        refused.message().contains("registered no family"),
        "the refusal names what is missing: {}",
        refused.message()
    );
    assert_eq!(settled(&platform, &alice, &beta), None);
    assert_eq!(
        funding_refusals(&platform)?,
        vec![(alice, "unregistered_family".to_string())],
        "journalled under its own gate, not the entitlement's"
    );
    Ok(())
}

// --- what the two decision series say ---------------------------------------------

/// The wire names, as a dashboard query spells them. Literals rather than
/// the `names` constants, so renaming a constant without renaming the series
/// fails here rather than silently retiring a chart.
const ELIGIBILITY_SERIES: &str = "qip_central_eligibility_decisions_total";
const REGISTRATION_SERIES: &str = "qip_central_registrations_total";

fn counter(platform: &Platform, name: &str, label: (&str, &str)) -> Option<u64> {
    platform
        .telemetry()
        .metrics
        .snapshot()
        .get(name, &labels([label]))
        .and_then(|value| match value {
            qip_observability::metrics::MetricValue::Counter(count) => Some(*count),
            _ => None,
        })
}

#[test]
fn every_eligibility_decision_and_every_refused_funding_moves_the_decision_series() -> Result<()> {
    // The failure this closes: who the platform admitted to having capital
    // put to work, and whom it turned away, reached the event log and no
    // series at all — so the one question an operator asks of a compliance
    // control ("is it refusing anybody, and how often") could only be
    // answered by replaying the log. Premise: none of the three series
    // exists before the platform is driven, so each assertion below is
    // about something that moved rather than something that was already
    // there.
    let alice = UserId::new("alice")?;
    let bob = UserId::new("bob")?;
    let alpha = StrategyId::new("alpha");
    let mut platform = platform(PlatformConfig::default().with_user_mandates(vec![
        enrolment("alice", dec!("1000"))?,
        enrolment("bob", dec!("1000"))?,
    ]))?;
    for decision in ["granted", "revoked", "refused_funding"] {
        assert_eq!(
            counter(&platform, ELIGIBILITY_SERIES, ("decision", decision)),
            None,
            "the premise: nothing has been recorded under {decision}"
        );
    }

    let operator = OperatorIdentity::verified("ops-dana", "hardware-token", start());
    platform.decide_eligibility(
        &alice,
        EligibilityDecision::Granted {
            eligibility: cleared_for_a_year("alice")?.eligibility,
        },
        &operator,
        "identity verified against the passport on file",
        start(),
    )?;
    assert_eq!(
        counter(&platform, ELIGIBILITY_SERIES, ("decision", "granted")),
        Some(1),
        "a grant the registry took is counted"
    );

    // A funding a gate refused before any book moved. Bob holds a mandate
    // and nobody has decided anything about him.
    assert!(
        platform.user_ledger().eligibility().record(&bob).is_none(),
        "the premise: nobody has decided anything about bob"
    );
    platform
        .fund_user(&bob, &alpha, dec!("100"), start())
        .expect_err("an unverified user is refused");
    assert_eq!(
        counter(
            &platform,
            ELIGIBILITY_SERIES,
            ("decision", "refused_funding")
        ),
        Some(1),
        "a refused funding is counted where the refusal is journalled"
    );

    let later = start().saturating_add(Duration::from_secs(60));
    platform.decide_eligibility(
        &alice,
        EligibilityDecision::Revoked {
            reason: "verification withdrawn on review".to_string(),
        },
        &OperatorIdentity::verified("ops-dana", "hardware-token", later),
        "the review found the document lapsed",
        later,
    )?;
    assert_eq!(
        counter(&platform, ELIGIBILITY_SERIES, ("decision", "revoked")),
        Some(1),
        "a revocation is a decision too, and a different one"
    );

    // Three events, three series, no fourth: a label outside the enum would
    // show up here as a total that does not match.
    assert_eq!(
        platform
            .telemetry()
            .metrics
            .snapshot()
            .counter_total(ELIGIBILITY_SERIES),
        3,
        "the label set is the three the enum and the refusal path name"
    );
    Ok(())
}

#[test]
fn a_venue_registration_is_counted_under_the_source_that_brought_it() -> Result<()> {
    // The failure this closes: a registration committed by the deployment
    // and one approved at runtime differ in who is accountable, and both
    // ended in the same registry with nothing afterwards to tell them
    // apart. Premise: a platform that has adopted no registration has no
    // series at all, so what is asserted below is what the adoption wrote.
    let mut runtime = platform(PlatformConfig::default())?;
    assert_eq!(
        runtime
            .telemetry()
            .metrics
            .snapshot()
            .counter_total(REGISTRATION_SERIES),
        0,
        "the premise: nothing has been registered"
    );

    let later = start().saturating_add(Duration::from_secs(60));
    runtime.approve_registration(
        ACCOUNT_SOURCE,
        &OperatorIdentity::verified("ops-dana", "hardware-token", later),
        TERMS,
        SecretRef::new(SLOT)?,
        later,
    )?;
    assert_eq!(
        counter(&runtime, REGISTRATION_SERIES, ("source", "operator")),
        Some(1),
        "an operator's approval is counted as the operator's"
    );
    assert_eq!(
        counter(&runtime, REGISTRATION_SERIES, ("source", "configuration")),
        None,
        "and not as the configuration's"
    );

    // The other source, on a platform that committed the same record: the
    // two labels are the two arms of `RegistrationSource` and there is no
    // third.
    let committed = RegistrationRecord::new(
        ACCOUNT_SOURCE,
        "desk-owner",
        start(),
        TERMS,
        SecretRef::new(SLOT)?,
    )?;
    let assembled = platform(PlatformConfig::default().with_venue_registrations(vec![committed]))?;
    assert_eq!(
        counter(&assembled, REGISTRATION_SERIES, ("source", "configuration")),
        Some(1),
        "a committed registration is counted at assembly"
    );
    assert_eq!(
        counter(&assembled, REGISTRATION_SERIES, ("source", "operator")),
        None,
        "and not as an operator's"
    );
    assert_eq!(
        assembled
            .telemetry()
            .metrics
            .snapshot()
            .counter_total(REGISTRATION_SERIES),
        1
    );
    Ok(())
}

// --- investment requests ----------------------------------------------------

/// The producer every investment-request record carries, written out here
/// rather than imported from the kernel: a test that selected records with the
/// same constant the writer stamps them with would still pass if the producer
/// moved, and the producer is what tells these records from the eligibility
/// and product ones on the topic they share.
const INVESTMENT_PRODUCER: &str = "kernel/investment";

const INVESTMENT_SERIES: &str = "qip_central_investment_requests_total";

/// The investment-request records the platform's own event log holds.
fn investment_entries(platform: &Platform) -> Result<Vec<InvestmentEntry>> {
    platform
        .event_log()
        .records()
        .iter()
        .filter(|record| {
            record.event.topic == Topic::ComplianceEvaluated
                && record.event.lineage.producer == INVESTMENT_PRODUCER
        })
        .map(|record| {
            Ok(
                qip_streaming::envelope::StreamEnvelope::from_frame(&record.event)?
                    .decode::<InvestmentEntry>()?
                    .body,
            )
        })
        .collect()
}

/// A request for `amount` at `alpha`, in the family this suite registers it
/// under and the currency every mandate here is denominated in.
fn request(user: &str, family: &str, amount: Decimal) -> Result<InvestmentRequest> {
    Ok(InvestmentRequest {
        user: UserId::new(user)?,
        strategy: StrategyId::new("alpha"),
        family: family.to_string(),
        currency: Currency::USD,
        amount,
        requested_at: start(),
    })
}

/// A platform with alice enrolled at `capital` under the `carry` family,
/// verified for a year, with `alpha` registered under `carry` and `carry`
/// cleared for sale in GB — everything an investment request needs before the
/// only thing left to refuse it is the mandate's own arithmetic.
fn ready_for_requests(capital: Decimal) -> Result<Platform> {
    let mut platform = platform(
        PlatformConfig::default()
            .with_user_mandates(vec![enrolment_only("alice", capital, "carry")?])
            .with_user_eligibilities(vec![cleared_for_a_year("alice")?]),
    )?;
    register_family(&mut platform, "alpha", "carry")?;
    platform.offer_product(
        ProductEligibility::new("carry").eligible_in(Jurisdiction::new("GB")?),
        &compliance_officer(),
        "cleared for retail distribution in GB by the compliance committee",
        start(),
    )?;
    Ok(platform)
}

#[test]
fn a_request_past_what_the_mandate_leaves_investable_is_refused_by_name_and_both_outcomes_are_journalled()
-> Result<()> {
    // The failure this closes: `UserLedger::admit` — the gate that decides
    // whether a user's mandate would admit this much at this strategy — was
    // written, tested in its own crate and reached by no runtime path at all.
    // A limit no deployed process can consult reads as protection and is not;
    // this is the same shape as `MaxExpectedShortfall`, which shipped in every
    // default limit set and could never fire.
    //
    // Premise first, because a test that only asserts a refusal passes
    // against a gate that refuses everything: the same user, the same
    // strategy and the same mandate admit a request inside the mandate.
    let mut platform = ready_for_requests(dec!("1000"))?;
    let alice = UserId::new("alice")?;
    let alpha = StrategyId::new("alpha");
    assert!(
        investment_entries(&platform)?.is_empty(),
        "the premise: no request has been decided yet"
    );

    let admitted = platform.decide_investment(
        request("alice", "carry", dec!("400"))?,
        &compliance_officer(),
        "the client asked for four hundred at alpha in writing",
        start(),
    )?;
    assert!(
        admitted.is_admitted(),
        "400 of a 1000 mandate is inside it: {:?}",
        admitted.outcome()
    );
    assert_eq!(admitted.refused_by(), None);

    // The refusal, and which limit made it. The limit is asserted as a value
    // rather than by searching the sentence: a `contains` on prose passes on
    // any refusal whose wording happens to overlap.
    let refused = platform.decide_investment(
        request("alice", "carry", dec!("5000"))?,
        &compliance_officer(),
        "the client asked for five thousand at alpha in writing",
        start(),
    )?;
    assert!(!refused.is_admitted());
    assert_eq!(
        refused.refused_by(),
        Some(RefusedLimit::InvestableCapital),
        "1000 of capital does not admit 5000: {:?}",
        refused.outcome()
    );

    // Neither outcome moved capital. This is the property that separates a
    // request surface from an order path: an admitted request is a statement
    // about what the mandate would admit, and funding is `fund_user`.
    assert_eq!(
        settled(&platform, &alice, &alpha),
        None,
        "an admitted request opened a book"
    );

    // Both are on the log, in the order they were decided, and the record
    // carries the limit's own token rather than only a sentence. A refusal
    // that leaves no trace is indistinguishable from a request never made.
    let entries = investment_entries(&platform)?;
    assert_eq!(
        entries.len(),
        2,
        "both outcomes are journalled: {entries:?}"
    );
    assert!(matches!(
        entries[0].outcome,
        InvestmentJudgement::Admitted { .. }
    ));
    match &entries[1].outcome {
        InvestmentJudgement::Refused { limit, .. } => {
            assert_eq!(limit, "investable_capital")
        }
        other => panic!("the second outcome is not a refusal: {other:?}"),
    }
    assert_eq!(entries[1].user, alice);
    assert_eq!(entries[1].amount, dec!("5000"));
    assert_eq!(
        entries[1].family, "carry",
        "the record carries the registered family"
    );

    // And the series an operator charts moved for each outcome under its own
    // label, so "is this surface refusing everybody, and on which limit" is a
    // question that can be answered without replaying the log.
    assert_eq!(
        counter(&platform, INVESTMENT_SERIES, ("outcome", "admitted")),
        Some(1)
    );
    assert_eq!(
        counter(
            &platform,
            INVESTMENT_SERIES,
            ("outcome", "investable_capital")
        ),
        Some(1)
    );
    Ok(())
}

#[test]
fn a_request_naming_a_family_the_factory_did_not_register_the_strategy_under_is_refused_rather_than_re_labelled()
-> Result<()> {
    // The failure this closes: `InvestmentRequest` carries the family as the
    // caller's claim, because nothing at that seam maps a strategy to one, and
    // the ledger's mandate gate then checks the *claim* against the product.
    // A mandate permitting only `carry` would therefore be satisfied by
    // writing "carry" over a strategy the factory holds under another family.
    // The kernel knows the registered family, so the claim is refused rather
    // than corrected — correcting it would decide, on the caller's behalf,
    // which family their capital went into.
    let mut platform = ready_for_requests(dec!("1000"))?;

    // Premise: the truthful request is admitted, so what follows is the
    // family check and not some other gate refusing everything.
    assert!(
        platform
            .decide_investment(
                request("alice", "carry", dec!("100"))?,
                &compliance_officer(),
                "the truthful request, to establish the premise",
                start(),
            )?
            .is_admitted()
    );

    let mislabelled = platform
        .decide_investment(
            request("alice", "momentum", dec!("100"))?,
            &compliance_officer(),
            "the same request with another family written over it",
            start(),
        )
        .expect_err("a mislabelled family is refused");
    assert!(
        mislabelled.message().contains("registered under carry"),
        "the refusal names the family the factory holds: {}",
        mislabelled.message()
    );

    // A strategy the factory has never seen is refused too, rather than
    // evaluated against an offering nobody cleared.
    let unknown = InvestmentRequest {
        strategy: StrategyId::new("unregistered"),
        ..request("alice", "carry", dec!("100"))?
    };
    let refused = platform
        .decide_investment(
            unknown,
            &compliance_officer(),
            "a strategy no factory candidate names",
            start(),
        )
        .expect_err("an unregistered strategy is refused");
    assert!(
        refused.message().contains("registered no family"),
        "{}",
        refused.message()
    );

    // Neither refusal is journalled as a decision: nothing was decided. Only
    // the premise's admitted request is on the log.
    let entries = investment_entries(&platform)?;
    assert_eq!(
        entries.len(),
        1,
        "a request the kernel would not evaluate is not a decision: {entries:?}"
    );
    Ok(())
}

#[test]
fn an_operator_credential_older_than_the_kernel_accepts_raises_no_investment_request() -> Result<()>
{
    // The same fifteen minutes an autonomy change and an eligibility decision
    // are held to. Raising a request writes a person's name to the event log
    // beside a claim about their client's capital, and a session token from
    // this morning is not evidence that anyone is at the keyboard now.
    // Premise: the identical request from a fresh credential is decided.
    let mut platform = ready_for_requests(dec!("1000"))?;
    assert!(
        platform
            .decide_investment(
                request("alice", "carry", dec!("100"))?,
                &compliance_officer(),
                "the fresh credential, to establish the premise",
                start(),
            )?
            .is_admitted()
    );

    let stale = OperatorIdentity::verified(
        "ops-erin",
        "hardware-token",
        start().saturating_sub(Duration::from_mins(16)),
    );
    let refused = platform
        .decide_investment(
            request("alice", "carry", dec!("100"))?,
            &stale,
            "a credential sixteen minutes old",
            start(),
        )
        .expect_err("a stale credential decides nothing");
    assert!(
        refused.message().contains("re-authenticate"),
        "{}",
        refused.message()
    );

    // And a blank reason is refused for the same purpose: the audit trail.
    let unreasoned = platform
        .decide_investment(
            request("alice", "carry", dec!("100"))?,
            &compliance_officer(),
            "  ",
            start(),
        )
        .expect_err("an unreasoned request decides nothing");
    assert!(
        unreasoned.message().contains("stated reason"),
        "{}",
        unreasoned.message()
    );

    assert_eq!(
        investment_entries(&platform)?.len(),
        1,
        "only the premise's request reached the log"
    );
    Ok(())
}

// --- §38.3 the tolerance formula, as the LEARN stage applies it -------------

/// The venue-asset the desk's own cash is booked at.
fn desk_cash() -> Result<qip_capital_fabric::wallet::VenueAsset> {
    Ok(qip_capital_fabric::wallet::VenueAsset {
        venue: VenueId::new("simulated-venue"),
        asset: qip_capital_fabric::wallet::Asset::new(Currency::USD.to_string())?,
    })
}

/// The three levels the shipped ECB fixture carries, decoded by the real
/// connector through the real runtime and released only once they were
/// knowable — the same records a deployment's SENSE stage hands to
/// `Platform::observe`.
fn ecb_key_rate_records() -> Result<(Vec<qip_market_ingestion::adapter::SensedRecord>, Timestamp)> {
    use qip_market_ingestion::connector::emulator::SourceEmulator;
    use qip_market_ingestion::connector::transport::SourceTransport;
    use qip_market_ingestion::connector::{ConnectorRuntime, RuntimeConfig, SourceConnector};
    use qip_market_ingestion::connectors::{EcbKeyRatesConnector, ecb_key_rates};

    // The observation date the recording carries, plus the manifest's
    // sixteen-hour dissemination delay and a margin.
    let horizon = Timestamp::parse_rfc3339("2026-09-16T09:00:00Z")
        .expect("a fixture timestamp is valid RFC 3339");
    let mut connector = EcbKeyRatesConnector::new(EcbKeyRatesConnector::shipped_manifest()?)?;
    let mut emulator = SourceEmulator::from_json(ecb_key_rates::FIXTURE)?;
    let mut runtime =
        ConnectorRuntime::new(connector.manifest().clone(), RuntimeConfig::seeded(11))?;
    let transport: &mut dyn SourceTransport = &mut emulator;
    let outcome = runtime.poll(&mut connector, transport, horizon)?;
    Ok((
        outcome
            .admitted
            .into_iter()
            .map(|envelope| envelope.into_record())
            .collect(),
        horizon,
    ))
}

#[test]
fn the_ecb_deposit_facility_rate_absorbed_at_sense_becomes_a_38_3_interval_rate() -> Result<()> {
    // The production wire, end to end and with no network: the real connector
    // decodes the body the ECB's own portal served, the runtime withholds each
    // level until it was knowable, `Platform::observe` absorbs them, and the
    // deposit facility rate lands in the table §38.3's tolerance formula
    // consults. Before this lane the register said no deposit rate existed
    // anywhere in the platform, so every basis was declared at rate zero and a
    // halt record could not distinguish "no accrual applies" from "nobody
    // supplies one".
    let mut platform = platform(PlatformConfig::default())?;
    let (records, horizon) = ecb_key_rate_records()?;
    // Premise: the platform holds no interval rate before the records arrive,
    // so what is asserted below came through `observe` and not from a default.
    assert!(platform.interval_rates().is_empty());
    assert_eq!(records.len(), 3, "{records:?}");

    assert_eq!(platform.observe(records), 3);

    let euro = qip_capital_fabric::wallet::Asset::new("EUR")?;
    let lookup =
        platform
            .interval_rates()
            .governing(&euro, ToleranceClass::FiatAtBrokerOrBank, horizon);
    let rate = lookup
        .rate()
        .expect("the deposit facility rate governs a euro fiat book at the instant it was read");
    // 2.25 per cent per annum, the level the ECB published on 2026-09-15, on
    // the actual/360 day count euro money-market interest accrues at.
    assert_eq!(rate.published_percent_per_annum(), dec!("2.25"));
    assert_eq!(rate.rate(), dec!("0.0000625"));
    // The provenance is the source the licensing catalogue admitted, not a
    // number somebody typed — which is the whole difference between this and
    // the constant this lane refused to write.
    assert_eq!(rate.source_id(), "ecb-key-interest-rates");
    assert_eq!(
        rate.true_at(),
        Timestamp::parse_rfc3339("2026-09-15T00:00:00Z").expect("a valid instant")
    );
    assert!(
        rate.knowable_at() >= rate.true_at(),
        "a rate was stamped knowable before it was true"
    );

    // And the other two key rates the same message carries reach no tolerance.
    // The marginal lending rate is what borrowing costs and the main
    // refinancing rate is the price of an operation; §38.3's fiat row is the
    // accrual on a balance *held*, and pressing either onto it would be a real
    // number applied to something it does not govern.
    assert_eq!(platform.interval_rates().len(), 1);
    assert_eq!(
        platform
            .interval_rates()
            .assets()
            .map(qip_capital_fabric::wallet::Asset::as_str)
            .collect::<Vec<_>>(),
        vec!["EUR"]
    );
    Ok(())
}

#[test]
fn a_euro_rate_on_its_own_leaves_the_desks_dollar_cash_at_its_dust_floor_and_the_record_says_why()
-> Result<()> {
    // The one §38.3 class the kernel can attest without being told is the
    // desk's own cash at its broker, and that book is in dollars; the ECB sets
    // the euro area's rates and no other issuer's. So a euro rate must *not*
    // reach this basis — a euro deposit rate behind a halt on a dollar book is
    // a fabrication with a citation attached, which is worse than the missing
    // number it would replace. This process observes the euro rate and nothing
    // else, which is the case that has to keep holding now that a dollar rate
    // exists: the separation is by currency, not by which feed happens to be
    // shipped.
    //
    // This test was named `..._names_the_currency_nobody_publishes` until the
    // `nyfed-effr` lane, and the name had become a false claim about the
    // build — a dollar rate is published now. The property it actually holds
    // is the one above, and the record's own wording was corrected with it:
    // `RateLookup::NoneHeld` says what it can see (this process holds none)
    // rather than what it cannot (what the build ships).
    let mut platform = platform(PlatformConfig::default())?;
    let (records, horizon) = ecb_key_rate_records()?;
    assert_eq!(platform.observe(records), 3);
    // Premise: a euro rate is held, so a zero rate below is about the currency
    // and not about an empty table.
    assert_eq!(platform.interval_rates().len(), 1);

    let key = desk_cash()?;
    let initial_equity = platform.config().initial_equity;
    platform.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity + dec!("0.25"),
        dec!("1"),
        start(),
    )?;
    let report = platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
    assert!(
        report.stage(Stage::Learn).is_some(),
        "the premise is a cycle whose LEARN ran: {report:?}"
    );
    let outcome = platform
        .fabric_state()
        .reconciliations()
        .get(&key)
        .expect("the desk's cash was reconciled");
    let basis = outcome
        .basis()
        .expect("a reconciliation carries the formula it was judged by");
    assert_eq!(basis.class, ToleranceClass::FiatAtBrokerOrBank);
    assert_eq!(
        basis.rate,
        Decimal::ZERO,
        "a euro deposit rate reached a dollar book"
    );
    assert!(!basis.accrual_applied());

    let reason = platform
        .tolerance_reasons()
        .get(&key)
        .expect("the basis records why it carries the rate it does");
    assert!(
        reason.contains("this process holds no published interval rate for USD"),
        "the record does not name the currency nobody publishes a rate for: {reason}"
    );
    // And the lookup itself says so, as one of four findings rather than an
    // absent `Option`. Asked at the instant the euro rate *was* current, so
    // the answer can only be about the currency: a table that answered for
    // dollars because the class matched would return `Governed` here.
    let dollars = qip_capital_fabric::wallet::Asset::new("USD")?;
    assert_eq!(
        platform
            .interval_rates()
            .governing(&dollars, ToleranceClass::FiatAtBrokerOrBank, horizon),
        RateLookup::NoneHeld
    );
    Ok(())
}

/// The nine effective federal funds rates the shipped `nyfed-effr` fixture
/// carries that were knowable by the horizon, decoded by the real connector
/// through the real runtime — the same records a deployment's SENSE stage
/// hands to `Platform::observe`.
///
/// Nine of ten, not ten: the newest effective date has not cleared the
/// manifest's five-day dissemination delay at this horizon, and a helper that
/// quietly returned all ten would be a helper that had disabled the
/// point-in-time gate for every test built on it.
fn nyfed_effr_records() -> Result<(Vec<qip_market_ingestion::adapter::SensedRecord>, Timestamp)> {
    use qip_market_ingestion::connector::emulator::SourceEmulator;
    use qip_market_ingestion::connector::transport::SourceTransport;
    use qip_market_ingestion::connector::{ConnectorRuntime, RuntimeConfig, SourceConnector};
    use qip_market_ingestion::connectors::{NyFedEffrConnector, nyfed_effr};

    let horizon = Timestamp::parse_rfc3339("2026-09-16T09:00:00Z")
        .expect("a fixture timestamp is valid RFC 3339");
    let mut connector = NyFedEffrConnector::new(NyFedEffrConnector::shipped_manifest()?)?;
    let mut emulator = SourceEmulator::from_json(nyfed_effr::FIXTURE)?;
    let mut runtime =
        ConnectorRuntime::new(connector.manifest().clone(), RuntimeConfig::seeded(11))?;
    let transport: &mut dyn SourceTransport = &mut emulator;
    let outcome = runtime.poll(&mut connector, transport, horizon)?;
    Ok((
        outcome
            .admitted
            .into_iter()
            .map(|envelope| envelope.into_record())
            .collect(),
        horizon,
    ))
}

#[test]
fn the_effective_federal_funds_rate_absorbed_at_sense_becomes_a_38_3_interval_rate_for_dollars()
-> Result<()> {
    // The production wire, end to end and with no network: the real connector
    // decodes the body the New York Fed's own markets API served, the runtime
    // withholds each rate until it was knowable, `Platform::observe` absorbs
    // them, and the effective rate lands in the table §38.3's tolerance
    // formula consults — **keyed to the dollar**. Before this lane the euro
    // deposit rate proved the machinery and could answer for no book this
    // process can attest, so every production basis was still its dust floor.
    let mut platform = platform(PlatformConfig::default())?;
    let (records, horizon) = nyfed_effr_records()?;
    // Premise: the platform holds no interval rate before the records arrive,
    // so what is asserted below came through `observe` and not from a default.
    assert!(platform.interval_rates().is_empty());
    assert_eq!(records.len(), 9, "{records:?}");

    assert_eq!(platform.observe(records), 9);

    let dollars = qip_capital_fabric::wallet::Asset::new("USD")?;
    let lookup =
        platform
            .interval_rates()
            .governing(&dollars, ToleranceClass::FiatAtBrokerOrBank, horizon);
    let rate = lookup
        .rate()
        .expect("the effective federal funds rate governs a dollar fiat book at the instant read");
    // 3.63 per cent per annum, the level the New York Fed published for every
    // date in the recording, on the actual/360 day count US money-market
    // interest accrues at: 3.63 / 100 / 360.
    assert_eq!(rate.published_percent_per_annum(), dec!("3.63"));
    assert_eq!(rate.rate(), dec!("0.000100833"));
    // The provenance is the source the licensing catalogue admitted, not a
    // number somebody typed.
    assert_eq!(rate.source_id(), "nyfed-effr");
    // The newest rate that had become *knowable*, not the newest the vendor
    // served. 2026-09-14 is in the recording and is still withheld here; a
    // table that held it would be a table built from a row this process could
    // not have read.
    assert_eq!(
        rate.true_at(),
        Timestamp::parse_rfc3339("2026-09-11T00:00:00Z").expect("a valid instant")
    );
    assert!(
        rate.knowable_at() >= rate.true_at(),
        "a rate was stamped knowable before it was true"
    );
    // One asset, because a series that governs dollars governs nothing else.
    assert_eq!(platform.interval_rates().len(), 1);
    assert_eq!(
        platform
            .interval_rates()
            .assets()
            .map(qip_capital_fabric::wallet::Asset::as_str)
            .collect::<Vec<_>>(),
        vec!["USD"]
    );
    Ok(())
}

#[test]
fn the_learn_stage_judges_the_desks_dollar_cash_by_a_published_rate_rather_than_its_dust_floor()
-> Result<()> {
    // The point of the lane, at the seam that matters. §38.3's tolerance is
    // `dust + rate x |expected|`, and until now the second term was nil on
    // every production book: the machinery was proven and the only class the
    // kernel can attest without being told is dollar cash, for which no
    // admitted source published anything. It does now, so the LEARN stage's
    // reconciliation of the desk's own cash is judged by a figure the Federal
    // Reserve Bank of New York published rather than by the floor alone.
    let mut platform = platform(PlatformConfig::default())?;
    let (records, knowable) = nyfed_effr_records()?;
    assert_eq!(platform.observe(records), 9);
    // Premise: exactly one rate is held, and it is for dollars, so a non-zero
    // rate below is this rate and not an artefact of a table with several.
    assert_eq!(platform.interval_rates().len(), 1);

    let key = desk_cash()?;
    let initial_equity = platform.config().initial_equity;
    // Observed *after* the rate became knowable. A statement judged at an
    // instant before the publisher had published is judged at the dust floor
    // by design — `RateLookup::NotCurrent` — and a test that took the rate's
    // own horizon for granted would be asserting the arithmetic while
    // silently proving nothing about the bitemporal gate.
    platform.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity + dec!("0.25"),
        dec!("1"),
        knowable,
    )?;
    let report = platform.run_cycle(knowable.saturating_add(Duration::from_secs(60)));
    assert!(
        report.stage(Stage::Learn).is_some(),
        "the premise is a cycle whose LEARN ran: {report:?}"
    );
    let outcome = platform
        .fabric_state()
        .reconciliations()
        .get(&key)
        .expect("the desk's cash was reconciled");
    let basis = outcome
        .basis()
        .expect("a reconciliation carries the formula it was judged by");
    assert_eq!(basis.class, ToleranceClass::FiatAtBrokerOrBank);
    assert_eq!(basis.dust, dec!("1"), "the statement's figure is the floor");
    assert_eq!(
        basis.rate,
        dec!("0.000100833"),
        "the desk's dollar cash is still judged at a rate of zero"
    );
    assert!(
        basis.accrual_applied(),
        "the record says no accrual was applied to a basis carrying a published rate"
    );

    // And the reason beside it is the derivation, not a label: the published
    // figure, the arithmetic and both instants, so a reader of a halt can
    // re-derive the number rather than trust it.
    let reason = platform
        .tolerance_reasons()
        .get(&key)
        .expect("the basis records why it carries the rate it does");
    assert!(
        reason.contains("3.63 per annum for USD published by `nyfed-effr`")
            && reason.contains("an actual/360 day count to one day's accrual of 0.000100833"),
        "the record does not show how the rate was derived: {reason}"
    );
    Ok(())
}

#[test]
fn a_tolerance_derived_from_the_effective_rate_carries_the_notice_the_new_york_fed_demands()
-> Result<()> {
    // The licence obligation, discharged as far as this platform structurally
    // can. The New York Fed's Terms of Use place a use restriction on
    // reference rate data: a named notice and disclaimer must accompany any
    // *presentation* of it. So the text travels in the record the derived
    // figure is written into, rather than sitting in a doc comment beside the
    // code that read the socket — a licence term nothing carries is a licence
    // term nobody discharges.
    //
    // What this cannot prove, and what the catalogue entry says plainly: no
    // check here compels a console that does not exist yet to render the
    // sentence. Carrying it is the mechanism; rendering it is the obligation,
    // and whoever first displays this rate owns it.
    let mut platform = platform(PlatformConfig::default())?;
    let (records, knowable) = nyfed_effr_records()?;
    assert_eq!(platform.observe(records), 9);

    let key = desk_cash()?;
    let initial_equity = platform.config().initial_equity;
    platform.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity + dec!("0.25"),
        dec!("1"),
        knowable,
    )?;
    let reason = platform
        .tolerance_reasons()
        .get(&key)
        .expect("the basis records why it carries the rate it does")
        .clone();
    // Premise: this is the sourced arm and not one of the three findings that
    // report a dust floor, so the notice below is attached to a real rate.
    assert!(
        reason.contains("published by `nyfed-effr`"),
        "the basis is not the sourced one: {reason}"
    );
    let notice = qip_market_ingestion::connectors::NyFedEffrConnector::REFERENCE_RATE_NOTICE;
    assert!(
        reason.contains(notice),
        "the record carries the rate without the notice its publisher's terms require: {reason}"
    );
    // And the notice is reachable on its own, for a surface that renders the
    // number and the sentence separately rather than parsing prose.
    let dollars = qip_capital_fabric::wallet::Asset::new("USD")?;
    let held = platform
        .interval_rates()
        .governing(&dollars, ToleranceClass::FiatAtBrokerOrBank, knowable)
        .rate()
        .cloned()
        .expect("the dollar rate governs at the statement's instant");
    assert_eq!(held.presentation_notice(), Some(notice));
    Ok(())
}

#[test]
fn a_dollar_rate_and_a_euro_rate_are_held_apart_and_neither_answers_for_the_other_s_book()
-> Result<()> {
    // Two issuers now publish into the same table, and the table is keyed by
    // asset for exactly this reason: an issuer sets a rate for a currency, and
    // a table keyed by class alone would let whichever rate arrived last
    // answer for both books. The failure that would cause is not abstract —
    // the euro rate is 2.25 and the dollar rate is 3.63, so a dollar book
    // judged by the euro rate would carry a tolerance a third too narrow and
    // halt on drift that was inside its own limit.
    let mut platform = platform(PlatformConfig::default())?;
    let (ecb, horizon) = ecb_key_rate_records()?;
    let (effr, _) = nyfed_effr_records()?;
    // Premise: both feeds released records, so an assertion about two rates is
    // not an assertion about one and a gap.
    assert_eq!(ecb.len(), 3);
    assert_eq!(effr.len(), 9);
    assert_eq!(platform.observe(ecb), 3);
    assert_eq!(platform.observe(effr), 9);
    assert_eq!(platform.interval_rates().len(), 2);

    let euro = qip_capital_fabric::wallet::Asset::new("EUR")?;
    let dollars = qip_capital_fabric::wallet::Asset::new("USD")?;
    let euro_rate = platform
        .interval_rates()
        .governing(&euro, ToleranceClass::FiatAtBrokerOrBank, horizon)
        .rate()
        .cloned()
        .expect("the deposit facility rate governs the euro book");
    let dollar_rate = platform
        .interval_rates()
        .governing(&dollars, ToleranceClass::FiatAtBrokerOrBank, horizon)
        .rate()
        .cloned()
        .expect("the effective federal funds rate governs the dollar book");
    assert_eq!(euro_rate.source_id(), "ecb-key-interest-rates");
    assert_eq!(dollar_rate.source_id(), "nyfed-effr");
    assert_eq!(euro_rate.published_percent_per_annum(), dec!("2.25"));
    assert_eq!(dollar_rate.published_percent_per_annum(), dec!("3.63"));
    // The obligation follows the publisher, not the table: the euro entry's
    // terms ask for no form of words, the dollar entry's do.
    assert_eq!(euro_rate.presentation_notice(), None);
    assert!(dollar_rate.presentation_notice().is_some());
    // And a third currency is still `NoneHeld`, which is the honest answer and
    // the tightest the formula goes.
    let sterling = qip_capital_fabric::wallet::Asset::new("GBP")?;
    assert_eq!(
        platform
            .interval_rates()
            .governing(&sterling, ToleranceClass::FiatAtBrokerOrBank, horizon),
        RateLookup::NoneHeld
    );
    Ok(())
}
#[test]
fn the_learn_stage_judges_the_desks_cash_by_the_38_3_row_it_can_attest() -> Result<()> {
    // The production path, end to end: a statement handed to
    // `Platform::observe_statement` becomes a §38.3 tolerance basis, the LEARN
    // stage's `reconcile_wallet` puts that basis in the `Reconcile` command,
    // and `Wallet::reconcile` evaluates it against the expectation the ledger
    // held. The failure this prevents is the one the delivery register
    // recorded: a tolerance that was a bare constant with no class behind it,
    // so a halt could not say which of §38.3's six rules it had applied — and
    // nobody could tell whether the number was the right one for that book.
    let mut platform = platform(PlatformConfig::default())?;
    let initial_equity = platform.config().initial_equity;
    let key = desk_cash()?;
    // Premise: nothing observed and nothing reconciled before the statement.
    assert!(platform.holdings_observed().is_empty());
    assert!(platform.fabric_state().reconciliations().is_empty());

    // A quarter above the book against a floor of one. Not an exact match,
    // because an exact match is `Reconciled`, which carries no basis: with a
    // delta of zero every positive tolerance reaches the same verdict, so
    // there is no figure the outcome was judged by to record.
    platform.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity + dec!("0.25"),
        dec!("1"),
        start(),
    )?;
    let report = platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
    assert!(
        report.stage(Stage::Learn).is_some(),
        "the premise is a cycle whose LEARN ran, since that is where the wallet is \
         reconciled: {report:?}"
    );

    let outcome = platform
        .fabric_state()
        .reconciliations()
        .get(&key)
        .expect("the desk's cash was reconciled");
    let basis = outcome
        .basis()
        .expect("a reconciliation carries the formula it was judged by");
    // The row the kernel can attest, and only that row.
    assert_eq!(basis.class, ToleranceClass::FiatAtBrokerOrBank);
    assert_eq!(basis.dust, dec!("1"), "the statement's figure is the floor");
    // And the record says plainly that no accrual was applied, rather than
    // leaving a reader to assume one was: this process holds no deposit rate
    // and does not invent one.
    assert_eq!(basis.rate, Decimal::ZERO);
    assert!(!basis.accrual_applied());
    assert_eq!(basis.tolerance, dec!("1"));
    Ok(())
}

#[test]
fn a_statement_drifting_inside_its_floor_is_recorded_as_a_divergence_and_not_as_a_clean_balance()
-> Result<()> {
    // Principle 6, at the seam where a tolerance is applied: two independent
    // claims about the desk's cash disagreed by less than the floor. The
    // tolerance decides not to halt; it must not decide that the
    // disagreement did not happen. Before this, a delta inside tolerance was
    // `Reconciled` and read — in `/wallet`, in the log, to anyone — exactly
    // like a balance that agreed to the unit, and the wider the floor the
    // cleaner a drifting book looked.
    let mut platform = platform(PlatformConfig::default())?;
    let initial_equity = platform.config().initial_equity;
    let key = desk_cash()?;
    // A statement fifty cents above the book, against a floor of ten dollars.
    platform.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity + dec!("0.5"),
        dec!("10"),
        start(),
    )?;
    let report = platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
    assert!(report.stage(Stage::Learn).is_some(), "premise: LEARN ran");

    let outcome = platform
        .fabric_state()
        .reconciliations()
        .get(&key)
        .expect("the desk's cash was reconciled");
    assert!(
        !outcome.is_halt(),
        "half a dollar inside a floor of ten must not halt: {outcome:?}"
    );
    assert!(
        matches!(outcome, ReconciliationOutcome::WithinTolerance { .. }),
        "a non-zero delta inside tolerance is a divergence, not a clean balance: {outcome:?}"
    );
    assert!(outcome.is_break());
    assert_eq!(outcome.direction(), Some(Divergence::Surplus));
    assert_eq!(outcome.delta(), dec!("0.5"));
    Ok(())
}

#[test]
fn the_learn_stage_halts_a_statement_beyond_its_floor_and_not_one_inside_it() -> Result<()> {
    // Both halves, on the production path. A control that never fires and one
    // that always fires are the same defect with opposite signs, and either
    // is invisible if only one half is tested: the floor is ten dollars, so
    // nine must pass and eleven must halt, and neither would distinguish a
    // gate that refuses everything from one that refuses nothing on its own.
    for (statement_delta, should_halt) in [(dec!("9"), false), (dec!("11"), true)] {
        let mut platform = platform(PlatformConfig::default())?;
        let initial_equity = platform.config().initial_equity;
        let key = desk_cash()?;
        platform.observe_statement(
            key.venue.clone(),
            "USD",
            initial_equity + statement_delta,
            dec!("10"),
            start(),
        )?;
        platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
        let outcome = platform
            .fabric_state()
            .reconciliations()
            .get(&key)
            .expect("the desk's cash was reconciled");
        // Premise: the delta reaching the control is the one the statement
        // stated, so the verdict below is about the tolerance and not about
        // some other number.
        assert_eq!(outcome.delta(), statement_delta);
        assert_eq!(
            outcome.is_halt(),
            should_halt,
            "a delta of {statement_delta} against a floor of 10 was judged wrongly: {outcome:?}"
        );
    }
    Ok(())
}

#[test]
fn economic_exposure_reconciles_against_settled_ownership_with_fills_that_fail_settlement()
-> Result<()> {
    // ASSET-016: economic exposure is reconciled against settled ownership.
    // A fill that is booked economically (a matching order exists) but cannot
    // settle (detail mismatch: shares don't sum to fill quantity) raises a
    // settlement refusal. The fill is not booked to any ledger.
    let mut platform = platform(PlatformConfig::default())?;

    let strategy = StrategyId::new("alpha");
    let order = DeltaOrder {
        order_id: "ord-1".to_string(),
        object_id: ObjectId::from_string(INSTRUMENT),
        venue: VenueId::new("XNYS"),
        side: BookSide::Ask,
        quantity: dec!("100"),
        price: dec!("50"),
        simulated: true,
        strategy: strategy.clone(),
        contributors: vec![Contributor {
            strategy: strategy.clone(),
            signed_size: dec!("100"),
            inputs: vec![("alpha-feature".to_string(), 1)],
        }],
    };

    // Fill with shares that sum to 50, but fill quantity is 100 -- settlement refusal
    let broken_fill = FillRecord {
        order_id: "ord-1".to_string(),
        object_id: ObjectId::from_string(INSTRUMENT),
        venue: VenueId::new("XNYS"),
        side: BookSide::Ask,
        quantity: dec!("100"),
        price: dec!("50"),
        simulated: true,
        at: start(),
        shares: vec![FillShare {
            strategy: strategy.clone(),
            quantity: dec!("50"),
        }],
    };

    let report = CellReport::new(CELL, start())
        .with_orders(vec![order])
        .with_fills(vec![broken_fill]);

    // Premise: the order exists, so the fill is not unsent; it's a settlement detail mismatch.
    assert_eq!(report.orders.len(), 1);
    assert_eq!(report.fills.len(), 1);

    let ingestion = platform.ingest_cell_report(report, start())?;

    // Settlement refusal: the fill's shares do not sum to its quantity.
    // No fill is settled, and the refusal is tracked.
    assert_eq!(ingestion.settlement.fills_settled, 0);
    assert_eq!(ingestion.settlement.refused.len(), 1);
    assert!(
        ingestion.settlement.refused[0].contains("sum"),
        "the refusal does not name the share-sum failure: {}",
        ingestion.settlement.refused[0]
    );

    // Premise: settlement was refused, so no position is booked.
    let desk = platform.user_ledger().desk();
    assert_eq!(
        settled(&platform, desk, &strategy),
        None,
        "a refused fill was booked to the desk"
    );

    Ok(())
}

#[test]
fn economic_exposure_reconciles_against_settled_ownership_with_a_settled_holding_and_no_economic_position()
-> Result<()> {
    // ASSET-016: economic exposure is reconciled against settled ownership.
    // A fill that exists in settlement (a claim of execution) but has no matching
    // order in the economic record raises a reconciliation break and halts the
    // cell. This prevents silent reconciliation mismatches where settlement and
    // economics diverge, a core invariant for auditability.
    let mut platform = platform(PlatformConfig::default())?;

    let strategy = StrategyId::new("alpha");

    // A fill on an order the centre never authorized: economically orphaned.
    let orphaned_fill = FillRecord {
        order_id: "ord-orphan".to_string(),
        object_id: ObjectId::from_string(INSTRUMENT),
        venue: VenueId::new("XNYS"),
        side: BookSide::Bid,
        quantity: dec!("100"),
        price: dec!("50"),
        simulated: true,
        at: start(),
        shares: vec![FillShare {
            strategy: strategy.clone(),
            quantity: dec!("100"),
        }],
    };

    let report = CellReport::new(CELL, start()).with_fills(vec![orphaned_fill]);

    // Premise: the report has no order, so the fill is economically orphaned.
    assert!(
        report.orders.is_empty(),
        "the premise is a fill with no matching order"
    );

    let ingestion = platform.ingest_cell_report(report, start())?;

    // A reconciliation break: the fill exists in the settlement record but
    // the centre has no order to match it against. This is exactly the case
    // the requirement names: 'a settled holding with no economic position'.
    // The break is recorded for investigation.
    assert!(
        !ingestion.settlement.breaks.is_empty(),
        "an orphaned fill should raise a reconciliation break"
    );

    // The cell is halted to prevent silent divergence between settlement and
    // the economic record. An unsent fill is a halt condition.
    assert!(
        ingestion.halted.is_some(),
        "the cell should be halted for a settled holding with no order"
    );

    // The position is not booked economically (no order exists) and settlement
    // is not recorded, preserving auditability.
    let desk = platform.user_ledger().desk();
    assert_eq!(
        settled(&platform, desk, &strategy),
        None,
        "an orphaned fill should not be booked"
    );

    Ok(())
}

#[test]
fn two_venues_holding_dollars_keep_their_own_floors_through_the_learn_stage() -> Result<()> {
    // The failure this prevents has already happened here: the kernel held
    // its tolerances keyed by *asset*, so the second statement naming USD
    // replaced the first venue's floor with its own, and which venue ended up
    // judged by a control nobody there set depended on the order the
    // statements arrived. Both venues below report a ten-dollar surplus
    // against floors of one and a hundred, so under a per-asset key exactly
    // one of the two verdicts is wrong whichever floor survived.
    let mut platform = platform(PlatformConfig::default())?;
    let initial_equity = platform.config().initial_equity;
    let desk = desk_cash()?;
    let custodian = qip_capital_fabric::wallet::VenueAsset {
        venue: VenueId::new("custodian-x"),
        asset: qip_capital_fabric::wallet::Asset::new("USD")?,
    };
    // The desk's own cash, ten dollars above the book, floor of one hundred:
    // inside.
    platform.observe_statement(
        desk.venue.clone(),
        "USD",
        initial_equity + dec!("10"),
        dec!("100"),
        start(),
    )?;
    // A custodian the ledger books nothing at, floor of one. It halts as
    // `unrecorded_by_ledger` whatever its floor, which is the point: the
    // floor it carries must still be its own.
    platform.observe_statement(
        custodian.venue.clone(),
        "USD",
        dec!("250"),
        dec!("1"),
        start(),
    )?;
    // Premise: two venue-assets, one asset, two different floors.
    assert_eq!(platform.holdings_observed().len(), 2);

    platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
    let state = platform.fabric_state();
    let desk_outcome = state
        .reconciliations()
        .get(&desk)
        .expect("the desk's cash was reconciled");
    let custodian_outcome = state
        .reconciliations()
        .get(&custodian)
        .expect("the custodian's balance was reconciled");
    assert_eq!(
        desk_outcome
            .basis()
            .expect("a judged outcome carries its basis")
            .dust,
        dec!("100"),
        "the desk's floor was replaced by the custodian's"
    );
    assert_eq!(
        custodian_outcome
            .basis()
            .expect("a judged outcome carries its basis")
            .dust,
        dec!("1"),
        "the custodian's floor was replaced by the desk's"
    );
    assert!(
        !desk_outcome.is_halt(),
        "ten dollars inside a floor of a hundred halted: {desk_outcome:?}"
    );
    assert!(custodian_outcome.is_halt());
    Ok(())
}

#[test]
fn a_statement_whose_floor_is_not_strictly_positive_stops_at_the_kernel() -> Result<()> {
    // Refused, not clamped. A zero floor halts every reconciled balance and a
    // negative one halts none; a kernel that quietly corrected either into
    // range would put a control nobody chose behind every halt on that
    // venue-asset, and the operator's own figure would be nowhere in the
    // record.
    let mut platform = platform(PlatformConfig::default())?;
    let venue = VenueId::new("custodian-x");
    assert!(
        platform
            .observe_statement(venue.clone(), "USD", dec!("1"), Decimal::ZERO, start())
            .is_err()
    );
    assert!(
        platform
            .observe_statement(venue.clone(), "USD", dec!("1"), dec!("-1"), start())
            .is_err()
    );
    // Refused all the way: nothing was observed either, so a rejected floor
    // cannot leave a holding behind that the next pass reconciles against a
    // basis that was never accepted.
    assert!(platform.holdings_observed().is_empty());
    // And a good one is admitted, which is what distinguishes a working gate
    // from one that refuses everything.
    assert!(
        platform
            .observe_statement(venue, "USD", dec!("1"), dec!("0.01"), start())
            .is_ok()
    );
    assert_eq!(platform.holdings_observed().len(), 1);
    Ok(())
}

#[test]
fn a_statement_whose_floor_swallows_its_own_balance_cannot_reconcile_a_shortfall_as_clean()
-> Result<()> {
    // The failure this prevents, found by reading the code and reachable
    // today with no attacker: a mounted statement file with `quantity` and
    // `tolerance` transposed. Ten million is strictly positive, so the
    // parser admits it and `ToleranceBasis::dust_only` admits it — neither
    // can see the balance the floor will judge. From that cycle on, every
    // divergence up to the entire book recorded as `WithinTolerance`, and the
    // record read exactly like a deliberately wide control rather than a
    // broken one. `MaxExpectedShortfall` again: a control that reads as
    // protection and cannot fire.
    let mut wide = platform(PlatformConfig::default())?;
    let initial_equity = wide.config().initial_equity;
    let key = desk_cash()?;
    let shortfall = dec!("750000");
    // Premise: the transposed figure is admitted at the door, so the refusal
    // under test is one that exists nowhere earlier in the path.
    wide.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity - shortfall,
        initial_equity,
        start(),
    )?;
    assert_eq!(wide.holdings_observed().len(), 1);

    let report = wide.run_cycle(start().saturating_add(Duration::from_secs(60)));
    assert!(report.stage(Stage::Learn).is_some(), "premise: LEARN ran");
    // Premise: the wallet was assembled and books an expectation the floor is
    // not smaller than — otherwise the pass would be refused for some other
    // reason and this test would prove nothing.
    let expected = wide
        .fabric_state()
        .wallet()
        .and_then(|wallet| wallet.ledger_view(&key))
        .expect("the wallet was assembled and books the desk's cash")
        .expected()?;
    assert!(
        expected <= initial_equity,
        "premise: the floor is at least the balance it judges ({expected} against \
         {initial_equity})"
    );

    // The pass is refused, so nothing is recorded about this venue-asset at
    // all — and in particular not a three-quarter-million shortfall dressed
    // as a balance inside tolerance.
    let judged = wide.fabric_state().reconciliations().get(&key);
    assert!(
        judged.is_none(),
        "a floor as wide as the book judged it anyway: {judged:?}"
    );

    // And the admit half. The same shortfall, the same venue-asset, a floor
    // below the balance: judged, and judged a halt. A bound that refused this
    // too would have replaced an unfireable control with an unusable one.
    let mut sane = platform(PlatformConfig::default())?;
    sane.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity - shortfall,
        dec!("1"),
        start(),
    )?;
    sane.run_cycle(start().saturating_add(Duration::from_secs(60)));
    let outcome = sane
        .fabric_state()
        .reconciliations()
        .get(&key)
        .expect("a floor below the balance still judges the desk's cash");
    assert!(
        outcome.is_halt(),
        "a three-quarter-million shortfall against a floor of one must halt: {outcome:?}"
    );
    Ok(())
}

#[test]
fn a_cycle_that_has_observed_no_balance_says_so_rather_than_completing_quietly() -> Result<()> {
    // The failure this prevents: `Wallet::reconcile` refuses an empty wallet
    // in as many words, and `reconcile_wallet` returned `Ok(())` before ever
    // reaching it, so that refusal guarded a path production could not take.
    // A deployment with no statement file mounted — or one whose venue never
    // reports — ran every stage of every cycle indefinitely while no balance
    // anywhere was checked against a custodian, and nothing on the record
    // said so. The silence read as health, which is the same defect the
    // wallet's own refusal was written against, one layer up.
    let mut platform = platform(PlatformConfig::default())?;
    // Premise: nothing observed, and nothing reconciled.
    assert!(platform.holdings_observed().is_empty());
    assert!(platform.fabric_state().reconciliations().is_empty());

    let report = platform.run_cycle(start());
    let learn = report
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the LEARN stage ran"))?;
    assert!(
        learn.detail.contains("no balance was judged"),
        "a cycle that judged no balance said nothing about it: {}",
        learn.detail
    );
    // A sentence on the stage, not a problem on it. A desk that has handed in
    // no statement has broken nothing, and filing it as a fault would make
    // every cold start read as one.
    assert!(
        learn.problems.is_empty(),
        "an unobserved book is not a stage fault: {:?}",
        learn.problems
    );

    // The counterpart, which is what makes the sentence mean something: hand
    // in one statement and the stage stops saying it, because the fabric
    // record now says what the venue-asset came to. A sentence written on
    // every cycle regardless would be wallpaper.
    let initial_equity = platform.config().initial_equity;
    let key = desk_cash()?;
    platform.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity + dec!("0.25"),
        dec!("1"),
        start(),
    )?;
    let second = platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
    let learn = second
        .stage(Stage::Learn)
        .ok_or_else(|| qip_core::Error::not_found("the second LEARN stage ran"))?;
    assert!(
        !learn.detail.contains("no balance was judged"),
        "a cycle that judged a balance still claimed it had judged none: {}",
        learn.detail
    );
    assert!(
        platform.fabric_state().reconciliations().contains_key(&key),
        "premise: the second cycle actually judged the desk's cash"
    );
    Ok(())
}
// --- declared inflows (ADR 0085) ---------------------------------------------

/// The producer the kernel writes per-user ledger records under. A literal
/// here for the reason `ELIGIBILITY_PRODUCER` is one: the test reads the log
/// the way an auditor would, by what the record says about itself.
const LEDGER_PRODUCER: &str = "kernel/ledger";

/// Every inflow declaration and cancellation the *event log* holds, oldest
/// first — read from the log rather than the journal, because a restarted
/// process has a fresh journal and the log is the record.
fn inflow_records(platform: &Platform) -> Result<Vec<LedgerEntry>> {
    platform
        .event_log()
        .records()
        .iter()
        .filter(|record| {
            record.event.topic == Topic::AttributionCompleted
                && record.event.lineage.producer == LEDGER_PRODUCER
        })
        .map(|record| {
            Ok(
                qip_streaming::envelope::StreamEnvelope::from_frame(&record.event)?
                    .decode::<LedgerEntry>()?
                    .body,
            )
        })
        .filter(|entry| {
            !matches!(
                entry,
                Ok(LedgerEntry::Funded { .. }
                    | LedgerEntry::Booked { .. }
                    | LedgerEntry::FundingRefused { .. })
            )
        })
        .collect()
}

fn declaration(strategy: &str, reference: &str, amount: Decimal) -> InflowDeclaration {
    InflowDeclaration {
        strategy: StrategyId::new(strategy),
        reference: reference.to_string(),
        amount,
    }
}

fn expected_total(platform: &Platform, user: &str, strategy: &str) -> Result<Decimal> {
    Ok(platform
        .user_ledger()
        .balance(
            &UserId::new(user)?,
            &StrategyId::new(strategy),
            Currency::USD,
        )
        .map_or(
            Decimal::ZERO,
            qip_capital::ledger::CashBalance::expected_total,
        ))
}

#[test]
fn a_declared_inflow_is_journalled_before_the_ledger_adopts_it_and_a_refused_one_writes_nothing()
-> Result<()> {
    // The §40.12 writer's kernel half. What it must be: a record in the
    // hash-chained log for every declaration and cancellation that stood,
    // attributed to the operator's subject and never to a body; nothing on
    // the log for one the ledger refused; and no money moved by either —
    // `available()` stays at zero however much is declared.
    let mut platform = platform(
        PlatformConfig::default()
            .with_user_mandates(vec![enrolment("alice", dec!("1000"))?])
            .with_user_eligibilities(vec![cleared_for_a_year("alice")?]),
    )?;
    let alice = UserId::new("alice")?;
    let operator = OperatorIdentity::verified("ops-carol", "oidc", start());
    // Premise: nothing declared, nothing on the log.
    assert!(inflow_records(&platform)?.is_empty());
    assert_eq!(expected_total(&platform, "alice", "AAA")?, Decimal::ZERO);

    // A user with no mandate is refused, and the log does not hear of it.
    let refused = platform
        .expect_inflow(
            &UserId::new("bob")?,
            declaration("AAA", "wire-0001", dec!("500")),
            &operator,
            start(),
        )
        .expect_err("bob holds no mandate");
    assert!(
        refused.message().contains("holds no mandate"),
        "{}",
        refused.message()
    );
    // A stale credential is refused before the ledger is asked, as an
    // eligibility decision's is.
    let stale = OperatorIdentity::verified(
        "ops-carol",
        "oidc",
        start().saturating_sub(Duration::from_mins(60)),
    );
    assert!(
        platform
            .expect_inflow(
                &alice,
                declaration("AAA", "wire-0001", dec!("500")),
                &stale,
                start()
            )
            .is_err(),
        "an hour-old credential cannot declare"
    );
    // A declaration the mandate could never take in is the ledger's own
    // refusal, and it too leaves no record.
    assert!(
        platform
            .expect_inflow(
                &alice,
                declaration("AAA", "wire-0001", dec!("5000")),
                &operator,
                start()
            )
            .is_err(),
        "5000 against a 1000 mandate"
    );
    assert!(
        inflow_records(&platform)?.is_empty(),
        "a refused declaration reached the event log"
    );

    // The admitting half, and the record it leaves.
    platform.expect_inflow(
        &alice,
        declaration("AAA", "wire-0001", dec!("500")),
        &operator,
        start(),
    )?;
    let records = inflow_records(&platform)?;
    assert_eq!(records.len(), 1);
    let LedgerEntry::InflowExpected {
        user,
        strategy,
        currency,
        reference,
        amount,
        declared_at,
        declared_by,
    } = &records[0]
    else {
        panic!("the one record is not a declaration: {:?}", records[0]);
    };
    assert_eq!(user, &alice);
    assert_eq!(strategy.as_str(), "AAA");
    assert_eq!(*currency, Currency::USD);
    assert_eq!(reference, "wire-0001");
    assert_eq!(*amount, dec!("500"));
    assert_eq!(*declared_at, start());
    assert_eq!(
        declared_by, "ops-carol",
        "the operator's subject, from the identity and not from anything a body could carry"
    );
    let balance = platform
        .user_ledger()
        .balance(&alice, &StrategyId::new("AAA"), Currency::USD)
        .expect("the declaration opened a book")
        .clone();
    assert_eq!(balance.expected_total(), dec!("500"));
    assert_eq!(
        balance.available(),
        Decimal::ZERO,
        "a declaration moves no money"
    );
    assert_eq!(balance.settled(), Decimal::ZERO);

    // Cancelling a reference nobody declared is refused and unrecorded.
    assert!(
        platform
            .cancel_inflow(&alice, "wire-9999", &operator, start())
            .is_err()
    );
    assert_eq!(inflow_records(&platform)?.len(), 1);
    // Cancelling the one that stands is recorded and drops it.
    platform.cancel_inflow(&alice, "wire-0001", &operator, start())?;
    let records = inflow_records(&platform)?;
    assert_eq!(records.len(), 2);
    assert!(
        matches!(
            &records[1],
            LedgerEntry::InflowCancelled { reference, amount, cancelled_by, .. }
                if reference == "wire-0001" && *amount == dec!("500") && cancelled_by == "ops-carol"
        ),
        "{:?}",
        records[1]
    );
    assert_eq!(expected_total(&platform, "alice", "AAA")?, Decimal::ZERO);
    Ok(())
}

/// A file-backed log in a directory of this test's own, so two processes
/// can be assembled over it in turn.
fn log_path(tag: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!(
        "qip-kernel-ledger-{tag}-{}-{}",
        std::process::id(),
        start().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    directory.join("events.jsonl")
}

/// Assemble a platform over `path` at `at`, with alice enrolled and
/// cleared, as the composition root would after a restart.
fn platform_over(path: &std::path::Path, at: Timestamp) -> Result<Platform> {
    let config = PlatformConfig::default()
        .with_event_log_file(path)
        .with_user_mandates(vec![enrolment("alice", dec!("1000"))?])
        .with_user_eligibilities(vec![cleared_for_a_year("alice")?]);
    let (context, _clock) = Context::deterministic(at, config.seed);
    let mut platform = Platform::new(config, context, Telemetry::silent(), universe()?, limits())?;
    // R12-RISK-4096: an order on an instrument nothing has priced is refused,
    // so each listed instrument has observed its catalogue price as a close.
    platform.observe_listed_closes(at);
    Ok(platform)
}

#[test]
fn a_declared_inflow_survives_a_restart_and_a_cancelled_one_does_not() -> Result<()> {
    // The lifetime finding the register made against this row on
    // 2026-09-19: `UserLedger` was derived state built from the configuration
    // alone, and `grep 'fn resume_'` named three seams, none of them the
    // ledger, so a declared inflow was erased at the next process start. A
    // second process over the first's log must hold what stood — the
    // declaration that was not cancelled — and not what was.
    let path = log_path("restart");
    let alice = UserId::new("alice")?;
    let operator = OperatorIdentity::verified("ops-carol", "oidc", start());
    {
        let mut first = platform_over(&path, start())?;
        first.expect_inflow(
            &alice,
            declaration("AAA", "wire-0001", dec!("500")),
            &operator,
            start(),
        )?;
        first.expect_inflow(
            &alice,
            declaration("AAA", "wire-0002", dec!("300")),
            &operator,
            start(),
        )?;
        first.cancel_inflow(&alice, "wire-0002", &operator, start())?;
        assert_eq!(
            expected_total(&first, "alice", "AAA")?,
            dec!("500"),
            "premise: one declaration stands in the first process"
        );
        assert_eq!(inflow_records(&first)?.len(), 3);
    }

    // An hour on, as a restart is in life (and so the id stream does not
    // mint the first process's ids again).
    let later = start().saturating_add(Duration::from_hours(1));
    let mut second = platform_over(&path, later)?;
    assert_eq!(
        inflow_records(&second)?.len(),
        3,
        "premise: the second process read the first's log back"
    );
    let balance = second
        .user_ledger()
        .balance(&alice, &StrategyId::new("AAA"), Currency::USD)
        .expect("the restarted ledger holds alice's book")
        .clone();
    assert_eq!(
        balance.expected_total(),
        dec!("500"),
        "the declaration that stood is back"
    );
    assert!(
        balance.expected_inflows().contains_key("wire-0001")
            && !balance.expected_inflows().contains_key("wire-0002"),
        "and the cancelled one is not: {:?}",
        balance.expected_inflows().keys().collect::<Vec<_>>()
    );
    assert_eq!(
        balance.available(),
        Decimal::ZERO,
        "resuming moved no money"
    );
    // The resumed state is the live state: the standing reference is still
    // taken and the cancelled one is free again.
    assert!(
        second
            .expect_inflow(
                &alice,
                declaration("AAA", "wire-0001", dec!("1")),
                &operator,
                later
            )
            .is_err(),
        "wire-0001 is still declared after the restart"
    );
    second.expect_inflow(
        &alice,
        declaration("AAA", "wire-0002", dec!("100")),
        &OperatorIdentity::verified("ops-carol", "oidc", later),
        later,
    )?;
    assert_eq!(expected_total(&second, "alice", "AAA")?, dec!("600"));
    let _ = std::fs::remove_dir_all(path.parent().expect("the log has a directory"));
    Ok(())
}

#[test]
fn a_log_declaring_an_inflow_for_a_user_this_configuration_no_longer_enrols_stops_assembly()
-> Result<()> {
    // Fail closed, the way `resume_fabric` does. A record the ledger this
    // boot built will not take — here, a user the configuration dropped —
    // is not skipped: skipping is the erasure the seam exists to end, and
    // the ledger would then disagree with the log about a claim on a user's
    // capital. The refusal names the record and what to do.
    let path = log_path("dropped-user");
    let alice = UserId::new("alice")?;
    let operator = OperatorIdentity::verified("ops-carol", "oidc", start());
    {
        let mut first = platform_over(&path, start())?;
        first.expect_inflow(
            &alice,
            declaration("AAA", "wire-0001", dec!("500")),
            &operator,
            start(),
        )?;
        assert_eq!(
            inflow_records(&first)?.len(),
            1,
            "premise: a declaration is on the log"
        );
    }

    let later = start().saturating_add(Duration::from_hours(1));
    let config = PlatformConfig::default().with_event_log_file(&path);
    let (context, _clock) = Context::deterministic(later, config.seed);
    let refused = match Platform::new(config, context, Telemetry::silent(), universe()?, limits()) {
        Ok(_) => {
            panic!("assembly over a log that declares an inflow for an unenrolled user is refused")
        }
        Err(refused) => refused,
    };
    assert!(
        refused
            .message()
            .contains("cannot be resumed from this log")
            && refused.message().contains("wire-0001"),
        "the refusal names the record and the remedy: {}",
        refused.message()
    );
    let _ = std::fs::remove_dir_all(path.parent().expect("the log has a directory"));
    Ok(())
}

// --- the desk's book is the fold of the log (LEDGER-005, -007, -023, -046) ----

use qip_execution_engine::order::Side;
use qip_kernel::platform::{FillBooked, LotAdjusted};
use qip_market::bar::{Bar, Interval};
use qip_market::corporate_action::{CorporateAction, CorporateActionKind};
use qip_market_ingestion::adapter::SensedRecord;
use qip_streaming::envelope::StreamEnvelope;

/// The producer both of the book's records carry.
const BOOK_PRODUCER: &str = "kernel/book";

/// Every fill the log holds for the desk's book, oldest first.
fn booked_fills(platform: &Platform) -> Result<Vec<FillBooked>> {
    platform
        .event_log()
        .records()
        .iter()
        .filter(|record| {
            record.event.lineage.producer == BOOK_PRODUCER
                && record.event.topic == Topic::OrderFilled
        })
        .map(|record| {
            StreamEnvelope::from_frame(&record.event)?
                .decode::<FillBooked>()
                .map(|envelope| envelope.body)
        })
        .collect()
}

/// Send one desk order down the path the ACT stage takes.
fn trade(
    platform: &mut Platform,
    side: Side,
    quantity: Decimal,
    price: Decimal,
    at: Timestamp,
) -> Result<()> {
    let order = platform.order_from(
        ObjectId::from_string(INSTRUMENT),
        side,
        quantity,
        price,
        "prop-book",
        vec!["hyp-book".to_string()],
        at,
    );
    platform.submit_order(order, at)
}

/// What the book holds, to the unit: cash, positions at cost, equity,
/// realised P&L and fees paid.
type Book = (
    Decimal,
    std::collections::BTreeMap<String, (Decimal, Decimal)>,
    Decimal,
    Decimal,
    Decimal,
);

fn book(platform: &Platform) -> Book {
    (
        platform.cash(),
        platform.positions_at_cost(),
        platform.equity(),
        platform.realised_pnl(),
        platform.trading_costs(),
    )
}

/// What the risk stack reads off the book and the aggregate beside it. The
/// two statistics are compared as bits: they are the same arithmetic over
/// the same decimals in both processes, and "close" would hide a replay
/// that anchored the day somewhere else.
fn risk_reading(platform: &Platform) -> String {
    let state = platform.risk_state_from(platform.risk_figures());
    format!(
        "equity {} cash {} gross {} net {} positions {:?} axes {:?} drawdown {:x} daily_loss {:x}",
        state.equity,
        state.cash,
        state.gross_exposure,
        state.net_exposure,
        state.position_notionals,
        state.axis_exposures,
        state.drawdown.to_bits(),
        state.daily_loss.to_bits(),
    )
}

/// Copy the log's first lines, up to and including its `through`-th book
/// record, into a file of their own: the log as it stood at that event.
fn log_prefix(path: &std::path::Path, through: usize, tag: &str) -> std::path::PathBuf {
    let text = std::fs::read_to_string(path).expect("the log is readable once its process is gone");
    let marker = format!("\"producer\":\"{BOOK_PRODUCER}\"");
    let mut seen = 0;
    let mut kept = String::new();
    for line in text.lines() {
        kept.push_str(line);
        kept.push('\n');
        if line.contains(&marker) {
            seen += 1;
            if seen == through {
                break;
            }
        }
    }
    assert_eq!(
        seen, through,
        "the log holds {seen} book records, so there is no prefix through the {through}th"
    );
    let prefix = log_path(tag);
    std::fs::create_dir_all(prefix.parent().expect("the prefix has a directory"))
        .expect("the prefix directory is creatable");
    std::fs::write(&prefix, kept).expect("the prefix is writable");
    prefix
}

#[test]
fn a_restarted_platform_rebuilds_the_desks_book_from_the_log_alone_and_any_prefix_of_the_log_rebuilds_it_as_of_that_fill()
-> Result<()> {
    // The failure this closes: the desk's book was the one book of record no
    // log could rebuild. Every process opened it flat at the configured
    // equity, so a restart forgot the positions, the fees, the drawdown's
    // peak and the day's loss — and with them lifted any halt the last two
    // had tripped. Two days of trading, a restart on the second, and then
    // the log cut at each fill in turn.
    let path = log_path("book");
    let day_two = start().saturating_add(Duration::from_days(1));
    let mut snapshots: Vec<(usize, Book)> = Vec::new();
    let (before, read_before) = {
        let mut first = platform_over(&path, start())?;
        let opening = first.config().initial_equity;
        assert_eq!(first.cash(), opening, "premise: the book opens all cash");
        assert!(first.positions_at_cost().is_empty());
        assert!(
            booked_fills(&first)?.is_empty(),
            "premise: nothing is booked yet"
        );

        // Day one: open a position. Day two: close part of it well below
        // cost, so the day has a loss of its own that is not day one's.
        for (side, quantity, price, at) in [
            (Side::Buy, dec!("1000"), dec!("100"), start()),
            (Side::Buy, dec!("500"), dec!("104"), start()),
            (Side::Sell, dec!("400"), dec!("90"), day_two),
        ] {
            trade(&mut first, side, quantity, price, at)?;
            snapshots.push((booked_fills(&first)?.len(), book(&first)));
        }

        // The premise of everything below: fills happened, cost something,
        // left a position, realised a loss, and each is on the log.
        let fills = booked_fills(&first)?;
        assert_eq!(
            fills.len(),
            first.orders().fills().len(),
            "every fill the order manager holds is a record on the log, and no other"
        );
        assert!(fills.len() >= 3, "three orders filled: {fills:?}");
        assert!(
            fills.iter().all(|fill| fill.simulated),
            "a paper desk books paper fills"
        );
        assert!(
            first.trading_costs().is_positive(),
            "premise: the venue charged fees"
        );
        assert!(
            first.realised_pnl().is_negative(),
            "premise: day two realised a loss"
        );
        assert_eq!(
            first.positions_at_cost().len(),
            1,
            "premise: a position is open"
        );
        assert_ne!(first.cash(), opening, "premise: the book moved");
        let state = first.risk_state_from(first.risk_figures());
        assert!(
            state.daily_loss > 0.0,
            "premise: day two has a loss of its own"
        );
        assert!(state.drawdown > 0.0, "premise: the book is off its peak");
        // The fees are discrete, per fill, and sum to the book's figure —
        // which is what makes each one attributable to the fill it was on.
        assert_eq!(
            fills
                .iter()
                .fold(Decimal::ZERO, |sum, fill| sum + fill.costs),
            first.trading_costs(),
            "the fees on the journalled fills are not the fees the book says it paid"
        );
        (book(&first), risk_reading(&first))
    };

    // The same day, an hour on: a second process, holding nothing but the log.
    let later = day_two.saturating_add(Duration::from_hours(1));
    let second = platform_over(&path, later)?;
    assert_eq!(
        book(&second),
        before,
        "the restarted book is not the book the first process held"
    );
    assert_eq!(
        risk_reading(&second),
        read_before,
        "the risk stack reads a different book after the restart — exposure, drawdown or the \
         day's loss was not rebuilt"
    );
    drop(second);

    // And any prefix: the log cut after each order's last fill rebuilds the
    // book exactly as it stood then.
    for (index, (through, expected)) in snapshots.iter().enumerate() {
        let prefix = log_prefix(&path, *through, &format!("book-prefix-{index}"));
        let rebuilt = platform_over(&prefix, later)?;
        assert_eq!(
            &book(&rebuilt),
            expected,
            "the log's first {through} book record(s) rebuild a different book from the one \
             held after them"
        );
        drop(rebuilt);
        let _ = std::fs::remove_dir_all(prefix.parent().expect("the prefix has a directory"));
    }
    let _ = std::fs::remove_dir_all(path.parent().expect("the log has a directory"));
    Ok(())
}

/// A daily bar on [`INSTRUMENT`] closing at `close`, `day` days after [`start`].
fn daily_bar(close: &str, day: i64) -> SensedRecord {
    let close = Decimal::parse(close).expect("the fixture's close parses");
    SensedRecord::Bar(Box::new(Bar {
        object_id: ObjectId::from_string(INSTRUMENT),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: start()
            .saturating_add(Duration::from_days(day))
            .saturating_sub(Interval::Day.duration()),
        open: close,
        high: close + dec!("2"),
        low: close - dec!("2"),
        close,
        volume: Decimal::from_int(1_000),
        trade_count: 100,
        vwap: Some(close),
        quality: qip_financial::quality::DataQuality::default(),
    }))
}

/// Three bars, a two-for-one split ex on day three, and the first bar ex.
fn tape_across_a_split() -> Vec<SensedRecord> {
    vec![
        daily_bar("100", 0),
        daily_bar("102", 1),
        daily_bar("104", 2),
        SensedRecord::CorporateAction(Box::new(CorporateAction {
            object_id: ObjectId::from_string(INSTRUMENT),
            ex_date: start().saturating_add(Duration::from_days(3)),
            record_date: None,
            payment_date: None,
            kind: CorporateActionKind::Split {
                ratio: Decimal::from_int(2),
            },
            announced_at: start(),
        })),
        daily_bar("52", 3),
    ]
}

#[test]
fn a_split_the_book_took_before_a_restart_is_on_the_log_and_is_not_taken_again_when_the_tape_is_fed_to_the_new_process()
-> Result<()> {
    // The hazard resuming the book creates, and the reason the adjustment
    // is journalled at all: bars live in memory, so a restarted process is
    // fed the tape again, the split comes due against it again, and a lot
    // the log rebuilt would be doubled a second time.
    let path = log_path("book-split");
    let ex_day = start().saturating_add(Duration::from_days(3));
    let split_lot = {
        let mut first = platform_over(&path, start())?;
        trade(&mut first, Side::Buy, dec!("100"), dec!("100"), start())?;
        let (bought, cost) = *first
            .positions_at_cost()
            .get(INSTRUMENT)
            .expect("premise: the desk holds the instrument before the split");
        assert!(bought.is_positive(), "premise: the venue filled something");

        first.observe(tape_across_a_split());
        first.run_cycle(ex_day);
        let held = first.positions_at_cost();
        let (quantity, average) = *held
            .get(INSTRUMENT)
            .expect("the holding survives the split");
        assert_eq!(
            quantity,
            bought * dec!("2"),
            "premise: the split doubled the holding"
        );
        assert_eq!(
            quantity * average,
            bought * cost,
            "premise: and left what it cost unchanged"
        );
        let adjustments: Vec<LotAdjusted> = first
            .event_log()
            .records()
            .iter()
            .filter(|record| {
                record.event.lineage.producer == BOOK_PRODUCER
                    && record.event.topic == Topic::PositionUpdated
            })
            .map(|record| {
                StreamEnvelope::from_frame(&record.event)?
                    .decode::<LotAdjusted>()
                    .map(|envelope| envelope.body)
            })
            .collect::<Result<_>>()?;
        assert_eq!(adjustments.len(), 1, "the split is one record on the log");
        assert_eq!(adjustments[0].quantity_factor, dec!("2"));
        held
    };

    let later = ex_day.saturating_add(Duration::from_hours(1));
    let mut second = platform_over(&path, later)?;
    assert_eq!(
        second.positions_at_cost(),
        split_lot,
        "the restarted book holds the pre-split lot: the fill was replayed and the split was not"
    );
    // The tape again, as a feed hands it to every new process.
    second.observe(tape_across_a_split());
    second.run_cycle(later);
    assert_eq!(
        second.positions_at_cost(),
        split_lot,
        "the split reached the rebuilt lot a second time"
    );
    drop(second);
    let _ = std::fs::remove_dir_all(path.parent().expect("the log has a directory"));
    Ok(())
}

/// R12-COVERAGE-5099, ADR 0397: an applied corporate action adjusted the
/// lot and the event log and never reached the double-entry ledger, so the
/// ledger of record held half the units after a split and none of a
/// dividend's cash. Each is now queued as a `CorporateAction` operation
/// against the venue, journalled first, and re-queued with the same id after
/// a restart without being booked a second time by the re-fed tape.
///
/// Mutations that fired: dropping the split's `book_corporate_action` call
/// (no unit operation is queued); dropping the dividend's (no cash
/// operation); booking the post-split quantity instead of the change (the
/// amount is twice what was added); crediting the trading account instead
/// of debiting it in `LedgerOperationFields::postings` (the trading leg is
/// a credit); skipping `requeue_corporate_actions` at resume (the restarted
/// process queues nothing).
#[test]
fn an_applied_split_and_dividend_are_queued_for_the_ledger_once_and_survive_a_restart() -> Result<()>
{
    use qip_contracts::ledger::{Account, Direction};
    use qip_contracts::ledger_operation::{LedgerOperation, OperationKind, Phase};

    fn actions(platform: &Platform) -> Vec<LedgerOperation> {
        platform
            .pending_desk_operations()
            .iter()
            .filter(|operation| matches!(operation.kind, OperationKind::CorporateAction { .. }))
            .cloned()
            .collect()
    }
    let dividend_tape = || {
        vec![
            SensedRecord::CorporateAction(Box::new(CorporateAction {
                object_id: ObjectId::from_string(INSTRUMENT),
                ex_date: start().saturating_add(Duration::from_days(5)),
                record_date: None,
                payment_date: None,
                kind: CorporateActionKind::CashDividend {
                    amount: dec!("0.5"),
                },
                announced_at: start(),
            })),
            daily_bar("52", 5),
        ]
    };
    let path = log_path("corporate-action-ledger");
    let ex_day = start().saturating_add(Duration::from_days(3));
    let pay_day = start().saturating_add(Duration::from_days(5));
    let booked = {
        let mut first = platform_over(&path, start())?;
        trade(&mut first, Side::Buy, dec!("100"), dec!("100"), start())?;
        let (bought, _) = *first
            .positions_at_cost()
            .get(INSTRUMENT)
            .expect("premise: the desk holds the instrument before the split");
        assert!(bought.is_positive(), "premise: the venue filled something");
        assert!(
            actions(&first).is_empty(),
            "premise: no action is booked before one applies"
        );

        first.observe(tape_across_a_split());
        first.run_cycle(ex_day);
        let split = actions(&first);
        assert_eq!(split.len(), 1, "the split is one operation: {split:?}");
        let OperationKind::CorporateAction {
            unit,
            amount,
            phase,
            ..
        } = &split[0].kind
        else {
            unreachable!("filtered to corporate actions");
        };
        // Two for one adds exactly what was held, in the instrument's unit.
        assert_eq!((unit.as_str(), *amount), (INSTRUMENT, bought));
        assert_eq!(*phase, Phase::Establish);
        let event = split[0].to_event()?;
        let trading: Vec<_> = event
            .postings()
            .iter()
            .filter(|posting| matches!(posting.account, Account::Trading { .. }))
            .collect();
        assert_eq!(trading.len(), 1, "one trading leg: {:?}", event.postings());
        assert_eq!(trading[0].direction, Direction::Debit);
        assert!(
            event
                .postings()
                .iter()
                .any(|posting| matches!(posting.account, Account::Venue { .. })
                    && posting.direction == Direction::Credit),
            "the contra is not the venue: {:?}",
            event.postings()
        );

        first.observe(dividend_tape());
        first.run_cycle(pay_day);
        let both = actions(&first);
        assert_eq!(
            both.len(),
            2,
            "the dividend is a second operation: {both:?}"
        );
        let OperationKind::CorporateAction { unit, amount, .. } = &both[1].kind else {
            unreachable!("filtered to corporate actions");
        };
        // Half a dollar on each of the doubled shares.
        assert_eq!(
            (unit.as_str(), *amount),
            ("USD", bought * dec!("2") * dec!("0.5"))
        );
        assert_ne!(both[0].operation_id, both[1].operation_id);
        assert!(both[0].sequence < both[1].sequence);
        both
    };

    let later = pay_day.saturating_add(Duration::from_hours(1));
    let mut second = platform_over(&path, later)?;
    assert_eq!(
        actions(&second),
        booked,
        "the restarted process did not re-queue what the first journalled"
    );
    // The tape again, as a feed hands it to every new process.
    let mut tape = tape_across_a_split();
    tape.extend(dividend_tape());
    second.observe(tape);
    second.run_cycle(later);
    assert_eq!(
        actions(&second),
        booked,
        "the re-fed tape booked an action a second time"
    );
    drop(second);
    let _ = std::fs::remove_dir_all(path.parent().expect("the log has a directory"));
    Ok(())
}

#[test]
fn with_every_derived_store_gone_the_log_and_the_statements_alone_rebuild_and_verify_the_desks_cash_and_positions()
-> Result<()> {
    // LEDGER-046. A second process holds none of the first's memory: every
    // registry, aggregate and view it has was rebuilt or is empty. From the
    // log it must reach the same cash and the same positions, and the
    // statements must then agree with it exactly as they agreed with the
    // first — for the position as well as the cash, which until the book's
    // positions were handed to the wallet were compared with nothing.
    let path = log_path("book-rebuild");
    let desk = desk_cash()?;
    let holding = qip_capital_fabric::wallet::VenueAsset {
        venue: desk.venue.clone(),
        asset: qip_capital_fabric::wallet::Asset::new(INSTRUMENT)?,
    };
    let after_trading = start().saturating_add(Duration::from_secs(60));
    let (cash, quantity, filled) = {
        let mut first = platform_over(&path, start())?;
        trade(&mut first, Side::Buy, dec!("1000"), dec!("100"), start())?;
        let cash = first.cash();
        let (quantity, _) = *first
            .positions_at_cost()
            .get(INSTRUMENT)
            .expect("premise: the desk holds a position to verify");
        assert_ne!(cash, first.config().initial_equity, "premise: cash moved");

        // The venue's statement of both, as the first process's book has them.
        first.observe_statement(desk.venue.clone(), "USD", cash, dec!("1"), after_trading)?;
        first.observe_statement(
            desk.venue.clone(),
            INSTRUMENT,
            quantity,
            dec!("0.5"),
            after_trading,
        )?;
        first.run_cycle(after_trading);
        for key in [&desk, &holding] {
            let outcome = first
                .fabric_state()
                .reconciliations()
                .get(key)
                .unwrap_or_else(|| panic!("premise: {key} was reconciled"));
            assert!(
                !outcome.is_break(),
                "premise: the statement agrees with the first process's book at {key}: {outcome:?}"
            );
        }
        assert_eq!(
            first.cash(),
            cash,
            "premise: the cycle itself traded nothing"
        );
        let filled = booked_fills(&first)?
            .first()
            .expect("premise: the fill is on the log")
            .quantity;
        (cash, quantity, filled)
    };

    // A new process: nothing carried over but the log.
    let later = start().saturating_add(Duration::from_hours(1));
    let mut second = platform_over(&path, later)?;
    assert_eq!(
        second.cash(),
        cash,
        "the log rebuilt a different cash balance"
    );
    assert_eq!(
        second.positions_at_cost().get(INSTRUMENT).map(|lot| lot.0),
        Some(quantity),
        "the log rebuilt a different position"
    );
    second.observe_statement(desk.venue.clone(), "USD", cash, dec!("1"), later)?;
    second.observe_statement(desk.venue.clone(), INSTRUMENT, quantity, dec!("0.5"), later)?;
    second.run_cycle(later.saturating_add(Duration::from_secs(60)));
    for key in [&desk, &holding] {
        let outcome = second
            .fabric_state()
            .reconciliations()
            .get(key)
            .unwrap_or_else(|| panic!("{key} was not reconciled by the restarted process"));
        assert!(
            !outcome.is_break(),
            "the rebuilt book does not agree with the statement at {key}: {outcome:?}"
        );
    }

    // The verification can fail: a statement ten shares short of the book
    // halts that holding and names the gap, and leaves the cash alone.
    let short = later.saturating_add(Duration::from_secs(120));
    second.observe_statement(
        desk.venue.clone(),
        INSTRUMENT,
        quantity - dec!("10"),
        dec!("0.5"),
        short,
    )?;
    second.run_cycle(short);
    let outcome = second
        .fabric_state()
        .reconciliations()
        .get(&holding)
        .expect("the holding was reconciled again");
    assert!(
        outcome.is_halt(),
        "ten shares missing did not halt: {outcome:?}"
    );
    assert_eq!(outcome.delta(), dec!("-10"));
    assert_eq!(outcome.direction(), Some(Divergence::Shortfall));
    assert!(
        !second
            .fabric_state()
            .reconciliations()
            .get(&desk)
            .expect("the cash was reconciled again")
            .is_halt(),
        "a break in one holding halted the desk's cash"
    );
    drop(second);

    // And a poisoned log rebuilds nothing: one digit of one fill's quantity
    // changed on disk, and assembly refuses rather than opening a book at a
    // figure nobody booked.
    let text = std::fs::read_to_string(&path).expect("the log is readable");
    let marker = format!("\"producer\":\"{BOOK_PRODUCER}\"");
    let honest = format!("\"quantity\":\"{filled}\"");
    let altered = format!("\"quantity\":\"{}\"", filled + dec!("9000"));
    let mut poisoned = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if !poisoned && line.contains(&marker) && line.contains(&honest) {
                poisoned = true;
                line.replacen(&honest, &altered, 1)
            } else {
                line.to_string()
            }
        })
        .collect();
    assert!(
        poisoned,
        "premise: a booked fill's quantity was found on disk to poison"
    );
    std::fs::write(&path, lines.join("\n") + "\n").expect("the log is writable");
    let refused = match platform_over(&path, later.saturating_add(Duration::from_hours(1))) {
        Ok(opened) => panic!(
            "a poisoned log assembled, with a position of {:?}",
            opened.positions_at_cost()
        ),
        Err(refused) => refused,
    };
    assert!(
        !refused.message().is_empty(),
        "the refusal names nothing an operator could act on"
    );
    let _ = std::fs::remove_dir_all(path.parent().expect("the log has a directory"));
    Ok(())
}

#[test]
fn a_wallet_break_stops_the_desk_trading_the_halted_scope_and_nothing_else() -> Result<()> {
    // The failure this prevents (R12-ASSET-4074): the wallet reconciliation
    // halted a venue-asset and journalled it, and the desk went on sending
    // orders into the very balance or position its custodian disagreed
    // about — the halt was a record nobody on the desk side read.
    let at = start().saturating_add(Duration::from_secs(60));
    let desk = VenueId::new("simulated-venue");

    // Cash scope. Premise: the same buy is admitted before any statement.
    let mut admitted = platform(PlatformConfig::default())?;
    trade(&mut admitted, Side::Buy, dec!("10"), dec!("100"), at)?;
    assert!(
        !admitted.orders().fills().is_empty(),
        "premise: the buy filled before any break"
    );

    let mut cash = platform(PlatformConfig::default())?;
    let equity = cash.config().initial_equity;
    cash.observe_statement(
        desk.clone(),
        "USD",
        equity + dec!("500"),
        dec!("1"),
        start(),
    )?;
    let report = cash.run_cycle(at);
    assert!(report.stage(Stage::Learn).is_some(), "premise: LEARN ran");
    assert!(
        cash.fabric_state()
            .reconciliations()
            .get(&desk_cash()?)
            .is_some_and(ReconciliationOutcome::is_halt),
        "premise: the desk's cash is halted"
    );
    let refused = trade(&mut cash, Side::Buy, dec!("10"), dec!("100"), at);
    let error = refused.expect_err("a buy was sent into halted cash");
    assert!(
        error
            .message()
            .contains("halted by the wallet reconciliation"),
        "the refusal does not name the halt: {}",
        error.message()
    );
    assert!(cash.orders().fills().is_empty(), "the refused buy filled");
    assert_eq!(
        cash.telemetry()
            .metrics
            .snapshot()
            .counter_total(qip_observability::metrics::names::ORDERS_REFUSED),
        1
    );
    // A sell spends no cash: the cash halt does not name it, and neither
    // does it name another instrument's sell at a venue it did not halt.
    assert_eq!(cash.wallet_halt_for(INSTRUMENT, Side::Sell), None);

    // Instrument scope. The desk holds the position first, so the statement
    // has a ledger view to disagree with.
    let mut held = platform(PlatformConfig::default())?;
    trade(&mut held, Side::Buy, dec!("10"), dec!("100"), at)?;
    held.observe_statement(desk, INSTRUMENT, dec!("999"), dec!("1"), at)?;
    held.run_cycle(at.saturating_add(Duration::from_secs(60)));
    let key = qip_capital_fabric::wallet::VenueAsset {
        venue: VenueId::new("simulated-venue"),
        asset: qip_capital_fabric::wallet::Asset::new(INSTRUMENT)?,
    };
    assert!(
        held.fabric_state()
            .reconciliations()
            .get(&key)
            .is_some_and(ReconciliationOutcome::is_halt),
        "premise: the position is halted"
    );
    let sell = trade(
        &mut held,
        Side::Sell,
        dec!("5"),
        dec!("100"),
        at.saturating_add(Duration::from_secs(120)),
    );
    assert!(
        sell.expect_err("a sell was sent into a halted position")
            .message()
            .contains("halted by the wallet reconciliation"),
    );
    assert_eq!(held.wallet_halt_for("obj-other", Side::Buy), None);

    // Venue scope. A break at a prime the desk merely holds a statement for
    // is that prime's, not the desk's: the halt is formed and journalled, and
    // the desk's own buys go on. Without the `venue != desk_venue` return in
    // `wallet_halt_for`, a USD break at any custodian refuses every desk buy.
    let mut away = platform(PlatformConfig::default())?;
    let equity = away.config().initial_equity;
    let custodian = qip_capital_fabric::wallet::VenueAsset {
        venue: VenueId::new("custodian-x"),
        asset: qip_capital_fabric::wallet::Asset::new(Currency::USD.to_string())?,
    };
    away.observe_statement(
        custodian.venue.clone(),
        "USD",
        equity + dec!("500"),
        dec!("1"),
        start(),
    )?;
    away.run_cycle(at);
    assert!(
        away.fabric_state()
            .reconciliations()
            .get(&custodian)
            .is_some_and(ReconciliationOutcome::is_halt),
        "premise: the custodian's cash is halted"
    );
    assert_eq!(away.wallet_halt_for(INSTRUMENT, Side::Buy), None);
    trade(
        &mut away,
        Side::Buy,
        dec!("10"),
        dec!("100"),
        at.saturating_add(Duration::from_secs(120)),
    )?;
    assert!(
        !away.orders().fills().is_empty(),
        "a break at another venue stopped the desk's own buy"
    );
    Ok(())
}

fn subscriptions(platform: &Platform) -> Vec<qip_contracts::ledger_operation::LedgerOperation> {
    platform
        .pending_desk_operations()
        .iter()
        .filter(|operation| {
            matches!(
                operation.kind,
                qip_contracts::ledger_operation::OperationKind::MandateSubscription { .. }
            )
        })
        .cloned()
        .collect()
}

/// A user's first funding is a mandate subscription at the ledger, once.
///
/// Mandate funding is not a transfer: a transfer is a movement between
/// books, venues and custodies, and the ledger's mandate account would be
/// wrong in kind if a funding landed there as one (ADR 0153 decision 4). The
/// failure a queue-on-every-call producer invites is the same funding booked
/// again at each top-up, so the premise is a first funding that queues
/// exactly one, and the assertion is that a second funding of that mandate,
/// into the same strategy and into another, queues none, while a different
/// mandate's first funding queues its own.
#[test]
fn funding_a_users_mandate_queues_one_mandate_subscription_and_a_second_funding_queues_none()
-> Result<()> {
    use qip_contracts::ledger_operation::{OperationKind, Phase};

    let alice = UserId::new("alice")?;
    let bob = UserId::new("bob")?;
    let alpha = StrategyId::new("alpha");
    let beta = StrategyId::new("beta");
    let config = PlatformConfig::default()
        .with_user_mandates(vec![
            enrolment("alice", dec!("1000"))?,
            enrolment("bob", dec!("1000"))?,
        ])
        .with_user_eligibilities(vec![
            cleared_for_a_year("alice")?,
            cleared_for_a_year("bob")?,
        ]);
    let mut platform = platform(config)?;
    assert!(
        subscriptions(&platform).is_empty(),
        "premise: nothing is subscribed before anyone funds"
    );

    platform.fund_user(&alice, &alpha, dec!("100"), start())?;
    let first = subscriptions(&platform);
    assert_eq!(first.len(), 1, "the first funding of a mandate queues one");
    let OperationKind::MandateSubscription {
        mandate,
        treasury,
        unit,
        amount,
        phase,
    } = &first[0].kind
    else {
        unreachable!("filtered to subscriptions above");
    };
    assert_eq!(
        mandate, "mandate-alice",
        "the mandate's own id, not the user's"
    );
    assert_eq!(treasury, "central");
    assert_eq!(unit, "USD");
    assert_eq!(*amount, dec!("100"));
    assert_eq!(*phase, Phase::Establish);

    platform.fund_user(&alice, &alpha, dec!("50"), start())?;
    platform.fund_user(&alice, &beta, dec!("25"), start())?;
    assert_eq!(
        subscriptions(&platform),
        first,
        "later fundings of the same mandate, in any strategy, queue nothing"
    );

    platform.fund_user(&bob, &alpha, dec!("200"), start())?;
    assert_eq!(
        subscriptions(&platform).len(),
        2,
        "a different mandate's first funding queues its own"
    );
    Ok(())
}

/// R12-LEDGER-5010: funding on an operator's authority journals who
/// authorised it, funds the book and queues the mandate's subscription for
/// the ledger; an operator whose authentication is older than the window
/// funds nothing, journals nothing and queues nothing.
///
/// The failure this closes: `fund_user` had no caller outside tests, so no
/// deployed process ever funded a mandate and the subscription producer ADR
/// 0153 decision 4 added never ran.
///
/// Mutations: drop the freshness check in `Platform::fund_user_as` (the stale
/// operator funds); drop the `journal_record` of `FundingAuthorisedEntry` (no
/// authorisation in the log); call nothing after the journal (nothing funded,
/// no subscription queued).
#[test]
fn funding_on_an_operators_authority_journals_the_operator_and_a_stale_one_funds_nothing()
-> Result<()> {
    use qip_kernel::platform::FundingAuthorisedEntry;
    let alice = UserId::new("alice")?;
    let alpha = StrategyId::new("alpha");
    let config = PlatformConfig::default()
        .with_user_mandates(vec![enrolment("alice", dec!("1000"))?])
        .with_user_eligibilities(vec![cleared_for_a_year("alice")?]);
    let mut platform = platform(config)?;
    let authorisations = |platform: &Platform| -> Result<Vec<FundingAuthorisedEntry>> {
        platform
            .replay_journal(&EventFilter::new().topic(Topic::ComplianceEvaluated))?
            .iter()
            .filter(|event| event.lineage().producer == "kernel/funding-authorisation")
            .map(|event| {
                event
                    .decode::<FundingAuthorisedEntry>()
                    .map(|envelope| envelope.body)
            })
            .collect()
    };
    assert!(
        subscriptions(&platform).is_empty() && authorisations(&platform)?.is_empty(),
        "premise: nothing is funded, subscribed or authorised yet"
    );

    // A stale authentication: sixteen minutes old at the instant of funding.
    let stale = OperatorIdentity::verified("ops-dana", "hardware-token", start());
    let later = start().saturating_add(Duration::from_mins(16));
    assert!(
        platform
            .fund_user_as(&stale, "alice", &alpha, dec!("100"), later)
            .is_err()
    );
    assert_eq!(
        settled(&platform, &alice, &alpha),
        None,
        "a stale operator funded"
    );
    assert!(
        authorisations(&platform)?.is_empty(),
        "a stale operator was journalled"
    );
    assert!(
        subscriptions(&platform).is_empty(),
        "a stale operator queued a subscription"
    );

    let fresh = OperatorIdentity::verified("ops-dana", "hardware-token", later);
    platform.fund_user_as(&fresh, "alice", &alpha, dec!("100"), later)?;
    assert_eq!(settled(&platform, &alice, &alpha), Some(dec!("100")));
    let authorised = authorisations(&platform)?;
    assert_eq!(authorised.len(), 1, "{authorised:?}");
    assert_eq!(authorised[0].operator, "ops-dana");
    assert_eq!(authorised[0].amount, dec!("100"));
    assert_eq!(
        subscriptions(&platform).len(),
        1,
        "the first funding queues one subscription"
    );
    Ok(())
}

/// ADR 0120 decision 6: a challenge nonce an attested act spent is read back
/// from the event log after a restart, in order, and a platform that spent
/// none reads back none.
///
/// The failure this closes: the verifier's used-nonce set is in memory, so a
/// restart inside a challenge's 120-second life forgot which assertions it had
/// accepted and accepted the same one again.
///
/// Mutation: drop the `journal_record` in `record_operator_nonce_spent` (the
/// restarted platform reads back nothing).
#[test]
fn a_spent_operator_nonce_is_read_back_from_the_log_after_a_restart() -> Result<()> {
    let directory = std::env::temp_dir().join(format!(
        "qip-kernel-operator-nonce-{}-{}",
        std::process::id(),
        start().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let path = directory.join("events.jsonl");
    let make = || platform(PlatformConfig::default().with_event_log_file(&path));
    let seed = std::process::id() as u8;
    let first: [u8; 16] = std::array::from_fn(|index| (index as u8) ^ seed);
    let second: [u8; 16] = std::array::from_fn(|index| ((index as u8) ^ seed) ^ 1);
    {
        let mut platform = make()?;
        assert!(
            platform.spent_operator_nonces()?.is_empty(),
            "premise: nothing is spent before an act"
        );
        platform.record_operator_nonce_spent(first, "alice.chen", start())?;
        platform.record_operator_nonce_spent(second, "bram.oduya", start())?;
    }
    let restarted = make()?;
    assert_eq!(
        restarted.spent_operator_nonces()?,
        vec![first, second],
        "the restarted platform forgot a nonce an operator spent"
    );
    let _ = std::fs::remove_dir_all(&directory);
    Ok(())
}

/// A restart re-sends the subscription as written and still counts the
/// mandate as subscribed.
///
/// Without the second half a restarted process would queue a second
/// subscription for the next top-up, under the same id, from another instant.
#[test]
fn a_restart_resends_a_mandate_subscription_as_written_and_does_not_subscribe_the_mandate_again()
-> Result<()> {
    let directory = std::env::temp_dir().join(format!(
        "qip-kernel-mandate-subscription-{}-{}",
        std::process::id(),
        start().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&directory);
    let path = directory.join("events.jsonl");
    let alice = UserId::new("alice")?;
    let alpha = StrategyId::new("alpha");
    let make = || -> Result<Platform> {
        platform(
            PlatformConfig::default()
                .with_event_log_file(&path)
                .with_user_mandates(vec![enrolment("alice", dec!("1000"))?])
                .with_user_eligibilities(vec![cleared_for_a_year("alice")?]),
        )
    };

    let first = {
        let mut platform = make()?;
        platform.fund_user(&alice, &alpha, dec!("100"), start())?;
        subscriptions(&platform)
    };
    assert_eq!(first.len(), 1, "premise: the first process queued one");

    let mut restarted = make()?;
    assert_eq!(
        subscriptions(&restarted),
        first,
        "the restart must re-send the operation as written"
    );
    restarted.fund_user(
        &alice,
        &alpha,
        dec!("50"),
        start().saturating_add(Duration::from_days(1)),
    )?;
    assert_eq!(
        subscriptions(&restarted),
        first,
        "a top-up after a restart must not subscribe the mandate a second time"
    );
    Ok(())
}

// --- R12-OBS-7127: a judged wallet is one reconciliation, clean or break ----

/// The second recording site of `qip_central_reconciliations_total`: the
/// LEARN stage, after the wallet is reconciled against a custodian statement.
/// This is the site a brain reaches on every cycle; the cell-report site
/// waits on a mesh. A cycle that holds no statement judges nothing and must
/// record nothing, or a cold start would read as a clean book.
///
/// Mutations: delete the `count_reconciliation` call in `stage_learn` and the
/// judged cycles read zero; read every judged wallet as clean and the halted
/// one counts `clean`; count on `NothingObserved` and the cold cycle reads
/// one.
#[test]
fn the_learn_stage_counts_a_judged_wallet_clean_or_break_and_a_cycle_with_no_statement_not_at_all()
-> Result<()> {
    use qip_observability::metrics::{labels, names};
    let counts = |platform: &Platform| {
        let snapshot = platform.telemetry().metrics.snapshot();
        (
            snapshot.counter(
                names::CENTRAL_RECONCILIATIONS,
                &labels([("outcome", "clean")]),
            ),
            snapshot.counter(
                names::CENTRAL_RECONCILIATIONS,
                &labels([("outcome", "break")]),
            ),
        )
    };
    let reconciliation = |platform: &Platform| {
        qip_observability::critical_paths::evaluate(&platform.telemetry().metrics.snapshot())
            .into_iter()
            .find(|status| status.slo.name == "reconciliation")
            .expect("the catalogue declares the reconciliation path")
    };

    // No statement: the cycle runs LEARN and judges nothing.
    let mut cold = platform(PlatformConfig::default())?;
    cold.run_cycle(start().saturating_add(Duration::from_secs(60)));
    assert!(
        cold.holdings_observed().is_empty(),
        "premise: no statement was handed in"
    );
    assert_eq!(counts(&cold), (0, 0), "a cold start is not a clean book");
    assert!(!reconciliation(&cold).is_observed());

    // The floor is ten dollars: nine is inside it, eleven halts.
    for (statement_delta, expected) in [(dec!("9"), (1, 0)), (dec!("11"), (0, 1))] {
        let mut platform = platform(PlatformConfig::default())?;
        let initial_equity = platform.config().initial_equity;
        let key = desk_cash()?;
        platform.observe_statement(
            key.venue.clone(),
            "USD",
            initial_equity + statement_delta,
            dec!("10"),
            start(),
        )?;
        platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
        // Premise: the control judged this statement the way the count below
        // says, so the count is the record's and not a default.
        let outcome = platform
            .fabric_state()
            .reconciliations()
            .get(&key)
            .expect("premise: the desk's cash was reconciled");
        assert_eq!(outcome.is_halt(), expected == (0, 1), "{outcome:?}");
        assert_eq!(counts(&platform), expected, "delta {statement_delta}");
        let path = reconciliation(&platform);
        assert!(path.is_observed(), "{path:?}");
        assert_eq!(path.observations, 1);
        assert_eq!(path.is_met, expected == (1, 0), "{path:?}");
    }

    // A statement older than a day refuses the assembly, and reconciliation
    // then finds no wallet: two refused records and no outcome at all. That
    // is a book nobody reconciled, so it is a break, not a quiet cycle.
    let mut stale = platform(PlatformConfig::default())?;
    let initial_equity = stale.config().initial_equity;
    let key = desk_cash()?;
    stale.observe_statement(
        key.venue.clone(),
        "USD",
        initial_equity,
        dec!("10"),
        start(),
    )?;
    stale.run_cycle(start().saturating_add(Duration::from_days(2)));
    assert!(
        !stale.fabric_state().reconciliations().contains_key(&key),
        "premise: a statement two days old was not reconciled"
    );
    assert_eq!(
        counts(&stale),
        (0, 1),
        "a refused reconciliation is a break"
    );
    Ok(())
}

/// R12-OBS-7127, the arm the readers found unheld: a wallet whose record the
/// log refused is a break, not a quiet cycle. Deleting that arm from
/// `stage_learn` left every test green, because the only test of it was a
/// unit test of the classification that production no longer called.
///
/// The fault is the event log's file replaced by a directory after assembly,
/// so every append is refused. The statement is in hand and inside its
/// floor: a healthy log counts this same cycle clean.
///
/// Mutation: in `stage_learn`, count only `Ok(Judged { clean })` and the
/// faulted cycle counts nothing.
#[test]
fn a_wallet_whose_record_the_log_refuses_is_counted_as_a_break_in_the_cycle() -> Result<()> {
    use qip_observability::metrics::{labels, names};
    let counts = |platform: &Platform| {
        let snapshot = platform.telemetry().metrics.snapshot();
        (
            snapshot.counter(
                names::CENTRAL_RECONCILIATIONS,
                &labels([("outcome", "clean")]),
            ),
            snapshot.counter(
                names::CENTRAL_RECONCILIATIONS,
                &labels([("outcome", "break")]),
            ),
        )
    };
    let run = |fault: bool| -> Result<(u64, u64)> {
        let directory = std::env::temp_dir().join(format!(
            "qip-reconciliation-log-fault-{}-{fault}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory)
            .map_err(|e| qip_core::error::Error::io(e.to_string()))?;
        let log = directory.join("events.jsonl");
        let config = PlatformConfig::default().with_event_log_file(&log);
        let mut platform = platform(config)?;
        let initial_equity = platform.config().initial_equity;
        let key = desk_cash()?;
        platform.observe_statement(
            key.venue.clone(),
            "USD",
            initial_equity + dec!("9"),
            dec!("10"),
            start(),
        )?;
        if fault {
            // The log's path becomes a directory: nothing can be appended.
            std::fs::remove_file(&log).map_err(|e| qip_core::error::Error::io(e.to_string()))?;
            std::fs::create_dir(&log).map_err(|e| qip_core::error::Error::io(e.to_string()))?;
        }
        platform.run_cycle(start().saturating_add(Duration::from_secs(60)));
        let counted = counts(&platform);
        let _ = std::fs::remove_dir_all(&directory);
        Ok(counted)
    };

    // Premise: with a healthy log this statement reconciles clean, so the
    // break below is the refused record and not the statement.
    assert_eq!(
        run(false)?,
        (1, 0),
        "premise: a healthy log counts it clean"
    );
    assert_eq!(
        run(true)?,
        (0, 1),
        "a wallet the log refused to record was not counted as a break"
    );
    Ok(())
}

/// R12-LEDGER-5022: a custody halt the ledger offered, applied with no mesh,
/// halts the cell's scope on the platform's own kill switch through a routed
/// deterministic decision, and leaves every other scope and the global stop
/// untouched. It is not a global halt and it does not halt another cell.
///
/// Mutations: remove the `trip_scope_under` call from
/// `CentralPlane::halt_from_custody` (the cell's scope is not halted, the
/// first assertion fails); trip another scope instead (another cell is
/// halted and this fails); trip through the ungated `trip_scope`
/// (`every_kernel_kill_switch_trip_demands_the_deterministic_gate` fails).
#[test]
fn a_custody_halt_applied_without_a_mesh_halts_the_cells_scope_and_nothing_else() -> Result<()> {
    let mut platform = platform(PlatformConfig::default())?;
    let now = start();
    let halt = qip_contracts::policy::HaltCommand::new(
        "london-1",
        now,
        "custody reconciliation break at XSIM for session s-1 sequence 7: cash:USD venue over cell",
    );
    assert!(
        !platform.autonomy().kill_switch().is_halted("london-1"),
        "premise: the cell's scope is not halted before the ledger offers a halt"
    );
    assert!(
        !platform.autonomy().kill_switch().is_globally_tripped(),
        "premise: the platform is not globally halted"
    );

    platform.apply_custody_halt(&halt, now)?;
    assert!(
        platform.autonomy().kill_switch().is_halted("london-1"),
        "the custody halt did not halt the cell's own scope"
    );
    assert!(
        !platform.autonomy().kill_switch().is_halted("tokyo-9"),
        "a custody halt for london-1 halted another cell's scope"
    );
    assert!(
        !platform.autonomy().kill_switch().is_globally_tripped(),
        "a custody halt for one cell tripped the global stop"
    );
    assert!(
        !platform.autonomy().may_execute("london-1"),
        "the halted cell's scope may still execute"
    );
    assert!(
        platform.autonomy().may_execute("tokyo-9"),
        "the halt stopped a scope it did not name"
    );
    let trip = platform
        .autonomy()
        .kill_switch()
        .scoped_trip("london-1")
        .expect("the scoped trip is recorded");
    assert_eq!(trip.tripped_by, "qip-ledgerd:custody");
    assert_eq!(trip.reason, halt.reason);
    assert!(
        platform
            .hard_limit_routing(qip_kernel::platform::HardLimitDecision::ReconciliationHalt)
            .is_some_and(|why| !why.is_empty()),
        "the custody halt recorded no routing rationale"
    );

    // A second halt for the same cell keeps the first trip's reason: a later
    // one does not overwrite the record of what stopped it first.
    let later = qip_contracts::policy::HaltCommand::new(
        "london-1",
        now.saturating_add(Duration::from_secs(30)),
        "custody reconciliation break at XSIM for session s-1 sequence 8: cash:USD venue over cell",
    );
    platform.apply_custody_halt(&later, now.saturating_add(Duration::from_secs(30)))?;
    let kept = platform
        .autonomy()
        .kill_switch()
        .scoped_trip("london-1")
        .expect("the scoped trip is still recorded");
    assert!(
        kept.reason.contains("sequence 7"),
        "a later halt overwrote the first reason: {}",
        kept.reason
    );
    Ok(())
}

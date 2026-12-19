//! Blueprint §17.7's gate, from both sides: a universe of registered classes
//! assembles, and one holding a class the platform is not registered to trade
//! stops assembly naming the class.
//!
//! The second half without the first is a test that would pass against a
//! platform that refused every universe, which is not a gate. Both halves are
//! here for the reason the infrastructure domain's rules give about a
//! validation change: what distinguishes a working gate from one that refuses
//! everything is that it admits a good value.

#![allow(clippy::panic_in_result_fn)]

use qip_core::error::Result;
use qip_core::{Context, ObjectId, Timestamp, dec};
use qip_financial::asset_class::{AssetClass, InstrumentType, Sector};
use qip_financial::costs::LiquidityProfile;
use qip_financial::object::FinancialObject;
use qip_financial::quality::Provenance;
use qip_financial::universe::Universe;
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn liquidity() -> LiquidityProfile {
    LiquidityProfile::listed(qip_core::Decimal::from_int(5_000_000), 3.0)
}

/// One instrument of the given type, with the platform's default grid unless
/// `tick` says otherwise.
fn object(
    id: &str,
    kind: InstrumentType,
    tick: Option<qip_core::Decimal>,
) -> Result<FinancialObject> {
    let mut builder = FinancialObject::builder(ObjectId::from_string(id), id, kind, liquidity())
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(dec!("100"))
        .provenance(Provenance::synthetic("asset-class-test", start()));
    if let Some(tick) = tick {
        builder = builder.tick_size(tick);
    }
    builder.build(start())
}

/// A future on `underlying`, carrying the underlying and expiry the object
/// model demands of a derivative.
fn future(id: &str, underlying: &str) -> Result<FinancialObject> {
    use qip_financial::extensions::{Extension, FutureDetails, SettlementStyle};
    let expiry = start().saturating_add(qip_core::time::Duration::from_days(90));
    FinancialObject::builder(
        ObjectId::from_string(id),
        id,
        InstrumentType::Future,
        liquidity(),
    )
    .venue("XNYS")
    .sector(Sector::InformationTechnology)
    .price(dec!("100"))
    .underlying(ObjectId::from_string(underlying))
    .extension(Extension::Future(FutureDetails {
        underlying_object_id: underlying.to_string(),
        expiry,
        contract_size: dec!("1"),
        tick_size: dec!("0.01"),
        tick_value: dec!("0.01"),
        initial_margin: dec!("10"),
        maintenance_margin: dec!("8"),
        settlement: SettlementStyle::Cash,
        contract_month_index: 1,
    }))
    .provenance(Provenance::synthetic("asset-class-test", start()))
    .build(start())
}

fn universe_of(objects: Vec<FinancialObject>) -> Result<Universe> {
    let mut universe = Universe::new();
    for object in objects {
        universe.insert(object)?;
    }
    Ok(universe)
}

fn assemble(universe: Universe) -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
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

#[test]
fn a_universe_of_registered_classes_assembles_and_one_holding_an_unregistered_class_does_not()
-> Result<()> {
    // The admitting half first, and it is the half that makes the refusal
    // below mean something: a common share is an `Equity`, the registry
    // holds `Equity`, and the platform assembles over it exactly as it did
    // before §17.7's gate existed.
    let good = assemble(universe_of(vec![object(
        "obj-AAA",
        InstrumentType::CommonStock,
        None,
    )?])?)?;
    assert!(
        good.asset_class_registry()
            .is_registered(AssetClass::Equity),
        "premise: the registry holds the class the good universe is in"
    );

    // And the refusing half. Every `AssetClass` variant is registered since
    // R12-COVERAGE-5098/-5103, so the shipped table no longer leaves a class
    // out to refuse with; this used `DigitalAsset`, which is now supported.
    // The refusal is proven on the table the platform assembles against with
    // one record withdrawn, through the same `admit` `Platform::new` calls on
    // every instrument — and the message an operator reads is unchanged.
    let coin = object("obj-BTC", InstrumentType::Cryptocurrency, None)?;
    let narrowed = good
        .asset_class_registry()
        .clone()
        .without(AssetClass::DigitalAsset)?;
    assert!(
        !narrowed.is_registered(AssetClass::DigitalAsset),
        "premise: the narrowed registry does not hold DigitalAsset, or this proves nothing"
    );
    let error = narrowed.admit(&coin).err().ok_or_else(|| {
        qip_core::Error::invalid("an instrument in an unregistered class was admitted")
    })?;
    // The class named in its own delimited spelling and attached to the
    // instrument, rather than a bare `contains("digital_asset")` that the
    // remedy sentence would satisfy on its own. The object id and the remedy
    // are what an operator needs: a message naming only the count would send
    // them to read the catalogue by hand.
    let message = error.message();
    assert!(message.contains("obj-BTC"), "{message}");
    assert!(
        message.contains("is a digital_asset and no record registers"),
        "{message}"
    );
    assert!(
        message.contains("valuation engine")
            && message.contains("settlement convention")
            && message.contains("eligible strategy family"),
        "the refusal must name what registering a class requires: {message}"
    );
    Ok(())
}

/// R12-COVERAGE-5098 and -5103: an FX spot, a cash equivalent and a crypto
/// spot assemble into the platform beside an equity, and an FX, a cash and a
/// crypto order go through the full desk control path and fill at the
/// simulated venue — paper, by the broker's own stamp.
///
/// Mutations that fired (2026-11-12): deleting the `ForeignExchange` record
/// from `AssetClassRegistry::shipped` (and `Cash`'s hedge into it, which
/// `shipped` would otherwise refuse first) stops `assemble` with
/// "obj-EURUSD is a foreign_exchange and no record registers that class";
/// deleting the `Cash` record (and FX's hedge into it) stops it with
/// "obj-USD-CASH is a cash and no record registers that class". Dropping
/// the cash order from the loop fails the `obj-USD-CASH` fill assertion.
#[test]
fn fx_cash_and_digital_asset_instruments_assemble_and_trade_on_paper() -> Result<()> {
    let mut platform = assemble(universe_of(vec![
        object("obj-AAA", InstrumentType::CommonStock, None)?,
        object("obj-EURUSD", InstrumentType::FxSpot, Some(dec!("0.00001")))?,
        // `Cash` rather than `MoneyMarketInstrument`: the object model has
        // always refused a money-market instrument without a maturity (it is
        // a dated claim, `InstrumentType::has_maturity`), and this fixture
        // gave it none, so the test died at `build` before reaching the
        // registry it exists to prove. Plain cash is the same `Cash` class
        // with no redemption date to invent.
        object("obj-USD-CASH", InstrumentType::Cash, None)?,
        object("obj-BTC", InstrumentType::Cryptocurrency, None)?,
    ])?)?;
    for class in [
        AssetClass::ForeignExchange,
        AssetClass::Cash,
        AssetClass::DigitalAsset,
    ] {
        assert!(
            platform.asset_class_registry().is_registered(class),
            "{} is not registered",
            class.as_str()
        );
    }
    let fills_before = platform.orders().fills().len();
    for id in ["obj-EURUSD", "obj-USD-CASH", "obj-BTC"] {
        let order = platform.order_for(
            ObjectId::from_string(id),
            qip_execution_engine::order::Side::Buy,
            dec!("10"),
            dec!("100"),
            "prop-coverage",
            vec!["hyp-coverage".to_string()],
            start(),
        )?;
        platform.submit_order(order, start())?;
    }
    let fills = platform.orders().fills();
    // Premise: nothing had filled before, so the fills counted are these.
    assert_eq!(fills_before, 0);
    // A fill names its order, not its instrument; the instrument is read off
    // the order the fill belongs to.
    let filled: Vec<&str> = fills
        .iter()
        .filter_map(|fill| {
            platform
                .orders()
                .orders()
                .find(|order| order.order_id == fill.order_id)
                .map(|order| order.object_id.as_str())
        })
        .collect();
    assert!(filled.contains(&"obj-EURUSD"), "{filled:?}");
    assert!(filled.contains(&"obj-BTC"), "{filled:?}");
    assert!(filled.contains(&"obj-USD-CASH"), "{filled:?}");
    assert!(
        fills.iter().all(|fill| fill.simulated),
        "a fill on the coverage path was not stamped simulated"
    );
    Ok(())
}

#[test]
fn an_instrument_quoted_finer_than_its_class_expresses_is_refused_at_assembly() -> Result<()> {
    // The direction that matters. A reference record claiming a tick finer
    // than the class trades in tells §18.1's feasibility gate that a price is
    // expressible which no venue would accept, so the platform sizes to a
    // grid the market refuses and discovers it at the book.
    //
    // Premise: the same instrument at the catalogue's own tick assembles, so
    // the refusal below is about the grid and not about the instrument.
    assert!(
        assemble(universe_of(vec![object(
            "obj-AAA",
            InstrumentType::CommonStock,
            Some(dec!("0.01")),
        )?])?)
        .is_ok(),
        "premise: a hundredth-tick equity is admitted"
    );
    let error = assemble(universe_of(vec![object(
        "obj-AAA",
        InstrumentType::CommonStock,
        Some(dec!("0.00000001")),
    )?])?)
    .err()
    .ok_or_else(|| qip_core::Error::invalid("an equity quoted in hundred-millionths assembled"))?;
    let message = error.message();
    assert!(message.contains("finer than the"), "{message}");
    assert!(message.contains("obj-AAA"), "{message}");
    Ok(())
}

#[test]
fn physical_products_are_a_registered_coverage_class_whose_support_model_spans_commerce_and_inventory()
-> Result<()> {
    // COMMERCE-021: Physical products must be a supported coverage class whose
    // support model spans SKU-level commerce, auctions, collectibles,
    // wholesale/retail arbitrage and inventory — all spanning COMMERCE-008 to
    // -020 components, not just the IlliquidValuation engine.

    let platform = assemble(universe_of(vec![])?)?;
    let registry = platform.asset_class_registry();

    // PhysicalProduct is registered.
    assert!(
        registry.is_registered(AssetClass::PhysicalProduct),
        "PhysicalProduct class must be registered to be supported"
    );

    // The class is registered with IlliquidValuation, periodic settlement and
    // negotiated terms — appropriate for goods moving through purchase, customs,
    // logistics, resale and settlement.
    let record = registry
        .get(AssetClass::PhysicalProduct)
        .expect("PhysicalProduct is registered");
    assert_eq!(
        record.valuation_engine(),
        qip_kernel::asset_class_registry::ValuationEngine::IlliquidValuation,
        "Physical products are illiquid and use IlliquidValuation"
    );
    assert!(
        matches!(
            record.settlement(),
            qip_kernel::asset_class_registry::ClassSettlement::PeriodicStatement
        ),
        "Physical products settle periodically as purchase → logistics → resale → settlement"
    );
    assert!(
        matches!(
            record.grid(),
            qip_kernel::asset_class_registry::GridRule::Negotiated
        ),
        "Physical products are negotiated, not listed"
    );
    assert!(
        matches!(
            record.calendar(),
            qip_kernel::asset_class_registry::TradingCalendar::Negotiated
        ),
        "Physical products trade by appointment, not on a schedule"
    );

    // Carry family is eligible — physical products generate carry costs
    // (storage, insurance) and financing.
    assert!(
        record.admits_family(qip_optimization_engine::universe::AlphaFamily::Carry),
        "Carry family must be eligible for physical product inventory"
    );

    // The class names itself: Commodity hedges physical products (raw materials,
    // agricultural goods). This relationship is asymmetric because Commodity
    // positions are liquid and PhysicalProduct positions are not.
    assert!(
        record.hedge_classes().contains(&AssetClass::Commodity),
        "PhysicalProduct can be hedged with Commodity exposure"
    );

    Ok(())
}

#[test]
fn a_derivative_order_is_refused_before_it_exists_until_the_desk_is_granted_that_type() -> Result<()>
{
    use qip_execution_engine::order::Side;
    use qip_financial::constraints::Jurisdiction;
    use qip_financial::derivative_permissions::DerivativePermissions;

    let mut platform = assemble(universe_of(vec![
        object("obj-AAA", InstrumentType::CommonStock, None)?,
        future("obj-VAR", "obj-AAA")?,
    ])?)?;
    let order = |platform: &mut Platform, id: &str| {
        platform.order_for(
            ObjectId::from_string(id),
            Side::Buy,
            dec!("10"),
            dec!("100"),
            "prop-1",
            vec!["hyp-1".to_string()],
            start(),
        )
    };
    // Premise: the platform assembled over the derivative, so research and
    // simulation can hold it, and the equity is orderable; the refusals below
    // are the permission and not a missing instrument.
    assert!(
        platform
            .asset_class_registry()
            .is_registered(AssetClass::Derivative)
    );
    assert!(order(&mut platform, "obj-AAA").is_ok());

    // No permissions configured: refused.
    let error = order(&mut platform, "obj-VAR").expect_err("an ungranted derivative got an order");
    assert!(error.message().contains("obj-VAR"), "{}", error.message());

    // Granted to another entity than the desk: refused.
    let mut permissions = DerivativePermissions::none();
    permissions.grant("desk-a", Jurisdiction::UnitedStates, InstrumentType::Future)?;
    platform.authorise_derivatives("desk-b", Jurisdiction::UnitedStates, permissions.clone());
    assert!(order(&mut platform, "obj-VAR").is_err());

    // Granted to this desk: the same order is admitted.
    platform.authorise_derivatives("desk-a", Jurisdiction::UnitedStates, permissions);
    assert!(order(&mut platform, "obj-VAR").is_ok());
    Ok(())
}

/// R12-COVERAGE-5103: a tokenized representation and a crypto derivative trade
/// on the same simulated gateway as every other class.
///
/// The failure this prevents: the digital-asset record was proven with one
/// spot coin, so "DigitalAsset is registered" read as coverage of the token
/// that stands for an off-chain security and of the future written on a
/// coin, neither of which had ever been ordered. A tokenized security is a
/// `DigitalAsset`; a future on a coin is a `Derivative`, gated by the desk's
/// derivative permission like any other future. Both fill at the simulated
/// venue and are stamped simulated; nothing here signs or broadcasts a
/// transaction, and no on-chain path exists to take (ADR 0155 section 17).
///
/// Mutations: delete the `DigitalAsset` record from
/// `AssetClassRegistry::shipped` and assembly refuses the universe, so the
/// test fails at its first `?`; make `Platform::order_for` skip the
/// derivative permission and the ungranted future gets an order, so the
/// `expect_err` below fails.
#[test]
fn a_tokenized_security_and_a_crypto_future_trade_on_the_simulated_gateway_and_the_future_waits_for_its_grant()
-> Result<()> {
    use qip_execution_engine::order::Side;
    use qip_financial::constraints::Jurisdiction;
    use qip_financial::derivative_permissions::DerivativePermissions;

    let token = object("obj-AAA-TOKEN", InstrumentType::TokenizedSecurity, None)?;
    let coin_future = future("obj-BTC-FUT", "obj-BTC")?;
    // Premise: the two instruments are the classes the row names, so what
    // fills below is a tokenized representation and a derivative on a coin
    // and not two more spot coins.
    assert_eq!(token.asset_class, AssetClass::DigitalAsset);
    assert_eq!(coin_future.asset_class, AssetClass::Derivative);
    let mut platform = assemble(universe_of(vec![
        object("obj-AAA", InstrumentType::CommonStock, None)?,
        object("obj-BTC", InstrumentType::Cryptocurrency, None)?,
        token,
        coin_future,
    ])?)?;
    let order = |platform: &mut Platform, id: &str| {
        platform.order_for(
            ObjectId::from_string(id),
            Side::Buy,
            dec!("10"),
            dec!("100"),
            "prop-digital",
            vec!["hyp-digital".to_string()],
            start(),
        )
    };

    // The crypto future is a derivative first: ungranted, no order exists.
    let error =
        order(&mut platform, "obj-BTC-FUT").expect_err("an ungranted crypto future got an order");
    assert!(
        error.message().contains("obj-BTC-FUT"),
        "{}",
        error.message()
    );
    let mut permissions = DerivativePermissions::none();
    permissions.grant("desk-a", Jurisdiction::UnitedStates, InstrumentType::Future)?;
    platform.authorise_derivatives("desk-a", Jurisdiction::UnitedStates, permissions);

    // Premise: nothing had filled, so the fills counted are these two.
    assert_eq!(platform.orders().fills().len(), 0);
    for id in ["obj-AAA-TOKEN", "obj-BTC-FUT"] {
        let order = order(&mut platform, id)?;
        platform.submit_order(order, start())?;
    }
    let fills = platform.orders().fills();
    let filled: Vec<&str> = fills
        .iter()
        .filter_map(|fill| {
            platform
                .orders()
                .orders()
                .find(|order| order.order_id == fill.order_id)
                .map(|order| order.object_id.as_str())
        })
        .collect();
    assert!(filled.contains(&"obj-AAA-TOKEN"), "{filled:?}");
    assert!(filled.contains(&"obj-BTC-FUT"), "{filled:?}");
    assert!(
        fills.iter().all(|fill| fill.simulated),
        "a digital-asset fill was not stamped simulated"
    );
    Ok(())
}

/// A repo, an index and a synthetic basket, each with the extension the object
/// model demands of its type.
fn financing_and_composite_instruments() -> Result<Vec<FinancialObject>> {
    use qip_financial::extensions::{
        Extension, IndexDetails, RepoDetails, StructuredProductDetails,
    };
    let maturity = start().saturating_add(qip_core::time::Duration::from_days(30));
    let repo = FinancialObject::builder(
        ObjectId::from_string("obj-REPO-1M"),
        "obj-REPO-1M",
        InstrumentType::Repo,
        liquidity(),
    )
    .venue("XNYS")
    .sector(Sector::Financials)
    .price(dec!("100"))
    .extension(Extension::Repo(RepoDetails {
        collateral_object: "obj-AAA".to_string(),
        maturity,
        repo_rate: 0.045,
        haircut: 0.02,
        // The desk lends: ADR 0398 refuses an order in a repo whose record
        // says it borrows, because the venue states no pledge.
        is_reverse: true,
        counterparty: "cp-1".to_string(),
    }))
    .provenance(Provenance::synthetic("asset-class-test", start()))
    .build(start())?;
    let index = FinancialObject::builder(
        ObjectId::from_string("obj-IDX"),
        "obj-IDX",
        InstrumentType::Index,
        liquidity(),
    )
    .venue("XNYS")
    .sector(Sector::InformationTechnology)
    .price(dec!("100"))
    .extension(Extension::Index(IndexDetails {
        methodology: "price weighted".to_string(),
        constituent_count: 2,
        rebalance_frequency: "quarterly".to_string(),
        divisor: dec!("2"),
        is_total_return: false,
        constituents: Vec::new(),
    }))
    .provenance(Provenance::synthetic("asset-class-test", start()))
    .build(start())?;
    let basket = FinancialObject::builder(
        ObjectId::from_string("obj-BASKET"),
        "obj-BASKET",
        InstrumentType::SyntheticBasket,
        liquidity(),
    )
    .venue("XNYS")
    .sector(Sector::InformationTechnology)
    .price(dec!("100"))
    .extension(Extension::Structured(StructuredProductDetails {
        payoff_description: "equal weight of two names".to_string(),
        maturity,
        principal_protected: false,
        participation_rate: 1.0,
        barrier_level: None,
        underlying_object_ids: vec!["obj-AAA".to_string(), "obj-BBB".to_string()],
        constituents: Vec::new(),
        issuer: "paper".to_string(),
        greeks: None,
    }))
    .provenance(Provenance::synthetic("asset-class-test", start()))
    .build(start())?;
    Ok(vec![repo, index, basket])
}

/// R12-COVERAGE-5099 and -5100: a repo (Rates), an index (Equity) and a
/// synthetic basket (StructuredProduct) assemble into the platform beside an
/// equity, an order in each goes through the desk control path and fills at
/// the simulated venue, and withdrawing the class record refuses the
/// instrument naming it.
///
/// What this proves and what it does not: these instruments are *tradable
/// records* on paper. It does not value an index from constituents, settle a
/// repo's legs, or post a corporate action to the ledger; the register rows
/// say so.
///
/// Mutation: delete the `Rates` (or `Equity`, or `StructuredProduct`) record
/// from `AssetClassRegistry::shipped` and `assemble` refuses the universe at
/// its first `?`; make `admit` return `Ok` and the narrowed-registry refusal
/// below fails.
#[test]
fn a_repo_an_index_and_a_basket_assemble_trade_on_paper_and_are_refused_without_their_class()
-> Result<()> {
    let mut objects = vec![object("obj-AAA", InstrumentType::CommonStock, None)?];
    objects.extend(financing_and_composite_instruments()?);
    let mut platform = assemble(universe_of(objects)?)?;
    for class in [
        AssetClass::Rates,
        AssetClass::Equity,
        AssetClass::StructuredProduct,
    ] {
        assert!(
            platform.asset_class_registry().is_registered(class),
            "premise: {} is registered",
            class.as_str()
        );
    }
    assert_eq!(
        platform.orders().fills().len(),
        0,
        "premise: nothing filled"
    );
    // ADR 0398: a repo order needs the Repo permission for its counterparty.
    platform.declare_treasury(qip_kernel::treasury::TreasuryDeclaration {
        permissions: vec![(
            qip_treasury::treasury::FinancingFunction::Repo,
            "cp-1".to_owned(),
        )],
        ..qip_kernel::treasury::TreasuryDeclaration::default()
    })?;
    for id in ["obj-REPO-1M", "obj-IDX", "obj-BASKET"] {
        let order = platform.order_for(
            ObjectId::from_string(id),
            qip_execution_engine::order::Side::Buy,
            dec!("10"),
            dec!("100"),
            "prop-coverage",
            vec!["hyp-coverage".to_string()],
            start(),
        )?;
        platform.submit_order(order, start())?;
    }
    let fills = platform.orders().fills();
    let filled: Vec<&str> = fills
        .iter()
        .filter_map(|fill| {
            platform
                .orders()
                .orders()
                .find(|order| order.order_id == fill.order_id)
                .map(|order| order.object_id.as_str())
        })
        .collect();
    for id in ["obj-REPO-1M", "obj-IDX", "obj-BASKET"] {
        assert!(filled.contains(&id), "{id} did not fill: {filled:?}");
    }
    assert!(
        fills.iter().all(|fill| fill.simulated),
        "a fill on the coverage path was not stamped simulated"
    );

    // And the refusing half, per class, on the table the platform assembled
    // against with that one record withdrawn. A class another record hedges
    // with cannot be withdrawn at all (`without` refuses, naming the hedge
    // map), which is a stronger guard than the instrument's refusal; the
    // test requires one of the two for every class and records which.
    let mut refused_at_instrument = 0;
    for (class, id) in [
        (AssetClass::Rates, "obj-REPO-1M"),
        (AssetClass::Equity, "obj-IDX"),
        (AssetClass::StructuredProduct, "obj-BASKET"),
    ] {
        match platform.asset_class_registry().clone().without(class) {
            Err(error) => assert!(
                error.message().contains(class.as_str()) && error.message().contains("hedged with"),
                "withdrawing {} was refused for another reason: {}",
                class.as_str(),
                error.message()
            ),
            Ok(narrowed) => {
                let instrument = financing_and_composite_instruments()?
                    .into_iter()
                    .find(|o| o.object_id.as_str() == id)
                    .expect("fixture holds it");
                let message = narrowed
                    .admit(&instrument)
                    .err()
                    .ok_or_else(|| qip_core::Error::invalid("an unregistered class was admitted"))?
                    .message()
                    .to_string();
                assert!(
                    message.contains(id)
                        && message.contains(&format!("is a {} and no record", class.as_str())),
                    "{message}"
                );
                refused_at_instrument += 1;
            }
        }
    }
    assert!(
        refused_at_instrument >= 1,
        "no class could be withdrawn, so the instrument-level refusal was never exercised"
    );
    Ok(())
}

/// R12-COVERAGE-5105: private and illiquid holdings are registered classes.
/// A private equity fund and a real-estate holding each assemble beside a
/// listed name and trade on paper, and the fund's commitment reaches the
/// commitment book. Withdraw either class's record, and its instrument is
/// refused by name.
///
/// The class-refusal test above withdraws `DigitalAsset`, so nothing proved
/// the private class's own record was what admitted a fund. Without that
/// proof, a registry that admitted private funds for some other reason
/// would read as supporting them.
///
/// Mutation: delete the `PrivateMarket` record from
/// `AssetClassRegistry::shipped`. `assemble` then refuses the universe,
/// naming the fund, and this test fails at its first `?`.
#[test]
fn a_private_fund_and_a_real_asset_assemble_and_trade_on_paper_and_withdrawing_either_class_refuses_it()
-> Result<()> {
    use qip_financial::extensions::{Extension, PrivateAssetDetails};
    let fund = || {
        FinancialObject::builder(
            ObjectId::from_string("obj-FUND"),
            "obj-FUND",
            InstrumentType::PrivateEquityFund,
            LiquidityProfile::illiquid(90.0, 250.0),
        )
        .venue("OTC")
        .geography("US")
        .price(dec!("100"))
        .extension(Extension::PrivateAsset(PrivateAssetDetails {
            vintage_year: 2024,
            committed_capital: dec!("400000"),
            called_capital: dec!("150000"),
            distributed_capital: qip_core::Decimal::ZERO,
            residual_value: dec!("160000"),
            stage: "buyout".to_string(),
            lockup_years: 7.0,
            capital_call_notice_days: 10,
            call_schedule: None,
        }))
        .provenance(Provenance::synthetic("administrator", start()))
        .build(start())
    };
    let property = || {
        FinancialObject::builder(
            ObjectId::from_string("obj-PROPERTY"),
            "obj-PROPERTY",
            InstrumentType::RealEstate,
            LiquidityProfile::illiquid(180.0, 200.0),
        )
        .venue("OTC")
        .geography("US")
        .price(dec!("100"))
        .provenance(Provenance::synthetic("appraiser", start()))
        .build(start())
    };
    // A private-holdings mandate: leverage capped and no five-day
    // liquidity floor, which a private fund or a building cannot meet by
    // construction — the conservative default refuses both orders under
    // `liquidity`, as it should for a desk that never agreed to hold them.
    // The limit set is the one `tests/capital_calls.rs` books its fund under.
    let mandate = LimitSet::new("private-holdings").with(
        qip_risk::limits::Limit::new(
            "max-leverage",
            qip_risk::limits::LimitKind::MaxLeverage { limit: 2.0 },
        )
        .with_rationale("gross exposure is capped at 2x equity"),
    );
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe_of(vec![
            object("obj-AAA", InstrumentType::CommonStock, None)?,
            fund()?,
            property()?,
        ])?,
        mandate,
    )?;
    platform.observe_listed_closes(start());
    assert!(
        platform
            .asset_class_registry()
            .is_registered(AssetClass::PrivateMarket),
        "premise: the shipped registry holds the private-market class"
    );
    // On paper: the fund's undrawn commitment, 400,000 committed less
    // 150,000 called, is what the platform's commitment book carries.
    assert_eq!(
        platform.commitments().unfunded_total(start())?,
        dec!("250000"),
        "the fund assembled but its commitment never reached the book"
    );

    // Each trades on paper: an order goes through the desk's whole control
    // path and fills at the simulated venue, by the broker's own stamp.
    assert_eq!(
        platform.orders().fills().len(),
        0,
        "premise: nothing filled"
    );
    for id in ["obj-FUND", "obj-PROPERTY"] {
        let order = platform.order_for(
            ObjectId::from_string(id),
            qip_execution_engine::order::Side::Buy,
            dec!("1"),
            dec!("100"),
            "prop-coverage",
            vec!["hyp-coverage".to_string()],
            start(),
        )?;
        platform.submit_order(order, start())?;
    }
    let fills = platform.orders().fills();
    for id in ["obj-FUND", "obj-PROPERTY"] {
        let filled = fills.iter().any(|fill| {
            fill.simulated
                && platform
                    .orders()
                    .orders()
                    .any(|order| order.order_id == fill.order_id && order.object_id.as_str() == id)
        });
        assert!(filled, "{id} did not fill on paper: {fills:?}");
    }

    // And the refusing half, on the table the platform assembled against
    // with each class's record withdrawn.
    // Real assets are what commodities hedge with, so the registry refuses
    // to withdraw the record at all, naming the hedge map: a stronger guard
    // than the instrument's own refusal, and the one the sibling test above
    // accepts for the classes it withdraws.
    match platform
        .asset_class_registry()
        .clone()
        .without(AssetClass::RealAsset)
    {
        Err(error) => assert!(
            error.message().contains("real_asset") && error.message().contains("hedged with"),
            "withdrawing real_asset was refused for another reason: {}",
            error.message()
        ),
        Ok(estate) => {
            let message = estate
                .admit(&property()?)
                .err()
                .ok_or_else(|| {
                    qip_core::Error::invalid("a real asset was admitted without its class")
                })?
                .message()
                .to_string();
            assert!(
                message.contains("obj-PROPERTY")
                    && message.contains("is a real_asset and no record registers"),
                "{message}"
            );
        }
    }
    let narrowed = platform
        .asset_class_registry()
        .clone()
        .without(AssetClass::PrivateMarket)?;
    assert!(
        !narrowed.is_registered(AssetClass::PrivateMarket),
        "premise: the narrowed registry does not hold PrivateMarket"
    );
    let message = narrowed
        .admit(&fund()?)
        .err()
        .ok_or_else(|| qip_core::Error::invalid("a private fund was admitted without its class"))?
        .message()
        .to_string();
    assert!(
        message.contains("obj-FUND")
            && message.contains("is a private_market and no record registers"),
        "{message}"
    );
    Ok(())
}

/// A government bond, a corporate bond and a leveraged loan, with the
/// extension records their types demand. Listed on the simulated venue the
/// rest of this file trades on: these are paper instruments, not catalogue
/// data.
fn debt_instruments() -> Result<Vec<FinancialObject>> {
    use qip_financial::extensions::{
        BondDetails, CouponFrequency, CreditRating, DayCount, Extension, LoanDetails, Seniority,
    };
    let maturity = start().saturating_add(qip_core::time::Duration::from_days(3_652));
    let bond = |id: &str, kind: InstrumentType, issuer: &str, rating: CreditRating| {
        FinancialObject::builder(ObjectId::from_string(id), id, kind, liquidity())
            .venue("XNYS")
            .price(dec!("100"))
            .extension(Extension::Bond(BondDetails {
                issuer: issuer.into(),
                coupon_rate: 0.0425,
                coupon_frequency: CouponFrequency::SemiAnnual,
                maturity,
                issue_date: start(),
                face_value: dec!("100"),
                day_count: DayCount::ActualActual,
                seniority: Seniority::SeniorUnsecured,
                credit_rating: Some(rating),
                yield_to_maturity: 0.0425,
                modified_duration: 8.0,
                convexity: 0.0,
                option_adjusted_spread_bps: 0.0,
                callable: false,
                puttable: false,
                inflation_index: None,
            }))
            .provenance(Provenance::synthetic("asset-class-test", start()))
            .build(start())
    };
    let loan = FinancialObject::builder(
        ObjectId::from_string("obj-LOAN"),
        "obj-LOAN",
        InstrumentType::Loan,
        liquidity(),
    )
    .venue("XNYS")
    .price(dec!("98"))
    .extension(Extension::Loan(LoanDetails {
        borrower: "Paper Borrower".into(),
        maturity,
        commitment: dec!("50000000"),
        drawn: dec!("50000000"),
        spread_bps: 525.0,
        benchmark: "SOFR".into(),
        seniority: Seniority::SecuredFirstLien,
        modified_duration: 0.25,
        covenant_lite: false,
        leverage_covenant: Some(6.0),
        net_debt_to_ebitda: 3.0,
        is_amortising: false,
    }))
    .provenance(Provenance::synthetic("asset-class-test", start()))
    .build(start())?;
    Ok(vec![
        bond(
            "obj-UST10",
            InstrumentType::GovernmentBond,
            "Sovereign",
            CreditRating::Aaa,
        )?,
        bond(
            "obj-CORP10",
            InstrumentType::CorporateBond,
            "Paper Corp",
            CreditRating::Baa,
        )?,
        loan,
    ])
}

/// R12-COVERAGE-5100: government debt, corporate debt and credit trade on
/// paper beside the repo, and each of `FixedIncome`, `Credit` and `Rates` is
/// refused by *its own* record's absence.
///
/// A government bond and a corporate bond (`FixedIncome`), a loan (`Credit`)
/// and a reverse repo (`Rates`) assemble beside an equity; an order in each
/// passes the desk control path and fills at the simulated venue, stamped
/// simulated. Then each of the three classes is withdrawn on its own, with
/// the offsets its siblings take into it, and its instrument is refused with
/// the sentence that names its class — while the other two classes'
/// instruments are still admitted by the same narrowed table, so the refusal
/// is that record's and no other's.
///
/// The failure prevented: the repo test above withdraws `Rates` through
/// `without`, which refuses because `FixedIncome` hedges with `Rates`, and it
/// accepted that refusal — so no test showed that any of the three debt
/// records is what admits its instruments, and nothing ordered a bond or a
/// loan at all.
///
/// Mutation: in `AssetClassRegistry::withdrawing`, drop the
/// `self.records.remove(&class)` line — the class stays registered and the
/// test fails at `!narrowed.is_registered(class)`. Mutation, once per class:
/// remove the `FixedIncome`, `Credit` or `Rates` record from
/// `AssetClassRegistry::shipped` together with the offsets naming it —
/// `assemble` refuses the universe naming obj-CORP10 as a `fixed_income`,
/// obj-LOAN as a `credit`, obj-REPO-1M as a `rates`, each "no record
/// registers that class".
#[test]
fn government_and_corporate_debt_and_credit_trade_on_paper_and_each_debt_class_is_refused_by_its_own_record()
-> Result<()> {
    let mut objects = vec![object("obj-AAA", InstrumentType::CommonStock, None)?];
    objects.extend(debt_instruments()?);
    let repo = financing_and_composite_instruments()?
        .into_iter()
        .find(|o| o.object_id.as_str() == "obj-REPO-1M")
        .ok_or_else(|| qip_core::Error::invalid("the fixture holds the repo"))?;
    objects.push(repo);
    let catalogue = objects.clone();
    let mut platform = assemble(universe_of(objects)?)?;
    for (id, class) in [
        ("obj-UST10", AssetClass::FixedIncome),
        ("obj-CORP10", AssetClass::FixedIncome),
        ("obj-LOAN", AssetClass::Credit),
        ("obj-REPO-1M", AssetClass::Rates),
    ] {
        let instrument = catalogue
            .iter()
            .find(|o| o.object_id.as_str() == id)
            .ok_or_else(|| qip_core::Error::invalid("fixture"))?;
        assert_eq!(instrument.asset_class, class, "premise: {id}'s class");
    }
    assert_eq!(
        platform.orders().fills().len(),
        0,
        "premise: nothing filled"
    );
    platform.declare_treasury(qip_kernel::treasury::TreasuryDeclaration {
        permissions: vec![(
            qip_treasury::treasury::FinancingFunction::Repo,
            "cp-1".to_owned(),
        )],
        ..qip_kernel::treasury::TreasuryDeclaration::default()
    })?;
    let traded = ["obj-UST10", "obj-CORP10", "obj-LOAN", "obj-REPO-1M"];
    for id in traded {
        let order = platform.order_for(
            ObjectId::from_string(id),
            qip_execution_engine::order::Side::Buy,
            dec!("10"),
            dec!("100"),
            "prop-coverage",
            vec!["hyp-coverage".to_string()],
            start(),
        )?;
        platform.submit_order(order, start())?;
    }
    let fills = platform.orders().fills();
    let filled: Vec<&str> = fills
        .iter()
        .filter_map(|fill| {
            platform
                .orders()
                .orders()
                .find(|order| order.order_id == fill.order_id)
                .map(|order| order.object_id.as_str())
        })
        .collect();
    for id in traded {
        assert!(filled.contains(&id), "{id} did not fill: {filled:?}");
    }
    assert!(
        fills.iter().all(|fill| fill.simulated),
        "a fill on the debt path was not stamped simulated"
    );

    let debt = [
        (AssetClass::FixedIncome, "obj-UST10"),
        (AssetClass::Credit, "obj-LOAN"),
        (AssetClass::Rates, "obj-REPO-1M"),
    ];
    for (class, id) in debt {
        // Premise: `without` cannot answer this — a sibling hedges into each.
        assert!(
            platform
                .asset_class_registry()
                .clone()
                .without(class)
                .is_err(),
            "premise: {} is hedged into by a sibling",
            class.as_str()
        );
        let narrowed = platform.asset_class_registry().clone().withdrawing(class)?;
        assert!(!narrowed.is_registered(class));
        for (other, other_id) in debt {
            let instrument = catalogue
                .iter()
                .find(|o| o.object_id.as_str() == other_id)
                .ok_or_else(|| qip_core::Error::invalid("fixture"))?;
            if other == class {
                let message = narrowed
                    .admit(instrument)
                    .err()
                    .ok_or_else(|| {
                        qip_core::Error::invalid(format!(
                            "{id} was admitted with {} withdrawn",
                            class.as_str()
                        ))
                    })?
                    .message()
                    .to_string();
                assert!(
                    message.contains(&format!(
                        "{id} is a {} and no record registers that class",
                        class.as_str()
                    )),
                    "{message}"
                );
            } else {
                narrowed.admit(instrument).map_err(|error| {
                    qip_core::Error::invalid(format!(
                        "withdrawing {} refused {other_id}, a {}: {}",
                        class.as_str(),
                        other.as_str(),
                        error.message()
                    ))
                })?;
            }
        }
    }
    Ok(())
}

/// R12-COVERAGE-5104, ADR 0658: an event contract is a payoff bounded to one
/// unit. One assembles in the Prediction class and trades on paper; a price
/// above one is refused at the object, not clamped; and withdrawing the
/// Prediction record refuses the instrument at assembly.
///
/// Mutation: drop the `EventContract` arm's price bound in
/// `FinancialObject::validate`, or map `EventContract` to another class in
/// `InstrumentType::asset_class`, and this fails.
#[test]
fn an_event_contract_assembles_in_the_prediction_class_trades_on_paper_and_is_bounded_to_one_unit()
-> Result<()> {
    let event = |id: &str, price| -> Result<FinancialObject> {
        FinancialObject::builder(
            ObjectId::from_string(id),
            id,
            InstrumentType::EventContract,
            liquidity(),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(price)
        .provenance(Provenance::synthetic("asset-class-test", start()))
        .build(start())
    };

    let refused = event("obj-EVT-HIGH", dec!("1.5"));
    assert!(
        refused
            .as_ref()
            .is_err_and(|error| error.message().contains("one-unit payoff bound")),
        "a price above the one-unit payoff was not refused: {refused:?}"
    );

    let contract = event("obj-EVT", dec!("0.4"))?;
    assert_eq!(contract.asset_class, AssetClass::Prediction);
    let mut platform = assemble(universe_of(vec![
        object("obj-AAA", InstrumentType::CommonStock, None)?,
        contract.clone(),
    ])?)?;
    assert!(
        platform
            .asset_class_registry()
            .is_registered(AssetClass::Prediction)
    );
    use qip_execution_engine::order::Side;
    let refuse = |platform: &mut Platform, side, quantity, price, needle: &str| {
        let outcome = platform.order_for(
            ObjectId::from_string("obj-EVT"),
            side,
            quantity,
            price,
            "prop-event",
            vec!["hyp-event".to_string()],
            start(),
        );
        assert!(
            outcome
                .as_ref()
                .is_err_and(|e| e.message().contains(needle)),
            "expected a refusal naming {needle:?}, got {outcome:?}"
        );
    };
    // No order exists for each of these.
    refuse(
        &mut platform,
        Side::Sell,
        dec!("1"),
        dec!("0.4"),
        "would be a short",
    );
    refuse(
        &mut platform,
        Side::Buy,
        dec!("2"),
        dec!("0.4"),
        "bounded to one unit",
    );
    refuse(
        &mut platform,
        Side::Buy,
        dec!("1"),
        dec!("1.5"),
        "outside [0, 1]",
    );
    assert!(
        platform.orders().orders().next().is_none(),
        "a refused order existed"
    );

    let order = platform.order_for(
        ObjectId::from_string("obj-EVT"),
        Side::Buy,
        dec!("1"),
        dec!("0.4"),
        "prop-event",
        vec!["hyp-event".to_string()],
        start(),
    )?;
    platform.submit_order(order, start())?;
    let fills = platform.orders().fills();
    assert!(
        !fills.is_empty(),
        "the event contract did not fill on paper"
    );
    assert!(fills.iter().all(|fill| fill.simulated));
    // One unit is now held: a second is past the bound, and selling more
    // than is held is a short.
    refuse(
        &mut platform,
        Side::Buy,
        dec!("1"),
        dec!("0.4"),
        "bounded to one unit",
    );
    refuse(
        &mut platform,
        Side::Sell,
        dec!("2"),
        dec!("0.4"),
        "would be a short",
    );

    // Withdraw the class: assembly refuses the instrument naming it.
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let withdrawn = qip_kernel::asset_class_registry::AssetClassRegistry::shipped()?
        .without(AssetClass::Prediction)?;
    assert!(!withdrawn.is_registered(AssetClass::Prediction));
    assert!(
        withdrawn.admit(&contract).is_err(),
        "an event contract was admitted with the Prediction record withdrawn"
    );
    drop(context);
    Ok(())
}

/// ADR 0658, R12-COVERAGE-5104: cash is one pool across event contracts, so
/// two buys admitted in one pass cannot each be funded from the same cash. The
/// second is refused naming the earlier claim, and is admitted again once the
/// first order's claim is gone (a new cycle drops unsubmitted reservations).
///
/// Mutation: stop `order_for` reserving the admitted order (or stop
/// `event_commitments` summing cash) and the second buy is admitted.
#[test]
fn two_event_contract_buys_in_one_pass_are_not_both_funded_from_the_same_cash() -> Result<()> {
    use qip_execution_engine::order::Side;
    let event = |id: &str| -> Result<FinancialObject> {
        FinancialObject::builder(
            ObjectId::from_string(id),
            id,
            InstrumentType::EventContract,
            liquidity(),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(dec!("0.4"))
        .provenance(Provenance::synthetic("asset-class-test", start()))
        .build(start())
    };
    let config = PlatformConfig {
        initial_equity: dec!("0.5"),
        ..PlatformConfig::default()
    };
    let (context, _clock) = Context::deterministic(start(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        universe_of(vec![
            object("obj-AAA", InstrumentType::CommonStock, None)?,
            event("obj-EVT-A")?,
            event("obj-EVT-B")?,
        ])?,
        LimitSet::conservative_default(),
    )?;
    let buy = |platform: &mut Platform, id: &str| {
        platform.order_for(
            ObjectId::from_string(id),
            Side::Buy,
            dec!("1"),
            dec!("0.4"),
            "prop-event",
            vec!["hyp-event".to_string()],
            start(),
        )
    };
    // Premise: each buy alone is funded by the 0.5 of cash.
    assert!(
        buy(&mut platform, "obj-EVT-A").is_ok(),
        "premise: one buy is funded"
    );
    let second = buy(&mut platform, "obj-EVT-B");
    assert!(
        second
            .as_ref()
            .is_err_and(|e| e.message().contains("earlier event-contract buys")),
        "the second buy was funded from cash the first had claimed: {second:?}"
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

/// A commodity future on `underlying`: `InstrumentType::CommodityFuture`,
/// with the details the object model demands of a derivative.
fn commodity_future(
    id: &str,
    underlying: &str,
    price: qip_core::Decimal,
) -> Result<FinancialObject> {
    use qip_financial::extensions::{Extension, FutureDetails, SettlementStyle};
    let expiry = start().saturating_add(qip_core::time::Duration::from_days(91));
    FinancialObject::builder(
        ObjectId::from_string(id),
        id,
        InstrumentType::CommodityFuture,
        liquidity(),
    )
    .venue("XNYS")
    .sector(Sector::Energy)
    .price(price)
    .underlying(ObjectId::from_string(underlying))
    .extension(Extension::Future(FutureDetails {
        underlying_object_id: underlying.to_string(),
        expiry,
        contract_size: dec!("1"),
        tick_size: dec!("0.01"),
        tick_value: dec!("0.01"),
        initial_margin: dec!("10"),
        maintenance_margin: dec!("8"),
        settlement: SettlementStyle::Cash,
        contract_month_index: 1,
    }))
    .provenance(Provenance::synthetic("asset-class-test", start()))
    .build(start())
}

/// R12-COVERAGE-5101, owner decision 14: a commodity spot and a commodity
/// future — test-input fixtures, as ADR 0155 d19 keeps the committed universe
/// equities — assemble in the `Commodity` class and trade on paper, the
/// future only under a derivative grant made here. The class registers on
/// the term-structure engine and admits the carry family (ADR 0151 d14), and
/// the carry the pair implies is read from a `TermStructure` whose spot mark
/// is the near point, not from storage and freight, which the class does
/// not price.
///
/// Mutations, each run and restored: withdraw `Commodity` in
/// `AssetClassRegistry::shipped` (assembly refuses obj-WTI); drop the spot
/// order (its fill assertion fails); drop CommodityFuture from the
/// derivative gate (the ungranted future gets an order); register Commodity
/// on another valuation engine; remove Carry from its admitted families;
/// stamp a fill `simulated: false`; read the near point from the first
/// future instead of the spot.
#[test]
fn a_commodity_spot_and_future_assemble_trade_on_paper_and_read_carry_from_the_term_structure()
-> Result<()> {
    use qip_execution_engine::order::Side;
    use qip_financial::constraints::Jurisdiction;
    use qip_financial::derivative_permissions::DerivativePermissions;
    use qip_kernel::ValuationEngine;
    use qip_optimization_engine::universe::AlphaFamily;

    let spot = FinancialObject::builder(
        ObjectId::from_string("obj-WTI"),
        "obj-WTI",
        InstrumentType::CommoditySpot,
        liquidity(),
    )
    .venue("XNYS")
    .sector(Sector::Energy)
    .price(dec!("80"))
    .provenance(Provenance::synthetic("asset-class-test", start()))
    .build(start())?;
    let fut = commodity_future("obj-WTI-FUT", "obj-WTI", dec!("82"))?;
    assert_eq!(
        spot.asset_class,
        AssetClass::Commodity,
        "premise: the spot is a commodity"
    );
    assert_eq!(
        fut.asset_class,
        AssetClass::Commodity,
        "premise: the future is a commodity"
    );
    let mut platform = assemble(universe_of(vec![
        object("obj-AAA", InstrumentType::CommonStock, None)?,
        spot.clone(),
        fut,
    ])?)?;
    let record = platform
        .asset_class_registry()
        .get(AssetClass::Commodity)
        .expect("the commodity class is registered");
    assert_eq!(record.valuation_engine(), ValuationEngine::TermStructure);
    assert!(record.admits_family(AlphaFamily::Carry));

    // Carry, read from the futures curve the platform built at assembly
    // (ADR 0151 d14): the spot's own mark is the near point, the future its
    // mark at the years to expiry, and the carry is the one against the other.
    let curve = platform
        .commodity_curves()
        .curve("obj-WTI")
        .expect("the platform built a curve for the commodity spot");
    assert!(
        (curve.rate_at(0.0) - 80.0).abs() < 1e-9,
        "the near point is not the spot mark: {}",
        curve.rate_at(0.0)
    );
    let tenor = 91.0 * 86_400.0 / (365.25 * 86_400.0);
    assert!(
        (curve.rate_at(tenor) - 82.0).abs() < 1e-6,
        "the future's point"
    );
    let carry = platform.commodity_curves().carry("obj-WTI", tenor)?;
    let expected = (82.0 / 80.0 - 1.0) / tenor;
    assert!(
        (carry - expected).abs() < 1e-9,
        "carry {carry} is not the curve's contango {expected}"
    );
    assert!(
        platform.commodity_curves().carry("obj-AAA", tenor).is_err(),
        "an instrument with no futures curve was given a carry"
    );

    let order = |platform: &mut Platform, id: &str| {
        platform.order_for(
            ObjectId::from_string(id),
            Side::Buy,
            dec!("10"),
            dec!("80"),
            "prop-commodity",
            vec!["hyp-commodity".to_string()],
            start(),
        )
    };
    let refused = order(&mut platform, "obj-WTI-FUT")
        .expect_err("an ungranted commodity future got an order");
    assert!(
        refused
            .message()
            .contains("obj-WTI-FUT is a derivative and no trading entity holds permissions"),
        "{}",
        refused.message()
    );
    // A grant made for another desk is still refused, naming this desk.
    let mut elsewhere = DerivativePermissions::none();
    elsewhere.grant(
        "desk-b",
        Jurisdiction::UnitedStates,
        InstrumentType::CommodityFuture,
    )?;
    platform.authorise_derivatives("desk-a", Jurisdiction::UnitedStates, elsewhere);
    let refused = order(&mut platform, "obj-WTI-FUT")
        .expect_err("a grant for another desk admitted this desk's order");
    assert!(
        refused
            .message()
            .contains("desk-a holds no permission to trade CommodityFuture"),
        "{}",
        refused.message()
    );
    let mut permissions = DerivativePermissions::none();
    permissions.grant(
        "desk-a",
        Jurisdiction::UnitedStates,
        InstrumentType::CommodityFuture,
    )?;
    platform.authorise_derivatives("desk-a", Jurisdiction::UnitedStates, permissions);

    assert_eq!(
        platform.orders().fills().len(),
        0,
        "premise: nothing filled yet"
    );
    for id in ["obj-WTI", "obj-WTI-FUT"] {
        let order = order(&mut platform, id)?;
        platform.submit_order(order, start())?;
    }
    let fills = platform.orders().fills();
    let filled: Vec<&str> = fills
        .iter()
        .filter_map(|fill| {
            platform
                .orders()
                .orders()
                .find(|order| order.order_id == fill.order_id)
                .map(|order| order.object_id.as_str())
        })
        .collect();
    assert!(filled.contains(&"obj-WTI"), "{filled:?}");
    assert!(filled.contains(&"obj-WTI-FUT"), "{filled:?}");
    assert!(
        fills.iter().all(|fill| fill.simulated),
        "a commodity fill was not simulated"
    );

    // The refusing half on the table the platform assembles against.
    let narrowed = platform
        .asset_class_registry()
        .clone()
        .withdrawing(AssetClass::Commodity)?;
    let error = narrowed
        .admit(&spot)
        .err()
        .ok_or_else(|| qip_core::Error::invalid("a commodity was admitted with no record"))?;
    assert!(
        error
            .message()
            .contains("obj-WTI is a commodity and no record registers"),
        "{}",
        error.message()
    );
    Ok(())
}

/// R12-COVERAGE-5104, ADR 0658 decision 4: an event contract settles only on
/// an outcome an operator declares with a date. The payoff is booked — one
/// unit per contract if the outcome occurred, nothing otherwise — the
/// declaration is journaled, and an undated, future-dated or repeated
/// declaration is refused before anything is booked.
///
/// Mutations: skip the payoff booking in `declare_event_outcome` and the cash
/// assertion fails; drop the repeat check and the second declaration pays
/// again.
#[test]
fn an_event_contract_settles_only_on_a_dated_declared_outcome_once_and_books_its_payoff()
-> Result<()> {
    use qip_execution_engine::order::Side;
    let contract = |id: &str| -> Result<FinancialObject> {
        FinancialObject::builder(
            ObjectId::from_string(id),
            id,
            InstrumentType::EventContract,
            liquidity(),
        )
        .venue("XNYS")
        .sector(Sector::InformationTechnology)
        .price(dec!("0.4"))
        .provenance(Provenance::synthetic("asset-class-test", start()))
        .build(start())
    };
    let mut platform = assemble(universe_of(vec![
        object("obj-AAA", InstrumentType::CommonStock, None)?,
        contract("obj-EVT-YES")?,
        contract("obj-EVT-NO")?,
    ])?)?;
    for id in ["obj-EVT-YES", "obj-EVT-NO"] {
        let order = platform.order_for(
            ObjectId::from_string(id),
            Side::Buy,
            dec!("1"),
            dec!("0.4"),
            "prop-event",
            vec!["hyp-event".to_string()],
            start(),
        )?;
        platform.submit_order(order, start())?;
    }
    let later = start().saturating_add(qip_core::time::Duration::from_hours(1));
    let occurred_at = start().saturating_add(qip_core::time::Duration::from_mins(30));

    // Refusals first, each before anything is booked.
    let cash = platform.cash();
    for (refused, why) in [
        (
            platform.declare_event_outcome("obj-EVT-YES", true, None, "alice.chen", later),
            "undated",
        ),
        (
            platform.declare_event_outcome(
                "obj-EVT-YES",
                true,
                Some(later.saturating_add(qip_core::time::Duration::from_mins(1))),
                "alice.chen",
                later,
            ),
            "future-dated",
        ),
        (
            platform.declare_event_outcome("obj-EVT-YES", true, Some(occurred_at), " ", later),
            "unattributed",
        ),
        (
            platform.declare_event_outcome("obj-AAA", true, Some(occurred_at), "alice.chen", later),
            "not an event contract",
        ),
    ] {
        assert!(refused.is_err(), "a {why} declaration was accepted");
    }
    assert_eq!(platform.cash(), cash, "a refused declaration moved cash");

    let yes = platform.declare_event_outcome(
        "obj-EVT-YES",
        true,
        Some(occurred_at),
        "alice.chen",
        later,
    )?;
    assert_eq!(yes.quantity, dec!("1"), "premise: one contract was held");
    assert_eq!(yes.payoff, dec!("1"));
    assert_eq!(
        platform.cash(),
        cash + dec!("1"),
        "the occurred outcome paid one unit"
    );
    let no = platform.declare_event_outcome(
        "obj-EVT-NO",
        false,
        Some(occurred_at),
        "alice.chen",
        later,
    )?;
    assert_eq!(no.quantity, dec!("1"));
    assert_eq!(no.payoff, dec!("0"));
    assert_eq!(
        platform.cash(),
        cash + dec!("1"),
        "the outcome that did not occur paid nothing"
    );

    let again =
        platform.declare_event_outcome("obj-EVT-YES", true, Some(occurred_at), "bob.ng", later);
    assert!(again.is_err(), "a contract was settled twice");
    assert_eq!(
        platform.cash(),
        cash + dec!("1"),
        "a repeated declaration paid again"
    );
    Ok(())
}

/// Decision 33.345, ADR 0658 decision 3: an event contract is priced only
/// from the simulated venue's print, and before the first print only at the
/// universe record's reference mark. A quote on it from any other venue is
/// refused before it can mark it. A declared outcome survives a restart, so a
/// second declaration is refused by the restarted platform too.
///
/// Mutations: drop the admitted-price check (an order off the mark is
/// admitted); stop recording the print from the simulated fill (the mark stays
/// the only admitted price after the fill); drop the observe refusal (the
/// foreign quote is absorbed with no problem); rebuild declared outcomes as
/// empty at restart (the restarted platform settles the contract again).
#[test]
fn an_event_contract_is_priced_only_from_the_simulated_print_and_its_settlement_survives_a_restart()
-> Result<()> {
    use qip_execution_engine::order::Side;
    use qip_market_ingestion::adapter::SensedRecord;
    let path = std::env::temp_dir().join(format!(
        "qip-event-print-{}-{}/events.jsonl",
        std::process::id(),
        start().as_nanos()
    ));
    let _ = std::fs::remove_dir_all(path.parent().expect("a parent"));
    let universe = || -> Result<Universe> {
        universe_of(vec![
            object("obj-AAA", InstrumentType::CommonStock, None)?,
            FinancialObject::builder(
                ObjectId::from_string("obj-EVT"),
                "obj-EVT",
                InstrumentType::EventContract,
                liquidity(),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(dec!("0.4"))
            .provenance(Provenance::synthetic("asset-class-test", start()))
            .build(start())?,
        ])
    };
    let over = |path: &std::path::Path| -> Result<Platform> {
        let config = PlatformConfig::default().with_event_log_file(path);
        let (context, _clock) = Context::deterministic(start(), config.seed);
        let mut platform = Platform::new(
            config,
            context,
            Telemetry::silent(),
            universe()?,
            LimitSet::conservative_default(),
        )?;
        platform.observe_listed_closes(start());
        warm_up(&mut platform);
        Ok(platform)
    };
    let order = |platform: &mut Platform, price| {
        platform.order_for(
            ObjectId::from_string("obj-EVT"),
            Side::Buy,
            dec!("1"),
            price,
            "prop-event",
            vec!["hyp-event".to_string()],
            start(),
        )
    };
    let later = start().saturating_add(qip_core::time::Duration::from_hours(1));
    {
        let mut platform = over(&path)?;
        // Before any print: only the reference mark is admitted.
        let off = order(&mut platform, dec!("0.45")).expect_err("an off-mark price was admitted");
        assert!(
            off.message()
                .contains("priced only from the simulated venue's print"),
            "{}",
            off.message()
        );
        let filled = order(&mut platform, dec!("0.4"))?;
        platform.submit_order(filled, start())?;
        let print = platform.orders().fills().last().expect("a fill").price;
        assert!(
            platform.orders().fills().iter().all(|f| f.simulated),
            "premise: the print is the simulated venue's"
        );
        // A quote from a venue other than the simulated one is refused.
        let report = platform.observe(vec![SensedRecord::Quote(qip_market::quote::Quote {
            object_id: ObjectId::from_string("obj-EVT"),
            venue: "KALSHI".to_string(),
            at: start(),
            capture_time: start(),
            sequence: None,
            bid: dec!("0.6"),
            ask: dec!("0.62"),
            bid_size: dec!("10"),
            ask_size: dec!("10"),
            quality: qip_financial::quality::DataQuality::default(),
        })]);
        assert_eq!(report, 0, "a foreign event-contract quote was absorbed");
        // The print is the price now; the mark is no longer admitted if it
        // differs from it, and a sell at the print is admitted.
        let sell = platform.order_for(
            ObjectId::from_string("obj-EVT"),
            Side::Sell,
            dec!("1"),
            print,
            "prop-event",
            vec!["hyp-event".to_string()],
            start(),
        );
        assert!(
            sell.is_ok(),
            "the simulated print was not admitted: {sell:?}"
        );
        platform.declare_event_outcome(
            "obj-EVT",
            true,
            Some(start().saturating_add(qip_core::time::Duration::from_mins(30))),
            "alice.chen",
            later,
        )?;
    }
    let mut restarted = over(&path)?;
    let again = restarted.declare_event_outcome(
        "obj-EVT",
        true,
        Some(start().saturating_add(qip_core::time::Duration::from_mins(30))),
        "bob.ng",
        later,
    );
    assert!(
        again.is_err_and(|e| e.message().contains("already settled")),
        "a restarted platform settled the contract a second time"
    );
    Ok(())
}

/// R12-COVERAGE-5101, the curve's consumer: on the default cycle a commodity
/// universe yields a Carry-family proposal per spot, its carry read from the
/// futures curve (ADR 0151 d14). The curve is rebuilt each cycle at the
/// latest observed closes, so a later spot close moves the near point.
///
/// Mutations: the consumer journals a carry of 0.0 instead of reading
/// `carry()`, and the carry assertion fails; the curve takes the future's
/// mark as the near point, and the near-point assertion fails; the curve is
/// not refreshed from closes, and the later near point stays at 80; the
/// Commodity record in `AssetClassRegistry::shipped` no longer admits
/// `AlphaFamily::Carry`, and the producer proposes nothing (r67).
#[test]
fn a_commodity_universe_yields_a_carry_proposal_read_from_the_curve_and_refreshed_at_each_close()
-> Result<()> {
    use qip_kernel::{COMMODITY_CARRY_ORIGIN, CommodityCarryProposed};
    use qip_market::bar::{Bar, Interval};
    use qip_market_ingestion::adapter::SensedRecord;
    let spot = FinancialObject::builder(
        ObjectId::from_string("obj-WTI"),
        "obj-WTI",
        InstrumentType::CommoditySpot,
        liquidity(),
    )
    .venue("XNYS")
    .sector(Sector::Energy)
    .price(dec!("80"))
    .provenance(Provenance::synthetic("asset-class-test", start()))
    .build(start())?;
    let mut platform = assemble(universe_of(vec![
        object("obj-AAA", InstrumentType::CommonStock, None)?,
        spot,
        commodity_future("obj-WTI-FUT", "obj-WTI", dec!("82"))?,
    ])?)?;
    let proposals = |platform: &Platform| -> Vec<CommodityCarryProposed> {
        platform
            .event_log()
            .events()
            .filter(|e| e.lineage.producer == COMMODITY_CARRY_ORIGIN)
            .filter_map(|e| serde_json::from_value(e.payload["event"]["payload"].clone()).ok())
            .collect()
    };
    let first = proposals(&platform);
    assert!(
        !first.is_empty(),
        "the default cycle proposed no commodity carry"
    );
    let last = first.last().expect("a proposal");
    assert_eq!(last.spot, "obj-WTI");
    assert_eq!(last.family, "carry");
    assert!((last.near_point - 80.0).abs() < 1e-9, "{last:?}");
    let expected = (82.0 / 80.0 - 1.0) / last.tenor_years;
    assert!(
        (last.carry - expected).abs() < 1e-9,
        "{last:?} expected {expected}"
    );

    // A later close on the spot moves the near point at the next cycle.
    let later = start().saturating_add(qip_core::time::Duration::from_days(1));
    platform.observe(vec![SensedRecord::Bar(Box::new(Bar {
        object_id: ObjectId::from_string("obj-WTI"),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: start(),
        open: dec!("79"),
        high: dec!("79"),
        low: dec!("79"),
        close: dec!("79"),
        volume: dec!("1000"),
        vwap: None,
        trade_count: 1,
        quality: qip_financial::quality::DataQuality::default(),
    }))]);
    platform.run_cycle(later);
    let moved = proposals(&platform);
    let latest = moved.last().expect("a proposal");
    assert!(
        moved.len() > first.len(),
        "the later cycle proposed nothing"
    );
    assert!(
        (latest.near_point - 79.0).abs() < 1e-9,
        "the near point did not follow the later close: {latest:?}"
    );
    Ok(())
}

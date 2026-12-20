//! The deep brain's breadth plan, from the variable to a running plane.
//!
//! `qip_deepbrain::breadth::install` is what `main` calls; these tests call
//! it with a lookup standing in for the environment and a platform built the
//! way the kernel's own constructor builds one, then run a cycle — so the
//! assertion is about what the binary's path does, not what a file says.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeMap;

use qip_core::error::Result;
use qip_core::{Context, Decimal, Timestamp};
use qip_deepbrain::breadth::{PLAN_VARIABLE, install, load};
use qip_events::Topic;
use qip_financial::universe::Universe;
use qip_kernel::event_markets::EventMarketsSimulated;
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use qip_streaming::envelope::StreamEnvelope;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )
}

/// A platform whose book already holds the two returns the shipped tail
/// limits need: three real cycles, each recording the book's own equity
/// (R12-RISK-4095, owner decision 33.286). The market factory rests ladders
/// against those limits, and an unmeasured book is refused, which is the
/// control working, not what the tests that seed a market are about.
fn measured_platform() -> Result<Platform> {
    let mut platform = platform()?;
    for _ in 0..3 {
        platform.run_cycle(start());
    }
    Ok(platform)
}

const PLAN_TEMPLATE: &str = r#"{
  "market_factory": {
    "permissions": [FACTORY_PERMISSIONS    ],
    "markets": [
      {"venue": "simulated-venue", "product": "obj-CREATED", "jurisdiction": "GB",
       "reference_price": "100", "half_spread": "0.5", "level_step": "0.25",
       "level_size": "10", "levels": 3, "tolerance": "0.05", "inventory": "30",
       "mark_source": "obj-NEVER-OBSERVED"}
    ],
    "records": [FACTORY_RECORDS]
  },
  "event_markets": {"source": "synthetic", "entity": "desk", "jurisdiction": "GB",
    "permissions": [EVENT_PERMISSIONS]}
}"#;

/// The event plane's creation register as plan JSON: `create`, `list` and
/// `seed` from all three authorities for its market and every outcome
/// instrument in GB — creation to build it, listing to take it in, seeding to
/// rest a paper quote on it (R12-COVERAGE-5107) — less any `(authority,
/// action, product)` in `revoked`.
fn event_permissions(revoked: &[(&str, &str, &str)]) -> String {
    let mut permissions = Vec::new();
    for product in [
        "SYNTH-PREDICT-MARKET",
        "SYNTH-PREDICT-CUT",
        "SYNTH-PREDICT-HOLD",
        "SYNTH-PREDICT-HIKE",
    ] {
        for action in ["create", "list", "seed"] {
            for authority in ["venue", "product", "jurisdiction"] {
                if revoked.contains(&(authority, action, product)) {
                    continue;
                }
                permissions.push(format!(
                    r#"{{"authority": "{authority}", "action": "{action}", "venue": "SYNTH-PREDICT", "product": "{product}", "jurisdiction": "GB", "reference": "{authority} approval for {product}"}}"#
                ));
            }
        }
    }
    permissions.join(",\n      ")
}

/// The full plan: a factory market and the event plane, every permission
/// recorded.
fn full_plan() -> String {
    let (permissions, records) = traced_factory(None);
    PLAN_TEMPLATE
        .replace("FACTORY_PERMISSIONS", &permissions)
        .replace("FACTORY_RECORDS", &records)
        .replace("EVENT_PERMISSIONS", &event_permissions(&[]))
}

/// The record kind each authority's permission rests on (decision 33.111).
fn record_kind(authority: &str) -> &'static str {
    match authority {
        "venue" => "simulated venue rulebook entry",
        "product" => "simulated product approval",
        _ => "simulated jurisdiction record",
    }
}

/// A SIMULATED / paper record for `authority` permitting create, list and
/// seed of obj-CREATED at the simulated venue in GB, as committed text.
fn fixture_record(authority: &str) -> String {
    let permits: Vec<String> = ["create", "list", "seed"]
        .iter()
        .map(|action| {
            format!(
                r#"{{"action": "{action}", "venue": "simulated-venue", "product": "obj-CREATED", "jurisdiction": "GB"}}"#
            )
        })
        .collect();
    format!(
        r#"{{"posture": "SIMULATED / paper", "authority": "{authority}", "kind": "{}", "issued_under": "test fixture", "note": "a fixture record for the breadth tests", "permits": [{}]}}"#,
        record_kind(authority),
        permits.join(", ")
    )
}

/// The factory's nine permissions, each citing its authority's fixture
/// record by path and SHA-256, less `revoked`, and the records they cite as
/// plan JSON. Every factory permission a plan carries must trace (owner
/// decision 33.111), so these fixtures cite records rather than free text.
fn traced_factory(revoked: Option<(&str, &str)>) -> (String, String) {
    let mut permissions = Vec::new();
    let mut records = Vec::new();
    for authority in ["venue", "product", "jurisdiction"] {
        let body = fixture_record(authority);
        let path = format!("fixtures/{authority}.json");
        let hash = qip_core::hash::sha256_hex(body.as_bytes());
        records.push(format!(
            r#"{{"path": "{path}", "body": {}}}"#,
            serde_json::to_string(&body).unwrap()
        ));
        for action in ["create", "list", "seed"] {
            if revoked == Some((authority, action)) {
                continue;
            }
            permissions.push((
                action,
                authority,
                format!(
                    r#"{{"authority": "{authority}", "action": "{action}", "venue": "simulated-venue", "product": "obj-CREATED", "jurisdiction": "GB", "reference": "{path}#sha256={hash}"}}"#
                ),
            ));
        }
    }
    // The order the plan has always listed them in: by action, then authority.
    let order = |action: &str| ["create", "list", "seed"].iter().position(|a| *a == action);
    let authority_order = |authority: &str| {
        ["venue", "product", "jurisdiction"]
            .iter()
            .position(|a| *a == authority)
    };
    permissions.sort_by_key(|(action, authority, _)| (order(action), authority_order(authority)));
    (
        permissions
            .into_iter()
            .map(|(_, _, line)| line)
            .collect::<Vec<_>>()
            .join(",\n      "),
        records.join(",\n      "),
    )
}

fn plan_file(name: &str, text: &str) -> Result<String> {
    let path = std::env::temp_dir().join(format!(
        "qip-deepbrain-breadth-{}-{name}.json",
        std::process::id()
    ));
    std::fs::write(&path, text)
        .map_err(|error| qip_core::Error::io(format!("cannot write the plan: {error}")))?;
    Ok(path.to_string_lossy().into_owned())
}

fn lookup(map: BTreeMap<String, String>) -> impl Fn(&str) -> Option<String> {
    move |name| map.get(name).cloned()
}

/// Unset is no breadth: nothing installs and the platform's planes stay
/// empty. Mutation: default to an empty plan instead of `None` and the
/// install returns lines.
#[test]
fn an_unset_plan_installs_nothing() -> Result<()> {
    let mut platform = platform()?;
    let none = lookup(BTreeMap::new());
    assert!(load(&none)?.is_none());
    assert!(install(&mut platform, &none, start())?.is_none());
    assert!(platform.market_factory().is_none());
    assert!(platform.event_markets().is_none());
    Ok(())
}

/// Set, the plan reaches the platform the binary runs: the market is seeded
/// on the simulated venue and the event plane lists its market at the first
/// cycle. Mutation: drop the `platform.install_breadth` call from
/// `breadth::install` and both are absent.
#[test]
fn a_plan_file_installs_the_factory_and_the_event_plane_into_the_running_platform() -> Result<()> {
    let path = plan_file("good", &full_plan())?;
    let mut platform = measured_platform()?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)]));
    let lines = install(&mut platform, &set, start())?.expect("a plan was set");
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        platform
            .market_factory()
            .and_then(|stage| stage.factory().market("obj-CREATED"))
            .map(|market| market.stage.as_str()),
        Some("seeded")
    );
    platform.run_cycle(start());
    assert_eq!(
        platform
            .event_markets()
            .map(|plane| plane.markets().count()),
        Some(1)
    );
    Ok(())
}

/// A plan that does not parse, names an unknown section, or is empty stops
/// start-up as a configuration error. Mutation: drop `deny_unknown_fields`
/// from `BreadthPlan` and the misspelt section is silently ignored.
///
/// The misspelt plan carries a real section beside the misspelling, and each
/// case asserts its own reason. This test once used `{"market_factroy":
/// null}` alone and only checked the `configuration:` prefix: with
/// `deny_unknown_fields` deleted that plan parsed as empty, the empty-plan
/// refusal fired instead, and the test passed the very mutation it names.
#[test]
fn a_malformed_misspelt_or_empty_plan_is_a_configuration_error() -> Result<()> {
    const EVENTS: &str = r#""event_markets": {"source": "synthetic", "entity": "desk"}"#;
    let premise = plan_file("events-only", &format!("{{{EVENTS}}}"))?;
    let premise = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), premise)]));
    assert!(
        load(&premise)?.is_some(),
        "premise: the section beside the misspelling loads on its own"
    );
    let misspelt = format!(r#"{{{EVENTS}, "market_factroy": null}}"#);
    for (name, text, reason) in [
        ("broken", "{ not json", "does not parse"),
        ("misspelt", misspelt.as_str(), "does not parse"),
        ("empty", "{}", "names a plan with no section"),
    ] {
        let path = plan_file(name, text)?;
        let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)]));
        let refused = load(&set).expect_err("a bad plan loaded");
        assert!(
            refused.message().starts_with("configuration:"),
            "{name}: {}",
            refused.message()
        );
        assert!(
            refused.message().contains(reason),
            "{name} was refused, but not because {reason}: {}",
            refused.message()
        );
    }
    Ok(())
}

/// The object whose observed price marks the created market, so the market
/// survives its economic review and only the legal check can withdraw it.
const MARK: &str = "OBJ00000000000000000MARK";

fn plan_without(revoked: Option<(&str, &str)>) -> String {
    let (permissions, records) = traced_factory(revoked);
    format!(
        r#"{{
  "market_factory": {{
    "permissions": [{permissions}],
    "markets": [
      {{"venue": "simulated-venue", "product": "obj-CREATED", "jurisdiction": "GB",
       "reference_price": "100", "half_spread": "0.5", "level_step": "0.25",
       "level_size": "10", "levels": 3, "tolerance": "0.05", "inventory": "30",
       "mark_source": "{MARK}"}}
    ],
    "records": [{records}]
  }}
}}"#
    )
}

fn mark(platform: &mut Platform, at: Timestamp) {
    use qip_core::{Decimal, ObjectId};
    use qip_financial::quality::DataQuality;
    use qip_market::bar::{Bar, Interval};
    use qip_market_ingestion::adapter::SensedRecord;
    let bar = Bar {
        object_id: ObjectId::from_string(MARK),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: at.saturating_sub(qip_core::Duration::from_days(1)),
        open: Decimal::from_f64(100.0).unwrap(),
        high: Decimal::from_f64(100.2).unwrap(),
        low: Decimal::from_f64(99.8).unwrap(),
        close: Decimal::from_f64(100.0).unwrap(),
        volume: Decimal::from_f64(1_000_000.0).unwrap(),
        trade_count: 5_000,
        vwap: Decimal::from_f64(100.0),
        quality: DataQuality::default(),
    };
    platform.observe(vec![SensedRecord::Bar(Box::new(bar))]);
}

fn stage(platform: &Platform) -> Option<&'static str> {
    platform
        .market_factory()
        .and_then(|stage| stage.factory().market("obj-CREATED"))
        .map(|market| market.stage.as_str())
}

/// R12-EXEC-5081 from the binary's path: an operator deletes the legal
/// opinion a created market's seeding rests on from the plan file the node
/// was started with, and the next cycle the run loop drives withdraws the
/// market. Before this, permissions were fixed at install and no binary
/// could revoke one, so the monitor's legal check could not fire.
///
/// Calls what `node::run_with` calls — `PermissionWatch::refresh` then
/// `node::step` — with the watch built by `from_lookup`, as `main` builds it.
///
/// Mutations: (1) make `refresh` return `Ok(None)` without applying — the
/// market stays seeded after the revocation; (2) make `revoke_all` skip
/// `revoke_market_permissions` — the unreadable-plan half stays seeded.
#[test]
fn a_permission_revoked_in_the_plan_file_withdraws_the_created_market_at_the_next_cycle()
-> Result<()> {
    use qip_deepbrain::breadth::PermissionWatch;
    use qip_deepbrain::node::step;
    let interval = qip_core::Duration::from_secs(300);

    for unreadable in [false, true] {
        let path = plan_file(&format!("revocable-{unreadable}"), &plan_without(None))?;
        let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path.clone())]));
        let mut platform = measured_platform()?;
        install(&mut platform, &set, start())?.expect("a plan was set");
        let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");

        mark(&mut platform, start());
        assert_eq!(watch.refresh(&mut platform)?, Some(9));
        let _ = step(&mut platform, start(), interval);
        assert_eq!(
            stage(&platform),
            Some("seeded"),
            "premise: a marked, fully permitted market survives its review"
        );
        assert_eq!(
            watch.refresh(&mut platform)?,
            None,
            "premise: an unchanged register is not re-applied"
        );

        let later = start().saturating_add(qip_core::Duration::from_hours(1));
        if unreadable {
            std::fs::write(&path, "{ not json").unwrap();
            let refused = watch
                .refresh(&mut platform)
                .expect_err("an unreadable register was accepted");
            assert!(
                refused.message().contains("revoked"),
                "{}",
                refused.message()
            );
        } else {
            std::fs::write(&path, plan_without(Some(("jurisdiction", "seed")))).unwrap();
            assert_eq!(watch.refresh(&mut platform)?, Some(8));
        }
        mark(&mut platform, later);
        let _ = step(&mut platform, later, interval);
        assert_eq!(
            stage(&platform),
            Some("withdrawn"),
            "unreadable={unreadable}: a market kept trading on a lapsed permission"
        );
    }
    Ok(())
}

/// An event-markets plan naming one venue and one entity; `kind` and
/// `jurisdiction` are what the three runs below vary. The section records
/// `create`, `list` and `seed` from the three authorities for the plane's
/// market and each outcome instrument in GB, less any in `revoked`
/// (R12-COVERAGE-5107); the entity's `jurisdiction` is the separate trading
/// question these runs vary.
fn event_plan(kind: &str, jurisdiction: &str, revoked: &[(&str, &str, &str)]) -> String {
    format!(
        r#"{{"event_markets": {{
  "source": "synthetic",
  "entity": "desk",
  "policies": [{{
    "venue": "SYNTH-PREDICT", "kind": "{kind}", "creation": [], "trading": ["GB"],
    "products": ["SYNTH-PREDICT-CUT", "SYNTH-PREDICT-HOLD", "SYNTH-PREDICT-HIKE"],
    "minimum_age": 18
  }}],
  "entities": {{"desk": {{
    "jurisdiction": "{jurisdiction}", "eligible": true, "age_years": 30,
    "venues": ["SYNTH-PREDICT"]
  }}}},
  "jurisdiction": "GB",
  "permissions": [{permissions}]
}}}}"#,
        permissions = event_permissions(revoked)
    )
}

/// Install `plan` through the variable the binary reads, run one cycle, and
/// return what SIMULATE journaled for the event markets.
fn simulated_through_the_variable(name: &str, plan: &str) -> Result<EventMarketsSimulated> {
    let path = plan_file(name, plan)?;
    let mut platform = platform()?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)]));
    install(&mut platform, &set, start())?.expect("a plan was set");
    platform.run_cycle(start());
    let mut records = Vec::new();
    for event in platform.event_log().by_topic(Topic::ScenarioEvaluated) {
        if let Ok(decoded) = StreamEnvelope::from_frame(event)?.decode::<EventMarketsSimulated>() {
            records.push(decoded.body);
        }
    }
    Ok(records.pop().expect("SIMULATE journaled the event markets"))
}

/// R12-EVENT-5084, -5085, -5086, -5088 and -5089 on the deep brain's own
/// path: a plan read from `QIP_DEEPBRAIN_BREADTH_PLAN_PATH` makes the running
/// platform estimate an outcome distribution summing to one, price every
/// outcome from it, and rest paper quotes for an admitted entity — while a
/// venue recorded as regulated wagering, or an entity out of the venue's
/// trading jurisdictions, gets no quote and a refusal naming why, at an
/// identical price.
///
/// Mutation: in `EventMarketPlane::simulate`, skip the access book and quote
/// every outcome, and the wagering and out-of-jurisdiction runs quote; drop
/// the `policy.trading` check from `AccessBook::admit` and the
/// out-of-jurisdiction run quotes.
#[test]
fn an_event_plan_from_the_variable_prices_every_outcome_and_quotes_only_where_access_admits()
-> Result<()> {
    let admitted =
        simulated_through_the_variable("event-admitted", &event_plan("Event", "GB", &[]))?;
    let wagering =
        simulated_through_the_variable("event-wagering", &event_plan("Wagering", "GB", &[]))?;
    let abroad = simulated_through_the_variable("event-abroad", &event_plan("Event", "US", &[]))?;

    // The admitted run priced and quoted, so the empty sets below are
    // refusals and not a plane that did nothing.
    assert!(
        !admitted.decision_grade,
        "a synthetic source is research only"
    );
    let valuation = admitted.valuations.first().expect("the market was priced");
    assert_eq!(valuation.fair_values.len(), 3, "{valuation:?}");
    let total: Decimal = valuation.fair_values.values().copied().sum();
    assert_eq!(
        total,
        Decimal::ONE,
        "unit payoff: fair values are the distribution"
    );
    assert_eq!(admitted.quotes.len(), 3, "one quote per outcome");
    assert!(
        admitted.refusals.is_empty(),
        "the admitted market was refused"
    );

    for (refused, why) in [
        (&wagering, "Wagering venue"),
        (&abroad, "does not permit orders from US"),
    ] {
        assert!(refused.quotes.is_empty(), "{why}: quoted");
        assert!(refused.fills.is_empty(), "{why}: filled");
        assert!(
            refused.refusals.iter().any(|reason| reason.contains(why)),
            "{why}: not among the refusals"
        );
        assert_eq!(
            refused.valuations, admitted.valuations,
            "{why}: the price moved with availability"
        );
    }
    Ok(())
}

/// R12-COVERAGE-5107 from the binary's path: an operator deletes one outcome
/// instrument's legal opinion to be listed from the event-markets section of
/// the plan file the node was started with, and the next cycle the run loop
/// drives withdraws the event market. Until 2026-10-24 `PermissionWatch`
/// re-read only the factory's section and the event plane read its register
/// once, at install, so the edit stopped nothing. An unreadable plan revokes
/// both registers.
///
/// Mutations: (1) make `refresh` count the event entries without calling
/// `revise_event_market_permissions` (`Ok(entries.len())`) and the market is
/// still quoted after the edit; (2) make `revoke_all` skip
/// `revoke_event_market_permissions` and the unreadable-plan half is still
/// quoted.
#[test]
fn an_event_permission_revoked_in_the_plan_file_withdraws_the_event_market_at_the_next_cycle()
-> Result<()> {
    use qip_deepbrain::breadth::PermissionWatch;
    use qip_deepbrain::node::step;
    let interval = qip_core::Duration::from_secs(300);
    let quotes = |platform: &Platform| -> Result<usize> {
        let mut records = Vec::new();
        for event in platform.event_log().by_topic(Topic::ScenarioEvaluated) {
            if let Ok(decoded) =
                StreamEnvelope::from_frame(event)?.decode::<EventMarketsSimulated>()
            {
                records.push(decoded.body);
            }
        }
        Ok(records.pop().map_or(0, |record| record.quotes.len()))
    };
    let full = event_plan("Event", "GB", &[]);
    let revoked = event_plan(
        "Event",
        "GB",
        &[("jurisdiction", "list", "SYNTH-PREDICT-HOLD")],
    );
    for unreadable in [false, true] {
        let path = plan_file(&format!("event-revocable-{unreadable}"), &full)?;
        let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path.clone())]));
        let mut platform = platform()?;
        install(&mut platform, &set, start())?.expect("a plan was set");
        let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");
        assert_eq!(
            watch.refresh(&mut platform)?,
            Some(36),
            "four instruments, three acts, three authorities"
        );
        let _ = step(&mut platform, start(), interval);
        assert_eq!(
            quotes(&platform)?,
            3,
            "premise: the permitted market is quoted"
        );

        if unreadable {
            std::fs::write(&path, "{ not json").unwrap();
            assert!(watch.refresh(&mut platform).is_err());
        } else {
            std::fs::write(&path, &revoked).unwrap();
            assert_eq!(watch.refresh(&mut platform)?, Some(35));
        }
        let later = start().saturating_add(qip_core::Duration::from_hours(1));
        let _ = step(&mut platform, later, interval);
        assert_eq!(
            quotes(&platform)?,
            0,
            "unreadable={unreadable}: an event market kept quoting on a lapsed permission"
        );
        assert!(
            platform.event_markets().is_some_and(|plane| plane
                .is_withdrawn(&qip_core::ObjectId::from_string("SYNTH-PREDICT-MARKET"))),
            "unreadable={unreadable}: the event market was not withdrawn"
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// The committed market_factory plan (owner decisions 33.111 and 33.112,
// R12-EXEC-5081, R12-EXEC-1169). Nothing mounts it: dev mounts
// `dev-commerce-paper.json`, and the mount moves to this file only in the
// release patch. These tests load it explicitly, through the same variable
// and the same `install` and `PermissionWatch` the binary uses.
// ---------------------------------------------------------------------------

const COMMITTED_PLAN: &str = "data/breadth/dev-commerce-and-factory-paper.json";
const MOUNTED_PLAN: &str = "data/breadth/dev-commerce-paper.json";
const COMMITTED_PRODUCT: &str = "OBJ00000000000000000NWSC";

fn repository(path: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../..")
        .join(path)
}

fn committed_plan_text() -> String {
    std::fs::read_to_string(repository(COMMITTED_PLAN)).expect("the committed plan is readable")
}

fn committed_plan_value() -> serde_json::Value {
    serde_json::from_str(&committed_plan_text()).expect("the committed plan parses")
}

fn mark_at(platform: &mut Platform, object: &str, price: f64, at: Timestamp) {
    use qip_core::ObjectId;
    use qip_financial::quality::DataQuality;
    use qip_market::bar::{Bar, Interval};
    use qip_market_ingestion::adapter::SensedRecord;
    let bar = Bar {
        object_id: ObjectId::from_string(object),
        venue: "XNYS".to_string(),
        interval: Interval::Day,
        open_time: at.saturating_sub(qip_core::Duration::from_days(1)),
        open: Decimal::from_f64(price).unwrap(),
        high: Decimal::from_f64(price).unwrap(),
        low: Decimal::from_f64(price).unwrap(),
        close: Decimal::from_f64(price).unwrap(),
        volume: Decimal::from_f64(1_000_000.0).unwrap(),
        trade_count: 5_000,
        vwap: Decimal::from_f64(price),
        quality: DataQuality::default(),
    };
    platform.observe(vec![SensedRecord::Bar(Box::new(bar))]);
}

fn committed_stage(platform: &Platform) -> Option<&'static str> {
    platform
        .market_factory()
        .and_then(|stage| stage.factory().market(COMMITTED_PRODUCT))
        .map(|market| market.stage.as_str())
}

/// The committed plan is what decision 33.112 approved and nothing more: one
/// market, on the one simulated venue, in one product already listed in the
/// committed universe, marked by that product's own price; its commerce
/// section is the mounted plan's, byte for byte as JSON, so moving the mount
/// to this file at release changes the factory and nothing else; and every
/// record it carries is the committed file at the path it names, byte for
/// byte, so a reader who opens the cited file reads what the plan rests on.
///
/// Mutations: edit one character of a committed record file and the byte
/// comparison fails; change the plan's commerce `quantity` and the equality
/// with the mounted plan fails.
#[test]
fn the_committed_factory_plan_holds_one_listed_simulated_market_and_carries_its_records_verbatim() {
    let plan = committed_plan_value();
    let factory = &plan["market_factory"];
    let markets = factory["markets"].as_array().expect("markets");
    assert_eq!(
        markets.len(),
        1,
        "decision 33.112 approves at most one market"
    );
    let market = &markets[0];
    assert_eq!(market["venue"], "simulated-venue");
    assert_eq!(market["product"], COMMITTED_PRODUCT);
    assert_eq!(market["mark_source"], COMMITTED_PRODUCT);
    let permissions = factory["permissions"].as_array().expect("permissions");
    assert_eq!(
        permissions.len(),
        9,
        "premise: create, list, seed from three authorities"
    );
    for permission in permissions {
        assert_eq!(permission["venue"], "simulated-venue");
        assert_eq!(permission["product"], COMMITTED_PRODUCT);
    }

    let universe: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repository("data/datasets/universe.json")).unwrap(),
    )
    .unwrap();
    let listed: Vec<&str> = universe["instruments"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|instrument| instrument["object_id"].as_str())
        .collect();
    assert!(
        !listed.is_empty(),
        "premise: the universe lists instruments"
    );
    assert!(
        listed.contains(&COMMITTED_PRODUCT),
        "the market's product is not an already-listed instrument"
    );

    let mounted: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repository(MOUNTED_PLAN)).unwrap()).unwrap();
    assert!(
        mounted["market_factory"].is_null(),
        "premise: dev mounts no factory yet"
    );
    for section in ["commerce", "event_markets"] {
        assert_eq!(
            plan[section], mounted[section],
            "the committed plan's {section} differs from the mounted plan's"
        );
    }

    let records = factory["records"].as_array().expect("records");
    assert_eq!(records.len(), 3, "premise: one record per authority");
    for record in records {
        let path = record["path"].as_str().unwrap();
        assert!(path.starts_with("data/breadth/market-factory/"), "{path}");
        let on_disk = std::fs::read(repository(path)).expect("the cited record is committed");
        assert_eq!(
            record["body"].as_str().unwrap().as_bytes(),
            on_disk.as_slice(),
            "the plan carries a different text from the committed {path}"
        );
        let body: serde_json::Value = serde_json::from_slice(&on_disk).unwrap();
        assert_eq!(body["posture"], "SIMULATED / paper", "{path}");
    }
}

/// R12-EXEC-5081 on the committed plan, through the binary's path: the
/// market it asks for is created, listed and seeded on the simulated venue
/// and survives its review while marked at its reference price; then, on
/// one platform, the jurisdiction's seeding permission lapses in the plan
/// file and the next cycle withdraws it; and on another, the mark moves
/// beyond the rule's tolerance — the economics fail — and the next cycle
/// withdraws it.
///
/// Mutations: (1) make `MarketFactory::review` return no finding and both
/// arms stay `seeded`; (2) make `PermissionWatch::refresh` return `Ok(None)`
/// without applying and the legal arm stays `seeded`.
#[test]
fn the_committed_plan_creates_a_simulated_market_that_the_validity_review_withdraws() -> Result<()>
{
    use qip_deepbrain::breadth::PermissionWatch;
    use qip_deepbrain::node::step;
    let interval = qip_core::Duration::from_secs(300);
    let text = committed_plan_text();

    for arm in ["permission lapses", "economics fail"] {
        let path = plan_file(&format!("committed-{}", arm.replace(' ', "-")), &text)?;
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            text,
            "premise: the node reads the committed plan byte for byte"
        );
        let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path.clone())]));
        let mut platform = measured_platform()?;
        install(&mut platform, &set, start())?.expect("a plan was set");
        let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");

        mark_at(&mut platform, COMMITTED_PRODUCT, 142.50, start());
        assert_eq!(watch.refresh(&mut platform)?, Some(9));
        let _ = step(&mut platform, start(), interval);
        assert_eq!(
            committed_stage(&platform),
            Some("seeded"),
            "{arm}: premise: the committed market is created, listed, seeded and marked"
        );

        let later = start().saturating_add(qip_core::Duration::from_hours(1));
        if arm == "permission lapses" {
            let mut plan = committed_plan_value();
            let permissions = plan["market_factory"]["permissions"]
                .as_array_mut()
                .unwrap();
            let before = permissions.len();
            permissions.retain(|permission| {
                !(permission["authority"] == "jurisdiction" && permission["action"] == "seed")
            });
            assert_eq!(
                permissions.len(),
                before - 1,
                "premise: one permission removed"
            );
            std::fs::write(&path, serde_json::to_string_pretty(&plan).unwrap()).unwrap();
            assert_eq!(watch.refresh(&mut platform)?, Some(8));
            mark_at(&mut platform, COMMITTED_PRODUCT, 142.50, later);
        } else {
            assert_eq!(
                watch.refresh(&mut platform)?,
                None,
                "premise: the register is unchanged"
            );
            mark_at(&mut platform, COMMITTED_PRODUCT, 150.00, later);
        }
        let _ = step(&mut platform, later, interval);
        assert_eq!(
            committed_stage(&platform),
            Some("withdrawn"),
            "{arm}: the created market stayed listed"
        );
    }
    Ok(())
}

/// Recompute a record's hash after editing its body, so the refusal under
/// test is the one the edit names and not a stale hash.
fn rehash(plan: &mut serde_json::Value, authority: &str, edit: &dyn Fn(&mut serde_json::Value)) {
    let factory = &mut plan["market_factory"];
    let index = ["venue", "product", "jurisdiction"]
        .iter()
        .position(|a| *a == authority)
        .unwrap();
    let record = &mut factory["records"][index];
    let path = record["path"].as_str().unwrap().to_string();
    let mut body: serde_json::Value =
        serde_json::from_str(record["body"].as_str().unwrap()).unwrap();
    assert_eq!(
        body["authority"], authority,
        "premise: records are in authority order"
    );
    edit(&mut body);
    let text = serde_json::to_string(&body).unwrap();
    let hash = qip_core::hash::sha256_hex(text.as_bytes());
    record["body"] = serde_json::Value::String(text);
    for permission in factory["permissions"].as_array_mut().unwrap() {
        if permission["authority"] == authority {
            permission["reference"] = serde_json::Value::String(format!("{path}#sha256={hash}"));
        }
    }
}

/// Every way a permission can fail to trace refuses the plan at start-up,
/// naming why, and on a re-read revokes every permission so the created
/// market is withdrawn. The committed plan loads, which is the premise:
/// each refusal below comes from its one edit.
///
/// Mutations, each in `FactoryPlan::trace` or its helpers: (1) drop the hash
/// comparison and the wrong-hash case loads; (2) drop the authority
/// comparison and the borrowed-record case loads; (3) drop the posture
/// check and the not-simulated case loads; (4) drop the `permits` check and
/// the other-product case loads; (5) drop `trace` from `refresh` and the
/// re-read keeps the market seeded.
#[test]
fn an_untraced_factory_permission_refuses_the_plan_and_revokes_on_a_re_read() -> Result<()> {
    use qip_deepbrain::breadth::PermissionWatch;
    use qip_deepbrain::node::step;

    let good = committed_plan_text();
    let good_path = plan_file("traced-good", &good)?;
    let set = lookup(BTreeMap::from([(
        PLAN_VARIABLE.to_string(),
        good_path.clone(),
    )]));
    assert!(load(&set)?.is_some(), "premise: the committed plan traces");

    type Edit = Box<dyn Fn(&mut serde_json::Value)>;
    let cases: Vec<(&str, &str, Edit)> = vec![
        (
            "free text",
            "names no record and no hash",
            Box::new(|plan| {
                plan["market_factory"]["permissions"][0]["reference"] = "rulebook 4.2".into();
            }),
        ),
        (
            "wrong hash",
            "hashes to",
            Box::new(|plan| {
                let reference = plan["market_factory"]["permissions"][0]["reference"]
                    .as_str()
                    .unwrap()
                    .to_string();
                let flipped = if reference.ends_with('0') { "1" } else { "0" };
                let edited = format!("{}{flipped}", &reference[..reference.len() - 1]);
                plan["market_factory"]["permissions"][0]["reference"] = edited.into();
            }),
        ),
        (
            "no record carried",
            "carries no record",
            Box::new(|plan| {
                plan["market_factory"]["records"] = serde_json::json!([]);
            }),
        ),
        (
            "borrowed record",
            "authority's, not the",
            Box::new(|plan| {
                let venue = plan["market_factory"]["permissions"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|p| p["authority"] == "venue")
                    .unwrap()["reference"]
                    .clone();
                for permission in plan["market_factory"]["permissions"]
                    .as_array_mut()
                    .unwrap()
                {
                    if permission["authority"] == "jurisdiction" {
                        permission["reference"] = venue.clone();
                    }
                }
            }),
        ),
        (
            "not simulated",
            "declares posture",
            Box::new(|plan| {
                rehash(plan, "product", &|body| body["posture"] = "approved".into());
            }),
        ),
        (
            "wrong kind",
            "rests on a",
            Box::new(|plan| {
                rehash(plan, "jurisdiction", &|body| {
                    body["kind"] = "legal opinion".into()
                });
            }),
        ),
        (
            "other product",
            "does not permit",
            Box::new(|plan| {
                rehash(plan, "venue", &|body| {
                    for permit in body["permits"].as_array_mut().unwrap() {
                        permit["product"] = "OBJ00000000000000000VNTG".into();
                    }
                });
            }),
        ),
        (
            "escaping path",
            "not a plain",
            Box::new(|plan| {
                plan["market_factory"]["records"][0]["path"] = "../outside.json".into();
            }),
        ),
    ];
    for (name, because, edit) in &cases {
        let mut plan = committed_plan_value();
        edit(&mut plan);
        let path = plan_file(
            &format!("untraced-{}", name.replace(' ', "-")),
            &serde_json::to_string_pretty(&plan).unwrap(),
        )?;
        let refused = load(&lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)])))
            .expect_err(&format!("{name}: an untraced plan loaded"));
        assert!(
            refused.message().contains(because),
            "{name}: refused for the wrong reason: {}",
            refused.message()
        );
    }

    // On a re-read: a traced register replaced by an untraced one revokes.
    let interval = qip_core::Duration::from_secs(300);
    let mut platform = measured_platform()?;
    install(&mut platform, &set, start())?.expect("a plan was set");
    let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");
    mark_at(&mut platform, COMMITTED_PRODUCT, 142.50, start());
    assert_eq!(watch.refresh(&mut platform)?, Some(9));
    let _ = step(&mut platform, start(), interval);
    assert_eq!(
        committed_stage(&platform),
        Some("seeded"),
        "premise: seeded"
    );
    let mut plan = committed_plan_value();
    for permission in plan["market_factory"]["permissions"]
        .as_array_mut()
        .unwrap()
    {
        permission["reference"] = "rulebook 4.2".into();
    }
    std::fs::write(&good_path, serde_json::to_string_pretty(&plan).unwrap()).unwrap();
    let refused = watch
        .refresh(&mut platform)
        .expect_err("an untraced register was accepted on a re-read");
    assert!(
        refused.message().contains("revoked"),
        "{}",
        refused.message()
    );
    let later = start().saturating_add(qip_core::Duration::from_hours(1));
    mark_at(&mut platform, COMMITTED_PRODUCT, 142.50, later);
    let _ = step(&mut platform, later, interval);
    assert_eq!(
        committed_stage(&platform),
        Some("withdrawn"),
        "a market kept trading under an untraced register"
    );
    Ok(())
}

/// R12-EXEC-5081 at a cold start, through the binary's path. The deep
/// brain installs its breadth plan before its first cycle
/// (`main.rs`, `breadth::install` at `platform.context().now()`), when the
/// book holds no returns, and the shipped limit set refuses a ladder on a
/// book whose tail figures cannot be measured (owner decision 33.286).
/// Until the factory was deferred, that refusal stopped every cold start
/// on the committed plan with exit 78 — this test asserted so, and was
/// written to fail the day it changed. Now the plan's other sections
/// install at once, the factory waits with nothing listed, and the first
/// refresh after a cycle has measured the book creates, lists and seeds
/// the committed market under the register the file holds then.
///
/// Mutations: (1) make `install_breadth_deferring_factory` call
/// `install_breadth` outright and the cold start is refused again;
/// (2) make `install_deferred_market_factory` return `Ok(None)` before
/// taking the section and no factory is ever installed; (3) make it skip
/// the `tail_risk_unmeasured` check and the refresh before any cycle
/// takes the section and reports the ladder refused (the kernel-level
/// assertion fires; the deep brain's own guard in `refresh` would mask it).
#[test]
fn the_committed_plan_defers_its_factory_at_a_cold_start_and_installs_it_once_the_book_is_measured()
-> Result<()> {
    use qip_deepbrain::breadth::PermissionWatch;
    use qip_deepbrain::node::step;
    let interval = qip_core::Duration::from_secs(300);
    let path = plan_file("cold-start", &committed_plan_text())?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)]));
    let mut platform = platform()?;
    assert!(
        platform.tail_risk_unmeasured(),
        "premise: a cold-start book cannot be measured"
    );
    let lines = install(&mut platform, &set, start())?.expect("a plan was set");
    assert!(
        lines[0].starts_with("market factory deferred: 1 market(s)"),
        "the banner does not name the deferral: {lines:?}"
    );
    assert!(platform.market_factory_deferred());
    assert!(
        platform.market_factory().is_none(),
        "a factory installed on an unmeasured book"
    );
    assert!(
        platform.commerce_research().is_some(),
        "the plan's commerce section waited on the factory"
    );

    // The kernel holds the section itself, whatever its caller checks.
    assert_eq!(
        platform.install_deferred_market_factory(&[], start())?,
        None,
        "the kernel offered a deferred factory to an unmeasured book"
    );
    let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");
    watch.refresh(&mut platform)?;
    assert!(
        platform.market_factory_deferred() && platform.market_factory().is_none(),
        "the factory left its wait before the book was measured"
    );

    for _ in 0..3 {
        platform.run_cycle(start());
    }
    assert!(
        !platform.tail_risk_unmeasured(),
        "premise: three cycles measure the book"
    );
    mark_at(&mut platform, COMMITTED_PRODUCT, 142.50, start());
    assert_eq!(watch.refresh(&mut platform)?, Some(9));
    assert!(!platform.market_factory_deferred());
    let _ = step(&mut platform, start(), interval);
    assert_eq!(
        committed_stage(&platform),
        Some("seeded"),
        "the deferred market was not created, listed and seeded once measured"
    );
    Ok(())
}

/// A permission deleted from the plan file while the factory waits is one
/// it never seeds under: the deferred section installs under the register
/// re-read at that moment, not the one it was deferred with. The seeding
/// permission is withdrawn before the book is measured, so the install is
/// refused at the seed — the restrictive answer — and the market is not
/// left resting on the venue, and the factory is not offered again.
///
/// Mutation: make `PermissionWatch::refresh` pass nothing re-read (the
/// deferred section's own `permissions`) and the market is seeded under
/// the deleted permission.
#[test]
fn a_permission_withdrawn_while_the_factory_waits_is_one_it_never_seeds_under() -> Result<()> {
    use qip_deepbrain::breadth::PermissionWatch;
    let path = plan_file("deferred-revoked", &committed_plan_text())?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path.clone())]));
    let mut platform = platform()?;
    install(&mut platform, &set, start())?.expect("a plan was set");
    assert!(platform.market_factory_deferred(), "premise: deferred");
    let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");

    let mut plan = committed_plan_value();
    let permissions = plan["market_factory"]["permissions"]
        .as_array_mut()
        .unwrap();
    let before = permissions.len();
    permissions.retain(|permission| {
        !(permission["authority"] == "jurisdiction" && permission["action"] == "seed")
    });
    assert_eq!(
        permissions.len(),
        before - 1,
        "premise: one permission removed"
    );
    std::fs::write(&path, serde_json::to_string_pretty(&plan).unwrap()).unwrap();

    for _ in 0..3 {
        platform.run_cycle(start());
    }
    let refused = watch
        .refresh(&mut platform)
        .expect_err("a deferred factory seeded under a withdrawn permission");
    assert!(
        refused.message().contains("market factory not installed")
            && refused.message().contains(COMMITTED_PRODUCT),
        "refused for another reason: {}",
        refused.message()
    );
    assert!(platform.market_factory().is_none());
    assert!(
        !platform.market_factory_deferred(),
        "a refused deferred factory is held to be offered again"
    );
    assert_eq!(
        committed_stage(&platform),
        None,
        "the refused market rests on the venue"
    );
    assert!(
        watch.refresh(&mut platform).is_ok(),
        "a refused deferred factory was reported again on the next refresh"
    );
    Ok(())
}

/// Only an unmeasured book defers. A factory the plan cannot have for any
/// reason the book does not decide is refused at start-up as before, with
/// exit 78, rather than waiting to be refused when nobody is watching: here
/// a market whose register lacks its `create` permission.
///
/// Mutation: drop `FactoryStage::precheck` from
/// `install_breadth_deferring_factory` and the plan installs with the
/// factory deferred.
#[test]
fn a_factory_refused_for_any_reason_but_the_book_is_refused_at_a_cold_start() -> Result<()> {
    let mut plan = committed_plan_value();
    plan["market_factory"]["permissions"]
        .as_array_mut()
        .unwrap()
        .retain(|permission| permission["action"] != "create");
    let path = plan_file(
        "deferred-uncreatable",
        &serde_json::to_string_pretty(&plan).unwrap(),
    )?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)]));
    assert!(
        load(&set)?.is_some(),
        "premise: the edited plan still traces"
    );
    let mut platform = platform()?;
    assert!(platform.tail_risk_unmeasured(), "premise: a cold start");
    let refused = install(&mut platform, &set, start())
        .expect_err("a factory with no create permission was deferred");
    assert!(
        refused.message().starts_with("configuration:")
            && refused.message().contains(COMMITTED_PRODUCT),
        "refused for another reason: {}",
        refused.message()
    );
    assert!(!platform.market_factory_deferred());
    assert!(
        platform.commerce_research().is_none(),
        "a refused plan installed a section"
    );
    Ok(())
}

/// Owner decision 33.317: the health body names the Market Factory's state
/// as deferred, installed or refused, read from the platform as it stands,
/// and readiness does not move with it. Driven through the binary's path:
/// `breadth::install` then `observe_factory`, as `main` does, and each
/// `PermissionWatch::refresh` then `observe_factory`, as the run loop does.
///
/// Deferred and installed are one node: a cold start on the committed plan,
/// then three cycles measure the book and the refresh installs it. Refused is
/// a second node whose seeding permission is withdrawn while it waits, so the
/// deferred install is refused when offered. A node given no factory reports
/// none.
///
/// Mutation: make `NodeStatus::observe_market_factory` answer `Installed`
/// when `deferred` holds and the first assertion fails with the body naming
/// "installed" for a factory that is deferred.
#[test]
fn the_health_body_names_the_factory_deferred_installed_or_refused_and_readiness_ignores_it()
-> Result<()> {
    use qip_deepbrain::breadth::{PermissionWatch, observe_factory};
    use qip_deepbrain::config::DeepBrainConfig;
    use qip_deepbrain::health::{Request, respond};
    use qip_deepbrain::status::NodeStatus;

    let opening = || -> Result<NodeStatus> {
        let roster = qip_deepbrain::roster::clear(start())?;
        Ok(NodeStatus::opening(
            &roster,
            &DeepBrainConfig::default(),
            start(),
        ))
    };
    let body = |status: &NodeStatus| -> serde_json::Value {
        let request = Request {
            method: "GET".to_string(),
            path: "/".to_string(),
            from_loopback: false,
        };
        let response = respond(&request, status, start());
        serde_json::from_str(&response.body).expect("the status body is JSON")
    };
    // Readiness as a node with no factory at all would report it.
    let plain = opening()?;
    let ready_without = body(&plain)["ready"].clone();
    assert!(
        body(&plain).get("market_factory").is_none(),
        "a node given no factory reports a factory state"
    );

    // Deferred, then installed.
    let path = plan_file("health-states", &committed_plan_text())?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)]));
    let mut platform = platform()?;
    let mut status = opening()?;
    install(&mut platform, &set, start())?.expect("a plan was set");
    observe_factory(&mut status, &platform);
    assert_eq!(
        body(&status)["market_factory"],
        "deferred",
        "a factory waiting for a measured book is reported as something else"
    );
    assert_eq!(
        body(&status)["ready"],
        ready_without,
        "a deferred factory moved readiness; every other section still serves"
    );
    let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");
    for _ in 0..3 {
        platform.run_cycle(start());
    }
    watch.refresh(&mut platform)?;
    observe_factory(&mut status, &platform);
    assert_eq!(
        body(&status)["market_factory"],
        "installed",
        "an installed factory is reported as something else"
    );

    // Refused: the seeding permission is withdrawn while the factory waits.
    let path = plan_file("health-refused", &committed_plan_text())?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path.clone())]));
    let mut refusing = crate::platform()?;
    let mut status = opening()?;
    install(&mut refusing, &set, start())?.expect("a plan was set");
    observe_factory(&mut status, &refusing);
    assert_eq!(
        body(&status)["market_factory"],
        "deferred",
        "premise: deferred"
    );
    let mut plan = committed_plan_value();
    plan["market_factory"]["permissions"]
        .as_array_mut()
        .unwrap()
        .retain(|permission| {
            !(permission["authority"] == "jurisdiction" && permission["action"] == "seed")
        });
    std::fs::write(&path, serde_json::to_string_pretty(&plan).unwrap()).unwrap();
    let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");
    for _ in 0..3 {
        refusing.run_cycle(start());
    }
    assert!(
        watch.refresh(&mut refusing).is_err(),
        "premise: the deferred install is refused"
    );
    observe_factory(&mut status, &refusing);
    assert_eq!(
        body(&status)["market_factory"],
        "refused",
        "a refused factory is reported as something else"
    );
    assert_eq!(
        body(&status)["ready"],
        ready_without,
        "a refused factory moved readiness"
    );
    Ok(())
}

/// Owner decision 33.317, the run loop's half: `node::run_with` refreshes
/// the permission watch before each cycle and then records the factory's
/// state on the node's status, so a factory deferred at start-up reads
/// `installed` on the health body once the loop's own cycles have measured
/// the book and its own refresh has installed it. Driven through
/// `run_with` with the watch in `Loops`, on the platform's clock, with
/// nothing but the loop touching the status after `main`'s first
/// observation.
///
/// Mutation: delete the `set_status(.. observe_factory ..)` call after the
/// refresh in `node::run_with` and the status still reads `deferred` after
/// the factory was installed.
#[test]
fn the_run_loop_moves_the_health_body_from_deferred_to_installed_as_it_installs_the_factory()
-> Result<()> {
    use qip_core::{Clock, Context, ManualClock};
    use qip_deepbrain::breadth::{PermissionWatch, observe_factory};
    use qip_deepbrain::config::DeepBrainConfig;
    use qip_deepbrain::node::{self, Loops};
    use qip_deepbrain::status::{MarketFactoryState, NodeStatus};
    use qip_storage::{ChainArchive, MemoryKeyValueStore};
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(start()));
    let config = PlatformConfig::default();
    let context = Context::new(clock.clone(), config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        Universe::new(),
        LimitSet::conservative_default(),
    )?;
    let path = plan_file("run-loop-health", &committed_plan_text())?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)]));
    install(&mut platform, &set, start())?.expect("a plan was set");
    assert!(
        platform.market_factory_deferred(),
        "premise: a cold start defers"
    );

    // Four cycles: three measure the book, and the fourth's refresh, which
    // runs before its cycle, installs the factory.
    let node_config = DeepBrainConfig {
        cycle_interval: qip_core::Duration::from_millis(1),
        max_cycles: Some(4),
        ..DeepBrainConfig::default()
    };
    let roster = qip_deepbrain::roster::clear(start())?;
    let status = Arc::new(Mutex::new(NodeStatus::opening(
        &roster,
        &node_config,
        start(),
    )));
    observe_factory(&mut status.lock().expect("a fresh lock"), &platform);
    let factory_state = |status: &Arc<Mutex<NodeStatus>>| {
        status
            .lock()
            .expect("the status is readable")
            .view(start())
            .market_factory
    };
    assert_eq!(
        factory_state(&status),
        Some(MarketFactoryState::Deferred),
        "premise: main's observation reads deferred"
    );

    let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))?;
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &Arc::new(AtomicBool::new(false)),
        &clock,
        0,
        None,
        Loops {
            permissions: Some(&mut watch),
            ..Loops::default()
        },
        |_| {},
    )?;
    assert!(
        platform.market_factory().is_some() && !platform.market_factory_deferred(),
        "premise: the loop's own refresh installed the factory"
    );
    assert_eq!(
        factory_state(&status),
        Some(MarketFactoryState::Installed),
        "the run loop installed the factory and the health body still says otherwise"
    );
    Ok(())
}

/// R12-EXEC-1169, reader r107: the node's own run loop, on the committed
/// breadth plan and the node's own synthetic feed, installs the factory and
/// keeps it seeded; and what a fill on the created product does there.
///
/// **What this does not show, and the row says so too:** no cycle of that loop
/// originates an order on `NWSC`. Eighty cycles of the synthetic exchange
/// (the most the loop runs before the campaign's sketch refuses at about a
/// hundred) place no order at all, so the factory's inventory is debited only by
/// an order a person places. The assertion that the loop trades nothing is a
/// pin, not a wish: the day a feed or a thesis does trade `NWSC`, it fails and
/// names the row to revisit. The input that would make a cycle trade it is a
/// committed tape with a planted `NWSC` claim (the demonstration tape is
/// `cfg(test)` in `qip-market-ingestion`, so no node can read it), run through
/// `QIP_DEEPBRAIN_TAPE_PATH`.
///
/// After the loop, an operator buy on `NWSC` through the same platform fills
/// on the simulated venue, debits the created market's inventory and journals
/// a `Debited` record: the kernel's `route_created_product_fills` reaching
/// the factory from a platform the node's loop built and ran.
///
/// Mutations: drop the `route_created_product_fills` call in `submit_released`
/// and the inventory and `Debited` assertions fail.
#[test]
fn the_nodes_run_loop_on_the_committed_plan_seeds_the_factory_and_an_order_on_its_product_debits_it()
-> Result<()> {
    use qip_core::{Clock, Duration, ManualClock, ObjectId};
    use qip_deepbrain::breadth::PermissionWatch;
    use qip_deepbrain::config::DeepBrainConfig;
    use qip_deepbrain::evolution::{EvolutionConfig, EvolutionEngine};
    use qip_deepbrain::node::{self, Loops};
    use qip_deepbrain::status::NodeStatus;
    use qip_execution_engine::order::Side;
    use qip_kernel::market_factory_stage::MarketFactoryRecorded;
    use qip_storage::{ChainArchive, MemoryKeyValueStore};
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};
    // The catalogue is dated 2026-09-01, so the node starts after it.
    let t0 = Timestamp::from_civil(2026, 9, 2);
    let manual = Arc::new(ManualClock::new(t0));
    let clock: Arc<dyn Clock> = manual.clone();
    let config = PlatformConfig::default();
    let seed = config.seed;
    let text = std::fs::read_to_string(repository("data/datasets/universe.json")).unwrap();
    let catalogue = qip_financial::catalogue::load(&text, t0)?;
    let (universe, synthetic) = qip_deepbrain::reference::node_assembly(
        catalogue.universe,
        false,
        false,
        seed,
        Duration::from_mins(1),
        t0,
    )?;
    let mut platform = Platform::new(
        config,
        Context::new(clock.clone(), seed),
        Telemetry::silent(),
        universe,
        LimitSet::conservative_default(),
    )?;
    let path = plan_file("node-loop-committed", &committed_plan_text())?;
    let set = lookup(BTreeMap::from([(PLAN_VARIABLE.to_string(), path)]));
    install(&mut platform, &set, t0)?.expect("the committed plan is installed");
    let mut watch = PermissionWatch::from_lookup(&set).expect("a plan is named");
    let node_config = DeepBrainConfig {
        cycle_interval: Duration::from_millis(1),
        max_cycles: Some(80),
        ..DeepBrainConfig::default()
    };
    let mut engine = EvolutionEngine::over_synthetic(
        EvolutionConfig {
            every_cycles: 1,
            minimum_bars: 2,
            candidates: 2,
            challengers: 1,
            ..EvolutionConfig::default()
        },
        synthetic.expect("the default arm is the synthetic exchange"),
        seed,
        t0,
    )?;
    let roster = qip_deepbrain::roster::clear(t0)?;
    let status = Arc::new(Mutex::new(NodeStatus::opening(&roster, &node_config, t0)));
    let archive = ChainArchive::open(Arc::new(MemoryKeyValueStore::default()))?;
    let mut cycles = 0u64;
    node::run_with(
        &mut platform,
        &archive,
        &node_config,
        &status,
        &Arc::new(AtomicBool::new(false)),
        &clock,
        0,
        Some(&mut engine),
        Loops {
            permissions: Some(&mut watch),
            ..Loops::default()
        },
        |_| {
            cycles += 1;
            manual.advance(Duration::from_mins(1));
        },
    )?;
    assert_eq!(cycles, 80, "premise: the loop ran its eighty cycles");
    assert_eq!(
        committed_stage(&platform),
        Some("seeded"),
        "the node's loop did not leave the committed market created, listed and seeded"
    );
    // The pin: no cycle of this loop trades the created product.
    assert!(
        platform.orders().fills().is_empty(),
        "a cycle of the node's loop now fills an order: the row's 'no cycle trades NWSC' is \
         out of date, and a cycle-originated test can be built"
    );

    let inventory = |platform: &Platform| {
        platform
            .market_factory()
            .and_then(|stage| stage.factory().market(COMMITTED_PRODUCT))
            .map(|market| market.inventory)
    };
    let factory_records = |platform: &Platform| {
        platform
            .event_log()
            .by_topic(Topic::ComplianceEvaluated)
            .into_iter()
            .filter_map(|frame| StreamEnvelope::from_frame(frame).ok())
            .filter_map(|envelope| envelope.decode::<MarketFactoryRecorded>().ok())
            .count()
    };
    let records_before = factory_records(&platform);
    assert!(
        records_before > 0,
        "premise: creating, listing and seeding the market was journaled"
    );
    let before = inventory(&platform).expect("premise: the market holds inventory");
    let now = clock.now();
    let order = platform.order_from(
        ObjectId::from_string(COMMITTED_PRODUCT),
        Side::Buy,
        Decimal::from_int(1),
        Decimal::from_f64(142.50).unwrap(),
        "prop-node-loop",
        vec!["hyp-node-loop".to_string()],
        now,
    );
    platform.submit_order(order, now)?;
    assert!(
        !platform.orders().fills().is_empty(),
        "premise: the buy filled on the simulated venue"
    );
    let after = inventory(&platform).expect("the market still holds inventory");
    assert!(
        after < before,
        "a fill on the created product did not debit its inventory ({before} -> {after})"
    );
    assert!(
        factory_records(&platform) > records_before,
        "no market-factory record was journaled for the fill"
    );
    Ok(())
}

//! A reorganisation reaches the bridge transfers whose deposits it withdrew.
//!
//! `BridgeLedger::on_reorg` fails every open transfer whose source block a
//! reorganisation reverted, and until this seam existed nothing called it:
//! the kernel held no bridge ledger, so a transfer waiting for finality on a
//! block that stopped existing kept waiting, and the value it was supposed
//! to move stayed on the books as in flight.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable, and `?` is what keeps the setup readable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_chain::{
    Block, BlockHash, BlockNumber, BridgeFailure, BridgeRoute, BridgeTransfer, ChainId,
    ChainUpdate, Confirmations, FeeBps, Hash32, TransferId, TransferStatus,
};
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::object::FinancialObject;
use qip_financial::quality::Provenance;
use qip_financial::universe::Universe;
use qip_kernel::config::PlatformConfig;
use qip_kernel::platform::Platform;
use qip_observability::Telemetry;
use qip_observability::metrics::{labels, names};
use qip_risk::limits::{Limit, LimitKind, LimitSet};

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

// --- fixtures ---------------------------------------------------------------

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    universe
        .insert(
            FinancialObject::builder(
                ObjectId::from_string("obj-AAA"),
                "AAA",
                InstrumentType::CommonStock,
                fixture_liquidity(),
            )
            .venue("XNYS")
            .sector(Sector::InformationTechnology)
            .price(dec!("100"))
            .provenance(Provenance::synthetic("test", start()))
            .build(start())
            .expect("valid object"),
        )
        .expect("insertable");
    universe
}

fn limits() -> LimitSet {
    LimitSet::new("kernel-test").with(
        Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
            .with_rationale("gross exposure is capped at 2x equity"),
    )
}

fn platform() -> Result<Platform> {
    let config = PlatformConfig::default().with_chain_confirmations(1);
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Platform::new(config, context, Telemetry::silent(), universe(), limits())
}

fn chain() -> ChainId {
    ChainId::new("sim-source")
}

fn hash(label: &str) -> BlockHash {
    BlockHash::new(Hash32::of(&[label.as_bytes()]))
}

/// An empty block on `chain` at `number`, hashed from its label so two
/// branches at the same height have different identities.
fn block(chain: &ChainId, number: u64, label: &str, parent: &str) -> ChainUpdate {
    ChainUpdate::Block(Box::new(Block {
        chain: chain.clone(),
        number: BlockNumber::new(number),
        hash: hash(label),
        parent_hash: hash(parent),
        timestamp: start().saturating_add(Duration::from_secs(12 * number as i64)),
        base_fee: Decimal::ZERO,
        gas_used: 0,
        gas_limit: 30_000_000,
        transactions: Vec::new(),
    }))
}

fn transfer(source_block: u64, source_label: &str) -> Result<BridgeTransfer> {
    let route = BridgeRoute::new(
        "sim-bridge",
        chain(),
        ChainId::new("sim-destination"),
        Duration::from_mins(5),
        Duration::from_hours(1),
        Confirmations::exactly(3),
        FeeBps::new(10)?,
        vec![BridgeFailure::SourceReorg],
    )?;
    BridgeTransfer::open(
        TransferId::new("xfer-1"),
        route,
        ObjectId::from_string("obj-AAA"),
        dec!("1000"),
        start(),
        BlockNumber::new(source_block),
        hash(source_label),
    )
}

// --- the seam ---------------------------------------------------------------

#[test]
fn a_reorganisation_that_withdraws_a_deposit_block_fails_the_transfer_riding_on_it() -> Result<()> {
    let mut platform = platform()?;
    let chain = chain();

    // The canonical chain: genesis, then block 2a, which is where the
    // transfer's deposit lands.
    let absorbed = platform.observe_chain(vec![
        block(&chain, 1, "b1", "genesis"),
        block(&chain, 2, "b2a", "b1"),
    ]);
    assert_eq!(absorbed.extended, 2, "{absorbed:?}");
    assert_eq!(absorbed.reorgs, 0);

    platform.open_bridge_transfer(transfer(2, "b2a")?)?;

    // Premise: one transfer, open, and nothing has failed anything.
    assert_eq!(platform.bridges().len(), 1);
    let before = platform
        .bridges()
        .get(&TransferId::new("xfer-1"))
        .expect("the transfer was opened");
    assert!(
        before.status().is_open(),
        "a fresh transfer is open: {:?}",
        before.status()
    );
    assert_eq!(
        platform
            .telemetry()
            .metrics
            .snapshot()
            .counter_total(names::BRIDGE_TRANSFERS_FAILED),
        0
    );

    // A block the chain state refuses — it belongs to another chain — fails
    // nothing: the deposit block is still canonical, and a refusal is not a
    // reorganisation.
    let refused = platform.observe_chain(vec![block(
        &ChainId::new("some-other-chain"),
        3,
        "foreign",
        "b2a",
    )]);
    assert_eq!(refused.problems.len(), 1, "{refused:?}");
    assert_eq!(refused.reorgs, 0);
    assert_eq!(refused.bridged_transfers_failed, 0);
    assert!(
        platform
            .bridges()
            .get(&TransferId::new("xfer-1"))
            .expect("still there")
            .status()
            .is_open(),
        "a refused block must not fail a transfer"
    );

    // A longer branch from block 1 displaces 2a. The deposit block is now
    // reverted, and the transfer that was waiting on it has nothing to wait
    // for.
    let reorganised = platform.observe_chain(vec![
        block(&chain, 2, "b2b", "b1"),
        block(&chain, 3, "b3b", "b2b"),
    ]);
    assert_eq!(reorganised.reorgs, 1, "{reorganised:?}");
    assert_eq!(reorganised.deepest_reorg, 1);
    assert_eq!(
        reorganised.bridged_transfers_failed, 1,
        "the transfer riding on the withdrawn block was not failed: {reorganised:?}"
    );
    assert!(
        reorganised
            .describe()
            .contains("1 bridge transfer(s) failed"),
        "{}",
        reorganised.describe()
    );

    let after = platform
        .bridges()
        .get(&TransferId::new("xfer-1"))
        .expect("a failed transfer is kept, not dropped");
    assert!(
        matches!(
            after.status(),
            TransferStatus::Failed {
                failure: BridgeFailure::SourceReorg,
                ..
            }
        ),
        "the transfer must be failed for the reorganisation, not left open or failed for \
         something else: {:?}",
        after.status()
    );
    assert_eq!(
        platform.telemetry().metrics.snapshot().counter(
            names::BRIDGE_TRANSFERS_FAILED,
            &labels([("failure", "source_reorg")])
        ),
        1
    );

    // A second reorganisation cannot fail it twice: it is no longer open.
    let again = platform.observe_chain(vec![
        block(&chain, 3, "b3c", "b2a"),
        block(&chain, 4, "b4c", "b3c"),
    ]);
    assert_eq!(again.reorgs, 1, "{again:?}");
    assert_eq!(again.bridged_transfers_failed, 0);
    Ok(())
}

/// R12-ASSET-3017: after `observe_chain` absorbs a reorganisation, the next
/// REASON writes its depth and the bridge transfer it failed into the slot
/// the Crypto/On-chain Brain reads, so the brain reports what the kernel
/// absorbed rather than an unobserved chain.
///
/// Mutation: stop `stage_reason` calling `brief_the_desk_on_chain` — the
/// slot stays unobserved and the first assertion fails.
#[test]
fn after_observe_chain_absorbs_a_reorg_the_crypto_onchain_brains_slot_reports_its_depth()
-> Result<()> {
    let mut platform = platform()?;
    let chain = chain();
    assert!(
        !platform.desk_chain_view().observed,
        "premise: nothing has been observed"
    );
    platform.observe_chain(vec![
        block(&chain, 1, "b1", "genesis"),
        block(&chain, 2, "b2a", "b1"),
    ]);
    platform.open_bridge_transfer(transfer(2, "b2a")?)?;
    let reorganised = platform.observe_chain(vec![
        block(&chain, 2, "b2b", "b1"),
        block(&chain, 3, "b3b", "b2b"),
    ]);
    assert_eq!(reorganised.reorgs, 1, "premise: {reorganised:?}");

    let report = platform.run_cycle(start());
    assert!(report.traversed_every_stage(), "{}", report.summarise());
    let view = platform.desk_chain_view();
    assert!(view.observed, "REASON did not brief the desk on the chain");
    assert_eq!(view.reorgs, 1);
    assert_eq!(
        view.deepest_reorg, 1,
        "the reorg depth did not reach the brain"
    );
    assert_eq!(view.bridged_transfers_failed, 1);
    Ok(())
}

// --- the per-cycle bridge finding (R12-RISK-4097, decision 33.252) ----------
//
// There is no bridge axis and no bridge limit while ADR 0021 forbids
// transfers. What a cycle records instead is that bridge exposure is
// unmeasured by construction, every cycle, on the journal entry it seals.
// Without it the row's "bridge" exposure was an absence a reader had to
// infer from a doc comment on `with_custody_exposure`.

fn bridge_finding(report: &qip_kernel::cycle::CycleReport) -> &qip_kernel::cycle::ExposureFinding {
    let bridge: Vec<_> = report
        .risk_discovery
        .counterparty_exposure
        .iter()
        .filter(|finding| finding.exposure == "bridge")
        .collect();
    assert_eq!(
        bridge.len(),
        1,
        "a cycle records exactly one bridge finding"
    );
    bridge[0]
}

#[test]
fn every_cycle_records_bridge_exposure_as_unmeasured_by_construction() -> Result<()> {
    let mut platform = platform()?;
    // Premise: the ledger is empty, as on every committed configuration.
    assert!(
        platform.bridges().is_empty(),
        "premise: no transfer is open"
    );

    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let finding = bridge_finding(&report);
    assert_eq!(finding.verdict, "unmeasured");
    assert_eq!(finding.figure, None, "an unmeasured exposure has no figure");
    assert_eq!(finding.bound, None, "decision 33.252 sets no bridge limit");
    assert!(
        finding.detail.contains("unmeasured by construction")
            && finding.detail.contains("ADR 0021")
            && finding.detail.contains("no open transfer"),
        "the finding does not say why it is unmeasured: {}",
        finding.detail
    );

    // Sealed on the entry the cycle replays from, not only on the report.
    let entries = platform.journal_entries()?;
    let entry = entries.last().expect("the cycle sealed a journal entry");
    assert_eq!(
        entry
            .risk_discovery
            .as_ref()
            .map(|d| &d.counterparty_exposure),
        Some(&report.risk_discovery.counterparty_exposure)
    );

    // And again on the next cycle: per cycle, not once.
    let next = platform.run_cycle(start().saturating_add(Duration::from_days(2)));
    assert_eq!(bridge_finding(&next).verdict, "unmeasured");
    Ok(())
}

#[test]
fn an_open_transfer_is_counted_in_the_bridge_finding_and_still_given_no_figure() -> Result<()> {
    let mut platform = platform()?;
    platform.open_bridge_transfer(transfer(2, "2a")?)?;
    assert_eq!(platform.bridges().len(), 1, "premise: one transfer is open");

    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let finding = bridge_finding(&report);
    assert_eq!(finding.verdict, "unmeasured");
    assert_eq!(
        finding.figure, None,
        "an amount in an unpriced asset's units is not a figure"
    );
    assert!(
        finding.detail.contains("1 open transfer(s), 0 overdue"),
        "the open transfer is not counted: {}",
        finding.detail
    );
    Ok(())
}

/// The platform with its clock, so a test can move `now` past a route's
/// timeout: the bridge finding reads the platform's own clock, not the
/// instant handed to `run_cycle`.
fn platform_with_clock() -> Result<(Platform, std::sync::Arc<qip_core::time::ManualClock>)> {
    let config = PlatformConfig::default().with_chain_confirmations(1);
    let (context, clock) = Context::deterministic(start(), config.seed);
    let platform = Platform::new(config, context, Telemetry::silent(), universe(), limits())?;
    Ok((platform, clock))
}

#[test]
fn a_transfer_past_its_routes_timeout_is_counted_overdue_and_one_inside_it_is_not() -> Result<()> {
    // Not yet due: opened at `start`, read at `start`, one-hour timeout.
    let (mut due_later, _clock) = platform_with_clock()?;
    due_later.open_bridge_transfer(transfer(2, "2a")?)?;
    let report = due_later.run_cycle(start().saturating_add(Duration::from_days(1)));
    let finding = bridge_finding(&report);
    assert!(
        finding.detail.contains("1 open transfer(s), 0 overdue"),
        "a transfer inside its timeout was counted overdue: {}",
        finding.detail
    );

    // Overdue: the same transfer read two hours later, past the route's
    // one-hour timeout. Premise first: the ledger itself calls it overdue,
    // so a finding that said 0 would be the finding's fault.
    let (mut late, clock) = platform_with_clock()?;
    late.open_bridge_transfer(transfer(2, "2a")?)?;
    clock.advance(Duration::from_hours(2));
    assert_eq!(
        late.bridges()
            .overdue(start().saturating_add(Duration::from_hours(2)))
            .len(),
        1,
        "premise: the ledger reads the transfer as overdue two hours on"
    );
    let report = late.run_cycle(start().saturating_add(Duration::from_days(1)));
    let finding = bridge_finding(&report);
    assert!(
        finding.detail.contains("1 open transfer(s), 1 overdue"),
        "a transfer past its timeout was not counted overdue: {}",
        finding.detail
    );
    assert_eq!(finding.verdict, "unmeasured");
    assert_eq!(finding.figure, None);
    Ok(())
}

#[test]
fn a_journal_entry_sealed_before_counterparty_exposure_existed_reads_back_empty() -> Result<()> {
    // Entries sealed before R12-RISK-4097 carry no `counterparty_exposure`.
    // They must still replay, reading the field as empty, rather than fail
    // to deserialise: a sealed entry cannot be rewritten to add it.
    let mut platform = platform()?;
    let report = platform.run_cycle(start().saturating_add(Duration::from_days(1)));
    let mut json = serde_json::to_value(&report.risk_discovery).expect("serialises");
    let object = json
        .as_object_mut()
        .expect("a RiskDiscovery is a JSON object");
    assert!(
        object
            .remove("counterparty_exposure")
            .is_some_and(|v| v.as_array().is_some_and(|a| !a.is_empty())),
        "premise: the current shape carries a non-empty counterparty_exposure"
    );
    let old: qip_kernel::cycle::RiskDiscovery =
        serde_json::from_value(json).expect("an entry without the field still deserialises");
    assert!(old.counterparty_exposure.is_empty());
    assert_eq!(old.market_exposure, report.risk_discovery.market_exposure);
    Ok(())
}

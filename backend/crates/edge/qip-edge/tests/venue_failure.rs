//! What a cell does when one venue stops being usable and the others have
//! not: a feed that goes silent, a venue that rejects its orders, a sequence
//! gap, a book that crosses.
//!
//! Each of these already had a mechanism somewhere in the tree and none of
//! them reached an order. `CellConfig::max_staleness` was read by nothing;
//! `qip_routing::health` had no caller; the sequencer's deadline was passed
//! only when a message arrived, and the reset it emitted named an
//! identifier no book answers to, so a gap was journaled as having reset
//! the affected books and reset none. These tests drive the paths a
//! deployed cell takes — `on_bytes`, `work`, a `Placer` — and assert on the
//! orders that reach the gateway and on the chain.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::degradation::{Capability, Freshness};
use qip_contracts::feature::FeatureValue;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{Origin, VenueId, VenueStatus};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, ObjectId, Timestamp, dec};
use qip_edge::cell::{
    Cell, CellConfig, ExecutionReport, FeedLossPlaybook, GATE_CLOCK_SKEW, GATE_CROSS_SOURCE,
    GATE_SILENT_FEED, GATE_VENUE_QUARANTINE, Placer, PricingPolicy, WorkReport,
};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::journal::Decision;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::features::Mid;
use qip_feature_dag::state::MarketState;
use qip_orderbook::venue::VenueState;
use qip_protocols::FeedKey;
use qip_protocols::decoder::{Decoder, Diagnostics};
use qip_routing::health::HealthPolicy;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec, Type};
use qip_strategy::program::Program;
use std::collections::BTreeSet;

const CELL: &str = "london-1";
const REGION: &str = "europe-west2";
const XLON: &str = "XLON";
const XPAR: &str = "XPAR";
const FEED: &str = "feed-a";
const ENVELOPE_KEY: &[u8] = b"a-cell-envelope-key-for-venue-failure-tests";

/// Whole seconds past the fixture's epoch.
fn t(secs: i64) -> Timestamp {
    at_ms(secs * 1_000)
}

/// Milliseconds past the fixture's epoch, for the steps that have to fall
/// inside or outside the sequencer's fifty-millisecond gap deadline.
fn at_ms(millis: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000).saturating_add(Duration::from_millis(millis))
}

fn venue(name: &str) -> VenueId {
    VenueId::new(name)
}

fn object(name: &str) -> ObjectId {
    ObjectId::from_string(name)
}

fn d(literal: &str) -> Decimal {
    Decimal::parse(literal).expect("a decimal literal")
}

/// One level per line, `sequence ⇥ object ⇥ B|A ⇥ price ⇥ size`, with the
/// sequence on the wire rather than counted by the decoder — so a test can
/// lose a message the way a network does, by not sending it.
#[derive(Debug)]
struct LineDecoder {
    venue: VenueId,
    consumed: usize,
    diagnostics: Diagnostics,
}

impl Decoder for LineDecoder {
    fn decode(&mut self, bytes: &[u8], captured_at: Timestamp) -> Result<Vec<MarketMessage>> {
        let text = std::str::from_utf8(bytes).map_err(|e| Error::invalid(e.to_string()))?;
        let mut messages = Vec::new();
        for line in text.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            // A sixth field is how many milliseconds ahead of the cell's
            // capture instant the venue stamps the message.
            let (sequence, name, side, price, size, lead_ms) = match fields[..] {
                [sequence, name, side, price, size] => (sequence, name, side, price, size, 0),
                [sequence, name, side, price, size, lead] => (
                    sequence,
                    name,
                    side,
                    price,
                    size,
                    lead.parse::<i64>()
                        .map_err(|_| Error::invalid("a lead is a number of milliseconds"))?,
                ),
                _ => return Err(Error::invalid("a line has five or six fields")),
            };
            let side = match side {
                "B" => BookSide::Bid,
                "A" => BookSide::Ask,
                other => return Err(Error::invalid(format!("side {other} is neither B nor A"))),
            };
            let sequence: u64 = sequence
                .parse()
                .map_err(|_| Error::invalid("a sequence is a number"))?;
            messages.push(MarketMessage::new(
                object(name),
                Origin::new(self.venue.clone(), FEED, 0, sequence),
                MessageBody::LevelSet {
                    side,
                    price: d(price),
                    quantity: d(size),
                    order_count: None,
                },
                captured_at.saturating_add(Duration::from_millis(lead_ms)),
                captured_at,
            ));
        }
        self.consumed = bytes.len();
        Ok(messages)
    }

    fn protocol(&self) -> &str {
        "line"
    }

    fn consumed(&self) -> usize {
        self.consumed
    }

    fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }
}

fn firing_strategy(id: &str, instrument: &str) -> Result<(CompiledStrategy, Program)> {
    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    // A constant rule on purpose: it reads no feature, so nothing in the
    // feature graph can be what stops it. Whatever stops its order is a
    // gate on the venue.
    let spec = StrategySpec::new(
        StrategyId::new(id),
        object(instrument),
        Duration::from_secs(30),
    )
    .with_rule(Rule::new(
        "always",
        SignalKind::Enter,
        Expr::Flag(true),
        Expr::Exact(d("10")),
        Expr::Statistic(0.5),
        10,
    ));
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn signed_envelope(strategy: &str) -> Result<VerifiedEnvelope> {
    let build = |signature: &str| {
        CapitalEnvelope::new(
            StrategyId::new(strategy),
            CELL,
            dec!("1000000"),
            dec!("100000"),
            dec!("50000"),
            vec![venue(XLON), venue(XPAR)],
            t(0),
            t(3600),
            "alice@example.com",
            signature,
        )
    };
    let unsigned = build("unsigned")?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(build(&signature)?, ENVELOPE_KEY, CELL, t(1))
}

/// A gateway that remembers every order it was asked to place and refuses
/// the ones bound for a venue that is down.
#[derive(Debug, Default)]
struct Gateway {
    down: Vec<VenueId>,
    /// Every call to `place`, accepted or not.
    attempts: Vec<(VenueId, ObjectId)>,
}

impl Gateway {
    fn attempts_at(&self, name: &str) -> usize {
        self.attempts
            .iter()
            .filter(|(at, _)| at.as_str() == name)
            .count()
    }
}

impl Placer for Gateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        _order_id: &str,
        object_id: &ObjectId,
        venue: &VenueId,
        _side: BookSide,
        _quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        self.attempts.push((venue.clone(), object_id.clone()));
        if self.down.contains(venue) {
            return Err(Error::unavailable(format!(
                "{} is not accepting orders",
                venue.as_str()
            )));
        }
        Ok(())
    }
}

/// A cell on both venues with an empty book for each listing and one
/// always-firing strategy per instrument, fed by [`LineDecoder`].
fn fed_cell(listings: &[(&str, &str)]) -> Result<Cell> {
    fed_cell_under(listings, FeedLossPlaybook::default())
}

fn fed_cell_under(listings: &[(&str, &str)], playbook: FeedLossPlaybook) -> Result<Cell> {
    let mut config = CellConfig::new(CELL, REGION)
        .with_venue(venue(XLON))
        .with_venue(venue(XPAR));
    config.feed_loss_playbook = playbook;
    fed_cell_from(config, listings)
}

/// [`fed_cell_under`]'s cell from a configuration the caller has finished,
/// for a test that arms an input the default fixture does not.
fn fed_cell_from(config: CellConfig, listings: &[(&str, &str)]) -> Result<Cell> {
    // The premise every staleness assertion below rests on.
    assert_eq!(config.max_staleness, Duration::from_secs(5));
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?;
    for name in [XLON, XPAR] {
        cell.protocols_mut().register(
            venue(name),
            FEED,
            Box::new(LineDecoder {
                venue: venue(name),
                consumed: 0,
                diagnostics: Diagnostics::default(),
            }),
        )?;
    }
    for (at, instrument) in listings {
        cell.track(VenueState::aggregated(
            object(instrument),
            venue(at),
            VenueStatus::Open,
        ));
        let strategy = format!("s-{instrument}");
        let (compiled, program) = firing_strategy(&strategy, instrument)?;
        cell.deploy_with_pricing(
            compiled,
            program,
            signed_envelope(&strategy)?,
            PricingPolicy::Marketable,
        )?;
    }
    Ok(cell)
}

fn feed(cell: &mut Cell, at: &str, lines: &str, now: Timestamp) -> Result<usize> {
    cell.on_bytes(&FeedKey::new(venue(at), FEED), lines.as_bytes(), now)
}

/// Where the pass sent an order and for what, sorted, so an assertion states
/// the set and does not also pin the order the netting keys happen to sort in.
fn sent_to(report: &WorkReport) -> Vec<(&str, &str)> {
    let mut sent: Vec<(&str, &str)> = report
        .orders
        .iter()
        .map(|order| (order.venue.as_str(), order.object_id.as_str()))
        .collect();
    sent.sort_unstable();
    sent
}

fn refused_under<'a>(report: &'a WorkReport, gate: &str) -> Vec<&'a str> {
    report
        .refusals
        .iter()
        // The whole token: `stale_book` contains `book`.
        .filter(|(recorded, _)| recorded == gate)
        .map(|(_, reason)| reason.as_str())
        .collect()
}

fn journaled<T>(cell: &Cell, pick: impl Fn(&Decision, Timestamp) -> Option<T>) -> Vec<T> {
    cell.journal()
        .entries()
        .iter()
        .filter_map(|entry| pick(&entry.decision, entry.at))
        .collect()
}

#[test]
fn a_venue_whose_feed_stalls_gets_no_new_order_once_the_staleness_limit_is_crossed_while_a_venue_still_heard_keeps_trading()
-> Result<()> {
    // The failure this prevents: a feed that stops is not a sequence gap.
    // Nothing resets the book, it goes on serving the mid it held when the
    // feed died, and a strategy that reads no feature of that instrument
    // keeps sending against it. `max_staleness` existed to stop that and
    // was read by nothing.
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    let mut gateway = Gateway::default();
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-BETA\tB\t49\t500\n2\tobj-BETA\tA\t51\t400",
        t(10),
    )?;

    // Premise: both strategies trade while both feeds are heard.
    let report = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XPAR, "obj-BETA")],
        "the premise failed: {:?}",
        report.refusals
    );

    // XLON says nothing from here on; XPAR's handler keeps saying it is
    // alive. Four seconds in, the limit has not been crossed and nothing
    // has stopped — the gate is the threshold, not the first quiet second.
    cell.feed_heartbeat(&venue(XPAR), t(14));
    let report = cell.work(t(14), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XPAR, "obj-BETA")],
        "a feed quiet for less than the limit stopped a strategy: {:?}",
        report.refusals
    );
    let before = gateway.attempts_at(XLON);

    // Six seconds: past the limit. The strategy on the silent venue is
    // refused under the gate that says why, nothing reaches that venue, and
    // the strategy on the venue still heard is untouched.
    cell.feed_heartbeat(&venue(XPAR), t(16));
    let report = cell.work(t(16), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XPAR, "obj-BETA")],
        "the stalled venue still received an order, or the live one stopped"
    );
    let refusals = refused_under(&report, GATE_SILENT_FEED);
    assert_eq!(
        refusals.len(),
        1,
        "exactly the one strategy on the silent feed is refused: {:?}",
        report.refusals
    );
    assert!(
        refusals[0].contains("the feed for XLON has been silent for 6000 ms"),
        "{}",
        refusals[0]
    );
    assert_eq!(
        report.refusals.len(),
        1,
        "something else was refused too: {:?}",
        report.refusals
    );
    assert_eq!(
        gateway.attempts_at(XLON),
        before,
        "an order reached the gateway for a venue the cell cannot see"
    );

    // Heard again: the strategy resumes without being redeployed.
    cell.feed_heartbeat(&venue(XLON), t(17));
    cell.feed_heartbeat(&venue(XPAR), t(17));
    let report = cell.work(t(17), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XPAR, "obj-BETA")],
        "the strategy did not resume once its feed was heard: {:?}",
        report.refusals
    );
    Ok(())
}

#[test]
fn a_stalled_feed_is_journaled_once_as_an_incident_and_its_return_as_a_reconciliation_of_what_rested_there()
-> Result<()> {
    // The failure this prevents: a cell that went quiet with nothing in the
    // chain saying why. A gap journals itself; a feed that simply stops
    // produces no message to hang a record on.
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    let mut gateway = Gateway::default();
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-BETA\tB\t49\t500\n2\tobj-BETA\tA\t51\t400",
        t(10),
    )?;
    let report = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XPAR, "obj-BETA")],
        "the premise failed: {:?}",
        report.refusals
    );
    // Premise for the reconciliation below: the order sent to XLON is still
    // open, because this gateway reports no fill.
    let resting_at_xlon = gateway.attempts_at(XLON);
    assert_eq!(resting_at_xlon, 1);

    let silences = |cell: &Cell| {
        journaled(cell, |decision, at| match decision {
            Decision::FeedSilent {
                venue,
                last_heard,
                limit_ms,
            } => Some((venue.clone(), *last_heard, *limit_ms, at)),
            _ => None,
        })
    };
    let reconciliations = |cell: &Cell| {
        journaled(cell, |decision, at| match decision {
            Decision::FeedReconciled {
                venue,
                silent_from,
                resting_orders,
                stale_books,
            } => Some((
                venue.clone(),
                *silent_from,
                *resting_orders,
                *stale_books,
                at,
            )),
            _ => None,
        })
    };
    assert!(
        silences(&cell).is_empty(),
        "an incident was journaled for a feed that was being heard"
    );

    // Two passes inside the silence: the incident is recorded on the first
    // and not again on the second, and it names the silent venue only.
    for now in [16, 18] {
        cell.feed_heartbeat(&venue(XPAR), t(now));
        cell.work(t(now), &mut gateway)?;
    }
    assert_eq!(
        silences(&cell),
        vec![(XLON.to_string(), t(10), 5_000, t(16))],
        "the stall was not journaled exactly once, for the silent venue, at the pass that \
         found it"
    );
    assert!(
        reconciliations(&cell).is_empty(),
        "a reconciliation was journaled while the feed was still silent"
    );

    // The feed speaks again, by the path a packet takes.
    feed(&mut cell, XLON, "3\tobj-ACME\tB\t99\t450", t(20))?;
    assert_eq!(
        reconciliations(&cell),
        vec![(XLON.to_string(), t(10), resting_at_xlon, 0, t(20))],
        "the feed's return was not journaled as one reconciliation naming the interval and \
         the order left resting across it"
    );

    // And a venue heard again is a venue that can go silent again: the
    // bookkeeping that made the incident once-only was cleared with it.
    cell.feed_heartbeat(&venue(XPAR), t(26));
    cell.work(t(26), &mut gateway)?;
    assert_eq!(
        silences(&cell).len(),
        2,
        "a second stall after a recovery was not journaled"
    );
    Ok(())
}

/// A cell holding the instrument at both venues, XLON the tighter, with the
/// quarantine armed at a threshold three rejections reach.
fn quarantining_cell(venues: &[&str]) -> Result<Cell> {
    let mut config = CellConfig::new(CELL, REGION).with_venue_health(HealthPolicy {
        min_samples: 3,
        quarantine_reject_rate_f64: 0.5,
        quarantine_for: Duration::from_secs(60),
        ..HealthPolicy::default()
    });
    for name in venues {
        config = config.with_venue(venue(name));
    }
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?;
    for (name, bid, ask) in [(XLON, "99.5", "100.5"), (XPAR, "99", "101")] {
        if !venues.contains(&name) {
            continue;
        }
        let id = venue(name);
        let mut state = VenueState::aggregated(object("obj-ACME"), id.clone(), VenueStatus::Open);
        for (sequence, side, price) in [(0, BookSide::Bid, bid), (1, BookSide::Ask, ask)] {
            state.apply(&MarketMessage::new(
                object("obj-ACME"),
                Origin::new(id.clone(), FEED, 0, sequence),
                MessageBody::LevelSet {
                    side,
                    price: d(price),
                    quantity: d("500"),
                    order_count: None,
                },
                t(1),
                t(1),
            ))?;
        }
        cell.track(state);
    }
    let (compiled, program) = firing_strategy("alpha", "obj-ACME")?;
    cell.deploy_with_pricing(
        compiled,
        program,
        signed_envelope("alpha")?,
        PricingPolicy::Marketable,
    )?;
    Ok(cell)
}

fn quarantine_entries(cell: &Cell) -> Vec<String> {
    journaled(cell, |decision, _| match decision {
        Decision::Refused { gate, reason } if gate == GATE_VENUE_QUARANTINE => Some(reason.clone()),
        _ => None,
    })
}

#[test]
fn a_venue_that_rejects_its_orders_is_quarantined_with_a_journaled_reason_and_gets_no_order_until_the_cooldown_lapses()
-> Result<()> {
    // The failure this prevents: a venue that is down fails the pass —
    // `gateway.place`'s error leaves `work` — and the next pass sends to it
    // again, so it takes every pass down with it for as long as it is down.
    let mut cell = quarantining_cell(&[XLON, XPAR])?;
    let mut gateway = Gateway {
        down: vec![venue(XLON)],
        ..Gateway::default()
    };

    // Premise: XLON is the venue the cell prefers, and it fails. Three
    // passes, three rejections — the evidence the policy asks for.
    for now in [10, 11, 12] {
        assert!(
            cell.work(t(now), &mut gateway).is_err(),
            "the premise failed: a pass sending to a venue that is down did not fail"
        );
    }
    assert_eq!(gateway.attempts_at(XLON), 3);
    assert_eq!(gateway.attempts_at(XPAR), 0);
    assert!(quarantine_entries(&cell).is_empty());

    // The fourth pass finds the venue quarantined: journaled once with the
    // evidence and the instant it ends, and the flow goes to the venue that
    // still takes orders instead of failing the pass.
    let report = cell.work(t(13), &mut gateway)?;
    assert_eq!(sent_to(&report), vec![(XPAR, "obj-ACME")]);
    let entries = quarantine_entries(&cell);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(
        entries[0].contains("XLON rejected 3 of 3 orders"),
        "{}",
        entries[0]
    );
    assert!(
        entries[0].ends_with(&format!("quarantined until {}", t(72))),
        "the entry does not say when the quarantine ends: {}",
        entries[0]
    );
    assert_eq!(refused_under(&report, GATE_VENUE_QUARANTINE).len(), 1);

    // It holds: no further order reaches XLON, and the chain does not
    // repeat the entry on every pass.
    let report = cell.work(t(14), &mut gateway)?;
    assert_eq!(sent_to(&report), vec![(XPAR, "obj-ACME")]);
    assert_eq!(
        gateway.attempts_at(XLON),
        3,
        "an order reached a quarantined venue"
    );
    assert_eq!(quarantine_entries(&cell).len(), 1);

    // The cooldown runs from the last rejection, t(12), for sixty seconds.
    // Past it the venue is tried again — still down, so the pass fails once
    // more and the next one journals a second quarantine.
    assert!(cell.work(t(73), &mut gateway).is_err());
    assert_eq!(
        gateway.attempts_at(XLON),
        4,
        "a venue whose quarantine lapsed was not tried again"
    );
    let report = cell.work(t(74), &mut gateway)?;
    assert_eq!(sent_to(&report), vec![(XPAR, "obj-ACME")]);
    assert_eq!(quarantine_entries(&cell).len(), 2);
    Ok(())
}

#[test]
fn with_nowhere_else_to_go_every_order_for_a_quarantined_venue_is_refused_under_its_own_gate()
-> Result<()> {
    // The other half of "no new order is routed to it": a cell with a
    // second venue routes around the first and refuses nothing, so this is
    // the case where the refusal itself has to hold the line.
    let mut cell = quarantining_cell(&[XLON])?;
    let mut gateway = Gateway {
        down: vec![venue(XLON)],
        ..Gateway::default()
    };
    for now in [10, 11, 12] {
        assert!(cell.work(t(now), &mut gateway).is_err());
    }
    assert_eq!(gateway.attempts_at(XLON), 3);

    for now in [13, 14, 15] {
        let report = cell.work(t(now), &mut gateway)?;
        assert!(report.orders.is_empty(), "{:?}", report.orders);
        assert!(
            !report.refusals.is_empty()
                && report
                    .refusals
                    .iter()
                    .all(|(gate, _)| gate == GATE_VENUE_QUARANTINE),
            "the signal was not refused under the quarantine gate alone: {:?}",
            report.refusals
        );
    }
    assert_eq!(
        gateway.attempts_at(XLON),
        3,
        "an order reached the gateway for a quarantined venue"
    );
    Ok(())
}

/// Three listings — two instruments on XLON's stream, one on XPAR's — fed
/// and traded once at `t(10)`, so every later assertion starts from a cell
/// that was pricing from all three books.
fn three_books() -> Result<(Cell, Gateway)> {
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XLON, "obj-CARB"), (XPAR, "obj-BETA")])?;
    let mut gateway = Gateway::default();
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400\n\
         3\tobj-CARB\tB\t19\t500\n4\tobj-CARB\tA\t21\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-BETA\tB\t49\t500\n2\tobj-BETA\tA\t51\t400",
        t(10),
    )?;
    let report = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XLON, "obj-CARB"), (XPAR, "obj-BETA"),],
        "the premise failed — the clean interval before the fault does not trade: {:?}",
        report.refusals
    );
    Ok((cell, gateway))
}

fn resets(cell: &Cell) -> Vec<(String, String, Timestamp)> {
    journaled(cell, |decision, at| match decision {
        Decision::BookReset { venue, object, .. } => Some((venue.clone(), object.clone(), at)),
        _ => None,
    })
}

fn whole_book(bid: &str, ask: &str) -> Vec<MessageBody> {
    [(BookSide::Bid, bid), (BookSide::Ask, ask)]
        .into_iter()
        .map(|(side, price)| MessageBody::LevelSet {
            side,
            price: d(price),
            quantity: d("400"),
            order_count: None,
        })
        .collect()
}

#[test]
fn a_sequence_gap_or_a_crossed_book_marks_exactly_the_affected_books_unreliable_until_they_are_rebuilt()
-> Result<()> {
    // The failure this prevents, and it had happened: the sequencer's reset
    // carries an identifier of its own, the cell applied it by instrument,
    // and it matched no book — so a gap was journaled as "the affected books
    // are reset" and the cell went on pricing from all of them. And the
    // deadline that produces the reset was only ever passed when a message
    // arrived, so a feed that went quiet behind a gap never reached it.
    let (mut cell, mut gateway) = three_books()?;

    // Sequences 5 and 6 never arrive on XLON's stream. Seven is held.
    feed(&mut cell, XLON, "7\tobj-ACME\tB\t99\t450", t(11))?;
    assert!(
        resets(&cell).is_empty(),
        "a gap that might still fill discarded a book"
    );

    // A pass past the deadline, with no further message to carry the
    // clock: the gap is abandoned and exactly the books on that venue are
    // discarded, at this instant. XPAR's book is not touched and trades.
    cell.feed_heartbeat(&venue(XPAR), t(12));
    let report = cell.work(t(12), &mut gateway)?;
    assert_eq!(
        resets(&cell),
        vec![
            (XLON.to_string(), "obj-ACME".to_string(), t(12)),
            (XLON.to_string(), "obj-CARB".to_string(), t(12)),
        ],
        "the abandoned gap did not discard exactly the books on its venue"
    );
    assert_eq!(
        sent_to(&report),
        vec![(XPAR, "obj-BETA")],
        "an order was priced from a discarded book, or the unaffected venue stopped"
    );
    let stale = refused_under(&report, "stale_book");
    assert_eq!(stale.len(), 2, "{:?}", report.refusals);
    assert!(
        stale
            .iter()
            .all(|reason| reason.contains("sequence gap 5..=6")),
        "{stale:?}"
    );

    // Rebuilt, each book closes its own interval in the chain, and the
    // clean interval after it trades as the one before it did.
    cell.apply_snapshot(
        &venue(XLON),
        &object("obj-ACME"),
        &whole_book("99", "101"),
        t(13),
    )?;
    cell.apply_snapshot(
        &venue(XLON),
        &object("obj-CARB"),
        &whole_book("19", "21"),
        t(13),
    )?;
    let closed = journaled(&cell, |decision, at| match decision {
        Decision::BookResynchronised {
            venue,
            object,
            unreliable_from,
            ..
        } => Some((venue.clone(), object.clone(), *unreliable_from, at)),
        _ => None,
    });
    assert_eq!(
        closed,
        vec![
            (XLON.to_string(), "obj-ACME".to_string(), Some(t(12)), t(13)),
            (XLON.to_string(), "obj-CARB".to_string(), Some(t(12)), t(13)),
        ],
        "the unreliable interval is not bounded in the chain, per book"
    );
    cell.feed_heartbeat(&venue(XLON), t(13));
    cell.feed_heartbeat(&venue(XPAR), t(13));
    let report = cell.work(t(13), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XLON, "obj-CARB"), (XPAR, "obj-BETA"),],
        "the clean interval after the rebuild does not trade: {:?}",
        report.refusals
    );

    // A book that passes through a cross inside one frame and ends it
    // uncrossed is a venue moving up, not a corrupt book: the new bid is
    // published before the old ask is withdrawn.
    feed(
        &mut cell,
        XPAR,
        "3\tobj-BETA\tB\t51.5\t100\n4\tobj-BETA\tA\t53\t400\n5\tobj-BETA\tA\t51\t0",
        t(14),
    )?;
    assert_eq!(
        resets(&cell).len(),
        2,
        "a book crossed only between two lines of one frame was discarded"
    );

    // A book left crossed at the end of a frame is corrupt, and only that
    // one instrument is discarded for it.
    feed(&mut cell, XPAR, "6\tobj-BETA\tB\t54\t100", t(15))?;
    assert_eq!(
        resets(&cell)[2..],
        [(XPAR.to_string(), "obj-BETA".to_string(), t(15))],
        "the crossed book was not discarded, or another book was"
    );
    cell.feed_heartbeat(&venue(XLON), t(15));
    let report = cell.work(t(15), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XLON, "obj-CARB")]
    );
    let stale = refused_under(&report, "stale_book");
    assert_eq!(stale.len(), 1, "{:?}", report.refusals);
    assert!(stale[0].contains("the book crossed by 1"), "{}", stale[0]);
    Ok(())
}

#[test]
fn a_gap_raises_a_snapshot_request_and_the_book_is_priced_from_again_only_once_the_gap_has_closed_and_the_snapshot_is_applied()
-> Result<()> {
    // The failure this prevents: a book discarded and never rebuilt — the
    // cell had no way to be handed a snapshot, so the first abandoned gap
    // would have ended that venue for the life of the process — and its
    // opposite, a book declared whole while the stream is still broken.
    let (mut cell, mut gateway) = three_books()?;
    assert!(
        cell.snapshot_requests().is_empty(),
        "the premise failed: a request stands before anything went wrong"
    );

    feed(&mut cell, XLON, "7\tobj-ACME\tB\t99\t450", t(11))?;
    cell.feed_heartbeat(&venue(XPAR), t(12));
    cell.work(t(12), &mut gateway)?;

    // The request: both books on the gapped venue, each with the reason.
    let requests = cell.snapshot_requests();
    assert_eq!(
        requests
            .iter()
            .map(|request| (request.venue.as_str(), request.object_id.as_str()))
            .collect::<Vec<_>>(),
        vec![(XLON, "obj-ACME"), (XLON, "obj-CARB")],
        "the abandoned gap did not raise a snapshot request for each book it took"
    );
    assert!(
        requests
            .iter()
            .all(|request| request.reason.contains("sequence gap 5..=6")),
        "{requests:?}"
    );

    // The stream breaks again before the snapshot arrives: ten is held
    // behind eight and nine. Continuity is not re-established, so the
    // snapshot is refused and the book stays discarded.
    let after = |millis: i64| at_ms(12_000 + millis);
    feed(&mut cell, XLON, "10\tobj-ACME\tA\t102\t400", after(10))?;
    let refusal = cell
        .apply_snapshot(
            &venue(XLON),
            &object("obj-ACME"),
            &whole_book("100", "102"),
            after(20),
        )
        .expect_err("a book was declared whole while its stream still had a gap open");
    assert!(
        refusal.message().contains("still has a sequence gap open"),
        "{}",
        refusal.message()
    );
    assert_eq!(
        cell.snapshot_requests().len(),
        2,
        "the refused snapshot cleared the request anyway"
    );

    // The gap fills. Now the same snapshot is accepted, the request for
    // that book is withdrawn, and the next order is priced from the
    // snapshot — a marketable buy at the snapshot's ask, which no message
    // on the stream ever carried at that size.
    feed(
        &mut cell,
        XLON,
        "8\tobj-ACME\tB\t99\t440\n9\tobj-ACME\tB\t99\t430",
        after(30),
    )?;
    cell.apply_snapshot(
        &venue(XLON),
        &object("obj-ACME"),
        &whole_book("100", "102"),
        after(40),
    )?;
    assert_eq!(
        cell.snapshot_requests()
            .iter()
            .map(|request| request.object_id.as_str())
            .collect::<Vec<_>>(),
        vec!["obj-CARB"],
        "the request for the rebuilt book still stands, or the other was withdrawn with it"
    );
    cell.feed_heartbeat(&venue(XPAR), t(13));
    let report = cell.work(t(13), &mut gateway)?;
    let rebuilt: Vec<_> = report
        .orders
        .iter()
        .filter(|order| order.object_id.as_str() == "obj-ACME")
        .collect();
    assert_eq!(rebuilt.len(), 1, "{:?}", report.refusals);
    assert_eq!(
        rebuilt[0].price,
        d("102"),
        "the order was not priced from the snapshot"
    );
    // And the book nobody rebuilt is still refused.
    assert_eq!(refused_under(&report, "stale_book").len(), 1);

    // A snapshot nobody asked for is refused rather than applied over a
    // book the cell trusts.
    let unasked = cell
        .apply_snapshot(
            &venue(XLON),
            &object("obj-ACME"),
            &whole_book("90", "110"),
            t(13),
        )
        .expect_err("a snapshot was applied over a trusted book");
    assert!(
        unasked.message().contains("is not awaiting a snapshot"),
        "{}",
        unasked.message()
    );
    Ok(())
}

/// A strategy on `instrument` that enters whenever the instrument's mid is
/// positive — so it raises a signal exactly when the mid it reads is a
/// number, and nothing else about the rule can be what stops it.
fn mid_reading_strategy(id: &str, instrument: &str) -> Result<(CompiledStrategy, Program)> {
    let mid = Mid::key(&object(instrument));
    let catalogue = FeatureCatalogue::new().declaring([(mid.clone(), Type::Exact)])?;
    let mut compiler = StrategyCompiler::new(catalogue);
    let spec = StrategySpec::new(
        StrategyId::new(id),
        object(instrument),
        Duration::from_secs(30),
    )
    .with_rule(Rule::new(
        "mid-is-a-price",
        SignalKind::Enter,
        Expr::feature(mid).greater_than(Expr::Exact(d("0"))),
        Expr::Exact(d("10")),
        Expr::Statistic(0.5),
        10,
    ));
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn signals_from<'a>(report: &'a WorkReport, strategy: &str) -> Vec<&'a str> {
    report
        .signals
        .iter()
        .filter(|signal| signal.strategy.as_str() == strategy)
        .map(|signal| signal.object_id.as_str())
        .collect()
}

#[test]
fn a_feature_computed_from_an_unreliable_book_is_quarantined_until_the_snapshot_rebuilds_it()
-> Result<()> {
    // R12-RES-7102. The failure this prevents: the cell discarded a book
    // for an abandoned sequence gap and refused to price an order from it,
    // but the feature engine kept its own copy of the market. Increments
    // arriving after the discard rebuilt that copy one side at a time, and
    // the moment both sides were back the mid read as a healthy number — so
    // a strategy raised a signal from a book the cell had just declared
    // wrong, and the journaled signal is what labels and training read.
    let mut cell = fed_cell(&[])?;
    let mut gateway = Gateway::default();
    let acme = object("obj-ACME");
    let mid = Mid::key(&acme);
    cell.track(VenueState::aggregated(
        acme.clone(),
        venue(XLON),
        VenueStatus::Open,
    ));
    cell.register_features(vec![Box::new(Mid::new(acme.clone()))])?;
    let strategy = "s-mid-ACME";
    let (compiled, program) = mid_reading_strategy(strategy, "obj-ACME")?;
    cell.deploy_with_pricing(
        compiled,
        program,
        signed_envelope(strategy)?,
        PricingPolicy::Marketable,
    )?;

    // Premise: on a reliable book the same feature is a number, is not
    // quarantined, and the strategy reading it raises its signal.
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    let report = cell.work(t(10), &mut gateway)?;
    assert!(
        !cell.features().is_quarantined(&mid),
        "the premise failed: a feature of a reliable book is quarantined"
    );
    assert_eq!(
        cell.features().value(&mid),
        Some(FeatureValue::Exact(d("100")))
    );
    assert_eq!(
        signals_from(&report, strategy),
        vec!["obj-ACME"],
        "the premise failed: the mid strategy does not fire on a reliable book: {:?}",
        report.refusals
    );

    // Sequences 3 and 4 never arrive. Five is held, the deadline passes,
    // and the gap is abandoned: the book is discarded at t(12).
    feed(&mut cell, XLON, "5\tobj-ACME\tB\t99\t450", t(11))?;
    cell.work(t(12), &mut gateway)?;
    assert_eq!(
        resets(&cell),
        vec![(XLON.to_string(), "obj-ACME".to_string(), t(12))],
        "the premise failed: the abandoned gap did not discard the book"
    );
    // The stream carries on after the hole. Six restores the ask, so the
    // engine's copy of the book has both sides again, built from
    // increments on top of a hole.
    let after = |millis: i64| at_ms(12_000 + millis);
    feed(&mut cell, XLON, "6\tobj-ACME\tA\t101\t400", after(10))?;
    assert!(
        !cell.sequence_gap_open_at(&venue(XLON)) && !cell.snapshot_requests().is_empty(),
        "the premise failed: the gap is still open, or the book is not awaiting a snapshot"
    );
    let report = cell.work(after(20), &mut gateway)?;
    assert!(
        cell.features().is_quarantined(&mid),
        "a feature of a book awaiting its snapshot is not quarantined"
    );
    assert_eq!(
        cell.features().quarantined_since(&acme),
        Some(t(12)),
        "the quarantine does not start at the instant the book was discarded"
    );
    assert_eq!(cell.features().value(&mid), Some(FeatureValue::Undefined));
    assert_eq!(
        signals_from(&report, strategy),
        Vec::<&str>::new(),
        "a signal was raised from a feature of an unreliable book"
    );

    // The snapshot rebuilds the book: the quarantine lifts, the feature is
    // the rebuilt book's mid, and the strategy fires again.
    cell.apply_snapshot(&venue(XLON), &acme, &whole_book("100", "102"), t(13))?;
    let report = cell.work(t(13), &mut gateway)?;
    assert!(
        !cell.features().is_quarantined(&mid),
        "the snapshot rebuilt the book and the feature is still quarantined"
    );
    assert_eq!(
        cell.features().value(&mid),
        Some(FeatureValue::Exact(d("101"))),
        "the feature after the rebuild is not the snapshot's mid"
    );
    assert_eq!(signals_from(&report, strategy), vec!["obj-ACME"]);
    Ok(())
}
/// A gateway with a cancel path, which remembers what rests where and every
/// cancel it was asked for — and can be told one venue refuses them.
#[derive(Debug, Default)]
struct CancellingGateway {
    resting: std::collections::BTreeMap<String, (VenueId, Decimal)>,
    /// Every cancel asked for, honoured or not.
    cancels: Vec<(String, VenueId)>,
    refuses_cancels: Vec<VenueId>,
}

impl CancellingGateway {
    fn resting_at(&self, name: &str) -> Vec<String> {
        self.resting
            .iter()
            .filter(|(_, (at, _))| at.as_str() == name)
            .map(|(order_id, _)| order_id.clone())
            .collect()
    }
}

impl Placer for CancellingGateway {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        _side: BookSide,
        quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        self.resting
            .insert(order_id.to_string(), (venue.clone(), quantity));
        Ok(())
    }

    fn can_cancel(&self) -> bool {
        true
    }

    fn cancel(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        _at: Timestamp,
    ) -> Result<Decimal> {
        self.cancels.push((order_id.to_string(), venue.clone()));
        if self.refuses_cancels.contains(venue) {
            return Err(Error::unavailable(format!(
                "{} is not answering cancels",
                venue.as_str()
            )));
        }
        self.resting
            .remove(order_id)
            .map(|(_, quantity)| quantity)
            .ok_or_else(|| Error::not_found(format!("{order_id} does not rest here")))
    }
}

/// Two passes with both feeds heard, so each venue holds two orders, then
/// one pass six seconds into XLON's silence.
fn stall_xlon_with_orders_resting(gateway: &mut dyn Placer) -> Result<(Cell, WorkReport)> {
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-BETA\tB\t49\t500\n2\tobj-BETA\tA\t51\t400",
        t(10),
    )?;
    cell.work(t(10), gateway)?;
    cell.feed_heartbeat(&venue(XPAR), t(14));
    cell.work(t(14), gateway)?;
    cell.feed_heartbeat(&venue(XPAR), t(16));
    let report = cell.work(t(16), gateway)?;
    Ok((cell, report))
}

fn venue_withdrawals(cell: &Cell) -> Vec<(String, String, String)> {
    journaled(cell, |decision, _| match decision {
        Decision::VenueWithdrawn {
            order_id,
            venue,
            withdrawn,
            reason,
        } => {
            assert!(
                reason.contains("the feed for XLON has been silent"),
                "the entry does not say what failed: {reason}"
            );
            Some((order_id.clone(), venue.clone(), withdrawn.clone()))
        }
        _ => None,
    })
}

#[test]
fn when_one_venue_fails_every_order_resting_there_is_withdrawn_and_the_other_venue_keeps_its_orders_and_keeps_trading()
-> Result<()> {
    // The failure this prevents: only a halt pulled an order early. One
    // venue going dark left its orders resting in a market the cell could no
    // longer see, to be filled at prices it was no longer reading.
    let mut gateway = CancellingGateway::default();
    let (cell, report) = stall_xlon_with_orders_resting(&mut gateway)?;

    // Premise, read off the venue's side: two orders went to each venue
    // before the stall, and XPAR was sent a third on the pass that found it.
    assert_eq!(sent_to(&report), vec![(XPAR, "obj-BETA")]);
    assert_eq!(gateway.resting_at(XPAR).len(), 3);

    // Every order that rested at the failed venue received a cancel, none
    // at the other venue did, and nothing is left resting there.
    let cancelled: Vec<&str> = gateway.cancels.iter().map(|(_, at)| at.as_str()).collect();
    assert_eq!(
        cancelled,
        vec![XLON, XLON],
        "the cancels sent are not exactly one per order resting at the failed venue"
    );
    assert!(
        gateway.resting_at(XLON).is_empty(),
        "an order is still resting at the failed venue: {:?}",
        gateway.resting_at(XLON)
    );

    // In the chain under its own kind, with the venue's answer and the
    // fault — not as a mass cancel, because nothing halted.
    let withdrawn = venue_withdrawals(&cell);
    assert_eq!(withdrawn.len(), 2, "{withdrawn:?}");
    let cancelled_ids: Vec<&String> = gateway.cancels.iter().map(|(id, _)| id).collect();
    for (order_id, at, quantity) in &withdrawn {
        assert!(cancelled_ids.contains(&order_id), "{order_id}");
        assert_eq!(at, XLON);
        assert!(
            Decimal::parse(quantity).is_some_and(|open| open.is_positive()),
            "the entry does not carry what the venue said was still open: {quantity}"
        );
    }
    assert!(
        journaled(&cell, |decision, _| matches!(
            decision,
            Decision::MassCancelled { .. } | Decision::OrderExpired { .. }
        )
        .then_some(()))
        .is_empty(),
        "a venue's failure was journaled as a halt's mass cancel or as an expiry"
    );
    assert!(!cell.is_halted());
    Ok(())
}

#[test]
fn a_failed_venue_that_refuses_the_cancel_is_journaled_as_a_break_and_the_order_is_not_recorded_as_withdrawn()
-> Result<()> {
    let mut gateway = CancellingGateway {
        refuses_cancels: vec![venue(XLON)],
        ..CancellingGateway::default()
    };
    let (cell, _) = stall_xlon_with_orders_resting(&mut gateway)?;

    // Premise: the cancels were attempted, one per order resting there.
    assert_eq!(gateway.cancels.len(), 2);
    assert_eq!(gateway.resting_at(XLON).len(), 2);

    // The attempt and its failure are in the chain; a withdrawal is not.
    let breaks = journaled(&cell, |decision, _| match decision {
        Decision::ReconciliationBreak { detail } => Some(detail.clone()),
        _ => None,
    });
    assert_eq!(breaks.len(), 2, "{breaks:?}");
    for (order_id, _) in &gateway.cancels {
        assert!(
            breaks
                .iter()
                .any(|detail| detail.contains(order_id.as_str())
                    && detail
                        .contains("on XLON was withdrawn and the venue refused to withdraw it")),
            "the refused cancel of {order_id} is not journaled: {breaks:?}"
        );
    }
    assert!(
        venue_withdrawals(&cell).is_empty(),
        "an order the venue refused to withdraw was recorded as withdrawn"
    );
    // An order whose state at a venue is unknown stops the cell, as a
    // refused cancel does on every other path.
    assert!(cell.is_halted());
    Ok(())
}

#[test]
fn a_cell_that_cannot_withdraw_from_a_failed_venue_says_so_in_the_chain_once_rather_than_withdrawing_nothing_quietly()
-> Result<()> {
    // `Gateway` has no cancel path. Calling `cancel` on it would turn every
    // pass of the outage into a reconciliation break; saying nothing would
    // leave the chain silent about exposure the cell knows it cannot reduce.
    let mut gateway = Gateway::default();
    let (mut cell, _) = stall_xlon_with_orders_resting(&mut gateway)?;
    cell.feed_heartbeat(&venue(XPAR), t(18));
    cell.work(t(18), &mut gateway)?;

    let said = journaled(&cell, |decision, _| match decision {
        Decision::Refused { gate, reason } if gate == qip_edge::cell::GATE_VENUE_WITHDRAWAL => {
            Some(reason.clone())
        }
        _ => None,
    });
    assert_eq!(
        said.len(),
        1,
        "two passes into the outage the cell said it {} times: {said:?}",
        said.len()
    );
    assert!(
        said[0].starts_with("2 order(s) rest at XLON and cannot be withdrawn"),
        "{}",
        said[0]
    );
    assert!(venue_withdrawals(&cell).is_empty());
    assert!(!cell.is_halted());
    Ok(())
}

/// The venues each `VenueChosen` entry for `instrument` compared, and the
/// one it chose, in journal order.
fn venue_choices(cell: &Cell, instrument: &str) -> Vec<(String, Vec<String>)> {
    journaled(cell, |decision, _| match decision {
        Decision::VenueChosen {
            object,
            venue,
            candidates,
        } if object == instrument => Some((
            venue.clone(),
            candidates.iter().map(|(name, _)| name.clone()).collect(),
        )),
        _ => None,
    })
}

#[test]
fn an_order_that_would_have_gone_to_a_silent_venue_is_placed_at_the_healthy_venue_listing_the_same_instrument()
-> Result<()> {
    // The failure this prevents: a cell that refuses at the venue it cannot
    // see, but does not go elsewhere, stops trading an instrument that a
    // second venue it reaches is still quoting. Refusing protects the
    // order; only rerouting keeps the flow. The quarantine test above shows
    // a rerouted order once; this one proves it is the *same* intent moved,
    // by naming the venue the choice would otherwise have made.
    let mut cell = fed_cell(&[(XLON, "obj-ACME")])?;
    cell.track(VenueState::aggregated(
        object("obj-ACME"),
        venue(XPAR),
        VenueStatus::Open,
    ));
    let mut gateway = Gateway::default();
    // XLON quotes the tighter spread, so it is the venue the cell prefers.
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99.5\t500\n2\tobj-ACME\tA\t100.5\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;

    // Premise: with both feeds heard the order goes to XLON, chosen over
    // XPAR from a candidate set holding both.
    let report = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME")],
        "the premise failed: {:?}",
        report.refusals
    );
    let choices = venue_choices(&cell, "obj-ACME");
    assert_eq!(
        choices.last(),
        Some(&(XLON.to_string(), vec![XLON.to_string(), XPAR.to_string()])),
        "the premise failed: XLON was not chosen over XPAR"
    );
    let at_xlon = gateway.attempts_at(XLON);

    // XLON goes silent past the five-second limit while XPAR is still
    // heard. The same strategy's order now goes to XPAR, nothing is
    // refused, and XLON is absent from the set the choice was made from.
    cell.feed_heartbeat(&venue(XPAR), t(16));
    let report = cell.work(t(16), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XPAR, "obj-ACME")],
        "the order was not rerouted to the venue still heard: {:?}",
        report.refusals
    );
    assert!(
        report.refusals.is_empty(),
        "a rerouted order was also refused: {:?}",
        report.refusals
    );
    assert_eq!(
        venue_choices(&cell, "obj-ACME").last(),
        Some(&(XPAR.to_string(), vec![XPAR.to_string()])),
        "the silent venue was still a candidate"
    );
    assert_eq!(
        gateway.attempts_at(XLON),
        at_xlon,
        "an order reached the venue the cell cannot see"
    );
    Ok(())
}

#[test]
fn two_venues_serving_one_instrument_at_mids_further_apart_than_the_tolerance_are_traded_on_by_neither()
-> Result<()> {
    // The failure this prevents: a poisoned or manipulated feed is a book
    // that looks healthy on its own — sequenced, fresh, two-sided — so every
    // per-book check admits it and the cell trades on a price nobody else is
    // quoting. Only a second source for the same instrument gives it away.
    let mut cell = fed_cell(&[(XLON, "obj-ACME")])?;
    cell.track(VenueState::aggregated(
        object("obj-ACME"),
        venue(XPAR),
        VenueStatus::Open,
    ));
    let mut gateway = Gateway::default();
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99.5\t500\n2\tobj-ACME\tA\t100.5\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-ACME\tB\t103\t500\n2\tobj-ACME\tA\t105\t400",
        t(10),
    )?;

    // Premise: four per cent apart is inside the default five, and the
    // order goes out; the gate is a tolerance, not a demand for equality.
    let report = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME")],
        "the premise failed: {:?}",
        report.refusals
    );

    // XPAR's book jumps to a mid of 120, twenty per cent from XLON's. The
    // cell refuses under the gate that names both sources, and nothing goes
    // to either venue.
    feed(
        &mut cell,
        XPAR,
        "3\tobj-ACME\tB\t103\t0\n4\tobj-ACME\tA\t105\t0\n5\tobj-ACME\tB\t119\t500\n6\tobj-ACME\tA\t121\t400",
        t(11),
    )?;
    cell.feed_heartbeat(&venue(XLON), t(11));
    let placed = gateway.attempts_at(XLON) + gateway.attempts_at(XPAR);
    let report = cell.work(t(11), &mut gateway)?;
    assert!(report.orders.is_empty(), "{:?}", report.orders);
    let refusals = refused_under(&report, GATE_CROSS_SOURCE);
    assert_eq!(refusals.len(), 1, "{:?}", report.refusals);
    assert!(
        refusals[0].starts_with("XLON serves a mid of 100 for obj-ACME and XPAR serves 120,"),
        "{}",
        refusals[0]
    );
    assert_eq!(
        gateway.attempts_at(XLON) + gateway.attempts_at(XPAR),
        placed,
        "an order reached a venue while its sources disagreed"
    );
    assert!(
        journaled(&cell, |decision, _| match decision {
            Decision::Refused { gate, .. } if gate == GATE_CROSS_SOURCE => Some(()),
            _ => None,
        })
        .len()
            == 1,
        "the refusal did not reach the journal once"
    );
    Ok(())
}

#[test]
fn a_cross_source_tolerance_that_could_never_judge_two_sources_stops_assembly() {
    for tolerance in [dec!("0"), dec!("1"), dec!("-0.01")] {
        let mut config = CellConfig::new(CELL, REGION).with_venue(venue(XLON));
        config.cross_source_tolerance = tolerance;
        let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
        assert!(
            Cell::new(config, features).is_err(),
            "a tolerance of {tolerance} was admitted"
        );
    }
}

/// A gateway that fills in full, at once, every order it accepts at the
/// venues named in `filling`, and accepts the rest without a report.
#[derive(Debug, Default)]
struct FillingAt {
    filling: Vec<VenueId>,
    placed: Vec<(String, VenueId, BookSide, Decimal)>,
    pending: Vec<ExecutionReport>,
}

impl Placer for FillingAt {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        self.placed
            .push((order_id.to_string(), venue.clone(), side, quantity));
        if self.filling.contains(venue) {
            self.pending.push(ExecutionReport {
                order_id: order_id.to_string(),
                venue: venue.clone(),
                quantity,
                price,
                at,
            });
        }
        Ok(())
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        std::mem::take(&mut self.pending)
    }
}

/// A cell holding a position in obj-ACME at XLON, quoted at both venues,
/// whose XLON feed then goes silent, under `playbook`.
fn blind_position(playbook: FeedLossPlaybook) -> Result<(Cell, FillingAt, Decimal)> {
    let mut cell = fed_cell_under(&[(XLON, "obj-ACME")], playbook)?;
    cell.track(VenueState::aggregated(
        object("obj-ACME"),
        venue(XPAR),
        VenueStatus::Open,
    ));
    let mut gateway = FillingAt {
        filling: vec![venue(XLON)],
        ..FillingAt::default()
    };
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99.5\t500\n2\tobj-ACME\tA\t100.5\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    cell.work(t(10), &mut gateway)?;
    cell.work(t(11), &mut gateway)?;
    let held = cell.position(&venue(XLON), &object("obj-ACME"));
    assert!(
        held.is_positive(),
        "the premise failed: no long position at XLON"
    );
    cell.feed_heartbeat(&venue(XPAR), t(16));
    Ok((cell, gateway, held))
}

fn hedges(cell: &Cell) -> Vec<(String, String, String)> {
    journaled(cell, |decision, _| match decision {
        Decision::Hedged {
            venue,
            object,
            quantity,
            ..
        } => Some((venue.clone(), object.clone(), quantity.clone())),
        _ => None,
    })
}

#[test]
fn a_position_at_a_venue_whose_feed_goes_silent_is_offset_once_at_a_venue_still_heard_and_journaled()
-> Result<()> {
    // The failure this prevents: withdrawing resting orders from a silent
    // venue stops the exposure growing and does nothing about what already
    // filled there — a position the cell can no longer watch, priced from
    // before the silence.
    let (mut cell, mut gateway, held) = blind_position(FeedLossPlaybook::Hedge)?;
    assert!(
        hedges(&cell).is_empty(),
        "the premise failed: a hedge before the silence"
    );
    let placed_at_xlon = gateway
        .placed
        .iter()
        .filter(|(_, at, ..)| at.as_str() == XLON)
        .count();

    cell.work(t(16), &mut gateway)?;
    assert_eq!(
        hedges(&cell),
        vec![(XPAR.to_string(), "obj-ACME".to_string(), held.to_string())],
        "the blind position was not offset at the venue still heard"
    );
    assert!(
        gateway
            .placed
            .iter()
            .any(|(_, at, side, quantity)| at.as_str() == XPAR
                && *side == BookSide::Bid
                && *quantity == held),
        "no sale of {held} reached XPAR: {:?}",
        gateway.placed
    );
    assert_eq!(
        gateway
            .placed
            .iter()
            .filter(|(_, at, ..)| at.as_str() == XLON)
            .count(),
        placed_at_xlon,
        "an order reached the silent venue"
    );

    // Once per silence, not once per pass.
    cell.feed_heartbeat(&venue(XPAR), t(17));
    cell.work(t(17), &mut gateway)?;
    assert_eq!(hedges(&cell).len(), 1, "the same silence was hedged twice");
    Ok(())
}

#[test]
fn a_hedge_on_a_silent_feed_cites_the_silence_entry_it_answers_on_its_own_record() -> Result<()> {
    // ADR 0200 (R12-GOV-6127). A hedge is sent for a reason that is not the
    // profit it expects: the venue fell silent with a position open there.
    // Until the reason was a sequence the send seam resolves, the hedge
    // named the venue in free text that nothing checked, and its `Hedged`
    // record named no reason at all.
    let (mut cell, mut gateway, _) = blind_position(FeedLossPlaybook::Hedge)?;
    cell.work(t(16), &mut gateway)?;
    let silences: Vec<u64> = cell
        .journal()
        .entries()
        .iter()
        .filter_map(|entry| match &entry.decision {
            Decision::FeedSilent { venue, .. } if venue == XLON => Some(entry.sequence),
            _ => None,
        })
        .collect();
    let grounds: Vec<Vec<String>> = journaled(&cell, |decision, _| match decision {
        Decision::Hedged { grounds, .. } => Some(grounds.clone()),
        _ => None,
    });
    assert_eq!(
        silences.len(),
        1,
        "the premise failed: silences {silences:?}"
    );
    assert_eq!(grounds.len(), 1, "the premise failed: hedges {grounds:?}");
    assert_eq!(
        grounds[0],
        vec![format!("journal:feed_silent:{}", silences[0])],
        "the hedge does not cite the silence it answers"
    );
    Ok(())
}

#[test]
fn a_cell_whose_playbook_says_withdraw_holds_the_blind_position_and_sends_no_offset() -> Result<()>
{
    // The other arm: the playbook is read, not hard-coded.
    let (mut cell, mut gateway, _) = blind_position(FeedLossPlaybook::Withdraw)?;
    cell.work(t(16), &mut gateway)?;
    assert!(hedges(&cell).is_empty(), "{:?}", hedges(&cell));
    Ok(())
}

fn clock_skews(cell: &Cell) -> Vec<(String, bool)> {
    journaled(cell, |decision, _| match decision {
        Decision::ClockSkew { venue, skewed, .. } => Some((venue.clone(), *skewed)),
        _ => None,
    })
}

#[test]
fn a_venue_stamping_its_messages_ahead_of_the_cell_gets_no_order_until_a_batch_shows_it_level_again()
-> Result<()> {
    // The failure this prevents: a venue time later than the instant the cell
    // captured the message is not latency, it is a clock fault on one side,
    // and a price that cannot be placed in time was being traded against as
    // if it could. Nothing read the clock before this.
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    let mut gateway = Gateway::default();
    let tolerance = CellConfig::new(CELL, REGION).max_clock_skew;
    assert_eq!(tolerance, Duration::from_millis(500), "the premise failed");

    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-BETA\tB\t49\t500\n2\tobj-BETA\tA\t51\t400",
        t(10),
    )?;
    // Premise: a lead inside the tolerance (and none at all) changes nothing.
    let report = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XPAR, "obj-BETA")],
        "the premise failed: {:?}",
        report.refusals
    );
    feed(&mut cell, XLON, "3\tobj-ACME\tB\t99\t510\t400", t(11))?;
    assert!(
        clock_skews(&cell).is_empty(),
        "a lead within the bound was journaled"
    );

    // XLON now leads by two seconds; XPAR's feed is level.
    feed(&mut cell, XLON, "4\tobj-ACME\tB\t99\t520\t2000", t(12))?;
    cell.feed_heartbeat(&venue(XPAR), t(12));
    let report = cell.work(t(12), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XPAR, "obj-BETA")],
        "the skewed venue still received an order, or the level one stopped"
    );
    let refusals = refused_under(&report, GATE_CLOCK_SKEW);
    assert_eq!(refusals.len(), 1, "{:?}", report.refusals);
    assert!(
        refusals[0].contains("XLON stamped messages 2000 ms ahead of this cell's clock"),
        "{}",
        refusals[0]
    );
    assert_eq!(
        clock_skews(&cell),
        vec![("XLON".to_string(), true)],
        "the transition was not journaled once"
    );

    // A second skewed batch is the same episode, not a second entry.
    feed(&mut cell, XLON, "5\tobj-ACME\tB\t99\t530\t3000", t(13))?;
    assert_eq!(clock_skews(&cell).len(), 1);

    // A batch that shows the venue level again restores it, journaled.
    feed(&mut cell, XLON, "6\tobj-ACME\tB\t99\t540", t(14))?;
    cell.feed_heartbeat(&venue(XPAR), t(14));
    let report = cell.work(t(14), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME"), (XPAR, "obj-BETA")],
        "the venue did not resume once its clock was level: {:?}",
        report.refusals
    );
    assert_eq!(
        clock_skews(&cell),
        vec![("XLON".to_string(), true), ("XLON".to_string(), false)]
    );
    Ok(())
}

#[test]
fn a_cell_with_one_skewed_venue_reads_its_clock_stale_and_pauses_cross_venue_ordering() -> Result<()>
{
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    // Premise: before any message the cell has measured nothing, so the row
    // is unobserved and nothing pauses on a number nobody computed.
    assert_eq!(cell.narrowing(t(10)).observed(Capability::Clock), None);
    assert!(!cell.narrowing(t(10)).pauses_cross_venue_ordering());

    feed(&mut cell, XLON, "1\tobj-ACME\tB\t99\t500", t(10))?;
    feed(&mut cell, XPAR, "1\tobj-BETA\tB\t49\t500", t(10))?;
    let level = cell.narrowing(t(10));
    assert_eq!(level.observed(Capability::Clock), Some(Freshness::Fresh));
    assert!(!level.pauses_cross_venue_ordering());

    feed(&mut cell, XLON, "2\tobj-ACME\tB\t99\t510\t2000", t(11))?;
    let one = cell.narrowing(t(11));
    assert_eq!(one.observed(Capability::Clock), Some(Freshness::Stale));
    assert!(one.pauses_cross_venue_ordering());

    // Every measured venue skewed: the clock is no longer a thing the cell
    // can place anything against.
    feed(&mut cell, XPAR, "2\tobj-BETA\tB\t49\t510\t2000", t(11))?;
    let both = cell.narrowing(t(11));
    assert_eq!(
        both.observed(Capability::Clock),
        Some(Freshness::Unavailable)
    );
    Ok(())
}

#[test]
fn a_degraded_clock_row_widens_the_uncertainty_of_events_from_venues_the_cell_never_measured()
-> Result<()> {
    // R12-RES-7103. The failure this prevents: the feed stored each event
    // with its own lead only, so an event from a venue the cell had never
    // measured went into the lake as exact while the cell's clock row read
    // stale and the arbitrage desk had already paused on it — a label that
    // needs precise ordering written down beside a clock nobody could place.
    let xams = venue("XAMS");
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;

    // Premise: nothing measured, nothing widened, and a level clock widens
    // nothing either.
    assert_eq!(cell.narrowing(t(10)).observed(Capability::Clock), None);
    assert_eq!(
        cell.clock_uncertainty(&xams, Duration::ZERO)?,
        Duration::ZERO
    );
    feed(&mut cell, XLON, "1\tobj-ACME\tB\t99\t500", t(10))?;
    feed(&mut cell, XPAR, "1\tobj-BETA\tB\t49\t500", t(10))?;
    assert_eq!(
        cell.narrowing(t(10)).observed(Capability::Clock),
        Some(Freshness::Fresh)
    );
    assert_eq!(
        cell.clock_uncertainty(&xams, Duration::from_millis(3))?,
        Duration::from_millis(3),
        "a fresh clock widened an unmeasured venue's bound"
    );

    // XLON leads by two seconds: the row reads stale.
    feed(&mut cell, XLON, "2\tobj-ACME\tB\t99\t510\t2000", t(11))?;
    assert_eq!(
        cell.narrowing(t(11)).observed(Capability::Clock),
        Some(Freshness::Stale),
        "the premise failed"
    );
    assert_eq!(
        cell.clock_uncertainty(&xams, Duration::ZERO)?,
        Duration::from_millis(2000),
        "a stale clock left an unmeasured venue's event exact"
    );
    // Never narrower: a lead wider than any measured one is kept.
    assert_eq!(
        cell.clock_uncertainty(&xams, Duration::from_millis(2500))?,
        Duration::from_millis(2500)
    );
    // A measured venue carries its own batch's lead, not the other venue's.
    assert_eq!(
        cell.clock_uncertainty(&venue(XPAR), Duration::ZERO)?,
        Duration::ZERO,
        "a level venue the cell measured was widened by another venue's skew"
    );
    assert_eq!(
        cell.clock_uncertainty(&venue(XLON), Duration::ZERO)?,
        Duration::from_millis(2000),
        "a level message in a skewed venue's batch was stored as exact"
    );

    // Every measured venue skewed: unavailable, widened to the widest.
    feed(&mut cell, XPAR, "2\tobj-BETA\tB\t49\t510\t3000", t(11))?;
    assert_eq!(
        cell.narrowing(t(11)).observed(Capability::Clock),
        Some(Freshness::Unavailable),
        "the premise failed"
    );
    assert_eq!(
        cell.clock_uncertainty(&xams, Duration::ZERO)?,
        Duration::from_millis(3000)
    );

    // A negative lead is a subtraction run backwards, refused not floored.
    let refused = cell
        .clock_uncertainty(&xams, Duration::from_millis(-1))
        .expect_err("a negative lead was accepted");
    assert!(
        refused.message().contains("negative clock lead"),
        "{}",
        refused.message()
    );
    Ok(())
}

#[test]
fn a_clock_skew_tolerance_that_refuses_every_venue_stops_assembly() {
    let mut config = CellConfig::new(CELL, REGION).with_venue(venue(XLON));
    config.max_clock_skew = Duration::ZERO;
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let error = Cell::new(config, features).expect_err("a zero tolerance assembled a cell");
    assert!(
        error.message().contains("clock-skew tolerance of 0 ms"),
        "{}",
        error.message()
    );
}

#[test]
fn a_cell_whose_feed_goes_silent_reads_its_feed_row_stale_then_unavailable() -> Result<()> {
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    assert_eq!(cell.narrowing(t(10)).observed(Capability::Feed), None);
    feed(&mut cell, XLON, "1\tobj-ACME\tB\t99\t500", t(10))?;
    feed(&mut cell, XPAR, "1\tobj-BETA\tB\t49\t500", t(10))?;
    assert_eq!(
        cell.narrowing(t(11)).observed(Capability::Feed),
        Some(Freshness::Fresh)
    );
    // XLON goes quiet past the five-second bound; XPAR is heard again.
    cell.feed_heartbeat(&venue(XPAR), t(16));
    let some = cell.narrowing(t(16));
    assert_eq!(some.observed(Capability::Feed), Some(Freshness::Stale));
    assert_eq!(some.dependency_multiplier(), Decimal::ONE);
    let all = cell.narrowing(t(30));
    assert_eq!(all.observed(Capability::Feed), Some(Freshness::Unavailable));
    assert_eq!(all.dependency_multiplier(), Decimal::ZERO);
    Ok(())
}

fn xpar_quantity(report: &WorkReport) -> Decimal {
    let sent: Vec<Decimal> = report
        .orders
        .iter()
        .filter(|order| order.venue.as_str() == XPAR)
        .map(|order| order.quantity)
        .collect();
    assert_eq!(sent.len(), 1, "the premise failed: {:?}", report.refusals);
    sent[0]
}

#[test]
fn a_pass_sizes_down_by_the_clock_row_once_any_venue_is_skewed() -> Result<()> {
    let books = |cell: &mut Cell, xlon_lead: &str| -> Result<()> {
        feed(
            cell,
            XLON,
            &format!("1\tobj-ACME\tB\t99\t500\t{xlon_lead}\n2\tobj-ACME\tA\t101\t400"),
            t(10),
        )?;
        feed(
            cell,
            XPAR,
            "1\tobj-BETA\tB\t49\t500\n2\tobj-BETA\tA\t51\t400",
            t(10),
        )?;
        Ok(())
    };
    let mut level = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    books(&mut level, "0")?;
    let whole = xpar_quantity(&level.work(t(10), &mut Gateway::default())?);

    let mut skewed = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    books(&mut skewed, "2000")?;
    let narrowed = xpar_quantity(&skewed.work(t(10), &mut Gateway::default())?);

    assert!(whole.is_positive(), "the premise failed: nothing was sized");
    // 0.75 is the clock row's stale multiplier in `qip_contracts::degradation`;
    // read from the table and not restated, so a change to the row moves both.
    let expected = whole
        .checked_mul(
            skewed
                .narrowing(t(10))
                .dependency_row_multiplier(Capability::Clock),
        )
        .expect("a product of two small decimals");
    assert!(
        expected < whole,
        "the premise failed: the clock row narrows nothing"
    );
    assert_eq!(narrowed, expected);
    Ok(())
}

/// R12-RISK-4101: a cell whose own clock runs ahead of every venue it measures
/// reads its clock as unavailable and takes no new exposure. The failure this
/// prevents: `observe_clock_lead` clamped a negative lead at zero, so a venue
/// stamping two seconds *behind* the cell's receive instant looked like a
/// level clock and the cell kept sizing against a clock it knew was wrong.
///
/// Mutation: restore `let lead = lead.max(Duration::ZERO);` in
/// `observe_clock_lead` — the clock row reads Fresh and the order assertions
/// fail; change `lead.abs() > limit` to `lead > limit` in `clock_skewed` —
/// the same.
#[test]
fn a_cell_clock_running_ahead_of_every_venue_reads_the_clock_unavailable_and_takes_no_new_exposure()
-> Result<()> {
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    // Both venues stamp two seconds behind the cell's receive instant: the
    // cell's clock is two seconds ahead of every venue it measures.
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\t-2000\n2\tobj-ACME\tA\t101\t400\t-2000",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-BETA\tB\t49\t500\t-2000\n2\tobj-BETA\tA\t51\t400\t-2000",
        t(10),
    )?;
    assert_eq!(
        cell.narrowing(t(10)).observed(Capability::Clock),
        Some(Freshness::Unavailable),
        "every measured venue trailing the cell's clock by past the bound must read the \
         clock unavailable"
    );
    let report = cell.work(t(10), &mut Gateway::default())?;
    assert!(
        report.orders.is_empty(),
        "a cell whose clock runs ahead of every venue sent an order: {:?}",
        report.orders
    );
    let refused = refused_under(&report, GATE_CLOCK_SKEW);
    assert!(
        refused
            .iter()
            .any(|reason| reason.contains("2000 ms behind this cell's clock")),
        "the order was not refused naming the cell's clock running ahead: {:?}",
        report.refusals
    );
    Ok(())
}

#[test]
fn a_cell_reads_its_venue_session_row_from_how_many_venues_are_quarantined() -> Result<()> {
    let down = |name: &str| Gateway {
        down: vec![venue(name)],
        ..Gateway::default()
    };
    let session = |cell: &Cell, at: i64| cell.narrowing(t(at)).observed(Capability::VenueSession);

    let mut some = quarantining_cell(&[XLON, XPAR])?;
    assert_eq!(session(&some, 9), Some(Freshness::Fresh));
    let mut gateway = down(XLON);
    for now in [10, 11, 12] {
        assert!(some.work(t(now), &mut gateway).is_err());
    }
    assert_eq!(session(&some, 13), Some(Freshness::Stale));
    // The cooldown lapses at t(72); the row follows the quarantine back.
    assert_eq!(session(&some, 73), Some(Freshness::Fresh));

    let mut all = quarantining_cell(&[XLON])?;
    let mut gateway = down(XLON);
    for now in [10, 11, 12] {
        assert!(all.work(t(now), &mut gateway).is_err());
    }
    assert_eq!(session(&all, 13), Some(Freshness::Unavailable));
    Ok(())
}

/// R12-OBS-9159: a sequence gap the sequencer gives up on is counted as the
/// messages it lost, so the reflex `dropped-feed-messages-zero` objective has
/// something to be missed by. Sequences 5 and 6 never arrive, so exactly two
/// messages are `dropped`; every message released in order is `delivered`.
///
/// The failure this prevents: the objective's source counted only what was
/// released, so a feed that lost messages read as a feed that lost none.
///
/// Mutation: change the lost-range arithmetic in `Cell::absorb_sequenced` to
/// `missing_to - missing_from` - the count reads one fewer than the two the
/// gap held and the assertion fires. Mutation: delete the `feed_messages` call
/// - the premise assertion on `delivered` fires.
#[test]
fn an_abandoned_sequence_gap_counts_the_messages_it_lost_as_dropped() -> Result<()> {
    use qip_observability::metrics::{Metrics, labels, names};
    use std::sync::Arc;

    let (cell, mut gateway) = three_books()?;
    let metrics = Arc::new(Metrics::new("qip-edge-node"));
    let mut cell = cell.with_metrics(Arc::clone(&metrics));
    let count = |outcome: &str| {
        metrics.snapshot().counter(
            names::EDGE_FEED_MESSAGES,
            &labels([("outcome", outcome), ("cell", CELL), ("region", REGION)]),
        )
    };

    feed(&mut cell, XLON, "7\tobj-ACME\tB\t99\t450", t(11))?;
    assert_eq!(
        count("dropped"),
        0,
        "premise: a gap that might still fill lost nothing yet"
    );

    cell.feed_heartbeat(&venue(XPAR), t(12));
    cell.work(t(12), &mut gateway)?;
    assert!(
        count("delivered") > 0,
        "premise: the books were built from released messages"
    );
    assert_eq!(
        count("dropped"),
        2,
        "the abandoned gap 5..=6 lost two messages and the series did not say so"
    );
    Ok(())
}

/// R12-TICK-2044. Mutation: in `Cell::send`, drop the `Decision::OrderRejected`
/// record (leave only `record_reject`) and the chain holds no entry for the
/// order the venue refused.
///
/// The failure this prevents: a venue that rejected an order was visible only
/// as a health counter and an error that left the pass, so the journal could
/// not tell a venue that refused from one that said nothing, and the burned
/// order id appeared nowhere.
#[test]
fn an_order_the_venue_rejects_is_journaled_as_a_typed_reject_naming_the_order_and_the_venue()
-> Result<()> {
    let mut cell = quarantining_cell(&[XLON, XPAR])?;
    let mut gateway = Gateway {
        down: vec![venue(XLON)],
        ..Gateway::default()
    };
    assert!(
        cell.work(t(10), &mut gateway).is_err(),
        "premise: the venue is down and the pass fails"
    );
    let rejects = journaled(&cell, |decision, _| match decision {
        Decision::OrderRejected {
            order_id,
            venue,
            object,
            reason,
        } => Some((
            order_id.clone(),
            venue.clone(),
            object.clone(),
            reason.clone(),
        )),
        _ => None,
    });
    assert_eq!(rejects.len(), 1, "{rejects:?}");
    assert!(rejects[0].0.ends_with("-1"), "{}", rejects[0].0);
    assert_eq!(rejects[0].1, XLON);
    assert_eq!(rejects[0].2, "obj-ACME");
    assert!(!rejects[0].3.is_empty(), "the gateway's reason is kept");
    // A reject is not a send: no OrderSent exists for the refused order.
    let sent = journaled(&cell, |decision, _| match decision {
        Decision::OrderSent { order_id, .. } => Some(order_id.clone()),
        _ => None,
    });
    assert!(!sent.contains(&rejects[0].0));
    Ok(())
}

#[test]
fn a_book_left_crossed_records_one_microstructure_episode_and_a_book_that_only_passed_through_a_cross_records_none()
-> Result<()> {
    // The failure this prevents: ADR 0207 left `Microstructure` named and
    // never recorded, so a region that saw a venue publish a corrupt book
    // had the discard in its chain and nothing a centre could be told.
    use qip_contracts::regional_episode::EpisodeKind;
    let (mut cell, _gateway) = three_books()?;
    assert!(
        cell.episodes().is_empty(),
        "the premise failed: an episode stands before any fault: {:?}",
        cell.episodes()
    );
    // Crossed between two lines of one frame and uncrossed by the end of it:
    // a venue moving up, not a corrupt book, and not an episode.
    feed(
        &mut cell,
        XPAR,
        "3\tobj-BETA\tB\t51.5\t100\n4\tobj-BETA\tA\t53\t400\n5\tobj-BETA\tA\t51\t0",
        t(14),
    )?;
    assert!(
        cell.episodes().is_empty(),
        "a transient cross was recorded: {:?}",
        cell.episodes()
    );
    // Left crossed at the end of a frame.
    feed(&mut cell, XPAR, "6\tobj-BETA\tB\t54\t100", t(15))?;
    let episodes = cell.episodes();
    assert_eq!(episodes.len(), 1, "{episodes:?}");
    assert_eq!(episodes[0].kind, EpisodeKind::Microstructure);
    assert_eq!(episodes[0].cell, CELL);
    assert_eq!(episodes[0].region, REGION);
    assert_eq!(episodes[0].recorded_at, t(15));
    assert!(
        episodes[0].detail.starts_with("XPAR obj-BETA: ")
            && episodes[0].detail.contains("the book crossed by 1"),
        "{}",
        episodes[0].detail
    );
    Ok(())
}

#[test]
fn a_venue_entering_quarantine_records_one_venue_behaviour_episode_on_entry_and_none_while_it_holds()
-> Result<()> {
    // The failure this prevents: a venue that began rejecting its orders was
    // in the chain as a refusal and in no episode, so a region's lesson
    // about a venue never left the region (R12-REFLEX-6012).
    use qip_contracts::regional_episode::EpisodeKind;
    let mut cell = quarantining_cell(&[XLON, XPAR])?;
    let mut gateway = Gateway {
        down: vec![venue(XLON)],
        ..Gateway::default()
    };
    for now in [10, 11, 12] {
        assert!(cell.work(t(now), &mut gateway).is_err(), "premise");
    }
    assert!(
        cell.episodes().is_empty(),
        "rejections alone recorded an episode: {:?}",
        cell.episodes()
    );
    cell.work(t(13), &mut gateway)?;
    let episodes = cell.episodes();
    assert_eq!(episodes.len(), 1, "{episodes:?}");
    assert_eq!(episodes[0].kind, EpisodeKind::VenueBehaviour);
    assert_eq!(episodes[0].cell, CELL);
    assert!(
        episodes[0].detail.starts_with("XLON left rotation: ")
            && episodes[0].detail.contains("rejected 3 of 3 orders"),
        "{}",
        episodes[0].detail
    );
    // It holds: no repeat on the next pass.
    cell.work(t(14), &mut gateway)?;
    assert_eq!(cell.episodes().len(), 1, "{:?}", cell.episodes());
    Ok(())
}

/// R12-RES-8026: the ingestion row's declaration is what the cell does, read
/// off a driven cell rather than the table. The row is `FreshnessBound::PerBook`,
/// which names two gates and one bound, and each is checked here against the
/// refusal the pass actually makes.
///
/// The failure this prevents had shipped: until 2026-11-30 the row was
/// `PerBook(max_staleness)` and its documentation said a book older than
/// that was refused under `stale_book`. No code did that. A book aged past
/// `max_staleness` with no gap is refused under `silent_feed`, per venue, and
/// its book is not reset; `stale_book` fires only for a book awaiting a
/// snapshot after a sequence gap. The table tests could not see it, because
/// they recompute the row the way `rows_for` does.
///
/// Mutation: restate the row the old way (the silence refused under
/// `stale_book`), or swap the two gates in the declaration, or state a
/// silence bound other than `max_staleness`; each fails here.
#[test]
fn the_ingestion_rows_declared_gates_and_silence_bound_are_the_refusals_a_driven_cell_makes()
-> Result<()> {
    use qip_edge::degradation::FreshnessBound;
    let mut cell = fed_cell(&[(XLON, "obj-ACME")])?;
    let mut gateway = Gateway::default();
    let Some(row) = cell.degradation_envelope().row(Capability::Ingestion) else {
        panic!("the cell has no ingestion row");
    };
    let FreshnessBound::PerBook {
        on_sequence_gap,
        silent_after,
        on_silent_feed,
    } = row.bound
    else {
        panic!("the ingestion row is not a per-book bound: {:?}", row.bound);
    };
    // Premise: two different gates, so a refusal under one cannot satisfy
    // an assertion about the other.
    assert_ne!(on_sequence_gap, on_silent_feed, "premise: two gates");

    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    let report = cell.work(t(10), &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME")],
        "premise: the book trades while it is heard: {:?}",
        report.refusals
    );

    // No gap, and silent for exactly the declared bound: still traded,
    // because the gate is "longer than", and nothing is refused.
    let heard = 10_000;
    let at_bound = at_ms(heard + silent_after.as_millis());
    let report = cell.work(at_bound, &mut gateway)?;
    assert_eq!(
        sent_to(&report),
        vec![(XLON, "obj-ACME")],
        "a feed silent for exactly the row's {} ms was refused: {:?}",
        silent_after.as_millis(),
        report.refusals
    );

    // One millisecond past the declared bound, still with no gap: refused,
    // under the row's silent-feed gate and under nothing else.
    let past_bound = at_ms(heard + silent_after.as_millis() + 1);
    let report = cell.work(past_bound, &mut gateway)?;
    assert!(report.orders.is_empty(), "an aged book still traded");
    let gates: Vec<&str> = report.refusals.iter().map(|(g, _)| g.as_str()).collect();
    assert_eq!(
        gates,
        vec![on_silent_feed],
        "a book aged past the row's bound with no gap was refused under {gates:?}, and the row \
         declares {on_silent_feed:?}"
    );
    assert!(
        resets(&cell).is_empty(),
        "a silence reset a book, which the row says it does not"
    );

    // Heard again, then a sequence gap: sequences 3 to 6 never arrive and
    // 7 is held. Past the sequencer's deadline the book is discarded and
    // refused under the row's sequence-gap gate — not silent, because the
    // feed was heard one second before the pass.
    let gap_at = 20_000;
    feed(&mut cell, XLON, "7\tobj-ACME\tB\t99\t450", at_ms(gap_at))?;
    let report = cell.work(at_ms(gap_at + 1_000), &mut gateway)?;
    assert!(
        !resets(&cell).is_empty(),
        "premise: the abandoned gap discarded the book"
    );
    assert!(
        report.orders.is_empty(),
        "a book awaiting a snapshot traded"
    );
    let gates: Vec<&str> = report.refusals.iter().map(|(g, _)| g.as_str()).collect();
    assert_eq!(
        gates,
        vec![on_sequence_gap],
        "a book awaiting a snapshot after a gap was refused under {gates:?}, and the row \
         declares {on_sequence_gap:?}"
    );
    assert!(
        1_000 <= silent_after.as_millis(),
        "premise: the gap pass falls inside the silence bound, so silence cannot explain it"
    );
    Ok(())
}

/// A gateway with a cancel path that fills the first order it is sent at
/// `filling` in full and rests every order after it, so a cell can hold a
/// position and a resting order at one venue at once.
#[derive(Debug, Default)]
struct FillsFirstThenRests {
    filling: Option<VenueId>,
    filled_one: bool,
    resting: std::collections::BTreeMap<String, (VenueId, Decimal)>,
    placed: Vec<(String, VenueId, BookSide, Decimal)>,
    cancels: Vec<(String, VenueId)>,
    pending: Vec<ExecutionReport>,
    /// A venue that refuses every order from now on; orders it already holds
    /// still rest and still cancel.
    down: Option<VenueId>,
}

impl Placer for FillsFirstThenRests {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        side: BookSide,
        quantity: Decimal,
        price: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        self.placed
            .push((order_id.to_string(), venue.clone(), side, quantity));
        if self.down.as_ref() == Some(venue) {
            return Err(Error::unavailable(format!(
                "{} is not accepting orders",
                venue.as_str()
            )));
        }
        if !self.filled_one && self.filling.as_ref() == Some(venue) {
            self.filled_one = true;
            self.pending.push(ExecutionReport {
                order_id: order_id.to_string(),
                venue: venue.clone(),
                quantity,
                price,
                at,
            });
        } else {
            self.resting
                .insert(order_id.to_string(), (venue.clone(), quantity));
        }
        Ok(())
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        std::mem::take(&mut self.pending)
    }

    fn can_cancel(&self) -> bool {
        true
    }

    fn cancel(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        venue: &VenueId,
        _at: Timestamp,
    ) -> Result<Decimal> {
        self.cancels.push((order_id.to_string(), venue.clone()));
        self.resting
            .remove(order_id)
            .map(|(_, quantity)| quantity)
            .ok_or_else(|| Error::not_found(format!("{order_id} does not rest here")))
    }
}

impl FillsFirstThenRests {
    fn resting_at(&self, name: &str) -> usize {
        self.resting
            .values()
            .filter(|(at, _)| at.as_str() == name)
            .count()
    }
}

/// The actions a cell visibly took, read off the cell, the gateway and the
/// chain — never off the envelope — in the envelope's own vocabulary, so a
/// test can compare them with a row's declaration.
fn actions_taken(cell: &Cell, withdrew: bool) -> BTreeSet<qip_edge::degradation::Action> {
    use qip_edge::degradation::Action;
    let mut taken = BTreeSet::new();
    if cell.is_halted() {
        taken.insert(Action::Halt);
    }
    if withdrew {
        taken.insert(Action::WithdrawResting);
    }
    if !hedges(cell).is_empty() {
        taken.insert(Action::HedgeBlindPosition);
    }
    taken
}

/// R12-RES-8026, round 9: a feed going silent with a position filled and an
/// order resting at its venue does exactly what the envelope declares. The
/// Ingestion row's refusals, and the Feed row's actions: withdraw what rests
/// there and, under the default playbook, offset the position at a venue
/// still heard. Nothing else, and no halt.
///
/// The round-8 test drove a gateway that never fills, so a position, a
/// hedge or a withdrawal could never appear in it, and a row could leave
/// them out and pass. This one holds both a position and a resting order
/// before the silence, as a premise.
///
/// Mutations: disable the stranded-venue withdrawal; disable the hedge;
/// drop either action from the Feed row in `declared_actions`; each fails
/// here.
#[test]
fn a_silent_feed_with_a_position_and_a_resting_order_does_exactly_what_its_rows_declare()
-> Result<()> {
    use qip_edge::degradation::{Action, FreshnessBound};
    let mut cell = fed_cell_under(&[(XLON, "obj-ACME")], FeedLossPlaybook::Hedge)?;
    cell.track(VenueState::aggregated(
        object("obj-ACME"),
        venue(XPAR),
        VenueStatus::Open,
    ));
    let feed_row = *cell
        .degradation_envelope()
        .row(Capability::Feed)
        .expect("a feed row");
    let Some(FreshnessBound::PerBook { on_silent_feed, .. }) = cell
        .degradation_envelope()
        .row(Capability::Ingestion)
        .map(|row| row.bound)
    else {
        panic!("the ingestion row is not a per-book bound");
    };
    let declared: BTreeSet<Action> = feed_row.actions.iter().copied().collect();
    assert!(
        !declared.is_empty(),
        "premise: the feed row declares an action"
    );

    let mut gateway = FillsFirstThenRests {
        filling: Some(venue(XLON)),
        ..FillsFirstThenRests::default()
    };
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99.5\t500\n2\tobj-ACME\tA\t100.5\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    cell.work(t(10), &mut gateway)?;
    cell.work(t(11), &mut gateway)?;

    // Premise: a position is held and an order rests, both at XLON, and the
    // cell has taken no action yet.
    let held = cell.position(&venue(XLON), &object("obj-ACME"));
    assert!(held.is_positive(), "premise: no position at XLON");
    assert!(
        gateway.resting_at(XLON) >= 1,
        "premise: no order rests at XLON: {:?}",
        gateway.placed
    );
    assert!(
        actions_taken(&cell, !gateway.cancels.is_empty()).is_empty(),
        "premise: an action before the silence"
    );
    let placed_at_xlon = gateway
        .placed
        .iter()
        .filter(|(_, at, ..)| at.as_str() == XLON)
        .count();

    // XLON falls silent; XPAR is still heard.
    cell.feed_heartbeat(&venue(XPAR), t(16));
    let report = cell.work(t(16), &mut gateway)?;

    // Refusals: only the ingestion row's silent-feed gate, if any — an order
    // with another venue to go to is routed there and refuses nothing.
    let refused: Vec<&str> = report.refusals.iter().map(|(g, _)| g.as_str()).collect();
    assert!(
        refused.iter().all(|gate| *gate == on_silent_feed),
        "the silence was refused under gates no row declares: {refused:?}"
    );
    // Withdrawal: every order resting at XLON received a cancel, journaled
    // as a venue withdrawal, and none rests there now.
    let withdrew = !gateway.cancels.is_empty()
        && gateway.cancels.iter().all(|(_, at)| at.as_str() == XLON)
        && gateway.resting_at(XLON) == 0
        && venue_withdrawals(&cell).len() == gateway.cancels.len();
    // Hedge: the position is offset in full at the venue still heard.
    if declared.contains(&Action::HedgeBlindPosition) {
        assert_eq!(
            hedges(&cell),
            vec![(XPAR.to_string(), "obj-ACME".to_string(), held.to_string())],
            "the blind position was not offset once, in full, at XPAR"
        );
    }
    assert_eq!(
        actions_taken(&cell, withdrew),
        declared,
        "the silence made the cell act differently from what the feed row declares \
         (cancels {:?}, still resting at XLON {}, hedges {:?})",
        gateway.cancels,
        gateway.resting_at(XLON),
        hedges(&cell)
    );
    assert_eq!(
        gateway
            .placed
            .iter()
            .filter(|(_, at, ..)| at.as_str() == XLON)
            .count(),
        placed_at_xlon,
        "an order reached the silent venue"
    );
    Ok(())
}

/// R12-RES-8026: a venue skewed past `max_clock_skew` while an order rests
/// there does exactly what the Clock row declares — withdraws what rests at
/// that venue, leaves the level venue's orders alone, and halts nothing.
///
/// The skew test above holds no resting order, so a Clock row could declare
/// `WithdrawResting` and the cell never do it, or the reverse, and pass.
///
/// Mutations: drop `WithdrawResting` from the Clock row in
/// `declared_actions`; make `venue_withheld` return `None` for a skewed
/// venue; each fails here.
#[test]
fn a_skewed_venue_holding_a_resting_order_has_it_withdrawn_as_its_clock_row_declares() -> Result<()>
{
    use qip_edge::degradation::Action;
    let mut cell = fed_cell(&[(XLON, "obj-ACME"), (XPAR, "obj-BETA")])?;
    let declared: BTreeSet<Action> = cell
        .degradation_envelope()
        .row(Capability::Clock)
        .expect("a clock row")
        .actions
        .iter()
        .copied()
        .collect();
    assert!(
        !declared.is_empty(),
        "premise: the clock row declares an action"
    );
    let mut gateway = FillsFirstThenRests::default();
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(10),
    )?;
    feed(
        &mut cell,
        XPAR,
        "1\tobj-BETA\tB\t49\t500\n2\tobj-BETA\tA\t51\t400",
        t(10),
    )?;
    cell.work(t(10), &mut gateway)?;
    assert!(
        gateway.resting_at(XLON) >= 1 && gateway.resting_at(XPAR) >= 1,
        "premise: an order rests at each venue: {:?}",
        gateway.placed
    );
    assert!(
        gateway.cancels.is_empty() && !cell.is_halted(),
        "premise: the cell has acted before the skew"
    );
    let at_xpar = gateway.resting_at(XPAR);

    // XLON now leads by two seconds, past the 500 ms tolerated.
    feed(&mut cell, XLON, "3\tobj-ACME\tB\t99\t510\t2000", t(11))?;
    cell.feed_heartbeat(&venue(XPAR), t(11));
    cell.work(t(11), &mut gateway)?;

    assert_eq!(
        clock_skews(&cell),
        vec![("XLON".to_string(), true)],
        "premise: the venue was found skewed"
    );
    let withdrew = !gateway.cancels.is_empty()
        && gateway.cancels.iter().all(|(_, at)| at.as_str() == XLON)
        && gateway.resting_at(XLON) == 0;
    assert!(
        gateway.resting_at(XPAR) >= at_xpar
            && gateway.cancels.iter().all(|(_, at)| at.as_str() == XLON),
        "the level venue lost an order to another venue's skew"
    );
    assert_eq!(
        actions_taken(&cell, withdrew),
        declared,
        "the skew made the cell act differently from what the clock row declares \
         (cancels {:?}, still resting at XLON {})",
        gateway.cancels,
        gateway.resting_at(XLON)
    );
    Ok(())
}

/// R12-RES-8026: a quarantined venue holding a resting order has it
/// withdrawn as the VenueSession row declares, and the other venue's order
/// is left alone.
///
/// Mutations: drop `WithdrawResting` from the VenueSession row in
/// `declared_actions`; make `venue_withheld` ignore quarantine; each fails
/// here.
#[test]
fn a_quarantined_venue_holding_a_resting_order_has_it_withdrawn_as_its_session_row_declares()
-> Result<()> {
    use qip_edge::degradation::Action;
    let mut cell = quarantining_cell(&[XLON, XPAR])?;
    let declared: BTreeSet<Action> = cell
        .degradation_envelope()
        .row(Capability::VenueSession)
        .expect("a venue-session row")
        .actions
        .iter()
        .copied()
        .collect();
    assert!(
        !declared.is_empty(),
        "premise: the venue-session row declares an action"
    );
    let mut gateway = FillsFirstThenRests::default();
    cell.work(t(10), &mut gateway)?;
    assert!(
        gateway.resting_at(XLON) >= 1,
        "premise: an order rests at XLON: {:?}",
        gateway.placed
    );
    assert!(
        gateway.cancels.is_empty() && quarantine_entries(&cell).is_empty(),
        "premise: nothing withdrawn or quarantined yet"
    );

    // XLON now refuses every order: three rejections quarantine it.
    gateway.down = Some(venue(XLON));
    // The first accepted order counts as a sample, so two rejections of
    // three are the half the policy quarantines at.
    for now in [11, 12] {
        assert!(
            cell.work(t(now), &mut gateway).is_err(),
            "premise: a pass sending to a venue that is down did not fail"
        );
    }
    cell.work(t(13), &mut gateway)?;
    assert_eq!(
        quarantine_entries(&cell).len(),
        1,
        "premise: XLON was quarantined"
    );
    let withdrew = !gateway.cancels.is_empty()
        && gateway.cancels.iter().all(|(_, at)| at.as_str() == XLON)
        && gateway.resting_at(XLON) == 0;
    assert_eq!(
        actions_taken(&cell, withdrew),
        declared,
        "the quarantine made the cell act differently from what the venue-session row \
         declares (cancels {:?}, still resting at XLON {})",
        gateway.cancels,
        gateway.resting_at(XLON)
    );
    Ok(())
}

/// R12-RES-8026, round 9: a cell whose drop-copy channel is lost halts when
/// it confirms a fill, which is the drop-copy row's declared action. The
/// row's bound is `FreshnessBound::Agreement`, and the first half of this
/// test is what that bound says: the code enforces no age, so a silent
/// channel with nothing filled halts nothing, however long it lasts.
///
/// Mutations: stop a reconciliation break tripping the kill switch; drop
/// `Halt` from the drop-copy row; each fails here.
#[test]
fn a_cell_whose_drop_copy_channel_is_lost_halts_on_its_first_confirmed_fill_as_its_row_declares()
-> Result<()> {
    use qip_edge::degradation::{Action, FreshnessBound};
    let mut config = CellConfig::new(CELL, REGION)
        .with_venue(venue(XLON))
        .with_venue(venue(XPAR))
        .with_drop_copy_reconciliation();
    config.feed_loss_playbook = FeedLossPlaybook::Hedge;
    let mut cell = fed_cell_from(config, &[(XLON, "obj-ACME")])?;
    let row = *cell
        .degradation_envelope()
        .row(Capability::DropCopy)
        .expect("a drop-copy row");
    assert_eq!(row.bound, FreshnessBound::Agreement);
    let declared: BTreeSet<Action> = row.actions.iter().copied().collect();

    // The channel is lost from the start: nothing is ever observed on it.
    // With nothing filled, reconciling reads no disagreement, at any age.
    for second in [10, 100, 1_000] {
        assert!(cell.reconcile(t(second)).is_empty());
    }
    assert!(
        actions_taken(&cell, false).is_empty(),
        "a silent drop copy with nothing filled acted, though the row states no age bound"
    );

    // A fill the cell confirms on its own channel and the venue's copy never
    // reports: the next reconcile finds it and the cell halts.
    let mut gateway = FillingAt {
        filling: vec![venue(XLON)],
        ..FillingAt::default()
    };
    feed(
        &mut cell,
        XLON,
        "1\tobj-ACME\tB\t99\t500\n2\tobj-ACME\tA\t101\t400",
        t(1_000),
    )?;
    cell.work(t(1_000), &mut gateway)?;
    cell.work(t(1_001), &mut gateway)?;
    assert!(
        cell.position(&venue(XLON), &object("obj-ACME"))
            .is_positive(),
        "premise: the cell confirmed a fill"
    );
    assert!(!cell.is_halted(), "premise: not halted before reconciling");
    let breaks = cell.reconcile(t(1_001));
    assert!(!breaks.is_empty(), "the lost channel produced no break");
    assert_eq!(
        actions_taken(&cell, false),
        declared,
        "a lost drop copy made the cell act differently from what its row declares: {breaks:?}"
    );
    Ok(())
}

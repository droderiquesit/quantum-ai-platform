//! R12-EXEC-1067 (ADR 0136): each venue-instrument book has one owning cell,
//! so two cells can never rest orders that meet.
//!
//! Every refusal below is shown beside the same pass with the cell unarmed or
//! the book assigned to it, so a refusal is the ownership gate and not a
//! fixture that refuses everything.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::capital::CapitalEnvelope;
use qip_contracts::message::{BookSide, MarketMessage, MessageBody};
use qip_contracts::policy::{
    BeliefPriors, BookAssignment, BookKey, BookOwnership, CausalDigest, EpisodicDigest,
    PolicyPayload, Slot,
};
use qip_contracts::signal::{SignalKind, StrategyId};
use qip_contracts::venue::{Origin, VenueId, VenueStatus};
use qip_core::error::Result;
use qip_core::{Decimal, Duration, ObjectId, Timestamp};
use qip_edge::cell::{
    Cell, CellConfig, ExecutionReport, GATE_BOOK_OWNERSHIP, Placer, PricingPolicy,
};
use qip_edge::envelope::{VerifiedEnvelope, sign_payload};
use qip_edge::journal::Decision;
use qip_edge::policy::VerifiedPolicy;
use qip_feature_dag::engine::FeatureEngine;
use qip_feature_dag::state::MarketState;
use qip_orderbook::venue::VenueState;
use qip_strategy::catalogue::FeatureCatalogue;
use qip_strategy::compile::{CompiledStrategy, StrategyCompiler};
use qip_strategy::ir::{Expr, Rule, StrategySpec};
use qip_strategy::program::Program;
use std::collections::{BTreeMap, BTreeSet};

const REGION: &str = "europe-west2";
const VENUE: &str = "XLON";
const ALPHA: &str = "alpha";
const ENVELOPE_KEY: &[u8] = b"a-cell-envelope-key-for-book-tests";
const POLICY_KEY: &[u8] = b"a-cell-policy-key-for-book-tests";

fn t(secs: i64) -> Timestamp {
    Timestamp::from_secs(1_760_000_000 + secs)
}

fn d(literal: &str) -> Decimal {
    Decimal::parse(literal).expect("a decimal literal")
}

fn venue() -> VenueId {
    VenueId::new(VENUE)
}

fn acme() -> ObjectId {
    ObjectId::from_string("obj-ACME")
}

fn acme_book() -> BookKey {
    BookKey::new(venue(), acme())
}

fn quote(cell: &mut Cell, bid: &str, ask: &str, size: &str) -> Result<()> {
    let mut state = VenueState::aggregated(acme(), venue(), VenueStatus::Open);
    for (index, (side, price)) in [(BookSide::Bid, bid), (BookSide::Ask, ask)]
        .into_iter()
        .enumerate()
    {
        let when = t(index as i64);
        state.apply(&MarketMessage::new(
            acme(),
            Origin::new(venue(), "feed-a", 0, index as u64),
            MessageBody::LevelSet {
                side,
                price: d(price),
                quantity: d(size),
                order_count: None,
            },
            when,
            when,
        ))?;
    }
    cell.track(state);
    Ok(())
}

fn firing(kind: SignalKind, size: &str) -> Result<(CompiledStrategy, Program)> {
    firing_as(ALPHA, kind, size)
}

fn firing_as(strategy: &str, kind: SignalKind, size: &str) -> Result<(CompiledStrategy, Program)> {
    let mut compiler = StrategyCompiler::new(FeatureCatalogue::new());
    let spec = StrategySpec::new(StrategyId::new(strategy), acme(), Duration::from_secs(30))
        .with_rule(Rule::new(
            "always",
            kind,
            Expr::Flag(true),
            Expr::Exact(d(size)),
            Expr::Statistic(0.5),
            10,
        ));
    let compiled = compiler.compile(&spec)?;
    Ok((compiled, compiler.into_program()))
}

fn grant(cell: &str) -> Result<VerifiedEnvelope> {
    grant_for(cell, ALPHA)
}

fn grant_for(cell: &str, strategy: &str) -> Result<VerifiedEnvelope> {
    let unsigned = CapitalEnvelope::new(
        StrategyId::new(strategy),
        cell,
        d("1000000"),
        d("100000"),
        d("50000"),
        vec![venue()],
        t(0),
        t(3600),
        "alice@example.com",
        "",
    )?;
    let signature = sign_payload(ENVELOPE_KEY, &unsigned.signing_payload());
    VerifiedEnvelope::verify(unsigned.signed(signature), ENVELOPE_KEY, cell, t(1))
}

/// Fresh sizing slots, and the `books` slot when `books` is given, produced
/// at `issued_at`.
fn policy(
    cell: &str,
    issued_at: Timestamp,
    books: Option<BookOwnership>,
) -> Result<VerifiedPolicy> {
    let mut payload = PolicyPayload::unproduced(1, cell, issued_at);
    payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::new(),
        },
        issued_at,
    );
    payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: Vec::new(),
        },
        issued_at,
    );
    payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "d".to_string(),
            episodes: 0,
        },
        issued_at,
    );
    if let Some(books) = books {
        payload.books = Slot::produced(books, issued_at);
    }
    VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, cell, issued_at)
}

/// A cell holding ACME, deployed with a rule that fires `kind` at `size`
/// every pass, under `books` as its policy states them.
fn cell_with(
    name: &str,
    required: bool,
    kind: SignalKind,
    books: Option<BookOwnership>,
    policy_at: Timestamp,
) -> Result<Cell> {
    let mut config = CellConfig::new(name, REGION).with_venue(venue());
    if required {
        config = config.with_book_ownership_required();
    }
    let features = FeatureEngine::new(MarketState::default(), Duration::from_secs(5));
    let mut cell = Cell::new(config, features)?;
    cell.apply_policy(policy(name, policy_at, books)?, policy_at)?;
    quote(&mut cell, "99", "101", "1000")?;
    let (compiled, program) = firing(kind, "10")?;
    cell.deploy_with_pricing(compiled, program, grant(name)?, PricingPolicy::Marketable)?;
    Ok(cell)
}

#[derive(Debug, Default)]
struct FillingVenue {
    placed: usize,
    reports: Vec<ExecutionReport>,
}

impl Placer for FillingVenue {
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
        price: Decimal,
        at: Timestamp,
    ) -> Result<()> {
        self.placed += 1;
        self.reports.push(ExecutionReport {
            order_id: order_id.to_string(),
            venue: venue.clone(),
            quantity,
            price,
            at,
        });
        Ok(())
    }

    fn execution_reports(&mut self) -> Vec<ExecutionReport> {
        std::mem::take(&mut self.reports)
    }
}

fn journaled(cell: &Cell, gate: &str) -> bool {
    cell.journal()
        .entries()
        .iter()
        .any(|entry| matches!(&entry.decision, Decision::Refused { gate: g, .. } if g == gate))
}

/// One pass at `t(10)`, returning how many orders went out.
fn pass(cell: &mut Cell) -> usize {
    let mut gateway = FillingVenue::default();
    let _ = cell.work(t(10), &mut gateway);
    gateway.placed
}

fn owning(books: &[BookKey]) -> BookOwnership {
    BookOwnership {
        books: books.iter().cloned().collect(),
    }
}

#[test]
fn two_cells_cannot_rest_opposing_orders_on_one_book() {
    // The cross-cell wash pattern: london buys ACME at XLON while newyork
    // sells it at the same venue. Premise first: unarmed, both go out, so
    // the pattern is real and a refusal below is the gate.
    let mut buyer = cell_with("london-1", false, SignalKind::Enter, None, t(5)).unwrap();
    let mut seller = cell_with("newyork-1", false, SignalKind::Exit, None, t(5)).unwrap();
    assert_eq!(pass(&mut buyer), 1, "premise: the buy goes out unarmed");
    assert_eq!(
        pass(&mut seller),
        1,
        "premise: the opposing order goes out unarmed"
    );

    // The centre assigns the book to london alone; each cell's payload
    // carries only its own books.
    let assignment = BookAssignment::new(BTreeMap::from([
        ("london-1".to_string(), BTreeSet::from([acme_book()])),
        ("newyork-1".to_string(), BTreeSet::new()),
    ]))
    .unwrap();
    let mut buyer = cell_with(
        "london-1",
        true,
        SignalKind::Enter,
        Some(assignment.ownership_of("london-1")),
        t(5),
    )
    .unwrap();
    let mut seller = cell_with(
        "newyork-1",
        true,
        SignalKind::Exit,
        Some(assignment.ownership_of("newyork-1")),
        t(5),
    )
    .unwrap();
    assert_eq!(pass(&mut buyer), 1, "the owner trades its book");
    assert_eq!(
        pass(&mut seller),
        0,
        "a cell that does not own the book sent an order"
    );
    assert!(journaled(&seller, GATE_BOOK_OWNERSHIP));
    assert!(!journaled(&buyer, GATE_BOOK_OWNERSHIP));
}

#[test]
fn a_cell_with_no_fresh_books_slot_may_not_open_a_position() {
    // Unproduced: nothing was ever assigned, so the armed cell sends nothing.
    let mut cell = cell_with("london-1", true, SignalKind::Enter, None, t(5)).unwrap();
    assert_eq!(pass(&mut cell), 0);
    assert!(journaled(&cell, GATE_BOOK_OWNERSHIP));

    // Premise: the same cell with the slot fresh and naming the book sends.
    let mut cell = cell_with(
        "london-1",
        true,
        SignalKind::Enter,
        Some(owning(&[acme_book()])),
        t(5),
    )
    .unwrap();
    assert_eq!(pass(&mut cell), 1);

    // Stale: the slot named the book once, and its time to live has passed
    // by the pass, so the cell is back to reducing only. (TTL is 300 s.)
    let mut cell = cell_with(
        "london-1",
        true,
        SignalKind::Enter,
        Some(owning(&[acme_book()])),
        t(5),
    )
    .unwrap();
    let mut gateway = FillingVenue::default();
    let _ = cell.work(t(5 + 301 + 3_000), &mut gateway);
    assert_eq!(
        gateway.placed, 0,
        "a stale slot let the cell open a position"
    );
}

#[test]
fn the_centre_refuses_to_assign_one_book_to_two_cells() {
    let refused = BookAssignment::new(BTreeMap::from([
        ("london-1".to_string(), BTreeSet::from([acme_book()])),
        ("newyork-1".to_string(), BTreeSet::from([acme_book()])),
    ]))
    .expect_err("one book with two owners was accepted");
    let message = refused.message().to_string();
    assert!(
        message.contains("london-1") && message.contains("newyork-1"),
        "{message}"
    );
    // Premise: disjoint books are fine, even for one instrument at two venues.
    let other = BookKey::new(VenueId::new("XNYS"), acme());
    let ok = BookAssignment::new(BTreeMap::from([
        ("london-1".to_string(), BTreeSet::from([acme_book()])),
        ("newyork-1".to_string(), BTreeSet::from([other.clone()])),
    ]))
    .unwrap();
    assert_eq!(ok.owner_of(&other), Some("newyork-1"));
}

#[test]
fn a_cell_that_loses_its_slot_may_only_reduce_what_it_holds() {
    // Under a fresh slot the cell buys ten and the venue fills it.
    let mut cell = cell_with(
        "london-1",
        true,
        SignalKind::Enter,
        Some(owning(&[acme_book()])),
        t(5),
    )
    .unwrap();
    assert_eq!(pass(&mut cell), 1, "premise: the owner opens its position");
    let held = cell.position(&venue(), &acme());
    assert_eq!(held, d("10"), "premise: the cell holds the ten it bought");

    // The next payload names no book (the centre reassigned it). A second
    // buy is refused; a sale of what it holds is not.
    cell.apply_policy(
        policy("london-1", t(20), None)
            .map(|_| ())
            .and_then(|()| {
                let mut payload = PolicyPayload::unproduced(2, "london-1", t(20));
                payload.belief_priors = Slot::produced(
                    BeliefPriors {
                        priors: BTreeMap::new(),
                    },
                    t(20),
                );
                payload.causal_digest = Slot::produced(
                    CausalDigest {
                        active_edges: Vec::new(),
                    },
                    t(20),
                );
                payload.episodic_digest = Slot::produced(
                    EpisodicDigest {
                        digest: "d".to_string(),
                        episodes: 0,
                    },
                    t(20),
                );
                VerifiedPolicy::verify(payload.signed(POLICY_KEY)?, POLICY_KEY, "london-1", t(20))
            })
            .unwrap(),
        t(20),
    )
    .unwrap();
    let (more, program) = firing_as("beta", SignalKind::Enter, "10").unwrap();
    cell.deploy_with_pricing(
        more,
        program,
        grant_for("london-1", "beta").unwrap(),
        PricingPolicy::Marketable,
    )
    .unwrap();
    let (exit, program) = firing_as("gamma", SignalKind::Exit, "10").unwrap();
    cell.deploy_with_pricing(
        exit,
        program,
        grant_for("london-1", "gamma").unwrap(),
        PricingPolicy::Marketable,
    )
    .unwrap();
    let mut gateway = FillingVenue::default();
    let _ = cell.work(t(30), &mut gateway);
    assert_eq!(
        gateway.placed, 1,
        "exactly the reducing sale goes out: the buy is refused, the sale of the held ten is not"
    );
    assert!(journaled(&cell, GATE_BOOK_OWNERSHIP));
    assert_eq!(
        cell.position(&venue(), &acme()),
        Decimal::ZERO,
        "the sale reduced the position"
    );
}

/// A venue that takes every order and fills none: what it is sent rests, and
/// it can take an order back.
#[derive(Debug, Default)]
struct RestingVenue {
    open: BTreeMap<String, Decimal>,
    cancelled: Vec<String>,
}

impl Placer for RestingVenue {
    fn is_simulated(&self) -> bool {
        true
    }

    fn place(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _side: BookSide,
        quantity: Decimal,
        _price: Decimal,
        _at: Timestamp,
    ) -> Result<()> {
        self.open.insert(order_id.to_string(), quantity);
        Ok(())
    }

    fn can_cancel(&self) -> bool {
        true
    }

    fn cancel(
        &mut self,
        order_id: &str,
        _object_id: &ObjectId,
        _venue: &VenueId,
        _at: Timestamp,
    ) -> Result<Decimal> {
        let remaining = self
            .open
            .remove(order_id)
            .expect("the venue holds the order");
        self.cancelled.push(order_id.to_string());
        Ok(remaining)
    }
}

/// A second payload for `london-1`, sequence 2, stating `books` when given.
fn next_policy(at: Timestamp, books: Option<BookOwnership>) -> VerifiedPolicy {
    let mut payload = PolicyPayload::unproduced(2, "london-1", at);
    payload.belief_priors = Slot::produced(
        BeliefPriors {
            priors: BTreeMap::new(),
        },
        at,
    );
    payload.causal_digest = Slot::produced(
        CausalDigest {
            active_edges: Vec::new(),
        },
        at,
    );
    payload.episodic_digest = Slot::produced(
        EpisodicDigest {
            digest: "d".to_string(),
            episodes: 0,
        },
        at,
    );
    if let Some(books) = books {
        payload.books = Slot::produced(books, at);
    }
    VerifiedPolicy::verify(
        payload.signed(POLICY_KEY).unwrap(),
        POLICY_KEY,
        "london-1",
        at,
    )
    .unwrap()
}

#[test]
fn resting_orders_on_a_book_the_next_payload_removes_are_withdrawn_and_silence_withdraws_nothing() {
    let rest = |cell: &mut Cell| {
        let mut venue = RestingVenue::default();
        let _ = cell.work(t(10), &mut venue);
        assert_eq!(venue.open.len(), 1, "premise: the owner's order rests");
        venue
    };
    let other = BookKey::new(VenueId::new("XNYS"), acme());
    let owning_acme = || Some(owning(&[acme_book()]));

    // The next payload names a different book: ACME at XLON is lost.
    let mut cell = cell_with("london-1", true, SignalKind::Enter, owning_acme(), t(5)).unwrap();
    let mut venue = rest(&mut cell);
    cell.apply_policy(next_policy(t(20), Some(owning(&[other]))), t(20))
        .unwrap();
    let withdrawn = cell.withdraw_expired(&mut venue, t(21));
    assert_eq!(
        withdrawn.len(),
        1,
        "the order on the lost book was not withdrawn"
    );
    assert_eq!(venue.cancelled, withdrawn);
    assert!(venue.open.is_empty());

    // The next payload states no books at all: nothing was reassigned, so a
    // cell the centre has gone quiet on keeps what it rests (ADR 0008).
    let mut cell = cell_with("london-1", true, SignalKind::Enter, owning_acme(), t(5)).unwrap();
    let mut venue = rest(&mut cell);
    cell.apply_policy(next_policy(t(20), None), t(20)).unwrap();
    assert!(cell.withdraw_expired(&mut venue, t(21)).is_empty());
    assert_eq!(
        venue.open.len(),
        1,
        "silence withdrew an order the centre never took away"
    );

    // The next payload still names the book: also nothing.
    let mut cell = cell_with("london-1", true, SignalKind::Enter, owning_acme(), t(5)).unwrap();
    let mut venue = rest(&mut cell);
    cell.apply_policy(next_policy(t(20), owning_acme()), t(20))
        .unwrap();
    assert!(cell.withdraw_expired(&mut venue, t(21)).is_empty());
}

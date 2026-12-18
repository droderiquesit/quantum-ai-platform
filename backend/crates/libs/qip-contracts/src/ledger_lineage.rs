//! The lineage from a booked balance change back to the intent that caused it,
//! and forward again (R12-LEDGER-5014, v11.6 §15).
//!
//! A ledger event states where it came from in its [`SourceEvent`]: the cell,
//! the journal sequence and digest of the entry it was booked from, and the
//! order. The cell's journal holds the rest: `SignalRaised` (the intent),
//! `ChainOpened` (which signals an order answered), `OrderSent`, `Filled` and
//! `Settled`. This module joins them. It is a pure function over the two
//! records, so the walk a reader performs after the fact is the one this test
//! suite runs, and nothing here reaches into a store.
//!
//! **Refuse rather than guess.** A hop that cannot be resolved is an error
//! naming the hop and what was looked for, never a shorter lineage. A fill
//! whose journal digest differs from the one the ledger booked is refused:
//! two records that disagree about one fact are not a lineage. A chain that
//! was never opened (a cell not told its session, or an entry sealed before
//! `ChainOpened` existed) has no recoverable intent, and says so.
//!
//! The join keys are the ones the records already carry — the order id and the
//! journal sequences — so no wire shape moves. In particular dropping
//! `order_id` from [`SourceEvent`] breaks the walk at the first hop it needs
//! it, which `walk_back`'s tests assert.

use crate::ledger::{LedgerEvent, SettlementState};
use crate::reflex::{Decision, JournalEntry};
use qip_core::error::{Error, Result};
use std::collections::BTreeSet;

/// Every hop from a ledger event back to the signals that began its chain.
#[derive(Clone, Debug, PartialEq)]
pub struct Lineage<'a> {
    /// The entry the ledger event says it was booked from.
    pub booked_from: &'a JournalEntry,
    /// The `SignalRaised` entries the order answered, in the order
    /// `ChainOpened` names them: the originating intents.
    pub intents: Vec<&'a JournalEntry>,
    pub chain: &'a JournalEntry,
    pub order: &'a JournalEntry,
    /// The `Filled` entries behind the event: the one it was booked from, or
    /// the fills a settlement closed.
    pub fills: Vec<&'a JournalEntry>,
    /// The venue's `Settled` record for the order, when one exists.
    pub settlement: Option<&'a JournalEntry>,
}

fn at<'a>(journal: &'a [JournalEntry], sequence: u64) -> Option<&'a JournalEntry> {
    journal.iter().find(|entry| entry.sequence == sequence)
}

fn only<'a>(
    journal: &'a [JournalEntry],
    order_id: &str,
    wanted: &str,
    pick: impl Fn(&Decision) -> bool,
) -> Result<&'a JournalEntry> {
    let mut found = journal
        .iter()
        .filter(|entry| pick(&entry.decision) && entry.decision.order_id() == Some(order_id));
    match (found.next(), found.next()) {
        (Some(entry), None) => Ok(entry),
        (None, _) => Err(Error::invalid(format!(
            "the journal holds no {wanted} entry for order {order_id}, so the lineage cannot \
             be walked past it"
        ))),
        (Some(_), Some(_)) => Err(Error::invalid(format!(
            "the journal holds more than one {wanted} entry for order {order_id}; a lineage \
             through an ambiguous hop is a guess"
        ))),
    }
}

/// Walk from `event` to the intents behind it.
pub fn walk_back<'a>(event: &LedgerEvent, journal: &'a [JournalEntry]) -> Result<Lineage<'a>> {
    let source = event.source();
    if source.order_id.is_empty() {
        return Err(Error::invalid(
            "the ledger event names no order, so it cannot be walked back to its intent",
        ));
    }
    let booked_from = at(journal, source.journal_sequence).ok_or_else(|| {
        Error::invalid(format!(
            "the ledger event was booked from journal sequence {} of {} and the journal holds \
             no such entry",
            source.journal_sequence, source.cell
        ))
    })?;
    if booked_from.digest != source.journal_digest {
        return Err(Error::denied(format!(
            "journal sequence {} digests to {} and the ledger booked {}: the two records \
             disagree about one fact, so neither is walked",
            source.journal_sequence, booked_from.digest, source.journal_digest
        )));
    }
    if booked_from.decision.order_id() != Some(source.order_id.as_str()) {
        return Err(Error::denied(format!(
            "journal sequence {} is for order {:?} and the ledger event names order {}",
            source.journal_sequence,
            booked_from.decision.order_id(),
            source.order_id
        )));
    }

    let order = only(journal, &source.order_id, "order_sent", |decision| {
        matches!(decision, Decision::OrderSent { .. })
    })?;
    let chain = only(journal, &source.order_id, "chain_opened", |decision| {
        matches!(decision, Decision::ChainOpened { .. })
    })?;
    let fills = match (&booked_from.decision, event.settlement_state()) {
        (Decision::Filled { .. }, _) => vec![booked_from],
        (Decision::Settled { .. }, SettlementState::Settled { fills, .. }) => fills
            .iter()
            .map(|sequence| {
                at(journal, *sequence)
                    .filter(|entry| {
                        matches!(entry.decision, Decision::Filled { .. })
                            && entry.decision.order_id() == Some(source.order_id.as_str())
                    })
                    .ok_or_else(|| {
                        Error::invalid(format!(
                            "the settlement names fill {sequence} and the journal holds no \
                             fill of order {} there",
                            source.order_id
                        ))
                    })
            })
            .collect::<Result<Vec<_>>>()?,
        _ => {
            return Err(Error::denied(format!(
                "journal sequence {} is a {} entry; a balance change is booked from a fill or a \
                 settlement",
                source.journal_sequence,
                booked_from.decision.kind()
            )));
        }
    };
    for fill in &fills {
        if let Decision::Filled {
            decision_sequence: Some(stated),
            ..
        } = &fill.decision
            && *stated != order.sequence
        {
            return Err(Error::denied(format!(
                "fill {} says it rests on order entry {stated} and the order of {} is entry {}",
                fill.sequence, source.order_id, order.sequence
            )));
        }
    }
    let settlement = journal.iter().find(|entry| {
        matches!(entry.decision, Decision::Settled { .. })
            && entry.decision.order_id() == Some(source.order_id.as_str())
    });

    let Decision::ChainOpened { signals, .. } = &chain.decision else {
        return Err(Error::invalid("a chain_opened entry holds no chain"));
    };
    let mut intents = Vec::with_capacity(signals.len());
    for (strategy, sequence) in signals {
        let entry = at(journal, *sequence)
            .filter(|entry| {
                matches!(&entry.decision, Decision::SignalRaised { strategy: raised, .. } if raised == strategy)
            })
            .ok_or_else(|| {
                Error::invalid(format!(
                    "the chain of order {} names {strategy}'s signal at sequence {sequence} and \
                     the journal holds no such signal there",
                    source.order_id
                ))
            })?;
        intents.push(entry);
    }
    if intents.is_empty() {
        return Err(Error::invalid(format!(
            "the chain of order {} names no signal, so no intent can be recovered for it",
            source.order_id
        )));
    }
    Ok(Lineage {
        booked_from,
        intents,
        chain,
        order,
        fills,
        settlement,
    })
}

/// Walk forward from the `SignalRaised` entry at `signal_sequence`: every
/// ledger event whose backward walk reaches it. An event that cannot be
/// walked back is not counted — it is a booking nobody can attribute, and the
/// caller sees it by comparing with the events it passed in.
pub fn walk_forward<'e>(
    signal_sequence: u64,
    journal: &[JournalEntry],
    events: &'e [LedgerEvent],
) -> Vec<&'e LedgerEvent> {
    let chains: BTreeSet<&str> = journal
        .iter()
        .filter_map(|entry| match &entry.decision {
            Decision::ChainOpened {
                order_id, signals, ..
            } if signals
                .iter()
                .any(|(_, sequence)| *sequence == signal_sequence) =>
            {
                Some(order_id.as_str())
            }
            _ => None,
        })
        .collect();
    events
        .iter()
        .filter(|event| chains.contains(event.source().order_id.as_str()))
        .filter(|event| {
            walk_back(event, journal)
                .map(|lineage| {
                    lineage
                        .intents
                        .iter()
                        .any(|intent| intent.sequence == signal_sequence)
                })
                .unwrap_or(false)
        })
        .collect()
}

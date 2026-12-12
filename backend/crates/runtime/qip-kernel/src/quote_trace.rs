//! The quote traces fusion reads (R12-COVERAGE-7178): per instrument and
//! venue, the mid and the spread the platform actually observed, at the
//! instant it observed them, under fixed bounds.
//!
//! `fusion::fuse` decides whether a move "clears the spread" by comparing it
//! with the spread at the point. A trace built from bars would have to put a
//! number there that nobody observed — zero, which makes every move clear —
//! so a point exists here only when a quote or a book stated both sides. A
//! read for a spread that was never observed is refused, never answered with
//! zero: a missing measurement is not a tight market.
//!
//! Bounded twice, because both are streams: [`TRACE_POINTS`] points per
//! (instrument, venue), oldest dropped first, and [`TRACED_PAIRS`] pairs,
//! with a new pair past the bound refused rather than evicting one already
//! traced.

use crate::fusion::{MarketTrace, TracePoint};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use std::collections::{BTreeMap, VecDeque};

/// Points kept per (instrument, venue): the platform's series bound.
pub const TRACE_POINTS: usize = crate::platform::SERIES_HISTORY;
/// (instrument, venue) pairs traced at once.
pub const TRACED_PAIRS: usize = 512;

/// Observed quote traces, bounded.
#[derive(Clone, Debug, Default)]
pub struct QuoteTraces {
    traces: BTreeMap<(String, String), VecDeque<TracePoint>>,
}

impl QuoteTraces {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one observation of both sides. Refuses a quote whose sides do
    /// not state a spread (a crossed or non-positive market), and a new pair
    /// past [`TRACED_PAIRS`]; nothing is recorded for either.
    pub fn record(
        &mut self,
        instrument: &str,
        venue: &str,
        at: Timestamp,
        bid: f64,
        ask: f64,
    ) -> Result<()> {
        let mid = (bid + ask) / 2.0;
        if !bid.is_finite() || !ask.is_finite() || mid <= 0.0 || ask < bid {
            return Err(Error::invalid(format!(
                "a quote on {instrument} at {venue} with bid {bid} and ask {ask} states no spread; \
                 nothing is traced for it"
            )));
        }
        let key = (instrument.to_string(), venue.to_string());
        if !self.traces.contains_key(&key) && self.traces.len() >= TRACED_PAIRS {
            return Err(Error::invalid(format!(
                "{TRACED_PAIRS} instrument-venue pairs are already traced; {instrument} at {venue} \
                 is refused rather than evicting one"
            )));
        }
        let points = self.traces.entry(key).or_default();
        points.push_back(TracePoint {
            at,
            mid,
            spread_bps: (ask - bid) / mid * 10_000.0,
            depth: None,
            imbalance: None,
        });
        while points.len() > TRACE_POINTS {
            points.pop_front();
        }
        Ok(())
    }

    /// The spread observed on `instrument` at `venue` at or before `as_of`,
    /// the latest one. Refused where none was observed.
    pub fn spread_at(&self, instrument: &str, venue: &str, as_of: Timestamp) -> Result<f64> {
        self.traces
            .get(&(instrument.to_string(), venue.to_string()))
            .and_then(|points| points.iter().rev().find(|point| point.at <= as_of))
            .map(|point| point.spread_bps)
            .ok_or_else(|| {
                Error::not_found(format!(
                    "no spread was observed on {instrument} at {venue} by {}; an unobserved spread \
                     is not zero",
                    as_of.to_rfc3339()
                ))
            })
    }

    /// Every trace, its points knowable by `as_of`, for `fusion::fuse`. Every
    /// point carries a spread somebody observed.
    pub fn traces(&self, as_of: Timestamp) -> Vec<MarketTrace> {
        self.traces
            .iter()
            .filter_map(|((instrument, venue), points)| {
                let points: Vec<TracePoint> =
                    points.iter().filter(|p| p.at <= as_of).cloned().collect();
                (!points.is_empty()).then(|| MarketTrace {
                    instrument: instrument.clone(),
                    venue: venue.clone(),
                    points,
                })
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.traces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.traces.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(secs: i64) -> Timestamp {
        Timestamp::from_secs(1_760_000_000 + secs)
    }

    /// The failure this prevents: fusion reading a spread of zero where none
    /// was observed, so every move "clears the spread".
    ///
    /// Mutations: answer an unobserved read with `Ok(0.0)` and the refusal
    /// assertion fails; record a crossed quote and the crossed assertion fails.
    #[test]
    fn a_trace_holds_only_observed_spreads_and_an_unobserved_read_is_refused() {
        let mut traces = QuoteTraces::new();
        assert!(
            traces.spread_at("AAA", "XNYS", t(10)).is_err(),
            "an unobserved spread was answered"
        );
        traces.record("AAA", "XNYS", t(5), 99.0, 101.0).unwrap();
        let spread = traces.spread_at("AAA", "XNYS", t(10)).unwrap();
        assert!((spread - 200.0).abs() < 1e-9, "{spread}");
        assert!(
            traces.spread_at("AAA", "XNYS", t(4)).is_err(),
            "a spread observed later was read earlier"
        );
        assert!(
            traces.record("AAA", "XNYS", t(6), 101.0, 99.0).is_err(),
            "a crossed quote was traced"
        );
        assert!(traces.record("AAA", "XNYS", t(6), 0.0, 0.0).is_err());
        let all = traces.traces(t(10));
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].points.len(), 1, "a refused quote reached the trace");
        assert!(all[0].points.iter().all(|p| p.spread_bps > 0.0));
    }

    /// Mutations: drop the pop in `record` and the point bound fails; let a
    /// new pair in past the bound and the pair refusal fails.
    #[test]
    fn traces_are_bounded_in_points_and_in_pairs() {
        let mut traces = QuoteTraces::new();
        for n in 0..(TRACE_POINTS as i64 + 10) {
            traces.record("AAA", "XNYS", t(n), 99.0, 101.0).unwrap();
        }
        let points = &traces.traces(t(1_000_000))[0].points;
        assert_eq!(points.len(), TRACE_POINTS);
        assert_eq!(
            points[0].at,
            t(10),
            "the oldest points were not the ones dropped"
        );
        for n in 1..TRACED_PAIRS {
            traces
                .record(&format!("I{n}"), "XNYS", t(0), 99.0, 101.0)
                .unwrap();
        }
        assert_eq!(
            traces.len(),
            TRACED_PAIRS,
            "premise: the pair bound is reached"
        );
        assert!(traces.record("NEW", "XNYS", t(0), 99.0, 101.0).is_err());
        traces.record("AAA", "XNYS", t(2_000), 99.0, 101.0).unwrap();
    }
}

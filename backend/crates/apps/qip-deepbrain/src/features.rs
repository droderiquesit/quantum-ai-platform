//! The bar-derived features a model is fitted on, and the lineage that names
//! them (MODEL-029).
//!
//! Kept in a file of their own so that [`code_digest`] can be the SHA-256 of
//! *this file's source*: the digest of the transformation code is then a fact
//! about the code a fit ran, and it changes when a feature definition does and
//! not when an unrelated part of the learning desk is edited. A version label
//! a person remembers to bump would be a claim about the code; this is the
//! code.

use qip_core::Timestamp;
use qip_core::hash::sha256_hex;
use qip_market::bar::{Bar, Interval};
use std::collections::BTreeMap;

/// The features a bar-derived model reads, in the order the dataset carries
/// them.
///
/// Deliberately the vocabulary the strategy harness already computes rather
/// than a second one: two definitions of "momentum over five bars" that drift
/// apart is a defect nobody finds, because both look right in isolation.
pub const FEATURES: [&str; 5] = [
    "return_1",
    "momentum_5",
    "volatility_10",
    "range_frac",
    "volume_share",
];

/// How each feature is computed, in words, in the order of [`FEATURES`]. What
/// a card's per-feature lineage records as the derivation, so a reviewer reads
/// the definition beside the digest of the code that implements it.
pub const DERIVATIONS: [&str; 5] = [
    "close[t] / close[t-1] - 1",
    "close[t] / close[t-5] - 1",
    "standard deviation of the ten one-bar returns ending at t",
    "(high[t] - low[t]) / close[t]",
    "volume[t] over the mean volume of the ten bars before t",
];

/// Bars of history a feature row needs behind it.
///
/// The longest window any feature above reads. A row assembled with less is not
/// a row with a smaller window; it is a row whose features are computed from
/// data that is not there.
pub const LOOKBACK: usize = 10;

/// Feature columns over `bars`, one row per bar that has both a full lookback
/// behind it and a next bar ahead of it.
///
/// Row *i* reads bars up to and including `bars[LOOKBACK + i]`, and the target
/// for that row spans that bar to the next. The label is therefore always on
/// the far side of every value used to predict it, which is the property a
/// backtest cannot recover if the dataset does not have it.
pub fn feature_columns(bars: &[Bar]) -> BTreeMap<String, Vec<f64>> {
    let mut columns: BTreeMap<String, Vec<f64>> = FEATURES
        .iter()
        .map(|name| ((*name).to_string(), Vec::new()))
        .collect();
    if bars.len() <= LOOKBACK + 1 {
        return columns;
    }
    let closes: Vec<f64> = bars.iter().map(|bar| bar.close.to_f64()).collect();
    let volumes: Vec<f64> = bars.iter().map(|bar| bar.volume.to_f64()).collect();

    for at in LOOKBACK..bars.len() - 1 {
        let row = features_at(bars, &closes, &volumes, at);
        for (name, value) in FEATURES.iter().zip(row) {
            if let Some(column) = columns.get_mut(*name) {
                column.push(value);
            }
        }
    }
    columns
}

/// The feature row at `bars[at]`, in the order of [`FEATURES`], reading bars
/// up to and including it. The one arithmetic both the training rows and
/// the live row are computed by, so a model is asked about the newest bar in
/// exactly the terms it was fitted in. A non-finite value is recorded as
/// zero, as it always was. The caller guarantees `at >= LOOKBACK`.
fn features_at(bars: &[Bar], closes: &[f64], volumes: &[f64], at: usize) -> [f64; 5] {
    let close = closes[at];
    let window: Vec<f64> = (at - 9..=at)
        .map(|i| ratio(closes[i], closes[i - 1]))
        .collect();
    let bar = &bars[at];
    let high = bar.high.to_f64();
    let low = bar.low.to_f64();
    // Volume relative to its own trailing mean, not raw volume. A raw
    // level is an instrument-specific magnitude, and a model fitted on one
    // instrument's volume learns that instrument's size rather than
    // anything about markets.
    let trailing: f64 = volumes[at - LOOKBACK..at].iter().sum::<f64>() / LOOKBACK as f64;
    [
        ratio(close, closes[at - 1]),
        ratio(close, closes[at - 5]),
        qip_numerics::stats::stddev(&window),
        if close.abs() > f64::EPSILON {
            (high - low) / close
        } else {
            0.0
        },
        if trailing > f64::EPSILON {
            volumes[at] / trailing
        } else {
            0.0
        },
    ]
    .map(|value| if value.is_finite() { value } else { 0.0 })
}

/// The feature row at the newest bar, in the order of [`FEATURES`]: the row
/// whose target, the return into a bar that has not closed, does not exist
/// yet (ADR 0390). `None` without a full lookback behind the newest bar.
///
/// [`feature_columns`] stops one bar short on purpose, because a training
/// row needs its label. This is the row a fitted model is asked about now.
pub fn live_feature_row(bars: &[Bar]) -> Option<Vec<f64>> {
    if bars.len() <= LOOKBACK {
        return None;
    }
    let closes: Vec<f64> = bars.iter().map(|bar| bar.close.to_f64()).collect();
    let volumes: Vec<f64> = bars.iter().map(|bar| bar.volume.to_f64()).collect();
    Some(features_at(bars, &closes, &volumes, bars.len() - 1).to_vec())
}

/// The return from each feature row's bar to the next.
pub fn next_bar_returns(bars: &[Bar]) -> Vec<f64> {
    if bars.len() <= LOOKBACK + 1 {
        return Vec::new();
    }
    (LOOKBACK..bars.len() - 1)
        .map(|at| ratio(bars[at + 1].close.to_f64(), bars[at].close.to_f64()))
        .collect()
}

/// A simple return, guarded against a zero denominator.
///
/// The crossing point from money to statistics: the closes are `Decimal`
/// because they are prices, and everything from here is `f64` because a return
/// is a ratio and a ratio is not money.
pub(crate) fn ratio(current: f64, previous: f64) -> f64 {
    if previous.abs() < 1e-12 {
        return 0.0;
    }
    current / previous - 1.0
}

/// SHA-256 of this file's source: the version of the transformation code.
pub fn code_digest() -> String {
    sha256_hex(include_str!("features.rs").as_bytes())
}

/// SHA-256 over the canonical text of every bar a window holds: the identity
/// of the source data a feature column was computed from.
pub fn source_digest(bars: &[Bar]) -> String {
    let mut text = String::new();
    for bar in bars {
        text.push_str(&format!(
            "{}|{}|{}|{}|{}|{}\n",
            bar.close_time().as_nanos(),
            bar.open,
            bar.high,
            bar.low,
            bar.close,
            bar.volume
        ));
    }
    sha256_hex(text.as_bytes())
}

/// The generated source name of the platform's synthetic exchange, the
/// entitlement a synthetic learning round is read under (R12-TICK-1051).
pub const SYNTHETIC_SOURCE: &str = "synthetic-exchange";

/// The training provenance a round's entitlement names: `synthetic` only for
/// the generated synthetic source, `licensed` for a source read under an
/// entitlement (R12-TICK-1051; decision 4, 2026-11-28).
pub fn training_provenance(entitlement: &str) -> &'static str {
    if entitlement == SYNTHETIC_SOURCE {
        "synthetic"
    } else {
        "licensed"
    }
}

/// One bar's place in the window a fit read (R12-TICK-1049, 1050, 1051): its
/// venue, instrument, open time, interval and the round's entitlement. Beside
/// [`FeatureLineage`] so every training row can be replayed and licensed, not
/// only the aggregate window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowLineage {
    pub venue: String,
    pub instrument: String,
    pub open_time: Timestamp,
    pub interval: Interval,
    pub entitlement: String,
}

/// Where a model's features came from: the source window, the code that
/// computed them, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeatureLineage {
    pub features: Vec<String>,
    pub code_digest: String,
    pub source_digest: String,
    pub computed_at: Timestamp,
    /// The close of the newest decision bar a feature row was computed at:
    /// the latest source instant any value reads, and the instant it is known.
    pub decision_through: Option<Timestamp>,
    /// Rows the as-of audit recomputed, zero until [`Self::audited`] says.
    pub audited_rows: usize,
    /// The one venue every bar the fit read came from (R12-TICK-1050).
    pub venue: String,
    /// The entitlement every row was read under (R12-TICK-1051).
    pub entitlement: String,
    /// One entry per bar in the fitted window, each carrying its venue and
    /// the round's entitlement (R12-TICK-1051).
    pub rows: Vec<RowLineage>,
}

impl FeatureLineage {
    /// The lineage of a fit over `bars` at `now`, computed by this code, under
    /// the round's `entitlement` (R12-TICK-1051).
    ///
    /// Refused when a bar names no venue or the bars name more than one: a
    /// row of one venue's microstructure labelled with another's would be a
    /// model whose lineage a reviewer could not trust, and a fit over a
    /// blended window has no single venue to record. `entitlement` is the
    /// round's source (R12-TICK-1051); the learning desk refuses a round with
    /// none before it builds a lineage.
    pub fn of(bars: &[Bar], now: Timestamp, entitlement: &str) -> qip_core::Result<Self> {
        let venues: std::collections::BTreeSet<&str> =
            bars.iter().map(|bar| bar.venue.as_str()).collect();
        let venue = match venues.iter().next() {
            Some(venue) if venues.len() == 1 && !venue.trim().is_empty() => (*venue).to_string(),
            _ => {
                return Err(qip_core::Error::invalid(format!(
                    "a fit needs bars from exactly one named venue, found {venues:?}; \
                     fit one venue's bars at a time"
                )));
            }
        };
        let rows: Vec<RowLineage> = bars
            .iter()
            .map(|bar| RowLineage {
                venue: bar.venue.clone(),
                instrument: bar.object_id.as_str().to_string(),
                open_time: bar.open_time,
                interval: bar.interval,
                entitlement: entitlement.to_string(),
            })
            .collect();
        Ok(Self {
            features: FEATURES.iter().map(|name| (*name).to_string()).collect(),
            code_digest: code_digest(),
            source_digest: source_digest(bars),
            computed_at: now,
            // Row i is decided at bars[LOOKBACK + i] and the last row's target
            // is the final bar, so the newest decision bar is the one before.
            decision_through: bars
                .len()
                .checked_sub(2)
                .filter(|at| *at >= LOOKBACK)
                .map(|at| bars[at].close_time()),
            audited_rows: 0,
            venue,
            entitlement: entitlement.to_string(),
            rows,
        })
    }

    /// Record how many rows the as-of audit examined.
    pub const fn audited(mut self, rows: usize) -> Self {
        self.audited_rows = rows;
        self
    }

    /// Write the lineage onto a card's parameters, where it outlives this
    /// process's own bookkeeping.
    pub fn record_on(&self, card: &mut qip_ai::registry::ModelCard) {
        card.parameters
            .insert("feature_code_digest".to_string(), self.code_digest.clone());
        card.parameters.insert(
            "feature_source_digest".to_string(),
            self.source_digest.clone(),
        );
        card.parameters
            .insert("training_venue".to_string(), self.venue.clone());
        card.parameters
            .insert("training_entitlement".to_string(), self.entitlement.clone());
        // Derived from the same entitlement, never set separately: the two
        // card fields cannot disagree (R12-TICK-1051; decision 4).
        card.parameters.insert(
            "training_provenance".to_string(),
            training_provenance(&self.entitlement).to_string(),
        );
        card.parameters.insert(
            "feature_computed_at".to_string(),
            self.computed_at.to_rfc3339(),
        );
        // Per feature, so a reviewer (and a promotion) can see where each one
        // came from. A window too short to have a decision bar records none,
        // and a card with none cannot be promoted by the desk.
        let Some(through) = self.decision_through else {
            return;
        };
        for (feature, derivation) in FEATURES.iter().zip(DERIVATIONS) {
            if card.features.iter().any(|name| name == feature) {
                card.feature_lineage.insert(
                    (*feature).to_string(),
                    qip_ai::registry::FeatureOrigin {
                        derivation: derivation.to_string(),
                        source_digest: self.source_digest.clone(),
                        code_digest: self.code_digest.clone(),
                        source_through: through,
                        decision_at: through,
                        audited_rows: self.audited_rows,
                    },
                );
            }
        }
    }
}

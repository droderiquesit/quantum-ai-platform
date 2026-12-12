//! The Risk Brain's fitted model: a principal-component reading of the held
//! book (R12-RISK-4094; owner decisions 2026-11-29 decision 13).
//!
//! §14 asks the Risk Brain to use AI, causal and scenario models to find
//! concentration no single limit sees. The deterministic half — crowded names
//! across cells, the market-factor level, the causal-driver level — is already
//! on `RiskDiscovery`. What none of them can see is a *common mode nobody
//! named*: three holdings in three sectors, with no shared declared driver,
//! that have nonetheless moved together over the tape. The first principal
//! component of the held names' returns is that common mode, and its variance
//! share is how much of the book's co-movement it carries.
//!
//! # What it reads
//!
//! The same tape and held set `MarketFactor::estimate` reads in
//! `shared_cause::seat_factor_loadings`: closes per instrument, aligned on the
//! most recent observation, simple returns, and only the names with at least
//! [`qip_risk::market_factor::MINIMUM_OVERLAP`] returns. The window is the
//! longest stretch every admitted name covers, and it is returned with the fit
//! so the component replays from the log (decision 13's verifier note).
//!
//! # Advice, and nothing else
//!
//! [`PrincipalRisk`] holds numbers and names. It has no path into `RiskState`,
//! the gate's limits or an order: the function takes no state the gate reads
//! and returns a value nothing in the gate accepts. `Determinism::Required`
//! stays on every pre-trade check. The fit is registered with a `qip-ai`
//! [`ModelCard`] whose training provenance is the tape this deployment feeds —
//! synthetic on every committed configuration (2026-11-28 decision 4) — so the
//! card says so rather than implying a market it never saw.
//!
//! # No free figure
//!
//! PCA has no tuning parameter here: the overlap floor is `MarketFactor`'s,
//! the component is the first, and the sign is fixed by making the largest
//! loading positive so the same tape always reads the same way.

use qip_ai::registry::{ModelCard, ModelClass};
use qip_core::{ModelId, Timestamp};
use qip_numerics::matrix::Matrix;
use qip_risk::market_factor::MINIMUM_OVERLAP;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The card's model id. One model, refitted every cycle on that cycle's tape.
pub const PRINCIPAL_RISK_MODEL_ID: &str = "m-risk-brain-principal-component";

/// The card's version: the fit's code, not its data. A change to how the
/// window or the sign is chosen is a new version.
pub const PRINCIPAL_RISK_MODEL_VERSION: &str = "1";

/// The first principal component of the held book's returns over one window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrincipalRisk {
    /// The card the fit is registered under.
    pub model_id: String,
    /// How many aligned returns the fit used: the most recent `window`
    /// returns of every admitted name.
    pub window: usize,
    /// Each admitted name's loading on the first component; unit length,
    /// largest loading positive.
    pub loadings: BTreeMap<String, f64>,
    /// The share of the admitted names' total return variance the first
    /// component carries, in `[0, 1]`.
    pub variance_share: f64,
    /// Held names left out of the fit because their tape is shorter than the
    /// overlap floor: unmodelled, never read as uncorrelated.
    pub unmodelled: Vec<String>,
}

/// Simple returns from closes, the rule `MarketFactor` uses: a non-positive
/// previous close yields no return rather than a division by zero.
fn returns(closes: &[f64]) -> Vec<f64> {
    closes
        .windows(2)
        .filter_map(|pair| (pair[0] > 0.0).then_some((pair[1] - pair[0]) / pair[0]))
        .collect()
}

/// Fit the first principal component over `held`'s returns on `tape`.
///
/// `None` when fewer than two held names have the overlap floor of returns —
/// one name has no co-movement to decompose — or when their returns carry no
/// variance, or when a figure is not a number. A `None` is "not measured",
/// which `RiskDiscovery` already distinguishes from measured and empty.
pub fn fit(tape: &BTreeMap<String, Vec<f64>>, held: &BTreeSet<String>) -> Option<PrincipalRisk> {
    let mut admitted: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut unmodelled = Vec::new();
    for name in held {
        let series = tape
            .get(name)
            .map(|closes| returns(closes))
            .unwrap_or_default();
        if series.len() >= MINIMUM_OVERLAP && series.iter().all(|r| r.is_finite()) {
            admitted.insert(name.clone(), series);
        } else {
            unmodelled.push(name.clone());
        }
    }
    if admitted.len() < 2 {
        return None;
    }
    // Aligned on the most recent observation, as `MarketFactor` aligns.
    let window = admitted.values().map(Vec::len).min()?;
    let names: Vec<String> = admitted.keys().cloned().collect();
    let columns: Vec<Vec<f64>> = admitted
        .values()
        .map(|series| {
            let tail = &series[series.len() - window..];
            let mean = tail.iter().sum::<f64>() / window as f64;
            tail.iter().map(|r| r - mean).collect()
        })
        .collect();
    let n = names.len();
    let denominator = (window - 1) as f64;
    let covariance: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| {
                    columns[i]
                        .iter()
                        .zip(&columns[j])
                        .map(|(a, b)| a * b)
                        .sum::<f64>()
                        / denominator
                })
                .collect()
        })
        .collect();
    let total: f64 = (0..n).map(|i| covariance[i][i]).sum();
    if !(total.is_finite() && total > 0.0) {
        return None;
    }
    let eigen = Matrix::from_rows(&covariance)
        .ok()?
        .symmetric_eigen()
        .ok()?;
    let first = eigen.vectors.column(0);
    let share = eigen.explained_variance_ratio().first().copied()?;
    if !share.is_finite() || first.iter().any(|v| !v.is_finite()) {
        return None;
    }
    // Fix the sign: an eigenvector and its negation are the same component,
    // and a replay must read the same numbers.
    let pivot = first.iter().copied().fold(
        0.0_f64,
        |held, v| if v.abs() > held.abs() { v } else { held },
    );
    let sign = if pivot < 0.0 { -1.0 } else { 1.0 };
    let loadings = names
        .into_iter()
        .zip(first)
        .map(|(name, loading)| (name, sign * loading))
        .collect();
    Some(PrincipalRisk {
        model_id: PRINCIPAL_RISK_MODEL_ID.to_string(),
        window,
        loadings,
        variance_share: share,
        unmodelled,
    })
}

/// What the tape the component was fitted on is, as the stream that carried
/// it declared (decision 33.325). Three classes and no default: a replayed
/// recording is neither a market's bytes nor the platform's simulation
/// (ADR 0057), and a card that folded it into either would credit a file's
/// author with a vendor's standing or call a recorded market simulated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardProvenance {
    /// The platform's own simulated feed.
    Synthetic,
    /// A live stream the licensing catalogue admitted.
    Market,
    /// A recording read back from a file.
    Replayed,
}

impl CardProvenance {
    /// The prefix the card's training dataset carries.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Synthetic => "synthetic",
            Self::Market => "market",
            Self::Replayed => "replayed",
        }
    }
}

/// The card the fit is registered under, stamped with what it was fitted on.
///
/// `tape_source` names the feed the tape came from and `provenance` what that
/// feed is, so the card's training dataset reads `<class>:<source>`. A
/// synthetic or replayed tape also carries a limitation saying what the
/// component does not describe (2026-11-28 decision 4; decision 33.325).
pub fn model_card(tape_source: &str, provenance: CardProvenance, at: Timestamp) -> ModelCard {
    let mut card = ModelCard::new(
        ModelId::from_string(PRINCIPAL_RISK_MODEL_ID),
        "risk brain principal component",
        PRINCIPAL_RISK_MODEL_VERSION,
        "risk",
        at,
    )
    .with_purpose(
        "Advice only: the first principal component of the held book's returns, journaled on \
         RiskDiscovery as a hidden common mode. It vetoes nothing and admits nothing; the \
         deterministic gate decides.",
    )
    .with_class(ModelClass::Generic)
    .with_features(vec!["held instrument simple returns".to_string()])
    .with_training_data(vec![format!("{}:{tape_source}", provenance.as_str())]);
    match provenance {
        CardProvenance::Synthetic => {
            card = card.with_limitation(
                "fitted on the platform's simulated tape: the component describes simulated \
                 co-movement, not a market's",
            );
        }
        CardProvenance::Replayed => {
            card = card.with_limitation(
                "fitted on a recording read back from a file: the bytes are the recording's \
                 author's word, not a market's as served nor the platform's simulation \
                 (ADR 0057)",
            );
        }
        CardProvenance::Market => {}
    }
    card
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Closes from a list of returns, starting at 100.
    fn closes(returns: &[f64]) -> Vec<f64> {
        let mut out = vec![100.0];
        for r in returns {
            let last = *out.last().expect("non-empty");
            out.push(last * (1.0 + r));
        }
        out
    }

    /// A common mode `m` and per-name noise, deterministic.
    fn tape(names: &[(&str, f64)], length: usize) -> BTreeMap<String, Vec<f64>> {
        let common: Vec<f64> = (0..length)
            .map(|t| 0.01 * ((t as f64) * 0.7).sin())
            .collect();
        names
            .iter()
            .enumerate()
            .map(|(k, (name, weight))| {
                let series: Vec<f64> = common
                    .iter()
                    .enumerate()
                    .map(|(t, m)| weight * m + 0.0005 * (((t * (k + 3)) as f64) * 1.3).cos())
                    .collect();
                (name.to_string(), closes(&series))
            })
            .collect()
    }

    /// Three names driven by one unnamed common mode: the first component
    /// carries most of the variance and loads on all three with one sign, and
    /// a name with too short a tape is unmodelled, never read as uncorrelated.
    ///
    /// Mutations: take the last eigenvector instead of the first (`column(n -
    /// 1)`), and a held name loads near zero; invert the sign fix, and every
    /// loading reads negative; admit a name below the overlap floor, and the
    /// fit holds four names.
    #[test]
    fn a_common_mode_nobody_named_is_the_first_component_and_carries_most_of_the_variance() {
        let mut tape = tape(&[("AAA", 1.0), ("BBB", 0.8), ("CCC", 1.2)], 60);
        tape.insert("SHORT".to_string(), closes(&[0.01; 5]));
        let held: BTreeSet<String> = ["AAA", "BBB", "CCC", "SHORT"]
            .into_iter()
            .map(String::from)
            .collect();
        let fit = fit(&tape, &held).expect("three names with sixty returns fit");
        assert_eq!(fit.window, 60);
        assert_eq!(fit.unmodelled, vec!["SHORT".to_string()]);
        assert_eq!(fit.loadings.len(), 3, "{:?}", fit.loadings);
        assert!(fit.variance_share > 0.9, "share {}", fit.variance_share);
        assert!(fit.variance_share <= 1.0);
        for (name, loading) in &fit.loadings {
            assert!(*loading > 0.1, "{name} loads {loading}");
        }
        let norm: f64 = fit.loadings.values().map(|v| v * v).sum();
        assert!((norm - 1.0).abs() < 1e-9, "unit length: {norm}");
        // CCC moves most with the common mode, so it loads most.
        assert!(fit.loadings["CCC"] > fit.loadings["BBB"]);
    }

    /// One modelled name has no co-movement to decompose, and a flat tape
    /// carries none: both are "not measured", never a share of zero.
    #[test]
    fn one_name_or_a_flat_tape_is_not_measured() {
        let tape = tape(&[("AAA", 1.0)], 60);
        let held: BTreeSet<String> = ["AAA".to_string()].into();
        assert!(fit(&tape, &held).is_none());
        let flat: BTreeMap<String, Vec<f64>> = [
            ("AAA".to_string(), vec![100.0; 40]),
            ("BBB".to_string(), vec![50.0; 40]),
        ]
        .into();
        let both: BTreeSet<String> = ["AAA", "BBB"].into_iter().map(String::from).collect();
        assert!(fit(&flat, &both).is_none());
    }

    /// The card records synthetic provenance on a simulated tape (decision 4)
    /// and states the limitation at the point of use; a replayed tape is its
    /// own class with its own limitation (decision 33.325), and a market
    /// tape carries neither.
    ///
    /// Mutation: map `Replayed` to `"market"` in `as_str` (the replayed card
    /// reads as a market's).
    #[test]
    fn the_card_says_the_fit_saw_a_synthetic_tape() {
        let at = Timestamp::from_secs(1_700_000_000);
        let card = model_card("simulated-depth", CardProvenance::Synthetic, at);
        assert_eq!(card.model_id.as_str(), PRINCIPAL_RISK_MODEL_ID);
        assert_eq!(
            card.training_datasets,
            vec!["synthetic:simulated-depth".to_string()]
        );
        assert!(card.limitations.iter().any(|l| l.contains("simulated")));
        let market = model_card("vendor", CardProvenance::Market, at);
        assert_eq!(market.training_datasets, vec!["market:vendor".to_string()]);
        assert!(market.limitations.is_empty());
        let replayed = model_card("recording", CardProvenance::Replayed, at);
        assert_eq!(
            replayed.training_datasets,
            vec!["replayed:recording".to_string()]
        );
        assert!(replayed.limitations.iter().any(|l| l.contains("recording")));
    }
}

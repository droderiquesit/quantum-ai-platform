//! The Hedge Brain in the cycle (blueprint §14.1; R12-RISK-4105..4109,
//! R12-CAPITAL-7204, R12-RISK-7205).
//!
//! [`crate::hedge_review`] runs the declared, single-beta hedge *policies* —
//! "keep this sector inside its cap with that future" — and stays, because a
//! standing policy a person wrote is the right tool for a standing exposure.
//! This module is the other half §14.1 asks for: once per DECIDE it reads the
//! book on every axis the blueprint lists, scores every declared hedge
//! candidate across every world SIMULATE produced, and returns the cheapest
//! portfolio of one or two candidates that keeps the book above its survival
//! floor in each of them, as a §24.9 [`HedgePlan`] — or the reasons there is
//! none.
//!
//! # What it reads, and from where
//!
//! | Input | Taken from |
//! |---|---|
//! | the exposure survey | the risk state the gate reads, the stress report, the price history and the survival budget — see [`ExposureSurvey`] |
//! | the forecast worlds | every world in `StressReport`: the library, the causal stresses, the adversarial sequence and the tail worlds, each with the book's loss in it |
//! | each candidate's move in a world | its declared loading on each library factor times that scenario's shock — a world with no factor shock (a counterparty failure, a venue outage) is one the candidate does nothing in, never one it is assumed to protect |
//! | contract multiplier and lot | the catalogue record, never configuration ([`crate::hedge_review`]'s rule) |
//! | price | the snapshot's reference price, refused when absent |
//! | the budget | the hedge capacity the survival waterfall withheld this construction |
//! | the floor | the same stress tolerance the survival kernel withholds against |
//!
//! The worlds are weighted equally. SIMULATE produces scenarios, not a
//! calibrated probability over them, and a weight written here would be a
//! number nobody measured; equal weight affects only the reported edge given
//! up, never which worlds must be protected — every world past the floor is
//! protected whatever its weight.
//!
//! # Independent of alpha, and not an enforcement path
//!
//! Nothing here imports a strategy, a signal, a model or an agent; its inputs
//! are measurements the risk lane already holds (R12-CAPITAL-7204, checked by
//! `qip-acceptance`'s `survival_independence`). And it vetoes nothing: the plan
//! is journalled and reported, and a hedge reaches a market only as an order
//! the Risk Gate evaluates against the survival ceiling — which includes the
//! hedge capacity this plan is budgeted inside — exactly like every other
//! order (R12-RISK-7205). A second enforcement path beside the gate is the
//! thing §31.1 forbids, so the type this module returns holds no order.

use qip_contracts::HedgePlan;
use qip_contracts::control::{
    Exposure as PlanExposure, HedgeInstrument as PlanInstrument, HedgeLiquidity, HedgePlanFields,
    HedgeRollback, HedgeSide as PlanSide,
};
use qip_contracts::validated::Contract;
use qip_contracts::venue::VenueId;
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Duration, ObjectId, Timestamp};
use qip_events::{EventBody, Topic};
use qip_financial::Universe;
use qip_market::snapshot::MarketSnapshot;
use qip_risk::CAUSAL_DRIVER_AXIS;
use qip_risk::FACTOR_AXIS;
use qip_risk::hedge_search::{
    ForecastWorld, Greeks, HedgeCandidate, HedgeObjective, HedgeSearch, InstrumentClass, LegSide,
    SearchRefusal, WorldMove,
};
use qip_risk::limits::{COUNTERPARTY_AXIS, Convexity, RiskState};
use qip_survival::survival::{StressedWorlds, WorldLoss};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

use crate::asset_class_registry::AssetClassRegistry;
use qip_financial::asset_class::AssetClass;

/// The largest share of stressed daily volume a plan may need to exit.
pub const MAX_VOLUME_SHARE: f64 = 0.10;

/// The longest a plan may take to unwind, in days.
pub const MAX_UNWIND_DAYS: f64 = 5.0;

/// The holding period carry is charged over, in days: a month of sessions.
pub const HOLDING_DAYS: f64 = 21.0;

/// The factor name whose shock is a change in volatility rather than a price
/// move — the scenario library's own spelling.
const VOLATILITY_FACTOR: &str = "volatility";

/// One hedge candidate as a deployment declares it.
///
/// Judgement only: which instrument, at which venue, of which class, with
/// which sensitivities, at what cost and depth. The instrument's contract
/// multiplier and lot come from the catalogue and its price from the
/// snapshot, so neither can drift from the record they describe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HedgeCandidateDeclaration {
    pub instrument: ObjectId,
    pub venue: String,
    pub class: InstrumentClass,
    pub greeks: Greeks,
    pub carry_bps_per_day: f64,
    pub spread_bps: f64,
    pub average_daily_volume: Decimal,
    #[serde(default)]
    pub counterparty_loss_rate: f64,
    pub basis_volatility: f64,
    /// The instrument's loading on each scenario-library factor. Its move in
    /// a world is the sum of loading times shock over that world's factors.
    pub factor_loadings: BTreeMap<String, f64>,
}

impl HedgeCandidateDeclaration {
    fn resolve(
        &self,
        universe: &Universe,
        snapshot: &MarketSnapshot,
        library: &BTreeMap<String, Vec<(String, f64)>>,
    ) -> Result<HedgeCandidate> {
        let record = universe.get(&self.instrument).ok_or_else(|| {
            Error::invalid(format!(
                "hedge candidate {} is not in the catalogue this platform was assembled over, so \
                 it has no contract multiplier or lot to size by; add it to the catalogue — the \
                 mechanics are never defaulted",
                self.instrument.as_str()
            ))
        })?;
        let price = snapshot
            .get(&self.instrument)
            .and_then(|state| state.reference_price())
            .ok_or_else(|| {
                Error::invalid(format!(
                    "hedge candidate {} has no reference price in the snapshot; a hedge sized \
                     against a guessed price is a guessed hedge",
                    record.symbol
                ))
            })?;
        let mut moves = BTreeMap::new();
        for (world, shocks) in library {
            let mut step = WorldMove {
                underlying: 0.0,
                volatility: 0.0,
            };
            let mut moved = false;
            for (factor, magnitude) in shocks {
                if factor == VOLATILITY_FACTOR {
                    step.volatility += magnitude;
                    moved = true;
                }
                if let Some(loading) = self.factor_loadings.get(factor) {
                    step.underlying += loading * magnitude;
                    moved = true;
                }
            }
            if moved {
                moves.insert(world.clone(), step);
            }
        }
        Ok(HedgeCandidate {
            object_id: record.object_id.clone(),
            symbol: record.symbol.clone(),
            venue: self.venue.clone(),
            class: self.class,
            price,
            contract_multiplier: record.contract_multiplier,
            lot_size: record.lot_size,
            greeks: self.greeks,
            carry_bps_per_day: self.carry_bps_per_day,
            spread_bps: self.spread_bps,
            average_daily_volume: self.average_daily_volume,
            counterparty_loss_rate: self.counterparty_loss_rate,
            basis_volatility: self.basis_volatility,
            moves,
        })
    }
}

/// The book's Greeks. Delta is the book's net signed notional. Gamma and vega
/// are measured from each held record's catalogue Greeks through
/// [`convexity_of`] — a zero for an instrument with no convexity by
/// construction (see [`is_linear`]) — and are `None` when any held record
/// states none, so an unmeasured Greek never reads as a flat one. The same
/// derivation feeds `RiskState::convexity`, which `MaxBookGamma` and
/// `MaxBookVega` read at the gate (ADR 0492).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookGreeks {
    pub delta: Decimal,
    pub gamma: Option<f64>,
    pub vega: Option<f64>,
}

/// The most pairs the survey keeps, so a large book does not journal its
/// whole correlation matrix every cycle.
pub const MAX_PAIR_CORRELATIONS: usize = 16;

/// The correlation of two held positions' returns over their shared window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PairCorrelation {
    pub a: String,
    pub b: String,
    pub correlation: f64,
}

/// The book read on every axis §14.1 lists (R12-RISK-4105).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExposureSurvey {
    /// Gross charged to each causal driver.
    pub drivers: BTreeMap<String, Decimal>,
    /// Exposure per risk factor.
    pub factors: BTreeMap<String, Decimal>,
    pub greeks: BookGreeks,
    /// Days to exit per position, from the liquidity ladder.
    pub liquidity: BTreeMap<String, f64>,
    /// Mean pairwise correlation of the held positions' returns over their
    /// shared history; `None` below two measurable positions.
    pub correlation: Option<f64>,
    /// The most strongly correlated held pairs, by absolute correlation, at
    /// most [`MAX_PAIR_CORRELATIONS`] of them: the mean above hides a book
    /// whose risk is two names moving together among many that do not.
    /// Defaulted so a record journaled before the pairs were read decodes.
    #[serde(default)]
    pub pair_correlations: Vec<PairCorrelation>,
    /// Unfunded commitments and margin the survival waterfall withheld.
    pub funding: Decimal,
    /// Gross per counterparty.
    pub counterparty: BTreeMap<String, Decimal>,
    /// Loss as a fraction of equity in every stressed world.
    pub tail: BTreeMap<String, f64>,
}

impl ExposureSurvey {
    /// Every axis the survey reads, in a fixed order.
    pub const AXES: [&'static str; 8] = [
        "drivers",
        "factors",
        "greeks",
        "liquidity",
        "correlation",
        "funding",
        "counterparty",
        "tail",
    ];

    /// The axes on which this survey holds a measured figure. An axis the book
    /// carries nothing on reads as measured-and-empty only where the source
    /// was read; `greeks` counts as measured through delta, with gamma and
    /// vega named in [`Self::unmeasured`].
    pub fn measured(&self) -> Vec<&'static str> {
        let mut axes = vec![
            "drivers",
            "factors",
            "greeks",
            "liquidity",
            "funding",
            "counterparty",
        ];
        if self.correlation.is_some() {
            axes.push("correlation");
        }
        if !self.tail.is_empty() {
            axes.push("tail");
        }
        axes
    }

    /// What the survey could not measure, said rather than read as zero.
    pub fn unmeasured(&self) -> Vec<&'static str> {
        let mut gaps = Vec::new();
        if self.greeks.gamma.is_none() {
            gaps.push("gamma");
        }
        if self.greeks.vega.is_none() {
            gaps.push("vega");
        }
        if self.correlation.is_none() {
            gaps.push("correlation");
        }
        if self.tail.is_empty() {
            gaps.push("tail");
        }
        gaps
    }
}

/// The classes the hedge map admits as offsets for the classes `held`
/// (object ids) belong to, and those held classes themselves, for the
/// refusal text. A held object the catalogue does not know, or a held class
/// the registry does not record, contributes nothing: the map can only
/// admit what it names.
fn permitted_hedge_classes(
    held: &[String],
    universe: &Universe,
    hedge_map: &AssetClassRegistry,
) -> (BTreeSet<AssetClass>, BTreeSet<AssetClass>) {
    let held_classes: BTreeSet<AssetClass> = held
        .iter()
        .filter_map(|object| universe.get(&ObjectId::from_string(object)))
        .map(|record| record.asset_class)
        .collect();
    let permitted = held_classes
        .iter()
        .filter_map(|class| hedge_map.get(*class))
        .flat_map(|record| record.hedge_classes().iter().copied())
        .collect();
    (permitted, held_classes)
}

fn classes_named(classes: &BTreeSet<AssetClass>) -> String {
    if classes.is_empty() {
        return "none".to_string();
    }
    classes
        .iter()
        .map(AssetClass::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether an instrument type has no convexity and no volatility sensitivity
/// by construction, so its gamma and vega are exactly zero rather than
/// unknown. Deliberately a short list: every type not named here (options,
/// variance swaps, convertibles, bonds, swaps, structured credit) is measured
/// only where its catalogue record states Greeks — see [`convexity_of`] — and
/// stays unmeasured where it does not.
fn is_linear(kind: qip_financial::asset_class::InstrumentType) -> bool {
    use qip_financial::asset_class::InstrumentType as T;
    // Every variant is named, with no wildcard: a new instrument type must be
    // classified here before it compiles. `EventContract` is a digital payoff
    // with real gamma and vega at its barrier, so it is not linear (ADR 0658).
    match kind {
        T::CommonStock
        | T::PreferredStock
        | T::DepositaryReceipt
        | T::ExchangeTradedFund
        | T::Index
        | T::Future
        | T::Forward
        | T::FxSpot
        | T::FxForward
        | T::CommoditySpot
        | T::CommodityFuture => true,
        T::GovernmentBond
        | T::CorporateBond
        | T::MunicipalBond
        | T::InflationLinkedBond
        | T::ConvertibleBond
        | T::Loan
        | T::PrivateCredit
        | T::StructuredCredit
        | T::MortgageBackedSecurity
        | T::AssetBackedSecurity
        | T::CreditDefaultSwap
        | T::InterestRateSwap
        | T::OvernightIndexSwap
        | T::ForwardRateAgreement
        | T::YieldCurvePoint
        | T::Repo
        | T::FxSwap
        | T::CommoditySwap
        | T::PerpetualFuture
        | T::Option
        | T::VarianceSwap
        | T::VolatilityIndexFuture
        | T::Cryptocurrency
        | T::TokenizedSecurity
        | T::MutualFund
        | T::HedgeFund
        | T::PrivateEquityFund
        | T::VentureCapitalFund
        | T::InfrastructureFund
        | T::Secondary
        | T::RealEstate
        | T::Cash
        | T::MoneyMarketInstrument
        | T::StructuredNote
        | T::SyntheticBasket
        | T::EventContract => false,
    }
}

/// One catalogue record's gamma and vega per unit of signed notional, or
/// `None` when the record cannot state them (ADR 0492, R12-RISK-4095).
///
/// A linear instrument is a measured zero. Anything else is measured from
/// the Greeks its extension carries — an option's, a volatility product's,
/// a structured note's — which are stated per unit of the underlying, so one
/// contract carries them times its contract multiplier.
///
/// **The divisor is the notional the risk state books for one contract, and
/// that is the record's price alone.** The desk books an order's notional
/// as quantity times reference price (`ProposedOrder::notional`) and a
/// fill's as quantity times fill price, with no contract multiplier, so the
/// contracts a position holds are its notional over the price. Dividing by
/// `FinancialObject::notional(1)` instead — price times multiplier — would
/// read every option book a multiplier's worth flatter than it is: this was
/// the first form of this function, and the integration test's breaching
/// order was admitted under it. Should the desk ever book the multiplier
/// into notional, this divisor moves with it, and
/// `tests/market_risk_convexity.rs` fails until it does.
///
/// A record with no Greeks, Greeks that are not finite, or a price that is
/// not positive yields nothing, and the gamma and vega limits refuse on the
/// absence rather than reading it as flat.
fn record_convexity(record: &qip_financial::FinancialObject) -> Option<Convexity> {
    if is_linear(record.instrument_type) {
        return Some(Convexity::default());
    }
    let greeks = record.extension.greeks()?;
    if !greeks.is_finite()
        || !record.price.is_positive()
        || !record.contract_multiplier.is_positive()
    {
        return None;
    }
    // Greeks are statistics and cross into `f64` here; the price and the
    // multiplier are read once and nothing monetary is computed from the
    // result.
    let per_notional = record.contract_multiplier.to_f64() / record.price.to_f64();
    let sensitivity = Convexity {
        gamma_per_notional: greeks.gamma * per_notional,
        vega_per_notional: greeks.vega * per_notional,
    };
    (sensitivity.gamma_per_notional.is_finite() && sensitivity.vega_per_notional.is_finite())
        .then_some(sensitivity)
}

/// The convexity of every catalogue record that can state one, keyed as
/// `RiskState::position_notionals` is. The one derivation both the risk
/// state the gate reads and the Hedge Brain's survey use, so the figure a
/// limit refused on and the figure the desk was shown cannot disagree.
pub fn convexity_of(universe: &Universe) -> BTreeMap<String, Convexity> {
    universe
        .iter()
        .filter_map(|record| {
            record_convexity(record)
                .map(|sensitivity| (record.object_id.as_str().to_string(), sensitivity))
        })
        .collect()
}

/// The book's (gamma, vega), from [`convexity_of`] over the held notionals:
/// a measured figure when every held position's record states one — zero
/// for a book held entirely in linear instruments — and `None` when any
/// does not, or is absent from the catalogue and so cannot be known to.
fn book_option_greeks(state: &RiskState, universe: &Universe) -> (Option<f64>, Option<f64>) {
    let measured = RiskState {
        position_notionals: state.position_notionals.clone(),
        convexity: convexity_of(universe),
        ..RiskState::default()
    };
    match measured.book_convexity() {
        Ok(book) => (Some(book.gamma), Some(book.vega)),
        Err(_) => (None, None),
    }
}

/// Mean and per-pair correlation of the held positions' returns over their
/// shared window. The pairs are the strongest by absolute value, ties broken
/// by name, at most [`MAX_PAIR_CORRELATIONS`].
fn correlations(
    held: &[String],
    history: &BTreeMap<String, Vec<f64>>,
) -> (Option<f64>, Vec<PairCorrelation>) {
    let series: Vec<(&String, Vec<f64>)> = held
        .iter()
        .filter_map(|object| history.get(object).map(|prices| (object, prices)))
        .map(|(object, prices)| {
            let returns = prices
                .windows(2)
                .filter(|pair| pair[0] > 0.0 && pair[1].is_finite() && pair[0].is_finite())
                .map(|pair| pair[1] / pair[0] - 1.0)
                .collect::<Vec<f64>>();
            (object, returns)
        })
        .filter(|(_, returns)| returns.len() >= 2)
        .collect();
    let Some(window) = series.iter().map(|(_, r)| r.len()).min() else {
        return (None, Vec::new());
    };
    if series.len() < 2 || window < 2 {
        return (None, Vec::new());
    }
    let tails: Vec<&[f64]> = series.iter().map(|(_, s)| &s[s.len() - window..]).collect();
    let n = window as f64;
    let stats: Vec<(f64, f64)> = tails
        .iter()
        .map(|r| {
            let mean = r.iter().sum::<f64>() / n;
            let sd = (r.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
            (mean, sd)
        })
        .collect();
    let mut total = 0.0;
    let mut pairs = Vec::new();
    for i in 0..tails.len() {
        for j in (i + 1)..tails.len() {
            let (mi, si) = stats[i];
            let (mj, sj) = stats[j];
            if si <= 0.0 || sj <= 0.0 {
                continue;
            }
            let cov = tails[i]
                .iter()
                .zip(tails[j].iter())
                .map(|(a, b)| (a - mi) * (b - mj))
                .sum::<f64>()
                / (n - 1.0);
            let correlation = cov / (si * sj);
            total += correlation;
            pairs.push(PairCorrelation {
                a: series[i].0.clone(),
                b: series[j].0.clone(),
                correlation,
            });
        }
    }
    if pairs.is_empty() {
        return (None, pairs);
    }
    let mean = total / pairs.len() as f64;
    pairs.sort_by(|x, y| {
        y.correlation
            .abs()
            .total_cmp(&x.correlation.abs())
            .then_with(|| (&x.a, &x.b).cmp(&(&y.a, &y.b)))
    });
    pairs.truncate(MAX_PAIR_CORRELATIONS);
    (Some(mean), pairs)
}

/// The book's basis and gap exposure as two journaled findings
/// (R12-RISK-4095, ADR 0690).
///
/// **Basis.** The platform keeps no register of hedge pairs, so a held hedge
/// leg is read from what it does hold: a position in a declared hedge
/// candidate whose sign is opposite to the book's net notional, which is what
/// carrying an instrument *against* the book means. `positions` are signed
/// notionals; `RiskState::position_notionals` is gross, so the caller signs
/// each marked notional by its lot's side. Each leg is priced as
/// `hedge_search` prices a planned hedge — notional x basis volatility x
/// sqrt([`HOLDING_DAYS`]) x quantile — through
/// [`qip_risk::market_exposure::book_basis_exposure`], so the held figure and
/// the planned one share one expression. A long-only book holds no leg and
/// measures zero, which is a measurement.
///
/// **Gap.** The worst of the stress library's tail worlds, as a loss in the
/// book currency: the world's loss fraction of equity times equity. With no
/// stress report or no tail world there is no figure, and the finding says
/// `unmeasured` rather than zero.
///
/// **Gamma and vega.** The book's convexity as `RiskState::book_convexity`
/// sums it — the same figure `LimitKind::MaxBookGamma` and
/// `LimitKind::MaxBookVega` read — recorded every cycle whether or not a
/// limits file names either limit, because no shipped one does and a Greek
/// that reaches neither a gate nor the record is a Greek nobody watches.
/// Gamma is absolute; vega is absolute per volatility point over equity, the
/// limit's own unit. A held instrument the catalogue states no Greeks for
/// makes both `unmeasured`, naming it: an unmeasured convexity is not a flat
/// one.
///
/// **No bound.** No owner has stated one, so every finding is `unbounded`
/// and decides nothing. This is a recorded finding, not a limit: a limit with
/// no figure an owner chose is the `MaxExpectedShortfall` defect, and a bound
/// invented here would be an invented figure.
pub fn market_exposure_findings(
    declarations: &[HedgeCandidateDeclaration],
    positions: &BTreeMap<String, Decimal>,
    stress: Option<&StressedBook>,
    equity: f64,
    convexity: std::result::Result<qip_risk::limits::BookConvexity, String>,
) -> Vec<crate::cycle::ExposureFinding> {
    use qip_risk::market_exposure::{
        BasisPosition, Exposure, GapWorld, Verdict, assess, book_basis_exposure, book_gap_exposure,
    };
    let finding = |exposure: Exposure, measured: Result<(f64, String)>| match measured
        .and_then(|(figure, detail)| assess(exposure, figure, None, detail))
    {
        Ok(found) => crate::cycle::ExposureFinding {
            exposure: found.exposure.as_str().to_string(),
            figure: Some(found.figure),
            bound: found.bound,
            verdict: match found.verdict {
                Verdict::Within => "within",
                Verdict::Breach => "breach",
                Verdict::Unbounded => "unbounded",
            }
            .to_string(),
            detail: found.detail,
        },
        Err(error) => crate::cycle::ExposureFinding {
            exposure: exposure.as_str().to_string(),
            figure: None,
            bound: None,
            verdict: "unmeasured".to_string(),
            detail: error.message().to_string(),
        },
    };

    let net = positions
        .values()
        .fold(Decimal::ZERO, |sum, notional| sum + *notional);
    let legs: Vec<BasisPosition> = declarations
        .iter()
        .filter_map(|declaration| {
            let held = positions.get(declaration.instrument.as_str())?;
            let against = (net.is_positive() && held.is_negative())
                || (net.is_negative() && held.is_positive());
            against.then(|| BasisPosition {
                label: declaration.instrument.as_str().to_string(),
                notional: held.abs().to_f64(),
                basis_volatility: declaration.basis_volatility,
            })
        })
        .collect();
    let basis = finding(
        Exposure::Basis,
        book_basis_exposure(&legs, HOLDING_DAYS).map(|figure| {
            (
                figure,
                format!(
                    "{} hedge leg(s) held against a net {} book, priced over {HOLDING_DAYS} days",
                    legs.len(),
                    net
                ),
            )
        }),
    );

    let worlds: Vec<GapWorld> = stress
        .map(|book| {
            book.tail
                .iter()
                .map(|world| GapWorld {
                    name: world.scenario.clone(),
                    loss_fraction: world.loss_fraction,
                })
                .collect()
        })
        .unwrap_or_default();
    let gap = finding(
        Exposure::Gap,
        book_gap_exposure(&worlds, equity).map(|(figure, name)| {
            (
                figure,
                format!(
                    "worst tail world `{name}` of {} on {equity} equity",
                    worlds.len()
                ),
            )
        }),
    );
    let unmeasured = |greek: &str, instrument: &str| {
        Err(Error::invalid(format!(
            "book {greek} cannot be measured: the catalogue states no Greeks for {instrument}, \
             and an unmeasured {greek} is not a flat one"
        )))
    };
    let gamma = finding(
        Exposure::Gamma,
        match &convexity {
            Ok(book) => Ok((
                book.gamma.abs(),
                format!(
                    "absolute book gamma from the catalogue's per-unit Greeks, summed over the gross notionals held so a short leg adds ({})",
                    book.gamma
                ),
            )),
            Err(instrument) => unmeasured("gamma", instrument),
        },
    );
    let vega = finding(
        Exposure::Vega,
        match &convexity {
            Ok(book) if equity > 0.0 => Ok((
                book.vega.abs() / equity,
                format!(
                    "absolute book vega per volatility point, summed over the gross notionals held so a short leg adds ({}), over {equity} equity",
                    book.vega
                ),
            )),
            Ok(_) => Err(Error::invalid(format!(
                "book vega is a fraction of equity, and the book holds {equity}"
            ))),
            Err(instrument) => unmeasured("vega", instrument),
        },
    );
    vec![basis, gap, gamma, vega]
}

/// What the Hedge Brain reads of a stress run, as data (R12-CAPITAL-7204).
///
/// The stress report the platform keeps is a kernel type built from the
/// simulation engine's; the Hedge Brain needs three things from it and names
/// none of that: every world with the book's loss in it (the survival
/// kernel's own `StressedWorlds`, what `StressReport::worlds` yields), the tail
/// worlds among them (the gap exposure reads only those), and the adversarial
/// sequence's scenario, whose shocks make its move computable for a candidate
/// (`qip_contracts::scenario::Scenario`). The platform builds it with
/// `StressReport::hedge_view`; nothing in this module reaches back into the
/// report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StressedBook {
    pub worlds: StressedWorlds,
    pub tail: Vec<WorldLoss>,
    pub adversarial: Option<qip_contracts::scenario::Scenario>,
}

/// Every world in `stress` with the book's loss in it, as the search reads
/// them: the library, the adversarial sequence, every causal stress and the
/// tail worlds (the survival kernel's `StressedWorlds`, a world named twice
/// kept at its worse).
fn worlds_of(stress: &StressedBook, equity: f64) -> Vec<(String, f64)> {
    let mut worlds: BTreeMap<String, f64> = BTreeMap::new();
    for world in &stress.worlds.worlds {
        let loss = if world.loss_fraction.is_nan() {
            f64::INFINITY
        } else {
            world.loss_fraction
        };
        let entry = worlds.entry(world.scenario.clone()).or_insert(loss);
        *entry = entry.max(loss);
    }
    worlds
        .into_iter()
        .map(|(name, loss)| (name, -loss * equity))
        .collect()
}

/// What the Hedge Brain reads, assembled by the platform.
#[derive(Debug)]
pub struct HedgeBrainInputs<'a> {
    pub declarations: &'a [HedgeCandidateDeclaration],
    /// The cross-class hedge map (R12-MESH-7143): which asset classes may
    /// offset which. A candidate whose class the map names for none of the
    /// classes the book holds is left out of the search and named in
    /// `unresolved`, so the plan is drawn only from classes the registry
    /// says can offset what is held. Until this input existed the map
    /// steered nothing: `check_hedge_map` validated it and no search read it.
    pub hedge_map: &'a AssetClassRegistry,
    pub universe: &'a Universe,
    pub snapshot: &'a MarketSnapshot,
    pub state: &'a RiskState,
    pub stress: Option<&'a StressedBook>,
    pub price_history: &'a BTreeMap<String, Vec<f64>>,
    pub equity: Decimal,
    /// The hedge capacity the survival waterfall withheld this construction.
    pub hedge_capacity: Decimal,
    /// Margin and unfunded commitments the waterfall withheld.
    pub funding: Decimal,
    /// The stress tolerance the survival kernel withholds against.
    pub tolerance: f64,
    pub cycle: u64,
    pub at: Timestamp,
}

/// What one cycle's Hedge Brain found.
#[derive(Clone, Debug, PartialEq)]
pub struct HedgeBrainReport {
    /// How many candidates the deployment declared.
    pub declared: usize,
    pub survey: ExposureSurvey,
    /// `None` when nothing was stressed or the inputs were refused.
    pub search: Option<HedgeSearch>,
    /// The search's plan as the §24.9 contract, validated.
    pub plan: Option<HedgePlan>,
    /// Candidates refused before the search, by the catalogue or the snapshot.
    pub unresolved: Vec<String>,
    /// Why no search ran, where one could not.
    pub refused: Option<String>,
    /// The same choice submitted to the compute router as an optimisation
    /// job (ADR 0134 decision 2), and what the classical arithmetic made of
    /// the router's answer. Recorded, never acted on: `plan` above is always
    /// the classical search's. `None` when no search ran or no world needed
    /// protecting.
    pub routed: Option<RoutedHedge>,
    /// A non-classical candidate carried from an earlier cycle, re-verified
    /// against this cycle's worlds, and whether it cleared the margin (ADR
    /// 0134 decision 2's later-cycle rule). Recorded, never acted on: see
    /// [`judge_late`] for why no carried candidate can beat the classical
    /// plan of the cycle that judges it. `None` when nothing was carried.
    pub late: Option<LateVerdict>,
}

/// The margin a late non-classical hedge candidate must undercut the
/// classical plan's cost by to replace it (decision 33.306; ADR 0134
/// decision 2). **Unit: a dimensionless fraction of the classical plan's
/// cost** — 0.01 is one percent of that cost, so a candidate replaces only
/// when its cost is below 0.99 of the classical plan's. The figure is the
/// promotion threshold `qip_quantum::foundry::Foundry::platform` declares for
/// the one family the compute router holds (`PortfolioAllocation`). A tie
/// never beats the baseline (ADR 0006).
pub const HEDGE_REPLACEMENT_MARGIN: f64 = 0.01;

/// What the hedge job is submitted to: the platform's compute router in
/// production ([`qip_optimization_engine::router::ComputeRouter`]), so the
/// arms a deployment attaches are the arms the hedge job sees. A trait only
/// so a test can stand in a router that errs or answers malformed.
pub trait HedgeRouter {
    fn route(
        &self,
        problem: &qip_optimization_engine::problem::PortfolioProblem,
    ) -> Result<qip_optimization_engine::router::RoutingDecision>;
}

impl HedgeRouter for qip_optimization_engine::router::ComputeRouter {
    fn route(
        &self,
        problem: &qip_optimization_engine::problem::PortfolioProblem,
    ) -> Result<qip_optimization_engine::router::RoutingDecision> {
        self.solve(problem)
    }
}

/// A non-classical hedge candidate held for a later cycle: the portfolio a
/// router arm other than the classical baseline chose, as signed units per
/// object id, and the cycle it was offered in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LateHedge {
    pub from_cycle: u64,
    pub solver: String,
    pub proposal: Vec<(String, f64)>,
}

/// What became of a carried candidate in this cycle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LateVerdict {
    pub from_cycle: u64,
    pub solver: String,
    pub verdict: qip_risk::hedge_search::ProposalVerdict,
}

/// ADR 0134 decision 2's later-cycle rule. A carried candidate is judged
/// only in a cycle *after* the one it was offered in — the cycle that asked
/// acts on its classical answer — and it is re-verified against *this*
/// cycle's worlds, never the ones it was found against. Its verdict says
/// whether it undercuts the classical cost by more than
/// [`HEDGE_REPLACEMENT_MARGIN`]; a carried candidate with no classical plan
/// to beat beats nothing (`verify_proposal` reads `None` as not beaten).
///
/// **The verdict is recorded and never acted on, because a carried
/// candidate cannot beat the classical plan of the cycle that judges it.**
/// A carried proposal is one single-leg option at a whole number of lots
/// ([`route_hedge_choice`] maps the router's answer back to
/// [`qip_risk::hedge_search::single_leg_options`]). The classical search of
/// the judging cycle runs over the same candidates and worlds and evaluates
/// every single leg at its exact minimum whole-lot size (`solve_single`'s
/// `ceil`), so a cheaper protecting size of the same instrument does not
/// exist, and a leg's cost rises with its size. The cheapest plan that
/// protects every failing world is therefore already the classical plan, and
/// `beats_classical` can only be true against an incumbent the search did
/// not produce. `plan_routed` once replaced the classical plan on such a
/// verdict; no input reaches that branch, so it was removed rather than
/// kept as a path that reads as live and is not (reader, 2026-12-12). What
/// would make it reachable: a classical search that stops short of the
/// exact single-leg minimum, or a router job over plans the classical search
/// does not enumerate. Either is an ADR 0134 question, not a tuning.
pub fn judge_late(
    late: &LateHedge,
    cycle: u64,
    worlds: &[ForecastWorld],
    candidates: &[qip_risk::hedge_search::HedgeCandidate],
    objective: &HedgeObjective,
    classical: Option<&qip_risk::hedge_search::HedgeSolution>,
) -> Result<LateVerdict> {
    use qip_risk::hedge_search::ProposalVerdict;
    let verdict = if late.from_cycle >= cycle {
        ProposalVerdict::Refused {
            reason: format!(
                "offered in cycle {}, judged in cycle {cycle}: a non-classical candidate may only \
                 replace the classical plan in a later cycle",
                late.from_cycle
            ),
        }
    } else {
        let proposal: Vec<(qip_core::ObjectId, f64)> = late
            .proposal
            .iter()
            .map(|(id, units)| (qip_core::ObjectId::from_string(id.clone()), *units))
            .collect();
        qip_risk::hedge_search::verify_proposal(
            worlds,
            candidates,
            objective,
            &proposal,
            classical,
            HEDGE_REPLACEMENT_MARGIN,
        )?
    };
    Ok(LateVerdict {
        from_cycle: late.from_cycle,
        solver: late.solver.clone(),
        verdict,
    })
}

/// The hedge-portfolio choice as the compute router answered it.
///
/// Formulated over the candidates that protect every failing world on their
/// own at their exact single-leg size ([`qip_risk::hedge_search::single_leg_options`]):
/// one binary per option, exactly one chosen (cardinality one, fully
/// invested), each option's expected return its cost negated, so the router's
/// minimum is the cheapest admissible single leg. The router always computes
/// its classical baseline; a non-classical arm, where one is attached, may
/// only offer a candidate, and whatever it chooses is mapped back to a hedge
/// portfolio and verified by [`qip_risk::hedge_search::verify_proposal`]
/// against the worlds the classical search ran on. Nothing here replaces the
/// classical plan in this cycle (ADR 0134 decision 2: the classical answer is
/// what the cycle acts on; a better candidate may only inform a later one).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoutedHedge {
    /// The job class the router ran: always `optimisation`, the one class
    /// whose answer the router lets reach a decision (R12-QUANT-4063).
    pub job_class: String,
    /// The options formulated, by symbol, in the order submitted.
    pub options: Vec<String>,
    /// The solver whose answer the router returned.
    pub solver: String,
    /// The router's classical baseline objective, always present.
    pub classical_objective: f64,
    /// Why a quantum arm was or was not tried.
    pub quantum_note: String,
    /// The classical verdict on the router's answer.
    pub verdict: qip_risk::hedge_search::ProposalVerdict,
    /// The router's answer, held for a later cycle, when an arm other than
    /// the classical baseline chose it and it verified. Never acted on in the
    /// cycle that asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late: Option<LateHedge>,
}

/// Submit the hedge-portfolio choice to `router` and verify the answer
/// classically. `Ok(None)` when no option protects every failing world
/// (there is nothing to choose between). In production `router` is the
/// platform's own compute router (`Platform::compute_router`), so whatever
/// arms the deployment attached are the arms this job sees; ADR 0150 admits
/// no quantum family for hedge choice without a measured benefit, and on
/// every committed configuration the router answers with its classical
/// baseline.
pub fn route_hedge_choice(
    router: &dyn HedgeRouter,
    worlds: &[ForecastWorld],
    candidates: &[qip_risk::hedge_search::HedgeCandidate],
    objective: &HedgeObjective,
    classical: Option<&qip_risk::hedge_search::HedgeSolution>,
    cycle: u64,
) -> Result<Option<RoutedHedge>> {
    use qip_optimization_engine::problem::{Objective, PortfolioProblem};
    let options = qip_risk::hedge_search::single_leg_options(worlds, candidates, objective)?;
    if options.is_empty() {
        return Ok(None);
    }
    let n = options.len();
    // The money-to-statistic crossing: an option's cost is `Decimal`; the
    // router's objective is an `f64` score, normalised by the dearest option
    // so every coefficient sits in [0, 1] whatever the book's scale.
    let costs: Vec<f64> = options.iter().map(|o| o.measures.cost.to_f64()).collect();
    let dearest = costs.iter().copied().fold(0.0_f64, f64::max);
    let scale = if dearest > 0.0 { dearest } else { 1.0 };
    let returns: Vec<f64> = costs.iter().map(|cost| -cost / scale).collect();
    let symbols: Vec<String> = options
        .iter()
        .map(|option| {
            option
                .legs
                .iter()
                .map(|leg| leg.symbol.clone())
                .collect::<Vec<_>>()
                .join("+")
        })
        .collect();
    let problem = PortfolioProblem::new(symbols.clone(), vec![vec![0.0; n]; n])?
        .with_objective(Objective::MeanVariance)
        .with_expected_returns(returns)
        .with_risk_aversion(0.0)
        .with_bounds(vec![0.0; n], vec![1.0; n])
        .fully_invested(1.0)
        .with_cardinality(1);
    let decision = router.route(&problem)?;
    let chosen: Vec<usize> = decision
        .weights
        .iter()
        .enumerate()
        .filter(|(_, weight)| **weight > 0.5)
        .map(|(index, _)| index)
        .collect();
    let mut carried: Vec<(String, f64)> = Vec::new();
    let verdict = match chosen.as_slice() {
        [index] => {
            let proposal: Vec<(qip_core::ObjectId, f64)> = options[*index]
                .legs
                .iter()
                .map(|leg| {
                    let units = leg.quantity.to_f64();
                    let signed = match leg.side {
                        LegSide::Buy => units,
                        LegSide::Sell => -units,
                    };
                    (leg.object_id.clone(), signed)
                })
                .collect();
            carried = proposal
                .iter()
                .map(|(id, units)| (id.as_str().to_string(), *units))
                .collect();
            qip_risk::hedge_search::verify_proposal(
                worlds,
                candidates,
                objective,
                &proposal,
                classical,
                HEDGE_REPLACEMENT_MARGIN,
            )?
        }
        other => qip_risk::hedge_search::ProposalVerdict::Refused {
            reason: format!(
                "the router chose {} option(s) where the job asks for exactly one; its answer \
                 is not a hedge portfolio",
                other.len()
            ),
        },
    };
    Ok(Some(RoutedHedge {
        job_class: qip_quantum::foundry::JobClass::Optimisation
            .name()
            .to_string(),
        options: symbols,
        solver: decision.chosen.as_str().to_string(),
        classical_objective: decision.classical_objective,
        quantum_note: decision.quantum_note,
        // Held for a later cycle only when an arm other than the classical
        // baseline's three chose it: a classical answer is already what the
        // classical search computed, and carrying it would be the baseline
        // replacing itself.
        late: (!matches!(
            decision.chosen,
            qip_optimization_engine::router::Solver::QuadraticProgram
                | qip_optimization_engine::router::Solver::SimulatedAnnealing
                | qip_optimization_engine::router::Solver::ExactEnumeration
        ) && matches!(
            verdict,
            qip_risk::hedge_search::ProposalVerdict::Verified { .. }
        ))
        .then(|| LateHedge {
            from_cycle: cycle,
            solver: decision.chosen.as_str().to_string(),
            proposal: carried,
        }),
        verdict,
    }))
}

impl HedgeBrainReport {
    /// The DECIDE line, never empty.
    pub fn summary(&self) -> String {
        let axes = format!(
            "the hedge brain read {} of {} axes",
            self.survey.measured().len(),
            ExposureSurvey::AXES.len()
        );
        if let Some(refused) = &self.refused {
            return format!("{axes} and searched nothing: {refused}");
        }
        match &self.search {
            None => format!("{axes}; the book was not stressed, so no world needs protecting"),
            Some(search) => format!("{axes}; {}", search.summary()),
        }
    }
}

/// The library's shocks by scenario name, as (factor, magnitude).
fn library_shocks() -> BTreeMap<String, Vec<(String, f64)>> {
    qip_contracts::scenario::standard_library()
        .into_iter()
        .map(|scenario| {
            (
                scenario.name,
                scenario
                    .shocks
                    .into_iter()
                    .map(|shock| (shock.factor, shock.magnitude))
                    .collect(),
            )
        })
        .collect()
}

/// Run the Hedge Brain once. Deterministic: the same inputs choose the same
/// plan to the digit, and nothing here reads a clock or a model.
pub fn plan(inputs: &HedgeBrainInputs<'_>) -> HedgeBrainReport {
    plan_routed(
        inputs,
        &qip_optimization_engine::router::ComputeRouter::classical(inputs.cycle),
        None,
    )
}

/// [`plan`] with the hedge job submitted to `router` — the platform's
/// compute router in production — and `late`, a non-classical candidate an
/// earlier cycle's router offered, judged under [`judge_late`]. The plan
/// acted on is the classical search's unless `late` replaces it.
pub fn plan_routed(
    inputs: &HedgeBrainInputs<'_>,
    router: &dyn HedgeRouter,
    late: Option<&LateHedge>,
) -> HedgeBrainReport {
    let state = inputs.state;
    let axis = |name: &str| -> BTreeMap<String, Decimal> {
        state
            .axis_exposures
            .get(name)
            .map(|buckets| buckets.iter().map(|(k, v)| (k.clone(), *v)).collect())
            .unwrap_or_default()
    };
    let held: Vec<String> = state.position_notionals.keys().cloned().collect();
    let delta = state
        .position_notionals
        .values()
        .fold(Decimal::ZERO, |sum, notional| sum + *notional);
    let equity = inputs.equity.to_f64();
    let tail: BTreeMap<String, f64> = inputs
        .stress
        .map(|stress| {
            worlds_of(stress, 1.0)
                .into_iter()
                .map(|(name, pnl)| (name, -pnl))
                .collect()
        })
        .unwrap_or_default();
    let (gamma, vega) = book_option_greeks(state, inputs.universe);
    let (correlation, pair_correlations) = correlations(&held, inputs.price_history);
    let survey = ExposureSurvey {
        drivers: axis(CAUSAL_DRIVER_AXIS),
        factors: axis(FACTOR_AXIS),
        greeks: BookGreeks { delta, gamma, vega },
        liquidity: state.days_to_liquidate.clone(),
        correlation,
        pair_correlations,
        funding: inputs.funding,
        counterparty: axis(COUNTERPARTY_AXIS),
        tail,
    };
    let mut report = HedgeBrainReport {
        declared: inputs.declarations.len(),
        survey,
        search: None,
        plan: None,
        unresolved: Vec::new(),
        refused: None,
        routed: None,
        late: None,
    };
    let Some(stress) = inputs.stress else {
        return report;
    };
    if !(equity.is_finite() && equity > 0.0) {
        report.refused = Some("the book has no positive equity to measure a floor against".into());
        return report;
    }
    let mut library = library_shocks();
    // The adversarial world is composed from the library's own factors and
    // carries its shocks, so a candidate's move in it is computable. Leaving
    // it out made every candidate `DoesNotProtect` it, and since the search
    // must protect every failing world, a book whose adversarial sequence
    // breached could never be planned a hedge at all.
    if let Some(scenario) = &stress.adversarial {
        library.insert(
            scenario.name.clone(),
            scenario
                .shocks
                .iter()
                .map(|shock| (shock.factor.clone(), shock.magnitude))
                .collect(),
        );
    }
    let mut candidates = Vec::new();
    for declaration in inputs.declarations {
        match declaration.resolve(inputs.universe, inputs.snapshot, &library) {
            Ok(candidate) => candidates.push(candidate),
            Err(error) => report.unresolved.push(error.message().to_string()),
        }
    }
    // The hedge map (R12-MESH-7143): a candidate is admitted to the search
    // only if its class is one the registry names as an offset for some
    // class the book holds. Fail closed on both sides — a held instrument the
    // catalogue does not know, or a held class the registry does not record,
    // permits nothing — because a hedge in a class the platform could never
    // take is coverage on paper and exposure in fact.
    let (permitted, held_classes) =
        permitted_hedge_classes(&held, inputs.universe, inputs.hedge_map);
    candidates.retain(|candidate| {
        let class = inputs
            .universe
            .get(&candidate.object_id)
            .map(|record| record.asset_class);
        match class {
            Some(class) if permitted.contains(&class) => true,
            Some(class) => {
                report.unresolved.push(format!(
                    "hedge candidate {} is {}, which the hedge map names as an offset for none \
                     of the classes the book holds ({}); it is left out of the search",
                    candidate.symbol,
                    class.as_str(),
                    classes_named(&held_classes)
                ));
                false
            }
            None => {
                report.unresolved.push(format!(
                    "hedge candidate {} is not in the catalogue, so its class is unknown and the \
                     hedge map cannot admit it",
                    candidate.symbol
                ));
                false
            }
        }
    });
    let worlds: Vec<ForecastWorld> = worlds_of(stress, equity)
        .into_iter()
        .map(|(name, book_pnl)| ForecastWorld {
            name,
            probability: 1.0,
            book_pnl,
        })
        .collect();
    let objective = HedgeObjective {
        survival_floor: inputs.tolerance * equity,
        budget: inputs.hedge_capacity,
        max_volume_share: MAX_VOLUME_SHARE,
        max_unwind_days: MAX_UNWIND_DAYS,
        holding_days: HOLDING_DAYS,
    };
    let search = match qip_risk::hedge_search::search(&worlds, &candidates, &objective) {
        Ok(search) => search,
        Err(error) => {
            report.refused = Some(error.message().to_string());
            return report;
        }
    };
    // ADR 0134 decision 2: the classical search above is the answer this
    // cycle acts on; the same choice goes to the compute router as an
    // optimisation job, and its answer is verified classically and recorded.
    // A router failure is recorded, never allowed to take the classical plan
    // down with it.
    // A book that survives every world has no single-leg option, and
    // `route_hedge_choice` returns before asking the router; that early
    // return is the one guard, and a second one here could never fire.
    match route_hedge_choice(
        router,
        &worlds,
        &candidates,
        &objective,
        search.plan.as_ref(),
        inputs.cycle,
    ) {
        Ok(routed) => report.routed = routed,
        Err(error) => {
            report.unresolved.push(format!(
                "the compute router could not answer the hedge job: {}",
                error.message()
            ));
        }
    }
    // ADR 0134 decision 2's later-cycle rule: a candidate an earlier cycle's
    // router offered is re-verified against this cycle's worlds and its
    // verdict recorded. The plan acted on is the classical one: `judge_late`
    // says why no carried candidate can beat it. A failure to judge is
    // recorded the same way.
    if let Some(late) = late {
        match judge_late(
            late,
            inputs.cycle,
            &worlds,
            &candidates,
            &objective,
            search.plan.as_ref(),
        ) {
            Ok(verdict) => report.late = Some(verdict),
            Err(error) => report.unresolved.push(format!(
                "a carried hedge candidate could not be judged: {}",
                error.message()
            )),
        }
    }
    if let Some(solution) = &search.plan {
        match contract(solution, &search, inputs) {
            Ok(plan) => report.plan = Some(plan),
            Err(error) => {
                report.refused = Some(format!(
                    "the search chose a plan the HedgePlan contract refuses: {}",
                    error.message()
                ));
            }
        }
    }
    report.search = Some(search);
    report
}

/// The chosen plan as the §24.9 contract, so a reader of the log holds the
/// whole record — exposures, protected scenarios, instruments, cost,
/// liquidity and the way back out — and not a fragment of it.
fn contract(
    solution: &qip_risk::hedge_search::HedgeSolution,
    search: &HedgeSearch,
    inputs: &HedgeBrainInputs<'_>,
) -> Result<HedgePlan> {
    let equity = inputs.equity.to_f64();
    let exposures = search
        .protected
        .iter()
        .filter_map(|world| {
            let loss = inputs
                .stress
                .and_then(|stress| {
                    worlds_of(stress, equity)
                        .into_iter()
                        .find(|(n, _)| n == world)
                })
                .map(|(_, pnl)| pnl)?;
            // The money crossing for the contract's exposure: the world's
            // book P&L is an `f64` statistic, the contract carries money.
            Decimal::from_f64(loss)
                .filter(|amount| !amount.is_zero())
                .map(|amount| PlanExposure {
                    risk_factor: format!("world:{world}"),
                    amount,
                })
        })
        .collect();
    let days = solution.measures.liquidity_decay_days;
    let time_to_exit = Duration::from_secs((days * 86_400.0).ceil().max(1.0) as i64);
    HedgePlan::new(HedgePlanFields {
        schema_version: HedgePlanFields::SCHEMA_VERSION,
        plan_id: format!("hedge-plan-{}", inputs.cycle),
        exposures,
        scenarios_protected: search.protected.clone(),
        instruments: solution
            .legs
            .iter()
            .map(|leg| PlanInstrument {
                instrument: leg.object_id.as_str().to_string(),
                venue: VenueId::new(leg.venue.clone()),
                side: match leg.side {
                    LegSide::Buy => PlanSide::Buy,
                    LegSide::Sell => PlanSide::Sell,
                },
                quantity: leg.quantity,
            })
            .collect(),
        cost: solution.measures.cost,
        liquidity: HedgeLiquidity {
            max_adv_share_bp: (MAX_VOLUME_SHARE * 10_000.0).round() as u32,
            time_to_exit,
        },
        rollback: HedgeRollback {
            trigger: format!(
                "every protected world's unhedged loss is back inside the {:.0}% survival floor",
                inputs.tolerance * 100.0
            ),
            steps: solution
                .legs
                .iter()
                .map(|leg| {
                    format!(
                        "{} {} {} at {}",
                        match leg.side {
                            LegSide::Buy => "sell",
                            LegSide::Sell => "buy back",
                        },
                        leg.quantity,
                        leg.symbol,
                        leg.venue
                    )
                })
                .collect(),
        },
    })
}

/// The journal record of one Hedge Brain run.
///
/// Filed under [`Topic::RiskEvaluated`], as `HedgeSurveyed` is: a plan is a
/// risk evaluation, and nothing refuses or submits an order on it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HedgePlanned {
    pub cycle: u64,
    pub at: Timestamp,
    pub summary: String,
    pub survey: ExposureSurvey,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<HedgePlan>,
    #[serde(default)]
    pub protected: Vec<String>,
    #[serde(default)]
    pub refusals: Vec<SearchRefusal>,
    #[serde(default)]
    pub unresolved: Vec<String>,
    /// The six §14.1 measures of the chosen plan (R12-RISK-4109) — cost,
    /// basis risk, convexity, liquidity decay, counterparty risk and unwind
    /// feasibility — as the search computed them. The §24.9 contract carries
    /// only cost and liquidity, so without this a reader of the log could
    /// not check the other four the choice was made on. `None` when no plan
    /// was chosen; omitted then, so a record without one reads as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measures: Option<qip_risk::hedge_search::HedgeMeasures>,
    /// The hedge job as the compute router answered it and the classical
    /// verdict on that answer (ADR 0134 decision 2), so a reader of the log
    /// can see the router ran and that its answer did not replace the plan
    /// above. Omitted when no job was routed, so older records read as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routed: Option<RoutedHedge>,
    /// A candidate an earlier cycle's router offered, judged this cycle
    /// (ADR 0134 decision 2's later-cycle rule). Recorded, never acted on.
    /// Omitted when nothing was carried, so older records read as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub late: Option<LateVerdict>,
}

impl HedgePlanned {
    /// The record for a report, or `None` when nothing needed protecting and
    /// nothing was refused — a record saying "nothing" every cycle is one
    /// nobody reads, and the stage line says it.
    pub fn of(report: &HedgeBrainReport, cycle: u64, at: Timestamp) -> Option<Self> {
        let protected = report
            .search
            .as_ref()
            .map(|search| search.protected.clone())
            .unwrap_or_default();
        let refusals = report
            .search
            .as_ref()
            .map(|search| search.refusals.clone())
            .unwrap_or_default();
        // A failing world with no candidate declared at all is said on the
        // DECIDE line every cycle and journalled never: it is the standing
        // configuration, not this cycle's finding, and a record repeating it
        // each cycle is one nobody reads. Once a candidate is declared, a
        // failing world is a finding whether or not anything protects it.
        // A carried candidate judged this cycle is a finding too, whether or
        // not the book still fails a world: the verdict exists nowhere else,
        // and a record withheld because the book recovered would leave the
        // later-cycle rule's only evidence unwritten.
        let finding = (report.declared > 0 && !protected.is_empty())
            || report.refused.is_some()
            || !report.unresolved.is_empty()
            || report.late.is_some();
        finding.then(|| Self {
            cycle,
            at,
            summary: report.summary(),
            survey: report.survey.clone(),
            plan: report.plan.clone(),
            protected,
            refusals,
            unresolved: report.unresolved.clone(),
            measures: report
                .search
                .as_ref()
                .and_then(|search| search.plan.as_ref())
                .map(|solution| solution.measures.clone()),
            routed: report.routed.clone(),
            late: report.late.clone(),
        })
    }
}

impl EventBody for HedgePlanned {
    const TOPIC: Topic = Topic::RiskEvaluated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("hedge-plan:{}", self.cycle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qip_core::dec;

    /// R12-RISK-4095: the gamma and vega rows carry the book's convexity in
    /// the units the two convexity limits read — absolute gamma, absolute
    /// vega over equity — and a book holding an instrument with no Greeks is
    /// unmeasured, naming it, never zero.
    ///
    /// Mutations: drop `.abs()` from either figure (the signed short-gamma
    /// figure is negative and `assess` refuses it, so the row reads
    /// `unmeasured`); drop the division by equity (vega reads 1500, not 0.015).
    #[test]
    fn the_gamma_and_vega_rows_measure_the_books_convexity_and_refuse_an_unpriced_one() {
        let row = |findings: &[crate::cycle::ExposureFinding], name: &str| {
            findings
                .iter()
                .find(|found| found.exposure == name)
                .cloned()
                .unwrap_or_else(|| panic!("no {name} row"))
        };
        let positions = BTreeMap::new();
        let measured = market_exposure_findings(
            &[],
            &positions,
            None,
            100_000.0,
            Ok(qip_risk::limits::BookConvexity {
                gamma: -42.0,
                vega: -1_500.0,
            }),
        );
        let gamma = row(&measured, "gamma");
        assert_eq!(gamma.figure, Some(42.0), "{}", gamma.detail);
        assert_eq!(gamma.verdict, "unbounded");
        let vega = row(&measured, "vega");
        assert_eq!(vega.figure, Some(0.015), "{}", vega.detail);
        assert_eq!(vega.verdict, "unbounded");

        let unpriced = market_exposure_findings(
            &[],
            &positions,
            None,
            100_000.0,
            Err("OPT-NO-GREEKS".to_string()),
        );
        for name in ["gamma", "vega"] {
            let found = row(&unpriced, name);
            assert_eq!(found.figure, None, "{name}");
            assert_eq!(found.verdict, "unmeasured", "{name}");
            assert!(
                found.detail.contains("for OPT-NO-GREEKS,"),
                "{name}: {}",
                found.detail
            );
        }
    }

    fn at() -> Timestamp {
        Timestamp::from_secs(1_760_000_000)
    }

    /// The worlds as the Hedge Brain reads them: each is a tail world and a
    /// world, so the gap exposure and the search both see it.
    fn stress(worlds: &[(&str, f64)]) -> StressedBook {
        let losses: Vec<WorldLoss> = worlds
            .iter()
            .map(|(name, loss)| WorldLoss {
                scenario: (*name).to_string(),
                loss_fraction: *loss,
            })
            .collect();
        StressedBook {
            worlds: StressedWorlds {
                worlds: losses.clone(),
            },
            tail: losses,
            adversarial: None,
        }
    }

    /// The view the platform hands the Hedge Brain is the report's own worlds,
    /// its tail worlds among them, and not the worlds it only reports.
    ///
    /// Mutations: leave `tail` empty in `hedge_view` and the tail assertion
    /// fails; chain the advisory worlds into `worlds` and the exclusion fails.
    #[test]
    fn the_hedge_view_carries_the_worlds_and_the_tail_and_not_the_advisory_ones() {
        use crate::platform::StressReport;
        use crate::tail::TailWorld;
        let world = |name: &str, loss: f64| TailWorld {
            scenario: name.to_string(),
            at: at(),
            loss_fraction: loss,
            loss: loss * 1_000_000.0,
            unmeasured: Vec::new(),
            detail: String::new(),
        };
        let report = StressReport {
            at: at(),
            scenarios: Vec::new(),
            modelled_positions: 0,
            unmodelled_positions: 0,
            decomposition: None,
            adversarial: None,
            causal: Vec::new(),
            causal_drivers: 0,
            causal_drivers_unconnected: 0,
            episodes: Vec::new(),
            tail_worlds: vec![world("gap-move", 0.3), world("venue-outage", 0.1)],
            advisory_worlds: vec![world("synthetic-joint", 0.9)],
            advisory_reserve: None,
        };
        let view = report.hedge_view();
        let names: Vec<&str> = view
            .worlds
            .worlds
            .iter()
            .map(|w| w.scenario.as_str())
            .collect();
        assert_eq!(names, ["gap-move", "venue-outage"], "{view:?}");
        assert_eq!(view.tail.len(), 2, "the tail worlds are not in the view");
        assert!(
            !names.contains(&"synthetic-joint"),
            "a world the report only advises was handed to the search"
        );
        assert!(view.adversarial.is_none());
    }

    /// `hedge.rs` names no `StressReport` above its test module: the Hedge
    /// Brain reads `StressedBook`, the data the platform builds from it.
    ///
    /// Mutation: re-add `use crate::platform::StressReport;` above the tests.
    #[test]
    fn the_hedge_brain_names_no_stress_report_outside_its_tests() {
        let source = include_str!("hedge.rs");
        let shipped = source.split("#[cfg(test)]").next().unwrap_or(source);
        for line in shipped.lines() {
            let code = line.split("//").next().unwrap_or("");
            assert!(
                !code.contains("StressReport"),
                "hedge.rs names StressReport outside its tests: {line}"
            );
        }
    }

    fn state() -> RiskState {
        let mut state = RiskState {
            equity: dec!("1000000"),
            ..RiskState::default()
        };
        state
            .position_notionals
            .insert("obj-AAA".to_string(), dec!("800000"));
        state
            .position_notionals
            .insert("obj-BBB".to_string(), dec!("-200000"));
        state.days_to_liquidate.insert("obj-AAA".to_string(), 2.0);
        state
    }

    /// R12-RISK-4105: the survey reads every axis §14.1 lists, and names the
    /// two Greeks it cannot measure rather than reporting them flat.
    /// Mutation: drop the `correlation` assignment (set `None`) and the
    /// measured list shrinks.
    #[test]
    fn the_survey_reads_every_listed_axis_and_names_what_it_cannot_measure() {
        let history = BTreeMap::from([
            (
                "obj-AAA".to_string(),
                vec![100.0, 101.0, 99.0, 102.0, 103.0],
            ),
            ("obj-BBB".to_string(), vec![50.0, 50.4, 49.6, 51.0, 51.2]),
        ]);
        let stress = stress(&[("venue-outage", 0.12)]);
        let registry = AssetClassRegistry::shipped().expect("the shipped registry");
        let report = plan(&HedgeBrainInputs {
            declarations: &[],
            hedge_map: &registry,
            universe: &Universe::new(),
            snapshot: &MarketSnapshot::new(at()),
            state: &state(),
            stress: Some(&stress),
            price_history: &history,
            equity: dec!("1000000"),
            hedge_capacity: dec!("50000"),
            funding: dec!("25000"),
            tolerance: 0.20,
            cycle: 7,
            at: at(),
        });
        assert_eq!(report.survey.measured().len(), ExposureSurvey::AXES.len());
        assert_eq!(report.survey.greeks.delta, dec!("600000"));
        assert!(report.survey.correlation.is_some());
        assert_eq!(report.survey.unmeasured(), vec!["gamma", "vega"]);
        assert_eq!(report.survey.tail.get("venue-outage"), Some(&0.12));
        assert_eq!(report.survey.funding, dec!("25000"));
        // The book survives the one world at the 20% floor: nothing to plan.
        assert!(
            report
                .search
                .as_ref()
                .is_some_and(|s| s.protected.is_empty())
        );
        assert!(report.plan.is_none());
    }

    fn catalogued(symbols: &[(&str, qip_financial::asset_class::InstrumentType)]) -> Universe {
        use qip_financial::asset_class::Sector;
        use qip_financial::costs::LiquidityProfile;
        use qip_financial::quality::Provenance;
        let mut universe = Universe::new();
        for (symbol, kind) in symbols {
            universe
                .insert(
                    qip_financial::object::FinancialObject::builder(
                        ObjectId::from_string(format!("obj-{symbol}")),
                        *symbol,
                        *kind,
                        LiquidityProfile::listed(Decimal::from_int(1_000_000), 5.0),
                    )
                    .venue("XNAS")
                    .geography("US")
                    .sector(Sector::Financials)
                    .provenance(Provenance::synthetic("catalogue", at()))
                    .build(at())
                    .expect("a record"),
                )
                .expect("a catalogue entry");
        }
        universe
    }

    fn survey_over(universe: &Universe, history: &BTreeMap<String, Vec<f64>>) -> ExposureSurvey {
        let stress = stress(&[("venue-outage", 0.12)]);
        let registry = AssetClassRegistry::shipped().expect("the shipped registry");
        plan(&HedgeBrainInputs {
            declarations: &[],
            hedge_map: &registry,
            universe,
            snapshot: &MarketSnapshot::new(at()),
            state: &state(),
            stress: Some(&stress),
            price_history: history,
            equity: dec!("1000000"),
            hedge_capacity: dec!("50000"),
            funding: dec!("25000"),
            tolerance: 0.20,
            cycle: 7,
            at: at(),
        })
        .survey
    }

    /// R12-RISK-4105: a book held entirely in linear instruments has a
    /// measured zero gamma and vega; one holding anything the catalogue gives
    /// no sensitivities for, or an instrument the catalogue does not know,
    /// has neither, so a flat reading is never offered for convexity nobody
    /// measured. Mutations: report `None` for a linear book (the first
    /// assertion fails); admit `Option` in `is_linear` (the second fails);
    /// skip the catalogue lookup (the unknown-instrument assertion fails).
    #[test]
    fn a_linear_book_has_a_measured_zero_gamma_and_vega_and_anything_else_has_none() {
        use qip_financial::asset_class::InstrumentType;
        let history = BTreeMap::new();
        let linear = catalogued(&[
            ("AAA", InstrumentType::CommonStock),
            ("BBB", InstrumentType::ExchangeTradedFund),
        ]);
        let survey = survey_over(&linear, &history);
        assert_eq!(survey.greeks.gamma, Some(0.0));
        assert_eq!(survey.greeks.vega, Some(0.0));
        assert!(
            survey
                .unmeasured()
                .iter()
                .all(|g| *g != "gamma" && *g != "vega")
        );

        for convex in [
            InstrumentType::Option,
            InstrumentType::VarianceSwap,
            InstrumentType::VolatilityIndexFuture,
            InstrumentType::ConvertibleBond,
            InstrumentType::HedgeFund,
            InstrumentType::EventContract,
        ] {
            assert!(!is_linear(convex), "{convex:?} is not known to be linear");
        }
        assert!(is_linear(InstrumentType::CommonStock), "premise");

        // A catalogued hedge-fund holding is something the catalogue gives no
        // sensitivities for: known to it and still not known to be linear.
        let swap = catalogued(&[
            ("AAA", InstrumentType::CommonStock),
            ("BBB", InstrumentType::HedgeFund),
        ]);
        let survey = survey_over(&swap, &history);
        assert_eq!(
            survey.greeks.gamma, None,
            "a hedge-fund holding is not known to be linear"
        );
        assert_eq!(survey.greeks.vega, None);

        let unknown = catalogued(&[("AAA", InstrumentType::CommonStock)]);
        let survey = survey_over(&unknown, &history);
        assert_eq!(survey.greeks.gamma, None, "obj-BBB is not in the catalogue");
        assert_eq!(survey.greeks.vega, None);
        assert_eq!(survey.unmeasured()[..2], ["gamma", "vega"]);
    }

    /// R12-RISK-4105: the survey names which pair is correlated, not only the
    /// mean. Three held names, two moving together and one against them: the
    /// mean sits between the pairs and names no one, the pair list puts the
    /// co-moving pair first at +1 and the opposed pairs at -1. Mutations:
    /// leave `pair_correlations` empty (the premise fails); sort ascending
    /// (the strongest pair is no longer first).
    #[test]
    fn the_survey_reports_each_correlated_pair_and_not_only_their_mean() {
        let up = |scale: f64| -> Vec<f64> {
            [100.0, 101.0, 99.0, 102.0, 100.0, 103.0]
                .iter()
                .map(|p| p * scale)
                .collect()
        };
        let down: Vec<f64> = [100.0, 99.0, 101.0, 98.0, 100.0, 97.0].to_vec();
        let history = BTreeMap::from([
            ("obj-AAA".to_string(), up(1.0)),
            ("obj-BBB".to_string(), up(0.5)),
            ("obj-CCC".to_string(), down),
        ]);
        let mut book = state();
        book.position_notionals
            .insert("obj-CCC".to_string(), dec!("100000"));
        let stress = stress(&[("venue-outage", 0.12)]);
        let registry = AssetClassRegistry::shipped().expect("the shipped registry");
        let survey = plan(&HedgeBrainInputs {
            declarations: &[],
            hedge_map: &registry,
            universe: &Universe::new(),
            snapshot: &MarketSnapshot::new(at()),
            state: &book,
            stress: Some(&stress),
            price_history: &history,
            equity: dec!("1000000"),
            hedge_capacity: dec!("50000"),
            funding: dec!("25000"),
            tolerance: 0.20,
            cycle: 7,
            at: at(),
        })
        .survey;
        assert_eq!(survey.pair_correlations.len(), 3, "premise: three pairs");
        let first = &survey.pair_correlations[0];
        assert_eq!((first.a.as_str(), first.b.as_str()), ("obj-AAA", "obj-BBB"));
        assert!((first.correlation - 1.0).abs() < 1e-9, "{first:?}");
        assert!(
            survey.pair_correlations[1..]
                .iter()
                .all(|pair| pair.correlation < -0.5),
            "{:?}",
            survey.pair_correlations
        );
        let mean = survey.correlation.expect("a mean over three pairs");
        assert!(mean.abs() < 0.5, "the mean {mean} must hide the pairs");
    }

    fn listed_record(
        id: &str,
        symbol: &str,
        kind: qip_financial::asset_class::InstrumentType,
    ) -> qip_financial::object::FinancialObject {
        use qip_financial::asset_class::Sector;
        use qip_financial::costs::LiquidityProfile;
        use qip_financial::quality::Provenance;
        qip_financial::object::FinancialObject::builder(
            ObjectId::from_string(id),
            symbol,
            kind,
            LiquidityProfile::listed(Decimal::from_int(1_000_000), 5.0),
        )
        .venue("XNAS")
        .geography("US")
        .sector(Sector::Financials)
        .provenance(Provenance::synthetic("catalogue", at()))
        .build(at())
        .expect("a listed record")
    }

    fn hedge_record() -> qip_financial::object::FinancialObject {
        listed_record(
            "obj-HDG",
            "HDG",
            qip_financial::asset_class::InstrumentType::CommonStock,
        )
    }

    /// A sovereign bond the catalogue knows, so its class is read as fixed
    /// income rather than guessed; the builder refuses a bond with no maturity.
    fn bond_record() -> qip_financial::object::FinancialObject {
        use qip_financial::asset_class::InstrumentType;
        use qip_financial::costs::LiquidityProfile;
        use qip_financial::extensions::{
            BondDetails, CouponFrequency, CreditRating, DayCount, Extension, Seniority,
        };
        use qip_financial::quality::Provenance;
        qip_financial::object::FinancialObject::builder(
            ObjectId::from_string("obj-BND"),
            "BND",
            InstrumentType::GovernmentBond,
            LiquidityProfile::listed(Decimal::from_int(1_000_000), 5.0),
        )
        .venue("XNAS")
        .geography("US")
        .price(dec!("100"))
        .provenance(Provenance::synthetic("catalogue", at()))
        .extension(Extension::Bond(BondDetails {
            issuer: "Sovereign".into(),
            coupon_rate: 0.04,
            coupon_frequency: CouponFrequency::SemiAnnual,
            maturity: at().saturating_add(qip_core::Duration::from_days(3_650)),
            issue_date: at(),
            face_value: dec!("100"),
            day_count: DayCount::ActualActual,
            seniority: Seniority::SeniorUnsecured,
            credit_rating: Some(CreditRating::Aaa),
            yield_to_maturity: 0.04,
            modified_duration: 8.0,
            convexity: 0.0,
            option_adjusted_spread_bps: 0.0,
            callable: false,
            puttable: false,
            inflation_index: None,
        }))
        .build(at())
        .expect("a sovereign bond record")
    }

    /// The book's two names, as equities the catalogue knows: the hedge map
    /// admits an offset only for a held class it can read.
    fn held_records() -> Vec<qip_financial::object::FinancialObject> {
        use qip_financial::asset_class::InstrumentType;
        vec![
            listed_record("obj-AAA", "AAA", InstrumentType::CommonStock),
            listed_record("obj-BBB", "BBB", InstrumentType::CommonStock),
        ]
    }

    fn priced() -> MarketSnapshot {
        priced_names(&["obj-HDG"])
    }

    fn priced_names(names: &[&str]) -> MarketSnapshot {
        use qip_market::quote::{Trade, TradeCondition};
        let mut snapshot = MarketSnapshot::new(at());
        for name in names {
            snapshot.apply_trade(Trade {
                object_id: ObjectId::from_string(*name),
                venue: "XNAS".into(),
                at: at(),
                capture_time: at(),
                sequence: None,
                price: dec!("100"),
                size: Decimal::from_int(100),
                aggressor: None,
                condition: TradeCondition::Regular,
                trade_id: None,
                quality: Default::default(),
            });
        }
        snapshot
    }

    fn declaration() -> HedgeCandidateDeclaration {
        HedgeCandidateDeclaration {
            instrument: ObjectId::from_string("obj-HDG"),
            venue: "SIM-XNAS".to_string(),
            class: InstrumentClass::Future,
            greeks: Greeks::linear(),
            carry_bps_per_day: 0.5,
            spread_bps: 2.0,
            average_daily_volume: Decimal::from_int(1_000_000),
            counterparty_loss_rate: 0.0,
            basis_volatility: 0.004,
            factor_loadings: BTreeMap::from([("equity".to_string(), 1.0)]),
        }
    }

    /// R12-MESH-7143: the cross-class hedge map steers the search. An equity
    /// book may be offset by an equity or a derivative
    /// (`AssetClassRegistry::shipped`, the Equity record's hedge classes) and
    /// by nothing else, so a government bond declared as a candidate — with
    /// the same loading, carry and depth as the equity hedge, so that only its
    /// class tells them apart — is left out of the search and named, and a
    /// deployment whose only candidate is that bond is planned nothing rather
    /// than a bond. Mutation (run, failed here, restored): `plan` keeping
    /// every resolved candidate in place of `candidates.retain(..)` — the
    /// bond-only report carries a plan, and the first assertion on it fails.
    #[test]
    fn a_hedge_is_drawn_only_from_a_class_the_hedge_map_names() {
        let mut universe = Universe::new();
        universe.insert(hedge_record()).expect("insertable");
        universe.insert(bond_record()).expect("insertable");
        for record in held_records() {
            universe.insert(record).expect("insertable");
        }
        // Premise: the bond really is another class, and the registry's map
        // for the book's class really excludes it.
        let registry = AssetClassRegistry::shipped().expect("the shipped registry");
        assert_eq!(
            universe
                .get(&ObjectId::from_string("obj-BND"))
                .map(|r| r.asset_class),
            Some(AssetClass::FixedIncome)
        );
        let equity_map = registry
            .get(AssetClass::Equity)
            .expect("the shipped registry records equity")
            .hedge_classes();
        assert!(equity_map.contains(&AssetClass::Equity));
        assert!(!equity_map.contains(&AssetClass::FixedIncome));

        let bond = HedgeCandidateDeclaration {
            instrument: ObjectId::from_string("obj-BND"),
            ..declaration()
        };
        let snapshot = priced_names(&["obj-HDG", "obj-BND"]);
        let stress = stress(&[("equity-crash-1987", 0.35)]);
        let book = state();
        let history = BTreeMap::new();
        let inputs = |declarations: &'static [HedgeCandidateDeclaration]| HedgeBrainInputs {
            declarations,
            hedge_map: &registry,
            universe: &universe,
            snapshot: &snapshot,
            state: &book,
            stress: Some(&stress),
            price_history: &history,
            equity: dec!("1000000"),
            hedge_capacity: dec!("100000"),
            funding: Decimal::ZERO,
            tolerance: 0.20,
            cycle: 11,
            at: at(),
        };

        // Only the bond declared: nothing is planned, and the record says why.
        let bond_only: &'static [HedgeCandidateDeclaration] = Box::leak(Box::new([bond.clone()]));
        let report = plan(&inputs(bond_only));
        assert!(
            report.plan.is_none(),
            "a bond was planned as the hedge of an equity book: {:?}",
            report.plan
        );
        assert_eq!(report.unresolved.len(), 1, "{:?}", report.unresolved);
        assert!(
            report.unresolved[0].contains("BND")
                && report.unresolved[0].contains("fixed_income")
                && report.unresolved[0].contains("hedge map")
                && report.unresolved[0].contains("equity"),
            "{}",
            report.unresolved[0]
        );

        // Both declared: the plan is drawn from the equity and the bond is
        // still named as left out, so an operator reading the record sees the
        // candidate they declared and the reason it did nothing.
        let both: &'static [HedgeCandidateDeclaration] = Box::leak(Box::new([declaration(), bond]));
        let report = plan(&inputs(both));
        let planned = report.plan.as_ref().expect("the equity hedge is planned");
        assert!(!planned.instruments.is_empty());
        assert!(
            planned
                .instruments
                .iter()
                .all(|leg| leg.instrument != "obj-BND"),
            "{planned:?}"
        );
        assert_eq!(report.unresolved.len(), 1, "{:?}", report.unresolved);
    }

    /// R12-RISK-4106/4108/4109 through the kernel: a book that fails the
    /// library's 1987 world is planned a hedge whose size comes from that
    /// world's own equity shock — not a declared beta — inside the hedge
    /// capacity, and the plan reaches the log as a validated §24.9
    /// `HedgePlan`. Mutation: resolve the candidate with no `moves` (the
    /// factor loop skipped) and the search refuses it as `DoesNotProtect`.
    #[test]
    fn a_book_failing_a_library_world_is_planned_a_validated_hedge_sized_by_that_world() {
        let mut universe = Universe::new();
        universe.insert(hedge_record()).expect("insertable");
        for record in held_records() {
            universe.insert(record).expect("insertable");
        }
        let stress = stress(&[("equity-crash-1987", 0.35)]);
        let registry = AssetClassRegistry::shipped().expect("the shipped registry");
        let report = plan(&HedgeBrainInputs {
            declarations: &[declaration()],
            hedge_map: &registry,
            universe: &universe,
            snapshot: &priced(),
            state: &state(),
            stress: Some(&stress),
            price_history: &BTreeMap::new(),
            equity: dec!("1000000"),
            hedge_capacity: dec!("100000"),
            funding: Decimal::ZERO,
            tolerance: 0.20,
            cycle: 11,
            at: at(),
        });
        assert!(report.unresolved.is_empty(), "{:?}", report.unresolved);
        assert!(report.refused.is_none(), "{:?}", report.refused);
        let plan = report.plan.as_ref().expect("a plan");
        assert_eq!(
            plan.scenarios_protected,
            vec!["equity-crash-1987".to_string()]
        );
        assert_eq!(plan.instruments.len(), 1);
        assert_eq!(plan.instruments[0].side, PlanSide::Sell);
        // 150,000 to recover at 100 x 0.22 a unit: 6,819 units.
        assert_eq!(plan.instruments[0].quantity, dec!("6819"));
        assert!(plan.cost.is_positive());
        let record = HedgePlanned::of(&report, 11, at()).expect("journalled");
        assert!(record.plan.is_some());

        // The same book with no hedge capacity withheld plans nothing: the
        // budget is the survival waterfall's, not the search's own.
        let starved = super::plan(&HedgeBrainInputs {
            declarations: &[declaration()],
            hedge_map: &registry,
            universe: &universe,
            snapshot: &priced(),
            state: &state(),
            stress: Some(&stress),
            price_history: &BTreeMap::new(),
            equity: dec!("1000000"),
            hedge_capacity: Decimal::ZERO,
            funding: Decimal::ZERO,
            tolerance: 0.20,
            cycle: 11,
            at: at(),
        });
        assert!(starved.plan.is_none());
    }

    /// R12-RISK-9049, ADR 0134 decision 2: the hedge-portfolio choice is
    /// submitted to the compute router as an optimisation job in the same
    /// DECIDE that the classical search answers, the classical plan is the one
    /// acted on, and the router's answer is verified classically and
    /// journalled beside it. Premise first: the classical search planned a
    /// hedge. Then: the router ran the `optimisation` class with its classical
    /// baseline, its answer is a verified portfolio of the declared candidate
    /// that does not beat the classical plan, and the plan the report carries
    /// is the classical search's, leg for leg.
    ///
    /// Mutations: never set `report.routed` in `plan` (the `expect` fails);
    /// read the router's weights with `> 1.5` (nothing is chosen, the verdict
    /// is a refusal); pass the routed verdict's plan to `contract` instead of
    /// the search's (unchanged here, so the last assertion is aimed at the
    /// journal: drop `routed` from `HedgePlanned::of` and it fails).
    #[test]
    fn the_hedge_choice_is_routed_through_the_compute_router_and_the_classical_plan_is_acted_on() {
        let mut universe = Universe::new();
        universe.insert(hedge_record()).expect("insertable");
        for record in held_records() {
            universe.insert(record).expect("insertable");
        }
        let stress = stress(&[("equity-crash-1987", 0.35)]);
        let registry = AssetClassRegistry::shipped().expect("the shipped registry");
        let report = plan(&HedgeBrainInputs {
            declarations: &[declaration()],
            hedge_map: &registry,
            universe: &universe,
            snapshot: &priced(),
            state: &state(),
            stress: Some(&stress),
            price_history: &BTreeMap::new(),
            equity: dec!("1000000"),
            hedge_capacity: dec!("100000"),
            funding: Decimal::ZERO,
            tolerance: 0.20,
            cycle: 11,
            at: at(),
        });
        let search = report.search.as_ref().expect("premise: a search ran");
        let classical = search.plan.as_ref().expect("premise: a classical plan");
        let acted = report.plan.as_ref().expect("premise: the plan acted on");

        let routed = report.routed.as_ref().expect("the hedge job was routed");
        assert_eq!(routed.job_class, "optimisation");
        assert_eq!(routed.options.len(), 1, "{:?}", routed.options);
        assert!(routed.classical_objective.is_finite());
        assert!(
            routed.solver == "exact_enumeration" || routed.solver == "simulated_annealing",
            "the router answered with its classical baseline: {}",
            routed.solver
        );
        match &routed.verdict {
            qip_risk::hedge_search::ProposalVerdict::Verified {
                plan: verified,
                beats_classical,
            } => {
                assert!(!beats_classical, "the router cannot beat the exact search");
                assert!(verified.measures.cost >= classical.measures.cost);
            }
            other => panic!("the router's answer must verify classically: {other:?}"),
        }
        // The plan acted on is the classical search's, leg for leg.
        assert_eq!(acted.instruments.len(), classical.legs.len());
        for (instrument, leg) in acted.instruments.iter().zip(&classical.legs) {
            assert_eq!(instrument.instrument, leg.object_id.as_str());
            assert_eq!(instrument.quantity, leg.quantity);
        }
        let record = HedgePlanned::of(&report, 11, at()).expect("journalled");
        assert_eq!(record.routed.as_ref(), Some(routed));
    }

    fn future(symbol: &str, carry: f64) -> qip_risk::hedge_search::HedgeCandidate {
        qip_risk::hedge_search::HedgeCandidate {
            object_id: ObjectId::from_string(format!("obj-{symbol}")),
            symbol: symbol.into(),
            venue: "SIM".into(),
            class: qip_risk::hedge_search::InstrumentClass::Future,
            price: dec!("100"),
            contract_multiplier: dec!("50"),
            lot_size: dec!("1"),
            greeks: qip_risk::hedge_search::Greeks::linear(),
            carry_bps_per_day: carry,
            spread_bps: 2.0,
            average_daily_volume: dec!("100000"),
            counterparty_loss_rate: 0.0,
            basis_volatility: 0.005,
            moves: BTreeMap::from([(
                "crash".to_string(),
                qip_risk::hedge_search::WorldMove {
                    underlying: -0.20,
                    volatility: 0.0,
                },
            )]),
        }
    }

    fn crash_worlds() -> Vec<ForecastWorld> {
        vec![
            ForecastWorld {
                name: "calm".into(),
                probability: 0.8,
                book_pnl: 20_000.0,
            },
            ForecastWorld {
                name: "crash".into(),
                probability: 0.2,
                book_pnl: -300_000.0,
            },
        ]
    }

    fn crash_objective() -> HedgeObjective {
        HedgeObjective {
            survival_floor: 100_000.0,
            budget: dec!("10000000"),
            max_volume_share: 0.10,
            max_unwind_days: 5.0,
            holding_days: 20.0,
        }
    }

    /// The incumbent's carry at which the candidate's cost is `ratio` of the
    /// incumbent's: cost is affine in carry at a fixed size, so two probes
    /// fix the line.
    fn carry_for_ratio(candidate_cost: f64, ratio: f64) -> f64 {
        let cost_at = |carry: f64| {
            qip_risk::hedge_search::search(
                &crash_worlds(),
                &[future("DEAR", carry)],
                &crash_objective(),
            )
            .expect("searches")
            .plan
            .expect("DEAR protects the crash")
            .measures
            .cost
            .to_f64()
        };
        let (a1, a2) = (cost_at(1.0), cost_at(2.0));
        let slope = a2 - a1;
        let intercept = a1 - slope;
        (candidate_cost / ratio - intercept) / slope
    }

    /// Decision 33.306, ADR 0134 decision 2: a late non-classical candidate
    /// replaces the classical plan only in a later cycle and only past
    /// [`HEDGE_REPLACEMENT_MARGIN`] (a fraction of the classical cost). The
    /// late candidate is CHEAP at its exact size; the classical incumbent is
    /// DEAR, its carry set so CHEAP costs 0.995 of it (inside the margin)
    /// and then 0.985 (past it). Premise: both verify against the cycle's
    /// worlds. Past the margin but offered in the same cycle, it is refused.
    ///
    /// The incumbent here is searched over DEAR alone, which is the only way
    /// to stand up a classical plan a carried candidate can beat: inside
    /// `plan_routed` the search sees CHEAP too, and the next test holds that
    /// it then never beats. So this test is about the verdict's arithmetic,
    /// and the verdict is recorded rather than acted on.
    ///
    /// Mutations: compare `from_cycle > cycle` in `judge_late` (the
    /// same-cycle candidate is verified and beats); pass a margin of zero to
    /// `verify_proposal` there (the 0.995 candidate beats).
    #[test]
    fn a_late_nonclassical_hedge_candidate_is_judged_only_in_a_later_cycle_and_beats_only_past_the_margin()
     {
        let cheap = future("CHEAP", 0.5);
        let cheap_plan = qip_risk::hedge_search::search(
            &crash_worlds(),
            std::slice::from_ref(&cheap),
            &crash_objective(),
        )
        .expect("searches")
        .plan
        .expect("premise: CHEAP protects the crash");
        let late = LateHedge {
            from_cycle: 10,
            solver: "quantum".to_string(),
            proposal: vec![(
                "obj-CHEAP".to_string(),
                -cheap_plan.legs[0].quantity.to_f64(),
            )],
        };
        let judge = |ratio: f64, cycle: u64| {
            let dear = future(
                "DEAR",
                carry_for_ratio(cheap_plan.measures.cost.to_f64(), ratio),
            );
            let incumbent = qip_risk::hedge_search::search(
                &crash_worlds(),
                std::slice::from_ref(&dear),
                &crash_objective(),
            )
            .expect("searches")
            .plan
            .expect("premise: DEAR protects the crash");
            let ratio_seen = cheap_plan.measures.cost.to_f64() / incumbent.measures.cost.to_f64();
            assert!(
                (ratio_seen - ratio).abs() < 1e-3,
                "premise: ratio {ratio_seen}"
            );
            judge_late(
                &late,
                cycle,
                &crash_worlds(),
                &[cheap.clone(), dear],
                &crash_objective(),
                Some(&incumbent),
            )
            .expect("judged")
        };

        let inside = judge(0.995, 11);
        assert!(
            matches!(
                inside.verdict,
                qip_risk::hedge_search::ProposalVerdict::Verified {
                    beats_classical: false,
                    ..
                }
            ),
            "premise: it verifies and only the margin holds it back: {inside:?}"
        );

        let past = judge(0.985, 11);
        match &past.verdict {
            qip_risk::hedge_search::ProposalVerdict::Verified {
                plan,
                beats_classical: true,
            } => assert_eq!(plan.legs[0].symbol, "CHEAP"),
            other => panic!("past the margin it beats: {other:?}"),
        }

        let same_cycle = judge(0.985, 10);
        assert!(matches!(
            same_cycle.verdict,
            qip_risk::hedge_search::ProposalVerdict::Refused { .. }
        ));
    }

    /// A router that answers with whatever it was built with, counting calls.
    struct ScriptedRouter {
        answer: std::result::Result<(qip_optimization_engine::router::Solver, Vec<f64>), String>,
        calls: std::cell::Cell<usize>,
    }

    impl HedgeRouter for ScriptedRouter {
        fn route(
            &self,
            problem: &qip_optimization_engine::problem::PortfolioProblem,
        ) -> Result<qip_optimization_engine::router::RoutingDecision> {
            self.calls.set(self.calls.get() + 1);
            let (solver, mut weights) = self.answer.clone().map_err(Error::unavailable)?;
            weights.resize(problem.dimension(), 0.0);
            Ok(qip_optimization_engine::router::RoutingDecision {
                runs: Vec::new(),
                chosen: solver,
                weights,
                objective: -1.0,
                classical_objective: -1.0,
                rationale: "scripted".to_string(),
                quantum_note: "scripted".to_string(),
                quantum_dispatch: Default::default(),
                compute: None,
                qubo: None,
            })
        }
    }

    fn scripted(
        answer: std::result::Result<(qip_optimization_engine::router::Solver, Vec<f64>), String>,
    ) -> ScriptedRouter {
        ScriptedRouter {
            answer,
            calls: std::cell::Cell::new(0),
        }
    }

    fn routed_report(router: &dyn HedgeRouter, loss: f64) -> HedgeBrainReport {
        routed_report_at(router, loss, 11, None)
    }

    fn routed_report_at(
        router: &dyn HedgeRouter,
        loss: f64,
        cycle: u64,
        late: Option<&LateHedge>,
    ) -> HedgeBrainReport {
        let mut universe = Universe::new();
        universe.insert(hedge_record()).expect("insertable");
        for record in held_records() {
            universe.insert(record).expect("insertable");
        }
        let stress = stress(&[("equity-crash-1987", loss)]);
        let registry = AssetClassRegistry::shipped().expect("the shipped registry");
        plan_routed(
            &HedgeBrainInputs {
                declarations: &[declaration()],
                hedge_map: &registry,
                universe: &universe,
                snapshot: &priced(),
                state: &state(),
                stress: Some(&stress),
                price_history: &BTreeMap::new(),
                equity: dec!("1000000"),
                hedge_capacity: dec!("100000"),
                funding: Decimal::ZERO,
                tolerance: 0.20,
                cycle,
                at: at(),
            },
            router,
            late,
        )
    }

    /// Decision 33.306 (d), the three arms around the router. A router that
    /// errs leaves the classical plan acted on and records the error; a book
    /// that needs no protection never asks the router; a router that chooses
    /// other than exactly one option is refused; a non-classical answer that
    /// verifies is carried for a later cycle and not acted on now.
    ///
    /// Mutations: on the router-error arm, return before the classical plan
    /// is contracted (no plan); drop `route_hedge_choice`'s
    /// `options.is_empty()` early return (a safe book records a router
    /// failure); route `other` to
    /// `verify_proposal` with the first option (a malformed answer verifies);
    /// carry every answer including the classical baseline's (`late` is set
    /// for an exact enumeration).
    #[test]
    fn the_router_arms_leave_the_classical_plan_acted_on_and_carry_only_a_nonclassical_answer() {
        use qip_optimization_engine::router::Solver;
        let failing = scripted(Err("the router is down".to_string()));
        let report = routed_report(&failing, 0.35);
        assert_eq!(failing.calls.get(), 1, "premise: the router was asked");
        assert!(report.plan.is_some(), "the classical plan was lost");
        assert!(report.routed.is_none());
        assert!(
            report
                .unresolved
                .iter()
                .any(|line| line.contains("could not answer the hedge job")),
            "{:?}",
            report.unresolved
        );

        let unasked = scripted(Ok((Solver::ExactEnumeration, vec![1.0])));
        let safe = routed_report(&unasked, 0.05);
        assert!(
            safe.search.as_ref().is_some_and(|s| s.protected.is_empty()),
            "premise: the book survives every world"
        );
        assert_eq!(
            unasked.calls.get(),
            0,
            "the router was asked about a safe book"
        );
        assert!(safe.routed.is_none());
        // And nothing was attempted: without the early return the empty job
        // fails to build before the router is asked, so the call count alone
        // stays zero while a router failure is recorded for a book that
        // needed nothing (the mutation that survived the count, 2026-12-12).
        assert!(
            !safe
                .unresolved
                .iter()
                .any(|line| line.contains("compute router")),
            "{:?}",
            safe.unresolved
        );

        let none_chosen = scripted(Ok((Solver::ExactEnumeration, vec![0.0])));
        let malformed = routed_report(&none_chosen, 0.35);
        match &malformed.routed.as_ref().expect("routed").verdict {
            qip_risk::hedge_search::ProposalVerdict::Refused { reason } => {
                assert!(reason.contains("chose 0 option(s)"), "{reason}")
            }
            other => panic!("a malformed answer verified: {other:?}"),
        }
        assert!(malformed.plan.is_some());

        let classical = scripted(Ok((Solver::ExactEnumeration, vec![1.0])));
        let baseline = routed_report(&classical, 0.35);
        assert!(baseline.routed.as_ref().expect("routed").late.is_none());

        let quantum = scripted(Ok((Solver::Quantum, vec![1.0])));
        let offered = routed_report(&quantum, 0.35);
        let late = offered
            .routed
            .as_ref()
            .and_then(|routed| routed.late.as_ref())
            .expect("a verified non-classical answer is carried");
        assert_eq!(late.from_cycle, 11);
        assert_eq!(late.solver, "quantum");
        assert_eq!(
            offered.plan, baseline.plan,
            "the cycle that asked acted on the classical plan"
        );
    }

    /// The later-cycle rule inside `plan_routed`, where the classical search
    /// sees every candidate the carried proposal could name. A verified
    /// non-classical answer offered in cycle 11 is judged in cycle 12: it
    /// verifies, it does not beat the classical plan, and the plan acted on
    /// is the classical one — the property `judge_late`'s doc argues. A
    /// proposal one lot short of the classical size is refused outright,
    /// which is the half of that argument the search's `ceil` carries: no
    /// cheaper size of the same leg protects.
    ///
    /// Mutations: `solve_single` sizes with `floor` instead of `ceil` (the
    /// classical size no longer protects and the premise fails); judge the
    /// carried proposal with a margin of -1 (`verify_proposal` refuses it).
    #[test]
    fn a_carried_candidate_is_judged_in_the_next_cycle_and_never_beats_the_classical_plan() {
        use qip_optimization_engine::router::Solver;
        let quantum = scripted(Ok((Solver::Quantum, vec![1.0])));
        let offered = routed_report(&quantum, 0.35);
        assert!(offered.plan.is_some(), "premise: a classical plan");
        // The plan the judging cycle's classical search alone produces; its
        // id carries the cycle, so it is built at cycle 12 with nothing carried.
        let classical = routed_report_at(&quantum, 0.35, 12, None)
            .plan
            .expect("premise: a classical plan at cycle 12");
        let late = offered
            .routed
            .as_ref()
            .and_then(|routed| routed.late.clone())
            .expect("premise: a verified non-classical answer is carried");

        let judged = routed_report_at(&quantum, 0.35, 12, Some(&late));
        let verdict = judged
            .late
            .as_ref()
            .expect("the carried candidate is judged");
        assert_eq!(verdict.from_cycle, 11);
        assert!(
            matches!(
                verdict.verdict,
                qip_risk::hedge_search::ProposalVerdict::Verified {
                    beats_classical: false,
                    ..
                }
            ),
            "{verdict:?}"
        );
        assert_eq!(judged.plan.as_ref(), Some(&classical));

        let lot = hedge_record().lot_size.to_f64();
        assert!(lot > 0.0, "premise: a lot to fall short by");
        let (object, units) = late.proposal[0].clone();
        let short = LateHedge {
            proposal: vec![(object, units - units.signum() * lot)],
            ..late.clone()
        };
        let refused = routed_report_at(&quantum, 0.35, 12, Some(&short));
        assert!(
            matches!(
                refused.late.as_ref().expect("judged").verdict,
                qip_risk::hedge_search::ProposalVerdict::Refused { .. }
            ),
            "one lot short of the classical size still protected: {:?}",
            refused.late
        );
        assert_eq!(refused.plan.as_ref(), Some(&classical));
    }

    /// A world the book does not survive and no candidate to protect it: the
    /// DECIDE line says so rather than reading as a hedged book, and the
    /// standing absence of candidates is not journalled every cycle; a
    /// declared candidate the catalogue cannot resolve is. Mutation: drop the
    /// `report.declared > 0` guard and the first `is_none` fails.
    #[test]
    fn a_failing_world_with_no_candidate_is_a_recorded_finding_not_silence() {
        let stress = stress(&[("gap-move", 0.35)]);
        let registry = AssetClassRegistry::shipped().expect("the shipped registry");
        let report = plan(&HedgeBrainInputs {
            declarations: &[],
            hedge_map: &registry,
            universe: &Universe::new(),
            snapshot: &MarketSnapshot::new(at()),
            state: &state(),
            stress: Some(&stress),
            price_history: &BTreeMap::new(),
            equity: dec!("1000000"),
            hedge_capacity: dec!("50000"),
            funding: Decimal::ZERO,
            tolerance: 0.20,
            cycle: 3,
            at: at(),
        });
        let search = report.search.as_ref().expect("searched");
        assert_eq!(search.protected, vec!["gap-move".to_string()]);
        assert!(report.plan.is_none());
        assert!(report.summary().contains("no candidate or pair protects"));
        assert!(
            HedgePlanned::of(&report, 3, at()).is_none(),
            "an undeclared hedge universe was journalled as this cycle's finding"
        );

        let unresolvable = plan(&HedgeBrainInputs {
            declarations: &[declaration()],
            hedge_map: &registry,
            universe: &Universe::new(),
            snapshot: &MarketSnapshot::new(at()),
            state: &state(),
            stress: Some(&stress),
            price_history: &BTreeMap::new(),
            equity: dec!("1000000"),
            hedge_capacity: dec!("50000"),
            funding: Decimal::ZERO,
            tolerance: 0.20,
            cycle: 3,
            at: at(),
        });
        assert_eq!(
            unresolvable.unresolved.len(),
            1,
            "premise: not in the catalogue"
        );
        let record = HedgePlanned::of(&unresolvable, 3, at()).expect("a finding is journalled");
        assert_eq!(record.protected, vec!["gap-move".to_string()]);
    }
}

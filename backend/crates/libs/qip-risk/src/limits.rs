//! The limit engine.
//!
//! Every limit here is a deterministic predicate over a proposed portfolio
//! state. There is no model, no scoring and no judgement: a limit either binds
//! or it does not, the same inputs always produce the same answer, and the
//! answer names which limit bound and by how much.
//!
//! That rigidity is the point. The risk engine holds veto authority over the
//! whole platform (charter section 5), and a veto that can be reasoned with is
//! not a veto. The place for judgement is in *setting* the limits, which is a
//! governance decision recorded in configuration.

use qip_core::Decimal;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The environment variable a composition root reads the desk's limit set
/// from: a committed JSON [`LimitSet`], mounted the way the universe is.
///
/// Named here, beside the type it names a file of, for the reason
/// [`COUNTERPARTY_AXIS`] gives: the three central roots read it and the
/// deployment writes it, and a variable spelled two ways is a file nobody
/// reads. Unset, a root runs the shipped [`LimitSet::conservative_default`];
/// set, the file is read once at boot through [`LimitSet::from_document`]
/// and a file that does not validate stops the process. It is the only path
/// by which a bound reaches a running process (ADR 0061): a signed
/// recalibration produces a file for this variable to name, and nothing
/// installs a set after boot.
pub const RISK_LIMITS_PATH_VARIABLE: &str = "QIP_RISK_LIMITS_PATH";

/// The exposure axis [`LimitKind::MaxCounterpartyExposure`] reads.
///
/// One literal, exported, because the producer and the reader are in different
/// crates: `qip-kernel` charges each fill to a bucket under this name and this
/// module looks it up. An axis spelled two ways is a limit that cannot fire,
/// and this cap has already been one — see the field it replaced on
/// [`RiskState`].
pub const COUNTERPARTY_AXIS: &str = "counterparty";

/// The exposure axis a private-market holding's manager is charged to —
/// blueprint §17.5's "also concentration, manager, vintage and duration
/// risk; the risk envelope needs new dimensions", the manager half.
///
/// Exported for the reason [`COUNTERPARTY_AXIS`] is: `qip-kernel` reads the
/// manager off the record (the issuer of a private-asset or fund position)
/// and files the bucket under this name, and the shipped
/// `manager-concentration` cap looks it up. A listed instrument feeds no
/// bucket here — its issuer is an obligor, not a manager whose judgement the
/// holding depends on — so the axis is absent on a book of listed names and
/// [`LimitKind::MaxAxisWeight`] records nothing rather than refusing.
pub const MANAGER_AXIS: &str = "manager";

/// The exposure axis a private-market holding's vintage year is charged to —
/// §17.5's vintage half. Bucketed by the year as the administrator reports
/// it, so a book that put every commitment to work in one year reads as one
/// bet on that year's entry prices, which is what vintage risk is.
pub const VINTAGE_AXIS: &str = "vintage";

/// The exposure axis capital held at a custodian is charged to — the
/// "custody" half of R12-RISK-4097's "custody, bridge exposure has no
/// measurement or limit".
///
/// Exported for the reason [`COUNTERPARTY_AXIS`] is: `qip-kernel` files each
/// observed statement's balance under the venue or custodian that holds it
/// and the shipped `custodian-concentration` cap looks the axis up by this
/// name. It is a different fact from the counterparty axis: that one is the
/// gross the book has *traded* at a venue, this is the capital *sitting*
/// there. A desk can trade at one venue while its cash is held at another,
/// and neither axis sees the other's exposure. The axis is absent until a
/// statement is handed in, and [`LimitKind::MaxAxisWeight`] records nothing
/// on an absent axis, so an absent statement is the desk's gap to close and
/// is reported by the reconciliation stage, not refused here.
pub const CUSTODIAN_AXIS: &str = "custodian";

/// The exposure axis a venue whose fill twin is persistently wrong is
/// charged to (R12-RES-7104): the gross the book carries at that venue,
/// filed only for a venue `qip-kernel` has measured as misfit. Absent for
/// every other venue, so [`LimitKind::MaxAxisWeight`] records nothing for
/// them. A single literal for the reason [`COUNTERPARTY_AXIS`] is one.
pub const VENUE_TWIN_MISFIT_AXIS: &str = "venue_twin_misfit";

/// The name [`RiskState::with_tail_risk`] files its value-at-risk refusal
/// under, when the return series it was handed cannot be measured.
///
/// Exported for the same reason as [`COUNTERPARTY_AXIS`]: the producer and
/// every reader of [`RiskState::unevaluated`] must spell the figure one way.
/// A refusal filed under a name nobody looks up is a refusal nobody reads.
pub const VALUE_AT_RISK_FIGURE: &str = "value_at_risk";

/// The name [`RiskState::with_tail_risk`] files its expected-shortfall
/// refusal under. See [`VALUE_AT_RISK_FIGURE`].
pub const EXPECTED_SHORTFALL_FIGURE: &str = "expected_shortfall";

/// The name [`RiskState::with_tail_risk`] files its volatility refusal under.
/// See [`VALUE_AT_RISK_FIGURE`].
pub const VOLATILITY_FIGURE: &str = "volatility";

/// The largest `critical_multiple` [`LimitSet::validate`] admits.
///
/// A multiple exists to say "a breach this far past the bound needs
/// intervention beyond blocking one order" (see [`Limit::assess`]). Set past
/// a hundred, the observation that would have to occur before the escalation
/// ever fires is not a number any real book produces, so the arm is
/// unreachable — the same "reads as protection and is not" shape this file
/// already records for `MaxExpectedShortfall` and `MaxConcentration`, except
/// here nothing needs to be broken; a document can simply carry the value. A
/// file that widened this to `1e300` under the shipped name was admitted
/// before this bound existed.
pub const MAX_SANE_CRITICAL_MULTIPLE: f64 = 100.0;

/// How serious a breach is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// Approaching the limit. Reported, not blocking.
    Warning,
    /// The limit is breached. The action is blocked.
    Breach,
    /// Breached badly enough to require intervention beyond blocking one order.
    Critical,
}

impl Severity {
    pub fn blocks(&self) -> bool {
        matches!(self, Self::Breach | Self::Critical)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Breach => "breach",
            Self::Critical => "critical",
        }
    }
}

/// What a limit constrains.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LimitKind {
    /// Maximum notional of a single order.
    MaxOrderNotional { limit: Decimal },
    /// Maximum notional of a single position.
    MaxPositionNotional { limit: Decimal },
    /// Maximum position as a fraction of equity.
    MaxPositionWeight { limit: f64 },
    /// Maximum gross exposure as a multiple of equity.
    MaxLeverage { limit: f64 },
    /// Maximum net exposure as a multiple of equity.
    MaxNetExposure { limit: f64 },
    /// Maximum share of gross exposure in one bucket of a named axis.
    MaxConcentration { axis: String, limit: f64 },
    /// Maximum gross exposure in any one bucket of a named axis, as a
    /// fraction of equity.
    ///
    /// [`LimitKind::MaxBucketExposure`] with the bucket left unnamed: the
    /// same arithmetic over every bucket the axis carries, so a book cannot
    /// concentrate into a bucket nobody thought to write down in advance.
    ///
    /// It exists because [`LimitKind::MaxConcentration`] divides one bucket
    /// by the sum of the buckets, and the first position in an empty book is
    /// the whole of its axis. That cap therefore read 1.0 for the first order
    /// of any size, in any instrument, in any deployment carrying the shipped
    /// defaults — a desk that loaded a real catalogue traded nothing at all.
    /// It is the mirror of the `MaxExpectedShortfall` defect this file
    /// already records: that limit could never fire, this one could never
    /// not, and both read as protection. Equity is the denominator because it
    /// is known before an order exists and the order under check does not
    /// move it; a ratio a pre-trade veto divides by is not allowed to be a
    /// number the order itself creates.
    MaxAxisWeight { axis: String, limit: f64 },
    /// Maximum gross exposure to one named bucket, as a fraction of equity.
    MaxBucketExposure {
        axis: String,
        bucket: String,
        limit: f64,
    },
    /// Maximum portfolio volatility, annualised.
    MaxVolatility { limit: f64 },
    /// Maximum value at risk as a fraction of equity.
    MaxValueAtRisk { confidence: f64, limit: f64 },
    /// Maximum expected shortfall as a fraction of equity.
    MaxExpectedShortfall { confidence: f64, limit: f64 },
    /// Maximum drawdown from the running peak before trading halts.
    MaxDrawdown { limit: f64 },
    /// Maximum loss over a single day, as a fraction of equity.
    MaxDailyLoss { limit: f64 },
    /// Minimum fraction of the portfolio liquidatable within a horizon.
    MinLiquidity { days: f64, fraction: f64 },
    /// Maximum days to exit a single position.
    MaxDaysToLiquidate { limit: f64 },
    /// Maximum gross exposure to one counterparty, as a fraction of equity.
    ///
    /// Read from the [`COUNTERPARTY_AXIS`] bucket of [`RiskState::axis_exposures`],
    /// which is the same running per-bucket counter every other axis limit
    /// reads and is maintained by [`crate::aggregate::RiskAggregates::apply_fill`].
    ///
    /// It used to read a `RiskState::counterparty_exposures` map of its own,
    /// and that map had no producer anywhere: the sole writer was
    /// `PreTradeChecker::project`, which added the *change in one instrument's*
    /// exposure to an always-empty starting balance, and both production
    /// callers of the execution engine's submit path named no counterparty at
    /// all. So the cap could not fire — and had the call sites simply started
    /// naming one, it would have fired against a per-order number wearing a
    /// book-level name, which is worse. Two representations of one fact
    /// disagree eventually; there is now one.
    MaxCounterpartyExposure { limit: f64 },
    /// Minimum cash as a fraction of equity.
    MinCashBuffer { limit: f64 },
    /// Maximum gross exposure per venue as a fraction of equity.
    /// Prevents concentration of credit line usage at any single execution venue.
    ///
    /// Read from [`RiskState::venue_exposures`]. A venue absent from that map
    /// is **refused, not read as zero**: an absent figure is one nobody
    /// computed, and reading it as zero made this limit pass every book whose
    /// producer never filled the map — which, as of this writing, is every
    /// book, because nothing outside tests writes `venue_exposures`.
    MaxVenueExposure { venue: String, limit: f64 },
    /// Ceiling on the venue's figure in [`RiskState::venue_exposures`],
    /// compared **as raw notional in the book's currency** — the bound is an
    /// amount of money, not a fraction of equity and not a multiple of daily
    /// volume.
    ///
    /// This doc used to say "a multiple of daily ADV" while the evaluation
    /// compared raw notional, so a desk that set a bound of 2.0 meaning "twice
    /// ADV" got a cap of two units of currency. `RiskState` carries no
    /// per-venue volume, so the doc now states what is compared rather than
    /// the arithmetic inventing a denominator. Despite the name it is not
    /// windowed in time either: it reads whatever exposure the producer filed.
    /// A venue absent from the map is refused, as for [`Self::MaxVenueExposure`].
    MaxVenueNotionalRate { venue: String, limit: f64 },
    /// Maximum gross exposure as a fraction of the gross the capital survival
    /// kernel has released ([`RiskState::survival_gross_ceiling`]).
    ///
    /// This is how survival reaches the Risk Gate as a *limit* rather than as
    /// a second enforcement path beside it (R12-RISK-7205): the survival
    /// kernel computes how much gross it will stand behind after NAV,
    /// reserves, obligations, hedge capacity and the stressed-liquidity
    /// reserve are withheld, and the gate refuses an order that would carry
    /// the book past it. The kernel decides the number; the gate decides the
    /// order, deterministically, from that number alone.
    ///
    /// **An absent ceiling refuses**, as an absent venue figure does: a
    /// survival limit evaluated against no survival figure has not been
    /// evaluated, and passing it would be the `MaxExpectedShortfall` defect
    /// again. **An order that does not raise gross is never refused by it**
    /// when the state carries [`RiskState::gross_before_order`]: a ceiling
    /// that trapped the book in the exposure it exists to shed would make
    /// de-risking impossible exactly when survival is in doubt.
    MaxSurvivalGross { limit: f64 },
    /// Maximum margin utilisation: the maintenance the book must keep posted
    /// over the post-haircut cover the desk's own venue statements show.
    ///
    /// Read from [`RiskState::margin_utilisation`], which the kernel fills
    /// from `cross_margin::review` over the statements handed in. Margin was
    /// a measurement before this (the review raised a finding and a stage
    /// problem on a call) and never a limit, so an order could deepen a call
    /// the platform had already reported. A figure of 1.0 is a venue exactly
    /// at maintenance; the bound is the share of cover the book may consume.
    ///
    /// **An absent figure records nothing**, as an absent counterparty axis
    /// does: a desk is entitled to have handed in no statement, and an
    /// account nobody observed is not an account observed empty. That makes
    /// this limit dormant on a deployment that observes no venue, and it is
    /// said here because a dormant control reads as protection; the unread
    /// venues are reported by the cross-margin finding, which is where they
    /// belong.
    MaxMarginUtilisation { limit: f64 },
    /// Minimum funding buffer: the share of equity left after the capital
    /// held for approved proposals and the unfunded commitments the survival
    /// waterfall withholds on its funding-maturity tier.
    ///
    /// Read from [`RiskState::funding_buffer`]. `MinCashBuffer` reads cash
    /// over equity and cannot see a drawdown notice due next week, so a book
    /// could keep its two percent of cash while owing more than the rest of
    /// it. **An absent figure records nothing**: the kernel files one only
    /// when a commitment stands, because with no maturing obligation there is
    /// no funding to buffer and a reassuring ratio would be a number nobody
    /// had a question about.
    MinFundingBuffer { limit: f64 },
    /// Maximum absolute book gamma: the sum over held positions of the
    /// catalogue's per-unit gamma times the units held, in the catalogue's
    /// own units (change in underlying delta per unit move of the
    /// underlying), with the order under check charged (ADR 0492,
    /// R12-RISK-4095).
    ///
    /// Read through [`RiskState::book_convexity`] from
    /// [`RiskState::convexity`], which the kernel fills from each catalogue
    /// record's Greeks. **A book or an order whose convexity the catalogue
    /// cannot state refuses**, as an absent survival ceiling does: an option
    /// held with no Greeks has a gamma nobody measured, and passing the
    /// limit on it would be the `MaxExpectedShortfall` defect — a control
    /// reading as protection while comparing nothing. **An order that does
    /// not raise the absolute figure is never refused by it**, so a book
    /// over its bound can always be brought back inside; and an order that
    /// does not raise gross is never refused on an unmeasured book, so a
    /// position whose Greeks are missing can still be closed.
    ///
    /// Not in [`LimitSet::conservative_default`]: no owner has stated a
    /// gamma bound, and a figure nobody stated is not one this crate
    /// invents.
    MaxBookGamma { limit: f64 },
    /// Maximum absolute book vega as a fraction of equity: the sum over held
    /// positions of the catalogue's per-unit vega — the value change for a
    /// one-point move in implied volatility — times the units held, over
    /// equity (ADR 0492, R12-RISK-4095). The same refusals and exemptions as
    /// [`LimitKind::MaxBookGamma`], read through the same
    /// [`RiskState::book_convexity`], and for the same reason not shipped in
    /// a default set.
    MaxBookVega { limit: f64 },
}

/// One instrument's option sensitivities per unit of signed notional, as
/// the risk state carries them (ADR 0492).
///
/// Per unit of notional rather than per contract because notional is what
/// every projection in this crate moves: `PreTradeChecker::project` updates
/// `position_notionals`, and a book figure recomputed from the projected
/// notionals charges the order under check with no second projection of
/// its own. The producer scales the catalogue's per-unit Greeks to one
/// contract and divides by the notional the state books for one contract,
/// so `notional * gamma_per_notional` is the position's gamma whatever
/// convention the producer books notional in. A linear instrument carries
/// zeros: its convexity is measured, and zero.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Convexity {
    pub gamma_per_notional: f64,
    pub vega_per_notional: f64,
}

/// The book's gamma and vega, summed over held positions (ADR 0492).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BookConvexity {
    /// Units held times per-unit gamma, summed, signed.
    pub gamma: f64,
    /// Units held times per-unit vega, summed, signed, in currency per one
    /// point of implied volatility.
    pub vega: f64,
}

impl LimitKind {
    pub fn label(&self) -> &'static str {
        match self {
            Self::MaxOrderNotional { .. } => "max_order_notional",
            Self::MaxPositionNotional { .. } => "max_position_notional",
            Self::MaxPositionWeight { .. } => "max_position_weight",
            Self::MaxLeverage { .. } => "max_leverage",
            Self::MaxNetExposure { .. } => "max_net_exposure",
            Self::MaxConcentration { .. } => "max_concentration",
            Self::MaxAxisWeight { .. } => "max_axis_weight",
            Self::MaxBucketExposure { .. } => "max_bucket_exposure",
            Self::MaxVolatility { .. } => "max_volatility",
            Self::MaxValueAtRisk { .. } => "max_value_at_risk",
            Self::MaxExpectedShortfall { .. } => "max_expected_shortfall",
            Self::MaxDrawdown { .. } => "max_drawdown",
            Self::MaxDailyLoss { .. } => "max_daily_loss",
            Self::MinLiquidity { .. } => "min_liquidity",
            Self::MaxDaysToLiquidate { .. } => "max_days_to_liquidate",
            Self::MaxCounterpartyExposure { .. } => "max_counterparty_exposure",
            Self::MinCashBuffer { .. } => "min_cash_buffer",
            Self::MaxVenueExposure { .. } => "max_venue_exposure",
            Self::MaxVenueNotionalRate { .. } => "max_venue_notional_rate",
            Self::MaxSurvivalGross { .. } => "max_survival_gross",
            Self::MaxMarginUtilisation { .. } => "max_margin_utilisation",
            Self::MinFundingBuffer { .. } => "min_funding_buffer",
            Self::MaxBookGamma { .. } => "max_book_gamma",
            Self::MaxBookVega { .. } => "max_book_vega",
        }
    }

    /// Whether the limit is a floor rather than a ceiling.
    pub fn is_minimum(&self) -> bool {
        matches!(
            self,
            Self::MinLiquidity { .. } | Self::MinCashBuffer { .. } | Self::MinFundingBuffer { .. }
        )
    }

    /// The one bound this limit compares against, in the limit's own units.
    ///
    /// For `MinLiquidity` that is the fraction and not the horizon: the
    /// horizon says *which* figure is read and the fraction says what it
    /// must clear. The two `Decimal`-bounded kinds cross into `f64` here,
    /// which is the statistics lane — this is the number a breach reports as
    /// `bound` and a recalibration proposal reasons about, never a figure
    /// money is computed from.
    pub fn bound(&self) -> f64 {
        match self {
            Self::MaxOrderNotional { limit } | Self::MaxPositionNotional { limit } => {
                limit.to_f64()
            }
            Self::MaxPositionWeight { limit }
            | Self::MaxLeverage { limit }
            | Self::MaxNetExposure { limit }
            | Self::MaxConcentration { limit, .. }
            | Self::MaxAxisWeight { limit, .. }
            | Self::MaxBucketExposure { limit, .. }
            | Self::MaxVolatility { limit }
            | Self::MaxValueAtRisk { limit, .. }
            | Self::MaxExpectedShortfall { limit, .. }
            | Self::MaxDrawdown { limit }
            | Self::MaxDailyLoss { limit }
            | Self::MaxDaysToLiquidate { limit }
            | Self::MaxCounterpartyExposure { limit }
            | Self::MaxVenueExposure { limit, .. }
            | Self::MaxVenueNotionalRate { limit, .. }
            | Self::MaxSurvivalGross { limit }
            | Self::MaxMarginUtilisation { limit }
            | Self::MinFundingBuffer { limit }
            | Self::MaxBookGamma { limit }
            | Self::MaxBookVega { limit }
            | Self::MinCashBuffer { limit } => *limit,
            Self::MinLiquidity { fraction, .. } => *fraction,
        }
    }

    /// The same kind with its bound replaced, and nothing else moved: the
    /// axis, the bucket, the confidence and the horizon are what make the
    /// limit *this* limit, and a recalibration is about how tight it is.
    ///
    /// Refuses a bound that is not a finite positive number. A non-finite
    /// bound would disarm the limit — see [`Limit::assess`] — and a
    /// non-positive one is no limit at all for a ceiling and an
    /// always-satisfied one for a floor; neither is a recalibration anybody
    /// could have meant.
    ///
    /// For the two money-bounded kinds this is the `f64` → `Decimal`
    /// crossing, made through `Decimal::from_f64`, which rounds to the
    /// nine decimal places the type carries. A bound proposed from a breach
    /// reading came out of a `Decimal` through `to_f64` in the first place,
    /// so a round trip at nine places is exact for any notional a desk would
    /// write down; the rounding is stated here because it exists, not
    /// because it is expected to bite.
    pub fn with_bound(&self, bound: f64) -> Result<Self> {
        if !bound.is_finite() || bound <= 0.0 {
            return Err(Error::invalid(format!(
                "a bound for {} must be a finite positive number; {bound} is not one, and a limit \
                 with that bound would either refuse nothing or refuse everything",
                self.label()
            )));
        }
        let money = || {
            let decimal = Decimal::from_f64(bound).ok_or_else(|| {
                Error::numeric(format!(
                    "{bound} does not fit the notional a {} bound is carried as",
                    self.label()
                ))
            })?;
            // `bound` already passed the positive check above, but the
            // crossing rounds to nine decimal places: security review LOW-2
            // found `5e-324` and `1e-10` both admitted here and both
            // producing `Decimal(0)` — a bound that reads positive as `f64`
            // and is no limit at all once it is the number `LimitSet::check`
            // actually compares against. Refusing the *result* of the
            // crossing, not just the input to it, is what "validate, do not
            // clamp" means for a value that only turns out to be wrong after
            // the conversion this function itself performs.
            if !decimal.is_positive() {
                return Err(Error::invalid(format!(
                    "a bound for {} of {bound} rounds to {decimal} once carried as a notional; \
                     a bound must be positive after the crossing this constructor performs, not \
                     only before it",
                    self.label()
                )));
            }
            Ok(decimal)
        };
        Ok(match self {
            Self::MaxOrderNotional { .. } => Self::MaxOrderNotional { limit: money()? },
            Self::MaxPositionNotional { .. } => Self::MaxPositionNotional { limit: money()? },
            Self::MaxPositionWeight { .. } => Self::MaxPositionWeight { limit: bound },
            Self::MaxLeverage { .. } => Self::MaxLeverage { limit: bound },
            Self::MaxNetExposure { .. } => Self::MaxNetExposure { limit: bound },
            Self::MaxConcentration { axis, .. } => Self::MaxConcentration {
                axis: axis.clone(),
                limit: bound,
            },
            Self::MaxAxisWeight { axis, .. } => Self::MaxAxisWeight {
                axis: axis.clone(),
                limit: bound,
            },
            Self::MaxBucketExposure { axis, bucket, .. } => Self::MaxBucketExposure {
                axis: axis.clone(),
                bucket: bucket.clone(),
                limit: bound,
            },
            Self::MaxVolatility { .. } => Self::MaxVolatility { limit: bound },
            Self::MaxValueAtRisk { confidence, .. } => Self::MaxValueAtRisk {
                confidence: *confidence,
                limit: bound,
            },
            Self::MaxExpectedShortfall { confidence, .. } => Self::MaxExpectedShortfall {
                confidence: *confidence,
                limit: bound,
            },
            Self::MaxDrawdown { .. } => Self::MaxDrawdown { limit: bound },
            Self::MaxDailyLoss { .. } => Self::MaxDailyLoss { limit: bound },
            Self::MinLiquidity { days, .. } => Self::MinLiquidity {
                days: *days,
                fraction: bound,
            },
            Self::MaxDaysToLiquidate { .. } => Self::MaxDaysToLiquidate { limit: bound },
            Self::MaxCounterpartyExposure { .. } => Self::MaxCounterpartyExposure { limit: bound },
            Self::MinCashBuffer { .. } => Self::MinCashBuffer { limit: bound },
            Self::MaxVenueExposure { venue, .. } => Self::MaxVenueExposure {
                venue: venue.clone(),
                limit: bound,
            },
            Self::MaxVenueNotionalRate { venue, .. } => Self::MaxVenueNotionalRate {
                venue: venue.clone(),
                limit: bound,
            },
            Self::MaxSurvivalGross { .. } => Self::MaxSurvivalGross { limit: bound },
            Self::MaxMarginUtilisation { .. } => Self::MaxMarginUtilisation { limit: bound },
            Self::MinFundingBuffer { .. } => Self::MinFundingBuffer { limit: bound },
            Self::MaxBookGamma { .. } => Self::MaxBookGamma { limit: bound },
            Self::MaxBookVega { .. } => Self::MaxBookVega { limit: bound },
        })
    }

    /// Whether the limit's denominator is part of the same state the order
    /// under check changes.
    ///
    /// A pre-trade veto is a question about one order, so its answer must
    /// depend on that order's size. `MaxConcentration` divides a bucket by
    /// the sum of the buckets, so an order that creates the only bucket
    /// creates its own denominator: the observed value is 1.0 at every
    /// non-zero size and the bisection in `PreTradeChecker::largest_permissible`
    /// — which assumes a zero-size order passes and that the predicate is
    /// monotone in size — converges to zero and refuses everything. Nothing
    /// about the threshold could have fixed that.
    ///
    /// The match is exhaustive with no wildcard, so a new kind cannot be
    /// added without someone answering this question about it. Count them
    /// with `grep -c '=> "max_\|=> "min_' src/limits.rs` rather than reading
    /// a number here: this sentence said "seventeen" and "an eighteenth" while
    /// the count stood at nineteen, which would have let the next author think
    /// the arm they were adding was one the rule already covered. That is the
    /// whole point of the method: the question was never asked of
    /// `MaxConcentration`, and it shipped in every default set.
    pub fn denominator_moves_with_the_order(&self) -> bool {
        match self {
            Self::MaxConcentration { .. } => true,
            Self::MaxOrderNotional { .. }
            | Self::MaxPositionNotional { .. }
            | Self::MaxPositionWeight { .. }
            | Self::MaxLeverage { .. }
            | Self::MaxNetExposure { .. }
            | Self::MaxAxisWeight { .. }
            | Self::MaxBucketExposure { .. }
            | Self::MaxVolatility { .. }
            | Self::MaxValueAtRisk { .. }
            | Self::MaxExpectedShortfall { .. }
            | Self::MaxDrawdown { .. }
            | Self::MaxDailyLoss { .. }
            | Self::MinLiquidity { .. }
            | Self::MaxDaysToLiquidate { .. }
            | Self::MaxCounterpartyExposure { .. }
            | Self::MinCashBuffer { .. }
            | Self::MaxVenueExposure { .. }
            | Self::MaxVenueNotionalRate { .. }
            // The ceiling is fixed by the survival kernel before the order
            // exists; the order moves the numerator only.
            | Self::MaxSurvivalGross { .. }
            // Both are figures the kernel measured from statements and
            // commitments before the order; the order changes neither.
            | Self::MaxMarginUtilisation { .. }
            | Self::MinFundingBuffer { .. }
            // Gamma's bound is absolute and vega's denominator is equity,
            // which the order does not move.
            | Self::MaxBookGamma { .. }
            | Self::MaxBookVega { .. } => false,
        }
    }

    /// What differs between `self` and `shipped` besides the bound, or
    /// `None` if `self` is a shape a recalibration of `shipped` could have
    /// produced — a recalibration moves exactly one number and nothing else.
    ///
    /// This is the check [`LimitSet::validate`]'s coverage loop was missing:
    /// it confirmed a name was *present*, never that the limit behind the
    /// name still measured the same thing. A file that kept every shipped
    /// name but replaced `order-notional`'s kind with `MaxLeverage`, or
    /// `sector-concentration`'s axis with `"country"`, or
    /// `value-at-risk`'s confidence with `0.01`, passed the old loop and
    /// disarmed the control while keeping its label — a reviewer checking
    /// "are all twelve names present" would find them all. The named field
    /// is what the refusal points at, so the message says which structural
    /// property changed rather than only that something did.
    ///
    /// Exact equality on `confidence` and `days` is deliberate, not an
    /// oversight: both numbers are carried through JSON, never computed, so
    /// a document that means the shipped confidence writes the shipped
    /// literal back and an epsilon comparison would let a document through
    /// that quietly nudged a horizon or a confidence — exactly the omission
    /// this method exists to catch.
    #[allow(clippy::float_cmp)]
    fn structural_difference(&self, shipped: &Self) -> Option<&'static str> {
        if self.label() != shipped.label() {
            return Some("kind");
        }
        match (self, shipped) {
            (Self::MaxConcentration { axis: a, .. }, Self::MaxConcentration { axis: b, .. })
            | (Self::MaxAxisWeight { axis: a, .. }, Self::MaxAxisWeight { axis: b, .. })
                if a != b =>
            {
                Some("axis")
            }
            (
                Self::MaxBucketExposure {
                    axis: a1,
                    bucket: b1,
                    ..
                },
                Self::MaxBucketExposure {
                    axis: a2,
                    bucket: b2,
                    ..
                },
            ) if a1 != a2 || b1 != b2 => Some("axis or bucket"),
            (
                Self::MaxValueAtRisk { confidence: c1, .. },
                Self::MaxValueAtRisk { confidence: c2, .. },
            )
            | (
                Self::MaxExpectedShortfall { confidence: c1, .. },
                Self::MaxExpectedShortfall { confidence: c2, .. },
            ) if c1 != c2 => Some("confidence"),
            (Self::MinLiquidity { days: d1, .. }, Self::MinLiquidity { days: d2, .. })
                if d1 != d2 =>
            {
                Some("horizon")
            }
            (
                Self::MaxVenueExposure { venue: v1, .. },
                Self::MaxVenueExposure { venue: v2, .. },
            )
            | (
                Self::MaxVenueNotionalRate { venue: v1, .. },
                Self::MaxVenueNotionalRate { venue: v2, .. },
            ) if v1 != v2 => Some("venue"),
            _ => None,
        }
    }
}

/// How a limit in force was derived from the operator's ceiling (ADR 0405).
///
/// Carried on a narrowed [`Limit`] and copied onto every [`LimitBreach`] it
/// raises, so that a refusal can say which of two bounds refused the order:
/// the one the operator wrote, or the tighter one the desk mandate's risk
/// tolerance produced from it. Without the mark a breach at a bound of 5,000
/// under a file that says 10,000 reads as a platform enforcing a number
/// nobody wrote down.
///
/// Absent on a limit that was not narrowed — a minimum, or any limit at a
/// tolerance of one — so that a set at tolerance one is the ceiling itself
/// and serialises exactly as it always did.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Narrowing {
    /// The operator's bound, in the limit's own units, as
    /// [`LimitKind::bound`] reported it before the narrowing.
    pub ceiling: f64,
    /// The desk mandate's risk tolerance the ceiling was multiplied by.
    pub tolerance: Decimal,
}

/// A configured limit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    pub name: String,
    pub kind: LimitKind,
    /// Fraction of the limit at which a warning is raised. 0.8 warns at 80%.
    pub warning_threshold: f64,
    /// Multiple of the limit above which the breach is critical.
    pub critical_multiple: f64,
    /// Whether breaching this limit forces liquidation rather than just
    /// blocking new risk.
    pub forces_reduction: bool,
    /// Why the limit exists, so a breach report explains itself.
    pub rationale: String,
    /// Set only by [`Limit::narrowed_by`]: this limit's bound is the
    /// operator's ceiling narrowed by a risk tolerance below one (ADR 0405).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrowing: Option<Narrowing>,
}

impl Limit {
    pub fn new(name: impl Into<String>, kind: LimitKind) -> Self {
        Self {
            name: name.into(),
            kind,
            warning_threshold: 0.85,
            critical_multiple: 1.25,
            forces_reduction: false,
            rationale: String::new(),
            narrowing: None,
        }
    }

    pub fn with_rationale(mut self, rationale: impl Into<String>) -> Self {
        self.rationale = rationale.into();
        self
    }

    pub fn forcing_reduction(mut self) -> Self {
        self.forces_reduction = true;
        self
    }

    /// Evaluate an observed value against the limit.
    ///
    /// `observed` and `bound` are in the limit's own units.
    ///
    /// **A figure that is not a finite number is refused, never compared.**
    /// IEEE-754 makes every ordering comparison against a `NaN` false in both
    /// directions, so `observed > bound` and `observed < bound` used to answer
    /// "no breach" to a figure nobody could compute, and the limit went on
    /// counting in [`LimitCheck::evaluated`]. The two thresholds are checked
    /// for the same reason: `bound * NaN` is `NaN`, so a non-finite
    /// [`Self::warning_threshold`] silences the warning arm and a non-finite
    /// [`Self::critical_multiple`] downgrades every critical breach, both
    /// without anything reading as wrong.
    ///
    /// The infinity [`RiskState::ratio`] answers on non-positive equity comes
    /// through this arm too, and that is a strengthening rather than a
    /// regression: it used to breach every *ceiling* by ordinary arithmetic
    /// and pass every *floor* silently, because `inf < 0.02` is false, so an
    /// insolvent book was inside its cash buffer. One rule now covers both
    /// directions.
    fn assess(&self, observed: f64, bound: f64) -> Assessment {
        if !observed.is_finite()
            || !bound.is_finite()
            || !self.warning_threshold.is_finite()
            || !self.critical_multiple.is_finite()
        {
            return Assessment::Uncomparable;
        }

        if self.kind.is_minimum() {
            if observed < bound {
                let shortfall = if bound > 1e-12 {
                    (bound - observed) / bound
                } else {
                    1.0
                };
                return Assessment::Binds(if shortfall > self.critical_multiple - 1.0 {
                    Severity::Critical
                } else {
                    Severity::Breach
                });
            }
            if bound > 1e-12 && observed < bound / self.warning_threshold.max(1e-9) {
                return Assessment::Binds(Severity::Warning);
            }
            return Assessment::Within;
        }

        if observed > bound {
            let ratio = if bound > 1e-12 {
                observed / bound
            } else {
                f64::INFINITY
            };
            return Assessment::Binds(if ratio >= self.critical_multiple {
                Severity::Critical
            } else {
                Severity::Breach
            });
        }
        if bound > 1e-12 && observed > bound * self.warning_threshold {
            return Assessment::Binds(Severity::Warning);
        }
        Assessment::Within
    }
}

/// What comparing one observed figure against one bound established.
///
/// Three arms rather than the `Option<Severity>` this replaced, because that
/// `None` merged two facts a risk desk must be able to tell apart: the
/// comparison was made and the book is inside the limit, and the comparison
/// could not be made at all. Merged, the second reads at the venue exactly
/// like the first — no breach — which is the shape of defect this crate has
/// already shipped twice, as `MaxExpectedShortfall` over an always-empty map
/// and as the `daily-loss` cap over a field no producer wrote. A non-finite
/// observation is worse than either, because it arrives from arithmetic
/// rather than from a missing writer and so disarms *every* limit that reads
/// the poisoned figure rather than one.
///
/// The enum is exhaustively matched at the single call site with no wildcard,
/// so a fourth outcome cannot be added without someone deciding whether it
/// blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Assessment {
    /// The comparison was made and the observation is inside the limit.
    Within,
    /// The comparison was made and the limit binds at this severity.
    Binds(Severity),
    /// The comparison was not made, because one of the four numbers it needs
    /// is not a finite number.
    Uncomparable,
}

/// A limit that bound, and by how much.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimitBreach {
    pub limit_name: String,
    pub limit_kind: String,
    pub severity: Severity,
    /// The value that was measured.
    pub observed: f64,
    /// The threshold it was measured against.
    pub bound: f64,
    /// Observed divided by bound. Above one for a ceiling breach.
    pub utilisation: f64,
    /// The bucket or instrument responsible, where the limit is per-bucket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    pub detail: String,
    pub forces_reduction: bool,
    /// Present when [`Self::bound`] is a limit in force below the operator's
    /// ceiling (ADR 0405): the ceiling and the tolerance that narrowed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrowing: Option<Narrowing>,
}

impl LimitBreach {
    pub fn blocks(&self) -> bool {
        self.severity.blocks()
    }
}

/// What one observed venue holds against what it is owed, for the margin rule.
#[derive(Clone, Debug, PartialEq)]
pub struct VenueMargin {
    /// Post-haircut cover pledged at this venue.
    pub cover: Decimal,
    /// Money borrowed at this venue, owed in full rather than at a rate.
    pub debit: Decimal,
}

/// The inputs [`LimitKind::MaxMarginUtilisation`] needs to measure an order.
///
/// Maintenance at a venue is `gross * rate + debit`, and gross at a venue is a
/// bucket of the counterparty axis, which the pre-trade projection moves. The
/// kernel files the cover, the debit and the rate here and the limit does the
/// division, so the order under check is charged before the comparison. Each
/// venue is its own isolated margin domain, so each is compared against its
/// own cover: spare cover elsewhere cannot meet a call here.
#[derive(Clone, Debug, PartialEq)]
pub struct MarginBasis {
    pub maintenance_rate: Decimal,
    /// Observed venues only, keyed as the counterparty axis keys them.
    pub venues: BTreeMap<String, VenueMargin>,
}

impl MarginBasis {
    /// The highest maintenance-over-cover ratio across observed venues, with
    /// gross read from `counterparties` (the projected axis, when the state
    /// is a projection). Infinite where a venue owes maintenance and holds no
    /// cover; zero where nothing is owed anywhere.
    ///
    /// Money → statistic: two `Decimal`s become one ratio at this line, as
    /// `DomainCoverage::utilisation` does.
    fn worst_utilisation(&self, counterparties: Option<&BTreeMap<String, Decimal>>) -> f64 {
        let mut worst = 0.0_f64;
        for (venue, margin) in &self.venues {
            let gross = counterparties
                .and_then(|axis| axis.get(venue))
                .copied()
                .filter(|gross| gross.is_positive())
                .unwrap_or(Decimal::ZERO);
            let required = match gross.checked_mul(self.maintenance_rate) {
                Some(rated) => rated.checked_add(margin.debit),
                None => None,
            };
            let ratio = match required {
                None => f64::INFINITY,
                Some(required) if !required.is_positive() => 0.0,
                Some(required) if margin.cover.is_positive() => {
                    required.to_f64() / margin.cover.to_f64()
                }
                Some(_) => f64::INFINITY,
            };
            worst = worst.max(ratio);
        }
        worst
    }
}

/// The state a limit set is evaluated against.
#[derive(Clone, Debug, Default)]
pub struct RiskState {
    pub equity: Decimal,
    pub cash: Decimal,
    pub gross_exposure: Decimal,
    pub net_exposure: Decimal,
    /// Notional per position, keyed by instrument.
    pub position_notionals: BTreeMap<String, Decimal>,
    /// Gross exposure per bucket, keyed by axis then bucket.
    pub axis_exposures: BTreeMap<String, BTreeMap<String, Decimal>>,
    /// Annualised portfolio volatility.
    pub volatility: f64,
    /// Value at risk as a fraction of equity, by confidence.
    pub value_at_risk: BTreeMap<String, f64>,
    /// Expected shortfall as a fraction of equity, by confidence.
    pub expected_shortfall: BTreeMap<String, f64>,
    /// Current drawdown from the running peak.
    pub drawdown: f64,
    /// Loss today as a fraction of equity, positive for a loss.
    pub daily_loss: f64,
    /// Days to liquidate each position, as the caller's liquidity model has
    /// marked it. Supplied, never derived here: a day count comes from average
    /// daily volume and market depth, and this crate holds neither.
    pub days_to_liquidate: BTreeMap<String, f64>,
    /// Fraction of the portfolio liquidatable within a given number of days,
    /// keyed by `{days:.0}` — exactly as [`LimitKind::MinLiquidity`] formats
    /// its own lookup.
    ///
    /// **Filled by one producer, and that producer is not this crate.**
    /// `qip-kernel`'s `Platform::liquidatable_within` sums a
    /// `qip_financial::ladder::LiquidityLadder` whose construction *proved*
    /// that exit cost rises as the ladder descends, and files
    /// [`Self::unevaluated`] when it cannot. This crate held a second
    /// derivation — `RiskState::with_liquidity_horizons`, which refiltered
    /// `days_to_liquidate` into the same ratio — and it is gone rather than
    /// repaired, for two reasons that are worth keeping written down because
    /// the obvious fix was to repair it:
    ///
    /// * It could not file an honest refusal. Handed a book with holdings and
    ///   no marks, it returned the state unchanged, so a reader saw the same
    ///   empty map a passing floor produces. Filing [`Self::unevaluated`]
    ///   instead would have meant *guessing why* somebody else's liquidity
    ///   model produced nothing — "never run" and "run and refused" are the
    ///   caller's facts, not this crate's, and [`Self::with_unevaluated`]
    ///   exists precisely so the producer states its own reason.
    /// * Two derivations of one number disagree eventually, and the louder one
    ///   is wrong. A refilter of a flat map cannot notice that the rung
    ///   classification underneath it contradicts the reference data; the
    ///   ladder refuses on exactly that.
    ///
    /// So a state whose producer computes no liquidity leaves this empty, and
    /// [`LimitKind::MinLiquidity`] records nothing — which is safe only
    /// because that producer files [`Self::unevaluated`] and
    /// `PreTradeChecker::check` refuses on it. Anything that fills this map
    /// without being able to explain its own silence re-opens the gap.
    pub liquidatable_within: BTreeMap<String, f64>,
    // Gross exposure per counterparty used to be a map of its own here. It is
    // now a bucket of `axis_exposures` under `COUNTERPARTY_AXIS`, because the
    // separate map had no producer: `RiskState::from_figures` never filled it,
    // no aggregate counted it, and the only writer was
    // `PreTradeChecker::project` adding one instrument's delta to an empty
    // balance. `MaxCounterpartyExposure` therefore evaluated an empty loop on
    // every book while counting in `LimitCheck::evaluated`. Charging the
    // counterparty as an axis puts it on the same running per-bucket counter
    // every other axis limit already reads, so there is one derivation of the
    // number rather than two.
    /// Notional of the order being checked, when checking one.
    pub order_notional: Option<Decimal>,
    /// Instrument the order concerns.
    pub order_subject: Option<String>,
    /// Figures the producer of this state set out to compute and could not,
    /// keyed by the figure's own name and carrying the refusal that stopped
    /// it.
    ///
    /// **A non-empty map refuses orders.** `PreTradeChecker::check` rejects
    /// every order while one entry stands, and that is the point of the field
    /// rather than a side effect of it. Every limit that reads a keyed figure
    /// takes its `None` arm when the key is absent — [`LimitKind::MinLiquidity`]
    /// looks `liquidatable_within` up by horizon and records nothing when
    /// there is nothing there — so at the venue an unevaluated control and a
    /// control that passed are the same event: no breach. That is not
    /// hypothetical here. `Platform::liquidity_ladder` refuses a book whose
    /// rungs do not get more expensive as they descend, which one listed
    /// instrument quoted wider than 250bps is enough to cause; the refusal
    /// left `liquidatable_within` empty, the shipped `liquidity` floor
    /// abstained, and a book that had just refused ten orders out of ten
    /// accepted ten out of ten on the same universe with one spread changed.
    ///
    /// The message is kept, not just the fact, because "the floor did not run"
    /// and "the floor did not run because the catalogue quotes AAA at 300bps"
    /// are different sentences to the operator who has to fix it.
    ///
    /// Empty by default, and that means *no figure was attempted and failed* —
    /// not "everything is fine". Only a producer knows what it tried, so only
    /// a producer fills this. A state built by a caller that never computes a
    /// liquidity ladder carries no claim about liquidity either way.
    pub unevaluated: BTreeMap<String, String>,
    /// Gross exposure per venue, keyed by venue ID, read by
    /// [`LimitKind::MaxVenueExposure`] and [`LimitKind::MaxVenueNotionalRate`].
    ///
    /// **No production code writes this map.** That is why neither venue
    /// limit is in [`LimitSet::conservative_default`]: a venue limit there
    /// would either never fire (when an absent venue read as zero, which it
    /// once did) or refuse every order (now that an absent venue is refused).
    /// A venue limit belongs in a shipped set only alongside a producer — the
    /// kernel's `risk_state` — that fills this map for the venue it names.
    pub venue_exposures: BTreeMap<String, Decimal>,
    /// The most gross exposure the capital survival kernel will stand behind,
    /// read by [`LimitKind::MaxSurvivalGross`]. `None` means no survival
    /// figure was computed for this state, and that limit refuses on it.
    pub survival_gross_ceiling: Option<Decimal>,
    /// Gross exposure before the order under check, written by the pre-trade
    /// projection so a limit can tell an order that adds risk from one that
    /// sheds it. `None` on a state that is not a projection.
    pub gross_before_order: Option<Decimal>,
    /// Maintenance required over post-haircut observed cover, read by
    /// [`LimitKind::MaxMarginUtilisation`]. `None` when no venue statement was
    /// observed, which that limit records nothing on. Infinite when a venue is
    /// observed with maintenance due and no cover at all.
    ///
    /// This is the book as it stands, the figure a monitor or a report reads.
    /// The limit itself prefers [`RiskState::margin_basis`], which lets it
    /// charge the order under check; this stays the fallback for a state that
    /// carries no basis.
    pub margin_utilisation: Option<f64>,
    /// The per-venue cover and debit behind `margin_utilisation`, with the
    /// maintenance rate, so [`LimitKind::MaxMarginUtilisation`] can recompute
    /// the figure from the *projected* counterparty axis. `None` when no venue
    /// statement was observed.
    pub margin_basis: Option<MarginBasis>,
    /// Equity left after held capital and unfunded commitments, as a fraction
    /// of equity, read by [`LimitKind::MinFundingBuffer`]. `None` when no
    /// commitment stands.
    pub funding_buffer: Option<f64>,
    /// Option sensitivities per unit of signed notional, keyed by
    /// instrument, read by [`LimitKind::MaxBookGamma`] and
    /// [`LimitKind::MaxBookVega`] through [`Self::book_convexity`] (ADR
    /// 0492).
    ///
    /// **An instrument absent from this map is unmeasured, not linear.** The
    /// kernel writes an entry for every catalogue record whose convexity it
    /// can state — zeros for a linear instrument, the record's own Greeks for
    /// an option — and none for a record whose Greeks are missing or not
    /// finite. Reading an absent key as zero is how an option nobody priced
    /// would pass a gamma limit, so the two limits refuse on it instead.
    pub convexity: BTreeMap<String, Convexity>,
    /// The book's convexity before the order under check, written by the
    /// pre-trade projection when the pre-order book was measurable, so the
    /// two convexity limits can tell an order that adds gamma or vega from
    /// one that sheds it. `None` on a state that is not a projection, and on
    /// a projection of a book that was itself unmeasured.
    pub convexity_before_order: Option<BookConvexity>,
}

impl RiskState {
    /// The book's gamma and vega from [`Self::position_notionals`] and
    /// [`Self::convexity`], or the first held instrument (in key order) the
    /// map holds no sensitivities for.
    ///
    /// A position of zero notional contributes nothing and needs no entry: a
    /// closed position has no convexity left to measure. The `Decimal` →
    /// `f64` crossing is here because Greeks are statistics, not money; the
    /// notional is read once per position and never written back.
    pub fn book_convexity(&self) -> std::result::Result<BookConvexity, String> {
        let mut book = BookConvexity {
            gamma: 0.0,
            vega: 0.0,
        };
        for (instrument, notional) in &self.position_notionals {
            if notional.is_zero() {
                continue;
            }
            let Some(sensitivity) = self.convexity.get(instrument) else {
                return Err(instrument.clone());
            };
            let notional = notional.to_f64();
            book.gamma += notional * sensitivity.gamma_per_notional;
            book.vega += notional * sensitivity.vega_per_notional;
        }
        Ok(book)
    }

    /// Evaluate one convexity limit: `pick` chooses the figure and `scale`
    /// turns it into the limit's units. Shared by both arms so the gamma and
    /// vega limits cannot drift apart in what they exempt.
    fn convexity_reading(
        &self,
        pick: impl Fn(&BookConvexity) -> f64,
        scale: impl Fn(f64) -> f64,
    ) -> ConvexityReading {
        match self.book_convexity() {
            Ok(after) => {
                let observed = scale(pick(&after).abs());
                // An order that does not raise the absolute figure is how a
                // book over its bound comes back inside, and is never refused
                // by it. Only a projection carries a "before".
                let sheds = self
                    .convexity_before_order
                    .is_some_and(|before| pick(&after).abs() <= pick(&before).abs());
                if sheds {
                    ConvexityReading::Exempt
                } else {
                    ConvexityReading::Measured(observed)
                }
            }
            // A book that cannot be measured may still be wound down: an
            // order that does not raise gross is the way out of a position
            // whose Greeks are missing, and refusing it would trap the book.
            Err(_) if self.sheds_gross() => ConvexityReading::Exempt,
            Err(instrument) => ConvexityReading::Unmeasured(instrument),
        }
    }

    /// Whether this state is a projection of an order that does not raise
    /// gross. Only a projection can say so: a bare state carries no "before".
    fn sheds_gross(&self) -> bool {
        matches!(self.gross_before_order, Some(before) if self.gross_exposure <= before)
    }

    /// `value` as a fraction of equity, or infinity when there is no equity to
    /// divide by.
    ///
    /// The infinity is a statement that the ratio is undefined, and
    /// [`Limit::assess`] now reads it as one: a non-positive-equity book
    /// refuses every limit measured against equity. It used to breach the
    /// ceilings by ordinary arithmetic and pass the floors in silence — `inf`
    /// is not less than a cash-buffer bound of 0.02 — so an insolvent book was
    /// reported as inside the one limit that exists to notice it had run out
    /// of money.
    fn ratio(&self, value: Decimal) -> f64 {
        if !self.equity.is_positive() {
            return f64::INFINITY;
        }
        value.to_f64() / self.equity.to_f64()
    }

    /// Record that a figure this state was meant to carry could not be
    /// computed, with the refusal that stopped it.
    ///
    /// Deliberately not a setter for the figure itself. A producer that could
    /// not compute a number must not be able to file a substitute for it: a
    /// fabricated zero passes nothing and fails everything, a fabricated one
    /// passes everything, and both read downstream as a measurement. This
    /// records the absence and leaves the number absent.
    ///
    /// `figure` is a fixed name from the producer's own source — it reaches a
    /// metric label — and never anything derived from an instrument, a
    /// strategy or an order.
    pub fn with_unevaluated(
        mut self,
        figure: impl Into<String>,
        refusal: impl Into<String>,
    ) -> Self {
        self.unevaluated.insert(figure.into(), refusal.into());
        self
    }

    /// Populate the tail figures the given limits will read, from a return
    /// series.
    ///
    /// [`LimitKind::MaxValueAtRisk`] and [`LimitKind::MaxExpectedShortfall`]
    /// look their figure up in a map keyed by confidence and record nothing
    /// when the key is absent. Until anything filled those maps, both limits
    /// shipped in [`LimitSet::conservative_default`] took the `None` arm on
    /// every book, so every deployment believed it held two controls it did
    /// not have. A control that cannot fire reads as protection and is not.
    ///
    /// [`LimitKind::MaxVolatility`] read the same way: no key, just
    /// `RiskState::volatility` itself, which no production caller ever set —
    /// `RiskState::from_figures` does not touch it and `PreTradeChecker::project`
    /// deliberately leaves it alone, so the shipped volatility limit was the
    /// same defect under a different name, just without a map to expose it.
    /// It is filled here because this is the one place a return series and the
    /// limit set that needs it are already both in hand.
    ///
    /// The value-at-risk and expected-shortfall keys are derived from each
    /// configured limit's own confidence, formatted exactly as the limit
    /// formats it when it reads. Computing a fixed set of confidences here
    /// instead would put the key on one side of a rounding boundary and the
    /// lookup on the other — `{:.2}` of 0.975 is `0.97`, and the default
    /// expected-shortfall limit uses 0.975 — and the limit would go on
    /// silently never evaluating.
    ///
    /// `returns` are period returns of the whole book, already in `f64`:
    /// this is the crossing point from the book's [`Decimal`] equity to a
    /// statistic, and the caller makes it by dividing consecutive equity
    /// samples. A series shorter than two is refused like a poisoned one:
    /// each figure the limit set asks for is filed under
    /// [`Self::unevaluated`], because a zero nobody computed would pass every
    /// one of these limits and look like evidence the book has no risk at
    /// all. Leaving the maps empty and the volatility field untouched was not
    /// enough — the field's untouched value *is* that zero.
    ///
    /// **A series carrying a value that is not finite is refused here rather
    /// than measured**, and the refusal is filed under [`Self::unevaluated`]
    /// for each of the three figures the limit set actually asked for, so
    /// `PreTradeChecker::check` rejects while it stands. It cannot be left for
    /// [`Limit::assess`] to catch downstream, because one poisoned return
    /// leaves the three figures disagreeing about whether they were
    /// measurable at all: `qip_numerics::stats::quantile` *filters* non-finite
    /// values before it sorts, so value at risk and expected shortfall come
    /// back finite, plausible, and computed over a series that is not the one
    /// supplied — a measurement of a book that does not exist — while
    /// `stats::stddev` propagates, so volatility comes back `NaN`. Only the
    /// second of those is visible to a comparison. Refusing the input is the
    /// only place both are caught.
    ///
    /// Filing [`Self::unevaluated`] from here is not the move
    /// `with_liquidity_horizons` was deleted for making. That method would
    /// have had to invent a reason for somebody else's silence; this one is
    /// the producer of these three figures and states its own — which index of
    /// the series it could not use, and what was there.
    pub fn with_tail_risk(mut self, limits: &LimitSet, returns: &[f64]) -> Self {
        // Fewer than two returns is a book that cannot yet be measured, and
        // the figures are filed unevaluated rather than left at their
        // defaults. Until 2026-12-10 this returned early: the two maps stayed
        // empty, so value at risk and expected shortfall took their `None`
        // arm and recorded nothing, and `volatility` stayed at the `0.0` the
        // state was built with, so `MaxVolatility` compared an invented zero
        // against its bound and passed (wave 1204, lane B15's callers
        // reader, R12-RISK-4095). A cold-start book now refuses an order the
        // shipped set would gate on a tail figure, until it has two returns.
        let refusal = if returns.len() < 2 {
            Some(format!(
                "{} return(s) in the series, and the tail statistics need at least two; a \
                 book that cannot yet be measured is not a book with no risk",
                returns.len()
            ))
        } else {
            returns
                .iter()
                .enumerate()
                .find(|(_, value)| !value.is_finite())
                .map(|(index, value)| {
                    format!(
                        "return {index} of {} is {value}, so the series cannot be measured; the \
                         tail statistics are not derived from it",
                        returns.len()
                    )
                })
        };
        if let Some(refusal) = refusal {
            for limit in &limits.limits {
                match limit.kind {
                    LimitKind::MaxValueAtRisk { .. } => {
                        self = self.with_unevaluated(VALUE_AT_RISK_FIGURE, refusal.as_str());
                    }
                    LimitKind::MaxExpectedShortfall { .. } => {
                        self = self.with_unevaluated(EXPECTED_SHORTFALL_FIGURE, refusal.as_str());
                    }
                    LimitKind::MaxVolatility { .. } => {
                        self = self.with_unevaluated(VOLATILITY_FIGURE, refusal.as_str());
                    }
                    _ => {}
                }
            }
            return self;
        }
        for limit in &limits.limits {
            match limit.kind {
                LimitKind::MaxValueAtRisk { confidence, .. } => {
                    self.value_at_risk.insert(
                        format!("{confidence:.2}"),
                        crate::metrics::historical_var(returns, confidence),
                    );
                }
                LimitKind::MaxExpectedShortfall { confidence, .. } => {
                    self.expected_shortfall.insert(
                        format!("{confidence:.2}"),
                        crate::metrics::expected_shortfall(returns, confidence),
                    );
                }
                LimitKind::MaxVolatility { .. } => {
                    self.volatility = crate::metrics::annualised_volatility(returns);
                }
                _ => {}
            }
        }
        self
    }
}

/// The outcome of checking a state against a limit set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimitCheck {
    pub breaches: Vec<LimitBreach>,
    /// Number of limits evaluated, so a check against an empty set is visible.
    pub evaluated: usize,
}

impl LimitCheck {
    /// Whether anything blocks.
    pub fn is_blocked(&self) -> bool {
        self.breaches.iter().any(LimitBreach::blocks)
    }

    /// Whether the state requires reducing risk, not merely stopping.
    ///
    /// **This implies [`Self::is_blocked`]** — a breach that forces a
    /// reduction is a breach that blocks — and the implication is the reason
    /// the order of the two questions matters at every call site. The one
    /// production caller, `qip_investment_agents`'s `RiskControl`, asked
    /// `is_blocked()` first and this second, so the second arm was unreachable
    /// and the `forcing_reduction()` marks on the shipped `leverage`,
    /// `drawdown` and `daily-loss` limits changed nothing anywhere. Ask this
    /// one first.
    pub fn requires_reduction(&self) -> bool {
        !self.forcing_reduction().is_empty()
    }

    /// The breaches that block *and* demand the book be brought back inside
    /// the limit, worst first.
    ///
    /// Separate from [`Self::blocking`] because the two answer different
    /// questions for an operator: how many limits stop new risk, and how many
    /// of those the desk declared cannot be left standing. A caller that had
    /// only the first had to report the blocking count on both arms, which is
    /// how the reduction arm came to describe itself with
    /// `blocking.len().max(1)` — a number that is right only when every
    /// blocking breach happens to force a reduction.
    pub fn forcing_reduction(&self) -> Vec<&LimitBreach> {
        self.blocking()
            .into_iter()
            .filter(|breach| breach.forces_reduction)
            .collect()
    }

    /// Breaches that block, worst first.
    pub fn blocking(&self) -> Vec<&LimitBreach> {
        let mut blocking: Vec<&LimitBreach> = self.breaches.iter().filter(|b| b.blocks()).collect();
        blocking.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| {
                    b.utilisation
                        .partial_cmp(&a.utilisation)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.limit_name.cmp(&b.limit_name))
        });
        blocking
    }

    pub fn warnings(&self) -> Vec<&LimitBreach> {
        self.breaches
            .iter()
            .filter(|b| b.severity == Severity::Warning)
            .collect()
    }

    /// A single sentence naming what blocked.
    pub fn reason(&self) -> String {
        match self.blocking().first() {
            None => "within all limits".to_string(),
            Some(worst) => format!(
                "{} ({}): {} against a limit of {} — {}",
                worst.limit_name,
                worst.severity.as_str(),
                format_number(worst.observed),
                format_number(worst.bound),
                worst.detail
            ),
        }
    }
}

fn format_number(value: f64) -> String {
    if value.abs() >= 1000.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.4}")
    }
}

/// A named collection of limits.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LimitSet {
    pub name: String,
    pub limits: Vec<Limit>,
}

/// The wire shape of a committed limits *document* — what
/// [`LimitSet::from_document`] parses, kept as a type of its own so
/// `#[serde(deny_unknown_fields)]` lands here and nowhere else.
///
/// Security review LOW-3: an unrecognised key — `autonomy_ceiling` at the
/// root, `live` on one limit — was silently ignored rather than refused
/// before this type existed, so a document a reviewer approved because it
/// named twelve familiar limits could also carry a key nobody argued for in
/// an ADR and nobody would ever see again once the file loaded. `LimitSet`
/// and `Limit` themselves stay exactly as permissive as they always were:
/// they are also the artefact type `RecalibrationApprovalEntry::artefact`
/// journals (ADR 0061), produced by this process and never read back from
/// outside it, and a field added to either for a reason unrelated to the
/// file format must not become a boot-time refusal.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitSetDocument {
    name: String,
    limits: Vec<LimitDocument>,
}

/// One entry of [`LimitSetDocument`]. See its comment for why this exists
/// separately from [`Limit`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LimitDocument {
    name: String,
    kind: LimitKind,
    warning_threshold: f64,
    critical_multiple: f64,
    forces_reduction: bool,
    rationale: String,
}

impl From<LimitDocument> for Limit {
    fn from(document: LimitDocument) -> Self {
        Self {
            name: document.name,
            kind: document.kind,
            warning_threshold: document.warning_threshold,
            critical_multiple: document.critical_multiple,
            forces_reduction: document.forces_reduction,
            rationale: document.rationale,
            // A committed document states a ceiling. `LimitDocument` has no
            // such key and refuses unknown ones, so a file cannot arrive
            // claiming to be narrowed already.
            narrowing: None,
        }
    }
}

impl From<LimitSetDocument> for LimitSet {
    fn from(document: LimitSetDocument) -> Self {
        Self {
            name: document.name,
            limits: document.limits.into_iter().map(Limit::from).collect(),
        }
    }
}

impl LimitSet {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            limits: Vec::new(),
        }
    }

    pub fn with(mut self, limit: Limit) -> Self {
        self.limits.push(limit);
        self
    }

    pub fn len(&self) -> usize {
        self.limits.len()
    }

    pub fn is_empty(&self) -> bool {
        self.limits.is_empty()
    }

    /// A committed limits document, parsed and validated against the shipped
    /// set, or the reason it was refused — prefixed `configuration: {path}`
    /// so a root's start-up failure names the file.
    ///
    /// The document is the serialised [`LimitSet`] — what a signed
    /// recalibration's artefact renders as (ADR 0061) — parsed through
    /// [`LimitSetDocument`], which refuses an unrecognised key rather than
    /// ignoring it, and then validated through [`Self::validate`] against
    /// [`Self::conservative_default`], which is what makes "a file may move
    /// a bound, never remove a control" a property of every root rather
    /// than of a reviewer's attention.
    pub fn from_document(text: &str, path: &str) -> Result<Self> {
        Self::from_document_against(text, path, &Self::conservative_default())
    }

    /// [`Self::from_document`] validated against `shipped` rather than the
    /// desk's [`Self::conservative_default`].
    ///
    /// A process whose gate ships a different set — the edge cell's, which
    /// carries only the limits the cell can produce a figure for — still
    /// needs the same two properties of the file: an unknown key refused, and
    /// no shipped control removed by omission. Validating such a file against
    /// the desk's set would demand value-at-risk and drawdown limits the cell
    /// then refuses to install, so no file could ever load.
    pub fn from_document_against(text: &str, path: &str, shipped: &LimitSet) -> Result<Self> {
        let document: LimitSetDocument = serde_json::from_str(text).map_err(|error| {
            Error::invalid(format!(
                "configuration: {path} does not hold a valid limit set: {error}. The document is \
                 the JSON of a LimitSet — a `name` and a `limits` array whose every entry \
                 carries name, kind, warning_threshold, critical_multiple, forces_reduction and \
                 rationale, and nothing else — which is exactly what a signed recalibration's \
                 artefact renders as"
            ))
        })?;
        let set: Self = document.into();
        set.validate(shipped).map_err(|error| {
            Error::invalid(format!("configuration: {path} {}", error.message()))
        })?;
        Ok(set)
    }

    /// Whether this set is one a process may boot on, given the set it ships
    /// with.
    ///
    /// Refuses: an empty set name; no limits at all; a limit with an empty
    /// or duplicated name, or no rationale (the shipped set asserts every
    /// limit explains itself, and a limit nobody can explain does not ship
    /// from a file either); a set name or a limit name containing a control
    /// character (either would reach the "differs from shipped in" boot
    /// banner or a refusal message unescaped, unlike a metric label, which
    /// `qip-observability`'s renderer does escape); a bound, horizon or
    /// confidence that is not a finite number in its range (a non-finite
    /// bound disarms the limit — see [`Limit::assess`] — and a non-positive
    /// one refuses nothing or everything); a `warning_threshold` outside
    /// `(0, 1]`; a
    /// `critical_multiple` outside `[1, MAX_SANE_CRITICAL_MULTIPLE]`; **any
    /// limit in `shipped` whose name this set does not carry**; and, for
    /// every name this set shares with `shipped`, a limit whose *kind*, axis,
    /// bucket, confidence, horizon or `forces_reduction` differs from the
    /// shipped limit of that name — everything a recalibration does not
    /// move. The first of those is the rule ADR 0061 states as "a file may
    /// move a bound, never remove a control": the governed path loosens one
    /// bound at a time on evidence, and a file that dropped
    /// `expected-shortfall` would be a control removed by omission, which is
    /// the defect this repository already records under that name. The
    /// second closes the same rule's other half: a file that kept every
    /// shipped name but replaced what the name measured was a control
    /// removed while its label stayed, which is worse, because the diff a
    /// reviewer checks against is the list of names.
    ///
    /// Deliberately no "not looser than the shipped set" check on the bound
    /// itself. Loosening the bound through the file *is* the governed
    /// path — it is how a signed recalibration reaches a process — so
    /// refusing it here would refuse the one thing the file exists to
    /// carry; [`Self::bound_differences`] is how that loosening is made
    /// visible instead of prevented.
    pub fn validate(&self, shipped: &LimitSet) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(Error::invalid(
                "names no limit set; a set with no name cannot be told from another in a banner",
            ));
        }
        // Security review LOW-4: the set's name reaches the boot banner's
        // `println!` unescaped — unlike a metric label, which
        // `qip-observability`'s renderer does escape — so a name carrying a
        // control character could forge a line in the process log. Refusing
        // it here is the same fix `qip-observability::escape_label_value`
        // makes for a different surface: a name is not the place for a
        // character nobody reading a log line would expect.
        if self.name.chars().any(char::is_control) {
            return Err(Error::invalid(format!(
                "names a limit set as {:?}, which contains a control character; a name that \
                 reaches a boot banner or a log line must not be able to forge one",
                self.name
            )));
        }
        if self.limits.is_empty() {
            return Err(Error::invalid(format!(
                "holds no limits under the name {}; a process with no limits is not a \
                 deployment with a permissive desk, it is one with no risk engine",
                self.name
            )));
        }
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for limit in &self.limits {
            let name = limit.name.trim();
            if name.is_empty() {
                return Err(Error::invalid(format!(
                    "carries a {} limit with no name; a breach it records could be charged to \
                     nothing",
                    limit.kind.label()
                )));
            }
            // The same refusal as the set's own name, above: a limit's name
            // reaches the "differs from shipped in" banner line, a breach's
            // `limit_name`, and every refusal message this crate writes.
            if name.chars().any(char::is_control) {
                return Err(Error::invalid(format!(
                    "carries a limit named {name:?}, which contains a control character; a name \
                     that reaches a boot banner or a log line must not be able to forge one"
                )));
            }
            if !names.insert(name) {
                return Err(Error::invalid(format!(
                    "carries two limits named {name}; a recalibration of that name could not say \
                     which bound it moved"
                )));
            }
            if limit.rationale.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "carries {name} with no rationale; a limit nobody can explain does not ship"
                )));
            }
            let bound = limit.kind.bound();
            if !bound.is_finite() || bound <= 0.0 {
                return Err(Error::invalid(format!(
                    "carries {name} with a bound of {bound}; a bound must be a finite positive \
                     number, because anything else either refuses nothing or refuses everything"
                )));
            }
            if let LimitKind::MinLiquidity { days, .. } = &limit.kind
                && (!days.is_finite() || *days <= 0.0)
            {
                return Err(Error::invalid(format!(
                    "carries {name} with a horizon of {days} days; the horizon must be a finite \
                     positive number of days"
                )));
            }
            if let LimitKind::MaxValueAtRisk { confidence, .. }
            | LimitKind::MaxExpectedShortfall { confidence, .. } = &limit.kind
                && (!confidence.is_finite() || *confidence <= 0.0 || *confidence >= 1.0)
            {
                return Err(Error::invalid(format!(
                    "carries {name} at a confidence of {confidence}; a tail confidence is a \
                     finite number strictly between zero and one"
                )));
            }
            if !limit.warning_threshold.is_finite()
                || limit.warning_threshold <= 0.0
                || limit.warning_threshold > 1.0
            {
                return Err(Error::invalid(format!(
                    "carries {name} with a warning threshold of {}; the threshold is a fraction \
                     of the bound in (0, 1]",
                    limit.warning_threshold
                )));
            }
            if !limit.critical_multiple.is_finite()
                || limit.critical_multiple < 1.0
                || limit.critical_multiple > MAX_SANE_CRITICAL_MULTIPLE
            {
                return Err(Error::invalid(format!(
                    "carries {name} with a critical multiple of {}; the multiple is a finite \
                     number in [1, {MAX_SANE_CRITICAL_MULTIPLE}], because a breach cannot be \
                     critical below the bound it breached and one past the top of that range \
                     could never be reached by any real book, which disarms the escalation as \
                     surely as turning it off",
                    limit.critical_multiple
                )));
            }
        }
        // The coverage loop: not merely that every shipped name is present,
        // but that the limit behind each name is a shape a recalibration of
        // the shipped limit could have produced — same kind, same axis,
        // bucket, confidence and horizon where the kind carries one, same
        // `forces_reduction`. Only the bound may differ, because moving the
        // bound is what a recalibration is (ADR 0061 §7). A file that kept
        // every name but replaced `order-notional`'s kind with `MaxLeverage`,
        // or turned off `forces_reduction` on `leverage`, used to pass this
        // loop entirely: it checked presence by name and nothing else, so a
        // reviewer who confirmed all twelve names were still there would see
        // a control disarmed under its own label.
        let by_name: BTreeMap<&str, &Limit> = self
            .limits
            .iter()
            .map(|limit| (limit.name.as_str(), limit))
            .collect();
        for control in &shipped.limits {
            let Some(candidate) = by_name.get(control.name.as_str()) else {
                return Err(Error::invalid(format!(
                    "does not carry {}, which the shipped set {} does; a limits file may move a \
                     bound and never remove a control, because a control removed by omission \
                     reads as protection to everyone who did not read the diff",
                    control.name, shipped.name
                )));
            };
            if let Some(field) = candidate.kind.structural_difference(&control.kind) {
                return Err(Error::invalid(format!(
                    "carries {} with a different {field} than the shipped set {} does; a limits \
                     file may move a bound and never remove a control, and changing a control's \
                     {field} under its own name removes the control while keeping its label",
                    control.name, shipped.name
                )));
            }
            if candidate.forces_reduction != control.forces_reduction {
                return Err(Error::invalid(format!(
                    "carries {} with forces_reduction {}, but the shipped set {} carries it as \
                     {}; a control that stops forcing a reduction under its own name is \
                     weakened, not moved",
                    control.name,
                    candidate.forces_reduction,
                    shipped.name,
                    control.forces_reduction
                )));
            }
        }
        Ok(())
    }

    /// The names of shipped limits whose bound in `self` differs from the
    /// bound `shipped` carries under the same name.
    ///
    /// Meaningful only once `self` has passed [`Self::validate`] against
    /// `shipped` — before that guarantee, a name in common could differ in
    /// kind or axis too, and calling the difference "a bound" would be
    /// wrong. Used to print the "differs from shipped in" banner line: the
    /// loosening a signed recalibration produces is exactly the thing ADR
    /// 0061 exists to make visible, not to prevent.
    ///
    /// Exact equality is deliberate: the bound is exactly what a
    /// recalibration is allowed to move, in either direction, and a bound
    /// unmoved by even the smallest representable amount is not the loosening
    /// this line exists to name.
    #[allow(clippy::float_cmp)]
    pub fn bound_differences(&self, shipped: &LimitSet) -> Vec<String> {
        let by_name: BTreeMap<&str, &Limit> = self
            .limits
            .iter()
            .map(|limit| (limit.name.as_str(), limit))
            .collect();
        shipped
            .limits
            .iter()
            .filter(|control| {
                by_name
                    .get(control.name.as_str())
                    .is_some_and(|candidate| candidate.kind.bound() != control.kind.bound())
            })
            .map(|control| control.name.clone())
            .collect()
    }

    /// The set with exactly one limit's bound replaced, by name.
    ///
    /// The artefact a signed recalibration produces (ADR 0061): the running
    /// set, unchanged in every other respect, with the one bound the
    /// evidence was about moved. Returned rather than applied — this type
    /// has no method that mutates a bound in place, and the kernel has no
    /// method that installs a set after boot, so the only way this set
    /// reaches a process is as a file that process reads at start-up.
    ///
    /// Refuses a name the set does not carry, because a recalibration of a
    /// rule that is not in the set is a recalibration of nothing; and
    /// refuses through [`LimitKind::with_bound`] a bound the kind cannot
    /// hold.
    pub fn rebound(&self, rule: &str, bound: f64) -> Result<Self> {
        let mut rebound = self.clone();
        let limit = rebound
            .limits
            .iter_mut()
            .find(|limit| limit.name == rule)
            .ok_or_else(|| {
                Error::not_found(format!(
                    "the limit set {} carries no limit named {rule}; the names it carries are {}",
                    self.name,
                    self.limits
                        .iter()
                        .map(|limit| limit.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?;
        limit.kind = limit.kind.with_bound(bound)?;
        Ok(rebound)
    }

    /// Evaluate every limit against a state.
    pub fn check(&self, state: &RiskState) -> LimitCheck {
        let mut breaches = Vec::new();
        for limit in &self.limits {
            breaches.extend(self.evaluate(limit, state));
        }
        LimitCheck {
            breaches,
            evaluated: self.limits.len(),
        }
    }

    fn evaluate(&self, limit: &Limit, state: &RiskState) -> Vec<LimitBreach> {
        let mut out = Vec::new();
        let mut record = |observed: f64, bound: f64, subject: Option<String>, detail: String| {
            let (severity, detail) = match limit.assess(observed, bound) {
                Assessment::Within => return,
                Assessment::Binds(severity) => (severity, detail),
                // Blocking, and [`Severity::Critical`] rather than
                // [`Severity::Breach`] because the two mean different things
                // to the desk: a breach is fixed by sending less, and a figure
                // that is not a number is not fixed by sending less at all —
                // it is fixed by whoever produced it. That is exactly the
                // "intervention beyond blocking one order" the arm names.
                //
                // `observed` and `bound` are carried through untouched. A
                // substituted figure would read downstream as a measurement,
                // and the whole defect being closed here is a number nobody
                // computed being read as one somebody did.
                Assessment::Uncomparable => (
                    Severity::Critical,
                    format!(
                        "{detail}: {observed} against a bound of {bound} is not a comparison — \
                         a limit is not evaluated against a figure that is not a finite number, \
                         so the order is refused rather than passed; correct the producer of \
                         the figure, not the limit"
                    ),
                ),
            };
            // A breach of a narrowed limit names all three figures (ADR 0405
            // clause 5). The observation is compared against `bound`, the
            // limit in force; a reader who knows only the operator's file
            // would otherwise see an order refused inside the bound the file
            // states and have no way to say why.
            let detail = match &limit.narrowing {
                Some(narrowing) => format!(
                    "{detail}; the limit in force, {bound}, is the operator's ceiling of {} \
                     narrowed by the desk mandate's risk tolerance of {} (ADR 0405)",
                    narrowing.ceiling, narrowing.tolerance
                ),
                None => detail,
            };
            out.push(LimitBreach {
                limit_name: limit.name.clone(),
                limit_kind: limit.kind.label().to_string(),
                severity,
                observed,
                bound,
                utilisation: if bound.abs() > 1e-12 {
                    observed / bound
                } else {
                    f64::INFINITY
                },
                subject,
                detail,
                forces_reduction: limit.forces_reduction,
                narrowing: limit.narrowing,
            });
        };

        match &limit.kind {
            LimitKind::MaxOrderNotional { limit: bound } => {
                if let Some(notional) = state.order_notional {
                    record(
                        notional.abs().to_f64(),
                        bound.to_f64(),
                        state.order_subject.clone(),
                        "single order notional".into(),
                    );
                }
            }
            LimitKind::MaxPositionNotional { limit: bound } => {
                for (instrument, notional) in &state.position_notionals {
                    record(
                        notional.abs().to_f64(),
                        bound.to_f64(),
                        Some(instrument.clone()),
                        format!("position notional in {instrument}"),
                    );
                }
            }
            LimitKind::MaxPositionWeight { limit: bound } => {
                for (instrument, notional) in &state.position_notionals {
                    record(
                        state.ratio(notional.abs()),
                        *bound,
                        Some(instrument.clone()),
                        format!("{instrument} as a fraction of equity"),
                    );
                }
            }
            LimitKind::MaxLeverage { limit: bound } => {
                record(
                    state.ratio(state.gross_exposure),
                    *bound,
                    None,
                    "gross exposure over equity".into(),
                );
            }
            LimitKind::MaxNetExposure { limit: bound } => {
                record(
                    state.ratio(state.net_exposure.abs()),
                    *bound,
                    None,
                    "net exposure over equity".into(),
                );
            }
            LimitKind::MaxConcentration { axis, limit: bound } => {
                let Some(buckets) = state.axis_exposures.get(axis) else {
                    return out;
                };
                let total: Decimal = buckets.values().map(|v| v.abs()).sum();
                if !total.is_positive() {
                    return out;
                }
                for (bucket, value) in buckets {
                    record(
                        value.abs().to_f64() / total.to_f64(),
                        *bound,
                        Some(bucket.clone()),
                        format!("share of gross exposure in {axis} bucket {bucket}"),
                    );
                }
            }
            LimitKind::MaxAxisWeight { axis, limit: bound } => {
                let Some(buckets) = state.axis_exposures.get(axis) else {
                    // An instrument the catalogue holds no record for reaches
                    // no bucket at all (`qip-kernel`'s `exposure_axes`), so an
                    // absent axis is a fact about the reference data and not a
                    // concentration. Refusing here would refuse an order for
                    // something the book did not do.
                    return out;
                };
                for (bucket, value) in buckets {
                    // No guard on a zero denominator and no early return:
                    // `RiskState::ratio` answers `f64::INFINITY` on
                    // non-positive equity, which `Limit::assess` refuses as a
                    // comparison it could not make, so a book with no equity
                    // fails every weight limit instead of silently skipping
                    // them. The share-of-gross arm above returns early on a
                    // zero axis total, and that early return is the fail-open
                    // half of the same defect.
                    record(
                        state.ratio(value.abs()),
                        *bound,
                        Some(bucket.clone()),
                        format!("{axis} bucket {bucket} as a fraction of equity"),
                    );
                }
            }
            LimitKind::MaxBucketExposure {
                axis,
                bucket,
                limit: bound,
            } => {
                let value = state
                    .axis_exposures
                    .get(axis)
                    .and_then(|b| b.get(bucket))
                    .copied()
                    .unwrap_or(Decimal::ZERO);
                record(
                    state.ratio(value.abs()),
                    *bound,
                    Some(bucket.clone()),
                    format!("exposure to {axis} bucket {bucket}"),
                );
            }
            LimitKind::MaxVolatility { limit: bound } => {
                record(
                    state.volatility,
                    *bound,
                    None,
                    "annualised portfolio volatility".into(),
                );
            }
            LimitKind::MaxValueAtRisk {
                confidence,
                limit: bound,
            } => {
                let key = format!("{confidence:.2}");
                if let Some(value) = state.value_at_risk.get(&key) {
                    record(
                        *value,
                        *bound,
                        None,
                        format!("value at risk at {confidence:.0}%"),
                    );
                }
            }
            LimitKind::MaxExpectedShortfall {
                confidence,
                limit: bound,
            } => {
                let key = format!("{confidence:.2}");
                if let Some(value) = state.expected_shortfall.get(&key) {
                    record(
                        *value,
                        *bound,
                        None,
                        format!("expected shortfall at {confidence:.0}%"),
                    );
                }
            }
            LimitKind::MaxDrawdown { limit: bound } => {
                record(
                    state.drawdown,
                    *bound,
                    None,
                    "drawdown from the running peak".into(),
                );
            }
            LimitKind::MaxDailyLoss { limit: bound } => {
                record(
                    state.daily_loss,
                    *bound,
                    None,
                    "loss today over equity".into(),
                );
            }
            LimitKind::MinLiquidity { days, fraction } => {
                let key = format!("{days:.0}");
                if let Some(value) = state.liquidatable_within.get(&key) {
                    record(
                        *value,
                        *fraction,
                        None,
                        format!("fraction liquidatable within {days:.0} days"),
                    );
                }
            }
            LimitKind::MaxDaysToLiquidate { limit: bound } => {
                for (instrument, days) in &state.days_to_liquidate {
                    record(
                        *days,
                        *bound,
                        Some(instrument.clone()),
                        format!("days to exit {instrument}"),
                    );
                }
            }
            LimitKind::MaxCounterpartyExposure { limit: bound } => {
                // An absent axis records nothing, exactly as `MaxAxisWeight`
                // treats an absent axis: a book whose fills were never charged
                // to a counterparty made no statement about counterparty
                // concentration, and inventing a breach for it would refuse
                // orders over reference data rather than over the book.
                let Some(counterparties) = state.axis_exposures.get(COUNTERPARTY_AXIS) else {
                    return out;
                };
                for (counterparty, value) in counterparties {
                    record(
                        state.ratio(value.abs()),
                        *bound,
                        Some(counterparty.clone()),
                        format!("exposure to {counterparty}"),
                    );
                }
            }
            LimitKind::MinCashBuffer { limit: bound } => {
                record(
                    state.ratio(state.cash),
                    *bound,
                    None,
                    "cash over equity".into(),
                );
            }
            // Both venue arms refuse a venue the state holds no figure for.
            // They used to read it as `Decimal::ZERO`, and since nothing in
            // production writes `venue_exposures` that made the shipped
            // `venue-exposure-simulated` limit pass every real book while
            // counting in `LimitCheck::evaluated` — the `MaxExpectedShortfall`
            // defect in a new place. The absence is carried as NaN so it
            // takes `Assessment::Uncomparable`, the one refusal path this file
            // already has for a figure that is not a number, and reaches the
            // desk as Critical naming the producer as the thing to fix.
            //
            // This differs deliberately from `MaxAxisWeight`'s absent axis,
            // which records nothing: an axis is absent because the catalogue
            // holds no record for an instrument, whereas a venue limit names
            // its venue, so an absent venue figure can only mean the producer
            // never computed the number this limit exists to read.
            LimitKind::MaxVenueExposure {
                venue,
                limit: bound,
            } => match state.venue_exposures.get(venue) {
                Some(value) => record(
                    state.ratio(value.abs()),
                    *bound,
                    Some(venue.clone()),
                    format!("gross exposure to venue {venue}"),
                ),
                None => record(
                    f64::NAN,
                    *bound,
                    Some(venue.clone()),
                    format!("gross exposure to venue {venue} has no figure in the risk state"),
                ),
            },
            LimitKind::MaxVenueNotionalRate {
                venue,
                limit: bound,
            } => match state.venue_exposures.get(venue) {
                Some(value) => record(
                    value.abs().to_f64(),
                    *bound,
                    Some(venue.clone()),
                    format!("notional to venue {venue} in currency units (circuit breaker)"),
                ),
                None => record(
                    f64::NAN,
                    *bound,
                    Some(venue.clone()),
                    format!("notional to venue {venue} has no figure in the risk state"),
                ),
            },
            LimitKind::MaxSurvivalGross { limit: bound } => {
                // A projection that does not raise gross is de-risking, and
                // a survival ceiling never stands in the way of that. Only a
                // projection can say so: a bare state carries no "before".
                if let Some(before) = state.gross_before_order
                    && state.gross_exposure <= before
                {
                    return out;
                }
                match state.survival_gross_ceiling {
                    Some(ceiling) if ceiling.is_positive() => record(
                        state.gross_exposure.to_f64() / ceiling.to_f64(),
                        *bound,
                        None,
                        format!(
                            "gross exposure over the {ceiling} the capital survival kernel \
                             released"
                        ),
                    ),
                    // A ceiling of zero is the survival kernel releasing
                    // nothing: any gross at all is beyond it. Carried as an
                    // infinite ratio so it binds as Critical through the
                    // same refusal arm a non-number takes.
                    Some(ceiling) => record(
                        if state.gross_exposure.is_zero() {
                            0.0
                        } else {
                            f64::INFINITY
                        },
                        *bound,
                        None,
                        format!(
                            "the capital survival kernel released {ceiling} of gross and the \
                             order would carry {}",
                            state.gross_exposure
                        ),
                    ),
                    None => record(
                        f64::NAN,
                        *bound,
                        None,
                        "gross exposure against a survival ceiling the risk state does not carry"
                            .into(),
                    ),
                }
            }
            LimitKind::MaxMarginUtilisation { limit: bound } => {
                // An order that does not raise gross is the way out of a call
                // and is never refused by it, exactly as `MaxSurvivalGross`
                // treats a book above its ceiling; a margin limit that
                // refused the sale that cures the call would hold the book in
                // it.
                if state.sheds_gross() {
                    return out;
                }
                // With a basis the figure is recomputed from the projected
                // counterparty axis, so the order under check is charged
                // before the comparison (an unprojected figure let through
                // the single order that took a covered book into a call), and
                // it is the worst single venue, never a pool.
                let utilisation = match &state.margin_basis {
                    Some(basis) => {
                        Some(basis.worst_utilisation(state.axis_exposures.get(COUNTERPARTY_AXIS)))
                    }
                    None => state.margin_utilisation,
                };
                if let Some(utilisation) = utilisation {
                    record(
                        utilisation,
                        *bound,
                        None,
                        "maintenance required over observed post-haircut cover, worst venue".into(),
                    );
                }
            }
            LimitKind::MinFundingBuffer { limit: bound } => {
                // Same exemption, same reason: selling is how a book below its
                // funding floor gets back above it.
                if state.sheds_gross() {
                    return out;
                }
                if let Some(buffer) = state.funding_buffer {
                    record(
                        buffer,
                        *bound,
                        None,
                        "equity left after held capital and unfunded commitments".into(),
                    );
                }
            }
            LimitKind::MaxBookGamma { limit: bound } => {
                match state.convexity_reading(|book| book.gamma, |gamma| gamma) {
                    ConvexityReading::Exempt => {}
                    ConvexityReading::Measured(gamma) => record(
                        gamma,
                        *bound,
                        None,
                        "absolute book gamma from the catalogue's per-unit Greeks".into(),
                    ),
                    ConvexityReading::Unmeasured(instrument) => record(
                        f64::NAN,
                        *bound,
                        Some(instrument.clone()),
                        format!(
                            "book gamma cannot be measured: the catalogue states no Greeks for \
                             {instrument}, and an unmeasured gamma is not a flat one"
                        ),
                    ),
                }
            }
            LimitKind::MaxBookVega { limit: bound } => {
                let equity = state.equity;
                let over_equity = |vega: f64| {
                    if equity.is_positive() {
                        vega / equity.to_f64()
                    } else {
                        f64::INFINITY
                    }
                };
                match state.convexity_reading(|book| book.vega, over_equity) {
                    ConvexityReading::Exempt => {}
                    ConvexityReading::Measured(vega) => record(
                        vega,
                        *bound,
                        None,
                        "absolute book vega per volatility point as a fraction of equity".into(),
                    ),
                    ConvexityReading::Unmeasured(instrument) => record(
                        f64::NAN,
                        *bound,
                        Some(instrument.clone()),
                        format!(
                            "book vega cannot be measured: the catalogue states no Greeks for \
                             {instrument}, and an unmeasured vega is not a flat one"
                        ),
                    ),
                }
            }
        }
        out
    }

    /// The limit set the platform ships with for paper trading.
    ///
    /// Deliberately conservative. These are the defaults a deployment starts
    /// from and tightens; they are not calibrated to any particular mandate.
    ///
    /// The two per-axis caps measure a bucket against **equity**, not against
    /// gross exposure. They were share-of-gross until ADR 0027, and a share of
    /// gross is 100% for the first position in an empty book, so the set
    /// refused the first order of every deployment that fed it a real
    /// catalogue. The bounds are unchanged at 0.35 and 0.60 so that the
    /// denominator is the only thing this change moved; against a
    /// `position-weight` of 0.10 they bind at four names in one sector and six
    /// in one country, which is a real control and not a calibrated one. The
    /// numbers are the desk's.
    pub fn conservative_default() -> Self {
        Self::new("conservative-paper")
            .with(
                Limit::new(
                    "order-notional",
                    LimitKind::MaxOrderNotional {
                        limit: Decimal::from_int(250_000),
                    },
                )
                .with_rationale("bounds the damage of a single mis-sized order"),
            )
            .with(
                Limit::new(
                    "position-weight",
                    LimitKind::MaxPositionWeight { limit: 0.10 },
                )
                .with_rationale("no single name may dominate the book"),
            )
            .with(
                Limit::new("leverage", LimitKind::MaxLeverage { limit: 1.5 })
                    .forcing_reduction()
                    .with_rationale("gross exposure beyond this cannot be unwound in a stress"),
            )
            .with(
                Limit::new(
                    "sector-concentration",
                    LimitKind::MaxAxisWeight {
                        axis: "sector".into(),
                        limit: 0.35,
                    },
                )
                .with_rationale(
                    "a sector bet must be deliberate, not accumulated: no sector may hold more \
                     than this share of equity",
                ),
            )
            .with(
                Limit::new(
                    "country-concentration",
                    LimitKind::MaxAxisWeight {
                        axis: "country".into(),
                        limit: 0.60,
                    },
                )
                .with_rationale("bounds single-jurisdiction political and currency risk"),
            )
            .with(
                Limit::new(
                    "manager-concentration",
                    LimitKind::MaxAxisWeight {
                        axis: MANAGER_AXIS.into(),
                        limit: 0.20,
                    },
                )
                .with_rationale(
                    "a private-market position is a bet on its manager's judgement as much as \
                     on its assets, and a manager cannot be exited: no manager may hold more \
                     than a fifth of equity across every fund and vehicle it runs",
                ),
            )
            .with(
                Limit::new(
                    "vintage-concentration",
                    LimitKind::MaxAxisWeight {
                        axis: VINTAGE_AXIS.into(),
                        limit: 0.30,
                    },
                )
                .with_rationale(
                    "commitments drawn in one year are one bet on that year's entry prices, and \
                     the bet cannot be unwound for the life of the lockup: no vintage may hold \
                     more than this share of equity",
                ),
            )
            .with(
                Limit::new(
                    "causal-driver-concentration",
                    LimitKind::MaxAxisWeight {
                        axis: crate::shared_cause::CAUSAL_DRIVER_AXIS.into(),
                        limit: 0.50,
                    },
                )
                .with_rationale(
                    "no single mechanism may drive more than half the book: positions \
                     diversified by instrument and by factor can still share one cause, and \
                     that is the concentration nothing else here can see",
                ),
            )
            .with(
                Limit::new(
                    "factor-concentration",
                    LimitKind::MaxAxisWeight {
                        axis: crate::shared_cause::FACTOR_AXIS.into(),
                        limit: 1.20,
                    },
                )
                .with_rationale(
                    "bounds beta-weighted systematic exposure, which the leverage cap cannot \
                     see: a book at 1.4 gross in names that move 1.5 times the market is not \
                     the same risk as one at 1.4 gross in names that move half of it",
                ),
            )
            .with(
                Limit::new("volatility", LimitKind::MaxVolatility { limit: 0.25 })
                    .with_rationale("keeps the book inside its stated risk profile"),
            )
            .with(
                Limit::new(
                    "value-at-risk",
                    LimitKind::MaxValueAtRisk {
                        confidence: 0.99,
                        limit: 0.05,
                    },
                )
                .with_rationale("a one-in-a-hundred day must not cost more than this"),
            )
            .with(
                Limit::new(
                    "expected-shortfall",
                    LimitKind::MaxExpectedShortfall {
                        confidence: 0.975,
                        limit: 0.08,
                    },
                )
                .with_rationale("bounds the average loss beyond the value-at-risk point"),
            )
            .with(
                Limit::new("drawdown", LimitKind::MaxDrawdown { limit: 0.15 })
                    .forcing_reduction()
                    .with_rationale("halts trading before a drawdown becomes unrecoverable"),
            )
            .with(
                Limit::new("daily-loss", LimitKind::MaxDailyLoss { limit: 0.04 })
                    .forcing_reduction()
                    .with_rationale("stops a bad day from becoming a bad quarter"),
            )
            .with(
                Limit::new(
                    "liquidity",
                    LimitKind::MinLiquidity {
                        days: 5.0,
                        fraction: 0.80,
                    },
                )
                .with_rationale("most of the book must be exitable within a week"),
            )
            .with(
                Limit::new("cash-buffer", LimitKind::MinCashBuffer { limit: 0.02 })
                    .with_rationale("settlement and margin need headroom"),
            )
            .with(
                Limit::new(
                    "margin-utilisation",
                    LimitKind::MaxMarginUtilisation { limit: 1.0 },
                )
                .with_rationale(
                    "an order must not deepen a margin call the platform has already reported:                      maintenance may not exceed the cover the desk's statements show",
                ),
            )
            .with(
                Limit::new("funding-buffer", LimitKind::MinFundingBuffer { limit: 0.02 })
                    .with_rationale(
                        "cash over equity cannot see a drawdown notice due next week: equity                          left after held capital and unfunded commitments needs headroom too",
                    ),
            )
            // Added by R12-RISK-4097. Strictly an addition: no limit above
            // moved. 0.60 is the loosest weight any axis cap in this set
            // already admits (`country-concentration`), so a custodian is
            // never allowed more of the book than a jurisdiction is.
            .with(
                Limit::new(
                    "custodian-concentration",
                    LimitKind::MaxAxisWeight {
                        axis: CUSTODIAN_AXIS.into(),
                        limit: 0.60,
                    },
                )
                .with_rationale(
                    "capital held at one custodian is one failure away from being capital \
                     held nowhere: no custodian may hold more than this share of equity, \
                     however sound its statement reads today",
                ),
            )
            // Added by R12-RES-7104. A narrowing and never a withdrawal: a
            // venue is withdrawn on feasibility evidence and on nothing else.
            // A quarter of equity is the tightest single-name-style bound in
            // the set (`position-weight` is a tenth of equity per name, a
            // venue carries many names), chosen so that a venue whose
            // simulated entry prices are persistently wrong carries at most
            // a quarter of the book on prices nobody can vouch for.
            .with(
                Limit::new(
                    "twin-misfit-venue-gross",
                    LimitKind::MaxAxisWeight {
                        axis: VENUE_TWIN_MISFIT_AXIS.into(),
                        limit: 0.25,
                    },
                )
                .with_rationale(
                    "a venue the twin has persistently mispriced is a venue whose simulated \
                     fills the book cannot rely on: it may carry at most a quarter of equity \
                     until the twin's error comes back inside the measured bound",
                ),
            )
            // Added by R12-RISK-1162 (ADR 0462). Strictly additions: no
            // limit above moved. Operational: a venue the platform withdrew
            // on feasibility evidence is at least as unreliable as one whose
            // twin misprices it, so it carries no more than the misfit cap's
            // quarter of equity — the same figure, not a new one. Systemic:
            // one causal mechanism reaching two or more regions may carry no
            // more of equity than one sector may (`sector-concentration`'s
            // 0.35), which sits inside the causal-driver cap's 0.50, so the
            // contagion cap fires on books the driver cap admits.
            .with(
                Limit::new(
                    "operational-failure-venue-gross",
                    LimitKind::MaxAxisWeight {
                        axis: crate::operational::OPERATIONAL_FAILURE_AXIS.into(),
                        limit: 0.25,
                    },
                )
                .with_rationale(
                    "gross stranded at a venue the platform withdrew for failing its order \
                     path cannot be adjusted through that venue: it may carry at most a \
                     quarter of equity before new risk elsewhere is refused",
                ),
            )
            .with(
                Limit::new(
                    "systemic-contagion",
                    LimitKind::MaxAxisWeight {
                        axis: crate::systemic::SYSTEMIC_CONTAGION_AXIS.into(),
                        limit: 0.35,
                    },
                )
                .with_rationale(
                    "a causal driver whose held positions span regions turns one shock into \
                     contagion the per-country cap cannot see: no such driver may carry more \
                     of equity than one sector may",
                ),
            )
        // No venue limit ships here. `venue-exposure-simulated` did, and
        // nothing in production writes `RiskState::venue_exposures`, so it
        // read zero on every book and could not fire. Restore it only in the
        // same change that gives the kernel's `risk_state` a writer for the
        // venue it names; with an absent venue now refused, shipping it
        // without one would refuse every order instead.
    }
}

/// What a convexity limit read from a state.
enum ConvexityReading {
    /// The order sheds the figure, or sheds gross on an unmeasured book.
    Exempt,
    /// The figure in the limit's own units.
    Measured(f64),
    /// The held instrument the catalogue states no sensitivities for.
    Unmeasured(String),
}

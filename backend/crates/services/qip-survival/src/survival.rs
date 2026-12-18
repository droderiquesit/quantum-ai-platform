//! The capital survival kernel in the cycle: what DECIDE may size against, and
//! the ceiling the Risk Gate holds orders to (R12-CAPITAL-4086, 4087, 4089;
//! R12-RISK-4116..4124, 7205; R12-CAPITAL-7204).
//!
//! `qip_capital::CapitalSurvivalState` held the priority waterfall — NAV,
//! reserved cash, margin, collateral, settlement, funding maturity, hedge
//! capacity, stressed liquidity, and what is left as opportunity — and nothing
//! in the runtime constructed one. The construction budget was the free
//! balance less unfunded commitments, so hedge capacity and the stressed-
//! liquidity reserve were withheld from nothing, and the stress report
//! SIMULATE produced every cycle was read by a gauge and an accessor and
//! changed no number anything was sized against. A book that would not
//! survive its own worst scenario sized its next position exactly as one that
//! would.
//!
//! [`SurvivalGovernor::size`] now runs the waterfall every construction, from
//! the platform's own ledgers:
//!
//! | Tier | Derived from |
//! |---|---|
//! | total capital (NAV) | tracked equity |
//! | free cash | equity less the reservation ledger's active holds — `Platform::deployable_capital`'s own figure |
//! | reserved cash | the reservation ledger's active holds |
//! | margin | [`CapitalObligations::margin_required`] — the cross-margin review's maintenance on every venue carrying gross |
//! | collateral | [`CapitalObligations::collateral_encumbered`] |
//! | settlement | [`CapitalObligations::settlement_due`] |
//! | funding maturity | the commitment book's unfunded total |
//! | emergency reserve | [`SurvivalPolicy::emergency_reserve_fraction`] of equity, carried on the NAV-floor tier |
//! | hedge capacity | [`SurvivalPolicy::hedge_capacity_fraction`] of equity |
//! | stressed-liquidity reserve | the excess of the worst stressed loss over the tolerance ([`TailResponse`]) |
//! | deployable / opportunity | what is left |
//!
//! Margin, collateral and settlement arrive through the [`CapitalObligations`]
//! trait rather than as numbers a caller types in, because "a reserve typed in
//! by a caller is not an account" (R12-CAPITAL-4087). The platform implements
//! it over the cross-margin review it already runs every cycle
//! (`qip-kernel`'s `cross_margin`) **combined with the ledger of record** once one has
//! been observed ([`CombinedObligations`], fed by
//! `Platform::observe_ledger_obligations` from `qip-ledgerd`'s balances): the
//! ledger's booked margin where it exceeds the review's, its pledged
//! collateral beyond that margin, and its owed, unsettled accruals. Until a
//! ledger reading arrives, collateral and settlement read zero because
//! nothing has been read — the review has no source for either — and that is
//! the gap a deployment closes by feeding the ledger, not a figure anybody
//! measured.
//!
//! # The ceiling the gate reads, and the reservations inside it
//!
//! [`SurvivalGovernor::gross_ceiling`] is the gross the kernel stands behind:
//! the book's gross now, **plus the capital already held for proposals that
//! have not yet traded, plus the hedge capacity, plus what this construction
//! released**. The held term is the reservation accounting
//! `LimitKind::MaxSurvivalGross` needed before it could ship in the kernel's
//! limit set (`install_survival_limit` (in `qip-kernel`, which composes this crate with the Risk Brain)): without it a proposal approved on
//! one cycle and executed on a later one was sized inside a budget, held its
//! capital in the reservation ledger, and was then vetoed by a ceiling that
//! had been recomputed from a `free` balance that no longer counted that hold
//! — the survival limit refusing exactly the orders the survival kernel had
//! already paid for. The hedge term is there because the capacity is withheld
//! *so that a hedge can be held*; a ceiling that excluded it would veto the
//! hedge the waterfall reserved capital for.
//!
//! A construction the waterfall refuses does not leave the previous ceiling
//! standing. It drops the ceiling to the gross already held plus what is
//! already reserved: nothing new is stood behind, an order that sheds gross
//! still passes (the limit's own de-risking arm), and the book is not halted
//! for holding what it holds. Leaving the previous, larger ceiling in place
//! after a refusal would be the survival kernel saying "nothing" to DECIDE and
//! "carry on" to the gate in the same cycle.
//!
//! # Two derivations, reconciled
//!
//! `Platform::deployable_capital` already answers "equity less holds less
//! commitments". The waterfall answers the same question with two more tiers
//! withheld, so the two must reconcile exactly — opportunity plus margin,
//! collateral, settlement, emergency reserve, hedge and stressed reserve equals
//! deployable — and a construction where they do not is refused. Two independent claims about one balance disagree eventually; this
//! is where the disagreement becomes a refusal rather than a size.
//!
//! # Contraction only
//!
//! Every tier withholds, the confidence governor multiplies by a factor in
//! `(0, 1]`, and the result is checked against the deployable capital it was
//! derived from: [`SizingBudget::released`] can never exceed what the ledger
//! already allowed. A tail world the book does not survive can shrink the next
//! construction to a refusal; it can never make one larger.
//!
//! # Enforcement stays with the gate
//!
//! This module sizes; it does not stop orders. What it releases becomes
//! [`SurvivalGovernor::gross_ceiling`], which the kernel writes into the
//! `RiskState` every pre-trade check reads, where `LimitKind::MaxSurvivalGross`
//! evaluates it deterministically. No alpha or model component reaches this
//! module's inputs except through measurements it refuses when malformed, and
//! none can raise its output (R12-CAPITAL-7204).

use crate::confidence::{ConfidenceDecision, ConfidenceSignals, ThesisView};
use qip_capital::{CapitalSurvivalState, SurvivalReport};
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use serde::{Deserialize, Serialize};

/// The name the survival limit carries in every limit set the kernel runs.
pub const SURVIVAL_LIMIT_NAME: &str = "survival-gross";

/// The bound the kernel's survival limit carries: gross may not exceed the
/// ceiling the survival kernel released. One constant, so the limit the
/// kernel installs and the one `install_survival_limit` (in `qip-kernel`, which composes this crate with the Risk Brain) will accept from a
/// handed-in set cannot drift apart.
pub const SURVIVAL_LIMIT_BOUND: f64 = 1.0;

/// The configuration variable a composition root reads the hedge-capacity
/// fraction from. Read in `apps/*/src/main.rs` and nowhere else.
pub const HEDGE_CAPACITY_VARIABLE: &str = "QIP_SURVIVAL_HEDGE_FRACTION";

/// The configuration variable a composition root reads the emergency-reserve
/// fraction from.
pub const EMERGENCY_RESERVE_VARIABLE: &str = "QIP_SURVIVAL_EMERGENCY_FRACTION";

/// The hedge capacity a shipped binary withholds when nothing is configured:
/// five per cent of equity.
///
/// Not calibrated to any mandate, and said so: it is the restrictive default
/// a deployment starts from, in the same register as
/// `LimitSet::conservative_default`. Before it existed every binary ran with
/// [`SurvivalPolicy::default`]'s zero, because no composition root called
/// `Platform::set_survival_policy`, so the hedge tier of the waterfall
/// withheld nothing in any process that has ever run (R12-CAPITAL-4089). It is
/// also a **floor**: a configured figure below it is refused at start-up,
/// because a setting that relaxes a safety default stops the process rather
/// than lowering it (principle 3).
pub const SHIPPED_HEDGE_CAPACITY_FRACTION: Decimal = Decimal::from_raw(50_000_000);

/// The emergency reserve a shipped binary withholds when nothing is
/// configured: five per cent of equity, never released to opportunity. A
/// floor for the same reason as [`SHIPPED_HEDGE_CAPACITY_FRACTION`].
pub const SHIPPED_EMERGENCY_RESERVE_FRACTION: Decimal = Decimal::from_raw(50_000_000);

/// The operator's survival settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurvivalPolicy {
    hedge_capacity_fraction: Decimal,
    #[serde(default)]
    emergency_reserve_fraction: Decimal,
}

impl Default for SurvivalPolicy {
    /// No hedge capacity and no emergency reserve withheld. Zero is not a
    /// claim that hedging needs no capital; it is the library's absence of a
    /// configured figure. A shipped binary never runs on it: every
    /// composition root takes [`SurvivalPolicy::from_settings`], whose unset
    /// value is [`SurvivalPolicy::shipped`]. The tail tier needs no setting —
    /// it is measured every cycle.
    fn default() -> Self {
        Self {
            hedge_capacity_fraction: Decimal::ZERO,
            emergency_reserve_fraction: Decimal::ZERO,
        }
    }
}

impl SurvivalPolicy {
    /// Withhold `fraction` of equity as hedge capacity before any opportunity
    /// capital is released. Refuses a fraction outside `[0, 1)`: a negative
    /// one would release capital the waterfall withholds, and one of a whole
    /// or more leaves nothing to trade and should be a halt, not a sizing.
    pub fn with_hedge_capacity_fraction(fraction: Decimal) -> Result<Self> {
        Self::new(fraction, Decimal::ZERO)
    }

    /// Both fractions. Refuses either outside `[0, 1)` and a sum of a whole
    /// or more, for the reason [`Self::with_hedge_capacity_fraction`] gives.
    pub fn new(hedge_capacity: Decimal, emergency_reserve: Decimal) -> Result<Self> {
        for (name, fraction) in [
            ("hedge-capacity", hedge_capacity),
            ("emergency-reserve", emergency_reserve),
        ] {
            if fraction.is_negative() || fraction >= Decimal::ONE {
                return Err(Error::invalid(format!(
                    "a {name} fraction of {fraction} is outside [0, 1); halt the book rather \
                     than reserve all of it, and never reserve less than nothing"
                )));
            }
        }
        let sum = hedge_capacity
            .checked_add(emergency_reserve)
            .ok_or_else(|| Error::numeric("the survival fractions overflow".to_string()))?;
        if sum >= Decimal::ONE {
            return Err(Error::invalid(format!(
                "a hedge capacity of {hedge_capacity} and an emergency reserve of \
                 {emergency_reserve} withhold the whole book between them; halt it instead"
            )));
        }
        Ok(Self {
            hedge_capacity_fraction: hedge_capacity,
            emergency_reserve_fraction: emergency_reserve,
        })
    }

    /// What a shipped binary runs when nothing is configured.
    pub fn shipped() -> Self {
        Self {
            hedge_capacity_fraction: SHIPPED_HEDGE_CAPACITY_FRACTION,
            emergency_reserve_fraction: SHIPPED_EMERGENCY_RESERVE_FRACTION,
        }
    }

    /// The policy a composition root runs, from the two configuration values
    /// it read — `None` where the variable is unset.
    ///
    /// Unset is [`Self::shipped`], never zero. A value that does not parse as
    /// a decimal, lies outside `[0, 1)`, or sits **below** the shipped figure
    /// is refused with the variable named: a typo that read as zero, or a
    /// deployment that quietly halved its reserves, is exactly the
    /// configuration principle 3 says must stop the process. Raising either
    /// fraction is always admitted — it only contracts what is released.
    pub fn from_settings(hedge: Option<&str>, emergency: Option<&str>) -> Result<Self> {
        let read = |variable: &str, value: Option<&str>, floor: Decimal| -> Result<Decimal> {
            let Some(text) = value else {
                return Ok(floor);
            };
            let fraction = Decimal::parse(text.trim()).ok_or_else(|| {
                Error::invalid(format!(
                    "configuration: {variable}={text:?} is not a decimal fraction; set a value \
                     in [{floor}, 1) or unset it for the shipped {floor}"
                ))
            })?;
            if fraction < floor {
                return Err(Error::invalid(format!(
                    "configuration: {variable}={fraction} is below the shipped {floor}; a \
                     survival reserve is raised by configuration and never lowered — unset it to \
                     run the shipped figure"
                )));
            }
            Ok(fraction)
        };
        let hedge = read(
            HEDGE_CAPACITY_VARIABLE,
            hedge,
            SHIPPED_HEDGE_CAPACITY_FRACTION,
        )?;
        let emergency = read(
            EMERGENCY_RESERVE_VARIABLE,
            emergency,
            SHIPPED_EMERGENCY_RESERVE_FRACTION,
        )?;
        Self::new(hedge, emergency)
            .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))
    }

    pub fn hedge_capacity_fraction(&self) -> Decimal {
        self.hedge_capacity_fraction
    }

    pub fn emergency_reserve_fraction(&self) -> Decimal {
        self.emergency_reserve_fraction
    }

    /// One line for a start-up banner.
    pub fn describe(&self) -> String {
        format!(
            "{} of equity withheld as hedge capacity and {} as emergency reserve before any \
             opportunity capital is released",
            self.hedge_capacity_fraction, self.emergency_reserve_fraction
        )
    }
}

/// The three obligations the platform's own ledgers carry that the waterfall
/// withholds beside the reservation holds and the commitment book
/// (R12-CAPITAL-4086, 4087).
///
/// A trait rather than three fields a caller fills, so that the figure is
/// always *derived from* something that holds the account — today the
/// cross-margin review, tomorrow a ledger of record with margin, collateral
/// and settlement accounts — and never typed in beside it. Each method refuses
/// rather than answering zero when its source cannot be read.
pub trait CapitalObligations {
    /// What venues require to stay posted against the exposure carried there.
    fn margin_required(&self) -> Result<Decimal>;
    /// Collateral pledged against obligations **other than** the margin above,
    /// so the same money is never withheld twice.
    fn collateral_encumbered(&self) -> Result<Decimal>;
    /// Cash owed for trades that have executed and not yet settled.
    fn settlement_due(&self) -> Result<Decimal>;
}

/// The ledger of record as an obligation source (R12-CAPITAL-4087): margin
/// booked, collateral pledged, and cash owed and not yet settled, folded from
/// `qip-ledgerd`'s balances by [`qip_capital::LedgerObligations`]. See that
/// module for what each figure counts and what it refuses.
///
/// Collateral here is the whole pledge. [`CombinedObligations`] is what the
/// platform sizes against, and it withholds only the part of the pledge the
/// margin does not already account for.
impl CapitalObligations for qip_capital::LedgerObligations {
    fn margin_required(&self) -> Result<Decimal> {
        Ok(self.margin())
    }

    fn collateral_encumbered(&self) -> Result<Decimal> {
        Ok(self.collateral())
    }

    fn settlement_due(&self) -> Result<Decimal> {
        Ok(self.settlement())
    }
}

/// The cross-margin review and the ledger of record, read together: what
/// the platform's waterfall withholds once the ledger has been observed.
///
/// * **Margin** is the larger of the two. They are two claims about one
///   fact — the review's a model rate on the gross carried, the ledger's a
///   requirement a venue made and the ledger booked — and two claims about
///   one fact will disagree; withholding the smaller would release the
///   difference on whichever claim happened to be lower.
/// * **Collateral** is the ledger's pledge less that margin, never below
///   zero. A pledge is how a margin requirement is met, so the part of it
///   that covers the margin is the margin's cover and is already withheld;
///   the excess is encumbered beyond it. Withholding both whole would count
///   the same money twice, which is the trait's own rule.
/// * **Settlement** is the ledger's owed accruals plus the desk's sale
///   proceeds still in settlement on the venue's own calendar. The review
///   sees neither.
///
/// With no ledger observed this is the review alone — collateral and
/// settlement read zero because nothing has been read, which the platform
/// states on `Platform::observe_ledger_obligations` in `qip-kernel` rather than
/// here.
#[derive(Debug)]
pub struct CombinedObligations<'a, R: CapitalObligations> {
    pub review: &'a R,
    pub ledger: Option<&'a qip_capital::LedgerObligations>,
    /// Desk sale proceeds the venue's settlement calendar has not yet made
    /// usable (`Platform::unsettled_sale_proceeds`), withheld on the
    /// settlement tier beside the ledger's owed accruals.
    pub unsettled_sales: Decimal,
}

impl<R: CapitalObligations> CapitalObligations for CombinedObligations<'_, R> {
    fn margin_required(&self) -> Result<Decimal> {
        let reviewed = self.review.margin_required()?;
        Ok(match self.ledger {
            Some(ledger) => reviewed.max(ledger.margin()),
            None => reviewed,
        })
    }

    fn collateral_encumbered(&self) -> Result<Decimal> {
        let Some(ledger) = self.ledger else {
            return self.review.collateral_encumbered();
        };
        let margin = self.margin_required()?;
        let excess = ledger
            .collateral()
            .checked_sub(margin)
            .ok_or_else(|| Error::numeric("collateral less margin overflows".to_string()))?;
        let excess = excess.max(Decimal::ZERO);
        excess
            .checked_add(self.review.collateral_encumbered()?)
            .ok_or_else(|| Error::numeric("encumbered collateral overflows".to_string()))
    }

    fn settlement_due(&self) -> Result<Decimal> {
        if self.unsettled_sales.is_negative() {
            return Err(Error::invalid(format!(
                "unsettled sale proceeds read {}; proceeds below nothing would release capital",
                self.unsettled_sales
            )));
        }
        let owed = self
            .ledger
            .map_or(Decimal::ZERO, |ledger| ledger.settlement());
        self.review
            .settlement_due()?
            .checked_add(owed)
            .and_then(|due| due.checked_add(self.unsettled_sales))
            .ok_or_else(|| Error::numeric("unsettled cash overflows".to_string()))
    }
}

/// What a tail world the book does not survive withheld.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TailResponse {
    /// The world that cost the most.
    pub scenario: String,
    pub loss_fraction: f64,
    /// The tolerance the loss was measured against.
    pub tolerance: f64,
    /// The excess of the loss over the tolerance, in money: what the book
    /// would have to stand behind beyond what it accepted, withheld as the
    /// stressed-liquidity reserve. Zero when the book survives.
    pub reserve: Decimal,
    /// Every world the book fails at the tolerance, the worst included,
    /// worst first and ties by name. Empty when the book survives.
    ///
    /// Recorded for the record only: `reserve` is the worst world's excess and
    /// nothing here is added to it, because the worlds are alternatives, not
    /// concurrent losses, and a reserve summed across them would withhold
    /// capital twice for the same equity. Without this list a failed world
    /// that another one outranked left no trace on the cycle's record.
    pub failed: Vec<WorldLoss>,
    /// Every world SIMULATE priced for this construction, the survivors
    /// beside the failures, worst first and ties by name (R12-RISK-4121).
    /// `failed` is the subset over the tolerance. Without the survivors the
    /// record could say which worlds the book failed and could not say which
    /// it was judged against and passed, so "the book survives
    /// counterparty failure" was a claim the log could not replay.
    #[serde(default)]
    pub priced: Vec<WorldLoss>,
}

impl TailResponse {
    pub fn survives(&self) -> bool {
        self.reserve.is_zero()
    }
}

/// One world a stress priced, as SIMULATE reported it: its name and its loss
/// as a positive fraction of equity (`f64`, a statistic).
///
/// Data rather than the kernel's `StressReport` (ADR 0464). That report is
/// built from `qip-simulation-engine`'s types, and the simulation engine's
/// closure holds `qip-strategy` and `qip-evolution`; a survival kernel that
/// named the report would have an alpha crate in its closure. A record of two
/// fields has no behaviour for a caller to substitute, which a trait object
/// handed in by the kernel would (ADR 0127, "What would make this wrong").
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldLoss {
    pub scenario: String,
    pub loss_fraction: f64,
}

/// Every world one stress priced. The kernel assembles it from its stress
/// report — the library, the adversarial sequence, every causal driver and
/// the generated tail worlds, every number SIMULATE computed and not a
/// curated subset of them (`StressReport::worlds` in `qip-kernel`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StressedWorlds {
    pub worlds: Vec<WorldLoss>,
}

/// The worst loss any world in `stress` produced, and its name.
pub fn worst_world(stress: &StressedWorlds) -> Option<(String, f64)> {
    stress
        .worlds
        .iter()
        .map(|w| (w.scenario.clone(), w.loss_fraction))
        // A loss that is not a number is the worst loss there is: it is
        // carried as infinity so it wins the comparison and refuses below.
        .map(|(name, loss)| (name, if loss.is_nan() { f64::INFINITY } else { loss }))
        .fold(
            None,
            |worst: Option<(String, f64)>, (name, loss)| match worst {
                Some((_, held)) if held >= loss => worst,
                _ => Some((name, loss)),
            },
        )
}

/// The stressed-liquidity reserve `stress` demands of a book with `equity`.
///
/// `None` when nothing was stressed. A stressed loss that cannot be turned into
/// money — infinite, or past what a `Decimal` holds — refuses: a reserve that
/// could not be computed must not be read as a reserve of zero.
pub fn tail_response(
    stress: Option<&StressedWorlds>,
    equity: Decimal,
    tolerance: f64,
) -> Result<Option<TailResponse>> {
    let Some((scenario, loss_fraction)) = stress.and_then(worst_world) else {
        return Ok(None);
    };
    let excess = (loss_fraction - tolerance).max(0.0);
    // The statistics-to-money crossing, made once and here: the stressed loss
    // is an `f64` fraction from the scenario tester, the reserve is money.
    let reserve = if excess == 0.0 {
        Decimal::ZERO
    } else {
        Decimal::from_f64(excess * equity.to_f64())
            .filter(|reserve| !reserve.is_negative())
            .ok_or_else(|| {
                Error::numeric(format!(
                    "the {scenario} world's loss of {loss_fraction} of equity cannot be carried \
                     as a reserve; nothing is sized against a tail that cannot be measured"
                ))
            })?
    };
    let mut failed: Vec<WorldLoss> = stress
        .map(|stress| {
            stress
                .worlds
                .iter()
                .map(|world| WorldLoss {
                    scenario: world.scenario.clone(),
                    // As in `worst_world`: a loss that is not a number fails.
                    loss_fraction: if world.loss_fraction.is_nan() {
                        f64::INFINITY
                    } else {
                        world.loss_fraction
                    },
                })
                .filter(|world| world.loss_fraction > tolerance)
                .collect()
        })
        .unwrap_or_default();
    failed.sort_by(|a, b| {
        b.loss_fraction
            .total_cmp(&a.loss_fraction)
            .then_with(|| a.scenario.cmp(&b.scenario))
    });
    let mut priced: Vec<WorldLoss> = stress
        .map(|stress| {
            stress
                .worlds
                .iter()
                .map(|world| WorldLoss {
                    scenario: world.scenario.clone(),
                    loss_fraction: if world.loss_fraction.is_nan() {
                        f64::INFINITY
                    } else {
                        world.loss_fraction
                    },
                })
                .collect()
        })
        .unwrap_or_default();
    priced.sort_by(|a, b| {
        b.loss_fraction
            .total_cmp(&a.loss_fraction)
            .then_with(|| a.scenario.cmp(&b.scenario))
    });
    Ok(Some(TailResponse {
        scenario,
        loss_fraction,
        tolerance,
        reserve,
        failed,
        priced,
    }))
}

/// The ledger's own figures for one construction, read by the caller from the
/// platform's state at the instant `deployable_capital` resynced it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LedgerFigures {
    pub equity: Decimal,
    /// Active reservation holds.
    pub held: Decimal,
    /// The part of [`Self::held`] that is parked in a yield instrument
    /// (ADR 0159). It is withheld from opportunity like any hold, but it backs
    /// no proposal, so it is not capital the survival kernel stands behind and
    /// [`Self::standing`] leaves it out of the gross ceiling. Counting it
    /// there would let a routed placement raise the ceiling the Risk Gate
    /// holds orders to by exactly the amount that was just taken out of play.
    pub parked: Decimal,
    /// The part of [`Self::held`] that backs no proposal and is not parked:
    /// the exploration budget (§13.2), held out of opportunity for probes
    /// rather than for an approved trade (R12-CAPITAL-4086). Like
    /// [`Self::parked`], [`Self::standing`] leaves it out of the gross
    /// ceiling. Counting it there let the Risk Gate admit an ordinary order
    /// into capital already held for something else: on a ten-million book
    /// with half a million held for exploration, the ceiling read ten million
    /// and a 9.8 million order passed beside the hold — the plan and the hold
    /// over-committing one balance.
    pub unbacked: Decimal,
    /// Unfunded capital commitments.
    pub obligations: Decimal,
    /// `Platform::deployable_capital` for the same instant.
    pub deployable: Decimal,
    /// The book's gross exposure now.
    pub gross: Decimal,
    /// [`CapitalObligations::margin_required`].
    pub margin: Decimal,
    /// [`CapitalObligations::collateral_encumbered`].
    pub collateral: Decimal,
    /// [`CapitalObligations::settlement_due`].
    pub settlement: Decimal,
}

impl LedgerFigures {
    /// The figures with the three obligations a ledger carries, read from
    /// `source`. Refuses a negative obligation by name: a negative margin
    /// requirement would release capital the waterfall withholds.
    pub fn with_obligations(mut self, source: &impl CapitalObligations) -> Result<Self> {
        let margin = source.margin_required()?;
        let collateral = source.collateral_encumbered()?;
        let settlement = source.settlement_due()?;
        for (name, amount) in [
            ("margin", margin),
            ("collateral", collateral),
            ("settlement", settlement),
        ] {
            if amount.is_negative() {
                return Err(Error::invalid(format!(
                    "the {name} obligation reads {amount}; an obligation below nothing would \
                     release capital the survival waterfall withholds"
                )));
            }
        }
        self.margin = margin;
        self.collateral = collateral;
        self.settlement = settlement;
        Ok(self)
    }

    /// Equity less the active holds: the free cash before any obligation.
    pub fn free_cash(&self) -> Result<Decimal> {
        self.equity
            .checked_sub(self.held)
            .ok_or_else(|| Error::numeric("free cash overflows".to_string()))
    }

    /// The gross the book already stands in plus the capital already held for
    /// approved proposals: what the survival kernel stands behind when it
    /// releases nothing new.
    fn standing(&self) -> Option<Decimal> {
        let backing = self
            .held
            .checked_sub(self.parked)?
            .checked_sub(self.unbacked)?;
        // A hold cannot be parked or unbacked beyond what is held: a negative
        // remainder is a caller's arithmetic, and reading it would *lower*
        // the gross already stood in below the book itself.
        if backing.is_negative() {
            return None;
        }
        self.gross.abs().checked_add(backing)
    }
}

/// What one construction was allowed to size against, and why.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SizingBudget {
    pub at: Timestamp,
    /// The waterfall as it ran. `nav_floor` carries the emergency reserve.
    pub survival: SurvivalReport,
    /// Equity less active holds.
    pub free_cash: Decimal,
    /// What the ledger alone would have deployed.
    pub deployable: Decimal,
    /// The tail world's demand, when the book was stressed.
    pub tail: Option<TailResponse>,
    /// The confidence governor's contraction.
    pub confidence: ConfidenceDecision,
    /// Opportunity capital narrowed by confidence: at most `deployable`.
    pub released: Decimal,
    /// The gross the survival kernel stands behind: the book's gross now, the
    /// capital held for approved proposals, the hedge capacity, and what was
    /// released.
    pub gross_ceiling: Decimal,
}

impl SizingBudget {
    /// One line naming every tail world this construction was judged against,
    /// its loss and its verdict at the tolerance, survivors included
    /// (R12-RISK-4121). `None` when nothing was stressed. Kept apart from
    /// [`Self::narrowing`], which says only what *withheld* something and is
    /// read as "was this narrowed" elsewhere: a verdict line on every
    /// construction would mark every construction narrowed.
    pub fn tail_verdicts(&self) -> Option<String> {
        let tail = self.tail.as_ref()?;
        if tail.priced.is_empty() {
            return None;
        }
        let worlds: Vec<String> = tail
            .priced
            .iter()
            .map(|world| {
                format!(
                    "{} {:.1}% {}",
                    world.scenario,
                    world.loss_fraction * 100.0,
                    if world.loss_fraction > tail.tolerance {
                        "fails"
                    } else {
                        "survives"
                    }
                )
            })
            .collect();
        Some(format!(
            "tail worlds judged at the {:.0}% tolerance: {}",
            tail.tolerance * 100.0,
            worlds.join("; ")
        ))
    }

    /// One line per tier that withheld or narrowed, for the DECIDE detail.
    /// Empty when nothing beyond the ledger bit.
    pub fn narrowing(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (amount, what) in [
            (self.survival.margin_required, "margin"),
            (self.survival.collateral_posted, "encumbered collateral"),
            (self.survival.settlement_required, "unsettled trades"),
            (self.survival.nav_floor, "emergency reserve"),
            (self.survival.hedge_capacity, "hedge capacity"),
        ] {
            if amount.is_positive() {
                lines.push(format!("{amount} withheld as {what}"));
            }
        }
        if let Some(tail) = &self.tail
            && !tail.survives()
        {
            lines.push(format!(
                "the book loses {:.1}% of equity in {} against a {:.0}% tolerance, so {} is \
                 withheld as stressed-liquidity reserve",
                tail.loss_fraction * 100.0,
                tail.scenario,
                tail.tolerance * 100.0,
                tail.reserve
            ));
            for world in tail
                .failed
                .iter()
                .filter(|world| world.scenario != tail.scenario)
            {
                lines.push(format!(
                    "the book also fails {}, losing {:.1}% of equity against the {:.0}% \
                     tolerance; the reserve withheld for {} already covers it",
                    world.scenario,
                    world.loss_fraction * 100.0,
                    tail.tolerance * 100.0,
                    tail.scenario
                ));
            }
        }
        lines.extend(
            self.confidence
                .contractions
                .iter()
                .map(|contraction| contraction.reason.clone()),
        );
        lines
    }
}

/// The survival kernel's state between constructions.
#[derive(Clone, Debug, Default)]
pub struct SurvivalGovernor {
    policy: SurvivalPolicy,
    signals: ConfidenceSignals,
    last: Option<SizingBudget>,
    /// What the gate reads. Set by every construction, successful or not, and
    /// by [`Self::seed`]; see the module doc for why a refusal lowers it.
    ceiling: Option<Decimal>,
    /// Free cash and the funding-maturity tier of the latest waterfall that
    /// ran, successful construction or seed, for `LimitKind::MinFundingBuffer`.
    /// Kept apart from `last` because a seed records no budget, and the buffer
    /// is wanted from assembly onward rather than from the first thesis. A
    /// refusal leaves the previous read standing: the ceiling it lowers is what
    /// stops new gross, and a funding figure that vanished on a refusal would
    /// read as a book with nothing maturing.
    funding: Option<(Decimal, Decimal)>,
}

impl SurvivalGovernor {
    pub fn with_policy(policy: SurvivalPolicy) -> Self {
        Self {
            policy,
            ..Self::default()
        }
    }

    pub fn policy(&self) -> &SurvivalPolicy {
        &self.policy
    }

    /// The measurements the confidence governor reads, for the stages that
    /// take them.
    pub fn signals_mut(&mut self) -> &mut ConfidenceSignals {
        &mut self.signals
    }

    pub fn signals(&self) -> &ConfidenceSignals {
        &self.signals
    }

    /// The last successful construction's budget.
    pub fn last(&self) -> Option<&SizingBudget> {
        self.last.as_ref()
    }

    /// Free cash and the funding-maturity tier the latest waterfall withheld,
    /// as `(free_cash, funding_maturity_required)`. `None` before anything was
    /// sized or seeded.
    pub fn funding_read(&self) -> Option<(Decimal, Decimal)> {
        self.funding
    }

    /// The gross the survival kernel stands behind, for the risk state the
    /// gate reads. `None` only before anything was sized or seeded, which the
    /// survival limit refuses on rather than reading as unlimited.
    pub fn gross_ceiling(&self) -> Option<Decimal> {
        self.ceiling
    }

    /// The contraction an issued capital grant takes (R12-RISK-4111, 4112,
    /// 4114, 4115): the confidence governor narrows the next grant a cell is
    /// signed, not only the desk's construction budget. See
    /// [`ConfidenceSignals::decide_for_grant`].
    pub fn grant_decision(&self) -> Result<ConfidenceDecision> {
        self.signals
            .decide_for_grant(self.last.as_ref().map(|budget| &budget.confidence))
    }

    /// Run the waterfall and the confidence governor for one construction.
    ///
    /// Refuses when the waterfall withholds more than the book holds, when the
    /// waterfall and the ledger disagree about the same balance, and when any
    /// measurement the governor reads is malformed. Each refusal names the
    /// tier, because "nothing was sized" and "nothing could be sized because
    /// the tail reserve exceeds free capital" are different instructions to
    /// the desk. A refusal also lowers the ceiling to what is already stood
    /// in (module doc).
    pub fn size(
        &mut self,
        figures: LedgerFigures,
        stress: Option<&StressedWorlds>,
        tolerance: f64,
        theses: &[ThesisView],
        now: Timestamp,
    ) -> Result<SizingBudget> {
        match self.budget(figures, stress, tolerance, theses, now) {
            Ok(budget) => {
                self.ceiling = Some(budget.gross_ceiling);
                self.funding = Some((budget.free_cash, budget.survival.funding_maturity_required));
                self.last = Some(budget.clone());
                Ok(budget)
            }
            Err(error) => {
                self.ceiling = figures.standing();
                Err(error)
            }
        }
    }

    /// Lower the ceiling to `gross` plus `held`: the book stands behind what
    /// it holds and what is already reserved, and nothing new.
    ///
    /// For a construction that failed at a step outside [`Self::size`] —
    /// before it (no free capital, an unreadable margin) or after it (the
    /// constructor or the reservation refused). Without it the previous
    /// construction's release would stand at the gate for a cycle whose
    /// DECIDE sized nothing. An overflow leaves no ceiling, which the
    /// survival limit refuses on.
    pub fn release_nothing(&mut self, gross: Decimal, held: Decimal) {
        self.ceiling = gross.abs().checked_add(held);
    }

    /// Set the ceiling from the ledger with no construction: what the
    /// platform runs on between its assembly and its first DECIDE.
    ///
    /// Without it the survival limit would refuse every gross-raising order
    /// until the first thesis was sized, which is a control nobody can
    /// distinguish from an outage. Records no budget — `last` stays the last
    /// *construction* — and a refusal lowers the ceiling exactly as
    /// [`Self::size`]'s does.
    pub fn seed(
        &mut self,
        figures: LedgerFigures,
        stress: Option<&StressedWorlds>,
        tolerance: f64,
        now: Timestamp,
    ) -> Result<Decimal> {
        match self.budget(figures, stress, tolerance, &[], now) {
            Ok(budget) => {
                self.ceiling = Some(budget.gross_ceiling);
                self.funding = Some((budget.free_cash, budget.survival.funding_maturity_required));
                Ok(budget.gross_ceiling)
            }
            Err(error) => {
                self.ceiling = figures.standing();
                Err(error)
            }
        }
    }

    fn budget(
        &self,
        figures: LedgerFigures,
        stress: Option<&StressedWorlds>,
        tolerance: f64,
        theses: &[ThesisView],
        now: Timestamp,
    ) -> Result<SizingBudget> {
        let fraction_of_equity = |fraction: Decimal, what: &str| {
            figures
                .equity
                .checked_mul(fraction)
                .ok_or_else(|| Error::numeric(format!("{what} overflows")))
        };
        let hedge = fraction_of_equity(self.policy.hedge_capacity_fraction, "hedge capacity")?;
        let emergency =
            fraction_of_equity(self.policy.emergency_reserve_fraction, "emergency reserve")?;
        let tail = tail_response(stress, figures.equity, tolerance)?;
        let stressed = tail.as_ref().map_or(Decimal::ZERO, |tail| tail.reserve);
        let state = CapitalSurvivalState::new(figures.equity)?
            .with_nav_floor(emergency)?
            .with_reserved_cash(figures.held)?
            .with_margin_required(figures.margin)?
            .with_collateral_posted(figures.collateral)?
            .with_settlement_required(figures.settlement)?
            .with_funding_maturity(figures.obligations)?
            .with_hedge_capacity(hedge)?
            .with_stressed_liquidity_reserve(stressed)?;
        let survival = state.report().map_err(|error| {
            Error::denied(format!(
                "the capital survival kernel releases nothing to size: {}; reduce the book until \
                 it survives its worst stressed world, or fund the reserves",
                error.message()
            ))
        })?;

        // Every tier the ledger's `deployable` does not already subtract.
        let reconciled = [
            figures.margin,
            figures.collateral,
            figures.settlement,
            emergency,
            hedge,
            stressed,
        ]
        .into_iter()
        .try_fold(survival.opportunity_capital, Decimal::checked_add)
        .ok_or_else(|| Error::numeric("the survival tiers overflow".to_string()))?;
        if reconciled != figures.deployable {
            return Err(Error::invalid(format!(
                "the survival waterfall and the ledger disagree about the same balance: \
                 opportunity {} plus margin {}, collateral {}, settlement {}, emergency reserve \
                 {emergency}, hedge {hedge} and stressed reserve {stressed} is {reconciled}, and \
                 the ledger deploys {}; nothing is sized until the two derivations agree",
                survival.opportunity_capital,
                figures.margin,
                figures.collateral,
                figures.settlement,
                figures.deployable
            )));
        }

        let confidence = self.signals.decide(theses)?;
        let released = survival
            .opportunity_capital
            .checked_mul(confidence.multiplier)
            .ok_or_else(|| Error::numeric("the released capital overflows".to_string()))?;
        if released > figures.deployable || released.is_negative() {
            return Err(Error::invalid(format!(
                "the survival kernel would release {released} against {} deployable; it may only \
                 ever contract the budget",
                figures.deployable
            )));
        }
        let gross_ceiling = figures
            .standing()
            .and_then(|standing| standing.checked_add(hedge))
            .and_then(|ceiling| ceiling.checked_add(released))
            .ok_or_else(|| Error::numeric("the survival gross ceiling overflows".to_string()))?;
        Ok(SizingBudget {
            at: now,
            survival,
            free_cash: figures.free_cash()?,
            deployable: figures.deployable,
            tail,
            confidence,
            released,
            gross_ceiling,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use qip_contracts::regime::MarketRegime;
    use qip_core::dec;

    fn at() -> Timestamp {
        Timestamp::from_secs(1_760_000_000)
    }

    fn figures(deployable: Decimal) -> LedgerFigures {
        LedgerFigures {
            equity: dec!("1000000"),
            held: dec!("100000"),
            obligations: dec!("50000"),
            deployable,
            gross: dec!("400000"),
            ..LedgerFigures::default()
        }
    }

    fn views() -> Vec<ThesisView> {
        vec![ThesisView {
            hypothesis_id: "h".into(),
            object_id: "obj-AAA".into(),
            regime: MarketRegime::Trending,
            reliability: None,
        }]
    }

    /// An obligation source with stated figures, standing in for a ledger.
    struct Ledger {
        margin: Decimal,
        collateral: Decimal,
        settlement: Decimal,
    }

    impl CapitalObligations for Ledger {
        fn margin_required(&self) -> Result<Decimal> {
            Ok(self.margin)
        }
        fn collateral_encumbered(&self) -> Result<Decimal> {
            Ok(self.collateral)
        }
        fn settlement_due(&self) -> Result<Decimal> {
            Ok(self.settlement)
        }
    }

    #[test]
    fn hedge_capacity_is_withheld_before_opportunity_and_removing_it_raises_the_budget() {
        let mut without = SurvivalGovernor::default();
        let open = without
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        assert_eq!(open.released, dec!("850000"), "premise: nothing withheld");

        let mut with = SurvivalGovernor::with_policy(
            SurvivalPolicy::with_hedge_capacity_fraction(dec!("0.1")).unwrap(),
        );
        let hedged = with
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        assert_eq!(hedged.survival.hedge_capacity, dec!("100000"));
        assert_eq!(hedged.released, dec!("750000"));
        // Gross 400,000, plus 100,000 already held for approved proposals,
        // plus the 100,000 of hedge capacity the waterfall withheld so a hedge
        // can be held, plus the 750,000 released.
        assert_eq!(hedged.gross_ceiling, dec!("1350000"));
        assert!(hedged.released < open.released);
    }

    /// R12-RISK-4122 / 4121: every world the book fails is recorded, the
    /// reserve stays the worst world's alone, and a world inside tolerance is
    /// not listed. Before this a failed world another one outranked left no
    /// trace, so the DECIDE record could never name it.
    ///
    /// Mutations: make `failed` hold only the worst world (the second
    /// assertion fails); add every failed world's excess to `reserve` (the
    /// reserve assertion fails); drop the `> tolerance` filter (the survived
    /// world is listed).
    #[test]
    fn every_failed_world_is_recorded_and_the_reserve_is_the_worst_ones_alone() {
        let stress = StressedWorlds {
            worlds: vec![
                WorldLoss {
                    scenario: "model-failure".to_string(),
                    loss_fraction: 0.30,
                },
                WorldLoss {
                    scenario: "synthetic-1".to_string(),
                    loss_fraction: 0.50,
                },
                WorldLoss {
                    scenario: "counterparty-failure".to_string(),
                    loss_fraction: 0.10,
                },
            ],
        };
        let response = tail_response(Some(&stress), dec!("1000000"), 0.20)
            .unwrap()
            .unwrap();
        assert_eq!(response.scenario, "synthetic-1");
        let names: Vec<&str> = response
            .failed
            .iter()
            .map(|w| w.scenario.as_str())
            .collect();
        assert_eq!(names, ["synthetic-1", "model-failure"]);
        assert_eq!(
            response.reserve,
            dec!("300000"),
            "no reserve is added twice"
        );

        let mut governor = SurvivalGovernor::default();
        let budget = governor
            .size(figures(dec!("850000")), Some(&stress), 0.20, &views(), at())
            .unwrap();
        let lines = budget.narrowing().join("; ");
        assert!(lines.contains("model-failure"), "{lines}");
        assert!(!lines.contains("counterparty-failure"), "{lines}");
    }

    /// The reservation accounting `MaxSurvivalGross` needed before it could
    /// ship in the kernel's limit set: capital already held for an approved
    /// proposal is inside the ceiling, so the proposal's orders are not
    /// vetoed by the limit that sized them. Mutation: drop `self.held` from
    /// `LedgerFigures::standing` and the ceiling falls by the hold.
    #[test]
    fn capital_held_for_an_approved_proposal_stays_inside_the_ceiling_the_gate_reads() {
        let mut governor = SurvivalGovernor::default();
        let budget = governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        assert_eq!(
            budget.released,
            dec!("850000"),
            "premise: the hold is not in what this construction released"
        );
        assert_eq!(
            governor.gross_ceiling(),
            Some(dec!("400000") + dec!("100000") + dec!("850000")),
            "the ceiling must stand behind the held proposal's orders as well as the release"
        );
    }

    /// Mutation: on refusal, leave `self.ceiling` untouched and the old,
    /// larger ceiling survives the refusal.
    #[test]
    fn a_refused_construction_lowers_the_ceiling_to_what_the_book_already_stands_in() {
        let mut governor = SurvivalGovernor::default();
        governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        let before = governor.gross_ceiling().unwrap();
        assert!(
            before > dec!("500000"),
            "premise: a working ceiling above the standing gross"
        );
        // The ledger and the waterfall now disagree, so the construction is
        // refused: nothing new may be stood behind.
        assert!(
            governor
                .size(figures(dec!("900000")), None, 0.20, &views(), at())
                .is_err()
        );
        assert_eq!(governor.gross_ceiling(), Some(dec!("500000")));
        assert!(
            governor.last().is_some(),
            "the last successful budget is kept for the report"
        );
    }

    /// A construction refused outside the waterfall — the constructor or the
    /// reservation said no — leaves no release standing at the gate.
    /// Mutation: make `release_nothing` a no-op and the old ceiling survives.
    #[test]
    fn a_construction_refused_after_the_waterfall_leaves_no_release_standing() {
        let mut governor = SurvivalGovernor::default();
        governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        assert_eq!(
            governor.gross_ceiling(),
            Some(dec!("1350000")),
            "premise: the release is in the ceiling"
        );
        governor.release_nothing(dec!("-400000"), dec!("100000"));
        assert_eq!(governor.gross_ceiling(), Some(dec!("500000")));
    }

    /// A hold parked in a yield instrument (ADR 0159) is withheld from
    /// opportunity like any hold and is **not** capital the survival kernel
    /// stands behind, so it must not lift the ceiling the Risk Gate holds
    /// orders to. Counting it would let a routed placement raise the gross
    /// ceiling by exactly the amount just taken out of play.
    ///
    /// Mutation: count `held` whole in `LedgerFigures::standing` and the
    /// parked budget's ceiling equals the plain one.
    #[test]
    fn a_hold_parked_in_a_yield_instrument_does_not_lift_the_gross_ceiling() {
        let mut governor = SurvivalGovernor::default();
        let plain = governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        let parked = governor
            .size(
                LedgerFigures {
                    parked: dec!("60000"),
                    ..figures(dec!("850000"))
                },
                None,
                0.20,
                &views(),
                at(),
            )
            .unwrap();
        // Premise: the parked amount is withheld the same way in both (it is
        // inside `held`), so what is released is unchanged.
        assert_eq!(parked.released, plain.released);
        assert_eq!(plain.gross_ceiling - parked.gross_ceiling, dec!("60000"));
        // The refusal path stands in the same figure.
        governor
            .size(
                LedgerFigures {
                    parked: dec!("60000"),
                    ..figures(dec!("900000"))
                },
                None,
                0.20,
                &views(),
                at(),
            )
            .unwrap_err();
        assert_eq!(governor.gross_ceiling(), Some(dec!("440000")));
    }

    /// R12-CAPITAL-4086: a hold that backs no proposal — the exploration
    /// budget — is withheld from opportunity like any hold and is not stood
    /// behind, so the gate's ceiling falls by exactly the hold. Before this,
    /// a ten-million book holding half a million for exploration read a
    /// ten-million ceiling and admitted a 9.8 million order beside the hold.
    /// And a hold claimed unbacked or parked beyond what is held is refused
    /// (no ceiling, which the survival limit refuses on), never read as a
    /// ceiling below the book.
    ///
    /// Mutations: leave `unbacked` out of `LedgerFigures::standing` (the two
    /// ceilings are equal); drop the negative-remainder refusal (the
    /// over-claimed figures produce a ceiling below the book's gross).
    #[test]
    fn a_hold_that_backs_no_proposal_lowers_the_gross_ceiling_by_exactly_the_hold() {
        let mut governor = SurvivalGovernor::default();
        let plain = governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        let exploring = governor
            .size(
                LedgerFigures {
                    unbacked: dec!("70000"),
                    ..figures(dec!("850000"))
                },
                None,
                0.20,
                &views(),
                at(),
            )
            .unwrap();
        // Premise: the hold is inside `held` in both, so what is released is
        // the same; only what the gate stands behind differs.
        assert_eq!(exploring.released, plain.released);
        assert_eq!(plain.gross_ceiling - exploring.gross_ceiling, dec!("70000"));

        let over_claimed = LedgerFigures {
            unbacked: dec!("70000"),
            parked: dec!("60000"),
            ..figures(dec!("850000"))
        };
        assert_eq!(over_claimed.standing(), None);
        governor
            .size(over_claimed, None, 0.20, &views(), at())
            .unwrap_err();
        assert_eq!(governor.gross_ceiling(), None);
    }

    #[test]
    fn a_waterfall_that_disagrees_with_the_ledger_is_refused() {
        let mut governor = SurvivalGovernor::default();
        assert!(
            governor
                .size(figures(dec!("850000")), None, 0.20, &views(), at())
                .is_ok(),
            "premise: the two derivations agree"
        );
        let error = governor
            .size(figures(dec!("900000")), None, 0.20, &views(), at())
            .unwrap_err();
        assert!(error.message().contains("disagree"), "{}", error.message());
    }

    #[test]
    fn reserves_beyond_the_book_refuse_rather_than_size_zero() {
        let mut governor = SurvivalGovernor::with_policy(
            SurvivalPolicy::with_hedge_capacity_fraction(dec!("0.9")).unwrap(),
        );
        let error = governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap_err();
        assert!(
            error.message().contains("releases nothing"),
            "{}",
            error.message()
        );
        assert_eq!(
            governor.gross_ceiling(),
            Some(dec!("500000")),
            "a refusal stands behind the gross held and nothing new"
        );
        assert!(governor.last().is_none(), "a refusal records no budget");
    }

    #[test]
    fn a_policy_that_would_release_withheld_capital_is_refused() {
        assert!(SurvivalPolicy::with_hedge_capacity_fraction(dec!("-0.1")).is_err());
        assert!(SurvivalPolicy::with_hedge_capacity_fraction(dec!("1")).is_err());
        assert!(SurvivalPolicy::with_hedge_capacity_fraction(dec!("0")).is_ok());
        assert!(SurvivalPolicy::new(dec!("0.6"), dec!("0.4")).is_err());
    }

    #[test]
    fn the_confidence_governor_narrows_what_survival_releases_and_never_widens_it() {
        let mut governor = SurvivalGovernor::default();
        let calm = governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        governor
            .signals_mut()
            .observe_calibration(0.40, 50, [MarketRegime::Trending]);
        let decayed = governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        assert!(decayed.released < calm.released);
        assert_eq!(
            decayed.released,
            dec!("850000") * crate::confidence::CALIBRATION_FLOOR
        );
        assert!(decayed.released <= decayed.deployable);
    }

    /// R12-CAPITAL-4086/4087: margin, collateral and settlement come off the
    /// waterfall from the obligation source, the two derivations still
    /// reconcile, and an obligation the ledger's `deployable` did not
    /// subtract is not silently ignored. Mutation: drop `figures.margin` from
    /// the `.with_margin_required` call (pass zero) and the waterfall no
    /// longer reconciles with the ledger, so `size` refuses and the `unwrap`
    /// fails — the reconciliation, not the release assertion, is what
    /// catches it (round-2 mutation audit).
    #[test]
    fn margin_collateral_and_settlement_are_withheld_from_the_ledger_and_reconciled() {
        let mut governor = SurvivalGovernor::default();
        let open = governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        let ledger = Ledger {
            margin: dec!("100000"),
            collateral: dec!("20000"),
            settlement: dec!("30000"),
        };
        let charged = figures(dec!("850000")).with_obligations(&ledger).unwrap();
        let budget = governor.size(charged, None, 0.20, &views(), at()).unwrap();
        assert_eq!(budget.survival.margin_required, dec!("100000"));
        assert_eq!(budget.survival.collateral_posted, dec!("20000"));
        assert_eq!(budget.survival.settlement_required, dec!("30000"));
        assert_eq!(budget.released, open.released - dec!("150000"));
        assert_eq!(budget.free_cash, dec!("900000"));
        let lines = budget.narrowing().join("; ");
        for tier in ["margin", "encumbered collateral", "unsettled trades"] {
            assert!(lines.contains(tier), "{tier} missing from {lines}");
        }
        // A negative obligation is refused by name rather than released.
        let negative = Ledger {
            margin: dec!("-1"),
            collateral: Decimal::ZERO,
            settlement: Decimal::ZERO,
        };
        assert!(figures(dec!("850000")).with_obligations(&negative).is_err());
    }

    /// R12-CAPITAL-4087: the ledger's pledge and its unsettled cash are
    /// withheld beside the review's margin, and the part of the pledge that
    /// covers the margin is not withheld twice.
    ///
    /// Mutations, each fired and restored: return `Decimal::ZERO` from
    /// `CombinedObligations::settlement_due`'s ledger arm (released rises by
    /// the 30,000 owed); withhold the whole pledge rather than its excess
    /// over margin (released falls by a further 80,000); take the smaller
    /// margin instead of the larger (margin reads 60,000).
    #[test]
    fn the_ledgers_pledge_and_unsettled_cash_are_withheld_and_its_margin_cover_is_not_counted_twice()
     {
        use qip_contracts::ledger::Account;
        let balances: std::collections::BTreeMap<(Account, String), Decimal> = [
            (
                Account::Margin {
                    venue: "XLON".to_string(),
                },
                dec!("60000"),
            ),
            (
                Account::Collateral {
                    counterparty: "prime".to_string(),
                },
                dec!("100000"),
            ),
            (
                Account::Accrual {
                    accrual_type: "funding".to_string(),
                },
                dec!("-30000"),
            ),
        ]
        .into_iter()
        .map(|(account, amount)| ((account, "USD".to_string()), amount))
        .collect();
        let ledger = qip_capital::LedgerObligations::from_balances(&balances, "USD", at()).unwrap();
        // The review's model margin is the larger claim here.
        let review = Ledger {
            margin: dec!("80000"),
            collateral: Decimal::ZERO,
            settlement: Decimal::ZERO,
        };

        let mut governor = SurvivalGovernor::default();
        let review_only = governor
            .size(
                figures(dec!("850000")).with_obligations(&review).unwrap(),
                None,
                0.20,
                &views(),
                at(),
            )
            .unwrap();
        // Premise: without the ledger, collateral and settlement withhold
        // nothing, which is the gap this closes.
        assert_eq!(review_only.survival.collateral_posted, Decimal::ZERO);
        assert_eq!(review_only.survival.settlement_required, Decimal::ZERO);

        let combined = CombinedObligations {
            review: &review,
            ledger: Some(&ledger),
            unsettled_sales: Decimal::ZERO,
        };
        let budget = governor
            .size(
                figures(dec!("850000")).with_obligations(&combined).unwrap(),
                None,
                0.20,
                &views(),
                at(),
            )
            .unwrap();
        assert_eq!(budget.survival.margin_required, dec!("80000"));
        assert_eq!(budget.survival.collateral_posted, dec!("20000"));
        assert_eq!(budget.survival.settlement_required, dec!("30000"));
        assert_eq!(budget.released, review_only.released - dec!("50000"));
    }

    /// The emergency reserve is withheld before opportunity and reported as
    /// such. Mutation: pass `Decimal::ZERO` to `.with_nav_floor` and the
    /// waterfall no longer reconciles with the ledger, so `size` refuses and
    /// the `unwrap` fails (round-2 mutation audit).
    #[test]
    fn the_emergency_reserve_is_withheld_before_opportunity() {
        let mut governor =
            SurvivalGovernor::with_policy(SurvivalPolicy::new(dec!("0"), dec!("0.05")).unwrap());
        let budget = governor
            .size(figures(dec!("850000")), None, 0.20, &views(), at())
            .unwrap();
        assert_eq!(budget.survival.nav_floor, dec!("50000"));
        assert_eq!(budget.released, dec!("800000"));
        assert!(
            budget
                .narrowing()
                .iter()
                .any(|line| line.contains("emergency reserve"))
        );
    }

    /// R12-CAPITAL-4089's configuration half. Mutation: return `Ok(floor)`
    /// for a value below the floor and the second assertion fails.
    #[test]
    fn an_unset_setting_runs_the_shipped_reserves_and_a_lower_one_is_refused() {
        let unset = SurvivalPolicy::from_settings(None, None).unwrap();
        assert_eq!(unset, SurvivalPolicy::shipped());
        assert!(unset.hedge_capacity_fraction().is_positive());
        assert!(unset.emergency_reserve_fraction().is_positive());
        assert!(SurvivalPolicy::from_settings(Some("0.01"), None).is_err());
        assert!(SurvivalPolicy::from_settings(None, Some("0")).is_err());
        assert!(SurvivalPolicy::from_settings(Some("abc"), None).is_err());
        assert!(SurvivalPolicy::from_settings(Some("0.6"), Some("0.5")).is_err());
        let raised = SurvivalPolicy::from_settings(Some(" 0.10 "), Some("0.05")).unwrap();
        assert_eq!(raised.hedge_capacity_fraction(), dec!("0.1"));
    }
}

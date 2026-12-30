//! What a business is worth to a buyer who must repay the debt, and which of
//! the buyer's own rules refuses it.
//!
//! A listing quotes a multiple of the earnings the seller claims. That is the
//! wrong number twice: the claim includes adjustments nobody evidenced and the
//! owner's unpaid job, and the multiple says nothing about whether the cash
//! covers the loan. This starts from the claim, removes what is not supported,
//! and asks the lender's question at each price. The answer it leads with is
//! the price at which it would change its mind.
//!
//! The method and the seven stress cases are those of
//! `docs/blueprint-v4/tools/deal_model.py`; `tests/screen.rs` holds this code
//! to that model's figures, to the cent.
//!
//! Lending terms are data with a source and an end date, never constants here:
//! a fee schedule changes every fiscal year, and a stale one compiled in would
//! keep pricing deals after the lender had stopped using it.

use crate::loan::monthly_payment;
use qip_core::decimal::SCALE;
use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use serde::{Deserialize, Serialize};

const MONTHS: Decimal = Decimal::from_raw(12 * SCALE);
const MILLION: Decimal = Decimal::from_raw(1_000_000 * SCALE);
/// Rounds allowed for the loan to cover its own fee. The fee is a small share
/// of the loan, so each round shrinks the remainder by more than ten times.
const FEE_ROUNDS: u32 = 60;

/// The company, as evidenced. Money is US dollars a year unless it says
/// otherwise; shares are fractions.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    pub name: String,
    pub revenue: Decimal,
    /// What the seller says the owner takes out.
    pub reported_earnings: Decimal,
    /// Adjustments inside that figure with no evidence behind them.
    pub unsupported_addbacks: Decimal,
    /// Market pay, loaded, for the job the owner does today.
    pub replacement_manager: Decimal,
    pub maintenance_capex: Decimal,
    /// Share of a lost dollar of revenue that is lost cash.
    pub contribution_margin: Decimal,
    pub largest_customer_share: Decimal,
    pub fixed_costs: Decimal,
}

/// How the purchase is paid for. The five shares add up to one.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Structure {
    pub asking_price: Decimal,
    pub closing_costs: Decimal,
    pub working_capital: Decimal,
    /// Bank loan, at a floating rate.
    pub bank_share: Decimal,
    pub bank_rate: Decimal,
    pub bank_years: u32,
    /// Seller note repaid from the start, at a fixed rate.
    pub seller_note_share: Decimal,
    pub seller_note_rate: Decimal,
    pub seller_note_years: u32,
    /// Seller note that is paid nothing until the bank is repaid.
    pub standby_share: Decimal,
    pub buyer_cash_share: Decimal,
    pub investor_share: Decimal,
}

/// How close the reader of a rule got to the body that made it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// The lender's or the agency's own text was read.
    Primary,
    /// Somebody else's account of it.
    Secondary,
}

/// One band of an upfront guaranty fee, charged on the guaranteed part of the
/// loan. Bands are read in order; the last has no `loan_up_to`.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FeeBand {
    pub loan_up_to: Option<Decimal>,
    pub rate: Decimal,
    /// The rate on the guaranteed part above `threshold`, where it differs.
    pub above: Option<AboveThreshold>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AboveThreshold {
    pub threshold: Decimal,
    pub rate: Decimal,
}

/// Lending terms, with where they came from and when they stop being true.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LendingRules {
    pub source: String,
    pub source_kind: SourceKind,
    pub checked_on: String,
    /// The last day these terms may be used.
    pub valid_through: String,
    pub guaranteed_share: Decimal,
    pub fee_bands: Vec<FeeBand>,
}

/// The buyer's own limits, written before the deal is seen.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// Cash flow over debt service, on verified figures.
    pub minimum_cover: Decimal,
    /// The same, in the worst stress case.
    pub minimum_stressed_cover: Decimal,
    pub maximum_customer_share: Decimal,
    /// Unsupported adjustments as a share of the earnings claimed.
    pub maximum_unsupported_share: Decimal,
}

/// Everything one screen needs.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Deal {
    pub target: Target,
    pub structure: Structure,
    pub lending: LendingRules,
    pub policy: Policy,
}

/// One year in which something goes wrong.
#[derive(Clone, Debug, Serialize)]
pub struct Stress {
    pub name: &'static str,
    pub cash_flow: Decimal,
    /// Added to the floating rate.
    pub rate_rise: Decimal,
    /// Cash flow over debt service, or `None` when nothing is owed.
    pub cover: Option<Decimal>,
}

/// One rule, what was measured against it and the verdict.
#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    pub rule: &'static str,
    pub measured: Option<Decimal>,
    pub limit: Decimal,
    pub passed: bool,
}

/// The answer. `passes` means no stated rule refused; it approves nothing.
#[derive(Clone, Debug, Serialize)]
pub struct Screen {
    pub target: String,
    pub verified_earnings: Decimal,
    pub cash_flow: Decimal,
    /// Price, costs, working capital and the fee on the loan that helps pay it.
    pub total_need: Decimal,
    pub loan_fee: Decimal,
    pub debt: Decimal,
    pub buyer_cash: Decimal,
    pub investor_equity: Decimal,
    pub yearly_debt_service: Decimal,
    pub cover: Option<Decimal>,
    pub stresses: Vec<Stress>,
    pub findings: Vec<Finding>,
    /// The highest price at which both cover rules hold. The other rules do
    /// not depend on price, so one of those refusing stands at any. `None` when nothing
    /// is borrowed, because cover then limits no price. Zero or less means no
    /// price works.
    pub flips_at_price: Option<Decimal>,
    pub passes: bool,
    /// What a reader must know before leaning on the figures.
    pub caveats: Vec<String>,
}

fn hundredths(n: i128) -> Decimal {
    Decimal::from_raw(n * (SCALE / 100))
}

fn overflow() -> Error {
    Error::numeric("the deal's figures do not fit; check the units of its largest amounts")
}

fn add(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_add(b).ok_or_else(overflow)
}

fn sub(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_sub(b).ok_or_else(overflow)
}

fn mul(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_mul(b).ok_or_else(overflow)
}

fn div(a: Decimal, b: Decimal) -> Result<Decimal> {
    a.checked_div(b).ok_or_else(overflow)
}

fn day(field: &str, text: &str) -> Result<Timestamp> {
    Timestamp::parse_rfc3339(text)
        .filter(|_| text.len() == 10)
        .ok_or_else(|| Error::invalid(format!("{field} is `{text}`; write it as YYYY-MM-DD")))
}

impl Target {
    fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(Error::invalid("the target has no name"));
        }
        if !self.revenue.is_positive() || !self.reported_earnings.is_positive() {
            return Err(Error::invalid(
                "revenue and reported earnings must be above zero; a business with neither is not \
                 valued by the debt it can carry",
            ));
        }
        for (field, amount) in [
            ("unsupported_addbacks", self.unsupported_addbacks),
            ("replacement_manager", self.replacement_manager),
            ("maintenance_capex", self.maintenance_capex),
            ("fixed_costs", self.fixed_costs),
        ] {
            if amount.is_negative() {
                return Err(Error::invalid(format!(
                    "{field} is {amount}; it is subtracted, so write it as a positive amount"
                )));
            }
        }
        fraction("contribution_margin", self.contribution_margin)?;
        fraction("largest_customer_share", self.largest_customer_share)
    }

    /// The seller's figure less what nobody evidenced and the owner's job.
    pub fn verified_earnings(&self) -> Result<Decimal> {
        sub(
            sub(self.reported_earnings, self.unsupported_addbacks)?,
            self.replacement_manager,
        )
    }

    /// What is left to pay lenders, before the owner's income tax.
    pub fn cash_flow(&self) -> Result<Decimal> {
        sub(self.verified_earnings()?, self.maintenance_capex)
    }

    /// Cash lost when `share` of revenue goes.
    fn lost(&self, share: Decimal) -> Result<Decimal> {
        mul(mul(self.revenue, share)?, self.contribution_margin)
    }

    /// The seven cases: name, cash flow and the rise in floating rates.
    fn stresses(&self) -> Result<Vec<(&'static str, Decimal, Decimal)>> {
        let base = self.cash_flow()?;
        let tenth = sub(base, self.lost(hundredths(10))?)?;
        Ok(vec![
            ("Base, verified", base, Decimal::ZERO),
            ("Revenue down 10%", tenth, Decimal::ZERO),
            (
                "Revenue down 20%",
                sub(base, self.lost(hundredths(20))?)?,
                Decimal::ZERO,
            ),
            (
                "Largest customer leaves",
                sub(base, self.lost(self.largest_customer_share)?)?,
                Decimal::ZERO,
            ),
            ("Rates up 3 points", base, hundredths(3)),
            (
                "Fixed costs up 8%",
                sub(base, mul(self.fixed_costs, hundredths(8))?)?,
                Decimal::ZERO,
            ),
            (
                "Revenue down 10% and rates up 2 points",
                tenth,
                hundredths(2),
            ),
        ])
    }
}

fn fraction(field: &str, value: Decimal) -> Result<()> {
    if value.is_negative() || value > Decimal::ONE {
        return Err(Error::invalid(format!(
            "{field} is {value}; it is a fraction from 0 to 1, so write 18% as 0.18"
        )));
    }
    Ok(())
}

impl LendingRules {
    fn validate(&self, today: Timestamp) -> Result<()> {
        if self.source.trim().is_empty() {
            return Err(Error::invalid(
                "the lending rules name no source; a rule nobody can look up is a guess",
            ));
        }
        let checked = day("lending.checked_on", &self.checked_on)?;
        let last = day("lending.valid_through", &self.valid_through)?;
        if checked > today {
            return Err(Error::invalid(format!(
                "the lending rules say they were checked on {}, which has not happened yet",
                self.checked_on
            )));
        }
        if today.start_of_day() > last {
            return Err(Error::denied(format!(
                "the lending rules ran out on {}; check {} again and record the new terms before \
                 pricing a deal with them",
                self.valid_through, self.source
            )));
        }
        fraction("lending.guaranteed_share", self.guaranteed_share)?;
        let Some((last_band, earlier)) = self.fee_bands.split_last() else {
            return Err(Error::invalid(
                "the lending rules have no fee band; write one band with rate 0 for a loan with \
                 no fee, so that no fee is something somebody stated",
            ));
        };
        if last_band.loan_up_to.is_some() {
            return Err(Error::invalid(
                "the last fee band has a loan limit, so a larger loan would have no fee at all; \
                 leave `loan_up_to` out of it",
            ));
        }
        let mut previous = Decimal::ZERO;
        for band in earlier {
            let limit = band.loan_up_to.ok_or_else(|| {
                Error::invalid(
                    "a fee band before the last has no loan limit, so later ones never apply",
                )
            })?;
            if limit <= previous {
                return Err(Error::invalid(format!(
                    "the fee bands are out of order at {limit}; list them smallest loan first"
                )));
            }
            previous = limit;
        }
        for band in &self.fee_bands {
            fraction("lending.fee_bands.rate", band.rate)?;
            if let Some(above) = &band.above {
                fraction("lending.fee_bands.above.rate", above.rate)?;
                if above.threshold.is_negative() {
                    return Err(Error::invalid("a fee band's threshold is below zero"));
                }
            }
        }
        Ok(())
    }

    /// The upfront fee on a bank loan of `loan`.
    pub fn fee(&self, loan: Decimal) -> Result<Decimal> {
        if !loan.is_positive() {
            return Ok(Decimal::ZERO);
        }
        let band = self
            .fee_bands
            .iter()
            .find(|band| band.loan_up_to.is_none_or(|limit| loan <= limit))
            .ok_or_else(|| Error::invalid(format!("no fee band covers a loan of {loan}")))?;
        let part = mul(loan, self.guaranteed_share)?;
        match &band.above {
            None => mul(part, band.rate),
            Some(above) => add(
                mul(part.min(above.threshold), band.rate)?,
                mul(sub(part, above.threshold)?.max(Decimal::ZERO), above.rate)?,
            ),
        }
    }
}

impl Structure {
    fn validate(&self) -> Result<()> {
        if !self.asking_price.is_positive() {
            return Err(Error::invalid("the asking price must be above zero"));
        }
        if self.closing_costs.is_negative() || self.working_capital.is_negative() {
            return Err(Error::invalid(
                "closing costs and working capital cannot be negative",
            ));
        }
        let shares = [
            ("bank_share", self.bank_share),
            ("seller_note_share", self.seller_note_share),
            ("standby_share", self.standby_share),
            ("buyer_cash_share", self.buyer_cash_share),
            ("investor_share", self.investor_share),
        ];
        let mut total = Decimal::ZERO;
        for (field, share) in shares {
            fraction(field, share)?;
            total = add(total, share)?;
        }
        if total != Decimal::ONE {
            return Err(Error::invalid(format!(
                "the five funding shares add up to {total} and must add up to 1, or part of the \
                 price is paid by nobody"
            )));
        }
        if self.standby_share.is_positive() && self.bank_share.is_zero() {
            return Err(Error::invalid(
                "a standby note is paid after the bank, and this deal has no bank loan, so the \
                 note would never fall due and no cover rule could see it; enter it as \
                 seller_note_share with its rate and term",
            ));
        }
        Ok(())
    }

    /// Yearly debt service on a total need of `need`.
    fn service(&self, need: Decimal, rate_rise: Decimal) -> Result<Decimal> {
        let mut monthly = Decimal::ZERO;
        if self.bank_share.is_positive() {
            let rate = add(self.bank_rate, rate_rise)?;
            let loan = mul(need, self.bank_share)?;
            monthly = add(monthly, monthly_payment(loan, rate, self.bank_years)?)?;
        }
        if self.seller_note_share.is_positive() {
            let loan = mul(need, self.seller_note_share)?;
            monthly = add(
                monthly,
                monthly_payment(loan, self.seller_note_rate, self.seller_note_years)?,
            )?;
        }
        mul(monthly, MONTHS)
    }

    /// Price, costs, working capital and the fee, where the loan that pays the
    /// fee is itself charged the fee. Buyers forget the last part.
    fn total_need(&self, price: Decimal, lending: &LendingRules) -> Result<Decimal> {
        let base = add(add(price, self.closing_costs)?, self.working_capital)?;
        let mut need = base;
        for _ in 0..FEE_ROUNDS {
            let next = add(base, lending.fee(mul(need, self.bank_share)?)?)?;
            if next == need {
                return Ok(need);
            }
            need = next;
        }
        Err(Error::numeric(
            "the loan never covers its own fee; check the fee rates",
        ))
    }

    /// The highest price at which `cash` covers the debt `floor` times.
    fn price_at_cover(
        &self,
        cash: Decimal,
        floor: Decimal,
        rate_rise: Decimal,
        lending: &LendingRules,
    ) -> Result<Decimal> {
        // Debt service is proportional to the need, so price it on a million
        // and scale. Multiply first: dividing first would leave the answer
        // good to a tenth of a cent on each million and no better.
        let need = div(
            mul(div(cash, floor)?, MILLION)?,
            self.service(MILLION, rate_rise)?,
        )?;
        let fee = lending.fee(mul(need, self.bank_share)?)?;
        sub(
            sub(sub(need, fee)?, self.closing_costs)?,
            self.working_capital,
        )
    }
}

impl Policy {
    fn validate(&self) -> Result<()> {
        if self.minimum_cover < Decimal::ONE || self.minimum_stressed_cover < Decimal::ONE {
            return Err(Error::invalid(
                "a cover limit below 1 accepts a business that cannot pay its lenders; set both \
                 limits to 1 or more",
            ));
        }
        fraction("policy.maximum_customer_share", self.maximum_customer_share)?;
        fraction(
            "policy.maximum_unsupported_share",
            self.maximum_unsupported_share,
        )
    }
}

fn cover(cash: Decimal, service: Decimal) -> Result<Option<Decimal>> {
    if service.is_zero() {
        return Ok(None);
    }
    div(cash, service).map(Some)
}

impl Deal {
    /// Value the business and test it against the stated rules, as of `today`.
    pub fn screen(&self, today: Timestamp) -> Result<Screen> {
        self.target.validate()?;
        self.structure.validate()?;
        self.lending.validate(today)?;
        self.policy.validate()?;

        let (target, structure) = (&self.target, &self.structure);
        let cash_flow = target.cash_flow()?;
        let need = structure.total_need(structure.asking_price, &self.lending)?;
        let service = structure.service(need, Decimal::ZERO)?;
        let borrowed = add(
            add(structure.bank_share, structure.seller_note_share)?,
            structure.standby_share,
        )?;

        let mut stresses = Vec::new();
        let mut flips_at_price: Option<Decimal> = None;
        let mut lower = |price: Decimal| {
            flips_at_price = Some(flips_at_price.map_or(price, |known| known.min(price)));
        };
        if !service.is_zero() {
            lower(structure.price_at_cover(
                cash_flow,
                self.policy.minimum_cover,
                Decimal::ZERO,
                &self.lending,
            )?);
        }
        for (name, cash, rate_rise) in target.stresses()? {
            let due = structure.service(need, rate_rise)?;
            if !due.is_zero() {
                lower(structure.price_at_cover(
                    cash,
                    self.policy.minimum_stressed_cover,
                    rate_rise,
                    &self.lending,
                )?);
            }
            stresses.push(Stress {
                name,
                cash_flow: cash,
                rate_rise,
                cover: cover(cash, due)?,
            });
        }

        let base_cover = cover(cash_flow, service)?;
        let worst = stresses.iter().filter_map(|stress| stress.cover).min();
        // With no debt there is no cover to measure, and a business that loses
        // money is still not a pass: in the base case for the first rule, in
        // any case for the second.
        let never_loses = stresses.iter().all(|stress| stress.cash_flow.is_positive());
        let unsupported = div(target.unsupported_addbacks, target.reported_earnings)?;
        let findings = vec![
            Finding {
                rule: "Cash flow covers the debt",
                measured: base_cover,
                limit: self.policy.minimum_cover,
                passed: base_cover.map_or(cash_flow.is_positive(), |cover| {
                    cover >= self.policy.minimum_cover
                }),
            },
            Finding {
                rule: "Cash flow covers the debt in the worst stress case",
                measured: worst,
                limit: self.policy.minimum_stressed_cover,
                passed: worst.map_or(never_loses, |cover| {
                    cover >= self.policy.minimum_stressed_cover
                }),
            },
            Finding {
                rule: "No customer is too large a share of revenue",
                measured: Some(target.largest_customer_share),
                limit: self.policy.maximum_customer_share,
                passed: target.largest_customer_share <= self.policy.maximum_customer_share,
            },
            Finding {
                rule: "The seller's claimed earnings are mostly evidenced",
                measured: Some(unsupported),
                limit: self.policy.maximum_unsupported_share,
                passed: unsupported <= self.policy.maximum_unsupported_share,
            },
        ];

        let mut caveats = vec![
            "Calculated from the figures supplied. Nothing here checked them against a statement \
             or a tax return."
                .to_string(),
            "Before the owner's income tax.".to_string(),
        ];
        if self.lending.source_kind == SourceKind::Secondary {
            caveats.push(format!(
                "The lending terms come from a secondary source ({}). Read the lender's own text \
                 before relying on them.",
                self.lending.source
            ));
        }

        Ok(Screen {
            target: target.name.clone(),
            verified_earnings: target.verified_earnings()?,
            cash_flow,
            total_need: need,
            loan_fee: self.lending.fee(mul(need, structure.bank_share)?)?,
            debt: mul(need, borrowed)?,
            buyer_cash: mul(need, structure.buyer_cash_share)?,
            investor_equity: mul(need, structure.investor_share)?,
            yearly_debt_service: service,
            cover: base_cover,
            stresses,
            passes: findings.iter().all(|finding| finding.passed),
            findings,
            flips_at_price,
            caveats,
        })
    }
}

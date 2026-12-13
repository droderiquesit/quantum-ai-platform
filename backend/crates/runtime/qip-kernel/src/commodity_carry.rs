//! Commodity carry, read from the futures curve (ADR 0151 decision 14,
//! R12-COVERAGE-5101).
//!
//! ADR 0151 d14: "a commodity curve's carry is read from the curve
//! (`TermStructure`), not mapped from landed-cost fields". This module is
//! that reading. For every commodity spot in the universe, the curve is the
//! spot's own mark at tenor zero — the near point — and each commodity future
//! on it at the years to its expiry, at its mark. Carry to a tenor is the
//! curve's price there against the spot, annualised. Storage and freight are
//! never inputs: `qip_financial::physical`'s landed cost models a commerce
//! leg, and a carry built from it would be a figure the curve never stated.
//!
//! Built at assembly from the universe as it stood, like the credit register,
//! so a replay builds the same curves from the same instruments.

use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_financial::asset_class::InstrumentType;
use qip_financial::universe::Universe;
use qip_market::curve::{CurvePoint, TermStructure};
use std::collections::BTreeMap;

const SECONDS_PER_YEAR: f64 = 365.25 * 24.0 * 60.0 * 60.0;

/// One futures curve per commodity spot, and why a spot has none.
#[derive(Clone, Debug, Default)]
pub struct CommodityCurves {
    curves: BTreeMap<String, TermStructure>,
    refusals: BTreeMap<String, String>,
}

impl CommodityCurves {
    /// Build every commodity spot's curve from the universe at `as_of`. A
    /// future already expired at `as_of` is left out; a spot with no live
    /// future has no curve (a single point states no carry), and a spot whose
    /// points will not form a curve is refused with the reason.
    pub fn from_universe(universe: &Universe, as_of: Timestamp) -> Self {
        Self::from_marks(universe, &BTreeMap::new(), as_of)
    }

    /// The same curves, each instrument at its latest observed close in
    /// `marks` where there is one and at the universe record's price where
    /// there is not. Rebuilt every cycle, so a later spot close moves the
    /// near point and a carry is never read off an assembly-time price the
    /// market has since left.
    pub fn from_marks(
        universe: &Universe,
        marks: &BTreeMap<String, qip_core::Decimal>,
        as_of: Timestamp,
    ) -> Self {
        let mark = |object: &qip_financial::object::FinancialObject| {
            marks
                .get(object.object_id.as_str())
                .copied()
                .unwrap_or(object.price)
        };
        let mut register = Self::default();
        for spot in universe
            .iter()
            .filter(|object| object.instrument_type == InstrumentType::CommoditySpot)
        {
            let id = spot.object_id.as_str().to_string();
            let mut points = vec![CurvePoint {
                tenor_years: 0.0,
                value: mark(spot).to_f64(),
            }];
            for future in universe.iter().filter(|object| {
                object.instrument_type == InstrumentType::CommodityFuture
                    && object.underlying_object_id.as_ref() == Some(&spot.object_id)
            }) {
                let Some(expiry) = future.maturity() else {
                    continue;
                };
                if expiry <= as_of {
                    continue;
                }
                points.push(CurvePoint {
                    tenor_years: expiry.since(as_of).as_secs_f64() / SECONDS_PER_YEAR,
                    value: mark(future).to_f64(),
                });
            }
            if points.len() < 2 {
                continue;
            }
            match TermStructure::new(format!("{id} futures"), spot.currency, as_of, points) {
                Ok(curve) => {
                    register.curves.insert(id, curve);
                }
                Err(error) => {
                    register.refusals.insert(id, error.to_string());
                }
            }
        }
        register
    }

    /// The curve for `spot`, where one was built.
    pub fn curve(&self, spot: &str) -> Option<&TermStructure> {
        self.curves.get(spot)
    }

    /// Every spot with a curve, and the tenor of its nearest live future.
    pub fn nearest_tenors(&self) -> Vec<(String, f64)> {
        self.curves
            .iter()
            .filter_map(|(spot, curve)| {
                curve
                    .points()
                    .iter()
                    .map(|point| point.tenor_years)
                    .find(|tenor| *tenor > 0.0)
                    .map(|tenor| (spot.clone(), tenor))
            })
            .collect()
    }

    pub fn refusals(&self) -> impl Iterator<Item = (&String, &String)> {
        self.refusals.iter()
    }

    /// Annualised carry of `spot` to `tenor_years`, read from its curve: the
    /// curve's price at the tenor against the near point, per year. Refuses a
    /// spot with no curve, a non-positive tenor, and a near point at or below
    /// zero, rather than answering any of them with a number.
    pub fn carry(&self, spot: &str, tenor_years: f64) -> Result<f64> {
        let curve = self.curves.get(spot).ok_or_else(|| {
            Error::not_found(format!(
                "{spot} has no futures curve, so its carry is not read; a commodity carry comes \
                 from the curve and from nothing else (ADR 0151 d14)"
            ))
        })?;
        if !(tenor_years.is_finite() && tenor_years > 0.0) {
            return Err(Error::invalid(format!(
                "a carry is read to a positive tenor; {tenor_years} is not one"
            )));
        }
        let near = curve.rate_at(0.0);
        if near <= 0.0 {
            return Err(Error::invalid(format!(
                "{spot}'s near point is {near}; a carry against a non-positive mark is not a carry"
            )));
        }
        Ok((curve.rate_at(tenor_years) / near - 1.0) / tenor_years)
    }
}

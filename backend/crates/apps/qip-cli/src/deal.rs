//! `qip deal screen <deal.json> [--json]` — value a business and test it
//! against the buyer's own stated rules.
//!
//! The file holds what is known about one company, how it would be paid for,
//! the lending terms with their source, and the limits. The answer leads with
//! the price at which it would change, because that is what a buyer can act on.
//! It is analysis: nothing is contacted, offered or paid from here.

use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use qip_private_markets::valuation::{Deal, Screen};
use std::path::Path;

/// The exit code when a stated rule refuses the deal: three, as for every
/// verdict here, so a script can tell it from a file that did not parse.
pub const REFUSED_BY_RULE: u8 = 3;

/// Read the deal at `path` and screen it as of `today`.
pub fn screen(path: &Path, today: Timestamp) -> Result<Screen> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| Error::io(format!("could not read {}: {error}", path.display())))?;
    let deal: Deal = serde_json::from_str(&text)
        .map_err(|error| Error::invalid(format!("{}: {error}", path.display())))?;
    deal.screen(today)
}

/// Whole dollars with separators.
fn dollars(amount: Decimal) -> String {
    let whole = amount.round_dp(0).abs().raw() / Decimal::ONE.raw();
    let digits = whole.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    let sign = if amount.is_negative() && whole > 0 {
        "-"
    } else {
        ""
    };
    format!("{sign}${out}")
}

fn times(cover: Option<Decimal>) -> String {
    cover.map_or("no debt".to_string(), |cover| {
        format!("{:.2}x", cover.round_dp(2).to_f64())
    })
}

/// The screen as a person reads it.
pub fn lines(screen: &Screen) -> Vec<String> {
    let flip = match screen.flips_at_price {
        None => "Nothing is borrowed, so debt cover sets no price limit.".to_string(),
        Some(price) if !price.is_positive() => {
            "No price works: the cash flow cannot carry this debt.".to_string()
        }
        Some(price) => format!(
            "Highest price that passes the cover rules: {}",
            dollars(price)
        ),
    };
    let mut out = vec![
        "ANALYSIS ONLY. Contacts nobody, commits nothing.".to_string(),
        String::new(),
        format!(
            "{}: {}",
            screen.target,
            if screen.passes {
                "no stated rule refuses it"
            } else {
                "REFUSED"
            }
        ),
        flip,
        String::new(),
        format!(
            "Verified earnings     {}",
            dollars(screen.verified_earnings)
        ),
        format!("Cash for lenders      {}", dollars(screen.cash_flow)),
        format!(
            "Total money needed    {} (includes a {} loan fee)",
            dollars(screen.total_need),
            dollars(screen.loan_fee)
        ),
        format!("Debt                  {}", dollars(screen.debt)),
        format!("Buyer cash            {}", dollars(screen.buyer_cash)),
        format!("Investor equity       {}", dollars(screen.investor_equity)),
        format!(
            "Yearly debt payments  {}",
            dollars(screen.yearly_debt_service)
        ),
        String::new(),
        "Rules".to_string(),
    ];
    for finding in &screen.findings {
        out.push(format!(
            "  {}  {} (measured {}, limit {})",
            if finding.passed { "pass  " } else { "REFUSE" },
            finding.rule,
            finding
                .measured
                .map_or("no debt".to_string(), |value| value.round_dp(2).to_string()),
            finding.limit
        ));
    }
    out.push(String::new());
    out.push("If things go wrong: cash for lenders, and how many times it covers the debt".into());
    for stress in &screen.stresses {
        out.push(format!(
            "  {:<40} {:>12}  {}",
            stress.name,
            dollars(stress.cash_flow),
            times(stress.cover)
        ));
    }
    out.push(String::new());
    out.extend(
        screen
            .caveats
            .iter()
            .map(|caveat| format!("Note: {caveat}")),
    );
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_refused_deal_is_printed_as_refused_with_the_price_that_would_change_it() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../services/qip-private-markets/tests/fixtures/example-deal.json");
        let today = Timestamp::parse_rfc3339("2026-12-30").unwrap();
        let screen = screen(&path, today).unwrap();
        assert!(!screen.passes, "premise: the asking price is too high");
        let text = lines(&screen).join("\n");
        assert!(text.starts_with("ANALYSIS ONLY."), "{text}");
        assert!(text.contains("Invented company: REFUSED"), "{text}");
        assert!(text.contains("cover rules: $1,020,669"), "{text}");
        assert!(text.contains("secondary source"), "{text}");
        assert_eq!(dollars(Decimal::from_int(-1_570_147)), "-$1,570,147");
    }
}

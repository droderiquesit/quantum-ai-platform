//! `qip-private-markets` — analysis of whole businesses rather than of traded
//! instruments.
//!
//! The first engine here values a company for a buyer who has to repay the
//! debt that buys it, and tests it against rules stated in advance
//! ([`valuation`]). The arithmetic it rests on is in [`loan`].
//!
//! Everything here is a calculation on facts somebody supplied. No type opens
//! a socket, contacts a seller, a lender or an investor, makes an offer or
//! moves money, and there is nowhere in this crate to add one: it depends on
//! `qip-core` and `serde` alone. A screen that passes is a reason for a person
//! to look, not an approval.

pub mod loan;
pub mod valuation;

//! Enterprise books: refusals that `books.rs` leaves open, for the same
//! conditions of `specs/003-enterprise-ledger/spec.md`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod books {
    use qip_core::{Currency, Timestamp};
    use qip_money_engine::EntrySide::{Credit, Debit};
    use qip_money_engine::books::{Account, AccountType, Books, Line, Month, PeriodState, Posting};

    fn day(date: &str) -> Timestamp {
        Timestamp::parse_rfc3339(date).expect("test date parses")
    }

    fn account(id: &str) -> Account {
        Account {
            account_id: id.to_string(),
            entity_id: "acme".to_string(),
            kind: AccountType::Asset,
            currency: Currency::USD,
            active_from: day("2026-01-01"),
            active_to: None,
        }
    }

    fn books() -> Books {
        let mut books = Books::new();
        books.add_entity("acme").unwrap();
        books.open_account(account("cash")).unwrap();
        books.open_account(account("other")).unwrap();
        books
    }

    fn posting(event: &str, minor: i64) -> Posting {
        let line = |account: &str, side| Line {
            account: account.to_string(),
            side,
            minor,
            currency: Currency::USD,
        };
        Posting {
            entity_id: "acme".to_string(),
            entry_date: day("2027-01-15"),
            lines: vec![line("cash", Debit), line("other", Credit)],
            source_event: event.to_string(),
            rule_id: "owner-funding".to_string(),
            rule_version: 1,
            corrects: None,
            signed_by: None,
        }
    }

    #[test]
    fn a_closed_month_is_still_closed_and_signed_after_a_restart() {
        let january = Month::new(2027, 1).unwrap();
        let mut before = books();
        before.soft_close("acme", january).unwrap();
        before.close("acme", january, "owner").unwrap();

        let stored = serde_json::to_string(&before).unwrap();
        let mut after: Books = serde_json::from_str(&stored).unwrap();

        let period = after.period("acme", january).unwrap();
        assert_eq!(period.state, PeriodState::Closed);
        assert_eq!(period.signed_by.as_deref(), Some("owner"));
        assert!(after.post(posting("e1", 5)).is_err());
    }

    #[test]
    fn an_entry_that_would_leave_a_balance_past_64_bits_is_not_appended() {
        let mut books = books();
        books.post(posting("e1", i64::MAX)).unwrap();
        let before = books.clone();

        assert!(books.post(posting("e2", i64::MAX)).is_err());

        assert_eq!(books, before);
        assert_eq!(books.balances("acme").unwrap().amounts["cash"], i64::MAX);
    }

    #[test]
    fn books_that_are_not_verified_take_no_account_and_close_no_month() {
        let january = Month::new(2027, 1).unwrap();
        let mut good = books();
        good.post(posting("e1", 5)).unwrap();
        let stored = serde_json::to_string(&good).unwrap();
        let altered = stored.replace("\"e1\"", "\"forged\"");
        assert_ne!(altered, stored);
        let mut loaded: Books = serde_json::from_str(&altered).unwrap();

        assert!(loaded.open_account(account("petty")).is_err());
        assert!(loaded.soft_close("acme", january).is_err());
        assert!(loaded.period_state("acme", january).is_err());
    }

    #[test]
    fn an_account_is_never_redefined_and_never_ends_before_it_starts() {
        let mut books = books();
        let mut again = account("cash");
        again.currency = Currency::EUR;
        assert!(books.open_account(again).is_err());

        let mut backwards = account("petty");
        backwards.active_to = Some(day("2025-12-31"));
        assert!(books.open_account(backwards).is_err());
        books.open_account(account("petty")).unwrap();
        assert!(books.add_entity("acme").is_err());
    }
}

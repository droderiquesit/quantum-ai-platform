//! Enterprise books: `ALG-LEDGER-BOOKS-01`, conditions AC-001 to AC-007 of
//! `specs/003-enterprise-ledger/spec.md`.
//!
//! The failure held out: a figure the owner relies on that came from an entry
//! that did not balance, was counted twice, landed in a signed month, or was
//! altered in storage. Each refusal is paired with the same request made
//! acceptable, so a test cannot pass because its fixture never built.
//!
//! Balances are signed minor units by account: a debit adds, a credit
//! subtracts.

#![allow(clippy::unwrap_used, clippy::expect_used)]

/// Inside a module so that `cargo test -p qip-money-engine books` selects
/// every test here.
mod books {
    use qip_core::{Currency, Timestamp};
    use qip_money_engine::EntrySide::{self, Credit, Debit};
    use qip_money_engine::books::{
        Account, AccountType, Balances, Books, Entry, Line, Month, PeriodState, Posting, Reversal,
    };
    use serde_json::Value;

    const ACME: &str = "acme";
    const BOLT: &str = "bolt";
    /// An amount no total in these fixtures can equal, so that altering it in
    /// storage alters entry lines and nothing else.
    const MARKED: i64 = 7_777_771;

    fn day(date: &str) -> Timestamp {
        Timestamp::parse_rfc3339(date).expect("test date parses")
    }

    fn january() -> Month {
        Month::new(2027, 1).expect("January is a month")
    }

    fn account(entity: &str, id: &str, kind: AccountType, currency: Currency) -> Account {
        Account {
            account_id: id.to_string(),
            entity_id: entity.to_string(),
            kind,
            currency,
            active_from: day("2026-01-01"),
            active_to: None,
        }
    }

    /// Two entities with the same account names, so nothing passes merely
    /// because the other entity lacks the account.
    fn books() -> Books {
        let mut books = Books::new();
        for entity in [ACME, BOLT] {
            books.add_entity(entity).unwrap();
            for (id, kind, currency) in [
                ("cash", AccountType::Asset, Currency::USD),
                ("capital", AccountType::Equity, Currency::USD),
                ("cash-eur", AccountType::Asset, Currency::EUR),
                ("capital-eur", AccountType::Equity, Currency::EUR),
            ] {
                books
                    .open_account(account(entity, id, kind, currency))
                    .unwrap();
            }
        }
        books
    }

    fn line(account: &str, side: EntrySide, minor: i64, currency: Currency) -> Line {
        Line {
            account: account.to_string(),
            side,
            minor,
            currency,
        }
    }

    fn usd(minor: i64) -> Vec<Line> {
        vec![
            line("cash", Debit, minor, Currency::USD),
            line("capital", Credit, minor, Currency::USD),
        ]
    }

    fn posting(entity: &str, event: &str, date: &str, lines: Vec<Line>) -> Posting {
        Posting {
            entity_id: entity.to_string(),
            entry_date: day(date),
            lines,
            source_event: event.to_string(),
            rule_id: "owner-funding".to_string(),
            rule_version: 1,
            corrects: None,
            signed_by: None,
        }
    }

    fn good(event: &str) -> Posting {
        posting(ACME, event, "2027-01-15", usd(500))
    }

    fn reversal(event: &str, date: &str) -> Reversal {
        Reversal {
            entry_date: day(date),
            source_event: event.to_string(),
            reason: "wrong amount".to_string(),
            signed_by: None,
        }
    }

    fn amount(balances: &Balances, account: &str) -> i64 {
        balances.amounts.get(account).copied().unwrap_or(0)
    }

    /// The posting is refused and the books are exactly as before.
    fn assert_refused(books: &mut Books, posting: Posting, why: &str) {
        let before = books.clone();
        assert!(books.post(posting).is_err(), "accepted: {why}");
        assert_eq!(*books, before, "a refusal changed the books: {why}");
    }

    // AC-001

    #[test]
    fn an_entry_balanced_in_each_of_two_currencies_is_posted() {
        let mut books = books();
        let mut lines = usd(500);
        lines.push(line("cash-eur", Debit, 300, Currency::EUR));
        lines.push(line("capital-eur", Credit, 300, Currency::EUR));

        books
            .post(posting(ACME, "e1", "2027-01-15", lines))
            .unwrap();

        let balances = books.balances(ACME).unwrap();
        assert_eq!(amount(&balances, "cash"), 500);
        assert_eq!(amount(&balances, "capital"), -500);
        assert_eq!(amount(&balances, "cash-eur"), 300);
        assert_eq!(amount(&balances, "capital-eur"), -300);
    }

    #[test]
    fn equal_totals_across_currencies_do_not_balance_an_entry() {
        let mut books = books();
        let lines = vec![
            line("cash", Debit, 500, Currency::USD),
            line("capital-eur", Credit, 500, Currency::EUR),
        ];
        assert_refused(
            &mut books,
            posting(ACME, "e1", "2027-01-15", lines),
            "500 USD debit against 500 EUR credit",
        );
        books.post(good("e1")).unwrap();
    }

    #[test]
    fn a_difference_of_one_minor_unit_is_refused() {
        let mut books = books();
        let mut bad = good("e1");
        bad.lines[1].minor = 499;
        assert_refused(&mut books, bad, "debit 500, credit 499");
        books.post(good("e1")).unwrap();
    }

    #[test]
    fn a_total_past_64_bits_is_refused_and_never_wraps() {
        let mut books = books();
        // Both sides wrap to the same value, so wrapping arithmetic accepts it.
        let mut lines = usd(i64::MAX);
        lines.extend(usd(i64::MAX));
        assert_refused(
            &mut books,
            posting(ACME, "e1", "2027-01-15", lines),
            "two lines of the largest amount on each side",
        );

        books
            .post(posting(ACME, "e2", "2027-01-15", usd(i64::MAX)))
            .unwrap();
        let second = books.post(posting(ACME, "e3", "2027-01-15", usd(i64::MAX)));
        assert!(
            second.is_err() || books.balances(ACME).is_err(),
            "a balance past 64 bits was reported as a figure"
        );
    }

    #[test]
    fn an_entry_missing_what_it_must_carry_is_refused() {
        let mut books = books();
        let cases: [(&str, fn(&mut Posting)); 7] = [
            ("no lines", |p| p.lines.clear()),
            ("blank source event", |p| p.source_event = " ".to_string()),
            ("blank rule", |p| p.rule_id = String::new()),
            ("rule version zero", |p| p.rule_version = 0),
            ("zero amounts", |p| {
                p.lines.iter_mut().for_each(|l| l.minor = 0);
            }),
            ("negative amounts", |p| {
                p.lines.iter_mut().for_each(|l| l.minor = -500);
            }),
            ("currency the account does not hold", |p| {
                p.lines.iter_mut().for_each(|l| l.currency = Currency::EUR);
            }),
        ];
        for (why, spoil) in cases {
            let mut bad = good("e1");
            spoil(&mut bad);
            assert_refused(&mut books, bad, why);
        }
        books.post(good("e1")).unwrap();
    }

    #[test]
    fn an_unknown_entity_or_account_is_refused() {
        let mut books = books();
        let mut stranger = good("e1");
        stranger.entity_id = "nobody".to_string();
        assert_refused(&mut books, stranger, "unknown entity");
        assert!(books.balances("nobody").is_err());
        assert!(books.entries("nobody").is_err());

        let mut bad = good("e1");
        bad.lines[0].account = "petty".to_string();
        assert_refused(&mut books, bad.clone(), "unknown account");

        // The account exists for the other entity only.
        books
            .open_account(account(BOLT, "petty", AccountType::Asset, Currency::USD))
            .unwrap();
        assert_refused(&mut books, bad, "another entity's account");
        books.post(good("e1")).unwrap();
    }

    #[test]
    fn nothing_posts_to_an_account_outside_its_active_time() {
        let mut books = books();
        let mut short = account(ACME, "escrow", AccountType::Asset, Currency::USD);
        short.active_from = day("2027-02-01");
        short.active_to = Some(day("2027-02-28"));
        books.open_account(short).unwrap();
        let into_escrow = |event: &str, date: &str| {
            let mut p = posting(ACME, event, date, usd(500));
            p.lines[0].account = "escrow".to_string();
            p
        };

        assert_refused(
            &mut books,
            into_escrow("e1", "2027-01-31"),
            "before it opens",
        );
        assert_refused(&mut books, into_escrow("e2", "2027-03-02"), "after it ends");
        books.post(into_escrow("e3", "2027-02-01")).unwrap();
        books.post(into_escrow("e4", "2027-02-15")).unwrap();
    }

    // AC-002

    /// AC-002 inside a library: the books hand out no way to edit or drop an
    /// entry. Alteration that goes round the library is AC-007, below.
    #[test]
    fn the_books_expose_no_field_and_no_mutable_reference() {
        let source = include_str!("../src/books.rs");
        let start = source
            .find("pub struct Books")
            .expect("books.rs declares the Books struct");
        let body = &source[start..start + source[start..].find('}').expect("struct closes")];
        assert!(
            !body
                .lines()
                .skip(1)
                .any(|l| l.trim_start().starts_with("pub ")),
            "a public field on Books lets any caller rewrite history"
        );
        for signature in source.split("pub fn ").skip(1) {
            let head = signature.split('{').next().unwrap_or_default();
            if let Some((_, returned)) = head.split_once("->") {
                assert!(!returned.contains("&mut"), "hands out {returned}");
            }
        }
    }

    // AC-003

    #[test]
    fn an_event_is_posted_once_even_under_a_new_rule_version() {
        let mut books = books();
        books.post(good("e1")).unwrap();

        assert_refused(&mut books, good("e1"), "the same delivery again");
        let mut newer = good("e1");
        newer.rule_version = 2;
        assert_refused(&mut books, newer, "same event and rule, later version");

        assert_eq!(books.entries(ACME).unwrap().len(), 1);
        // One event identifier in another entity's books is another event.
        books
            .post(posting(BOLT, "e1", "2027-01-15", usd(500)))
            .unwrap();
    }

    #[test]
    fn an_event_posted_before_a_restart_is_refused_after_it() {
        let mut before = books();
        before.post(good("e1")).unwrap();

        let stored = serde_json::to_string(&before).unwrap();
        let mut after: Books = serde_json::from_str(&stored).unwrap();

        assert_eq!(after, before);
        after.verify(ACME).unwrap();
        assert_refused(&mut after, good("e1"), "redelivery after a restart");
        after.post(good("e2")).unwrap();
    }

    // AC-004

    #[test]
    fn a_correction_keeps_the_original_and_both_new_entries_name_it() {
        let mut books = books();
        let wrong = books.post(good("e1")).unwrap();
        assert_eq!(wrong.reverses, None);

        let undo = books
            .reverse(ACME, &wrong.entry_id, reversal("e1-undo", "2027-01-16"))
            .unwrap();
        let mut right = posting(ACME, "e1-right", "2027-01-16", usd(450));
        right.corrects = Some(wrong.entry_id.clone());
        let right = books.post(right).unwrap();

        assert_eq!(undo.reverses.as_deref(), Some(wrong.entry_id.as_str()));
        assert_eq!(right.corrects.as_deref(), Some(wrong.entry_id.as_str()));
        assert_ne!(undo.entry_id, wrong.entry_id);
        assert_ne!(right.entry_id, undo.entry_id);
        assert_eq!(
            books.entries(ACME).unwrap(),
            [wrong.clone(), undo, right].as_slice()
        );
        assert_eq!(amount(&books.balances(ACME).unwrap(), "cash"), 450);
    }

    #[test]
    fn a_reversal_mirrors_every_line_in_every_currency() {
        let mut books = books();
        let mut lines = usd(500);
        lines.push(line("cash-eur", Debit, 300, Currency::EUR));
        lines.push(line("capital-eur", Credit, 300, Currency::EUR));
        let original = books
            .post(posting(ACME, "e1", "2027-01-15", lines))
            .unwrap();

        books
            .reverse(ACME, &original.entry_id, reversal("e1-undo", "2027-01-16"))
            .unwrap();

        let balances = books.balances(ACME).unwrap();
        for account in ["cash", "capital", "cash-eur", "capital-eur"] {
            assert_eq!(amount(&balances, account), 0, "{account}");
        }
    }

    #[test]
    fn an_entry_is_reversed_once_and_only_in_its_own_books() {
        let mut books = books();
        let original = books.post(good("e1")).unwrap();
        let id = original.entry_id.as_str();
        let before = books.clone();

        assert!(
            books
                .reverse(ACME, "no-such-entry", reversal("u0", "2027-01-16"))
                .is_err()
        );
        assert!(
            books
                .reverse(BOLT, id, reversal("u1", "2027-01-16"))
                .is_err(),
            "another entity's entry was reversed"
        );
        let mut blank = reversal("u2", "2027-01-16");
        blank.reason = " ".to_string();
        assert!(books.reverse(ACME, id, blank).is_err(), "no reason given");
        let mut orphan = good("e2");
        orphan.corrects = Some("no-such-entry".to_string());
        assert!(books.post(orphan).is_err(), "corrects nothing");
        assert_eq!(books, before);

        books
            .reverse(ACME, id, reversal("u3", "2027-01-16"))
            .unwrap();
        assert!(
            books
                .reverse(ACME, id, reversal("u4", "2027-01-16"))
                .is_err(),
            "the same entry was reversed twice"
        );
        assert_eq!(books.entries(ACME).unwrap().len(), 2);
    }

    // AC-005

    #[test]
    fn a_soft_closed_month_takes_only_a_signed_adjustment() {
        let mut books = books();
        let original = books.post(good("e1")).unwrap();
        books.soft_close(ACME, january()).unwrap();
        assert_eq!(
            books.period_state(ACME, january()).unwrap(),
            PeriodState::SoftClosed
        );

        assert_refused(&mut books, good("e2"), "unsigned into a soft-closed month");
        let mut blank = good("e2");
        blank.signed_by = Some(" ".to_string());
        assert_refused(&mut books, blank, "blank signature");
        assert!(
            books
                .reverse(ACME, &original.entry_id, reversal("u1", "2027-01-20"))
                .is_err(),
            "unsigned reversal into a soft-closed month"
        );

        let mut signed = good("e2");
        signed.signed_by = Some("owner".to_string());
        let adjustment = books.post(signed).unwrap();
        assert_eq!(adjustment.signed_by.as_deref(), Some("owner"));
        let mut undo = reversal("u1", "2027-01-20");
        undo.signed_by = Some("owner".to_string());
        books.reverse(ACME, &original.entry_id, undo).unwrap();
    }

    #[test]
    fn a_closed_month_takes_nothing_and_says_where_to_post() {
        let mut books = books();
        let original = books.post(good("e1")).unwrap();
        books.soft_close(ACME, january()).unwrap();
        books.close(ACME, january(), "owner").unwrap();
        assert_eq!(
            books.period_state(ACME, january()).unwrap(),
            PeriodState::Closed
        );

        let mut signed = posting(ACME, "e2", "2027-01-31", usd(500));
        signed.signed_by = Some("owner".to_string());
        let before = books.clone();
        let refusal = books.post(signed).unwrap_err().to_string().to_lowercase();
        assert_eq!(books, before);
        assert!(refusal.contains("open month"), "{refusal}");
        assert!(refusal.contains("reference"), "{refusal}");

        let mut undo = reversal("u1", "2027-01-20");
        undo.signed_by = Some("owner".to_string());
        assert!(books.reverse(ACME, &original.entry_id, undo).is_err());

        // The instruction works: the open month takes the reversal and a
        // referring entry, and the other entity's January is untouched.
        books
            .reverse(ACME, &original.entry_id, reversal("u1", "2027-02-01"))
            .unwrap();
        let mut referring = posting(ACME, "e2", "2027-02-01", usd(450));
        referring.corrects = Some(original.entry_id.clone());
        books.post(referring).unwrap();
        books
            .post(posting(BOLT, "b1", "2027-01-31", usd(500)))
            .unwrap();
    }

    #[test]
    fn a_month_closes_only_from_soft_closed_with_a_signature_and_never_reopens() {
        let mut books = books();
        assert_eq!(
            books.period_state(ACME, january()).unwrap(),
            PeriodState::Open
        );
        assert!(
            books.close(ACME, january(), "owner").is_err(),
            "closed straight from open"
        );
        books.soft_close(ACME, january()).unwrap();
        assert!(books.close(ACME, january(), " ").is_err(), "unsigned close");
        books.close(ACME, january(), "owner").unwrap();

        assert!(books.soft_close(ACME, january()).is_err(), "reopened");
        assert_eq!(
            books.period_state(ACME, january()).unwrap(),
            PeriodState::Closed
        );
        assert!(Month::new(2027, 0).is_err());
        assert!(Month::new(2027, 13).is_err());
    }

    // AC-006

    #[test]
    fn balances_computed_from_the_first_entry_equal_the_stored_ones() {
        let mut books = books();
        let first = books
            .post(posting(ACME, "e1", "2027-01-15", usd(MARKED)))
            .unwrap();
        books
            .post(posting(ACME, "e2", "2027-01-16", usd(1_000)))
            .unwrap();
        books
            .post(posting(BOLT, "b1", "2027-01-16", usd(9)))
            .unwrap();
        books
            .reverse(ACME, &first.entry_id, reversal("u1", "2027-01-17"))
            .unwrap();
        books.post(good("e3")).unwrap();

        let stored = books.balances(ACME).unwrap();
        assert_eq!(books.rebuild_balances(ACME).unwrap(), stored);
        assert_eq!(amount(&stored, "cash"), 1_500);
        assert_eq!(amount(&stored, "capital"), -1_500);
        assert_eq!(amount(&books.balances(BOLT).unwrap(), "cash"), 9);
    }

    #[test]
    fn a_total_altered_in_storage_is_never_reported_as_the_balance() {
        let mut books = books();
        books
            .post(posting(ACME, "e1", "2027-01-15", usd(MARKED)))
            .unwrap();
        books
            .post(posting(ACME, "e2", "2027-01-16", usd(1_000)))
            .unwrap();
        let mut stored = serde_json::to_value(&books).unwrap();
        // A no-op for books that keep no total: they then report the truth.
        replace_number(&mut stored, MARKED + 1_000, MARKED + 1_001);

        let loaded: Books = serde_json::from_value(stored).unwrap();
        if let Ok(balances) = loaded.balances(ACME) {
            assert_eq!(amount(&balances, "cash"), MARKED + 1_000);
        }
    }

    // AC-007

    #[test]
    fn each_entry_carries_the_digest_of_the_one_before_it_in_its_entity() {
        let mut books = books();
        books.post(good("e1")).unwrap();
        let head = books.balances(ACME).unwrap().head_digest;
        assert!(!head.is_empty());
        books
            .post(posting(BOLT, "b1", "2027-01-15", usd(9)))
            .unwrap();

        let next = books.post(good("e2")).unwrap();

        assert_eq!(next.previous_digest, head, "linked across entities");
        assert_ne!(books.balances(ACME).unwrap().head_digest, head);
        assert_ne!(
            books.entries(ACME).unwrap()[0].previous_digest,
            next.previous_digest
        );
    }

    fn replace_number(value: &mut Value, from: i64, to: i64) -> usize {
        match value {
            Value::Number(n) if n.as_i64() == Some(from) => {
                *value = Value::from(to);
                1
            }
            Value::Array(items) => items.iter_mut().map(|v| replace_number(v, from, to)).sum(),
            Value::Object(map) => map.values_mut().map(|v| replace_number(v, from, to)).sum(),
            _ => 0,
        }
    }

    /// Apply `edit` to the stored list of entries that holds `event`.
    fn edit_stored(value: &mut Value, event: &str, edit: &dyn Fn(&mut Vec<Value>, usize)) -> bool {
        match value {
            Value::Array(items) => {
                let found = items.iter().position(|item| {
                    item.get("source_event").and_then(Value::as_str) == Some(event)
                        && item.get("lines").is_some()
                });
                if let Some(index) = found {
                    edit(items, index);
                    return true;
                }
                items.iter_mut().any(|v| edit_stored(v, event, edit))
            }
            Value::Object(map) => map.values_mut().any(|v| edit_stored(v, event, edit)),
            _ => false,
        }
    }

    /// Three entries for ACME, the marked one at `marked`, and one for BOLT.
    fn stored_with_marked_entry(marked: usize) -> Value {
        let mut books = books();
        for index in 0..3 {
            let minor = if index == marked { MARKED } else { 100 };
            books
                .post(posting(
                    ACME,
                    &format!("e{index}"),
                    "2027-01-15",
                    usd(minor),
                ))
                .unwrap();
        }
        books
            .post(posting(BOLT, "b1", "2027-01-15", usd(9)))
            .unwrap();
        books.verify(ACME).unwrap();
        serde_json::to_value(&books).unwrap()
    }

    /// The altered entity is not verified and is frozen; its entries are kept
    /// and the other entity carries on.
    fn assert_detected(stored: Value, what: &str) {
        let mut books: Books = serde_json::from_value(stored).expect("altered books still load");

        assert!(books.verify(ACME).is_err(), "not detected: {what}");
        for figures in [books.balances(ACME), books.rebuild_balances(ACME)] {
            let refusal = figures.expect_err(what).to_string().to_lowercase();
            assert!(refusal.contains("not verified"), "{what}: {refusal}");
        }
        assert_refused(&mut books, good("after"), what);
        let first: Option<Entry> = books.entries(ACME).unwrap().first().cloned();
        let first = first.expect("the broken copy is kept");
        assert!(
            books
                .reverse(ACME, &first.entry_id, reversal("u1", "2027-01-16"))
                .is_err(),
            "reversed inside a broken chain: {what}"
        );

        books.verify(BOLT).unwrap();
        assert_eq!(amount(&books.balances(BOLT).unwrap(), "cash"), 9);
    }

    #[test]
    fn an_amount_altered_in_storage_is_detected_in_any_entry_including_the_last() {
        // Both lines change together, so the entry still balances and only the
        // chain can tell.
        for marked in 0..3 {
            let mut stored = stored_with_marked_entry(marked);
            assert!(replace_number(&mut stored, MARKED, MARKED + 1) >= 2);
            assert_detected(stored, &format!("amount of entry {marked}"));
        }
    }

    #[test]
    fn a_source_event_altered_in_storage_is_detected() {
        let mut stored = stored_with_marked_entry(1);
        assert!(edit_stored(&mut stored, "e1", &|items, index| {
            items[index]["source_event"] = Value::from("forged");
        }));
        assert_detected(stored, "source event");
    }

    #[test]
    fn an_entry_removed_from_storage_is_detected_including_the_last() {
        for event in ["e0", "e1", "e2"] {
            let mut stored = stored_with_marked_entry(1);
            assert!(edit_stored(&mut stored, event, &|items, index| {
                items.remove(index);
            }));
            assert_detected(stored, &format!("removal of {event}"));
        }
    }
}

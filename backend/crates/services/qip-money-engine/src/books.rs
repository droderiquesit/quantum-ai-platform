//! Enterprise books: a double-entry ledger for each legal entity, in each
//! currency, with periods, reversals and a hash chain of its own (`ALG-LEDGER`,
//! AC-001 to AC-007).
//!
//! The failure held out: a figure the owner relies on that came from an entry
//! that did not balance, was counted twice, landed in a signed month, or was
//! altered in storage. Entries are only ever appended, and no balance is kept:
//! every figure is summed from the entries, so a stored total cannot disagree
//! with them.
//!
//! Amounts are integer minor units of the line's currency. A debit adds to an
//! account's balance and a credit subtracts. A month is a UTC calendar month.
//!
//! # What the chain does not prove
//!
//! The digests are unkeyed and held beside the entries, so whoever can rewrite
//! the whole of an entity's stored books can recompute them. Catching that
//! needs a head digest kept somewhere else. Periods and accounts are not in the
//! chain either.

use crate::ledger::EntrySide;
use qip_core::hash::sha256_hex;
use qip_core::{Currency, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What the first entry of every chain links to.
const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// What an account holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountType {
    Asset,
    Liability,
    Equity,
    Income,
    Expense,
}

/// One account of one entity, in one currency.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub account_id: String,
    pub entity_id: String,
    pub kind: AccountType,
    pub currency: Currency,
    /// First instant an entry may be dated.
    pub active_from: Timestamp,
    /// Last instant an entry may be dated, if the account ends.
    pub active_to: Option<Timestamp>,
}

/// One side of an entry against one account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub account: String,
    pub side: EntrySide,
    /// Positive; the side says which way it goes.
    pub minor: i64,
    pub currency: Currency,
}

/// A request to post an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posting {
    pub entity_id: String,
    pub entry_date: Timestamp,
    pub lines: Vec<Line>,
    /// The event being recorded. Posted once for each rule.
    pub source_event: String,
    pub rule_id: String,
    pub rule_version: u32,
    /// The entry this one corrects or answers, in the same entity's books.
    pub corrects: Option<String>,
    /// The person who signed, needed to adjust a soft-closed month.
    pub signed_by: Option<String>,
}

/// A request to reverse a posted entry. The lines are not given: they are the
/// original's with the sides exchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reversal {
    pub entry_date: Timestamp,
    pub source_event: String,
    pub reason: String,
    pub signed_by: Option<String>,
}

/// A posted entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub entry_id: String,
    pub entity_id: String,
    pub entry_date: Timestamp,
    pub lines: Vec<Line>,
    pub source_event: String,
    pub rule_id: String,
    pub rule_version: u32,
    /// The entry this one reverses.
    pub reverses: Option<String>,
    /// Why it was reversed.
    pub reason: Option<String>,
    pub corrects: Option<String>,
    pub signed_by: Option<String>,
    /// Digest of the entry before this one in the same entity's books.
    pub previous_digest: String,
}

impl Entry {
    /// The digest the next entry links to.
    fn digest(&self) -> String {
        // Destructured without `..` so that a new field cannot be left out of
        // the chain by accident.
        let Self {
            entry_id,
            entity_id,
            entry_date,
            lines,
            source_event,
            rule_id,
            rule_version,
            reverses,
            reason,
            corrects,
            signed_by,
            previous_digest,
        } = self;
        // Every text is length-prefixed, so no two different entries encode to
        // the same bytes.
        let mut bytes = Vec::new();
        let mut put = |text: &str| {
            bytes.extend_from_slice(&(text.len() as u64).to_be_bytes());
            bytes.extend_from_slice(text.as_bytes());
        };
        put(previous_digest);
        put(entry_id);
        put(entity_id);
        put(&entry_date.as_nanos().to_string());
        put(source_event);
        put(rule_id);
        put(&rule_version.to_string());
        for optional in [reverses, reason, corrects, signed_by] {
            match optional {
                Some(text) => {
                    put("some");
                    put(text);
                }
                None => put("none"),
            }
        }
        put(&lines.len().to_string());
        for Line {
            account,
            side,
            minor,
            currency,
        } in lines
        {
            put(account);
            put(match side {
                EntrySide::Debit => "debit",
                EntrySide::Credit => "credit",
            });
            put(&minor.to_string());
            put(currency.as_str());
        }
        sha256_hex(&bytes)
    }
}

/// One entity's balances, by account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Balances {
    pub amounts: BTreeMap<String, i64>,
    /// Digest of the last entry the figures include.
    pub head_digest: String,
}

/// A calendar month.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Month(i32);

impl Month {
    /// The month `month` (1 to 12) of `year`.
    pub fn new(year: i32, month: u32) -> Result<Self> {
        let index = i32::try_from(month)
            .ok()
            .filter(|m| (1..=12).contains(m))
            .and_then(|m| year.checked_mul(12)?.checked_add(m - 1));
        index.map(Self).ok_or_else(|| {
            Error::invalid(format!(
                "{year}-{month} is not a month; give a month from 1 to 12"
            ))
        })
    }

    fn of(when: Timestamp) -> Result<Self> {
        let (year, month, _) = when.civil_date();
        Self::new(year, month)
    }
}

/// Where a month stands. It moves forward only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PeriodState {
    /// Takes entries.
    #[default]
    Open,
    /// Takes only adjustments signed by a person.
    SoftClosed,
    /// Takes nothing.
    Closed,
}

/// One month of one entity.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub state: PeriodState,
    /// Who signed the close.
    pub signed_by: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct EntityBooks {
    accounts: BTreeMap<String, Account>,
    periods: BTreeMap<Month, Period>,
    entries: Vec<Entry>,
    /// Digest of the last entry. Without it, removing or altering the last
    /// entry would leave a chain that still links.
    head_digest: String,
    /// The chain did not check when these books were loaded. Never stored: a
    /// stored verdict could be altered along with what it judges.
    #[serde(skip)]
    not_verified: bool,
}

impl EntityBooks {
    fn check_chain(&self, entity: &str) -> Result<()> {
        let mut previous = GENESIS.to_string();
        for entry in &self.entries {
            if entry.entity_id != entity || entry.previous_digest != previous {
                return Err(not_verified(entity));
            }
            previous = entry.digest();
        }
        if previous != self.head_digest {
            return Err(not_verified(entity));
        }
        Ok(())
    }

    fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.entry_id == id)
    }

    fn period(&self, month: Month) -> Period {
        self.periods.get(&month).cloned().unwrap_or_default()
    }

    /// Check `draft` against these books and append it. The one way in, so
    /// that a reversal is held to every rule a posting is.
    fn append(&mut self, mut draft: Entry) -> Result<Entry> {
        required("source event", &draft.source_event)?;
        required("posting rule", &draft.rule_id)?;
        if draft.rule_version == 0 {
            return Err(Error::invalid(
                "rule version 0 names no rule; give the version that produced the entry",
            ));
        }
        if let Some(signer) = &draft.signed_by {
            required("signature", signer)?;
        }
        // A later version of a rule is still the same rule: re-reading an old
        // event under it must not post the money again.
        if self.entries.iter().any(|posted| {
            posted.source_event == draft.source_event && posted.rule_id == draft.rule_id
        }) {
            return Err(Error::invalid(format!(
                "event {} is already posted under rule {}; reverse that entry and post the \
                 correction under a new event",
                draft.source_event, draft.rule_id
            )));
        }
        if let Some(target) = &draft.corrects
            && self.entry(target).is_none()
        {
            return Err(Error::invalid(format!(
                "entry {target} is not in the books of {}; name an entry of the same entity",
                draft.entity_id
            )));
        }
        self.check_lines(&draft)?;
        match self.period(Month::of(draft.entry_date)?).state {
            PeriodState::Open => {}
            PeriodState::SoftClosed if draft.signed_by.is_some() => {}
            PeriodState::SoftClosed => {
                return Err(Error::denied(
                    "the month is soft-closed and takes only an adjustment signed by a person; \
                     have one sign it, or date it in an open month",
                ));
            }
            PeriodState::Closed => {
                return Err(Error::denied(
                    "the month is closed and takes no entry; post in the open month with a \
                     reference to the entry it answers",
                ));
            }
        }
        draft.previous_digest.clone_from(&self.head_digest);
        // Refused here, not when read: an append-only ledger could never take
        // back an entry that left a balance nobody can state.
        sum(self.entries.iter().chain([&draft]))?;
        self.head_digest = draft.digest();
        self.entries.push(draft.clone());
        Ok(draft)
    }

    fn check_lines(&self, draft: &Entry) -> Result<()> {
        if draft.lines.is_empty() {
            return Err(Error::invalid(
                "an entry with no lines records nothing; give its debits and credits",
            ));
        }
        // Debit and credit totals for each currency apart: equal sums of
        // different currencies are not equal money.
        let mut totals: BTreeMap<Currency, (i64, i64)> = BTreeMap::new();
        for line in &draft.lines {
            let account = self.accounts.get(&line.account).ok_or_else(|| {
                Error::invalid(format!(
                    "{} has no account {}; open it first",
                    draft.entity_id, line.account
                ))
            })?;
            if line.minor <= 0 {
                return Err(Error::invalid(format!(
                    "amount {} on account {} is not positive; the side says which way it goes",
                    line.minor, line.account
                )));
            }
            if line.currency != account.currency {
                return Err(Error::invalid(format!(
                    "account {} holds {}, not {}; post to an account of that currency",
                    line.account,
                    account.currency.as_str(),
                    line.currency.as_str()
                )));
            }
            if draft.entry_date < account.active_from
                || account.active_to.is_some_and(|end| draft.entry_date > end)
            {
                return Err(Error::invalid(format!(
                    "account {} is not active on the entry date; date the entry inside its \
                     active time or use another account",
                    line.account
                )));
            }
            let (debits, credits) = totals.entry(line.currency).or_default();
            let total = match line.side {
                EntrySide::Debit => debits,
                EntrySide::Credit => credits,
            };
            *total = total.checked_add(line.minor).ok_or_else(|| {
                Error::numeric("the entry's total is past 64 bits; split it into smaller entries")
            })?;
        }
        for (currency, (debits, credits)) in totals {
            if debits != credits {
                return Err(Error::invalid(format!(
                    "the entry does not balance in {}: debits {debits}, credits {credits}",
                    currency.as_str()
                )));
            }
        }
        Ok(())
    }
}

/// Balances by account, summed from the first entry given.
fn sum<'a>(entries: impl Iterator<Item = &'a Entry>) -> Result<BTreeMap<String, i64>> {
    let overflow = || Error::numeric("a balance is past 64 bits and cannot be stated");
    let mut wide: BTreeMap<String, i128> = BTreeMap::new();
    for line in entries.flat_map(|entry| &entry.lines) {
        let amount = i128::from(line.minor);
        let total = wide.entry(line.account.clone()).or_default();
        *total = match line.side {
            EntrySide::Debit => total.checked_add(amount),
            EntrySide::Credit => total.checked_sub(amount),
        }
        .ok_or_else(overflow)?;
    }
    wide.into_iter()
        .map(|(account, total)| Ok((account, i64::try_from(total).map_err(|_| overflow())?)))
        .collect()
}

fn required(what: &str, text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(Error::invalid(format!("the {what} is blank; name it")));
    }
    Ok(())
}

fn unknown_entity(entity: &str) -> Error {
    Error::invalid(format!("no entity {entity} has books; add it first"))
}

fn not_verified(entity: &str) -> Error {
    Error::denied(format!(
        "the books of {entity} are not verified: the chain does not check. They are frozen; keep \
         this copy and rebuild from the last state that checks"
    ))
}

#[derive(Deserialize)]
struct StoredBooks {
    entities: BTreeMap<String, EntityBooks>,
}

impl From<StoredBooks> for Books {
    /// Every chain is checked on the way in, which is the only way books that
    /// were altered in storage can reach memory.
    fn from(stored: StoredBooks) -> Self {
        let mut entities = stored.entities;
        for (entity, books) in &mut entities {
            books.not_verified = books.check_chain(entity).is_err();
        }
        Self { entities }
    }
}

/// The books of every legal entity. Each entity's entries, accounts, periods
/// and chain are its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredBooks")]
pub struct Books {
    entities: BTreeMap<String, EntityBooks>,
}

impl Books {
    /// Books with no entity.
    pub fn new() -> Self {
        Self::default()
    }

    /// Start the books of a legal entity.
    pub fn add_entity(&mut self, entity: &str) -> Result<()> {
        required("entity", entity)?;
        if self.entities.contains_key(entity) {
            return Err(Error::invalid(format!("{entity} already has books")));
        }
        self.entities.insert(
            entity.to_string(),
            EntityBooks {
                head_digest: GENESIS.to_string(),
                ..EntityBooks::default()
            },
        );
        Ok(())
    }

    /// Open an account. It is never redefined: a changed meaning would change
    /// what posted entries say.
    pub fn open_account(&mut self, account: Account) -> Result<()> {
        required("account", &account.account_id)?;
        if account
            .active_to
            .is_some_and(|end| end < account.active_from)
        {
            return Err(Error::invalid(format!(
                "account {} ends before it starts; give an end on or after the start",
                account.account_id
            )));
        }
        let books = self.verified_mut(&account.entity_id)?;
        if books.accounts.contains_key(&account.account_id) {
            return Err(Error::invalid(format!(
                "account {} is already open; open another under a new name",
                account.account_id
            )));
        }
        books.accounts.insert(account.account_id.clone(), account);
        Ok(())
    }

    /// Post an entry that balances in every currency, once for each source
    /// event and rule. A refusal changes nothing.
    pub fn post(&mut self, posting: Posting) -> Result<Entry> {
        let books = self.verified_mut(&posting.entity_id)?;
        let entry_id = next_id(&posting.entity_id, books);
        books.append(Entry {
            entry_id,
            entity_id: posting.entity_id,
            entry_date: posting.entry_date,
            lines: posting.lines,
            source_event: posting.source_event,
            rule_id: posting.rule_id,
            rule_version: posting.rule_version,
            reverses: None,
            reason: None,
            corrects: posting.corrects,
            signed_by: posting.signed_by,
            previous_digest: String::new(),
        })
    }

    /// Post the mirror of an entry. The original stays, and is reversed once.
    pub fn reverse(&mut self, entity: &str, entry_id: &str, reversal: Reversal) -> Result<Entry> {
        required("reason", &reversal.reason)?;
        let books = self.verified_mut(entity)?;
        let original = books.entry(entry_id).ok_or_else(|| {
            Error::invalid(format!(
                "entry {entry_id} is not in the books of {entity}; name an entry of that entity"
            ))
        })?;
        if books
            .entries
            .iter()
            .any(|posted| posted.reverses.as_deref() == Some(entry_id))
        {
            return Err(Error::invalid(format!(
                "entry {entry_id} is already reversed; post a new entry if more is wrong"
            )));
        }
        let lines = original
            .lines
            .iter()
            .map(|line| Line {
                side: match line.side {
                    EntrySide::Debit => EntrySide::Credit,
                    EntrySide::Credit => EntrySide::Debit,
                },
                ..line.clone()
            })
            .collect();
        let draft = Entry {
            entry_id: next_id(entity, books),
            entity_id: entity.to_string(),
            entry_date: reversal.entry_date,
            lines,
            source_event: reversal.source_event,
            rule_id: original.rule_id.clone(),
            rule_version: original.rule_version,
            reverses: Some(entry_id.to_string()),
            reason: Some(reversal.reason),
            corrects: None,
            signed_by: reversal.signed_by,
            previous_digest: String::new(),
        };
        books.append(draft)
    }

    /// An entity's entries in posting order. Readable even when the chain does
    /// not check: the broken copy is the evidence.
    pub fn entries(&self, entity: &str) -> Result<&[Entry]> {
        Ok(&self.entity(entity)?.entries)
    }

    /// An entity's balances, refused as not verified if its chain did not check
    /// when loaded.
    pub fn balances(&self, entity: &str) -> Result<Balances> {
        let books = self.verified(entity)?;
        Ok(Balances {
            amounts: sum(books.entries.iter())?,
            head_digest: books.head_digest.clone(),
        })
    }

    /// Check the chain again from the first entry, then state the balances.
    pub fn rebuild_balances(&self, entity: &str) -> Result<Balances> {
        self.verify(entity)?;
        self.balances(entity)
    }

    /// Check an entity's whole chain.
    pub fn verify(&self, entity: &str) -> Result<()> {
        self.entity(entity)?.check_chain(entity)
    }

    /// Where a month of an entity stands.
    pub fn period_state(&self, entity: &str, month: Month) -> Result<PeriodState> {
        Ok(self.period(entity, month)?.state)
    }

    /// A month of an entity: its state and who signed its close.
    pub fn period(&self, entity: &str, month: Month) -> Result<Period> {
        Ok(self.verified(entity)?.period(month))
    }

    /// Soft-close an open month.
    pub fn soft_close(&mut self, entity: &str, month: Month) -> Result<()> {
        let books = self.verified_mut(entity)?;
        if books.period(month).state != PeriodState::Open {
            return Err(Error::denied(
                "only an open month can be soft-closed; a month never moves back",
            ));
        }
        books.periods.insert(
            month,
            Period {
                state: PeriodState::SoftClosed,
                signed_by: None,
            },
        );
        Ok(())
    }

    /// Close a soft-closed month over a signature. This records who signed; the
    /// caller establishes that the signer is the owner.
    pub fn close(&mut self, entity: &str, month: Month, signed_by: &str) -> Result<()> {
        required("signature", signed_by)?;
        let books = self.verified_mut(entity)?;
        if books.period(month).state != PeriodState::SoftClosed {
            return Err(Error::denied(
                "only a soft-closed month can be closed; soft-close an open month first",
            ));
        }
        books.periods.insert(
            month,
            Period {
                state: PeriodState::Closed,
                signed_by: Some(signed_by.to_string()),
            },
        );
        Ok(())
    }

    fn entity(&self, entity: &str) -> Result<&EntityBooks> {
        self.entities
            .get(entity)
            .ok_or_else(|| unknown_entity(entity))
    }

    fn verified(&self, entity: &str) -> Result<&EntityBooks> {
        let books = self.entity(entity)?;
        if books.not_verified {
            return Err(not_verified(entity));
        }
        Ok(books)
    }

    fn verified_mut(&mut self, entity: &str) -> Result<&mut EntityBooks> {
        let books = self
            .entities
            .get_mut(entity)
            .ok_or_else(|| unknown_entity(entity))?;
        if books.not_verified {
            return Err(not_verified(entity));
        }
        Ok(books)
    }
}

fn next_id(entity: &str, books: &EntityBooks) -> String {
    format!("{entity}/{}", books.entries.len() + 1)
}

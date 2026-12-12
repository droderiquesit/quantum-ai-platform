//! ADR 0123: a ledger operation delivered on the outcomes stream is booked
//! once by operation id and moves the partition's cursor in the same commit;
//! a refused one is noted and does not stall the partition.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_contracts::ledger::{Account, Settlement};
use qip_contracts::ledger_operation::{
    Book, LedgerOperation, LedgerOperationFields, OperationKind, Phase,
};
use qip_contracts::validated::Validated;
use qip_core::rng::Rng;
use qip_core::testing::Property;
use qip_core::{Clock, Decimal, ManualClock, Timestamp, dec};
use qip_ledgerd::store::{LedgerStore, OperationApplied, OperationDelivery};
use qip_ledgerd::telemetry::LedgerTelemetry;
use qip_observability::metrics::Metrics;
use qip_storage::EngineConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

const PARTITION: &str = "reflex-outcomes.local/0";

static DIRECTORIES: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let unique = DIRECTORIES.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "qip-ledger-ops-{label}-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(dir: &Path) -> LedgerStore {
    let clock: Arc<dyn Clock> = Arc::new(ManualClock::new(Timestamp::from_secs(1_790_000_000)));
    LedgerStore::open(
        dir,
        EngineConfig::new(clock),
        LedgerTelemetry::new(Arc::new(Metrics::new("qip-ledgerd"))),
    )
    .unwrap()
}

fn funding(id: &str, amount: Decimal) -> LedgerOperation {
    Validated::new(LedgerOperationFields {
        schema_version: 1,
        operation_id: id.to_string(),
        origin: "desk".to_string(),
        sequence: 0,
        recorded_at: Timestamp::from_secs(1_790_000_100),
        settlement: Settlement::Simulated,
        kind: OperationKind::TreasuryAllocation {
            treasury: "central".to_string(),
            book: Book {
                cell: "desk".to_string(),
                strategy: "central-desk".to_string(),
            },
            unit: "USD".to_string(),
            amount,
            phase: Phase::Establish,
        },
    })
    .unwrap()
}

fn at(offset: u64, hash: &str, operation: LedgerOperation) -> OperationDelivery {
    OperationDelivery {
        partition: PARTITION.to_string(),
        offset,
        record_hash: hash.to_string(),
        operation,
    }
}

fn trading() -> Account {
    Account::Trading {
        cell: "desk".to_string(),
        strategy: "central-desk".to_string(),
    }
}

/// Booked once, and the cursor moved with it: a resend of the same operation
/// at a later offset (a new producer epoch after a crash) moves only the
/// cursor, and a reopened store resumes past both.
///
/// Mutation: in `apply_operation`, commit the posting batch without the
/// cursor row — `resume_offset` stays at zero and the cursor assertion fails.
/// Mutation: treat a held id with the same digest as new — the funding is
/// booked twice and the balance assertion fails.
#[test]
fn an_operation_is_booked_once_and_its_offset_moves_in_the_same_commit() {
    let dir = temp_dir("once");
    {
        let store = open(&dir);
        assert_eq!(store.resume_offset(PARTITION).unwrap(), 0, "premise");
        assert_eq!(
            store
                .apply_operation(&at(
                    0,
                    "h0",
                    funding("desk:treasury-funding:0", dec!("1000"))
                ))
                .unwrap(),
            OperationApplied::Posted { postings: 2 }
        );
        assert_eq!(store.resume_offset(PARTITION).unwrap(), 1);
        assert_eq!(
            store
                .apply_operation(&at(
                    1,
                    "h1",
                    funding("desk:treasury-funding:0", dec!("1000"))
                ))
                .unwrap(),
            OperationApplied::Duplicate
        );
        assert_eq!(store.resume_offset(PARTITION).unwrap(), 2);
    }
    let store = open(&dir);
    assert_eq!(
        store.resume_offset(PARTITION).unwrap(),
        2,
        "the cursor was not durable"
    );
    assert_eq!(store.balance(&trading(), "USD").unwrap(), dec!("1000"));
    assert_eq!(
        store
            .balance(
                &Account::Treasury {
                    treasury: "central".to_string()
                },
                "USD"
            )
            .unwrap(),
        dec!("-1000")
    );
    let trial = store.trial_balance().unwrap();
    assert!(trial.values().all(|total| total.is_zero()), "{trial:?}");
}

/// A second digest under a held id is refused, noted and passed: nothing is
/// booked for it, the partition's cursor moves past it, and the journal says
/// which operation and why — so one bad operation never holds the fills
/// behind it.
///
/// Mutation: return the refusal as `Err` from `apply_operation` instead of
/// noting it — the call fails and the partition would stall on it.
#[test]
fn a_conflicting_operation_is_refused_noted_and_does_not_stall_the_partition() {
    let dir = temp_dir("conflict");
    let store = open(&dir);
    store
        .apply_operation(&at(
            0,
            "h0",
            funding("desk:treasury-funding:0", dec!("1000")),
        ))
        .unwrap();
    let applied = store
        .apply_operation(&at(
            1,
            "h1",
            funding("desk:treasury-funding:0", dec!("2000")),
        ))
        .unwrap();
    assert!(
        matches!(&applied, OperationApplied::Refused { detail } if detail.contains("two different operations claim one id")),
        "{applied:?}"
    );
    assert_eq!(
        store.resume_offset(PARTITION).unwrap(),
        2,
        "the partition stalled"
    );
    assert_eq!(
        store.balance(&trading(), "USD").unwrap(),
        dec!("1000"),
        "the conflicting operation moved money"
    );
    let notes = store.journal().unwrap();
    assert!(
        notes.iter().any(|note| note.event == "operation_refused"
            && note.detail.contains("desk:treasury-funding:0")),
        "the refusal is not on the record: {notes:?}"
    );
}

/// R12-LEDGER-8137, the keys half: consecutive journal notes are never
/// written under keys that sort in write order, so on Spanner no single key
/// range takes every commit; and the journal still reads oldest first,
/// because the reader orders by the sequence each key names.
///
/// Eight refusals are noted one after another. Their raw keys, read from the
/// store underneath the ledger, must not be in ascending order, and must
/// spread over more than one shard. `LedgerStore::journal` must return the
/// eight in the offsets they were noted at.
///
/// Mutation: write `journal/<sequence>` without the shard prefix and the raw
/// keys sort in write order.
#[test]
fn consecutive_commits_never_write_sequence_keys_that_sort_in_write_order() {
    let dir = temp_dir("hotspot");
    {
        let store = open(&dir);
        store
            .apply_operation(&at(
                0,
                "h0",
                funding("desk:treasury-funding:0", dec!("1000")),
            ))
            .unwrap();
        for offset in 1..=8 {
            let applied = store
                .apply_operation(&at(
                    offset,
                    &format!("h{offset}"),
                    funding("desk:treasury-funding:0", dec!("2000")),
                ))
                .unwrap();
            assert!(
                matches!(applied, OperationApplied::Refused { .. }),
                "premise: each conflicting operation is refused and noted: {applied:?}"
            );
        }
        let offsets: Vec<u64> = store
            .journal()
            .unwrap()
            .iter()
            .filter(|note| note.event == "operation_refused")
            .map(|note| note.offset)
            .collect();
        assert_eq!(
            offsets,
            (1..=8).collect::<Vec<u64>>(),
            "the journal does not read oldest first"
        );
    }
    let raw = qip_storage::DurableStore::open(
        &dir,
        EngineConfig::new(Arc::new(ManualClock::new(Timestamp::from_secs(
            1_790_000_000,
        )))),
    )
    .unwrap();
    let keys: Vec<String> = raw
        .scan_prefix("journal/")
        .unwrap()
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(keys.len(), 8, "premise: eight notes were written: {keys:?}");
    let sequences: Vec<u64> = keys
        .iter()
        .map(|key| key.rsplit('/').next().unwrap().parse().unwrap())
        .collect();
    assert!(
        sequences.windows(2).any(|pair| pair[0] > pair[1]),
        "the journal's keys sort in the order they were written: {keys:?}"
    );
    let shards: std::collections::BTreeSet<&str> = keys
        .iter()
        .filter_map(|key| key.split('/').nth(1))
        .collect();
    assert!(
        shards.len() > 1,
        "every note landed in one key range: {keys:?}"
    );
}

/// The producer-side half of the idempotency property: however many times, in
/// whatever order, and across however many restarts the broker redelivers a
/// set of operations, the balances equal one delivery of each distinct id.
///
/// The failure this prevents: a duplicate booked because the held-id check
/// and the cursor commit disagree after a restart, leaving the trading
/// account long by one funding with nothing on it to say so.
///
/// Mutation: in `apply_operation`, treat `PlannedOperation::Duplicate` as a
/// post — the balance exceeds the single-delivery sum and the property fails.
#[test]
fn for_any_redelivery_order_and_restart_the_operation_balances_equal_one_delivery_of_each_id() {
    let mut saw_duplicate = false;
    let mut saw_restart = false;
    Property::new("redelivered operations book once each")
        .cases(32)
        .for_all(
            |rng| {
                let distinct = 1 + rng.below(5);
                let mut schedule: Vec<(u64, i64)> = Vec::new();
                for id in 0..distinct {
                    let amount = 1 + rng.below(900) as i64;
                    for _ in 0..(1 + rng.below(3)) {
                        schedule.push((id, amount));
                    }
                }
                // Fisher-Yates, so the redeliveries interleave arbitrarily.
                for i in (1..schedule.len()).rev() {
                    let j = rng.below(i as u64 + 1) as usize;
                    schedule.swap(i, j);
                }
                let restart = rng.below(schedule.len() as u64 + 1) as usize;
                (distinct, schedule, restart)
            },
            |(distinct, schedule, restart)| {
                let mut once: std::collections::BTreeMap<u64, i64> = Default::default();
                for (id, amount) in schedule {
                    once.insert(*id, *amount);
                }
                if once.len() as u64 != *distinct {
                    return Err("premise: every id appears at least once".to_string());
                }
                let expected: i64 = once.values().sum();
                saw_duplicate |= schedule.len() as u64 > *distinct;

                let dir = temp_dir("property");
                let mut store = open(&dir);
                let mut next = 0usize;
                while next < schedule.len() {
                    if next == *restart {
                        saw_restart = true;
                        drop(store);
                        store = open(&dir);
                        let resume = store.resume_offset(PARTITION).map_err(|e| e.to_string())?;
                        if resume != next as u64 {
                            return Err(format!("resume {resume} != next {next}"));
                        }
                    }
                    let (id, amount) = schedule[next];
                    let delivery = at(
                        next as u64,
                        &format!("h{next}"),
                        funding(
                            &format!("desk:treasury-funding:{id}"),
                            Decimal::from(amount),
                        ),
                    );
                    store
                        .apply_operation(&delivery)
                        .map_err(|e| e.to_string())?;
                    next += 1;
                }
                let booked = store
                    .balance(&trading(), "USD")
                    .map_err(|e| e.to_string())?;
                let trial = store.trial_balance().map_err(|e| e.to_string())?;
                drop(store);
                let _ = std::fs::remove_dir_all(&dir);
                if booked != Decimal::from(expected) {
                    return Err(format!(
                        "booked {booked}, one delivery of each id is {expected}"
                    ));
                }
                if !trial.values().all(|total| total.is_zero()) {
                    return Err(format!("trial balance not zero: {trial:?}"));
                }
                Ok(())
            },
        );
    assert!(saw_duplicate, "premise: some case redelivered an operation");
    assert!(saw_restart, "premise: some case restarted mid-stream");
}

fn commitment(
    id: &str,
    stage: qip_contracts::ledger_operation::CommitmentStage,
    amount: Decimal,
) -> LedgerOperation {
    Validated::new(LedgerOperationFields {
        schema_version: 1,
        operation_id: id.to_string(),
        origin: "kernel/private-commitment".to_string(),
        sequence: 0,
        recorded_at: Timestamp::from_secs(1_790_000_100),
        settlement: Settlement::Simulated,
        kind: OperationKind::Commitment {
            commitment: "fund-iv".to_string(),
            counterparty: "fund-iv-gp".to_string(),
            book: Book {
                cell: "desk".to_string(),
                strategy: "central-desk".to_string(),
            },
            unit: "USD".to_string(),
            amount,
            stage,
        },
    })
    .unwrap()
}

/// R12-LEDGER-5006: an unfunded private commitment is ledger state, readable
/// back from the ledger's own events once the operation is applied — not
/// only from a balance row a cache could hold. The kernel's
/// `queue_private_commitments` produces this operation; this is the ledger
/// half of the round trip.
///
/// The failure this prevents: a commitment the desk made and the books never
/// held, so the capital the desk owes on a future call reads as free.
/// Mutation: make the `Commit` stage post nothing — the operation is no
/// longer booked and the read-back finds no commitment.
#[test]
fn a_private_commitment_is_ledger_state_read_back_from_the_events_that_booked_it() {
    use qip_contracts::ledger::Direction;
    use qip_contracts::ledger_operation::CommitmentStage;
    let dir = temp_dir("commitment");
    let store = open(&dir);
    assert!(
        store.events().unwrap().is_empty(),
        "premise: an empty ledger"
    );
    assert_eq!(
        store
            .apply_operation(&at(
                0,
                "c0",
                commitment(
                    "desk:commitment:fund-iv:0",
                    CommitmentStage::Commit,
                    dec!("500")
                )
            ))
            .unwrap(),
        OperationApplied::Posted { postings: 2 }
    );
    assert!(matches!(
        store
            .apply_operation(&at(
                1,
                "c1",
                commitment(
                    "desk:commitment:fund-iv:1",
                    CommitmentStage::Draw,
                    dec!("200")
                )
            ))
            .unwrap(),
        OperationApplied::Posted { .. }
    ));

    let undrawn = Account::Commitment {
        commitment: "fund-iv".to_string(),
    };
    let owed = Account::Obligation {
        counterparty: "fund-iv-gp".to_string(),
    };
    let read_back = |account: &Account| {
        store
            .events()
            .unwrap()
            .iter()
            .flat_map(|event| event.postings().to_vec())
            .filter(|posting| &posting.account == account && posting.unit == "USD")
            .fold(Decimal::ZERO, |sum, posting| match posting.direction {
                Direction::Debit => sum + posting.amount,
                Direction::Credit => sum - posting.amount,
            })
    };
    // Committed 500, drew 200: 300 still undrawn and still owed.
    assert_eq!(read_back(&undrawn), dec!("300"));
    assert_eq!(read_back(&owed), dec!("-300"));
    // The stored balances agree with the events they were folded from.
    assert_eq!(store.balance(&undrawn, "USD").unwrap(), dec!("300"));
    assert_eq!(store.balance(&owed, "USD").unwrap(), dec!("-300"));
    // The draw paid the counterparty from the book.
    assert_eq!(store.balance(&trading(), "USD").unwrap(), dec!("-200"));
    let trial = store.trial_balance().unwrap();
    assert!(trial.values().all(|total| total.is_zero()), "{trial:?}");
}

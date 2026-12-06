//! Tests for the fabric journal and its replay: every destination, corridor,
//! wallet and gate decision as a record in the hash-chained log, and the
//! state rebuilt from those records alone.
//!
//! The failure each test prevents is a replay that *reads* as evidence and
//! is not: a rebuilt state that differs from the live one, a tampered record
//! stepped over, a reordered log accepted, a record whose chain verifies and
//! whose outcome lies, or two replays of one log that disagree. Every test
//! asserts its premise first — that the journal really holds the mixture of
//! admissions, vetoes and refusals it claims to — so a test that would pass
//! on an empty log fails on the premise instead.

// The workspace denies `panic_in_result_fn` for production code. In a test the
// assertion is the deliverable, and `?` keeps the fixtures readable.
#![allow(clippy::panic_in_result_fn)]

use qip_capital_fabric::assessment::AssessmentId;
use qip_capital_fabric::corridor::{CorridorCaps, CorridorId, CorridorStage, PermittedHours};
use qip_capital_fabric::custody::{
    Attestation, ClassConstraints, CorridorKind, CustodyClass, CustodyPolicy, EnforcementPoint,
    EnforcementPoints, Identity, TransferAuthority,
};
use qip_capital_fabric::destination::{
    ACTIVATION_DELAY, Approver, Asset, DestinationKey, DestinationStatus, SignatureRecord,
};
use qip_capital_fabric::gate::{
    CorridorFunding, FundingStanding, GateCheck, KillSwitchState, SourceBalances, StatedPurpose,
    TransferHistory, TransferIntent, VelocityState,
};
use qip_capital_fabric::journal::{
    CorridorAction, CorridorStep, DestinationAction, DriftStreak, FabricCommand, FabricJournal,
    FabricOutcome, FabricRecord, FabricState, GateVerdict, Outcome, PRODUCER, WalletCommand,
    WalletOutcome,
};
use qip_capital_fabric::location::{CapitalLocation, Region};
use qip_capital_fabric::replay::{Replayed, chain_hash, replay, replay_from};
use qip_capital_fabric::tolerance::{ToleranceBasis, ToleranceClass, ToleranceSchedule};
use qip_capital_fabric::wallet::{
    self, Divergence, HoldingObservation, LedgerView, Provenance, ReconciliationOutcome, VenueAsset,
};
use qip_contracts::venue::VenueId;
use qip_core::error::Result;
use qip_core::{CorrelationId, Currency, Duration, EventId, Lineage, Timestamp, dec, sha256_hex};
use qip_events::envelope::canonical_json;
use qip_events::log::{GENESIS_HASH, LogRecord, SNAPSHOT_WINDOW};
use qip_events::{Envelope, EventBody, EventLog, Topic};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// --- fixtures ---------------------------------------------------------------

/// Thursday 7 March 2024, 09:00 UTC: when everything was proposed.
fn proposed_at() -> Timestamp {
    Timestamp::from_civil(2024, 3, 7).saturating_add(Duration::from_hours(9))
}

/// When the signatures were recorded: two hours after proposal.
fn signed_at() -> Timestamp {
    proposed_at().saturating_add(Duration::from_hours(2))
}

/// When the gate is asked: the delay has elapsed with an hour to spare.
fn now() -> Timestamp {
    signed_at()
        .saturating_add(ACTIVATION_DELAY)
        .saturating_add(Duration::from_hours(1))
}

fn alice() -> Result<Approver> {
    Approver::new("alice")
}

fn bob() -> Result<Approver> {
    Approver::new("bob")
}

fn carol() -> Result<Approver> {
    Approver::new("carol")
}

fn treasury() -> CapitalLocation {
    CapitalLocation::new(Region::new("namr"), Currency::USD, VenueId::new("TREASURY"))
}

fn destination() -> Result<DestinationKey> {
    DestinationKey::new(Asset::new("USD")?, "BANK-XYZ-ACCT-1")
}

fn signature(at: Timestamp, reference: &str) -> Result<SignatureRecord> {
    SignatureRecord::new(carol()?, at, reference)
}

fn caps() -> Result<CorridorCaps> {
    CorridorCaps::new(
        dec!("1000"),
        dec!("3000"),
        dec!("10000"),
        dec!("50000"),
        Duration::from_mins(15),
        PermittedHours::ALL_DAY,
    )
}

fn corridor_id() -> Result<CorridorId> {
    CorridorId::new("treasury-to-xyz")
}

fn correlation() -> CorrelationId {
    CorrelationId::from_string("COR0000000000000000FABRIC1")
}

fn step(id: &CorridorId, step: CorridorStep) -> FabricCommand {
    FabricCommand::Corridor(CorridorAction::Step {
        id: id.clone(),
        step,
    })
}

/// §37.4's closing rule satisfied: three points, three distinct identities,
/// none of them the identity that trades. The gate's check 1 refuses an
/// assessment whose authority fails either half, so every journalled gate
/// command needs one that holds or the mixed sequence would be all vetoes.
///
/// Two of the three references are values the gate checks rather than filing
/// notes (ADR 0051), so the authority is a function of the assessment: the
/// transfer gate's reference is the `AssessmentId` of this corridor, this
/// intent and this instant, and the custody policy's is the fingerprint of
/// the table the command carries. A fixed authority would veto every gate
/// command in the mixed sequence on check 1, and the sequence exists to
/// exercise the later checks.
fn authority(corridor: &CorridorId, at: Timestamp) -> Result<TransferAuthority> {
    let mut points = EnforcementPoints::new();
    for (point, identity, reference) in [
        (
            EnforcementPoint::TransferGate,
            "gate-svc",
            AssessmentId::of(corridor, &treasury(), &destination()?, dec!("500"), at).to_string(),
        ),
        (
            EnforcementPoint::CustodyPolicy,
            "custody-policy-svc",
            CustodyPolicy::blueprint().fingerprint().to_string(),
        ),
        (
            EnforcementPoint::VenueAllowlist,
            "venue-ops-oob",
            format!("{}-record-1", EnforcementPoint::VenueAllowlist.as_str()),
        ),
    ] {
        points.attest(Attestation::new(
            point,
            Identity::new(identity)?,
            reference,
            signed_at(),
        )?)?;
    }
    Ok(TransferAuthority::new(
        points,
        Identity::new("trading-svc")?,
    ))
}

/// The Intelligence layer's ruling as every journalled gate command carries
/// it: permitted, at a ceiling above the fixture's amount. The gate's check 1
/// refuses a suspended corridor and check 2 a narrowed one, so a journalled
/// command needs a ruling that admits the amount or the mixed sequence would
/// be all vetoes.
fn funding() -> Result<CorridorFunding> {
    CorridorFunding::new(
        FundingStanding::Permitted,
        dec!("900"),
        "every strategy this corridor funds has reached scaled; the weakest, alpha-1, is at scaled",
    )
}

fn gate(
    kill_switch: KillSwitchState,
    corridor: CorridorId,
    at: Timestamp,
) -> Result<FabricCommand> {
    // `GateCommand` has no constructor and no public field (R12-RISK-1043):
    // a test builds one the way an operator's declaration does, by decoding.
    Ok(FabricCommand::from_declaration(serde_json::json!({
        "subject": "gate",
        "intent": TransferIntent::new(
            treasury(),
            destination()?,
            dec!("500"),
            StatedPurpose::new(dec!("1000"), dec!("500"))?,
        )?,
        "corridor": corridor,
        "custody": CustodyPolicy::blueprint(),
        "authority": authority(&corridor, at)?,
        "funding": funding()?,
        "history": TransferHistory::empty(),
        "balances": SourceBalances::new(dec!("10000"), dec!("1000"), dec!("1000"), dec!("1000"))?,
        "velocity": VelocityState::CLEAR,
        "kill_switch": kill_switch,
        "now": at,
    }))?)
}

/// A gate command with one field replaced, decoded again: the only edit a
/// test has, because the type seals its fields.
fn restate(command: &FabricCommand, field: &str, value: impl Serialize) -> Result<FabricCommand> {
    let mut json = serde_json::to_value(command)?;
    json[field] = serde_json::to_value(value)?;
    Ok(FabricCommand::from_declaration(json)?)
}

/// The mixed sequence every test replays: an allowlist walked to signed, a
/// corridor walked to active with one refused edge on the way, a second
/// corridor left proposed, a wallet with one reconciled and one halted
/// venue-asset, a gate admission, a gate veto, an assessment against a
/// corridor the log never proposed, a suspension, and a veto caused by it.
fn mixed_sequence() -> Result<Vec<FabricCommand>> {
    let key = destination()?;
    let id = corridor_id()?;
    let other = CorridorId::new("treasury-to-abc")?;
    let ghost = CorridorId::new("never-proposed")?;
    let usd = wallet::Asset::new("USD")?;
    let jpy = wallet::Asset::new("JPY")?;
    let observed_at = now().saturating_sub(Duration::from_secs(30));
    Ok(vec![
        FabricCommand::Destination(DestinationAction::Propose {
            key: key.clone(),
            by: alice()?,
            at: proposed_at(),
        }),
        FabricCommand::Destination(DestinationAction::Verify {
            key: key.clone(),
            by: bob()?,
            at: proposed_at().saturating_add(Duration::from_hours(1)),
        }),
        FabricCommand::Destination(DestinationAction::RecordSignature {
            key: key.clone(),
            signature: signature(signed_at(), "vault/dest/1")?,
        }),
        FabricCommand::Corridor(CorridorAction::Propose {
            id: id.clone(),
            source: treasury(),
            source_class: CustodyClass::FiatAtInstitutionOfRecord,
            kind: CorridorKind::InstitutionApprovalFlow,
            destination: key.clone(),
            caps: caps()?,
            purpose: "fund the XYZ margin account ahead of forecast demand".to_string(),
            by: alice()?,
            at: proposed_at(),
        }),
        // A second corridor, so the rebuilt map has an order to get wrong.
        FabricCommand::Corridor(CorridorAction::Propose {
            id: other.clone(),
            source: treasury(),
            source_class: CustodyClass::FiatAtInstitutionOfRecord,
            kind: CorridorKind::InstitutionApprovalFlow,
            destination: key.clone(),
            caps: caps()?,
            purpose: "a second corridor, never taken past proposal".to_string(),
            by: alice()?,
            at: proposed_at(),
        }),
        step(
            &id,
            CorridorStep::Review {
                by: bob()?,
                at: proposed_at().saturating_add(Duration::from_hours(1)),
            },
        ),
        step(
            &id,
            CorridorStep::RecordSignature {
                signature: signature(signed_at(), "vault/corridor/1")?,
            },
        ),
        step(&id, CorridorStep::BeginDelay { now: signed_at() }),
        // Refused: the delay has not elapsed. Recorded as a refusal.
        step(
            &id,
            CorridorStep::Activate {
                now: signed_at().saturating_add(Duration::from_hours(1)),
            },
        ),
        step(
            &id,
            CorridorStep::Activate {
                now: signed_at().saturating_add(ACTIVATION_DELAY),
            },
        ),
        // Refused: no such corridor.
        step(
            &ghost,
            CorridorStep::Review {
                by: bob()?,
                at: now(),
            },
        ),
        FabricCommand::Wallet(WalletCommand::Assemble {
            observations: vec![
                HoldingObservation::new(
                    VenueId::new("XTKS"),
                    jpy.clone(),
                    dec!("999"),
                    observed_at,
                    Provenance::ReadOnlyApiKey,
                ),
                HoldingObservation::new(
                    VenueId::new("XNYS"),
                    usd.clone(),
                    dec!("10000"),
                    observed_at,
                    Provenance::Statement,
                ),
            ],
            ledger_views: vec![
                LedgerView::new(
                    VenueId::new("XNYS"),
                    usd.clone(),
                    dec!("10000"),
                    dec!("0"),
                    dec!("0"),
                )?,
                LedgerView::new(
                    VenueId::new("XTKS"),
                    jpy.clone(),
                    dec!("1000"),
                    dec!("0"),
                    dec!("0"),
                )?,
            ],
            freshness: Duration::from_mins(5),
            now: now(),
        }),
        FabricCommand::Wallet(WalletCommand::Reconcile {
            tolerances: ToleranceSchedule::new()
                .with_basis(
                    VenueAsset {
                        venue: VenueId::new("XNYS"),
                        asset: usd,
                    },
                    ToleranceBasis::dust_only(ToleranceClass::FiatAtBrokerOrBank, dec!("1"))?,
                )
                .with_basis(
                    VenueAsset {
                        venue: VenueId::new("XTKS"),
                        asset: jpy,
                    },
                    ToleranceBasis::dust_only(ToleranceClass::FiatAtBrokerOrBank, dec!("0.5"))?,
                ),
            at: now(),
        }),
        gate(KillSwitchState::Armed, id.clone(), now())?,
        gate(
            KillSwitchState::Tripped,
            id.clone(),
            now().saturating_add(Duration::from_mins(1)),
        )?,
        // Refused outright: the corridor named was never proposed.
        gate(KillSwitchState::Armed, ghost, now())?,
        step(
            &id,
            CorridorStep::Suspend {
                by: None,
                reason: "reconciliation halted XTKS/JPY".to_string(),
                at: now().saturating_add(Duration::from_mins(2)),
            },
        ),
        gate(
            KillSwitchState::Armed,
            id,
            now().saturating_add(Duration::from_mins(3)),
        )?,
    ])
}

fn journal_of(seed: u64, commands: Vec<FabricCommand>) -> Result<FabricJournal> {
    let mut journal = FabricJournal::new(seed, correlation());
    for command in commands {
        decide_via(&mut journal, command)?;
    }
    Ok(journal)
}

fn decoded(records: &[LogRecord]) -> Result<Vec<FabricRecord>> {
    records
        .iter()
        .map(|record| Ok(qip_capital_fabric::replay::decode_record(record)?.body))
        .collect()
}

/// Recompute the chain from `from` onwards, as a writer with the log's own
/// rule would after altering a record.
fn rechain(records: &mut [LogRecord], from: usize) -> Result<()> {
    let mut previous = match from.checked_sub(1).and_then(|i| records.get(i)) {
        Some(record) => record.record_hash.clone(),
        None => GENESIS_HASH.to_string(),
    };
    for record in records.iter_mut().skip(from) {
        record.previous_hash = previous.clone();
        record.record_hash = chain_hash(record.sequence, &record.previous_hash, &record.event)?;
        previous = record.record_hash.clone();
    }
    Ok(())
}

fn vetoed_by(record: &FabricRecord) -> Option<GateCheck> {
    match &record.outcome {
        FabricOutcome::Gate(Outcome::Applied(GateVerdict::Vetoed(vetoed))) => Some(vetoed.check),
        _ => None,
    }
}

/// The premise every test shares: the sequence really is mixed.
fn assert_mixed(records: &[FabricRecord]) {
    let refused = records.iter().filter(|r| r.outcome.is_refused()).count();
    let admitted = records
        .iter()
        .filter(|r| {
            matches!(
                r.outcome,
                FabricOutcome::Gate(Outcome::Applied(GateVerdict::Admitted(_)))
            )
        })
        .count();
    let vetoed = records.iter().filter(|r| vetoed_by(r).is_some()).count();
    let halted = records
        .iter()
        .filter(|r| match &r.outcome {
            FabricOutcome::Wallet(Outcome::Applied(WalletOutcome::Reconciled { outcomes })) => {
                outcomes.iter().any(ReconciliationOutcome::is_halt)
            }
            _ => false,
        })
        .count();
    assert_eq!(
        records.len(),
        18,
        "the fixture is not the sequence described"
    );
    assert_eq!(
        refused, 3,
        "expected the early activation, the ghost review and the ghost gate"
    );
    assert_eq!(admitted, 1, "expected exactly one admitted assessment");
    assert_eq!(
        vetoed, 2,
        "expected the kill-switch veto and the suspended-corridor veto"
    );
    assert_eq!(halted, 1, "expected one reconciliation with a halt in it");
}

// --- the properties ---------------------------------------------------------

#[test]
fn a_state_rebuilt_from_the_journal_equals_the_live_state_after_a_mixed_sequence() -> Result<()> {
    // The failure this prevents: a journal that records most decisions, or
    // records them with an input missing, so the replay drifts from the
    // process that wrote it. The live state is the one the controls built
    // as they ran; the replayed state is built from the log alone; the two
    // must be equal on every field, including the refusals.
    let journal = journal_of(7, mixed_sequence()?)?;
    let records = decoded(journal.records())?;
    assert_mixed(&records);
    assert_eq!(journal.log().verify_chain(), Ok(()));

    // The live state is what the sequence says it is, before comparing.
    let live = journal.state();
    let id = corridor_id()?;
    let corridor = live.corridor(&id).expect("the corridor was proposed");
    assert_eq!(corridor.stage(), CorridorStage::Suspended);
    assert_eq!(live.corridors().len(), 2);
    assert!(matches!(
        live.destinations().get(&destination()?).map(|r| &r.status),
        Some(DestinationStatus::Signed { .. })
    ));
    assert_eq!(live.reconciliations().len(), 2);
    assert_eq!(
        live.reconciliations()
            .values()
            .filter(|o| o.is_halt())
            .count(),
        1
    );
    assert_eq!(live.assessments().len(), 3);
    assert!(live.wallet().is_some());

    let Replayed {
        state,
        applied,
        passed_over,
        re_anchored,
    } = replay(journal.records())?;
    assert_eq!(applied, records.len());
    assert_eq!(passed_over, 0);
    assert_eq!(
        re_anchored, 0,
        "an unrolled log has no gap to cross, and a replay claiming one crossed a sequence \
         nothing accounts for"
    );
    assert_eq!(&state, live);
    Ok(())
}

#[test]
fn a_tampered_record_is_refused_naming_its_position() -> Result<()> {
    // The failure this prevents: a replay that steps over a record whose
    // content no longer hashes to what the chain committed, and carries on
    // with a state that reads as rebuilt from the log. A hand edit to the
    // JSONL — a corridor's caps raised after the fact — must stop the whole
    // replay and say where.
    let journal = journal_of(7, mixed_sequence()?)?;
    let mut records = journal.records().to_vec();
    assert_mixed(&decoded(&records)?);
    // Premise: untampered, the same records replay.
    assert!(replay(&records).is_ok());

    let position = 8; // one-based: the corridor's begin_delay
    let target = &mut records[position - 1];
    let mut payload = target.event.payload.clone();
    payload["command"]["step"] = serde_json::Value::String("activate".to_string());
    target.event.payload = payload;

    let err = replay(&records).expect_err("a tampered record must refuse the replay");
    let message = err.message();
    assert!(
        message.contains(&format!("position {position} ")),
        "the refusal must name the position: {message}"
    );
    assert!(
        message.contains("has been altered"),
        "the refusal must say the record was altered: {message}"
    );
    Ok(())
}

#[test]
fn a_record_out_of_sequence_is_refused_naming_its_position() -> Result<()> {
    // The failure this prevents: two records swapped — a suspension replayed
    // after the assessment it should have vetoed — and a replay that
    // accepted the reordering because each record still hashed to itself.
    let journal = journal_of(7, mixed_sequence()?)?;
    let mut records = journal.records().to_vec();
    assert_mixed(&decoded(&records)?);
    assert!(replay(&records).is_ok());

    records.swap(2, 3); // positions 3 and 4
    let err = replay(&records).expect_err("a reordered log must refuse the replay");
    let message = err.message();
    assert!(
        message.contains("position 3 carries sequence 4"),
        "the refusal must name the position and the sequence found there: {message}"
    );
    assert!(
        message.contains("does not reorder or skip"),
        "the refusal must say what the replay refuses to do: {message}"
    );
    Ok(())
}

#[test]
fn a_record_whose_recorded_outcome_disagrees_with_the_control_is_refused_even_when_the_chain_verifies()
-> Result<()> {
    // The failure this prevents: a writer other than the control — or the
    // control against a state the log does not hold — records "admitted" on
    // inputs the seven checks veto, and re-chains the log so every hash is
    // valid. A replay that copied outcomes out of records would launder it.
    // This replay re-runs the command and refuses the disagreement.
    let journal = journal_of(7, mixed_sequence()?)?;
    let mut records = journal.records().to_vec();
    let bodies = decoded(&records)?;
    assert_mixed(&bodies);

    let admitted = bodies
        .iter()
        .position(|r| {
            matches!(
                r.outcome,
                FabricOutcome::Gate(Outcome::Applied(GateVerdict::Admitted(_)))
            )
        })
        .expect("an admitted assessment is in the fixture");
    let vetoed = bodies
        .iter()
        .position(|r| vetoed_by(r) == Some(GateCheck::KillSwitch))
        .expect("a kill-switch veto is in the fixture");

    // Lie: give the vetoed assessment the admitted one's outcome, then
    // re-chain so the lie is hash-consistent.
    let admitted_outcome = records[admitted].event.payload["outcome"].clone();
    let target = &mut records[vetoed];
    target.event.payload["outcome"] = admitted_outcome;
    target.event.payload_hash = sha256_hex(canonical_json(&target.event.payload).as_bytes());
    rechain(&mut records, vetoed)?;

    let err = replay(&records).expect_err("a lying record must refuse the replay");
    let message = err.message();
    assert!(
        message.contains(&format!("position {} ", vetoed + 1)),
        "the refusal must name the position: {message}"
    );
    assert!(
        message.contains("records an outcome the control does not produce"),
        "the refusal must be about the outcome, not the chain — the chain was valid: {message}"
    );
    Ok(())
}

#[test]
fn replay_is_deterministic_across_two_runs_and_two_journals() -> Result<()> {
    // The failure this prevents: a rebuilt state whose iteration order
    // depends on insertion history or hashing, so two replays of one log
    // render differently and a diff between them is noise. Every map in the
    // state is a BTreeMap and every id comes from a seeded generator, so
    // two journals of the same commands are byte-identical and two replays
    // of them are equal.
    let first = journal_of(7, mixed_sequence()?)?;
    let second = journal_of(7, mixed_sequence()?)?;
    assert_mixed(&decoded(first.records())?);
    // Premise: there is an order to get wrong.
    assert!(first.state().corridors().len() >= 2);
    assert!(first.state().reconciliations().len() >= 2);

    assert_eq!(first.records(), second.records());
    let hashes: Vec<&str> = first
        .records()
        .iter()
        .map(|r| r.record_hash.as_str())
        .collect();
    let again: Vec<&str> = second
        .records()
        .iter()
        .map(|r| r.record_hash.as_str())
        .collect();
    assert_eq!(hashes, again);

    let one = replay(first.records())?;
    let two = replay(first.records())?;
    let three = replay(second.records())?;
    assert_eq!(one, two);
    assert_eq!(one, three);
    assert_eq!(format!("{:?}", one.state), format!("{:?}", three.state));
    Ok(())
}

#[test]
fn the_journals_chain_rule_agrees_with_the_event_logs_own() -> Result<()> {
    // The failure this prevents: `chain_hash` restates a rule `qip-events`
    // keeps private. If the two drift, a replay would either refuse every
    // honest log or accept a tampered one, and nothing else would notice.
    // Here every record the log wrote is verified by the log itself and
    // recomputed by the replay's rule, and the two must agree on each.
    let journal = journal_of(7, mixed_sequence()?)?;
    let records = journal.records();
    assert!(!records.is_empty());
    assert_eq!(journal.log().verify_chain(), Ok(()));
    for record in records {
        assert_eq!(
            chain_hash(record.sequence, &record.previous_hash, &record.event)?,
            record.record_hash,
            "sequence {} hashes differently under the replay's rule",
            record.sequence
        );
    }
    Ok(())
}

#[test]
fn a_gate_refusal_record_names_the_refusing_check_as_a_delimited_token() -> Result<()> {
    // The failure this prevents: a veto recorded as prose alone, so an
    // operator reading the log knows a transfer was refused and not by which
    // of the seven checks. The check is a field, and it is asserted as a
    // delimited JSON token rather than a substring — `kill_switch` is also a
    // substring of the reason text the veto carries.
    let journal = journal_of(7, mixed_sequence()?)?;
    let bodies = decoded(journal.records())?;
    assert_mixed(&bodies);
    let vetoed = bodies
        .iter()
        .position(|r| vetoed_by(r) == Some(GateCheck::KillSwitch))
        .expect("a kill-switch veto is in the fixture");
    let admitted = bodies
        .iter()
        .position(|r| {
            matches!(
                r.outcome,
                FabricOutcome::Gate(Outcome::Applied(GateVerdict::Admitted(_)))
            )
        })
        .expect("an admitted assessment is in the fixture");

    let veto_json = canonical_json(&journal.records()[vetoed].event.payload);
    assert!(
        veto_json.contains(r#""check":"kill_switch""#),
        "the veto record must carry the check as a field: {veto_json}"
    );
    let admitted_json = canonical_json(&journal.records()[admitted].event.payload);
    assert!(
        !admitted_json.contains(r#""check":"#),
        "an admission names no refusing check: {admitted_json}"
    );
    assert!(
        admitted_json.contains(r#""checks_passed":["corridor_authority","#),
        "an admission lists the checks that passed: {admitted_json}"
    );
    Ok(())
}

#[test]
fn a_gate_command_whose_enforcement_points_are_not_independent_is_journalled_as_a_veto_and_replays_as_one()
-> Result<()> {
    // §37.4's closing rule is checked by the gate, which means it is checked
    // again by the replay — the recorded outcome is recomputed, not copied.
    // The failure this prevents is the one the module's own doc names: a
    // `TransferAuthority` arrives deserialised from the log, so a rule
    // enforced only where the attestations are assembled would be a rule no
    // replay ever applies, and a record claiming an admission on two points
    // under one identity would be laundered by a chain that verifies.
    let mut commands = mixed_sequence()?;
    // Premise: the sequence as written admits exactly one assessment and
    // vetoes another on the kill switch, which is check 7. Without this the
    // collapse below could be applied to a log that admits nothing, and the
    // test would pass on a fixture that was already all vetoes.
    let clean = journal_of(11, commands.clone())?;
    let clean_bodies = decoded(clean.records())?;
    assert_mixed(&clean_bodies);
    assert_eq!(
        clean_bodies
            .iter()
            .filter(|record| vetoed_by(record) == Some(GateCheck::KillSwitch))
            .count(),
        1,
        "premise: one assessment reaches check 7 with three independent points"
    );

    // Collapse the custody policy onto the gate's identity in every gate
    // command: two points under one identity are one point.
    let mut collapsed = 0usize;
    for command in &mut commands {
        if matches!(command, FabricCommand::Gate(_)) {
            let mut points = EnforcementPoints::new();
            for (point, identity) in [
                (EnforcementPoint::TransferGate, "gate-svc"),
                (EnforcementPoint::CustodyPolicy, "gate-svc"),
                (EnforcementPoint::VenueAllowlist, "venue-ops-oob"),
            ] {
                points.attest(Attestation::new(
                    point,
                    Identity::new(identity)?,
                    format!("{}-record-1", point.as_str()),
                    signed_at(),
                )?)?;
            }
            *command = restate(
                command,
                "authority",
                TransferAuthority::new(points, Identity::new("trading-svc")?),
            )?;
            collapsed += 1;
        }
    }
    assert_eq!(
        collapsed, 4,
        "the fixture holds four gate commands: one admitted, two vetoed, one against a \
         corridor the log never proposed"
    );

    let journal = journal_of(11, commands)?;
    let bodies = decoded(journal.records())?;
    // Nothing is admitted any more, and the check that refuses is check 1 —
    // not check 7, which the kill-switch assessment used to reach. A veto is a
    // veto, so an authority that does not hold stops the assessment before the
    // caps, the balance or the switch are ever consulted.
    assert!(
        !bodies.iter().any(|record| matches!(
            record.outcome,
            FabricOutcome::Gate(Outcome::Applied(GateVerdict::Admitted(_)))
        )),
        "an assessment was admitted on two enforcement points under one identity"
    );
    assert_eq!(
        bodies
            .iter()
            .filter(|record| vetoed_by(record) == Some(GateCheck::CorridorAuthority))
            .count(),
        3,
        "expected the suspended corridor and both previously-later verdicts to refuse on \
         corridor authority"
    );
    assert_eq!(
        bodies
            .iter()
            .filter(|record| vetoed_by(record) == Some(GateCheck::KillSwitch))
            .count(),
        0,
        "check 7 must not be reached once check 1 refuses"
    );

    // The record says so as a delimited JSON token, and the replay recomputes
    // the same verdict from the log alone.
    let vetoed = bodies
        .iter()
        .position(|record| match &record.outcome {
            FabricOutcome::Gate(Outcome::Applied(GateVerdict::Vetoed(vetoed))) => {
                vetoed.reason.contains("(shared_identity)")
            }
            _ => false,
        })
        .expect("a shared-identity veto is in the collapsed fixture");
    let veto_json = canonical_json(&journal.records()[vetoed].event.payload);
    assert!(
        veto_json.contains(r#""check":"corridor_authority""#),
        "the veto record must carry the check as a field: {veto_json}"
    );
    let replayed = replay(journal.records())?;
    assert_eq!(replayed.state, *journal.state());
    Ok(())
}

/// A foreign event, for a log the fabric shares with other writers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Note {
    text: String,
}

impl EventBody for Note {
    const TOPIC: Topic = Topic::SystemAlert;
    const SCHEMA_VERSION: u32 = 1;
}

fn foreign_event(at: Timestamp, producer: &str) -> Result<qip_events::AnyEvent> {
    Envelope::new(
        EventId::from_string("EVT0000000000000000FOREIGN"),
        at,
        at,
        Lineage::root(correlation(), producer),
        Note {
            text: "another topic's business".to_string(),
        },
    )
    .erase()
}

#[test]
fn a_journal_resumed_from_a_shared_log_rebuilds_its_state_and_chain_verifies_foreign_records()
-> Result<()> {
    // The failure this prevents: a composition root hands the fabric the
    // platform's one log, which already carries other topics, and the fabric
    // either refuses the log for holding records that are not its own or
    // ignores them so completely that a tampered foreign record breaks no
    // chain. Foreign records are passed over and still verified.
    let mut log = EventLog::in_memory();
    log.append(&foreign_event(proposed_at(), "somebody-else")?)?;
    let mut journal = FabricJournal::resume(log, 7, correlation())?;
    for command in mixed_sequence()? {
        decide_via(&mut journal, command)?;
    }
    let bodies: Result<Vec<FabricRecord>> = journal
        .records()
        .iter()
        .skip(1)
        .map(|record| Ok(qip_capital_fabric::replay::decode_record(record)?.body))
        .collect();
    assert_mixed(&bodies?);

    let replayed = replay(journal.records())?;
    assert_eq!(replayed.passed_over, 1);
    assert_eq!(replayed.applied, 18);
    assert_eq!(&replayed.state, journal.state());

    // Resuming the very log rebuilds the same state and keeps writing.
    let live = journal.state().clone();
    let mut resumed = FabricJournal::resume(journal.into_log(), 7, correlation())?;
    assert_eq!(resumed.state(), &live);
    let record = decide_via(
        &mut resumed,
        step(
            &corridor_id()?,
            CorridorStep::Revoke {
                by: alice()?,
                reason: "closing the corridor".to_string(),
                at: now().saturating_add(Duration::from_hours(1)),
            },
        ),
    )?;
    assert!(matches!(
        record.outcome,
        FabricOutcome::Corridor(Outcome::Applied(ref standing))
            if standing.stage == CorridorStage::Revoked
    ));
    assert_eq!(resumed.log().verify_chain(), Ok(()));

    // A tampered foreign record breaks the chain for everything after it.
    let mut records = resumed.records().to_vec();
    records[0].event.payload["text"] = serde_json::Value::String("edited".to_string());
    let err = replay(&records).expect_err("a tampered foreign record must refuse the replay");
    assert!(
        err.message().contains("position 1 "),
        "the refusal must name the foreign record's position: {}",
        err.message()
    );
    Ok(())
}

#[test]
fn a_fabric_record_that_cannot_be_decoded_is_refused_rather_than_passed_over() -> Result<()> {
    // The failure this prevents: a record on the fabric's topic, from the
    // fabric's producer, whose payload is not a fabric record — a schema the
    // build does not know, or a corruption the chain still commits to —
    // treated as foreign and stepped over. It is the fabric's own record and
    // the fabric cannot read it, which is a refusal, not a pass.
    let mut log = EventLog::in_memory();
    let mut event = foreign_event(proposed_at(), PRODUCER)?;
    event.topic = FabricRecord::TOPIC;
    // Stamped with the fabric's current schema version as well as its topic,
    // so the only thing wrong with this record is its payload. `Note` declares
    // version 1, and leaving that would have the replay refuse this record as
    // one from another schema version — a true refusal, and not the one this
    // test is about.
    event.schema_version = FabricRecord::SCHEMA_VERSION;
    log.append(&event)?;
    // Premise: the record is on the fabric topic under the fabric producer, at
    // a version this build reads.
    let record = &log.records()[0];
    assert_eq!(record.event.topic, FabricRecord::TOPIC);
    assert_eq!(record.event.lineage.producer, PRODUCER);
    assert_eq!(record.event.schema_version, FabricRecord::SCHEMA_VERSION);
    assert_eq!(log.verify_chain(), Ok(()));

    let err = replay(log.records()).expect_err("an undecodable fabric record must refuse");
    let message = err.message();
    assert!(
        message.contains("position 1 ") && message.contains("cannot be decoded"),
        "the refusal must name the position and the reason: {message}"
    );
    assert!(
        FabricJournal::resume(log, 7, correlation()).is_err(),
        "a journal must not resume a log it cannot replay"
    );
    Ok(())
}

#[test]
fn a_fabric_record_written_under_the_old_schema_is_refused_by_name() -> Result<()> {
    // The failure this prevents: a version 1 fabric record — written before a
    // `GateCommand` carried the Intelligence layer's funding ruling — read as
    // though the corridor had been ruled on. `FabricRecord::SCHEMA_VERSION`
    // went 1 → 2 for exactly that reason, 2 → 3 when ADR 0051 bound the
    // transfer-gate and custody-policy attestations to what they agreed to,
    // and 3 → 4 when §38.3's tolerance stopped being a constant per asset.
    // `AnyEvent::decode` guards only against a version *newer* than the
    // build's, so nothing in the version machinery refused an older record.
    // What refused a version 1 record was serde: the two assertions below hold
    // the two halves apart, because the second is the one that is refusing
    // today and the first is the one that says why. A version 2 record has no
    // serde half at all —
    // `a_version_two_record_is_refused_by_version_rather_than_re_judged`
    // covers it.
    let journal = journal_of(11, mixed_sequence()?)?;
    let mut records = journal.records().to_vec();
    // Premise: the log replays clean before this test alters one record, so
    // the refusal below is caused by the alteration and not by the fixture.
    assert_eq!(replay(&records)?.applied, 18);

    let index = records
        .iter()
        .position(|record| record.event.payload["command"]["subject"] == "gate")
        .expect("the mixed sequence journals gate assessments");
    let record = &mut records[index];
    // Premise: as written this is a record of this build's version and it
    // carries the field version 1 did not have.
    assert_eq!(record.event.schema_version, FabricRecord::SCHEMA_VERSION);
    assert!(
        record.event.payload["command"]["funding"].is_object(),
        "premise: a gate record of this build's version carries the funding ruling"
    );

    // A record as a version 1 writer would have produced it: no `funding`, the
    // version it was written under, and a payload hash over its own bytes —
    // not a tampered version 2 record, which the chain would catch for a
    // different reason and prove nothing about the schema.
    record.event.schema_version = 1;
    record.event.payload["command"]
        .as_object_mut()
        .expect("a gate command serialises as an object")
        .remove("funding");
    record.event.payload_hash = sha256_hex(canonical_json(&record.event.payload).as_bytes());
    rechain(&mut records, index)?;

    // Half one: what refuses this today, if the explicit check were absent.
    // `GateCommand::funding` has no `#[serde(default)]` and `CorridorFunding`
    // derives no `Default`, so serde cannot build the command with the field
    // missing. Adding either would turn this `Err` into an `Ok` — and, without
    // the schema check below, would silently re-admit every version 1 record
    // as an assessment made against a funding ruling that never existed. If
    // this assertion ever fails, the schema check below is the only thing
    // still refusing, and it is refusing for the stated reason.
    assert!(
        qip_capital_fabric::replay::decode_record(&records[index]).is_err(),
        "serde must not build a gate command with no funding ruling"
    );

    // Half two: the refusal is the replay's own and names the version.
    let err = replay(&records).expect_err("a record from another schema version must refuse");
    let message = err.message();
    assert!(
        message.contains(&format!("position {} ", index + 1)),
        "the refusal must name the record's position: {message}"
    );
    assert!(
        message.contains("schema version 1")
            && message.contains(&format!("reads version {}", FabricRecord::SCHEMA_VERSION)),
        "the refusal must name the version written and the version read, so the reason is in \
         the error rather than in a serde message about a missing field: {message}"
    );
    assert!(
        !message.contains("cannot be decoded"),
        "the version must be refused before the payload is decoded, or the reason an operator \
         sees is 'missing field funding' — which reads as a corruption rather than as a record \
         from a schema this build does not read: {message}"
    );
    Ok(())
}

/// The failure this prevents: a version 2 record re-judged under this build's
/// controls and refused *as a veto*, so the log reads as a movement the gate
/// declined rather than as a record this build cannot judge.
///
/// Version 2 is a different case from version 1 and the difference is the
/// point of this test. A version 1 record is refused by serde whatever else
/// happens — `GateCommand::funding` has no `#[serde(default)]` — so the
/// explicit check merely improves the message. A version 2 record decodes
/// perfectly: every field is present and every type still matches. What
/// changed with ADR 0051 is the *meaning* of two attestation references, which
/// version 2 filled with filing notes because nothing read them. Re-running
/// check 1 over one produces `gate_attestation_names_another_assessment` — a
/// finding about an attestor who agreed to the wrong thing, which is not what
/// happened. The explicit version check is the only thing standing between
/// those two readings, and the first assertion below is what proves it is
/// carrying the weight alone.
#[test]
fn a_reconciliation_recorded_under_the_old_tolerance_rule_is_refused_by_version_rather_than_re_judged()
-> Result<()> {
    // The failure this prevents: a wallet reconciliation written when the
    // tolerance was one constant per asset, replayed under §38.3's formula and
    // re-judged against a different number. The two rules can disagree about
    // the same delta in both directions — a formula's accrual can spare a
    // delta the constant halted, and a per-venue-asset floor can halt one the
    // per-asset constant spared — so a replay that recomputed the outcome
    // would either erase a recorded halt or manufacture one, and the hash
    // chain would verify either way, because the chain proves the record has
    // not changed and not that the rule that produced it still holds.
    //
    // Version 4 is the same shape of case as version 2, and not the same as
    // version 1: the record below decodes perfectly under this build. Nothing
    // but the explicit version check stands between it and being re-judged,
    // and the first assertion is what proves the check is carrying the weight
    // alone.
    let journal = journal_of(11, mixed_sequence()?)?;
    let mut records = journal.records().to_vec();
    // Premise: the log replays clean before this test alters one record.
    assert_eq!(replay(&records)?.applied, 18);

    let index = records
        .iter()
        .position(|record| {
            record.event.payload["command"]["subject"] == "wallet"
                && record.event.payload["command"]["command"] == "reconcile"
        })
        .expect("the mixed sequence journals a wallet reconciliation");
    // Premise: as written this is a record of this build's version, and it
    // carries the schedule rather than a bare per-asset constant.
    assert_eq!(
        records[index].event.schema_version,
        FabricRecord::SCHEMA_VERSION
    );
    assert!(
        records[index].event.payload["command"]["tolerances"].is_array(),
        "premise: this build records a tolerance schedule as a sequence of venue-asset entries"
    );

    records[index].event.schema_version = 3;
    rechain(&mut records, index)?;

    // Half one: the record still decodes, so the version check is the only
    // refusal between it and being re-judged.
    assert!(
        qip_capital_fabric::replay::decode_record(&records[index]).is_ok(),
        "premise: the payload is untouched and still decodes"
    );

    // Half two: the replay refuses it, naming the position and both versions
    // as delimited tokens rather than as a substring of a longer number.
    let err = replay(&records).expect_err("a record from another schema version was applied");
    let message = err.message();
    assert!(
        message.contains(&format!("position {} ", index + 1)),
        "the refusal must name the position: {message}"
    );
    // Delimited tokens on both halves. `contains("version 3")` would be true
    // of "version 34" and of a message that named only the build's version if
    // that ever became 3 again; the phrases either side of the numbers are
    // what make each one unambiguous.
    assert!(
        message.contains("schema version 3")
            && message.contains(&format!("reads version {}", FabricRecord::SCHEMA_VERSION)),
        "the refusal must name the version written and the version read: {message}"
    );
    assert!(
        !message.contains("cannot be decoded"),
        "the version must be refused before the payload is decoded, or the reason an operator \
         sees describes a corruption that is not there: {message}"
    );
    Ok(())
}

#[test]
fn a_version_two_record_is_refused_by_version_rather_than_re_judged() -> Result<()> {
    let journal = journal_of(11, mixed_sequence()?)?;
    let mut records = journal.records().to_vec();
    // Premise: the log replays clean before this test alters one record.
    assert_eq!(replay(&records)?.applied, 18);

    let index = records
        .iter()
        .position(|record| record.event.payload["command"]["subject"] == "gate")
        .expect("the mixed sequence journals gate assessments");
    // Premise: as written this is a record of this build's version.
    assert_eq!(
        records[index].event.schema_version,
        FabricRecord::SCHEMA_VERSION
    );

    // A record as a version 2 writer left it. Only the version is restated;
    // the payload is untouched, because a version 2 gate command and this
    // build's have the same fields and that is exactly why serde cannot tell
    // them apart.
    records[index].event.schema_version = 2;
    rechain(&mut records, index)?;

    // Half one: nothing but the explicit check refuses this. The record
    // decodes, so a build without the version check would run the control over
    // it and file whatever verdict came out.
    assert!(
        qip_capital_fabric::replay::decode_record(&records[index]).is_ok(),
        "premise: a version 2 record still decodes, so the version check is the only refusal \
         between it and being re-judged"
    );

    let err = replay(&records).expect_err("a version 2 record must be refused");
    let message = err.message();
    assert!(
        message.contains(&format!("position {} ", index + 1)),
        "the refusal must name the record's position: {message}"
    );
    assert!(
        message.contains("schema version 2")
            && message.contains(&format!("reads version {}", FabricRecord::SCHEMA_VERSION)),
        "the refusal must name the version written and the version read: {message}"
    );
    assert!(
        !message.contains("cannot be decoded"),
        "the version must be refused before the payload is decoded, or the reason an operator \
         sees describes a corruption that is not there: {message}"
    );
    // And it must not read as a verdict about the movement. A refusal naming a
    // gate check would send an operator to ask an attestor why it disagreed,
    // when the answer is that this build does not read the record at all.
    assert!(
        !message.contains(GateCheck::CorridorAuthority.as_str()),
        "the refusal must be about the record's schema and not about a check the control \
         re-ran over it: {message}"
    );
    Ok(())
}

#[test]
fn the_journal_adopts_a_decision_only_after_the_log_has_it() -> Result<()> {
    // The failure this prevents: state first, record second, so a log that
    // refuses the append — full, here, of records that may not be evicted —
    // leaves the platform holding a decision the log does not. The journal
    // must refuse the command and leave the state exactly where it was.
    let log = EventLog::in_memory().with_capacity(1)?;
    let mut journal = FabricJournal::resume(log, 7, correlation())?;
    let mut commands = mixed_sequence()?.into_iter();
    let first = commands.next().expect("the fixture has a first command");
    let second = commands.next().expect("the fixture has a second command");
    decide_via(&mut journal, first)?;
    let before = journal.state().clone();
    // Premise: the first record is in, and it is audit-class, so the second
    // append has nothing to evict.
    assert_eq!(journal.records().len(), 1);
    assert!(FabricRecord::TOPIC.requires_permanent_retention());

    let err = decide_via(&mut journal, second).expect_err("a full log must refuse the decision");
    assert!(
        err.message().contains("will not discard an audit record"),
        "the refusal is the log's own: {}",
        err.message()
    );
    assert_eq!(journal.state(), &before);
    assert_eq!(journal.records().len(), 1);
    Ok(())
}

#[test]
fn a_gate_command_whose_custody_table_contradicts_the_blueprint_is_journalled_as_a_veto_and_replays_as_one()
-> Result<()> {
    // §37.4's table reaches the gate inside the `GateCommand`, which means it
    // reaches the gate deserialised on every replay — and `serde` calls no
    // constructor, so `CustodyPolicy::from_constraints`'s refusal of a
    // contradictory table was, until the gate re-ran `conforms`, a rule no
    // replay ever applied. That is worse than an unchecked input: the replay
    // recomputes each outcome and compares, so a record admitting a transfer
    // against a table saying collateral may move would have been *confirmed*
    // by a chain that verifies. The custody policy has to be enforced by the
    // control the replay re-runs, or it is only a policy record.
    let mut commands = mixed_sequence()?;
    // Premise: as written the sequence admits exactly one assessment. Without
    // this the tampering below could be applied to a log that admits nothing.
    let clean = journal_of(23, commands.clone())?;
    assert_mixed(&decoded(clean.records())?);

    // The table only serde can build: collateral marked transferable, with a
    // corridor listed, which `from_constraints` refuses outright.
    let blueprint = CustodyPolicy::blueprint();
    let mut rows: BTreeMap<CustodyClass, ClassConstraints> = CustodyClass::ALL
        .into_iter()
        .filter_map(|class| blueprint.constraints(class).map(|row| (class, row.clone())))
        .collect();
    let collateral = rows
        .get_mut(&CustodyClass::CollateralAndMargin)
        .expect("the blueprint table has a collateral row");
    collateral.may_be_transfer_source = true;
    collateral
        .permitted_corridors
        .insert(CorridorKind::InstitutionApprovalFlow);
    assert!(
        CustodyPolicy::from_constraints(rows.clone()).is_err(),
        "premise: no constructor in this crate builds this table"
    );
    let mut object = serde_json::Map::new();
    object.insert("classes".to_string(), serde_json::to_value(&rows)?);
    let tampered: CustodyPolicy = serde_json::from_value(serde_json::Value::Object(object))?;
    // Premise: the fiat row the fixture's corridor uses is untouched, so the
    // veto below is the table being refused as a whole and not this corridor's
    // own question being answered differently.
    assert!(
        tampered
            .permits(
                CustodyClass::FiatAtInstitutionOfRecord,
                CorridorKind::InstitutionApprovalFlow
            )
            .is_ok(),
        "premise: the fiat row still permits the fixture's corridor"
    );

    let mut swapped = 0usize;
    for command in &mut commands {
        if matches!(command, FabricCommand::Gate(_)) {
            *command = restate(command, "custody", tampered.clone())?;
            swapped += 1;
        }
    }
    assert_eq!(
        swapped, 4,
        "the fixture holds four gate commands: one admitted, two vetoed, one against a \
         corridor the log never proposed"
    );

    let journal = journal_of(23, commands)?;
    let bodies = decoded(journal.records())?;
    assert!(
        !bodies.iter().any(|record| matches!(
            record.outcome,
            FabricOutcome::Gate(Outcome::Applied(GateVerdict::Admitted(_)))
        )),
        "an assessment was admitted against a table §37.4 forbids"
    );
    assert_eq!(
        bodies
            .iter()
            .filter(|record| vetoed_by(record) == Some(GateCheck::CorridorAuthority))
            .count(),
        3,
        "every assessment against a proposed corridor must refuse on check 1"
    );
    let vetoed = bodies
        .iter()
        .find_map(|record| match &record.outcome {
            FabricOutcome::Gate(Outcome::Applied(GateVerdict::Vetoed(vetoed)))
                if vetoed.reason.contains("(policy_contradicts_blueprint)") =>
            {
                Some(vetoed.clone())
            }
            _ => None,
        })
        .expect("a table-contradiction veto is in the tampered fixture");
    assert!(vetoed.alert, "check 1 pairs its veto with an alert");

    // The log keeps the table exactly as it was asked about — the record is
    // what was submitted, not what the control wished had been — and the
    // replay reaches the same verdict from the log alone.
    let commanded = bodies.iter().find_map(|record| match &record.command {
        FabricCommand::Gate(gate) => Some(gate.custody().clone()),
        _ => None,
    });
    assert_eq!(
        commanded.as_ref(),
        Some(&tampered),
        "the record must carry the table that was assessed, unrepaired"
    );
    let replayed = replay(journal.records())?;
    assert_eq!(replayed.state, *journal.state());
    Ok(())
}

// --- §38.3 persistent drift --------------------------------------------------

/// The venue-asset every drift test below reconciles.
fn drifting_key() -> Result<VenueAsset> {
    Ok(VenueAsset {
        venue: VenueId::new("XNYS"),
        asset: wallet::Asset::new("USD")?,
    })
}

/// A state holding a wallet in which XNYS/USD is observed at `observed`
/// against a ledger balance of 10,000, with a dust floor of 100 and no
/// accrual, assembled at [`now`].
fn observe_into(state: &mut FabricState, observed: qip_core::Decimal) -> Result<()> {
    let usd = wallet::Asset::new("USD")?;
    let assembled = state.apply_wallet(WalletCommand::Assemble {
        observations: vec![HoldingObservation::new(
            VenueId::new("XNYS"),
            usd.clone(),
            observed,
            now(),
            Provenance::Statement,
        )],
        ledger_views: vec![LedgerView::new(
            VenueId::new("XNYS"),
            usd,
            dec!("10000"),
            dec!("0"),
            dec!("0"),
        )?],
        freshness: Duration::from_mins(5),
        now: now(),
    });
    assert!(
        !assembled.outcome.is_refused(),
        "premise: the wallet assembles: {assembled:?}"
    );
    Ok(())
}

fn state_observing(observed: qip_core::Decimal) -> Result<(FabricState, ToleranceSchedule)> {
    let mut state = FabricState::new();
    observe_into(&mut state, observed)?;
    let schedule = ToleranceSchedule::new().with_basis(
        drifting_key()?,
        ToleranceBasis::dust_only(ToleranceClass::FiatAtBrokerOrBank, dec!("100"))?,
    );
    Ok((state, schedule))
}

fn reconcile_at(state: &mut FabricState, schedule: &ToleranceSchedule, at: Timestamp) {
    let record = state.apply_wallet(WalletCommand::Reconcile {
        tolerances: schedule.clone(),
        at,
    });
    assert!(
        !record.outcome.is_refused(),
        "premise: the reconciliation applies: {record:?}"
    );
}

#[test]
fn a_delta_that_keeps_leaning_the_same_way_inside_tolerance_opens_a_ticket() -> Result<()> {
    // §38.3: "A persistent non-zero delta inside tolerance is a modelling
    // defect and opens a ticket." The failure this prevents is the one a
    // tolerance introduces: a real divergence absorbed pass after pass, each
    // outcome benign on its own, with nothing in the record that grows. A
    // wider tolerance would then make the book look cleaner, which is exactly
    // backwards — it removes the disagreement rather than resolving it.
    let (mut state, schedule) = state_observing(dec!("10050"))?;
    // Premise: 50 on a floor of 100 is inside tolerance, so no pass here halts
    // and the streak is the only thing that can register the divergence.
    for pass in 1..=DriftStreak::TICKET_AFTER_PASSES {
        reconcile_at(
            &mut state,
            &schedule,
            now().saturating_add(Duration::from_secs(i64::from(pass))),
        );
        let outcome = state
            .reconciliations()
            .get(&drifting_key()?)
            .ok_or_else(|| qip_core::error::Error::schema("no outcome for XNYS/USD"))?;
        assert!(!outcome.is_halt(), "pass {pass} halted: {outcome:?}");
        assert!(
            outcome.is_break(),
            "pass {pass} recorded no break: {outcome:?}"
        );

        let streak = state
            .drift()
            .get(&drifting_key()?)
            .ok_or_else(|| qip_core::error::Error::schema("no drift streak for XNYS/USD"))?;
        assert_eq!(streak.direction, Divergence::Surplus);
        assert_eq!(streak.passes, pass);
        assert_eq!(streak.latest_delta, dec!("50"));
        assert_eq!(streak.since, now().saturating_add(Duration::from_secs(1)));
        // The ticket opens on the last pass of the loop and not before: a
        // threshold that fired on the first pass would fire on a book that
        // settles between cycles, and one that never fired would be the
        // control that cannot fire.
        assert_eq!(
            streak.opens_a_ticket(),
            pass == DriftStreak::TICKET_AFTER_PASSES,
            "pass {pass} of {}: ticket state is wrong",
            DriftStreak::TICKET_AFTER_PASSES
        );
    }
    let tickets = state.drift_tickets();
    assert_eq!(tickets.len(), 1);
    assert!(tickets.contains_key(&drifting_key()?));
    Ok(())
}

#[test]
fn a_divergence_that_changes_direction_restarts_the_streak_rather_than_extending_it() -> Result<()>
{
    // A book that alternates surplus and shortfall is noise, not a model that
    // is wrong in one direction. Counting it as persistence would open a
    // ticket on exactly the case §38.3 does not mean, and an operator who
    // learned that the ticket fires on noise stops reading it.
    let (mut state, schedule) = state_observing(dec!("10050"))?;
    reconcile_at(&mut state, &schedule, now());
    reconcile_at(&mut state, &schedule, now());
    let before = *state
        .drift()
        .get(&drifting_key()?)
        .ok_or_else(|| qip_core::error::Error::schema("no drift streak after two passes"))?;
    // Premise: two same-direction passes really did accumulate.
    assert_eq!(before.passes, 2);
    assert_eq!(before.direction, Divergence::Surplus);

    // The *same* state re-assembled from an observation the other way, so the
    // streak the third pass meets is the two-pass surplus streak above. A
    // fresh state here would have asserted nothing: it would pass whether the
    // direction reset or the counter simply started at one, which is the
    // reading this test exists to rule out.
    observe_into(&mut state, dec!("9950"))?;
    reconcile_at(&mut state, &schedule, now());
    let after = *state
        .drift()
        .get(&drifting_key()?)
        .ok_or_else(|| qip_core::error::Error::schema("no drift streak after the flip"))?;
    assert_eq!(after.direction, Divergence::Shortfall);
    assert_eq!(after.latest_delta, dec!("-50"));
    assert_eq!(
        after.passes, 1,
        "a divergence the other way extended the streak instead of restarting it"
    );
    assert!(!after.opens_a_ticket());
    Ok(())
}

#[test]
fn an_exact_agreement_or_a_halt_clears_the_drift_a_venue_asset_had_accumulated() -> Result<()> {
    // Two clearings, for two different reasons. An exact agreement clears
    // because the disagreement has gone. A halt clears because the
    // venue-asset is already stopped, and a drift ticket beside a halt is a
    // second, quieter claim about a fact the halt states loudly — and the
    // quieter claim is the one that would still be open after the halt was
    // cleared.
    // Both halves drive the *same* state from a standing streak into the
    // clearing event. A fresh state for the clearing half would assert
    // nothing: it would pass whether the streak was cleared or was never
    // there, and that is precisely the mutation this test has to catch.
    for (clearing_observation, expected_halt) in [(dec!("10000"), false), (dec!("10500"), true)] {
        let (mut state, schedule) = state_observing(dec!("10050"))?;
        reconcile_at(&mut state, &schedule, now());
        reconcile_at(&mut state, &schedule, now());
        // Premise: there is a streak to clear, and it has run long enough to
        // be worth clearing.
        let standing = state
            .drift()
            .get(&drifting_key()?)
            .ok_or_else(|| qip_core::error::Error::schema("no drift streak to clear"))?;
        assert_eq!(standing.passes, 2);

        observe_into(&mut state, clearing_observation)?;
        reconcile_at(&mut state, &schedule, now());
        let outcome = state
            .reconciliations()
            .get(&drifting_key()?)
            .ok_or_else(|| qip_core::error::Error::schema("no outcome after the clearing pass"))?;
        assert_eq!(
            outcome.is_halt(),
            expected_halt,
            "premise: the clearing pass is the one this arm meant: {outcome:?}"
        );
        assert!(
            !outcome.is_break() || expected_halt,
            "premise: the non-halting arm is an exact agreement: {outcome:?}"
        );
        assert!(
            state.drift().is_empty(),
            "the streak survived a clearing pass: {:?}",
            state.drift()
        );
    }
    Ok(())
}

#[test]
fn a_recorded_schedule_naming_one_venue_asset_twice_is_refused_on_the_way_back_in() -> Result<()> {
    // A schedule is a control, and a record that states one venue-asset's
    // control twice states it in two ways that can disagree. Taking either
    // would make the tolerance depend on the order the record happened to
    // list its entries, and the rebuilt schedule would look exactly like a
    // well-formed one — a replay that silently judged a book by the wrong
    // floor, with nothing in the log to show it.
    let one = serde_json::json!([
        {
            "venue_asset": { "venue": "XNYS", "asset": "USD" },
            "basis": { "class": "fiat_at_broker_or_bank", "dust": "1", "rate": "0" }
        }
    ]);
    // Premise: a well-formed record of the same shape decodes, so the refusal
    // below is about the duplicate and not about the shape.
    let admitted: ToleranceSchedule = serde_json::from_value(one)?;
    assert_eq!(admitted.len(), 1);

    let twice = serde_json::json!([
        {
            "venue_asset": { "venue": "XNYS", "asset": "USD" },
            "basis": { "class": "fiat_at_broker_or_bank", "dust": "1", "rate": "0" }
        },
        {
            "venue_asset": { "venue": "XNYS", "asset": "USD" },
            "basis": { "class": "fiat_at_broker_or_bank", "dust": "1000", "rate": "0" }
        }
    ]);
    let refused = serde_json::from_value::<ToleranceSchedule>(twice);
    assert!(
        refused.is_err(),
        "two bases for one venue-asset were admitted: {:?}",
        refused.map(|schedule| schedule.len())
    );
    Ok(())
}

// --- §54.2's snapshot roll: a span this log shortened, and one something
// --- else did ---------------------------------------------------------------
//
// The event log bounds its index by age as well as by count, and the roll
// lifts replaceable records — ticks, quotes, book snapshots — out of the
// interior without re-chaining what is left. Until 2026-09-21 this replay
// demanded sequences contiguous from one, so the age bound could not be
// switched on at all: three `qip-cli replay` runs refused a one-cycle
// journal on 2026-09-19 the moment a platform assembled on it appended one
// record under the real clock. These four tests hold the two halves apart —
// a span this log shortened is replayed, a span anything else shortened is
// refused — because being wrong in the permissive direction rebuilds a
// ledger missing history and says nothing about it, which is worse than
// refusing to start.

/// A book snapshot. `Topic::MarketOrderBook` is §22.1's transient row, so it
/// is exactly what the roll is allowed to take, and the fabric's own topic is
/// exactly what it is not.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct BookSnapshot {
    venue: String,
}

impl EventBody for BookSnapshot {
    const TOPIC: Topic = Topic::MarketOrderBook;
    const SCHEMA_VERSION: u32 = 1;
}

fn book_snapshot(nth: usize, at: Timestamp) -> Result<qip_events::AnyEvent> {
    Envelope::new(
        EventId::from_string(format!("EVT00000000000000BOOK{nth:05}")),
        at,
        at,
        Lineage::root(correlation(), "market-feed"),
        BookSnapshot {
            venue: "simulated".to_string(),
        },
    )
    .erase()
}

/// A log the roll has run over, and what the same fabric records build when
/// nothing rolled.
struct Rolled {
    log: EventLog,
    /// The state the mixed sequence reaches with no record missing. What a
    /// replay across the roll must arrive at, exactly.
    unrolled_state: FabricState,
    /// Book snapshots written before the one that triggered the roll, and so
    /// both the number of records the roll must take and the number of
    /// sequences a replay may legitimately cross.
    snapshots: usize,
    /// Every record as the log wrote it, captured before the roll ran.
    as_written: Vec<LogRecord>,
    /// The same records in a log nobody gave a window, so the rolled log and
    /// its unrolled twin can be held against each other.
    unrolled_log: EventLog,
}

/// A log holding the mixed sequence's fabric records with a book snapshot
/// between each, and then one snapshot two hundred days later so that every
/// earlier snapshot is past the ninety-day window.
fn rolled_log() -> Result<Rolled> {
    let journal = journal_of(7, mixed_sequence()?)?;
    let unrolled_state = journal.state().clone();
    let mut log = EventLog::in_memory().with_snapshot_window(SNAPSHOT_WINDOW)?;
    let mut unrolled_log = EventLog::in_memory();
    let mut snapshots = 0usize;
    let mut newest = proposed_at();
    for record in journal.records() {
        let snapshot = book_snapshot(snapshots, record.event.recorded_at)?;
        log.append(&snapshot)?;
        unrolled_log.append(&snapshot)?;
        snapshots += 1;
        log.append(&record.event)?;
        unrolled_log.append(&record.event)?;
        newest = newest.max(record.event.recorded_at);
    }
    let as_written = log.records().to_vec();
    // Two hundred days on. Everything above is past the window, and the
    // snapshots are the only records in it the roll may take.
    let trigger = book_snapshot(snapshots, newest.saturating_add(Duration::from_days(200)))?;
    log.append(&trigger)?;
    unrolled_log.append(&trigger)?;
    Ok(Rolled {
        log,
        unrolled_state,
        snapshots,
        as_written,
        unrolled_log,
    })
}

#[test]
fn a_journal_resumes_across_a_roll_and_rebuilds_the_ledger_the_unrolled_log_holds() -> Result<()> {
    // The failure this prevents: the roll switched on with the replay left
    // demanding contiguous sequences, so a platform holding one fabric
    // record stops restarting the day its first book snapshot turns ninety
    // — or, worse, the contiguity rule relaxed and the ledger rebuilt from
    // whatever happened to survive.
    let rolled = rolled_log()?;

    // Premise: the roll ran, took only what it may, and left the fabric's
    // own records where they were.
    assert_eq!(
        rolled.log.rolled_by_age() as usize,
        rolled.snapshots,
        "premise: every stale book snapshot rolled"
    );
    assert_eq!(
        rolled.log.evicted_replaceable() + rolled.log.evicted_observations(),
        0,
        "premise: this is the age bound working, not pressure"
    );
    let retained_fabric = rolled
        .log
        .records()
        .iter()
        .filter(|record| record.event.topic == FabricRecord::TOPIC)
        .count();
    assert_eq!(
        retained_fabric, 18,
        "premise: a permanent record is never a candidate for the roll, so every fabric record \
         survived it"
    );
    let sequences: Vec<u64> = rolled.log.records().iter().map(|r| r.sequence).collect();
    assert!(
        sequences.first().is_some_and(|first| *first > 1),
        "premise: the span no longer begins at genesis: {sequences:?}"
    );
    assert!(
        sequences.windows(2).any(|pair| pair[1] != pair[0] + 1),
        "premise: the span has interior gaps as well as a rolled head: {sequences:?}"
    );
    // And the genesis question still refuses this span, so the anchored one
    // below is doing work rather than restating it.
    assert!(
        replay(rolled.log.records()).is_err(),
        "premise: a bare slice of this span is refused, which is why the anchor exists"
    );

    let replayed = replay_from(rolled.log.records(), &rolled.log.retained_anchor())?;
    assert_eq!(replayed.applied, 18);
    assert_eq!(
        replayed.re_anchored as usize, rolled.snapshots,
        "every sequence crossed must be one the log accounts for having rolled"
    );
    assert_eq!(
        replayed.state, rolled.unrolled_state,
        "the ledger rebuilt across the roll must be the ledger the unrolled log holds; a \
         shorter one is history quietly missing"
    );

    let resumed = FabricJournal::resume(rolled.log, 7, correlation())?;
    assert_eq!(
        resumed.state(),
        &rolled.unrolled_state,
        "the journal resumed across the roll onto a state the commands do not build"
    );
    Ok(())
}

#[test]
fn a_rolled_log_and_its_unrolled_twin_resume_into_journals_that_mint_the_same_next_id() -> Result<()>
{
    // The failure this prevents: a journal resuming a rolled log advances
    // its id stream past the records it can still *see*, which after a roll
    // is fewer than the chain has minted. The stream is seeded from the
    // configured seed alone, so a shorter advance puts the resumed run back
    // on entropy an earlier run already spent — and it would re-mint an id
    // the *file* holds while the index no longer does, so the log's
    // duplicate-id refusal could not see it. The roll must change what the
    // log retains and nothing about what the next record is called.
    let rolled = rolled_log()?;

    // Premise: the two logs really are a rolled one and its unrolled twin —
    // same chain length, different retained spans.
    assert_eq!(
        rolled.log.last_sequence(),
        rolled.unrolled_log.last_sequence()
    );
    assert!(
        rolled.log.len() < rolled.unrolled_log.len(),
        "premise: the roll shortened the span: {} against {}",
        rolled.log.len(),
        rolled.unrolled_log.len()
    );
    assert_eq!(
        rolled.unrolled_log.dropped(),
        0,
        "premise: the twin rolled nothing"
    );

    let next = step(
        &corridor_id()?,
        CorridorStep::Revoke {
            by: alice()?,
            reason: "closing the corridor".to_string(),
            at: now().saturating_add(Duration::from_hours(1)),
        },
    );
    let mut from_rolled = FabricJournal::resume(rolled.log, 7, correlation())?;
    let mut from_twin = FabricJournal::resume(rolled.unrolled_log, 7, correlation())?;
    decide_via(&mut from_rolled, next.clone())?;
    decide_via(&mut from_twin, next)?;

    let minted = |journal: &FabricJournal| -> Option<String> {
        journal
            .records()
            .last()
            .map(|record| record.event.event_id.as_str().to_string())
    };
    assert_eq!(
        minted(&from_rolled),
        minted(&from_twin),
        "the roll changed what the next record is called, so the id stream was advanced past \
         what the log retains rather than past what its chain minted"
    );
    assert!(
        minted(&from_rolled).is_some(),
        "premise: both journals wrote the record whose id is being compared"
    );
    Ok(())
}

#[test]
fn a_fabric_record_missing_from_a_rolled_span_is_refused_rather_than_replayed_as_a_shorter_ledger()
-> Result<()> {
    // The failure this whole change exists to prevent. A span that has
    // legitimately rolled looks exactly like a span somebody shortened: both
    // have gaps, and every surviving record still hashes to what it claimed.
    // A replay that re-anchored on whatever the next record named would
    // rebuild a ledger missing however many decisions were taken out and
    // report it complete. The log's own count of what it spent is the only
    // thing separating the two, and the roll spends that budget exactly — so
    // one record more than the roll took is one sequence more than retention
    // can account for.
    let rolled = rolled_log()?;
    let anchor = rolled.log.retained_anchor();
    assert_eq!(
        anchor.dropped() as usize,
        rolled.snapshots,
        "premise: the log accounts for exactly the snapshots it rolled"
    );
    assert!(
        replay_from(rolled.log.records(), &anchor).is_ok(),
        "premise: the span as the log holds it replays, so the refusal below is about the \
         record removed and nothing else"
    );

    // The *last* fabric record, deliberately. Take an early one and the
    // replay refuses it on a stronger ground — the next record's recorded
    // outcome stops reproducing against the state a missing predecessor
    // left — and the test would then prove nothing about the arithmetic it
    // was written for. The last one leaves every recorded outcome
    // reproducible, so the only thing standing between a shortened ledger
    // and a clean rebuild is the log's own account of what it spent.
    let position = rolled
        .log
        .records()
        .iter()
        .rposition(|record| record.event.topic == FabricRecord::TOPIC)
        .ok_or_else(|| qip_core::error::Error::not_found("no fabric record survived the roll"))?;
    let mut shortened = rolled.log.records().to_vec();
    let removed = shortened.remove(position);
    assert_eq!(
        removed.event.topic,
        FabricRecord::TOPIC,
        "premise: the record taken out is one of the fabric's own"
    );

    let err = replay_from(&shortened, &anchor)
        .expect_err("a span shortened past what the log spent must be refused, not re-anchored");
    let message = err.message();
    assert!(
        message.contains(&format!(
            "accounts for dropping only {} record(s)",
            rolled.snapshots
        )),
        "the refusal must name the log's own budget: {message}"
    );
    assert!(
        message.contains(&format!(
            "{} sequence(s) missing",
            rolled.snapshots.saturating_add(1)
        )),
        "the refusal must name the arithmetic that fails: {message}"
    );
    Ok(())
}

#[test]
fn a_roll_is_an_anchor_and_never_a_rewrite_of_what_it_left_behind() -> Result<()> {
    // The failure this prevents: a roll that tidied up after itself by
    // re-chaining the records it left, so that the span verified from
    // genesis again. That is the log editing sealed history to make itself
    // look intact, which is the one thing a hash chain exists to make
    // impossible. The roll may only remove: every surviving record must be
    // byte for byte the record that was written, and the gap it leaves must
    // still read as a gap.
    let rolled = rolled_log()?;
    assert_eq!(
        rolled.log.rolled_by_age() as usize,
        rolled.snapshots,
        "premise: the roll ran"
    );
    let written_through = rolled
        .as_written
        .last()
        .map(|record| record.sequence)
        .ok_or_else(|| qip_core::error::Error::not_found("nothing was written before the roll"))?;

    let mut compared = 0usize;
    for record in rolled
        .log
        .records()
        .iter()
        .filter(|record| record.sequence <= written_through)
    {
        let written = rolled
            .as_written
            .iter()
            .find(|candidate| candidate.sequence == record.sequence)
            .ok_or_else(|| {
                qip_core::error::Error::not_found(format!(
                    "sequence {} was never written",
                    record.sequence
                ))
            })?;
        assert_eq!(
            record, written,
            "the roll edited sequence {}; a roll removes and never rewrites",
            record.sequence
        );
        compared += 1;
    }
    assert_eq!(
        compared, 18,
        "premise: eighteen records written before the roll survived it and were compared"
    );

    assert_eq!(
        rolled.log.verify_retained_chain(),
        Ok(()),
        "every retained record must still hash to what it claimed, gaps and all"
    );
    assert!(
        rolled.log.verify_chain().is_err(),
        "the walk from genesis must still report the gap: a roll that closed it would have \
         re-chained history, and the chain would then prove what the roll wrote rather than \
         what the platform decided"
    );
    Ok(())
}

#[test]
fn a_record_that_does_not_chain_to_its_retained_predecessor_is_refused_even_across_a_roll()
-> Result<()> {
    // The failure this prevents: re-anchoring turned on for gaps and left on
    // everywhere. A replay that took every record's claimed predecessor on
    // trust would accept a spliced record as readily as a rolled gap, and
    // the chain would then be checking nothing at all. Two records whose
    // sequences are consecutive must still hold to each other.
    let rolled = rolled_log()?;
    let anchor = rolled.log.retained_anchor();
    let mut records = rolled.log.records().to_vec();
    assert!(
        replay_from(&records, &anchor).is_ok(),
        "premise: the span replays before the splice"
    );

    let after = records
        .windows(2)
        .position(|pair| pair[1].sequence == pair[0].sequence + 1)
        .map(|index| index + 1)
        .ok_or_else(|| {
            qip_core::error::Error::not_found(
                "premise: the span holds no two consecutive sequences to break the link between",
            )
        })?;
    // Break only the link, and re-hash the record so its own content still
    // hashes to what it claims. The altered-record refusal must not be what
    // catches this, or the test would prove nothing about the chain.
    records[after].previous_hash = GENESIS_HASH.to_string();
    records[after].record_hash = chain_hash(
        records[after].sequence,
        &records[after].previous_hash,
        &records[after].event,
    )?;

    let err = replay_from(&records, &anchor)
        .expect_err("a spliced link between two consecutive sequences must refuse the replay");
    let message = err.message();
    assert!(
        message.contains("does not chain to its predecessor"),
        "the refusal must be the chain's and not the hash's: {message}"
    );
    assert!(
        message.contains(&format!("sequence {}", records[after].sequence)),
        "the refusal must name where the chain broke: {message}"
    );
    Ok(())
}

#[test]
fn a_journal_resumed_on_the_same_seed_never_re_mints_an_id_the_log_already_holds() -> Result<()> {
    // Round 2 found the kernel advancing its id stream one raw draw per
    // inherited record while each record consumes more than one draw, so a
    // restarted platform re-minted an event id. The fabric's `resume` made
    // the same count: one draw per record against two per id. An id is the
    // instant plus entropy, so the resumed run's first id is the id of the
    // record whose entropy it lands on whenever it is stamped with that
    // record's instant — and the log refuses the append, so the fabric
    // stops writing. Every written instant is tried, so the test does not
    // depend on which record the arithmetic lands on.
    let written = || -> Result<EventLog> {
        let mut journal = FabricJournal::new(7, correlation());
        for command in mixed_sequence()? {
            decide_via(&mut journal, command)?;
        }
        Ok(journal.into_log())
    };
    let log = written()?;
    let instants: Vec<Timestamp> = log
        .records()
        .iter()
        .map(|record| record.event.occurred_at)
        .collect();
    let held: Vec<String> = log
        .records()
        .iter()
        .map(|record| record.event.event_id.as_str().to_string())
        .collect();
    assert!(
        instants.len() > 2,
        "premise: the log holds enough records for an undershoot to land inside it"
    );

    for at in instants {
        let mut resumed = FabricJournal::resume(written()?, 7, correlation())?;
        let decided = decide_via(
            &mut resumed,
            step(
                &corridor_id()?,
                CorridorStep::Revoke {
                    by: alice()?,
                    reason: "closing the corridor".to_string(),
                    at,
                },
            ),
        );
        assert!(
            decided.is_ok(),
            "a journal resumed on the same seed could not write a record stamped {at:?}: {}",
            decided
                .err()
                .map(|e| e.message().to_string())
                .unwrap_or_default()
        );
        let minted = resumed
            .records()
            .last()
            .map(|record| record.event.event_id.as_str().to_string())
            .unwrap_or_default();
        assert!(
            !held.contains(&minted),
            "the resumed journal re-minted {minted}, an id the log already held"
        );
    }
    Ok(())
}

/// R12-RISK-1043, decision 26 (a guarantee the code makes structural counts).
///
/// The seal on `GateCommand` has one door that builds a value outside the
/// gate's module: decoding, which an operator's declaration and the log's
/// replay both use. This proves the door builds the command from exactly the
/// ten inputs the seven checks read, and from nothing less: a record that
/// leaves any of them out is refused instead of assessed against a default
/// the operator never wrote. A `#[serde(default)]` on any field would let a
/// declared transfer omit its kill switch or its velocity state and be
/// assessed as if they were clear.
#[test]
fn a_gate_command_decodes_from_exactly_its_ten_inputs_and_from_nothing_less() -> Result<()> {
    let command = gate(KillSwitchState::Armed, corridor_id()?, now())?;
    let json = serde_json::to_value(&command)?;
    let object = json.as_object().expect("a gate command is an object");
    let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
    keys.sort_unstable();
    let mut expected = vec![
        "authority",
        "balances",
        "corridor",
        "custody",
        "funding",
        "history",
        "intent",
        "kill_switch",
        "now",
        "subject",
        "velocity",
    ];
    expected.sort_unstable();
    assert_eq!(
        keys, expected,
        "premise: the record carries the ten inputs and the subject tag"
    );
    assert!(
        FabricCommand::from_declaration(json.clone()).is_ok(),
        "premise: the complete record decodes"
    );
    for field in expected.iter().filter(|field| **field != "subject") {
        let mut partial = json.clone();
        partial.as_object_mut().expect("an object").remove(*field);
        assert!(
            FabricCommand::from_declaration(partial).is_err(),
            "a gate command without `{field}` decoded: the gate would assess a default nobody wrote"
        );
    }
    Ok(())
}

/// `with_ledger_lag` is the one edit the sealed type offers, and it only ever
/// makes the gate stricter: a clear flag is raised, a flag the caller already
/// raised is left alone.
#[test]
fn the_only_edit_a_gate_command_allows_raises_the_anomaly_flag_and_never_clears_it() -> Result<()> {
    use qip_capital_fabric::gate::AnomalyFlag;
    let FabricCommand::Gate(mut clear) = gate(KillSwitchState::Armed, corridor_id()?, now())?
    else {
        panic!("gate() builds a gate command");
    };
    assert_eq!(
        clear.velocity().anomaly,
        AnomalyFlag::Clear,
        "premise: the fixture's flag is clear"
    );
    clear.raise_ledger_lag();
    let lagging = clear;
    assert_eq!(lagging.velocity().anomaly, AnomalyFlag::LedgerLagging);
    let raised: qip_capital_fabric::journal::GateCommand = {
        let mut json = serde_json::to_value(FabricCommand::Gate(lagging.clone()))?;
        json["velocity"]["anomaly"] = serde_json::to_value(AnomalyFlag::Raised)?;
        match FabricCommand::from_declaration(json)? {
            FabricCommand::Gate(gate) => gate,
            other => panic!("not a gate command: {other:?}"),
        }
    };
    let mut raised = raised;
    raised.raise_ledger_lag();
    assert_eq!(
        raised.velocity().anomaly,
        AnomalyFlag::Raised,
        "a flag the caller already raised is not downgraded to lagging"
    );
    Ok(())
}

/// Journal any command, as the platform does: a gate command goes through
/// `decide_gate` with a reading that agrees with what the command states, so
/// these suites exercise the control and not the ruling comparison, which has
/// its own tests in `qip-api`'s fabric suite and the kernel's ledger suite.
fn decide_via(journal: &mut FabricJournal, command: FabricCommand) -> Result<FabricRecord> {
    match command {
        FabricCommand::Gate(gate) => {
            let reading = qip_capital_fabric::journal::GateReading {
                ledger_lagging: false,
                derived_funding: Some(gate.funding().clone()),
            };
            journal.decide_gate(FabricCommand::Gate(gate), &reading)
        }
        other => journal.decide(other),
    }
}

/// A journal holding every command of the mixed sequence before its first
/// gate command, so the corridor the gate names is known to the journal, and
/// the gate command that follows.
fn journal_before_its_first_gate()
-> Result<(FabricJournal, qip_capital_fabric::journal::GateCommand)> {
    let commands = mixed_sequence()?;
    let at = commands
        .iter()
        .position(|command| matches!(command, FabricCommand::Gate(_)))
        .ok_or_else(|| {
            qip_core::error::Error::invalid("premise: the mixed sequence holds a gate command")
        })?;
    let FabricCommand::Gate(gate) = commands[at].clone() else {
        panic!("position found a gate command");
    };
    let journal = journal_of(3, commands[..at].to_vec())?;
    assert!(
        journal.state().corridor(gate.corridor()).is_some(),
        "premise: the corridor the gate names is one the journal knows"
    );
    Ok((journal, gate))
}

/// R12-RISK-1043. `GateCommand` and `Approved` decode through the fabric's
/// doors and nowhere else. A public `Deserialize` is a public constructor:
/// without this refusal any caller could decode a gate command it wrote, or an
/// approval for a transfer nobody assessed.
#[test]
fn a_gate_command_or_an_approval_decoded_outside_the_fabrics_doors_is_refused() -> Result<()> {
    let admitted = mixed_sequence()?
        .into_iter()
        .find(|command| matches!(command, FabricCommand::Gate(_)))
        .ok_or_else(|| {
            qip_core::error::Error::invalid("premise: the sequence holds a gate command")
        })?;
    let json = serde_json::to_value(&admitted)?;
    assert!(
        FabricCommand::from_declaration(json.clone()).is_ok(),
        "premise: the declaration's door decodes the same document"
    );
    let refused = serde_json::from_value::<FabricCommand>(json)
        .expect_err("a gate command decoded outside a door");
    assert!(
        refused.to_string().contains("the fabric's own doors"),
        "refused for the wrong reason: {refused}"
    );

    let journal = journal_of(5, mixed_sequence()?)?;
    let records = decoded(journal.records())?;
    let approved = records
        .iter()
        .find_map(|record| match &record.outcome {
            FabricOutcome::Gate(Outcome::Applied(GateVerdict::Admitted(approved))) => {
                Some(approved.clone())
            }
            _ => None,
        })
        .ok_or_else(|| {
            qip_core::error::Error::invalid("premise: the sequence admits a transfer")
        })?;
    let refused = serde_json::from_value::<qip_capital_fabric::gate::Approved>(
        serde_json::to_value(&*approved)?,
    )
    .expect_err("an approval decoded outside a door");
    assert!(
        refused.to_string().contains("the fabric's own doors"),
        "refused for the wrong reason: {refused}"
    );
    Ok(())
}

/// R12-RISK-1043. The journal's `decide` does not take a gate command: one
/// journaled there would be assessed against whatever ruling it states, which
/// is the check `Platform::decide_fabric` exists to make.
#[test]
fn the_plain_decide_refuses_a_gate_command_and_writes_nothing() -> Result<()> {
    let (mut journal, gate) = journal_before_its_first_gate()?;
    let before = journal.records().len();
    let refused = journal
        .decide(FabricCommand::Gate(gate))
        .expect_err("a gate command went through the plain decide");
    assert!(
        refused.message().contains("decide_gate"),
        "refused for the wrong reason: {}",
        refused.message()
    );
    assert_eq!(journal.records().len(), before, "a refusal wrote a record");
    Ok(())
}

/// R12-RISK-1043. `decide_gate` holds what `decide_fabric` used to hold in
/// front of a public `decide`: a known corridor with no derived ruling, or a
/// ruling that differs from the one the command states, is refused; the
/// ledger-lag flag is the reading's, not the command's.
#[test]
fn decide_gate_refuses_a_ruling_nobody_derived_and_takes_the_ledger_lag_from_the_reading()
-> Result<()> {
    use qip_capital_fabric::gate::AnomalyFlag;
    use qip_capital_fabric::journal::GateReading;
    let (mut journal, gate) = journal_before_its_first_gate()?;
    let before = journal.records().len();

    let missing = journal
        .decide_gate(
            FabricCommand::Gate(gate.clone()),
            &GateReading {
                ledger_lagging: false,
                derived_funding: None,
            },
        )
        .expect_err("a known corridor was assessed with no derived ruling");
    assert!(
        missing.message().contains("no derived"),
        "{}",
        missing.message()
    );

    let other = CorridorFunding::new(
        FundingStanding::Permitted,
        dec!("1"),
        "a ruling the layer derived differently",
    )?;
    assert_ne!(&other, gate.funding(), "premise: the rulings differ");
    let differs = journal
        .decide_gate(
            FabricCommand::Gate(gate.clone()),
            &GateReading {
                ledger_lagging: false,
                derived_funding: Some(other),
            },
        )
        .expect_err("a stated ruling the layer did not derive was journaled");
    assert!(
        differs.message().contains("rather than stating one"),
        "{}",
        differs.message()
    );
    assert_eq!(journal.records().len(), before, "a refusal wrote a record");

    assert_eq!(
        gate.velocity().anomaly,
        AnomalyFlag::Clear,
        "premise: the command states a clear flag"
    );
    let record = journal.decide_gate(
        FabricCommand::Gate(gate.clone()),
        &GateReading {
            ledger_lagging: true,
            derived_funding: Some(gate.funding().clone()),
        },
    )?;
    let FabricCommand::Gate(journaled) = record.command else {
        panic!("a gate record carries a gate command");
    };
    assert_eq!(
        journaled.velocity().anomaly,
        AnomalyFlag::LedgerLagging,
        "the reading's ledger lag did not reach the journaled command"
    );
    Ok(())
}

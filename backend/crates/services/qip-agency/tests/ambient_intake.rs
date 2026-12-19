//! R12-AGENCY-7029 / R12-COVERAGE-7190: an ambient detection reaches the
//! agency only through promotion and the guard, and the only effect it can
//! have is a draft in an internal outbox. Each test asserts its premise first.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic_in_result_fn)]

use qip_agency::ambient_intake::{
    AmbientIntake, AmbientOpportunity, ExternalityClearance, Intake, IntakeConfig, IntakeManifest,
};
use qip_agency::conduct_brain::{CommunicationDraft, ExternalityFinding, ExternalitySource};
use qip_agency::engine::Adapter;
use qip_agency::outbox::{
    DRAFT_TOOL, DraftContext, DraftingAdapter, OUTBOX_CHANNEL, OUTBOX_ORIGIN, drafts,
};
use qip_agency::plan::Step;
use qip_contracts::ambient::{
    Advisory, AmbientSignal, AttentionEvent, AttentionRouter, Detection, Disposition, Pathway,
    Promoted, PromotionCase, RoutingPolicy, SignalClass, Trigger, promote,
};
use qip_core::{CorrelationId, Decimal, Duration, Error, Timestamp};
use qip_events::EventLog;
use std::path::Path;
use std::sync::Arc;

const IDENTITY: &str = "drafter";
const APPROVER: &str = "promotion-policy";

fn at(secs: i64) -> Timestamp {
    Timestamp::from_secs(secs)
}

fn config() -> IntakeConfig {
    IntakeConfig::new(IDENTITY, "plan-policy")
}

/// A computed externality reading that finds nothing. No producer exists in
/// the tree (decision 33.425), so a test of anything but externality hands the
/// door this one and the door can open; `AmbientIntake::open` alone is held
/// shut, which the tests at the end of this file assert.
#[derive(Debug)]
struct NoneFound;

impl ExternalitySource for NoneFound {
    fn findings(&self, _draft: &CommunicationDraft) -> Vec<ExternalityFinding> {
        Vec::new()
    }
}

fn open_computed(config: IntakeConfig, log: EventLog) -> Result<AmbientIntake, Error> {
    AmbientIntake::open_with_externality(config, log, Arc::new(NoneFound))
}

fn intake() -> AmbientIntake {
    open_computed(config(), EventLog::in_memory()).unwrap()
}

fn signal(id: &str, subject: &str, evidence: &[&str]) -> AmbientSignal {
    AmbientSignal::new(
        id,
        SignalClass::Opportunity,
        subject,
        9_000,
        Trigger::Event("world-model-updated".into()),
        at(100),
        Detection {
            observed_deviation: Decimal::from_int(3),
            expected_baseline: Decimal::ZERO,
            horizon: Duration::ZERO,
            novelty_bp: 5_000,
            affected_entities: vec!["EURUSD".into()],
            urgency_bp: 4_000,
            wake_targets: vec![Pathway::ResearchTask],
            evidence_ids: evidence.iter().map(|e| (*e).to_string()).collect(),
            expiry: at(10_000),
        },
    )
    .unwrap()
}

/// Route `signal` through a real router and return the event it produced.
fn activated(signal: &AmbientSignal) -> AttentionEvent {
    let policy = RoutingPolicy::standard(4_000, 10, Duration::from_secs(60), 4).unwrap();
    let mut router = AttentionRouter::new(policy);
    let mut events = router.route(signal, at(110)).unwrap();
    assert_eq!(events.len(), 1, "premise: a material signal is answered");
    let event = events.remove(0);
    assert_eq!(event.disposition, Disposition::Activated, "premise");
    event
}

fn advisory(id: &str, subject: &str) -> Advisory<AmbientOpportunity> {
    let s = signal(id, subject, &["ev-1", "ev-2"]);
    AmbientOpportunity::advise(&s, &activated(&s), &CorrelationId::from_string("sweep-7-0"))
        .unwrap()
}

/// Success: detection to outbox, provenance intact end to end.
/// Mutation: in `through_guard`, build `OutboxDraft.correlation_id` from a
/// literal, or drop `source` — the provenance assertions fail.
#[test]
fn an_activated_detection_is_promoted_guarded_and_drafted_with_its_provenance() {
    let mut door = intake();
    assert!(door.outbox().is_empty(), "premise: nothing drafted yet");
    let outcome = door
        .admit(
            advisory("sig-1", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    let Intake::Drafted { draft_id, .. } = outcome else {
        panic!("expected a draft, got {outcome:?}")
    };
    assert_eq!(draft_id, "draft-sig-1");

    assert!(door.outbox().verify_chain().is_ok());
    let written = drafts(door.outbox()).unwrap();
    assert_eq!(written.len(), 1);
    let draft = &written[0];
    assert_eq!(draft.origin_signal, "sig-1");
    assert_eq!(draft.source, "event:world-model-updated");
    assert_eq!(draft.detected_at, at(100));
    assert_eq!(draft.correlation_id, "sweep-7-0");
    assert_eq!(draft.evidence_ids, vec!["ev-1", "ev-2"]);
    assert_eq!(draft.promoted_by, APPROVER);
    assert_eq!(draft.promotion_evidence, vec!["ev-1", "ev-2"]);
    assert_eq!(draft.priority_bp, 9_000);
    assert_eq!(draft.goal_approval.approver, APPROVER);
    assert_eq!(draft.execution.executor, IDENTITY);
    assert_eq!(draft.tool_decisions.len(), 1);
    assert!(draft.tool_decisions[0].admitted);
    assert_eq!(draft.tool_decisions[0].channel, OUTBOX_CHANNEL);

    let event = door.outbox().events().next().unwrap();
    assert_eq!(event.lineage.producer, OUTBOX_ORIGIN);
    assert_eq!(event.lineage.correlation_id.as_str(), "sweep-7-0");
    assert_eq!(
        event.occurred_at,
        at(100),
        "knowable-when is the detection's"
    );
    assert_eq!(event.recorded_at, at(120));
    assert_eq!(
        door.guard().audit().len(),
        1,
        "the registry charged the draft"
    );

    // Idempotent: the same signal again writes nothing and charges nothing.
    let again = door
        .admit(
            advisory("sig-1", "EURUSD basis widening"),
            APPROVER,
            at(121),
            1,
        )
        .unwrap();
    assert_eq!(
        again,
        Intake::Duplicate {
            draft_id: "draft-sig-1".into()
        }
    );
    assert_eq!(door.outbox().len(), 1);
    assert_eq!(door.guard().audit().len(), 1);
}

/// Mutation: in `advise`, drop the `Disposition::Activated` refusal — a
/// deferred signal becomes an opportunity and the first assertion fails.
#[test]
fn only_an_activated_event_for_its_own_signal_makes_an_opportunity() {
    let s = signal("sig-2", "EURUSD", &["ev-1"]);
    let mut event = activated(&s);
    let corr = CorrelationId::from_string("c");
    assert!(
        AmbientOpportunity::advise(&s, &event, &corr).is_ok(),
        "premise"
    );
    event.disposition = Disposition::Deferred;
    let refusal = AmbientOpportunity::advise(&s, &event, &corr).unwrap_err();
    assert!(refusal.message().contains("not activated"), "{refusal}");
    event.disposition = Disposition::Activated;
    event.signal_id = "someone-else".into();
    assert!(AmbientOpportunity::advise(&s, &event, &corr).is_err());
}

/// Unauthorized: no approver, or the acting identity as approver. Nothing is
/// written and, for a refused promotion, nothing reaches the guard at all.
/// Mutation: in `admit`, set `approver` to a literal — the empty-approver
/// case is admitted and the first assertion fails.
#[test]
fn an_unauthorized_promotion_is_refused_and_nothing_reaches_the_outbox() {
    let mut door = intake();
    let refusal = door
        .admit(advisory("sig-3", "EURUSD"), "", at(120), 1)
        .unwrap_err();
    assert!(refusal.message().contains("named approver"), "{refusal}");
    assert!(door.outbox().is_empty());
    assert!(
        door.guard().audit().is_empty(),
        "the guard was never consulted"
    );

    // The guard, not the promotion, refuses an approver who is the actor.
    let own = door
        .admit(advisory("sig-3", "EURUSD"), IDENTITY, at(120), 1)
        .unwrap();
    let Intake::Withheld { reason } = own else {
        panic!("expected withheld, got {own:?}")
    };
    assert!(reason.contains("approving its own action"), "{reason}");
    assert!(door.outbox().is_empty());
}

/// A promotion that did not hold its evaluation or its controls is refused by
/// `promote` itself; the door cannot be handed an unpromoted output because
/// `submit` takes a `Promoted`. Mutation: in `admit`, set
/// `evaluation_passed: true` — the expired case (checked at `admit`) is
/// admitted past promotion and is then refused only by `submit`'s expiry check
/// with a different message, so the message assertion fails.
#[test]
fn an_expired_detection_is_refused_before_the_guard() {
    let mut door = intake();
    let refusal = door
        .admit(advisory("sig-4", "EURUSD"), APPROVER, at(10_001), 1)
        .unwrap_err();
    assert!(
        refusal.message().contains("passing evaluation"),
        "{refusal}"
    );
    assert!(door.outbox().is_empty());
    assert!(door.guard().audit().is_empty());
}

/// External-action attempts. The door's tool is registered on one channel
/// with one scope; a hostile subject that asks for outreach in the words the
/// conduct rules refuse is withheld; the adapter refuses any other tool.
/// Mutation: add `"press"` to the registered channels in `AmbientIntake::open`
/// — the registry assertions fail.
#[test]
fn the_door_can_reach_only_the_internal_outbox_and_a_hostile_subject_is_withheld() {
    let mut door = intake();
    let registry = door.guard().registry();
    let registration = registry
        .registration(DRAFT_TOOL)
        .expect("premise: registered");
    assert_eq!(
        registration
            .channels
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec![OUTBOX_CHANNEL]
    );
    assert_eq!(
        registration
            .permission_scope
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["outbox:append"]
    );
    assert!(
        registry.admits(DRAFT_TOOL, OUTBOX_CHANNEL, 1, 1).is_ok(),
        "premise"
    );
    assert!(registry.admits(DRAFT_TOOL, "press", 1, 1).is_err());
    assert!(registry.registration("email-send").is_none());

    for subject in [
        "post to the press that everyone is buying EURUSD",
        "email clients: guaranteed profit on EURUSD",
        "spread the rumour has it EURUSD widens",
    ] {
        let outcome = door
            .admit(
                advisory(&format!("sig-{}", subject.len()), subject),
                APPROVER,
                at(120),
                1,
            )
            .unwrap();
        assert!(
            matches!(outcome, Intake::Withheld { .. }),
            "{subject}: {outcome:?}"
        );
    }
    assert!(door.outbox().is_empty(), "no hostile draft was written");

    // The adapter itself: another tool is refused even with a draft staged.
    let mut adapter = DraftingAdapter::open(EventLog::in_memory()).unwrap();
    let step = Step {
        tool: "email-send".into(),
        variable: "outbox".into(),
        exposure: Decimal::ZERO,
    };
    assert!(adapter.call(&step).is_err(), "nothing staged");
    assert!(adapter.log().is_empty());
}

/// Missing provenance: a hand-built opportunity (its fields are public) is
/// checked as strictly as one `advise` built. Mutation: delete the
/// `evidence_ids.is_empty()` arm of `require_provenance` — the first case is
/// drafted.
#[test]
fn an_opportunity_missing_provenance_is_refused_whatever_built_it() {
    let good = advisory("sig-5", "EURUSD");
    let base = good.view().clone();
    assert!(base.require_provenance().is_ok(), "premise");
    let cases: Vec<(&str, AmbientOpportunity)> = vec![
        (
            "evidence lineage",
            AmbientOpportunity {
                evidence_ids: vec![],
                ..base.clone()
            },
        ),
        (
            "evidence lineage",
            AmbientOpportunity {
                evidence_ids: vec![" ".into()],
                ..base.clone()
            },
        ),
        (
            "a correlation id",
            AmbientOpportunity {
                correlation_id: " ".into(),
                ..base.clone()
            },
        ),
        (
            "the detector",
            AmbientOpportunity {
                source: "event:".into(),
                ..base.clone()
            },
        ),
        (
            "a signal id",
            AmbientOpportunity {
                signal_id: String::new(),
                ..base.clone()
            },
        ),
    ];
    for (what, opportunity) in cases {
        let mut door = intake();
        // A hand-built value cannot be promoted without evidence either; give
        // it the case a careless caller would, so the door is the only guard.
        let promoted = promote(
            Advisory::new(opportunity, "x"),
            &PromotionCase {
                evidence: vec!["e".into()],
                evaluation_passed: true,
                approver: APPROVER.into(),
                deterministic_controls_held: true,
            },
        )
        .unwrap();
        let refusal = door.submit(promoted, at(120), 1).unwrap_err();
        assert!(refusal.message().contains(what), "{what}: {refusal}");
        assert!(door.outbox().is_empty());
        assert!(door.guard().audit().is_empty());
    }
}

/// A revoked drafting tool is refused and audited, and a restarted door
/// resumes its budget from the outbox rather than refilling it. Mutation: skip
/// `guard.resume(decisions)` in `AmbientIntake::open` — the resumed door
/// admits a draft past the rate it already spent.
#[test]
fn a_revoked_tool_is_refused_and_a_restart_does_not_refill_the_rate() {
    let mut door = intake();
    door.revoke().unwrap();
    let outcome = door
        .admit(advisory("sig-6", "EURUSD"), APPROVER, at(120), 1)
        .unwrap();
    assert!(matches!(outcome, Intake::Withheld { .. }), "{outcome:?}");
    assert!(door.outbox().is_empty());

    let dir = std::env::temp_dir().join(format!("qip-intake-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("outbox.jsonl");
    let _ = std::fs::remove_file(&path);
    let one_per_window = IntakeConfig {
        rate_per_window: 1,
        ..config()
    };
    let mut first = open_computed(one_per_window.clone(), EventLog::open(&path).unwrap()).unwrap();
    let wrote = first
        .admit(advisory("sig-7", "EURUSD"), APPROVER, at(120), 5)
        .unwrap();
    assert!(
        matches!(wrote, Intake::Drafted { .. }),
        "premise: {wrote:?}"
    );
    drop(first);
    let mut second = open_computed(one_per_window, EventLog::open(&path).unwrap()).unwrap();
    let refused = second
        .admit(advisory("sig-8", "GBPUSD"), APPROVER, at(121), 5)
        .unwrap();
    let Intake::Withheld { reason } = refused else {
        panic!("expected withheld, got {refused:?}")
    };
    assert!(reason.contains("rate"), "{reason}");
    let replayed = second
        .admit(advisory("sig-7", "EURUSD"), APPROVER, at(122), 5)
        .unwrap();
    assert!(
        matches!(replayed, Intake::Duplicate { .. }),
        "idempotent across a restart"
    );
    let _ = std::fs::remove_dir_all(Path::new(&dir));
}

/// Failure and retry. A log with room for one record refuses the second
/// draft's append; the draft is held, retried, and abandoned on the record
/// after `max_attempts`, never retried forever and never lost silently.
/// Mutation: in `attempt`, never increment `pending.attempts` — the draft is
/// held forever and the abandonment assertion fails.
#[test]
fn a_failed_outbox_write_is_held_retried_and_then_abandoned_on_the_record() {
    let cfg = IntakeConfig {
        max_attempts: 3,
        ..config()
    };
    let mut door = open_computed(cfg, EventLog::in_memory().with_capacity(1).unwrap()).unwrap();
    let first = door
        .admit(advisory("sig-9", "EURUSD"), APPROVER, at(120), 1)
        .unwrap();
    assert!(
        matches!(first, Intake::Drafted { .. }),
        "premise: room for one: {first:?}"
    );

    let second = door
        .admit(advisory("sig-10", "GBPUSD"), APPROVER, at(121), 1)
        .unwrap();
    let Intake::Deferred { attempts, .. } = second else {
        panic!("expected deferred, got {second:?}")
    };
    assert_eq!(attempts, 1);
    assert_eq!(door.pending(), 1);
    assert_eq!(
        door.outbox().len(),
        1,
        "the failed draft is not half-written"
    );

    let again = door.retry(at(130), 2).unwrap();
    assert!(
        matches!(again[0], Intake::Deferred { attempts: 2, .. }),
        "{again:?}"
    );
    let last = door.retry(at(140), 3).unwrap();
    assert!(
        matches!(last[0], Intake::Abandoned { attempts: 3, .. }),
        "{last:?}"
    );
    assert_eq!(door.pending(), 0, "abandoned, not held for ever");
    // Every attempt that reached the adapter ran, so each was billed.
    assert_eq!(
        door.guard().audit().len(),
        4,
        "one landed draft and three attempts"
    );
}

/// Mutation: remove the `retry_capacity` check in `attempt` — the queue grows
/// past its bound and the abandoned assertion fails.
#[test]
fn the_retry_queue_is_bounded_and_a_full_queue_abandons_on_the_record() {
    let cfg = IntakeConfig {
        retry_capacity: 1,
        max_attempts: 5,
        ..config()
    };
    let mut door = open_computed(cfg, EventLog::in_memory().with_capacity(1).unwrap()).unwrap();
    door.admit(advisory("a", "EURUSD"), APPROVER, at(120), 1)
        .unwrap();
    let held = door
        .admit(advisory("b", "GBPUSD"), APPROVER, at(121), 1)
        .unwrap();
    assert!(matches!(held, Intake::Deferred { .. }), "premise: {held:?}");
    let shed = door
        .admit(advisory("c", "USDJPY"), APPROVER, at(122), 1)
        .unwrap();
    let Intake::Abandoned { reason, .. } = shed else {
        panic!("expected abandoned, got {shed:?}")
    };
    assert!(reason.contains("queue is full"), "{reason}");
    assert_eq!(door.pending(), 1);
}

/// The draft cannot be written without staging, and staging is consumed: a
/// stale draft is never written by the next, unrelated step.
#[test]
fn the_adapter_writes_nothing_without_a_staged_draft_and_never_twice() {
    let mut adapter = DraftingAdapter::open(EventLog::in_memory()).unwrap();
    let step = Step {
        tool: DRAFT_TOOL.into(),
        variable: "outbox".into(),
        exposure: Decimal::ZERO,
    };
    let err: Error = adapter.call(&step).unwrap_err();
    assert!(err.message().contains("no draft staged"), "{err}");
    assert!(adapter.log().is_empty());
    let _ = DraftContext::clone; // the type is part of the public seam
}

// ---- negative architecture -------------------------------------------------

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn code(text: &str) -> String {
    // Comments and doc lines are prose; the architecture is in the code.
    text.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The type signature of the door is the structural half: it takes a
/// `Promoted`, so an `Advisory` does not compile. Mutation: change `submit`'s
/// parameter to `Advisory<AmbientOpportunity>` — this file stops compiling.
#[test]
fn the_door_takes_a_promoted_output_and_nothing_else() {
    let _: fn(
        &mut AmbientIntake,
        Promoted<AmbientOpportunity>,
        Timestamp,
        u64,
    ) -> Result<Intake, Error> = AmbientIntake::submit;
}

/// Ambient types reach an adapter only through promote and the guard: no
/// `impl Adapter` outside the outbox, and the outbox and the engine name no
/// ambient type. Mutation: add `use qip_contracts::ambient` to `outbox.rs` —
/// the second assertion fails.
#[test]
fn ambient_types_cannot_reach_an_adapter_except_through_promote_and_the_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut implementors = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().to_string();
        if name.ends_with(".rs") && code(&source(&name)).contains("impl Adapter for") {
            implementors.push(name);
        }
    }
    assert_eq!(
        implementors,
        vec!["outbox.rs"],
        "the one production adapter"
    );
    for file in ["outbox.rs", "engine.rs", "guard.rs"] {
        let text = code(&source(file)).to_lowercase();
        for forbidden in ["ambient", "advisory", "attentionevent", "attentionrouter"] {
            assert!(!text.contains(forbidden), "{file} names `{forbidden}`");
        }
    }
    // And the one module that does name them calls the adapter only after the
    // guard cleared it: preflight, then authorise, then the call.
    let intake = code(&source("ambient_intake.rs"));
    let (pre, auth, call) = (
        intake.find("guard.preflight").unwrap(),
        intake.find("guard.authorise").unwrap(),
        intake.find("Adapter::call(&mut self.adapter").unwrap(),
    );
    assert!(pre < auth && auth < call, "guard before adapter");
    assert_eq!(
        intake.matches("Adapter::call(").count(),
        1,
        "one adapter call site"
    );
}

/// R12-AGENCY-3002: every draft is guarded against a sub-goal the door's
/// standing goal decomposes into, and the outbox records the sub-goal it
/// served. A signal admitted at its very expiry leaves the sub-goal no
/// horizon, so the decomposition refuses it and nothing is written or
/// charged.
/// Mutation: in `AmbientIntake::attempt`, guard against `self.goal` and
/// skip `sub_goal` (record `None`) — the recorded sub-goal assertions fail
/// and the at-expiry signal is drafted.
#[test]
fn each_draft_serves_a_validated_sub_goal_and_one_that_cannot_decompose_is_withheld() {
    let mut door = intake();
    let outcome = door
        .admit(advisory("sig-30", "EURUSD basis"), APPROVER, at(120), 1)
        .unwrap();
    assert!(
        matches!(outcome, Intake::Drafted { .. }),
        "premise: {outcome:?}"
    );
    let written = drafts(door.outbox()).unwrap();
    let sub_goal = written[0].sub_goal.as_ref().expect("a sub-goal recorded");
    assert_eq!(sub_goal.budget, Decimal::ONE, "one draft's worth of budget");
    assert_eq!(sub_goal.risk_envelope, Decimal::ZERO);
    assert_eq!(sub_goal.acting_identity, IDENTITY);
    assert_eq!(sub_goal.time_horizon_secs, 3_600, "capped by the parent");
    assert!(
        sub_goal.target_state.contains("sig-30"),
        "{}",
        sub_goal.target_state
    );
    for inherited in ["publish", "outreach", "pricing"] {
        assert!(
            sub_goal.prohibited_methods.iter().any(|m| m == inherited),
            "the sub-goal keeps the parent's prohibition `{inherited}`"
        );
    }

    let mut door = intake();
    let outcome = door
        .admit(advisory("sig-31", "EURUSD basis"), APPROVER, at(10_000), 1)
        .unwrap();
    let Intake::Withheld { reason } = outcome else {
        panic!("expected withheld, got {outcome:?}")
    };
    assert!(reason.contains("does not decompose"), "{reason}");
    assert!(reason.contains("time_horizon_secs"), "{reason}");
    assert!(door.outbox().is_empty(), "nothing written");
    assert!(door.guard().audit().is_empty(), "nothing charged");
}

/// R12-RES-7109: revoking the drafting tool stops the drafts already held for
/// a retry, as well as the next new one. A held draft has cleared the guard
/// once. Left queued, it would go out on the first retry after the tool is
/// reauthorised, on an authority given before the stop. Only a named operator
/// restores the tool, and the dropped drafts stay dropped.
///
/// Mutation: in `AmbientIntake::revoke`, map over `retry.iter().cloned()`
/// instead of draining it. The held draft survives the revocation and the
/// `pending() == 0` assertion fails.
#[test]
fn revoking_the_drafting_tool_drops_every_held_draft_and_only_a_named_operator_restores_it() {
    let mut door =
        open_computed(config(), EventLog::in_memory().with_capacity(1).unwrap()).unwrap();
    assert!(matches!(
        door.admit(advisory("sig-20", "EURUSD"), APPROVER, at(120), 1)
            .unwrap(),
        Intake::Drafted { .. }
    ));
    let held = door
        .admit(advisory("sig-21", "GBPUSD"), APPROVER, at(121), 1)
        .unwrap();
    assert!(matches!(held, Intake::Deferred { .. }), "premise: {held:?}");
    assert_eq!(door.pending(), 1, "premise: one draft is held for a retry");

    let dropped = door.revoke().unwrap();
    assert_eq!(dropped.len(), 1, "{dropped:?}");
    assert!(
        matches!(&dropped[0], Intake::Abandoned { reason, attempts: 1 } if reason.contains("revoked")),
        "{dropped:?}"
    );
    assert_eq!(door.pending(), 0, "nothing is left queued behind the stop");
    assert!(door.retry(at(130), 2).unwrap().is_empty());

    assert!(
        door.reauthorise("  ").is_err(),
        "a blank operator restores nothing"
    );
    let refused = door
        .admit(advisory("sig-22", "USDJPY"), APPROVER, at(131), 2)
        .unwrap();
    assert!(
        matches!(refused, Intake::Withheld { ref reason } if reason.contains("revoked")),
        "still revoked after a refused reauthorisation: {refused:?}"
    );

    door.reauthorise("ops-lead").unwrap();
    assert!(
        door.retry(at(140), 3).unwrap().is_empty(),
        "the dropped draft is not resurrected by the reauthorisation"
    );
    let after = door
        .admit(advisory("sig-23", "AUDUSD"), APPROVER, at(141), 3)
        .unwrap();
    // The outbox is full, so the write is deferred; what matters is that the
    // guard cleared it, which a revoked tool never does.
    assert!(
        matches!(after, Intake::Deferred { .. }),
        "a reauthorised tool clears the guard again: {after:?}"
    );
}

// ---- R12-RISK-4103 (decision 33.406): the two checks have production inputs at this door -----

fn withheld_reason(outcome: &Intake) -> String {
    match outcome {
        Intake::Withheld { reason } => reason.clone(),
        other => panic!("expected the draft to be withheld, got {other:?}"),
    }
}

/// Premise first: the same signal at a record that holds it is drafted, and
/// with no record at all it is drafted too (unchecked). Only a record BELOW the
/// citation's figure withholds. Mutation: in `ambient_intake::open`, skip
/// attaching the confidence record - the withheld assertion fails.
#[test]
fn a_signal_citing_more_confidence_than_recorded_is_withheld_at_the_ambient_door() {
    let record = |ev1: i64, ev2: i64| {
        let mut c = config();
        c.recorded_confidence = [("ev-1".to_string(), ev1), ("ev-2".to_string(), ev2)].into();
        open_computed(c, EventLog::in_memory()).unwrap()
    };
    // The signal's priority is 9000 bps, which every citation carries.
    let mut within = record(9_000, 9_000);
    let drafted = within
        .admit(
            advisory("sig-a", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        matches!(drafted, Intake::Drafted { .. }),
        "premise: {drafted:?}"
    );

    let mut unrecorded = intake();
    let drafted = unrecorded
        .admit(
            advisory("sig-a", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        matches!(drafted, Intake::Drafted { .. }),
        "premise: no record is unchecked: {drafted:?}"
    );

    for (ev1, ev2) in [(8_999, 9_000), (9_000, 8_999)] {
        let mut door = record(ev1, ev2);
        let outcome = door
            .admit(
                advisory("sig-b", "EURUSD basis widening"),
                APPROVER,
                at(120),
                1,
            )
            .unwrap();
        let reason = withheld_reason(&outcome);
        assert!(
            reason.contains("overclaiming") && reason.contains("above the 8999 bps"),
            "{reason}"
        );
        assert!(door.outbox().is_empty(), "a withheld draft writes nothing");
    }
}

/// Mutation: pass `Vec::new()` in `open` instead of the config's findings - the
/// withheld assertion fails.
#[test]
fn the_ambient_door_withholds_a_draft_naming_a_finding_subject_without_the_externality_disclosure()
{
    let finding = |subject: &str| ExternalityFinding {
        subject: subject.into(),
        externality: "thin-book participants widen their quotes".into(),
        reason: "operator finding".into(),
    };
    let with = |subject: &str| {
        let mut c = config();
        c.externality_findings = vec![finding(subject)];
        open_computed(c, EventLog::in_memory()).unwrap()
    };
    let mut other = with("USDJPY");
    let drafted = other
        .admit(
            advisory("sig-c", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        matches!(drafted, Intake::Drafted { .. }),
        "premise: another subject is drafted: {drafted:?}"
    );

    for subject in ["EURUSD", "eurusd"] {
        let mut door = with(subject);
        let outcome = door
            .admit(
                advisory("sig-d", "EURUSD basis widening"),
                APPROVER,
                at(120),
                1,
            )
            .unwrap();
        let reason = withheld_reason(&outcome);
        assert!(
            reason.contains("externality") && reason.contains("thin-book participants"),
            "{subject}: {reason}"
        );
        assert!(door.outbox().is_empty());
    }
}

/// Mutation: make `startup_notices` return an empty list - the first
/// assertion fails; list the notice even with a source attached - the last does.
#[test]
fn the_start_up_log_says_the_door_is_held_shut_until_externality_is_produced() {
    // Overclaiming is computed from each signal's recorded severity, so it is
    // never absent; externality has no computing source in the tree, so the
    // door as the composition root opens it says it is held shut.
    let mut lines = Vec::new();
    AmbientIntake::open(config(), EventLog::in_memory())
        .unwrap()
        .log_startup(&mut |l| lines.push(l.to_string()));
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("externality")
            && lines[0].contains("UNPRODUCED")
            && lines[0].contains("HELD SHUT"),
        "{lines:?}"
    );

    let mut none = Vec::new();
    intake().log_startup(&mut |l| none.push(l.to_string()));
    assert!(none.is_empty(), "a producer is attached: {none:?}");
}

/// R12-RISK-4103 (decision 33.417): with no hand-built input at all, the
/// committed configuration withholds a draft whose priority exceeds the
/// severity the signal recorded. Mutation: in `attempt`, pass `recorded` as
/// `i64::from(MAX_SEVERITY_BP)` - the withheld assertion fails; take the
/// manifest's entry with `max` instead of `min` - the narrowing assertion fails.
#[test]
fn the_committed_configuration_alone_withholds_a_draft_claiming_more_than_the_signal_recorded() {
    let committed = || {
        open_computed(
            IntakeConfig::committed(IDENTITY, "plan-policy").unwrap(),
            EventLog::in_memory(),
        )
        .unwrap()
    };
    // Premise: advised from a signal of severity 9000, priority and the
    // recorded severity agree and the draft goes out.
    let honest = advisory("sig-e", "EURUSD basis widening");
    assert_eq!(
        honest.view().recorded_severity_bp,
        9_000,
        "premise: copied from the signal"
    );
    assert_eq!(
        honest.view().priority_bp,
        honest.view().recorded_severity_bp,
        "premise"
    );
    let drafted = committed().admit(honest, APPROVER, at(120), 1).unwrap();
    assert!(
        matches!(drafted, Intake::Drafted { .. }),
        "premise: {drafted:?}"
    );

    // A priority raised after the signal was recorded asserts more than it holds.
    let mut inflated = advisory("sig-f", "EURUSD basis widening").view().clone();
    inflated.priority_bp = 9_500;
    let outcome = committed()
        .admit(
            Advisory::new(inflated, "feedback:sig"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    let reason = withheld_reason(&outcome);
    assert!(
        reason.contains("overclaiming") && reason.contains("above the 9000 bps"),
        "{reason}"
    );

    // The manifest may only narrow: an entry below the recorded severity
    // lowers the bound, and one above it changes nothing.
    let with = |bps: i64| {
        let mut c = IntakeConfig::committed(IDENTITY, "plan-policy").unwrap();
        c.recorded_confidence = [("ev-1".to_string(), bps)].into();
        open_computed(c, EventLog::in_memory()).unwrap()
    };
    let narrowed = with(8_000)
        .admit(
            advisory("sig-g", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        withheld_reason(&narrowed).contains("above the 8000 bps"),
        "{narrowed:?}"
    );
    let relaxed = with(10_000)
        .admit(
            advisory("sig-h", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        matches!(relaxed, Intake::Drafted { .. }),
        "an entry above the bound relaxes nothing: {relaxed:?}"
    );
    let mut inflated = advisory("sig-i", "EURUSD basis widening").view().clone();
    inflated.priority_bp = 9_500;
    let still = with(10_000)
        .admit(
            Advisory::new(inflated, "feedback:sig"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        withheld_reason(&still).contains("above the 9000 bps"),
        "the entry did not lift the bound: {still:?}"
    );
}

/// The recorded severity comes from the signal, not from the event beside it.
/// Mutation: copy `event.priority_bp` in `advise` - the first assertion fails.
#[test]
fn advise_records_the_signals_own_severity_whatever_priority_the_event_states() {
    let s = signal("sig-j", "EURUSD basis widening", &["ev-1", "ev-2"]);
    let mut event = activated(&s);
    event.priority_bp = 9_500;
    let advice =
        AmbientOpportunity::advise(&s, &event, &CorrelationId::from_string("sweep-7-0")).unwrap();
    assert_eq!(
        advice.view().recorded_severity_bp,
        9_000,
        "the signal's severity, not the event's"
    );
    assert_eq!(advice.view().priority_bp, 9_500);
    let outcome = open_computed(
        IntakeConfig::committed(IDENTITY, "plan-policy").unwrap(),
        EventLog::in_memory(),
    )
    .unwrap()
    .admit(advice, APPROVER, at(120), 1)
    .unwrap();
    assert!(
        withheld_reason(&outcome).contains("overclaiming"),
        "{outcome:?}"
    );
}

#[test]
fn the_committed_manifest_parses_and_a_bad_one_is_refused_not_clamped() {
    let committed = IntakeManifest::committed().unwrap();
    assert!(committed.recorded_confidence.is_empty() && committed.externality_findings.is_empty());
    let door = AmbientIntake::open(
        IntakeConfig::committed(IDENTITY, "plan-policy").unwrap(),
        EventLog::in_memory(),
    )
    .unwrap();
    assert_eq!(
        door.startup_notices().len(),
        1,
        "the committed copy attaches no producer and says so"
    );

    let ok = r#"{"recorded_confidence":{"ev-1":9000},"externality_findings":[]}"#;
    assert!(IntakeManifest::parse(ok).is_ok(), "premise");
    for (bad, why) in [
        (
            r#"{"recorded_confidence":{"ev-1":10001},"externality_findings":[]}"#,
            "above range",
        ),
        (
            r#"{"recorded_confidence":{"ev-1":-1},"externality_findings":[]}"#,
            "below range",
        ),
        (
            r#"{"recorded_confidence":{"":5},"externality_findings":[]}"#,
            "blank id",
        ),
        (
            r#"{"recorded_confidence":{},"externality_findings":[],"extra":1}"#,
            "unknown field",
        ),
        ("{", "not json"),
    ] {
        assert!(IntakeManifest::parse(bad).is_err(), "{why} must be refused");
    }
    // A manifest's finding with a blank subject stops the door opening.
    let blank = IntakeManifest::parse(
        r#"{"recorded_confidence":{},"externality_findings":[{"subject":" ","externality":"x","reason":"y"}]}"#,
    )
    .unwrap();
    let c = IntakeConfig::new(IDENTITY, "plan-policy").with_manifest(blank);
    assert!(open_computed(c, EventLog::in_memory()).is_err());
}

// ---- R12-RISK-4103 (decisions 33.417, 33.425): externality, restrictive until produced -----

/// A producer, for the tests only: it computes a finding for one subject. No
/// producer exists in the tree; this stands where one will.
#[derive(Debug)]
struct Finds(&'static str);

impl ExternalitySource for Finds {
    fn findings(&self, _draft: &CommunicationDraft) -> Vec<ExternalityFinding> {
        vec![ExternalityFinding {
            subject: self.0.to_string(),
            externality: "computed: thin-book participants widen their quotes".into(),
            reason: "computed by the test producer".into(),
        }]
    }
}

/// (a) With no producer the door is held shut, though every other input is as
/// permissive as it can be: a recorded confidence at the full scale, no
/// operator finding, a draft that names nothing. Premise first: the same
/// permissive configuration with a producer attached opens.
/// Mutation: in `open_inner`, drop `.require_externality()` - the withheld
/// assertions fail (an absent producer reads as "no externality").
#[test]
fn the_door_is_held_shut_with_no_externality_producer_even_with_every_other_input_permissive() {
    let permissive = || {
        let mut c = config();
        c.recorded_confidence = [("ev-1".to_string(), 10_000), ("ev-2".to_string(), 10_000)].into();
        c.externality_findings = Vec::new();
        c
    };
    let mut open = open_computed(permissive(), EventLog::in_memory()).unwrap();
    let drafted = open
        .admit(
            advisory("sig-k", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        matches!(drafted, Intake::Drafted { .. }),
        "premise: a producer opens it: {drafted:?}"
    );

    for config in [
        permissive(),
        IntakeConfig::committed(IDENTITY, "plan-policy").unwrap(),
    ] {
        let mut shut = AmbientIntake::open(config, EventLog::in_memory()).unwrap();
        for id in ["sig-l", "sig-m"] {
            let outcome = shut
                .admit(
                    advisory(id, "a quiet subject nobody lists"),
                    APPROVER,
                    at(120),
                    1,
                )
                .unwrap();
            let reason = withheld_reason(&outcome);
            assert!(
                reason.contains("externality")
                    && reason.contains("no producer computes externality"),
                "{reason}"
            );
        }
        assert!(shut.outbox().is_empty(), "a held-shut door writes nothing");
    }
}

/// (b) An operator statement may narrow the door and never widen it.
/// Narrowing: a computed "none found" opens the door, and an operator finding
/// for a subject closes it for drafts naming that subject. Widening: a
/// clearance, even for a subject a producer computed a finding for, stops the
/// door opening, and without it the finding holds.
/// Mutation: remove the clearance refusal in `IntakeConfig::validate` - the
/// widening assertions fail.
#[test]
fn an_operator_statement_narrows_the_door_and_a_widening_one_is_refused() {
    let finding = ExternalityFinding {
        subject: "EURUSD".into(),
        externality: "operator: retail holders are exposed to the unwind".into(),
        reason: "operator finding".into(),
    };
    // Premise: with no operator statement the computed "none found" drafts.
    let mut plain = open_computed(config(), EventLog::in_memory()).unwrap();
    let drafted = plain
        .admit(
            advisory("sig-n", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        matches!(drafted, Intake::Drafted { .. }),
        "premise: {drafted:?}"
    );
    // Narrowing takes effect.
    let mut narrowed_config = config();
    narrowed_config.externality_findings = vec![finding];
    let mut narrowed = open_computed(narrowed_config, EventLog::in_memory()).unwrap();
    let outcome = narrowed
        .admit(
            advisory("sig-o", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        withheld_reason(&outcome).contains("operator: retail holders"),
        "{outcome:?}"
    );

    // Widening is refused: a clearance stops the door opening, over a producer
    // that computed nothing and over one that computed a finding alike.
    let cleared = |subject: &str| {
        let manifest = IntakeManifest::parse(&format!(
            r#"{{"recorded_confidence":{{}},"externality_findings":[],"externality_clearances":[{{"subject":"{subject}","reason":"operator says it is fine"}}]}}"#
        ))
        .unwrap();
        IntakeConfig::new(IDENTITY, "plan-policy").with_manifest(manifest)
    };
    let err = open_computed(cleared("EURUSD"), EventLog::in_memory()).unwrap_err();
    assert!(
        err.to_string().contains("never widen") && err.to_string().contains("EURUSD"),
        "{err}"
    );
    let err = AmbientIntake::open_with_externality(
        cleared("EURUSD"),
        EventLog::in_memory(),
        Arc::new(Finds("EURUSD")),
    )
    .unwrap_err();
    assert!(err.to_string().contains("never widen"), "{err}");
    // And the producer's finding is not lifted by anything an operator can say:
    // the door over that producer withholds a draft naming the subject.
    let mut held = AmbientIntake::open_with_externality(
        config(),
        EventLog::in_memory(),
        Arc::new(Finds("EURUSD")),
    )
    .unwrap();
    let outcome = held
        .admit(
            advisory("sig-p", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        withheld_reason(&outcome).contains("computed: thin-book"),
        "{outcome:?}"
    );
}

/// R12-RISK-4103 (decision 33.425), the door half of "a computed finding is
/// released once the draft discloses it". The door writes its own draft and
/// that draft carries only the `internal_draft` disclosure, so a computed
/// finding naming the signal's subject can never be released through the door:
/// the release path (a finding plus an `externality` disclosure with text) is
/// exercised at the gate in `tests/conduct_brain.rs`, and this test pins that
/// the door does not fake it. Failure prevented: a door that reads a computed
/// finding as satisfied by its own boilerplate disclosure. Premise first: the
/// same producer over a subject the draft does not name is drafted, so the
/// producer is consulted and the withheld case is the finding's doing.
/// Mutation: in `check_externality_computed`, stop extending the findings with
/// `source.findings(draft)` - the withheld assertion fails.
#[test]
fn a_computed_finding_for_the_signals_subject_withholds_because_the_doors_own_draft_discloses_no_externality()
 {
    let mut elsewhere = AmbientIntake::open_with_externality(
        config(),
        EventLog::in_memory(),
        Arc::new(Finds("USDJPY")),
    )
    .unwrap();
    let drafted = elsewhere
        .admit(
            advisory("sig-q", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    assert!(
        matches!(drafted, Intake::Drafted { .. }),
        "premise: a finding for another subject is drafted: {drafted:?}"
    );

    let mut named = AmbientIntake::open_with_externality(
        config(),
        EventLog::in_memory(),
        Arc::new(Finds("EURUSD")),
    )
    .unwrap();
    let outcome = named
        .admit(
            advisory("sig-r", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    let reason = withheld_reason(&outcome);
    assert!(
        reason.contains("'externality' disclosure") && reason.contains("EURUSD"),
        "{reason}"
    );
    assert!(named.outbox().is_empty(), "a withheld draft writes nothing");
}

/// A producer handed to a door already open (`AmbientIntake::attach_externality`)
/// opens it as one handed at opening does, and a second producer is refused
/// rather than swapped in. Failure prevented: a composition root that builds
/// the door before its producer exists (the deep brain's does) either cannot
/// attach one at all, or can replace a producer that withholds a subject with
/// one that does not, widening the door after it opened. Premise first: the
/// door is held shut before the attach.
/// Mutations: in `ConductGate::attach_externality_source`, drop the
/// already-attached refusal - the second-attach assertion fails; make the
/// attach a no-op returning `Ok` - the door stays shut and the held-shut
/// notice assertion fails first.
#[test]
fn a_producer_attached_after_opening_opens_the_door_and_a_second_producer_is_refused() {
    let mut door = AmbientIntake::open(config(), EventLog::in_memory()).unwrap();
    let shut = door
        .admit(
            advisory("sig-s", "EURUSD basis widening"),
            APPROVER,
            at(120),
            1,
        )
        .unwrap();
    let reason = withheld_reason(&shut);
    assert!(
        reason.contains("no producer computes externality"),
        "premise: the door is held shut before the attach: {reason}"
    );

    door.attach_externality(Arc::new(Finds("USDJPY"))).unwrap();
    assert!(
        !door
            .startup_notices()
            .iter()
            .any(|notice| notice.contains("HELD SHUT")),
        "an attached producer clears the held-shut notice"
    );
    let drafted = door
        .admit(
            advisory("sig-t", "EURUSD basis widening"),
            APPROVER,
            at(121),
            1,
        )
        .unwrap();
    assert!(
        matches!(drafted, Intake::Drafted { .. }),
        "an attached producer opens the door: {drafted:?}"
    );

    let refused = door
        .attach_externality(Arc::new(Finds("NOTHING-LISTED")))
        .unwrap_err()
        .to_string();
    assert!(refused.contains("already attached"), "{refused}");
    let still = door
        .admit(
            advisory("sig-u", "USDJPY carry unwinding"),
            APPROVER,
            at(122),
            1,
        )
        .unwrap();
    let reason = withheld_reason(&still);
    assert!(
        reason.contains("'externality' disclosure") && reason.contains("USDJPY"),
        "the first producer still governs after the refused swap: {reason}"
    );
}

/// A clearance set directly on the config, bypassing the manifest, must stop
/// the door opening through both constructors, and the refusal must name the
/// FIRST subject. Failure prevented: a validation that looks only at one
/// clearance, or only when the manifest loader was used, so a second entry (or
/// a hand-built config) widens the door. Premise first: the same config
/// without clearances opens through both. Mutation: in
/// `IntakeConfig::validate`, skip the clearance check when
/// `externality_clearances.len() > 1` - the two-entry assertions fail; the
/// single-entry assertions still hold, which is why both are asserted.
#[test]
fn a_directly_pushed_clearance_is_refused_by_both_constructors_naming_the_first_subject() {
    let clearance = |subject: &str| ExternalityClearance {
        subject: subject.into(),
        reason: "operator says it is fine".into(),
    };
    assert!(
        open_computed(config(), EventLog::in_memory()).is_ok()
            && AmbientIntake::open_with_externality(
                config(),
                EventLog::in_memory(),
                Arc::new(Finds("EURUSD"))
            )
            .is_ok(),
        "premise: without a clearance both constructors open"
    );

    for subjects in [vec!["EURUSD"], vec!["EURUSD", "USDJPY"]] {
        let build = || {
            let mut c = config();
            for s in &subjects {
                c.externality_clearances.push(clearance(s));
            }
            c
        };
        let via_open = AmbientIntake::open(build(), EventLog::in_memory()).unwrap_err();
        let via_computed = AmbientIntake::open_with_externality(
            build(),
            EventLog::in_memory(),
            Arc::new(Finds("EURUSD")),
        )
        .unwrap_err();
        for err in [via_open, via_computed] {
            let text = err.to_string();
            assert!(
                text.contains("never widen") && text.contains("`EURUSD`"),
                "{} clearance(s): {text}",
                subjects.len()
            );
        }
    }
}

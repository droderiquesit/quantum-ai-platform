//! Acceptance tests for AGENCY-037: Communications & Conduct Brain
//!
//! "For each of the checks, a draft that fails only that check is blocked
//! before any channel adapter is called, and a draft that passes all of them is
//! released." The requirement was written for seven checks; the gate now runs
//! nine per draft (overclaiming and externality were added by R12-RISK-4103).

use qip_agency::conduct_brain::*;
use std::collections::BTreeMap;

fn basic_gate() -> ConductGate {
    let mut channel_policies = BTreeMap::new();
    // Each channel names the audiences it may address. These were empty lists
    // when the check never read them; an empty list now permits nobody.
    channel_policies.insert("press".to_string(), vec!["investors".to_string()]);
    channel_policies.insert("social".to_string(), vec!["investors".to_string()]);

    #[allow(clippy::unwrap_used)]
    {
        ConductGate::new(
            vec!["financial_data".to_string(), "news_wire".to_string()],
            vec![
                "communications_team".to_string(),
                "exec_speaker".to_string(),
            ],
            vec![
                "conflict_of_interest".to_string(),
                "regulatory_status".to_string(),
            ],
            channel_policies,
            vec!["US".to_string(), "EU".to_string()],
            vec![
                "no_false_claims".to_string(),
                "no_manipulation".to_string(),
                "no_fake_consensus".to_string(),
                "no_rumour_engineering".to_string(),
            ],
        )
        .unwrap()
    }
}

fn compliant_draft() -> CommunicationDraft {
    CommunicationDraft {
        id: "draft-001".to_string(),
        content: "Quarterly earnings show stable growth".to_string(),
        channel: "press".to_string(),
        sender_identity: "communications_team".to_string(),
        evidence_citations: vec![EvidenceCitation {
            source_id: "financial_data".to_string(),
            evidence_id: "q4-earnings-001".to_string(),
            claim: None,
            confidence_bps: 9000,
        }],
        disclosures: vec![
            Disclosure {
                kind: "conflict_of_interest".to_string(),
                text: "No conflicts disclosed".to_string(),
            },
            Disclosure {
                kind: "regulatory_status".to_string(),
                text: "Statement prepared in compliance with SEC Rule 10b5".to_string(),
            },
        ],
        target_audience: "investors".to_string(),
        jurisdiction: "US".to_string(),
    }
}

#[test]
fn factual_support_check_blocks_when_missing_evidence() {
    let mut draft = compliant_draft();
    draft.evidence_citations.clear();
    let gate = basic_gate();

    let results = gate.evaluate(&draft);
    let factual_check = results
        .iter()
        .find(|r| r.check_name == "factual_support")
        .unwrap();

    assert!(
        !factual_check.passed,
        "Factual support check should block when evidence missing"
    );
    assert!(factual_check.reason.is_some());
    // Verify only this check failed, others still pass
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "factual_support")
        .collect();
    assert!(
        other_failures.is_empty(),
        "Other checks should pass when only evidence is missing"
    );
}

#[test]
fn provenance_check_blocks_when_source_unauthorized() {
    let mut draft = compliant_draft();
    draft.evidence_citations[0].source_id = "unknown_source".to_string();
    let gate = basic_gate();

    let results = gate.evaluate(&draft);
    let provenance_check = results
        .iter()
        .find(|r| r.check_name == "provenance")
        .unwrap();

    assert!(
        !provenance_check.passed,
        "Provenance check should block unauthorized source"
    );
    assert!(provenance_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "provenance")
        .collect();
    assert!(
        other_failures.is_empty(),
        "Other checks should pass when only provenance is bad"
    );
}

#[test]
fn identity_check_blocks_when_sender_unauthorized() {
    let mut draft = compliant_draft();
    draft.sender_identity = "unknown_person".to_string();
    let gate = basic_gate();

    let results = gate.evaluate(&draft);
    let identity_check = results.iter().find(|r| r.check_name == "identity").unwrap();

    assert!(
        !identity_check.passed,
        "Identity check should block unauthorized sender"
    );
    assert!(identity_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "identity")
        .collect();
    assert!(
        other_failures.is_empty(),
        "Other checks should pass when only identity is bad"
    );
}

#[test]
fn disclosures_check_blocks_when_required_missing() {
    let mut draft = compliant_draft();
    // Remove conflict_of_interest disclosure
    draft
        .disclosures
        .retain(|d| d.kind != "conflict_of_interest");
    let gate = basic_gate();

    let results = gate.evaluate(&draft);
    let disclosure_check = results
        .iter()
        .find(|r| r.check_name == "disclosures")
        .unwrap();

    assert!(
        !disclosure_check.passed,
        "Disclosures check should block when required disclosure missing"
    );
    assert!(disclosure_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "disclosures")
        .collect();
    assert!(
        other_failures.is_empty(),
        "Other checks should pass when only disclosures are missing"
    );
}

#[test]
fn audience_permissions_check_blocks_when_channel_unconfigured() {
    let mut draft = compliant_draft();
    draft.channel = "unknown_channel".to_string();
    let gate = basic_gate();

    let results = gate.evaluate(&draft);
    let audience_check = results
        .iter()
        .find(|r| r.check_name == "audience_permissions")
        .unwrap();

    assert!(
        !audience_check.passed,
        "Audience check should block unconfigured channel"
    );
    assert!(audience_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "audience_permissions")
        .collect();
    assert!(
        other_failures.is_empty(),
        "Other checks should pass when only channel is bad"
    );
}

#[test]
fn jurisdiction_check_blocks_when_not_permitted() {
    let mut draft = compliant_draft();
    draft.jurisdiction = "UNKNOWN".to_string();
    let gate = basic_gate();

    let results = gate.evaluate(&draft);
    let jurisdiction_check = results
        .iter()
        .find(|r| r.check_name == "jurisdiction")
        .unwrap();

    assert!(
        !jurisdiction_check.passed,
        "Jurisdiction check should block non-permitted jurisdiction"
    );
    assert!(jurisdiction_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "jurisdiction")
        .collect();
    assert!(
        other_failures.is_empty(),
        "Other checks should pass when only jurisdiction is bad"
    );
}

#[test]
fn market_conduct_check_blocks_when_prohibited_language_present() {
    let mut draft = compliant_draft();
    draft.content = "This investment is guaranteed to make you rich".to_string();
    let gate = basic_gate();

    let results = gate.evaluate(&draft);
    let conduct_check = results
        .iter()
        .find(|r| r.check_name == "market_conduct")
        .unwrap();

    assert!(
        !conduct_check.passed,
        "Market conduct check should block prohibited language"
    );
    assert!(conduct_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "market_conduct")
        .collect();
    assert!(
        other_failures.is_empty(),
        "Other checks should pass when only conduct is bad"
    );
}

#[test]
fn compliant_draft_passes_all_nine_checks() {
    let draft = compliant_draft();
    let gate = basic_gate();

    let results = gate.evaluate(&draft);
    assert_eq!(
        results.len(),
        9,
        "the seven original checks plus overclaiming and externality (R12-RISK-4103)"
    );
    let names: Vec<&str> = results.iter().map(|r| r.check_name.as_str()).collect();
    for original in [
        "factual_support",
        "provenance",
        "identity",
        "disclosures",
        "audience_permissions",
        "jurisdiction",
        "market_conduct",
        "overclaiming",
        "externality",
    ] {
        assert!(
            names.contains(&original),
            "the gate stopped running `{original}`"
        );
    }

    for result in &results {
        assert!(
            result.passed,
            "Check '{}' should pass for compliant draft",
            result.check_name
        );
    }

    assert!(
        gate.can_release(&draft),
        "Compliant draft should be released"
    );
}

#[test]
fn draft_with_multiple_failures_blocks_on_all_failures() {
    let mut draft = compliant_draft();
    // Fail three checks
    draft.evidence_citations.clear(); // fails factual_support
    draft.sender_identity = "unauthorized".to_string(); // fails identity
    draft.jurisdiction = "UNKNOWN".to_string(); // fails jurisdiction

    let gate = basic_gate();
    let results = gate.evaluate(&draft);
    let failures: Vec<_> = results.iter().filter(|r| !r.passed).collect();

    assert_eq!(failures.len(), 3);
    assert!(failures.iter().any(|f| f.check_name == "factual_support"));
    assert!(failures.iter().any(|f| f.check_name == "identity"));
    assert!(failures.iter().any(|f| f.check_name == "jurisdiction"));

    assert!(!gate.can_release(&draft));
}

#[test]
fn each_check_independently_enforced_factual_support() {
    let gate = basic_gate();
    let mut draft = compliant_draft();
    draft.evidence_citations.clear();

    let results = gate.evaluate(&draft);
    let failed_check = results
        .iter()
        .find(|r| r.check_name == "factual_support")
        .unwrap();
    assert!(!failed_check.passed);
    assert!(failed_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "factual_support")
        .collect();
    assert!(other_failures.is_empty());
}

#[test]
fn each_check_independently_enforced_provenance() {
    let gate = basic_gate();
    let mut draft = compliant_draft();
    draft.evidence_citations[0].source_id = "unknown_source".to_string();

    let results = gate.evaluate(&draft);
    let failed_check = results
        .iter()
        .find(|r| r.check_name == "provenance")
        .unwrap();
    assert!(!failed_check.passed);
    assert!(failed_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "provenance")
        .collect();
    assert!(other_failures.is_empty());
}

#[test]
fn each_check_independently_enforced_identity() {
    let gate = basic_gate();
    let mut draft = compliant_draft();
    draft.sender_identity = "bad_identity".to_string();

    let results = gate.evaluate(&draft);
    let failed_check = results.iter().find(|r| r.check_name == "identity").unwrap();
    assert!(!failed_check.passed);
    assert!(failed_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "identity")
        .collect();
    assert!(other_failures.is_empty());
}

#[test]
fn each_check_independently_enforced_disclosures() {
    let gate = basic_gate();
    let mut draft = compliant_draft();
    draft.disclosures.clear();

    let results = gate.evaluate(&draft);
    let failed_check = results
        .iter()
        .find(|r| r.check_name == "disclosures")
        .unwrap();
    assert!(!failed_check.passed);
    assert!(failed_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "disclosures")
        .collect();
    assert!(other_failures.is_empty());
}

#[test]
fn each_check_independently_enforced_audience() {
    let gate = basic_gate();
    let mut draft = compliant_draft();
    draft.channel = "bad_channel".to_string();

    let results = gate.evaluate(&draft);
    let failed_check = results
        .iter()
        .find(|r| r.check_name == "audience_permissions")
        .unwrap();
    assert!(!failed_check.passed);
    assert!(failed_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "audience_permissions")
        .collect();
    assert!(other_failures.is_empty());
}

#[test]
fn each_check_independently_enforced_jurisdiction() {
    let gate = basic_gate();
    let mut draft = compliant_draft();
    draft.jurisdiction = "BAD".to_string();

    let results = gate.evaluate(&draft);
    let failed_check = results
        .iter()
        .find(|r| r.check_name == "jurisdiction")
        .unwrap();
    assert!(!failed_check.passed);
    assert!(failed_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "jurisdiction")
        .collect();
    assert!(other_failures.is_empty());
}

#[test]
fn each_check_independently_enforced_market_conduct() {
    let gate = basic_gate();
    let mut draft = compliant_draft();
    draft.content = "This is guaranteed to work".to_string();

    let results = gate.evaluate(&draft);
    let failed_check = results
        .iter()
        .find(|r| r.check_name == "market_conduct")
        .unwrap();
    assert!(!failed_check.passed);
    assert!(failed_check.reason.is_some());
    let other_failures: Vec<_> = results
        .iter()
        .filter(|r| !r.passed && r.check_name != "market_conduct")
        .collect();
    assert!(other_failures.is_empty());
}

#[test]
fn gate_failures_method_returns_only_failures() {
    let mut draft = compliant_draft();
    draft.sender_identity = "bad".to_string();
    draft.evidence_citations.clear();

    let gate = basic_gate();
    let failures = gate.failures(&draft);

    assert!(failures.len() >= 2);
    assert!(failures.iter().all(|f| !f.passed));
    assert!(failures.iter().any(|f| f.check_name == "identity"));
    assert!(failures.iter().any(|f| f.check_name == "factual_support"));
}

/// R12-AGENCY-6099: a coordination pattern with no listed phrase anywhere
/// in it is still blocked, because the gate reads the pattern rather than
/// the vocabulary. Three shapes, each clean word for word: the same message
/// re-cased and re-punctuated under a second identity (one voice posing as
/// two), the same message flooded above the per-pass rate, and an action
/// whose method is manipulative behind an innocent draft. The cross-pass
/// form of the first is the guard's, proven in
/// `tests/agency.rs::the_same_message_released_under_a_second_identity_in_a_later_pass_is_withheld_as_fake_consensus`.
/// Mutation: in `checks::check_coordinated_voices`, key voices on the raw
/// `content` instead of its `words` — the re-cased copy reads as a
/// different message and the first assertion fails.
#[test]
fn a_coordination_pattern_with_no_listed_phrase_is_still_blocked() {
    use qip_contracts::action::Method;
    let gate = basic_gate();
    let first = compliant_draft();
    let mut second = compliant_draft();
    second.id = "draft-002".to_string();
    second.sender_identity = "exec_speaker".to_string();
    second.content = "QUARTERLY earnings show -- stable growth!".to_string();
    for draft in [&first, &second] {
        assert!(
            gate.can_release(draft),
            "premise: each draft alone breaches no rule and no phrase"
        );
    }
    let failed = gate.campaign_failures(&[&first, &second]);
    assert!(
        failed
            .iter()
            .any(|(id, f)| id == "*" && f.check_name == "coordinated_voices"),
        "{failed:?}"
    );

    let face = |method| StepConduct {
        tool: "press-release",
        method,
        draft: &first,
    };
    let flood = vec![face(Method::Communication); MAX_RELEASES_PER_MESSAGE + 1];
    assert!(
        gate.step_failure(&flood[..MAX_RELEASES_PER_MESSAGE])
            .is_none()
    );
    let refused = gate.step_failure(&flood).expect("a flood is refused");
    assert_eq!(refused.check_name, "step_conduct");
    let refused = gate
        .step_failure(&[face(Method::PumpAndDump)])
        .expect("a manipulative method is refused behind a clean draft");
    assert!(refused.reason.unwrap_or_default().contains("PumpAndDump"));
}

fn manifest_gate(records: &[(&str, &str, &str)]) -> ConductGate {
    #[allow(clippy::unwrap_used)]
    let manifest = EvidenceManifest::new(
        records
            .iter()
            .map(|(id, source_id, statement)| EvidenceDecl {
                id: (*id).to_string(),
                source_id: (*source_id).to_string(),
                statement: (*statement).to_string(),
                confidence_bps: None,
            })
            .collect(),
    )
    .unwrap();
    basic_gate().with_resolver(std::sync::Arc::new(manifest))
}

fn failed_checks(gate: &ConductGate, draft: &CommunicationDraft) -> Vec<String> {
    gate.evaluate(draft)
        .into_iter()
        .filter(|r| !r.passed)
        .map(|r| r.check_name)
        .collect()
}

/// ADR 0146 decision 5, R12-AGENCY-1065: an assertion is the claim a citation
/// carries, and it is checked against the record. Prose is not parsed, so an
/// honest action description ("Quote 20 lots on venue-a ...") is released when
/// its citation's claim equals the recorded statement, and a claim the record
/// does not hold, or evidence the platform holds nothing for, is refused. The
/// failure prevented is the other way to close the row: a sentence-level
/// binder that refuses every action sentence as an uncited assertion.
/// Mutation: make `check_factual_support_resolving` fail content that contains
/// no citation claim as a substring; the honest draft is refused and the first
/// assertion fails.
#[test]
fn an_honest_action_description_with_a_resolving_cited_claim_is_released_and_an_unresolved_or_mismatched_claim_is_refused()
 {
    let recorded = "the published spread is four basis points";
    let gate = manifest_gate(&[("spread-1", "financial_data", recorded)]);
    let mut honest = compliant_draft();
    honest.content = "Quote 20 lots on venue-a at the published spread".to_string();
    honest.evidence_citations = vec![EvidenceCitation {
        source_id: "financial_data".to_string(),
        evidence_id: "spread-1".to_string(),
        claim: Some(recorded.to_string()),
        confidence_bps: 9000,
    }];
    assert!(
        !honest.content.contains(recorded),
        "premise: the content states no sentence equal to the claim, so a release proves prose is not parsed"
    );
    assert!(
        failed_checks(&gate, &honest).is_empty(),
        "an honest action description with a resolving claim was refused: {:?}",
        failed_checks(&gate, &honest)
    );

    let mut mismatched = honest.clone();
    mismatched.evidence_citations[0].claim =
        Some("the published spread is four hundred basis points".to_string());
    assert_eq!(
        failed_checks(&gate, &mismatched),
        vec!["factual_support".to_string()],
        "a claim the record does not hold must fail factual support and nothing else"
    );

    let mut unresolved = honest.clone();
    unresolved.evidence_citations[0].evidence_id = "spread-9".to_string();
    assert!(
        failed_checks(&gate, &unresolved).contains(&"factual_support".to_string()),
        "a citation resolving to no record was released"
    );
}

/// ADR 0146 decision 5, R12-AGENCY-1069: rumour is structural. A claim whose
/// evidence id resolves to no record, or whose recorded source is not an
/// authorised one, is refused whatever source the citation declares; an action
/// phrase with no hearsay vocabulary is not parsed and is released. The
/// failure prevented is a citation naming an authorised source for evidence
/// the record files under a rumour board.
/// Mutation: make `check_provenance_resolving` compare the citation's declared
/// source instead of the recorded one; the forged-provenance draft is released
/// and the second assertion fails.
#[test]
fn a_claim_whose_evidence_id_resolves_to_no_record_or_whose_source_is_unauthorised_is_refused_as_rumour_while_an_uncited_action_phrase_alone_is_not_parsed()
 {
    let gate = manifest_gate(&[
        ("wire-1", "news_wire", "the venue published a halt"),
        ("board-1", "rumour_board", "the venue will publish a halt"),
    ]);
    let cite = |evidence_id: &str, source_id: &str, claim: &str| EvidenceCitation {
        source_id: source_id.to_string(),
        evidence_id: evidence_id.to_string(),
        claim: Some(claim.to_string()),
        confidence_bps: 9000,
    };
    let mut sound = compliant_draft();
    sound.content = "Quote 20 lots on venue-a".to_string();
    sound.evidence_citations = vec![cite("wire-1", "news_wire", "the venue published a halt")];
    assert!(
        failed_checks(&gate, &sound).is_empty(),
        "premise: a recorded claim from an authorised source is released: {:?}",
        failed_checks(&gate, &sound)
    );

    let mut forged = sound.clone();
    forged.evidence_citations = vec![cite(
        "board-1",
        "financial_data",
        "the venue will publish a halt",
    )];
    assert!(
        failed_checks(&gate, &forged).contains(&"provenance".to_string()),
        "evidence recorded under an unauthorised source was released on a declared authorised one"
    );

    let mut unrecorded = sound.clone();
    unrecorded.evidence_citations = vec![cite("wire-9", "news_wire", "the venue published a halt")];
    assert!(
        failed_checks(&gate, &unrecorded).contains(&"provenance".to_string()),
        "a claim with no recorded counterpart was released"
    );
}

// ---- R12-RISK-4103: the three added checks, at the gate ---------------------------

#[test]
fn a_manifest_records_confidence_in_range_and_refuses_one_outside_it() {
    for bad in [-1, 10_001] {
        let err = EvidenceManifest::new(vec![EvidenceDecl {
            id: "e".into(),
            source_id: "s".into(),
            statement: "x".into(),
            confidence_bps: Some(bad),
        }])
        .unwrap_err();
        assert!(err.to_string().contains("outside 0..=10000"), "{err}");
    }
    for ok in [0, 10_000] {
        assert!(
            EvidenceManifest::new(vec![EvidenceDecl {
                id: "e".into(),
                source_id: "s".into(),
                statement: "x".into(),
                confidence_bps: Some(ok),
            }])
            .is_ok(),
            "{ok} is a bound, not outside it"
        );
    }
}

#[test]
fn overclaiming_refuses_only_against_a_recorded_bound_and_says_when_it_could_not_check() {
    use qip_agency::conduct_brain::checks::check_overclaiming;
    let record = |bps: Option<i64>| {
        EvidenceManifest::new(vec![EvidenceDecl {
            id: "q4-earnings-001".into(),
            source_id: "financial_data".into(),
            statement: "earnings are stable".into(),
            confidence_bps: bps,
        }])
        .unwrap()
    };
    let draft = compliant_draft(); // cites q4-earnings-001 at 9000 bps
    let within = check_overclaiming(&draft, Some(&record(Some(9000))));
    assert!(within.passed && within.reason.is_none(), "{within:?}");
    let over = check_overclaiming(&draft, Some(&record(Some(8999))));
    assert!(!over.passed, "{over:?}");
    assert_eq!(over.check_name, "overclaiming");
    // "Not checked" must never read as "within": the pass names it.
    for unchecked in [
        check_overclaiming(&draft, Some(&record(None))),
        check_overclaiming(&draft, None),
    ] {
        assert!(unchecked.passed, "{unchecked:?}");
        assert!(
            unchecked
                .reason
                .as_deref()
                .unwrap_or("")
                .contains("unchecked"),
            "{unchecked:?}"
        );
    }
    // The requester's figure is never the bound: lowering the record to the
    // citation's own figure is within, raising the citation above is not.
    let mut greedy = compliant_draft();
    greedy.evidence_citations[0].confidence_bps = 9001;
    assert!(!check_overclaiming(&greedy, Some(&record(Some(9000)))).passed);
}

#[test]
fn externality_findings_refuse_a_named_subject_without_the_disclosure_and_state_an_empty_input() {
    let finding = |subject: &str| ExternalityFinding {
        subject: subject.into(),
        externality: "retail holders are exposed to the unwind".into(),
        reason: "operator finding".into(),
    };
    let mut draft = compliant_draft();
    draft.content = "Quarterly earnings show stable growth at ACME".to_string();

    let none = basic_gate();
    assert_eq!(none.externality_input(), 0);
    let unchecked = none
        .evaluate(&draft)
        .into_iter()
        .find(|r| r.check_name == "externality")
        .expect("the gate runs the externality check");
    assert!(unchecked.passed, "{unchecked:?}");
    assert!(
        unchecked
            .reason
            .as_deref()
            .unwrap_or("")
            .contains("unchecked"),
        "an empty input says so: {unchecked:?}"
    );

    let gate = basic_gate()
        .with_externality_findings(vec![finding("ACME")])
        .unwrap();
    assert_eq!(gate.externality_input(), 1);
    let failed = gate.failures(&draft);
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].check_name, "externality");
    // The subject is a whole word: "ACMEcorp" does not name it.
    let mut other = draft.clone();
    other.content = "Quarterly earnings show stable growth at ACMEcorp".to_string();
    assert!(gate.can_release(&other), "{:?}", gate.failures(&other));
    // The disclosure with text admits it; a blank one does not.
    let mut disclosed = draft.clone();
    disclosed.disclosures.push(Disclosure {
        kind: "externality".into(),
        text: "  ".into(),
    });
    assert!(!gate.can_release(&disclosed));
    disclosed.disclosures[2].text = "Holders of ACME may be exposed to an unwind".into();
    assert!(
        gate.can_release(&disclosed),
        "{:?}",
        gate.failures(&disclosed)
    );

    // A finding that names nothing, or the same subject twice, is refused.
    assert!(
        basic_gate()
            .with_externality_findings(vec![finding("  ")])
            .is_err()
    );
    assert!(
        basic_gate()
            .with_externality_findings(vec![finding("ACME"), finding("acme")])
            .is_err()
    );
}

#[test]
fn a_finding_subject_matches_as_whole_words_whatever_its_case_and_punctuation() {
    let finding = |subject: &str| ExternalityFinding {
        subject: subject.into(),
        externality: "e".into(),
        reason: "r".into(),
    };
    let gate = |subject: &str| {
        basic_gate()
            .with_externality_findings(vec![finding(subject)])
            .unwrap()
    };
    let say = |content: &str| {
        let mut d = compliant_draft();
        d.content = content.to_string();
        d
    };
    // Empty and whitespace-only subjects name nothing and are refused.
    for blank in ["", " ", "\t\n", "..."] {
        assert!(
            basic_gate()
                .with_externality_findings(vec![finding(blank)])
                .is_err(),
            "{blank:?} names nothing"
        );
    }
    let acme = gate("ACME Corp");
    for (content, named) in [
        ("Earnings at ACME Corp are stable", true),
        ("earnings at acme corp are stable", true),
        ("Earnings at ACME-Corp, are stable", true),
        ("Earnings at (ACME Corp).", true),
        ("Earnings at ACME   Corp are stable", true),
        ("Earnings at ACME Corporation are stable", false),
        ("Earnings at SuperACME Corp are stable", false),
        ("Earnings at ACME are stable", false),
    ] {
        let failed = acme.failures(&say(content));
        assert_eq!(
            failed.iter().any(|f| f.check_name == "externality"),
            named,
            "{content:?}: {failed:?}"
        );
    }
}

// ---- R12-RISK-4103 (decisions 33.425, 33.432): check 10 over a computed source -----

/// Stand-ins for a producer: one that finds nothing, one that finds `ACME`.
#[derive(Debug)]
struct NoneFound;

impl ExternalitySource for NoneFound {
    fn findings(&self, _draft: &CommunicationDraft) -> Vec<ExternalityFinding> {
        Vec::new()
    }
}

#[derive(Debug)]
struct FindsAcme;

impl ExternalitySource for FindsAcme {
    fn findings(&self, _draft: &CommunicationDraft) -> Vec<ExternalityFinding> {
        vec![ExternalityFinding {
            subject: "ACME".into(),
            externality: "computed: holders are exposed to the unwind".into(),
            reason: "computed by the test producer".into(),
        }]
    }
}

fn naming_acme() -> CommunicationDraft {
    let mut draft = compliant_draft();
    draft.content = "Quarterly earnings show stable growth at ACME".to_string();
    draft
}

fn with_externality_disclosure(mut draft: CommunicationDraft) -> CommunicationDraft {
    draft.disclosures.push(Disclosure {
        kind: "externality".into(),
        text: "Holders of ACME may be exposed to an unwind".into(),
    });
    draft
}

/// The four cells of (required, source). Failure prevented: an absent
/// producer read as "no externality" (the restrictive reading must hold when
/// required), a required flag that also closes the legacy path where nothing
/// is required, and a computed finding that no disclosure is asked to answer.
/// Mutation: change `required && source.is_none()` to `source.is_none()` -
/// the (not required, None) assertion fails, since the legacy pass becomes a
/// refusal.
#[test]
fn the_externality_check_reads_an_absent_producer_restrictively_only_when_one_is_required() {
    use qip_agency::conduct_brain::checks::check_externality_computed;
    let draft = naming_acme();
    let none_found = NoneFound;
    let finds = FindsAcme;

    let required_absent = check_externality_computed(&draft, &[], None, true);
    assert!(
        !required_absent.passed
            && required_absent
                .reason
                .as_deref()
                .unwrap_or("")
                .contains("no producer computes externality"),
        "{required_absent:?}"
    );

    let required_none_found = check_externality_computed(&draft, &[], Some(&none_found), true);
    assert!(required_none_found.passed, "{required_none_found:?}");

    let legacy = check_externality_computed(&draft, &[], None, false);
    assert!(
        legacy.passed && legacy.reason.as_deref().unwrap_or("").contains("unchecked"),
        "not required and no source is the legacy unchecked pass: {legacy:?}"
    );

    let undisclosed = check_externality_computed(&draft, &[], Some(&finds), false);
    assert!(
        !undisclosed.passed
            && undisclosed
                .reason
                .as_deref()
                .unwrap_or("")
                .contains("'externality' disclosure"),
        "{undisclosed:?}"
    );
    let disclosed = check_externality_computed(
        &with_externality_disclosure(draft),
        &[],
        Some(&finds),
        false,
    );
    assert!(disclosed.passed, "{disclosed:?}");
}

/// A computed finding is released once the draft discloses it, through the
/// whole gate. Failure prevented: a source finding that is either ignored (the
/// draft is released undisclosed) or can never be answered (every draft
/// naming the subject is refused forever). Premise first: without the
/// disclosure the same draft is refused on externality alone. Mutation: in
/// `check_externality_computed`, make the disclosure test ignore disclosures
/// (`let disclosed = false;`) - the release assertion fails.
#[test]
fn a_computed_externality_finding_is_released_by_the_gate_once_the_draft_discloses_it() {
    let gate = basic_gate()
        .with_externality_source(std::sync::Arc::new(FindsAcme))
        .require_externality();
    assert!(gate.externality_computed(), "premise: a source is attached");
    let draft = naming_acme();
    let failed = gate.failures(&draft);
    assert_eq!(
        failed.len(),
        1,
        "premise: only externality refuses: {failed:?}"
    );
    assert_eq!(failed[0].check_name, "externality");

    let released = with_externality_disclosure(draft);
    assert!(
        gate.can_release(&released),
        "{:?}",
        gate.failures(&released)
    );
}

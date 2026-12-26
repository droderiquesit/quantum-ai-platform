//! R13-REASON-11034: proposals cite evidence ids, contradictions are surfaced
//! and remove decision authority, and a model-supplied number is rejected by
//! the workspace NumericGuard.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use qip_frontier_ai::grounding::{
    EvidenceGraph, EvidenceRecord, GroundedProposal, Polarity, validate_model_answer,
    validate_proposal,
};
use serde_json::json;

fn record(id: &str, topic: &str, polarity: Polarity) -> EvidenceRecord {
    EvidenceRecord {
        id: id.to_string(),
        topic: topic.to_string(),
        claim: format!("claim recorded by {id}"),
        polarity,
        source: format!("source-of-{id}"),
    }
}

fn proposal(ids: &[&str], uncertainty: &str) -> GroundedProposal {
    GroundedProposal {
        id: "proposal-1".into(),
        topic: "issuer-default-risk".into(),
        summary: "the issuer's default risk has fallen".into(),
        evidence_ids: ids.iter().map(|id| (*id).to_string()).collect(),
        uncertainty: uncertainty.to_string(),
    }
}

#[test]
fn a_proposal_without_evidence_ids_is_rejected() {
    let mut graph = EvidenceGraph::new();
    graph
        .insert(record("ev-1", "issuer-default-risk", Polarity::Supports))
        .expect("a valid record");
    assert_eq!(graph.len(), 1, "premise: the graph holds evidence");

    let error = validate_proposal(&proposal(&[], "confidence is low"), &graph)
        .expect_err("a proposal with no cited evidence has no decision authority");
    assert!(
        error.to_string().contains("no supporting evidence"),
        "the refusal must state that the claim has no authority: {error}"
    );
}

#[test]
fn a_proposal_citing_evidence_not_in_the_graph_is_rejected() {
    let graph = EvidenceGraph::new();
    let error = validate_proposal(&proposal(&["ev-missing"], "uncertain"), &graph)
        .expect_err("an unknown evidence id cannot support a proposal");
    assert!(
        error.to_string().contains("ev-missing"),
        "the refusal must name the unknown evidence id: {error}"
    );
}

#[test]
fn a_contradiction_in_the_evidence_is_surfaced_and_removes_decision_authority() {
    let mut contested = EvidenceGraph::new();
    contested
        .insert(record(
            "ev-support",
            "issuer-default-risk",
            Polarity::Supports,
        ))
        .expect("a valid record");
    contested
        .insert(record(
            "ev-oppose",
            "issuer-default-risk",
            Polarity::Opposes,
        ))
        .expect("a valid record");
    assert_eq!(contested.len(), 2, "premise: both sides exist");

    let report = validate_proposal(
        &proposal(&["ev-support", "ev-oppose"], "two sources disagree"),
        &contested,
    )
    .expect("a contested proposal is validated and its contradiction reported");
    assert_eq!(
        report.contradictions.len(),
        1,
        "the contradiction must be surfaced, never hidden"
    );
    let contradiction = &report.contradictions[0];
    assert_eq!(contradiction.topic, "issuer-default-risk");
    assert_eq!(contradiction.supporting, vec!["ev-support".to_string()]);
    assert_eq!(contradiction.opposing, vec!["ev-oppose".to_string()]);
    assert!(
        !report.decision_authority,
        "a claim with an unresolved contradiction has no decision authority"
    );
    assert_eq!(report.cited.len(), 2);
    assert_eq!(report.uncertainty, "two sources disagree");

    let mut agreed = EvidenceGraph::new();
    agreed
        .insert(record("ev-only", "issuer-default-risk", Polarity::Supports))
        .expect("a valid record");
    let clear_report = validate_proposal(&proposal(&["ev-only"], "single source"), &agreed)
        .expect("an uncontested proposal validates");
    assert!(clear_report.contradictions.is_empty());
    assert!(
        clear_report.decision_authority,
        "a cited, uncontested proposal carries decision authority"
    );
}

#[test]
fn a_model_supplied_number_is_rejected_by_numeric_guard() {
    let contaminated = json!({
        "claim": "the issuer is safe",
        "price_target": 101.25
    });
    let error = validate_model_answer(&contaminated)
        .expect_err("a numeric value in model output must be rejected");
    assert!(
        error.to_string().contains("numeric"),
        "the refusal must name the numeric provenance boundary: {error}"
    );
    assert_eq!(
        qip_ai::NumericGuard::find_numbers(&contaminated),
        vec!["price_target".to_string()],
        "NumericGuard must find exactly the model-supplied number"
    );

    let clean = json!({
        "claim": "the issuer is safe",
        "reasoning": "cash flow improved"
    });
    validate_model_answer(&clean).expect("text-only model output is permitted");
}

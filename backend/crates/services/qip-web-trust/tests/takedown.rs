//! R13-GOV-11051: takedown, correction and opt-out propagate to derived knowledge.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Error, Timestamp};
use qip_web_trust::takedown::{
    AuditAction, KnowledgeGraph, KnowledgeNode, NodeKind, NodeStatus, RemovalRequest, RequestKind,
};
use std::collections::BTreeSet;

fn node(
    id: &str,
    kind: NodeKind,
    sources: &[&str],
    dependencies: &[&str],
    content: &str,
) -> KnowledgeNode {
    KnowledgeNode {
        id: id.to_string(),
        kind,
        source_ids: sources.iter().map(|s| (*s).to_string()).collect(),
        dependencies: dependencies.iter().map(|d| (*d).to_string()).collect(),
        status: NodeStatus::Active,
        content: content.to_string(),
    }
}

fn request(id: &str, kind: RequestKind, source_id: &str) -> RemovalRequest {
    RemovalRequest {
        id: id.to_string(),
        kind,
        source_id: source_id.to_string(),
        reason: "rights request recorded".to_string(),
        received_at: Timestamp::from_secs(80_000),
    }
}

fn graph() -> KnowledgeGraph {
    let mut graph = KnowledgeGraph::new();
    graph
        .insert_node(node(
            "e1",
            NodeKind::Evidence,
            &["src-a"],
            &[],
            "filing from src-a",
        ))
        .unwrap();
    graph
        .insert_node(node(
            "e2",
            NodeKind::Evidence,
            &["src-b"],
            &[],
            "filing from src-b",
        ))
        .unwrap();
    graph
        .insert_node(node(
            "f1",
            NodeKind::Feature,
            &["src-a"],
            &["e1"],
            "feature only from src-a",
        ))
        .unwrap();
    graph
        .insert_node(node(
            "f2",
            NodeKind::Feature,
            &["src-a", "src-b"],
            &["e1", "e2"],
            "feature from src-a and src-b",
        ))
        .unwrap();
    graph
        .insert_node(node(
            "b1",
            NodeKind::Belief,
            &["src-a"],
            &["f1"],
            "belief from f1",
        ))
        .unwrap();
    graph
        .insert_node(node(
            "w1",
            NodeKind::WorldModelClaim,
            &["src-a", "src-b"],
            &["f2"],
            "world claim from f2",
        ))
        .unwrap();
    graph
        .insert_node(node(
            "b2",
            NodeKind::Belief,
            &["src-a", "src-b"],
            &["f2"],
            "belief from f2",
        ))
        .unwrap();
    graph
}

#[test]
fn removing_a_source_marks_every_dependent_node_and_leaves_an_audit_trail() {
    let mut graph = graph();
    assert_eq!(graph.node_count(), 7);
    // Premise: every node starts active.
    for id in ["e1", "e2", "f1", "f2", "b1", "w1", "b2"] {
        assert_eq!(graph.node(id).unwrap().status, NodeStatus::Active);
    }

    let outcome = graph
        .process_removal(&request("req-1", RequestKind::Takedown, "src-a"))
        .unwrap();
    assert_eq!(outcome.evidence_flagged, vec!["e1".to_string()]);
    assert_eq!(
        outcome.withdrawn,
        vec!["b1".to_string(), "f1".to_string()],
        "nodes that cannot stand without src-a are withdrawn"
    );
    assert_eq!(
        outcome.rebuilt,
        vec!["b2".to_string(), "f2".to_string(), "w1".to_string()],
        "nodes with remaining support from src-b are rebuilt"
    );
    assert_eq!(outcome.audit_entries, 6);

    let status = |id: &str| graph.node(id).unwrap().status;
    assert_eq!(status("e1"), NodeStatus::Flagged);
    assert_eq!(status("f1"), NodeStatus::Withdrawn);
    assert_eq!(status("b1"), NodeStatus::Withdrawn);
    assert_eq!(status("f2"), NodeStatus::Rebuilt);
    assert_eq!(status("w1"), NodeStatus::Rebuilt);
    assert_eq!(status("b2"), NodeStatus::Rebuilt);
    assert_eq!(
        status("e2"),
        NodeStatus::Active,
        "evidence from the other source is untouched"
    );
    for id in ["f1", "f2", "b1", "w1", "b2"] {
        assert_ne!(
            status(id),
            NodeStatus::Active,
            "derived node `{id}` was left active after its source was removed"
        );
    }
    assert!(
        graph
            .node("f2")
            .unwrap()
            .content
            .ends_with("[rebuilt without source src-a]"),
        "the rebuilt node records that it was rebuilt without the removed source"
    );
    assert!(
        graph
            .node("w1")
            .unwrap()
            .content
            .ends_with("[rebuilt without source src-a]")
    );

    let audit = graph.audit();
    assert_eq!(audit.len(), 6);
    assert!(audit.iter().all(|entry| entry.request_id == "req-1"));
    assert!(audit.iter().all(|entry| entry.source_id == "src-a"));
    assert!(
        audit
            .iter()
            .all(|entry| entry.request_kind == RequestKind::Takedown)
    );
    let entry = |node_id: &str| {
        audit
            .iter()
            .find(|entry| entry.node_id == node_id)
            .unwrap_or_else(|| panic!("no audit entry for {node_id}"))
    };
    assert_eq!(entry("e1").action, AuditAction::EvidenceFlagged);
    assert_eq!(entry("f1").action, AuditAction::DerivedWithdrawn);
    assert_eq!(entry("b1").action, AuditAction::DerivedWithdrawn);
    assert_eq!(entry("f2").action, AuditAction::DerivedRebuilt);
    assert_eq!(entry("w1").action, AuditAction::DerivedRebuilt);
    assert_eq!(entry("b2").action, AuditAction::DerivedRebuilt);
}

#[test]
fn a_correction_and_an_opt_out_propagate_and_record_their_request_kind() {
    for kind in [RequestKind::Correction, RequestKind::OptOut] {
        let mut graph = KnowledgeGraph::new();
        graph
            .insert_node(node(
                "ev",
                NodeKind::Evidence,
                &["src-c"],
                &[],
                "evidence from src-c",
            ))
            .unwrap();
        graph
            .insert_node(node(
                "claim",
                NodeKind::WorldModelClaim,
                &["src-c"],
                &["ev"],
                "claim derived from ev",
            ))
            .unwrap();
        let outcome = graph
            .process_removal(&request("req-kind", kind, "src-c"))
            .unwrap();
        assert_eq!(outcome.evidence_flagged, vec!["ev".to_string()]);
        assert!(
            outcome.withdrawn.contains(&"claim".to_string()),
            "{kind:?} must withdraw the dependent claim"
        );
        assert_eq!(graph.node("claim").unwrap().status, NodeStatus::Withdrawn);
        assert!(
            graph.audit().iter().all(|entry| entry.request_kind == kind),
            "audit entries record the request kind {kind:?}"
        );
        assert_eq!(graph.audit().len(), 2);
    }
}

#[test]
fn a_missing_dependency_and_a_cycle_are_refused_so_propagation_cannot_miss_a_node() {
    let mut graph = KnowledgeGraph::new();
    let missing = graph
        .insert_node(node(
            "bad",
            NodeKind::Feature,
            &["src-a"],
            &["does-not-exist"],
            "orphan",
        ))
        .expect_err("a node with a missing dependency is refused");
    assert!(matches!(missing, Error::Invalid(_)));

    graph
        .insert_node(node("root", NodeKind::Evidence, &["src-a"], &[], "root"))
        .unwrap();
    graph
        .insert_node(node(
            "child",
            NodeKind::Feature,
            &["src-a"],
            &["root"],
            "child",
        ))
        .unwrap();
    // A dependency pointing back at a later node cannot be inserted without
    // the cycle check; inserting a self-dependent node is refused outright.
    let self_cycle = graph
        .insert_node(node(
            "self-loop",
            NodeKind::Belief,
            &["src-a"],
            &["self-loop"],
            "self",
        ))
        .expect_err("a self-dependency is refused");
    assert!(matches!(self_cycle, Error::Invalid(_)));

    let unknown_source = graph
        .process_removal(&request(
            "req-missing",
            RequestKind::Takedown,
            "src-unknown",
        ))
        .expect_err("removing a source the graph never used is refused, not silently ignored");
    assert!(matches!(unknown_source, Error::NotFound(_)));
    assert!(graph.audit().is_empty());
    let sources: BTreeSet<&str> = graph
        .node("child")
        .unwrap()
        .source_ids
        .iter()
        .map(String::as_str)
        .collect();
    assert!(sources.contains("src-a"));
}

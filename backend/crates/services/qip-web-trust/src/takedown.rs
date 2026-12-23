//! Takedown, correction and opt-out propagation to derived knowledge (§42.5,
//! §35.8).
//!
//! A request marks the affected evidence and propagates through derived
//! features, beliefs and world-model claims. A derived node that can stand
//! without the removed source is rebuilt; one that cannot is withdrawn. Every
//! affected node receives an audit entry, so a derived claim cannot be left
//! silently active after its source was removed.
//!
//! The failure this prevents: deleting a source while its copied claims stay
//! in the world model, leaving the platform using data it no longer has the
//! right to use.

use qip_core::{Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Kind of a knowledge node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum NodeKind {
    /// An evidence record tied directly to sources.
    Evidence,
    /// A derived feature.
    Feature,
    /// A derived belief.
    Belief,
    /// A world-model claim derived from evidence.
    WorldModelClaim,
}

impl NodeKind {
    /// True for a node derived from other nodes.
    pub fn is_derived(self) -> bool {
        !matches!(self, Self::Evidence)
    }
}

/// Lifecycle state of a knowledge node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeStatus {
    /// In use.
    Active,
    /// Marked by a takedown, correction or opt-out request.
    Flagged,
    /// Cannot stand without the removed source.
    Withdrawn,
    /// Rebuilt from remaining support after the removed source was taken out.
    Rebuilt,
}

/// A node in the evidence-to-world-model knowledge graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeNode {
    /// Unique identifier.
    pub id: String,
    /// Kind of node.
    pub kind: NodeKind,
    /// Sources the node depends on.
    pub source_ids: BTreeSet<String>,
    /// Identifiers of nodes this node was derived from.
    pub dependencies: BTreeSet<String>,
    /// Current lifecycle state.
    pub status: NodeStatus,
    /// Content of the node.
    pub content: String,
}

/// The kind of removal request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequestKind {
    /// Remove a source or claim.
    Takedown,
    /// Correct a source or claim.
    Correction,
    /// Honor an opt-out.
    OptOut,
}

impl RequestKind {
    /// Short label used in audit entries.
    pub fn label(self) -> &'static str {
        match self {
            Self::Takedown => "takedown",
            Self::Correction => "correction",
            Self::OptOut => "opt-out",
        }
    }
}

/// A recorded takedown, correction or opt-out request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovalRequest {
    /// Unique request identifier.
    pub id: String,
    /// Kind of request.
    pub kind: RequestKind,
    /// Source to remove or mark.
    pub source_id: String,
    /// Reason recorded for the audit trail.
    pub reason: String,
    /// When the request was received.
    pub received_at: Timestamp,
}

impl RemovalRequest {
    /// Check the fields the request needs.
    pub fn validate(&self) -> Result<()> {
        for (field, value) in [
            ("id", self.id.as_str()),
            ("source_id", self.source_id.as_str()),
            ("reason", self.reason.as_str()),
        ] {
            if value.trim().is_empty() {
                return Err(Error::invalid(format!(
                    "removal request `{}` has an empty {field}",
                    self.id
                )));
            }
        }
        Ok(())
    }
}

/// The action recorded in the audit trail for one node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditAction {
    /// Evidence was flagged or marked.
    EvidenceFlagged,
    /// A derived node was rebuilt from remaining support.
    DerivedRebuilt,
    /// A derived node was withdrawn because it could not stand.
    DerivedWithdrawn,
}

impl AuditAction {
    /// Short label stored in the audit record.
    pub fn label(self) -> &'static str {
        match self {
            Self::EvidenceFlagged => "evidence_flagged",
            Self::DerivedRebuilt => "derived_rebuilt",
            Self::DerivedWithdrawn => "derived_withdrawn",
        }
    }
}

/// One audit record showing a node was acted on for a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEntry {
    /// Request that caused the action.
    pub request_id: String,
    /// Kind of the request.
    pub request_kind: RequestKind,
    /// Source removed by the request.
    pub source_id: String,
    /// Node acted on.
    pub node_id: String,
    /// Action applied to the node.
    pub action: AuditAction,
    /// When the action happened.
    pub at: Timestamp,
}

/// Summary of processing one removal request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemovalOutcome {
    /// Request identifier.
    pub request_id: String,
    /// Evidence nodes flagged.
    pub evidence_flagged: Vec<String>,
    /// Derived nodes rebuilt from remaining support.
    pub rebuilt: Vec<String>,
    /// Derived nodes withdrawn.
    pub withdrawn: Vec<String>,
    /// Number of audit entries written.
    pub audit_entries: usize,
}

/// The knowledge graph over which removal requests propagate.
#[derive(Debug, Clone, Default)]
pub struct KnowledgeGraph {
    nodes: BTreeMap<String, KnowledgeNode>,
    audit: Vec<AuditEntry>,
}

impl KnowledgeGraph {
    /// An empty graph.
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert a node and keep the graph acyclic. Dependencies must already
    /// exist, so propagation reaches every derived node.
    pub fn insert_node(&mut self, mut node: KnowledgeNode) -> Result<()> {
        if node.id.trim().is_empty() {
            return Err(Error::invalid("a knowledge node needs an id"));
        }
        if node.content.trim().is_empty() {
            return Err(Error::invalid(format!(
                "knowledge node `{}` has empty content",
                node.id
            )));
        }
        if self.nodes.contains_key(&node.id) {
            return Err(Error::invalid(format!(
                "knowledge node `{}` already exists",
                node.id
            )));
        }
        for dependency in &node.dependencies {
            if !self.nodes.contains_key(dependency) {
                return Err(Error::invalid(format!(
                    "knowledge node `{}` depends on `{dependency}`, which is not in the graph",
                    node.id
                )));
            }
            if self.depends_on(dependency, &node.id) {
                return Err(Error::invalid(format!(
                    "adding `{}` would create a dependency cycle through `{dependency}`",
                    node.id
                )));
            }
        }
        if !node.kind.is_derived() && !node.dependencies.is_empty() {
            return Err(Error::invalid(format!(
                "evidence node `{}` is a root and cannot depend on other nodes",
                node.id
            )));
        }
        node.status = NodeStatus::Active;
        self.nodes.insert(node.id.clone(), node);
        Ok(())
    }

    /// Read a node.
    pub fn node(&self, id: &str) -> Option<&KnowledgeNode> {
        self.nodes.get(id)
    }

    /// Number of nodes in the graph.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// All audit entries recorded so far.
    pub fn audit(&self) -> &[AuditEntry] {
        &self.audit
    }

    /// Process a takedown, correction or opt-out request.
    ///
    /// Every evidence node naming the source is flagged, then every derived
    /// node that depends on it (directly or through another affected node) is
    /// either rebuilt from remaining active or rebuilt support, or withdrawn.
    /// No affected derived node stays `Active`.
    pub fn process_removal(&mut self, request: &RemovalRequest) -> Result<RemovalOutcome> {
        request.validate()?;
        let evidence: Vec<String> = self
            .nodes
            .values()
            .filter(|node| {
                node.kind == NodeKind::Evidence && node.source_ids.contains(&request.source_id)
            })
            .map(|node| node.id.clone())
            .collect();
        if evidence.is_empty() {
            return Err(Error::not_found(format!(
                "no evidence node names source `{}` for request `{}`",
                request.source_id, request.id
            )));
        }

        // 1. Mark the directly affected evidence and audit it.
        let mut evidence_flagged = Vec::new();
        for id in &evidence {
            if let Some(node) = self.nodes.get_mut(id) {
                node.status = NodeStatus::Flagged;
                evidence_flagged.push(id.clone());
                self.audit.push(AuditEntry {
                    request_id: request.id.clone(),
                    request_kind: request.kind,
                    source_id: request.source_id.clone(),
                    node_id: id.clone(),
                    action: AuditAction::EvidenceFlagged,
                    at: request.received_at,
                });
            }
        }
        evidence_flagged.sort();

        // 2. Find the affected closure: derived nodes that name the source or
        //    depend on an affected node.
        let mut affected: BTreeSet<String> = evidence_flagged.iter().cloned().collect();
        loop {
            let mut changed = false;
            let ids: Vec<String> = self.nodes.keys().cloned().collect();
            for id in ids {
                if affected.contains(&id) {
                    continue;
                }
                let Some(node) = self.nodes.get(&id) else {
                    continue;
                };
                if !node.kind.is_derived() {
                    continue;
                }
                let depends_on_affected = node
                    .dependencies
                    .iter()
                    .any(|dependency| affected.contains(dependency));
                if depends_on_affected || node.source_ids.contains(&request.source_id) {
                    affected.insert(id);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }

        // 3. Resolve derived nodes in dependency order. A node still waiting
        //    on an unresolved derived dependency is skipped until a later pass.
        let mut derived: Vec<String> = affected
            .iter()
            .filter(|id| {
                self.nodes
                    .get(*id)
                    .is_some_and(|node| node.kind.is_derived())
            })
            .cloned()
            .collect();
        derived.sort();
        // Evidence nodes are already resolved; derived nodes resolve in
        // dependency order and wait only on other unresolved derived nodes.
        let mut resolved: BTreeSet<String> = evidence_flagged.iter().cloned().collect();
        let mut rebuilt = Vec::new();
        let mut withdrawn = Vec::new();
        loop {
            let mut progressed = false;
            for id in &derived {
                if resolved.contains(id) {
                    continue;
                }
                let Some(node) = self.nodes.get(id).cloned() else {
                    continue;
                };
                let waiting = node.dependencies.iter().any(|dependency| {
                    affected.contains(dependency) && !resolved.contains(dependency)
                });
                if waiting {
                    continue;
                }
                let can_stand = node.dependencies.iter().any(|dependency| {
                    self.nodes.get(dependency).is_some_and(|dep| {
                        matches!(dep.status, NodeStatus::Active | NodeStatus::Rebuilt)
                    })
                });
                let action = if can_stand {
                    NodeStatus::Rebuilt
                } else {
                    NodeStatus::Withdrawn
                };
                if let Some(stored) = self.nodes.get_mut(id) {
                    stored.status = action;
                    if action == NodeStatus::Rebuilt {
                        // Record in the content that the node was rebuilt
                        // without the removed source; nothing from the removed
                        // source stays presented as the node's support.
                        let marker = format!(" [rebuilt without source {}]", request.source_id);
                        if !stored.content.ends_with(&marker) {
                            stored.content.push_str(&marker);
                        }
                        rebuilt.push(id.clone());
                    } else {
                        withdrawn.push(id.clone());
                    }
                }
                let audit_action = if action == NodeStatus::Rebuilt {
                    AuditAction::DerivedRebuilt
                } else {
                    AuditAction::DerivedWithdrawn
                };
                self.audit.push(AuditEntry {
                    request_id: request.id.clone(),
                    request_kind: request.kind,
                    source_id: request.source_id.clone(),
                    node_id: id.clone(),
                    action: audit_action,
                    at: request.received_at,
                });
                resolved.insert(id.clone());
                progressed = true;
            }
            if !progressed {
                break;
            }
        }
        rebuilt.sort();
        withdrawn.sort();

        // Premise check: every affected derived node must have been resolved.
        let unresolved: Vec<&String> = derived
            .iter()
            .filter(|id| !resolved.contains(*id))
            .collect();
        if !unresolved.is_empty() {
            return Err(Error::invalid(format!(
                "request `{}` left {} derived node(s) unresolved; the dependency graph has a \
                 cycle: {unresolved:?}",
                request.id,
                unresolved.len()
            )));
        }

        let audit_entries = evidence_flagged.len() + rebuilt.len() + withdrawn.len();
        Ok(RemovalOutcome {
            request_id: request.id.clone(),
            evidence_flagged,
            rebuilt,
            withdrawn,
            audit_entries,
        })
    }

    fn depends_on(&self, from: &str, target: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut pending = vec![from.to_string()];
        while let Some(current) = pending.pop() {
            if current == target {
                return true;
            }
            if !seen.insert(current.clone()) {
                continue;
            }
            if let Some(node) = self.nodes.get(&current) {
                pending.extend(node.dependencies.iter().cloned());
            }
        }
        false
    }
}

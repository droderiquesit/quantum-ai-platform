//! Privacy, residency and takedown compliance for worldwide ingestion
//! (R13-GOV-11023).
//!
//! Collecting personal or restricted data across jurisdictions without a
//! lawful basis, licence record or recorded exclusion is a legal liability,
//! not an edge. Every registered source carries its licence, terms snapshot,
//! jurisdiction, legality decision and re-check date; sanctioned and dark-web
//! sources are refused; takedown, correction and opt-out requests run a
//! recorded workflow with an audit trail.

use qip_core::{Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The recorded lawful basis for processing personal data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrivacyBasis {
    Consent,
    Contract,
    LegalObligation,
    PublicInterest,
    LegitimateInterest,
}

impl PrivacyBasis {
    pub fn label(self) -> &'static str {
        match self {
            Self::Consent => "consent",
            Self::Contract => "contract",
            Self::LegalObligation => "legal_obligation",
            Self::PublicInterest => "public_interest",
            Self::LegitimateInterest => "legitimate_interest",
        }
    }
}

/// The stored legality decision for a source, computed from stored policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegalityDecision {
    Lawful {
        decided_at: Timestamp,
        basis: String,
    },
    Refused {
        reason: String,
    },
}

/// Licence and terms record for a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenceRecord {
    pub licence_id: String,
    pub terms_snapshot: String,
}

/// Privacy, residency and opt-out controls recorded for a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyControls {
    pub personal_data: bool,
    pub lawful_basis: Option<PrivacyBasis>,
    pub residency: String,
    pub opt_out_honoured: bool,
    pub deletion_honoured: bool,
}

/// A source's entry in the ingestion compliance register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRecord {
    pub source_id: String,
    pub name: String,
    pub licence: Option<LicenceRecord>,
    pub jurisdiction: Option<String>,
    pub legality: Option<LegalityDecision>,
    /// When the source is next due for a legality and terms re-check.
    pub recheck_at: Option<Timestamp>,
    pub owner: String,
    pub privacy: PrivacyControls,
    pub sanctioned: bool,
    pub dark_web: bool,
}

/// A request that affects a source or its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RequestKind {
    Takedown,
    Correction,
    OptOut,
    Deletion,
}

/// An inbound takedown, correction, opt-out or deletion request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRequest {
    pub request_id: String,
    pub source_id: String,
    pub kind: RequestKind,
    pub locator: Option<String>,
    pub requested_at: Timestamp,
    pub detail: String,
}

/// What an audit entry records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuditAction {
    SourceRegistered,
    RequestReceived,
    RequestApplied,
    DerivedKnowledgeFlagged,
}

/// One immutable audit-trail entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub source_id: String,
    pub request_id: Option<String>,
    pub action: AuditAction,
    pub at: Timestamp,
    pub detail: String,
}

/// The receipt for a processed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestReceipt {
    pub request_id: String,
    pub source_id: String,
    pub kind: RequestKind,
    pub status: String,
    pub derived_knowledge_flagged: bool,
}

/// The compliance register: source records plus the audit trail.
#[derive(Debug, Clone, Default)]
pub struct ComplianceRegister {
    sources: BTreeMap<String, SourceRecord>,
    audit: Vec<AuditEntry>,
}

impl ComplianceRegister {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a source after checking every required compliance record.
    /// Sanctioned and dark-web sources are refused; incomplete records are
    /// refused rather than stored with a missing field.
    pub fn register(&mut self, record: SourceRecord, now: Timestamp) -> Result<()> {
        if record.source_id.trim().is_empty() {
            return Err(Error::invalid("a source record needs an id"));
        }
        if self.sources.contains_key(&record.source_id) {
            return Err(Error::invalid(format!(
                "source {} is already registered",
                record.source_id
            )));
        }
        if record.sanctioned {
            return Err(Error::denied(format!(
                "source {} is sanctioned and excluded from ingestion",
                record.source_id
            )));
        }
        if record.dark_web {
            return Err(Error::denied(format!(
                "source {} is a dark-web source and is never ingested",
                record.source_id
            )));
        }
        let Some(licence) = &record.licence else {
            return Err(Error::invalid(format!(
                "source {} has no licence record",
                record.source_id
            )));
        };
        if licence.licence_id.trim().is_empty() || licence.terms_snapshot.trim().is_empty() {
            return Err(Error::invalid(format!(
                "source {} has an incomplete licence or terms snapshot",
                record.source_id
            )));
        }
        if record.jurisdiction.as_deref().is_none_or(str::is_empty) {
            return Err(Error::invalid(format!(
                "source {} has no jurisdiction record",
                record.source_id
            )));
        }
        match &record.legality {
            Some(LegalityDecision::Lawful { decided_at, basis }) => {
                if basis.trim().is_empty() {
                    return Err(Error::invalid(format!(
                        "source {} legality decision has no basis",
                        record.source_id
                    )));
                }
                if *decided_at > now {
                    return Err(Error::invalid(format!(
                        "source {} legality decision is dated in the future",
                        record.source_id
                    )));
                }
            }
            Some(LegalityDecision::Refused { .. }) => {
                return Err(Error::denied(format!(
                    "source {} has a refused legality decision and cannot be registered",
                    record.source_id
                )));
            }
            None => {
                return Err(Error::invalid(format!(
                    "source {} has no legality decision",
                    record.source_id
                )));
            }
        }
        let Some(recheck_at) = record.recheck_at else {
            return Err(Error::invalid(format!(
                "source {} has no re-check date",
                record.source_id
            )));
        };
        if recheck_at <= now {
            return Err(Error::invalid(format!(
                "source {} re-check date must be in the future",
                record.source_id
            )));
        }
        if record.owner.trim().is_empty() {
            return Err(Error::invalid(format!(
                "source {} has no owner",
                record.source_id
            )));
        }
        if record.privacy.residency.trim().is_empty() {
            return Err(Error::invalid(format!(
                "source {} has no residency rule",
                record.source_id
            )));
        }
        if record.privacy.personal_data && record.privacy.lawful_basis.is_none() {
            return Err(Error::invalid(format!(
                "source {} carries personal data with no recorded lawful basis",
                record.source_id
            )));
        }
        self.audit.push(AuditEntry {
            source_id: record.source_id.clone(),
            request_id: None,
            action: AuditAction::SourceRegistered,
            at: now,
            detail: format!(
                "licence {} terms {} jurisdiction {} licence_reviewed",
                licence.licence_id,
                licence.terms_snapshot,
                record.jurisdiction.as_deref().unwrap_or("unknown")
            ),
        });
        self.sources.insert(record.source_id.clone(), record);
        Ok(())
    }

    pub fn source(&self, source_id: &str) -> Option<&SourceRecord> {
        self.sources.get(source_id)
    }

    /// Sources whose re-check date has arrived.
    pub fn due_for_recheck(&self, now: Timestamp) -> Vec<&str> {
        self.sources
            .values()
            .filter(|record| record.recheck_at.is_some_and(|at| at <= now))
            .map(|record| record.source_id.as_str())
            .collect()
    }

    /// Process a takedown, correction, opt-out or deletion request through a
    /// recorded workflow: receipt, flagging of derived knowledge, disposition
    /// and audit entries.
    pub fn process_request(
        &mut self,
        request: SourceRequest,
        processed_at: Timestamp,
    ) -> Result<RequestReceipt> {
        if request.request_id.trim().is_empty() {
            return Err(Error::invalid("a source request needs an id"));
        }
        if !self.sources.contains_key(&request.source_id) {
            return Err(Error::not_found(format!(
                "source {} is not registered",
                request.source_id
            )));
        }
        if processed_at < request.requested_at {
            return Err(Error::invalid(
                "a request cannot be processed before it was received",
            ));
        }
        self.audit.push(AuditEntry {
            source_id: request.source_id.clone(),
            request_id: Some(request.request_id.clone()),
            action: AuditAction::RequestReceived,
            at: request.requested_at,
            detail: format!("{:?}: {}", request.kind, request.detail),
        });
        if let Some(source) = self.sources.get_mut(&request.source_id) {
            match request.kind {
                RequestKind::OptOut => source.privacy.opt_out_honoured = true,
                RequestKind::Deletion => source.privacy.deletion_honoured = true,
                RequestKind::Takedown | RequestKind::Correction => {}
            }
        }
        self.audit.push(AuditEntry {
            source_id: request.source_id.clone(),
            request_id: Some(request.request_id.clone()),
            action: AuditAction::RequestApplied,
            at: processed_at,
            detail: format!(
                "{:?} applied for locator {}",
                request.kind,
                request.locator.as_deref().unwrap_or("*")
            ),
        });
        self.audit.push(AuditEntry {
            source_id: request.source_id.clone(),
            request_id: Some(request.request_id.clone()),
            action: AuditAction::DerivedKnowledgeFlagged,
            at: processed_at,
            detail: "derived claims and features depending on this source flagged for review"
                .to_string(),
        });
        Ok(RequestReceipt {
            request_id: request.request_id,
            source_id: request.source_id,
            kind: request.kind,
            status: "applied".to_string(),
            derived_knowledge_flagged: true,
        })
    }

    pub fn audit_log(&self) -> &[AuditEntry] {
        &self.audit
    }
}

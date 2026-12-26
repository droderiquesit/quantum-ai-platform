//! Personal-data classification and minimisation at extraction (§42.5).
//!
//! Every fetched payload is classified for personal data at extraction.
//! Personal data is redacted before durable storage unless a recorded lawful
//! basis and a retention class that permits retention name this source. The
//! raw value never enters evidence, features or the world model by default.
//!
//! The failure this prevents: a canary personal identifier copied into a
//! durable store where it cannot be deleted, turning a legal question into a
//! breach.

use qip_core::{Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The class of personal data found in a payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PiiKind {
    /// An email address.
    Email,
    /// A telephone number.
    Phone,
    /// A national identifier written as `ID-` followed by six or more
    /// alphanumeric characters.
    NationalId,
}

impl PiiKind {
    /// Label used in the redaction marker and in audit records.
    pub fn label(self) -> &'static str {
        match self {
            Self::Email => "email",
            Self::Phone => "phone",
            Self::NationalId => "national_id",
        }
    }
}

/// One personal-data span found in a payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PiiFinding {
    /// Class of the span.
    pub kind: PiiKind,
    /// Byte start offset in the payload.
    pub start: usize,
    /// Byte end offset (exclusive) in the payload.
    pub end: usize,
}

/// Classification of a fetched payload at extraction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Classification {
    /// Personal-data spans found, ordered by byte offset.
    pub findings: Vec<PiiFinding>,
    /// True when at least one personal-data span was found.
    pub contains_personal_data: bool,
}

/// What a retention class permits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetentionClass {
    /// Personal data must be minimised or redacted before durable storage.
    Minimised,
    /// A recorded lawful basis permits retaining the personal data for this
    /// source under the recorded retention class.
    RetainedUnderBasis,
}

impl RetentionClass {
    /// Label recorded in the basis record.
    pub fn label(self) -> &'static str {
        match self {
            Self::Minimised => "minimised",
            Self::RetainedUnderBasis => "retained_under_basis",
        }
    }
}

/// The recorded lawful basis and retention class that alone can permit raw
/// personal data to be stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LawfulBasisRecord {
    /// Source the basis applies to.
    pub source_id: String,
    /// Recorded lawful basis, e.g. a consent or contract reference.
    pub basis: String,
    /// Retention class decided for the source.
    pub retention_class: RetentionClass,
    /// When the basis was recorded.
    pub recorded_at: Timestamp,
}

impl LawfulBasisRecord {
    /// Check that the basis is complete.
    pub fn validate(&self) -> Result<()> {
        if self.source_id.trim().is_empty() {
            return Err(Error::invalid("a lawful-basis record needs a source id"));
        }
        if self.basis.trim().is_empty() {
            return Err(Error::invalid(
                "a lawful-basis record needs a recorded basis; a blank basis permits nothing",
            ));
        }
        Ok(())
    }
}

/// The durable stores that must never hold raw personal data without a basis:
/// evidence, features and the world model.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DurableStores {
    /// Evidence records, keyed by record id.
    pub evidence: BTreeMap<String, String>,
    /// Feature values, keyed by feature id.
    pub features: BTreeMap<String, String>,
    /// World-model claims, keyed by claim id.
    pub world_model: BTreeMap<String, String>,
}

impl DurableStores {
    /// Every text value held in every durable store.
    pub fn all_values(&self) -> impl Iterator<Item = &str> {
        self.evidence
            .values()
            .chain(self.features.values())
            .chain(self.world_model.values())
            .map(String::as_str)
    }

    /// True when any durable value contains `needle`.
    pub fn any_contains(&self, needle: &str) -> bool {
        self.all_values().any(|value| value.contains(needle))
    }
}

/// The result of extracting one fetched payload for durable storage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedRecord {
    /// Source of the payload.
    pub source_id: String,
    /// Classification made at extraction.
    pub classification: Classification,
    /// Text that is allowed to enter durable stores.
    pub stored_text: String,
    /// True when personal-data spans were redacted.
    pub redacted: bool,
    /// True only when a recorded lawful basis and retention class permitted
    /// keeping the raw personal data.
    pub retained_under_basis: bool,
    /// When the extraction happened.
    pub extracted_at: Timestamp,
}

impl ExtractedRecord {
    /// Whether the stored text still contains a personal-data span.
    pub fn stored_contains_personal_data(&self) -> bool {
        classify_payload(&self.stored_text).contains_personal_data
    }
}

/// Classify a payload for personal data at extraction.
///
/// The scan is deterministic and in-tree: email addresses, phone-like runs of
/// ten or more digits and `ID-` national identifiers. Classification is a
/// property of the payload, never of a source's reputation.
pub fn classify_payload(text: &str) -> Classification {
    let mut findings = Vec::new();
    let bytes = text.as_bytes();
    let len = bytes.len();

    // Emails: scan for '@' and grow the token around it. The byte offsets
    // stay exact, so redaction replaces precisely the span that was found.
    let mut i = 0usize;
    while i < len {
        if bytes[i] == b'@' {
            let mut start = i;
            while start > 0 && is_email_local(bytes[start - 1]) {
                start -= 1;
            }
            let mut end = i + 1;
            while end < len && is_email_domain(bytes[end]) {
                end += 1;
            }
            let candidate = &text[start..end];
            if is_email(candidate) {
                findings.push(PiiFinding {
                    kind: PiiKind::Email,
                    start,
                    end,
                });
                i = end;
                continue;
            }
        }
        i += 1;
    }

    // National identifiers: the token `ID-` followed by six or more
    // alphanumeric bytes.
    for (idx, _) in text.match_indices("ID-") {
        let boundary_ok = idx == 0 || !bytes[idx - 1].is_ascii_alphanumeric();
        let mut end = idx + 3;
        while end < len && bytes[end].is_ascii_alphanumeric() {
            end += 1;
        }
        if boundary_ok && end - (idx + 3) >= 6 {
            findings.push(PiiFinding {
                kind: PiiKind::NationalId,
                start: idx,
                end,
            });
        }
    }

    // Phones: runs of digits and phone punctuation. A run needs at least ten
    // digits, and a leading '+' is allowed. Runs overlapping an email span
    // are skipped so an address is not classified twice.
    let mut start = 0usize;
    while start < len {
        if is_phone_char(bytes[start], true) {
            let mut end = start;
            while end < len && is_phone_char(bytes[end], false) {
                end += 1;
            }
            let candidate = text[start..end].trim_end();
            let candidate_end = start + candidate.len();
            let digits = candidate.bytes().filter(u8::is_ascii_digit).count();
            let plus_ok = candidate
                .chars()
                .enumerate()
                .all(|(index, ch)| ch != '+' || index == 0);
            let overlaps_email = findings.iter().any(|finding| {
                finding.kind == PiiKind::Email
                    && start < finding.end
                    && candidate_end > finding.start
            });
            if digits >= 10 && plus_ok && !overlaps_email {
                findings.push(PiiFinding {
                    kind: PiiKind::Phone,
                    start,
                    end: candidate_end,
                });
            }
            start = end.max(start + 1);
            continue;
        }
        start += 1;
    }

    findings.sort_by_key(|finding| (finding.start, finding.end, finding.kind));
    findings.dedup();
    Classification {
        contains_personal_data: !findings.is_empty(),
        findings,
    }
}

/// Extract a payload for durable storage.
///
/// The payload is always classified first. Personal data is redacted unless a
/// recorded lawful basis names this source and its retention class permits
/// retaining personal data. A basis for another source permits nothing.
pub fn extract_for_storage(
    source_id: &str,
    payload: &str,
    basis: Option<&LawfulBasisRecord>,
    now: Timestamp,
) -> Result<ExtractedRecord> {
    if source_id.trim().is_empty() {
        return Err(Error::invalid("an extraction needs a source id"));
    }
    if payload.is_empty() {
        return Err(Error::invalid(format!(
            "source `{source_id}` supplied an empty payload"
        )));
    }

    let classification = classify_payload(payload);
    let may_retain = match basis {
        Some(record) => {
            record.validate()?;
            record.source_id == source_id
                && record.retention_class == RetentionClass::RetainedUnderBasis
        }
        None => false,
    };

    let (stored_text, redacted) = if classification.contains_personal_data && !may_retain {
        (redact(payload, &classification.findings), true)
    } else {
        (payload.to_string(), false)
    };
    let retained_under_basis = classification.contains_personal_data && may_retain && !redacted;

    Ok(ExtractedRecord {
        source_id: source_id.to_string(),
        classification,
        stored_text,
        redacted,
        retained_under_basis,
        extracted_at: now,
    })
}

/// Write an extracted record into every durable store.
///
/// Refuses to store text that still contains personal data unless the record
/// carries a recorded lawful basis that permitted retention. This is the
/// second fence: even a caller that skipped redaction cannot persist raw
/// personal data without the basis.
pub fn store_extraction(
    stores: &mut DurableStores,
    record: &ExtractedRecord,
    record_id: &str,
) -> Result<()> {
    if record_id.trim().is_empty() {
        return Err(Error::invalid("a durable record needs an id"));
    }
    if record.stored_contains_personal_data() && !record.retained_under_basis {
        return Err(Error::denied(format!(
            "record `{record_id}` still carries personal data without a recorded lawful basis \
             and retaining retention class; redact it before durable storage"
        )));
    }
    stores
        .evidence
        .insert(record_id.to_string(), record.stored_text.clone());
    stores
        .features
        .insert(record_id.to_string(), record.stored_text.clone());
    stores
        .world_model
        .insert(record_id.to_string(), record.stored_text.clone());
    Ok(())
}

fn redact(payload: &str, findings: &[PiiFinding]) -> String {
    let mut output = String::with_capacity(payload.len());
    let mut cursor = 0usize;
    for finding in findings {
        if finding.start < cursor || finding.end > payload.len() || finding.start > finding.end {
            continue;
        }
        output.push_str(&payload[cursor..finding.start]);
        output.push_str("[REDACTED:");
        output.push_str(finding.kind.label());
        output.push(']');
        cursor = finding.end;
    }
    output.push_str(&payload[cursor..]);
    output
}

fn is_email_local(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'%' | b'+' | b'-')
}

fn is_email_domain(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-')
}

fn is_email(candidate: &str) -> bool {
    let Some((local, domain)) = candidate.split_once('@') else {
        return false;
    };
    if local.is_empty() || domain.is_empty() || domain.contains('@') {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') {
        return false;
    }
    let Some((_, tld)) = domain.rsplit_once('.') else {
        return false;
    };
    !domain.starts_with('.')
        && !domain.ends_with('.')
        && tld.len() >= 2
        && tld.bytes().all(|byte| byte.is_ascii_alphabetic())
}

fn is_phone_char(byte: u8, first: bool) -> bool {
    if byte.is_ascii_digit() {
        return true;
    }
    if first {
        matches!(byte, b'+' | b'(')
    } else {
        matches!(byte, b'+' | b'-' | b'(' | b')' | b' ' | b'.')
    }
}

#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Timestamp;
use qip_ingest_fabric::compliance::{
    AuditAction, ComplianceRegister, LegalityDecision, LicenceRecord, PrivacyBasis,
    PrivacyControls, RequestKind, SourceRecord, SourceRequest,
};

fn ts(seconds: i64) -> Timestamp {
    Timestamp::from_secs(seconds)
}

fn record(id: &str) -> SourceRecord {
    SourceRecord {
        source_id: id.to_string(),
        name: "Example Registry".to_string(),
        licence: Some(LicenceRecord {
            licence_id: "licence-2026".to_string(),
            terms_snapshot: "snapshot-2026-12-23".to_string(),
        }),
        jurisdiction: Some("DE".to_string()),
        legality: Some(LegalityDecision::Lawful {
            decided_at: ts(900),
            basis: "lawful source terms and official register".to_string(),
        }),
        recheck_at: Some(ts(2_000)),
        owner: "ingestion-owner".to_string(),
        privacy: PrivacyControls {
            personal_data: false,
            lawful_basis: None,
            residency: "eu".to_string(),
            opt_out_honoured: false,
            deletion_honoured: false,
        },
        sanctioned: false,
        dark_web: false,
    }
}

#[test]
fn each_registered_source_carries_licence_terms_jurisdiction_legality_and_recheck_date() {
    let now = ts(1_000);
    let mut register = ComplianceRegister::new();
    register
        .register(record("src-1"), now)
        .expect("a complete lawful source registers");
    let stored = register.source("src-1").expect("stored source");
    let licence = stored.licence.as_ref().expect("licence");
    assert!(!licence.licence_id.is_empty());
    assert!(!licence.terms_snapshot.is_empty());
    assert_eq!(stored.jurisdiction.as_deref(), Some("DE"));
    assert!(matches!(
        stored.legality,
        Some(LegalityDecision::Lawful { .. })
    ));
    assert_eq!(stored.recheck_at, Some(ts(2_000)));
    assert!(
        register.audit_log().iter().any(|entry| {
            entry.action == AuditAction::SourceRegistered
                && entry.source_id == "src-1"
                && entry.detail.contains("licence-2026")
                && entry.detail.contains("snapshot-2026-12-23")
        }),
        "registration records licence and terms in the audit trail"
    );
    assert!(register.due_for_recheck(now).is_empty());
    assert_eq!(register.due_for_recheck(ts(2_000)), vec!["src-1"]);

    let mut incomplete = Vec::new();
    let mut r = record("missing-licence");
    r.licence = None;
    incomplete.push(r);
    let mut r = record("empty-terms");
    r.licence = Some(LicenceRecord {
        licence_id: "lic-1".to_string(),
        terms_snapshot: String::new(),
    });
    incomplete.push(r);
    let mut r = record("missing-jurisdiction");
    r.jurisdiction = None;
    incomplete.push(r);
    let mut r = record("missing-legality");
    r.legality = None;
    incomplete.push(r);
    let mut r = record("refused-legality");
    r.legality = Some(LegalityDecision::Refused {
        reason: "terms forbid use".to_string(),
    });
    incomplete.push(r);
    let mut r = record("missing-recheck");
    r.recheck_at = None;
    incomplete.push(r);
    let mut r = record("past-recheck");
    r.recheck_at = Some(ts(900));
    incomplete.push(r);
    let mut r = record("missing-owner");
    r.owner = String::new();
    incomplete.push(r);
    let mut r = record("personal-no-basis");
    r.privacy.personal_data = true;
    r.privacy.lawful_basis = None;
    incomplete.push(r);
    for bad in incomplete {
        let id = bad.source_id.clone();
        assert!(
            register.register(bad, now).is_err(),
            "an incomplete or refused source record was accepted: {id}"
        );
    }
    let mut with_basis = record("personal-with-basis");
    with_basis.privacy.personal_data = true;
    with_basis.privacy.lawful_basis = Some(PrivacyBasis::Consent);
    assert!(register.register(with_basis, now).is_ok());
}

#[test]
fn sanctioned_and_dark_web_sources_are_refused() {
    let now = ts(1_000);
    let mut register = ComplianceRegister::new();
    let mut sanctioned = record("src-sanctioned");
    sanctioned.sanctioned = true;
    let error = register
        .register(sanctioned, now)
        .expect_err("a sanctioned source is excluded");
    assert!(error.to_string().contains("sanctioned"));

    let mut dark = record("src-dark");
    dark.dark_web = true;
    let error = register
        .register(dark, now)
        .expect_err("a dark-web source is never ingested");
    assert!(error.to_string().contains("dark-web"));

    assert!(register.source("src-sanctioned").is_none());
    assert!(register.source("src-dark").is_none());
    assert!(
        register.source("src-1").is_none(),
        "premise: the register was empty before the refusals"
    );
}

#[test]
fn takedown_correction_and_opt_out_requests_run_a_recorded_workflow_with_an_audit_trail() {
    let now = ts(1_000);
    let mut register = ComplianceRegister::new();
    register.register(record("src-1"), now).expect("register");
    let before = register.audit_log().len();

    let receipt = register
        .process_request(
            SourceRequest {
                request_id: "req-1".to_string(),
                source_id: "src-1".to_string(),
                kind: RequestKind::Takedown,
                locator: Some("https://example.test/claim/7".to_string()),
                requested_at: ts(100),
                detail: "erasure request from data subject".to_string(),
            },
            ts(200),
        )
        .expect("takedown is processed");
    assert_eq!(receipt.status, "applied");
    assert_eq!(receipt.request_id, "req-1");
    assert!(
        receipt.derived_knowledge_flagged,
        "derived knowledge is flagged for review"
    );
    let request_audit: Vec<&qip_ingest_fabric::compliance::AuditEntry> = register
        .audit_log()
        .iter()
        .filter(|entry| entry.request_id.as_deref() == Some("req-1"))
        .collect();
    assert_eq!(
        request_audit.len(),
        3,
        "received, applied and derived-knowledge flag are each audited"
    );
    assert!(request_audit.iter().any(|entry| {
        entry.action == AuditAction::RequestReceived
            && entry.detail.contains("Takedown")
            && entry.detail.contains("data subject")
    }));
    assert!(request_audit.iter().any(|entry| {
        entry.action == AuditAction::RequestApplied
            && entry.detail.contains("https://example.test/claim/7")
    }));
    assert!(
        request_audit
            .iter()
            .any(|entry| { entry.action == AuditAction::DerivedKnowledgeFlagged })
    );
    assert!(register.audit_log().len() > before);

    let opt_out = register
        .process_request(
            SourceRequest {
                request_id: "req-2".to_string(),
                source_id: "src-1".to_string(),
                kind: RequestKind::OptOut,
                locator: None,
                requested_at: ts(300),
                detail: "opt out of all processing".to_string(),
            },
            ts(301),
        )
        .expect("opt-out is processed");
    assert_eq!(opt_out.kind, RequestKind::OptOut);
    assert!(
        register
            .source("src-1")
            .expect("source")
            .privacy
            .opt_out_honoured,
        "an opt-out is honoured on the source record"
    );

    let deletion = register
        .process_request(
            SourceRequest {
                request_id: "req-3".to_string(),
                source_id: "src-1".to_string(),
                kind: RequestKind::Deletion,
                locator: None,
                requested_at: ts(400),
                detail: "deletion request".to_string(),
            },
            ts(401),
        )
        .expect("deletion is processed");
    assert_eq!(deletion.kind, RequestKind::Deletion);
    assert!(
        register
            .source("src-1")
            .expect("source")
            .privacy
            .deletion_honoured,
        "a deletion request is honoured on the source record"
    );

    assert!(
        register
            .process_request(
                SourceRequest {
                    request_id: "req-4".to_string(),
                    source_id: "unknown-source".to_string(),
                    kind: RequestKind::Correction,
                    locator: None,
                    requested_at: ts(500),
                    detail: "correction".to_string(),
                },
                ts(501),
            )
            .is_err(),
        "a request for an unregistered source is refused"
    );
    assert!(
        register
            .process_request(
                SourceRequest {
                    request_id: "req-5".to_string(),
                    source_id: "src-1".to_string(),
                    kind: RequestKind::Correction,
                    locator: None,
                    requested_at: ts(600),
                    detail: "processed before received".to_string(),
                },
                ts(599),
            )
            .is_err(),
        "a request processed before it was received is refused"
    );
}

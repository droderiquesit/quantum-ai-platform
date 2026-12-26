//! R13-DATA-11050: personal data is classified and minimised at extraction.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::{Error, Timestamp};
use qip_web_trust::personal_data::{
    DurableStores, ExtractedRecord, LawfulBasisRecord, PiiKind, RetentionClass, classify_payload,
    extract_for_storage, store_extraction,
};

const CANARY_EMAIL: &str = "canary.person@example.invalid";
const CANARY_PHONE: &str = "+44 7700 900123";
const CANARY_NATIONAL_ID: &str = "ID-AB1234567";

fn payload() -> String {
    format!(
        "Filing note: contact {CANARY_EMAIL} or {CANARY_PHONE}; reference {CANARY_NATIONAL_ID}. Acme Corp filed."
    )
}

#[test]
fn a_canary_personal_identifier_is_absent_from_every_durable_store_by_default() {
    let now = Timestamp::from_secs(50_000);
    let text = payload();
    assert!(text.contains(CANARY_EMAIL));

    // Premise: extraction classifies all three personal-data kinds.
    let classification = classify_payload(&text);
    assert!(classification.contains_personal_data);
    for kind in [PiiKind::Email, PiiKind::Phone, PiiKind::NationalId] {
        assert!(
            classification
                .findings
                .iter()
                .any(|finding| finding.kind == kind),
            "classification found no {kind:?} span"
        );
    }

    let extracted = extract_for_storage("source-a", &text, None, now).unwrap();
    assert!(
        extracted.redacted,
        "personal data is redacted without a basis"
    );
    assert!(!extracted.retained_under_basis);
    assert!(!extracted.stored_text.contains(CANARY_EMAIL));
    assert!(!extracted.stored_text.contains(CANARY_PHONE));
    assert!(!extracted.stored_text.contains(CANARY_NATIONAL_ID));
    assert!(extracted.stored_text.contains("[REDACTED:email]"));
    assert!(extracted.stored_text.contains("[REDACTED:phone]"));
    assert!(extracted.stored_text.contains("[REDACTED:national_id]"));
    assert!(extracted.stored_text.contains("Acme Corp filed."));

    let mut stores = DurableStores::default();
    store_extraction(&mut stores, &extracted, "record-1").unwrap();
    assert_eq!(stores.evidence.len(), 1);
    assert_eq!(stores.features.len(), 1);
    assert_eq!(stores.world_model.len(), 1);
    for canary in [
        CANARY_EMAIL,
        CANARY_PHONE,
        CANARY_NATIONAL_ID,
        "7700 900123",
    ] {
        assert!(
            !stores.any_contains(canary),
            "the canary `{canary}` entered a durable store without a basis"
        );
    }
    for value in stores.all_values() {
        assert!(
            value.contains("[REDACTED:email]"),
            "every durable store holds the minimised text: {value}"
        );
    }

    // A minimised retention class still redacts, and a basis naming another
    // source permits nothing for this source.
    let minimised = LawfulBasisRecord {
        source_id: "source-a".to_string(),
        basis: "consent-1".to_string(),
        retention_class: RetentionClass::Minimised,
        recorded_at: now,
    };
    let under_minimised = extract_for_storage("source-a", &text, Some(&minimised), now).unwrap();
    assert!(under_minimised.redacted);
    assert!(!under_minimised.stored_text.contains(CANARY_EMAIL));

    let other_source = LawfulBasisRecord {
        source_id: "source-b".to_string(),
        basis: "consent-2".to_string(),
        retention_class: RetentionClass::RetainedUnderBasis,
        recorded_at: now,
    };
    let under_other = extract_for_storage("source-a", &text, Some(&other_source), now).unwrap();
    assert!(
        under_other.redacted,
        "a basis for another source does not permit retention here"
    );
    assert!(!under_other.stored_text.contains(CANARY_EMAIL));
}

#[test]
fn a_recorded_lawful_basis_with_a_retaining_class_permits_retention_and_marks_it() {
    let now = Timestamp::from_secs(60_000);
    let text = payload();
    let basis = LawfulBasisRecord {
        source_id: "source-a".to_string(),
        basis: "contract-2026-001".to_string(),
        retention_class: RetentionClass::RetainedUnderBasis,
        recorded_at: now,
    };
    basis.validate().unwrap();

    let extracted = extract_for_storage("source-a", &text, Some(&basis), now).unwrap();
    assert!(
        !extracted.redacted,
        "the recorded basis and class permit retention"
    );
    assert!(extracted.retained_under_basis);
    assert!(extracted.stored_text.contains(CANARY_EMAIL));
    assert!(extracted.classification.contains_personal_data);

    let mut stores = DurableStores::default();
    store_extraction(&mut stores, &extracted, "record-permitted").unwrap();
    assert!(
        stores.any_contains(CANARY_EMAIL),
        "a permitted record may retain the identified data in durable stores"
    );

    // A blank basis is refused rather than treated as permission.
    let blank = LawfulBasisRecord {
        source_id: "source-a".to_string(),
        basis: "   ".to_string(),
        retention_class: RetentionClass::RetainedUnderBasis,
        recorded_at: now,
    };
    let refused = extract_for_storage("source-a", &text, Some(&blank), now)
        .expect_err("a blank lawful basis cannot permit retention");
    assert!(matches!(refused, Error::Invalid(_)));
}

#[test]
fn a_store_refuses_text_with_personal_data_when_the_basis_did_not_permit_retention() {
    let now = Timestamp::from_secs(70_000);
    let raw = format!("Contact {CANARY_EMAIL} for details.");
    let classification = classify_payload(&raw);
    assert!(classification.contains_personal_data);

    // A caller that skipped redaction is stopped at the durable-store fence.
    let forged = ExtractedRecord {
        source_id: "source-a".to_string(),
        classification,
        stored_text: raw,
        redacted: false,
        retained_under_basis: false,
        extracted_at: now,
    };
    let mut stores = DurableStores::default();
    let refused = store_extraction(&mut stores, &forged, "record-forged")
        .expect_err("raw personal data without a basis cannot be stored");
    assert!(matches!(refused, Error::Denied(_)));
    assert!(stores.evidence.is_empty());
    assert!(stores.features.is_empty());
    assert!(stores.world_model.is_empty());

    // A clean payload stores unchanged in every durable store.
    let clean =
        extract_for_storage("source-a", "Acme Corp filed its annual report.", None, now).unwrap();
    assert!(!clean.redacted);
    assert!(!clean.classification.contains_personal_data);
    store_extraction(&mut stores, &clean, "record-clean").unwrap();
    assert_eq!(stores.evidence["record-clean"], clean.stored_text);
    assert_eq!(stores.features["record-clean"], clean.stored_text);
    assert_eq!(stores.world_model["record-clean"], clean.stored_text);
}

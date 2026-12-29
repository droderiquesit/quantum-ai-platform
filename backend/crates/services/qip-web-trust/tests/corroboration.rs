//! R13-EVID-11019: canonical-source precedence and corroboration.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Timestamp;
use qip_web_trust::corroboration::{Claim, CorroborationBook, SourceTier};

fn claim(
    id: &str,
    source: &str,
    tier: SourceTier,
    group: &str,
    origin: &str,
    value: &str,
    at_secs: i64,
) -> Claim {
    Claim {
        id: id.to_string(),
        source_id: source.to_string(),
        tier,
        independence_group: group.to_string(),
        origin: origin.to_string(),
        subject: "Acme Corp".to_string(),
        attribute: "revenue".to_string(),
        value: value.to_string(),
        statement: format!("Acme Corp revenue was {value}"),
        observed_at: Timestamp::from_secs(at_secs),
    }
}

#[test]
fn ten_copies_of_one_press_release_collapse_into_one_source_and_do_not_raise_confidence() {
    // Premise: a lone copy resolves on its own.
    let mut single = CorroborationBook::new();
    let admission = single
        .admit(claim(
            "c0",
            "agg-0",
            SourceTier::Aggregator,
            "wire-pr-1",
            "pr-1",
            "USD 2.0bn",
            1_000,
        ))
        .expect("a lone claim with full provenance is admitted");
    assert!(!admission.collapsed, "the first copy is not a duplicate");
    let lone = single
        .resolution("Acme Corp", "revenue")
        .expect("the lone claim resolves");
    assert_eq!(lone.independent_sources, 1);
    assert_eq!(
        lone.confidence_bps,
        SourceTier::Aggregator.base_confidence_bps(),
        "one aggregator origin carries exactly the aggregator base confidence"
    );

    // Ten syndicated copies of the same press release share origin and
    // independence group. They must not look like ten independent sources.
    let mut book = CorroborationBook::new();
    for index in 0..10 {
        let id = format!("c{index}");
        let source = format!("agg-{index}");
        let result = book
            .admit(claim(
                &id,
                &source,
                SourceTier::Aggregator,
                "wire-pr-1",
                "pr-1",
                "USD 2.0bn",
                1_000 + index as i64,
            ))
            .expect("copy with full provenance is admitted");
        if index == 0 {
            assert!(!result.collapsed, "the first copy is the original");
        } else {
            assert!(
                result.collapsed,
                "copy {index} of the same release must collapse into the existing claim"
            );
        }
    }
    assert_eq!(book.claim_count(), 10, "every copy stays as provenance");
    let resolution = book
        .resolution("acme corp", "REVENUE")
        .expect("the consolidated value resolves");
    assert_eq!(
        resolution.independent_sources, 1,
        "ten copies of one release are one independent source"
    );
    assert_eq!(resolution.duplicate_copies, 9, "nine copies collapsed");
    assert_eq!(resolution.supporting_claim_ids.len(), 10);
    assert_eq!(
        resolution.confidence_bps, lone.confidence_bps,
        "syndicated copies cannot raise confidence above the lone original"
    );
    assert!(
        resolution.contradictions.is_empty(),
        "copies of one value are not a contradiction"
    );
}

#[test]
fn an_official_filing_overrides_an_aggregator_and_the_contradiction_stays_visible() {
    let mut book = CorroborationBook::new();
    let first = book
        .admit(claim(
            "agg-1",
            "aggregator-a",
            SourceTier::Aggregator,
            "aggregator-a",
            "agg-doc-1",
            "USD 90m",
            1_000,
        ))
        .expect("the aggregator claim is admitted");
    assert!(first.contradicts.is_empty(), "nothing disagrees yet");

    let second = book
        .admit(claim(
            "off-1",
            "regulator-x",
            SourceTier::Official,
            "regulator-x",
            "filing-1",
            "USD 100m",
            2_000,
        ))
        .expect("the official filing is admitted");
    assert_eq!(
        second.contradicts,
        vec!["agg-1".to_string()],
        "the official filing records the earlier aggregator claim as a contradiction"
    );

    let resolution = book
        .resolution("Acme Corp", "revenue")
        .expect("the subject resolves");
    assert_eq!(resolution.value, "USD 100m", "the official value wins");
    assert_eq!(resolution.canonical_claim_id, "off-1");
    assert_eq!(resolution.tier, SourceTier::Official);
    assert_eq!(
        resolution.contradictions.len(),
        1,
        "the contradicting claim is preserved, never deleted"
    );
    assert_eq!(resolution.contradictions[0].claim_id, "agg-1");
    assert_eq!(resolution.contradictions[0].value, "USD 90m");
    assert_eq!(resolution.contradictions[0].tier, SourceTier::Aggregator);
    assert_eq!(
        book.claim_count(),
        2,
        "both claims remain in the evidence book so the contradiction stays visible"
    );
    assert_eq!(
        resolution.supporting_claim_ids,
        vec!["off-1".to_string()],
        "the official filing is the only supporting claim for the canonical value"
    );
}

#[test]
fn independent_origins_raise_confidence_while_a_shared_dependence_group_does_not() {
    let mut book = CorroborationBook::new();
    book.admit(claim(
        "off-a",
        "regulator-a",
        SourceTier::Official,
        "regulator-a",
        "filing-a",
        "USD 100m",
        1_000,
    ))
    .unwrap();
    let one = book.resolution("Acme Corp", "revenue").unwrap();
    assert_eq!(one.independent_sources, 1);
    assert_eq!(one.confidence_bps, 6_000);

    let admission = book
        .admit(claim(
            "off-b",
            "regulator-b",
            SourceTier::Official,
            "regulator-b",
            "filing-b",
            "USD 100m",
            2_000,
        ))
        .unwrap();
    assert!(!admission.collapsed, "a second filing is independent");
    let two = book.resolution("Acme Corp", "revenue").unwrap();
    assert_eq!(two.independent_sources, 2);
    assert_eq!(
        two.confidence_bps, 7_500,
        "one further independent origin adds the stated confidence step"
    );
    assert!(
        two.contradictions.is_empty(),
        "agreement is not a contradiction"
    );

    // A commentary item that depends on regulator-a's release shares its
    // independence group and must not add another independent vote.
    book.admit(claim(
        "com-a",
        "commentary-a",
        SourceTier::Commentary,
        "regulator-a",
        "filing-a",
        "USD 100m",
        3_000,
    ))
    .unwrap();
    let three = book.resolution("Acme Corp", "revenue").unwrap();
    assert_eq!(
        three.independent_sources, 2,
        "a commentary repeating one origin does not add an independent source"
    );
    assert_eq!(
        three.confidence_bps, 7_500,
        "confidence does not rise for a dependent repeat"
    );
    assert_eq!(
        three.canonical_claim_id, "off-a",
        "the official filing stays canonical"
    );
}

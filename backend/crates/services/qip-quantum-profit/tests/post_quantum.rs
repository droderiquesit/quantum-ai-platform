//! R13-SEC-11030: post-quantum cryptography inventory, hybrid plan and tests.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::error::Result;
use qip_quantum_profit::pqc::{
    CryptoClass, HYBRID_DEPLOYED, HybridStatus, inventory, validate_inventory,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

#[test]
fn every_inventory_entry_names_a_hybrid_or_migration_plan_and_a_test() -> Result<()> {
    let entries = inventory();
    assert!(
        entries.len() >= 5,
        "premise: the inventory records the platform's long-lived mechanisms"
    );
    validate_inventory(&entries)?;
    let mut ids = BTreeSet::new();
    for item in &entries {
        assert!(
            ids.insert(item.id.clone()),
            "duplicate inventory id {}",
            item.id
        );
        assert!(
            !item.hybrid_scheme.trim().is_empty(),
            "{} has no hybrid target",
            item.id
        );
        assert!(
            !item.migration_plan.trim().is_empty(),
            "{} has no migration plan",
            item.id
        );
        assert!(
            item.test_reference.contains("post_quantum"),
            "{} must name the test that holds it: {}",
            item.id,
            item.test_reference
        );
        assert!(matches!(
            item.status,
            HybridStatus::HybridSupported | HybridStatus::MigrationPlanned
        ));
    }

    // Blunting an entry's plan must make validation fail: the plan is load
    // bearing, not decoration.
    let mut no_plan = entries.clone();
    no_plan[0].migration_plan = "   ".into();
    assert!(
        validate_inventory(&no_plan).is_err(),
        "an inventory entry with a blank migration plan must be refused"
    );

    let mut no_hybrid = entries.clone();
    no_hybrid[0].hybrid_scheme = String::new();
    assert!(validate_inventory(&no_hybrid).is_err());

    let mut no_test = entries.clone();
    no_test[0].test_reference = String::new();
    assert!(validate_inventory(&no_test).is_err());

    assert!(
        validate_inventory(&[]).is_err(),
        "an empty inventory must be refused"
    );
    Ok(())
}

#[test]
fn the_inventory_covers_long_lived_secrets_signing_keys_and_record_integrity_mechanisms()
-> Result<()> {
    let entries = inventory();
    let classes: BTreeSet<CryptoClass> = entries.iter().map(|item| item.class).collect();
    assert_eq!(
        CryptoClass::ALL.len(),
        3,
        "premise: long-lived secrets, signing keys and record-integrity mechanisms"
    );
    for class in CryptoClass::ALL {
        assert!(
            classes.contains(&class),
            "the inventory has no {} entry",
            class.label()
        );
    }

    // Removing one class must fail validation.
    let without_record_integrity: Vec<_> = entries
        .iter()
        .filter(|item| item.class != CryptoClass::RecordIntegrityMechanism)
        .cloned()
        .collect();
    assert!(
        validate_inventory(&without_record_integrity).is_err(),
        "an inventory missing the record-integrity class must be refused"
    );

    let with_blank_purpose = {
        let mut copy = entries.clone();
        copy[0].purpose = "  ".into();
        copy
    };
    assert!(validate_inventory(&with_blank_purpose).is_err());
    Ok(())
}

#[test]
fn the_hybrid_programme_is_planned_not_claimed_deployed_and_the_page_matches_the_code() -> Result<()>
{
    let deployed: bool = HYBRID_DEPLOYED;
    assert!(
        !deployed,
        "the programme is an inventory and plan; no hybrid scheme is claimed deployed"
    );
    let entries = inventory();
    for item in &entries {
        assert_eq!(
            item.status,
            HybridStatus::MigrationPlanned,
            "{} is planned, not claimed as live",
            item.id
        );
    }

    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let page = manifest.join("../../../../docs/archive/security/post-quantum-cryptography.md");
    let text = std::fs::read_to_string(&page)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", page.display()));
    assert!(
        text.contains("No hybrid post-quantum scheme is deployed today"),
        "the page must state the honest status"
    );
    for item in &entries {
        assert!(
            text.contains(&item.id),
            "the page does not list inventory entry {}",
            item.id
        );
    }
    Ok(())
}

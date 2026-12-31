//! The desk-operations shipper's own stream and its one produce grant
//! (R12-LEDGER-5018, decision 33.399).
//!
//! Decision 33.5 grants a produce right on the research stream only. The
//! shipper that carries the desk's operations to the ledger gets a stream and
//! a grant of its own, behind a flag that is off everywhere. Held here:
//!
//! * with the flag off the committed catalogue holds no such stream and no such
//!   grant, so the broker is told nothing about it;
//! * with the flag on (the fragment merged in, as `fabric.tf` merges it) the
//!   catalogue parses, and the shipper's identity can produce to its own stream
//!   and to nothing else — no consume, no admin, no other stream (the ledger
//!   alone holds the stream's one consume grant, which is how it reads it);
//! * the flag is a variable that defaults to false and that no environment sets.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_events::event_fabric::catalogue::{Catalogue, KeyScope, Permission};

const CATALOGUE: &str = "infrastructure/event-fabric/streams.local.json";
const FRAGMENT: &str = "infrastructure/event-fabric/desk-operations.stream.json";
const PATCH: &str = "docs/archive/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch";
const STREAM: &str = "desk-operations.local";
/// Decision 33.491: each shipping service holds the identity it already uses on
/// the outcomes stream (`reflex:<chain>`), now also produce here; the SAN-to-
/// account table refuses two SANs mapped to one identity, so the two services
/// cannot share one.
const IDENTITIES: [&str; 2] = ["reflex:desk", "reflex:desk-deep"];

fn read(relative: &str) -> String {
    std::fs::read_to_string(qip_acceptance::repository_root().join(relative))
        .unwrap_or_else(|error| panic!("could not read {relative}: {error}"))
}

/// The catalogue `fabric.tf` hands the broker when the flag is on.
fn merged() -> Catalogue {
    let mut base: serde_json::Value = serde_json::from_str(&read(CATALOGUE)).expect("catalogue");
    let fragment: serde_json::Value = serde_json::from_str(&read(FRAGMENT)).expect("fragment");
    base["streams"]
        .as_array_mut()
        .expect("streams")
        .push(fragment["stream"].clone());
    base["grants"].as_array_mut().expect("grants").extend(
        fragment["grants"]
            .as_array()
            .expect("fragment grants")
            .clone(),
    );
    Catalogue::parse(base.to_string().as_bytes()).expect("the merged catalogue parses")
}

#[test]
fn with_the_flag_off_the_committed_catalogue_holds_no_desk_operations_stream_or_grant() {
    let committed = Catalogue::parse(read(CATALOGUE).as_bytes()).expect("the committed catalogue");
    assert!(
        !committed.streams().is_empty(),
        "premise: the committed catalogue declares streams"
    );
    assert!(
        committed.stream(STREAM).is_none(),
        "the stream is in the committed catalogue, flag or no flag"
    );
    assert!(
        committed
            .grants()
            .iter()
            .all(|grant| grant.stream != STREAM),
        "a desk-operations grant is in the committed catalogue, flag or no flag"
    );
}

#[test]
fn with_the_flag_on_the_shipper_can_produce_to_its_own_stream_and_nothing_else() {
    let catalogue = merged();
    let stream = catalogue
        .stream(STREAM)
        .expect("premise: the merged catalogue declares the stream");
    // Inside the fabric ceiling decision 33.5 states: no bigger a quota or
    // peak rate than the P1 stream the shipper used to share.
    assert!(stream.policy.byte_quota_per_producer() <= 262_144);
    assert!(stream.policy.peak_bytes_per_second() <= 262_144);

    for identity in IDENTITIES {
        let mine: Vec<_> = catalogue
            .grants()
            .iter()
            .filter(|grant| grant.identity == identity && grant.stream == STREAM)
            .collect();
        assert_eq!(
            mine.len(),
            1,
            "{identity} holds more than the one grant: {mine:?}"
        );
        assert_eq!(mine[0].stream, STREAM);
        assert_eq!(mine[0].permission, Permission::Produce);
        assert_eq!(mine[0].key_scope, KeyScope::OwnKey);
    }
    // And nobody else was given the stream beyond the operator's own admin
    // grants, which this fragment does not add.
    assert!(
        catalogue
            .grants()
            .iter()
            .filter(|grant| grant.stream == STREAM)
            .all(|grant| IDENTITIES.contains(&grant.identity.as_str())
                || (grant.identity == "ledger" && grant.permission == Permission::Consume)),
        "an identity other than the shippers and the ledger's read holds a grant on the stream"
    );
    assert_eq!(
        catalogue
            .grants()
            .iter()
            .filter(|grant| grant.stream == STREAM && grant.permission == Permission::Consume)
            .map(|grant| grant.identity.as_str())
            .collect::<Vec<_>>(),
        ["ledger"],
        "the ledger does not hold the stream's one consume grant, so it cannot join the group"
    );
}

#[test]
fn the_flag_is_a_variable_defaulting_to_false_that_no_environment_sets() {
    let patch = read(PATCH);
    assert!(
        patch.contains("+variable \"desk_operations_stream\" {"),
        "the patch declares no flag"
    );
    assert!(
        patch.contains("+  type        = bool\n+  default     = false\n"),
        "the flag does not default to false"
    );
    assert!(
        patch.contains("qip_events_config = var.desk_operations_stream ? jsonencode({")
            && patch.contains("}) : local.qip_events_config_base"),
        "with the flag off the catalogue is not the committed one byte for byte"
    );
    // The broker module's argument reads a local of the same name. It was
    // once renamed inside the module block, which Terraform refuses as an
    // unsupported argument, and the local was never declared: the patch must
    // declare `qip_events_config_base` in a `locals` block and leave the
    // module argument as an argument.
    assert!(
        patch.contains("+locals {\n")
            && patch.contains("+  qip_events_config_base")
            && patch.contains("-  qip_events_config  = file(")
            && patch.contains("+  qip_events_config  = local.qip_events_config\n"),
        "the patch does not declare the locals and point the module argument at them"
    );
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            !tfvars.contains("desk_operations_stream"),
            "{environment} sets the flag; it is off everywhere until the owner decides"
        );
    }
}

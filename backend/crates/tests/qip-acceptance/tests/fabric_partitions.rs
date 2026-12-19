//! Do the broker and the ledger read one partition count, from one place?
//!
//! `qip-fabricd` requires `QIP_EVENT_FABRIC_PARTITIONS` and `qip-ledgerd`
//! requires `QIP_LEDGER_FABRIC_PARTITIONS`, and a ledger reading fewer
//! partitions than the broker writes never books the rest. For a while the
//! ledger's count was a constant of its own in `fabric.tf` and the broker's
//! was not written at all, so the broker could not start and the two could
//! have been given different numbers. They are now both the catalogue's
//! `partitions` for the P1 outcomes stream, through one root local. This
//! holds that, on the text, since Terraform is not run by this suite.

use std::fs;

const CATALOGUE: &str = "infrastructure/event-fabric/streams.local.json";
const ROOT: &str = "infrastructure/terraform/fabric.tf";
const BROKER_TEMPLATE: &str =
    "infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl";
const BROKER_MODULE: &str = "infrastructure/terraform/modules/event-fabric-broker/main.tf";

fn read(relative: &str) -> String {
    fs::read_to_string(qip_acceptance::repository_root().join(relative))
        .unwrap_or_else(|error| panic!("could not read {relative}: {error}"))
}

/// The root with its comments removed, so a sentence about the rule is not
/// mistaken for the rule.
fn code(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_p1_stream_declares_the_one_partition_count() {
    let catalogue: serde_json::Value =
        serde_json::from_str(&read(CATALOGUE)).expect("the catalogue is JSON");
    let streams = catalogue["streams"].as_array().expect("streams");
    let p1: Vec<_> = streams
        .iter()
        .filter(|stream| stream["qos_class"] == "p1_outcomes")
        .collect();
    assert_eq!(p1.len(), 1, "premise: exactly one P1 outcomes stream");
    let count = p1[0]["partitions"]
        .as_u64()
        .expect("the P1 stream declares its partitions");
    assert!(
        (1..=1024).contains(&count),
        "{count} is outside what qip-fabricd and qip-ledgerd accept"
    );
    // Declared on a stream that is not the P1 stream would be a second
    // source nothing reads.
    for stream in streams {
        if stream["qos_class"] != "p1_outcomes" {
            assert!(
                stream.get("partitions").is_none(),
                "{} declares partitions, but only the P1 stream's is read",
                stream["name"]
            );
        }
    }
}

#[test]
fn broker_and_ledger_are_given_the_count_from_one_root_local() {
    let root = code(&read(ROOT));
    let source = "stream.partitions";
    assert_eq!(
        root.matches(source).count(),
        1,
        "the count must be read from the catalogue exactly once"
    );
    assert!(
        root.contains("partitions = local.fabric_partitions"),
        "the broker is not given local.fabric_partitions"
    );
    assert!(
        root.contains("ledger_fabric_partitions        = local.fabric_partitions"),
        "the ledger is not given local.fabric_partitions"
    );
    assert!(
        !root.contains("ledger_fabric_partitions        = 1")
            && !root.contains("fabric_partitions = 1"),
        "a literal partition count has come back"
    );
    let template = read(BROKER_TEMPLATE);
    assert!(
        template.contains("\nQIP_EVENT_FABRIC_PARTITIONS=${partitions}\n"),
        "the broker's environment file does not state its partition count"
    );
    assert!(
        read(BROKER_MODULE).contains("partitions                 = var.partitions"),
        "the broker module does not pass its partitions to the template"
    );
}

//! R12-FINOPS-8040: the journal disk has an attach path for its snapshot
//! schedule that needs no manual command.
//!
//! `modules/backup` finds the disks it covers by the `qip_journal` label, and
//! its attachment used to be a command an operator ran after every first boot
//! and replacement: "until it has been run for a given disk, that disk is
//! covered by nothing". The node's instance template can carry the policy on
//! its disk block, so the group attaches it when it creates the disk. This
//! suite fails if a labelled journal disk has no such path, which is the
//! regression that would put a replaced node's journal back to uncovered
//! without any plan showing it. The plan-level proof (admit, and refuse a
//! schedule from another region) is `modules/execution-node/tests/
//! snapshot.tftest.hcl`; the post-deploy proof on a real disk is
//! `scripts/post-deploy/verify-node-disk.sh`.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::fs;

fn read(relative: &str) -> String {
    let path = qip_acceptance::repository_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every `disk { ... }` block of `text` that carries the journal label, as text.
fn journal_disk_blocks(text: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim() == "disk {" {
            let mut depth = 0i32;
            let mut block = String::new();
            while i < lines.len() {
                depth +=
                    lines[i].matches('{').count() as i32 - lines[i].matches('}').count() as i32;
                block.push_str(lines[i]);
                block.push('\n');
                i += 1;
                if depth == 0 {
                    break;
                }
            }
            if block.contains("qip_journal") {
                blocks.push(block);
            }
        } else {
            i += 1;
        }
    }
    blocks
}

#[test]
fn every_labelled_journal_disk_in_the_node_module_carries_the_schedule_from_creation() {
    let main = read("infrastructure/terraform/modules/execution-node/main.tf");
    let blocks = journal_disk_blocks(&main);
    assert!(
        blocks.len() >= 2,
        "premise: the node template and the standby template each declare a labelled journal disk; found {}",
        blocks.len()
    );
    for block in &blocks {
        assert!(
            block.contains("resource_policies = var.journal_snapshot_policy == null ? [] : [var.journal_snapshot_policy]"),
            "a labelled qip_journal disk has no snapshot attach path, so nothing covers it until somebody runs a command:\n{block}"
        );
    }
}

#[test]
fn the_root_hands_each_node_the_backup_modules_schedule_only_in_its_own_region() {
    let root = read("infrastructure/terraform/main.tf");
    let call = root
        .split("module \"execution_node\" {")
        .nth(1)
        .expect("the execution_node module call");
    let call = call.split("\nmodule \"").next().expect("the call's body");
    assert!(
        call.contains("journal_snapshot_policy = each.value.region == var.region ? module.backup.snapshot_schedule_id : null"),
        "the node is not given the backup module's schedule, or is given one from another region, which Compute Engine refuses at apply"
    );
    let outputs = read("infrastructure/terraform/modules/backup/outputs.tf");
    assert!(
        outputs.contains("output \"snapshot_schedule_id\""),
        "the backup module exposes no policy id to attach"
    );
}

#[test]
fn the_variable_refuses_a_schedule_from_another_region_and_the_post_deploy_check_reads_the_real_disk()
 {
    let variables = read("infrastructure/terraform/modules/execution-node/variables.tf");
    assert!(
        variables.contains("regex(\"/regions/${var.region}/\""),
        "the region validation is gone"
    );
    let script = read("scripts/post-deploy/verify-node-disk.sh");
    assert!(
        script.contains("hyperdisk-balanced")
            && script.contains("journal-snapshots")
            && script.contains("compute disks describe")
    );
}

/// R12-FINOPS-8040: the post-deploy check selects the node's disks by
/// `component=execution-node` beside `qip_journal=true`, because the ledger's
/// archive disk and the broker's journal disks carry `qip_journal` too and the
/// script exited 1 on them. Both node disk blocks must set the label the
/// script filters on, or it finds no node disk.
#[test]
fn both_node_journal_disk_blocks_carry_the_component_label_the_post_deploy_check_filters_on() {
    let main = read("infrastructure/terraform/modules/execution-node/main.tf");
    let blocks = journal_disk_blocks(&main);
    assert!(
        blocks.len() >= 2,
        "premise: two labelled journal disk blocks, found {}",
        blocks.len()
    );
    for block in &blocks {
        assert!(
            block.contains("component = \"execution-node\""),
            "a node journal disk without component=execution-node is invisible to verify-node-disk.sh:\n{block}"
        );
    }
    let script = read("scripts/post-deploy/verify-node-disk.sh");
    assert!(
        script.contains("labels.qip_journal=true AND labels.component=execution-node"),
        "the script must filter on both labels"
    );
    for (module, label) in [
        ("ledgerd", "component = \"ledgerd\""),
        (
            "event-fabric-broker",
            "component   = \"event-fabric-broker\"",
        ),
    ] {
        let text = read(&format!(
            "infrastructure/terraform/modules/{module}/main.tf"
        ));
        assert!(
            text.contains(label),
            "premise: {module}'s disk carries its own component label"
        );
    }
}

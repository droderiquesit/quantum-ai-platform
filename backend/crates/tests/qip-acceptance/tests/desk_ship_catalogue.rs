//! Decision 33.449: a manifest that points a desk shipper at the fabric also
//! mounts the stream catalogue, because `qip_desk_ship::build` refuses to start
//! a shipper with `QIP_FABRIC_URL` set and `QIP_DESK_SHIP_CATALOGUE_PATH` not.
//!
//! The refusal is in the binary; this holds the other half. A manifest that
//! set the URL and not the catalogue would pass every plan and then stop the
//! process at its first start, which is the failure a deployment should have
//! met at review. Today no manifest sets the URL for a desk shipper, so the
//! check is vacuous on the tree and holds the next one that does: it fails the
//! commit that adds `QIP_FABRIC_URL` to a service's environment without the
//! catalogue beside it.
//!
//! Out of scope on purpose: `modules/ledgerd`, `modules/event-fabric-broker` and
//! the root `fabric.tf` (the fabric's consumer and server), `modules/execution-node`, whose `QIP_FABRIC_URL` is
//! the node's own producer (a different consumer that never calls
//! `qip_desk_ship::build`), and test fixtures.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::fs;
use std::path::{Path, PathBuf};

const URL: &str = "QIP_FABRIC_URL";
const CATALOGUE: &str = "QIP_DESK_SHIP_CATALOGUE_PATH";

/// The text with the characters a name can be split by removed, so a name
/// written as `"QIP_FABRIC_" + "URL"` or `"QIP_FABRIC_"~"URL"` (HCL, a
/// templated spelling, a shell concatenation) reads as the name it builds.
fn joined(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '"' | '\'' | '`' | '+' | '~' | '.') && !c.is_whitespace())
        .collect()
}

/// Whether `text` names `name`, spelled whole, joined, or as the lower-case
/// template variable a `.tftpl` is rendered from (`fabric_url`, which is how
/// the execution node's template receives it and how any module's would).
fn names(text: &str, name: &str, template_variable: &str) -> bool {
    text.contains(name)
        || joined(text).contains(name)
        || text.lines().any(|line| {
            line.trim_start()
                .starts_with(&format!("{template_variable} "))
                || line.contains(&format!("${{{template_variable}}}"))
        })
}

/// Files under `directory` that set the URL without the catalogue, read as
/// `(path, text)` pairs by `read_all`. A file "sets" the URL when the name
/// appears in any of those spellings and is not the node's module.
fn offenders(files: &[(String, String)]) -> Vec<String> {
    files
        .iter()
        .filter(|(path, text)| {
            !path.contains("modules/execution-node")
                // The ledger and the broker are the fabric's consumer and
                // server, not desk shippers: their `fabric_url` template
                // variable is the QIP_LEDGER_FABRIC_URL they read, and the
                // root's `fabric.tf` is where that is wired to them.
                && !path.contains("modules/ledgerd")
                && !path.contains("modules/event-fabric-broker")
                && !path.ends_with("infrastructure/terraform/fabric.tf")
                && !path.contains("/tests/")
                && names(text, URL, "fabric_url")
                && !names(text, CATALOGUE, "desk_ship_catalogue")
        })
        .map(|(path, _)| path.clone())
        .collect()
}

fn read_all(relative: &str, out: &mut Vec<(String, String)>) {
    let root = qip_acceptance::repository_root();
    let mut stack: Vec<PathBuf> = vec![root.join(relative)];
    while let Some(path) = stack.pop() {
        if path.is_dir() {
            for entry in fs::read_dir(&path).into_iter().flatten().flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.starts_with('.') {
                    stack.push(entry.path());
                }
            }
        } else if let Ok(text) = fs::read_to_string(&path) {
            let shown = path
                .strip_prefix(&root)
                .unwrap_or(Path::new(""))
                .display()
                .to_string();
            out.push((shown, text));
        }
    }
}

#[test]
fn no_manifest_points_a_desk_shipper_at_the_fabric_without_mounting_the_catalogue() {
    let mut files = Vec::new();
    for directory in [
        "infrastructure/terraform",
        "infrastructure/gitops",
        "infrastructure/environments",
    ] {
        read_all(directory, &mut files);
    }
    assert!(
        files.len() > 100,
        "premise: the walk read the deployment files, read {}",
        files.len()
    );
    // Premise: the walk would see a manifest that did set the catalogue.
    assert!(
        files.iter().any(|(_, text)| text.contains("QIP_UNIVERSE_CATALOGUE")
            || text.contains("QIP_EGRESS")),
        "premise: the walk sees environment variable names at all"
    );
    let bad = offenders(&files);
    assert!(
        bad.is_empty(),
        "these files set {URL} and not {CATALOGUE}; qip-desk-ship refuses to start without it: {bad:?}"
    );
}

/// Mutation: make `offenders` return nothing and the first assertion fails;
/// stop excluding the execution node and the third does.
#[test]
fn the_check_names_a_manifest_that_sets_the_url_alone() {
    let service = |path: &str, text: &str| (path.to_string(), text.to_string());
    let alone = [service(
        "infrastructure/gitops/envs/dev/api.yaml",
        "env:\n  - name: QIP_FABRIC_URL\n    value: https://10.0.36.10:9200\n",
    )];
    assert_eq!(offenders(&alone).len(), 1, "a URL alone was not named");
    let both = [service(
        "infrastructure/gitops/envs/dev/api.yaml",
        "QIP_FABRIC_URL=https://x:1\nQIP_DESK_SHIP_CATALOGUE_PATH=/etc/qip/streams.json\n",
    )];
    assert!(
        offenders(&both).is_empty(),
        "a URL beside the catalogue was named"
    );
    let node = [service(
        "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl",
        "QIP_FABRIC_URL=${fabric_url}\n",
    )];
    assert!(
        offenders(&node).is_empty(),
        "the node's own producer URL was named"
    );
}

/// Item 3 of the r101 ruling: the spellings a naive `contains` misses. Each of
/// these is a file that points a shipper at the fabric and says nothing of the
/// catalogue, and the check must name it; the decoys beside them must not be.
///
/// Mutation: replace `names` with a bare `contains` and the concatenated and
/// templated arms fail; drop `joined`'s `+` and the HCL concatenation arm does.
#[test]
fn the_check_names_the_url_in_its_split_aliased_and_templated_spellings() {
    let file = |path: &str, text: &str| vec![(path.to_string(), text.to_string())];
    let spellings = [
        ("one line", "env = { QIP_FABRIC_URL = \"https://x:1\" }\n"),
        ("hcl concatenation", "name = \"QIP_FABRIC_\" + \"URL\"\n"),
        ("hcl tilde join", "name = \"QIP_FABRIC_\"~\"URL\"\n"),
        (
            "alias constant",
            "locals { fabric_env = \"QIP_FABRIC_URL\" }\n",
        ),
        (
            "module template variable",
            "fabric_url = module.broker.url\n",
        ),
        ("tftpl substitution", "export FABRIC=${fabric_url}\n"),
    ];
    for (label, text) in spellings {
        let path = "infrastructure/terraform/modules/cloudrun/main.tf";
        assert_eq!(
            offenders(&file(path, text)).len(),
            1,
            "the {label} spelling of the URL was not named"
        );
        // The same file beside a catalogue, in the same spelling family, passes.
        let with_catalogue =
            format!("{text}QIP_DESK_SHIP_CATALOGUE_PATH = \"/etc/qip/streams.json\"\n");
        assert!(
            offenders(&file(path, &with_catalogue)).is_empty(),
            "the {label} file with the catalogue beside it was named"
        );
    }
    // Adjacent spellings that are not the URL: the token's and the partition's
    // variables share the prefix and must not be read as it.
    for decoy in [
        "QIP_FABRIC_TOKEN_FILE = x\n",
        "QIP_FABRIC_PARTITION = 1\n",
        "fabric_urls_note = 1\n",
    ] {
        assert!(
            offenders(&file(
                "infrastructure/terraform/modules/cloudrun/main.tf",
                decoy
            ))
            .is_empty(),
            "{decoy:?} was read as the fabric URL"
        );
    }
    // The catalogue named only in the tftpl spelling counts as named.
    assert!(
        offenders(&file(
            "infrastructure/terraform/modules/cloudrun/templates/env.tftpl",
            "QIP_FABRIC_URL=${fabric_url}\nQIP_DESK_SHIP_CATALOGUE_PATH=${desk_ship_catalogue}\n"
        ))
        .is_empty()
    );
}

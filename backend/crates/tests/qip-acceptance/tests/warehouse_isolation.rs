//! The research warehouse is fed by batch load and stays off the hot path
//! (R12-DATA-8127, GCP v2.1 p10 §9.2; decisions 33.95, 33.273, lane B133).
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(root().join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// No edge crate, and not the edge node, names the warehouse: no BigQuery
/// client, no `warehouse` module, no research dataset. An edge cell that could
/// reach the warehouse would put a network round trip into a pass the cell
/// takes alone (ADR 0008), and a warehouse outage into its failure modes.
///
/// The premise is asserted first: the scan walks real files, and the
/// deep brain, which does own the warehouse, is found by the same scan.
///
/// Mutation: add `// bigquery` to any file under `backend/crates/edge` — the
/// scan finds it and the first assertion fails.
#[test]
fn no_edge_crate_reaches_the_warehouse_and_the_deep_brain_alone_owns_it() {
    let needles = [
        "bigquery",
        "gcp::bigquery",
        "OutcomeSink",
        "research_dataset",
    ];
    let scan = |relative: &str| -> Vec<String> {
        let mut files = Vec::new();
        rust_files(&root().join(relative), &mut files);
        assert!(!files.is_empty(), "premise: {relative} holds Rust files");
        files
            .iter()
            .filter(|f| {
                let text = std::fs::read_to_string(f).unwrap().to_lowercase();
                needles.iter().any(|n| text.contains(&n.to_lowercase()))
            })
            .map(|f| f.display().to_string())
            .collect()
    };
    let edge = scan("backend/crates/edge");
    assert!(
        edge.is_empty(),
        "an edge crate names the warehouse: {edge:?}"
    );
    let node = scan("backend/crates/apps/qip-edge-node/src");
    assert!(
        node.is_empty(),
        "the edge node names the warehouse: {node:?}"
    );
    let brain = scan("backend/crates/apps/qip-deepbrain/src");
    assert!(
        brain.iter().any(|f| f.ends_with("warehouse.rs")),
        "premise: the same scan finds the deep brain's own warehouse module"
    );
    for manifest in std::fs::read_dir(root().join("backend/crates/edge")).unwrap() {
        let cargo = manifest.unwrap().path().join("Cargo.toml");
        if let Ok(text) = std::fs::read_to_string(&cargo) {
            assert!(
                !text.contains("qip-deepbrain"),
                "{} depends on the deep brain",
                cargo.display()
            );
        }
    }
}

/// The load check reads the table and prefix the deep brain writes, and fails
/// on a table with rows but no staged object (a streaming insert), on an empty
/// table, and passes on rows plus a staged object.
///
/// Mutation: change `-ge 1` on the staged-object count to `-ge 0` — the
/// streaming case passes and its assertion fails.
#[test]
fn the_warehouse_load_check_names_the_deep_brains_table_and_prefix_and_fails_without_a_staged_load()
{
    use std::os::unix::fs::PermissionsExt;
    let script = read("scripts/post-deploy/warehouse-load.sh");
    let warehouse = read("backend/crates/apps/qip-deepbrain/src/warehouse.rs");
    let value = |name: &str| {
        script
            .lines()
            .find_map(|l| l.strip_prefix(&format!("{name}=\"")))
            .and_then(|r| r.strip_suffix('"'))
            .unwrap_or_else(|| panic!("the script sets {name}"))
            .to_string()
    };
    assert!(warehouse.contains(&format!("OUTCOMES_TABLE: &str = \"{}\"", value("TABLE"))));
    assert!(warehouse.contains(&format!(
        "STAGING_PREFIX: &str = \"{}\"",
        value("STAGING_PREFIX")
    )));
    assert!(script.contains("dataset=\"qip_${ENVIRONMENT}_research\""));
    assert!(script.contains("bucket=\"qip-${ENVIRONMENT}-segments-${REGION}\""));
    let catalogue = read("infrastructure/terraform/catalogue.tf");
    assert!(catalogue.contains("replace(\"qip-${var.environment}_research\", \"-\", \"_\")"));
    assert!(catalogue.contains("\"qip-${var.environment}-segments-${var.region}\""));

    let dir = std::env::temp_dir().join(format!("qip-warehouse-load-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stub = |name: &str, body: &str| {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let run = |rows: &str, staged: &str| {
        stub("bq", &format!("printf 'n\\n{rows}\\n'"));
        stub("gcloud", &format!("printf '{staged}'"));
        let out = Command::new("bash")
            .arg(root().join("scripts/post-deploy/warehouse-load.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "p")
            .env("ENVIRONMENT", "dev")
            .env("REGION", "us-east4")
            .output()
            .unwrap();
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let (code, text) = run(
        "12",
        "gs://b/warehouse-staging/resolved_outcomes/a.ndjson\\n",
    );
    assert_eq!(code, Some(0), "{text}");
    let (code, text) = run("0", "gs://b/x\\n");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("no load has landed"), "{text}");
    let (code, text) = run("12", "");
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("did not arrive by batch load"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

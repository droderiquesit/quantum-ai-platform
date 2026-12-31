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

/// The load check asks BigQuery and Cloud Storage about the names the deep
/// brain and Terraform use, and fails on a table with rows but no staged
/// object (a streaming insert), on an empty table, and on inputs that are not
/// plain.
///
/// The stubs record their argv, so the assertions read what the script
/// actually asked, not only how it ended. A script that counted the wrong
/// table, or listed the wrong prefix, would pass the exit-code cases.
///
/// Mutations: change `-ge 1` on the staged-object count to `-ge 0` (streaming
/// case passes, its assertion fails); change `TABLE=` or the dataset spelling
/// (the argv assertions fail); drop the ENVIRONMENT regex (the `Dev;x` case
/// stops being refused); drop the MIN_ROWS floor (the zero case runs).
#[test]
fn the_warehouse_load_check_asks_for_the_deep_brains_table_and_prefix_and_refuses_what_is_not_plain()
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
    let catalogue = read("infrastructure/terraform/catalogue.tf");
    assert!(catalogue.contains("replace(\"qip-${var.environment}_research\", \"-\", \"_\")"));
    assert!(catalogue.contains("\"qip-${var.environment}-segments-${var.region}\""));

    let dir = std::env::temp_dir().join(format!("qip-warehouse-load-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let argv = dir.join("argv");
    let stub = |name: &str, body: &str| {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    let run = |rows: &str, staged: &str, environment: &str, min_rows: Option<&str>| {
        let _ = std::fs::remove_file(&argv);
        let record = format!("echo \"{{}} $*\" >> {}", argv.display());
        stub(
            "bq",
            &format!("{}\nprintf 'n\\n{rows}\\n'", record.replace("{}", "bq")),
        );
        stub(
            "gcloud",
            &format!("{}\nprintf '{staged}'", record.replace("{}", "gcloud")),
        );
        let mut command = Command::new("bash");
        command
            .arg(root().join("scripts/post-deploy/warehouse-load.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "proj-x")
            .env("ENVIRONMENT", environment)
            .env("REGION", "us-east4");
        if let Some(floor) = min_rows {
            command.env("MIN_ROWS", floor);
        }
        let out = command.output().unwrap();
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
            std::fs::read_to_string(&argv).unwrap_or_default(),
        )
    };
    let staged = "gs://b/warehouse-staging/resolved_outcomes/a.ndjson\\n";
    let (code, text, asked) = run("12", staged, "dev", None);
    assert_eq!(code, Some(0), "{text}");
    assert!(
        asked.contains("proj-x.qip_dev_research.resolved_outcomes"),
        "bq was not asked about the research dataset's table: {asked}"
    );
    assert!(
        asked.contains("gs://qip-dev-segments-us-east4/warehouse-staging/resolved_outcomes/"),
        "gcloud was not asked about the staging prefix: {asked}"
    );
    let (code, text, _) = run("0", "gs://b/x\\n", "dev", None);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("no load has landed"), "{text}");
    let (code, text, _) = run("12", "", "dev", None);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("did not arrive by batch load"), "{text}");
    let (code, text, asked) = run("12", staged, "dev", Some("0"));
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("MIN_ROWS"), "{text}");
    assert!(
        asked.is_empty(),
        "a refused floor must not reach bq: {asked}"
    );
    let (code, text, asked) = run("12", staged, "Dev;x", None);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("plain lowercase name"), "{text}");
    assert!(
        asked.is_empty(),
        "a refused environment must not reach bq: {asked}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The edge node and every edge crate declare no dependency on the deep brain
/// or on a warehouse client: the source scan above reads code, this reads the
/// manifests, so a dependency added without a use still fails.
///
/// Mutation: add `qip-deepbrain.workspace = true` to
/// `backend/crates/apps/qip-edge-node/Cargo.toml` — the assertion fails.
#[test]
fn no_edge_manifest_depends_on_the_deep_brain_or_a_warehouse_client() {
    let mut manifests = vec![root().join("backend/crates/apps/qip-edge-node/Cargo.toml")];
    for entry in std::fs::read_dir(root().join("backend/crates/edge")).unwrap() {
        manifests.push(entry.unwrap().path().join("Cargo.toml"));
    }
    let mut read_any = 0;
    for manifest in manifests {
        let Ok(text) = std::fs::read_to_string(&manifest) else {
            continue;
        };
        read_any += 1;
        for banned in ["qip-deepbrain", "bigquery", "warehouse"] {
            assert!(
                !text.to_lowercase().contains(banned),
                "{} names {banned}",
                manifest.display()
            );
        }
    }
    assert!(
        read_any >= 5,
        "premise: the walk read the edge manifests, read {read_any}"
    );
}

/// With the B80 cloud-storage patch applied to the committed dev tfvars in
/// memory, dev has both switches the catalogue's `deepbrain_warehouse` needs,
/// so the deep brain is handed the warehouse variables `warehouse.rs` reads.
/// Before the patch dev has only `enable_bigquery`, and the premise is
/// asserted so the test cannot pass because the file already said true.
///
/// Mutation: change the patch's `+` line to `= false` — the post-patch
/// assertion fails.
#[test]
fn the_cloud_storage_patch_gives_dev_both_switches_the_warehouse_catalogue_entry_needs() {
    let tfvars = read("infrastructure/environments/dev/terraform.tfvars");
    let patch = read(
        "docs/archive/blueprint/lanes/wave1204-B80-R12-SEC-9134-enable-cloud-storage-protected.patch",
    );
    let switch = |text: &str, key: &str| {
        text.lines().find_map(|l| {
            let (k, v) = l.split_once('=')?;
            (k.trim() == key).then(|| v.split('#').next().unwrap().trim().to_string())
        })
    };
    assert_eq!(switch(&tfvars, "enable_bigquery").as_deref(), Some("true"));
    assert_eq!(
        switch(&tfvars, "enable_cloud_storage").as_deref(),
        Some("false"),
        "premise: dev has not yet flipped cloud storage"
    );
    let removed: Vec<&str> = patch
        .lines()
        .filter(|l| l.starts_with("-enable_cloud_storage"))
        .collect();
    let added: Vec<&str> = patch
        .lines()
        .filter(|l| l.starts_with("+enable_cloud_storage"))
        .collect();
    assert_eq!((removed.len(), added.len()), (1, 1), "one flip");
    let patched: String = tfvars
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("enable_cloud_storage") {
                added[0][1..].to_string()
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        switch(&patched, "enable_cloud_storage").as_deref(),
        Some("true")
    );
    assert_eq!(switch(&patched, "enable_bigquery").as_deref(), Some("true"));
    let catalogue = read("infrastructure/terraform/catalogue.tf");
    assert!(
        catalogue
            .contains("deepbrain_warehouse = var.enable_bigquery && var.enable_cloud_storage ? {")
    );
}

/// R12-DATA-8127 (reader round r97): an empty table is told apart from a broken
/// load by one number the person supplies, the deep brain's evaluation count.
/// Empty with none resolved is UNMEASURED and exits 0; empty with some resolved
/// or an unstated count is a failure; `REQUIRE_ROWS=1` makes any empty table a
/// failure; a table with rows is judged exactly as before.
///
/// Mutations: drop the `EVALUATIONS = 0` condition (the unstated and non-zero
/// cases stop failing); drop the `REQUIRE_ROWS` test (the strict case passes);
/// make the empty-table branch exit 1 (the UNMEASURED case fails); let the
/// UNMEASURED branch fall through to the staging check (the staging stub, which
/// holds nothing, turns it into a failure).
#[test]
fn an_empty_warehouse_is_unmeasured_only_when_the_deep_brain_resolved_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("qip-warehouse-empty-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let stub = |name: &str, body: &str| {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    // `bq` answers a table of the given size; `gcloud` lists nothing staged.
    let run = |rows: &str, evaluations: Option<&str>, require: Option<&str>| {
        stub("bq", &format!("printf 'n\\n{rows}\\n'"));
        stub("gcloud", "true");
        let mut command = Command::new("bash");
        command
            .arg(root().join("scripts/post-deploy/warehouse-load.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("PROJECT", "proj-x")
            .env("ENVIRONMENT", "dev")
            .env("REGION", "us-east4");
        if let Some(value) = evaluations {
            command.env("EVALUATIONS", value);
        }
        if let Some(value) = require {
            command.env("REQUIRE_ROWS", value);
        }
        let out = command.output().unwrap();
        (
            out.status.code(),
            format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ),
        )
    };
    let (code, text) = run("0", Some("0"), None);
    assert_eq!(
        code,
        Some(0),
        "an empty table with nothing resolved must not fail: {text}"
    );
    assert!(text.contains("UNMEASURED"), "{text}");
    assert!(
        !text.contains("staged object"),
        "the unmeasured branch went on to the staging check: {text}"
    );
    let (code, text) = run("0", None, None);
    assert_eq!(
        code,
        Some(1),
        "an unstated evaluation count is not evidence of none: {text}"
    );
    assert!(text.contains("no load has landed"), "{text}");
    let (code, text) = run("0", Some("7"), None);
    assert_eq!(
        code,
        Some(1),
        "resolved outcomes and an empty table is the defect: {text}"
    );
    let (code, text) = run("0", Some("0"), Some("1"));
    assert_eq!(code, Some(1), "REQUIRE_ROWS=1 is the strict case: {text}");
    assert!(text.contains("no load has landed"), "{text}");
    // Rows present: judged as before (the stub lists nothing staged, so it
    // fails on the staging half, never on the evaluation count).
    let (code, text) = run("12", Some("0"), None);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("did not arrive by batch load"), "{text}");
    // A malformed count is refused rather than read as zero.
    let (code, text) = run("0", Some("none"), None);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("EVALUATIONS is a whole number"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The warehouse arm reaches Google through the sidecar listener: the
/// catalogue's arm sets `QIP_GCP_ENDPOINT` from `local.gcp_endpoint`, which is
/// the egress module's `gcp` endpoint, which is the committed bootstrap's `gcp`
/// listener on loopback, and the deep brain's catalogue entry carries the
/// proxy. A load staged through an endpoint no listener serves would fail the
/// first upload, not the start.
///
/// Mutations: point the arm at another local; change the `gcp` listener's port in
/// the bootstrap so it differs from the manifest's endpoint; set the deep
/// brain's `egress_proxy = false`.
#[test]
fn the_warehouse_arms_endpoint_is_the_listener_the_deep_brains_sidecar_serves() {
    let catalogue = read("infrastructure/terraform/catalogue.tf");
    assert!(
        catalogue.contains("gcp_endpoint = module.egress_proxy.endpoints[\"gcp\"]"),
        "local.gcp_endpoint is not the egress module's gcp endpoint"
    );
    let arm = catalogue
        .split("local.deepbrain_warehouse == null ? {} : {")
        .nth(1)
        .and_then(|rest| rest.split("},").next())
        .expect("premise: the warehouse arm");
    assert!(
        arm.contains("QIP_GCP_ENDPOINT") && arm.contains("local.gcp_endpoint"),
        "the warehouse arm does not set QIP_GCP_ENDPOINT from local.gcp_endpoint: {arm}"
    );
    let envoy = read("infrastructure/egress/envoy.yaml");
    let gcp = envoy
        .split("    - name: gcp\n")
        .nth(1)
        .and_then(|rest| rest.split("\n    - name: ").next())
        .expect("the bootstrap's gcp listener");
    let port = gcp
        .lines()
        .find_map(|line| line.split("port_value: ").nth(1))
        .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
        .expect("the listener's port");
    assert!(gcp.contains("address: 127.0.0.1"));
    let module = read("infrastructure/terraform/modules/egress-proxy/outputs.tf");
    assert!(
        module.contains("\"http://127.0.0.1:${listener.port}\""),
        "the module's endpoints are not loopback listeners"
    );
    // The deep brain's entry is the one carrying the proxy.
    let deepbrain = catalogue
        .split("    deepbrain = {")
        .nth(1)
        .expect("the deep brain's catalogue entry");
    let deepbrain = &deepbrain[..deepbrain.find("\n    }\n").unwrap_or(deepbrain.len())];
    assert!(
        deepbrain
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .contains("egress_proxy = true"),
        "the deep brain's entry carries no egress proxy sidecar"
    );
    // And the manifest the entry renders names the sidecar listening on `port`.
    let manifest = read("infrastructure/gitops/envs/dev/deepbrain.yaml");
    assert!(
        manifest.contains("name: qip-egress"),
        "the deep brain's manifest has no egress sidecar"
    );
    assert_eq!(
        port, "9101",
        "the gcp listener moved; the examples that name it must move with it"
    );
}

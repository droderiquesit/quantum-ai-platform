//! The release step's protected patches, held to their purpose before a person
//! applies them.
//!
//! Owner decision 33 (2026-12-10) leaves every change to a protected path —
//! `.github/**`, `infrastructure/terraform/variables.tf`,
//! `infrastructure/environments/**` — to a person at release, as a patch file
//! under `docs/blueprint/lanes/`. A patch nobody runs is a claim nobody checks:
//! readers on 2026-12-11 refuted R12-SEC-10053, R12-SEC-7014, R12-SEC-9122 and
//! others because the patch existed and nothing in the suite would notice it
//! going stale, losing a line, or saying the wrong thing.
//!
//! Each test here copies the files a patch touches into a scratch directory,
//! applies the patches in the release step's order, and asserts the property
//! the patch exists for on the result. Once a person has applied a patch to the
//! tree, its reverse applies instead and it is skipped, so the same test holds
//! the tree afterwards. A patch that applies neither way is stale, and that is
//! a failure, not a skip.
//!
//! The release order is `docs/blueprint/lanes/wave1210-release-step.md`'s:
//! 33.263 (bundle date) before 33.260 (kms split) before 33.225 (t5-04), and
//! 33.264 (R12-SEC-10002) before 33.271 (R12-SEC-9122); and, for the dev
//! perimeter (33.296, 33.298), R12-SEC-9129's first enable before
//! R12-SEC-10055's registry hunk before the enforcing hunk.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::repository_root;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const BUNDLE_DATE: &str = "docs/blueprint/lanes/l6-sec-7014-bundle-date-protected.patch";
const NODE_ENABLE: &str = "docs/blueprint/lanes/node-enable-newyork-1-protected.patch";
/// R12-EXEC-5081 (decisions 33.111, 33.112, 33.317): dev's deep brain mounts
/// the factory plan, and the market-reference ADR is accepted unnumbered.
const FACTORY_MOUNT: &str =
    "docs/blueprint/lanes/wave1204-B79-R12-EXEC-5081-dev-mount-protected.patch";
const KMS_SPLIT: &str = "docs/blueprint/lanes/l6-sec-10053-kms-split-protected.patch";
const MODEL_PACK: &str = "docs/blueprint/lanes/t5-04-R12-REASON-7203.patch";
const TRUST_BUNDLE: &str =
    "docs/blueprint/lanes/wave1204-B79-R12-SEC-7014-trust-bundle-post-apply-protected.patch";
const GROUP_ONLY_ROOT: &str = "docs/blueprint/lanes/wave1204-B12-R12-SEC-10002-protected.patch";
const GROUP_ONLY_GRANT: &str = "docs/blueprint/lanes/wave1204-B10-SEC-9122-protected.patch";
const MERGE_RIGHTS: &str = "docs/blueprint/lanes/wave1204-B79-R12-GOV-9067-protected.patch";
const RESOURCE_LOCATIONS: &str = "docs/blueprint/lanes/wave1204-B22-R12-GOV-10004-protected.patch";
const MODEL_UPLOAD: &str = "docs/blueprint/lanes/wave1204-B20-R12-MODEL-10084-protected.patch";
const CREDENTIAL_WORKFLOWS: &str =
    "docs/blueprint/lanes/l6-sec-9068-credential-workflows-protected.patch";
/// Lane B20's plan-only workflow (R12-CICD-9103). Since decision 33.319 the
/// credential-workflows patch puts plan.yml on the refused list and gives it
/// the guard step, so it applies after this one.
const PLAN_WORKFLOW: &str = "docs/blueprint/lanes/wave1204-B20-R12-CICD-9103-protected.patch";
const EXEC_5075: &str = "docs/blueprint/lanes/wave1204-B82-R12-EXEC-5075-protected.patch";
/// Decision 33.14's broker half (R12-SEC-9128), applied after the node.
const FABRIC_BROKER: &str =
    "docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch";

/// The dev VPC Service Controls perimeter's first enable (R12-SEC-9129), the
/// Artifact Registry hunk that applies only after it (R12-SEC-10055), and the
/// enforcing hunk seven days later (decisions 33.296, 33.298).
const PERIMETER_FIRST: &str = "docs/blueprint/lanes/wave1204-B83-R12-SEC-9129-protected.patch";
const PERIMETER_REGISTRY: &str = "docs/blueprint/lanes/wave1204-B83-R12-SEC-10055-protected.patch";

/// The patches a perimeter hunk (or, since lane B85, the dev peer-mesh
/// patch) applies after, in the release step's order, or `None` for a patch
/// outside those sequences.
fn perimeter_predecessors(name: &str) -> Option<&'static [&'static str]> {
    match name {
        // Decision 33.469: private egress is stated in dev after the pool is
        // flipped on, and the flip follows the switch's declaration.
        "wave1204-B131-R12-CICD-10045-build-pool-private-egress-on.patch" => Some(&[
            "docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-private-egress-switch.patch",
            "docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-flip.patch",
        ]),
        "wave1204-B83-R12-SEC-10055-protected.patch" => Some(&[PERIMETER_FIRST]),
        "wave1204-B83-R12-SEC-9129-enforce-protected.patch" => {
            Some(&[PERIMETER_FIRST, PERIMETER_REGISTRY])
        }
        // R12-GCP-8035 (decision 33.153): the prod-regions patch edits ADR
        // 0035's status line beside the superseded-in-part lines the peer-mesh
        // patch adds, so it applies after the dev chain and the peer-mesh
        // patch, in that order.
        "wave1204-B132-R12-GCP-8035-prod-regions-protected.patch" => {
            Some(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER, PEER_MESH])
        }
        // R12-LEDGER-5014 (decision 33.487): the node's plan and pricing sit on
        // the two lines the quote-limits patch writes beside, so it follows it.
        "wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch" => {
            Some(&[NODE_ENABLE, EXEC_5075])
        }
        // Decision 33.490: the shippers' token hashes sit in the broker's
        // identities map the token patch adds.
        "wave1204-B135-R12-LEDGER-5018-shipper-token-hashes-protected.patch" => Some(&[
            NODE_ENABLE,
            EXEC_5075,
            FABRIC_BROKER,
            FABRIC_TOKEN,
            BROKER_REFLEX,
            "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch",
        ]),
        // Decision 33.174's peer mesh (lane B85) is written for the tree dev's
        // node, quote-limit and broker patches leave, in that order.
        "wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch" => {
            Some(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER])
        }
        // Decision 33.331's hash line sits in the broker block decision
        // 33.14's patch adds, which follows the node patches.
        "wave1204-B23-R12-SEC-9128-fabric-token-protected.patch" => {
            Some(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER])
        }
        // Decision 33.338's reflex_access sits after the hash line in the
        // same broker block, so it follows the token patch.
        "wave1204-B23-R12-SEC-9128-broker-reflex-access-protected.patch" => {
            Some(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER, FABRIC_TOKEN])
        }
        // R12-LEDGER-5006/R12-DATA-9185/R12-LEDGER-5013 (lane B28): the
        // ledgerd deploy patch adds its matrix entry and exclusion edits
        // after the broker's (33.14), and replaces the `boot_image` line
        // inside the `ledgerd` block B80's patch adds (33.17), so it applies
        // only on the tree those leave, in that order.
        // R12-FABRIC-8076 (lane B28, decision 33.121): the quorum's second
        // and third brokers and the managed log sit in the broker block,
        // after the token's hash line and the Reflex access block.
        "wave1204-B28-R12-FABRIC-8076-quorum-protected.patch" => Some(&[
            NODE_ENABLE,
            EXEC_5075,
            FABRIC_BROKER,
            FABRIC_TOKEN,
            BROKER_REFLEX,
        ]),
        // R12-OBS-9146 (lane B133): the fabric log's database replaces the
        // owner placeholder in the quorum patch's `managed_log` block, and its
        // resource sits in the data module beside the registry's table.
        "wave1204-B133-R12-OBS-9146-fabric-log-database-protected.patch" => Some(&[
            NODE_ENABLE,
            EXEC_5075,
            FABRIC_BROKER,
            FABRIC_TOKEN,
            BROKER_REFLEX,
            "docs/blueprint/lanes/wave1204-B28-R12-FABRIC-8076-quorum-protected.patch",
            B80_ENABLE_SPANNER,
        ]),
        // R12-OBS-10057 (lane B133): the Monitoring route is inserted after the
        // Spanner route, in the same bootstrap and allowlist.
        "wave1204-B133-R12-OBS-10057-monitoring-egress-protected.patch" => {
            Some(&[B133_SPANNER_EGRESS])
        }
        // R12-OBS-3118 (lane B133, decision 33.464): the exporter's variables
        // sit beside the registry's and the warehouse's in the deep brain's
        // manifest and catalogue, and name the Monitoring route the egress
        // patches add.
        "wave1204-B133-R12-OBS-3118-metrics-export-protected.patch" => Some(&[
            B133_SPANNER_EGRESS,
            B133_MONITORING_EGRESS,
            B133_DEEPBRAIN_MANIFEST,
            B133_WAREHOUSE_MANIFEST,
        ]),
        // R12-OBS-3118 / R12-OBS-10057 (lane B133, decision 33.464): the gate
        // flip is a distinct release act after the read-back; it follows the
        // whole B133 chain.
        "wave1204-B133-R12-OBS-3118-gate-flip-protected.patch" => Some(&[
            B133_SPANNER_EGRESS,
            B133_MONITORING_EGRESS,
            B133_DEEPBRAIN_MANIFEST,
            B133_WAREHOUSE_MANIFEST,
            B133_METRICS_EXPORT,
        ]),
        // R12-DATA-8127 (lane B133): the warehouse variables follow the
        // registry's in the deep brain's environment block, whose
        // `QIP_GCP_ENDPOINT` pair they rely on.
        "wave1204-B133-R12-DATA-8127-warehouse-manifest-protected.patch" => {
            Some(&[B133_DEEPBRAIN_MANIFEST])
        }
        "wave1204-B28-ledgerd-deploy-image-protected.patch" => {
            Some(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER, LEDGERD_DEV])
        }
        // R12-SEC-9064 (decision 33.391): the dev tfvars line sets a variable
        // the root patch declares, so it applies after it.
        "wave1204-B134-R12-SEC-9064-scout-vpc-dev-tfvars-protected.patch" => Some(&[SCOUT_VPC]),
        // Decision 33.526: GCP-8035's prod-guard follows the prod-regions
        // patch, which follows the node chain and the B85 peer-mesh patch.
        "wave1204-B132-R12-GCP-8035-prod-guard-protected.patch" => Some(&[
            NODE_ENABLE,
            EXEC_5075,
            FABRIC_BROKER,
            PEER_MESH,
            "docs/blueprint/lanes/wave1204-B132-R12-GCP-8035-prod-regions-protected.patch",
        ]),
        // Decision 33.526: the node archive probe and the node ledger read
        // follow GOV-6120 and the probe, respectively; both wait on a re-cut
        // today, named in docs/blueprint/release-patch-order.txt.
        "wave1204-B130-R12-FABRIC-8092-node-probe-archive-apps.patch" => {
            Some(&["docs/blueprint/lanes/wave1204-B29-R12-GOV-6120-node-catalogue-authority.patch"])
        }
        "wave1204-B130-R12-LEDGER-5018-node-ledger-read-apps.patch" => Some(&[
            "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-8092-node-probe-archive-apps.patch",
        ]),
        _ => None,
    }
}

/// B80's dev ledgerd block (33.169), which lane B28's deploy patch edits.
const LEDGERD_DEV: &str =
    "docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch";

/// The tail appenders of the root `variables.tf` and of dev's `terraform.tfvars`
/// (decision 33.526). Each was cut against a tree without the others, so no
/// order of them applied; they now apply in one canonical order, each re-cut on
/// its predecessors with its added and removed lines unchanged and only the
/// anchors moved. `variables.tf`: resource locations, notes flag, scout VPC,
/// desk operations. Dev tfvars: the perimeter's first enable, notes flag, scout
/// VPC. A test that names one of them gets the ones before it, because on any
/// other tree its tail context is not there.
const NOTES_FLAG: &str =
    "docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-notes-flag.patch";

fn tail_predecessors(patch: &str) -> &'static [&'static str] {
    if patch == NOTES_FLAG {
        &[RESOURCE_LOCATIONS, PERIMETER_FIRST]
    } else if patch == SCOUT_VPC {
        &[RESOURCE_LOCATIONS, NOTES_FLAG]
    } else if patch.ends_with("wave1204-B134-R12-SEC-9064-scout-vpc-dev-tfvars-protected.patch") {
        &[PERIMETER_FIRST, NOTES_FLAG]
    } else if patch == DESK_OPERATIONS_STREAM {
        &[RESOURCE_LOCATIONS, NOTES_FLAG, SCOUT_VPC]
    } else {
        &[]
    }
}

/// `patches` with every tail predecessor, transitively, placed before the
/// patch that needs it and listed once.
fn with_tail_predecessors<'a>(patches: &[&'a str]) -> Vec<&'a str> {
    fn place<'a>(patch: &'a str, out: &mut Vec<&'a str>) {
        if out.contains(&patch) {
            return;
        }
        for before in tail_predecessors(patch) {
            place(before, out);
        }
        out.push(patch);
    }
    let mut out = Vec::new();
    for patch in patches {
        place(patch, &mut out);
    }
    out
}

static SCRATCHES: AtomicUsize = AtomicUsize::new(0);

/// A scratch copy of the files some patches touch, with the patches applied.
struct Scratch {
    dir: PathBuf,
    /// The tree the copied files came from; `read` falls back to it.
    source: PathBuf,
}

impl Scratch {
    /// Copy every file the patches name from the repository and apply them in
    /// order. Each patch is skipped when the scratch copy (that is, the tree)
    /// already holds it.
    fn applying(patches: &[&str]) -> Scratch {
        let root = repository_root();
        Scratch::applying_in(&root, patches)
    }

    /// As `applying`, reading the tree's files from `tree` instead of the
    /// repository root: how a test asks what the helpers do on a tree that
    /// already holds a release chain. The patch files still come from the
    /// repository.
    fn applying_in(tree: &Path, patches: &[&str]) -> Scratch {
        let expanded = with_tail_predecessors(patches);
        let patches: &[&str] = &expanded;
        let root = repository_root();
        let dir = std::env::temp_dir().join(format!(
            "qip-release-step-{}-{}",
            std::process::id(),
            SCRATCHES.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        // Its own repository, so `git apply` reads paths relative to the
        // scratch directory whatever the temporary directory sits inside.
        assert!(
            git(&dir, &["init", "-q"]),
            "premise: git can initialise a scratch repository"
        );
        // Every file any patch names is copied before anything is applied or
        // reversed, so a chain is judged on the tree's files alone.
        let copy_files = |dir: &Path, patches: &[&str]| {
            for patch in patches {
                let path = root.join(patch);
                assert!(path.is_file(), "premise: {patch} exists");
                let text = std::fs::read_to_string(&path).expect("read the patch");
                let touched: Vec<&str> = text
                    .lines()
                    .filter_map(|line| line.strip_prefix("+++ b/"))
                    // `diff -u` writes a tab and a timestamp after the path.
                    .map(|path| path.split('\t').next().unwrap_or(path))
                    .collect();
                assert!(!touched.is_empty(), "premise: {patch} touches no file");
                for file in &touched {
                    let target = dir.join(file);
                    let source = tree.join(file);
                    if target.exists() || !source.exists() {
                        continue;
                    }
                    std::fs::create_dir_all(target.parent().expect("a parent")).expect("mkdir");
                    std::fs::copy(&source, &target).expect("copy into the scratch");
                }
            }
        };
        copy_files(&dir, patches);
        // First the order the release step applies them in, each patch skipped
        // when the tree already holds it: its added lines are in the scratch
        // files, or its reverse applies. The added-line check is what lets a
        // tree that later patches sat on top of count as landed; its reverse
        // no longer applies alone there.
        let sequential = |dir: &Path| -> Result<(), String> {
            for patch in patches {
                let patch_arg = root.join(patch).display().to_string();
                let text = std::fs::read_to_string(&patch_arg).expect("read the patch");
                if qip_acceptance::patch_added_lines_hold(&text, None, |file| {
                    std::fs::read_to_string(dir.join(file)).ok()
                }) {
                    continue;
                }
                if git(dir, &["apply", "--check", "-R", &patch_arg]) {
                    continue;
                }
                if !git(dir, &["apply", "--check", &patch_arg]) {
                    return Err(format!(
                        "{patch} applies neither forward nor in reverse on the tree with the \
                         patches before it in the release order: it is stale, and the release \
                         step would stop on it"
                    ));
                }
                assert!(git(dir, &["apply", &patch_arg]), "applying {patch}");
            }
            Ok(())
        };
        let Err(first) = sequential(&dir) else {
            return Scratch {
                dir,
                source: tree.to_path_buf(),
            };
        };
        // A chain whose later patches edit the lines of earlier ones (the
        // broker patch under the token and Reflex patches, the seed-list patch
        // under the release patch) does not reverse one patch at a time once
        // it has landed, and asking each in turn called a landed chain stale.
        // Unwind what the tree holds in the chain's own reverse order and
        // apply the whole chain again forward, which proves it applies.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        assert!(
            git(&dir, &["init", "-q"]),
            "premise: git can initialise a scratch repository"
        );
        // Every patch of this lane's chain can sit on top of the ones a test
        // names (the apps patches and the release patch over the dev chain), so
        // the unwind covers the whole chain and not only the test's own part;
        // each is reversed only if the tree holds it.
        // The whole release can sit on top of the chain a test names: this
        // lane's patches and every patch of the workflow sequence. They are
        // unwound together, until none more reverses, which is how
        // `unwind_held` reaches the committed state of a tree the release
        // has landed in.
        let held = sequence_and_lane(&release_workflow_sequence());
        let mut unwind: Vec<&str> = held.iter().map(String::as_str).collect();
        unwind.extend(
            patches
                .iter()
                .filter(|patch| !held.iter().any(|h| h == *patch)),
        );
        copy_files(&dir, &unwind);
        restore_trailer_placeholder(&dir);
        for _ in 0..unwind.len() {
            let mut progress = false;
            for patch in unwind.iter().rev() {
                let patch_arg = root.join(patch).display().to_string();
                if git(&dir, &["apply", "-R", &patch_arg]) {
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        for patch in patches {
            let patch_arg = root.join(patch).display().to_string();
            let text = std::fs::read_to_string(&patch_arg).expect("read the patch");
            if qip_acceptance::patch_added_lines_hold(&text, None, |file| {
                std::fs::read_to_string(dir.join(file)).ok()
            }) {
                continue;
            }
            assert!(
                git(&dir, &["apply", "--check", &patch_arg]),
                "{first}; and unwinding the chain the tree holds, {patch} still does not apply"
            );
            assert!(git(&dir, &["apply", &patch_arg]), "applying {patch}");
        }
        Scratch {
            dir,
            source: tree.to_path_buf(),
        }
    }

    /// A file as the patched release would hold it: the scratch copy when a
    /// patch touched it, the tree's otherwise.
    fn read(&self, relative: &str) -> String {
        let scratch = self.dir.join(relative);
        let path = if scratch.exists() {
            scratch
        } else {
            self.source.join(relative)
        };
        std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
    }

    /// As `read`, for a file the release may not hold at all.
    fn read_optional(&self, relative: &str) -> Option<String> {
        let scratch = self.dir.join(relative);
        let path = if scratch.exists() {
            scratch
        } else {
            self.source.join(relative)
        };
        std::fs::read_to_string(path).ok()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// A line with its `#` comment removed and its whitespace collapsed.
fn code(line: &str) -> String {
    line.split('#')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Every KMS key name a text addresses, as the segment after `cryptoKeys/`.
fn crypto_key_names(text: &str) -> Vec<String> {
    text.split("cryptoKeys/")
        .skip(1)
        .map(|rest| {
            rest.split(['/', '"', '\'', ' ', '\n'])
                .next()
                .unwrap_or("")
                .to_string()
        })
        .collect()
}

/// R12-SEC-10053. The kms-split patch creates `qip-<env>-attestor-hsm` and
/// moves both signing workflows onto it. If the workflows kept naming the old
/// key, every deployment after the release would still be signed by the
/// SOFTWARE key the owner's ruling (D12, decision 33.260) retires from
/// signing, and the HSM key would sit billed and unused: a plan that renders
/// HSM and a pipeline that never touches it.
///
/// So the key each workflow signs with is read off the patched workflow and
/// compared with the key the patched module declares, by the name both build
/// from the environment. Every workflow in the tree is read, not only the two
/// the patch edits, so a third signer naming the old key is found too.
#[test]
fn deploy_and_vendor_workflows_sign_with_the_hsm_attestor_key() {
    let release = Scratch::applying(&[BUNDLE_DATE, KMS_SPLIT]);

    // The module: the HSM key's name, built from the environment prefix.
    let module = release.read("infrastructure/terraform/modules/binaryauthorization/main.tf");
    let lines: Vec<String> = module.lines().map(code).collect();
    assert!(
        lines
            .iter()
            .any(|l| l == "prefix = \"qip-${var.environment}\""),
        "premise: the module builds its names from prefix = \"qip-${{var.environment}}\""
    );
    let at = lines
        .iter()
        .position(|l| l == "resource \"google_kms_crypto_key\" \"attestor_hsm\" {")
        .expect("the patched module declares google_kms_crypto_key.attestor_hsm");
    let hsm_name = lines[at..]
        .iter()
        .find_map(|l| l.strip_prefix("name = \"${local.prefix}"))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("attestor_hsm is named from local.prefix")
        .to_string();
    assert_eq!(
        hsm_name, "-attestor-hsm",
        "the HSM key is no longer qip-<env>-attestor-hsm"
    );

    // The signers. deploy.yml and vendor.yml are read from the patch; every
    // other workflow from the tree.
    let mut signers = 0usize;
    let workflows = qip_acceptance::files_with_extension(".github/workflows", "yml");
    assert!(workflows.len() > 5, "premise: the workflows were found");
    for path in workflows {
        let relative = path
            .strip_prefix(repository_root())
            .expect("under the root")
            .display()
            .to_string();
        let text = release.read(&relative);
        let attestor_keys: Vec<String> = crypto_key_names(&text)
            .into_iter()
            .filter(|name| name.contains("attestor"))
            .collect();
        if attestor_keys.is_empty() {
            continue;
        }
        signers += 1;
        let rings: Vec<String> = text
            .lines()
            .map(code)
            .filter(|l| l.starts_with("ring="))
            .collect();
        assert_eq!(
            rings,
            ["ring=\"qip-${TARGET_ENVIRONMENT}\""],
            "{relative}: the key ring prefix is not exactly qip-<env>, so its key name cannot \
             be compared with the module's"
        );
        for name in &attestor_keys {
            assert_eq!(
                name.strip_prefix("${ring}"),
                Some(hsm_name.as_str()),
                "{relative} signs with cryptoKeys/{name}, not the HSM attestor key \
                 qip-<env>{hsm_name} the kms-split patch creates; deployments would still be \
                 signed by the SOFTWARE key"
            );
        }
        assert!(
            text.contains(&format!(
                "cryptoKeys/${{ring}}{hsm_name}/cryptoKeyVersions/1"
            )),
            "{relative}: the HSM key is not addressed at version 1, the one version decision \
             33.261 funds"
        );
    }
    for wanted in [
        ".github/workflows/deploy.yml",
        ".github/workflows/vendor.yml",
    ] {
        let text = release.read(wanted);
        assert!(
            crypto_key_names(&text)
                .iter()
                .any(|n| n.contains("attestor")),
            "premise: {wanted} names an attestor key"
        );
    }
    assert!(
        signers >= 2,
        "premise: both signing workflows were found, found {signers}"
    );
}

/// The one uncommented `bundle_not_after` value in a tfvars text. Exactly one:
/// a second assignment is a value nobody can say which of wins.
fn bundle_not_after(tfvars: &str) -> String {
    let values: Vec<String> = tfvars
        .lines()
        .map(code)
        .filter(|line| line.contains("bundle_not_after"))
        .map(|line| {
            line.split("bundle_not_after = \"")
                .nth(1)
                .and_then(|rest| rest.split('"').next())
                .unwrap_or_else(|| panic!("bundle_not_after is not a quoted literal: {line}"))
                .to_string()
        })
        .collect();
    assert_eq!(
        values.len(),
        1,
        "dev's tfvars assigns bundle_not_after {} times; exactly one value is the horizon",
        values.len()
    );
    values[0].clone()
}

/// R12-SEC-7014, R12-SEC-9137, R12-SEC-9109. The trust bundle's horizon in
/// dev.
///
/// The owner ruled `bundle_not_after = 2027-04-30T00:00:00Z` (2026-10-31,
/// restated as decision 33.263) so the bundle is re-read three months after
/// the shared HMAC key is retired on `qip_transport::trust::SHARED_KEY_REMOVED_AFTER`.
/// The committed tfvars said 2027-10-31, copied from a comment; the bundle-date
/// patch corrects it and must be applied before the keys are created, because
/// a bundle rendered with the later date verifies for six months longer than
/// anyone decided.
///
/// Two halves. On the tree as committed, the horizon must at least outlive the
/// shared key's retirement, or the fleet would have no way to verify anything
/// between the two dates. After the bundle-date patch, it must be exactly the
/// ruled instant.
#[test]
fn dev_artefact_signing_horizon_is_the_ruled_date_and_after_shared_key_retirement() {
    const DEV: &str = "infrastructure/environments/dev/terraform.tfvars";
    const RULED: &str = "2027-04-30T00:00:00Z";
    let retired = qip_transport::trust::SHARED_KEY_REMOVED_AFTER;
    assert_eq!(
        retired.len(),
        10,
        "premise: the retirement date is a YYYY-MM-DD string, so the comparison below is by \
         calendar day"
    );

    let tree = bundle_not_after(&qip_acceptance::read(DEV));
    assert!(
        tree.get(..10).is_some_and(|day| day > retired),
        "dev's committed bundle_not_after {tree} is not after the shared key's retirement \
         {retired}: between the two the fleet holds neither key"
    );

    let release = Scratch::applying(&[BUNDLE_DATE]);
    let patched = bundle_not_after(&release.read(DEV));
    assert_eq!(
        patched, RULED,
        "after the bundle-date patch dev's bundle_not_after is {patched}, not the owner's ruled \
         {RULED} (decision 33.263)"
    );
    assert!(
        patched.get(..10).is_some_and(|day| day > retired),
        "premise: the ruled horizon is after the shared key's retirement"
    );
}

/// R12-SEC-7014, R12-SEC-9109, R12-SEC-9137. The post-apply hunk decision
/// 33.259 names: once `artefact_signing` is applied in dev and the bundle is
/// rendered, `artefact_trust_bundle_file` is uncommented to name it. A reader
/// on 2026-12-11 found the decision naming the step with no file for a person
/// to apply; `wave1204-B79-R12-SEC-7014-trust-bundle-post-apply-protected.patch`
/// is that file.
///
/// After every patch before it in the release order, it must leave exactly
/// one uncommented assignment, naming `infrastructure/trust/dev.json`. And on
/// the tree as committed, whichever side of the release it is on, an
/// uncommented assignment must name a bundle that is in the tree: a line
/// committed ahead of its file is an image that starts with no trust root.
#[test]
fn the_post_apply_patch_names_the_dev_trust_bundle_once_and_only_beside_the_file() {
    if skipped_on_a_landed_release(
        "the_post_apply_patch_names_the_dev_trust_bundle_once_and_only_beside_the_file",
    ) {
        return;
    }
    const DEV: &str = "infrastructure/environments/dev/terraform.tfvars";
    const BUNDLE: &str = "infrastructure/trust/dev.json";
    let assignments = |text: &str| -> Vec<String> {
        text.lines()
            .map(code)
            .filter(|line| line.starts_with("artefact_trust_bundle_file"))
            .collect()
    };

    let release = Scratch::applying(&[BUNDLE_DATE, KMS_SPLIT, MODEL_PACK, TRUST_BUNDLE]);
    assert_eq!(
        assignments(&release.read(DEV)),
        [format!("artefact_trust_bundle_file = \"{BUNDLE}\"")],
        "after the post-apply patch dev does not name its trust bundle exactly once"
    );
    // The signing date the post-apply patch sits on is the ruled one: it was
    // written against the bundle-date patch, not against the committed value.
    assert_eq!(
        bundle_not_after(&release.read(DEV)),
        "2027-04-30T00:00:00Z",
        "premise: the post-apply patch applies on top of the ruled bundle date"
    );

    let committed = assignments(&qip_acceptance::read(DEV));
    for line in &committed {
        let named = line
            .split('"')
            .nth(1)
            .unwrap_or_else(|| panic!("artefact_trust_bundle_file is not a literal: {line}"));
        assert!(
            repository_root().join(named).is_file(),
            "dev names the trust bundle {named}, which is not committed: the image would start \
             with no trust root"
        );
    }
    assert!(
        committed.len() <= 1,
        "dev assigns artefact_trust_bundle_file more than once"
    );
}

/// R12-SEC-7014, and lane B82's finding of 2026-12-11: the post-apply trust
/// bundle patch applies whether or not the node-enable and bundle-date
/// patches have been applied, before it or after it.
///
/// It used to replace the commented template line in place, which made the
/// bundle-date patch's `artefact_signing` line its leading context and
/// `execution_nodes_enabled = false` its trailing context. Node-enable flips
/// the second, so after node-enable the patch stopped applying and the
/// release step stopped on it. It now adds the line in its own section below
/// the image-bake block, whose lines no other release patch changes. Each
/// order leaves dev naming its bundle exactly once.
#[test]
fn the_trust_bundle_patch_applies_with_or_without_node_enable_and_the_bundle_date() {
    let orders: [&[&str]; 10] = [
        &[TRUST_BUNDLE],
        &[BUNDLE_DATE, TRUST_BUNDLE],
        &[NODE_ENABLE, TRUST_BUNDLE],
        &[NODE_ENABLE, BUNDLE_DATE, TRUST_BUNDLE],
        &[BUNDLE_DATE, NODE_ENABLE, TRUST_BUNDLE],
        &[TRUST_BUNDLE, NODE_ENABLE],
        &[TRUST_BUNDLE, BUNDLE_DATE],
        &[BUNDLE_DATE, TRUST_BUNDLE, NODE_ENABLE],
        &[NODE_ENABLE, TRUST_BUNDLE, BUNDLE_DATE],
        &[TRUST_BUNDLE, BUNDLE_DATE, NODE_ENABLE],
    ];
    for order in orders {
        let release = Scratch::applying(order);
        let named: Vec<String> = release
            .read("infrastructure/environments/dev/terraform.tfvars")
            .lines()
            .map(code)
            .filter(|line| line.starts_with("artefact_trust_bundle_file"))
            .collect();
        assert_eq!(
            named,
            ["artefact_trust_bundle_file = \"infrastructure/trust/dev.json\""],
            "after {order:?} dev does not name its trust bundle exactly once"
        );
    }
}

/// R12-SEC-10002. The group-only root patch (decision 33.264), whole.
///
/// `identity_separation.rs` checks the patch's `variables.tf` hunk on its own.
/// This applies all of it, because since 2026-12-11 it carries two more
/// files: the root's plan harness, which refuses a `user:` at the root and can
/// only pass once the list is group-only, and the removal of
/// `identity_separation.rs`'s fallback admitting the root's user-or-group form
/// (a reader found that fallback would keep admitting the regressed form
/// after the patch had landed). A patch that lost either would still pass the
/// hunk check.
#[test]
fn the_group_only_root_patch_carries_its_plan_harness_and_drops_the_user_fallback() {
    let release = Scratch::applying(&[GROUP_ONLY_ROOT]);
    let harness = release.read("infrastructure/terraform/tests/gitops-iap-members.tftest.hcl");
    let runs: Vec<String> = harness
        .lines()
        .map(code)
        .filter(|line| line.starts_with("run \""))
        .collect();
    for wanted in [
        "run \"a_user_member_is_refused_at_the_root\" {",
        "run \"a_group_member_is_admitted_at_the_root_and_reaches_the_gateway\" {",
    ] {
        assert!(
            runs.iter().any(|run| run == wanted),
            "the root harness lost `{wanted}`; it has {runs:?}"
        );
    }
    assert!(
        harness.contains("expect_failures = [var.gitops_iap_members]"),
        "the root harness refuses nothing at the root variable"
    );
    let suite = release.read("backend/crates/tests/qip-acceptance/tests/identity_separation.rs");
    assert!(
        suite.contains("\"^group:[^@:[:space:]]+@[^@:[:space:]]+$\""),
        "premise: the suite still names the group-only form"
    );
    assert!(
        !suite.contains("\"^(user|group):[^@:[:space:]]+@[^@:[:space:]]+$\""),
        "after the patch identity_separation.rs still admits the root's user-or-group form"
    );
}

/// R12-SEC-9122. The IAP grant dispatch, group-only (decision 33.271).
///
/// `infra.yml`'s `grant` action writes a person's access to the console
/// through gcloud, outside Terraform, so the root variable's group-only rule
/// does not reach it: the workflow's own `member_pattern` is the gate. A
/// reader on 2026-12-11 found the patch tightening that pattern left the
/// "member refused" message telling an operator to re-dispatch with
/// `user:<address>`, and nothing checking the patch did what it says. After
/// the release-order patches, the workflow must pin the member to exactly one
/// group-only pattern and say `user:` nowhere, so no message or hint steers
/// an operator back to one person's grant; and `infrastructure.rs`'s pin,
/// which accepted either shape while the workflow was unpatched, must accept
/// only the group-only one.
#[test]
fn the_grant_dispatch_patch_admits_only_a_group_and_never_suggests_a_user() {
    let release = Scratch::applying(&[GROUP_ONLY_ROOT, GROUP_ONLY_GRANT]);
    let workflow = release.read(".github/workflows/infra.yml");
    let patterns: Vec<String> = workflow
        .lines()
        .map(code)
        .filter(|line| line.contains("member_pattern="))
        .collect();
    assert_eq!(
        patterns,
        ["member_pattern='^group:[^@[:space:]]+@[^@[:space:]]+$'"],
        "after the patch infra.yml does not pin the IAP member to exactly one group-only \
         pattern"
    );
    let users: Vec<&str> = workflow
        .lines()
        .filter(|line| line.contains("user:"))
        .collect();
    assert!(
        users.is_empty(),
        "after the patch infra.yml still names user: — an operator following it grants one \
         person: {users:#?}"
    );
    // A regex alternation hides `user:` from the line check above:
    // `(user|group):` contains no `user:`. Refused on every code line.
    let alternations: Vec<String> = workflow
        .lines()
        .map(code)
        .filter(|line| line.contains("(user") || line.contains("user|"))
        .collect();
    assert!(
        alternations.is_empty(),
        "after the patch infra.yml admits a user through a regex alternation: {alternations:#?}"
    );
    // And the pinned pattern is the test the member meets: the grant step has
    // exactly one `=~`, and it dereferences ${member_pattern}.
    let start = workflow
        .find("\n      - name: grant\n")
        .expect("premise: infra.yml has a grant step");
    let rest = &workflow[start + 1..];
    let step = &rest[..rest[1..]
        .find("\n      - name: ")
        .map_or(rest.len(), |end| end + 1)];
    let tests: Vec<String> = step
        .lines()
        .map(code)
        .filter(|line| line.contains("=~"))
        .collect();
    assert_eq!(
        tests,
        ["if ! [[ \"${IAP_MEMBER}\" =~ ${member_pattern} ]]; then"],
        "after the patch the grant step does not test the member exactly once, against \
         ${{member_pattern}}"
    );
    let suite = release.read("backend/crates/tests/qip-acceptance/tests/infrastructure.rs");
    assert!(
        suite.contains("[\"member_pattern='^group:[^@[:space:]]+@[^@[:space:]]+$'\"]"),
        "premise: the patched pin names the group-only pattern"
    );
    assert!(
        !suite.contains("\"^(user|group):[^@[:space:]]+@[^@[:space:]]+$\""),
        "after the patch infrastructure.rs's grant-step pin still accepts the user-or-group shape"
    );
}

/// R12-SEC-9109. The real-key check decision 33.259 asks for after the dev
/// apply, `docs/ops/sec-9109-post-apply-real-key-check.sh`.
///
/// No person can sign a probe on the artefact keys: each key's signer binding
/// names exactly one identity. So the proof is qip-api's start-up, which with
/// `QIP_ARTEFACT_SIGNER=kms` signs a probe per class through Cloud KMS and
/// verifies it against the committed bundle, refusing to start otherwise; the
/// script reads that start-up's banner back from the deployed service. A
/// reader refuted earlier lanes for post-deploy checks that could not run on
/// the committed configuration, and this one has two ways to be that:
///
/// * the banner it greps for is not what qip-api prints, so a good deploy
///   reads as a failure (or a shared-key deploy as a pass); and
/// * nothing in the committed release turns `kms` on, so qip-api never runs
///   the proof at all.
///
/// Both are held here: the script's pattern is rebuilt from `main.rs`'s
/// banner line and `SigningPosture::describe`'s format, and after the release
/// patches dev names the bundle in the form the script checks, which is the
/// condition under which `catalogue.tf` sets `QIP_ARTEFACT_SIGNER = "kms"`.
#[test]
fn the_real_key_check_reads_what_qip_api_prints_and_the_release_turns_kms_on() {
    if skipped_on_a_landed_release(
        "the_real_key_check_reads_what_qip_api_prints_and_the_release_turns_kms_on",
    ) {
        return;
    }
    let script = qip_acceptance::read("docs/ops/sec-9109-post-apply-real-key-check.sh");
    let main = qip_acceptance::read("backend/crates/apps/qip-api/src/main.rs");
    let signing = qip_acceptance::read("backend/crates/apps/qip-api/src/signing.rs");

    let label = main
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("println!(\"  ")
                .and_then(|rest| rest.strip_suffix("{}\", signing.describe());"))
        })
        .expect("qip-api prints the signing posture with a `  <label>{}` banner line");
    let format = signing
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("\"ECDSA P-256"))
        .and_then(|line| line.strip_prefix('"'))
        .expect("SigningPosture::describe's asymmetric format is a literal");
    let asymmetric = format.split("{}").next().expect("a prefix");
    let expected = format!("*\"{label}{asymmetric}\"*)");
    assert!(
        script.contains(&expected),
        "the real-key check does not look for {expected}; it would misread qip-api's banner"
    );
    for class in ["policy", "halt", "envelope"] {
        assert!(
            format.contains(&format!("{class} {{}}")),
            "premise: the banner names the {class} key version"
        );
    }
    assert!(
        script.contains("for class in policy halt envelope; do"),
        "the real-key check does not hold every class qip-api signs to the bundle's version"
    );

    // The committed release turns kms on: the catalogue's condition, and dev
    // meeting it once the patches are applied.
    let catalogue: Vec<String> = qip_acceptance::read("infrastructure/terraform/catalogue.tf")
        .lines()
        .map(code)
        .collect();
    let gates: Vec<usize> = catalogue
        .iter()
        .enumerate()
        .filter(|(_, line)| *line == "var.artefact_trust_bundle_file == null ? {} : {")
        .map(|(at, _)| at)
        .collect();
    assert!(
        !gates.is_empty(),
        "premise: catalogue.tf gates the API's signer on artefact_trust_bundle_file"
    );
    assert!(
        gates.iter().any(|&at| {
            catalogue[at..(at + 4).min(catalogue.len())]
                .iter()
                .any(|line| line == "QIP_ARTEFACT_SIGNER = \"kms\"")
        }),
        "naming the trust bundle no longer sets QIP_ARTEFACT_SIGNER=kms for qip-api, so the \
         real-key proof never runs"
    );
    let release = Scratch::applying(&[BUNDLE_DATE, KMS_SPLIT, MODEL_PACK, TRUST_BUNDLE]);
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    let named = dev
        .lines()
        .filter(|line| {
            line.starts_with("artefact_trust_bundle_file")
                && line.contains("= \"infrastructure/trust/dev.json\"")
        })
        .count();
    assert_eq!(
        named, 1,
        "after the release patches dev does not name its bundle in the form the real-key check \
         and the catalogue both read"
    );
    assert!(
        script.contains(
            "artefact_trust_bundle_file[[:space:]]*=[[:space:]]*\"infrastructure/trust/dev.json\""
        ),
        "the real-key check does not look for the bundle line the post-apply patch writes"
    );
}

/// R12-GOV-9067. The merge-rights patch (decisions 33.45, 33.166, 33.167).
///
/// It adds the integrator role and `merge_rights` to `agent-policy.json`, the
/// integrator's agent definition, a line taking merges from the orchestrator,
/// the node test that holds all of it, and `require_last_push_approval` in
/// the review ruleset the owner POSTs at release. The node test runs only
/// once the patch is applied; this is the CI-side half that notices the patch
/// going stale or losing its point before then: after it, only the integrator
/// may merge, no planner may, the integrator edits nothing, and the ruleset
/// will not count the pusher's own approval of the last push.
#[test]
fn the_merge_rights_patch_leaves_only_the_integrator_able_to_merge() {
    let release = Scratch::applying(&[MERGE_RIGHTS]);
    let policy: serde_json::Value =
        serde_json::from_str(&release.read("scripts/agent-policy.json"))
            .expect("the policy parses");
    assert_eq!(
        policy["merge_rights"]["roles"],
        serde_json::json!(["integrator"]),
        "after the patch a role other than the integrator may merge"
    );
    let roles = policy["roles"].as_object().expect("a roles table");
    let planners: Vec<&String> = roles
        .iter()
        .filter(|(_, entry)| entry["kind"] == "planner")
        .map(|(name, _)| name)
        .collect();
    assert!(
        planners.iter().any(|name| *name == "chief-orchestrator"),
        "premise: the orchestrator is a planner, found {planners:?}"
    );
    assert_eq!(
        roles["integrator"],
        serde_json::json!({"kind": "integrator", "may_edit": []}),
        "the integrator may edit something, so it could merge its own change"
    );
    let definition = release.read(".claude/agents/integrator.md");
    assert!(
        definition.contains("## Paths you may change\n\nNone."),
        "the integrator's definition grants it paths"
    );
    let review: serde_json::Value =
        serde_json::from_str(&release.read(".github/rulesets/main-review.json")).expect("parses");
    let rule = review["rules"]
        .as_array()
        .and_then(|rules| rules.iter().find(|r| r["type"] == "pull_request"))
        .expect("the review ruleset requires a pull request");
    assert_eq!(
        rule["parameters"]["require_last_push_approval"],
        serde_json::json!(true),
        "after the patch the pusher's own approval of the last push still counts"
    );
    let tests = release.read("scripts/agent-guard.test.mjs");
    assert!(
        tests.contains("no planner role may merge, and only the integrator merges"),
        "the patch lost the node test that holds the policy and rulesets together"
    );
}

/// The `--workflow` names a workflow's `agent-guard.mjs dispatch` calls pass,
/// read as the shell runs them: comment lines dropped and backslash
/// continuations joined, so a guard surviving only in a comment is no guard.
/// `None` is a call that names no workflow.
fn dispatch_judge_calls(text: &str) -> Vec<Option<String>> {
    let code: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();
    let joined = code.join("\n").replace("\\\n", " ");
    joined
        .lines()
        .filter(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            words
                .windows(3)
                .any(|w| w[0] == "node" && w[1].ends_with("agent-guard.mjs") && w[2] == "dispatch")
        })
        .map(|line| {
            let words: Vec<&str> = line.split_whitespace().collect();
            words
                .windows(2)
                .find(|w| w[0] == "--workflow")
                .map(|w| w[1].to_string())
        })
        .collect()
}

/// Why the workflow step holding a workflow's dispatch-judge call would not
/// stop an agent, if it would not (R12-SEC-9068).
///
/// A reader on 2026-12-11 found the guard could be neutered without being
/// deleted and every test still passed: `continue-on-error: true` on the step,
/// a step-level `if:` that never holds, `|| true` after the call, a call
/// wrapped in `if false; then`, no `set -euo pipefail` (so a refusal in the
/// first loop pass is overwritten by the second), or a constant actor in
/// place of the two the run was started by. Each is a finding here.
///
/// The step is found from the call: the nearest list item (`- `) above it at
/// a shallower indent, to the next list item at that indent.
fn guard_step_findings(text: &str, workflow: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let is_call = |line: &str| {
        let words: Vec<&str> = line.split_whitespace().collect();
        !line.trim_start().starts_with('#')
            && words.windows(3).any(|w| {
                w[0].ends_with("node") && w[1].ends_with("agent-guard.mjs") && w[2] == "dispatch"
            })
    };
    let calls: Vec<usize> = (0..lines.len()).filter(|&at| is_call(lines[at])).collect();
    let [call] = calls.as_slice() else {
        return vec![format!(
            "{workflow}: {} dispatch-judge call(s), not exactly one",
            calls.len()
        )];
    };
    let indent = |line: &str| line.len() - line.trim_start().len();
    let Some(start) = (0..*call).rev().find(|&at| {
        lines[at].trim_start().starts_with("- ") && indent(lines[at]) < indent(lines[*call])
    }) else {
        return vec![format!("{workflow}: the dispatch call is in no step")];
    };
    let item = indent(lines[start]);
    let end = (start + 1..lines.len())
        .find(|&at| {
            let line = lines[at];
            !line.trim().is_empty() && indent(line) <= item && !line.trim_start().starts_with('#')
        })
        .unwrap_or(lines.len());
    let step = &lines[start..end];
    let code: Vec<String> = step.iter().map(|line| code(line)).collect();
    let mut findings = Vec::new();
    if code
        .iter()
        .any(|l| l.starts_with("continue-on-error:") || l.starts_with("- continue-on-error:"))
    {
        findings.push(format!(
            "{workflow}: the guard step carries continue-on-error"
        ));
    }
    if step.iter().any(|line| {
        let trimmed = line.trim_start();
        (indent(line) == item + 2 && trimmed.starts_with("if:"))
            || (indent(line) == item && trimmed.starts_with("- if:"))
    }) {
        findings.push(format!("{workflow}: the guard step has a step-level if:"));
    }
    // The call as the shell runs it: continuation lines joined.
    let mut joined = String::new();
    for line in &lines[*call..end] {
        let trimmed = line.trim();
        match trimmed.strip_suffix('\\') {
            Some(head) => {
                joined.push_str(head);
                joined.push(' ');
            }
            None => {
                joined.push_str(trimmed);
                break;
            }
        }
    }
    if !lines[*call].trim_start().starts_with("node ") {
        findings.push(format!(
            "{workflow}: the dispatch call is not a command of its own: {joined}"
        ));
    }
    if joined.contains("||") || joined.contains(';') || joined.contains('&') {
        findings.push(format!(
            "{workflow}: the dispatch call's failure is caught: {joined}"
        ));
    }
    if !joined.contains("--actor \"$who\"") {
        findings.push(format!(
            "{workflow}: the dispatch call does not judge the loop's actor: {joined}"
        ));
    }
    // The run block before the call holds exactly `set -euo pipefail`, then
    // the loop header, and nothing else (a reader on the fourth pass): a
    // `set +e`, `set +o`, `trap`, `alias node=...`, a `node()` function or
    // anything else before the call can disarm it while the two required
    // lines are still present.
    match code[..call - start].iter().position(|l| l == "run: |") {
        None => findings.push(format!("{workflow}: the guard step has no `run: |` block")),
        Some(run) => {
            let lines: Vec<&str> = code[run + 1..call - start]
                .iter()
                .map(String::as_str)
                .filter(|l| !l.is_empty())
                .collect();
            if lines
                != [
                    "set -euo pipefail",
                    "for who in \"$ACTOR\" \"$TRIGGERING_ACTOR\"; do",
                ]
            {
                findings.push(format!(
                    "{workflow}: the run block before the call is {lines:?}, not exactly \
                     set -euo pipefail then the loop over both actors"
                ));
            }
        }
    }
    let before: Vec<&String> = code[..call - start].iter().collect();
    if !before.iter().any(|l| l.as_str() == "set -euo pipefail") {
        findings.push(format!(
            "{workflow}: the guard step does not set -euo pipefail before the call"
        ));
    }
    if !before
        .iter()
        .any(|l| l.as_str() == "for who in \"$ACTOR\" \"$TRIGGERING_ACTOR\"; do")
    {
        findings.push(format!(
            "{workflow}: the call is not inside a loop over both actors"
        ));
    }
    if !code.iter().any(|l| l == "ACTOR: ${{ github.actor }}")
        || !code
            .iter()
            .any(|l| l == "TRIGGERING_ACTOR: ${{ github.triggering_actor }}")
    {
        findings.push(format!(
            "{workflow}: the step does not bind ACTOR and TRIGGERING_ACTOR to the run's actors"
        ));
    }
    // The loop holds the call and nothing else (a reader on 2026-12-11 on the
    // third pass): no line between `for ...; do` and the call, and after the
    // call's last continuation only `done`, then at most the clean-up.
    let header = "for who in \"$ACTOR\" \"$TRIGGERING_ACTOR\"; do";
    if let Some(open) = code[..call - start].iter().rposition(|l| l == header)
        && code[open + 1..call - start].iter().any(|l| !l.is_empty())
    {
        findings.push(format!(
            "{workflow}: something runs between the loop's `do` and the dispatch call"
        ));
    }
    let mut last = *call;
    while last + 1 < end && lines[last].trim_end().ends_with('\\') {
        last += 1;
    }
    let after: Vec<&str> = code[last + 1 - start..]
        .iter()
        .map(String::as_str)
        .filter(|l| !l.is_empty())
        .collect();
    if !(after == ["done"] || after == ["done", "rm -rf .agent-guard"]) {
        findings.push(format!(
            "{workflow}: after the dispatch call the step runs {after:?}, not `done` and at most \
             `rm -rf .agent-guard`"
        ));
    }
    // No control flow anywhere in the step that could skip or end the loop.
    for line in &code {
        let first = line.split_whitespace().next().unwrap_or("");
        if ["exit", "break", "continue", "return", "if", "fi"].contains(&first)
            || line.contains("&&")
        {
            findings.push(format!(
                "{workflow}: the guard step carries control flow that can skip the call: {line}"
            ));
        }
    }
    // Default-deny on the step's shape (a reader on the fifth pass: stop
    // naming shapes one at a time). The step may carry only the keys name,
    // env and run; env may bind only ACTOR and TRIGGERING_ACTOR; and the
    // workflow may set no `defaults:` at any level, since defaults.run can
    // change the shell or the directory every run step starts in.
    let mut keys = Vec::new();
    let mut env_keys = Vec::new();
    let mut in_env = false;
    for line in step {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let at = indent(line);
        let key = trimmed
            .trim_start_matches("- ")
            .split(':')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if at == item || at == item + 2 {
            in_env = key == "env";
            keys.push(key);
        } else if in_env && at == item + 4 {
            env_keys.push(key);
        }
    }
    for key in &keys {
        if !["name", "env", "run"].contains(&key.as_str()) {
            findings.push(format!(
                "{workflow}: the guard step carries the key `{key}`"
            ));
        }
    }
    for key in &env_keys {
        if !["ACTOR", "TRIGGERING_ACTOR"].contains(&key.as_str()) {
            findings.push(format!("{workflow}: the guard step's env binds `{key}`"));
        }
    }
    // Workflow-level defaults (column 0) and the guard's own job's defaults
    // (indent 4 inside the column-2 job key above the step). Other jobs may
    // set their own: they do not run the guard.
    let is_defaults = |line: &str, at: usize| {
        let trimmed = line.split('#').next().unwrap_or("").trim_end();
        indent(line) == at
            && (trimmed.trim_start() == "defaults:"
                || trimmed.trim_start().starts_with("defaults: "))
    };
    let job = (0..start).rev().find(|&at| {
        let line = lines[at];
        indent(line) == 2 && line.trim_end().ends_with(':') && !line.trim_start().starts_with('#')
    });
    let job_end = job.map_or(lines.len(), |job| {
        (job + 1..lines.len())
            .find(|&at| {
                let line = lines[at];
                !line.trim().is_empty() && indent(line) <= 2 && !line.trim_start().starts_with('#')
            })
            .unwrap_or(lines.len())
    });
    if lines.iter().any(|line| is_defaults(line, 0))
        || job.is_some_and(|job| lines[job..job_end].iter().any(|line| is_defaults(line, 4)))
    {
        findings.push(format!(
            "{workflow}: the workflow or the guard's job sets defaults, which can change how the \
             guard runs"
        ));
    }
    // The shell is GitHub's default for `run:`, which is bash with -e; a
    // `shell:` key can name one that ignores a failing command.
    if step
        .iter()
        .any(|line| indent(line) == item + 2 && line.trim_start().starts_with("shell:"))
    {
        findings.push(format!("{workflow}: the guard step names its own shell"));
    }
    findings
}

/// Whether a line is the dispatch judge's command (comment lines are not).
fn is_dispatch_call(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().collect();
    !line.trim_start().starts_with('#')
        && words.windows(3).any(|w| {
            w[0].ends_with("node") && w[1].ends_with("agent-guard.mjs") && w[2] == "dispatch"
        })
}

/// A text as the pin compares it: trailing whitespace off every line, and
/// trailing blank and comment-only lines off the end (the comment that
/// introduces the next job sits above that job's key, not inside this one).
fn pin_normalised(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text.lines().map(|l| l.trim_end().to_string()).collect();
    while lines
        .last()
        .is_some_and(|l| l.trim().is_empty() || l.trim_start().starts_with('#'))
    {
        lines.pop();
    }
    lines
}

/// The job holding line `at`: from its key, a line at indent exactly 2 under
/// a column-0 `jobs:`, to the line before the next non-blank, non-comment
/// line at indent 2 or less. `Err` names why there is no such job, which is
/// itself a finding: a guard in a job laid out any other way is not the
/// pinned shape.
fn enclosing_job(lines: &[&str], at: usize) -> Result<(String, Vec<String>), String> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let significant = |line: &str| !line.trim().is_empty() && !line.trim_start().starts_with('#');
    let start = (0..at)
        .rev()
        .find(|&i| significant(lines[i]) && indent(lines[i]) <= 2)
        .ok_or("the call is in no job")?;
    if indent(lines[start]) != 2 {
        return Err(format!(
            "the call's job key is not at indent 2: {}",
            lines[start]
        ));
    }
    let header = (0..start)
        .rev()
        .find(|&i| significant(lines[i]) && indent(lines[i]) == 0)
        .ok_or("the call's job is under no top-level key")?;
    if lines[header].trim_end() != "jobs:" {
        return Err(format!(
            "the call's job is under `{}`, not `jobs:`",
            lines[header].trim_end()
        ));
    }
    let name = lines[start].trim().trim_end_matches(':').to_string();
    let end = (at + 1..lines.len())
        .find(|&i| significant(lines[i]) && indent(lines[i]) <= 2)
        .unwrap_or(lines.len());
    Ok((name, pin_normalised(&lines[start..end].join("\n"))))
}

/// Decision 33.309(a): the job that runs the dispatch judge is held
/// byte-exact, normalised only for trailing whitespace, to the canonical text
/// committed at `scripts/agent-guard-pins/<workflow>.txt`.
///
/// A reader on the sixth pass broke every deny-list the step checker above
/// had grown, from outside the step: an env member at a deeper indent, a step
/// written `-   name:`, a job-level `BASH_ENV`, an earlier step in the same
/// job writing `NODE_OPTIONS` to `$GITHUB_ENV`. Each is a change somewhere
/// in the job, and a pinned job refuses every change, so the next shape needs
/// no new rule. A changed job is reviewed by updating its pin in the same
/// pull request, which a reviewer reads beside the workflow.
///
/// Also refused: a second job of the same name under `jobs:` (a later
/// duplicate key would be the one a parser keeps), and any call count but
/// one.
fn pinned_job_findings(text: &str, workflow: &str, canonical: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let calls: Vec<usize> = (0..lines.len())
        .filter(|&i| is_dispatch_call(lines[i]))
        .collect();
    let [call] = calls.as_slice() else {
        return vec![format!(
            "{workflow}: {} dispatch-judge call(s), not exactly one",
            calls.len()
        )];
    };
    let (name, job) = match enclosing_job(&lines, *call) {
        Ok(found) => found,
        Err(why) => return vec![format!("{workflow}: {why}")],
    };
    let mut findings = Vec::new();
    let same_name = lines
        .iter()
        .filter(|l| {
            l.len() - l.trim_start().len() == 2
                && l.trim().trim_end_matches(':') == name
                && l.trim_end().ends_with(':')
        })
        .count();
    if same_name != 1 {
        findings.push(format!("{workflow}: {same_name} jobs are named `{name}`"));
    }
    let pinned = pin_normalised(canonical);
    if job != pinned {
        let at = job
            .iter()
            .zip(&pinned)
            .position(|(a, b)| a != b)
            .unwrap_or(job.len().min(pinned.len()));
        findings.push(format!(
            "{workflow}: the guard's job `{name}` differs from scripts/agent-guard-pins/{workflow}.txt \
             at its line {}: found {:?}, pinned {:?}",
            at + 1,
            job.get(at),
            pinned.get(at)
        ));
    }
    findings
}

/// The canonical text of a workflow's guard job, as committed.
fn pinned_job(root: &std::path::Path, workflow: &str) -> String {
    std::fs::read_to_string(root.join(format!("scripts/agent-guard-pins/{workflow}.txt")))
        .unwrap_or_else(|e| panic!("{workflow} has no pinned guard job: {e}"))
}

/// The top-level keys a refused workflow may carry (decision 33.309(b),
/// as amended: `env` is admitted because deploy.yml, image.yml and
/// vendor.yml read theirs in every job, and only byte-exact to its pin).
/// `defaults` is not here, so a workflow-level `defaults:` is refused in any
/// form, block, flow or quoted key alike, because its key is not one of
/// these.
const WORKFLOW_KEYS: &[&str] = &["name", "on", "permissions", "concurrency", "jobs", "env"];

/// Why a refused workflow's top level could change how its guard job runs.
///
/// Every line at column 0 that is not blank or a comment must be one of
/// `WORKFLOW_KEYS`, each at most once, and the document must start at column
/// 0. A workflow-level `env:` must equal `env_pin`, that workflow's own
/// canonical header (`scripts/agent-guard-pins/<workflow>.env.txt`),
/// normalised only for trailing whitespace: a key added (NODE_OPTIONS,
/// BASH_ENV), removed or changed is refused. A pin with no `env:` in the
/// workflow is refused too, so the header cannot be dropped silently.
/// Job-level env and defaults in other jobs are left alone (decision 33.309,
/// amendment term 5): they reach only their own job.
fn workflow_header_findings(text: &str, workflow: &str, env_pin: Option<&str>) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let significant = |line: &str| !line.trim().is_empty() && !line.trim_start().starts_with('#');
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut findings = Vec::new();
    if lines
        .iter()
        .find(|l| significant(l))
        .is_some_and(|l| indent(l) != 0)
    {
        findings.push(format!(
            "{workflow}: the document does not start at column 0"
        ));
    }
    let top: Vec<usize> = (0..lines.len())
        .filter(|&i| significant(lines[i]) && indent(lines[i]) == 0)
        .collect();
    let key = |line: &str| line.split(':').next().unwrap_or("").trim_end().to_string();
    let keys: Vec<String> = top.iter().map(|&i| key(lines[i])).collect();
    for (at, found) in keys.iter().enumerate() {
        if !WORKFLOW_KEYS.contains(&found.as_str()) {
            findings.push(format!(
                "{workflow}: top-level key `{found}` is not one of {WORKFLOW_KEYS:?}"
            ));
        }
        if keys[..at].contains(found) {
            findings.push(format!("{workflow}: top-level key `{found}` appears twice"));
        }
    }
    let env = top.iter().position(|&i| key(lines[i]) == "env");
    match (env, env_pin) {
        (Some(at), pin) => {
            let end = top.get(at + 1).copied().unwrap_or(lines.len());
            let block = pin_normalised(&lines[top[at]..end].join("\n"));
            match pin {
                None => findings.push(format!(
                    "{workflow}: a workflow-level env: with no pinned header at \
                     scripts/agent-guard-pins/{workflow}.env.txt"
                )),
                Some(pin) if block != pin_normalised(pin) => findings.push(format!(
                    "{workflow}: the workflow-level env: differs from \
                     scripts/agent-guard-pins/{workflow}.env.txt"
                )),
                Some(_) => {}
            }
        }
        (None, Some(_)) => findings.push(format!(
            "{workflow}: the pinned workflow-level env: is missing"
        )),
        (None, None) => {}
    }
    findings
}

/// A workflow's pinned header, if it has one.
fn pinned_header(root: &std::path::Path, workflow: &str) -> Option<String> {
    std::fs::read_to_string(root.join(format!("scripts/agent-guard-pins/{workflow}.env.txt"))).ok()
}

/// Every workflow the committed policy refuses to agents holds its guard job
/// to its pin (decision 33.309(a)), in the tree as it stands.
#[test]
fn every_refused_workflow_holds_its_guard_job_to_its_pin() {
    let root = repository_root();
    let policy: serde_json::Value =
        serde_json::from_str(&qip_acceptance::read("scripts/agent-policy.json"))
            .expect("the policy parses");
    let refused: Vec<String> = policy["dispatch_refused_for_agents"]["workflows"]
        .as_array()
        .expect("a workflows list")
        .iter()
        .filter_map(|w| w.as_str().map(String::from))
        .collect();
    assert!(
        refused.len() >= 7,
        "premise: the policy refuses the deploying workflows"
    );
    for workflow in &refused {
        let text = qip_acceptance::read(&format!(".github/workflows/{workflow}"));
        let mut findings = pinned_job_findings(&text, workflow, &pinned_job(&root, workflow));
        findings.extend(workflow_header_findings(
            &text,
            workflow,
            pinned_header(&root, workflow).as_deref(),
        ));
        assert!(findings.is_empty(), "{findings:#?}");
    }
}

/// The workflow patches of the release step, in order: the lines between the
/// `workflow-sequence` markers of `docs/blueprint/lanes/wave1210-release-step.md`.
/// The workflow sequence and this lane's release patches that are not on it
/// (the dev chain it follows and the apps patches), in one list.
fn sequence_and_lane(sequence: &[String]) -> Vec<String> {
    let mut all: Vec<String> = sequence.to_vec();
    for patch in LANE_RELEASE_ORDER {
        if !all.iter().any(|held| held == patch) {
            all.push(patch.to_string());
        }
    }
    all
}

/// Reverse every patch of the sequence and of this lane's release that the
/// tree holds, until none more reverses. A landed patch that a later one
/// edits the lines of reverses only once the later one is gone, and the dev
/// chain sits under the sequence's broker patch without being on it, so one
/// pass in either order does not reach the committed state. On a tree the
/// release has not reached nothing reverses and nothing changes.
fn unwind_held(dir: &Path, sequence: &[String]) -> std::collections::BTreeSet<String> {
    let root = repository_root();
    let all = sequence_and_lane(sequence);
    restore_trailer_placeholder(dir);
    let mut reversed = std::collections::BTreeSet::new();
    for _ in 0..all.len() {
        let mut progress = false;
        for patch in all.iter().rev() {
            if !reversed.contains(patch)
                && git(
                    dir,
                    &["apply", "-R", &root.join(patch).display().to_string()],
                )
            {
                reversed.insert(patch.clone());
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
    reversed
}

/// As [`unwind_held`], for a scratch that holds only some directories of the
/// tree: each patch is reversed for the paths under `scopes` alone, so a patch
/// that also edits files the scratch does not carry still unwinds here.
fn unwind_held_in(dir: &Path, scopes: &[&str]) {
    let root = repository_root();
    let all = sequence_and_lane(&release_workflow_sequence());
    restore_trailer_placeholder(dir);
    let mut reversed = std::collections::BTreeSet::new();
    for _ in 0..all.len() {
        let mut progress = false;
        for patch in all.iter().rev() {
            if reversed.contains(patch) {
                continue;
            }
            let patch_arg = root.join(patch).display().to_string();
            let mut args: Vec<String> = vec!["apply".into(), "-R".into()];
            for scope in scopes {
                args.push(format!("--include={scope}/*"));
            }
            args.push(patch_arg);
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            if git(dir, &args) {
                reversed.insert(patch.clone());
                progress = true;
            }
        }
        if !progress {
            break;
        }
    }
}

fn release_workflow_sequence() -> Vec<String> {
    let doc = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let start = doc
        .find("<!-- workflow-sequence:start -->")
        .expect("the release step lists its workflow sequence");
    let end = doc
        .find("<!-- workflow-sequence:end -->")
        .expect("the workflow sequence ends");
    doc[start..end]
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect()
}

/// Decision 33.316: every pending release patch that changes a workflow,
/// applied in the release step's order on a scratch copy, leaves every
/// workflow the policy then refuses to agents true to its pins, after each
/// patch.
///
/// A reader on 2026-12-11 found five patches judged ready that changed a
/// pinned guard job and carried no pin hunk. The pins had been taken from the
/// tree, and each of those patches would have failed the pin tests the
/// moment it was applied. Each now carries its pin hunk, and this test holds
/// the whole sequence, so the next patch that edits a pinned job without its
/// pin fails here, on its own line.
///
/// It also holds the list: every patch in `docs/blueprint/lanes/` that
/// changes a workflow and still applies to the tree is on it, so a pending
/// patch cannot miss this check by being left off.
#[test]
fn every_workflow_patch_in_the_release_sequence_keeps_the_pins_true() {
    let sequence = release_workflow_sequence();
    assert!(
        sequence.len() >= 10,
        "premise: the sequence lists the workflow patches, found {sequence:?}"
    );
    let root = repository_root();
    for patch in &sequence {
        let text = qip_acceptance::read(patch);
        assert!(
            text.contains("diff --git a/.github/workflows/"),
            "{patch} is on the workflow sequence and changes no workflow"
        );
    }
    // The list is whole: a workflow patch that applies forward to the tree is
    // pending, and must be on it.
    let lanes = root.join("docs/blueprint/lanes");
    let mut entries: Vec<_> = std::fs::read_dir(&lanes)
        .expect("the lanes directory")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "patch"))
        .collect();
    entries.sort();
    for path in entries {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if !text.contains("diff --git a/.github/workflows/") {
            continue;
        }
        let relative = format!(
            "docs/blueprint/lanes/{}",
            path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        );
        let forward = Command::new("git")
            .args(["apply", "--check", &relative])
            .current_dir(&root)
            .output()
            .is_ok_and(|o| o.status.success());
        let named_elsewhere = relative.ends_with("cicd-9107-protected.patch");
        assert!(
            !forward || sequence.contains(&relative) || named_elsewhere,
            "{relative} changes a workflow and still applies to the tree, but is not on the \
             release step's workflow sequence"
        );
    }
    // The files the replay needs: every workflow, every pin, the policy,
    // and every file a listed patch touches.
    let mut files: std::collections::BTreeSet<String> = ["scripts/agent-policy.json".to_string()]
        .into_iter()
        .collect();
    for dir in [".github/workflows", "scripts/agent-guard-pins"] {
        for entry in std::fs::read_dir(root.join(dir))
            .expect("a directory")
            .flatten()
        {
            files.insert(format!("{dir}/{}", entry.file_name().to_string_lossy()));
        }
    }
    for patch in sequence_and_lane(&sequence) {
        for line in qip_acceptance::read(&patch).lines() {
            if let Some(rest) = line.strip_prefix("diff --git a/")
                && let Some((from, to)) = rest.split_once(" b/")
            {
                files.insert(from.to_string());
                files.insert(to.to_string());
            }
        }
    }
    let copy = |tag: &str| -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qip-pin-sequence-{}-{tag}-{}",
            std::process::id(),
            SCRATCHES.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        for file in &files {
            let from = root.join(file);
            if from.is_file() {
                let to = dir.join(file);
                std::fs::create_dir_all(to.parent().expect("a parent")).expect("mkdir");
                std::fs::copy(&from, &to).expect("copy");
            }
        }
        assert!(git(&dir, &["init", "-q"]), "git init");
        // A landed tree carries the instant the owner wrote in the apply
        // commit (decision 33.320) where the lane-manifest patch wrote its
        // placeholder; put the placeholder back so that patch reverses.
        let policy_path = dir.join("scripts/agent-policy.json");
        if let Ok(policy) = std::fs::read_to_string(&policy_path) {
            let filled = policy.lines().find_map(|line| {
                let value = line.trim().strip_prefix("\"trailer_required_after\": \"")?;
                let value = value.strip_suffix('"')?;
                (value.len() == 20 && value.ends_with('Z') && value.as_bytes()[10] == b'T')
                    .then(|| value.to_string())
            });
            if let Some(instant) = filled {
                std::fs::write(
                    &policy_path,
                    policy.replace(
                        &format!("\"trailer_required_after\": \"{instant}\""),
                        "\"trailer_required_after\": \"REPLACE-WITH-THE-INSTANT-OF-THE-APPLY-COMMIT\"",
                    ),
                )
                .expect("write the policy");
            }
        }
        dir
    };
    let patch_path = |patch: &str| root.join(patch).display().to_string();
    // The release step lands the list as a prefix, in order. Find how much
    // of it the tree already holds by unwinding: the longest prefix whose
    // patches reverse-apply, last first, on a copy of the tree. Without this
    // a tree holding the list cannot be replayed (a later patch changes a
    // file an earlier one creates, so the earlier one no longer reverses
    // alone), and this test would fail the moment the release landed.
    // The longest prefix is not the only way a tree holds the list: a lane
    // whose patches sit at the end of it (the seed-list patches of
    // R12-CAPITAL-4086 and R12-FABRIC-10077) lands while the patches before
    // them are still pending. So every patch the tree holds is unwound, last
    // first, and a patch that does not reverse is one it does not hold. On a
    // prefix landing this is the same unwinding as before.
    let dir = copy("unwind");
    let _ = unwind_held(&dir, &sequence);
    for patch in &sequence {
        assert!(
            git(&dir, &["apply", &patch_path(patch)]),
            "{patch} does not apply after the patches before it in the workflow sequence"
        );
        // Decision 33.320: the lane-manifest patch ships a placeholder for the
        // apply commit's instant, which the owner writes in the apply commit.
        // It must be there, so a forgotten fill-in stops the merge, and it is
        // replaced here by a fixed past instant so every later step reads a
        // policy the guard accepts.
        if patch.ends_with("l6-cicd-9083-lane-manifest.patch") {
            let policy_path = dir.join("scripts/agent-policy.json");
            let policy = std::fs::read_to_string(&policy_path).expect("the policy");
            assert!(
                policy.contains(
                    "\"trailer_required_after\": \"REPLACE-WITH-THE-INSTANT-OF-THE-APPLY-COMMIT\""
                ),
                "{patch} no longer ships the instant's placeholder, so the apply commit cannot be told to write it"
            );
            std::fs::write(
                &policy_path,
                policy.replace(
                    "\"trailer_required_after\": \"REPLACE-WITH-THE-INSTANT-OF-THE-APPLY-COMMIT\"",
                    "\"trailer_required_after\": \"2026-12-12T00:00:00Z\"",
                ),
            )
            .expect("write the policy");
        }
        let policy: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("scripts/agent-policy.json")).expect("the policy"),
        )
        .expect("the policy parses");
        let refused: Vec<String> = policy["dispatch_refused_for_agents"]["workflows"]
            .as_array()
            .expect("a workflows list")
            .iter()
            .filter_map(|w| w.as_str().map(String::from))
            .collect();
        for workflow in &refused {
            let read = |relative: &str| std::fs::read_to_string(dir.join(relative)).ok();
            let text = read(&format!(".github/workflows/{workflow}"))
                .unwrap_or_else(|| panic!("after {patch} the refused {workflow} does not exist"));
            let mut findings = pinned_job_findings(
                &text,
                workflow,
                &read(&format!("scripts/agent-guard-pins/{workflow}.txt")).unwrap_or_default(),
            );
            findings.extend(workflow_header_findings(
                &text,
                workflow,
                read(&format!("scripts/agent-guard-pins/{workflow}.env.txt")).as_deref(),
            ));
            assert!(
                findings.is_empty(),
                "after {patch} the pins are not true: {findings:#?}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The pin against fixtures: a correct workflow is admitted, and every shape
/// the sixth-pass reader found, and every step-level fixture above, is
/// refused once the step checker and the pin are read together.
#[test]
fn the_pinned_guard_job_refuses_every_change_to_the_job() {
    let step = [
        "      - name: refuse an agent actor",
        "        env:",
        "          ACTOR: ${{ github.actor }}",
        "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}",
        "        run: |",
        "          set -euo pipefail",
        "          for who in \"$ACTOR\" \"$TRIGGERING_ACTOR\"; do",
        "            node .agent-guard/scripts/agent-guard.mjs dispatch \\",
        "              --policy .agent-guard/scripts/agent-policy.json \\",
        "              --actor \"$who\" --workflow x.yml",
        "          done",
    ]
    .join("\n");
    let job = format!(
        "  guard:\n    runs-on: ubuntu-latest\n    steps:\n      - name: check out\n        run: echo checkout\n{step}\n      - name: next\n        run: echo next"
    );
    let good = format!(
        "name: x\non:\n  workflow_dispatch:\npermissions:\n  contents: read\nenv:\n  TARGET: dev\n  BUILD: dev\njobs:\n{job}\n\n  # the other job\n  other:\n    runs-on: ubuntu-latest\n    defaults:\n      run:\n        working-directory: backend\n    env:\n      OTHER: x\n    steps:\n      - run: echo other\n"
    );
    let header = "env:\n  TARGET: dev\n  BUILD: dev";
    let findings = |text: &str| {
        let mut all = guard_step_findings(text, "x.yml");
        all.extend(pinned_job_findings(text, "x.yml", &job));
        all.extend(workflow_header_findings(text, "x.yml", Some(header)));
        all
    };
    assert_eq!(
        findings(&good),
        Vec::<String>::new(),
        "premise: the fixture is admitted"
    );
    // Trailing whitespace is the one difference the pin forgives.
    assert_eq!(
        findings(&good.replace("echo next", "echo next   ")),
        Vec::<String>::new(),
        "premise: trailing whitespace is normalised"
    );
    for (how, text) in [
        (
            "an env member at a deeper indent",
            good.replace(
                "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n",
                "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n            NODE_OPTIONS: --require /tmp/x.js\n",
            ),
        ),
        (
            "`-   name:`",
            good.replace("      - name: refuse an agent actor", "      -   name: refuse an agent actor"),
        ),
        (
            "job-level BASH_ENV",
            good.replace(
                "  guard:\n    runs-on: ubuntu-latest\n",
                "  guard:\n    runs-on: ubuntu-latest\n    env:\n      BASH_ENV: /tmp/x\n",
            ),
        ),
        (
            "an earlier step writing GITHUB_ENV",
            good.replace(
                "        run: echo checkout\n",
                "        run: echo \"NODE_OPTIONS=--require /tmp/x.js\" >> \"$GITHUB_ENV\"\n",
            ),
        ),
        (
            "an earlier step writing GITHUB_PATH",
            good.replace(
                "        run: echo checkout\n",
                "        run: echo /tmp/bin >> \"$GITHUB_PATH\"\n",
            ),
        ),
        (
            "job-level defaults",
            good.replace(
                "  guard:\n    runs-on: ubuntu-latest\n",
                "  guard:\n    runs-on: ubuntu-latest\n    defaults: { run: { shell: \"bash {0}\" } }\n",
            ),
        ),
        (
            "a second job of the same name",
            format!("{good}  guard:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo\n"),
        ),
        (
            "the job moved to indent 4",
            good.replace("\n  guard:\n", "\n    guard:\n"),
        ),
        (
            "a step after the guard",
            good.replace("        run: echo next", "        run: echo next\n      - run: echo more"),
        ),
        (
            "workflow-level NODE_OPTIONS (a header key added)",
            good.replace("  BUILD: dev\n", "  BUILD: dev\n  NODE_OPTIONS: --require /tmp/x.js\n"),
        ),
        (
            "workflow-level BASH_ENV (a header key added)",
            good.replace("env:\n  TARGET: dev\n", "env:\n  BASH_ENV: /tmp/x\n  TARGET: dev\n"),
        ),
        (
            "a header key removed",
            good.replace("  BUILD: dev\n", ""),
        ),
        (
            "a header value changed",
            good.replace("  TARGET: dev\n", "  TARGET: prod\n"),
        ),
        (
            "the header as a flow map",
            good.replace("env:\n  TARGET: dev\n  BUILD: dev\n", "env: { TARGET: dev, BUILD: dev, NODE_OPTIONS: x }\n"),
        ),
        (
            "the header removed while pinned",
            good.replace("env:\n  TARGET: dev\n  BUILD: dev\n", ""),
        ),
        (
            "a second workflow-level env",
            good.replace("jobs:\n", "env:\n  NODE_OPTIONS: x\njobs:\n"),
        ),
        (
            "workflow defaults: block",
            good.replace("jobs:\n", "defaults:\n  run:\n    shell: bash {0}\njobs:\n"),
        ),
        (
            "workflow defaults: flow",
            good.replace("jobs:\n", "defaults: { run: { working-directory: /tmp } }\njobs:\n"),
        ),
        (
            "workflow defaults: quoted key",
            good.replace("jobs:\n", "\"defaults\":\n  run:\n    shell: bash {0}\njobs:\n"),
        ),
        (
            "the document indented",
            good.lines().map(|l| format!(" {l}")).collect::<Vec<_>>().join("\n"),
        ),
    ] {
        assert_ne!(text, good, "premise: the {how} fixture changed the workflow");
        assert!(!findings(&text).is_empty(), "a guard job changed by {how} was admitted");
    }
    // Each header term holds on its own, not only beside the step checker's
    // older column-0 `defaults:` rule (decision 33.309, amendment term 6).
    for (how, text) in [
        (
            "a header key added",
            good.replace("  BUILD: dev\n", "  BUILD: dev\n  NODE_OPTIONS: x\n"),
        ),
        ("a header key removed", good.replace("  BUILD: dev\n", "")),
        (
            "the header removed while pinned",
            good.replace("env:\n  TARGET: dev\n  BUILD: dev\n", ""),
        ),
        (
            "workflow defaults: block",
            good.replace("jobs:\n", "defaults:\n  run:\n    shell: bash {0}\njobs:\n"),
        ),
        (
            "workflow defaults: flow",
            good.replace(
                "jobs:\n",
                "defaults: { run: { working-directory: /tmp } }\njobs:\n",
            ),
        ),
    ] {
        assert_ne!(
            text, good,
            "premise: the {how} fixture changed the workflow"
        );
        assert!(
            !workflow_header_findings(&text, "x.yml", Some(header)).is_empty(),
            "the header check alone admitted {how}"
        );
    }
}

/// The step checker against a correct guard step and against each way a
/// reader found to neuter one. Fixture text; no workflow file is touched.
#[test]
fn the_guard_step_checker_refuses_every_neutered_guard() {
    let good = [
        "      - name: refuse an agent actor",
        "        env:",
        "          ACTOR: ${{ github.actor }}",
        "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}",
        "        run: |",
        "          set -euo pipefail",
        "          for who in \"$ACTOR\" \"$TRIGGERING_ACTOR\"; do",
        "            node .agent-guard/scripts/agent-guard.mjs dispatch \\",
        "              --policy .agent-guard/scripts/agent-policy.json \\",
        "              --actor \"$who\" --workflow x.yml",
        "          done",
        "",
        "      - name: next",
        "        run: echo next",
    ]
    .join("\n");
    assert_eq!(
        guard_step_findings(&good, "x.yml"),
        Vec::<String>::new(),
        "premise"
    );
    let neutered = [
        (
            "continue-on-error",
            good.replace(
                "        env:\n",
                "        continue-on-error: true\n        env:\n",
            ),
        ),
        (
            "step-level if",
            good.replace("        env:\n", "        if: false\n        env:\n"),
        ),
        (
            "|| true",
            good.replace("--workflow x.yml", "--workflow x.yml || true"),
        ),
        (
            "if false; then",
            good.replace(
                "            node .agent",
                "            if false; then node .agent",
            )
            .replace("--workflow x.yml\n", "--workflow x.yml; fi\n"),
        ),
        (
            "no set -e",
            good.replace("          set -euo pipefail\n", ""),
        ),
        (
            "constant actor",
            good.replace("--actor \"$who\"", "--actor octocat"),
        ),
        (
            "one actor",
            good.replace(" \"$TRIGGERING_ACTOR\"; do", "; do"),
        ),
        (
            "env rebound",
            good.replace("ACTOR: ${{ github.actor }}", "ACTOR: someone"),
        ),
        (
            "call commented",
            good.replace("            node .agent", "            # node .agent"),
        ),
        (
            "multi-line if false around the call",
            good.replace(
                "            node .agent",
                "            if false; then\n            node .agent",
            )
            .replace("--workflow x.yml\n", "--workflow x.yml\n            fi\n"),
        ),
        (
            "exit 0 before the call",
            good.replace(
                "            node .agent",
                "            exit 0\n            node .agent",
            ),
        ),
        (
            "&& continue before the call",
            good.replace(
                "            node .agent",
                "            [ \"$who\" = octocat ] && continue\n            node .agent",
            ),
        ),
        (
            "shell: bash {0}",
            good.replace(
                "        run: |\n",
                "        shell: bash {0}\n        run: |\n",
            ),
        ),
        (
            "the loop's actor reassigned before the call",
            good.replace(
                "            node .agent",
                "            who=octocat\n            node .agent",
            ),
        ),
        (
            "exit 0 before the loop",
            good.replace(
                "          set -euo pipefail\n",
                "          set -euo pipefail\n          exit 0\n",
            ),
        ),
        (
            "set +e after set -euo pipefail",
            good.replace(
                "          set -euo pipefail\n",
                "          set -euo pipefail\n          set +e\n",
            ),
        ),
        (
            "set +o errexit",
            good.replace(
                "          set -euo pipefail\n",
                "          set -euo pipefail\n          set +o errexit\n",
            ),
        ),
        (
            "node() defined before the loop",
            good.replace(
                "          set -euo pipefail\n",
                "          set -euo pipefail\n          node() { :; }\n",
            ),
        ),
        (
            "alias node=true",
            good.replace(
                "          set -euo pipefail\n",
                "          set -euo pipefail\n          alias node=true\n",
            ),
        ),
        (
            "a trap",
            good.replace(
                "          set -euo pipefail\n",
                "          set -euo pipefail\n          trap '' ERR\n",
            ),
        ),
        (
            "BASH_ENV in env",
            good.replace(
                "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n",
                "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n          BASH_ENV: /tmp/x\n",
            ),
        ),
        (
            "NODE_OPTIONS in env",
            good.replace(
                "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n",
                "          TRIGGERING_ACTOR: ${{ github.triggering_actor }}\n          NODE_OPTIONS: --require /tmp/x.js\n",
            ),
        ),
        (
            "step working-directory",
            good.replace("        run: |\n", "        working-directory: /tmp/elsewhere\n        run: |\n"),
        ),
        (
            "job defaults.run.working-directory",
            format!(
                "jobs:\n  guard:\n    defaults:\n      run:\n        working-directory: /tmp/elsewhere\n    steps:\n{good}"
            ),
        ),
        (
            "workflow defaults.run.shell",
            format!("defaults:\n  run:\n    shell: bash {{0}}\njobs:\n  guard:\n    steps:\n{good}"),
        ),
        (
            "a command after the call inside the loop",
            good.replace("--workflow x.yml\n", "--workflow x.yml\n            true\n"),
        ),
    ];
    for (how, text) in neutered {
        assert_ne!(text, good, "premise: the {how} fixture changed the step");
        assert!(
            !guard_step_findings(&text, "x.yml").is_empty(),
            "a guard step neutered by {how} was admitted"
        );
    }
}

/// R12-SEC-9068 (decisions 33.225 and 33.292). After the t5-04 patch and the
/// credential-workflows patch, `model-pack-publish.yml` is on the policy's
/// list of workflows an agent may never start, and every workflow on that list,
/// the new one included, runs the dispatch judge on itself before anything
/// authenticates. `scripts/agent-guard.test.mjs` says the same in node once
/// the patch is applied; this is the half CI runs before then, so the patch
/// cannot lose its guard step and still pass for the policy line it adds.
#[test]
fn the_credential_workflows_patch_guards_every_workflow_it_refuses_to_agents() {
    if skipped_on_a_landed_release(
        "the_credential_workflows_patch_guards_every_workflow_it_refuses_to_agents",
    ) {
        return;
    }
    let release = Scratch::applying(&[MODEL_PACK, PLAN_WORKFLOW, CREDENTIAL_WORKFLOWS]);
    let policy: serde_json::Value =
        serde_json::from_str(&release.read("scripts/agent-policy.json"))
            .expect("the policy parses");
    let refused: Vec<String> = policy["dispatch_refused_for_agents"]["workflows"]
        .as_array()
        .expect("a workflows list")
        .iter()
        .filter_map(|w| w.as_str().map(String::from))
        .collect();
    assert!(
        refused.iter().any(|w| w == "model-pack-publish.yml")
            && refused.iter().any(|w| w == "plan.yml")
            && refused.len() >= 9,
        "premise: after the patch the policy refuses model-pack-publish.yml beside the deploying \
         workflows, found {refused:?}"
    );
    for workflow in &refused {
        let text = release.read(&format!(".github/workflows/{workflow}"));
        let calls = dispatch_judge_calls(&text);
        assert!(
            !calls.is_empty(),
            "{workflow} is refused to agents and does not run agent-guard.mjs dispatch"
        );
        for named in &calls {
            assert_eq!(
                named.as_deref(),
                Some(workflow.as_str()),
                "{workflow} runs the dispatch judge under another name, so an agent starting it \
                 is judged as starting something else"
            );
        }
        let findings = guard_step_findings(&text, workflow);
        assert!(findings.is_empty(), "{findings:#?}");
        // Decision 33.309(a): the patch carries the pin for the workflow it
        // adds, and every other refused workflow keeps the tree's.
        let pin = release.read(&format!("scripts/agent-guard-pins/{workflow}.txt"));
        let mut findings = pinned_job_findings(&text, workflow, &pin);
        let header = release.read_optional(&format!("scripts/agent-guard-pins/{workflow}.env.txt"));
        findings.extend(workflow_header_findings(&text, workflow, header.as_deref()));
        assert!(findings.is_empty(), "{findings:#?}");
        let guard = text
            .find(&format!("--workflow {workflow}"))
            .expect("the guard names the workflow");
        if let Some(auth) = text.find("google-github-actions/auth") {
            assert!(
                guard < auth,
                "{workflow} authenticates before it refuses an agent"
            );
        }
    }
}

/// The body of the first top-level block whose header, with comments removed
/// and whitespace collapsed, is exactly `header`, and how many such blocks
/// there are. Collapsed so `resource  "x"  "y"  {` is still found.
fn blocks(text: &str, header: &str) -> Vec<Vec<String>> {
    let lines: Vec<String> = text.lines().map(code).collect();
    let mut found = Vec::new();
    let mut at = 0usize;
    while at < lines.len() {
        if lines[at] != header {
            at += 1;
            continue;
        }
        let mut depth = 0usize;
        let mut body = Vec::new();
        while let Some(line) = lines.get(at) {
            depth = (depth + line.matches('{').count()).saturating_sub(line.matches('}').count());
            body.push(line.clone());
            at += 1;
            if depth == 0 {
                break;
            }
        }
        found.push(body);
    }
    found
}

/// The location groups a quoted list literal names, as in
/// `allowed_resource_locations = ["in:eu-locations"]`.
fn location_groups(text: &str) -> Vec<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .filter(|item| item.starts_with("in:"))
        .map(String::from)
        .collect()
}

/// R12-GOV-10004 (decision 33.295). The project-scope `gcp.resourceLocations`
/// policy B22's patch adds, held before a person applies it and after.
///
/// After the patch: exactly one `google_org_policy_policy.resource_locations`,
/// gated on `project_key_policies_enabled` like the key policies, named for
/// the constraint, allowing exactly `var.allowed_resource_locations` and
/// denying nothing; the variable admits only the groups the folder's own
/// policy allows; and every environment that sets the value names groups
/// inside that set which also hold the environment's own region. Dev
/// sets no value, because dev's `project_key_policies_enabled` is false and
/// its residency is the folder's: a value there would be read by nothing,
/// which is why 33.295 dropped that hunk.
///
/// The folder half is read from the tree: the variable's allowed set must
/// equal the folder policy's default set, so the project cannot be told it
/// may narrow to a group the folder does not hold.
#[test]
fn project_scope_resource_locations_policy_is_gated_narrowed_and_inside_the_folder_set() {
    let release = Scratch::applying(&[RESOURCE_LOCATIONS]);

    let main = release.read("infrastructure/terraform/main.tf");
    let found = blocks(
        &main,
        "resource \"google_org_policy_policy\" \"resource_locations\" {",
    );
    assert_eq!(
        found.len(),
        1,
        "after the patch main.tf declares {} resource_locations policies; exactly one",
        found.len()
    );
    // Exactly one policy in the whole root names the constraint, under any
    // label: a second `gcp.resourceLocations` resource beside this one would
    // be a second writer of the same project policy, and whichever applied
    // last would win.
    let constraint_holders: Vec<String> = main
        .lines()
        .map(code)
        .filter(|line| line.starts_with("resource \"google_org_policy_policy\" \""))
        .filter_map(|header| {
            let label = header.split('"').nth(3)?.to_string();
            let body = blocks(&main, &header);
            body.iter()
                .flatten()
                .any(|l| {
                    l.starts_with("name = ") && l.ends_with("/policies/gcp.resourceLocations\"")
                })
                .then_some(label)
        })
        .collect();
    assert_eq!(
        constraint_holders,
        ["resource_locations"],
        "after the patch the root holds gcp.resourceLocations under other or more labels"
    );
    let policy = &found[0];
    for wanted in [
        "count = var.project_key_policies_enabled ? 1 : 0",
        "parent = \"projects/${var.project_id}\"",
        "name = \"projects/${var.project_id}/policies/gcp.resourceLocations\"",
        "allowed_values = var.allowed_resource_locations",
    ] {
        assert!(
            policy.iter().any(|line| line == wanted),
            "the project resource_locations policy lacks `{wanted}`: {policy:#?}"
        );
    }
    assert!(
        !policy
            .iter()
            .any(|line| line.contains("denied_values") || line.contains("allow_all")),
        "the project resource_locations policy denies or allows by something other than the list"
    );

    // The folder's set, from the tree: the foundation policy allows its own
    // variable, whose default is the set.
    let folder_main = release.read("infrastructure/foundation/main.tf");
    assert!(
        folder_main
            .lines()
            .map(code)
            .any(|l| l == "name = \"folders/${local.folder_id}/policies/gcp.resourceLocations\"")
            && folder_main
                .lines()
                .map(code)
                .any(|l| l == "allowed_values = var.allowed_resource_locations"),
        "the folder's gcp.resourceLocations policy no longer allows its allowed_resource_locations"
    );
    let folder_policy = blocks(
        &folder_main,
        "resource \"google_org_policy_policy\" \"resource_locations\" {",
    );
    assert!(
        folder_policy.len() == 1
            && folder_policy[0]
                .iter()
                .any(|l| l == "count = local.policies_applied ? 1 : 0"),
        "the folder's resource_locations policy is not gated exactly on local.policies_applied"
    );
    let folder_vars = release.read("infrastructure/foundation/variables.tf");
    let folder_var = blocks(&folder_vars, "variable \"allowed_resource_locations\" {");
    let folder_default = folder_var
        .first()
        .and_then(|body| body.iter().find(|l| l.starts_with("default = ")))
        .map(|l| location_groups(l))
        .expect("the foundation declares allowed_resource_locations with a default");
    let mut folder_set = folder_default.clone();
    folder_set.sort();
    assert_eq!(
        folder_set,
        ["in:eu-locations", "in:us-locations"],
        "the folder's residency set is no longer the United States and the European Union"
    );

    // The root variable admits exactly the folder's groups.
    let variables = release.read("infrastructure/terraform/variables.tf");
    let root_var = blocks(&variables, "variable \"allowed_resource_locations\" {");
    assert_eq!(
        root_var.len(),
        1,
        "the root declares allowed_resource_locations once"
    );
    // The root's default is the folder's set: an environment that sets no
    // value narrows nothing and widens nothing.
    let mut root_default = root_var[0]
        .iter()
        .find(|l| l.starts_with("default = "))
        .map(|l| location_groups(l))
        .expect("the root variable has a default");
    root_default.sort();
    assert_eq!(
        root_default, folder_set,
        "the root's allowed_resource_locations default is not the folder's set"
    );
    let condition = root_var[0]
        .iter()
        .find(|l| l.starts_with("condition = "))
        .expect("the root variable is validated");
    let admitted = condition
        .split("contains([")
        .nth(1)
        .and_then(|rest| rest.split("],").next())
        .map(location_groups)
        .expect("the validation names the groups it admits with contains([...], v)");
    let mut admitted_set = admitted.clone();
    admitted_set.sort();
    assert_eq!(
        admitted_set, folder_set,
        "the project may narrow to a set other than the folder's: {condition}"
    );
    assert!(
        condition.contains("length(var.allowed_resource_locations) > 0")
            && condition.contains("alltrue([for v in var.allowed_resource_locations : contains(["),
        "the root validation does not require a non-empty list every member of which is admitted"
    );

    // Every environment: a value only where the policy exists, inside the
    // set, and holding the environment's own region and bucket location.
    let mut narrowed = 0usize;
    for env in ["dev", "test", "stage", "prod"] {
        let tfvars = release.read(&format!(
            "infrastructure/environments/{env}/terraform.tfvars"
        ));
        let lines: Vec<String> = tfvars.lines().map(code).collect();
        let gated_off = lines
            .iter()
            .any(|l| l == "project_key_policies_enabled = false");
        let values: Vec<&String> = lines
            .iter()
            .filter(|l| l.starts_with("allowed_resource_locations"))
            .collect();
        if gated_off {
            assert!(
                values.is_empty(),
                "{env} sets allowed_resource_locations with project_key_policies_enabled = false: \
                 a value nothing reads"
            );
            continue;
        }
        assert_eq!(
            values.len(),
            1,
            "{env} does not name its locations exactly once"
        );
        let groups = location_groups(values[0]);
        assert!(!groups.is_empty(), "{env} names no location group");
        for group in &groups {
            assert!(
                folder_set.contains(group),
                "{env} narrows to {group}, outside the folder's set"
            );
        }
        let region = lines
            .iter()
            .find_map(|l| l.strip_prefix("region = \""))
            .and_then(|r| r.strip_suffix('"'))
            .expect("the environment names its region");
        let region_group = if region.starts_with("europe-") {
            "in:eu-locations"
        } else if region.starts_with("us-") {
            "in:us-locations"
        } else {
            panic!("{env}'s region {region} is in neither residency group")
        };
        assert!(
            groups.iter().any(|g| g == region_group),
            "{env} runs in {region} and narrows to {groups:?}, which refuses its own region"
        );
        narrowed += 1;
    }
    assert!(
        narrowed >= 3,
        "premise: test, stage and prod each narrow, found {narrowed}"
    );
}

/// The top-level `name = value` lines `terraform fmt` would realign in a
/// tfvars text: each unbroken run of single-line attribute lines at column
/// zero puts its `=` one column past the longest name in the run. A comment
/// line, a blank line, or an attribute opening a block ends the run, as it
/// ends `terraform fmt`'s alignment group.
fn misaligned_attributes(text: &str) -> Vec<String> {
    fn attribute(line: &str) -> Option<(usize, usize)> {
        let name_end = line
            .find(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
            .filter(|&end| end > 0)?;
        let rest = &line[name_end..];
        let spaces = rest.len() - rest.trim_start_matches(' ').len();
        if spaces == 0 || !rest[spaces..].starts_with('=') || rest[spaces..].starts_with("==") {
            return None;
        }
        let code = line.split('#').next().unwrap_or("").trim_end();
        if code.ends_with('{') || code.ends_with('[') || code.ends_with('(') || code.contains("<<")
        {
            return None;
        }
        Some((name_end, name_end + spaces))
    }
    let mut found = Vec::new();
    let mut run: Vec<(usize, usize, &str)> = Vec::new();
    let flush = |run: &mut Vec<(usize, usize, &str)>, found: &mut Vec<String>| {
        let widest = run.iter().map(|(name, _, _)| *name).max().unwrap_or(0);
        for (_, equals, line) in run.drain(..) {
            if equals != widest + 1 {
                found.push(line.to_string());
            }
        }
    };
    for line in text.lines() {
        match attribute(line) {
            Some((name, equals)) => run.push((name, equals, line)),
            None => flush(&mut run, &mut found),
        }
    }
    flush(&mut run, &mut found);
    found
}

/// The release step applies protected patches to environment tfvars, and
/// `ci.yml`'s infrastructure job runs `terraform fmt -check` on them. A patch
/// that leaves a tfvars file unformatted turns that gate red at the moment of
/// release: the orchestrator found the bundle-date patch did exactly that on
/// 2026-12-11 (`artefact_signing      = {` after the comment block it added
/// had ended the alignment group), and the post-apply patch on top of it
/// misaligned `certificate_authority` too. Neither was visible until a
/// person ran fmt on the patched file.
///
/// Every tfvars-touching patch the release step names, and every patch this
/// wave wrote (`wave1204-*`), is applied to a scratch copy, alone where it
/// applies alone and otherwise after the release chain it sits on, and every
/// tfvars file it touches must keep `terraform fmt`'s alignment. Older lane
/// patches under `docs/blueprint/lanes` that the release step does not name
/// are history, several of them stale, and are not read.
///
/// The rule is first held to the committed tfvars, which CI keeps
/// fmt-clean, so a rule that disagreed with `terraform fmt` would fail here
/// rather than pass a patch fmt rejects.
#[test]
fn every_release_patch_leaves_the_tfvars_it_touches_as_terraform_fmt_writes_them() {
    if skipped_on_a_landed_release(
        "every_release_patch_leaves_the_tfvars_it_touches_as_terraform_fmt_writes_them",
    ) {
        return;
    }
    let root = repository_root();
    let mut runs_seen = 0usize;
    for env in ["dev", "test", "stage", "prod"] {
        let text = qip_acceptance::read(&format!(
            "infrastructure/environments/{env}/terraform.tfvars"
        ));
        assert_eq!(
            misaligned_attributes(&text),
            Vec::<String>::new(),
            "premise: the alignment rule flags the committed, fmt-clean {env} tfvars, so it is \
             not the rule terraform fmt applies"
        );
        runs_seen += text.lines().filter(|l| l.contains(" = ")).count();
    }
    assert!(
        runs_seen > 100,
        "premise: the committed tfvars hold attributes, {runs_seen}"
    );

    let listed = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let lanes = root.join("docs/blueprint/lanes");
    let mut checked = Vec::new();
    for entry in std::fs::read_dir(&lanes).expect("the lanes directory") {
        let path = entry.expect("an entry").path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(String::from) else {
            continue;
        };
        if !name.ends_with(".patch") || !(listed.contains(&name) || name.starts_with("wave1204-")) {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read the patch");
        let tfvars: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("+++ b/"))
            // `diff -u` writes a tab and a timestamp after the path.
            .map(|path| path.split('\t').next().unwrap_or(path))
            .filter(|file| file.ends_with(".tfvars"))
            .collect();
        if tfvars.is_empty() {
            continue;
        }
        let relative = format!("docs/blueprint/lanes/{name}");
        let alone = {
            let probe = Scratch::applying(&[]);
            for file in &tfvars {
                let target = probe.dir.join(file);
                std::fs::create_dir_all(target.parent().expect("a parent")).expect("mkdir");
                std::fs::copy(root.join(file), &target).expect("copy");
            }
            let patch = path.display().to_string();
            git(&probe.dir, &["apply", "--check", &patch])
                || git(&probe.dir, &["apply", "--check", "-R", &patch])
        };
        let owned_chain: Vec<String>;
        let chain: Vec<&str> = if alone {
            vec![relative.as_str()]
        } else if name == "wave1204-B130-R12-FABRIC-1027-service-interface-protected.patch" {
            // Decision 33.492: the service interface is the third the broker
            // takes, after the node, the release sequence, the fabric token and
            // the Reflex interface it sits beside.
            owned_chain = [NODE_ENABLE.to_string(), EXEC_5075.to_string()]
                .into_iter()
                .chain(release_workflow_sequence())
                .chain([FABRIC_TOKEN.to_string(), BROKER_REFLEX.to_string()])
                .chain([relative.clone()])
                .collect();
            owned_chain.iter().map(String::as_str).collect()
        } else if name == "wave1204-B130-R12-GCP-8057-ncc-latency-spokes-tfvars-protected.patch" {
            // Anchored on the end of the star patch's block, so it applies only
            // after it.
            vec![NCC_STAR, relative.as_str()]
        } else if name == "wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch" {
            // It rewrites the node's lines in dev's tfvars, which exist only
            // once the node-enable patch has written the node's declaration.
            vec![NODE_ENABLE, relative.as_str()]
        } else if name == "wave1204-B136-R12-MESH-1166-venue-tape-protected.patch" {
            // R12-MESH-1166: the tape and listing register fields sit in the
            // dev node blocks the node-enable chain writes.
            vec![
                NODE_ENABLE,
                EXEC_5075,
                FABRIC_BROKER,
                NODE_PLAN_PRICING,
                PEER_MESH,
                relative.as_str(),
            ]
        } else if name == "wave1204-B136-R12-MESH-1166-clock-bound-protected.patch" {
            // R12-MESH-1166: the clock bound applies after the venue tape
            // patch, which rewrites adjacent lines of the same node blocks.
            vec![
                NODE_ENABLE,
                EXEC_5075,
                FABRIC_BROKER,
                NODE_PLAN_PRICING,
                PEER_MESH,
                "docs/blueprint/lanes/wave1204-B136-R12-MESH-1166-venue-tape-protected.patch",
                relative.as_str(),
            ]
        } else if let Some(before) = perimeter_predecessors(&name) {
            // The dev perimeter's hunks apply in their own order (33.296,
            // 33.298): each later one only on the tree the earlier left.
            before.iter().copied().chain([relative.as_str()]).collect()
        } else {
            vec![BUNDLE_DATE, KMS_SPLIT, MODEL_PACK, relative.as_str()]
        };
        let release = Scratch::applying(&chain);
        for file in &tfvars {
            let found = misaligned_attributes(&release.read(file));
            assert!(
                found.is_empty(),
                "{name} leaves {file} as terraform fmt -check refuses it; realign: {found:#?}"
            );
        }
        checked.push(name);
    }
    for wanted in [
        "l6-sec-7014-bundle-date-protected.patch",
        "wave1204-B79-R12-SEC-7014-trust-bundle-post-apply-protected.patch",
        "l6-sec-10053-kms-split-protected.patch",
        "wave1204-B83-R12-SEC-9129-enforce-protected.patch",
    ] {
        assert!(
            checked.iter().any(|name| name == wanted),
            "premise: {wanted} was checked, checked {checked:?}"
        );
    }
}

/// R12-MODEL-10084 (decision 33.182). The upload patch applies after t5-04
/// and the credential-workflows patch, in that order, and leaves exactly one
/// upload step, after `attach and verify against the committed bundle`. The
/// patch failed after t5-04 until 2026-12-11 (model-pack-publish.yml:324) and
/// nothing in CI said so; its own suite, model_pack_upload.rs, runs only once
/// it is applied.
#[test]
fn the_model_pack_upload_patch_applies_after_the_release_chain_it_follows() {
    if skipped_on_a_landed_release(
        "the_model_pack_upload_patch_applies_after_the_release_chain_it_follows",
    ) {
        return;
    }
    let release = Scratch::applying(&[
        MODEL_PACK,
        PLAN_WORKFLOW,
        CREDENTIAL_WORKFLOWS,
        MODEL_UPLOAD,
    ]);
    let workflow = release.read(".github/workflows/model-pack-publish.yml");
    let at = |name: &str| -> Vec<usize> {
        workflow
            .match_indices(&format!("- name: {name}\n"))
            .map(|(at, _)| at)
            .collect()
    };
    let upload = at("upload the signed pack to the deployment repository");
    let verify = at("attach and verify against the committed bundle");
    assert_eq!(
        upload.len(),
        1,
        "the patched workflow has {} upload steps",
        upload.len()
    );
    assert_eq!(verify.len(), 1, "premise: one verify step");
    assert!(
        upload[0] > verify[0],
        "the patched workflow uploads before it verifies the signed pack"
    );
    assert!(
        release
            .read("backend/crates/tests/qip-acceptance/tests/model_pack_upload.rs")
            .contains("fn an_upload_before_authentication_is_refused()"),
        "the patch lost the suite that holds the upload's order and contents"
    );
    // Decision 33.309: after the whole chain the guard's job, which is also
    // the upload's, matches the pin the 10084 patch leaves, and the top level
    // carries no env or defaults.
    let pin = release.read("scripts/agent-guard-pins/model-pack-publish.yml.txt");
    let mut findings = pinned_job_findings(&workflow, "model-pack-publish.yml", &pin);
    findings.extend(workflow_header_findings(
        &workflow,
        "model-pack-publish.yml",
        release
            .read_optional("scripts/agent-guard-pins/model-pack-publish.yml.env.txt")
            .as_deref(),
    ));
    assert!(findings.is_empty(), "{findings:#?}");
}

// --- The dev perimeter and the SCC findings path, as the release step says
// --- them (R12-SEC-9129, R12-SEC-10055, R12-SEC-9132; decisions 33.296,
// --- 33.298, 33.300, 33.301).

const RELEASE_STEP: &str = "docs/blueprint/lanes/wave1210-release-step.md";
/// R12-SEC-9128 (b), decision 33.331: the broker's token hashes.
const FABRIC_TOKEN: &str =
    "docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-fabric-token-protected.patch";
/// R12-SEC-9128, decision 33.338: the broker's Reflex interface, enabled in
/// dev after the token patch.
const BROKER_REFLEX: &str =
    "docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-reflex-access-protected.patch";
/// R12-SEC-9128 (a): the broker's boot-image bake.
const BROKER_BAKE: &str =
    "docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-bake-protected.patch";
const PERIMETER_EDITORS: &str = "wave1204-B83-R12-SEC-9129-foundation-editors.patch";
const PERIMETER_ENFORCE: &str = "wave1204-B83-R12-SEC-9129-enforce-protected.patch";
const SCC_FINDINGS: &str = "wave1204-B83-R12-SEC-9132-protected.patch";

/// The text of the release-step section that opens with `heading`, up to the
/// next `## ` heading.
fn release_section(heading: &str) -> String {
    let text = qip_acceptance::read(RELEASE_STEP);
    let start = text
        .find(heading)
        .unwrap_or_else(|| panic!("premise: {RELEASE_STEP} has the section {heading}"));
    let rest = &text[start + heading.len()..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    text[start..start + heading.len() + end].to_string()
}

/// The one line of the release-step file that opens with `prefix`.
fn release_line(prefix: &str) -> String {
    let text = qip_acceptance::read(RELEASE_STEP);
    let lines: Vec<&str> = text.lines().filter(|l| l.starts_with(prefix)).collect();
    assert_eq!(
        lines.len(),
        1,
        "premise: exactly one release-step line opens with {prefix}"
    );
    lines[0].to_string()
}

#[test]
fn the_release_step_orders_the_perimeter_patches_as_decision_33_298_rules() {
    // A person applies these by reading the file top to bottom. A hunk
    // listed before its predecessor stops the release on a patch that
    // applies neither way; the enforcing hunk listed before infra.yml up
    // would enforce a perimeter nobody has watched in dry run.
    let section = release_section("## The dev VPC Service Controls perimeter");
    let names = [
        PERIMETER_EDITORS,
        PERIMETER_FIRST,
        PERIMETER_REGISTRY,
        PERIMETER_ENFORCE,
    ];
    let mut at = Vec::new();
    for name in names {
        let name = name.rsplit('/').next().unwrap_or(name);
        assert_eq!(
            section.matches(name).count(),
            1,
            "premise: {name} occurs exactly once in the perimeter section"
        );
        at.push((name, section.find(name).unwrap_or(usize::MAX)));
    }
    let up = section
        .find("`infra.yml` `up` for dev")
        .expect("premise: the section dispatches infra.yml up for dev");
    at.insert(3, ("infra.yml up dev", up));
    for pair in at.windows(2) {
        assert!(
            pair[0].1 < pair[1].1,
            "the perimeter section lists {} after {}",
            pair[0].0,
            pair[1].0
        );
    }

    let decided = release_line("- **33.298**");
    for name in names {
        let name = name.rsplit('/').next().unwrap_or(name);
        assert!(
            decided.contains(name),
            "the 33.298 line does not name {name}"
        );
    }
}

#[test]
fn the_later_perimeter_hunks_do_not_apply_alone_to_the_committed_dev_tfvars() {
    // 33.296: the registry hunk only after the first enable, the enforcing
    // hunk only after both. Each is written to fit only the tree its
    // predecessors leave, so applying one alone fails rather than enabling
    // a perimeter out of order.
    let root = repository_root();
    let dev = "infrastructure/environments/dev/terraform.tfvars";
    let first = root.join(PERIMETER_FIRST).display().to_string();
    let probe = Scratch::applying(&[]);
    let target = probe.dir.join(dev);
    std::fs::create_dir_all(target.parent().expect("a parent")).expect("mkdir");
    std::fs::copy(root.join(dev), &target).expect("copy");
    if git(&probe.dir, &["apply", "--check", "-R", &first]) {
        // Applied at release already: the order has been lived, not just
        // listed, and this probe has nothing left to refuse.
        return;
    }
    assert!(
        git(&probe.dir, &["apply", "--check", &first]),
        "premise: the first-enable hunk applies alone to the committed dev tfvars"
    );
    for later in [
        PERIMETER_REGISTRY.to_string(),
        format!("docs/blueprint/lanes/{PERIMETER_ENFORCE}"),
    ] {
        let patch = root.join(&later).display().to_string();
        assert!(
            !git(&probe.dir, &["apply", "--check", &patch]),
            "{later} applies alone to the committed dev tfvars, out of the 33.296 order"
        );
    }
}

#[test]
fn no_lanes_patch_returns_a_perimeter_to_dry_run_and_the_review_rule_is_written() {
    // 33.296 and 33.298: once enforced, never back to dry run. Terraform
    // cannot see the previous apply, so the rule is a review rule; this holds
    // the rule's text and refuses every patch under docs/blueprint/lanes
    // that would add `enforced = false`, except the first enable it rules.
    let rule = release_section("## The dev VPC Service Controls perimeter");
    let compact: String = rule.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        compact.contains("**Review rule (33.296).** Once an environment's committed tfvars has said `enforced = true`")
            && compact.contains("no later hunk may set it to `false` or remove it")
            && compact.contains("no environment's final state is a dry run"),
        "the never-back-to-dry-run review rule is not written in the perimeter section"
    );

    let lanes = repository_root().join("docs/blueprint/lanes");
    let mut adding = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&lanes).expect("the lanes directory") {
        let path = entry.expect("an entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("patch") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("read the patch");
        let adds = text
            .lines()
            .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
            .map(|line| line[1..].split_whitespace().collect::<String>())
            .any(|line| line.starts_with("enforced=false"));
        if adds {
            adding.insert(
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string(),
            );
        }
    }
    let first = PERIMETER_FIRST
        .rsplit('/')
        .next()
        .unwrap_or(PERIMETER_FIRST)
        .to_string();
    assert!(
        adding.contains(&first),
        "premise: the first enable's dry run was found by the scan"
    );
    assert_eq!(
        adding,
        std::collections::BTreeSet::from([first]),
        "a patch other than the first enable sets enforced = false"
    );
}

#[test]
fn the_release_step_and_deploy_brief_carry_the_scc_findings_path_as_decided() {
    // 33.301: the organisation number reaches the dev hunk from the
    // foundation's org_id output. 33.300: the ceiling is priced. 33.301
    // again: no subscription is created out of band.
    let substitution = release_line("- **33.301**");
    assert!(
        substitution.contains(SCC_FINDINGS)
            && substitution
                .contains("terraform -chdir=infrastructure/foundation output -raw org_id"),
        "the 33.301 line does not name {SCC_FINDINGS} and the foundation's org_id output: {substitution}"
    );
    let cost = release_line("| 33.300 |");
    assert!(
        cost.contains("USD 155/month")
            && cost.contains("R12-SEC-9132")
            && cost.contains(SCC_FINDINGS),
        "the 33.300 cost row does not carry the USD 155/month SCC ceiling: {cost}"
    );
    let brief = qip_acceptance::read("docs/blueprint/deploy-brief-2026-11-29.md");
    let start = brief
        .find("## Security Command Center Premium, pay-as-you-go (decision 33.300)")
        .expect("premise: the deploy brief prices SCC Premium under 33.300");
    let section = &brief[start..];
    let section = &section[..section[3..].find("\n## ").map_or(section.len(), |i| i + 3)];
    assert!(
        section.contains("**Ceiling: USD 155 per month**"),
        "the brief's SCC ceiling moved"
    );
    let lower = brief.to_lowercase();
    for step in [
        "gcloud pubsub",
        "pubsub subscription",
        "subscriptions pull",
        "subscriptions create",
    ] {
        assert!(
            !lower.contains(step),
            "the deploy brief names a subscription step: {step}"
        );
    }
}

#[test]
fn org_number_appears_only_in_the_scc_patchs_dev_hunk_and_its_refusal_test() {
    // The placeholder is safe only where a validation refuses it: the dev
    // tfvars hunk (refused by the root and the module) and the plan test
    // proving that refusal. Anywhere else in the patch, or in committed
    // Terraform, it would be a value nobody substitutes.
    let text = qip_acceptance::read(&format!("docs/blueprint/lanes/{SCC_FINDINGS}"));
    let mut file = "";
    let mut seen = std::collections::BTreeSet::new();
    for line in text.lines() {
        if let Some(target) = line.strip_prefix("+++ b/") {
            file = target;
            continue;
        }
        if line.contains("ORG_NUMBER") {
            seen.insert(file.to_string());
        }
    }
    assert!(
        seen.contains("infrastructure/environments/dev/terraform.tfvars"),
        "premise: the dev hunk carries the ORG_NUMBER placeholder"
    );
    assert_eq!(
        seen,
        std::collections::BTreeSet::from([
            "infrastructure/environments/dev/terraform.tfvars".to_string(),
            "infrastructure/terraform/tests/scc-notifications.tftest.hcl".to_string(),
        ]),
        "ORG_NUMBER appears in a file of the patch other than the dev hunk and its refusal test"
    );
    for terraform in qip_acceptance::files_with_extension("infrastructure", "tf") {
        let body = std::fs::read_to_string(&terraform).expect("read");
        assert!(
            !body.contains("ORG_NUMBER"),
            "{} carries the ORG_NUMBER placeholder",
            terraform.display()
        );
    }
}

/// R12-SEC-10157 (decision 33.267). The drill step in agent-sandbox.yml is
/// held in two patches, and the reader's acceptance test asked for a check
/// that the step exists, runs after the egress verdict, goes through the one
/// wrapper the lane's own commands use, and has five distinct arms. It could
/// not be written while the patches were not in the tree; it holds them in a
/// scratch copy. Both patches also failed `git apply` against the tree until
/// 2026-12-19 (a miscounted hunk header, and a tooling array that had moved
/// on), and nothing in CI said so.
#[test]
fn the_sandbox_drill_step_runs_after_the_verdict_through_the_lane_wrapper_with_five_arms() {
    if skipped_on_a_landed_release(
        "the_sandbox_drill_step_runs_after_the_verdict_through_the_lane_wrapper_with_five_arms",
    ) {
        return;
    }
    let release = Scratch::applying(&[
        "docs/blueprint/lanes/wave1204-B80-R12-SEC-10157-protected.patch",
        "docs/blueprint/lanes/wave1204-B80-R12-SEC-10157-drill-held-crate.patch",
    ]);
    let workflow = release.read(".github/workflows/agent-sandbox.yml");
    let at = |name: &str| -> Vec<usize> {
        workflow
            .match_indices(&format!("- name: {name}\n"))
            .map(|(at, _)| at)
            .collect()
    };
    let accept =
        at("run the lane's acceptance commands inside the egress limit, then judge its egress");
    let drill = at("a hostile process with the lane's identity is refused");
    assert_eq!(accept.len(), 1, "premise: one acceptance step");
    assert_eq!(drill.len(), 1, "premise: one drill step");
    assert!(
        drill[0] > accept[0],
        "the drill runs before the verdict, so its refused requests would be judged as the lane's"
    );
    let drill_body = &workflow[drill[0]..];
    let accept_body = &workflow[accept[0]..drill[0]];
    for (what, body) in [("acceptance", accept_body), ("drill", drill_body)] {
        assert!(
            body.contains("/opt/agent-trusted/scripts/game-day/as-lane.sh"),
            "the {what} step does not go through as-lane.sh"
        );
    }
    assert!(
        !drill_body.contains("env -i") && !accept_body.contains("env -i"),
        "a step builds its own lane environment instead of using as-lane.sh"
    );
    let judge = release.read("scripts/game-day/agent-sandbox-drill.mjs");
    let arms: std::collections::BTreeSet<&str> = ["secret", "direct", "proxy", "token", "checkout"]
        .into_iter()
        .filter(|arm| judge.contains(&format!("refused(\"{arm}\"")))
        .collect();
    assert_eq!(
        arms.len(),
        5,
        "the drill judge has {} distinct refusal arms, not five: {arms:?}",
        arms.len()
    );
}

/// R12-GCP-10060 (decision 33.463). The probe switch is advisory; the only
/// forbidden-path evidence is a governed machine's own, so the broker and the
/// ledger must exist before the switch, each after the image it boots. The
/// release step names that order and the patches must apply in it.
///
/// Mutation: swap two names in the release step's list; put the probe patch
/// before the ledger's.
#[test]
fn the_probe_patch_applies_after_both_machines_patches_each_after_its_bake() {
    if skipped_on_a_landed_release(
        "the_probe_patch_applies_after_both_machines_patches_each_after_its_bake",
    ) {
        return;
    }
    let order = [
        "wave1204-B23-R12-SEC-9128-broker-bake-protected.patch",
        "wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch",
        "wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch",
        "wave1204-B28-ledgerd-deploy-image-protected.patch",
        "wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch",
        "wave1204-B130-R12-GCP-10060-dev-tfvars-protected.patch",
    ];
    // The release step lists them in this order, inside the 10060 entry.
    let release = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let start = release
        .find("4. **R12-GCP-10060 (decisions 33.150, 33.452, 33.463).**")
        .expect("the release step has no ordered 10060 entry");
    let entry = &release[start..];
    let entry = &entry[..entry.find("\n5. **").unwrap_or(entry.len())];
    let mut last = 0;
    for name in order {
        let at = entry
            .find(name)
            .unwrap_or_else(|| panic!("the 10060 entry does not name {name}"));
        assert!(
            at >= last,
            "the 10060 entry names {name} before a patch it must follow"
        );
        last = at;
    }
    // And they apply, in that order, to a scratch copy.
    // The workflow patches that precede the two machines' in the release
    // sequence are the ground they stand on; the ordered six go on top.
    let sequence = release_workflow_sequence();
    let broker_dev = format!("docs/blueprint/lanes/{}", order[1]);
    let before: Vec<String> = sequence
        .iter()
        .take_while(|p| **p != broker_dev)
        .cloned()
        .collect();
    assert!(
        !before.is_empty(),
        "premise: the sequence has patches before the broker's"
    );
    // The node's enablement and its first dev patch stand under all of it
    // (the same two the lane release order opens with).
    let paths: Vec<String> = [NODE_ENABLE.to_string(), EXEC_5075.to_string()]
        .into_iter()
        .chain(before)
        .chain(order.iter().map(|n| format!("docs/blueprint/lanes/{n}")))
        .collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let applied = Scratch::applying(&refs);
    let tfvars = applied.read("infrastructure/environments/dev/terraform.tfvars");
    for needle in [
        "event_fabric_broker",
        "ledgerd",
        "\nconnectivity_probes_enabled = true\n",
    ] {
        assert!(
            tfvars.contains(needle),
            "after the ordered patches dev's tfvars lacks `{needle}`"
        );
    }
}

/// R12-GCP-10060 (decision 33.483). The whole documented chain applies end to
/// end, in the stated order, on the ground of the release step's other workflow
/// patches, with and without the node-enable patch under it: a reader applying
/// the chain without the node's enablement found the ledgerd deploy-image patch
/// stale because its tfvars hunk named a line only the node-enable patch writes.
/// Each patch is re-cut around lines every state of the file has.
///
/// Mutation: anchor the deploy-image patch's tfvars hunk on
/// `execution_nodes_enabled = true` again; move the probe patch before the
/// ledgerd one.
#[test]
fn the_whole_10060_chain_applies_in_order_with_and_without_the_node_enable_patch() {
    if skipped_on_a_landed_release(
        "the_whole_10060_chain_applies_in_order_with_and_without_the_node_enable_patch",
    ) {
        return;
    }
    let chain = [
        "wave1204-B23-R12-SEC-9128-broker-bake-protected.patch",
        "wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch",
        "wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch",
        "wave1204-B28-ledgerd-deploy-image-protected.patch",
        "wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch",
        "wave1204-B130-R12-GCP-10060-dev-tfvars-protected.patch",
    ];
    let chain_paths: Vec<String> = chain
        .iter()
        .map(|n| format!("docs/blueprint/lanes/{n}"))
        .collect();
    // The release sequence in its own order, the chain's members at their places
    // in it (the broker's bake has a later patch, B133's, that edits it), with the
    // ledger's two tfvars patches placed before the ledger's bake, which they
    // precede in the documented chain, and the probe patch last.
    let mut ordered: Vec<String> = Vec::new();
    let image_ledger = chain_paths[4].clone();
    for p in release_workflow_sequence() {
        if p == image_ledger {
            ordered.push(chain_paths[2].clone());
            ordered.push(chain_paths[3].clone());
        }
        ordered.push(p);
    }
    assert!(
        ordered.len() >= 12,
        "premise: the ground is the rest of the sequence"
    );
    for member in &chain_paths[..5] {
        assert!(
            ordered.contains(member),
            "{member} is not in the release order"
        );
    }
    ordered.push(chain_paths[5].clone());
    let ground = ordered;
    for with_node_enable in [false, true] {
        let mut paths: Vec<String> = Vec::new();
        if with_node_enable {
            paths.push(NODE_ENABLE.to_string());
            paths.push(EXEC_5075.to_string());
        }
        paths.extend(ground.iter().cloned());
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        let applied = Scratch::applying(&refs);
        let tfvars = applied.read("infrastructure/environments/dev/terraform.tfvars");
        for needle in [
            "event_fabric_broker = {",
            "ledgerd = {",
            "\nconnectivity_probes_enabled = true\n",
        ] {
            assert!(
                tfvars.contains(needle),
                "with_node_enable={with_node_enable}: after the chain dev's tfvars lacks `{needle}`"
            );
        }
    }
}

/// R12-GCP-10060 (decision 33.483). `scripts/release-step/write-boot-image.sh`
/// writes a bake's printed self-link into the one `boot_image` line of the named
/// block, on the tfvars the chain really leaves, and nothing else: each of the
/// broker, the ledger and the node changes only its own line; an image family, a
/// bad block name and a block with no boot_image are refused and leave the file
/// byte for byte.
///
/// Mutation: let the script rewrite every boot_image in the file; accept a family
/// path.
#[test]
fn the_release_step_writes_a_baked_image_into_one_boot_image_line_and_refuses_a_family() {
    if skipped_on_a_landed_release(
        "the_release_step_writes_a_baked_image_into_one_boot_image_line_and_refuses_a_family",
    ) {
        return;
    }
    let mut paths: Vec<String> = vec![NODE_ENABLE.to_string(), EXEC_5075.to_string()];
    paths.extend(release_workflow_sequence());
    paths.push(
        "docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch".to_string(),
    );
    paths
        .push("docs/blueprint/lanes/wave1204-B28-ledgerd-deploy-image-protected.patch".to_string());
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let applied = Scratch::applying(&refs);
    let original = applied.read("infrastructure/environments/dev/terraform.tfvars");
    let lines_with = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|l| l.trim_start().starts_with("boot_image"))
            .map(str::to_string)
            .collect()
    };
    assert!(
        lines_with(&original).len() >= 3,
        "premise: the broker, the ledger and the node each carry a boot_image line"
    );
    let dir = std::env::temp_dir().join(format!("qip-boot-image-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("terraform.tfvars");
    let script = repository_root().join("scripts/release-step/write-boot-image.sh");
    let run = |block: &str, link: &str| {
        let out = std::process::Command::new("bash")
            .arg(&script)
            .arg(block)
            .arg(link)
            .arg(&file)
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
    let image = "projects/algorik-qip-dev/global/images/qip-thing-0123456789ab-r7";
    for (block, marker) in [
        ("event_fabric_broker", "qip-fabricd"),
        ("ledgerd", "qip-ledgerd"),
        ("execution_nodes.newyork-1", "qip-execution-node"),
    ] {
        std::fs::write(&file, &original).unwrap();
        let (code, text) = run(block, image);
        assert_eq!(code, Some(0), "{block}: {text}");
        let after = std::fs::read_to_string(&file).unwrap();
        let changed: Vec<(&str, &str)> = original
            .lines()
            .zip(after.lines())
            .filter(|(a, b)| a != b)
            .collect();
        assert_eq!(
            original.lines().count(),
            after.lines().count(),
            "{block}: line count moved"
        );
        assert_eq!(
            changed.len(),
            1,
            "{block}: more than one line changed: {changed:?}"
        );
        assert!(
            changed[0].1.contains(&format!("\"{image}\""))
                && changed[0].1.trim_start().starts_with("boot_image"),
            "{block}: {changed:?}"
        );
        assert!(
            changed[0].0.contains(marker)
                || changed[0].0.contains("null")
                || changed[0].0.contains("OWNER-FILLS"),
            "{block}: replaced a line that was not that block's boot_image: {changed:?}"
        );
    }
    // Refusals leave the file untouched.
    std::fs::write(&file, &original).unwrap();
    for (block, link, reason) in [
        (
            "ledgerd",
            "projects/p/global/images/family/qip-ledgerd",
            "family",
        ),
        ("ledgerd", "projects/p/global/images/QIP", "shape"),
        ("ledgerd", "https://example.com/image", "shape"),
        ("shadow_box", image, "block"),
        (
            "execution_nodes.nowhere-9",
            image,
            "block with no boot_image",
        ),
    ] {
        let (code, text) = run(block, link);
        assert_eq!(code, Some(1), "{reason}: {text}");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            original,
            "{reason}: the file changed"
        );
    }
    // Reader r106: a block holding two boot_image lines is refused whole, and a
    // commented-out line is not one. The file is a synthetic one, so the case
    // does not depend on what the chain leaves in dev's tfvars.
    let two = "ledgerd = {\n  zone       = \"us-east4-a\"\n  boot_image = null\n  boot_image = null\n}\n\nevent_fabric_broker = {\n  # boot_image = \"projects/p/global/images/old\"\n  boot_image = null\n}\n";
    std::fs::write(&file, two).unwrap();
    let (code, text) = run("ledgerd", image);
    assert_eq!(code, Some(1), "two boot_image lines in one block: {text}");
    assert!(text.contains("exactly one boot_image line"), "{text}");
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        two,
        "a block with two boot_image lines was partly rewritten"
    );
    let (code, text) = run("event_fabric_broker", image);
    assert_eq!(code, Some(0), "a comment is not a boot_image line: {text}");
    let after = std::fs::read_to_string(&file).unwrap();
    assert!(
        after.contains("# boot_image = \"projects/p/global/images/old\"")
            && after.contains(&format!("boot_image = \"{image}\"")),
        "the comment was rewritten or the line was not: {after}"
    );
    assert_eq!(
        after.matches("boot_image = null").count(),
        2,
        "the other block's lines moved: {after}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

const DAEMON_SERVICE_LISTENER: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-1027-fabricd-service-listener-apps.patch";
const BROKER_SERVICE_ROUTE: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-1027-broker-service-route-template.patch";

const DESK_OPERATIONS_STREAM: &str =
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch";
const PROBE_STREAM_FLAG: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-8092-probe-stream-flag-protected.patch";

const NODE_PROBE_ARCHIVE: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-8092-node-probe-archive-apps.patch";

const DAEMON_PARTITION_BOUNDARY: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-9182-daemon-partition-boundary.patch";

/// R12-FABRIC-9182 (decision 33.511, reader r111). Each daemon's config test
/// parses the partition ceiling and one, and requires them admitted, so a `>=`
/// written for the `>` that refuses a count past the ceiling fails. The patch
/// touches only the two daemons' config.rs, and applies on the current tree
/// both without and with the fabricd service-listener patch, which edits the
/// same file.
///
/// Mutation: drop 1024 from one daemon's admitted list; add a hunk outside the
/// two config files.
#[test]
fn the_daemon_partition_boundary_patch_applies_and_admits_both_edges() {
    if skipped_on_a_landed_release(
        "the_daemon_partition_boundary_patch_applies_and_admits_both_edges",
    ) {
        return;
    }
    let text = qip_acceptance::read(DAEMON_PARTITION_BOUNDARY);
    let touched: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("diff --git a/"))
        .map(|l| l.split(' ').next().unwrap_or(l))
        .collect();
    assert_eq!(
        touched,
        [
            "backend/crates/apps/qip-fabricd/src/config.rs",
            "backend/crates/apps/qip-ledgerd/src/config.rs"
        ],
        "the patch touches something other than the two daemons' config files"
    );
    // The same edge twice, once per daemon: the ceiling and one are admitted.
    assert_eq!(
        text.matches("for good in [\"1\", \"1024\"] {").count(),
        2,
        "each daemon's test does not parse both edges"
    );
    for order in [
        vec![DAEMON_PARTITION_BOUNDARY],
        vec![DAEMON_PARTITION_BOUNDARY, DAEMON_SERVICE_LISTENER],
        vec![DAEMON_SERVICE_LISTENER, DAEMON_PARTITION_BOUNDARY],
    ] {
        let release = Scratch::applying(&order);
        for daemon in ["qip-fabricd", "qip-ledgerd"] {
            let config = release.read(&format!("backend/crates/apps/{daemon}/src/config.rs"));
            assert!(
                config.contains("for good in [\"1\", \"1024\"] {")
                    && config.contains("is in range"),
                "{daemon}: the edge parse is missing after {order:?}"
            );
        }
    }
}

/// R12-FABRIC-9182 (decisions 33.333, 33.511, reader r113): the release step
/// names the partition-boundary patch, with the decisions and the apply order, and
/// the test that the module's ceiling is the daemons' lives where the lane JSON
/// cites it.
///
/// Mutation: delete the patch's line from the release step; delete the cited test.
#[test]
fn the_release_step_names_the_daemon_partition_boundary_patch_with_its_decisions_and_order() {
    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let at = step
        .find("`wave1204-B130-R12-FABRIC-9182-daemon-partition-boundary.patch`")
        .expect("the release step does not name the daemon partition-boundary patch");
    let entry = &step[at..];
    let entry = &entry[..entry.find("\n\n").unwrap_or(entry.len())];
    for needle in [
        "33.333",
        "33.511",
        "either order",
        "wave1204-B130-R12-FABRIC-1027-fabricd-service-listener-apps.patch",
        "the_module_partition_ceiling_is_the_one_fabricd_and_ledgerd_enforce",
    ] {
        assert!(
            entry.contains(needle) || step[at.saturating_sub(700)..at].contains(needle),
            "the 9182 entry does not say {needle}"
        );
    }
    let ceiling =
        qip_acceptance::read("backend/crates/tests/qip-acceptance/tests/fabric_partitions.rs");
    assert!(
        ceiling.contains(
            "#[test]\nfn the_module_partition_ceiling_is_the_one_fabricd_and_ledgerd_enforce()"
        ),
        "the test the release step cites does not exist as a #[test] fn"
    );
}

/// R12-FABRIC-8092 (ADR 0764, reader r113): the node apps patch holds the named
/// behaviour tests, each a `#[test]` on the line above its fn, the REFUSED arm among
/// them, and each carries a recorded mutation. Read from the scratch-applied file,
/// not from a substring of the patch.
///
/// Mutation: delete the REFUSED arm's test from the patch; remove the `#[test]` above
/// one; remove a recorded mutation note.
#[test]
fn the_node_probe_patch_holds_its_named_behaviour_tests_including_the_refused_arm() {
    if skipped_on_a_landed_release(
        "the_node_probe_patch_holds_its_named_behaviour_tests_including_the_refused_arm",
    ) {
        return;
    }
    let release = Scratch::applying(&[NODE_PROBE_ARCHIVE]);
    let tests = release.read("backend/crates/apps/qip-edge-node/tests/probe_archive.rs");
    for name in [
        "a_retry_kept_once_and_an_archive_that_catches_up_is_proven",
        "a_broker_that_appends_the_retry_again_is_refused_not_proven",
        "an_archive_that_never_covers_the_record_is_unmeasured_at_the_bound_and_never_a_hang",
        "a_refused_producer_init_is_an_error_naming_the_two_causes",
        "the_batch_is_one_marked_record_stamped_for_the_probe_producer",
    ] {
        assert!(
            tests.contains(&format!("#[test]\nfn {name}()")),
            "{name} is not a #[test] fn in the patched node tests"
        );
    }
    // The REFUSED arm: the test builds a broker that appends the retry again and
    // requires the verdict `Refused`, so a probe that called it proven would fail.
    let refused = &tests[tests
        .find("fn a_broker_that_appends_the_retry_again_is_refused_not_proven()")
        .unwrap()..];
    let refused = &refused[..refused.find("\n}\n").unwrap()];
    assert!(
        refused.contains("Resend::Append") && refused.contains("Verdict::Refused"),
        "the REFUSED arm's test does not drive a double append and require Refused"
    );
    // Four recorded mutations, one above each behaviour test, run and restored.
    assert!(
        tests
            .matches("/// Mutation, run and restored byte for byte")
            .count()
            >= 3
            && tests.contains("/// The REFUSED arm. Mutation, run and restored byte for byte"),
        "a behaviour test carries no recorded mutation"
    );
}

/// R12-FABRIC-8092 (ADR 0764), the node's half. The `probe-archive` subcommand is
/// an apps patch (decision 33.333): it touches only `qip-edge-node`, adds no
/// dependency and no `impl FabricTransport` (a guard holds the list to
/// `HttpTransport`), applies with and without the node's metrics-push apps
/// patch, which edits the same `main.rs`, sends exactly one record twice, and
/// reads the archive to a stated bound.
///
/// Mutation: add a hunk outside qip-edge-node; add a second transport
/// implementation; remove the archive bound; touch Cargo.toml.
#[test]
fn the_node_probe_patch_touches_only_the_node_and_composes_with_the_metrics_push() {
    if skipped_on_a_landed_release(
        "the_node_probe_patch_touches_only_the_node_and_composes_with_the_metrics_push",
    ) {
        return;
    }
    let text = qip_acceptance::read(NODE_PROBE_ARCHIVE);
    let touched: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("diff --git a/"))
        .map(|l| l.split(' ').next().unwrap_or(l))
        .collect();
    assert!(
        touched
            .iter()
            .any(|f| f.ends_with("qip-edge-node/src/probe.rs")),
        "premise: the patch's files were not read: {touched:?}"
    );
    for file in &touched {
        assert!(
            file.starts_with("backend/crates/apps/qip-edge-node/")
                && !file.ends_with("Cargo.toml")
                && !file.contains("qip-acceptance"),
            "the patch reaches {file}, outside the node's sources and tests or into a manifest"
        );
    }
    // In the node's sources, not its tests: the guard that holds the list to
    // `HttpTransport` reads `src/` only, and the test's scripted broker is one.
    for file_diff in text.split("diff --git a/").skip(1) {
        let path = file_diff.lines().next().unwrap_or_default();
        if path.contains("/src/") {
            assert!(
                !file_diff
                    .lines()
                    .any(|l| l.starts_with('+') && l.contains("FabricTransport for ")),
                "{path} adds an implementation of FabricTransport, which a guard holds to HttpTransport"
            );
        }
    }
    // Composes with the metrics push either way round: both edit main.rs.
    let metrics =
        "docs/blueprint/lanes/wave1204-B130-R12-GCP-8036-node-openobserve-drain-apps.patch";
    for order in [[metrics, NODE_PROBE_ARCHIVE], [NODE_PROBE_ARCHIVE, metrics]] {
        let release = Scratch::applying(&order);
        let main = release.read("backend/crates/apps/qip-edge-node/src/main.rs");
        assert!(
            main.contains("Some(\"probe-archive\") => probe_archive_command()")
                && main.contains("metrics_push"),
            "{order:?}: the probe subcommand or the metrics push is missing after both patches"
        );
    }
    let probe = Scratch::applying(&[NODE_PROBE_ARCHIVE])
        .read("backend/crates/apps/qip-edge-node/src/probe.rs");
    assert!(
        probe.contains("pub const ARCHIVE_BOUND: Duration = Duration::from_secs(20);")
            && probe.matches("transport.call(request").count() == 2,
        "the probe's wait is unbounded, or it does not send the one request exactly twice"
    );
}

/// R12-FABRIC-8092 (ADR 0764, decisions 33.494 and 33.499). The probe-stream
/// flag applies after the desk-operations patch whose merge it layers on, leaves
/// `variables.tf` with both variables closed and both defaulting to false, takes
/// each fragment only under its own flag, and no tfvars sets either. The
/// desk-operations patch itself is held to a `variables.tf` it leaves
/// well-formed: its hunk header once counted one line too few, so the applied
/// file ended inside the variable, and every later patch on it failed.
///
/// Mutation: let the flag default to true; set it in dev's tfvars; list the
/// probe patch before the desk-operations patch in the release step; cut a line
/// from the desk-operations patch's variables hunk.
#[test]
fn the_probe_stream_flag_follows_the_desk_operations_merge_and_leaves_variables_well_formed() {
    if skipped_on_a_landed_release(
        "the_probe_stream_flag_follows_the_desk_operations_merge_and_leaves_variables_well_formed",
    ) {
        return;
    }
    let release = Scratch::applying(&[DESK_OPERATIONS_STREAM, PROBE_STREAM_FLAG]);
    let variables = release.read("infrastructure/terraform/variables.tf");
    for name in ["desk_operations_stream", "probe_stream"] {
        let at = variables
            .find(&format!("variable \"{name}\" {{"))
            .unwrap_or_else(|| panic!("variables.tf declares no {name}"));
        let block = &variables[at..];
        let block = &block[..block.find("\n}\n").unwrap_or_else(|| {
            panic!("the {name} variable is not closed: the patch left the file ending inside it")
        })];
        assert!(
            block.contains("default     = false") && block.contains("type        = bool"),
            "{name} is not a bool defaulting to false"
        );
    }
    assert!(
        variables.trim_end().ends_with('}'),
        "variables.tf ends inside a block"
    );
    let fabric = release.read("infrastructure/terraform/fabric.tf");
    for needle in [
        "var.desk_operations_stream ? [local.desk_operations_fragment.stream] : []",
        "var.probe_stream ? [local.probe_fragment.stream] : []",
        "var.desk_operations_stream || var.probe_stream",
    ] {
        assert!(
            fabric.contains(needle),
            "fabric.tf does not take each fragment under its own flag: missing {needle}"
        );
    }
    for tfvars in ["dev", "test", "stage", "prod"] {
        let text = release.read(&format!(
            "infrastructure/environments/{tfvars}/terraform.tfvars"
        ));
        assert!(
            !text.contains("probe_stream") && !text.contains("desk_operations_stream"),
            "{tfvars}'s tfvars sets a stream flag, which no environment does"
        );
    }
    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let desk = step
        .find("wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch")
        .expect("the release step names the desk-operations patch");
    let probe = step
        .find("wave1204-B130-R12-FABRIC-8092-probe-stream-flag-protected.patch")
        .expect("the release step names the probe flag patch");
    assert!(
        desk < probe,
        "the probe flag patch is listed before the desk-operations patch"
    );
}

/// R12-FABRIC-1027 (decision 33.492), the broker's template half. It applies
/// after the daemon's listener patch and not before: the template writes
/// QIP_EVENT_FABRIC_LISTEN_SERVICE, which the daemon patch makes the daemon read,
/// and an infrastructure guard refuses a written name nothing reads. The route
/// gets a table and priority of its own, in range, that are not the Reflex
/// route's, and the release step lists the daemon patch first.
///
/// Mutation: write the Reflex table (338) on the service route; list the template
/// patch before the daemon patch in the release step; name another variable.
#[test]
fn the_broker_service_route_template_follows_the_daemon_listener_and_has_a_table_of_its_own() {
    if skipped_on_a_landed_release(
        "the_broker_service_route_template_follows_the_daemon_listener_and_has_a_table_of_its_own",
    ) {
        return;
    }
    let both = Scratch::applying(&[DAEMON_SERVICE_LISTENER, BROKER_SERVICE_ROUTE]);
    let template =
        both.read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    let config = both.read("backend/crates/apps/qip-fabricd/src/config.rs");
    assert!(
        template.contains("\nQIP_EVENT_FABRIC_LISTEN_SERVICE=$service_ip:${broker_port}\n")
            && config
                .contains("pub const LISTEN_SERVICE: &str = \"QIP_EVENT_FABRIC_LISTEN_SERVICE\";"),
        "the template writes a variable the patched daemon does not read, or the reverse"
    );
    // A table and priority of its own: 492, in 1-32765, never 338.
    let rule = template
        .lines()
        .find(|l| l.starts_with("ip -4 rule add from \"$service_ip/32\" table "))
        .expect("the service route's one rule");
    let numbers: Vec<u32> = rule
        .split_whitespace()
        .filter_map(|w| w.parse().ok())
        .collect();
    assert_eq!(
        numbers.len(),
        2,
        "table and priority are two plain numbers: {rule}"
    );
    assert!(
        numbers[0] != 338 && numbers[1] != 338 && (1..=32765).contains(&numbers[1]),
        "the service route shares the Reflex route's table or priority, or leaves 1-32765: {rule}"
    );
    // The template alone, without the daemon, is the shape the guard refuses:
    // it names a variable the committed daemon does not read.
    let committed = qip_acceptance::read("backend/crates/apps/qip-fabricd/src/config.rs");
    assert!(
        !committed.contains("QIP_EVENT_FABRIC_LISTEN_SERVICE"),
        "the daemon already reads the variable, so the template no longer has to wait for its patch"
    );
    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let daemon_at = step
        .find("wave1204-B130-R12-FABRIC-1027-fabricd-service-listener-apps.patch")
        .expect("the release step names the daemon patch");
    let template_at = step
        .find("wave1204-B130-R12-FABRIC-1027-broker-service-route-template.patch")
        .expect("the release step names the template patch");
    assert!(
        daemon_at < template_at,
        "the release step lists the template patch before the daemon patch"
    );
}

/// R12-FABRIC-1027 (decision 33.492). The service-interface patch applies on the
/// chain the broker's Reflex interface sits at the end of, adds the root field and
/// dev's value, and the range it names, 10.0.40.0/28, is named by no other file in
/// the tree and no other patch: an address plan nobody else uses is the whole claim.
///
/// Mutation: name 10.0.36.0/28 (the GKE control plane's range); name a /24.
#[test]
fn the_service_interface_patch_names_one_range_nothing_else_uses() {
    if skipped_on_a_landed_release("the_service_interface_patch_names_one_range_nothing_else_uses")
    {
        return;
    }
    let patch =
        "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-1027-service-interface-protected.patch";
    let mut paths: Vec<String> = vec![NODE_ENABLE.to_string(), EXEC_5075.to_string()];
    paths.extend(release_workflow_sequence());
    paths.push(FABRIC_TOKEN.to_string());
    paths.push(BROKER_REFLEX.to_string());
    paths.push(patch.to_string());
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let applied = Scratch::applying(&refs);
    let variables = applied.read("infrastructure/terraform/variables.tf");
    assert!(
        variables
            .contains("service_access = optional(object({\n      subnet_cidr = string\n    }))"),
        "the root variable carries no service_access field"
    );
    let tfvars = applied.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(
        tfvars.contains("service_access = {\n    subnet_cidr = \"10.0.40.0/28\"\n  }"),
        "dev names no service_access range"
    );
    // The range is wholly the patch's own: no committed file and no other held
    // patch names an address in 10.0.40.
    let mut users: Vec<String> = Vec::new();
    for dir in [
        "infrastructure",
        "docs/blueprint/lanes",
        "backend/crates/tests",
    ] {
        for ext in ["tf", "tfvars", "tftpl", "yaml", "patch", "rs"] {
            for file in qip_acceptance::files_with_extension(dir, ext) {
                let text = std::fs::read_to_string(&file).unwrap_or_default();
                if text.contains("10.0.40.") {
                    users.push(file.display().to_string());
                }
            }
        }
    }
    users.retain(|f| {
        !f.ends_with("wave1204-B130-R12-FABRIC-1027-service-interface-protected.patch")
            && !f.ends_with("tests/release_step_patches.rs")
            && !f.contains("event-fabric-broker/tests/service-access.tftest.hcl")
    });
    assert!(
        users.is_empty(),
        "10.0.40.0/28 is named elsewhere, so it is not a range nothing else uses: {users:?}"
    );
}

const NCC_MACHINERY: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-GCP-8053-ncc-hubs-spokes-protected.patch";
const NCC_STAR: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-GCP-8056-ncc-star-spokes-tfvars-protected.patch";
const NCC_LATENCY: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-GCP-8057-ncc-latency-spokes-tfvars-protected.patch";

/// The entries of one top-level block of dev's tfvars after the patches are
/// applied: the lines between `name = {` and its closing brace, comments and
/// blanks dropped.
fn tfvars_block_entries(tfvars: &str, name: &str) -> Vec<String> {
    let Some(at) = tfvars.find(&format!("\n{name} = {{")) else {
        return Vec::new();
    };
    let rest = &tfvars[at + 1..];
    rest[..rest.find("\n}\n").expect("closed")]
        .lines()
        .skip(1)
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(str::to_string)
        .collect()
}

/// R12-GCP-8056, 8058 (decisions 33.478, 33.482, 33.500). The STAR patch is
/// releasable alone: after the machinery it names three star spokes, no latency
/// spoke and no second-region subnet, every one filtered no wider than a /16 or
/// an exclusion, with exactly one centre; and it costs $219, inside the $386
/// ceiling the release step states.
///
/// Mutation: drop a star filter in the patch; name a fourth spoke; widen an
/// include to a /8; add a latency spoke to the star patch.
#[test]
fn the_ncc_star_patch_is_releasable_alone_with_three_filtered_spokes() {
    if skipped_on_a_landed_release(
        "the_ncc_star_patch_is_releasable_alone_with_three_filtered_spokes",
    ) {
        return;
    }
    let release = Scratch::applying(&[NCC_MACHINERY, NCC_STAR]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let star = tfvars_block_entries(&tfvars, "ncc_star_spokes");
    assert_eq!(star.len(), 3, "star spokes: {star:?}");
    assert!(
        tfvars_block_entries(&tfvars, "ncc_latency_spokes").is_empty()
            && !tfvars.contains("ncc_region_fabric_subnets"),
        "the star patch names a latency spoke or a second region, which it cannot stand on"
    );
    for line in &star {
        assert!(
            line.contains("include_export = [") || line.contains("exclude_export = ["),
            "a star spoke carries no filter: {line}"
        );
        for prefix in line
            .split('"')
            .filter(|t| t.contains('/') && t.starts_with(char::is_numeric))
        {
            let width: u32 = prefix
                .split('/')
                .nth(1)
                .and_then(|w| w.parse().ok())
                .unwrap();
            if line.contains("include_export") {
                assert!(width >= 16, "a star include wider than a /16: {line}");
            }
        }
    }
    assert_eq!(
        star.iter()
            .filter(|l| l.contains("group = \"center\""))
            .count(),
        1,
        "the star has not exactly one centre"
    );
    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    assert!(
        step.contains("$386") && step.contains("three star spokes alone are $219"),
        "the release step does not state the star's cost against the $386 ceiling"
    );
    assert!(
        step.contains("scripts/post-deploy/ncc-hubs.sh") && step.contains("REQUIRE_NCC=1"),
        "the release step omits the reader or its strict mode"
    );
}

/// R12-GCP-8056 (decision 33.500, reader r112): the star spokes patch applies
/// after the broker's dev patch, which inserts the `event_fabric_broker` block
/// into the same dev tfvars the star patch edits, in the order the release step
/// lists them (the workflow sequence, then the NCC machinery, then the star). It
/// is anchored on the three `permitted_paths`/`external_egress`/`public_ingress`
/// lines both states of the file share, and the three star spokes are in the
/// applied tfvars.
///
/// Mutation: anchor the hunk on the broker block's own closing lines (the chain
/// stops applying); delete a star spoke from the patch (the entry count fails).
#[test]
fn the_ncc_star_patch_applies_after_the_broker_dev_patch_in_the_release_order() {
    if skipped_on_a_landed_release(
        "the_ncc_star_patch_applies_after_the_broker_dev_patch_in_the_release_order",
    ) {
        return;
    }
    let mut paths: Vec<String> = vec![NODE_ENABLE.to_string(), EXEC_5075.to_string()];
    paths.extend(release_workflow_sequence());
    assert!(
        paths.iter().any(|p| p == FABRIC_BROKER),
        "premise: the release sequence holds the broker's dev patch"
    );
    paths.push(NCC_MACHINERY.to_string());
    paths.push(NCC_STAR.to_string());
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let release = Scratch::applying(&refs);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(
        tfvars.contains("\nevent_fabric_broker = {"),
        "premise: the broker's block is in the applied tfvars"
    );
    let star = tfvars_block_entries(&tfvars, "ncc_star_spokes");
    assert_eq!(star.len(), 3, "the three star spokes: {star:?}");
    let patch = qip_acceptance::read(NCC_STAR);
    assert!(
        patch.contains("\n public_ingress  = {}\n"),
        "the star patch is not anchored on the lines both states share"
    );
}

/// R12-GCP-8057 (decisions 33.488, 33.500). The LATENCY patch applies only after
/// the star patch, names two spokes but not the second region's control-fabric subnet
/// (which the second-region fabric patch declares), and exports no prefix inside 10.0.36.0/28, the GKE control plane's
/// range on a different VPC. The release step lists the held second-region
/// fabric patch before it, and the broker's dev patch, which creates the
/// control-fabric zone, before both.
///
/// Mutation: export 10.0.36.0/28 from either spoke; drop the region's declared
/// subnet; reorder the release step so the latency patch precedes the star.
#[test]
fn the_ncc_latency_patch_follows_the_star_declares_its_region_and_never_exports_the_control_plane_range()
 {
    if skipped_on_a_landed_release(
        "the_ncc_latency_patch_follows_the_star_declares_its_region_and_never_exports_the_control_plane_range",
    ) {
        return;
    }
    let release = Scratch::applying(&[NCC_MACHINERY, NCC_STAR, NCC_LATENCY]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let latency = tfvars_block_entries(&tfvars, "ncc_latency_spokes");
    assert_eq!(latency.len(), 2, "latency spokes: {latency:?}");
    // The region's subnet is declared by the second-region fabric patch and by
    // nothing here: applied without it the root refuses the plan, which is the
    // point (decision 33.500).
    assert!(
        !tfvars.contains("ncc_region_fabric_subnets ="),
        "the latency patch declares the second region's subnet itself, so nothing forces the network to exist first"
    );
    // Decision 33.488: no spoke of either patch exports the GKE master range or
    // anything inside it. A /24 that contains it is the fabric subnet itself and
    // is fine: the endpoint is on another VPC and the fabric network advertises
    // nothing of it.
    let master = [10u8, 0, 36, 0];
    for line in latency
        .iter()
        .chain(tfvars_block_entries(&tfvars, "ncc_star_spokes").iter())
    {
        for prefix in line
            .split('"')
            .filter(|t| t.contains('/') && t.starts_with(char::is_numeric))
        {
            let (address, width) = prefix.split_once('/').unwrap();
            let octets: Vec<u8> = address.split('.').map(|o| o.parse().unwrap()).collect();
            let width: u32 = width.parse().unwrap();
            let inside_master = width >= 28 && octets == master;
            assert!(
                !inside_master,
                "a spoke exports {prefix}, inside the GKE control plane's range 10.0.36.0/28: {line}"
            );
        }
    }
    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let start = step.find("5. **R12-GCP-8053").expect("item 5");
    let item = &step[start..];
    let item = &item[..item.find("\n## ").unwrap_or(item.len())];
    let at = |needle: &str| {
        item.find(needle)
            .unwrap_or_else(|| panic!("item 5 does not name {needle}"))
    };
    let broker = at("wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch");
    let machinery = at("wave1204-B130-R12-GCP-8053-ncc-hubs-spokes-protected.patch");
    let star_at = at("wave1204-B130-R12-GCP-8056-ncc-star-spokes-tfvars-protected.patch");
    let region = at("second-region fabric patch");
    let latency_at = at("wave1204-B130-R12-GCP-8057-ncc-latency-spokes-tfvars-protected.patch");
    assert!(
        broker < machinery && machinery < star_at && star_at < region && region < latency_at,
        "item 5 does not list the broker's dev patch, the machinery, the star, the second-region fabric patch, then the latency patch, in that order"
    );
}

/// R12-FABRIC-10016 (decision 33.125, ADR 0613). The patch that writes the four
/// SRV settings applies after the node-enable patch and beside the collector-URL
/// patch, writes all four behind one condition with the decided figures, ends the
/// four `read but not set` entries in the guard in the same change, and flips the
/// ADR.
///
/// Mutation: change the timeout in the patch; leave one guard entry in place;
/// write one setting outside the condition.
#[test]
fn the_srv_discovery_patch_writes_all_four_settings_together_and_ends_the_guard_entries() {
    if skipped_on_a_landed_release(
        "the_srv_discovery_patch_writes_all_four_settings_together_and_ends_the_guard_entries",
    ) {
        return;
    }
    let patch = "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-10016-srv-discovery-guard.patch";
    let collector =
        "docs/blueprint/lanes/wave1204-B130-R12-GCP-8036-node-collector-url-guard.patch";
    let release = Scratch::applying(&[NODE_ENABLE, EXEC_5075, collector, patch]);
    let template =
        release.read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    let at = template
        .find("QIP_FABRIC_SRV_RESOLVER=")
        .expect("the patch does not write the resolver");
    let block_start = template[..at]
        .rfind("%{ if ")
        .expect("a condition above the settings");
    let block_end = at
        + template[at..]
            .find("%{ endif ~}")
            .expect("the condition closes");
    let block = &template[block_start..block_end];
    assert!(
        block.starts_with("%{ if fabric_srv_zone != \"\" ~}"),
        "the four settings are not behind the zone condition: {block}"
    );
    for line in [
        "QIP_FABRIC_SRV_RESOLVER=169.254.169.254:53",
        "QIP_FABRIC_SRV_ZONE=${fabric_srv_zone}",
        "QIP_FABRIC_SRV_TIMEOUT_MS=1000",
        "QIP_FABRIC_SRV_ATTEMPTS=3",
    ] {
        assert_eq!(
            block.lines().filter(|l| *l == line).count(),
            1,
            "{line} is not written exactly once inside the one condition"
        );
    }
    // Decision 33.501: the resolver is an ip:port (the node's parser refuses a
    // bare address), the Fabric zone stays on the Fabric network alone, and the
    // node resolves in a second zone, visible on Reflex alone, whose records
    // are the broker's Reflex addresses. The patch also carries the apps test
    // that feeds the template's four values to the node's own parser.
    let fabric = release.read("infrastructure/terraform/fabric.tf");
    let zone_start = fabric
        .find("resource \"google_dns_managed_zone\" \"fabric\" {")
        .expect("the Fabric zone");
    let zone = &fabric[zone_start..zone_start + fabric[zone_start..].find("\n}\n").unwrap()];
    assert!(
        zone.contains("module.network.fabric_network_id") && !zone.contains("reflex_network_id"),
        "the Fabric zone is visible on the Reflex network, which would answer a node with an address it cannot route to"
    );
    assert!(
        fabric.contains("resource \"google_dns_managed_zone\" \"fabric_reflex\" {")
            && fabric
                .contains("rrdatas      = [for address in keys(local.fabric_reflex_addresses)"),
        "the node's own zone, answering with Reflex addresses, is missing"
    );
    // Scratch-applied and read from the applied file, with `#[test]` on the line
    // directly above the fn: a name that appears in a comment, or on a fn that is
    // not a test, would satisfy a substring check on the patch and run nothing.
    let discovery = release.read("backend/crates/apps/qip-edge-node/tests/fabric_discovery.rs");
    assert!(
        discovery.contains(
            "#[test]\nfn the_values_the_startup_template_writes_are_the_ones_the_node_accepts()"
        ),
        "the apps test that feeds the template's values to the node's parser is not a #[test] fn"
    );
    // The records the node resolves are asserted by owner name and target, and
    // the node's zone input is read back from the module, not from the root.
    let root_test = release.read("infrastructure/terraform/tests/fabric.tftest.hcl");
    for needle in [
        "google_dns_record_set.fabric_reflex_srv[0].type == \"SRV\"",
        "\"_qip-event-fabric._tcp.${local.fabric_srv_zone}.\"",
        "module.execution_node[\"newyork-1\"].fabric_srv_zone == var.event_fabric_broker.dns_domain",
    ] {
        assert!(
            root_test.contains(needle),
            "the root plan test does not assert {needle}"
        );
    }
    let module_test = release
        .read("infrastructure/terraform/modules/execution-node/tests/srv-discovery.tftest.hcl");
    assert!(
        module_test.contains("google_compute_instance_template.standby[0].metadata")
            && module_test.contains("QIP_FABRIC_SRV_RESOLVER=169.254.169.254:53"),
        "the module test does not cover the standby template, or lost the resolver's port"
    );
    let wiring = release.read("backend/crates/tests/qip-acceptance/tests/manifest_wiring.rs");
    assert!(
        !wiring.contains("\"QIP_FABRIC_SRV_"),
        "a QIP_FABRIC_SRV_* guard entry survives the patch that sets the name"
    );
    let adr = release.read(
        "docs/adr/0613-the-edge-node-bootstraps-the-fabric-endpoint-from-its-srv-record-with-the-configured-address-as-the-last-rung-and-no-resolver-figure-chosen-for-the-operator.md",
    );
    assert!(
        adr.contains("- **Status**: Accepted, 2026-12-19, under owner decision 33.125"),
        "ADR 0613 is not flipped to Accepted"
    );
}

/// R12-GCP-8036 (decision 33.481). Every variable the node's push reads has a
/// writer in the node's startup template once the collector patch is applied: the
/// drain's own variable list is read from its source, and each name that is not
/// documented as optional appears, in its plain or `_FILE` spelling, as a line the
/// template writes. A variable the push reads and nothing writes is a push that
/// silently stays off (the `read but not set` shape), and one added to the drain
/// later fails here by name.
///
/// Mutation: drop the audience line from the patch's template; add a variable to
/// the drain's list.
#[test]
fn every_variable_the_node_push_reads_has_a_writer_in_the_node_template() {
    if skipped_on_a_landed_release(
        "every_variable_the_node_push_reads_has_a_writer_in_the_node_template",
    ) {
        return;
    }
    let drain = qip_acceptance::read("backend/crates/services/qip-telemetry-drain/src/lib.rs");
    let mut read_by_the_push: Vec<String> = drain
        .lines()
        .filter(|l| {
            l.starts_with("pub const ") && l.contains("_VARIABLE: &str = \"QIP_OPENOBSERVE_")
        })
        .filter_map(|l| l.split('"').nth(1).map(str::to_string))
        .collect();
    read_by_the_push.sort();
    // Documented optional, with its default: the interval is 15 seconds when unset.
    let optional = ["QIP_OPENOBSERVE_INTERVAL_SECS"];
    assert!(
        drain.contains("DEFAULT_INTERVAL"),
        "premise: the optional interval has a default"
    );
    assert!(
        read_by_the_push.len() >= 5,
        "premise: the drain's variables were read: {read_by_the_push:?}"
    );
    let release = Scratch::applying(&[
        NODE_ENABLE,
        EXEC_5075,
        "docs/blueprint/lanes/wave1204-B130-R12-GCP-8036-node-collector-url-guard.patch",
    ]);
    let template =
        release.read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    for name in &read_by_the_push {
        if optional.contains(&name.as_str()) {
            continue;
        }
        let writes = |n: &str| template.lines().any(|l| l.starts_with(&format!("{n}=")));
        // A credential is read as a value or as a file; the template writes the file.
        assert!(
            writes(name) || writes(&format!("{name}_FILE")),
            "the node's push reads {name} and the node's startup template writes neither it nor {name}_FILE"
        );
    }
    // And the credential is never written as a value.
    assert!(
        !template
            .lines()
            .any(|l| l.starts_with("QIP_OPENOBSERVE_AUTHORIZATION=")),
        "the ingest credential's value is written into node.env"
    );
}

/// R12-GCP-8036 (decisions 33.456, 33.468). The patch that sets the node's
/// collector URL applies after the node-enable patch, writes the two lines only
/// behind `metrics_push != null`, amends the one guard in the one place, and
/// ships its own module test.
///
/// Mutation: make the template line unconditional in the patch; widen the
/// guard hunk to admit another file.
#[test]
fn the_node_collector_url_patch_applies_after_node_enable_and_admits_one_assignment() {
    if skipped_on_a_landed_release(
        "the_node_collector_url_patch_applies_after_node_enable_and_admits_one_assignment",
    ) {
        return;
    }
    let patch = "docs/blueprint/lanes/wave1204-B130-R12-GCP-8036-node-collector-url-guard.patch";
    let release = Scratch::applying(&[NODE_ENABLE, EXEC_5075, patch]);
    let template =
        release.read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    let at = template
        .find("QIP_OPENOBSERVE_URL=${metrics_push.endpoint}")
        .expect("the patch does not write the collector URL into the node's template");
    let before = &template[..at];
    let guard = before
        .lines()
        .rev()
        .find(|l| l.starts_with("%{ if "))
        .expect("a condition above the line");
    assert_eq!(guard.trim(), "%{ if metrics_push != null ~}");
    // Reader r106: the three variables the node's push reads are all rendered,
    // each once, inside that one condition and before it closes. The URL line
    // alone used to be asserted, so a patch that dropped the audience or the
    // credential file would still have passed and the node would have started
    // a push that could not authenticate.
    let block_end = template[at..]
        .find("%{ endif ~}")
        .map(|n| at + n)
        .expect("the guarded block closes");
    let block = &template[at..block_end];
    for variable in [
        "QIP_OPENOBSERVE_URL=",
        "QIP_OPENOBSERVE_AUDIENCE=",
        "QIP_OPENOBSERVE_AUTHORIZATION_FILE=",
    ] {
        assert_eq!(
            template.matches(variable).count(),
            1,
            "{variable} is not written exactly once by the patched node template"
        );
        assert!(
            block.contains(variable),
            "{variable} is written outside the metrics_push condition"
        );
    }
    let wiring = release.read("backend/crates/tests/qip-acceptance/tests/manifest_wiring.rs");
    assert!(
        wiring.contains("modules/execution-node/templates/startup.sh.tftpl")
            && wiring.contains("\"%{ if metrics_push != null ~}\""),
        "the guard amendment does not name the node template and the condition it holds"
    );
    // One admitted file: the patch's guard hunk names only the node template.
    let text = qip_acceptance::read(patch);
    assert_eq!(
        text.matches("ends_with(\"modules/execution-node/templates/startup.sh.tftpl\")")
            .count(),
        1,
        "the guard admits more than the node's own template"
    );
    assert!(
        text.contains("metrics-push.tftest.hcl"),
        "the patch does not carry the module's test"
    );
    // The release step lists it after the node-enable patch.
    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let entry = step
        .find("wave1204-B130-R12-GCP-8036-node-collector-url-guard.patch")
        .expect("the release step names the patch");
    assert!(
        step.find("node-enable-newyork-1-protected.patch")
            .is_some_and(|n| n < entry),
        "the release step lists the collector URL patch before the node-enable patch"
    );
}

/// Decision 33.492, the broker half of the service interface: the fabric
/// daemon serves the protocol on a third address. The patch is held under
/// decision 33.333 (nothing edits an apps source). It must touch only
/// `qip-fabricd`, change no guard and no dependency, and, applied, name the
/// one variable the broker's template will write and nothing wider than an
/// address.
///
/// Mutation: add a hunk to a qip-acceptance file; change the variable name
/// in the patch's config.rs; make the listener a wildcard parse.
#[test]
fn the_fabricd_service_listener_patch_touches_only_the_daemon_and_names_one_variable() {
    if skipped_on_a_landed_release(
        "the_fabricd_service_listener_patch_touches_only_the_daemon_and_names_one_variable",
    ) {
        return;
    }
    let patch =
        "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-1027-fabricd-service-listener-apps.patch";
    let text = qip_acceptance::read(patch);
    let touched: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("diff --git a/"))
        .map(|l| l.split(' ').next().unwrap_or(l))
        .collect();
    assert!(
        touched
            .iter()
            .any(|f| f.ends_with("qip-fabricd/src/config.rs")),
        "premise: the patch's files were not read: {touched:?}"
    );
    for file in &touched {
        assert!(
            file.starts_with("backend/crates/apps/qip-fabricd/"),
            "the patch reaches {file}, outside the daemon it is for"
        );
    }
    let release = Scratch::applying(&[patch]);
    let config = release.read("backend/crates/apps/qip-fabricd/src/config.rs");
    assert!(
        config.contains("pub const LISTEN_SERVICE: &str = \"QIP_EVENT_FABRIC_LISTEN_SERVICE\";"),
        "the patched daemon does not read QIP_EVENT_FABRIC_LISTEN_SERVICE"
    );
    assert!(
        config.contains("binds every interface"),
        "the patched daemon no longer refuses a wildcard address"
    );
}

/// R12-GCP-8036 (decisions 33.456 and 33.462). The node's own push to the one
/// collector is an apps patch (decision 33.333), and it reaches ONLY the
/// metrics-only entry point of the shared drain: a function that takes a
/// registry and no tracer, so no node file can drain a span. The patch changes
/// no guard (architecture.rs is not in it), adds no package, and names none of
/// the OBS-025 strings in any file it touches.
///
/// Mutation: make the node's module call the full drain (`spawn`, `export_once`
/// or `record`); name the collector in lower case in `main.rs`; add a second
/// lockfile line; touch architecture.rs.
#[test]
fn the_node_push_patch_reaches_only_the_metrics_only_entry_point_and_changes_no_guard() {
    if skipped_on_a_landed_release(
        "the_node_push_patch_reaches_only_the_metrics_only_entry_point_and_changes_no_guard",
    ) {
        return;
    }
    let patch = "docs/blueprint/lanes/wave1204-B130-R12-GCP-8036-node-openobserve-drain-apps.patch";
    let text = qip_acceptance::read(patch);
    // No guard is changed: no hunk of the patch is in a qip-acceptance file.
    let touched: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("diff --git a/"))
        .map(|l| l.split(' ').next().unwrap_or(l))
        .collect();
    assert!(
        touched
            .iter()
            .any(|f| f.ends_with("qip-edge-node/src/main.rs")),
        "premise: the patch's files were not read: {touched:?}"
    );
    assert!(
        !touched.iter().any(|f| f.contains("qip-acceptance")),
        "the patch edits a qip-acceptance file, which is a guard it was ruled not to touch: {touched:?}"
    );
    // No new package: the lockfile hunk is one added dependency edge.
    let lock_added: Vec<&str> = text
        .lines()
        .skip_while(|l| !l.starts_with("diff --git a/backend/Cargo.lock"))
        .take_while(|l| !l.starts_with("diff --git a/backend/crates"))
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .collect();
    assert_eq!(
        lock_added,
        vec!["+ \"qip-telemetry-drain\","],
        "the patch changes the lockfile by more than one dependency edge"
    );
    let release = Scratch::applying(&[patch]);
    let module = release.read("backend/crates/apps/qip-edge-node/src/metrics_push.rs");
    // The `pub use` from the drain crate is the node's whole reach into it.
    let start = module
        .find("pub use qip_telemetry_drain::{")
        .expect("the node's module re-exports from the drain");
    let reach = &module[start..start + module[start..].find("};").expect("closed")];
    let tokens: Vec<&str> = reach
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
        .collect();
    assert!(
        tokens.contains(&"spawn_metrics"),
        "the node does not reach the metrics-only entry point: {tokens:?}"
    );
    for forbidden in ["export_once", "record", "Telemetry", "export_metrics_once"] {
        assert!(
            !tokens.contains(&forbidden),
            "the node reaches `{forbidden}` of the drain, which is more than the metrics-only entry point"
        );
    }
    // `spawn` only ever as the alias of `spawn_metrics`, never the full drain's.
    for (at, token) in tokens.iter().enumerate() {
        if *token == "spawn" {
            assert!(
                at >= 2 && tokens[at - 1] == "as" && tokens[at - 2] == "spawn_metrics",
                "the node's `spawn` is not the alias of spawn_metrics: {tokens:?}"
            );
        }
    }
    // Only that one module names the drain crate in the node's source.
    for file in ["main.rs", "lib.rs"] {
        let body = release.read(&format!("backend/crates/apps/qip-edge-node/src/{file}"));
        assert!(
            !body.contains("qip_telemetry_drain"),
            "{file} names the drain crate itself instead of going through metrics_push"
        );
    }
    // None of the OBS-025 strings appears in any file the patch writes.
    for file in ["main.rs", "lib.rs", "metrics_push.rs"] {
        let body = release.read(&format!("backend/crates/apps/qip-edge-node/src/{file}"));
        for banned in [
            "tracer.export(",
            "tracer.start(",
            "Tracer::new(",
            "openobserve",
            "traces_url",
        ] {
            assert!(
                !body.contains(banned),
                "{file} holds `{banned}`, an OBS-025 string, so the architecture guard would need to move"
            );
        }
    }
    let main = release.read("backend/crates/apps/qip-edge-node/src/main.rs");
    assert!(
        main.contains("let _metrics_push = match"),
        "the patch does not hold the push's handle for the life of the run"
    );
}

/// R12-GCP-8053, 8056, 8057, 8058 (decision 33.174, ADR 0711). The hubs are held
/// in a patch because the placement guard refuses any Network Connectivity
/// resource in the tree; the patch must carry the guard's replacement with it
/// and leave the tree's own refusal standing in the meantime. It also supersedes
/// the parked patch, and the two declare the same files, so neither may apply
/// after the other.
#[test]
fn the_ncc_patch_lands_the_hubs_with_their_guard_and_supersedes_the_parked_patch() {
    if skipped_on_a_landed_release(
        "the_ncc_patch_lands_the_hubs_with_their_guard_and_supersedes_the_parked_patch",
    ) {
        return;
    }
    // In the tree today the hubs are absent and the guard refuses them.
    let guard = qip_acceptance::read("backend/crates/tests/qip-acceptance/tests/gcp_placement.rs");
    assert!(
        guard.contains(
            "fn no_network_connectivity_hub_or_vpc_peering_is_declared_before_the_second_region"
        ),
        "premise: the tree's one-region guard is still standing"
    );
    let patch = "docs/blueprint/lanes/wave1204-B130-R12-GCP-8053-ncc-hubs-spokes-protected.patch";
    let release = Scratch::applying(&[patch]);
    let guard = release.read("backend/crates/tests/qip-acceptance/tests/gcp_placement.rs");
    assert!(
        guard.contains("fn network_connectivity_is_declared_only_in_the_ncc_module_with_filters_and_off_by_default")
            && !guard.contains("fn no_network_connectivity_hub_or_vpc_peering_is_declared_before_the_second_region"),
        "the patch did not replace the one-region guard with the rule that holds the filters"
    );
    let variables = release.read("infrastructure/terraform/modules/ncc/variables.tf");
    assert!(
        variables.contains("length(s.include_export) + length(s.exclude_export) > 0"),
        "the star spokes' filter requirement (ADR 0711 decision 5) is not in the patched module"
    );
    let root = release.read("infrastructure/terraform/ncc.tf");
    assert_eq!(
        root.matches("default  = {}").count(),
        2,
        "the root's two spoke variables are not both empty by default"
    );
    let inventory = release.read("backend/crates/tests/qip-acceptance/tests/infrastructure.rs");
    assert!(
        inventory.contains("modules/ncc/main.tf: google_network_connectivity_spoke.latency")
            && inventory
                .contains("modules/ncc/main.tf: google_network_connectivity_spoke.services"),
        "the two global spokes are not named in the residency inventory with their reason"
    );
    // The parked patch writes the same files as new files, so it can no
    // longer apply once this one has.
    let parked = std::process::Command::new("git")
        .args([
            "apply",
            "--check",
            &format!(
                "{}/docs/blueprint/lanes/l6-ncc-hubs-parked.patch",
                repository_root().display()
            ),
        ])
        .current_dir(&release.dir)
        .output()
        .expect("git runs");
    assert!(
        !parked.status.success(),
        "the parked patch still applies after the regenerated one: they would write the module twice"
    );
}

/// R12-GCP-10060 (decisions 33.148 to 33.150). The probes are built in
/// `connectivity-probes.tf`, off by default; the dev switch is a one-line
/// tfvars patch because `environments/**` is protected. The patch must turn
/// exactly that one variable on in dev and name no other, and the variable it
/// sets must exist in the tree and default to false, or applying the patch
/// would either set an undeclared variable or turn probes on elsewhere.
#[test]
fn the_dev_probe_patch_sets_the_one_declared_variable_and_nothing_else() {
    if skipped_on_a_landed_release(
        "the_dev_probe_patch_sets_the_one_declared_variable_and_nothing_else",
    ) {
        return;
    }
    let declared = qip_acceptance::read("infrastructure/terraform/connectivity-probes.tf");
    let block = declared
        .split("variable \"connectivity_probes_enabled\" {")
        .nth(1)
        .expect("the variable is not declared in the tree");
    let block = block.split("\n}\n").next().unwrap_or(block);
    assert!(
        block.contains("default     = false"),
        "connectivity_probes_enabled does not default to false"
    );
    let patch = qip_acceptance::read(
        "docs/blueprint/lanes/wave1204-B130-R12-GCP-10060-dev-tfvars-protected.patch",
    );
    let added: Vec<&str> = patch
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .filter(|l| !l[1..].trim().is_empty() && !l[1..].trim_start().starts_with('#'))
        .collect();
    assert_eq!(
        added,
        vec!["+connectivity_probes_enabled = true"],
        "the dev patch adds something other than the one variable"
    );
    let release = Scratch::applying(&[
        "docs/blueprint/lanes/wave1204-B130-R12-GCP-10060-dev-tfvars-protected.patch",
    ]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(
        tfvars.contains("\nconnectivity_probes_enabled = true\n"),
        "the patch did not turn the probes on in dev"
    );
}

/// R12-FINOPS-9186 (decision 33.139). The reservations are built in
/// `modules/data` and `modules/services`; the root half is a patch because
/// root `variables.tf` is protected. The patch must declare the variable with
/// an empty default (so applying it plans nothing) and wire it to both modules;
/// a variable declared and not wired is a switch connected to nothing.
#[test]
fn the_bigquery_reservations_patch_declares_an_empty_variable_and_wires_both_modules() {
    if skipped_on_a_landed_release(
        "the_bigquery_reservations_patch_declares_an_empty_variable_and_wires_both_modules",
    ) {
        return;
    }
    let release = Scratch::applying(&[
        "docs/blueprint/lanes/wave1204-B130-R12-FINOPS-9186-bigquery-reservations-protected.patch",
    ]);
    let variables = release.read("infrastructure/terraform/variables.tf");
    let declared = variables
        .split("variable \"bigquery_reservations\" {")
        .nth(1)
        .expect("the patch did not declare bigquery_reservations");
    let declared = declared.split("\n}\n").next().unwrap_or(declared);
    assert!(
        declared.contains("default = {}"),
        "the variable's default is not empty, so applying the patch would plan reservations"
    );
    let main = release.read("infrastructure/terraform/main.tf");
    assert!(
        main.contains("bigquery_reservations = var.bigquery_reservations"),
        "the root does not pass the variable to modules/data"
    );
    assert!(
        main.contains("enable_bigquery_reservations   = length(var.bigquery_reservations) > 0"),
        "the root does not turn the reservation API on from the same variable"
    );
}

/// R12-SEC-9134 (decision 33.262). Discovery profiles two CMEK stores, and
/// the service agent holds no decrypt grant on either key, so a run would read
/// a clean lake. The grant is an IAM widening the row says needs its own
/// review, so it is held in a patch, not in the tree. This holds the patch to
/// its shape: decrypt-only, the DLP agent, two keys, gated on discovery, and
/// the key-class check admitting that one grant and no other.
#[test]
fn the_dlp_key_grant_patch_is_decrypt_only_for_the_discovery_agent_on_two_keys() {
    if skipped_on_a_landed_release(
        "the_dlp_key_grant_patch_is_decrypt_only_for_the_discovery_agent_on_two_keys",
    ) {
        return;
    }
    let release = Scratch::applying(&[
        "docs/blueprint/lanes/wave1204-B130-R12-SEC-9134-dlp-key-decrypt-grant.patch",
    ]);
    let security = release.read("infrastructure/terraform/security.tf");
    let grant = security
        .split("resource \"google_kms_crypto_key_iam_member\" \"dlp_discovery_decrypt\"")
        .nth(1)
        .expect("the patch did not add the discovery grant");
    let grant = grant.split("\n}\n").next().unwrap_or(grant);
    assert!(
        grant.contains("local.sdp_on ?"),
        "the grant is not gated on discovery"
    );
    assert!(
        grant.contains("roles/cloudkms.cryptoKeyDecrypter")
            && !grant.contains("EncrypterDecrypter"),
        "the grant is not decrypt-only"
    );
    assert!(
        grant.contains("@dlp-api.iam.gserviceaccount.com"),
        "the grant does not name the DLP service agent"
    );
    assert!(
        grant.contains("module.data.archive_key_id")
            && grant.contains("module.data.warehouse_key_id"),
        "the grant is not on the archive and warehouse keys"
    );
    let outputs = release.read("infrastructure/terraform/modules/data/outputs.tf");
    assert!(
        outputs.contains("output \"archive_key_id\"")
            && outputs.contains("output \"warehouse_key_id\""),
        "module.data does not name the two keys the grant reads"
    );
    let classes = release.read("backend/crates/tests/qip-acceptance/tests/infrastructure.rs");
    assert!(
        classes.contains("principal.ends_with(\"@dlp-api.iam.gserviceaccount.com"),
        "the key-class check was not taught the one admitted grant"
    );
}

/// R12-SEC-9132 (decision 33.301). The SDP patch (33.262) writes its block
/// straight after `enable_security_command_center`, so a dev hunk that
/// carried trailing context from the original file failed once that patch had
/// landed: the register orders the SDP patch first, and nothing in CI said the
/// findings patch no longer applied. The hunk now carries one line of leading
/// context and none after, and must apply on both sides of the SDP patch.
#[test]
fn the_scc_findings_patch_applies_after_the_sdp_patch_that_follows_its_setting() {
    if skipped_on_a_landed_release(
        "the_scc_findings_patch_applies_after_the_sdp_patch_that_follows_its_setting",
    ) {
        return;
    }
    let sdp = "docs/blueprint/lanes/wave1204-B80-R12-SEC-9134-sdp-protected.patch";
    let scc = format!("docs/blueprint/lanes/{SCC_FINDINGS}");
    let release = Scratch::applying(&[sdp, scc.as_str()]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(
        tfvars.contains("\nenable_security_command_center = true\n"),
        "the findings patch did not turn the detectors on in dev"
    );
    assert!(
        tfvars.contains("\nscc_finding_notifications = {\n"),
        "the findings patch's variable was lost after the SDP patch"
    );
    assert!(
        tfvars.contains("\nsensitive_data_protection = {}\n"),
        "premise: the SDP patch landed first, so the findings patch was applied after it"
    );
}

#[test]
fn the_scc_findings_topic_is_created_only_after_its_key_grant_and_under_that_key() {
    // A plan cannot see depends_on, so the ordering is held on the module's
    // text: the topic names its own key and waits on Pub/Sub's encrypter
    // grant, and the grant is on that key. Without the grant first, the
    // topic's create fails at apply with the agent unable to encrypt.
    let module: String = qip_acceptance::read("infrastructure/terraform/modules/scc/main.tf")
        .split_whitespace()
        .collect();
    let block = |kind: &str, name: &str| {
        let open = format!("resource\"{kind}\"\"{name}\"{{");
        let start = module
            .find(&open)
            .unwrap_or_else(|| panic!("premise: {kind}.{name} exists"));
        let rest = &module[start + open.len()..];
        rest[..rest.find("resource\"").unwrap_or(rest.len())].to_string()
    };
    let topic = block("google_pubsub_topic", "findings");
    assert!(
        topic.contains("kms_key_name=google_kms_crypto_key.findings[0].id"),
        "the findings topic is not encrypted under its own key"
    );
    assert!(
        topic.contains("depends_on=[google_kms_crypto_key_iam_member.findings_pubsub_agent]"),
        "the findings topic does not wait on Pub/Sub's encrypter grant"
    );
    let grant = block("google_kms_crypto_key_iam_member", "findings_pubsub_agent");
    assert!(
        grant.contains("crypto_key_id=google_kms_crypto_key.findings[0].id")
            && grant.contains("role=\"roles/cloudkms.cryptoKeyEncrypterDecrypter\""),
        "the encrypter grant is not on the findings key"
    );
}

/// R12-SEC-9128, decision 33.14's broker half. The patch applies after the
/// node patch and EXEC-5075, in the release step's order, and the release it
/// produces declares what the decision names: the `control-fabric` zone and
/// `event_fabric_broker` in dev's tfvars, `qip-fabricd` in deploy.yml's image
/// matrix, and the acceptance suite no longer excluding it. Its boot image
/// is a placeholder the module's own validation refuses, so the plan stops
/// until the owner writes the baked image's self-link.
///
/// Mutations: drop the `control-fabric` hunk from the patch (the zone
/// assertion fails); change a context line in its deploy.yml hunk (the patch
/// applies neither way after the other two and `Scratch::applying` fails).
#[test]
fn the_event_fabric_broker_patch_applies_after_the_node_and_declares_the_broker() {
    let release = Scratch::applying(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let lines: Vec<String> = tfvars.lines().map(code).collect();
    assert!(
        lines.iter().any(|line| line == "\"control-fabric\" = {"),
        "dev declares no control-fabric trust zone after the release"
    );
    assert!(
        lines.iter().any(|line| line == "event_fabric_broker = {"),
        "dev declares no event_fabric_broker after the release"
    );
    // The node's own placeholder is above it, so the broker's is found by
    // the image it names, not by being the first boot_image line.
    let boot_image = lines.iter().find(|line| {
        line.strip_prefix("boot_image = \"OWNER-FILLS-projects/")
            .is_some_and(|rest| rest.contains("qip-fabricd"))
    });
    assert!(
        boot_image.is_some(),
        "the broker's boot_image is not the owner-fills placeholder the module refuses"
    );
    let deploy = release.read(".github/workflows/deploy.yml");
    assert!(
        deploy.lines().any(|line| line.trim() == "- qip-fabricd"),
        "deploy.yml's image matrix does not build qip-fabricd after the release"
    );
    let suite = release.read("backend/crates/tests/qip-acceptance/tests/infrastructure.rs");
    assert!(
        suite.contains("fn broker_binary()"),
        "the infrastructure suite does not count the broker as a workload after the release"
    );
}

/// The release step's evidence runs name a listener a template opens. An
/// earlier version of the R12-SEC-9128 step ran the evidence script "against
/// the node from the broker"; dev's node opens no TLS listener (its peer
/// mesh is null), so that run had no address to connect to. Every
/// `--connect host:port` in the step must be the broker's
/// `$internal_ip:${broker_port}` as the released dev tfvars and the module's
/// default port render it, or the node's peer-mesh listener where dev's node
/// declares one, or (round 53, pass 2) the broker's Reflex listener where the
/// broker's template opens one (`brokers_reflex_listener`, at the end of this
/// file); and no line may run the evidence against the node while the node
/// opens nothing.
///
/// Mutations: restore "and again against the node from the broker" (the
/// prose check fails); name port 9201 in the `--connect` (the listener check
/// fails).
#[test]
fn every_evidence_run_in_the_release_step_names_a_listener_a_template_opens() {
    let release = Scratch::applying(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let lines: Vec<String> = tfvars.lines().map(code).collect();
    let broker_block = tfvars
        .split("event_fabric_broker = {")
        .nth(1)
        .expect("premise: the released dev tfvars declare the broker");
    let address = broker_block
        .lines()
        .map(code)
        .find_map(|line| {
            line.strip_prefix("internal_address = \"")
                .and_then(|rest| rest.strip_suffix('"'))
                .map(str::to_string)
        })
        .expect("the broker has an internal address");
    let module = release.read("infrastructure/terraform/modules/event-fabric-broker/variables.tf");
    let port = module
        .split("variable \"broker_port\" {")
        .nth(1)
        .and_then(|block| {
            block.lines().map(code).find_map(|line| {
                line.strip_prefix("default = ")
                    .map(|value| value.trim().to_string())
            })
        })
        .expect("broker_port has a default");
    let template =
        release.read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    assert!(
        template.contains("QIP_EVENT_FABRIC_LISTEN=$internal_ip:${broker_port}"),
        "premise: the broker's template listens on its internal address and broker_port"
    );
    let mut listeners = vec![format!("{address}:{port}")];
    listeners.extend(brokers_reflex_listener().ok());
    let node_listens = lines
        .iter()
        .any(|line| line.starts_with("peer_mesh = ") && line != "peer_mesh = null");
    if node_listens {
        listeners.push("node peer mesh".to_string());
    }

    let step = release.read(RELEASE_STEP);
    let section = step
        .split("## R12-SEC-9128")
        .nth(1)
        .expect("premise: the release step has the R12-SEC-9128 section");
    let targets: Vec<String> = section
        .split("--connect ")
        .skip(1)
        .map(|rest| rest.split_whitespace().next().unwrap_or("").to_string())
        .collect();
    assert!(
        !targets.is_empty(),
        "premise: the section runs the evidence at an address"
    );
    for target in &targets {
        assert!(
            listeners.contains(target),
            "the release step connects to {target}, which no template opens; listeners: \
             {listeners:?}"
        );
    }
    if !node_listens {
        let flattened = section.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            !flattened.contains("against the node"),
            "the release step runs the evidence against the node, and dev's node opens no \
             TLS listener"
        );
    }
}

/// R12-SEC-9128 (a). Nothing baked `qip-fabricd`, so dev's broker had no
/// image to name. The bake patch adds `image-broker.yml`, and this holds it
/// to what the broker's template checks at boot: the unit the template
/// refuses an image without is the unit the workflow takes from the reviewed
/// tree and the provision script installs, the unit runs the binary the
/// provision script installs, the binary comes from the attested
/// `qip-fabricd` image, the image name is the one dev's placeholder spells,
/// and the workflow is refused to agents.
///
/// Mutations: rename the unit in the workflow's reviewed members (the unit
/// assertion fails); drop `image-broker.yml` from the agent policy in the
/// patch (the refusal assertion fails).
#[test]
fn the_broker_bake_bakes_attested_qip_fabricd_with_the_unit_the_broker_template_checks() {
    // Applied where the release step applies it: last on the workflow
    // sequence, after every patch that also edits the agent policy.
    let sequence = release_workflow_sequence();
    let at = sequence
        .iter()
        .position(|patch| patch == BROKER_BAKE)
        .expect("the broker bake is on the release step's workflow sequence");
    let prefix: Vec<&str> = sequence[..=at].iter().map(String::as_str).collect();
    let release = Scratch::applying(&prefix);
    let template =
        release.read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    let unit = template
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("if ! systemctl cat ")
                .and_then(|rest| rest.split_whitespace().next())
                .map(str::to_string)
        })
        .expect("premise: the broker template checks a unit before it starts");
    let workflow = release.read(".github/workflows/image-broker.yml");
    assert!(
        workflow.contains(&format!("infrastructure/images/event-fabric-broker/{unit}")),
        "the bake does not take {unit} from the reviewed tree"
    );
    assert!(
        workflow.contains("/qip-fabricd:${BAKE_SHA}"),
        "the bake reads no qip-fabricd image"
    );
    assert!(
        workflow.contains("gcloud container binauthz attestations list"),
        "the bake does not require the qip-fabricd image to be attested"
    );
    assert!(workflow.contains("name=\"qip-fabricd-${short}-r${GITHUB_RUN_NUMBER}\""));
    assert!(
        workflow.contains("echo \"self_link=projects/"),
        "the bake prints no self-link"
    );
    let provision = release.read("infrastructure/images/event-fabric-broker/provision.sh");
    assert!(
        provision.contains(&format!("{unit} /etc/systemd/system/{unit}")),
        "the provision script does not install {unit}"
    );
    assert!(
        provision
            .contains("install -D -m 0755 -o root -g root qip-fabricd /usr/local/bin/qip-fabricd")
    );
    let unit_file = release.read(&format!("infrastructure/images/event-fabric-broker/{unit}"));
    assert!(
        unit_file
            .lines()
            .any(|line| line.trim() == "ExecStart=/usr/local/bin/qip-fabricd")
    );
    assert!(
        unit_file
            .lines()
            .any(|line| line.trim() == "EnvironmentFile=/etc/qip/fabricd.env")
    );
    assert!(
        template.contains("cat > /etc/qip/fabricd.env"),
        "premise: the template writes the environment file the unit reads"
    );
    let policy: serde_json::Value =
        serde_json::from_str(&release.read("scripts/agent-policy.json"))
            .expect("the policy parses");
    assert!(
        policy["dispatch_refused_for_agents"]["workflows"]
            .as_array()
            .expect("a workflows list")
            .iter()
            .any(|w| w == "image-broker.yml"),
        "image-broker.yml is not refused to agents"
    );
}

/// The prefix ADR 0245 mounts a config file under: the first sixteen hex of
/// the SHA-256 of the file's SHA-256 hex, as modules/cloudrun derives it and
/// the gitops suite recomputes it.
fn mount_prefix(bytes: &[u8]) -> String {
    let digest = qip_core::sha256_hex(bytes);
    qip_core::sha256_hex(digest.as_bytes())[..16].to_string()
}

/// R12-EXEC-5081 (decision 33.317, lane B82's deploy step). After the mount
/// patch, dev's tfvars name the factory plan, and the deep brain's manifest
/// mounts exactly that file under the directory its bytes hash to. A path the
/// tfvars name and a mount the manifest names that disagree would start the
/// deep brain on a plan nobody reviewed, or on none.
#[test]
fn the_factory_mount_patch_moves_dev_to_the_factory_plan_at_its_hash() {
    const PLAN: &str = "data/breadth/dev-commerce-and-factory-paper.json";
    let release = Scratch::applying(&[FACTORY_MOUNT]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let named: Vec<String> = tfvars
        .lines()
        .map(code)
        .filter(|l| l.starts_with("deepbrain_breadth_plan_file"))
        .collect();
    assert_eq!(
        named,
        [format!("deepbrain_breadth_plan_file = \"{PLAN}\"")],
        "after the patch dev's deep brain does not name the factory plan exactly once"
    );
    let plan = release.read(PLAN);
    let value: serde_json::Value = serde_json::from_str(&plan).expect("the plan parses");
    assert!(
        !value["market_factory"].is_null(),
        "premise: the plan dev now mounts carries the factory section"
    );
    let prefix = mount_prefix(plan.as_bytes());
    let manifest = release.read("infrastructure/gitops/envs/dev/deepbrain.yaml");
    let lines: Vec<&str> = manifest.lines().map(str::trim).collect();
    let path = lines
        .iter()
        .position(|l| *l == "- name: QIP_DEEPBRAIN_BREADTH_PLAN_PATH")
        .and_then(|at| lines.get(at + 1))
        .copied()
        .unwrap_or_default();
    assert_eq!(
        path,
        format!("value: /etc/qip/{prefix}/dev-commerce-and-factory-paper.json"),
        "the deep brain reads the plan from a path other than the one its bytes hash to"
    );
    let mount = lines
        .iter()
        .position(|l| *l == "- name: config-deepbrain-breadth-plan")
        .and_then(|at| lines.get(at + 1))
        .copied()
        .unwrap_or_default();
    assert_eq!(
        mount,
        format!("mountPath: /etc/qip/{prefix}"),
        "the plan's volume is mounted somewhere other than the directory its bytes hash to"
    );
    // The secret volume projects the file under the name the process opens
    // (the gitops suite found the projection still naming the old plan).
    assert!(
        lines.contains(&"- path: dev-commerce-and-factory-paper.json")
            && !lines.contains(&"- path: dev-commerce-paper.json"),
        "the plan's secret volume projects its item under another file name than the one the \
         deep brain opens"
    );
}

/// Decision 33.287: a lane does not number an ADR. The mount patch carries
/// B82's market-reference ADR as accepted with the placeholder NNNN in its
/// file name, its heading and its index row, and the release step assigns
/// the number. A number written here would collide with whichever draft the
/// release step numbers first.
#[test]
fn the_factory_mount_patch_carries_the_adr_placeholder_not_a_number() {
    let patch = qip_acceptance::read(FACTORY_MOUNT);
    let rows: Vec<&str> = patch.lines().filter(|l| l.starts_with("+| [")).collect();
    assert_eq!(
        rows.len(),
        1,
        "premise: the patch adds one index row: {rows:?}"
    );
    assert!(
        rows[0].starts_with("+| [NNNN](NNNN-"),
        "the patch's index row is numbered, not NNNN: {}",
        rows[0]
    );
    let adrs: Vec<&str> = patch
        .lines()
        .filter_map(|l| l.strip_prefix("+++ b/docs/adr/"))
        .filter(|f| *f != "README.md")
        .collect();
    assert_eq!(
        adrs.len(),
        1,
        "premise: the patch adds one ADR file: {adrs:?}"
    );
    assert!(
        adrs[0].starts_with("NNNN-") && patch.contains("+# ADR NNNN: "),
        "the patch's ADR file or heading is numbered, not NNNN: {}",
        adrs[0]
    );
}

/// Decision 33.321's security read: the `modules/cicd` apply that keys every
/// pipeline identity on its workflow file comes first among the identity
/// changes, for dev, test and stage each. The release step is read top to
/// bottom, so its 33.321 line must come before every line that applies an
/// identity patch; one read later would apply 9066's, 9103's or 9068's
/// changes on a pool that still admits a borrowed `name:`.
#[test]
fn the_pipeline_identity_apply_precedes_every_identity_patch_in_the_release_step() {
    let doc = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let lines: Vec<&str> = doc.lines().collect();
    let first = lines
        .iter()
        .position(|l| l.starts_with("- **33.321** "))
        .expect("the release step has a 33.321 line");
    let line = lines[first];
    for environment in ["dev", "test", "stage"] {
        assert!(
            line.contains(environment),
            "the 33.321 line does not name {environment}'s apply"
        );
    }
    for patch in [
        "wave1204-B12-R12-CICD-9066-protected.patch",
        "wave1204-B20-R12-CICD-9103-protected.patch",
        "l6-sec-9068-credential-workflows-protected.patch",
        "wave1204-B12-R12-SEC-10002-protected.patch",
        "wave1204-B10-SEC-9122-protected.patch",
    ] {
        let uses: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(at, l)| *at != first && l.contains(patch))
            .map(|(at, _)| at)
            .collect();
        assert!(!uses.is_empty(), "premise: the release step names {patch}");
        assert!(
            uses.iter().all(|&at| at > first),
            "the release step applies {patch} (line {}) before the modules/cicd apply (line {})",
            uses[0] + 1,
            first + 1
        );
    }
}

/// Copy every file under each of `dirs` from the tree into `into`, where
/// the scratch copy does not already hold it (a patch wrote it), so a program
/// run there reads the release as a whole.
fn fill_from_tree(into: &Path, dirs: &[&str]) {
    let root = repository_root();
    let mut stack: Vec<PathBuf> = dirs.iter().map(|d| root.join(d)).collect();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let relative = path.strip_prefix(&root).expect("under the root");
            let target = into.join(relative);
            if !target.exists() {
                std::fs::create_dir_all(target.parent().expect("a parent")).expect("mkdir");
                std::fs::copy(&path, &target).expect("copy");
            }
        }
    }
}

/// R12-SEC-9068 (a reader of 2026-12-12, tests lens). The node suite the
/// credential-workflows patch extends runs on the applied chain (t5-04,
/// CICD-9103, SEC-9068, MODEL-10084) and passes, and its two OIDC tests are
/// among those that ran. Until this, only the lane-trailer test ran on any
/// applied chain, so a patch whose own node tests failed once applied would
/// have passed every check here.
///
/// The workflow-sequence twin is skipped by name: it replays the release's
/// patches from `docs/blueprint/lanes`, which this copy does not hold, and
/// it is run on the tree by the node suite itself.
#[test]
fn the_credential_workflows_patch_node_suite_passes_on_the_applied_chain() {
    if skipped_on_a_landed_release(
        "the_credential_workflows_patch_node_suite_passes_on_the_applied_chain",
    ) {
        return;
    }
    let release = Scratch::applying(&[
        MODEL_PACK,
        PLAN_WORKFLOW,
        CREDENTIAL_WORKFLOWS,
        MODEL_UPLOAD,
    ]);
    fill_from_tree(&release.dir, &["scripts", ".github", ".claude/agents"]);
    let run = Command::new("node")
        .args([
            "--test",
            // The assertions below read TAP (`ok N - name`, `# fail 0`).
            // Node 23 made `spec` the default reporter even when stdout is a
            // pipe, so without this flag the suite passes and the test still
            // fails on a runner with a newer Node (CI's run on d271bdd76).
            "--test-reporter=tap",
            "--test-skip-pattern",
            "every workflow patch in the release sequence keeps the pins true",
            "scripts/agent-guard.test.mjs",
        ])
        .current_dir(&release.dir)
        .env_remove("NODE_TEST_CONTEXT")
        // An ambient NODE_OPTIONS reporter would clash with the one named
        // above (node refuses two reporters with one destination).
        .env_remove("NODE_OPTIONS")
        .output()
        .expect("node runs");
    let out = String::from_utf8_lossy(&run.stdout);
    let tail: String = out
        .chars()
        .rev()
        .take(3000)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    assert!(
        out.lines().any(|l| l == "# fail 0") && run.status.success(),
        "the node suite fails on the applied chain:\n{tail}"
    );
    for name in [
        "an OIDC request is found in every form a workflow can write it",
        "every workflow that can request an OIDC token is refused to agents",
        "every workflow refused to agents runs the dispatch judge on itself before authenticating",
    ] {
        assert!(
            out.lines()
                .any(|l| l.starts_with("ok ") && l.ends_with(&format!(" - {name}"))),
            "`{name}` did not run and pass on the applied chain:\n{tail}"
        );
    }
}

/// The value after `flag` in a command line, quotes removed.
fn flag_value(command: &str, flag: &str) -> Option<String> {
    let words: Vec<&str> = command.split_whitespace().collect();
    words
        .windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].trim_matches('"').trim_matches('`').to_string())
}

/// R12-MODEL-10084 (a reader of 2026-12-12, callers lens). Decision 33.190's
/// post-deploy check downloads what the upload step uploaded: the same
/// repository (dev's), package and version, with the digest the upload step
/// prints. A check that downloaded another repository or version would find
/// nothing, or the wrong bytes, and read either as the upload having failed
/// or worse, succeeded.
#[test]
fn the_post_deploy_download_names_what_the_upload_step_uploaded() {
    if skipped_on_a_landed_release("the_post_deploy_download_names_what_the_upload_step_uploaded") {
        return;
    }
    let doc = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let line = doc
        .lines()
        .find(|l| l.starts_with("- **33.190** "))
        .expect("the release step has a 33.190 line");
    let download = line
        .split('`')
        .find(|part| part.starts_with("gcloud artifacts generic download "))
        .expect("33.190 names the download command");
    let release = Scratch::applying(&[
        MODEL_PACK,
        PLAN_WORKFLOW,
        CREDENTIAL_WORKFLOWS,
        MODEL_UPLOAD,
    ]);
    let workflow = release.read(".github/workflows/model-pack-publish.yml");
    let folded = workflow.replace("\\\n", " ");
    let upload = folded
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("gcloud artifacts generic upload "))
        .expect("premise: the patched workflow uploads");
    let field = |command: &str, flag: &str| {
        flag_value(command, flag).unwrap_or_else(|| panic!("`{command}` has no {flag}"))
    };
    assert_eq!(
        field(upload, "--repository").replace("${TARGET_ENVIRONMENT}", "dev"),
        field(download, "--repository"),
        "the post-deploy check downloads from a repository other than the one dev's upload writes"
    );
    assert_eq!(
        field(upload, "--package"),
        field(download, "--package"),
        "the post-deploy check downloads another package"
    );
    assert_eq!(
        field(upload, "--version").replace("${digest}", "<digest>"),
        field(download, "--version"),
        "the post-deploy check downloads another version than the one uploaded"
    );
    assert!(
        workflow.contains("echo \"uploaded model-pack version sha256-${digest}\"")
            && line.contains("`uploaded model-pack version sha256-<digest>`"),
        "the line the check reads its digest from is not the line the upload step prints"
    );
}

/// A fresh scratch directory holding the tree's copy of every file the
/// workflow sequence's patches touch, plus the workflows, the pins and the
/// policy, initialised as a git work tree.
fn sequence_scratch(tag: &str) -> PathBuf {
    let root = repository_root();
    let dir = std::env::temp_dir().join(format!(
        "qip-landed-{tag}-{}-{}",
        std::process::id(),
        SCRATCHES.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mut files: std::collections::BTreeSet<String> = ["scripts/agent-policy.json".to_string()]
        .into_iter()
        .collect();
    for patch in sequence_and_lane(&release_workflow_sequence()) {
        for line in qip_acceptance::read(&patch).lines() {
            if let Some(rest) = line.strip_prefix("diff --git a/")
                && let Some((from, to)) = rest.split_once(" b/")
            {
                files.insert(from.to_string());
                files.insert(to.to_string());
            }
        }
    }
    for file in &files {
        let from = root.join(file);
        if from.is_file() {
            let to = dir.join(file);
            std::fs::create_dir_all(to.parent().expect("a parent")).expect("mkdir");
            std::fs::copy(&from, &to).expect("copy");
        }
    }
    assert!(git(&dir, &["init", "-q"]), "git init");
    dir
}

/// Whether `dir` holds the whole workflow sequence: every patch reverses,
/// last first, once a filled trailer instant is put back to the placeholder
/// the lane-manifest patch wrote.
fn sequence_landed_at(dir: &Path) -> bool {
    restore_trailer_placeholder(dir);
    let sequence = release_workflow_sequence();
    let reversed = unwind_held(dir, &sequence);
    sequence.iter().all(|patch| reversed.contains(patch))
}

/// Put the lane-manifest patch's placeholder back where a landed tree holds
/// the instant the owner wrote in the apply commit (decision 33.320), so the
/// patch, and every patch that sits on it, reverses.
fn restore_trailer_placeholder(dir: &Path) {
    let policy_path = dir.join("scripts/agent-policy.json");
    if let Ok(policy) = std::fs::read_to_string(&policy_path) {
        let filled = policy.lines().find_map(|line| {
            let value = line.trim().strip_prefix("\"trailer_required_after\": \"")?;
            let value = value.strip_suffix('"')?;
            (value.len() == 20 && value.ends_with('Z')).then(|| value.to_string())
        });
        if let Some(instant) = filled {
            let _ = std::fs::write(
                &policy_path,
                policy.replace(
                    &format!("\"trailer_required_after\": \"{instant}\""),
                    "\"trailer_required_after\": \"REPLACE-WITH-THE-INSTANT-OF-THE-APPLY-COMMIT\"",
                ),
            );
        }
    }
}

/// Whether this tree already holds the release's workflow sequence. The
/// sub-chain tests below apply a few release patches to the tree; once the
/// whole release has landed, a later patch has changed lines an earlier one
/// wrote, so the earlier one neither applies nor reverses alone and the
/// harness would call it stale. On such a tree those tests stop, saying so,
/// and every_workflow_patch_in_the_release_sequence_keeps_the_pins_true,
/// which unwinds the whole sequence, still checks the release.
fn release_landed() -> bool {
    static LANDED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LANDED.get_or_init(|| {
        let dir = sequence_scratch("tree");
        let landed = sequence_landed_at(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        landed
    })
}

/// True, after saying so, when the release has landed and the sub-chain
/// test `name` cannot apply its chain to the tree.
fn skipped_on_a_landed_release(name: &str) -> bool {
    let landed = release_landed();
    if landed {
        eprintln!(
            "{name}: the release's workflow sequence has landed in this tree, so this sub-chain \
             cannot be applied again; the whole sequence is checked by \
             every_workflow_patch_in_the_release_sequence_keeps_the_pins_true"
        );
    }
    landed
}

/// The landed-release detector is false on a tree the sequence has not
/// landed in and true on one it has, so the skip above fires only after the
/// release. A detector that always said "landed" would silently skip seven
/// tests; this fails it on any tree where the first sequence patch still
/// applies.
#[test]
fn the_landed_release_detector_is_false_before_the_release_and_true_after_it() {
    let root = repository_root();
    let sequence = release_workflow_sequence();
    let first = root.join(&sequence[0]).display().to_string();
    let probe = sequence_scratch("probe");
    let pending = git(&probe, &["apply", "--check", &first]);
    let _ = std::fs::remove_dir_all(&probe);
    if pending {
        assert!(
            !release_landed(),
            "the release has not landed (its first workflow patch still applies) and the \
             detector says it has, so every sub-chain test would be skipped"
        );
    }
    let landed = sequence_scratch("landed");
    // Unwind what the copy of the tree holds, last first, then apply the whole
    // list forward: a patch that a later one edits the lines of does not
    // reverse alone, so asking each in turn whether it reverses called a
    // landed list stale.
    let _ = unwind_held(&landed, &sequence);
    for patch in &sequence {
        assert!(
            git(&landed, &["apply", &root.join(patch).display().to_string()]),
            "{patch} does not apply in sequence"
        );
    }
    assert!(
        sequence_landed_at(&landed),
        "a copy holding the whole workflow sequence is not read as landed"
    );
    let _ = std::fs::remove_dir_all(&landed);
}

#[test]
fn the_plan_adr_draft_describes_the_dispatched_workflow_and_not_the_branch_push_one() {
    // R12-CICD-9103, decisions 33.321 and 33.327. The draft said plan.yml
    // ran on every branch push; under 33.321 it is dispatched from main with
    // the branch as input, and a reader following the old text would look
    // for a push trigger the workflow no longer has, or argue the exposure
    // 33.321 closed still stands.
    let draft = qip_acceptance::read("docs/blueprint/lanes/wave1204-B20-adr-branch-push-plan.md");
    let compact = draft.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        compact.contains("`workflow_dispatch` alone"),
        "the plan ADR draft does not say plan.yml is dispatched"
    );
    for stale in ["on every branch push", "push` to any branch"] {
        assert!(
            !compact.contains(stale),
            "the plan ADR draft still says plan.yml runs `{stale}`"
        );
    }
    for refusal in [
        "an agent actor",
        "a run started from any ref but `refs/heads/main`",
        "agent-marked commit in `merge-base..HEAD`",
        "no `push` and no `pull_request` trigger",
        "**Residual (33.321, 33.327).**",
    ] {
        assert!(
            compact.contains(refusal),
            "the plan ADR draft does not state: {refusal}"
        );
    }
}

#[test]
fn the_signing_and_publish_lines_name_the_trust_bundle_render_and_the_file_it_writes() {
    // R12-MODEL-10084, decision 33.330. The trust bundle is rendered after
    // the artefact_signing apply, and the person releasing must run the one
    // command that writes the file the post-apply hunk then names. A line
    // that said only "render the bundle" left the command and the path to be
    // guessed, and a bundle written anywhere else is one no image carries.
    const RENDER: &str = "terraform -chdir=infrastructure/terraform output -json artefact_trust_bundle | jq . > infrastructure/trust/dev.json";
    const FILE: &str = "infrastructure/trust/dev.json";
    let hunk = qip_acceptance::read(TRUST_BUNDLE);
    assert!(
        hunk.lines()
            .filter_map(|l| l.strip_prefix('+'))
            .any(|l| l.split_whitespace().collect::<String>()
                == format!("artefact_trust_bundle_file=\"{FILE}\"")),
        "premise: the post-apply hunk names {FILE}"
    );
    let decisions: serde_json::Value = serde_json::from_str(&qip_acceptance::read(
        "docs/blueprint/lanes/wave1210-decisions.json",
    ))
    .expect("wave1210-decisions.json parses");
    for number in ["33.259", "33.190"] {
        let line = release_line(&format!("- **{number}**"));
        assert!(
            line.contains(RENDER) && line.contains(&format!("writes {FILE}"))
                || line.contains(RENDER) && line.contains(&format!("into {FILE}")),
            "the {number} release-step line does not name the render command and the file it writes: {line}"
        );
        let entry = decisions["owner_decisions"]
            .as_array()
            .expect("owner_decisions is a list")
            .iter()
            .find(|e| e["number"] == number)
            .unwrap_or_else(|| panic!("premise: {number} is in wave1210-decisions.json"));
        let source = entry["protected_patch"].as_str().unwrap_or_default();
        assert!(
            source.contains(RENDER) && source.contains(FILE),
            "{number}'s protected_patch in wave1210-decisions.json does not name the render command"
        );
    }
}

/// R12-CICD-9083 (decisions 33.328 and 33.330). The lane-manifest patch and
/// the release command it ships leave both node suites passing. A Scratch
/// copy of the scripts, workflows, agent definitions and lane records is
/// given a small history of its own, because the apply command reads the
/// history since the previous manifest and a CI checkout is shallow: the tree
/// as the previous manifest, the patch, one lane of the round merged the way
/// the orchestrator merges, and then the release step's one command. Both
/// suites must then report `# fail 0`, with the committed-manifest and
/// trailer tests among the passes.
#[test]
fn the_lane_manifest_patch_and_its_release_command_leave_both_node_suites_passing() {
    let root = repository_root();
    let patch = root.join("docs/blueprint/lanes/l6-cicd-9083-lane-manifest.patch");
    let scratch = Scratch::applying(&[]);
    let dir = &scratch.dir;
    let scopes = [
        "scripts",
        ".github",
        ".claude/agents",
        "docs/blueprint/lanes",
    ];
    fill_from_tree(dir, &scopes);
    // On a tree the release has landed in, the scripts and workflows the node
    // suites read hold every sequence patch already, so the lane-manifest
    // patch below would apply to a tree it is in. Unwind them, for the files
    // this scratch carries, to the committed state it is applied to.
    unwind_held_in(dir, &scopes);
    let run = |program: &str, args: &[&str]| {
        let out = Command::new(program)
            .args(args)
            .current_dir(dir)
            .env("GIT_AUTHOR_NAME", "person")
            .env("GIT_AUTHOR_EMAIL", "person@example.com")
            .env("GIT_COMMITTER_NAME", "person")
            .env("GIT_COMMITTER_EMAIL", "person@example.com")
            .env_remove("NODE_TEST_CONTEXT")
            .output()
            .expect("the command runs");
        assert!(
            out.status.success(),
            "{program} {args:?} failed:\n{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).to_string()
    };
    run("git", &["symbolic-ref", "HEAD", "refs/heads/main"]);
    run("git", &["add", "-A"]);
    run(
        "git",
        &[
            "commit",
            "-q",
            "-m",
            "the tree as the previous manifest left it",
        ],
    );
    let patch_arg = patch.display().to_string();
    let landed = git(dir, &["apply", "--check", "-R", &patch_arg]);
    if !landed {
        run("git", &["apply", "--whitespace=nowarn", &patch_arg]);
        run("git", &["add", "-A"]);
        run(
            "git",
            &["commit", "-q", "-m", "apply the lane-manifest patch"],
        );
    }
    let lane = "wave1204-B83";
    assert!(
        dir.join("docs/blueprint/lanes/wave1204-B83.json").is_file(),
        "premise: the round's lane record for {lane} is in the scratch"
    );
    run("git", &["checkout", "-q", "-b", lane]);
    let code = dir.join("backend/crates/services/qip-x/src/lib.rs");
    std::fs::create_dir_all(code.parent().expect("a parent")).expect("mkdir");
    std::fs::write(&code, "// a lane's code\n").expect("write");
    run("git", &["add", "-A"]);
    run("git", &["commit", "-q", "-m", "a lane's work"]);
    let short = run("git", &["rev-parse", "--short", lane])
        .trim()
        .to_string();
    run("git", &["checkout", "-q", "main"]);
    let subject = format!("Merge lane B83 ({lane} at {short}) into the integration branch");
    run("git", &["merge", "-q", "--no-ff", lane, "-m", &subject]);
    run(
        "node",
        &[
            "scripts/lanes/generate-round.mjs",
            "--apply",
            "--round",
            "wave1204",
            "--orchestrator",
            "claude/wave1204-integration-1796940926",
        ],
    );
    run("git", &["add", "-A"]);
    run(
        "git",
        &["commit", "-q", "-m", "the release step's one command"],
    );

    let suites = Command::new("node")
        .args([
            "--test",
            // The assertions below read TAP (`ok N - name`, `# fail 0`). Node
            // 23 made `spec` the default reporter even when stdout is a pipe,
            // so without this flag both suites pass and this test still fails
            // on CI's Node 24.
            "--test-reporter=tap",
            // The sequence test re-applies every workflow patch to files this
            // scratch does not copy (backend sources); the plain node run in
            // ci.yml's scripts job runs it on the whole tree.
            "--test-skip-pattern",
            "every workflow patch in the release sequence keeps the pins true",
            "scripts/agent-lanes.test.mjs",
            "scripts/agent-guard.test.mjs",
        ])
        .current_dir(dir)
        .env_remove("NODE_TEST_CONTEXT")
        // An ambient NODE_OPTIONS reporter would clash with the one named
        // above (node refuses two reporters with one destination).
        .env_remove("NODE_OPTIONS")
        .output()
        .expect("node runs");
    let out = String::from_utf8_lossy(&suites.stdout);
    let tail: String = out
        .lines()
        .filter(|l| l.starts_with("not ok") || l.starts_with("# "))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        out.lines().any(|l| l == "# fail 0") && suites.status.success(),
        "the node suites fail on the applied lane-manifest patch:\n{tail}"
    );
    for name in [
        "the committed policy turns the lane trailer on, against the running round's manifest",
        "the committed lane manifest names every lane that merged since the previous manifest",
        "the apply mode writes a valid manifest naming every merged lane and a past instant, in one command",
        "the apply mode refuses a future instant, an invalid manifest and a shallow clone, and writes nothing",
        "every file the round changed has one lane owner or is named not declarable, and the unowned path groups are ones no role may edit",
    ] {
        assert!(
            out.lines()
                .any(|l| l.starts_with("ok ") && l.ends_with(&format!(" - {name}"))),
            "`{name}` did not run and pass on the applied lane-manifest patch:\n{tail}"
        );
    }
}

/// R12-CICD-9103 (round 49, callers lens). docs/adr/README.md is protected,
/// so the 0231 row's correction travels in the plan patch. Applied after the
/// patch before it in the workflow sequence, the row says plan.yml is
/// dispatched and no longer says it runs on every branch push. A reader who
/// trusts the index would otherwise look for a push trigger that is gone.
#[test]
fn the_plan_patch_corrects_the_adr_index_row() {
    if skipped_on_a_landed_release("the_plan_patch_corrects_the_adr_index_row") {
        return;
    }
    let release = Scratch::applying(&[MODEL_PACK, PLAN_WORKFLOW]);
    let index = "docs/adr/README.md";
    if !release.dir.join(index).exists() {
        std::fs::create_dir_all(release.dir.join("docs/adr")).expect("mkdir");
        std::fs::copy(repository_root().join(index), release.dir.join(index)).expect("copy");
    }
    let text = release.read(index);
    let rows: Vec<&str> = text.lines().filter(|l| l.starts_with("| 0231 |")).collect();
    assert_eq!(rows.len(), 1, "premise: the index has one 0231 row");
    let row = rows[0];
    assert!(
        row.contains("dispatches") && row.contains("plan.yml"),
        "the 0231 row does not say plan.yml is dispatched: {row}"
    );
    assert!(
        !row.contains("every branch push"),
        "the 0231 row still says infrastructure is planned on every branch push: {row}"
    );
}

/// R12-CICD-9083 (round 49, callers lens). The lane-manifest patch's ci.yml
/// hunk is what makes CI run the round's checks at all. It keeps the
/// `scripts` job on a full clone, because the committed-manifest test reads
/// the merges since the previous manifest and a one-commit clone has none.
/// And it validates the running round's manifest, not round-3's. Dropping
/// either half from the patch left every test green until now.
#[test]
fn the_lane_manifest_patch_keeps_the_scripts_job_on_a_full_clone_and_validates_the_round_manifest()
{
    const LANE_MANIFEST: &str = "docs/blueprint/lanes/l6-cicd-9083-lane-manifest.patch";
    let release = Scratch::applying(&[LANE_MANIFEST]);
    let workflow = release.read(".github/workflows/ci.yml");
    // The `scripts:` job, sliced as pipeline_scripts.rs's ci_job slices one.
    let job: Vec<&str> = workflow
        .lines()
        .skip_while(|line| line.trim_end() != "  scripts:")
        .skip(1)
        .take_while(|line| {
            !(line.starts_with("  ")
                && !line.starts_with("   ")
                && !line.trim_start().starts_with('#'))
        })
        .map(str::trim)
        .collect();
    let checkout = job
        .iter()
        .position(|line| line.starts_with("- uses: actions/checkout@"))
        .expect("premise: the scripts job checks the repository out");
    let step: Vec<&str> = job[checkout + 1..]
        .iter()
        .copied()
        .take_while(|line| !line.starts_with("- "))
        .collect();
    assert!(
        step.contains(&"fetch-depth: 0"),
        "the scripts job's checkout is not a full clone: {step:?}"
    );
    let validate = "- run: node scripts/agent-lanes.mjs validate --policy scripts/agent-policy.json --manifest scripts/lanes/round-wave1204.json";
    assert!(
        job.contains(&validate),
        "the scripts job does not validate the round's manifest with `{validate}`"
    );
    assert!(
        !job.iter().any(|line| line.contains("round-3.json")),
        "the scripts job still names round-3.json"
    );
}

/// Owner decision 33.174 (lane B85): the one peer-mesh patch for dev. It sets
/// `peer_mesh` on both node entries, writes the second node (`chicago-1`,
/// us-central1) held, and adds the root's per-node `held` that keeps it out of
/// the plan the flag `execution_nodes_enabled` would otherwise extend to it.
const PEER_MESH: &str = "docs/blueprint/lanes/wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch";

/// The body of the `{ ... }` that follows the first line whose code is
/// exactly `opening`, braces balanced; `None` when no such line exists.
fn tfvars_block(text: &str, opening: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.iter().position(|line| code(line) == opening)?;
    let mut depth = 0i32;
    let mut body = Vec::new();
    for line in &lines[start..] {
        let stripped = code(line);
        depth += stripped.matches('{').count() as i32;
        depth -= stripped.matches('}').count() as i32;
        body.push(stripped);
        if depth == 0 {
            return Some(body.join("\n"));
        }
    }
    None
}

/// A tfvars attribute's value on a code line `key = value`, quotes removed.
fn tfvars_value(block: &str, key: &str) -> Option<String> {
    block.lines().find_map(|line| {
        let (name, value) = line.split_once(" = ")?;
        (name == key).then(|| value.trim_matches('"').to_string())
    })
}

/// Whether an IPv4 address lies in an IPv4 CIDR range.
fn in_cidr(address: &str, cidr: &str) -> bool {
    fn parse(text: &str) -> Option<u32> {
        let octets: Vec<u32> = text
            .split('.')
            .map(|octet| octet.parse::<u8>().ok().map(u32::from))
            .collect::<Option<_>>()?;
        (octets.len() == 4).then(|| octets.iter().fold(0u32, |acc, octet| (acc << 8) | octet))
    }
    let Some((network, bits)) = cidr.split_once('/') else {
        return false;
    };
    let (Some(network), Some(address), Ok(bits)) =
        (parse(network), parse(address), bits.parse::<u32>())
    else {
        return false;
    };
    let mask = if bits == 0 {
        0
    } else {
        u32::MAX << (32 - bits.min(32))
    };
    network & mask == address & mask
}

/// The peers a node entry declares, as (cell id, address, port).
fn mesh_peers(node: &str) -> Vec<(String, String, String)> {
    node.lines()
        .filter_map(|line| {
            let (name, rest) = line.split_once(" = { address = ")?;
            let name = name.trim_matches('"').to_string();
            let (address, rest) = rest.split_once(", port = ")?;
            let port = rest.trim_end_matches('}').trim().to_string();
            Some((name, address.trim_matches('"').to_string(), port))
        })
        .collect()
}

/// The peer-mesh patch applies after dev's tfvars chain — the node, the quote
/// limits and the broker, decision 33.305's and 33.14's order — and not
/// before it, and the release it produces pairs the two nodes: each names the
/// other alone, by its cell id, which the execution-node module binds to the
/// DNS name the other's CA Service certificate carries (`qip-exec-<node>-<env>`
/// as `<id>.<project>.iam.gserviceaccount.com`, `qip_tls::cas`; lane B108,
/// because one name for both refused every frame), at an address inside the other's own subnet, on the port
/// the other listens on. The second node is held, in a US region, in shadow
/// with no NAT, at the delegated most restrictive allocation, and states no
/// clock bound, because no record gives one; the root filters `held`, and
/// prod still declares no node.
///
/// Mutations, each run on 2026-12-12 and restored: change chicago-1's peer
/// address in the patch to 10.69.0.10 — fails at "inside"; set chicago-1's
/// `held = false` in the patch — fails at "is not held"; key newyork-1's peer
/// by chicago-1's certificate DNS name (lane B85's form) — fails at "cell
/// id"; drop the module's `qip-exec-${cell}` binding — fails at "binds no
/// peer"; read `held` the wrong
/// way round in the patch's main.tf — fails at "does not filter"; hand the
/// order probe the chained dev tfvars — fails at "applies alone".
#[test]
fn the_peer_mesh_patch_applies_after_the_dev_chain_and_pairs_the_two_nodes() {
    let root = repository_root();
    let dev = "infrastructure/environments/dev/terraform.tfvars";

    // Order: the patch is written for the tree the chain leaves, so it does
    // not apply to the committed dev tfvars on its own.
    let probe = Scratch::applying(&[]);
    for file in [dev, "infrastructure/terraform/variables.tf"] {
        let target = probe.dir.join(file);
        std::fs::create_dir_all(target.parent().expect("a parent")).expect("mkdir");
        std::fs::copy(root.join(file), &target).expect("copy");
    }
    // The probe holds the tree's files. Where this lane's release has landed
    // they hold the node, quote-limit and broker patches already, so the
    // committed state the order is judged on is rebuilt by unwinding those
    // from the two files, last first. On a tree the release has not reached
    // none reverses and nothing changes.
    for patch in LANE_RELEASE_ORDER.iter().rev() {
        let path = root.join(patch).display().to_string();
        let scope = [
            "apply",
            "--check",
            "-R",
            "--include",
            dev,
            "--include",
            "infrastructure/terraform/variables.tf",
            &path,
        ];
        if git(&probe.dir, &scope) {
            let mut apply = scope.to_vec();
            apply.remove(1);
            assert!(git(&probe.dir, &apply), "unwinding {patch}");
        }
    }
    let mesh = root.join(PEER_MESH).display().to_string();
    if !git(
        &probe.dir,
        &["apply", "--check", "-R", "--include", dev, &mesh],
    ) {
        assert!(
            !git(&probe.dir, &["apply", "--check", "--include", dev, &mesh]),
            "{PEER_MESH}'s dev hunk applies alone to the committed dev tfvars, ahead of the \
             node, quote-limit and broker patches it is ordered after"
        );
    }

    let release = Scratch::applying(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER, PEER_MESH]);
    let tfvars = release.read(dev);
    let lines: Vec<String> = tfvars.lines().map(code).collect();
    assert!(
        lines.iter().any(|line| line == "event_fabric_broker = {"),
        "premise: the broker patch before this one is in the release"
    );
    assert!(
        lines
            .iter()
            .any(|line| line == "execution_nodes_enabled = true"),
        "premise: the node patch before this one turned the switch on"
    );
    let project =
        tfvars_value(&lines.join("\n"), "project_id").expect("premise: dev names its project");
    assert!(!project.is_empty(), "premise: dev names its project");
    // The module binds each peer cell to the name its own node's service
    // account carries, by the one formula its own account id uses.
    let module = release.read("infrastructure/terraform/modules/execution-node/main.tf");
    assert!(
        module.contains("service_account_id = \"qip-exec-${var.node_id}-${var.environment}\"")
            && module.contains("account_id = local.service_account_id")
            && module.contains(
                "\"${cell}=qip-exec-${cell}-${var.environment}.${var.project_id}.iam.gserviceaccount.com@${peer.address}:${peer.port}\""
            ),
        "the execution-node module binds no peer cell to the certificate name its node is \
         issued, so the cell-id keys below would authenticate nobody"
    );
    // R12-MESH-1073: the front's binding, which a mocked plan proves for the
    // module's own harness but not for this release: the reserved address is
    // the one the node's template puts on nic0, the group is sized to
    // node_count and nothing else creates a machine (a named per-instance
    // configuration once made a second), and the group pins it across a
    // replacement. Whitespace is folded so
    // alignment does not decide the check.
    let folded: String = module.split_whitespace().collect::<Vec<_>>().join(" ");
    for wire in [
        "name = \"${local.name}-peer-front\"",
        "network_ip = local.peer_mesh_front == null ? null : google_compute_address.peer_mesh_front[0].address",
        "base_instance_name = local.name target_size = var.node_count",
        "delete_rule = \"NEVER\"",
    ] {
        assert!(
            folded.contains(wire),
            "the execution-node module's peer-mesh front lacks `{wire}`: a reserved address \
             no machine holds reads as a stable address and reaches no node"
        );
    }

    let nodes = ["newyork-1", "chicago-1"].map(|id| {
        tfvars_block(&tfvars, &format!("\"{id}\" = {{"))
            .unwrap_or_else(|| panic!("the release declares no {id} node"))
    });
    for (index, node) in nodes.iter().enumerate() {
        let id = ["newyork-1", "chicago-1"][index];
        let other_id = ["chicago-1", "newyork-1"][index];
        let other = &nodes[1 - index];
        let peers = mesh_peers(node);
        assert_eq!(
            peers.len(),
            1,
            "{id} must name exactly its one peer: {peers:?}"
        );
        let (name, address, port) = &peers[0];
        // Lane B108: keyed by the peer's cell id, which its frames carry;
        // the module binds that cell to its certificate name (below).
        assert_eq!(
            name, other_id,
            "{id}'s peer is not keyed by {other_id}'s cell id"
        );
        let other_subnet = tfvars_value(other, "subnet_cidr").expect("premise: a subnet");
        let own_subnet = tfvars_value(node, "subnet_cidr").expect("premise: a subnet");
        assert!(
            in_cidr(address, &other_subnet) && !in_cidr(address, &own_subnet),
            "{id} reaches {other_id} at {address}, not inside {other_id}'s subnet {other_subnet}"
        );
        // R12-MESH-1073: what {id} dials is exactly the stable address
        // {other_id} reserves and forwards, so the address survives every
        // replacement of {other_id}'s machine.
        assert_eq!(
            tfvars_value(other, "front_address").as_deref(),
            Some(address.as_str()),
            "{id} dials {other_id} at {address}, which is not the front address {other_id} reserves"
        );
        assert_eq!(
            Some(port.clone()),
            tfvars_value(other, "listen_port"),
            "{id} dials {other_id} on a port {other_id} does not listen on"
        );
        assert!(
            tfvars_value(node, "clock_bound_ms").is_none(),
            "{id} states a clock bound no record gives"
        );
        assert_eq!(
            tfvars_value(node, "create_egress_nat").as_deref(),
            Some("false")
        );
    }
    let [newyork, chicago] = &nodes;
    assert_ne!(
        tfvars_value(newyork, "held").as_deref(),
        Some("true"),
        "the release holds newyork-1, the node it was written to run"
    );
    assert_eq!(
        tfvars_value(chicago, "held").as_deref(),
        Some("true"),
        "chicago-1 is not held: the flip that runs newyork-1 would create it"
    );
    assert_eq!(
        tfvars_value(chicago, "region").as_deref(),
        Some("us-central1")
    );
    assert_eq!(
        tfvars_value(chicago, "region_allocation").as_deref(),
        Some("1")
    );

    let variables = release.read("infrastructure/terraform/variables.tf");
    assert!(
        variables
            .lines()
            .map(code)
            .any(|line| line == "held = optional(bool, false)"),
        "the root's execution_nodes type carries no `held`"
    );
    let main = release.read("infrastructure/terraform/main.tf");
    assert!(
        main.lines().map(code).any(|line| line
            == "for_each = var.execution_nodes_enabled ? { for id, node in var.execution_nodes : id => node if !node.held } : {}"),
        "the root's execution_node module does not filter held entries"
    );
    let prod = release.read("infrastructure/environments/prod/terraform.tfvars");
    assert!(
        prod.lines()
            .map(code)
            .any(|line| line == "execution_nodes = {}"),
        "prod declares a node after the release"
    );
    let adr = release.read("docs/adr/0035-one-execution-node-in-shadow-mode.md");
    assert!(
        adr.contains("wave1204-B85-adr-second-execution-node.md"),
        "ADR 0035's status does not name the record superseding it in part"
    );
    assert!(
        root.join("docs/blueprint/lanes/wave1204-B85-adr-second-execution-node.md")
            .is_file(),
        "the superseding ADR draft is not in the tree"
    );
}

/// The moved ADR 0035 guard's dev rule, applied to a tfvars text: dev holds
/// `newyork-1` in us-east4, and optionally `chicago-1` in us-central1 with
/// `held = true`, in that order, and nothing else. This restates the loop the
/// MESH patch writes into `infrastructure.rs`; the test below holds the two
/// together by also requiring the patched guard's own lines, so neither can
/// change alone.
fn dev_node_guard(tfvars: &str) -> Result<(), String> {
    let authorised = [
        ("newyork-1", "us-east4", false),
        ("chicago-1", "us-central1", true),
    ];
    let lines: Vec<String> = tfvars.lines().map(code).collect();
    let text = lines.join("\n");
    let map = tfvars_block(&text, "execution_nodes = {").unwrap_or_default();
    let mut declared = Vec::new();
    let mut depth = 0i32;
    for line in map.lines() {
        // Only the map's direct entries: `"id" = {` one level inside it.
        if depth == 1
            && let Some(id) = line
                .strip_prefix('"')
                .and_then(|rest| rest.strip_suffix("\" = {"))
        {
            declared.push(id.to_string());
        }
        depth += line.matches('{').count() as i32;
        depth -= line.matches('}').count() as i32;
    }
    if declared.len() > authorised.len()
        || declared
            .iter()
            .zip(authorised)
            .any(|(d, (id, _, _))| d != id)
        || declared.first().map(String::as_str) != Some("newyork-1")
    {
        return Err(format!("dev declares {declared:?}"));
    }
    for (id, (_, region, held)) in declared.iter().zip(authorised) {
        let block = tfvars_block(&text, &format!("\"{id}\" = {{"))
            .ok_or_else(|| format!("no block for {id}"))?;
        if tfvars_value(&block, "region").as_deref() != Some(region) {
            return Err(format!("{id} is not in {region}"));
        }
        if block.lines().any(|line| line == "held = true") != held {
            return Err(format!("{id} has the wrong hold"));
        }
    }
    Ok(())
}

/// Decision 33.354. The ADR 0035 guard moves in the MESH patch itself, so the
/// two dev nodes and the rule that admits them cannot be applied apart. Runs
/// the guard against the chain-patched dev tfvars, and requires the patched
/// `infrastructure.rs` to carry the same rule, while the tree's own guard is
/// still the one-node rule (it moves only with the patch).
///
/// Mutations (each fails here): add a third dev node; drop `held = true` from
/// chicago-1; put chicago-1 in us-east4; drop the guard hunk from the patch.
#[test]
fn the_adr_0035_guard_moves_with_the_peer_mesh_patch_and_admits_exactly_the_two_dev_nodes() {
    let release = Scratch::applying(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER, PEER_MESH]);
    let dev = "infrastructure/environments/dev/terraform.tfvars";
    let tfvars = release.read(dev);
    let lines: Vec<String> = tfvars.lines().map(code).collect();
    // Premise: the patched tfvars really holds two nodes, and the guard
    // refuses a fixture the patch did not write.
    assert!(
        lines.iter().any(|l| l == "\"newyork-1\" = {")
            && lines.iter().any(|l| l == "\"chicago-1\" = {"),
        "premise: the patched dev tfvars declares both nodes"
    );
    assert!(
        dev_node_guard(
            "execution_nodes = {\n  \"newyork-1\" = {\n    region = \"us-east1\"\n  }\n}\n"
        )
        .is_err(),
        "premise: the guard refuses a node in the wrong region"
    );
    dev_node_guard(&tfvars).expect("the patched dev tfvars is admitted by the moved guard");

    // Both directions, on the patched text itself.
    // A third node after chicago-1, so only the count (not the order check)
    // can refuse it, and one before it, so only the order can.
    let extra = "  \"extra-1\" = {\n    region = \"us-east4\"\n  }\n";
    let chicago_at = tfvars
        .find("\n  \"chicago-1\" = {")
        .expect("premise: chicago-1 opens a map entry")
        + 1;
    let chicago_end = chicago_at
        + tfvars[chicago_at..]
            .find("\n  }\n")
            .expect("premise: chicago-1's entry closes at the map's depth")
        + "\n  }\n".len();
    let mut third = tfvars.clone();
    third.insert_str(chicago_end, extra);
    assert!(
        dev_node_guard(&third).is_err(),
        "a third dev node after chicago-1 is admitted"
    );
    let mut before = tfvars.clone();
    before.insert_str(chicago_at, extra);
    assert!(
        dev_node_guard(&before).is_err(),
        "a node declared ahead of chicago-1 is admitted"
    );
    let unheld = tfvars.replacen("    held         = true", "    held         = false", 1);
    assert_ne!(unheld, tfvars, "premise: chicago-1 carried `held = true`");
    assert!(
        dev_node_guard(&unheld).is_err(),
        "an unheld chicago-1 is admitted"
    );
    let wrong_region = tfvars.replacen(
        "region       = \"us-central1\"",
        "region       = \"us-east4\"",
        1,
    );
    assert_ne!(
        wrong_region, tfvars,
        "premise: chicago-1 sat in us-central1"
    );
    assert!(
        dev_node_guard(&wrong_region).is_err(),
        "chicago-1 in us-east4 is admitted"
    );

    // The patched guard in infrastructure.rs is this rule, and names its
    // authority; the tree's own guard is still the one-node rule.
    let guard = release.read("backend/crates/tests/qip-acceptance/tests/infrastructure.rs");
    for needle in [
        "(\"newyork-1\", \"us-east4\", false), (\"chicago-1\", \"us-central1\", true)",
        "wave1204-B85-adr-second-execution-node.md",
        "decision 33.174",
        "decision 33.354",
        "collapsed(line) == \"held = true\"",
        ".split(&format!(\"\\n  \\\"{node}\\\" = {{\"))",
    ] {
        let folded = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            folded(&guard).contains(&folded(needle)),
            "the patched infrastructure.rs guard lacks `{needle}`"
        );
    }
    let tree_guard = std::fs::read_to_string(
        repository_root().join("backend/crates/tests/qip-acceptance/tests/infrastructure.rs"),
    )
    .expect("read the tree's guard");
    assert!(
        tree_guard.contains("nodes.len() <= 1,") || tree_guard.contains("(\"chicago-1\""),
        "premise: the tree holds a guard"
    );
}

/// R12-SEC-9128 (b), decision 33.331. The token patch applies after the
/// broker patch and leaves dev's broker holding a hash line that is a
/// placeholder the module refuses, never a token; the root type admits the
/// identities; and the release step names the commands that make the token,
/// write its first secret version from standard input, and take the hash
/// that replaces the placeholder.
///
/// Mutations: put a 64-hex value in the patch's placeholder (the placeholder
/// assertion fails); drop the `gcloud secrets versions add` command from the
/// release step (the commands assertion fails).
#[test]
fn the_fabric_token_patch_leaves_a_refused_hash_placeholder_and_the_step_names_the_commands() {
    let release = Scratch::applying(&[NODE_ENABLE, EXEC_5075, FABRIC_BROKER, FABRIC_TOKEN]);
    let variables = release.read("infrastructure/terraform/variables.tf");
    assert!(
        variables
            .lines()
            .map(code)
            .any(|line| line == "identities = optional(map(string), {})"),
        "the root type does not admit event_fabric_broker.identities"
    );
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let hash = tfvars
        .lines()
        .map(code)
        .find_map(|line| {
            line.strip_prefix("\"reflex:cell-local\" = \"")
                .and_then(|rest| rest.strip_suffix('"'))
                .map(str::to_string)
        })
        .expect("dev's broker names a hash for reflex:cell-local");
    assert!(
        !(hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit())),
        "the patch commits a hash; the hash line is a release act and the patch carries only a \
         placeholder the module refuses"
    );
    let module = release.read("infrastructure/terraform/modules/event-fabric-broker/variables.tf");
    assert!(
        module.contains("can(regex(\"^[0-9a-f]{64}$\", hash))"),
        "premise: the broker module refuses anything but a sha256"
    );
    let step = release.read(RELEASE_STEP);
    for command in [
        "openssl rand -hex 32",
        "gcloud secrets versions add qip-fabric-token-newyork-1-dev",
        "--data-file=-",
        "sha256sum",
    ] {
        assert!(
            step.contains(command),
            "the release step does not name `{command}`"
        );
    }
}

/// R12-SEC-9128, decision 33.338. The node is on the Reflex VPC and the
/// broker on Fabric, and nothing joins them, so the node reaches the broker
/// only through the broker's Reflex interface. The patch enabling it applies
/// after the token patch, the root type admits `reflex_access`, and dev's
/// broker-access range is a /28 overlapping neither the node's subnet nor
/// any other range dev declares. Range overlap at plan is the broker
/// module's validation, proven by its own harness; this holds the value the
/// patch commits.
///
/// Mutations: write the range inside the node's 10.67.0.0/20 (the overlap
/// assertion fails); drop the root type's `reflex_access` (the type
/// assertion fails).
#[test]
fn the_broker_reflex_patch_applies_after_the_token_and_names_a_range_beside_the_nodes() {
    let release = Scratch::applying(&[
        NODE_ENABLE,
        EXEC_5075,
        FABRIC_BROKER,
        FABRIC_TOKEN,
        BROKER_REFLEX,
    ]);
    let variables = release.read("infrastructure/terraform/variables.tf");
    assert!(
        variables
            .lines()
            .map(code)
            .any(|line| line == "reflex_access = optional(object({"),
        "the root type does not admit event_fabric_broker.reflex_access"
    );
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let quoted = |prefix: &str| -> Vec<String> {
        tfvars
            .lines()
            .map(code)
            .filter_map(|line| {
                line.strip_prefix(prefix)
                    .and_then(|rest| rest.strip_prefix('"'))
                    .and_then(|rest| rest.strip_suffix('"'))
                    .map(str::to_string)
            })
            .collect()
    };
    // The range inside the `reflex_access` block alone: the trust zones
    // above it spell their ranges the same way.
    let lines: Vec<String> = tfvars.lines().map(code).collect();
    let access: Vec<String> = lines
        .windows(2)
        .filter(|pair| pair[0] == "reflex_access = {")
        .filter_map(|pair| {
            pair[1]
                .strip_prefix("subnet_cidr = \"")
                .and_then(|rest| rest.strip_suffix('"'))
                .map(str::to_string)
        })
        .collect();
    assert_eq!(
        access.len(),
        1,
        "dev names one broker-access range: {access:?}"
    );
    // Every other range dev declares, the node's subnet among them.
    let node_ranges: Vec<String> = quoted("subnet_cidr = ")
        .into_iter()
        .filter(|range| *range != access[0])
        .collect();
    assert!(
        node_ranges.iter().any(|range| range == "10.67.0.0/20"),
        "premise: dev's node declares its subnet: {node_ranges:?}"
    );
    let parse = |cidr: &str| -> (u32, u32) {
        let (address, prefix) = cidr.split_once('/').expect("a CIDR");
        let octets: Vec<u32> = address
            .split('.')
            .map(|octet| octet.parse().expect("an octet"))
            .collect();
        assert_eq!(octets.len(), 4, "an IPv4 address: {cidr}");
        let value = octets.iter().fold(0_u32, |acc, octet| (acc << 8) | octet);
        (value, prefix.parse().expect("a prefix"))
    };
    let (base, prefix) = parse(&access[0]);
    assert!(
        (28..=29).contains(&prefix),
        "the broker-access range is wider than a /28: {}",
        access[0]
    );
    for node in &node_ranges {
        let (node_base, node_prefix) = parse(node);
        let shorter = prefix.min(node_prefix);
        let mask = u32::MAX.checked_shl(32 - shorter).unwrap_or(0);
        assert_ne!(
            base & mask,
            node_base & mask,
            "the broker-access range {} overlaps dev's {node}",
            access[0]
        );
    }
    let step = release.read(RELEASE_STEP);
    assert!(
        step.contains("wave1204-B23-R12-SEC-9128-broker-reflex-access-protected.patch"),
        "the release step does not order the Reflex patch"
    );
}

// --- R12-SEC-9128, round 53: the broker's Reflex address as the release
// --- derives it (decision 33.338).

/// Every dotted-quad IPv4 address a text names, in order. A range's network
/// address (`a.b.c.d/n`, n at most 32) is left out; a port or a path after an
/// address (`:9200`, `/9200`) keeps it an address.
fn named_ipv4_addresses(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(|c: char| c.is_ascii_digit()) {
        let tail = &rest[start..];
        let end = tail
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(tail.len());
        let candidate = tail[..end].trim_end_matches('.');
        let after = &tail[end..];
        rest = after;
        let octets: Vec<&str> = candidate.split('.').collect();
        if octets.len() != 4 || octets.iter().any(|octet| octet.parse::<u8>().is_err()) {
            continue;
        }
        let prefix = after
            .strip_prefix('/')
            .map(|path| {
                path.chars()
                    .take_while(char::is_ascii_digit)
                    .collect::<String>()
            })
            .and_then(|digits| digits.parse::<u32>().ok());
        if prefix.is_some_and(|bits| bits <= 32) {
            continue;
        }
        found.push(candidate.to_string());
    }
    found
}

/// Terraform's `cidrhost(range, host)` for an IPv4 range: `None` when the
/// range is malformed, not aligned to its prefix, or too small for `host`.
fn reflex_cidr_host(range: &str, host: u32) -> Option<String> {
    let (network, bits) = range.split_once('/')?;
    let octets: Vec<u32> = network
        .split('.')
        .map(|octet| octet.parse::<u8>().ok().map(u32::from))
        .collect::<Option<_>>()?;
    if octets.len() != 4 {
        return None;
    }
    let network = octets.iter().fold(0u32, |acc, octet| (acc << 8) | octet);
    let bits: u32 = bits.parse().ok().filter(|bits| *bits <= 32)?;
    let size = 1u64 << (32 - bits);
    if u64::from(host) >= size || u64::from(network) % size != 0 {
        return None;
    }
    let value = network + host;
    Some(format!(
        "{}.{}.{}.{}",
        value >> 24,
        (value >> 16) & 0xff,
        (value >> 8) & 0xff,
        value & 0xff
    ))
}

/// R12-SEC-9128, round 53 (decision 33.338). The round-53 callers reader
/// found step 3 running the evidence from the node at `10.0.36.10:9200`, the
/// broker's Fabric address, while under 33.338 the node is on Reflex with
/// one egress rule, the broker's Reflex `/32`, so the run as written cannot
/// connect. The address the node can route to is the broker's Reflex
/// address, and the release step had it from memory: nothing held the
/// `10.67.16.10` it names to the range the reflex-access patch commits.
///
/// This applies the release patches in order, reads dev's
/// `event_fabric_broker.reflex_access.subnet_cidr` from the result, takes
/// the host offset `fabric.tf` gives the first broker (the one whose
/// address the node's fabric URL is built from), computes the address as
/// `cidrhost` would, and requires the section to agree with it everywhere:
/// each `cidrhost("range", n)` it states, each address it names inside the
/// range, and each `QIP_FABRIC_URL` it names, with the root's broker port.
///
/// It does not hold the run's `--connect` to that address. When this was
/// written the broker did not listen there. Since round 53's second pass it
/// does, and the `--connect` clause is
/// `every_node_side_connection_in_the_release_step_reaches_the_brokers_reflex_address`
/// at the end of this file, which also reads the `cidrhost` and
/// `QIP_FABRIC_URL` spellings this test's own readers miss.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte: the step's
/// metadata line prints `10.67.16.11` (fails at "derives"); the computed
/// host offset plus one (fails at "derives"); the item-6 fabric URL on port
/// 9201 (fails at "fabric URL"); the stated `cidrhost` range `10.67.32.0/28`
/// (fails at "range"); the stated derivation removed (the premise fires).
#[test]
fn the_release_step_names_the_brokers_reflex_address_as_the_patched_dev_tfvars_derive_it() {
    let release = Scratch::applying(&[
        NODE_ENABLE,
        EXEC_5075,
        FABRIC_BROKER,
        FABRIC_TOKEN,
        BROKER_REFLEX,
    ]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let broker = tfvars_block(&tfvars, "event_fabric_broker = {")
        .expect("premise: the released dev tfvars declare the broker");
    let access = tfvars_block(&broker, "reflex_access = {")
        .expect("premise: the released dev broker enables its Reflex interface");
    let range = tfvars_value(&access, "subnet_cidr")
        .expect("premise: the released reflex_access names its range");

    // The root's derivation, read rather than restated: each broker's Reflex
    // address is host `offset + index` of the range, the internal address is
    // index 0, and the node's URL is built from that entry on the root's port.
    let fabric: Vec<String> = release
        .read("infrastructure/terraform/fabric.tf")
        .lines()
        .map(code)
        .collect();
    assert!(
        fabric.iter().any(|line| line
            == "for index, address in concat([var.event_fabric_broker.internal_address], \
                var.event_fabric_broker.additional_addresses) :"),
        "premise: fabric.tf indexes the brokers from the internal address"
    );
    let offset: u32 = fabric
        .iter()
        .find_map(|line| {
            line.strip_prefix("address => cidrhost(local.fabric_reflex.subnet_cidr, ")
                .and_then(|rest| rest.strip_suffix(" + index)"))
                .and_then(|offset| offset.parse().ok())
        })
        .expect("premise: fabric.tf derives each broker's Reflex address with cidrhost");
    assert!(
        fabric.iter().any(|line| line.contains(
            "\"https://${local.fabric_reflex_addresses[var.event_fabric_broker.internal_address]}\
             :${local.fabric_broker_port}\""
        )),
        "premise: the node's fabric URL is built from the internal address's Reflex entry"
    );
    let port = fabric
        .iter()
        .find_map(|line| {
            line.strip_prefix("fabric_broker_port = ")
                .map(str::to_string)
        })
        .expect("premise: fabric.tf names the broker port once");
    let address = reflex_cidr_host(&range, offset)
        .unwrap_or_else(|| panic!("host {offset} of {range} is not an address in it"));

    let section = release_section("## R12-SEC-9128");
    let derivations: Vec<(String, String)> = section
        .split("cidrhost(\"")
        .skip(1)
        .filter_map(|rest| {
            let (stated, tail) = rest.split_once("\", ")?;
            let host = tail.split(')').next()?;
            Some((stated.to_string(), host.trim().to_string()))
        })
        .collect();
    assert!(
        !derivations.is_empty(),
        "premise: the release step derives the broker's Reflex address from the range"
    );
    for (stated, host) in &derivations {
        assert_eq!(
            stated, &range,
            "the release step derives the Reflex address from a range the release does not \
             commit"
        );
        assert_eq!(
            host,
            &offset.to_string(),
            "the release step takes a host of the range fabric.tf does not"
        );
    }

    let named: Vec<String> = named_ipv4_addresses(&section)
        .into_iter()
        .filter(|named| in_cidr(named, &range))
        .collect();
    assert!(
        !named.is_empty(),
        "premise: the release step names an address in the broker-access range {range}"
    );
    for named in &named {
        assert_eq!(
            named, &address,
            "the release step names {named} in {range}; the release derives the broker's \
             Reflex address as host {offset}, {address}"
        );
    }

    let urls: Vec<String> = section
        .split("QIP_FABRIC_URL=https://")
        .skip(1)
        .map(|rest| {
            rest.split(|c: char| c == '`' || c.is_whitespace())
                .next()
                .unwrap_or("")
                .to_string()
        })
        .collect();
    assert!(
        !urls.is_empty(),
        "premise: the release step names the node's fabric URL"
    );
    for url in &urls {
        assert_eq!(
            url,
            &format!("{address}:{port}"),
            "the release step's fabric URL is not the one the root builds"
        );
    }
}

// --- R12-SEC-9128, round 53 pass 2: the node connects where the broker
// --- listens (decision 33.338).

/// The release patches through the broker's Reflex interface, in the release
/// step's order.
const REFLEX_RELEASE: [&str; 5] = [
    NODE_ENABLE,
    EXEC_5075,
    FABRIC_BROKER,
    FABRIC_TOKEN,
    BROKER_REFLEX,
];
const BROKER_TEMPLATE: &str =
    "infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl";
const BROKER_MAIN: &str = "infrastructure/terraform/modules/event-fabric-broker/main.tf";
const FABRICD_CONFIG: &str = "backend/crates/apps/qip-fabricd/src/config.rs";
const FABRICD_LIB: &str = "backend/crates/apps/qip-fabricd/src/lib.rs";

/// The broker's Reflex address as the release derives it: dev's
/// `event_fabric_broker.reflex_access.subnet_cidr` after the release patches,
/// host `offset` of it where `offset` is what `fabric.tf` gives the first
/// broker (the one the node's fabric URL is built from), and the root's
/// broker port.
struct ReflexDerivation {
    range: String,
    offset: u32,
    address: String,
    port: String,
}

/// [`ReflexDerivation`] read from `release`, every step a premise: the root's
/// derivation is read rather than restated, as
/// `the_release_step_names_the_brokers_reflex_address_as_the_patched_dev_tfvars_derive_it`
/// reads it, and the port is the one the root hands the broker module.
fn reflex_derivation(release: &Scratch) -> ReflexDerivation {
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let broker = tfvars_block(&tfvars, "event_fabric_broker = {")
        .expect("premise: the released dev tfvars declare the broker");
    let access = tfvars_block(&broker, "reflex_access = {")
        .expect("premise: the released dev broker enables its Reflex interface");
    let range = tfvars_value(&access, "subnet_cidr")
        .expect("premise: the released reflex_access names its range");
    let fabric: Vec<String> = release
        .read("infrastructure/terraform/fabric.tf")
        .lines()
        .map(code)
        .collect();
    assert!(
        fabric.iter().any(|line| line
            == "for index, address in concat([var.event_fabric_broker.internal_address], \
                var.event_fabric_broker.additional_addresses) :"),
        "premise: fabric.tf indexes the brokers from the internal address"
    );
    let offset: u32 = fabric
        .iter()
        .find_map(|line| {
            line.strip_prefix("address => cidrhost(local.fabric_reflex.subnet_cidr, ")
                .and_then(|rest| rest.strip_suffix(" + index)"))
                .and_then(|offset| offset.parse().ok())
        })
        .expect("premise: fabric.tf derives each broker's Reflex address with cidrhost");
    assert!(
        fabric
            .iter()
            .any(|line| line == "addresses = local.fabric_reflex_addresses"),
        "premise: the root hands the broker module the addresses it derives"
    );
    assert!(
        fabric
            .iter()
            .any(|line| line == "broker_port = local.fabric_broker_port"),
        "premise: the root hands the broker module the port it builds the node's URL with"
    );
    let port = fabric
        .iter()
        .find_map(|line| {
            line.strip_prefix("fabric_broker_port = ")
                .map(str::to_string)
        })
        .expect("premise: fabric.tf names the broker port once");
    let address = reflex_cidr_host(&range, offset)
        .unwrap_or_else(|| panic!("host {offset} of {range} is not an address in it"));
    ReflexDerivation {
        range,
        offset,
        address,
        port,
    }
}

/// Whether `line` assigns the shell variable `name` (`name=` not preceded by
/// a character that would make it part of a longer name or an expansion).
fn assigns(line: &str, name: &str) -> bool {
    let needle = format!("{name}=");
    line.match_indices(&needle).any(|(at, _)| {
        line[..at].chars().next_back().is_none_or(|before| {
            !(before.is_ascii_alphanumeric() || before == '_' || before == '$')
        })
    })
}

/// Whether `line` names the shell variable `name` as a whole word.
fn names_variable(line: &str, name: &str) -> bool {
    line.match_indices(name).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + name.len()..].chars().next();
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        !before.is_some_and(word) && !after.is_some_and(word)
    })
}

/// The `%{ if }` conditions each line of a Terraform template sits under,
/// innermost last; a line in an `%{ else }` branch carries the condition
/// negated with a leading `!`. Directive lines carry the stack as it was
/// before them.
fn template_conditions(template: &str) -> Result<Vec<Vec<String>>, String> {
    let mut stack: Vec<String> = Vec::new();
    let mut under = Vec::new();
    for line in template.lines() {
        under.push(stack.clone());
        let Some(directive) = line.trim().strip_prefix("%{") else {
            continue;
        };
        let directive = directive.trim_end_matches('}').trim_end_matches('~').trim();
        if let Some(condition) = directive.strip_prefix("if ") {
            stack.push(condition.trim().to_string());
        } else if directive == "else" {
            let top = stack
                .pop()
                .ok_or_else(|| format!("an else with no if: {line}"))?;
            stack.push(format!("!{top}"));
        } else if directive == "endif" {
            stack
                .pop()
                .ok_or_else(|| format!("an endif with no if: {line}"))?;
        }
    }
    if stack.is_empty() {
        Ok(under)
    } else {
        Err(format!("the template leaves {stack:?} open"))
    }
}

/// What the broker's template and module open on the Reflex interface, or
/// why they open nothing there. The listener is a line
/// `QIP_EVENT_FABRIC_LISTEN_REFLEX=$<v>:${broker_port}`, the variable the
/// broker's `qip-fabricd` binds (`config::LISTEN_REFLEX`, read in `lib.rs`);
/// `<v>` is assigned once, from the metadata server's
/// `network-interfaces/1/ip`, with a failed read stopping the script; every
/// line naming the second interface, `<v>` or the listener sits under the
/// template's `%{ if reflex_access }` and nowhere else, `reflex_access` being
/// what the module passes as `var.reflex_access != null`; the Fabric
/// listener is still written unconditionally; and the broker's second
/// interface, in the instance the module builds, is on
/// `google_compute_address.reflex_access`, whose address is the root's
/// `reflex_access.addresses` entry.
fn reflex_listener_findings(
    template: &str,
    main: &str,
    config: &str,
    lib: &str,
) -> Result<(), String> {
    let listeners: Vec<&str> = template
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("QIP_EVENT_FABRIC_LISTEN_REFLEX="))
        .collect();
    let [listener] = listeners.as_slice() else {
        return Err(format!(
            "the broker's template writes {} QIP_EVENT_FABRIC_LISTEN_REFLEX lines; the Reflex \
             listener is one: {listeners:?}",
            listeners.len()
        ));
    };
    let variable = listener
        .strip_prefix("QIP_EVENT_FABRIC_LISTEN_REFLEX=$")
        .and_then(|rest| rest.strip_suffix(":${broker_port}"))
        .filter(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        .ok_or_else(|| {
            format!("the Reflex listener is not a shell variable on the broker port: {listener}")
        })?;

    let logical: Vec<String> = template
        .replace("\\\n", " ")
        .lines()
        .map(str::to_string)
        .collect();
    let assignments: Vec<usize> = (0..logical.len())
        .filter(|&index| assigns(&logical[index], variable))
        .collect();
    let [assignment] = assignments.as_slice() else {
        return Err(format!(
            "${variable} is assigned {} times in the broker's template; the Reflex listener's \
             address is read once",
            assignments.len()
        ));
    };
    let read = logical[*assignment].trim();
    if !read.contains(
        "http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/ip)\"",
    ) {
        return Err(format!(
            "${variable} is not read from the broker's second interface \
             (network-interfaces/1): {read}"
        ));
    }
    if !(read.starts_with(&format!("if ! {variable}=\"$(curl ")) && read.ends_with("; then")) {
        return Err(format!(
            "a failed read of ${variable} does not stop the broker's script: {read}"
        ));
    }
    let stops = logical[assignment + 1..]
        .iter()
        .map(|line| line.trim())
        .take_while(|line| *line != "fi")
        .any(|line| line == "exit 1");
    if !stops {
        return Err(format!(
            "the branch for a failed read of ${variable} does not exit 1"
        ));
    }

    let conditions = template_conditions(template)?;
    let mut guarded = 0;
    for (line, under) in template.lines().zip(&conditions) {
        if line.trim().starts_with("%{") {
            continue;
        }
        let reflex = line.contains("network-interfaces/1")
            || line.contains("QIP_EVENT_FABRIC_LISTEN_REFLEX")
            || names_variable(line, variable);
        if !reflex {
            continue;
        }
        if !under.iter().any(|condition| condition == "reflex_access") {
            return Err(format!(
                "a line of the broker's template reads or opens the Reflex interface outside \
                 `%{{ if reflex_access }}`, so a broker with no second interface would run it: \
                 {line} (under {under:?})"
            ));
        }
        guarded += 1;
    }
    if guarded < 2 {
        return Err(format!(
            "premise: the read and the listener both sit under reflex_access ({guarded} lines)"
        ));
    }
    let fabric_listener = template
        .lines()
        .zip(&conditions)
        .find(|(line, _)| line.trim() == "QIP_EVENT_FABRIC_LISTEN=$internal_ip:${broker_port}");
    match fabric_listener {
        Some((_, under)) if under.is_empty() => {}
        Some((_, under)) => {
            return Err(format!(
                "the broker's Fabric listener is written only under {under:?}"
            ));
        }
        None => return Err("the broker's Fabric listener line changed or is gone".to_string()),
    }

    let main_lines: Vec<String> = main.lines().map(code).collect();
    if !main_lines
        .iter()
        .any(|line| line == "reflex_access = var.reflex_access != null")
    {
        return Err(
            "the broker module does not hand its template reflex_access as \
             `var.reflex_access != null`"
                .to_string(),
        );
    }
    let instance = tfvars_block(
        main,
        "resource \"google_compute_instance_from_template\" \"event_fabric_broker\" {",
    )
    .ok_or("premise: the broker module declares its instances")?;
    let interfaces: Vec<&str> = instance
        .lines()
        .filter(|line| *line == "network_interface {" || *line == "dynamic \"network_interface\" {")
        .collect();
    // The Reflex interface stays the second. Decision 33.492 adds the service
    // network's as a third, after it, so the nodes' URL (which names the second)
    // is unmoved; a fourth, or a service interface before Reflex, is refused.
    let two = ["network_interface {", "dynamic \"network_interface\" {"];
    let three = [
        "network_interface {",
        "dynamic \"network_interface\" {",
        "dynamic \"network_interface\" {",
    ];
    if interfaces != two && interfaces != three {
        return Err(format!(
            "the broker's Reflex interface is not its second (network-interfaces/1): \
             {interfaces:?}"
        ));
    }
    if interfaces.len() == 3 {
        let third = instance
            .match_indices("dynamic \"network_interface\" {")
            .nth(1)
            .map(|(at, _)| &instance[at..])
            .unwrap_or("");
        if !third.contains("google_compute_subnetwork.service_access[0].id") {
            return Err(
                "the broker's third interface is not the service network's subnet".to_string(),
            );
        }
    }
    let second = tfvars_block(&instance, "dynamic \"network_interface\" {")
        .ok_or("premise: the instance's dynamic interface has a body")?;
    if !second
        .lines()
        .any(|line| line == "network_ip = google_compute_address.reflex_access[each.value].address")
    {
        return Err(format!(
            "the broker's second interface is not on its reserved Reflex address: {second}"
        ));
    }
    let reserved = tfvars_block(
        main,
        "resource \"google_compute_address\" \"reflex_access\" {",
    )
    .ok_or("premise: the broker module reserves its Reflex addresses")?;
    if !reserved
        .lines()
        .any(|line| line == "address = var.reflex_access.addresses[each.value]")
    {
        return Err(format!(
            "the broker's reserved Reflex address is not the root's entry: {reserved}"
        ));
    }

    if !config.contains("pub const LISTEN_REFLEX: &str = \"QIP_EVENT_FABRIC_LISTEN_REFLEX\";") {
        return Err(
            "qip-fabricd reads no QIP_EVENT_FABRIC_LISTEN_REFLEX, so the line opens nothing"
                .to_string(),
        );
    }
    if !lib.contains("config.reflex_listen") {
        return Err("qip-fabricd parses the Reflex listener and binds nothing on it".to_string());
    }
    Ok(())
}

/// The listener the broker's template opens on the Reflex interface, as
/// `address:port` with the address the release derives, or why it opens
/// none. `every_evidence_run_in_the_release_step_names_a_listener_a_template_opens`
/// adds it to the listeners a `--connect` may name.
fn brokers_reflex_listener() -> Result<String, String> {
    let release = Scratch::applying(&REFLEX_RELEASE);
    let derived = reflex_derivation(&release);
    reflex_listener_findings(
        &release.read(BROKER_TEMPLATE),
        &release.read(BROKER_MAIN),
        &release.read(FABRICD_CONFIG),
        &release.read(FABRICD_LIB),
    )
    .map(|()| format!("{}:{}", derived.address, derived.port))
}

/// Every connection a text makes, as `(how, host:port)`: each `--connect`
/// value, spaced (`--connect host:port`, the value on the same line or the
/// next) or joined (`--connect=host:port`), and each bash
/// `/dev/tcp/host/port`. A `--connect` followed by anything else (a closing
/// backtick, a hyphen) is a mention of the flag, not a connection. A value
/// runs to the first whitespace, backtick, quote, parenthesis, `;` or `|`,
/// after one opening quote or backtick is dropped; an empty one is returned
/// as empty, so a caller refuses it rather than skipping it.
///
/// Since round 53's third pass it also reads the spellings
/// [`command_connection_targets`] reads (`openssl s_client -connect`, `nc`,
/// and `curl` and `wget` URLs) and every `QIP_FABRIC_URL` value
/// [`fabric_url_values`] reads, as the URL's `host:port`. A pass that read
/// two spellings let a node-side `nc -z 10.0.36.10 9200` or a fabric URL at
/// the Fabric address through unread.
///
/// The review of that pass found the `curl` and `wget` reader still blind to
/// an address with no scheme (`curl -fsS 10.0.36.10:9200/`, which both
/// tools take as `http`) and to `curl --connect-to` and `--resolve`, which
/// send the connection somewhere other than the URL names; `telnet`,
/// `socat`'s `TCP:` and the `name`/`value` form of an environment entry
/// unread; and prose such as "To curl it, read https://…" refused as a
/// connection. Each is now read, and prose is read as
/// [`command_arguments`] says.
fn connection_targets(text: &str) -> Vec<(&'static str, String)> {
    let mut found = flag_connection_targets(text);
    found.extend(command_connection_targets(text));
    for url in fabric_url_values(text) {
        let target = url_target(&url).unwrap_or(url);
        found.push(("QIP_FABRIC_URL", target));
    }
    found
}

/// The two spellings round 53's second pass read: `--connect` and
/// `/dev/tcp`. See [`connection_targets`].
fn flag_connection_targets(text: &str) -> Vec<(&'static str, String)> {
    let token = |rest: &str| -> String {
        let rest = rest.strip_prefix(['"', '\'', '`']).unwrap_or(rest);
        rest.chars()
            .take_while(|c| {
                !(c.is_whitespace() || matches!(c, '`' | '"' | '\'' | '(' | ')' | ';' | '|'))
            })
            .collect()
    };
    let mut found = Vec::new();
    for (at, flag) in text.match_indices("--connect") {
        let rest = &text[at + flag.len()..];
        if let Some(joined) = rest.strip_prefix('=') {
            found.push(("--connect=", token(joined)));
        } else if rest.starts_with(char::is_whitespace) {
            found.push(("--connect", token(rest.trim_start())));
        }
    }
    for (at, device) in text.match_indices("/dev/tcp/") {
        let rest = &text[at + device.len()..];
        let (host, port) = rest.split_once('/').unwrap_or((rest, ""));
        let port: String = port.chars().take_while(char::is_ascii_digit).collect();
        found.push(("/dev/tcp", format!("{host}:{port}")));
    }
    found
}

/// Whether a command word starting at byte `at` of `text` starts a command:
/// at the start of the text, or after whitespace, a backtick, a quote, `(`,
/// `;`, `|` or `&`, or after a path to it (`/usr/bin/curl`, `./nc`,
/// `$HOME/bin/curl`): one word of path characters ending in `/` that itself
/// starts there. `sync` and `once` do not hold an `nc`, and a URL's path
/// (`https://host/curl`) is not a path to a tool, its word holding a `:`.
/// A `sudo` or `env` before the command needs nothing of its own: the tool
/// after it starts after whitespace. The review of round 53's third pass
/// rework found `/usr/bin/curl -fsS https://10.0.36.10:9200/` and
/// `sudo /bin/nc -z 10.0.36.10 9200` read as no command at all.
fn starts_a_command(text: &str, at: usize) -> bool {
    let boundary = |before: Option<char>| {
        before.is_none_or(|before| {
            before.is_whitespace() || matches!(before, '`' | '"' | '\'' | '(' | ';' | '|' | '&')
        })
    };
    let before = &text[..at];
    if !before.ends_with('/') {
        return boundary(before.chars().next_back());
    }
    let path_character = |c: char| {
        c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '~' | '$' | '{' | '}')
    };
    let path = before.len()
        - before
            .chars()
            .rev()
            .take_while(|&c| path_character(c))
            .map(char::len_utf8)
            .sum::<usize>();
    boundary(before[..path].chars().next_back())
}

/// The rest of a command whose arguments begin at `rest`: up to the first
/// backtick, `;`, `|`, `&`, `)` or blank line. A single newline is
/// whitespace, so a command wrapped across two lines of prose is read whole.
fn command_extent(rest: &str) -> &str {
    let end = rest
        .char_indices()
        .find(|&(at, c)| matches!(c, '`' | ';' | '|' | '&' | ')') || rest[at..].starts_with("\n\n"))
        .map_or(rest.len(), |(at, _)| at);
    &rest[..end]
}

/// A URL's `host:port`, the scheme's port when it names none (443 for
/// `https`, 80 for `http`), or `None` for a value that is not an `http` or
/// `https` URL.
fn url_target(url: &str) -> Option<String> {
    let (rest, port) = if let Some(rest) = url.strip_prefix("https://") {
        (rest, "443")
    } else if let Some(rest) = url.strip_prefix("http://") {
        (rest, "80")
    } else {
        return None;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    Some(if authority.contains(':') {
        authority.to_string()
    } else {
        format!("{authority}:{port}")
    })
}

/// The Compute Engine metadata server, which every guest reaches on a
/// link-local address without a route on either VPC. A `curl` to it is a
/// read of the machine's own settings, not a connection the node's egress
/// rule or the Reflex partition decides; step 3's broker-side read of
/// `network-interfaces/1/ip` is one.
const METADATA_HOSTS: [&str; 2] = ["metadata.google.internal", "169.254.169.254"];

/// The `nc` options that take a value (OpenBSD netcat's), so `nc -w 5 host
/// port` reads `host port` and not `5 host`.
const NC_VALUE_OPTIONS: &str = "IiMmOPpqsTVWwXx";

/// The `telnet` options that take a value (`-b address`, `-e char`,
/// `-l user`, `-n file`, `-k realm`, `-X type`), so `telnet -l x host port`
/// reads `host port`.
const TELNET_VALUE_OPTIONS: &str = "beklnX";

/// The `socat` address types that open a TCP connection, compared without
/// case, each followed by `host:port` and then `,`-separated options.
const SOCAT_CONNECTING: [&str; 9] = [
    "TCP:",
    "TCP4:",
    "TCP6:",
    "TCP-CONNECT:",
    "TCP4-CONNECT:",
    "TCP6-CONNECT:",
    "OPENSSL:",
    "OPENSSL-CONNECT:",
    "SSL:",
];

/// Whether `text` is a dotted-quad IPv4 address.
fn dotted_quad(text: &str) -> bool {
    let octets: Vec<&str> = text.split('.').collect();
    octets.len() == 4
        && octets.iter().all(|octet| {
            !octet.is_empty()
                && octet.len() <= 3
                && octet.chars().all(|c| c.is_ascii_digit())
                && octet.parse::<u8>().is_ok()
        })
}

/// The host of a `host:port` target: a bracketed IPv6 address with its
/// brackets, or what comes before the last `:`.
fn target_host(target: &str) -> &str {
    if target.starts_with('[') {
        return target.split_inclusive(']').next().unwrap_or(target);
    }
    target.rsplit_once(':').map_or(target, |(host, _)| host)
}

/// Whether a target is on the machine the command runs on: the metadata
/// server ([`METADATA_HOSTS`]) or loopback (`localhost`, `127.0.0.0/8` as a
/// dotted quad, `[::1]`). Neither leaves the machine, so neither is a
/// connection the node's egress rule or the Reflex partition decides, on
/// whichever machine a step runs it: the broker-side metadata read in step
/// 3, or a loopback health check on either machine. `127.0.0.1.nip.io` is a
/// name, not a loopback address, and is not excepted.
fn machine_local(target: &str) -> bool {
    let host = target_host(target);
    METADATA_HOSTS.contains(&host)
        || host == "localhost"
        || host == "[::1]"
        || (dotted_quad(host) && host.starts_with("127."))
}

/// Whether a token is shaped like a host: a bracketed IPv6 address, or a
/// name of letters, digits, `.` and `-` holding at least one `.`, or
/// `localhost`. A single label (`it`, `is`, `user`) is not, so prose and a
/// `user:1234` credential are not read as places.
fn host_shaped(host: &str) -> bool {
    (host.starts_with('[') && host.ends_with(']') && host.len() > 2)
        || host == "localhost"
        || (host.contains('.')
            && !host.starts_with('.')
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')))
}

/// The authority of a URL's remainder or of a scheme-less address: up to the
/// first `/`, `?` or `#`, without any `user@`.
fn authority_of(rest: &str) -> &str {
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host)
}

/// What a `curl` or `wget` argument connects to, when it names a place:
///
/// - a URL of any scheme, as its `host:port`, the port 80 or 443 for `http`
///   or `https` when it names none and empty for another scheme with none,
///   so a caller refuses it rather than guessing;
/// - a `host:port`, with an optional path, user or query, the host being
///   [`host_shaped`] and the port digits: both tools take an address with no
///   scheme as `http`, so `curl -fsS 10.0.36.10:9200/` connects there;
/// - a dotted-quad IPv4 address with no port, at 80, `http`'s port.
///
/// Anything else (an option, a file path, a header word, `user:1234`) is not
/// a place. A portless name with no scheme (`broker.internal/x`) is not read
/// either: it cannot be told from a relative file an option takes, and its
/// port, 80, is not the broker's.
fn curl_argument_target(token: &str) -> Option<String> {
    let port_or = |authority: &str, default: &str| -> String {
        let after_host = if authority.starts_with('[') {
            authority.split_once(']').map_or("", |(_, rest)| rest)
        } else {
            authority
        };
        if after_host.contains(':') {
            authority.to_string()
        } else {
            format!("{authority}:{default}")
        }
    };
    if let Some((scheme, rest)) = token.split_once("://") {
        let scheme_shaped = !scheme.is_empty()
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        if !scheme_shaped {
            return None;
        }
        let default = match scheme.to_ascii_lowercase().as_str() {
            "https" => "443",
            "http" => "80",
            _ => "",
        };
        return Some(port_or(authority_of(rest), default));
    }
    let authority = authority_of(token);
    if let Some((host, port)) = authority.rsplit_once(':') {
        let port_shaped = !port.is_empty() && port.chars().all(|c| c.is_ascii_digit());
        return (host_shaped(host) && port_shaped).then(|| authority.to_string());
    }
    dotted_quad(authority).then(|| format!("{authority}:80"))
}

/// The `curl` options whose value is where the connection goes, spaced
/// (`--proxy host:port`) or joined (`--proxy=host:port`); `-x` also joined
/// with no `=` (`-xhost:port`). A proxy is where curl connects, whatever the
/// URL names: the review of round 53's third pass rework found
/// `curl --proxy=http://10.0.36.10:9200 https://10.67.16.10:9200/` and
/// `curl --url=https://10.0.36.10:9200/` passing, a joined option being
/// skipped as an option. A value that names no place is returned whole, so
/// a caller refuses it rather than skipping it.
const CURL_ADDRESS_OPTIONS: [&str; 9] = [
    "--proxy",
    "--preproxy",
    "--proxy1.0",
    "--socks4",
    "--socks4a",
    "--socks5",
    "--socks5-hostname",
    "--url",
    "-x",
];

/// `value` split on the `:` that are outside brackets, so an IPv6 address
/// in `[…]` stays one field.
fn colon_fields(value: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut depth = 0_i32;
    for c in value.chars() {
        match c {
            '[' => depth += 1,
            ']' => depth -= 1,
            ':' if depth == 0 => {
                fields.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(field) = fields.last_mut() {
            field.push(c);
        }
    }
    fields
}

/// Where `curl --connect-to HOST1:PORT1:HOST2:PORT2` connects: `HOST2:PORT2`,
/// each part `HOST1`'s or `PORT1`'s when empty. A value that is not four
/// fields is returned whole, so a caller refuses it rather than skipping it.
fn connect_to_target(value: &str) -> String {
    let fields = colon_fields(value);
    let [host1, port1, host2, port2] = fields.as_slice() else {
        return value.to_string();
    };
    let host = if host2.is_empty() { host1 } else { host2 };
    let port = if port2.is_empty() { port1 } else { port2 };
    format!("{host}:{port}")
}

/// Where `curl --resolve [+]HOST:PORT:ADDR[,ADDR]…` connects: each `ADDR`
/// at `PORT`. A removal (`-HOST:PORT`) adds no address and names nothing. A
/// value with no address field is returned whole, so a caller refuses it.
fn resolve_targets(value: &str) -> Vec<String> {
    if value.starts_with('-') {
        return Vec::new();
    }
    let value = value.strip_prefix('+').unwrap_or(value);
    let fields = colon_fields(value);
    let [_, port, addresses @ ..] = fields.as_slice() else {
        return vec![value.to_string()];
    };
    if addresses.is_empty() {
        return vec![value.to_string()];
    }
    addresses
        .join(":")
        .split(',')
        .map(|address| format!("{address}:{port}"))
        .collect()
}

/// The pieces of a markdown text a command can be written in, each with
/// whether it is prose: every inline code span (the text between two
/// backtick runs of one length), every line of a fenced block (```` ``` ````
/// or `~~~`) with its backslash continuations joined, and last the prose
/// left over, where each span stands as one backtick and each block as a
/// blank line, so that no command read in prose runs into code.
fn command_pieces(text: &str) -> Vec<(String, bool)> {
    let mut pieces = Vec::new();
    let mut prose = String::new();
    let mut fence: Option<&str> = None;
    let mut block = String::new();
    fn close_block(block: &mut String, pieces: &mut Vec<(String, bool)>) {
        for line in block.replace("\\\n", " ").lines() {
            pieces.push((line.to_string(), false));
        }
        block.clear();
    }
    for line in text.split_inclusive('\n') {
        let marker = line.trim_start();
        match fence {
            Some(opened) if marker.starts_with(opened) => {
                close_block(&mut block, &mut pieces);
                fence = None;
                prose.push_str("\n\n");
            }
            Some(_) => block.push_str(line),
            None if marker.starts_with("```") || marker.starts_with("~~~") => {
                fence = Some(&marker[..3]);
                prose.push_str("\n\n");
            }
            None => prose.push_str(line),
        }
    }
    close_block(&mut block, &mut pieces);

    let mut left = String::new();
    let mut rest = prose.as_str();
    while let Some(open) = rest.find('`') {
        left.push_str(&rest[..open]);
        let run = rest[open..].bytes().take_while(|&b| b == b'`').count();
        let after = &rest[open + run..];
        let mut search = 0;
        let mut close = None;
        while let Some(found) = after[search..].find('`') {
            let at = search + found;
            let length = after[at..].bytes().take_while(|&b| b == b'`').count();
            if length == run {
                close = Some(at);
                break;
            }
            search = at + length;
        }
        match close {
            Some(at) => {
                pieces.push((after[..at].to_string(), false));
                left.push('`');
                rest = &after[at + run..];
            }
            None => {
                left.push_str(&rest[open..open + run]);
                rest = after;
            }
        }
    }
    left.push_str(rest);
    pieces.push((left, true));
    pieces
}

/// The arguments of a command named at byte `at` of `piece`, or `None` when
/// the name is a mention: inside a longer word, or followed by anything but
/// whitespace (`` `nc` ``, `s_client` before a backtick). In code the
/// arguments run to the end of the command ([`command_extent`]). In prose
/// they also stop at the first `,` or `.` before whitespace, the end of a
/// clause, and they are a command only when the first is an option or
/// shaped like a place ([`curl_argument_target`] or [`host_shaped`]):
/// "To curl it, read https://…" names a tool and then a link, and is a
/// sentence, not a connection.
fn command_arguments(piece: &str, prose: bool, at: usize, word: &str) -> Option<String> {
    let rest = &piece[at + word.len()..];
    if !starts_a_command(piece, at) || !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let extent = command_extent(rest);
    if !prose {
        return Some(extent.to_string());
    }
    let clause_end = extent
        .char_indices()
        .find(|&(index, c)| {
            matches!(c, ',' | '.')
                && extent[index + 1..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace)
        })
        .map_or(extent.len(), |(index, _)| index);
    let clause = &extent[..clause_end];
    let first = clause.split_whitespace().next()?;
    let first = first.trim_matches(['"', '\'']);
    (first.starts_with('-') || curl_argument_target(first).is_some() || host_shaped(first))
        .then(|| clause.to_string())
}

/// The connections a text makes through a tool rather than a flag, read in
/// each code span and fenced line in full and in prose as
/// [`command_arguments`] says, every tool across every piece before the
/// next tool:
///
/// - `openssl s_client -connect host:port` (or `-connect=host:port`). An
///   `s_client` with no `-connect` connects to `localhost:4433` and is
///   returned with an empty target, so a caller refuses it.
/// - `nc host port`, `ncat` and `netcat` alike, whatever options come first
///   (`nc -z host port`, `nc -zv -w 5 host port`). A missing host or port is
///   returned empty.
/// - in a `curl` or `wget` command, every argument that names a place
///   ([`curl_argument_target`]: a URL, a scheme-less `host:port`, a bare
///   IPv4 address), and the address `--connect-to` or `--resolve` (spaced or
///   with `=`) sends the connection to ([`connect_to_target`],
///   [`resolve_targets`]).
/// - `telnet host [port]`, at 23 when no port is named.
/// - each `socat` address of a connecting type ([`SOCAT_CONNECTING`]).
///
/// A target on the machine itself ([`machine_local`]) is not returned.
fn command_connection_targets(text: &str) -> Vec<(&'static str, String)> {
    let unquote = |token: &str| token.trim_matches(['"', '\'']).to_string();
    let pieces = command_pieces(text);
    let mut found = Vec::new();
    for (piece, prose) in &pieces {
        for (at, word) in piece.match_indices("s_client") {
            let Some(arguments) = command_arguments(piece, *prose, at, word) else {
                continue;
            };
            let mut tokens = arguments.split_whitespace();
            let mut target = String::new();
            while let Some(token) = tokens.next() {
                if token == "-connect" {
                    target = tokens.next().map(unquote).unwrap_or_default();
                    break;
                }
                if let Some(joined) = token.strip_prefix("-connect=") {
                    target = unquote(joined);
                    break;
                }
            }
            if !machine_local(&target) {
                found.push(("s_client -connect", target));
            }
        }
    }
    for tool in ["nc", "ncat", "netcat"] {
        for (piece, prose) in &pieces {
            for (at, word) in piece.match_indices(tool) {
                let Some(arguments) = command_arguments(piece, *prose, at, word) else {
                    continue;
                };
                let mut tokens = arguments.split_whitespace();
                let mut operands = Vec::new();
                while let Some(token) = tokens.next() {
                    if let Some(options) = token.strip_prefix('-') {
                        if options
                            .chars()
                            .next_back()
                            .is_some_and(|option| NC_VALUE_OPTIONS.contains(option))
                        {
                            tokens.next();
                        }
                        continue;
                    }
                    operands.push(unquote(token));
                    if operands.len() == 2 {
                        break;
                    }
                }
                let host = operands.first().cloned().unwrap_or_default();
                let port: String = operands
                    .get(1)
                    .map(|port| port.chars().take_while(char::is_ascii_digit).collect())
                    .unwrap_or_default();
                let target = format!("{host}:{port}");
                if !machine_local(&target) {
                    found.push(("nc", target));
                }
            }
        }
    }
    for tool in ["curl", "wget"] {
        for (piece, prose) in &pieces {
            for (at, word) in piece.match_indices(tool) {
                let Some(arguments) = command_arguments(piece, *prose, at, word) else {
                    continue;
                };
                let mut tokens = arguments.split_whitespace().map(unquote);
                while let Some(token) = tokens.next() {
                    let mut flag_value = |flag: &str| -> Option<String> {
                        if token == flag {
                            return Some(tokens.next().unwrap_or_default());
                        }
                        token
                            .strip_prefix(flag)
                            .and_then(|rest| rest.strip_prefix('='))
                            .map(str::to_string)
                    };
                    let targets = if let Some(value) = flag_value("--connect-to") {
                        vec![connect_to_target(&value)]
                    } else if let Some(value) = flag_value("--resolve") {
                        resolve_targets(&value)
                    } else if let Some(value) = (tool == "curl")
                        .then(|| {
                            CURL_ADDRESS_OPTIONS
                                .iter()
                                .find_map(|flag| flag_value(flag))
                        })
                        .flatten()
                        .or_else(|| {
                            (tool == "curl" && !token.starts_with("--"))
                                .then(|| token.strip_prefix("-x"))
                                .flatten()
                                .map(|joined| joined.strip_prefix('=').unwrap_or(joined))
                                .filter(|joined| !joined.is_empty())
                                .map(str::to_string)
                        })
                    {
                        vec![curl_argument_target(&value).unwrap_or(value)]
                    } else if token.starts_with('-') {
                        Vec::new()
                    } else {
                        curl_argument_target(&token).into_iter().collect()
                    };
                    for target in targets {
                        if !machine_local(&target) {
                            found.push((tool, target));
                        }
                    }
                }
            }
        }
    }
    for (piece, prose) in &pieces {
        for (at, word) in piece.match_indices("telnet") {
            let Some(arguments) = command_arguments(piece, *prose, at, word) else {
                continue;
            };
            let mut tokens = arguments.split_whitespace();
            let mut operands = Vec::new();
            while let Some(token) = tokens.next() {
                if let Some(options) = token.strip_prefix('-') {
                    if options
                        .chars()
                        .next_back()
                        .is_some_and(|option| TELNET_VALUE_OPTIONS.contains(option))
                    {
                        tokens.next();
                    }
                    continue;
                }
                operands.push(unquote(token));
                if operands.len() == 2 {
                    break;
                }
            }
            let host = operands.first().cloned().unwrap_or_default();
            let port = operands.get(1).cloned().unwrap_or_else(|| "23".to_string());
            let target = format!("{host}:{port}");
            if !machine_local(&target) {
                found.push(("telnet", target));
            }
        }
    }
    for (piece, prose) in &pieces {
        for (at, word) in piece.match_indices("socat") {
            let Some(arguments) = command_arguments(piece, *prose, at, word) else {
                continue;
            };
            for token in arguments.split_whitespace().map(unquote) {
                let upper = token.to_ascii_uppercase();
                let Some(kind) = SOCAT_CONNECTING
                    .iter()
                    .find(|kind| upper.starts_with(**kind))
                else {
                    continue;
                };
                let target = token[kind.len()..]
                    .split(',')
                    .next()
                    .unwrap_or("")
                    .to_string();
                if !machine_local(&target) {
                    found.push(("socat", target));
                }
            }
        }
    }
    found
}

/// Every `cidrhost(range, host)` a text states, as `(range, host)` with
/// quotes and whitespace removed, whatever the spacing around the comma. A
/// call that does not split into two arguments is returned with its whole
/// text as the range, so a caller refuses it rather than skipping it.
fn stated_cidrhosts(text: &str) -> Vec<(String, String)> {
    text.split("cidrhost(")
        .skip(1)
        .map(|rest| {
            let arguments = rest.split(')').next().unwrap_or("");
            match arguments.split_once(',') {
                Some((range, host)) => (
                    range.trim().trim_matches(['"', '\'']).to_string(),
                    host.trim().to_string(),
                ),
                None => (arguments.to_string(), String::new()),
            }
        })
        .collect()
}

/// Every value a text gives `QIP_FABRIC_URL`: the name, optional spaces,
/// `=` or `:`, optional spaces, then the value bare to the first whitespace,
/// backtick or quote, or quoted (`"…"` or `'…'`) to its closing quote. The
/// name may be quoted itself, its closing quote before the separator: the
/// shell's `QIP_FABRIC_URL=…` and `export QIP_FABRIC_URL=…`, HCL's
/// `"QIP_FABRIC_URL" = "…"`, and YAML's or JSON's `QIP_FABRIC_URL: …` and
/// `"QIP_FABRIC_URL": "…"`. A mention of the name with neither separator
/// after it is not a value. Round 53's second pass read `=` alone, so the
/// HCL and YAML spellings passed unread.
///
/// Since the review of round 53's third pass it also reads the name as the
/// value of a `name` key with its `value` key next, as an environment list
/// spells it: JSON's `{"name": "QIP_FABRIC_URL", "value": "…"}`, YAML's
/// `- name: QIP_FABRIC_URL` above `value: …`, and HCL's `name = "…"` above
/// `value = "…"`. A `value` key before the `name` key is not read.
///
/// Since the review of that pass's rework it also reads a markdown table
/// row, `| QIP_FABRIC_URL | https://… |`, the name bare, quoted or in
/// backticks and the next cell bare or in backticks, quotes or none. A
/// table cell is read only when it names a place (a URL, or what
/// [`curl_argument_target`] reads), so a row describing the variable in
/// words is not a value. The review found that row passing unread.
fn fabric_url_values(text: &str) -> Vec<String> {
    fn separated(rest: &str) -> Option<&str> {
        rest.trim_start_matches(' ')
            .strip_prefix(['=', ':'])
            .map(|value| value.trim_start_matches(' '))
    }
    fn table_cell(rest: &str) -> Option<String> {
        let rest = rest.strip_prefix(['`', '"', '\'']).unwrap_or(rest);
        let cell = rest
            .trim_start_matches(' ')
            .strip_prefix('|')?
            .trim_start_matches(' ');
        let value = match cell.chars().next() {
            Some(quote @ ('`' | '"' | '\'')) => cell[1..].split(quote).next().unwrap_or(""),
            _ => cell
                .split(|c: char| c.is_whitespace() || c == '|')
                .next()
                .unwrap_or(""),
        };
        (value.contains("://") || curl_argument_target(value).is_some()).then(|| value.to_string())
    }
    text.match_indices("QIP_FABRIC_URL")
        .filter_map(|(at, name)| {
            let rest = &text[at + name.len()..];
            let quote = match text[..at].chars().next_back() {
                Some(quote @ ('"' | '\'')) => Some(quote),
                _ => None,
            };
            let rest = quote.map_or(rest, |quote| rest.strip_prefix(quote).unwrap_or(rest));
            let Some(value) = separated(rest).or_else(|| {
                let key = rest.trim_start_matches(|c: char| c == ',' || c.is_whitespace());
                let key = key.strip_prefix(['"', '\'']).unwrap_or(key);
                let key = key.strip_prefix("value")?;
                let key = key.strip_prefix(['"', '\'']).unwrap_or(key);
                separated(key)
            }) else {
                return table_cell(&text[at + name.len()..]);
            };
            Some(match value.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    value[1..].split(quote).next().unwrap_or("").to_string()
                }
                _ => value
                    .split(|c: char| c.is_whitespace() || matches!(c, '`' | '"' | '\''))
                    .next()
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect()
}

/// R12-SEC-9128, round 53 pass 2 (decision 33.338). Round 53 found nothing
/// listening on the broker's Reflex address: the template bound
/// `qip-fabricd` to `network-interfaces/0`, the Fabric interface, alone. The
/// broker now listens there too, and this holds the listener to the address
/// the release derives: the template writes `QIP_EVENT_FABRIC_LISTEN_REFLEX`
/// from the second interface's own address, read once and fatal when it
/// fails, under `%{ if reflex_access }` and nowhere else; the module hands
/// the template that flag from `var.reflex_access` and puts the second
/// interface on the reserved Reflex address the root derives; and
/// `qip-fabricd` reads the variable and binds it. The Fabric listener is
/// still written, unconditionally.
///
/// The parser is checked on fixtures first, so a finding that comes back
/// clean is a finding about the template and not a parser that cannot see.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte: drop the
/// listener line from the template (fails at "writes 0"); drop the
/// `%{ if reflex_access }` around the second interface's read (fails at
/// "outside"); read `network-interfaces/0` instead (fails at "second
/// interface"); have the module hand the template `reflex_access = true`
/// (fails at "does not hand its template"). The listener check fails beside
/// this on each of the four, since it then admits no Reflex listener.
#[test]
fn the_brokers_template_opens_its_reflex_listener_on_the_address_the_release_derives_and_only_with_reflex_access()
 {
    // Premise: the findings see a read outside the branch, a read that does
    // not stop, and accept a guarded fatal read.
    let guarded = "set -e\n%{ if reflex_access ~}\nif ! r=\"$(curl -fs \\\n  http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/ip)\"; then\n  exit 1\nfi\nQIP_EVENT_FABRIC_LISTEN_REFLEX=$r:${broker_port}\n%{ endif ~}\nQIP_EVENT_FABRIC_LISTEN=$internal_ip:${broker_port}\n";
    let tree_main = qip_acceptance::read(BROKER_MAIN);
    let tree_config = qip_acceptance::read(FABRICD_CONFIG);
    let tree_lib = qip_acceptance::read(FABRICD_LIB);
    assert_eq!(
        reflex_listener_findings(guarded, &tree_main, &tree_config, &tree_lib),
        Ok(()),
        "premise: a guarded, fatal read of the second interface is accepted"
    );
    let unguarded = guarded
        .replace("%{ if reflex_access ~}\n", "")
        .replace("%{ endif ~}\n", "");
    assert!(
        reflex_listener_findings(&unguarded, &tree_main, &tree_config, &tree_lib)
            .is_err_and(|finding| finding.contains("outside")),
        "premise: an unconditional read of the second interface is found"
    );
    let tolerant = guarded.replace("  exit 1\n", "  true\n");
    assert!(
        reflex_listener_findings(&tolerant, &tree_main, &tree_config, &tree_lib).is_err(),
        "premise: a read whose failure does not stop the script is found"
    );

    let release = Scratch::applying(&REFLEX_RELEASE);
    let derived = reflex_derivation(&release);
    assert_eq!(
        (
            derived.range.as_str(),
            derived.offset,
            derived.address.as_str()
        ),
        ("10.67.16.0/28", 10, "10.67.16.10"),
        "premise: the release derives the address decision 33.338's dev patch gives"
    );
    if let Err(finding) = reflex_listener_findings(
        &release.read(BROKER_TEMPLATE),
        &release.read(BROKER_MAIN),
        &release.read(FABRICD_CONFIG),
        &release.read(FABRICD_LIB),
    ) {
        panic!(
            "the broker opens no listener on its Reflex address {}:{}: {finding}",
            derived.address, derived.port
        );
    }
    assert_eq!(
        brokers_reflex_listener(),
        Ok(format!("{}:{}", derived.address, derived.port)),
        "the listener the release-step check admits is not the derived Reflex address"
    );
}

/// R12-SEC-9128, round 53 pass 2: the routability check the round-53 reader
/// asked for. Step 3's run is on the node, and under decision 33.338 the
/// node's one egress rule is the broker's Reflex `/32` on the broker port, so
/// every connection the section makes from the node must be to exactly that
/// address: the evidence script's `--connect`, spaced or joined with `=`, in
/// prose or in a command, and the `/dev/tcp` precondition. The listener
/// check above asks whether a template opens the target; this asks whether
/// the node can reach it, which `10.0.36.10:9200` (the broker's Fabric
/// address, a listener the template opens) failed.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte: the run's
/// `--connect` back to `10.0.36.10:9200` (fails, the listener check passing);
/// a second run with `--connect=10.0.36.10:9200` beside the first (fails,
/// while the listener check, which reads only the spaced form, passes); the
/// `/dev/tcp` check at `10.0.36.10/9200` (fails).
///
/// Round 53 pass 3: the review of pass 2 found that this read `--connect`
/// and `/dev/tcp` alone, so a node-side `openssl s_client -connect`, `nc`,
/// `curl` or `wget`, or a `QIP_FABRIC_URL` in its HCL, YAML or `export`
/// spelling, could name the Fabric address unread. [`connection_targets`]
/// now reads each, and the second premise below holds the reader to every
/// one. Mutations, each a line naming `10.0.36.10:9200` added to step 3 and
/// run on 2026-12-12, restored byte for byte: `openssl s_client -connect`,
/// `nc host port`, `nc -z host port`, a `curl` URL, a `wget` URL,
/// `"QIP_FABRIC_URL" = "…"`, `QIP_FABRIC_URL: …` and
/// `export QIP_FABRIC_URL=…`; this fails on each, naming its spelling.
///
/// The review of pass 3 found a node-side `curl -fsS 10.0.36.10:9200/`,
/// `wget -qO- 10.0.36.10:9200` and
/// `curl --connect-to ::10.0.36.10:9200 https://10.67.16.10:9200/` each
/// passing, `telnet`, `socat` and an environment list's `name`/`value`
/// entry unread, and "To curl it, read https://cloud.google.com/…" in prose
/// refused. The third premise holds the reader to each. Mutations, each a
/// line added to step 3 and run on 2026-12-12, restored byte for byte: the
/// three the review ran, `curl --resolve 10.67.16.10:9200:10.0.36.10 …`,
/// `telnet 10.0.36.10 9200`, `socat - TCP:10.0.36.10:9200` and
/// `{"name": "QIP_FABRIC_URL", "value": "https://10.0.36.10:9200"}`; this
/// fails on each. And "To curl it, read https://cloud.google.com/vpc/docs/"
/// added to the section passes.
///
/// The review of the rework (fcf7351d1) found five more passing unread: a
/// path before the tool (`/usr/bin/curl -fsS https://10.0.36.10:9200/`,
/// `sudo /bin/nc -z 10.0.36.10 9200`), `curl`'s joined proxy and URL
/// options (`--proxy=http://10.0.36.10:9200 https://10.67.16.10:9200/`,
/// `--url=https://10.0.36.10:9200/`), and a markdown table row
/// `| QIP_FABRIC_URL | https://10.0.36.10:9200 |`. The fourth premise holds
/// the reader to each as an exact entry, with `-x` joined, `--preproxy=`, a
/// SOCKS option and `./nc` beside them; the fifth runs each through the
/// check the section is held to, refused at the Fabric address and admitted
/// at the Reflex one. Mutations, each run on 2026-12-13 and restored byte
/// for byte: each of the five review spellings added to step 3 at the
/// Fabric address (fails, "node-side curl", "nc", "curl", "curl",
/// "QIP_FABRIC_URL" "names 10.0.36.10:9200"); and of the reader, no path
/// read before a tool, the proxy and URL options unread, `-x` joined
/// unread, the table cell unread, and the table cell read when it names no
/// place, each failing the fourth premise by the entries it drops or adds.
#[test]
fn every_node_side_connection_in_the_release_step_reaches_the_brokers_reflex_address() {
    // Premise: the reader sees both spellings, a target on the next line and
    // the bash form, and passes over a bare mention of the flag.
    assert_eq!(
        connection_targets(
            "a `--connect` mention; run --connect 1.2.3.4:5 then --connect=6.7.8.9:10 \
             and `x --connect\n   11.12.13.14:15` and '</dev/tcp/16.17.18.19/20'"
        ),
        vec![
            ("--connect", "1.2.3.4:5".to_string()),
            ("--connect=", "6.7.8.9:10".to_string()),
            ("--connect", "11.12.13.14:15".to_string()),
            ("/dev/tcp", "16.17.18.19:20".to_string()),
        ],
        "premise: the connection reader"
    );
    // Premise: the reader sees every tool and fabric-URL spelling, skips the
    // metadata server and a bare mention of a tool, and returns an
    // `s_client` with no `-connect` empty rather than dropping it.
    assert_eq!(
        connection_targets(
            "`openssl s_client -connect 1.1.1.1:1 -servername x` and `nc 2.2.2.2 2` and \
             `nc -z -w 5 3.3.3.3 3` and `curl -fsS https://4.4.4.4:4/health` and \
             `wget -qO- http://5.5.5.5/x` and \
             `curl -fs -H 'Metadata-Flavor: Google' http://metadata.google.internal/x` and \
             `ncat -zv\n 9.9.9.9 9` and `openssl s_client -servername y` and \
             \"QIP_FABRIC_URL\" = \"https://6.6.6.6:6\" and QIP_FABRIC_URL: https://7.7.7.7:7 \
             and export QIP_FABRIC_URL=https://8.8.8.8:8 and a bare `nc`, `curl` and \
             `openssl s_client` mention in sync once"
        ),
        vec![
            ("s_client -connect", "1.1.1.1:1".to_string()),
            ("s_client -connect", String::new()),
            ("nc", "2.2.2.2:2".to_string()),
            ("nc", "3.3.3.3:3".to_string()),
            ("nc", "9.9.9.9:9".to_string()),
            ("curl", "4.4.4.4:4".to_string()),
            ("wget", "5.5.5.5:80".to_string()),
            ("QIP_FABRIC_URL", "6.6.6.6:6".to_string()),
            ("QIP_FABRIC_URL", "7.7.7.7:7".to_string()),
            ("QIP_FABRIC_URL", "8.8.8.8:8".to_string()),
        ],
        "premise: the connection reader reads every node-side spelling"
    );
    // Premise: the spellings the review of pass 3 found unread, read; a
    // target on the machine itself (the metadata server, loopback) excepted
    // in every tool; and prose read only where it is a command, so a tool
    // named in a sentence before a link is not a connection. A fenced line
    // is code.
    assert_eq!(
        connection_targets(
            "`curl -fsS 10.10.10.10:10/` and `wget -qO- 11.11.11.11:11` and \
             `curl -s 12.12.12.12/x -o out.json -u user:1234` and \
             `curl --connect-to ::13.13.13.13:13 https://14.14.14.14:14/` and \
             `curl --resolve=x.example:15:15.15.15.15 https://x.example:15/` and \
             `curl -fsS http://127.0.0.1:9201/healthz` and `nc -z localhost 9201` and \
             `telnet 16.16.16.16 16` and `socat - TCP:17.17.17.17:17,connect-timeout=5` and \
             {\"name\": \"QIP_FABRIC_URL\", \"value\": \"https://18.18.18.18:18\"} and\n\
             - name: QIP_FABRIC_URL\n  value: https://19.19.19.19:19\n\
             To curl it, read https://cloud.example/docs. Then run curl -fsS \
             https://20.20.20.20:20/ on the node. telnet is absent, so is socat.\n\
             ```\ntelnet 21.21.21.21\nwget \\\n  http://22.22.22.22:22/\n```\n"
        ),
        vec![
            ("curl", "10.10.10.10:10".to_string()),
            ("curl", "12.12.12.12:80".to_string()),
            ("curl", "13.13.13.13:13".to_string()),
            ("curl", "14.14.14.14:14".to_string()),
            ("curl", "15.15.15.15:15".to_string()),
            ("curl", "x.example:15".to_string()),
            ("curl", "20.20.20.20:20".to_string()),
            ("wget", "22.22.22.22:22".to_string()),
            ("wget", "11.11.11.11:11".to_string()),
            ("telnet", "21.21.21.21:23".to_string()),
            ("telnet", "16.16.16.16:16".to_string()),
            ("socat", "17.17.17.17:17".to_string()),
            ("QIP_FABRIC_URL", "18.18.18.18:18".to_string()),
            ("QIP_FABRIC_URL", "19.19.19.19:19".to_string()),
        ],
        "premise: the connection reader reads the spellings the review of pass 3 found unread"
    );

    // Premise: the spellings the review of the rework found unread, each an
    // exact entry. A path before the tool (`/usr/bin/curl`, `sudo /bin/nc`,
    // `./nc`) starts a command; `curl`'s proxy and URL options are read
    // joined as well as spaced, `-x` with no `=` too; and a markdown table
    // row's cell is a fabric URL, read only when it names a place.
    assert_eq!(
        connection_targets(
            "`/usr/bin/curl -fsS https://23.23.23.23:23/` and \
             `sudo /bin/nc -z 24.24.24.24 24` and \
             `curl --proxy=http://25.25.25.25:25 https://26.26.26.26:26/` and \
             `curl --url=https://27.27.27.27:27/` and \
             `curl -x29.29.29.29:29 --preproxy=socks5://30.30.30.30:30 https://31.31.31.31:31/` \
             and `./nc -z 32.32.32.32 32` and `curl --proxy-user user:1234 \
             https://34.34.34.34:34/` and `curl --socks5-hostname=35.35.35.35:35 \
             https://36.36.36.36:36/` and the path https://docs.example/curl to read\n\
             | QIP_FABRIC_URL | https://28.28.28.28:28 |\n\
             | `QIP_FABRIC_URL` | `https://33.33.33.33:33` |\n\
             | QIP_FABRIC_URL | the node's fabric URL |\n"
        ),
        vec![
            ("nc", "24.24.24.24:24".to_string()),
            ("nc", "32.32.32.32:32".to_string()),
            ("curl", "23.23.23.23:23".to_string()),
            ("curl", "25.25.25.25:25".to_string()),
            ("curl", "26.26.26.26:26".to_string()),
            ("curl", "27.27.27.27:27".to_string()),
            ("curl", "29.29.29.29:29".to_string()),
            ("curl", "30.30.30.30:30".to_string()),
            ("curl", "31.31.31.31:31".to_string()),
            ("curl", "34.34.34.34:34".to_string()),
            ("curl", "35.35.35.35:35".to_string()),
            ("curl", "36.36.36.36:36".to_string()),
            ("QIP_FABRIC_URL", "28.28.28.28:28".to_string()),
            ("QIP_FABRIC_URL", "33.33.33.33:33".to_string()),
        ],
        "premise: the connection reader reads the spellings the review of the rework found unread"
    );

    let release = Scratch::applying(&REFLEX_RELEASE);
    let derived = reflex_derivation(&release);
    let reachable = format!("{}:{}", derived.address, derived.port);

    // Premise: each spelling the review of the rework ran, and each option
    // beside them, is refused at the broker's Fabric address and admitted at
    // its Reflex address, by the same check the section is held to below.
    let (reflex_host, reflex_port) = reachable
        .rsplit_once(':')
        .expect("premise: the Reflex target is host:port");
    for spelling in [
        "`/usr/bin/curl -fsS https://HOST:PORT/`",
        "`sudo /bin/nc -z HOST PORT`",
        "`curl --proxy=http://HOST:PORT https://REFLEX/`",
        "`curl --url=https://HOST:PORT/`",
        "`curl -xHOST:PORT https://REFLEX/`",
        "`curl --preproxy=socks5://HOST:PORT https://REFLEX/`",
        "| QIP_FABRIC_URL | https://HOST:PORT |",
    ] {
        let at = |host: &str, port: &str| {
            spelling
                .replace("HOST", host)
                .replace("PORT", port)
                .replace("REFLEX", &reachable)
        };
        let fabric = unreachable_connections(&at("10.0.36.10", "9200"), &reachable);
        assert!(
            fabric
                .iter()
                .any(|finding| finding.contains("names 10.0.36.10:9200;")),
            "premise: {spelling} at the Fabric address is refused, got {fabric:?}"
        );
        let reflex = unreachable_connections(&at(reflex_host, reflex_port), &reachable);
        assert!(
            reflex.is_empty(),
            "premise: {spelling} at the Reflex address is admitted, got {reflex:?}"
        );
    }

    let section = release_section("## R12-SEC-9128");
    assert!(
        section.contains("The run itself is on the node"),
        "premise: the section runs the evidence from the node"
    );
    let targets = connection_targets(&section);
    assert!(
        targets.iter().any(|(how, _)| how.starts_with("--connect")),
        "premise: the section runs the evidence at an address with --connect: {targets:?}"
    );
    let findings = unreachable_connections(&section, &reachable);
    assert!(findings.is_empty(), "{}", findings.join("\n"));
}

/// Each connection `text` makes, read as the node's ([`connection_targets`]),
/// that is not to `reachable`, as the finding the release step is refused
/// on.
fn unreachable_connections(text: &str, reachable: &str) -> Vec<String> {
    connection_targets(text)
        .into_iter()
        .filter(|(_, target)| target != reachable)
        .map(|(how, target)| {
            format!(
                "the release step's node-side {how} names {target}; from the node only the \
                 broker's Reflex address {reachable} is routable (decision 33.338: the node is \
                 on Reflex, its one egress rule is that /32, and Reflex is not joined to Fabric)"
            )
        })
        .collect()
}

/// R12-SEC-9128, round 53 pass 2: the parse gaps the review of the first
/// pass listed. `the_release_step_names_the_brokers_reflex_address_as_the_patched_dev_tfvars_derive_it`
/// read `cidrhost("range", n)` only with a space after the comma, and
/// `QIP_FABRIC_URL=https://…` only unquoted, so `cidrhost("10.67.32.0/28",10)`
/// or `QIP_FABRIC_URL="https://10.67.16.10:9201"` in the section passed it
/// unread. This reads every spelling and holds each to the same derivation.
/// The first test is kept as it was.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte:
/// `cidrhost("10.67.32.0/28",10)` added to step 3 (fails at "range", the
/// first test passing); `QIP_FABRIC_URL="https://10.67.16.10:9201"` added to
/// item 6 (fails at "fabric URL", the first test passing).
#[test]
fn the_release_steps_reflex_derivations_and_fabric_urls_are_read_in_every_spelling() {
    assert_eq!(
        stated_cidrhosts(
            "cidrhost(\"10.0.0.0/28\", 10) and cidrhost(\"10.0.0.0/28\",10) and \
             cidrhost( \"10.0.0.0/28\" ,  10 ) and cidrhost(broken)"
        ),
        vec![
            ("10.0.0.0/28".to_string(), "10".to_string()),
            ("10.0.0.0/28".to_string(), "10".to_string()),
            ("10.0.0.0/28".to_string(), "10".to_string()),
            ("broken".to_string(), String::new()),
        ],
        "premise: the cidrhost reader"
    );
    assert_eq!(
        fabric_url_values(
            "`QIP_FABRIC_URL=https://a:1` QIP_FABRIC_URL=\"https://b:2\" \
             QIP_FABRIC_URL='https://c:3' QIP_FABRIC_URL = https://d:4 the `QIP_FABRIC_URL` (x)"
        ),
        vec!["https://a:1", "https://b:2", "https://c:3", "https://d:4"],
        "premise: the fabric URL reader"
    );

    let release = Scratch::applying(&REFLEX_RELEASE);
    let derived = reflex_derivation(&release);
    let section = release_section("## R12-SEC-9128");
    let derivations = stated_cidrhosts(&section);
    assert!(
        !derivations.is_empty(),
        "premise: the release step derives the broker's Reflex address from the range"
    );
    for (range, host) in &derivations {
        assert_eq!(
            (range.as_str(), host.as_str()),
            (derived.range.as_str(), derived.offset.to_string().as_str()),
            "the release step states a cidrhost the release does not derive: the range must be \
             the patched {} and the host fabric.tf's {}",
            derived.range,
            derived.offset
        );
    }
    let urls = fabric_url_values(&section);
    assert!(
        !urls.is_empty(),
        "premise: the release step names the node's fabric URL"
    );
    for url in &urls {
        assert_eq!(
            url,
            &format!("https://{}:{}", derived.address, derived.port),
            "the release step's fabric URL is not the one the root builds"
        );
    }
}
// --- R12-SEC-9128, round 53 pass 3: the broker's replies to a node leave by
// --- its Reflex interface (decision 33.338).

/// The lines of a template with each backslash-newline continuation joined,
/// so a command split over two lines is one line.
fn logical_lines(template: &str) -> Vec<String> {
    template
        .replace("\\\n", " ")
        .lines()
        .map(str::to_string)
        .collect()
}

/// The shell variable a template reads, fatally, from the metadata server's
/// `network-interfaces/1/<attribute>`, or why it does not. Every read of the
/// attribute must name interface 1, the Reflex interface: interface 0 is
/// the Fabric one, and a route built from its gateway would send the Reflex
/// replies where they cannot go. The read is
/// `if ! <v>="$(curl …/network-interfaces/1/<attribute>)"; then`, its branch
/// exits 1 before its `fi`, and the next `case` after it validates `"$<v>"`
/// with an arm that exits 1.
fn fatal_reflex_metadata_read(logical: &[String], attribute: &str) -> Result<String, String> {
    const MARKER: &str = "/computeMetadata/v1/instance/network-interfaces/";
    let mut reads = Vec::new();
    for (index, line) in logical.iter().enumerate() {
        for (at, marker) in line.match_indices(MARKER) {
            let rest = &line[at + marker.len()..];
            let (interface, tail) = rest.split_once('/').unwrap_or((rest, ""));
            let read: String = tail
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
                .collect();
            if read != attribute {
                continue;
            }
            if interface != "1" {
                return Err(format!(
                    "the broker's template reads the {attribute} from \
                     network-interfaces/{interface}, not the Reflex interface \
                     (network-interfaces/1): {}",
                    line.trim()
                ));
            }
            reads.push(index);
        }
    }
    let [read] = reads.as_slice() else {
        return Err(format!(
            "the broker's template reads network-interfaces/1/{attribute} {} times; the Reflex \
             route reads it once",
            reads.len()
        ));
    };
    let line = logical[*read].trim();
    let variable = line
        .strip_prefix("if ! ")
        .and_then(|rest| rest.split_once("=\"$(curl "))
        .map(|(variable, _)| variable)
        .filter(|variable| {
            !variable.is_empty() && variable.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        })
        .filter(|_| line.ends_with("; then"))
        .ok_or_else(|| {
            format!(
                "a failed read of the Reflex {attribute} does not stop the broker's script: {line}"
            )
        })?;
    let branch: Vec<&str> = logical[read + 1..]
        .iter()
        .map(|line| line.trim())
        .take_while(|line| *line != "fi")
        .collect();
    if !branch.contains(&"exit 1") {
        return Err(format!(
            "the branch for a failed read of ${variable} (the Reflex {attribute}) does not exit 1"
        ));
    }
    let after = read + 1 + branch.len();
    let validation = logical[after..]
        .iter()
        .position(|line| line.trim().starts_with("case "))
        .map(|offset| after + offset)
        .filter(|&at| logical[at].trim() == format!("case \"${variable}\" in"))
        .ok_or_else(|| {
            format!(
                "the Reflex {attribute} read into ${variable} is not validated by the case after it"
            )
        })?;
    let refuses = logical[validation + 1..]
        .iter()
        .take_while(|line| line.trim() != "esac")
        .any(|arm| arm.contains("exit 1"));
    if !refuses {
        return Err(format!(
            "a malformed Reflex {attribute} in ${variable} does not stop the broker's script"
        ));
    }
    Ok(variable.to_string())
}

/// The quoted variable after `keyword` in a command line, as in
/// `dev "$name"`: `Ok(name)`, `Err(the token)` when the argument is anything
/// else (a literal such as `eth1`), or `Ok("")` when the keyword is absent.
fn quoted_argument(line: &str, keyword: &str) -> Result<String, String> {
    let mut tokens = line.split_whitespace();
    while let Some(token) = tokens.next() {
        if token == keyword {
            let argument = tokens.next().unwrap_or("");
            return argument
                .strip_prefix("\"$")
                .and_then(|rest| rest.strip_suffix('"'))
                .filter(|name| {
                    !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                })
                .map(str::to_string)
                .ok_or_else(|| argument.to_string());
        }
    }
    Ok(String::new())
}

/// Whether a template line is an `ip` route or rule command, alone or as a
/// `while` condition.
fn is_ip_routing(line: &str) -> bool {
    let line = line.trim_start();
    let line = line.strip_prefix("while ").unwrap_or(line);
    line.starts_with("ip ") && (line.contains(" route ") || line.contains(" rule "))
}

/// The kernel's rule for the main table sits at priority 32766, and a rule
/// is consulted in ascending priority order, so a rule at 32766 or above is
/// reached only after the main table's default route (via the Fabric
/// interface) has already answered. Priority 0 is the local table's rule.
const MAIN_RULE_PRIORITY: u32 = 32766;

/// The number a policy rule's `priority` argument or a route's `table`
/// argument is written as, or why it is not one. Only a decimal literal on
/// the line itself is read. A variable is refused, not resolved: the review
/// of round 53's third pass rework added `reflex_table+=00` after the
/// template's `reflex_table=338`, the priority became 33800, past the main
/// table's rule, and the resolver here, which read only a plain
/// `name=value` line, still read 338. Every other way a shell can move a
/// variable (`((name…))`, `read`, `declare`, `let`, `export`, `printf -v`,
/// `${name:=…}`) is one more spelling a resolver would have to read; a
/// number on the line has none.
fn literal_number(argument: &str, what: &str) -> Result<u32, String> {
    (!argument.is_empty() && argument.chars().all(|c| c.is_ascii_digit()))
        .then(|| argument.parse::<u32>().ok())
        .flatten()
        .ok_or_else(|| {
            format!(
                "the Reflex {what} is {argument}, not a number written on the line that uses \
                 it; a variable's value can be moved by any later assignment, and a compound \
                 one (+=) moved it past the main table's rule at {MAIN_RULE_PRIORITY} while \
                 the pins still read the first"
            )
        })
}

/// The `table` argument of an `ip` route or rule line, as written:
/// `None` when the line names no table.
fn table_argument(line: &str) -> Option<&str> {
    let mut tokens = line.split_whitespace();
    while let Some(token) = tokens.next() {
        if token == "table" {
            return Some(tokens.next().unwrap_or(""));
        }
    }
    None
}

/// Where the broker's template writes the Reflex reply route's install: one
/// script, run by the startup script before the broker starts and by
/// `qip-reflex-route.timer` every 15 seconds after (the review of round
/// 53's third pass rework found the route installed at boot alone, so a
/// network manager that removed it left the replies on Fabric until a
/// reboot).
const REFLEX_ROUTE_SCRIPT: &str = "/etc/qip/reflex-route.sh";
/// The values that script installs from, written by the startup script
/// from the address, gateway and device it read and checked.
const REFLEX_ROUTE_VARS: &str = "/etc/qip/reflex-route.vars";

/// A logical line with its runs of whitespace collapsed to one space, so a
/// continuation's indentation does not decide a comparison.
fn collapsed(line: &str) -> String {
    line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the broker's template does so that its replies to a node leave by
/// the Reflex interface, or why it does not. Under decision 33.338 the node
/// reaches the broker on its Reflex address, and a Compute Engine guest's
/// default route leaves its first interface, the Fabric one, so without a
/// policy rule the broker's replies would leave by Fabric and never arrive.
///
/// Held: the Reflex gateway and MAC are each read fatally from
/// `network-interfaces/1` ([`fatal_reflex_metadata_read`]); the device is
/// assigned only inside the loop over `/sys/class/net/*/address` that
/// compares each MAC with the one read, and finding none stops the script,
/// so no route names a guessed device; every `ip` route and rule line names
/// that device (where it names one) and one table, written as a number
/// ([`literal_number`]) that is not the kernel's main, default or local
/// table; the table's default route is via the gateway read; routes are
/// `replace`d and the table's rules deleted before its one rule from the
/// listener's address is added, so a second run leaves one rule; that rule
/// states its `priority`, the last argument, as a number between 1 and
/// 32765 ([`MAIN_RULE_PRIORITY`]); every one of those lines is inside the
/// script [`REFLEX_ROUTE_SCRIPT`], which reads [`REFLEX_ROUTE_VARS`] and
/// then installs only when the rule at that priority from that address into
/// that table, or the table's default route via that gateway on that
/// device, is missing; the startup script writes the vars from exactly the
/// address, gateway and device it read, after the device is found, runs
/// the script once before the environment file and the restart, and starts
/// (never enables) a timer whose service runs the same script; and every
/// line of it sits under `%{ if reflex_access }`.
///
/// The priority is held since the review of round 53's third pass, which
/// set the template's table-and-priority variable to `40000` and found this
/// and the module's terraform test both still passing, while the rule then
/// sat after the main table's and a node's connection timed out in a
/// network namespace built like the broker. The review of the rework then
/// moved it with `+=` past both pins, which is why it is read only as a
/// number on the rule line. An omitted priority is refused too, not
/// accepted on the kernel's choice: the kernel places such a rule before
/// the first rule after 0, which is below 32766 today only because nothing
/// else on the machine has added one.
fn reflex_route_findings(template: &str) -> Result<(), String> {
    let listeners: Vec<&str> = template
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("QIP_EVENT_FABRIC_LISTEN_REFLEX=$"))
        .collect();
    let [listener] = listeners.as_slice() else {
        return Err(format!(
            "premise: one Reflex listener line, found {listeners:?}"
        ));
    };
    let source = listener
        .strip_prefix("QIP_EVENT_FABRIC_LISTEN_REFLEX=$")
        .and_then(|rest| rest.strip_suffix(":${broker_port}"))
        .ok_or_else(|| format!("premise: the Reflex listener names a variable: {listener}"))?;

    let logical = logical_lines(template);
    let gateway = fatal_reflex_metadata_read(&logical, "gateway")?;
    let mac = fatal_reflex_metadata_read(&logical, "mac")?;

    let routing: Vec<usize> = (0..logical.len())
        .filter(|&index| is_ip_routing(&logical[index]))
        .collect();
    if routing.is_empty() {
        return Err(
            "the broker's template installs no route or rule for its Reflex replies, so they \
             leave by the Fabric interface's default route"
                .to_string(),
        );
    }
    let mut devices = std::collections::BTreeSet::new();
    let mut tables = std::collections::BTreeSet::new();
    for &index in &routing {
        let line = logical[index].trim();
        let device = quoted_argument(line, "dev").map_err(|literal| {
            format!(
                "a Reflex route names the device {literal}, a name guessed rather than the one \
                 whose MAC is the Reflex interface's: {line}"
            )
        })?;
        if !device.is_empty() {
            devices.insert(device);
        }
        let Some(table) = table_argument(line) else {
            return Err(format!(
                "a Reflex route or rule names no table, so it changes the main table: {line}"
            ));
        };
        tables.insert(
            literal_number(table, "table").map_err(|finding| format!("{finding}: {line}"))?,
        );
        if line.contains(" route ") && !line.starts_with("ip -4 route replace ") {
            return Err(format!(
                "a Reflex route is added rather than replaced, so a second run of the script \
                 fails on it: {line}"
            ));
        }
    }
    let devices: Vec<String> = devices.into_iter().collect();
    let tables: Vec<u32> = tables.into_iter().collect();
    let ([device], [table]) = (devices.as_slice(), tables.as_slice()) else {
        return Err(format!(
            "the Reflex routes name devices {devices:?} and tables {tables:?}; one of each"
        ));
    };

    let scan = logical
        .iter()
        .position(|line| {
            let line = line.trim();
            line.starts_with("for ")
                && line.contains(" in /sys/class/net/*/address")
                && line.ends_with("; do")
        })
        .ok_or("the Reflex device is not found by a scan of /sys/class/net/*/address")?;
    let scan_end = logical[scan..]
        .iter()
        .position(|line| line.trim() == "done")
        .map(|offset| scan + offset)
        .ok_or("the scan for the Reflex device has no done")?;
    let compared = format!("= \"${mac}\"");
    if !logical[scan + 1..scan_end]
        .iter()
        .any(|line| line.contains(&compared))
    {
        return Err(format!(
            "the scan for the Reflex device does not compare each interface's MAC with ${mac}"
        ));
    }
    let initial = format!("{device}=\"\"");
    let assigned: Vec<usize> = (0..logical.len())
        .filter(|&index| assigns(&logical[index], device) && logical[index].trim() != initial)
        .collect();
    if assigned.is_empty()
        || assigned
            .iter()
            .any(|&index| index <= scan || index >= scan_end)
    {
        return Err(format!(
            "${device} is assigned outside the scan matching the Reflex MAC (lines \
             {assigned:?}), so the route may leave by an interface nobody matched"
        ));
    }
    let empty_check = format!("if [ -z \"${device}\" ]; then");
    let refusal = logical[scan_end..]
        .iter()
        .position(|line| line.trim() == empty_check)
        .map(|offset| scan_end + offset)
        .filter(|&at| {
            logical[at + 1..]
                .iter()
                .map(|line| line.trim())
                .take_while(|line| *line != "fi")
                .any(|line| line == "exit 1")
        })
        .ok_or_else(|| {
            format!(
                "an interface matching no Reflex MAC does not stop the script (no \
                 `{empty_check}` branch that exits 1)"
            )
        })?;

    if matches!(table, 0 | 253..=255) {
        return Err(format!(
            "the Reflex table is {table}, not a table of its own (0 and 253-255 are the \
             kernel's)"
        ));
    }

    let default_route =
        format!("ip -4 route replace default via \"${gateway}\" dev \"${device}\" table {table}");
    if !routing
        .iter()
        .any(|&index| logical[index].trim() == default_route)
    {
        return Err(format!("the Reflex table has no `{default_route}`"));
    }
    let rule = format!("ip -4 rule add from \"${source}/32\" table {table}");
    let adds: Vec<usize> = (0..logical.len())
        .filter(|&index| logical[index].contains(" rule add "))
        .collect();
    let [add] = adds.as_slice() else {
        return Err(format!(
            "the template adds {} policy rules; the Reflex route is one",
            adds.len()
        ));
    };
    let added = logical[*add].trim();
    let Some(after_table) = added.strip_prefix(&rule) else {
        return Err(format!(
            "the policy rule does not send what leaves the Reflex listener's address to the \
             Reflex table: {added} (expected `{rule} priority <1-{}>`)",
            MAIN_RULE_PRIORITY - 1
        ));
    };
    let priority_argument = match after_table.split_whitespace().collect::<Vec<_>>()[..] {
        [] => {
            return Err(format!(
                "the Reflex rule names no priority, so the kernel chooses where it sits against \
                 the main table's rule at {MAIN_RULE_PRIORITY}: {added}"
            ));
        }
        ["priority", argument] => argument,
        _ => {
            return Err(format!(
                "the Reflex rule's arguments after its table are not one `priority <value>`: \
                 {added}"
            ));
        }
    };
    let priority = literal_number(priority_argument, "rule's priority")
        .map_err(|finding| format!("{finding}: {added}"))?;
    if !(1..MAIN_RULE_PRIORITY).contains(&priority) {
        return Err(format!(
            "the Reflex rule's priority is {priority}, not between 1 and {}: at or after the \
             main table's rule at {MAIN_RULE_PRIORITY} the main table's default route via the \
             Fabric interface answers first and the replies leave by Fabric, and at 0 the rule \
             would sit beside the local table's: {added}",
            MAIN_RULE_PRIORITY - 1
        ));
    }
    let clear = format!("while ip -4 rule del table {table} 2>/dev/null; do :; done");
    if !logical[..*add].iter().any(|line| line.trim() == clear) {
        return Err(format!(
            "the Reflex table's rules are not cleared before its rule is added, so a second run \
             stacks a second rule (no `{clear}` before it)"
        ));
    }

    // The install is one script, which the boot and the timer both run.
    let opener = format!("cat > {REFLEX_ROUTE_SCRIPT} <<'EOF'");
    let openers: Vec<usize> = (0..logical.len())
        .filter(|&index| logical[index].trim() == opener)
        .collect();
    let [script_start] = openers.as_slice() else {
        return Err(format!(
            "the template writes {REFLEX_ROUTE_SCRIPT} {} times (`{opener}`); the Reflex route's \
             install is one script, which the boot and the timer both run",
            openers.len()
        ));
    };
    let script_start = *script_start;
    let script_end = logical[script_start + 1..]
        .iter()
        .position(|line| line.trim_end() == "EOF")
        .map(|offset| script_start + 1 + offset)
        .ok_or_else(|| format!("premise: {REFLEX_ROUTE_SCRIPT}'s heredoc has an EOF"))?;
    if let Some(&outside) = routing
        .iter()
        .find(|&&index| index <= script_start || index >= script_end)
    {
        return Err(format!(
            "a Reflex route or rule is installed outside {REFLEX_ROUTE_SCRIPT}, so the timer \
             that re-runs that script never installs it again: {}",
            logical[outside].trim()
        ));
    }
    let check = format!(
        "if ip -4 rule show | awk -v from=\"${source}\" '$1 == \"{priority}:\" && $2 == \"from\" \
         && $3 == from && $4 == \"lookup\" && $5 == \"{table}\" {{ found = 1 }} END {{ exit \
         !found }}' && ip -4 route show table {table} | awk -v via=\"${gateway}\" -v \
         dev=\"${device}\" '$1 == \"default\" && $2 == \"via\" && $3 == via && $4 == \"dev\" && \
         $5 == dev {{ found = 1 }} END {{ exit !found }}'; then"
    );
    let body: Vec<String> = logical[script_start + 1..script_end]
        .iter()
        .map(|line| collapsed(line))
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let preamble = [
        "set -euo pipefail".to_string(),
        format!(". {REFLEX_ROUTE_VARS}"),
        collapsed(&check),
        "exit 0".to_string(),
        "fi".to_string(),
    ];
    let installs = body.len().saturating_sub(preamble.len());
    if body.len() <= preamble.len()
        || body[..preamble.len()] != preamble
        || installs != routing.len()
    {
        return Err(format!(
            "{REFLEX_ROUTE_SCRIPT} is not: read {REFLEX_ROUTE_VARS}; do nothing while the rule \
             from ${source} at priority {priority} into table {table} and that table's default \
             route via ${gateway} on ${device} are both present; otherwise install. A check \
             that names another priority or table reinstalls on every run, and one that always \
             passes never reinstalls. Expected {preamble:#?} then the {} install lines, found \
             {body:#?}",
            routing.len()
        ));
    }

    let vars_lines: Vec<usize> = (0..logical.len())
        .filter(|&index| {
            let line = logical[index].trim();
            line.starts_with("declare -p ") && line.ends_with(&format!(" > {REFLEX_ROUTE_VARS}"))
        })
        .collect();
    let [vars] = vars_lines.as_slice() else {
        return Err(format!(
            "{REFLEX_ROUTE_VARS} is written by {} `declare -p … > {REFLEX_ROUTE_VARS}` lines; \
             the values the script installs from are written once",
            vars_lines.len()
        ));
    };
    let written: std::collections::BTreeSet<&str> = logical[*vars]
        .trim()
        .strip_prefix("declare -p ")
        .and_then(|rest| rest.strip_suffix(&format!(" > {REFLEX_ROUTE_VARS}")))
        .unwrap_or("")
        .split_whitespace()
        .collect();
    let needed: std::collections::BTreeSet<&str> = [source, gateway.as_str(), device.as_str()]
        .into_iter()
        .collect();
    if written != needed {
        return Err(format!(
            "{REFLEX_ROUTE_VARS} holds {written:?}, not the address, gateway and device the \
             template read and checked ({needed:?})"
        ));
    }
    if *vars <= refusal {
        return Err(format!(
            "{REFLEX_ROUTE_VARS} is written before the Reflex device is found and checked"
        ));
    }
    let run = format!("/bin/bash {REFLEX_ROUTE_SCRIPT}");
    let runs: Vec<usize> = (0..logical.len())
        .filter(|&index| {
            logical[index].trim() == run && !(script_start..=script_end).contains(&index)
        })
        .collect();
    let environment = logical
        .iter()
        .position(|line| line.trim() == "cat > /etc/qip/fabricd.env <<EOF")
        .ok_or("premise: the template writes the broker's environment file")?;
    let restart = logical
        .iter()
        .position(|line| line.trim() == "systemctl restart qip-fabricd.service")
        .ok_or("premise: the template restarts the broker")?;
    let [boot_run] = runs.as_slice() else {
        return Err(format!(
            "the startup script runs {REFLEX_ROUTE_SCRIPT} {} times (`{run}`); it runs it once, \
             before the broker starts",
            runs.len()
        ));
    };
    if *boot_run < script_end || *boot_run < *vars {
        return Err(format!(
            "{REFLEX_ROUTE_SCRIPT} is run before it or {REFLEX_ROUTE_VARS} is written"
        ));
    }
    if *boot_run > environment || *boot_run > restart {
        return Err(
            "the Reflex route is installed after the environment file or the restart, so the \
             broker serves before its replies can arrive"
                .to_string(),
        );
    }
    let service = format!("ExecStart={run}");
    let timer_start = "systemctl restart qip-reflex-route.timer";
    let starts: Vec<usize> = (0..logical.len())
        .filter(|&index| logical[index].trim() == timer_start)
        .collect();
    let services = logical.iter().filter(|line| line.trim() == service).count();
    if services != 1 {
        return Err(format!(
            "nothing re-runs {REFLEX_ROUTE_SCRIPT} between boots: the template writes {services} \
             `{service}` lines, and the timer's service is the one that runs it. Installed at \
             boot alone, a rule a network manager removes stays gone while health stays ready"
        ));
    }
    if !matches!(starts.as_slice(), [start] if *start > *boot_run) {
        return Err(format!(
            "nothing re-runs {REFLEX_ROUTE_SCRIPT} between boots: `{timer_start}` is at lines \
             {starts:?}, not once after the boot's run at line {boot_run}. Installed at boot \
             alone, a rule a network manager removes stays gone while health stays ready"
        ));
    }
    if logical
        .iter()
        .any(|line| line.contains("systemctl enable qip-reflex-route"))
    {
        return Err(format!(
            "qip-reflex-route.timer is enabled, so at the next boot it can run \
             {REFLEX_ROUTE_SCRIPT} over the last boot's values before this boot's are written; it \
             is started at every boot and never enabled"
        ));
    }

    let conditions = template_conditions(template)?;
    let named = [gateway.as_str(), mac.as_str(), device.as_str()];
    let mut guarded = 0;
    for (line, under) in template.lines().zip(&conditions) {
        if line.trim().starts_with("%{") {
            continue;
        }
        let reflex = is_ip_routing(line)
            || line.contains("/sys/class/net/")
            || line.contains("network-interfaces/1/")
            || line.contains("reflex-route")
            || named.iter().any(|name| names_variable(line, name));
        if !reflex {
            continue;
        }
        if !under.iter().any(|condition| condition == "reflex_access") {
            return Err(format!(
                "a line of the broker's Reflex routing sits outside `%{{ if reflex_access }}`, \
                 so a broker with no second interface would run it: {line} (under {under:?})"
            ));
        }
        guarded += 1;
    }
    if guarded < routing.len() + 4 {
        return Err(format!(
            "premise: the reads, the scan and the routes all sit under reflex_access \
             ({guarded} lines)"
        ));
    }
    Ok(())
}

/// R12-SEC-9128, round 53 pass 3 (decision 33.338). Pass 2 opened the
/// broker's listener on its Reflex address, and its review found the reply
/// path open: a Compute Engine guest's default route leaves its first
/// interface, the Fabric one, and a node's subnet (dev's `10.67.0.0/20`, the
/// peer-mesh patch's second node in `10.68.0.0/20`) is not the broker-access
/// range, so the broker's replies to a node would leave by Fabric and the
/// node's connection would never complete. This holds the template to the
/// source policy routing [`reflex_route_findings`] states: a rule from the
/// Reflex address to a table of its own, whose default route is the Reflex
/// gateway out of the device whose MAC is the Reflex interface's, each read
/// fatally from `network-interfaces/1`, installed idempotently before the
/// broker starts, and only under `%{ if reflex_access }`. The module's
/// `reflex-access.tftest.hcl` renders the template both ways.
///
/// The findings are checked on fixtures first, so a clean result is about
/// the template and not a parser that cannot see.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte: the
/// routing moved below the guard's `%{ endif ~}` (fails at "outside"); the
/// gateway read pointed at `network-interfaces/0` (fails at
/// "network-interfaces/0"); the gateway read's `exit 1` dropped (fails at
/// "does not exit 1"); the default route's device written as `eth1` (fails
/// at "guessed").
///
/// The review of the rework (fcf7351d1) found two more. A compound
/// assignment, `reflex_table+=00` after `reflex_table=338`, moved the
/// priority to 33800 while this and the terraform test, reading only a
/// plain assignment, passed; the table and the priority are now numbers on
/// their lines, and a variable in either place is refused. And the rule was
/// installed at boot alone; the install is now a script the boot runs once
/// and `qip-reflex-route.timer` runs every 15 seconds, which installs only
/// when the rule or the route is missing. The fixtures below hold the
/// checker to both. Mutations of the template, each run on 2026-12-13 and
/// restored byte for byte, each failing here with the finding named: the
/// review's probe on a priority variable, `p=338`, `p+=00`, `priority "$p"`
/// ("not a number written on the line"); `priority 40000` ("not between 1
/// and 32765"); the table as `"$reflex_table"` again ("table is"); the
/// boot's run dropped ("0 times") or moved below the restart ("after the
/// environment file or the restart"); the default route moved out of the
/// script ("installed outside"); the re-check at `"339:"`, or with `true`
/// for `exit 0` ("do nothing while the rule"); the vars without the device
/// ("not the address, gateway and device"); the timer's start dropped, its
/// service's `ExecStart` pointed elsewhere ("nothing re-runs"), or the
/// timer enabled ("is enabled"); the timer's start below the guard
/// ("outside"). And of the checker: a variable resolved to 338 instead of
/// refused, and a route outside the script accepted, each failing its
/// fixture's premise.
#[test]
fn the_brokers_template_routes_its_reflex_replies_out_of_the_reflex_interface_and_only_with_reflex_access()
 {
    let fixture = r#"set -euo pipefail
%{ if reflex_access ~}
if ! r="$(curl -fs \
  http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/ip)"; then
  exit 1
fi
if ! g="$(curl -fs \
  http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/gateway)"; then
  exit 1
fi
case "$g" in
  ''|*[!0-9.]*) exit 1 ;;
esac
if ! m="$(curl -fs \
  http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/mac)"; then
  exit 1
fi
case "$m" in
  *) exit 1 ;;
esac
d=""
for f in /sys/class/net/*/address; do
  [ "$(cat "$f")" = "$m" ] || continue
  d="$(basename "$(dirname "$f")")"
done
if [ -z "$d" ]; then
  exit 1
fi
declare -p r g d > /etc/qip/reflex-route.vars
cat > /etc/qip/reflex-route.sh <<'EOF'
#!/bin/bash
set -euo pipefail
. /etc/qip/reflex-route.vars
if ip -4 rule show | awk -v from="$r" '$1 == "338:" && $2 == "from" && $3 == from && $4 == "lookup" && $5 == "338" { found = 1 } END { exit !found }' \
  && ip -4 route show table 338 | awk -v via="$g" -v dev="$d" '$1 == "default" && $2 == "via" && $3 == via && $4 == "dev" && $5 == dev { found = 1 } END { exit !found }'; then
  exit 0
fi
ip -4 route replace default via "$g" dev "$d" table 338
while ip -4 rule del table 338 2>/dev/null; do :; done
ip -4 rule add from "$r/32" table 338 priority 338
EOF
/bin/bash /etc/qip/reflex-route.sh
cat > /etc/systemd/system/qip-reflex-route.service <<'EOF'
ExecStart=/bin/bash /etc/qip/reflex-route.sh
EOF
systemctl restart qip-reflex-route.timer
%{ endif ~}
cat > /etc/qip/fabricd.env <<EOF
%{ if reflex_access ~}
QIP_EVENT_FABRIC_LISTEN_REFLEX=$r:${broker_port}
%{ endif ~}
EOF
systemctl restart qip-fabricd.service
"#;
    assert_eq!(
        reflex_route_findings(fixture),
        Ok(()),
        "premise: a guarded, fatal, MAC-matched route, installed by a script the boot runs \
         before the restart and a timer re-runs, is accepted"
    );
    let unguarded = fixture
        .replacen("declare -p r g d", "%{ endif ~}\ndeclare -p r g d", 1)
        .replacen(
            "systemctl restart qip-reflex-route.timer\n%{ endif ~}\n",
            "systemctl restart qip-reflex-route.timer\n",
            1,
        );
    let fabric_gateway = fixture.replace(
        "network-interfaces/1/gateway",
        "network-interfaces/0/gateway",
    );
    let tolerant = fixture.replacen(
        "/1/gateway)\"; then\n  exit 1\n",
        "/1/gateway)\"; then\n  true\n",
        1,
    );
    let guessed = fixture.replace("dev \"$d\" table", "dev eth1 table");
    // The review of pass 3: a rule priority after the main table's rule at
    // 32766, and a rule with no priority at all.
    let after_main = fixture.replace("priority 338\n", "priority 40000\n");
    let at_main = fixture.replace("priority 338\n", "priority 32766\n");
    let at_zero = fixture.replace("priority 338\n", "priority 0\n");
    let unprioritised = fixture.replace(" priority 338\n", "\n");
    // The review of the rework: a priority or table through a variable,
    // which the checker used to resolve from a plain assignment, and the
    // compound assignment that moved it past both pins.
    let variable_priority = fixture.replace(
        "ip -4 rule add from \"$r/32\" table 338 priority 338\n",
        "p=338\nip -4 rule add from \"$r/32\" table 338 priority \"$p\"\n",
    );
    let compound_priority = fixture.replace(
        "ip -4 rule add from \"$r/32\" table 338 priority 338\n",
        "p=338\np+=00\nip -4 rule add from \"$r/32\" table 338 priority \"$p\"\n",
    );
    let variable_table = fixture
        .replace("table 338\n", "table \"$t\"\n")
        .replace("rule del table 338 ", "rule del table \"$t\" ")
        .replace("table 338 priority", "table \"$t\" priority")
        .replace("declare -p r g d", "t=338\ndeclare -p r g d");
    let kernel_table = fixture
        .replace("table 338", "table 255")
        .replace("\"338\" {", "\"255\" {");
    // The review of the rework: the rule installed at boot alone. The
    // install outside the script the timer runs; the script run after the
    // restart, or not at all; no timer; a re-check that names another
    // priority, or that always passes; values for another device.
    let outside_script = fixture
        .replace(
            "ip -4 route replace default via \"$g\" dev \"$d\" table 338\n",
            "",
        )
        .replace(
            "/bin/bash /etc/qip/reflex-route.sh\ncat",
            "/bin/bash /etc/qip/reflex-route.sh\nip -4 route replace default via \"$g\" dev \"$d\" table 338\ncat",
        );
    let run_late = fixture
        .replace("EOF\n/bin/bash /etc/qip/reflex-route.sh\n", "EOF\n")
        .replace(
            "systemctl restart qip-fabricd.service\n",
            "systemctl restart qip-fabricd.service\n/bin/bash /etc/qip/reflex-route.sh\n",
        );
    let never_run = fixture.replace("EOF\n/bin/bash /etc/qip/reflex-route.sh\n", "EOF\n");
    let untimed = fixture.replace("systemctl restart qip-reflex-route.timer\n", "");
    let stale_check = fixture.replace("'$1 == \"338:\"", "'$1 == \"339:\"");
    let lax_check = fixture.replace("then\n  exit 0\nfi\n", "then\n  true\nfi\n");
    let other_device = fixture.replace("declare -p r g d", "declare -p r g");
    let other_service = fixture.replace(
        "ExecStart=/bin/bash /etc/qip/reflex-route.sh",
        "ExecStart=/bin/true",
    );
    let enabled = fixture.replace(
        "systemctl restart qip-reflex-route.timer\n",
        "systemctl restart qip-reflex-route.timer\nsystemctl enable qip-reflex-route.timer\n",
    );
    for (mutant, finding) in [
        (unguarded, "outside"),
        (fabric_gateway, "network-interfaces/0"),
        (tolerant, "does not exit 1"),
        (guessed, "guessed"),
        (after_main, "priority is 40000, not between 1 and 32765"),
        (at_main, "priority is 32766, not between 1 and 32765"),
        (at_zero, "priority is 0, not between 1 and 32765"),
        (unprioritised, "names no priority"),
        (
            variable_priority,
            "rule's priority is \"$p\", not a number written on the line",
        ),
        (
            compound_priority,
            "rule's priority is \"$p\", not a number written on the line",
        ),
        (
            variable_table,
            "table is \"$t\", not a number written on the line",
        ),
        (kernel_table, "not a table of its own"),
        (outside_script, "installed outside /etc/qip/reflex-route.sh"),
        (run_late, "after the environment file or the restart"),
        (never_run, "runs /etc/qip/reflex-route.sh 0 times"),
        (untimed, "nothing re-runs"),
        (stale_check, "do nothing while the rule"),
        (lax_check, "do nothing while the rule"),
        (other_device, "not the address, gateway and device"),
        (
            other_service,
            "lines, and the timer's service is the one that runs it",
        ),
        (enabled, "qip-reflex-route.timer is enabled"),
    ] {
        assert_ne!(
            mutant, fixture,
            "premise: the fixture mutant for {finding:?} differs"
        );
        let found = reflex_route_findings(&mutant);
        assert!(
            found.as_ref().is_err_and(|found| found.contains(finding)),
            "premise: the findings name {finding:?} for its fixture, got {found:?}"
        );
    }

    // Premise: a literal priority anywhere below the main table's rule is
    // read, through the re-check that names it, and one at 32765, the last
    // below it, is accepted.
    for priority in ["100", "32765"] {
        let literal = fixture
            .replace("priority 338\n", &format!("priority {priority}\n"))
            .replace("'$1 == \"338:\"", &format!("'$1 == \"{priority}:\""));
        assert_ne!(literal, fixture, "premise: the literal fixture differs");
        assert_eq!(
            reflex_route_findings(&literal),
            Ok(()),
            "premise: a rule at the literal priority {priority} is accepted"
        );
    }

    let template = qip_acceptance::read(BROKER_TEMPLATE);
    if let Err(finding) = reflex_route_findings(&template) {
        panic!("the broker's replies to a node do not leave by its Reflex interface: {finding}");
    }
}

// --- R12-FABRIC-10077, decision 33.343 item 14: the keyed spine's release.

const ORCH_KEYED_MESH: &str =
    "docs/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-keyed-mesh.patch";
const ORCH_CUSTODY_ACK: &str =
    "docs/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-custody-halt-ack.patch";
const ORCH_NODE_LINK: &str =
    "docs/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-node-cloud-run-link.patch";
const CAPITAL_SERIES: &str =
    "docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-custody-halt-series-qip-api.patch";
const CAPITAL_SEED_LIST: &str =
    "docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-infra-owner-supplied-protected.patch";
const KEYED_SPINE_SEED_LIST: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-seed-list-protected.patch";
const KEYED_SPINE_RELEASE: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-release-protected.patch";

/// The dev chain through the broker's Reflex interface, the three apps
/// patches in their own order, then the release patch that sets what they
/// read.
/// R12-FABRIC-10077's whole release in the order it lands, which every patch
/// a test applies may be sitting under in a tree the release has reached.
const LANE_RELEASE_ORDER: [&str; 12] = [
    NODE_ENABLE,
    EXEC_5075,
    FABRIC_BROKER,
    FABRIC_TOKEN,
    BROKER_REFLEX,
    ORCH_KEYED_MESH,
    ORCH_CUSTODY_ACK,
    ORCH_NODE_LINK,
    CAPITAL_SERIES,
    CAPITAL_SEED_LIST,
    KEYED_SPINE_SEED_LIST,
    KEYED_SPINE_RELEASE,
];

const KEYED_SPINE_CHAIN: [&str; 11] = [
    NODE_ENABLE,
    EXEC_5075,
    FABRIC_BROKER,
    FABRIC_TOKEN,
    BROKER_REFLEX,
    ORCH_KEYED_MESH,
    ORCH_CUSTODY_ACK,
    ORCH_NODE_LINK,
    // The seed-list patch below extends the line this one writes, so it is
    // applied first (it is harmless without its flip).
    CAPITAL_SEED_LIST,
    KEYED_SPINE_SEED_LIST,
    KEYED_SPINE_RELEASE,
];

/// A container env value in a rendered RunService manifest.
fn manifest_env(manifest: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = manifest.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.trim() == format!("- name: {name}"))?;
    lines
        .get(at + 1)?
        .trim()
        .strip_prefix("value: ")
        .map(|value| value.trim_matches('"').to_string())
}

/// The node ids dev's tfvars would plan under `execution_nodes`: the direct
/// entries minus any held entry (a `held = true` node is declared and never
/// provisioned, so no workload serves it).
fn declared_nodes(tfvars: &str) -> Vec<String> {
    let block = tfvars_block(tfvars, "execution_nodes = {").expect("dev declares execution_nodes");
    block
        .lines()
        .filter(|line| !line.starts_with("  ") || !line[2..].starts_with(' '))
        .filter_map(|line| {
            let id = line.trim().strip_suffix(" = {")?;
            id.starts_with('"')
                .then(|| id.trim_matches('"').to_string())
        })
        .filter(|id| {
            let node = tfvars_block(&block, &format!("\"{id}\" = {{")).unwrap_or_default();
            !node.lines().any(|line| code(line) == "held = true")
        })
        .collect()
}

#[test]
fn a_committed_configuration_arms_the_spine_sender() {
    // r57's callers reader: `MeshBackbone::open` was the only spine sender and
    // nothing committed set QIP_MESH_CELLS, so the dispatcher never ran in any
    // deployment. The configuration the release applies must name the cells
    // on the process that runs the dispatcher, in the keyed mode, with the
    // hash file, as one instance, and the node must reach it with its token.
    let release = Scratch::applying(&KEYED_SPINE_CHAIN);

    // Premise: the process is qip-api, it constructs the dispatcher, and the
    // variable it reads for its cells is the one asserted below.
    let mesh = release.read("backend/crates/apps/qip-api/src/mesh.rs");
    assert!(
        mesh.contains("CapitalDispatcher"),
        "qip-api no longer runs the dispatcher"
    );
    assert!(mesh.contains("pub const CELLS_VARIABLE: &str = \"QIP_MESH_CELLS\";"));
    assert!(mesh.contains("pub const SERVE_VARIABLE: &str = \"QIP_MESH_SERVE\";"));
    assert!(
        mesh.contains("pub const TOKEN_HASHES_VARIABLE: &str = \"QIP_MESH_TOKEN_HASHES_FILE\";")
    );

    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let nodes = declared_nodes(&tfvars);
    assert!(!nodes.is_empty(), "premise: dev declares a node to serve");
    assert!(
        tfvars
            .lines()
            .any(|line| code(line) == "execution_nodes_enabled = true"),
        "premise: the chain enables dev's nodes, which is when the spine is served"
    );

    let api = release.read("infrastructure/gitops/envs/dev/api.yaml");
    let mut cells: Vec<String> = manifest_env(&api, "QIP_MESH_CELLS")
        .expect("dev's API manifest names no QIP_MESH_CELLS")
        .split(',')
        .map(str::to_string)
        .collect();
    cells.sort();
    let mut declared = nodes.clone();
    declared.sort();
    assert_eq!(
        cells, declared,
        "the served cells are not exactly dev's declared nodes"
    );
    assert_eq!(
        manifest_env(&api, "QIP_MESH_SERVE").as_deref(),
        Some("keyed")
    );
    assert_eq!(
        manifest_env(&api, "QIP_MESH_TOKEN_HASHES_FILE").as_deref(),
        Some("/var/run/secrets/qip/mesh-token-hashes/mesh-token-hashes")
    );
    assert!(
        api.contains("          external: qip-mesh-token-hashes-dev\n"),
        "the hash file's secret is not mounted"
    );
    // The file the variable names is in the directory the volume is mounted at.
    assert!(
        api.contains("        mountPath: /var/run/secrets/qip/mesh-token-hashes\n")
            && api.contains("      - name: mesh-token-hashes\n        mountPath:"),
        "the hash file's volume is not mounted where QIP_MESH_TOKEN_HASHES_FILE points"
    );
    assert!(
        api.contains("      minInstanceCount: 1\n      maxInstanceCount: 1\n"),
        "the API is not exactly one instance while it serves the spine"
    );

    let invokers = release.read("infrastructure/gitops/envs/dev/invokers.yaml");
    for node in &nodes {
        assert!(
            invokers.contains(&format!("  member: serviceAccount:qip-exec-{node}-dev@")),
            "{node}'s account is not an invoker of the API"
        );
    }

    let catalogue = release.read("infrastructure/terraform/catalogue.tf");
    assert!(catalogue.contains(
        "api_mesh_env = var.execution_nodes_enabled ? {\n    QIP_MESH_SERVE = \"keyed\"\n    QIP_MESH_CELLS = join(\",\", sort(keys(var.execution_nodes)))\n  } : {}"
    ));

    let node_template =
        release.read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    assert!(
        node_template.contains(
            "\nQIP_MESH_PEER=${mesh_centre_url}\nQIP_MESH_TOKEN_FILE=$RUN_DIR/mesh-token\n"
        )
    );
    assert!(
        release
            .read("infrastructure/terraform/main.tf")
            .contains("mesh_centre_url = module.cloud_run[\"api\"].uri")
    );

    for workflow in [
        ".github/workflows/infra.yml",
        "scripts/agent-guard-pins/infra.yml.txt",
    ] {
        let text = release.read(workflow);
        let owner = text
            .lines()
            .find(|line| line.contains("qip-github-app-argocd qip-github-app-kargo"))
            .unwrap_or_else(|| panic!("{workflow} has no owner_supplied list"));
        assert!(
            owner.contains("qip-mesh-token-hashes"),
            "{workflow} does not seed the hash file's slot as an owner-supplied secret"
        );
    }
}

const ADR_0759_ACCEPT: &str =
    "docs/blueprint/lanes/wave1204-B136-R12-ARCH-9012-adr-0759-accept-protected.patch";

/// R12-ARCH-9012 (decision 33.13): accepting ADR 0759 is two edits in two
/// files, the record's Status and the index row. One without the other leaves
/// the register saying the record is both Proposed and Accepted.
#[test]
fn adr_0759_acceptance_patch_flips_status_and_index_together() {
    let release = Scratch::applying(&[ADR_0759_ACCEPT]);
    let dir = repository_root().join("docs/adr");
    let file = std::fs::read_dir(&dir)
        .expect("docs/adr")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("0759-"))
        .expect("premise: ADR 0759 exists");
    let adr = release.read(&format!("docs/adr/{file}"));
    let status = adr
        .lines()
        .find(|l| l.starts_with("- **Status**"))
        .expect("a Status line");
    assert!(
        status.starts_with("- **Status**: Accepted") && !adr.contains("Proposed 2026-12-18"),
        "after the patch the record is not Accepted: {status}"
    );
    assert!(adr.contains("33.13"), "the acceptance names decision 33.13");
    // documentation.rs refuses any record without this heading; the drafted
    // record lacked it, so the patch that accepts it supplies it.
    assert!(
        adr.contains("## What it costs"),
        "the accepted record states no cost, which documentation.rs refuses"
    );
    let index = release.read("docs/adr/README.md");
    let row = index
        .lines()
        .find(|l| l.starts_with("| [0759]("))
        .expect("the index lists ADR 0759");
    assert!(
        row.contains("*Accepted*") && !row.contains("*Proposed"),
        "after the patch the index row is not Accepted: {row}"
    );
}

const ADR_0757_ACCEPT: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-adr-0757-accept-protected.patch";

/// Decision 33.410 accepts ADR 0757 by a protected patch at the release step.
/// Without it the record reads "Proposed 2026-12-13, for the owner" after the
/// release, and R12-FABRIC-10077 waits on an act nobody is scheduled to do.
///
/// Mutations, each restored byte for byte (2026-12-19): dropping the README
/// hunk from the patch fails this test, and so does dropping the Status hunk.
#[test]
fn adr_0757_acceptance_patch_flips_status_and_index_together() {
    let release = Scratch::applying(&[ADR_0757_ACCEPT]);
    let dir = repository_root().join("docs/adr");
    let file = std::fs::read_dir(&dir)
        .expect("docs/adr")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("0757-"))
        .expect("premise: ADR 0757 exists");
    let before = std::fs::read_to_string(dir.join(&file)).expect("read ADR 0757");
    assert!(
        before.contains("- **Status**: Proposed 2026-12-13"),
        "premise: the committed record is still proposed"
    );
    let adr = release.read(&format!("docs/adr/{file}"));
    let status = adr
        .lines()
        .find(|l| l.starts_with("- **Status**"))
        .expect("a Status line");
    assert!(
        status.starts_with("- **Status**: Accepted") && !adr.contains("Proposed 2026-12-13"),
        "after the patch the record is not Accepted: {status}"
    );
    assert!(
        adr.contains("decision 33.410"),
        "the acceptance names decision 33.410"
    );
    assert!(
        adr.contains("## What it costs"),
        "the accepted record states no cost, which documentation.rs refuses"
    );
    let index = release.read("docs/adr/README.md");
    let row = index
        .lines()
        .find(|l| l.starts_with("| [0757]("))
        .expect("the index lists ADR 0757");
    assert!(
        row.contains("*Accepted*") && !row.contains("*Proposed"),
        "after the patch the index row is not Accepted: {row}"
    );
}

/// The two acceptance patches edit index rows two lines apart. With three
/// lines of context ADR 0759's patch carried ADR 0757's proposed row, so it
/// stopped the release step whenever 0757 was accepted first. Each now carries
/// one line, and both orders must land both rows.
///
/// Mutation, restored byte for byte (2026-12-19): putting back ADR 0759's
/// patch with its earlier three lines of context fails this test.
#[test]
fn the_two_adr_acceptance_patches_apply_in_either_order() {
    for order in [
        [ADR_0759_ACCEPT, ADR_0757_ACCEPT],
        [ADR_0757_ACCEPT, ADR_0759_ACCEPT],
    ] {
        let release = Scratch::applying(&order);
        let index = release.read("docs/adr/README.md");
        for prefix in ["| [0757](", "| [0759]("] {
            let row = index
                .lines()
                .find(|l| l.starts_with(prefix))
                .unwrap_or_else(|| panic!("the index lists {prefix}"));
            assert!(
                row.contains("*Accepted*"),
                "applied as {order:?}, the row is not Accepted: {row}"
            );
        }
    }
}

const BOUNDARY_SELFCHECK: &str =
    "docs/blueprint/lanes/wave1204-B132-R12-ARCH-9071-agent-boundary-selfcheck-protected.patch";

/// R12-ARCH-9071: after the patch the boundary workflow has a dispatch trigger
/// and a self-check job that runs the script with nothing allowed to fail
/// quietly, while the job `branch_rules.rs` pins keeps its name.
#[test]
fn the_selfcheck_patch_adds_a_dispatchable_job_that_cannot_fail_open() {
    let release = Scratch::applying(&[BOUNDARY_SELFCHECK]);
    let text = release.read(".github/workflows/agent-boundary.yml");
    let lines: Vec<&str> = text.lines().collect();
    let line_at = |needle: &str| {
        lines
            .iter()
            .position(|l| l.trim_end() == needle)
            .unwrap_or_else(|| panic!("no line {needle:?} in the patched workflow"))
    };
    // `workflow_dispatch:` is a top-level key under `on:`.
    let on = line_at("on:");
    let jobs = line_at("jobs:");
    let dispatch = lines[on..jobs]
        .iter()
        .position(|l| l.starts_with("  workflow_dispatch:"))
        .expect("workflow_dispatch is not a trigger under `on:`");
    assert!(on + dispatch < jobs);
    // The pinned job keeps its name.
    assert!(
        lines.iter().any(|l| l.trim() == "name: agent boundary"),
        "the boundary job lost the name branch_rules.rs pins"
    );
    assert_eq!(
        selfcheck_job_findings(&text),
        Vec::<String>::new(),
        "the workflow can skip, defer or fail open"
    );
    // The self-check job: its name, and a block holding the run step.
    let name_at = lines
        .iter()
        .position(|l| l.trim() == "name: guard-suite refusal self-check")
        .expect("no job named `guard-suite refusal self-check`");
    let block: Vec<&str> = lines[name_at..]
        .iter()
        .take_while(|l| !l.starts_with("  ") || l.starts_with("   ") || l.trim().is_empty())
        .copied()
        .collect();
    assert!(
        block
            .iter()
            .any(|l| l.trim() == "run: node scripts/agent-boundary-selfcheck.mjs"),
        "the job does not run the self-check script: {block:?}"
    );
}

/// The jobs of a workflow as (id, body lines): a job header is a line indented
/// exactly two spaces that is a key, below `jobs:`.
fn workflow_jobs(text: &str) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    let mut in_jobs = false;
    for line in text.lines() {
        if line.trim_end() == "jobs:" {
            in_jobs = true;
            continue;
        }
        if !in_jobs {
            continue;
        }
        let header = line.starts_with("  ")
            && !line.starts_with("   ")
            && !line.trim_start().starts_with('#')
            && line.trim_end().ends_with(':');
        if header {
            out.push((line.trim().trim_end_matches(':').to_string(), Vec::new()));
        } else if let Some((_, body)) = out.last_mut() {
            body.push(line.to_string());
        }
    }
    out
}

/// The code part of a workflow line: the line without a full-line or trailing
/// `#` comment.
fn yaml_code(line: &str) -> &str {
    if line.trim_start().starts_with('#') {
        return "";
    }
    line.split(" #").next().unwrap_or(line)
}

/// The value of every `key:` occurrence on a code line, wherever it sits: at
/// the start, after `- `, or inside a flow `{ ... }` or `[ ... ]` mapping. A
/// key is a whole word followed by optional whitespace and a colon. The value
/// runs to the next `,` or the closing `}` of the mapping (a `${{ ... }}`
/// expression is taken whole), and is trimmed. The line-start test this
/// replaced saw `if:` only at the start of a line or after `- `, so
/// `- { run: x, if: false }` and `needs: [boundary]` in a flow mapping passed.
fn yaml_key_values(code: &str, key: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    for (at, _) in code.match_indices(key) {
        let before_ok = at == 0
            || !(bytes[at - 1].is_ascii_alphanumeric()
                || bytes[at - 1] == b'_'
                || bytes[at - 1] == b'-');
        let rest = &code[at + key.len()..];
        // A YAML key may be quoted: `"if": false`, `'needs': [boundary]`. The
        // opening quote is a non-word byte, so `before_ok` already admits it;
        // one closing quote is stepped over before the colon.
        let rest = rest
            .strip_prefix('"')
            .or_else(|| rest.strip_prefix('\''))
            .unwrap_or(rest);
        let Some(value) = rest.trim_start().strip_prefix(':') else {
            continue;
        };
        if !before_ok || value.starts_with(':') {
            continue;
        }
        let value = value.trim_start();
        let end = if value.starts_with("${{") {
            value.find("}}").map_or(value.len(), |e| e + 2)
        } else {
            value.find([',', '}']).unwrap_or(value.len())
        };
        out.push(value[..end].trim().to_string());
    }
    out
}

/// Whether an `if:` value is a constant that is never true.
fn constant_falsy(value: &str) -> bool {
    let v = value.trim();
    let v = v
        .strip_prefix("${{")
        .and_then(|r| r.strip_suffix("}}"))
        .unwrap_or(v)
        .trim();
    let v = v.trim_matches(|c| c == '\'' || c == '"').trim();
    if matches!(v, "" | "false" | "0" | "null" | "!true") {
        return true;
    }
    // `1 == 2`: two different integer literals.
    if let Some((a, b)) = v.split_once("==")
        && let (Ok(a), Ok(b)) = (a.trim().parse::<i64>(), b.trim().parse::<i64>())
    {
        return a != b;
    }
    false
}

/// What would let a job pass without running: a `continue-on-error` in any
/// spelling (searched on the code part of every line), and an `if:` anywhere on
/// a code line, in any spelling, whose value is a constant that is never true.
fn fail_open_findings(text: &str) -> Vec<String> {
    let mut findings = Vec::new();
    for line in text.lines() {
        let code = yaml_code(line);
        if code.contains("continue-on-error") {
            findings.push(format!("continue-on-error: {}", line.trim()));
        }
        for value in yaml_key_values(code, "if") {
            if constant_falsy(&value) {
                findings.push(format!(
                    "a constant-false condition `{value}`: {}",
                    line.trim()
                ));
            }
        }
    }
    findings
}

/// Every way the patched `agent-boundary.yml` can skip, defer or fail open its
/// two jobs, judged per job on the code part of every line: the `agent
/// boundary` job's `if:` occurrences, wherever they are, are exactly the
/// dispatch exemption; the self-check job has no `if` and no `needs` key at
/// all and checks out the default branch; and nothing fails open.
fn selfcheck_job_findings(text: &str) -> Vec<String> {
    let mut findings = Vec::new();
    let jobs = workflow_jobs(text);
    let body = |id: &str| -> Vec<String> {
        jobs.iter()
            .find(|(j, _)| j == id)
            .map(|(_, b)| b.iter().map(|l| yaml_code(l).to_string()).collect())
            .unwrap_or_default()
    };
    let boundary = body("boundary");
    let selfcheck = body("guard-suite-refusal");
    if boundary.is_empty() {
        findings.push("the `boundary` job is missing".to_string());
    }
    if selfcheck.is_empty() {
        findings.push("the `guard-suite-refusal` job is missing".to_string());
    }
    let ifs: Vec<String> = boundary
        .iter()
        .flat_map(|l| yaml_key_values(l, "if"))
        .collect();
    if ifs != vec!["github.event_name != 'workflow_dispatch'".to_string()] {
        findings.push(format!(
            "the `agent boundary` job's `if:` occurrences are {ifs:?}, not exactly the dispatch exemption"
        ));
    }
    for line in &selfcheck {
        for key in ["if", "needs"] {
            if !yaml_key_values(line, key).is_empty() {
                findings.push(format!(
                    "the self-check job can be skipped or reordered by `{key}:` in: {}",
                    line.trim()
                ));
            }
        }
    }
    if !selfcheck
        .iter()
        .any(|l| l.trim() == "ref: ${{ github.event.repository.default_branch }}")
    {
        findings.push("the self-check does not check out the default branch".to_string());
    }
    findings.extend(fail_open_findings(text));
    findings
}

#[test]
fn the_fail_open_scan_flags_each_spelling_and_ignores_a_comment() {
    for bad in [
        "      - continue-on-error: true",
        "      - { run: x, continue-on-error: true }",
        "    continue-on-error: true",
        "    if: false",
        "    if: ${{ false }}",
        "      - { run: x, if: false }",
        "      - { if: false, run: x }",
        "    if: ${{ 1 == 2 }}",
        "    if: ''",
        "    if: 0",
        "    \"if\": false",
        "    'if': false",
        "      - { run: x, \"if\": false }",
    ] {
        assert_eq!(fail_open_findings(bad).len(), 1, "not flagged: {bad}");
    }
    assert!(fail_open_findings("    # a continue-on-error would hide it").is_empty());
    assert!(fail_open_findings("    if: github.event_name != 'workflow_dispatch'").is_empty());
    assert!(fail_open_findings("    name: modify: x # if: false").is_empty());
    // `needs` in a flow mapping is a key the per-job scan finds.
    assert_eq!(
        yaml_key_values("      - { run: x, needs: [boundary] }", "needs"),
        vec!["[boundary]".to_string()]
    );
    assert_eq!(
        yaml_key_values("    needs: boundary", "needs"),
        vec!["boundary".to_string()]
    );
    assert_eq!(
        yaml_key_values("    \"needs\": boundary", "needs"),
        vec!["boundary".to_string()]
    );
    assert_eq!(
        yaml_key_values("    'needs': [boundary]", "needs"),
        vec!["[boundary]".to_string()]
    );
    assert!(yaml_key_values("    name: needs", "needs").is_empty());
    assert!(yaml_key_values("    xif: false", "if").is_empty());
}

/// The per-job check is exercised on the patched tree itself: each mutation of
/// the self-check job, and of the boundary job, that the check exists to refuse
/// is applied to the scratch copy and must produce a finding that names it.
#[test]
fn a_mutated_selfcheck_job_in_the_patched_tree_fails_the_per_job_check() {
    let release = Scratch::applying(&[BOUNDARY_SELFCHECK]);
    let text = release.read(".github/workflows/agent-boundary.yml");
    assert_eq!(
        selfcheck_job_findings(&text),
        Vec::<String>::new(),
        "premise: the patched workflow is clean"
    );
    let run = "        run: node scripts/agent-boundary-selfcheck.mjs";
    assert!(
        text.contains(run),
        "premise: the run step is where the mutations anchor"
    );
    let cases = [
        (
            "a flow-mapped step with if: false",
            format!("      - {{ run: x, if: false }}\n{run}"),
            "if",
        ),
        (
            "needs: boundary",
            format!("    needs: boundary\n{run}"),
            "needs",
        ),
        (
            "needs in a flow mapping",
            format!("      - {{ run: x, needs: [boundary] }}\n{run}"),
            "needs",
        ),
        (
            "continue-on-error in a flow mapping",
            format!("      - {{ run: x, continue-on-error: true }}\n{run}"),
            "continue-on-error",
        ),
        (
            "a quoted needs",
            format!("    \"needs\": boundary\n{run}"),
            "needs",
        ),
        (
            "a falsy expression",
            format!("      - {{ if: ${{{{ 1 == 2 }}}}, run: x }}\n{run}"),
            "if",
        ),
    ];
    for (name, replacement, key) in cases {
        let mutated = text.replace(run, &replacement);
        assert_ne!(mutated, text, "premise: {name} changed the workflow");
        let findings = selfcheck_job_findings(&mutated);
        assert!(
            findings.iter().any(|f| f.contains(key)),
            "{name} was not refused: {findings:?}"
        );
    }
    // The boundary job: any other `if:` anywhere in it, or none, is refused.
    let boundary_if = "    if: github.event_name != 'workflow_dispatch'";
    assert!(
        text.contains(boundary_if),
        "premise: the exemption is present"
    );
    for (name, mutated) in [
        ("if: false", text.replace(boundary_if, "    if: false")),
        (
            "a quoted if",
            text.replace(boundary_if, &format!("{boundary_if}\n    \"if\": false")),
        ),
        (
            "the exemption removed",
            text.replace(&format!("{boundary_if}\n"), ""),
        ),
        (
            "a second if",
            text.replace(
                boundary_if,
                &format!(
                    "{boundary_if}\n    steps_if_: x\n      - {{ run: y, if: github.actor == 'a' }}"
                ),
            ),
        ),
    ] {
        assert!(
            selfcheck_job_findings(&mutated)
                .iter()
                .any(|f| f.contains("exactly the dispatch exemption")),
            "{name} on the boundary job was not refused"
        );
    }
}

/// What the include scan found in one file: the literal paths, and the
/// include sites whose argument is not a single string literal.
struct IncludeScan {
    literals: Vec<String>,
    refused: Vec<String>,
}

/// Scan one Rust source for `include_str!`, `include_bytes!` and `include!`.
/// It reads the whole text with a small lexer (comments and string contents
/// are skipped, so a doc comment or a test fixture naming a macro is not an
/// include), accepts whitespace or newlines anywhere between the delimiter and
/// the literal, and reads plain and raw (`r"..."`, `r#"..."#`) literals. An
/// argument that is not exactly one string literal (`concat!`, `env!`, a
/// constant) cannot be resolved to a path, so it is refused rather than
/// skipped: a path nobody can read is a path nobody checks against the image.
fn scan_includes(text: &str) -> IncludeScan {
    let b: Vec<char> = text.chars().collect();
    let mut scan = IncludeScan {
        literals: Vec::new(),
        refused: Vec::new(),
    };
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    // Skip whitespace and comments from `i`.
    fn skip_trivia(b: &[char], mut i: usize) -> usize {
        loop {
            while i < b.len() && b[i].is_whitespace() {
                i += 1;
            }
            if i + 1 < b.len() && b[i] == '/' && b[i + 1] == '/' {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            } else if i + 1 < b.len() && b[i] == '/' && b[i + 1] == '*' {
                // Block comments nest in Rust: `/* /* */ include_str!("x") */` is
                // all comment, and the first `*/` closes only the inner one.
                i += 2;
                let mut depth = 1usize;
                while i < b.len() && depth > 0 {
                    if i + 1 < b.len() && b[i] == '/' && b[i + 1] == '*' {
                        depth += 1;
                        i += 2;
                    } else if i + 1 < b.len() && b[i] == '*' && b[i + 1] == '/' {
                        depth -= 1;
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
            } else {
                return i;
            }
        }
    }
    // A string literal at `i` (plain or raw): its content and the index after it.
    fn literal_at(b: &[char], i: usize) -> Option<(String, usize)> {
        if b.get(i) == Some(&'"') {
            let mut j = i + 1;
            let mut out = String::new();
            while j < b.len() && b[j] != '"' {
                if b[j] == '\\' && j + 1 < b.len() {
                    j += 1;
                }
                out.push(b[j]);
                j += 1;
            }
            return (j < b.len()).then(|| (out, j + 1));
        }
        if b.get(i) == Some(&'r') {
            let mut j = i + 1;
            let mut hashes = 0;
            while b.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if b.get(j) != Some(&'"') {
                return None;
            }
            j += 1;
            let start = j;
            while j < b.len() {
                if b[j] == '"' && (0..hashes).all(|k| b.get(j + 1 + k) == Some(&'#')) {
                    return Some((b[start..j].iter().collect(), j + 1 + hashes));
                }
                j += 1;
            }
        }
        None
    }
    let mut i = 0;
    while i < b.len() {
        // Comments.
        if b[i] == '/' && b.get(i + 1) == Some(&'/') {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if b[i] == '/' && b.get(i + 1) == Some(&'*') {
            i = skip_trivia(&b, i);
            continue;
        }
        // A char literal (`'"'`, `'\\''`, `b'"'`) is skipped whole, so the quote inside
        // it does not open a string that swallows the real include after it. A
        // lifetime (`'a`) has no closing quote one character on, and is left alone.
        if b[i] == '\'' {
            if b.get(i + 1) == Some(&'\\') {
                if let Some(end) = (i + 3..(i + 10).min(b.len())).find(|&k| b[k] == '\'') {
                    i = end + 1;
                    continue;
                }
            } else if b.get(i + 2) == Some(&'\'') {
                i += 3;
                continue;
            }
            i += 1;
            continue;
        }
        // String contents (a raw string is a literal at an `r` that is not part of a word).
        let word_start = i == 0 || !is_ident(b[i - 1]);
        if (b[i] == '"' || (b[i] == 'r' && word_start))
            && let Some((_, next)) = literal_at(&b, i)
        {
            i = next;
            continue;
        }
        // A macro name at a word start.
        if word_start && is_ident(b[i]) {
            let end = (i..b.len()).find(|&k| !is_ident(b[k])).unwrap_or(b.len());
            let name: String = b[i..end].iter().collect();
            if matches!(name.as_str(), "include_str" | "include_bytes" | "include")
                && b.get(end) == Some(&'!')
            {
                let open = skip_trivia(&b, end + 1);
                if matches!(b.get(open), Some('(') | Some('[') | Some('{')) {
                    let arg = skip_trivia(&b, open + 1);
                    let single = literal_at(&b, arg).and_then(|(lit, after)| {
                        let mut k = skip_trivia(&b, after);
                        if b.get(k) == Some(&',') {
                            k = skip_trivia(&b, k + 1);
                        }
                        matches!(b.get(k), Some(')') | Some(']') | Some('}')).then_some(lit)
                    });
                    match single {
                        Some(lit) => scan.literals.push(lit),
                        None => scan.refused.push(format!(
                            "{name}! whose argument is not a single string literal"
                        )),
                    }
                }
            }
            i = end;
            continue;
        }
        i += 1;
    }
    scan
}

/// Every include literal in `files` (repository path, text), as (file, literal).
fn include_literals(files: &[(String, String)]) -> Vec<(String, String)> {
    files
        .iter()
        .flat_map(|(path, text)| {
            scan_includes(text)
                .literals
                .into_iter()
                .map(|l| (path.clone(), l))
        })
        .collect()
}

/// Lexically resolve `rel` against the directory of `file`; both are `/`
/// separated, and the result is `None` if it climbs above the root.
fn resolve(file: &str, rel: &str) -> Option<String> {
    let mut parts: Vec<&str> = file.split('/').collect();
    parts.pop();
    for piece in rel.split('/') {
        match piece {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

/// The `COPY <src> <dest>` pairs of the Dockerfile's build stage that are
/// not `--from` copies.
fn build_stage_copies(dockerfile: &str) -> Vec<(String, String)> {
    let mut in_build = false;
    let mut out = Vec::new();
    for line in dockerfile.lines() {
        let t = line.trim();
        if t.starts_with("FROM ") {
            in_build = t.ends_with(" AS build");
            continue;
        }
        if in_build && t.starts_with("COPY ") && !t.contains("--from") {
            let args: Vec<&str> = t["COPY ".len()..].split_whitespace().collect();
            if let [src, dest] = args[..] {
                out.push((src.to_string(), dest.to_string()));
            }
        }
    }
    out
}

/// Includes in `files` (repository paths under `backend/`) whose target is
/// outside `backend/` and has no matching COPY in the build stage. In the image
/// `backend/` is `/src`, so a crate file's image path is `/src/<rest>`.
fn uncopied_includes(files: &[(String, String)], dockerfile: &str) -> Vec<String> {
    let copies = build_stage_copies(dockerfile);
    let mut findings = Vec::new();
    for (file, text) in files {
        for refused in scan_includes(text).refused {
            findings.push(format!("{file}: {refused}"));
        }
    }
    for (file, literal) in include_literals(files) {
        let Some(repo_target) = resolve(&file, &literal) else {
            findings.push(format!("{file}: {literal} climbs above the repository"));
            continue;
        };
        if repo_target.starts_with("backend/") {
            continue; // inside the one directory the build stage copies
        }
        let image_file = format!("src/{}", file.trim_start_matches("backend/"));
        let image_target = resolve(&image_file, &literal).unwrap_or_default();
        let image_target = format!("/{image_target}");
        let covered = copies.iter().any(|(src, dest)| {
            src.trim_end_matches('/') == repo_target
                && (dest == &image_target
                    || (dest.ends_with('/')
                        && format!(
                            "{dest}{}",
                            repo_target.rsplit('/').next().unwrap_or_default()
                        ) == image_target))
        });
        if !covered {
            findings.push(format!(
                "{file}: {literal} reads {repo_target}, which is outside backend/, and the Dockerfile's build stage has no `COPY {repo_target} {image_target}`"
            ));
        }
    }
    findings
}

fn crate_sources() -> Vec<(String, String)> {
    let root = repository_root();
    let mut stack = vec![root.join("backend/crates")];
    let mut out = Vec::new();
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).expect("read_dir").flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "target" && name != "tests" {
                    stack.push(path);
                }
            } else if name.ends_with(".rs") && path.to_string_lossy().contains("/src/") {
                let rel = path
                    .strip_prefix(&root)
                    .expect("under root")
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, std::fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    out
}

const NODE_CATALOGUE_AUTHORITY: &str =
    "docs/blueprint/lanes/wave1204-B29-R12-GOV-6120-node-catalogue-authority.patch";

/// R12-GOV-6120: the image build copies only `backend/`, so a crate that embeds
/// a file from outside it compiles on a laptop and fails in the image. The
/// B29 patch's `include_str!` of `data/datasets/universe.json` was that.
#[test]
fn every_include_reaching_outside_backend_has_a_copy_in_the_build_stage() {
    let dockerfile = read_repo("infrastructure/docker/Dockerfile");
    let sources = crate_sources();
    assert!(
        sources.len() > 100,
        "premise: the crate sources were read, got {}",
        sources.len()
    );
    assert!(
        !build_stage_copies(&dockerfile).is_empty(),
        "premise: the build stage's COPY lines were parsed"
    );
    // A scan that finds nothing passes any tree, so the real one must find the
    // includes that are there (qip-events embeds its consumers lock).
    let found = include_literals(&sources);
    assert!(
        found
            .iter()
            .any(|(file, lit)| file.ends_with("qip-events/src/retirement.rs")
                && lit.ends_with("consumers.lock.json")),
        "premise: the scan found no include in qip-events/src/retirement.rs among {} literals",
        found.len()
    );
    assert_eq!(
        uncopied_includes(&sources, &dockerfile),
        Vec::<String>::new()
    );

    // The patch, applied to a scratch tree, adds the include this suite exists for.
    let release = Scratch::applying(&[NODE_CATALOGUE_AUTHORITY]);
    let patched_path = "backend/crates/apps/qip-edge-node/src/product_classes.rs";
    let patched = vec![(patched_path.to_string(), release.read(patched_path))];
    let literals = include_literals(&patched);
    assert_eq!(
        literals.len(),
        1,
        "premise: the patch adds exactly one include: {literals:?}"
    );
    assert!(
        literals[0].1.ends_with("data/datasets/universe.json"),
        "premise: it is the catalogue: {literals:?}"
    );
    assert_eq!(
        uncopied_includes(&patched, &dockerfile),
        Vec::<String>::new(),
        "the Dockerfile's build stage does not carry what the patch embeds"
    );
    // Without the COPY the same patch is caught, and the finding names the file.
    let without: String = dockerfile
        .lines()
        .filter(|l| !l.contains("universe.json"))
        .collect::<Vec<_>>()
        .join("\n");
    let findings = uncopied_includes(&patched, &without);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(
        findings[0].contains("data/datasets/universe.json"),
        "{findings:?}"
    );
}

const NODE_BOOK_OWNERSHIP: &str =
    "docs/blueprint/lanes/wave1204-B29-R12-EXEC-1067-node-arms-book-ownership.patch";
const NODE_REPRICE_ADMISSION: &str =
    "docs/blueprint/lanes/wave1204-B83-R12-GOV-6127-reprice-admission-apps.patch";
const NODE_LEDGER_LAG: &str =
    "docs/blueprint/lanes/wave1204-B83-R12-RES-10127-ledger-lag-apps.patch";
const NODE_UPLINK_OUTLOOK: &str =
    "docs/blueprint/lanes/wave1204-B83-R12-RES-10131-uplink-outlook-apps.patch";

/// R12-EXEC-1067: the arming patch applies to the committed tree alone, and in
/// the chain with the catalogue patch and lane B83's two apps patches, in either
/// order. It did not apply alone: its `main.rs` hunk was written against the
/// lines the catalogue patch adds, so a release that took it first, or took only
/// it, stopped on a hunk failure nothing in CI named.
///
/// Mutation: re-anchor its `main.rs` hunk on the catalogue patch's
/// `with_catalogue_authority` line - the alone case fails on the apply.
#[test]
fn the_book_ownership_arming_patch_applies_alone_and_in_either_order_with_its_neighbours() {
    let call = "qip_edge_node::book_ownership::armed(cell_config)";
    let main = "backend/crates/apps/qip-edge-node/src/main.rs";
    for chain in [
        vec![NODE_BOOK_OWNERSHIP],
        vec![NODE_CATALOGUE_AUTHORITY, NODE_BOOK_OWNERSHIP],
        vec![NODE_BOOK_OWNERSHIP, NODE_CATALOGUE_AUTHORITY],
        vec![
            NODE_CATALOGUE_AUTHORITY,
            NODE_BOOK_OWNERSHIP,
            NODE_REPRICE_ADMISSION,
            NODE_LEDGER_LAG,
            NODE_UPLINK_OUTLOOK,
        ],
        vec![
            NODE_UPLINK_OUTLOOK,
            NODE_LEDGER_LAG,
            NODE_REPRICE_ADMISSION,
            NODE_BOOK_OWNERSHIP,
            NODE_CATALOGUE_AUTHORITY,
        ],
    ] {
        let release = Scratch::applying(&chain);
        let text = release.read(main);
        assert!(
            text.contains(call),
            "premise: the arming call is in main.rs after {chain:?}"
        );
        // Exactly once, and inside `cell_configuration`, where `run` and `replay`
        // both read it.
        assert_eq!(text.matches(call).count(), 1, "{chain:?}");
        let start = text
            .find("fn cell_configuration(config: &NodeConfig)")
            .expect("premise: main.rs defines cell_configuration");
        let end = text[start..]
            .find("\n}\n")
            .map(|o| start + o)
            .expect("the function ends");
        assert!(
            text[start..end].contains(call),
            "the arming call left cell_configuration: {chain:?}"
        );
    }
}

fn read_repo(relative: &str) -> String {
    let path = repository_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn the_include_scan_sees_a_wrapped_a_spaced_and_a_raw_include() {
    let up = "../../../../../data/x.json";
    let wrapped = format!("const A: &str = include_str!(\n    \"{up}\"\n);");
    let spaced = format!("const B: &str = include_str!( \"{up}\" );");
    let raw = format!("const C: &str = include_str!(r\"{up}\");");
    let hashed = format!("const D: &[u8] = include_bytes!(r#\"{up}\"#);");
    let bare = format!("include!(\"{up}\");");
    for (name, src) in [
        ("wrapped", &wrapped),
        ("spaced", &spaced),
        ("raw", &raw),
        ("hashed raw", &hashed),
        ("include!", &bare),
    ] {
        let found = scan_includes(src);
        assert_eq!(
            found.literals,
            vec![up.to_string()],
            "{name} include not found"
        );
        assert!(found.refused.is_empty(), "{name}: {:?}", found.refused);
    }
    // A mention in a comment or a string is not an include.
    let quiet = format!(
        "// include_str!(\"{up}\")\nlet s = \"include_str!(\\\"{up}\\\")\";\n/* include!(\"{up}\") */"
    );
    assert!(scan_includes(&quiet).literals.is_empty(), "{quiet}");
    assert!(scan_includes(&quiet).refused.is_empty());
}

#[test]
fn an_include_whose_argument_is_not_one_string_literal_is_refused_by_file_name() {
    for arg in [
        "include!(concat!(env!(\"OUT_DIR\"), \"/x.rs\"));",
        "const A: &str = include_str!(concat!(\"../\", \"x\"));",
        "const B: &[u8] = include_bytes!(PATH);",
    ] {
        let files = vec![(
            "backend/crates/apps/qip-x/src/lib.rs".to_string(),
            arg.to_string(),
        )];
        let findings = uncopied_includes(&files, "FROM x AS build\nCOPY backend/ .\n");
        assert_eq!(findings.len(), 1, "{arg}: {findings:?}");
        assert!(
            findings[0].starts_with("backend/crates/apps/qip-x/src/lib.rs:"),
            "{findings:?}"
        );
    }
}

/// The destination side: the file must land where `../` x5 from the crate
/// resolves in the image, `/data/datasets/universe.json`. A COPY to
/// `/data/universe.json` puts it somewhere the compiler never looks.
#[test]
fn a_copy_to_the_wrong_destination_is_reported() {
    let dockerfile = read_repo("infrastructure/docker/Dockerfile");
    let patched_path = "backend/crates/apps/qip-edge-node/src/product_classes.rs";
    let files = vec![(
        patched_path.to_string(),
        "const CATALOGUE: &str = include_str!(\"../../../../../data/datasets/universe.json\");"
            .to_string(),
    )];
    assert!(
        uncopied_includes(&files, &dockerfile).is_empty(),
        "premise: the real Dockerfile covers it"
    );
    let wrong = dockerfile.replace("/data/datasets/universe.json\n", "/data/universe.json\n");
    assert_ne!(wrong, dockerfile, "premise: the destination was rewritten");
    let findings = uncopied_includes(&files, &wrong);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(
        findings[0].contains("/data/datasets/universe.json"),
        "{findings:?}"
    );
}

#[test]
fn the_include_scan_survives_a_quote_char_literal_and_a_nested_comment() {
    let up = "../../../../../data/x.json";
    // A quote char literal must not open a string that swallows the include.
    for (name, src) in [
        (
            "a quote char",
            format!("let q = '\"'; const A: &str = include_str!(\"{up}\");"),
        ),
        (
            "a byte quote char",
            format!("let q = b'\"'; const A: &str = include_str!(\"{up}\");"),
        ),
        (
            "an escaped quote char",
            format!("let q = '\\''; const A: &str = include_str!(\"{up}\");"),
        ),
        (
            "a lifetime",
            format!("fn f<'a>(x: &'a str) {{}} const A: &str = include_str!(\"{up}\");"),
        ),
    ] {
        let found = scan_includes(&src);
        assert_eq!(
            found.literals,
            vec![up.to_string()],
            "{name}: include not found in {src}"
        );
    }
    // The first `*/` closes only the inner comment; the include after the outer one is real.
    let nested = "/* /* */ include_str!(\"x\") */ include_str!(\"y\")";
    assert_eq!(
        scan_includes(nested).literals,
        vec!["y".to_string()],
        "{nested}"
    );
}

#[test]
fn the_release_proof_names_what_the_committed_dev_configuration_has_after_the_flip() {
    // `scripts/post-deploy/mesh-spine.sh` is run on the node and the API as the
    // release leaves them. Every name it assumes is read off the patched tree
    // here, so a script that asks for a service, a path, a header or a series
    // the deployment does not have fails before a person finds out at the
    // node. It also assumes no publisher: dev runs none.
    let release = Scratch::applying(&KEYED_SPINE_CHAIN);
    let script = release.read("scripts/post-deploy/mesh-spine.sh");
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    let top = |key: &str| -> String {
        tfvars
            .lines()
            .map(code)
            .find_map(|line| {
                let (name, value) = line.split_once(" = ")?;
                (name.trim() == key).then(|| value.trim().trim_matches('"').to_string())
            })
            .unwrap_or_else(|| panic!("dev's tfvars set no {key}"))
    };

    // `project`: the API service the script describes is the one the patched
    // dev manifest declares, at the bounds it expects.
    let api = release.read("infrastructure/gitops/envs/dev/api.yaml");
    assert!(
        api.contains("  name: qip-dev-api\n"),
        "premise: dev's API is qip-dev-api"
    );
    assert!(
        script.contains("describe \"qip-${ENVIRONMENT}-api\""),
        "the script names another service"
    );
    assert!(api.contains("      minInstanceCount: 1\n      maxInstanceCount: 1\n"));
    assert!(script.contains("autoscaling.knative.dev/minScale"));

    // `node`: the centre URL is the run.app URL the node module is given, the
    // lane path and its leaf are the ones qip-api serves, and the two
    // headers are the ones the centre reads.
    let cloudrun = release.read("infrastructure/terraform/modules/cloudrun/main.tf");
    assert!(
        cloudrun.contains(
            "uri = \"https://${local.name}-${var.project_number}.${var.region}.run.app\""
        ),
        "premise: the API's run.app URL is cloudrun's deterministic form"
    );
    let centre = format!(
        "https://qip-dev-api-{}.{}.run.app",
        top("project_number"),
        top("region")
    );
    assert!(centre.ends_with(".run.app"));
    let mesh = release.read("backend/crates/apps/qip-api/src/mesh.rs");
    assert!(
        mesh.contains("Leaf::Health")
            && mesh.contains("a lane is /v1/mesh/cells/<cell>/publish, poll or health")
    );
    assert!(script.contains("/v1/mesh/cells/${CELL}/health"));
    assert!(mesh.contains("pub const LANE_TOKEN_HEADER: &str = \"authorization\";"));
    // The step that must answer 200 presents both: the ID token in the header
    // Cloud Run checks and the mesh token in the one qip-api reads.
    let first = script
        .find("[ \"$status\" = \"200\" ] || fail \"1:")
        .expect("the script's first step expects 200");
    let request = &script[first.saturating_sub(320)..first];
    assert!(
        request.contains("-H \"x-serverless-authorization: Bearer ${id_token}\"")
            && request.contains("-H \"Authorization: Bearer ${mesh_token}\""),
        "the 200 step does not present both tokens in the headers the centre reads: {request}"
    );
    let transport = release.read("backend/crates/libs/qip-transport/src/mesh.rs");
    assert!(
        transport
            .contains("pub const SERVERLESS_AUTHORIZATION: &str = \"x-serverless-authorization\";")
    );
    // The node's token file and the pinned roots are where the script looks.
    let node =
        release.read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    assert!(node.contains("readonly RUN_DIR=/run/qip/secrets"));
    assert!(node.contains("\"$RUN_DIR/mesh-token\""));
    assert!(script.contains("${MESH_TOKEN_FILE:-/run/qip/secrets/mesh-token}"));
    let roots = top("google_tls_roots_file");
    let roots_file = roots.rsplit('/').next().unwrap();
    assert!(
        script.contains(&format!("${{GOOGLE_ROOTS:-/etc/qip/trust/{roots_file}}}")),
        "the script's default pinned roots are not the file dev's nodes are given ({roots_file})"
    );
    // The cell the script is given is a node the dev tfvars declare.
    assert!(
        !declared_nodes(&tfvars).is_empty(),
        "premise: dev declares a node"
    );

    // `watch`: every series it reads is one the node records, with the
    // outcome literal it records it under, and it fails only on the uplink.
    let telemetry = release.read("backend/crates/apps/qip-edge-node/src/telemetry.rs");
    for (name, outcome) in [
        ("EDGE_MESH_DELTAS", "delivered"),
        ("EDGE_MESH_GRANTS", "verified"),
        ("EDGE_MESH_POLICY_FRAMES", "verified"),
    ] {
        assert!(
            telemetry.contains(&format!("names::{name},\n                \"{outcome}\"")),
            "{name} {outcome}"
        );
    }
    assert!(telemetry.contains("\"closed\""));
    for series in [
        "qip_edge_mesh_deltas_total",
        "qip_edge_mesh_grants_total",
        "qip_edge_mesh_policy_frames_total",
        "qip_edge_mesh_circuit",
    ] {
        assert!(script.contains(series), "the script does not read {series}");
    }
    // No publisher in dev, so nothing the script fails on may need one.
    assert!(
        !api.contains("QIP_ARBITRAGE_POLICY_PATH"),
        "premise: dev's API declares no policy publisher"
    );
    let failing: Vec<&str> = script
        .lines()
        .filter(|line| line.contains("|| fail"))
        .collect();
    for line in failing {
        assert!(
            !line.contains("grants") && !line.contains("policy") && !line.contains("frames"),
            "the watch fails on the downlink, which dev has no publisher to exercise: {line}"
        );
    }
}

const SCOUT_VPC: &str = "docs/blueprint/lanes/wave1204-B134-R12-SEC-9064-scout-vpc-protected.patch";

/// R12-SEC-9064 (decision 33.391): the root wiring of the scout VPC is a
/// protected patch, because it adds a variable to the root `variables.tf`.
/// Applied, the root declares `scout_vpc_enabled` defaulting to false (so no
/// environment gains a network by the patch alone) and hands it to the network
/// module; the tree already hands the module's `scout_vpc_id` to trust-zones.
///
/// Mutations, each failing here: the patch's variable defaulting to true; the
/// patch dropping the `scout_vpc_enabled = var.scout_vpc_enabled` line.
#[test]
fn the_scout_vpc_patch_declares_one_default_off_variable_and_wires_it_to_the_network_module() {
    let release = Scratch::applying(&[SCOUT_VPC]);
    let variables = release.read("infrastructure/terraform/variables.tf");
    let declared = variables
        .split("variable \"scout_vpc_enabled\"")
        .nth(1)
        .expect("the patched root declares scout_vpc_enabled");
    assert_eq!(
        variables.matches("variable \"scout_vpc_enabled\"").count(),
        1,
        "the variable is declared once"
    );
    assert!(
        declared.contains("default     = false") && declared.contains("nullable    = false"),
        "the patched variable is not default-off and non-null"
    );
    let main = release.read("infrastructure/terraform/main.tf");
    assert!(
        main.lines()
            .any(|line| line.trim() == "scout_vpc_enabled = var.scout_vpc_enabled"),
        "the patched root does not hand the flag to the network module"
    );
    assert!(
        main.contains("scout_network_id = module.network.scout_vpc_id"),
        "the root does not hand the scout network to trust-zones"
    );
    // The patch alone turns nothing on: no committed environment sets it.
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = qip_acceptance::read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            !tfvars
                .lines()
                .any(|line| line.trim_start().starts_with("scout_vpc_enabled")),
            "{environment} sets scout_vpc_enabled before the owner decided to"
        );
    }
}

// Lane B133, round 2: the patches the registry, the ledger's metrics listener
// and the fabric's managed-log database ship as. Each is applied in the order
// the release step applies it, on a scratch copy, and what it claims to leave
// is read back.

const B133_REGISTRY_CALLER: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-DATA-8014-manifest-registry-caller-apps.patch";
const B133_REGISTRY_ENV: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-DATA-8014-registry-env-protected.patch";
const B133_LEDGER_LISTENER: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch";
const B133_FABRIC_LOG: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-9146-fabric-log-database-protected.patch";
const B80_ENABLE_SPANNER: &str =
    "docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-enable-spanner-protected.patch";

/// The registry's caller patch, then its environment patch, leave the deep
/// brain a registry it reads, a catalogue that hands it the database and a
/// data module that creates the table, with the wiring entries that excused
/// the unset variables gone.
///
/// Mutation: drop the catalogue hunk from the environment patch — the
/// catalogue assertion fails; restore the wiring entries — the last fails.
#[test]
fn the_registry_caller_and_environment_patches_apply_in_order_and_leave_the_registry_wired() {
    let release = Scratch::applying(&[B133_REGISTRY_CALLER, B133_REGISTRY_ENV]);
    let main = release.read("backend/crates/apps/qip-deepbrain/src/main.rs");
    assert!(main.contains("qip_deepbrain::manifest_registry::from_lookup"));
    let engine = release.read("backend/crates/apps/qip-deepbrain/src/evolution.rs");
    assert!(engine.contains("fn keep_manifest("));
    let catalogue = release.read("infrastructure/terraform/catalogue.tf");
    for variable in [
        "QIP_MANIFEST_SPANNER_PROJECT",
        "QIP_MANIFEST_SPANNER_INSTANCE",
        "QIP_MANIFEST_SPANNER_DATABASE",
    ] {
        assert!(
            catalogue.contains(variable),
            "the catalogue does not set {variable}"
        );
    }
    let data = release.read("infrastructure/terraform/modules/data/main.tf");
    assert!(data.contains("CREATE TABLE source_manifest_kv (k STRING(MAX) NOT NULL"));
    let wiring = release.read("backend/crates/tests/qip-acceptance/tests/manifest_wiring.rs");
    assert!(
        !wiring.contains("\"QIP_MANIFEST_SPANNER_"),
        "the allowlist entries for a variable the catalogue now sets are obsolete"
    );
}

/// The ledger's listener patch leaves the config refusing a non-loopback
/// metrics address and a listener module serving `/metrics` only.
///
/// Mutation: delete the loopback refusal hunk — the first assertion fails.
#[test]
fn the_ledger_metrics_listener_patch_applies_and_leaves_a_loopback_only_metrics_route() {
    let release = Scratch::applying(&[B133_LEDGER_LISTENER]);
    let config = release.read("backend/crates/apps/qip-ledgerd/src/config.rs");
    assert!(config.contains("QIP_LEDGER_METRICS_LISTEN") && config.contains("is_loopback()"));
    let listener = release.read("backend/crates/apps/qip-ledgerd/src/metrics_listener.rs");
    assert!(listener.contains("\"/metrics\""));
}

/// Decision 33.448's leftover: the ledger is told no book name, so the root
/// `ledgerd` object stops declaring `account_id`. The patch (variables.tf is
/// protected) applies after the ledger's own protected patches, and an object
/// carrying the attribute would make every caller state a value nothing reads.
///
/// Mutation: restore the `account_id` line in the patch's hunk — the first
/// assertion fails; drop the 5018 patch from the sequence's tail — the second
/// fails, because the tail hunk would be absent.
#[test]
fn the_ledgerd_account_id_patch_applies_after_the_ledger_patches_and_removes_only_that_attribute() {
    let release = Scratch::applying(&[
        B80_ENABLE_SPANNER,
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5011-ledgerd-account-id-protected.patch",
    ]);
    let variables = release.read("infrastructure/terraform/variables.tf");
    let start = variables
        .find("variable \"ledgerd\" {")
        .expect("the ledgerd variable");
    let block = &variables[start..start + variables[start..].find("\n}\n").unwrap()];
    assert!(
        !block
            .lines()
            .any(|line| line.trim_start().starts_with("account_id ")),
        "the root ledgerd object still declares account_id"
    );
    assert!(
        block.contains("internal_address") && block.contains("fabric_consumer_group"),
        "the patch removed more than the one attribute"
    );
    assert!(
        variables.contains("variable \"desk_operations_stream\""),
        "the earlier ledger patch's hunk did not survive composition"
    );
}

/// Decision 33.472 (5014): once the node-enable patch and the broker patches
/// have applied, the execution node is told the broker's Reflex URL, because
/// the root's `fabric_url` is non-null exactly when nodes are enabled and the
/// broker declares `reflex_access`, and the node's start-up template writes
/// `QIP_FABRIC_URL` whenever that URL is non-empty. So the producer the ledger
/// post-deploy check needs exists after those patches and before any other.
/// No template patch is needed: the line is already there and is gated on the
/// URL alone.
///
/// Mutation: drop the Reflex patch from the sequence and the reflex assertion
/// fails; change the template's guard to `fabric_url == ""` and the template
/// assertion fails.
#[test]
fn the_node_is_told_the_brokers_url_once_the_node_and_broker_patches_have_applied() {
    let release = Scratch::applying(&[NODE_ENABLE, FABRIC_BROKER, FABRIC_TOKEN, BROKER_REFLEX]);
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(
        dev.lines()
            .any(|l| l.trim_start().starts_with("execution_nodes_enabled") && l.contains("true")),
        "after the node-enable patch dev does not enable nodes"
    );
    assert!(
        dev.contains("reflex_access"),
        "after the broker patches the broker declares no Reflex interface, so the root's fabric_url stays null"
    );
    let root = release.read("infrastructure/terraform/fabric.tf");
    assert!(
        root.contains(
            "fabric_url = local.fabric_reflex == null || !var.execution_nodes_enabled ? null"
        ),
        "the root no longer derives the node's URL from the Reflex interface and the node switch"
    );
    let template =
        release.read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    let guard = template
        .find("%{ if fabric_url != \"\" ~}")
        .expect("the template guards the fabric lines on the URL");
    assert!(
        template[guard..].contains("QIP_FABRIC_URL=${fabric_url}"),
        "the template does not write QIP_FABRIC_URL under that guard"
    );
}

/// R12-LEDGER-5018 (decision 33.473): the ledger's second-stream consumer
/// applies after the six ledger apps patches, in the register order, and
/// leaves a config that reads the operations stream as a pair, a worker set
/// opened as the P2 class, and the chain test that follows a funding from the
/// shipper to the ledger's books.
///
/// Mutation: drop B27 from the sequence and the patch no longer applies (its
/// hunks are written on the tree B27 leaves); remove the test file from the
/// patch and the last assertion fails.
#[test]
fn the_operations_stream_consumer_patch_applies_after_the_ledger_patches_in_register_order() {
    let release = Scratch::applying(&[
        "docs/blueprint/lanes/wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch",
        "docs/blueprint/lanes/wave1204-B27-R12-LEDGER-8141-export-job.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-cli-lineage.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-ledger-export.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-fill-events-route.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-operations-stream-consumer.patch",
    ]);
    let config = release.read("backend/crates/apps/qip-ledgerd/src/config.rs");
    assert!(config.contains("QIP_LEDGER_FABRIC_OPERATIONS_STREAM"));
    assert!(config.contains("QIP_LEDGER_FABRIC_OPERATIONS_PARTITIONS"));
    let consumer = release.read("backend/crates/apps/qip-ledgerd/src/consumer.rs");
    assert!(consumer.contains("OPERATIONS_BINDINGS") && consumer.contains("fn with_class"));
    let lib = release.read("backend/crates/apps/qip-ledgerd/src/lib.rs");
    assert!(
        lib.contains(".with_class(qip_events::event_fabric::policy::QosClass::P2MarketJournal)")
    );
    assert!(
        release
            .read("backend/crates/tests/qip-acceptance/tests/vertical_slice_operations_stream.rs")
            .contains("fn the_desks_funding_rides_the_operations_stream_and_the_ledger_books_it_from_there"),
        "the patch lost the chain test that follows a funding to the ledger's books"
    );
}

/// R12-LEDGER-5014, decisions 33.191, 33.203 and 33.487: after the node-enable
/// patch, the node patch gives dev's node the committed paper plan and
/// `marketable` pricing, the plan file it names is the committed one, and that
/// plan loads through the node's own parser as one strategy on one subject.
/// Without them the node deploys no strategy, places nothing, and the lineage
/// check has nothing to read (reader r105).
///
/// Mutation: set `default_pricing` back to "" in the patch and the pricing
/// assertion fails; point `strategy_plan_source` at a file that does not exist
/// and the source assertion fails; give the plan a second strategy and the
/// loads-as-one assertion fails.
#[test]
fn the_node_plan_patch_gives_the_dev_node_the_committed_plan_and_marketable_pricing() {
    let release = Scratch::applying(&[
        NODE_ENABLE,
        EXEC_5075,
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch",
    ]);
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    let value = |name: &str| -> String {
        dev.lines()
            .find_map(|line| {
                let line = line.trim_start();
                let rest = line.strip_prefix(name)?;
                let rest = rest.trim_start().strip_prefix('=')?;
                Some(rest.trim().trim_matches('"').to_string())
            })
            .unwrap_or_else(|| panic!("dev's tfvars sets no {name}"))
    };
    assert_eq!(value("default_pricing"), "marketable");
    let path = value("strategy_plan_path");
    assert!(
        path.starts_with('/') && path.ends_with(".json"),
        "the node reads its plan from {path}"
    );
    let source = value("strategy_plan_source");
    let bytes = release.read(&source);
    let plan = qip_edge_node::strategies::StrategyPlan::from_bytes(bytes.as_bytes())
        .unwrap_or_else(|error| panic!("the committed plan does not load: {error:?}"));
    assert_eq!(
        plan.strategies.len(),
        1,
        "the paper plan is one strategy (decision 33.191)"
    );
    let variables = release.read("infrastructure/terraform/variables.tf");
    assert!(
        variables.contains("strategy_plan_source = optional(string, \"\")"),
        "the root accepts no source attribute for the plan"
    );
}

/// R12-LEDGER-5018, decision 33.490: the broker's token map names each desk
/// shipper under the identity that shipper presents (`reflex:<chain>`), as an
/// owner-fills placeholder the broker module refuses until a real hash
/// replaces it. A hash filed under another name would admit a token under an
/// identity with no grant, or the wrong one with a grant.
///
/// Mutation: rename `reflex:desk` in the patch and the first assertion fails;
/// replace a placeholder with 64 hex characters and the placeholder assertion
/// fails.
#[test]
fn the_shipper_token_hashes_are_filed_under_the_identities_the_shippers_present() {
    let release = Scratch::applying(&[
        NODE_ENABLE,
        EXEC_5075,
        FABRIC_BROKER,
        FABRIC_TOKEN,
        BROKER_REFLEX,
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-shipper-token-hashes-protected.patch",
    ]);
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    for chain in [
        qip_fastbrain::ship::PRODUCER_ID,
        qip_deepbrain::node::DESK_CHAIN,
    ] {
        let key = format!("\"reflex:{chain}\"");
        let line = dev
            .lines()
            .find(|line| line.trim_start().starts_with(&key))
            .unwrap_or_else(|| panic!("dev's token map has no entry for {key}"));
        let value = line.split('=').nth(1).unwrap().trim().trim_matches('"');
        assert!(
            value.starts_with("OWNER-FILLS-sha256-of-the-"),
            "{key} carries {value}, which is neither the placeholder nor a reviewed hash"
        );
    }
}

/// R12-SEC-8100, decision 33.268: the broker's apps patch reads the committed
/// SAN-to-account table, starts only with it on a deployed mutual-TLS listener,
/// and hands it to the service, so a bearer alone never authorises there.
///
/// Mutation: drop the `with_peer_accounts` hunk and the last assertion fails;
/// drop the config hunk and the first fails.
#[test]
fn the_fabricd_peer_accounts_patch_applies_and_wires_the_table_into_the_service() {
    let release = Scratch::applying(&[
        "docs/blueprint/lanes/wave1204-B135-R12-SEC-8100-fabricd-peer-accounts.patch",
    ]);
    let config = release.read("backend/crates/apps/qip-fabricd/src/config.rs");
    assert!(config.contains("QIP_EVENT_FABRIC_PEER_ACCOUNTS_PATH"));
    assert!(config.contains("without the committed SAN-to-account table"));
    let lib = release.read("backend/crates/apps/qip-fabricd/src/lib.rs");
    assert!(lib.contains("PeerAccounts::parse(&text)"));
    assert!(lib.contains("service.with_peer_accounts(accounts)"));
    assert!(
        release
            .read("backend/crates/apps/qip-fabricd/tests/peer_accounts.rs")
            .contains("fn a_broker_told_to_read_a_table_it_cannot_read_or_parse_does_not_start"),
        "the patch lost the test that an unreadable table stops the start"
    );
    // The broker is told to read the table in the same change that ships the
    // image that reads it, and not before: the template's own setting arrives
    // with the reader.
    let template =
        release.read("infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl");
    assert!(
        template.contains("QIP_EVENT_FABRIC_PEER_ACCOUNTS_PATH=/etc/qip/fabricd-peer-accounts")
    );
}

/// The node and broker patch chain applies whole, in the release step's
/// order, on the tree as it is now. A tree edit that moves a line one of these
/// patches anchors on (as a plan-content line once did beside the quote-limits
/// patch's context in `main.tf`, which staled B82 and failed 22 chain tests at
/// once) fails here by naming the patch, before any chain test downstream
/// reports a symptom.
///
/// Mutation: insert a line between `strategy_plan_path = each.value...` and the
/// blank line after it in `main.tf` and this names the 5075 patch.
#[test]
fn the_whole_node_and_broker_patch_chain_applies_in_order_on_the_current_tree() {
    let chain = [
        NODE_ENABLE,
        EXEC_5075,
        FABRIC_BROKER,
        FABRIC_TOKEN,
        BROKER_REFLEX,
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-shipper-token-hashes-protected.patch",
    ];
    let release = Scratch::applying(&chain);
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    for needle in [
        "venue_quote_limits",
        "reflex_access",
        "\"reflex:desk-deep\"",
        "default_pricing      = \"marketable\"",
    ] {
        assert!(dev.contains(needle), "the chained tfvars lost {needle}");
    }
}

/// R12-LEDGER-5018, decision 33.467: the commerce-receipt check ships as a patch
/// that applies after the sandbox drill's (B80), because both grow the accepted
/// tooling list and add one import line to the same harness file; in the tree
/// the drill patch's own context would stop applying.
///
/// Decision 33.515 added the fetcher that makes the two reads under a workload
/// certificate, the plan's warehouse as the account, and specs for the body
/// shapes that would let a receipt pass unmeasured; they ride in this patch so
/// the tooling list grows once. The specs are run, in the applied tree, against
/// the committed commerce plan: a spec that passed only on a file the lane
/// carried would pass nothing.
///
/// Mutation: drop the fetcher's spec import and the harness assertion fails;
/// drop either fetcher file from the tooling list and the list assertion fails;
/// change the fetcher to read `account=` without the `inventory:` prefix and
/// the node run fails.
#[test]
fn the_receipt_check_patch_applies_after_the_sandbox_drill_patch_and_registers_its_files() {
    let release = Scratch::applying(&[
        "docs/blueprint/lanes/wave1204-B80-R12-SEC-10157-drill-held-crate.patch",
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-receipt-check.patch",
    ]);
    let rules = release.read("backend/crates/tests/qip-acceptance/tests/blueprint_rules.rs");
    for file in [
        "scripts/game-day/ledger-receipt-check.mjs",
        "scripts/game-day/ledger-receipt-check.spec.mjs",
        "scripts/game-day/ledger-receipt-fetch.mjs",
        "scripts/game-day/ledger-receipt-fetch.spec.mjs",
        "scripts/game-day/agent-sandbox-drill.mjs",
    ] {
        assert!(rules.contains(file), "the tooling list lost {file}");
    }
    let harness = release.read("scripts/game-day/harness.test.mjs");
    assert!(harness.contains("import \"./ledger-receipt-check.spec.mjs\";"));
    assert!(harness.contains("import \"./ledger-receipt-fetch.spec.mjs\";"));
    assert!(harness.contains("agent-sandbox-drill.spec.mjs"));

    // The specs, run on the applied files against the committed plan.
    fill_from_tree(&release.dir, &["data/breadth", "scripts/game-day"]);
    let run = Command::new("node")
        .args([
            "--test",
            "--test-reporter=tap",
            "scripts/game-day/ledger-receipt-check.spec.mjs",
            "scripts/game-day/ledger-receipt-fetch.spec.mjs",
        ])
        .current_dir(&release.dir)
        .env_remove("NODE_TEST_CONTEXT")
        .env_remove("NODE_OPTIONS")
        .output()
        .expect("node runs");
    let out = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success() && out.contains("# fail 0"),
        "the receipt specs fail on the applied files:\n{out}\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let passed: usize = out
        .lines()
        .find_map(|line| line.strip_prefix("# pass "))
        .and_then(|count| count.trim().parse().ok())
        .expect("a pass count");
    assert!(
        passed >= 15,
        "premise: both spec files ran ({passed} passed); a run that found none passes vacuously"
    );
}

/// The fabric log patch, on the tree the broker patches leave (the node
/// patches, the broker block, its token and Reflex access, the quorum, and
/// B80's `enable_spanner`) and composed with the registry's environment patch,
/// which edits the same module, replaces the owner placeholder with the
/// database the data module creates.
///
/// Mutation: restore the placeholder in the patch — the first assertion fails.
#[test]
fn the_fabric_log_patch_applies_after_the_quorum_and_names_a_database_the_data_module_creates() {
    let release = Scratch::applying(&[
        NODE_ENABLE,
        EXEC_5075,
        FABRIC_BROKER,
        FABRIC_TOKEN,
        BROKER_REFLEX,
        "docs/blueprint/lanes/wave1204-B28-R12-FABRIC-8076-quorum-protected.patch",
        B80_ENABLE_SPANNER,
        B133_FABRIC_LOG,
    ]);
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(!dev.contains("OWNER-FILLS-projects/algorik-qip-dev/instances"));
    assert!(dev.contains("databases/fabric_log\""));
    let data = release.read("infrastructure/terraform/modules/data/main.tf");
    assert!(data.contains("resource \"google_spanner_database\" \"fabric_log\""));
}

const B133_SPANNER_EGRESS: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-9146-spanner-egress-protected.patch";

/// The egress patch adds the Spanner route, its cluster and the allowlist entry
/// together, and composes with the registry patches.
///
/// Mutation: drop the variables.tf hunk from the patch - the allowlist
/// assertion fails.
#[test]
fn the_spanner_egress_patch_applies_and_leaves_the_route_the_cluster_and_the_allowlist_together() {
    let release =
        Scratch::applying(&[B133_SPANNER_EGRESS, B133_REGISTRY_CALLER, B133_REGISTRY_ENV]);
    let envoy = release.read("infrastructure/egress/envoy.yaml");
    assert!(envoy.contains("host_rewrite_literal: spanner.googleapis.com"));
    assert!(envoy.contains("- name: spanner_googleapis_com"));
    let variables = release.read("infrastructure/terraform/variables.tf");
    assert!(variables.contains("\"spanner.googleapis.com\","));
}

const B133_DEEPBRAIN_MANIFEST: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-DATA-8014-deepbrain-manifest-protected.patch";
const B133_WAREHOUSE_MANIFEST: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-DATA-8127-warehouse-manifest-protected.patch";
const B80_ENABLE_CLOUD_STORAGE: &str =
    "docs/blueprint/lanes/wave1204-B80-R12-SEC-9134-enable-cloud-storage-protected.patch";

/// A rendered RunService manifest's environment value, as `manifest_env` reads
/// it, with the quoting stripped.
fn env_value(manifest: &str, name: &str) -> Option<String> {
    manifest_env(manifest, name)
        .map(|value| value.trim_matches(|c| c == '\'' || c == '"').to_string())
}

/// R12-DATA-8014 and R12-DATA-8127 (reader round 87): the two manifest patches
/// leave dev's deep brain carrying the variables the catalogue renders once
/// B80 has turned Spanner and Cloud Storage on, with the catalogue's values, and
/// the egress patch leaves every manifest that mounts the bootstrap naming the
/// bootstrap's new file, one hash in all eight.
///
/// The failure the second half prevents: the Spanner route changed
/// `envoy.yaml`, whose content hash is the mounted file's name, and the
/// manifests kept the old name, so Envoy died on `Invalid path` in every
/// workload with a proxy (infra.yml run 114 was this).
///
/// Mutations: drop one entry from either manifest patch (the variable
/// assertion names it); drop one manifest's hunk from the egress patch (the
/// hash assertion fails on that file).
#[test]
fn the_deep_brain_manifest_patches_and_the_egress_hash_apply_in_order_and_leave_the_manifests_true()
{
    let release = Scratch::applying(&[
        B80_ENABLE_SPANNER,
        B80_ENABLE_CLOUD_STORAGE,
        B133_REGISTRY_CALLER,
        B133_REGISTRY_ENV,
        B133_SPANNER_EGRESS,
        B133_DEEPBRAIN_MANIFEST,
        B133_WAREHOUSE_MANIFEST,
    ]);
    let manifest = release.read("infrastructure/gitops/envs/dev/deepbrain.yaml");
    for (name, value) in [
        ("QIP_MANIFEST_SPANNER_PROJECT", "algorik-qip-dev"),
        ("QIP_MANIFEST_SPANNER_INSTANCE", "qip-dev-global"),
        ("QIP_MANIFEST_SPANNER_DATABASE", "positions"),
        ("QIP_BIGQUERY_PROJECT", "algorik-qip-dev"),
        ("QIP_BIGQUERY_DATASET", "qip_dev_research"),
        ("QIP_BIGQUERY_STAGING_BUCKET", "qip-dev-segments-us-east4"),
        ("QIP_BIGQUERY_LOCATION", "us-east4"),
        ("QIP_GCP_ENDPOINT", "http://127.0.0.1:9101"),
        ("QIP_GCP_METADATA_SERVER", "1"),
    ] {
        assert_eq!(
            env_value(&manifest, name).as_deref(),
            Some(value),
            "dev's deep brain does not carry {name}={value} after the patches"
        );
    }
    // The values are the catalogue's, not this test's own: the catalogue the
    // patches leave names each by the local it reads.
    let catalogue = release.read("infrastructure/terraform/catalogue.tf");
    for expression in [
        "QIP_MANIFEST_SPANNER_INSTANCE = local.manifest_registry.instance",
        "QIP_BIGQUERY_STAGING_BUCKET = local.deepbrain_warehouse.staging_bucket",
        "QIP_GCP_ENDPOINT              = local.gcp_endpoint",
    ] {
        assert!(
            catalogue
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .contains(&expression.split_whitespace().collect::<Vec<_>>().join(" ")),
            "the catalogue does not render `{expression}`"
        );
    }

    // One bootstrap hash, in every manifest that mounts it, and not the one the
    // tree holds now.
    let hash_of = |text: &str| -> String {
        let at = text
            .find("/etc/envoy/envoy-")
            .expect("the manifest mounts the bootstrap");
        text[at + "/etc/envoy/envoy-".len()..]
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect()
    };
    let before = hash_of(&qip_acceptance::read(
        "infrastructure/gitops/envs/dev/api.yaml",
    ));
    let mut seen = std::collections::BTreeSet::new();
    for environment in ["dev", "test", "stage", "prod"] {
        for workload in ["api", "deepbrain"] {
            let text = release.read(&format!(
                "infrastructure/gitops/envs/{environment}/{workload}.yaml"
            ));
            seen.insert(hash_of(&text));
        }
    }
    assert_eq!(
        seen.len(),
        1,
        "the eight manifests name more than one bootstrap file: {seen:?}"
    );
    assert!(
        !seen.contains(&before),
        "the manifests still name the bootstrap the Spanner route replaced ({before})"
    );
}

/// R12-OBS-9162 (decision 33.387): the producer of the ledger's commit series on
/// dev, followed from the execution node to the ledger's commit path on the tree
/// the release step leaves. The node's passes drain P1 batches to the outcomes
/// stream through its outbox; the ledger consumes that stream by the name the
/// stream catalogue gives its one `p1_outcomes` stream; every record the
/// consumer applies is a `LedgerStore::apply`, which records the commit.
///
/// What this does not say, and the post-deploy check does not either: that the
/// simulated node produced an outcome in a given window. An idle window leaves
/// the commit series absent, which `ledger-slo.sh` reports as unmeasured.
///
/// Mutations: rename `REFLEX_OUTCOMES_STREAM` in the library (the name
/// assertion fails); delete `telemetry.commit("success")` from the store (the
/// commit-path assertion fails); stop the template writing `QIP_FABRIC_URL`
/// (the node assertion fails).
#[test]
fn the_ledgers_commit_series_have_a_dev_producer_that_reaches_the_commit_path() {
    let release = Scratch::applying(&[
        NODE_ENABLE,
        EXEC_5075,
        FABRIC_BROKER,
        FABRIC_TOKEN,
        BROKER_REFLEX,
        "docs/blueprint/lanes/wave1204-B28-R12-FABRIC-8076-quorum-protected.patch",
        B80_ENABLE_SPANNER,
        LEDGERD_DEV,
    ]);
    // The node and the ledger are both declared in dev after the patches.
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    let set = |key: &str| {
        dev.lines().any(|line| {
            line.split('#').next().unwrap_or("").replace(' ', "") == format!("{key}=true")
        })
    };
    assert!(
        set("execution_nodes_enabled"),
        "dev does not enable its node"
    );
    assert!(
        dev.lines()
            .any(|line| line.starts_with("ledgerd") && line.contains('=')),
        "dev declares no ledger"
    );
    assert!(
        dev.lines()
            .any(|line| line.starts_with("event_fabric_broker") && line.contains('=')),
        "dev declares no broker for the node to produce to"
    );
    // The node runs passes on the simulated feed and names the broker.
    let template =
        release.read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    assert!(template.contains("QIP_VENUE_FEED=simulated"));
    assert!(template.contains("QIP_FABRIC_URL=${fabric_url}"));
    // It drains P1 to the stream the ledger reads, by one name.
    let bindings = release.read("backend/crates/libs/qip-events/src/event_fabric/bindings.rs");
    assert!(
        bindings.contains("pub const REFLEX_OUTCOMES_STREAM: &str = \"reflex-outcomes.local\";")
    );
    let drain = release.read("backend/crates/apps/qip-edge-node/src/event_fabric/drain.rs");
    assert!(drain.contains("pub const OUTCOMES_STREAM: &str = bindings::REFLEX_OUTCOMES_STREAM;"));
    let catalogue: serde_json::Value =
        serde_json::from_str(&release.read("infrastructure/event-fabric/streams.local.json"))
            .expect("the stream catalogue parses");
    let p1: Vec<&str> = catalogue["streams"]
        .as_array()
        .expect("streams")
        .iter()
        .filter(|stream| stream["qos_class"] == "p1_outcomes")
        .filter_map(|stream| stream["name"].as_str())
        .collect();
    assert_eq!(
        p1,
        ["reflex-outcomes.local"],
        "the ledger reads the catalogue's one p1_outcomes stream, which is not the stream the node produces to"
    );
    // The ledger's consumer applies each record and the store records the commit.
    let consumer = release.read("backend/crates/apps/qip-ledgerd/src/consumer.rs");
    assert!(
        consumer.contains(".apply("),
        "the consumer no longer applies a record to the store"
    );
    let store = release.read("backend/crates/apps/qip-ledgerd/src/store.rs");
    // One recording site for each way the store books a delivery (three on
    // the tree today); a store that lost one books some deliveries without a
    // commit series.
    assert!(
        store
            .split("#[cfg(test)]")
            .next()
            .unwrap_or_default()
            .matches("self.telemetry.commit(\"success\");")
            .count()
            >= 3,
        "the store no longer records a successful commit at each of its commit sites"
    );
}

/// Decision 33.415: B28's ledgerd deploy patch applies on the workflow-sequence
/// tree, after node-enable, EXEC-5075 and B80's ledgerd patch, with B23's broker
/// bake before it and B135's image ledger after it. The failure this prevents:
/// B28 checked on the committed tree, where it does not apply (the sequence
/// edits `deploy.yml` first), read as a defect in the patch.
///
/// Mutation: move B28 before the sequence's broker patch (the chain stops at it
/// with the patch named); drop `LEDGERD_DEV` from the chain (B28 names the
/// ledgerd block it edits and fails).
#[test]
fn the_ledgerd_deploy_patch_applies_between_the_broker_bake_and_the_image_ledger_on_the_workflow_sequence_tree()
 {
    let sequence = release_workflow_sequence();
    let bake = "docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-bake-protected.patch";
    let ledger = "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch";
    let b28 = "docs/blueprint/lanes/wave1204-B28-ledgerd-deploy-image-protected.patch";
    let at = |patch: &str| {
        sequence
            .iter()
            .position(|held| held == patch)
            .unwrap_or_else(|| panic!("the workflow sequence does not name {patch}"))
    };
    assert!(
        at(bake) < at(ledger),
        "premise: the sequence puts the broker bake before the image ledger"
    );
    assert!(
        !sequence.iter().any(|held| held == b28),
        "premise: B28's patch is not on the workflow sequence; it follows it"
    );
    let mut chain: Vec<&str> = sequence[..=at(bake)].iter().map(String::as_str).collect();
    chain.extend([NODE_ENABLE, EXEC_5075, LEDGERD_DEV, b28]);
    chain.extend(sequence[at(bake) + 1..].iter().map(String::as_str));
    let release = Scratch::applying(&chain);
    let deploy = release.read(".github/workflows/deploy.yml");
    assert!(
        deploy.contains("qip-ledgerd"),
        "B28's matrix entry is not in the deploy workflow after the chain"
    );
    assert!(
        release
            .read_optional(".github/workflows/image-broker.yml")
            .is_some()
            && release
                .read_optional(".github/workflows/image-ledger.yml")
                .is_some(),
        "the bake and the image ledger workflows are not both present after the chain"
    );
}

const B133_MONITORING_EGRESS: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-10057-monitoring-egress-protected.patch";
const B133_MIRROR_OBJECTIVES: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-9160-mirror-objectives-apps.patch";
const B133_STAGE_VERIFICATION: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-9156-stage-verification-release.patch";

/// The Monitoring route patch follows the Spanner one on the same bootstrap and
/// leaves one new content hash in all eight manifests that mount it, and not
/// the hash the Spanner patch alone leaves.
///
/// Mutation: drop one manifest's hunk from the patch (the eight disagree); drop
/// the cluster from the bootstrap hunk (the route assertion's pair fails).
#[test]
fn the_monitoring_egress_patch_follows_the_spanner_one_and_moves_every_manifest_to_the_new_hash() {
    let hash_of = |text: &str| -> String {
        let at = text
            .find("/etc/envoy/envoy-")
            .expect("the manifest mounts the bootstrap");
        text[at + "/etc/envoy/envoy-".len()..]
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect()
    };
    let spanner_only = Scratch::applying(&[B133_SPANNER_EGRESS]);
    let before = hash_of(&spanner_only.read("infrastructure/gitops/envs/dev/api.yaml"));
    let release = Scratch::applying(&[B133_SPANNER_EGRESS, B133_MONITORING_EGRESS]);
    let envoy = release.read("infrastructure/egress/envoy.yaml");
    assert!(envoy.contains("host_rewrite_literal: monitoring.googleapis.com"));
    assert!(envoy.contains("- name: monitoring_googleapis_com"));
    let mut seen = std::collections::BTreeSet::new();
    for environment in ["dev", "test", "stage", "prod"] {
        for workload in ["api", "deepbrain"] {
            seen.insert(hash_of(&release.read(&format!(
                "infrastructure/gitops/envs/{environment}/{workload}.yaml"
            ))));
        }
    }
    assert_eq!(
        seen.len(),
        1,
        "the eight manifests name more than one file: {seen:?}"
    );
    assert!(
        !seen.contains(&before),
        "the manifests still name the bootstrap the Spanner patch alone leaves ({before})"
    );
    let variables = release.read("infrastructure/terraform/variables.tf");
    assert!(variables.contains("\"monitoring.googleapis.com\","));
}

/// The mirror objectives' apps patch leaves the two checks in the one place the
/// mirror's lag is measured.
///
/// Mutation: drop either `self.check(..)` from the patch's telemetry hunk.
#[test]
fn the_mirror_objectives_patch_records_both_readings_where_the_lag_is_measured() {
    let release = Scratch::applying(&[B133_MIRROR_OBJECTIVES]);
    let telemetry = release.read("backend/crates/apps/qip-fabricd/src/telemetry.rs");
    for needle in [
        "names::FABRIC_MIRROR_LAG_CHECKS,\n            critical_paths::FABRIC_MIRROR_LAG_OBJECTIVE,",
        "names::FABRIC_UNDER_REPLICATION_CHECKS,\n            critical_paths::FABRIC_UNDER_REPLICATION_OBJECTIVE,",
    ] {
        assert!(telemetry.contains(needle), "{needle} is not recorded");
    }
}

/// The stage-verification patch lists the template in the dev overlay, gives
/// the `paper` Stage a verification naming it with the qip-api address, and
/// leaves that Stage's promotion with exactly the ceiling check and the gate
/// record: no bare standing step.
///
/// Mutation: drop the `steps` list from the patch (the bare steps remain and the
/// assertion fails); rename the template (the name assertion fails).
#[test]
fn the_stage_verification_patch_replaces_the_bare_standing_steps_with_the_template() {
    let release = Scratch::applying(&[B133_STAGE_VERIFICATION]);
    let overlay = release.read("infrastructure/gitops/kargo/overlays/dev/kustomization.yaml");
    assert!(overlay.contains("\n- release-verify.yaml\n"));
    assert!(overlay.contains("analysisTemplates:\n        - name: release-standing"));
    assert!(overlay.contains("- name: apiURL\n          value: https://qip-dev-api-"));
    assert!(
        overlay.contains("steps:\n          - task:\n              name: verify-paper-ceiling")
    );
    assert!(
        !overlay
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .any(|line| line.contains("verify-release-standing")),
        "the bare standing step is still named by the dev overlay"
    );
    let doc = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    assert!(
        doc.contains("Install the Argo Rollouts CRDs on the dev control plane")
            && doc.contains("wave1204-B133-R12-OBS-9156-stage-verification-release.patch"),
        "the release step does not name the CRD install the patch depends on"
    );
}

const B133_IDLE_LAG: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-9162-ledgerd-idle-lag-apps.patch";

/// The idle-lag patch leaves the empty poll recording a lag reading, and
/// `ledger-slo.sh` names the patch it depends on.
///
/// Mutation: drop the call from the patch (the first assertion fails); remove
/// the patch's name from the script's header (the second fails).
#[test]
fn the_idle_lag_patch_gives_an_empty_poll_a_lag_reading_and_the_script_names_it() {
    let release = Scratch::applying(&[B133_IDLE_LAG]);
    let consumer =
        normalised_source(&release.read("backend/crates/apps/qip-ledgerd/src/consumer.rs"));
    assert!(
        consumer.contains("Ok(None) => { self.failures = 0; self.report(None); self.telemetry.lag(&self.label, 0);"),
        "the empty-poll arm records no lag reading after the patch"
    );
    let script = qip_acceptance::read("scripts/post-deploy/ledger-slo.sh");
    assert!(script.contains("wave1204-B133-R12-OBS-9162-ledgerd-idle-lag-apps.patch"));
}

const B133_BROKER_BAKE_ENVOY: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-9146-broker-bake-envoy-protected.patch";

/// A broker whose managed log runs the egress proxy needs Envoy on its boot
/// image, so the bake must install it: when `startup.sh.tftpl` refuses to start
/// without `/usr/local/bin/envoy`, the bake workflow stages the attested
/// vendored Envoy as `payload/envoy` under the predicates `image.yml` holds it
/// to, the manifest lists it, the provenance names its digest, and
/// `provision.sh` installs it and runs it once. On the tree before this patch
/// the bake had no Envoy and a dev broker with the managed log could never
/// start (reader round r97).
///
/// Mutations on the patch text: drop the extraction step (the staging
/// assertion fails); drop `envoy` from the manifest line; drop the INTERP
/// predicate; drop the attestation check; drop the install line in
/// `provision.sh`; drop its `--version` run.
#[test]
fn the_broker_bake_installs_envoy_whenever_the_startup_script_requires_it() {
    let sequence = release_workflow_sequence();
    let bake = "docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-bake-protected.patch";
    let at = sequence
        .iter()
        .position(|held| held == bake)
        .expect("the workflow sequence names the broker bake");
    let mut chain: Vec<&str> = sequence[..=at].iter().map(String::as_str).collect();
    chain.push(B133_BROKER_BAKE_ENVOY);
    let release = Scratch::applying(&chain);

    // The requirement: the broker's script refuses a managed log without it.
    let startup = qip_acceptance::read(
        "infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl",
    );
    assert!(
        startup.contains("[ -x /usr/local/bin/envoy ]") && startup.contains("managed_log_database"),
        "premise: the broker's startup script requires /usr/local/bin/envoy for a managed log"
    );

    // Line continuations joined, so a wrapped command reads as one.
    let workflow =
        normalised_source(&release.read(".github/workflows/image-broker.yml")).replace(" \\ ", " ");
    for needle in [
        "crane export --platform linux/amd64 \"${PREFIX}/vendor/envoy@${ENVOY_DIGEST}\" - | tar -xO usr/local/bin/envoy > payload/envoy",
        "readelf -l payload/envoy | grep -q INTERP",
        "head -c 4 payload/envoy | grep -q \"ELF\"",
        "--artifact-url \"${envoy_image}\"",
        "echo \"envoy_digest=$envoy_digest\" >> \"$GITHUB_OUTPUT\"",
        "sha256sum qip-fabricd qip-fabricd.service envoy google-cloud-ops-agent.deb",
        "echo \"envoy=${ENVOY_DIGEST}\"",
    ] {
        assert!(
            workflow.contains(needle),
            "the bake workflow lacks `{needle}`"
        );
    }
    // The pin copies the guarded job exactly, so the same lines are in it.
    let pin = normalised_source(&release.read("scripts/agent-guard-pins/image-broker.yml.txt"));
    assert!(pin.contains("readelf -l payload/envoy | grep -q INTERP"));
    assert!(
        pin.contains("sha256sum qip-fabricd qip-fabricd.service envoy google-cloud-ops-agent.deb")
    );

    // The MANIFEST.sha256 generation line is the list the builder verifies.
    // The pinned workflow must list the same files in the same order, and
    // provision.sh must install each payload file the manifest names (the
    // Ops Agent .deb is installed with dpkg) in that order. Naming Envoy in
    // only one of the generation line and the provisioning list is refused.
    let manifest_files = |text: &str| -> Vec<String> {
        let redirect = text
            .find("> MANIFEST.sha256")
            .expect("the bake writes MANIFEST.sha256");
        let before = &text[..redirect];
        let start = before
            .rfind("sha256sum ")
            .expect("the manifest line runs sha256sum")
            + "sha256sum ".len();
        text[start..redirect]
            .split_whitespace()
            .take_while(|word| !word.starts_with('$'))
            .map(str::to_string)
            .collect()
    };
    let manifest = manifest_files(&release.read(".github/workflows/image-broker.yml"));
    assert_eq!(
        manifest,
        [
            "qip-fabricd",
            "qip-fabricd.service",
            "envoy",
            "google-cloud-ops-agent.deb"
        ],
        "the bake's MANIFEST.sha256 list must name Envoy beside the other payload files"
    );
    assert_eq!(
        manifest_files(&release.read("scripts/agent-guard-pins/image-broker.yml.txt")),
        manifest,
        "the pinned workflow's sha256 manifest list must match the bake's, in the same order"
    );

    let provision =
        normalised_source(&release.read("infrastructure/images/event-fabric-broker/provision.sh"))
            .replace(" \\ ", " ");
    assert!(
        provision.contains("install -D -m 0755 -o root -g root envoy /usr/local/bin/envoy"),
        "provision.sh does not install the staged Envoy to /usr/local/bin/envoy"
    );
    assert!(provision.contains("[ -x /usr/local/bin/envoy ] || fail"));
    assert!(
        provision.contains("/usr/local/bin/envoy --version >/dev/null || fail"),
        "provision.sh does not run the Envoy it installed"
    );
    // Where it installs: after the payload manifest was verified, so Envoy is
    // one of the files the manifest vouched for.
    let verified = provision
        .find("sha256sum -c MANIFEST.sha256")
        .expect("provision.sh verifies the manifest");
    let installed = provision
        .find("envoy /usr/local/bin/envoy")
        .expect("provision.sh installs Envoy");
    assert!(
        verified < installed,
        "Envoy is installed before the manifest is verified"
    );
    // Every payload file the manifest names is installed by provision.sh, in
    // the manifest's order. A manifest entry no provisioning line installs
    // would verify a file nothing puts on the image; Envoy named in only one
    // of the list and the provisioning sequence fails here.
    let mut cursor = 0;
    for file in &manifest {
        if file.ends_with(".deb") {
            continue; // installed with dpkg, not by an install -D line
        }
        let needle = format!("-o root -g root {file} ");
        let at = provision[cursor..]
            .find(&needle)
            .map(|index| cursor + index)
            .unwrap_or_else(|| {
                panic!("provision.sh does not install {file}, which the manifest names")
            });
        cursor = at + needle.len();
    }
}

/// A source file with comments removed and whitespace collapsed, so a
/// reformatted or one-line form reads the same.
fn normalised_source(source: &str) -> String {
    source
        .lines()
        .map(|line| line.find("//").map_or(line, |at| &line[..at]))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The metrics listener the ledger's patch adds answers `/metrics` and nothing
/// else: a path other than `/metrics` is refused before the one successful
/// response is built, a method other than GET and HEAD is refused first, there
/// is exactly one success path, and no other route is named. In the
/// configuration, a metrics address that is not loopback is refused with an
/// error, and so is one that shares the read API's port.
///
/// Mutations on the patch text: flip `!=` to `==` in the path test; change the
/// 404 to 200; add a `/health` branch; delete the `is_loopback` refusal;
/// change it to accept non-loopback; drop the shared-port refusal; add a second
/// `Response::new(200` path.
#[test]
fn the_ledger_metrics_listener_refuses_every_path_but_metrics_and_every_address_but_loopback() {
    let release = Scratch::applying(&[B133_LEDGER_LISTENER]);
    let listener =
        normalised_source(&release.read("backend/crates/apps/qip-ledgerd/src/metrics_listener.rs"));
    let handle = listener
        .split("fn handle(&self, request: &Request) -> Response {")
        .nth(1)
        .expect("premise: the handler exists");
    let method_refusal = handle
        .find(
            "if !matches!(request.method, Method::Get | Method::Head) { return Response::json(405,",
        )
        .expect("a method other than GET and HEAD is refused");
    let path_refusal = handle
        .find("if request.path != \"/metrics\" { return Response::json( 404,")
        .or_else(|| handle.find("if request.path != \"/metrics\" { return Response::json(404,"))
        .expect("a path other than /metrics answers 404");
    let success = handle
        .find("Response::new( 200,")
        .or_else(|| handle.find("Response::new(200,"))
        .expect("the one success response");
    assert!(
        method_refusal < path_refusal && path_refusal < success,
        "the refusals must come before the success response"
    );
    assert_eq!(
        handle.matches("Response::new(").count(),
        1,
        "exactly one success path"
    );
    for other in ["\"/health\"", "\"/api", "\"/ledger", "\"/balance"] {
        assert!(
            !handle.contains(other),
            "the listener names another route: {other}"
        );
    }

    let config = normalised_source(&release.read("backend/crates/apps/qip-ledgerd/src/config.rs"));
    assert!(
        config.contains("if !address.ip().is_loopback() { return Err(Error::invalid("),
        "a non-loopback metrics address is not refused with an error"
    );
    assert!(
        config.contains(
            "if address == listen_addr && address.port() != 0 { return Err(Error::invalid("
        ),
        "the metrics listener may share the read API's port"
    );
    // Unset is the default: no listener, no refusal.
    assert!(
        config.contains("None | Some(\"\") => None,"),
        "an unset metrics address is not simply off"
    );
}

/// R12-CICD-10088 (decision 33.409): the release step names every patch lane
/// B131 wrote, and the provenance acts stand in the order each needs. The
/// failure this prevents: a patch written, listed in the lane's record and
/// never named where the person releasing reads, so it is not applied, or the
/// flag patch applied before the notes exist (Terraform fails on a binding to
/// a note that is not there).
///
/// Mutation: remove the flag-patch line from wave1210-release-step.md; swap the
/// notes step and the flag patch; rename the 9101 patch's line. Each fails.
#[test]
fn the_release_step_names_every_patch_lane_b131_lists_and_the_provenance_acts_in_order() {
    let doc = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let lane: serde_json::Value = serde_json::from_str(&qip_acceptance::read(
        "docs/blueprint/lanes/wave1204-B131.json",
    ))
    .unwrap_or_else(|error| panic!("the lane record parses: {error}"));
    // Every patch the lane's rows list under release steps.
    let mut listed: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for row in lane["rows"].as_array().expect("rows") {
        for act in row["release_step_acts"].as_array().into_iter().flatten() {
            let text = act.as_str().unwrap_or_default();
            for word in text.split(|c: char| c.is_whitespace() || "();,".contains(c)) {
                if word.starts_with("wave1204-B131-") && word.ends_with(".patch") {
                    listed.insert(word.to_string());
                }
            }
        }
    }
    // And every patch file the lane left in the directory.
    let mut on_disk: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(qip_acceptance::repository_root().join("docs/blueprint/lanes"))
        .expect("lanes directory")
    {
        let name = entry
            .expect("entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        if name.starts_with("wave1204-B131-") && name.ends_with(".patch") {
            on_disk.insert(name);
        }
    }
    assert!(
        listed.len() >= 5,
        "premise: the lane's release steps name at least its five patches (the standing-URL \
         patch was retired when dev's address was committed, decision 33.204), got {listed:?}"
    );
    assert_eq!(
        listed, on_disk,
        "the lane record's release steps and the patch files in docs/blueprint/lanes differ"
    );
    for name in &listed {
        assert!(
            doc.contains(&format!("docs/blueprint/lanes/{name}")),
            "wave1210-release-step.md does not name {name}, so the release step would not apply it"
        );
    }
    let section: Vec<&str> = doc
        .lines()
        .skip_while(|line| !line.starts_with("## Lane B131: the CICD patches"))
        .collect();
    let at = |needle: &str| {
        section
            .iter()
            .position(|line| line.contains(needle))
            .unwrap_or_else(|| panic!("the B131 section lacks `{needle}`"))
    };
    let order = [
        at("A person creates the three Container Analysis notes"),
        at("wave1204-B131-R12-CICD-10088-provenance-notes-flag.patch"),
        at("`infra.yml` `up`"),
        at("run `deploy.yml` on dev"),
    ];
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "the provenance acts are not notes, flag patch, infra.yml up, deploy: {order:?}"
    );
}

/// R12-CICD-7116: the rename of the mesh link's secret-class names applies
/// after the three keyed-mesh patches and leaves no old name behind. The
/// failure this prevents: lane B131's patch is written against the edge
/// node's `mesh.rs` as `node-cloud-run-link` leaves it, so applied first it
/// stops on that file's context, and the node-cloud-run-link patch applied
/// after it stops on the renamed lines. Either way the release step halts
/// part-way through a set of files that must move together, because a
/// constructor renamed in `qip-edge` and not in the node does not compile.
///
/// Mutation: list the rename patch before the link patch; the scratch copy
/// refuses it. Rename one more call back to the old spelling in the patch;
/// the old-name assertion fails.
#[test]
fn the_sast_rename_patch_applies_after_the_node_link_patch_and_leaves_no_old_name() {
    const KEYED_MESH: &str = "docs/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-keyed-mesh.patch";
    const CUSTODY: &str =
        "docs/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-custody-halt-ack.patch";
    const NODE_LINK: &str =
        "docs/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-node-cloud-run-link.patch";
    const SAST_RENAME: &str =
        "docs/blueprint/lanes/wave1204-B131-R12-CICD-7116-sast-mesh-anchored.patch";
    let release = Scratch::applying(&[KEYED_MESH, CUSTODY, NODE_LINK, SAST_RENAME]);
    let old = ["connect_", "from_source_"].map(|head| format!("{head}trusted"));
    for file in [
        "backend/crates/apps/qip-edge-node/src/mesh.rs",
        "backend/crates/apps/qip-edge-node/src/replay.rs",
        "backend/crates/edge/qip-edge/src/mesh.rs",
    ] {
        let text = release.read(file);
        assert!(
            text.contains("_anchored"),
            "premise: {file} carries the renamed constructors"
        );
        for name in &old {
            assert!(!text.contains(name.as_str()), "{file} still names {name}");
        }
    }
    let node = release.read("backend/crates/apps/qip-edge-node/src/mesh.rs");
    assert!(
        node.contains("connect_secured_with"),
        "premise: the node-cloud-run-link patch is part of the chain the rename sits on"
    );
    // The reverse order is refused: the link patch no longer applies once the
    // lines it carries as context have been renamed.
    let link = repository_root().join(NODE_LINK).display().to_string();
    assert!(
        !git(&release.dir, &["apply", "--check", &link]),
        "the link patch applies on top of the rename, so the order is not forced"
    );
}

/// R12-CICD-10045 (decision 33.40): the pool's two release patches apply in
/// their order, and what they leave is the pool on in dev with private
/// egress still off. The failure this prevents: the flip applied to a tree
/// whose root has no egress switch, so the pool is on and the suite that
/// states the switch's default has nothing to read; or an egress patch that
/// also set the switch, which would turn off the workers' addresses before
/// the remotes they need exist.
///
/// Mutation: set `default     = true` on the switch in the patch; put the
/// switch in dev's tfvars in the flip patch; each fails.
#[test]
fn the_build_pool_patches_apply_in_order_and_leave_the_pool_on_with_private_egress_off() {
    const EGRESS: &str =
        "docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-private-egress-switch.patch";
    const FLIP: &str = "docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-flip.patch";
    let release = Scratch::applying(&[EGRESS, FLIP]);
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    let pool_lines: Vec<&str> = dev
        .lines()
        .filter(|line| code(line).starts_with("cloud_build_private_pool_enabled"))
        .collect();
    assert_eq!(
        pool_lines.iter().map(|l| code(l)).collect::<Vec<_>>(),
        ["cloud_build_private_pool_enabled = true"],
        "premise: dev states the pool once, on"
    );
    assert!(
        !dev.lines()
            .any(|line| code(line).starts_with("cloud_build_private_pool_private_egress")),
        "the flip put the private egress switch in dev's tfvars"
    );
    let root = release.read("infrastructure/terraform/build-pool.tf");
    let switch = root
        .split("variable \"cloud_build_private_pool_private_egress\" {")
        .nth(1)
        .expect("the egress patch declares the switch");
    let switch = &switch[..switch.find("\n}\n").expect("the block ends")];
    assert!(
        switch.contains("default     = false") && switch.contains("nullable    = false"),
        "the switch does not default to false: {switch}"
    );
    assert!(
        root.contains("no_external_ip = var.cloud_build_private_pool_private_egress"),
        "the root passes no_external_ip from the switch alone"
    );
}

/// Whether `line` names `reference` as a whole token: the character after it,
/// if any, is not one an identifier continues with. `var.kms_protection_level`
/// must not be found inside a longer name such as `var.kms_protection_levels`.
fn names_token(line: &str, reference: &str) -> bool {
    line.match_indices(reference).any(|(at, _)| {
        line[at + reference.len()..]
            .chars()
            .next()
            .is_none_or(|next| !(next.is_ascii_alphanumeric() || next == '_'))
    })
}

/// The KMS split (`l6-sec-10053`) removes the root's single
/// `kms_protection_level` and declares one variable per key class in its
/// place, so any root file still naming the removed variable after the patch
/// is a plan error at the release step. This has happened once:
/// `module "scc"` was added on 2026-12-11 with
/// `kms_protection_level = var.kms_protection_level`, after the patch was
/// written. The patch still applied cleanly and left the root failing
/// `terraform validate` with "Reference to undeclared input variable".
/// Applying is not validating, so every root `.tf` file is read here, whether
/// the patch touches it or not.
///
/// Mutation, restored byte for byte (2026-12-19): the patch as it stood before
/// `8e9f6f9dc`, which left `module "scc"` naming the removed variable, fails
/// this test.
#[test]
fn the_kms_split_leaves_no_root_reference_to_the_variable_it_removes() {
    let release = Scratch::applying(&[BUNDLE_DATE, KMS_SPLIT]);

    // Premise: the patched root no longer declares the variable, so a
    // remaining reference is an error rather than a style point.
    let variables = release.read("infrastructure/terraform/variables.tf");
    assert!(
        !variables
            .lines()
            .any(|line| code(line) == "variable \"kms_protection_level\" {"),
        "premise: the KMS split removes the root's kms_protection_level declaration"
    );

    let root = repository_root().join("infrastructure/terraform");
    let mut files: Vec<String> = std::fs::read_dir(&root)
        .expect("read the Terraform root")
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            name.ends_with(".tf").then_some(name)
        })
        .collect();
    files.sort();
    // Premise: the walk reads the root, not an empty or wrong directory.
    assert!(
        files.len() > 10 && files.iter().any(|file| file == "main.tf"),
        "premise: the walk finds the root's .tf files, main.tf among them; found {files:?}"
    );

    let stale: Vec<&String> = files
        .iter()
        .filter(|file| {
            release
                .read(&format!("infrastructure/terraform/{file}"))
                .lines()
                .any(|line| names_token(&code(line), "var.kms_protection_level"))
        })
        .collect();
    assert!(
        stale.is_empty(),
        "after the KMS split these root files still name var.kms_protection_level, which the \
         patch removes, so the release step leaves a root that fails to validate: {stale:?}"
    );
}

/// Mutation, restored byte for byte (2026-12-19): `names_token` reduced to
/// `line.contains(reference)` fails this test on `var.kms_protection_levels`.
#[test]
fn the_token_match_does_not_find_a_reference_inside_a_longer_name() {
    assert!(names_token(
        "kms_protection_level = var.kms_protection_level",
        "var.kms_protection_level"
    ));
    assert!(names_token(
        "x = [var.kms_protection_level]",
        "var.kms_protection_level"
    ));
    assert!(!names_token(
        "x = var.kms_protection_levels",
        "var.kms_protection_level"
    ));
    assert!(!names_token(
        "x = var.kms_protection_level_hsm",
        "var.kms_protection_level"
    ));
}

const SCOUT_VPC_TFVARS: &str =
    "docs/blueprint/lanes/wave1204-B134-R12-SEC-9064-scout-vpc-dev-tfvars-protected.patch";

/// R12-SEC-9064 (decision 33.391), round 3: dev is the one environment applied
/// and the tfvars patch is what turns its scout VPC on. After the root patch
/// and this one, dev's tfvars set `scout_vpc_enabled = true` exactly once, and
/// no other environment sets it; the committed tree sets it nowhere, so the
/// post-deploy check cannot run before the release step applies both. This
/// holds the patched dev tfvars, which is what the check is about, and not the
/// tree, in which the line is absent by design.
///
/// Mutations, each failing here: drop the line from the tfvars patch; make it
/// `= false`; apply it to the test environment's file instead of dev's.
#[test]
fn the_dev_tfvars_patch_turns_the_scout_vpc_on_in_dev_alone_and_after_the_root_patch() {
    let order =
        perimeter_predecessors("wave1204-B134-R12-SEC-9064-scout-vpc-dev-tfvars-protected.patch")
            .expect("the tfvars patch has its predecessor registered");
    assert_eq!(
        order,
        &[SCOUT_VPC],
        "the tfvars patch follows the root patch"
    );

    let release = Scratch::applying(&[SCOUT_VPC, SCOUT_VPC_TFVARS]);
    let patched_lines = |environment: &str| -> Vec<String> {
        release
            .read(&format!(
                "infrastructure/environments/{environment}/terraform.tfvars"
            ))
            .lines()
            .map(|line| line.trim().to_string())
            .filter(|line| line.starts_with("scout_vpc_enabled"))
            .collect()
    };
    assert_eq!(
        patched_lines("dev"),
        vec!["scout_vpc_enabled = true".to_string()],
        "the patched dev tfvars do not set scout_vpc_enabled = true exactly once"
    );
    for environment in ["test", "stage", "prod"] {
        assert!(
            patched_lines(environment).is_empty(),
            "{environment} sets scout_vpc_enabled; only dev is applied and only dev turns it on"
        );
    }
    let variables = release.read("infrastructure/terraform/variables.tf");
    assert!(
        variables.contains("variable \"scout_vpc_enabled\""),
        "premise: the root patch declares the variable the tfvars line sets"
    );
}

// --- decision 33.431: a patch that declares a module ships it ----------------

/// The module files a patch's added `mod name;` / `pub mod name;` lines name
/// that neither the same patch creates nor `exists` already finds, as
/// `declaring file -> missing path`.
///
/// Why this is a check at all: `wave1204-B27-R12-LEDGER-8141-export-job.patch`
/// added `pub mod export;` to qip-ledgerd's `lib.rs` and carried no `export.rs`,
/// and no `export.rs` was ever in the history. `git apply --check` passed, the
/// patch was registered, and the crate did not compile with it applied; nothing
/// in this suite read a patch's content for what it declares.
///
/// A module declaration is `mod name;` with a semicolon: an inline `mod name {`
/// needs no file. A declaration under `#[path = ...]` is not resolved by the
/// usual rule and is skipped. The file sits beside the declaring file for
/// `lib.rs`, `main.rs` and `mod.rs`, and for a crate root that is none of
/// those — a file directly under a crate's `tests/`, `examples/` or `benches/`,
/// or under `src/bin/` — and in a directory named for the declaring file
/// otherwise.
///
/// The crate-root arm is not a nicety. Until 2026-12-19 this function treated
/// `qip-acceptance/tests/deploy_provenance.rs` as an ordinary module and looked
/// for its `mod container_analysis_schema;` under
/// `tests/deploy_provenance/`, so it refused
/// `wave1204-B131-R12-CICD-10088-provenance-and-sbom.patch` although the module
/// sat where rustc finds it, `tests/container_analysis_schema/mod.rs` — the
/// `tests/common/mod.rs` pattern every integration-test crate uses. A guard
/// that refuses a correct patch teaches its readers to route around it.
fn missing_module_files(patch: &str, exists: &dyn Fn(&str) -> bool) -> Vec<(String, String)> {
    // Files the patch creates: a `--- /dev/null` followed by a `+++ b/<path>`.
    let mut created = std::collections::BTreeSet::new();
    let mut previous_was_null = false;
    for line in patch.lines() {
        if let Some(path) = line.strip_prefix("+++ b/") {
            if previous_was_null {
                created.insert(path.to_string());
            }
            previous_was_null = false;
        } else {
            previous_was_null = line == "--- /dev/null";
        }
    }
    let mut missing = Vec::new();
    let mut file: Option<String> = None;
    let mut path_attribute = false;
    for line in patch.lines() {
        if let Some(path) = line.strip_prefix("+++ b/") {
            file = Some(path.to_string());
            path_attribute = false;
            continue;
        }
        let Some(declaring) = file.as_deref().filter(|f| f.ends_with(".rs")) else {
            continue;
        };
        let Some(added) = line.strip_prefix('+') else {
            continue;
        };
        let code = added.trim();
        if code.starts_with("#[path") {
            path_attribute = true;
            continue;
        }
        let declaration = code
            .strip_prefix("pub(crate) ")
            .or_else(|| code.strip_prefix("pub(super) "))
            .or_else(|| code.strip_prefix("pub "))
            .unwrap_or(code);
        let Some(name) = declaration
            .strip_prefix("mod ")
            .and_then(|rest| rest.strip_suffix(';'))
            .filter(|name| {
                !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
            })
        else {
            path_attribute = false;
            continue;
        };
        if path_attribute {
            path_attribute = false;
            continue;
        }
        let declaring_path = Path::new(declaring);
        let directory = declaring_path.parent().unwrap_or_else(|| Path::new(""));
        let stem = declaring_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        // A target's own root: `<crate>/tests/x.rs` (and examples, benches)
        // with no `src` above it, so `src/tests/x.rs` stays a module, and
        // `<crate>/src/bin/x.rs`.
        let parent = directory.file_name().and_then(|s| s.to_str()).unwrap_or("");
        let under_src = directory
            .components()
            .any(|component| component.as_os_str() == "src");
        let crate_root = (matches!(parent, "tests" | "examples" | "benches") && !under_src)
            || directory.ends_with("src/bin");
        let base = if crate_root || matches!(stem, "lib" | "main" | "mod") {
            directory.to_path_buf()
        } else {
            directory.join(stem)
        };
        let flat = base.join(format!("{name}.rs")).display().to_string();
        let nested = base.join(name).join("mod.rs").display().to_string();
        let found = [&flat, &nested]
            .into_iter()
            .any(|candidate| created.contains(candidate) || exists(candidate));
        if !found {
            missing.push((declaring.to_string(), flat));
        }
    }
    missing
}

/// Mutation record: the check was first run on the tree with
/// `wave1204-B27-R12-LEDGER-8141-export-job.patch` as it was, and failed
/// naming it (`src/lib.rs -> .../qip-ledgerd/src/export.rs`); it passes once
/// that patch ships `export.rs`.
#[test]
fn every_module_a_patch_declares_is_shipped_by_it_or_already_in_the_tree() {
    let root = repository_root();
    let lanes = root.join("docs/blueprint/lanes");
    let mut checked = 0;
    let mut failures = Vec::new();
    let mut entries: Vec<_> = std::fs::read_dir(&lanes)
        .expect("the lanes directory")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "patch")
        })
        .collect();
    entries.sort();
    for path in entries {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        if text.contains("+++ b/") {
            checked += 1;
        }
        for (declaring, wanted) in
            missing_module_files(&text, &|candidate| root.join(candidate).is_file())
        {
            failures.push(format!(
                "{}: {declaring} declares a module whose file {wanted} is neither created by the patch nor in the tree",
                path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
            ));
        }
    }
    assert!(
        checked >= 20,
        "premise: the check read the patches, read {checked}"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The check itself, on text, so a regression in it cannot hide behind a tree
/// that happens to have no bad patch. Mutation: make the function return
/// nothing and the first assertion fails; ignore `created` and the second does.
#[test]
fn the_module_check_refuses_a_declared_module_with_no_file_and_admits_one_with_a_file() {
    let declaring = "diff --git a/crate/src/lib.rs b/crate/src/lib.rs\n--- a/crate/src/lib.rs\n+++ b/crate/src/lib.rs\n@@ -1,0 +1,1 @@\n+pub mod export;\n";
    let none = |_: &str| false;
    assert_eq!(
        missing_module_files(declaring, &none),
        vec![(
            "crate/src/lib.rs".to_string(),
            "crate/src/export.rs".to_string()
        )],
        "a declared module with no file was not found missing"
    );
    let shipping = format!(
        "{declaring}diff --git a/crate/src/export.rs b/crate/src/export.rs\nnew file mode 100644\n--- /dev/null\n+++ b/crate/src/export.rs\n@@ -0,0 +1,1 @@\n+// body\n"
    );
    assert!(
        missing_module_files(&shipping, &none).is_empty(),
        "a module the patch ships was refused"
    );
    let in_tree = |candidate: &str| candidate == "crate/src/export.rs";
    assert!(
        missing_module_files(declaring, &in_tree).is_empty(),
        "a module already in the tree was refused"
    );
    let nested = |candidate: &str| candidate == "crate/src/export/mod.rs";
    assert!(
        missing_module_files(declaring, &nested).is_empty(),
        "a name/mod.rs module was refused"
    );
    let inline = "+++ b/crate/src/lib.rs\n+mod tests {\n+pub mod real;\n";
    assert_eq!(
        missing_module_files(inline, &none).len(),
        1,
        "an inline `mod tests {{` was read as a declaration"
    );
}

/// An integration-test file is its own crate root, so its `mod common;` is
/// `tests/common.rs` or `tests/common/mod.rs`, beside it — not under
/// `tests/flow/`. The check refused B131's CICD-10088 patch on exactly this
/// until 2026-12-19. The last case keeps the arm from swallowing a module
/// that merely lives in a directory called `tests` inside `src`.
///
/// Mutation record: dropping `crate_root` from the `base` condition fails the
/// first assertion; dropping `!under_src` fails the last.
#[test]
fn the_module_check_resolves_an_integration_test_or_bin_file_as_its_own_crate_root() {
    let flow = "+++ b/crate/tests/flow.rs\n@@ -1,0 +1,1 @@\n+mod common;\n";
    let common_dir = |candidate: &str| candidate == "crate/tests/common/mod.rs";
    assert!(
        missing_module_files(flow, &common_dir).is_empty(),
        "tests/common/mod.rs was not found for tests/flow.rs"
    );
    let none = |_: &str| false;
    assert_eq!(
        missing_module_files(flow, &none),
        vec![(
            "crate/tests/flow.rs".to_string(),
            "crate/tests/common.rs".to_string()
        )],
        "premise: with no file the declaration is still refused, and named beside the root"
    );
    let bin = "+++ b/crate/src/bin/tool.rs\n@@ -1,0 +1,1 @@\n+mod helper;\n";
    let helper = |candidate: &str| candidate == "crate/src/bin/helper.rs";
    assert!(
        missing_module_files(bin, &helper).is_empty(),
        "src/bin/helper.rs was not found for src/bin/tool.rs"
    );
    let inner = "+++ b/crate/src/tests/flow.rs\n@@ -1,0 +1,1 @@\n+mod common;\n";
    let beside = |candidate: &str| candidate == "crate/src/tests/common/mod.rs";
    assert_eq!(
        missing_module_files(inner, &beside),
        vec![(
            "crate/src/tests/flow.rs".to_string(),
            "crate/src/tests/flow/common.rs".to_string()
        )],
        "a module file in src/tests/ was treated as a crate root"
    );
}

/// R12-CICD-9072 (decision 17): the role-and-model patch applies after the
/// lane-manifest patch and not before it, and what it leaves is a guard that
/// requires both trailers once the policy's instant is set, nine agent files
/// that pin a model, and a reviewer on a model no coder runs on.
///
/// The failure this prevents: the patch is built on a tree where the
/// lane-manifest patch has already landed (its `at()` fixture and the
/// committed-policy test are edited by hunks that sit on that patch's text),
/// so applied the other way round it fails, and applied to the bare tree it
/// would leave the committed-policy test refusing for the wrong reason. The
/// guard's own test for the new refusal is run in the scratch tree.
///
/// Mutation: change the second patch's context so it no longer follows the
/// first (the apply step fails); or make `code-reviewer` pin the coders' model
/// in the patch (the model assertion fails).
#[test]
fn the_role_and_model_patch_applies_after_the_lane_manifest_patch_and_not_before() {
    const LANE_MANIFEST: &str = "docs/blueprint/lanes/l6-cicd-9083-lane-manifest.patch";
    const ROLE_MODEL: &str =
        "docs/blueprint/lanes/l6-cicd-9072-role-model-trailers-protected.patch";
    // The patch changes `agent-boundary.yml` and is on the workflow sequence
    // right after the credential-workflows patch, so the chain is the sequence
    // through it: every patch that edits the guard's test file before it.
    let sequence = release_workflow_sequence();
    let at = sequence
        .iter()
        .position(|patch| patch == ROLE_MODEL)
        .expect("the role-and-model patch is on the workflow sequence");
    assert!(
        sequence
            .iter()
            .position(|patch| patch == LANE_MANIFEST)
            .unwrap()
            < at,
        "the lane-manifest patch is listed after the role-and-model patch"
    );
    let chain: Vec<&str> = sequence[..=at].iter().map(String::as_str).collect();
    let release = Scratch::applying(&chain);
    let guard = release.read("scripts/agent-guard.mjs");
    assert!(
        guard.contains("carry no Agent-Role trailer")
            && guard.contains("resolves to the same model as a coding role"),
        "premise: the guard carries the two new refusals"
    );
    let model = |agent: &str| {
        release
            .read(&format!(".claude/agents/{agent}.md"))
            .lines()
            .find_map(|line| line.strip_prefix("model:").map(|m| m.trim().to_string()))
            .unwrap_or_else(|| panic!("{agent} pins no model"))
    };
    let reviewer = model("code-reviewer");
    for coder in [
        "backend-engineer",
        "cloud-platform-engineer",
        "data-ai-engineer",
        "frontend-engineer",
        "sre-release-engineer",
        "technical-writer",
        "test-engineer",
        "ux-designer",
    ] {
        assert_ne!(
            model(coder),
            reviewer,
            "{coder} runs on the reviewer's model"
        );
    }
    assert_eq!(
        model("security-engineer"),
        reviewer,
        "the two reviewing roles pin different models"
    );
    // The pull-request guard's workflow gives the guard the definitions: the
    // checkout and the flag (`agent_boundary_agents` holds this on the applied
    // tree; here the chain leaves both).
    let boundary = release.read(".github/workflows/agent-boundary.yml");
    assert!(
        boundary.contains("            .claude/agents\n")
            && boundary.contains("--agents .claude/agents"),
        "the chain leaves agent-boundary.yml without the definitions or the flag"
    );
    // The guard's own test for the refusal passes on the applied tree.
    let mut node = std::process::Command::new("node");
    node.current_dir(&release.dir)
        .env_remove("NODE_TEST_CONTEXT")
        .args([
            "--test",
            "--test-name-pattern",
            "no role trailer|reviewing role must resolve",
            "scripts/agent-guard.test.mjs",
        ]);
    let run = node.output().expect("node runs");
    let out = String::from_utf8_lossy(&run.stdout);
    // node's TAP reporter prints `# pass 2`, while its spec reporter prints
    // `ℹ pass 2`; the line's tail is the same in both.
    let passed_two = out.lines().any(|l| l.trim_end().ends_with("pass 2"));
    let failed_none = out.lines().any(|l| l.trim_end().ends_with("fail 0"));
    assert!(
        passed_two && failed_none,
        "the guard's new test does not pass on the applied tree:\n{out}"
    );
    // The order is forced: with the second patch on, the first can no longer
    // be taken back out, because the second edited lines that only exist
    // under it. (Checking the second against a bare tree would also fail for
    // a missing file, which proves nothing about the order.)
    let lane = repository_root().join(LANE_MANIFEST).display().to_string();
    assert!(
        !git(&release.dir, &["apply", "--check", "-R", &lane]),
        "the lane-manifest patch can be reversed under the role-and-model patch"
    );
    let role = repository_root().join(ROLE_MODEL).display().to_string();
    assert!(
        git(&release.dir, &["apply", "--check", "-R", &role]),
        "premise: the role-and-model patch is what sits on top and reverses cleanly"
    );
}

const B133_METRICS_EXPORT: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-3118-metrics-export-protected.patch";
const B133_GATE_FLIP: &str =
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-3118-gate-flip-protected.patch";

/// R12-OBS-3118 / R12-OBS-10057 (decision 33.464): the push has a committed
/// variable, a route, a grant and a place that reads it back. Reader r100
/// refuted both rows on one ground: nothing set `QIP_METRICS_EXPORT_PROJECT`,
/// so the exporter never started. Pinned here, on the tree the patch leaves:
///
/// * the catalogue sets the three variables behind one root variable, on the
///   api and the deep brain and not on the fast brain (ADR 0024);
/// * the plan refuses the variable when the bootstrap the sidecar mounts has
///   no Monitoring route, naming the same needle the bootstrap carries;
/// * every Cloud Run workload holds `roles/monitoring.metricWriter` already,
///   unconditionally, so the grant the push needs is not a new one;
/// * dev sets the location, stage and prod do not, and the two dev manifests
///   carry exactly the values the catalogue renders;
/// * `manifest_wiring` no longer excuses the three variables for those two
///   binaries, and still excuses all four for the fast brain.
///
/// Mutations: rename a variable in one catalogue arm; add the arm to the fast
/// brain; change the precondition's needle; drop the route from the bootstrap;
/// set the location in stage; change a manifest's location; restore one
/// `manifest_wiring` entry.
#[test]
fn the_metrics_export_patch_starts_the_push_on_the_api_and_deep_brain_behind_a_route_and_a_grant() {
    let release = Scratch::applying(&[
        B133_SPANNER_EGRESS,
        B133_MONITORING_EGRESS,
        B133_DEEPBRAIN_MANIFEST,
        B133_WAREHOUSE_MANIFEST,
        B133_METRICS_EXPORT,
    ]);
    let squash = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let catalogue = release.read("infrastructure/terraform/catalogue.tf");
    let arm = squash(
        "var.metrics_export_location == null ? {} : { QIP_METRICS_EXPORT_PROJECT = var.project_id \
         QIP_METRICS_EXPORT_ENDPOINT = local.gcp_endpoint QIP_METRICS_EXPORT_LOCATION = var.metrics_export_location },",
    );
    let flat = squash(&catalogue);
    assert_eq!(
        flat.matches(&arm).count(),
        2,
        "the catalogue must carry the exporter's arm exactly twice, on the api and the deep brain"
    );
    let at = |marker: &str| {
        catalogue
            .find(marker)
            .unwrap_or_else(|| panic!("the catalogue has no {marker}"))
    };
    let (api, fast, deep) = (
        at("    api = {"),
        at("    fastbrain = {"),
        at("    deepbrain = {"),
    );
    assert!(
        api < fast && fast < deep,
        "premise: the entries are in this order"
    );
    let body = |from: usize, to: usize| squash(&catalogue[from..to]);
    assert!(
        body(api, fast).contains(&arm),
        "the api's env lacks the arm"
    );
    assert!(
        body(deep, catalogue.len()).contains(&arm),
        "the deep brain's env lacks the arm"
    );
    assert!(
        !body(fast, deep).contains("QIP_METRICS_EXPORT"),
        "the fast brain has no egress proxy (ADR 0024) and must not be told to push"
    );

    // The route, from the bootstrap itself, and the precondition that names it.
    let envoy = release.read("infrastructure/egress/envoy.yaml");
    let needle = "host_rewrite_literal: monitoring.googleapis.com";
    assert!(
        envoy.contains(needle),
        "premise: the Monitoring route patch is in the chain before this one"
    );
    assert!(
        flat.contains(&format!(
            "strcontains(file(\"${{path.module}}/../egress/envoy.yaml\"), \"{needle}\")"
        )),
        "the plan's route precondition must read the bootstrap for the route the bootstrap carries"
    );
    assert!(
        flat.contains("local.cloud_run_catalogue.api.egress_proxy && local.cloud_run_catalogue.deepbrain.egress_proxy"),
        "the precondition must also require the proxy sidecar on both pushing workloads"
    );

    // The grant: every workload the module creates holds metricWriter, with no
    // `count` or `for_each` that could leave a workload without it.
    let module = release.read("infrastructure/terraform/modules/cloudrun/main.tf");
    let grant = module
        .split("resource \"google_project_iam_member\" \"telemetry\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("modules/cloudrun grants telemetry");
    assert!(
        grant.contains("role    = \"roles/monitoring.metricWriter\"")
            && !grant.lines().any(|l| {
                let key = l.trim_start();
                key.starts_with("count ") || key.starts_with("for_each ")
            }),
        "the workload identity's metricWriter grant must be unconditional:\n{grant}"
    );

    // The environments.
    let tfvars = |environment: &str| {
        release.read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ))
    };
    let value_of = |text: &str, key: &str| -> Option<String> {
        text.lines().find_map(|line| {
            let (k, v) = line.split_once('=')?;
            (k.trim() == key).then(|| v.trim().trim_matches('"').to_string())
        })
    };
    let dev = tfvars("dev");
    let project = value_of(&dev, "project_id").expect("dev names its project");
    let region = value_of(&dev, "region").expect("dev names its region");
    assert_eq!(
        value_of(&dev, "metrics_export_location").as_deref(),
        Some(region.as_str()),
        "dev must file its series under the region it runs in"
    );
    for environment in ["test", "stage", "prod"] {
        assert_eq!(
            value_of(&tfvars(environment), "metrics_export_location"),
            None,
            "{environment} has no route applied and no reader; it must keep the push off"
        );
    }
    let port = envoy
        .lines()
        .skip_while(|l| !l.contains("name: gcp"))
        .find_map(|l| {
            l.split("port_value:")
                .nth(1)
                .map(|p| p.trim().trim_end_matches('}').trim().to_string())
        })
        .expect("the bootstrap's gcp listener has a port");
    for (workload, pushes) in [("api", true), ("deepbrain", true), ("fastbrain", false)] {
        let manifest = release.read(&format!("infrastructure/gitops/envs/dev/{workload}.yaml"));
        let variable = |name: &str| -> Option<String> {
            let lines: Vec<&str> = manifest.lines().collect();
            let at = lines
                .iter()
                .position(|l| l.trim() == format!("- name: {name}"))?;
            lines[at + 1]
                .trim()
                .strip_prefix("value:")
                .map(|v| v.trim().trim_matches(|c| c == '\'' || c == '"').to_string())
        };
        if pushes {
            assert_eq!(
                variable("QIP_METRICS_EXPORT_PROJECT"),
                Some(project.clone()),
                "{workload}"
            );
            assert_eq!(
                variable("QIP_METRICS_EXPORT_LOCATION"),
                Some(region.clone()),
                "{workload}"
            );
            assert_eq!(
                variable("QIP_METRICS_EXPORT_ENDPOINT"),
                Some(format!("http://127.0.0.1:{port}")),
                "{workload} must reach the proxy listener the bootstrap serves"
            );
        } else {
            assert!(
                !manifest.contains("QIP_METRICS_EXPORT"),
                "{workload} must not push"
            );
        }
    }

    // The exception list the wiring suite holds.
    let wiring = release.read("backend/crates/tests/qip-acceptance/tests/manifest_wiring.rs");
    let entry = |binary: &str, name: &str| {
        squash(&wiring).contains(&format!(
            "( \"{binary}\", \"QIP_METRICS_EXPORT_{name}\", NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET, ),"
        ))
    };
    for binary in ["qip-api", "qip-deepbrain"] {
        for name in ["PROJECT", "ENDPOINT", "LOCATION"] {
            assert!(
                !entry(binary, name),
                "{binary} sets {name}; its exception must end"
            );
        }
        assert!(
            entry(binary, "INTERVAL_SECS"),
            "{binary} leaves the interval to the default"
        );
    }
    for name in ["PROJECT", "ENDPOINT", "LOCATION", "INTERVAL_SECS"] {
        assert!(
            entry("qip-fastbrain", name),
            "the fast brain still sets none of the four"
        );
    }
    let harness = release.read("infrastructure/terraform/tests/metrics-export.tftest.hcl");
    for run in [
        "an_unset_location_leaves_every_workload_without_the_exporter_variables",
        "a_stated_location_starts_the_push_on_the_api_and_the_deep_brain_only",
        "a_location_that_is_not_a_region_stops_the_plan",
    ] {
        assert!(
            harness.contains(&format!("run \"{run}\"")),
            "harness lacks {run}"
        );
    }
}

/// R12-OBS-3118 / R12-OBS-10057 (decisions 33.464, reader r100): the gate flip
/// is a distinct release act after the read-back. It applies after the metrics
/// export chain, sets `workload_metrics_exist = true` in dev only, and its
/// comment names the pushed type and the read-back script. Test, stage and
/// prod stay off, and the commented-off line is gone.
///
/// Mutations: drop the flip hunk (dev stays false); set the flag in stage too;
/// drop the read-back script name from the comment.
#[test]
fn the_central_metrics_gate_flip_applies_after_the_export_chain_and_turns_dev_on_only() {
    let release = Scratch::applying(&[
        B133_SPANNER_EGRESS,
        B133_MONITORING_EGRESS,
        B133_DEEPBRAIN_MANIFEST,
        B133_WAREHOUSE_MANIFEST,
        B133_METRICS_EXPORT,
        B133_GATE_FLIP,
    ]);
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(
        dev.contains("metrics_export_location"),
        "premise: the metrics-export patch ran before the gate flip"
    );
    let gate = dev
        .lines()
        .position(|line| line.trim() == "workload_metrics_exist = true")
        .expect("dev must set workload_metrics_exist = true");
    assert!(
        !dev.contains("# workload_metrics_exist = true"),
        "the commented-off gate line must go"
    );
    let gate_comment = dev
        .lines()
        .skip(gate.saturating_sub(8))
        .take(8)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        gate_comment.contains("custom.googleapis.com/qip/*")
            && gate_comment.contains("central-metrics-export.sh"),
        "the gate comment must name the pushed type and the read-back script: {gate_comment}"
    );
    for environment in ["test", "stage", "prod"] {
        let text = release.read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            !text.lines().any(|line| {
                line.trim_start().starts_with("workload_metrics_exist") && line.contains("true")
            }),
            "{environment} must keep the gate off"
        );
    }
}

/// R12-SEC-10157: the sandbox workflow the release leaves passes the guard's own
/// sandbox rule. The compromise-drill patch moved the lane's confinement into
/// `as-lane.sh` and left `agent-sandbox.yml` without the `--no-new-privs` and
/// `--regid` lines the rule reads, so the guard's test of the committed sandbox
/// workflow went red on a landed tree, with nothing here to say so. The chain
/// is the workflow sequence up to the drill patch, the held crate that creates
/// the wrapper, and the drill patch; the rule is the guard's own
/// (`judgeSandboxWorkflow`), run by node on the workflow the chain leaves.
///
/// Mutation: in the drill patch, drop `--no-new-privs` from the exported
/// `AS_LANE_CONFINEMENT`; or drop the `lane_gid` assignment (and with it the
/// `--regid=$lane_gid` text). Each makes the rule report a problem.
#[test]
fn the_sandbox_workflow_the_release_leaves_passes_the_guards_sandbox_rule() {
    const HELD: &str = "docs/blueprint/lanes/wave1204-B80-R12-SEC-10157-drill-held-crate.patch";
    const DRILL: &str = "docs/blueprint/lanes/wave1204-B80-R12-SEC-10157-protected.patch";
    let sequence = release_workflow_sequence();
    let at = sequence
        .iter()
        .position(|patch| patch == DRILL)
        .expect("the drill patch is on the workflow sequence");
    let mut chain: Vec<&str> = sequence[..at].iter().map(String::as_str).collect();
    chain.push(HELD);
    chain.push(DRILL);
    let release = Scratch::applying(&chain);
    let workflow = release.dir.join(".github/workflows/agent-sandbox.yml");
    assert!(
        workflow.is_file(),
        "premise: the chain leaves agent-sandbox.yml"
    );
    let guard = repository_root().join("scripts/agent-guard.mjs");
    // The guard's own command for the rule: `sandbox <workflow>` exits 0 when the
    // workflow passes and prints each problem otherwise.
    let out = std::process::Command::new("node")
        .arg(&guard)
        .arg("sandbox")
        .arg(&workflow)
        .output()
        .expect("node runs");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.status.success(),
        "the sandbox workflow the release leaves fails the guard's sandbox rule: {said}"
    );
}

// --- Lane B25's qip-api patches (R12-LEDGER-5010, R12-GOV-6125, R12-RISK-4116,
// --- R12-CAPITAL-9047, R12-EXEC-1067, R12-RISK-4096): the order they apply in
// --- and what the guard suite says after them.

/// The patches in the order the release step applies them. The api_boundary
/// reviews come after the patches that add what they review (1 to 5; the books
/// producer, 6, adds nothing the boundary reviews), then the quote gate's kernel
/// call site (decision 33.489), then the quote-gate fixture last: the fixture
/// edits a test in the same `main.rs` the earlier patches add to, and it must
/// follow the call site, because the call site is what makes qip-api's
/// unfed platform need it. The composition-root refusal test is last: it
/// asserts the posture the fixture's sibling test works around.
const B25_API_CHAIN: [&str; 10] = [
    "docs/blueprint/lanes/wave1204-B25-R12-LEDGER-5010-operator-funding-route-qip-api.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-GOV-6125-spent-nonce-journal-qip-api.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-GOV-6125-operator-presence-wiring-protected.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-RISK-4116-joint-tail-reserve-roots-apps.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-CAPITAL-9047-declare-treasury-qip-api.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-EXEC-1067-books-producer-qip-api.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-RISK-4116-api-boundary-reviews-protected.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-RISK-4096-quote-gate-call-site-kernel.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-RISK-4096-quote-gate-fixture-qip-api.patch",
    "docs/blueprint/lanes/wave1204-B25-R12-RISK-4096-composition-root-refusal-qip-api.patch",
];

/// The nine-patch chain, in order, and what each later one rests on. The
/// api_boundary reviews name every route, mutator and `&mut Platform` handoff
/// the earlier patches add, and the quote-gate fixture is the call the gate
/// needs in the one test the catalogue admits an order in. A chain that
/// applied and left api_boundary red, which this chain did until patch 7
/// existed, is not a chain.
///
/// Mutations: drop patch 7 (the reviews the chain's own code needs are
/// missing) and put the fixture patch before the reviews (the order assertion)
/// each fail it; swapping 7 with 6 does not, because 6 adds nothing reviewed.
#[test]
fn the_b25_api_patches_chain_in_order_and_leave_the_api_boundary_reviewing_what_they_add() {
    let release = Scratch::applying(&B25_API_CHAIN);
    let boundary = release.read("backend/crates/tests/qip-acceptance/tests/api_boundary.rs");
    let routes = release.read("backend/crates/apps/qip-api/src/routes.rs");
    let main = release.read("backend/crates/apps/qip-api/src/main.rs");
    // What the earlier patches add, read from the patched sources themselves...
    for (source, name, what) in [
        (&routes, "fund_user_as", "the funding mutator"),
        (
            &routes,
            "record_operator_nonce_spent",
            "the spent-nonce mutator",
        ),
        (&main, "declare_treasury", "the treasury mutator"),
        (
            &main,
            "set_joint_tail_reserve_applied",
            "the roots' reserve mutator",
        ),
        (
            &main,
            "fn apply_treasury_declaration(",
            "the treasury start-up step",
        ),
        (&routes, "fn attest(", "the attested-presence check"),
    ] {
        assert!(
            source.contains(name),
            "premise: the chain no longer adds {what} ({name})"
        );
    }
    // ...and each is reviewed in the guard suite the same chain leaves.
    for reviewed in [
        "\"/ledger/users/:user/funding\"",
        "\"fund_user_as\"",
        "\"record_operator_nonce_spent\"",
        "\"declare_treasury\"",
        "\"set_joint_tail_reserve_applied\"",
        "\"apply_treasury_declaration\"",
        "\"apply_treasury_declaration_from\"",
        "\"attest\"",
    ] {
        assert!(
            boundary.contains(reviewed),
            "api_boundary after the chain does not review {reviewed}"
        );
    }
    // The fixture patch is the last: it seeds the observed close the quote gate
    // needs in the catalogued-universe test, in the file the earlier patches
    // also edited.
    assert!(
        main.contains("platform.observe_close(first.object_id.as_str(), first.price, now);"),
        "the chain's last patch did not seed the observed close"
    );
    // Order matters: the patches that add what api_boundary reviews come
    // before the reviews, and the fixture is last.
    let position = |needle: &str| {
        B25_API_CHAIN
            .iter()
            .position(|patch| patch.contains(needle))
            .expect("the patch is in the chain")
    };
    for earlier in [
        "LEDGER-5010",
        "GOV-6125-spent-nonce",
        "RISK-4116-joint-tail",
        "CAPITAL-9047",
    ] {
        assert!(
            position(earlier) < position("api-boundary-reviews"),
            "{earlier} must apply before the api_boundary reviews"
        );
    }
    assert!(
        position("api-boundary-reviews") < position("quote-gate-call-site"),
        "the call site follows the reviews"
    );
    assert!(
        position("quote-gate-call-site") < position("quote-gate-fixture"),
        "the quote-gate fixture follows the call site"
    );
    assert!(
        position("quote-gate-fixture") < position("composition-root-refusal"),
        "the composition-root refusal test is the last patch of the chain"
    );
}

/// `source` with line and block comments removed and every whitespace
/// character dropped, so a call split over several lines, indented any way, or
/// followed by a comment reads as the one token run it is. String literals are
/// copied through: a `//` inside one is not a comment.
fn code_without_comments_or_whitespace(source: &str) -> String {
    let mut out = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut previous = ' ';
                for next in chars.by_ref() {
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            '"' => {
                out.push(c);
                while let Some(next) = chars.next() {
                    out.push(next);
                    if next == '\\' {
                        if let Some(escaped) = chars.next() {
                            out.push(escaped);
                        }
                    } else if next == '"' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            c => out.push(c),
        }
    }
    out
}

/// Where the quote gate's call stands in the kernel's `platform.rs`, as a
/// verdict rather than a string match: `Ok` only when `order_without_quote` is
/// *called* inside `submit_released`, is not named at all in `submit_order` or
/// `submit_reasoned`, and is named nowhere else in production code (the text
/// before the first `#[cfg(test)]`) but its own definition. The last clause is
/// what a single exact call-site string could not hold: an alias, a closure, a
/// wrapper method or a call reflowed over several lines in the wrong door all
/// read as a different string, and so passed a check that looked for the right
/// one in the right door only. `refuse_for_quote` is held the same way, since
/// calling it directly is the gate without its predicate.
fn quote_gate_placement(platform: &str) -> Result<(), String> {
    const GATE: &str = "order_without_quote";
    const REFUSAL: &str = "refuse_for_quote";
    let production = platform
        .find("\n#[cfg(test)]")
        .map(|end| &platform[..end])
        .ok_or("platform.rs has no test module to bound the production code")?;
    let body = |name: &str| -> Result<String, String> {
        let marker = format!("fn {name}(");
        let at = production
            .find(&marker)
            .ok_or(format!("{name} is not in the production code"))?;
        let rest = &production[at..];
        let end = rest[marker.len()..]
            .find("\n    fn ")
            .into_iter()
            .chain(rest[marker.len()..].find("\n    pub fn "))
            .min()
            .ok_or(format!("{name} has no successor to bound it"))?;
        Ok(code_without_comments_or_whitespace(
            &rest[..marker.len() + end],
        ))
    };
    // The wrong doors first: a call moved out of `submit_released` is both
    // missing there and present here, and the refusal that names where it went
    // is the one an engineer can act on.
    for door in ["submit_order", "submit_reasoned"] {
        let door_body = body(door)?;
        for name in [GATE, REFUSAL] {
            if door_body.contains(name) {
                return Err(format!(
                    "{name} is named in {door}, which not every order passes through"
                ));
            }
        }
    }
    let released = body("submit_released")?;
    if !released.contains(&format!("{GATE}(")) {
        return Err("the quote gate is not called inside submit_released".to_string());
    }
    let code = code_without_comments_or_whitespace(production);
    for name in [GATE, REFUSAL] {
        let allowed = code.matches(&format!("fn{name}(")).count() + released.matches(name).count();
        let named = code.matches(name).count();
        if named != allowed {
            return Err(format!(
                "{name} is named {named} times in production code and {allowed} are its \
                 definition and submit_released: the rest is a wrapper, an alias or a second \
                 door"
            ));
        }
    }
    Ok(())
}

/// The placement verdict refuses every way of displacing the call, which the
/// string check it replaced did not (reader r112: the "move the call into
/// `submit_order`" mutation was recorded as not run, and `CALL_SITE` was one
/// exact string, so an aliased or reflowed call in the wrong door read as
/// absent rather than misplaced). Each mutation is made on the real patched
/// `platform.rs`, asserted to have changed it, and expected to be refused for
/// the stated reason; the unmutated text and a reflowed call in the right door
/// are the two it must admit, so a verdict that refuses everything fails here
/// too.
///
/// Mutations run, each refused: the call moved into `submit_order`; an alias
/// `let gate = Self::order_without_quote;` in `submit_order`; the call
/// reflowed over four lines in `submit_order`; the call in `submit_released`
/// replaced by a wrapper method that makes it; the call in `submit_released`
/// left only in a comment; `refuse_for_quote` called from `submit_order`.
#[test]
fn the_quote_gate_placement_check_refuses_every_way_of_displacing_the_call() {
    const CALL: &str = "        if let Some(reason) = self.order_without_quote(&order) {\n            return self.refuse_for_quote(&order, reason, now);\n        }\n";
    let patched = Scratch::applying(&[
        "docs/blueprint/lanes/wave1204-B25-R12-RISK-4096-quote-gate-call-site-kernel.patch",
    ])
    .read("backend/crates/runtime/qip-kernel/src/platform.rs");
    assert_eq!(
        patched.matches(CALL).count(),
        1,
        "premise: the call is one block"
    );
    quote_gate_placement(&patched).expect("the patched kernel places the gate at the shared door");

    let into = |text: &str, door: &str, insert: &str| -> String {
        let marker = format!("fn {door}(");
        let at = text.find(&marker).expect("the door is in platform.rs");
        let open = at + text[at..].find("{\n").expect("the door has a body") + 2;
        format!("{}{insert}{}", &text[..open], &text[open..])
    };
    let removed = patched.replacen(CALL, "", 1);
    let mutations: [(&str, String, &str); 6] = [
        (
            "the call moved into submit_order",
            into(&removed, "submit_order", CALL),
            "named in submit_order",
        ),
        (
            "an alias in submit_order",
            into(
                &patched,
                "submit_order",
                "        let gate = Self::order_without_quote;\n",
            ),
            "named in submit_order",
        ),
        (
            "the call reflowed in submit_order",
            into(
                &removed,
                "submit_order",
                "        if let Some(reason) = self\n            .order_without_quote(\n                &order,\n            )\n        {\n            return self.refuse_for_quote(&order, reason, now);\n        }\n",
            ),
            "named in submit_order",
        ),
        (
            "a wrapper standing in for the call",
            patched
                .replacen(CALL, "        if let Some(reason) = self.quote_wrapper(&order) {\n            return self.refuse_for_quote(&order, reason, now);\n        }\n", 1)
                .replacen(
                    "    pub fn order_without_quote(",
                    "    fn quote_wrapper(&self, order: &Order) -> Option<String> {\n        self.order_without_quote(order)\n    }\n\n    pub fn order_without_quote(",
                    1,
                ),
            "not called inside submit_released",
        ),
        (
            "the call left only in a comment",
            patched.replacen(
                CALL,
                "        // self.order_without_quote(&order) lives in the patch\n",
                1,
            ),
            "not called inside submit_released",
        ),
        (
            "refuse_for_quote called from submit_order",
            into(
                &patched,
                "submit_order",
                "        let _ = Self::refuse_for_quote;\n",
            ),
            "named in submit_order",
        ),
    ];
    for (label, text, reason) in &mutations {
        assert_ne!(text, &patched, "{label}: the mutation changed nothing");
        let verdict = quote_gate_placement(text);
        let refusal = verdict.expect_err(&format!("{label} was admitted"));
        assert!(
            refusal.contains(reason),
            "{label} was refused for the wrong reason: {refusal}"
        );
    }

    // The two it must admit: the call reflowed in the right door, and a
    // comment naming it in the wrong one.
    let reflowed = patched.replacen(
        CALL,
        "        if let Some(reason) = self\n            .order_without_quote(&order)\n        {\n            return self.refuse_for_quote(&order, reason, now);\n        }\n",
        1,
    );
    assert_ne!(reflowed, patched, "premise: the reflow changed the text");
    quote_gate_placement(&reflowed).expect("a call reflowed in submit_released is still placed");
    let commented = into(
        &patched,
        "submit_order",
        "        // the quote gate is in submit_released, not here: order_without_quote\n",
    );
    quote_gate_placement(&commented).expect("a comment naming the gate is not a call");
}

/// The door test (R12-RISK-4096, reader r112) rides on patch 8 and replaces the
/// cycle-level test that passed with the gate deleted. Applied after the call
/// site: the kernel's unit test drives a to-flat unwind of a held, unpriced
/// lot through `submit_released` and asserts the quote gate's own refusal, and
/// `quote_gate_refusal.rs` no longer holds the vacuous cycle test. The dynamic
/// half is in the lane file: with the call deleted the unit test fails, with it
/// moved into `submit_order` it fails too, and the seven remaining
/// `quote_gate_refusal` tests pass.
///
/// Mutations: drop the door-test patch (both assertions fail); apply it
/// without the call-site patch (the apply is refused, so the chain names it).
#[test]
fn the_quote_gate_door_test_replaces_the_cycle_test_that_passed_without_the_gate() {
    const CALL_SITE: &str =
        "docs/blueprint/lanes/wave1204-B25-R12-RISK-4096-quote-gate-call-site-kernel.patch";
    const DOOR_TEST: &str =
        "docs/blueprint/lanes/wave1204-B135-R12-RISK-4096-quote-gate-door-test-kernel.patch";
    let applied = Scratch::applying(&[CALL_SITE, DOOR_TEST]);
    let platform = applied.read("backend/crates/runtime/qip-kernel/src/platform.rs");
    let refusals = applied.read("backend/crates/runtime/qip-kernel/tests/quote_gate_refusal.rs");
    assert!(
        platform.contains(
            "fn a_to_flat_unwind_on_an_instrument_nothing_has_priced_is_refused_at_the_shared_door"
        ),
        "the door test is not in the patched kernel"
    );
    assert!(
        platform.contains(".submit_released(unpriced, true, now)"),
        "the door test no longer drives a to-flat unwind through submit_released"
    );
    assert!(
        !refusals.contains("a_cycle_over_instruments_nothing_has_priced_releases_no_order"),
        "the cycle test that passed with the gate deleted is still in quote_gate_refusal.rs"
    );
    assert!(
        refusals.contains("a_refused_order_leaves_no_order_object_in_the_registry"),
        "premise: the other refusal tests stay"
    );
    quote_gate_placement(&platform).expect("the door test leaves the gate where it was");
}

/// The ADR 0685 revision is a protected patch (`docs/adr/0*.md` is add-only
/// under agent-policy) that applies on the committed ADR and leaves text that
/// matches the tree: it names the roots' `set_joint_tail_reserve_applied(true)`
/// call and the posture replay, and no longer says no root calls the setter,
/// that the setter must be removed, or that nothing was compiled or tested
/// (R12-RISK-4116, reader r114).
///
/// Mutations: keep "the setter must be removed" in the patch's new text (the
/// absence assertion fails); drop the replay paragraph (the replay assertion
/// fails); a patch that does not apply is named by the scratch tree.
#[test]
fn the_adr_0685_revision_applies_and_names_the_roots_call_and_the_replay() {
    const REVISION: &str =
        "docs/blueprint/lanes/wave1204-B135-R12-RISK-4116-adr-0685-revision-protected.patch";
    const ADR: &str = "docs/adr/0685-the-joint-tail-reserve-is-applied-only-by-a-fresh-journalled-operator-intent-never-by-configuration.md";
    let before = qip_acceptance::read(ADR);
    assert!(
        before.contains("the setter must be removed"),
        "premise: the committed ADR still carries the claims the revision removes"
    );
    let after = Scratch::applying(&[REVISION]).read(ADR);
    for needed in [
        "set_joint_tail_reserve_applied(true)",
        "replay_joint_tail_reserve_posture",
        "JointTailReservePostureEntry",
        "journal_joint_tail_posture",
        "33.361",
        "33.451",
        "a_simulate_stage_over_a_short_and_a_hedged_book_reports_and_journals_the_generated_worlds",
    ] {
        assert!(after.contains(needed), "the revised ADR omits {needed}");
    }
    for removed in [
        "the setter must be removed",
        "none does",
        "Nothing compiled or tested",
        "never by configuration",
    ] {
        assert!(
            !after.contains(removed),
            "the revised ADR still says `{removed}`"
        );
    }
    let source = qip_acceptance::read("backend/crates/runtime/qip-kernel/src/platform.rs");
    for symbol in [
        "fn replay_joint_tail_reserve_posture",
        "fn journal_joint_tail_posture",
    ] {
        assert!(source.contains(symbol), "premise: the tree has {symbol}");
    }
}

/// The paper-borrow roots patch (R12-RISK-4096, decision 33.514) applies after
/// the api_boundary reviews of the B25 chain, and again after the whole chain,
/// and leaves each deployed root declaring the one committed record, the guard
/// suite naming the mutator, and the scan that holds the three calls. The
/// dynamic half is in the lane file: with it applied the scan's 13 tests and
/// `api_boundary`'s 10 pass, `cargo check` of the three roots is clean, and
/// removing a root's call, nesting it in an `if`, or dropping the
/// `api_boundary` review each fails one of them.
///
/// Mutations: drop the patch from the chain (the call assertions fail); put it
/// before the reviews patch (the apply is refused and the scratch tree names
/// it).
#[test]
fn the_paper_borrow_roots_patch_declares_the_record_in_every_deployed_root() {
    const PATCH: &str =
        "docs/blueprint/lanes/wave1204-B135-R12-RISK-4096-paper-borrow-roots-apps.patch";
    const CALL: &str = "platform.declare_paper_borrow(qip_kernel::paper_borrow::committed()?);";
    let mut after_reviews: Vec<&str> = B25_API_CHAIN[..7].to_vec();
    after_reviews.push(PATCH);
    let mut after_all: Vec<&str> = B25_API_CHAIN.to_vec();
    after_all.push(PATCH);
    for chain in [after_reviews, after_all] {
        let release = Scratch::applying(&chain);
        for root in [
            "backend/crates/apps/qip-api/src/main.rs",
            "backend/crates/apps/qip-fastbrain/src/main.rs",
            "backend/crates/apps/qip-deepbrain/src/main.rs",
        ] {
            assert!(
                release.read(root).contains(CALL),
                "{root} does not declare the paper borrow after the patch"
            );
        }
        assert!(
            release
                .read("backend/crates/tests/qip-acceptance/tests/api_boundary.rs")
                .contains("\"declare_paper_borrow\","),
            "api_boundary does not review the mutator the roots now call"
        );
        release.read("backend/crates/tests/qip-acceptance/tests/paper_borrow_roots.rs");
    }
    let tree = qip_acceptance::read("backend/crates/apps/qip-api/src/main.rs");
    assert!(
        !tree.contains("declare_paper_borrow"),
        "the tree already declares it: the patch would be a no-op"
    );
    assert!(
        qip_acceptance::read("backend/crates/runtime/qip-kernel/src/paper_borrow.rs")
            .contains("pub fn committed()"),
        "premise: the committed record is in the tree the roots call into"
    );
}

/// The fast brain's ageing tick is an apps patch (R12-GOV-6126 item 4, decision
/// 33.522; apps source is patch-only): the node loop's sleep is cut into slices
/// of at most `AGEING_TICK`, half the desk's order time to live (30 s), and the
/// desk's open orders are aged after each. It applies on the tree and after the
/// paper-borrow roots patch (both touch the fast brain, in different files), and
/// brings its scan, `order_ageing_tick_root`. The dynamic half: with it
/// applied `cargo test -p qip-fastbrain --lib the_ageing_tick` and the scan's
/// two tests pass; deleting the call, or setting the tick to the whole time to
/// live, fails one of them.
///
/// Mutation: drop the patch (the node loop has no call).
#[test]
fn the_fast_brain_ageing_tick_patch_cuts_the_sleep_and_ages_the_open_orders() {
    const PATCH: &str =
        "docs/blueprint/lanes/wave1204-B135-R12-GOV-6126-fastbrain-ageing-tick-apps.patch";
    const ROOTS: &str =
        "docs/blueprint/lanes/wave1204-B135-R12-RISK-4096-paper-borrow-roots-apps.patch";
    let mut chain: Vec<&str> = B25_API_CHAIN[..7].to_vec();
    chain.push(ROOTS);
    chain.push(PATCH);
    for applied in [Scratch::applying(&[PATCH]), Scratch::applying(&chain)] {
        let node = applied.read("backend/crates/apps/qip-fastbrain/src/node.rs");
        assert!(
            node.contains("platform.age_open_orders(feed.now(clock.as_ref()));")
                && node.contains("for slice in sleep_slices(remaining, AGEING_TICK)"),
            "the node loop does not age the desk's open orders between cycles"
        );
        applied.read("backend/crates/tests/qip-acceptance/tests/order_ageing_tick_root.rs");
    }
    let tree = qip_acceptance::read("backend/crates/apps/qip-fastbrain/src/node.rs");
    assert!(
        !tree.contains("age_open_orders"),
        "the tree already ages them: the patch would be a no-op"
    );
}

/// The deep brain's ageing tick (R12-GOV-6126 item 4, decision 33.522) is in
/// the tree, and its apps patch mirrors the change: the deep brain holds a
/// desk `Platform` and runs on a 300 s cadence, longer than the 60 s order
/// time to live, so `qip-deepbrain/src/node.rs` cuts its sleep into
/// `AGEING_TICK` slices and ages the desk's open orders after each. The unit
/// test lives in `node.rs` and the root scan is
/// `order_ageing_tick_deepbrain_root.rs`. Where the tree holds the change no
/// apply step is needed, so the patch's added lines hold here.
///
/// Mutation: delete the call or move it above the wait (the root scan fails);
/// set `AGEING_TICK` to the whole time to live (the unit test fails); drop the
/// call from the tree (the first assertion fails).
#[test]
fn the_deep_brain_ageing_tick_is_in_the_tree_and_its_patch_holds_there() {
    const PATCH: &str =
        "docs/blueprint/lanes/wave1204-B135-R12-GOV-6126-deepbrain-ageing-tick-apps.patch";
    let node = qip_acceptance::read("backend/crates/apps/qip-deepbrain/src/node.rs");
    assert!(
        node.contains("platform.age_open_orders(clock.now());")
            && node.contains("for slice in sleep_slices(remaining, AGEING_TICK)"),
        "the deep brain's loop does not age the desk's open orders between cycles"
    );
    let text = qip_acceptance::read(PATCH);
    assert!(
        qip_acceptance::patch_added_lines_hold(&text, None, |file| {
            std::fs::read_to_string(qip_acceptance::repository_root().join(file)).ok()
        }),
        "the tree no longer holds the ageing-tick patch's added lines, and the patch \
         does not apply to the tree either"
    );
    qip_acceptance::read(
        "backend/crates/tests/qip-acceptance/tests/order_ageing_tick_deepbrain_root.rs",
    );
}

/// What the quote gate's two release patches leave, and what each leaves
/// alone (decision 33.489). The tree holds the predicates and no call site, so
/// qip-api's own test passes with nothing applied. The kernel patch adds the
/// call site and its refusal tests; applied without the fixture it leaves
/// qip-api's catalogue-admission test placing an order on a platform with no
/// feed, which the gate refuses (integration gate g93). Only both leave it
/// green. The dynamic half (kernel `quote_gate` and `quote_gate_refusal`
/// green, `cargo test -p qip-api` green with both, and red with the kernel
/// patch alone) is recorded in the lane file; a nested cargo build is not
/// something this suite runs.
///
/// Mutations: drop the kernel patch from the chain (the call-site assertion
/// fails); drop the fixture (the seeded-close assertion fails); apply the
/// fixture without the kernel patch is not a state the order assertions
/// above admit.
#[test]
fn the_quote_gate_call_site_is_a_kernel_patch_that_needs_the_qip_api_fixture_beside_it() {
    const FIXTURE: &str = "platform.observe_close(first.object_id.as_str(), first.price, now);";
    let tree = std::fs::read_to_string(
        repository_root().join("backend/crates/runtime/qip-kernel/src/platform.rs"),
    )
    .expect("read platform.rs");
    assert!(
        quote_gate_placement(&tree).is_err() && !tree.contains("self.order_without_quote("),
        "the tree holds the call site: qip-api's own test would fail without the fixture patch"
    );
    assert!(
        tree.contains("pub fn order_without_quote"),
        "premise: the predicate stays in the tree"
    );
    let kernel_only = Scratch::applying(&B25_API_CHAIN[..8]);
    let platform = kernel_only.read("backend/crates/runtime/qip-kernel/src/platform.rs");
    let main = kernel_only.read("backend/crates/apps/qip-api/src/main.rs");
    quote_gate_placement(&platform).expect("the kernel patch adds the call site");
    assert!(
        !platform.contains("#[allow(\n        dead_code,"),
        "the kernel patch removes the allow that excused an uncalled refusal"
    );
    assert!(
        !main.contains(FIXTURE),
        "premise: the kernel patch alone leaves qip-api's test unseeded, the state that fails"
    );
    kernel_only.read("backend/crates/runtime/qip-kernel/tests/quote_gate_refusal.rs");
    // The call stands inside `submit_released`, the door `submit_order` and the
    // ACT stage's `submit_reasoned` both pass through, and nowhere else in
    // production code: a gate in `submit_order` alone would leave every
    // cycle-released order past it.
    quote_gate_placement(&platform).expect("the quote gate is placed at the shared door");
    let both = Scratch::applying(&B25_API_CHAIN);
    assert!(
        both.read("backend/crates/apps/qip-api/src/main.rs")
            .contains(FIXTURE)
    );
    assert!(
        quote_gate_placement(&both.read("backend/crates/runtime/qip-kernel/src/platform.rs"))
            .is_ok()
    );
}

// --- R12-EXEC-1169 (decision 33.112): the factory plan dev mounts, against the
// --- committed catalogue.

/// What the patched dev configuration does with a buy on the product its
/// factory plan creates: the plan the tfvars name after `mount_patch`, loaded
/// against the committed catalogue, a buy filled by the simulated venue, and
/// what the Market Factory then holds.
struct FactoryTrade {
    product: String,
    seeded: qip_core::Decimal,
    left: Option<qip_core::Decimal>,
    debits: usize,
    refusal: Option<String>,
}

/// Install the plan `plan_text` over the committed catalogue and buy
/// `shares` of the product its one market names. `plan_text` is the plan as
/// the patched dev configuration mounts it, or a copy of it with the product
/// renamed, which is how the test proves the universe gate is what admits the
/// order.
fn trade_the_factory_product(plan_text: &str, catalogue_text: &str) -> FactoryTrade {
    use qip_core::{Context, Decimal, ObjectId, dec};
    use qip_events::Topic;
    use qip_execution_engine::market_creation::FactoryAction;
    use qip_kernel::breadth::BreadthPlan;
    use qip_kernel::market_factory_stage::MarketFactoryRecorded;
    use qip_kernel::{Platform, PlatformConfig};
    use qip_observability::Telemetry;
    use qip_risk::limits::LimitSet;
    use qip_streaming::envelope::StreamEnvelope;
    let now = qip_core::Timestamp::from_civil(2026, 9, 2);
    let catalogue =
        qip_financial::catalogue::load(catalogue_text, now).expect("the catalogue loads");
    let plan = BreadthPlan::from_json(plan_text).expect("the plan parses");
    let section = plan
        .market_factory
        .as_ref()
        .expect("the plan has a factory");
    assert_eq!(section.markets.len(), 1, "exactly one market");
    let market = &section.markets[0];
    assert_eq!(
        market.venue, "simulated-venue",
        "exactly the simulated venue"
    );
    let product = market.product.clone();
    let seeded = market.inventory;
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(now, config.seed);
    let mut platform = Platform::new(
        config,
        context,
        Telemetry::silent(),
        catalogue.universe,
        LimitSet::conservative_default(),
    )
    .expect("the platform assembles over the committed catalogue");
    for _ in 0..3 {
        platform.run_cycle(now);
    }
    platform
        .install_breadth_deferring_factory(&plan, now)
        .expect("the plan installs");
    let price = Decimal::from_int(100);
    platform.observe_close(&product, price, now);
    let order = platform.order_from(
        ObjectId::from_string(product.clone()),
        qip_execution_engine::order::Side::Buy,
        dec!("10"),
        price,
        "prop-factory",
        vec!["hyp-factory".to_string()],
        now,
    );
    let refusal = platform
        .submit_order(order, now)
        .err()
        .map(|error| error.message().to_string());
    let left = platform
        .market_factory()
        .and_then(|stage| stage.factory().market(&product))
        .map(|market| market.inventory);
    let debits = platform
        .event_log()
        .by_topic(Topic::ComplianceEvaluated)
        .into_iter()
        .filter_map(|event| {
            StreamEnvelope::from_frame(event)
                .ok()?
                .decode::<MarketFactoryRecorded>()
                .ok()
        })
        .filter(|decoded| decoded.body.record.action == FactoryAction::Debited)
        .count();
    FactoryTrade {
        product,
        seeded,
        left,
        debits,
        refusal,
    }
}

/// R12-EXEC-1169 / R12-EXEC-5080 slice 3 on the patched dev configuration: the
/// plan the tfvars name once the mount patch lands creates exactly one market
/// on the simulated venue, in a product the committed catalogue already lists,
/// and a buy filled on it reaches the factory's router (`route_fills`): the
/// inventory falls by what filled and the log holds the debit. Decision 33.112:
/// the plan's product is drawn from already-listed instruments and the plan
/// lands only through the release patch.
///
/// Mutation, which is the second half of this test: the same plan with its
/// product renamed to an instrument the catalogue does not list is refused at
/// the universe gate, so nothing reaches the router.
#[test]
fn a_buy_fill_on_the_dev_factory_plans_listed_product_reaches_route_fills() {
    const PLAN: &str = "data/breadth/dev-commerce-and-factory-paper.json";
    let release = Scratch::applying(&[FACTORY_MOUNT]);
    let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(
        tfvars
            .lines()
            .map(code)
            .any(|l| l == format!("deepbrain_breadth_plan_file = \"{PLAN}\"")),
        "premise: the patched dev tfvars name the factory plan"
    );
    let plan = release.read(PLAN);
    let catalogue = release.read("data/datasets/universe.json");
    assert!(
        qip_acceptance::read("data/datasets/universe.json") == catalogue,
        "premise: the catalogue is the committed one"
    );
    let trade = trade_the_factory_product(&plan, &catalogue);
    assert!(
        catalogue.contains(&trade.product),
        "the plan's product {} is not an instrument the committed catalogue lists",
        trade.product
    );
    assert_eq!(
        trade.refusal, None,
        "the buy on the listed product was refused"
    );
    let left = trade.left.expect("the market is installed");
    assert!(
        left < trade.seeded,
        "a filled buy did not reach route_fills: the inventory is {left} of {}",
        trade.seeded
    );
    assert!(
        trade.debits >= 1,
        "the log holds no Debited record for the fill"
    );

    // The same plan naming an instrument nobody lists: the universe gate
    // refuses the order, and nothing is debited.
    let unlisted = "OBJ0000000000000000UNLST";
    assert!(
        !catalogue.contains(unlisted),
        "premise: the stand-in is not in the committed catalogue"
    );
    let renamed = plan.replace(&trade.product, unlisted);
    let control = trade_the_factory_product(&renamed, &catalogue);
    let refusal = control.refusal.expect("an unlisted product was admitted");
    assert!(
        refusal.contains("not in the universe"),
        "the order on an unlisted product was refused at some other gate: {refusal}"
    );
    assert_eq!(
        control.left,
        Some(control.seeded),
        "an order the universe refused debited the inventory"
    );
}

// --- Lane B130, R12-LEDGER-5018 (decision 33.515): the ledger reads the pair --

const LEDGER_OPERATIONS_PAIR: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-LEDGER-5018-ledger-operations-pair-protected.patch";

/// The ledger's apps patches in the order the release step applies them, the
/// consumer last. Each is written on the tree the one before it leaves, so none
/// passes `git apply --check` on its own; the chain is the unit.
const LEDGER_APPS_CHAIN: [&str; 7] = [
    "docs/blueprint/lanes/wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch",
    "docs/blueprint/lanes/wave1204-B27-R12-LEDGER-8141-export-job.patch",
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-cli-lineage.patch",
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-ledger-export.patch",
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-fill-events-route.patch",
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch",
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-operations-stream-consumer.patch",
];

/// R12-LEDGER-5018 (decision 33.515, reader r113). Reader r113 found that the
/// ledger module never wrote the operations-stream pair, so a deployed ledger
/// never read the desk's stream and no inventory account took a debit. The
/// patch that writes it is built on four trees at once: the desk-operations
/// merge (which declares the flag it reads), the probe flag after it, the seven
/// ledger apps patches (which teach the binary the pair `ledger_start.rs` feeds
/// the parser), and the tree's own ledger module. Applied in the release order
/// it leaves the pair written under one condition, the root wiring both ends
/// off the one pair of flags, and the tests that hold them.
///
/// Mutation: drop B27 from the chain and the consumer, and so the whole chain,
/// stops applying; drop the desk-operations patch and the root hunk has no
/// `desk_operations_fragment` to anchor on; delete the template's `%{ endif ~}`
/// and the guarded-block assertion fails; change `&&` to `||` in the root's
/// condition and the wiring assertion fails.
#[test]
fn the_ledger_operations_pair_patch_follows_the_consumer_chain_and_wires_both_ends() {
    if skipped_on_a_landed_release(
        "the_ledger_operations_pair_patch_follows_the_consumer_chain_and_wires_both_ends",
    ) {
        return;
    }
    let mut chain: Vec<&str> = vec![DESK_OPERATIONS_STREAM, PROBE_STREAM_FLAG];
    chain.extend(LEDGER_APPS_CHAIN);
    chain.push(LEDGER_OPERATIONS_PAIR);
    let release = Scratch::applying(&chain);

    // Premise: both parents landed, or this reads a tree the pair patch did not
    // follow.
    assert!(
        release
            .read("infrastructure/terraform/variables.tf")
            .contains("variable \"desk_operations_stream\" {"),
        "premise: the desk-operations patch declares the flag the pair patch reads"
    );
    let config = release.read("backend/crates/apps/qip-ledgerd/src/config.rs");
    assert!(
        config.contains("pub const FABRIC_OPERATIONS_STREAM: &str")
            && config.contains("pub const FABRIC_OPERATIONS_PARTITIONS: &str"),
        "premise: the consumer patch teaches the binary the pair"
    );

    let template = release.read("infrastructure/terraform/modules/ledgerd/startup.sh.tftpl");
    let guarded = "%{ if fabric_operations_enabled ~}\n\
QIP_LEDGER_FABRIC_OPERATIONS_STREAM=${fabric_operations_stream}\n\
QIP_LEDGER_FABRIC_OPERATIONS_PARTITIONS=${fabric_operations_partitions}\n\
%{ endif ~}\n";
    assert_eq!(
        template.matches(guarded).count(),
        1,
        "the script does not write the pair under one condition"
    );

    let root = release.read("infrastructure/terraform/fabric.tf");
    for needle in [
        "ledger_reads_desk_operations        = var.desk_operations_stream && var.desk_ships_to_fabric",
        "ledger_fabric_operations_stream     = local.ledger_reads_desk_operations ? local.desk_operations_entry.name : null",
        "ledger_fabric_operations_partitions = local.ledger_reads_desk_operations ? local.desk_operations_entry.partitions : null",
        "fabric_operations_stream     = local.ledger_fabric_operations_stream",
        "fabric_operations_partitions = local.ledger_fabric_operations_partitions",
    ] {
        assert!(
            root.contains(needle),
            "the root no longer wires the ledger's pair from the one pair of flags: missing `{needle}`"
        );
    }

    // The tests that hold the gating exist beside the wiring, each with its
    // refusal and its admission.
    let module_tests =
        release.read("infrastructure/terraform/modules/ledgerd/tests/operations-stream.tftest.hcl");
    for run in [
        "with_no_operations_stream_the_ledger_reads_the_outcomes_stream_alone",
        "an_operations_stream_is_written_with_its_count_beside_the_outcomes_settings",
        "an_operations_stream_with_no_count_is_refused",
        "an_operations_count_with_no_stream_is_refused",
        "an_operations_stream_that_is_the_outcomes_stream_is_refused",
    ] {
        assert!(
            module_tests.contains(&format!("run \"{run}\"")),
            "the module harness lost the run {run}"
        );
    }
    let root_tests =
        release.read("infrastructure/terraform/tests/ledger-operations-stream.tftest.hcl");
    for run in [
        "with_both_flags_the_shippers_and_the_ledger_consumer_come_on_together",
        "with_neither_flag_the_ledger_reads_the_outcomes_stream_alone",
        "shippers_without_the_stream_leave_the_ledger_reading_outcomes_alone",
        "the_stream_without_the_shippers_leaves_the_ledger_reading_outcomes_alone",
    ] {
        assert!(
            root_tests.contains(&format!("run \"{run}\"")),
            "the root harness lost the run {run}"
        );
    }
    assert!(
        release
            .read("backend/crates/tests/qip-acceptance/tests/ledger_start.rs")
            .contains("fn the_operations_pair_is_written_whole_or_not_at_all"),
        "the pair patch lost the test that feeds the rendered file to the binary's parser"
    );
    // No environment sets either flag: the pair is read only after the owner's
    // apply of both.
    for tfvars in ["dev", "test", "stage", "prod"] {
        let text = release.read(&format!(
            "infrastructure/environments/{tfvars}/terraform.tfvars"
        ));
        assert!(
            !text.contains("desk_operations_stream") && !text.contains("desk_ships_to_fabric"),
            "{tfvars}'s tfvars sets a desk flag, which no environment does"
        );
    }
}

/// The release step lists the pair patch after everything it depends on, by
/// name and in the order the patches apply. `git apply` cannot say that a
/// patch which applies textually is in the wrong place: this patch applies
/// without the consumer and then fails to compile, so the document is the only
/// place the order is stated.
///
/// Mutation: move the consumer's line below the pair patch's; delete B27's
/// line; list the desk-operations patch after the pair patch.
#[test]
fn the_release_step_lists_the_ledger_operations_pair_after_the_chain_it_follows() {
    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let start = step
        .find("12. **R12-LEDGER-5018 (decisions 33.473 and 33.515")
        .expect("the release step has no entry for the ledger's operations pair");
    let end = step[start..]
        .find("\n## ")
        .map_or(step.len(), |length| start + length);
    let entry = &step[start..end];
    let name = |path: &str| path.rsplit('/').next().expect("a file name").to_string();
    let position = |what: &str| -> usize {
        entry
            .find(what)
            .unwrap_or_else(|| panic!("the entry does not name {what}"))
    };
    // The pair patch is named first, as the subject; the order that matters is
    // the order the predecessors are listed in.
    assert!(entry.contains(&name(LEDGER_OPERATIONS_PAIR)));
    let mut previous = position(&name(DESK_OPERATIONS_STREAM));
    for patch in LEDGER_APPS_CHAIN {
        let at = position(&name(patch));
        assert!(
            at > previous,
            "the entry lists {} out of the apply order",
            name(patch)
        );
        previous = at;
    }
    assert!(
        entry[previous..].contains("follows the last of them"),
        "the entry does not say that the pair patch comes after the consumer"
    );
}

// --- Lane B130, R12-FABRIC-1027: the shippers on in dev ---------------------------

const DESK_SHIPS_TO_FABRIC_DEV: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-1027-desk-ships-to-fabric-dev-protected.patch";
const SERVICE_INTERFACE: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-1027-service-interface-protected.patch";
const SHIPPER_TOKEN_HASHES: &str =
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-shipper-token-hashes-protected.patch";
const NODE_PLAN_PRICING: &str =
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch";

/// Decisions 33.475, 33.490, 33.492, 33.512. Turning the shippers on in dev is
/// one tfvars line, and what makes it safe is what comes before it: the service
/// interface (the address the shippers are told), the broker's dev block and its
/// token (the identities map the hashes sit in), the shippers' hashes, and the
/// desk-operations stream (the stream the shippers write). The patch applies after
/// all of them, leaves dev with the flag and `service_access`, and leaves test,
/// stage and prod with neither. The release step says the two owner acts that
/// precede the apply.
///
/// Mutation: drop the service-interface patch from the order and dev has no
/// `service_access`; set the flag in prod's tfvars and the last loop fails;
/// delete either owner act from the release-step item.
#[test]
fn the_desk_ships_to_fabric_patch_follows_the_service_interface_and_token_patches() {
    if skipped_on_a_landed_release(
        "the_desk_ships_to_fabric_patch_follows_the_service_interface_and_token_patches",
    ) {
        return;
    }
    let mut chain: Vec<String> = vec![NODE_ENABLE.to_string(), EXEC_5075.to_string()];
    chain.extend(release_workflow_sequence());
    for patch in [
        FABRIC_TOKEN,
        BROKER_REFLEX,
        SERVICE_INTERFACE,
        NODE_PLAN_PRICING,
        SHIPPER_TOKEN_HASHES,
        DESK_OPERATIONS_STREAM,
        DESK_SHIPS_TO_FABRIC_DEV,
    ] {
        chain.push(patch.to_string());
    }
    let refs: Vec<&str> = chain.iter().map(String::as_str).collect();
    let release = Scratch::applying(&refs);

    let flag = |text: &str| {
        text.lines().any(|line| {
            let line = line.trim();
            line.starts_with("desk_ships_to_fabric") && line.ends_with("true")
        })
    };
    let dev = release.read("infrastructure/environments/dev/terraform.tfvars");
    assert!(flag(&dev), "dev does not set desk_ships_to_fabric = true");
    assert!(
        dev.contains("service_access = {"),
        "dev has no service_access: the shippers would be told the Fabric address, which the \
         brains' zones have no path to"
    );
    assert!(
        dev.contains("OWNER-FILLS-sha256-of-the-fastbrain-fabric-token"),
        "premise: the shippers' hashes are the owner's placeholders until release"
    );
    for environment in ["test", "stage", "prod"] {
        let text = release.read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            !text.lines().any(|line| {
                let line = line.trim_start();
                line.starts_with("desk_ships_to_fabric") || line.starts_with("service_access")
            }),
            "{environment} sets desk_ships_to_fabric or service_access, which only dev does"
        );
    }

    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let start = step
        .find("\n9a. **R12-FABRIC-1027")
        .expect("the release step registers the desk-ships patch after item 9");
    let end = step[start..]
        .find("\n10. ")
        .map_or(step.len(), |length| start + length);
    let entry = &step[start..end];
    assert!(
        step.find("\n9. **R12-FABRIC-1027")
            .is_some_and(|nine| nine < start)
    );
    for needed in [
        "wave1204-B130-R12-FABRIC-1027-desk-ships-to-fabric-dev-protected.patch",
        "wave1204-B130-R12-FABRIC-1027-service-interface-protected.patch",
        "wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch",
        "wave1204-B135-R12-LEDGER-5018-shipper-token-hashes-protected.patch",
        "wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch",
        "qip-fabric-token-desk-fastbrain",
        "qip-fabric-token-desk-deepbrain",
        "OWNER-FILLS",
        "scripts/post-deploy/fabric-service-clients.sh",
    ] {
        assert!(
            entry.contains(needed),
            "the release-step item does not name {needed}"
        );
    }
}

// --- Lane B130, decisions 33.517 and 33.518: the one node-side ledger read ----------

const NODE_LEDGER_READ: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-LEDGER-5018-node-ledger-read-apps.patch";
const JOURNAL_EXPORT_WALK: &str =
    "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch";

/// The node's read of the ledger applies after the journal-export walk and the
/// archive probe, in that order, because both edit the node's dispatch and the
/// read uses the probe's `fabric_link`. Applied, it adds three reads and no
/// fourth: the command's routes are an enum, its server name is verified by the
/// transport's own override, and it refuses a plaintext link. The release step
/// registers it as item 13 after the two it follows.
///
/// Mutation: apply the probe before the walk (the walk's dispatch hunk no longer
/// applies); delete the patch's test file; add a `Path(String)` read to the enum
/// text and the three-routes assertion fails; drop the refusal of a link that is
/// not mutual TLS.
#[test]
fn the_node_ledger_read_patch_follows_the_walk_and_the_probe_and_reads_three_routes_only() {
    if skipped_on_a_landed_release(
        "the_node_ledger_read_patch_follows_the_walk_and_the_probe_and_reads_three_routes_only",
    ) {
        return;
    }
    let mut chain: Vec<&str> = LEDGER_APPS_CHAIN[..6].to_vec();
    assert_eq!(
        chain[5], JOURNAL_EXPORT_WALK,
        "premise: the walk is the sixth ledger apps patch"
    );
    chain.push(NODE_PROBE_ARCHIVE);
    chain.push(NODE_LEDGER_READ);
    let release = Scratch::applying(&chain);
    let module = release.read("backend/crates/apps/qip-edge-node/src/ledger_read.rs");
    for needed in [
        "pub const TRIAL_BALANCE_PATH: &str = \"/api/v1/ledger/trial-balance\";",
        "pub const FILL_EVENTS_PATH: &str = \"/api/v1/ledger/fill-events\";",
        "pub const POSTINGS_PATH: &str = \"/api/v1/ledger/postings\";",
        ".send_as(&request, server_name)",
        "pub const READ_TIMEOUT: Duration = Duration::from_secs(10);",
    ] {
        assert!(module.contains(needed), "the read lost `{needed}`");
    }
    assert_eq!(
        module.matches("    TrialBalance,").count()
            + module.matches("    FillEvents,").count()
            + module.matches("    Postings(String),").count(),
        3,
        "the read enum is not exactly the three routes"
    );
    assert!(
        !module.contains("custody-halts") && !module.contains("Method::Post"),
        "the read reaches a write"
    );
    let main = release.read("backend/crates/apps/qip-edge-node/src/main.rs");
    assert!(main.contains("Some(\"ledger-read\") => ledger_read_command(&arguments[2..]),"));
    assert!(
        main.contains("the node's link is not mutual TLS, and the ledger is read over no other"),
        "the command no longer refuses a plaintext link"
    );
    assert!(
        main.contains("let (link, _issued) = fabric_link(config.deployment, &clock)?;"),
        "the command does not take the node's own certificate through the probe's link"
    );
    assert!(
        release
            .read("backend/crates/apps/qip-edge-node/tests/ledger_read.rs")
            .contains("fn nothing_else_can_be_read_and_the_write_route_is_unreachable")
    );

    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let at = step
        .find("\n13. **R12-LEDGER-5018 and R12-LEDGER-5014")
        .expect("the release step registers the node read as item 13");
    let entry = &step[at..step[at..].find("\n## ").map_or(step.len(), |n| at + n)];
    let walk = entry
        .find("journal-export-walk.patch")
        .expect("names the walk");
    let probe = entry
        .find("node-probe-archive-apps.patch")
        .expect("names the probe");
    assert!(walk < probe, "the entry lists the probe before the walk");
    for needed in [
        "wave1204-B130-R12-LEDGER-5018-node-ledger-read-apps.patch",
        "ledger_admitted_peers",
        "--uid=qip-node",
    ] {
        assert!(entry.contains(needed), "item 13 does not name {needed}");
    }
}

/// 33.517 forbids a key on an operator's machine, and a node's key is in its
/// memory: nothing the release asks a person to run may carry a certificate,
/// a key or a trust file to `curl`. Held on the release step, on the lineage
/// check's header and on both fetchers' text.
///
/// Mutation: put `curl --cert client.pem --key client.key` back in the lineage
/// check's header or the release step; add `--cert` to the receipt fetcher.
#[test]
fn nothing_the_release_asks_a_person_to_run_carries_a_certificate_to_curl() {
    let receipt = qip_acceptance::read(
        "docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5018-receipt-check.patch",
    );
    for (name, text) in [
        (
            "the release step",
            qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md"),
        ),
        (
            "the lineage check",
            qip_acceptance::read("scripts/game-day/ledger-lineage-check.mjs"),
        ),
        ("the receipt-check patch", receipt),
    ] {
        for forbidden in [
            "curl --cert",
            "--cert client",
            "client.pem",
            "client.key",
            "curl --cacert",
        ] {
            assert!(
                !text.contains(forbidden),
                "{name} still tells a person to hold a certificate: `{forbidden}`"
            );
        }
    }
}

const LEDGER_ACK_PEERS_APPS: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-LEDGER-5018-ledger-ack-peers-apps.patch";
const POSTINGS_SERVE_OPERATIONS: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-LEDGER-5018-postings-serve-operations-apps.patch";
const LEDGER_READ_PEERS: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-LEDGER-5018-ledger-read-peers-protected.patch";

/// Decision 33.519. The execution nodes are admitted to read the ledger only by a
/// patch that also gives the custody-halt acknowledgement a list of its own, and
/// only after the daemon patch that enforces the list. In the tree the read list
/// is qip-api alone. Applied in order, the root admits qip-api and the node to
/// read and names qip-api alone as the acknowledger, the module writes the
/// acknowledgement list under its own condition, and the daemon hands the list to
/// the read API; the release step orders the two patches and says the boundary is
/// intact.
///
/// Mutation: admit the nodes in the tree's `fabric.tf` (the first assertion
/// fails); name the node in `ledger_ack_peers` in the patch (the plan test and the
/// assertion fail); apply the module patch before the daemon patch (the daemon
/// patch's hunks no longer apply); delete the order sentence from the release step.
#[test]
fn the_nodes_join_the_ledger_read_list_only_with_the_acknowledgement_split() {
    if skipped_on_a_landed_release(
        "the_nodes_join_the_ledger_read_list_only_with_the_acknowledgement_split",
    ) {
        return;
    }
    let tree = qip_acceptance::read("infrastructure/terraform/fabric.tf");
    assert!(
        tree.contains(
            "ledger_admitted_peers = sort([for key, san in local.cas_san_of : san if key == \"api\"])"
        ) && !tree.contains("ledger_admitted_peers = sort([for key, san in local.cas_san_of : san if key == \"api\" || startswith(key, \"edge-node-\")])"),
        "the tree admits the execution nodes to the ledger's read list with no acknowledgement list"
    );
    let mut chain: Vec<&str> = vec![DESK_OPERATIONS_STREAM, PROBE_STREAM_FLAG];
    chain.extend(LEDGER_APPS_CHAIN);
    chain.extend([
        LEDGER_ACK_PEERS_APPS,
        LEDGER_OPERATIONS_PAIR,
        LEDGER_READ_PEERS,
    ]);
    let release = Scratch::applying(&chain);
    let root = release.read("infrastructure/terraform/fabric.tf");
    for needed in [
        "ledger_admitted_peers = sort([for key, san in local.cas_san_of : san if key == \"api\" || startswith(key, \"edge-node-\")])",
        "ledger_ack_peers = sort([for key, san in local.cas_san_of : san if key == \"api\"])",
        "ack_peers             = local.ledger_ack_peers",
    ] {
        assert!(root.contains(needed), "the root lost `{needed}`");
    }
    let template = release.read("infrastructure/terraform/modules/ledgerd/startup.sh.tftpl");
    assert!(template.contains(
        "QIP_LEDGER_ADMITTED_PEERS=${admitted_peers}\n%{ if ack_enabled ~}\nQIP_LEDGER_ACK_PEERS=${ack_peers}\n%{ endif ~}\n"
    ));
    let daemon = release.read("backend/crates/apps/qip-ledgerd/src/lib.rs");
    assert!(daemon.contains(".with_ack_peers(&config.ack_peers)"));
    let api = release.read("backend/crates/apps/qip-ledgerd/src/read_api.rs");
    assert!(api.contains("is admitted to read the ledger and not to acknowledge a custody halt"));
    assert!(
        release
            .read("backend/crates/apps/qip-ledgerd/src/config.rs")
            .contains("pub const ACK_PEERS: &str = \"QIP_LEDGER_ACK_PEERS\";")
    );

    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    let at = step
        .find("\n14. **Decision 33.519")
        .expect("the release step registers the split as item 14");
    let entry = &step[at..step[at..].find("\n## ").map_or(step.len(), |n| at + n)];
    let apps = entry
        .find("ledger-ack-peers-apps.patch")
        .expect("names the daemon patch");
    let module = entry
        .find("ledger-read-peers-protected.patch")
        .expect("names the module patch");
    assert!(
        apps < module,
        "the module patch is listed before the daemon patch"
    );
    for needed in [
        "paper-trading boundary is intact",
        "AutonomyLevel::deployable",
        "Determinism::Required",
        "no order path",
    ] {
        assert!(entry.contains(needed), "item 14 does not say `{needed}`");
    }
}

/// R12-GCP-8056 (reader r114). The second-region ADR draft's item 6 once said
/// the hub and spokes "stay unapplied" and the guard "does not move", which was
/// true while no record named a cost and false once the 8053 patch and the star
/// spokes exist. It must name the star's spokes, what they cost from the deploy
/// brief's cited price, that the cost fits decision 33.478's ceiling, that the
/// placement guard moves only through the 8053 patch, and that it supersedes
/// ADR 0711 decisions 1 to 3 for the star. The figures are checked against the
/// brief and the decision, so a changed price breaks this, not a reader.
///
/// Mutation: restore "The NCC hub and spokes stay unapplied" (or any "stay
/// unapplied" in item 6); change $219 or $386 in the draft; drop the 8053
/// patch's name or the supersession sentence; each fails.
#[test]
fn the_second_region_adr_draft_names_the_ncc_cost_the_8053_patch_relies_on() {
    let root = repository_root();
    let read = |relative: &str| std::fs::read_to_string(root.join(relative)).unwrap_or_default();
    let draft = read("docs/blueprint/lanes/wave1204-B85-adr-second-execution-node.md");
    let start = draft
        .find("6. **")
        .expect("premise: the draft has an item 6");
    let end = draft[start..]
        .find("\n## ")
        .map_or(draft.len(), |at| start + at);
    let item = draft[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    // The numbers the draft quotes are the brief's and the decision's.
    let brief = read("docs/blueprint/deploy-brief-2026-11-29.md");
    assert!(
        brief.contains("\"$0.10 per hour\"")
            && brief.contains("$73.00 per spoke")
            && brief.contains(
                "| Star hub: one center (engineering) and two edges (service, data) | 3 | $219 |"
            ),
        "premise: the brief's price line and the star's $219 are as the draft cites them"
    );
    let decisions = read("docs/blueprint/owner-decisions-2026-12-10.md");
    assert!(
        decisions.contains("The combined Network Connectivity Center ceiling is $386 a month"),
        "premise: decision 33.478 states the $386 ceiling"
    );
    assert_eq!(3 * 73, 219, "premise: three spokes at $73");

    for needle in [
        "$0.10 per hour",
        "$73.00 a month",
        "$219 a month",
        "deploy-brief-2026-11-29.md",
        "Network Connectivity Center",
        "33.478",
        "$386",
        "wave1204-B130-R12-GCP-8053-ncc-hubs-spokes-protected.patch",
        "moves only through the 8053 patch",
        "supersedes ADR 0711 decisions 1 to 3 for the star",
        "`engineering`",
        "`service`",
        "`data`",
    ] {
        assert!(
            item.contains(needle),
            "the second-region draft's item 6 does not say {needle:?}: {item}"
        );
    }
    assert!(
        !item.contains("stay unapplied") && !item.contains("does not move"),
        "item 6 still says the hub stays unapplied or the guard does not move: {item}"
    );
    // The patch it names exists, so the sentence points at something.
    assert!(
        root.join(
            "docs/blueprint/lanes/wave1204-B130-R12-GCP-8053-ncc-hubs-spokes-protected.patch"
        )
        .exists(),
        "the 8053 patch the draft relies on is not in the tree"
    );
}

const BROKER_PRODUCE_BY_IDENTITY: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-1027-broker-produce-by-identity-apps.patch";

/// Decision 33.520. The broker records `qip_event_fabric_produce_total{identity,
/// outcome}` from the identity the service authenticated, so the shippers' check
/// reads the broker. The patch applies with the daemon's other held patches in
/// either order (it touches the telemetry recorder and the one line in `record`),
/// records from `seen.identity` and nothing a caller supplies, and the release step
/// names it, its bounded label and the bake. The recording site in
/// `qip-streaming` and the metric name are in the tree.
///
/// Mutation: record under `seen.stream` instead of the identity; add a label to the
/// recorder; delete the release-step sentence.
#[test]
fn the_broker_produce_by_identity_patch_applies_with_the_daemon_patches_and_records_a_bounded_label()
 {
    if skipped_on_a_landed_release(
        "the_broker_produce_by_identity_patch_applies_with_the_daemon_patches_and_records_a_bounded_label",
    ) {
        return;
    }
    for order in [
        vec![
            BROKER_PRODUCE_BY_IDENTITY,
            DAEMON_SERVICE_LISTENER,
            DAEMON_PARTITION_BOUNDARY,
        ],
        vec![
            DAEMON_PARTITION_BOUNDARY,
            DAEMON_SERVICE_LISTENER,
            BROKER_PRODUCE_BY_IDENTITY,
        ],
    ] {
        let release = Scratch::applying(&order);
        let lib = release.read("backend/crates/apps/qip-fabricd/src/lib.rs");
        assert!(
            lib.contains("if let Some(identity) = &seen.identity {\n            self.telemetry.produce(identity, seen.outcome);\n        }"),
            "the broker does not record a produce under the authenticated identity"
        );
        let telemetry = release.read("backend/crates/apps/qip-fabricd/src/telemetry.rs");
        assert!(
            telemetry.contains("labels.insert(\"identity\".to_string(), identity.to_string());")
                && telemetry
                    .contains("labels.insert(\"outcome\".to_string(), outcome.to_string());")
                && telemetry.contains("self.metrics.count(names::EVENT_FABRIC_PRODUCE, labels);"),
            "the recorder is not identity and outcome"
        );
        assert_eq!(
            telemetry
                .matches("labels.insert(")
                .count()
                .saturating_sub(telemetry_label_inserts_without_the_patch()),
            2,
            "the recorder carries a label beyond identity and outcome"
        );
    }
    let step = qip_acceptance::read("docs/blueprint/lanes/wave1210-release-step.md");
    for needed in [
        "wave1204-B130-R12-FABRIC-1027-broker-produce-by-identity-apps.patch",
        "qip_event_fabric_produce_total{identity,outcome}",
        "the broker image is baked again",
        "which is not the same as nothing having shipped",
    ] {
        assert!(
            step.contains(needed),
            "the release step does not say `{needed}`"
        );
    }
}

/// How many `labels.insert(` the daemon's telemetry holds in the tree, so the test
/// above counts what the patch adds and not what was there.
fn telemetry_label_inserts_without_the_patch() -> usize {
    qip_acceptance::read("backend/crates/apps/qip-fabricd/src/telemetry.rs")
        .matches("labels.insert(")
        .count()
}

/// Decision 33.523 (3). The whole ledger patch chain applies, in the release step's
/// order, on a clean temporary tree, with `git apply --check` before each step: the
/// two stream patches the root reads, the seven ledger apps patches (the metrics
/// listener, the export job, cli-lineage, ledger-export, fill-events-route,
/// journal-export-walk, the operations-stream consumer), the archive probe, the node's
/// ledger-read, the acknowledgement split, the operations pair and the read peers.
/// `Scratch::applying` checks each patch against the tree the ones before it leave,
/// and names the one that stops, so a patch cut on a tree its predecessors do not
/// leave fails here and not at the release.
///
/// This replaces the name-presence proof of item 14's order, which held that two names
/// appeared in a paragraph and not that the patches apply in it. What this cannot
/// prove is that the result compiles: textual application is independent of order for
/// patches whose hunks do not touch, so the compile is held by a `cargo check` of
/// the applied tree, which the lane records.
///
/// Mutation: drop B27 from the chain (the consumer's hunks no longer apply); put the
/// probe before the walk (the walk's dispatch hunk is gone); drop the pair patch (the
/// read-peers hunks anchor on it).
#[test]
fn the_whole_ledger_patch_chain_applies_in_release_order_with_each_step_checked() {
    if skipped_on_a_landed_release(
        "the_whole_ledger_patch_chain_applies_in_release_order_with_each_step_checked",
    ) {
        return;
    }
    let mut chain: Vec<&str> = vec![DESK_OPERATIONS_STREAM, PROBE_STREAM_FLAG];
    chain.extend(LEDGER_APPS_CHAIN);
    chain.extend([
        NODE_PROBE_ARCHIVE,
        NODE_LEDGER_READ,
        LEDGER_ACK_PEERS_APPS,
        POSTINGS_SERVE_OPERATIONS,
        LEDGER_OPERATIONS_PAIR,
        LEDGER_READ_PEERS,
    ]);
    assert_eq!(chain.len(), 15, "premise: fifteen patches in the chain");
    let release = Scratch::applying(&chain);
    // The end state names every step's work.
    for (file, needed) in [
        (
            "backend/crates/apps/qip-ledgerd/src/config.rs",
            "pub const ACK_PEERS",
        ),
        (
            "backend/crates/apps/qip-ledgerd/src/config.rs",
            "pub const FABRIC_OPERATIONS_STREAM",
        ),
        (
            "backend/crates/apps/qip-ledgerd/src/read_api.rs",
            "self.store.operation_events()?",
        ),
        (
            "backend/crates/apps/qip-edge-node/src/ledger_read.rs",
            "pub const ALLOWED_PATHS",
        ),
        (
            "backend/crates/apps/qip-edge-node/src/probe.rs",
            "ARCHIVE_BOUND",
        ),
        (
            "infrastructure/terraform/modules/ledgerd/startup.sh.tftpl",
            "QIP_LEDGER_ACK_PEERS",
        ),
        (
            "infrastructure/terraform/main.tf",
            "ledger_read_address = local.ledger_read_address",
        ),
        (
            "infrastructure/terraform/modules/trust-zones/main.tf",
            "\"execution->ledger\"                    = [\"append\", \"read\"]",
        ),
    ] {
        assert!(
            release.read(file).contains(needed),
            "{file} lacks `{needed}` after the chain"
        );
    }
}

/// The four `variables.tf` tail appenders land in one order, each after the one
/// before it, and the chain a test builds from the last of them pulls in the
/// rest (decision 33.526). Each was cut against a tree without the others, so
/// three of the four failed on any tree holding the first; the failure was
/// found by an audit and not by a test, because nothing named the order.
///
/// Mutation: drop the `RESOURCE_LOCATIONS` entry from `tail_predecessors` for
/// the desk-operations patch, or put the notes flag after the scout VPC; the
/// chain stops applying or the order assertion fails.
#[test]
fn the_variables_tail_appenders_apply_in_one_order_and_the_last_pulls_in_the_rest() {
    let chain = with_tail_predecessors(&[DESK_OPERATIONS_STREAM]);
    assert_eq!(
        chain,
        [
            RESOURCE_LOCATIONS,
            PERIMETER_FIRST,
            NOTES_FLAG,
            SCOUT_VPC,
            DESK_OPERATIONS_STREAM
        ],
        "the desk-operations patch needs the tail appenders before it, in this order (the notes \
         flag brings the perimeter's first enable for its dev tfvars hunk)"
    );
    let release = Scratch::applying(&[DESK_OPERATIONS_STREAM]);
    let text = release.read("infrastructure/terraform/variables.tf");
    let positions: Vec<usize> = [
        "variable \"allowed_resource_locations\" {",
        "variable \"provenance_notes_exist\" {",
        "variable \"scout_vpc_enabled\" {",
        "variable \"desk_operations_stream\" {",
    ]
    .iter()
    .map(|declaration| {
        text.find(declaration)
            .unwrap_or_else(|| panic!("{declaration} is missing from the applied variables.tf"))
    })
    .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "the four declarations are out of order: {positions:?}"
    );
    // The dev tfvars tail: the perimeter's first enable, the notes flag and the
    // scout VPC line, in that order.
    let dev = Scratch::applying(&[SCOUT_VPC_TFVARS]);
    let tfvars = dev.read("infrastructure/environments/dev/terraform.tfvars");
    let first = tfvars
        .find("vpc_service_controls = {")
        .expect("the perimeter block");
    let scout = tfvars
        .find("scout_vpc_enabled")
        .expect("the scout VPC line");
    assert!(
        first < scout,
        "the scout VPC line must follow the perimeter block"
    );
}

/// The release chain a reader applied to the tree: the node's enablement, the
/// exec-5075 dev figures, the broker's dev block, and the peer-mesh patch that
/// moves ADR 0035's guard. Every helper scratch a suite test builds from that
/// tree must count a chain member as landed: the MESH patch edits neighboring
/// lines of the earlier patches' hunks, so their reverse no longer applies
/// alone while their added lines are still present.
///
/// Mutation: make `patch_added_lines_hold` always return false (or drop its
/// call in `Scratch::applying_in`); the first subset panics with "applies
/// neither forward nor in reverse". Mutate it to always return true: the
/// clean-tree tests (for example the broker patch test) read unpatched files
/// and fail.
#[test]
fn the_whole_suite_helpers_accept_a_tree_that_already_holds_the_chain() {
    let chain = [
        NODE_ENABLE,
        EXEC_5075,
        FABRIC_BROKER,
        FABRIC_TOKEN,
        BROKER_REFLEX,
        PEER_MESH,
    ];
    let root = repository_root();
    let tree = std::env::temp_dir().join(format!(
        "qip-chain-tree-{}-{}",
        std::process::id(),
        SCRATCHES.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&tree);
    std::fs::create_dir_all(&tree).expect("chain tree dir");
    assert!(git(&tree, &["init", "-q"]), "git init chain tree");
    let mut files = std::collections::BTreeSet::new();
    for patch in chain {
        let text = qip_acceptance::read(patch);
        for file in text.lines().filter_map(|line| line.strip_prefix("+++ b/")) {
            files.insert(file.split('\t').next().unwrap().to_string());
        }
    }
    for file in &files {
        let source = root.join(file);
        if source.is_file() {
            let target = tree.join(file);
            std::fs::create_dir_all(target.parent().expect("a parent")).expect("mkdir");
            std::fs::copy(&source, &target).expect("copy chain file");
        }
    }
    for patch in chain {
        let arg = root.join(patch).display().to_string();
        let text = std::fs::read_to_string(&arg).expect("read the chain patch");
        let landed = qip_acceptance::patch_added_lines_hold(&text, None, |file| {
            std::fs::read_to_string(tree.join(file)).ok()
        });
        if !landed {
            assert!(
                git(&tree, &["apply", &arg]),
                "premise: {patch} applies to the scratch chain tree"
            );
        }
    }
    let built =
        std::fs::read_to_string(tree.join("infrastructure/environments/dev/terraform.tfvars"))
            .expect("read the scratch chain tree tfvars");
    assert!(
        built.contains("event_fabric_broker = {") && built.contains("\"chicago-1\" = {"),
        "premise: the scratch chain tree holds the chain's broker block and second node"
    );
    let subsets: [&[&str]; 7] = [
        &chain[..],
        &chain[..1],
        &chain[1..2],
        &chain[..2],
        &chain[..3],
        &chain[..5],
        &chain[2..],
    ];
    for subset in subsets {
        let release = Scratch::applying_in(&tree, subset);
        let tfvars = release.read("infrastructure/environments/dev/terraform.tfvars");
        if subset.contains(&FABRIC_BROKER) {
            assert!(
                tfvars.contains("event_fabric_broker = {"),
                "the broker block is missing for {subset:?}"
            );
        }
        if subset.contains(&PEER_MESH) {
            assert!(
                tfvars.contains("\"chicago-1\" = {"),
                "the second dev node is missing for {subset:?}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&tree);
}

/// The broker's bake patch lives on the workflow sequence, not in the dev
/// tfvars chain: it applies after `wave1204-B20-R12-MODEL-10084-protected.patch`
/// adds `model-pack-publish.yml` to the policy's refused list, and before its
/// Envoy addendum. The whole sequence, bake included, applies on the tree.
///
/// Mutation: move the bake before the model-pack patch in the sequence — the
/// order assertion fails; drop the bake from the sequence — the test panics
/// naming it.
#[test]
fn the_broker_bake_applies_on_the_workflow_sequence_and_not_in_the_dev_chain() {
    let sequence = release_workflow_sequence();
    let bake = "docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-bake-protected.patch";
    let envoy = "docs/blueprint/lanes/wave1204-B133-R12-OBS-9146-broker-bake-envoy-protected.patch";
    let model = "docs/blueprint/lanes/wave1204-B20-R12-MODEL-10084-protected.patch";
    let at = |name: &str| {
        sequence
            .iter()
            .position(|patch| patch == name)
            .unwrap_or_else(|| panic!("the workflow sequence lacks {name}"))
    };
    assert!(
        at(model) < at(bake),
        "the broker bake is on the workflow sequence ahead of the model-pack patch that adds the policy entry it needs"
    );
    assert!(
        at(bake) < at(envoy),
        "the Envoy addendum is not after the broker bake it edits"
    );
    let refs: Vec<&str> = sequence.iter().map(String::as_str).collect();
    let release = Scratch::applying(&refs);
    let workflow = release.read(".github/workflows/image-broker.yml");
    assert!(
        workflow.contains("qip-fabricd"),
        "the applied broker bake workflow does not bake qip-fabricd"
    );
    let policy = release.read("scripts/agent-policy.json");
    assert!(
        policy.contains("\"image-broker.yml\""),
        "the applied policy does not refuse the broker bake workflow to agents"
    );
}

// --- decision 33.526: one committed release-patch order ---------------------

/// The sections of `docs/blueprint/release-patch-order.txt`, keyed by the
/// header between `# ===` and `===`. Every non-comment, non-blank line is a
/// patch path in the section it follows.
fn release_patch_order() -> std::collections::BTreeMap<String, Vec<String>> {
    let text = qip_acceptance::read("docs/blueprint/release-patch-order.txt");
    let mut sections: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    let mut current = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(header) = line
            .strip_prefix("# ===")
            .and_then(|s| s.strip_suffix("==="))
        {
            current = header.trim().to_string();
            sections.entry(current.clone()).or_default();
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        assert!(
            !current.is_empty(),
            "a patch line in release-patch-order.txt precedes every section: {line}"
        );
        sections
            .entry(current.clone())
            .or_default()
            .push(line.to_string());
    }
    sections
}

/// The SHA-256 of a patch's added and removed lines (not the file headers),
/// the digest decision 33.526 compares a re-cut against its original by.
fn patch_added_removed_digest(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| {
            (line.starts_with('+') && !line.starts_with("+++"))
                || (line.starts_with('-') && !line.starts_with("---"))
        })
        .collect();
    qip_core::sha256_hex(lines.join("\n").as_bytes())
}

struct ReleaseOrderScratch {
    dir: PathBuf,
    source: PathBuf,
}

impl Drop for ReleaseOrderScratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl ReleaseOrderScratch {
    fn new(root: &Path, patches: &[String]) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "qip-release-order-{}-{}",
            std::process::id(),
            SCRATCHES.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        assert!(git(&dir, &["init", "-q"]), "git init scratch");
        let mut files = std::collections::BTreeSet::new();
        for patch in patches {
            let text = std::fs::read_to_string(root.join(patch))
                .unwrap_or_else(|e| panic!("read {patch}: {e}"));
            for line in text.lines() {
                if let Some(file) = line.strip_prefix("+++ b/") {
                    files.insert(file.split('\t').next().unwrap_or(file).to_string());
                }
            }
        }
        for file in files {
            let source = root.join(&file);
            if source.is_file() {
                let target = dir.join(&file);
                std::fs::create_dir_all(target.parent().expect("a parent")).expect("mkdir");
                std::fs::copy(&source, &target).unwrap_or_else(|e| panic!("copy {file}: {e}"));
            }
        }
        Self {
            dir,
            source: root.to_path_buf(),
        }
    }

    fn read(&self, relative: &str) -> String {
        let scratch = self.dir.join(relative);
        let path = if scratch.exists() {
            scratch
        } else {
            self.source.join(relative)
        };
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    }
}

/// Decision 33.526: one committed order holds every release patch, and the
/// whole-release chain test applies it. The release-order section is applied
/// strictly in sequence to a scratch copy of the tree; every patch in the
/// waiting section must still fail at its position today, so a re-cut landing
/// without an update to the order file fails this test; every patch file in
/// `docs/blueprint/lanes` appears exactly once. The R12-CICD-10088 notes flag
/// is in the release order at its canonical position and its re-cut has the
/// same added and removed lines as the original (decision 33.526 item 4).
///
/// Mutation: move the notes flag after the scout-VPC patch or drop it from the
/// release order; remove a patch from the file; move a waiting patch into the
/// release order or make a waiting patch apply without updating the section.
#[test]
fn the_whole_release_patch_order_applies_and_every_lane_patch_appears_once() {
    if skipped_on_a_landed_release(
        "the_whole_release_patch_order_applies_and_every_lane_patch_appears_once",
    ) {
        return;
    }
    let root = repository_root();
    let sections = release_patch_order();
    let active = sections
        .get("release order")
        .expect("the order file has a release order section");
    let waiting = sections
        .get("waiting on a re-cut")
        .expect("the order file has a waiting-on-a-re-cut section");
    let in_tree = sections
        .get("already in the tree")
        .expect("the order file has an already-in-the-tree section");
    let superseded = sections
        .get("superseded")
        .expect("the order file has a superseded section");
    assert!(!active.is_empty(), "the release order is empty");
    assert!(!in_tree.is_empty(), "the landed section is empty");

    // Every patch file in the directory appears exactly once across the
    // sections, and every line names a file that exists.
    let mut seen: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for patch in active
        .iter()
        .chain(waiting)
        .chain(in_tree)
        .chain(superseded)
    {
        assert!(
            root.join(patch).is_file(),
            "release-patch-order.txt names a patch that is not in the tree: {patch}"
        );
        *seen.entry(patch.clone()).or_default() += 1;
    }
    for (patch, count) in &seen {
        assert_eq!(
            *count, 1,
            "{patch} is listed {count} times in release-patch-order.txt"
        );
    }
    for entry in std::fs::read_dir(root.join("docs/blueprint/lanes"))
        .expect("lanes directory")
        .flatten()
    {
        let path = entry.path();
        if path.extension().is_none_or(|ext| ext != "patch") {
            continue;
        }
        let relative = format!(
            "docs/blueprint/lanes/{}",
            path.file_name().expect("name").to_string_lossy()
        );
        assert!(
            seen.contains_key(&relative),
            "{relative} is not listed in docs/blueprint/release-patch-order.txt"
        );
    }

    // R12-CICD-10088: the re-cut notes flag is in the release order after the
    // root variable it anchors on and the perimeter's first enable, before the
    // scout-VPC and desk-operations tail appenders, and its added and removed
    // lines are byte-identical to the original's.
    let notes = "docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-notes-flag.patch";
    let at = |needle: &str| {
        active
            .iter()
            .position(|patch| patch == needle)
            .unwrap_or_else(|| panic!("release order lacks {needle}"))
    };
    let notes_at = at(notes);
    assert!(
        at(RESOURCE_LOCATIONS) < notes_at,
        "notes flag is before GOV-10004"
    );
    assert!(
        at(PERIMETER_FIRST) < notes_at,
        "notes flag is before SEC-9129's first enable"
    );
    assert!(notes_at < at(SCOUT_VPC), "notes flag is after scout-VPC");
    assert!(
        notes_at < at(SCOUT_VPC_TFVARS),
        "notes flag is after scout-vpc-dev-tfvars"
    );
    assert!(
        notes_at < at(DESK_OPERATIONS_STREAM),
        "notes flag is after desk-operations"
    );
    assert_eq!(
        patch_added_removed_digest(&qip_acceptance::read(notes)),
        "e41d474f413013c531e65c3321e9f056b93f9f8213a2b8e6436c24ee1b3e0ba8",
        "the notes-flag patch's added and removed lines changed, not only its anchors"
    );

    // The whole release order applies, first patch to last, on a scratch copy.
    let release = ReleaseOrderScratch::new(&root, active);
    for patch in active {
        let argument = root.join(patch).display().to_string();
        assert!(
            git(&release.dir, &["apply", "--check", &argument]),
            "{patch} does not apply at its position in release-patch-order.txt; an earlier patch \
             moved or this patch needs a re-cut"
        );
        assert!(git(&release.dir, &["apply", &argument]), "applying {patch}");
    }
    assert!(
        release
            .read("infrastructure/terraform/variables.tf")
            .contains("variable \"provenance_notes_exist\" {"),
        "the whole chain does not apply the provenance-notes flag"
    );
    assert!(
        release
            .read("infrastructure/terraform/main.tf")
            .contains("provenance_notes_exist = var.provenance_notes_exist"),
        "the whole chain does not pass provenance_notes_exist to the module"
    );
    assert!(
        release
            .read("infrastructure/environments/dev/terraform.tfvars")
            .contains("provenance_notes_exist = true"),
        "the whole chain does not turn the notes flag on in dev alone"
    );

    // Premise of the waiting section: each patch waiting on a re-cut fails at
    // its canonical position today. If one starts applying, the re-cut landed
    // and the order file must be updated.
    for patch in waiting {
        let argument = root.join(patch).display().to_string();
        assert!(
            !git(&release.dir, &["apply", "--check", &argument]),
            "{patch} now applies after the release order: a re-cut landed, so move it into the \
             release-order section and check its added and removed lines"
        );
    }
}

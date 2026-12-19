//! R12-CAPITAL-4086, decision 33.342: the protected patch that turns qip-api's
//! ledger reads on in dev, and the command that fills its one open field.
//!
//! The patch is written now and applied at release, after decision 33.17's
//! ledgerd patch, because a manifest on main is a deployment once Argo CD
//! syncs it. Its one open field is the directory qip-api's copy of the CA
//! Service pool's certificates is mounted under: named by the certificates'
//! own bytes (ADR 0245), which exist only once the pool is applied. Three
//! properties, each proven here rather than asserted in prose:
//!
//! 1. the patch applies on top of the ledgerd patch;
//! 2. the directory placeholder is the only field it leaves for a person,
//!    at both the places the manifest names it, and nothing else in it says
//!    OWNER FILLS;
//! 3. `scripts/ledger-trust-roots-dir.sh` fills it from a certificate file,
//!    with the name modules/cloudrun gives that file (the first sixteen hex
//!    characters of the SHA-256 of its hex SHA-256), so the mount and the
//!    path Terraform publishes agree; the filled patch still applies; and
//!    the script refuses to fill twice or to fill from something that holds
//!    no certificate.
//!
//! Mutations: change the script's derivation to hash the certificates once
//! (the expected-directory assertion fails); add a second OWNER FILLS field
//! to the patch (the sole-field assertion fails); drop the placeholder from
//! the volume mount (the both-places assertion fails).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

const LEDGERD: &str = "docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch";
const FLIP: &str =
    "docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-ledger-reads-protected.patch";
const SCRIPT: &str = "scripts/ledger-trust-roots-dir.sh";
/// R12-FABRIC-10077's seed-list patch, which extends the `owner_supplied` line
/// the seed-list patch below writes. On a tree where the release has landed it
/// sits on top of that one.
const KEYED_SEED_LIST: &str =
    "docs/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-seed-list-protected.patch";
const PLACEHOLDER: &str = "OWNER-FILLS-ledger-trust-roots-dir";
const ROOTS: &str = "-----BEGIN CERTIFICATE-----\nMIIBfixture\n-----END CERTIFICATE-----\n";

fn root() -> PathBuf {
    qip_acceptance::repository_root()
}

fn git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// A scratch repository holding the files the two patches touch, as the
/// tree has them, with the ledgerd patch applied and committed.
fn scratch(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "qip-ledger-reads-flip-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(
        git(&dir, &["init", "-q"]),
        "premise: git initialises a scratch"
    );
    for patch in [LEDGERD, FLIP] {
        let text = std::fs::read_to_string(root().join(patch)).unwrap();
        for file in text.lines().filter_map(|line| line.strip_prefix("+++ b/")) {
            let file = file.split('\t').next().unwrap();
            let target = dir.join(file);
            if target.exists() {
                continue;
            }
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(root().join(file), &target).unwrap();
        }
    }
    let ledgerd = root().join(LEDGERD);
    assert!(
        git(&dir, &["apply", &ledgerd.display().to_string()]),
        "premise: the 33.17 ledgerd patch applies to the tree"
    );
    dir
}

fn fill(roots: &Path, patch: Option<&Path>) -> std::process::Output {
    let mut command = Command::new("bash");
    command.arg(root().join(SCRIPT)).arg(roots);
    if let Some(patch) = patch {
        command.arg(patch);
    }
    command.output().unwrap()
}

#[test]
fn the_flip_patch_applies_after_the_ledgerd_patch_and_leaves_only_the_roots_directory_open() {
    let dir = scratch("apply");
    let flip = root().join(FLIP);
    assert!(
        git(&dir, &["apply", "--check", &flip.display().to_string()]),
        "the flip patch does not apply after the 33.17 ledgerd patch"
    );
    let text = std::fs::read_to_string(&flip).unwrap();
    let open: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with('+') && line.contains("OWNER-FILLS"))
        .collect();
    assert!(
        open.iter().all(|line| line.contains(PLACEHOLDER))
            && open
                .iter()
                .filter(|line| line.contains(PLACEHOLDER))
                .count()
                == open.len(),
        "the flip patch leaves a field other than the roots directory open: {open:#?}"
    );
    assert_eq!(
        open.len(),
        2,
        "the roots directory is not named at both the env value and the mount path: {open:#?}"
    );
    assert!(
        open.iter()
            .any(|line| line.contains("value: /etc/qip/") && line.ends_with("/tls-trust-roots.pem"))
            && open
                .iter()
                .any(|line| line.contains("mountPath: /etc/qip/")),
        "{open:#?}"
    );
    // The switch and the path ride the same patch, so the manifest never
    // names a link Terraform has not been told to build.
    assert!(
        text.lines().any(|line| line == "+api_reads_ledger = true"),
        "the flip patch does not turn the switch on"
    );
}

#[test]
fn the_release_command_fills_the_directory_from_the_certificates_and_the_filled_patch_applies() {
    let dir = scratch("fill");
    let roots = dir.join("roots.pem");
    std::fs::write(&roots, ROOTS).unwrap();

    // The name modules/cloudrun gives the file: sha256 of its hex sha256.
    let digest = qip_core::sha256_hex(ROOTS.as_bytes());
    let expected = qip_core::sha256_hex(digest.as_bytes())[..16].to_string();
    let named = fill(&roots, None);
    assert!(
        named.status.success(),
        "{}",
        String::from_utf8_lossy(&named.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&named.stdout).trim(),
        expected,
        "the script names the roots' directory differently from Terraform"
    );

    let filled = fill(&roots, Some(&root().join(FLIP)));
    assert!(
        filled.status.success(),
        "{}",
        String::from_utf8_lossy(&filled.stderr)
    );
    let text = String::from_utf8(filled.stdout).unwrap();
    assert!(
        !text.contains(PLACEHOLDER),
        "a placeholder survived the fill"
    );
    assert!(
        text.contains(&format!("value: /etc/qip/{expected}/tls-trust-roots.pem"))
            && text.contains(&format!("mountPath: /etc/qip/{expected}")),
        "the fill did not put the derived directory at both places"
    );
    let filled_path = dir.join("filled.patch");
    std::fs::write(&filled_path, &text).unwrap();
    assert!(
        git(&dir, &["apply", &filled_path.display().to_string()]),
        "the filled patch does not apply"
    );

    // Refusals: a patch already filled, and a file holding no certificate.
    let twice = fill(&roots, Some(&filled_path));
    assert!(!twice.status.success(), "the script filled a patch twice");
    let empty = dir.join("empty.pem");
    std::fs::write(&empty, "not a certificate\n").unwrap();
    assert!(
        !fill(&empty, None).status.success(),
        "the script named a directory from something that holds no certificate"
    );
}

const ENABLE_SPANNER: &str =
    "docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-enable-spanner-protected.patch";
const OWNER_SUPPLIED: &str =
    "docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-infra-owner-supplied-protected.patch";
const DEV_TFVARS: &str = "infrastructure/environments/dev/terraform.tfvars";
const DEV_API: &str = "infrastructure/gitops/envs/dev/api.yaml";
const INFRA_WORKFLOW: &str = ".github/workflows/infra.yml";

/// The register's release order, one entry per release step:
/// 1. 33.170's enable-spanner patch;
/// 2. 33.17's ledgerd patch;
/// 3. the flip, filled by `scripts/ledger-trust-roots-dir.sh`, applied
///    together with the seed-list patch that puts `qip-ledger-trust-roots`
///    on `owner_supplied`.
const RELEASE_ORDER: [&[&str]; 3] = [&[ENABLE_SPANNER], &[LEDGERD], &[FLIP, OWNER_SUPPLIED]];

/// What must hold after every release step, read off the scratch tree. The
/// patches touch different lines and apply in any order, so applying them
/// proves nothing about the order. These are the constraints the order
/// exists for:
/// - `api_reads_ledger = true` is refused at plan without a declared
///   ledger (`api-ledger-reads.tf`);
/// - the ledger runs on Spanner;
/// - a manifest naming the roots slot fails the gitops suite unless the
///   seed step lists it.
fn violations(dir: &Path) -> Vec<String> {
    let read = |file: &str| {
        std::fs::read_to_string(dir.join(file))
            .unwrap_or_default()
            .lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
    };
    let tfvars = read(DEV_TFVARS);
    let has = |line: &str| tfvars.iter().any(|held| held == line);
    let spanner = has("enable_spanner = true");
    let ledger = has("ledgerd = {");
    let reads = has("api_reads_ledger = true");
    let mut found = Vec::new();
    if reads && !ledger {
        found.push("api_reads_ledger is on with no ledger declared".to_string());
    }
    if ledger && !spanner {
        found.push("a ledger is declared with Spanner off".to_string());
    }
    let mounts_roots = read(DEV_API)
        .iter()
        .any(|line| line.contains("qip-ledger-trust-roots-dev"));
    let seeds_roots = read(INFRA_WORKFLOW)
        .iter()
        .any(|line| line.contains("qip-ledger-trust-roots"));
    if mounts_roots && !seeds_roots {
        found.push("api.yaml mounts the roots slot and the seed step does not list it".to_string());
    }
    found
}

/// Apply `steps` in order on a fresh scratch copy of every file the four
/// patches touch, the flip filled from [`ROOTS`] first. Returns, per step,
/// whether every patch applied and what [`violations`] found after it.
fn apply_in_order(label: &str, steps: &[&[&str]]) -> Vec<(bool, Vec<String>)> {
    let dir = std::env::temp_dir().join(format!(
        "qip-ledger-reads-order-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(
        git(&dir, &["init", "-q"]),
        "premise: git initialises a scratch"
    );
    for patch in RELEASE_ORDER.iter().flat_map(|step| step.iter()) {
        let text = std::fs::read_to_string(root().join(patch)).unwrap();
        for file in text.lines().filter_map(|line| line.strip_prefix("+++ b/")) {
            let file = file.split('\t').next().unwrap();
            let target = dir.join(file);
            if target.exists() {
                continue;
            }
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(root().join(file), &target).unwrap();
        }
    }
    // The files above are the tree's. Where the release has landed they hold
    // the patches this test applies, and the one that extends the seed list on
    // top of them, so the seed-list patch applied in order below would find its
    // line already written by a later patch and not apply. Unwind what the
    // tree holds, last first, so every step below is applied forward in the
    // order the release step gives. On a tree the release has not reached
    // none of these reverses and nothing changes.
    for patch in std::iter::once(&KEYED_SEED_LIST).chain(
        RELEASE_ORDER
            .iter()
            .rev()
            .flat_map(|step| step.iter().rev()),
    ) {
        let path = root().join(patch).display().to_string();
        if git(&dir, &["apply", "--check", "-R", &path]) {
            assert!(git(&dir, &["apply", "-R", &path]), "reversing {patch}");
        }
    }
    let roots = dir.join("roots.pem");
    std::fs::write(&roots, ROOTS).unwrap();
    let filled = fill(&roots, Some(&root().join(FLIP)));
    assert!(filled.status.success(), "premise: the flip fills");
    let filled_path = dir.join("filled.patch");
    std::fs::write(&filled_path, &filled.stdout).unwrap();
    let mut report = Vec::new();
    for step in steps {
        let applied = step.iter().all(|patch| {
            let path = if *patch == FLIP {
                filled_path.clone()
            } else {
                root().join(patch)
            };
            git(&dir, &["apply", &path.display().to_string()])
        });
        report.push((applied, violations(&dir)));
    }
    let _ = std::fs::remove_dir_all(&dir);
    report
}

/// Reader r69: the filled flip patch and the seed-list patch apply on a
/// tree with the 33.17 ledgerd patch and the 33.170 enable-spanner patch
/// already applied, in the register's release order, and no step leaves
/// the tree in a state a plan or the gitops suite refuses.
///
/// Premise: the release in reverse order still applies and does leave a
/// violation. Without it, an invariant that could never fire would pass
/// any order.
///
/// Mutations of the ordering, each in [`RELEASE_ORDER`] and restored
/// byte-for-byte:
/// - the ledgerd patch before enable-spanner: a ledger is declared with
///   Spanner off;
/// - the flip step before the ledgerd patch: api_reads_ledger is on with no
///   ledger;
/// - the seed-list patch split into a step after the flip: the manifest
///   mounts a slot the seed step does not list.
#[test]
fn the_flip_and_seed_list_patches_apply_after_the_ledgerd_and_spanner_patches_in_release_order() {
    let reversed: Vec<&[&str]> = RELEASE_ORDER.iter().rev().copied().collect();
    let backwards = apply_in_order("reversed", &reversed);
    assert!(
        backwards.iter().all(|(applied, _)| *applied)
            && backwards.iter().any(|(_, found)| !found.is_empty()),
        "premise: the patches apply in reverse too, and the invariants catch that order: \
         {backwards:?}"
    );
    let release = apply_in_order("release", &RELEASE_ORDER);
    assert_eq!(
        release.len(),
        RELEASE_ORDER.len(),
        "premise: every release step ran"
    );
    for (step, (applied, found)) in release.iter().enumerate() {
        assert!(applied, "release step {} does not apply", step + 1);
        assert!(
            found.is_empty(),
            "release step {} leaves the tree refused: {found:?}",
            step + 1
        );
    }
}

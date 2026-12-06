// CICD-102 / R12-CICD-8030: desired state is updated only with attested
// artifacts, and a tag-only reference is refused.
//
// These tests run `scripts/validate-attestations.sh` itself, from a fixture
// root, and read the Binary Authorization policy the attestation requirement
// lives in. The suite this replaced asserted `contains("sha256:")` on a string
// literal it had just written, so it passed with the script deleted.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .unwrap_or_else(|| panic!("repository root four levels above the crate"))
        .to_path_buf()
}

const DIGEST: &str = "sha256:14fd83be4ed0357212723e9248edec0a4e7d105623ccece040014e454ae39175";

/// Runs the script from `root`; returns (success, combined output).
fn run_script(root: &Path) -> (bool, String) {
    let out = Command::new("bash")
        .arg(repo_root().join("scripts/validate-attestations.sh"))
        .current_dir(root)
        .output()
        .unwrap_or_else(|error| panic!("bash runs the script: {error}"));
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

/// A fixture root holding one environment kustomization with `images`.
fn fixture(tag: &str, images: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("qip-cicd102-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("infrastructure/gitops/envs/dev");
    fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("fixture dir: {error}"));
    fs::write(
        dir.join("kustomization.yaml"),
        format!("resources:\n- api.yaml\nimages:\n{images}"),
    )
    .unwrap_or_else(|error| panic!("fixture file: {error}"));
    root
}

fn entry(extra: &str) -> String {
    format!("- name: qip-api\n  newName: us-east4-docker.pkg.dev/p/r/qip-api\n{extra}")
}

#[test]
fn the_committed_gitops_tree_passes_and_the_script_really_read_every_environment() {
    let (ok, text) = run_script(&repo_root());
    assert!(ok, "the committed tree fails its own check:\n{text}");
    for env in ["dev", "test", "stage", "prod"] {
        let needle = format!("envs/{env}/kustomization.yaml: ");
        assert!(
            text.lines()
                .filter(|l| l.contains(&needle) && l.starts_with('✓'))
                .count()
                >= 3,
            "premise: the script read fewer than three images in {env}; a scan that sees \
             nothing passes:\n{text}"
        );
    }
}

#[test]
fn a_pinned_digest_is_admitted_and_so_is_the_to_pin_placeholder() {
    let root = fixture(
        "ok",
        &format!(
            "{}{}",
            entry(&format!("  digest: {DIGEST}\n")),
            entry("  digest: TO-PIN\n")
        ),
    );
    let (ok, text) = run_script(&root);
    assert!(ok, "a pinned digest and TO-PIN must pass:\n{text}");
    assert!(text.contains("digest has valid format"), "premise: {text}");
    assert!(text.contains("TO-PIN marker allowed"), "premise: {text}");
}

#[test]
fn a_tag_only_reference_is_refused() {
    let root = fixture("tagonly", &entry("  newTag: v1.2.3\n"));
    let (ok, text) = run_script(&root);
    assert!(!ok, "a tag-only image passed:\n{text}");
    assert!(
        text.contains("names a tag"),
        "refused for the wrong reason: {text}"
    );
    assert!(
        text.contains("no digest"),
        "refused for the wrong reason: {text}"
    );
}

#[test]
fn a_quoted_tag_beside_a_digest_is_still_refused() {
    // Evasion tried against the guard first: the tag quoted, and placed after
    // a good digest. The earlier script matched only lines that already read
    // as a good digest, so neither was ever seen.
    let root = fixture(
        "tagplus",
        &entry(&format!("  digest: {DIGEST}\n  newTag: \"latest\"\n")),
    );
    let (ok, text) = run_script(&root);
    assert!(!ok, "a mutable tag beside a digest passed:\n{text}");
    assert!(text.contains("names a tag (newTag: latest)"), "{text}");
}

#[test]
fn an_entry_with_no_digest_line_at_all_is_refused() {
    let root = fixture("nodigest", &entry(""));
    let (ok, text) = run_script(&root);
    assert!(!ok, "an image with no digest passed:\n{text}");
    assert!(text.contains("has no digest"), "{text}");
}

#[test]
fn a_malformed_or_quoted_malformed_digest_is_refused() {
    for (tag, digest) in [
        ("short", "sha256:abc123"),
        ("quoted", "\"invalid-digest\""),
        (
            "upper",
            "sha256:14FD83BE4ED0357212723E9248EDEC0A4E7D105623CCECE040014E454AE39175",
        ),
    ] {
        let root = fixture(tag, &entry(&format!("  digest: {digest}\n")));
        let (ok, text) = run_script(&root);
        assert!(!ok, "digest `{digest}` passed:\n{text}");
        assert!(text.contains("invalid digest"), "{digest}: {text}");
    }
}

#[test]
fn one_bad_image_among_good_ones_fails_the_whole_run() {
    let images = format!(
        "{}{}{}",
        entry(&format!("  digest: {DIGEST}\n")),
        entry("  newTag: v1\n"),
        entry(&format!("  digest: {DIGEST}\n")),
    );
    let (ok, text) = run_script(&fixture("mixed", &images));
    assert!(!ok, "{text}");
    assert!(
        text.matches("✓").count() == 2 && text.matches("✗").count() == 2,
        "{text}"
    );
}

#[test]
fn binary_authorization_requires_an_attestation_and_blocks_rather_than_logs() {
    let main = fs::read_to_string(
        repo_root().join("infrastructure/terraform/modules/binaryauthorization/main.tf"),
    )
    .expect("the policy module");
    let start = main
        .find("default_admission_rule {")
        .expect("premise: the policy declares a default admission rule");
    let rule = &main[start
        ..main[start..]
            .find("}\n")
            .map(|i| start + i)
            .expect("rule closes")];
    assert!(
        rule.contains("evaluation_mode         = \"REQUIRE_ATTESTATION\""),
        "the default rule does not require an attestation: {rule}"
    );
    assert!(
        rule.contains("enforcement_mode        = \"ENFORCED_BLOCK_AND_AUDIT_LOG\""),
        "the default rule logs instead of blocking: {rule}"
    );
    assert!(rule.contains("require_attestations_by"), "{rule}");
}

#[test]
fn the_signing_step_attests_a_digest_read_back_from_the_registry_never_a_tag() {
    // Binary Authorization evaluates the digest a revision asks for, so an
    // attestation of a tag attests nothing. The step must read the digest
    // back and sign `binary@digest`.
    let workflow =
        fs::read_to_string(repo_root().join(".github/workflows/deploy.yml")).expect("deploy.yml");
    let code: Vec<&str> = workflow
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    let code = code.join("\n");
    assert!(
        code.contains("--format='value(image_summary.digest)'"),
        "premise: the pipeline reads digests back from the registry"
    );
    assert!(
        code.contains("image=\"${prefix}/${{ matrix.binary }}@${digest}\""),
        "the signing step no longer names the image by `@${{digest}}`"
    );
}

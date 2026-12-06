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

/// A fixture root holding one bootstrap overlay kustomization with `images`.
fn bootstrap_fixture(tag: &str, images: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("qip-cicd102-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("infrastructure/gitops/bootstrap/argocd/overlays/dev");
    fs::create_dir_all(&dir).unwrap_or_else(|error| panic!("fixture dir: {error}"));
    fs::write(
        dir.join("kustomization.yaml"),
        format!("resources:\n- ../../base\nimages:\n{images}"),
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
        (
            "longer",
            "sha256:14fd83be4ed0357212723e9248edec0a4e7d105623ccece040014e454ae391750",
        ),
        (
            "suffix",
            "sha256:14fd83be4ed0357212723e9248edec0a4e7d105623ccece040014e454ae39175garbage",
        ),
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

/// The text of one workflow step, from its `- name:` line to the next step,
/// with whole-line comments and trailing ` # ...` comments removed so a
/// comment quoting the right code cannot satisfy an assertion about the code.
fn step_code(workflow: &str, name: &str) -> String {
    let header = format!("- name: {name}");
    let start = workflow
        .find(&header)
        .unwrap_or_else(|| panic!("premise: deploy.yml has a step named `{name}`"));
    let rest = &workflow[start + header.len()..];
    let end = rest.find("\n      - name:").unwrap_or(rest.len());
    rest[..end]
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(|l| match l.find(" #") {
            Some(i) => l[..i].trim_end(),
            None => l,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_signing_step_attests_a_digest_read_back_from_the_registry_never_a_tag() {
    // Binary Authorization evaluates the digest a revision asks for, so an
    // attestation of a tag attests nothing. The step must read the digest
    // back and sign `binary@digest`. Both are asserted inside the signing
    // step itself: the read-back also appears in the provenance step, so a
    // whole-file search passed with the signing step signing a tag.
    let workflow =
        fs::read_to_string(repo_root().join(".github/workflows/deploy.yml")).expect("deploy.yml");
    let step = step_code(&workflow, "sign the pushed image");
    assert!(
        step.contains("--format='value(image_summary.digest)'"),
        "the signing step does not read the digest back from the registry:\n{step}"
    );
    assert!(
        step.lines()
            .any(|l| l.trim() == "image=\"${prefix}/${{ matrix.binary }}@${digest}\""),
        "the signing step no longer names the image by `@${{digest}}`:\n{step}"
    );
    assert!(
        step.contains("--artifact-url \"${image}\"") && step.contains("sign-and-create"),
        "the signing step does not sign the `image` it built:\n{step}"
    );
}

#[test]
fn a_comment_quoting_the_signing_line_does_not_stand_in_for_the_line() {
    // Evasion tried against the assertion first: a signing step that signs a
    // tag but carries the digest form in a trailing comment.
    let wf = "      - name: sign the pushed image\n        run: |\n          image=\"${prefix}/x:${SHA}\" # image=\"${prefix}/${{ matrix.binary }}@${digest}\"\n      - name: next\n";
    let step = step_code(wf, "sign the pushed image");
    assert!(
        step.contains("image=\"${prefix}/x:${SHA}\""),
        "premise: {step}"
    );
    assert!(!step.contains("@${digest}"), "comment survived: {step}");
}

#[test]
fn the_binary_authorization_exemption_list_stays_bound_to_its_validated_variable() {
    // The exemption is the one way an image runs unsigned. The block must
    // iterate `var.exempt_image_patterns` (whose validation refuses a match-all
    // pattern) and that variable must default to empty; a literal wildcard in
    // the `for_each` would exempt everything with the validation bypassed.
    let main = fs::read_to_string(
        repo_root().join("infrastructure/terraform/modules/binaryauthorization/main.tf"),
    )
    .expect("policy module");
    let vars = fs::read_to_string(
        repo_root().join("infrastructure/terraform/modules/binaryauthorization/variables.tf"),
    )
    .expect("policy variables");
    let at = main
        .find("dynamic \"admission_whitelist_patterns\"")
        .expect("premise: the exemption block exists");
    let block = &main[at..main[at..]
        .find("\n  }\n")
        .map(|i| at + i)
        .expect("block closes")];
    assert!(
        block
            .lines()
            .any(|l| l.trim() == "for_each = toset(var.exempt_image_patterns)"),
        "the exemption block is not bound to var.exempt_image_patterns:\n{block}"
    );
    let v = vars
        .find("variable \"exempt_image_patterns\"")
        .expect("premise: the variable exists");
    let var = &vars[v..];
    let var = &var[..var.find("\nvariable ").unwrap_or(var.len())];
    assert!(
        var.contains("default     = []"),
        "exemptions no longer default empty:\n{var}"
    );
    assert!(
        var.contains("!contains([\"*\", \"**\", \"*/*\", \"*/**\"], trimspace(pattern))"),
        "the match-all refusal is gone:\n{var}"
    );
}

#[test]
fn an_image_list_indented_under_images_is_read_like_one_in_column_zero() {
    // Evasion tried first: `  - name:` entries were never matched, so a
    // tag-only image under an indented list passed.
    let indent = |body: &str| body.lines().map(|l| format!("  {l}\n")).collect::<String>();
    let (ok, text) = run_script(&fixture("ind-tag", &indent(&entry("  newTag: v9\n"))));
    assert!(!ok, "an indented tag-only image passed:\n{text}");
    assert!(
        text.contains("names a tag") && text.contains("no digest"),
        "{text}"
    );
    let (ok, text) = run_script(&fixture(
        "ind-ok",
        &indent(&entry(&format!("  digest: {DIGEST}\n"))),
    ));
    assert!(ok, "premise: an indented pinned image passes:\n{text}");
    assert!(
        text.contains("digest has valid format"),
        "premise: it was read: {text}"
    );
    let (ok, text) = run_script(&fixture("ind-nodigest", &indent(&entry(""))));
    assert!(!ok && text.contains("has no digest"), "{text}");
}

#[test]
fn a_flow_style_image_entry_is_refused_because_it_cannot_be_read() {
    let (ok, text) = run_script(&fixture("flow", "- {name: qip-api, newTag: v1}\n"));
    assert!(!ok, "a flow-style tag-only image passed:\n{text}");
    assert!(text.contains("flow-style image entry"), "{text}");
}

#[test]
fn only_the_exact_to_pin_marker_is_a_placeholder() {
    for (tag, digest) in [
        ("lower", "to-pin"),
        ("suffix", "TO-PIN-later"),
        ("prefix", "TO-PINNED"),
        ("space", "TO-PIN x"),
        ("empty", "\"\""),
    ] {
        let (ok, text) = run_script(&fixture(
            &format!("pin-{tag}"),
            &entry(&format!("  digest: {digest}\n")),
        ));
        assert!(!ok, "near-miss `{digest}` passed:\n{text}");
        assert!(!text.contains("TO-PIN marker allowed"), "{digest}: {text}");
    }
    let (ok, text) = run_script(&fixture(
        "pin-quoted",
        &entry("  digest: \"TO-PIN\"  # unbuilt\n"),
    ));
    assert!(
        ok,
        "premise: the exact marker passes, quoted and commented:\n{text}"
    );
}

#[test]
fn a_trailing_comment_on_a_digest_or_tag_line_is_not_part_of_its_value() {
    let (ok, text) = run_script(&fixture(
        "cmt-ok",
        &entry(&format!("  digest: {DIGEST}   # attested by deploy\n")),
    ));
    assert!(ok, "a commented pinned digest must pass:\n{text}");
    let (ok, text) = run_script(&fixture(
        "cmt-tag",
        &entry(&format!("  digest: {DIGEST}\n  newTag: v1 # pinned\n")),
    ));
    assert!(!ok && text.contains("names a tag (newTag: v1)"), "{text}");
}

#[test]
fn a_tag_only_image_in_a_bootstrap_overlay_is_refused_and_a_pinned_one_passes() {
    // The bootstrap overlays pin the controllers the control plane runs; a
    // scan of the environments alone left them unread.
    let (ok, text) = run_script(&bootstrap_fixture(
        "bs-ok",
        &entry(&format!("  digest: {DIGEST}\n")),
    ));
    assert!(ok, "premise: a pinned bootstrap image must pass:\n{text}");
    assert!(
        text.contains("bootstrap/argocd/overlays/dev"),
        "premise: the overlay was read: {text}"
    );
    let (ok, text) = run_script(&bootstrap_fixture("bs-tag", &entry("  newTag: v3\n")));
    assert!(!ok, "a tag-only bootstrap image passed:\n{text}");
    assert!(text.contains("names a tag"), "{text}");
}

#[test]
fn ci_runs_the_attestation_check_on_every_push() {
    let ci = fs::read_to_string(repo_root().join(".github/workflows/ci.yml"))
        .unwrap_or_else(|e| panic!("ci.yml: {e}"));
    let code: Vec<&str> = ci
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    assert!(
        code.iter()
            .any(|l| l.trim() == "- run: bash scripts/validate-attestations.sh"),
        "ci.yml no longer runs scripts/validate-attestations.sh, so the check guards nothing"
    );
}

/// A fixture root with one kustomization at `relative`.
fn fixture_at(tag: &str, relative: &str, body: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("qip-cicd102-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let file = root.join(relative);
    fs::create_dir_all(file.parent().unwrap_or_else(|| panic!("a parent")))
        .unwrap_or_else(|error| panic!("fixture dir: {error}"));
    fs::write(&file, body).unwrap_or_else(|error| panic!("fixture file: {error}"));
    root
}

#[test]
fn a_tag_only_image_in_any_gitops_kustomization_is_refused_wherever_it_sits() {
    // A fixed glob left kargo/, argocd/ and bootstrap/*/base unread.
    for dir in [
        "infrastructure/gitops/kargo/base",
        "infrastructure/gitops/kargo/overlays/dev",
        "infrastructure/gitops/bootstrap/argocd/base",
        "infrastructure/gitops/bootstrap/argocd/upstream",
    ] {
        let body = format!("images:\n{}", entry("  newTag: v1\n"));
        let root = fixture_at("anywhere", &format!("{dir}/kustomization.yaml"), &body);
        let (ok, text) = run_script(&root);
        assert!(!ok, "a tag-only image in {dir} passed:\n{text}");
        assert!(text.contains("names a tag"), "{dir}: {text}");
    }
}

#[test]
fn a_flow_style_images_list_is_refused_and_an_empty_one_is_not() {
    let root = fixture_at(
        "flowlist",
        "infrastructure/gitops/envs/dev/kustomization.yaml",
        "images: [{name: a, newTag: v1}]\n",
    );
    let (ok, text) = run_script(&root);
    assert!(!ok, "an inline images list passed:\n{text}");
    assert!(text.contains("written inline"), "{text}");
    let root = fixture_at(
        "flowempty",
        "infrastructure/gitops/envs/dev/kustomization.yaml",
        "images: []\n",
    );
    let (ok, text) = run_script(&root);
    assert!(ok, "premise: an empty list has nothing to refuse:\n{text}");
}

#[test]
fn a_repeated_digest_or_tag_key_in_one_entry_is_refused() {
    let (ok, text) = run_script(&fixture(
        "dupdigest",
        &entry(&format!("  digest: {DIGEST}\n  digest: TO-PIN\n")),
    ));
    assert!(!ok, "a valid digest followed by TO-PIN passed:\n{text}");
    assert!(text.contains("repeats digest"), "{text}");
    let (ok, text) = run_script(&fixture(
        "duptag",
        &entry(&format!("  digest: {DIGEST}\n  newTag: a\n  newTag: b\n")),
    ));
    assert!(!ok && text.contains("repeats newTag"), "{text}");
}

#[test]
fn the_policy_module_declares_exactly_one_exemption_block_and_no_static_pattern() {
    // A second, literal `admission_whitelist_patterns` block bypasses the
    // variable's match-all refusal entirely; the dynamic block's `for_each`
    // being right says nothing about a sibling.
    let main = fs::read_to_string(
        repo_root().join("infrastructure/terraform/modules/binaryauthorization/main.tf"),
    )
    .unwrap_or_else(|e| panic!("policy module: {e}"));
    let code: Vec<&str> = main
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    let blocks = code
        .iter()
        .filter(|l| l.contains("admission_whitelist_patterns") && l.contains('{'))
        .count();
    assert_eq!(
        blocks, 1,
        "premise: exactly the one dynamic exemption block"
    );
    assert!(
        code.iter()
            .all(|l| !l.trim_start().starts_with("name_pattern")
                || l.contains("admission_whitelist_patterns.value")),
        "a static name_pattern exempts an image the variable's validation never saw"
    );
}

#[test]
fn a_key_after_images_ends_the_image_section() {
    // The section reset: a later top-level `patches:` entry with a `name:`
    // must not be read as an image, and an image before it still is.
    let body = format!(
        "images:\n{}patches:\n- name: not-an-image\n  newTag: x\n",
        entry(&format!("  digest: {DIGEST}\n"))
    );
    let root = fixture_at(
        "reset",
        "infrastructure/gitops/envs/dev/kustomization.yaml",
        &body,
    );
    let (ok, text) = run_script(&root);
    assert!(ok, "a patches entry was read as an image:\n{text}");
    assert!(
        text.contains("digest has valid format"),
        "premise: the image was read: {text}"
    );
}

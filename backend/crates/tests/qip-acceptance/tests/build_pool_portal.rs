//! R12-CICD-9097 (ADR 0115 Amendment 1, item 2): the private pool builds the
//! portal twice and runs the same file-by-file comparison the runner path
//! runs, against the same committed exceptions list.
//!
//! Before this, the pool built the portal with `_REPRODUCIBLE=false`, once, and
//! compared nothing, so the one image Cloud Build handed back unverified was
//! the one with an operating system in it. Two builds of the portal can never
//! share an image id (Next writes four per-build secrets), so the id
//! comparison the other images use cannot be applied; a pool that simply
//! skipped it, as the exemption did, proves nothing.
//!
//! The step's script is read out of `infrastructure/cloudbuild/build-image.yaml`
//! and run under `bash` with a stub `docker` that returns the image ids and
//! filesystem trees each test hands it. Two things are rewritten in the text:
//! `/workspace`, which does not exist here, becomes a scratch directory, and
//! nothing else. The comparison itself is the committed script, not a stub.

use qip_acceptance::repository_root;
use std::path::{Path, PathBuf};
use std::process::Command;

const RECIPE: &str = "infrastructure/cloudbuild/build-image.yaml";
const EXCEPTIONS: &str = ".github/reproducibility/portal-exceptions.txt";

/// The block scalar under the step's `script: |`, dedented.
fn step_script() -> String {
    let text = std::fs::read_to_string(repository_root().join(RECIPE))
        .unwrap_or_else(|error| panic!("cannot read {RECIPE}: {error}"));
    let mut lines = text.lines();
    assert!(
        lines.any(|l| l == "    script: |"),
        "{RECIPE} has no `script: |` step"
    );
    let mut script = String::new();
    for line in lines {
        if !line.is_empty() && !line.starts_with("      ") {
            break;
        }
        script.push_str(line.strip_prefix("      ").unwrap_or(""));
        script.push('\n');
    }
    assert!(
        script.contains("docker buildx build"),
        "the extracted script is not the build step"
    );
    script
}

fn listed_exceptions() -> Vec<String> {
    std::fs::read_to_string(repository_root().join(EXCEPTIONS))
        .unwrap_or_else(|error| panic!("cannot read {EXCEPTIONS}: {error}"))
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

fn put(root: &Path, path: &str, contents: &str) {
    let file = root.join(path.trim_start_matches('/'));
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", parent.display()));
    }
    std::fs::write(&file, contents)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", file.display()));
}

/// One build's filesystem: a shared file and every listed secret, carrying a
/// value unique to `build`.
fn tree(root: &Path, build: &str) {
    put(
        root,
        "/app/portal/server.js",
        "require('./.next/server');\n",
    );
    for secret in listed_exceptions() {
        put(root, &secret, &format!("{build}-secret"));
    }
}

const STUB: &str = r#"#!/bin/bash
case "$1" in
  buildx)
    [ "$2" = version ] && exit 0
    for a in "$@"; do
      case "$a" in type=docker,dest=*) d="${a#type=docker,dest=}"; : > "${d%%,*}" ;; esac
    done
    exit 0 ;;
  load|rm) exit 0 ;;
  image)
    case "${@: -1}" in
      qip-reproducibility/*) echo "sha256:${STUB_SECOND_ID}" ;;
      *) echo "sha256:${STUB_FIRST_ID}" ;;
    esac
    exit 0 ;;
  create) echo "ctr:$2"; exit 0 ;;
  export)
    case "$2" in
      ctr:qip-reproducibility/*) tar -C "$STUB_SECOND_TREE" -cf - . ;;
      *) tar -C "$STUB_FIRST_TREE" -cf - . ;;
    esac
    exit 0 ;;
  save)
    while [ "$#" -gt 0 ]; do
      [ "$1" = --output ] && : > "$2"
      shift
    done
    exit 0 ;;
esac
exit 0
"#;

struct Outcome {
    code: i32,
    stderr: String,
    stdout: String,
    workspace: PathBuf,
}

/// Run the step with `mode` as `_REPRODUCIBLE`, the two builds' trees as the
/// stub's filesystems and the given image ids.
fn run(
    name: &str,
    mode: &str,
    first_id: &str,
    second_id: &str,
    mutate: impl Fn(&Path, &Path),
) -> Outcome {
    let scratch =
        std::env::temp_dir().join(format!("qip-pool-portal-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let (first, second, workspace, bin) = (
        scratch.join("first"),
        scratch.join("second"),
        scratch.join("workspace"),
        scratch.join("bin"),
    );
    for dir in [&first, &second, &workspace, &bin] {
        std::fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    }
    tree(&first, "first");
    tree(&second, "second");
    mutate(&first, &second);
    let docker = bin.join("docker");
    std::fs::write(&docker, STUB).unwrap_or_else(|e| panic!("stub: {e}"));
    let chmod = Command::new("chmod").arg("+x").arg(&docker).status();
    assert!(
        chmod.is_ok_and(|s| s.success()),
        "cannot mark the stub executable"
    );
    let script = step_script().replace("/workspace", &workspace.display().to_string());
    let output = Command::new("bash")
        .arg("-c")
        .arg(script)
        .current_dir(repository_root())
        .env_clear()
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("_EPOCH", "1761868800")
        .env("_REVISION", "0123456789abcdef0123456789abcdef01234567")
        .env("_REPRODUCIBLE", mode)
        .env("_DOCKERFILE", "infrastructure/docker/portal.Dockerfile")
        .env("_BINARY", "qip-portal")
        .env("_CONTEXT", "frontend")
        .env(
            "_IMAGE",
            "registry.example/qip-portal:0123456789abcdef0123456789abcdef01234567",
        )
        .env("_SOURCE", "https://example.invalid/repo")
        // The recipe refuses a build with no base registry prefix, because the
        // pool's workers cannot reach Docker Hub (R12-CICD-10045).
        .env(
            "_BASE_REGISTRY",
            "europe-west2-docker.pkg.dev/qip-build/qip-dev-docker-hub/library/",
        )
        .env("STUB_FIRST_ID", first_id)
        .env("STUB_SECOND_ID", second_id)
        .env("STUB_FIRST_TREE", &first)
        .env("STUB_SECOND_TREE", &second)
        .output()
        .unwrap_or_else(|e| panic!("cannot run bash: {e}"));
    Outcome {
        code: output.status.code().unwrap_or(-1),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        workspace,
    }
}

#[test]
fn two_portal_builds_differing_only_in_the_listed_secrets_are_handed_back_though_their_ids_differ()
{
    assert!(
        !listed_exceptions().is_empty(),
        "premise: the exceptions list names files"
    );
    let o = run("admit", "tree", "aaaa", "bbbb", |_, _| {});
    assert_eq!(o.code, 0, "stderr: {}", o.stderr);
    assert!(
        o.stdout
            .contains("differ only in the listed per-build secrets"),
        "stdout: {}",
        o.stdout
    );
    let id = std::fs::read_to_string(o.workspace.join("image.id")).unwrap_or_default();
    assert_eq!(
        id.trim(),
        "sha256:aaaa",
        "the first build's id is what is handed back"
    );
}

#[test]
fn a_portal_build_differing_in_an_unlisted_file_is_refused_and_hands_nothing_back() {
    let o = run("unlisted", "tree", "aaaa", "bbbb", |_, second| {
        put(second, "/app/portal/server.js", "require('./other');\n");
    });
    assert_ne!(
        o.code, 0,
        "an unlisted difference was admitted: {}",
        o.stdout
    );
    assert!(
        o.stderr.contains("server.js"),
        "the file is not named: {}",
        o.stderr
    );
    assert!(
        !o.workspace.join("image.id").exists(),
        "an image was handed back after a refusal"
    );
    assert!(
        !o.workspace.join("image.tar").exists(),
        "an image was saved after a refusal"
    );
}

#[test]
fn a_listed_secret_missing_from_the_second_build_is_refused() {
    let listed = listed_exceptions();
    let first_listed = listed.first().map(String::as_str).unwrap_or_default();
    assert!(
        !first_listed.is_empty(),
        "premise: the exceptions list names a file"
    );
    let o = run("missing", "tree", "aaaa", "bbbb", |_, second| {
        let _ = std::fs::remove_file(second.join(first_listed.trim_start_matches('/')));
    });
    assert_ne!(
        o.code, 0,
        "a listed file missing from a build was admitted: {}",
        o.stdout
    );
}

#[test]
fn the_other_images_still_need_one_image_id_and_the_portal_mode_does_not_loosen_that() {
    let same = run("same", "true", "aaaa", "aaaa", |_, _| {});
    assert_eq!(
        same.code, 0,
        "premise: equal ids are admitted: {}",
        same.stderr
    );
    let differ = run("differ", "true", "aaaa", "bbbb", |_, _| {});
    assert_ne!(
        differ.code, 0,
        "two ids were admitted in the id-comparison mode"
    );
    assert!(
        differ.stderr.contains("two images"),
        "stderr: {}",
        differ.stderr
    );
}

#[test]
fn an_unknown_reproducibility_mode_is_refused_before_anything_is_built() {
    let o = run("mode", "maybe", "aaaa", "aaaa", |_, _| {});
    assert_ne!(o.code, 0);
    assert!(
        o.stderr.contains("_REPRODUCIBLE must be"),
        "stderr: {}",
        o.stderr
    );
    assert!(
        !o.workspace.join("build.tar").exists(),
        "a build ran under an unknown mode"
    );
}

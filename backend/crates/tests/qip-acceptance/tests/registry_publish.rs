//! Publishing to the registry by digest (R12-CICD-9107, ruling of 2026-11-29).
//!
//! `scripts/publish-to-registry.sh` names each version by the sha256 of its
//! bytes and accepts an existing version only when the stored file reads back
//! to the same digest; `scripts/oci-layout-bundle.sh` writes the deployment
//! bundle as a reproducible OCI image layout. Both are run for real, the first
//! against a stub `gcloud` that keeps a directory as its store, so the
//! behaviour under test is the script's and not a text search's.
#![allow(clippy::unwrap_used, clippy::expect_used)] // a panic is the failure report

use qip_acceptance::repository_root;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qip-registry-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sha256(path: &Path) -> String {
    let out = Command::new("sha256sum").arg(path).output().unwrap();
    String::from_utf8(out.stdout).unwrap()[..64].to_string()
}

/// A stub `gcloud` over a directory store: `<store>/<repo>/<package>/<version>/<file>`.
/// Every call is appended to `calls.log`.
fn stub(dir: &Path) {
    fs::create_dir_all(dir.join("store")).unwrap();
    let script = r#"#!/bin/bash
echo "$*" >> "$STUB_DIR/calls.log"
arg() { for a in "$@"; do case "$a" in --$K=*) echo "${a#--$K=}";; esac; done; }
K=repository; repo=$(arg "$@"); K=package; pkg=$(arg "$@"); K=version; ver=$(arg "$@")
K=source; src=$(arg "$@"); K=name; name=$(arg "$@"); K=destination; dest=$(arg "$@")
dir="$STUB_DIR/store/$repo/$pkg/$ver"
case "$*" in
  *"versions describe"*) [ -d "$dir" ] ;;
  *"generic upload"*) mkdir -p "$dir" && cp "$src" "$dir/$(basename "$src")" ;;
  *"generic download"*) [ -f "$dir/$name" ] && cp "$dir/$name" "$dest/$name" ;;
esac
"#;
    let path = dir.join("gcloud");
    fs::write(&path, script).unwrap();
    Command::new("chmod").arg("+x").arg(&path).status().unwrap();
}

fn publish(dir: &Path, args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new("bash")
        .arg(repository_root().join("scripts/publish-to-registry.sh"))
        .args(args)
        .env(
            "PATH",
            format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
        )
        .env("STUB_DIR", dir)
        .env("GCP_PROJECT", "p")
        .env("GCP_REGION", "us-east4")
        .env("GITHUB_STEP_SUMMARY", dir.join("summary.md"))
        .output()
        .unwrap();
    (
        out.status.code(),
        fs::read_to_string(dir.join("calls.log")).unwrap_or_default(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

/// The failure this prevents: a version named for a commit can be re-uploaded
/// with other bytes and the registry says nothing. Named for its bytes, a
/// fresh publish is uploaded and read back; a re-run uploads nothing and
/// still reads back; and a version whose stored file hashes to something else
/// is refused rather than skipped.
///
/// Mutation: in the script, drop the read-back comparison (`!= "$hash"`
/// refusal) and the tampered-store assertion fails; or upload unconditionally
/// and the re-run assertion fails; or name the version by something other than
/// the file's hash and the version assertion fails.
#[test]
fn a_version_is_named_by_its_bytes_and_an_existing_one_is_accepted_only_on_a_matching_digest() {
    let dir = scratch("publish");
    stub(&dir);
    let file = dir.join("deployment-bundle.oci.tar");
    fs::write(&file, b"the bytes of one bundle").unwrap();
    let hash = sha256(&file);
    let file_arg = file.display().to_string();

    let (code, calls, err) = publish(
        &dir,
        &["qip-deployments-dev", "deployment-bundle", &file_arg],
    );
    assert_eq!(code, Some(0), "a fresh publish failed: {err}");
    assert!(
        calls.contains(&format!("--version=sha256-{hash}")) && calls.contains("generic upload"),
        "the upload is not named by the file's digest: {calls}"
    );
    assert!(calls.contains("generic download"), "no read-back: {calls}");

    let (code, calls, err) = publish(
        &dir,
        &["qip-deployments-dev", "deployment-bundle", &file_arg],
    );
    assert_eq!(code, Some(0), "a re-run failed: {err}");
    assert!(
        calls.matches("generic upload").count() == 1,
        "the re-run uploaded again: {calls}"
    );
    assert!(
        calls.matches("generic download").count() == 2,
        "the re-run did not read the stored file back: {calls}"
    );

    // The store now holds other bytes under that version's name.
    let stored = dir.join(format!(
        "store/qip-deployments-dev/deployment-bundle/sha256-{hash}/deployment-bundle.oci.tar"
    ));
    assert!(stored.is_file(), "premise: the stub stored the upload");
    fs::write(&stored, b"someone replaced these bytes").unwrap();
    let (code, _, err) = publish(
        &dir,
        &["qip-deployments-dev", "deployment-bundle", &file_arg],
    );
    assert_eq!(code, Some(1), "a version holding other bytes was accepted");
    assert!(err.contains("refusing to accept it"), "{err}");

    // Nothing comes back at all.
    fs::remove_file(&stored).unwrap();
    let (code, _, _) = publish(
        &dir,
        &["qip-deployments-dev", "deployment-bundle", &file_arg],
    );
    assert_eq!(
        code,
        Some(1),
        "a version with no readable file was accepted"
    );
}

/// The crates go up one package each, named by the crate, one version per
/// file digest; an empty directory is a failure, not a success with nothing
/// published.
///
/// Mutation: derive the package from the whole file stem (the package
/// assertion fails), or `exit 0` on an empty directory (the last fails).
#[test]
fn each_crate_is_published_under_its_own_package_and_an_empty_directory_is_refused() {
    let dir = scratch("crates");
    stub(&dir);
    let crates = dir.join("crates");
    fs::create_dir_all(&crates).unwrap();
    fs::write(crates.join("qip-core-0.1.0.crate"), b"core").unwrap();
    fs::write(crates.join("qip-risk-engine-0.1.0.crate"), b"risk").unwrap();
    let (code, calls, err) = publish(
        &dir,
        &["--crates", "qip-rust-dev", &crates.display().to_string()],
    );
    assert_eq!(code, Some(0), "{err}");
    for package in ["qip-core", "qip-risk-engine"] {
        assert!(
            calls.contains(&format!("--package={package} "))
                || calls.contains(&format!("--package={package}\n")),
            "no upload under package {package}: {calls}"
        );
    }
    let empty = dir.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let (code, _, _) = publish(
        &dir,
        &["--crates", "qip-rust-dev", &empty.display().to_string()],
    );
    assert_eq!(code, Some(1), "an empty crate directory was a success");
}

fn bundle_tar(dir: &Path, name: &str, text: &str) -> (Option<i32>, PathBuf) {
    let input = dir.join(format!("{name}.txt"));
    fs::write(&input, text).unwrap();
    let out = dir.join(format!("{name}.tar"));
    let status = Command::new("bash")
        .arg(repository_root().join("scripts/oci-layout-bundle.sh"))
        .arg(&input)
        .arg(&out)
        .output()
        .unwrap();
    (status.status.code(), out)
}

/// The bundle is an OCI image layout whose every blob is named by its own
/// digest, whose index reaches the manifest, whose manifest names the config
/// and the layer by digest and size, and whose bytes are the same on every
/// run. A layout that varied per run would give one commit a new version each
/// time, and the digest rule above would then refuse a plain re-run.
///
/// Mutation: drop `--mtime='@0'` from the layer's tar (the reproducibility
/// assertion fails); write the config under another name (the digest check
/// fails); drop the empty-bundle refusal (the last fails).
#[test]
fn the_deployment_bundle_is_a_reproducible_oci_image_layout_named_by_its_own_digests() {
    let dir = scratch("oci");
    let text = "api us-east4-docker.pkg.dev/p/r/qip-api@sha256:aaaa\n";
    let (code, first) = bundle_tar(&dir, "one", text);
    assert_eq!(code, Some(0));
    // Same text, a second run, a moment later.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let (_, second) = bundle_tar(&dir, "two", text);
    assert_eq!(
        sha256(&first),
        sha256(&second),
        "the same bundle text produced two different layouts"
    );
    let (_, other) = bundle_tar(
        &dir,
        "three",
        "api us-east4-docker.pkg.dev/p/r/qip-api@sha256:bbbb\n",
    );
    assert_ne!(
        sha256(&first),
        sha256(&other),
        "a different bundle gave the same bytes"
    );

    let layout = dir.join("layout");
    fs::create_dir_all(&layout).unwrap();
    Command::new("tar")
        .arg("-xf")
        .arg(&first)
        .arg("-C")
        .arg(&layout)
        .status()
        .unwrap();
    assert_eq!(
        fs::read_to_string(layout.join("oci-layout")).unwrap(),
        r#"{"imageLayoutVersion":"1.0.0"}"#
    );
    let index = fs::read_to_string(layout.join("index.json")).unwrap();
    assert!(
        index.contains("application/vnd.oci.image.manifest.v1+json"),
        "{index}"
    );
    // Every blob is named by the sha256 of its bytes, and there are three.
    let blobs: Vec<PathBuf> = fs::read_dir(layout.join("blobs/sha256"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(blobs.len(), 3, "layer, config and manifest: {blobs:?}");
    for blob in &blobs {
        assert_eq!(
            blob.file_name().unwrap().to_str().unwrap(),
            sha256(blob),
            "{} is not named by its digest",
            blob.display()
        );
    }
    // The index names a manifest that exists, and the manifest names the
    // other two blobs by digest and size.
    let manifest_digest = index.split("sha256:").nth(1).unwrap()[..64].to_string();
    let manifest_path = layout.join("blobs/sha256").join(&manifest_digest);
    let manifest = fs::read_to_string(&manifest_path).unwrap();
    for blob in &blobs {
        let digest = blob.file_name().unwrap().to_str().unwrap();
        if digest == manifest_digest {
            continue;
        }
        let size = fs::metadata(blob).unwrap().len();
        assert!(
            manifest.contains(&format!("\"digest\":\"sha256:{digest}\",\"size\":{size}")),
            "the manifest does not name {digest} at {size} bytes: {manifest}"
        );
    }

    let (code, _) = bundle_tar(&dir, "empty", "");
    assert_eq!(code, Some(1), "an empty bundle was written");
}

/// `PACKAGE_PREFIX` puts the prefix before the package the version goes under,
/// in single-file and crate mode alike: the deploy's marking step publishes
/// the same bytes under `released-<package>`, and the cleanup policy keeps
/// that prefix. The prefix changes the package and nothing else: the version
/// is still the file's digest.
///
/// Mutation: drop the `package="${PACKAGE_PREFIX:-}${package}"` line (both
/// assertions fail).
#[test]
fn a_package_prefix_names_the_package_and_leaves_the_version_alone() {
    let dir = scratch("prefix");
    stub(&dir);
    let file = dir.join("deployment-bundle.oci.tar");
    fs::write(&file, b"bytes").unwrap();
    let hash = sha256(&file);
    let run = |args: &[&str]| {
        Command::new("bash")
            .arg(repository_root().join("scripts/publish-to-registry.sh"))
            .args(args)
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("STUB_DIR", &dir)
            .env("GCP_PROJECT", "p")
            .env("GCP_REGION", "us-east4")
            .env("PACKAGE_PREFIX", "released-")
            .output()
            .unwrap()
    };
    assert!(
        run(&[
            "qip-deployments-dev",
            "deployment-bundle",
            &file.display().to_string()
        ])
        .status
        .success()
    );
    let crates = dir.join("crates");
    fs::create_dir_all(&crates).unwrap();
    fs::write(crates.join("qip-core-0.1.0.crate"), b"core").unwrap();
    assert!(
        run(&["--crates", "qip-rust-dev", &crates.display().to_string()])
            .status
            .success()
    );
    assert!(
        dir.join(format!(
            "store/qip-deployments-dev/released-deployment-bundle/sha256-{hash}/deployment-bundle.oci.tar"
        ))
        .is_file(),
        "the bundle is not under the released- package at its own digest"
    );
    assert!(
        fs::read_dir(dir.join("store/qip-rust-dev/released-qip-core")).is_ok(),
        "the crate is not under the released- package"
    );
    assert!(
        !dir.join("store/qip-deployments-dev/deployment-bundle")
            .exists(),
        "the prefixed run also wrote the unprefixed package"
    );
}

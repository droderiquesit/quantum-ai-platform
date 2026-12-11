//! R12-GOV-6116 at the composition root: `qip-api` arms promotion
//! eligibility from the committed paper seed, and a seed it cannot read stops
//! it with exit 78 (EX_CONFIG) before it serves anything.
//!
//! The binary is run as a deployment runs it, with the committed catalogue and
//! no `QIP_DEPLOYMENT`: it must look for the seed at the image path
//! (`/etc/qip/eligibility/paper-eligibility.json`), which this test host does
//! not have, and refuse. Under `QIP_DEPLOYMENT=local`, from the repository
//! root, it reads the repository's copy and goes on to the next check — the
//! operator credential, which this test deliberately leaves unset so the
//! process stops there rather than serving. So the second run proves the
//! seed was read and armed, and the first that an unarmed promotion register
//! is never the state a deployed process runs in.
//!
//! Mutation: arm `None` instead of exiting at the call site in `main.rs` (the
//! deployed run carries on to a later configuration refusal and does not exit
//! 78 naming the seed).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report
use std::path::PathBuf;
use std::process::Command;

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn run(local: bool) -> (Option<i32>, String) {
    let root = repository_root();
    let mut command = Command::new(env!("CARGO_BIN_EXE_qip-api"));
    command
        .current_dir(&root)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env(
            "QIP_UNIVERSE_PATH",
            root.join("data/datasets/universe.json"),
        )
        .env("QIP_API_ADDRESS", "127.0.0.1:0");
    if local {
        command.env("QIP_DEPLOYMENT", "local");
    }
    let output = command.output().expect("qip-api runs");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn a_deployed_api_without_the_image_seed_exits_78_and_a_local_one_arms_the_repository_seed() {
    assert!(
        !std::path::Path::new("/etc/qip/eligibility/paper-eligibility.json").exists(),
        "premise: this host has no image seed, so the deployed run cannot read one"
    );
    let (code, stderr) = run(false);
    assert_eq!(code, Some(78), "{stderr}");
    assert!(
        stderr.contains("eligibility seed at /etc/qip/eligibility/paper-eligibility.json"),
        "{stderr}"
    );

    let (code, stderr) = run(true);
    assert_ne!(code, Some(78), "the local run refused its seed: {stderr}");
    assert!(
        !stderr.contains("eligibility seed"),
        "the local run did not arm the repository seed: {stderr}"
    );
    assert!(
        stderr.contains("QIP_TOKEN_OPERATOR"),
        "premise: the local run got past the seed to the credential check: {stderr}"
    );
}

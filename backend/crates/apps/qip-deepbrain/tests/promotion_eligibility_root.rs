//! R12-GOV-6116 at the deep brain's composition root: deployed (here `dev`)
//! and without the image's eligibility seed, `qip-deepbrain` exits 78 naming
//! the seed's path before it assembles a platform, so no deployed deep brain
//! promotes a strategy against an unarmed register. The armed half — the
//! register reaching the assembled plane — is `tests/assembly.rs`'s
//! `the_assembled_plane_carries_the_promotion_register_the_root_armed`.
//!
//! Mutation: read the repository seed whatever the deployment says, at the
//! call site in `main.rs` (the seed arms, the process goes on to a later
//! refusal, and its message does not name the image seed).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn a_deployed_deep_brain_without_the_image_seed_exits_78_naming_it() {
    assert!(
        !std::path::Path::new("/etc/qip/eligibility/paper-eligibility.json").exists(),
        "premise: this host has no image seed"
    );
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    let mut child = Command::new(env!("CARGO_BIN_EXE_qip-deepbrain"))
        .current_dir(&root)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env(
            "QIP_UNIVERSE_PATH",
            root.join("data/datasets/universe.json"),
        )
        .env("QIP_DEPLOYMENT", "dev")
        // Named as Terraform names it, so the refusal under test is the seed's
        // and not the one for a log kept in memory by omission.
        .env("QIP_STORAGE_TARGET", "memory")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("qip-deepbrain starts");
    // Bounded: a process that did not refuse would serve forever.
    let deadline = Instant::now() + Duration::from_secs(60);
    let status = loop {
        if let Some(status) = child.try_wait().expect("waitable") {
            break Some(status);
        }
        if Instant::now() > deadline {
            let _killed = child.kill();
            break None;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let output = child.wait_with_output().expect("collected");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let status = status.unwrap_or_else(|| panic!("the deep brain did not stop: {stderr}"));
    assert_eq!(status.code(), Some(78), "{stderr}");
    assert!(
        stderr.contains("eligibility seed at /etc/qip/eligibility/paper-eligibility.json"),
        "{stderr}"
    );
}

//! `scripts/post-deploy/manifest-round-trip.sh` (R12-DATA-8014, lane B133):
//! the runnable post-deploy proof for the Source Manifest Registry.
//!
//! It must set exactly the variables the registry's builder reads, hand the
//! token over as a file and never as an argument or value, run the `qip`
//! subcommand the deep brain's adapter backs, and fail when that does not say
//! `ok:`.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_storage::gcp::manifest_registry::{
    DATABASE_VARIABLE, INSTANCE_VARIABLE, PROJECT_VARIABLE, TABLE_VARIABLE,
};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

/// Mutations: rename one variable the script sets (the premise assertion
/// fails); pass the token on the command line (the no-token-in-argv assertion
/// fails); make the `ok:` case match anything (the failing-output case passes
/// and its assertion fails).
#[test]
fn the_round_trip_script_sets_the_registry_variables_hands_over_the_token_as_a_file_and_needs_ok() {
    let script =
        std::fs::read_to_string(root().join("scripts/post-deploy/manifest-round-trip.sh")).unwrap();
    for variable in [
        PROJECT_VARIABLE,
        INSTANCE_VARIABLE,
        DATABASE_VARIABLE,
        TABLE_VARIABLE,
    ] {
        assert!(
            script.contains(&format!("{variable}=")),
            "the script does not set {variable}"
        );
    }
    assert!(script.contains("source-manifest round-trip"));
    assert!(script.contains("QIP_GCP_ACCESS_TOKEN_FILE="));
    assert!(
        !script.contains("QIP_GCP_ACCESS_TOKEN=") && !script.contains("--token"),
        "the token is a file, never a value"
    );

    let dir = std::env::temp_dir().join(format!("qip-roundtrip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let argv = dir.join("argv");
    let env = dir.join("env");
    let stub = |name: &str, body: &str| {
        let p = dir.join(name);
        std::fs::write(&p, format!("#!/usr/bin/env bash\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    stub("gcloud", "echo sekrit-token");
    let run = |qip_says: &str, qip_exit: i32| {
        stub(
            "qip",
            &format!(
                "echo \"$*\" > {}\nenv | grep '^QIP_' > {}\necho '{qip_says}'\nexit {qip_exit}",
                argv.display(),
                env.display()
            ),
        );
        let out = Command::new("bash")
            .arg(root().join("scripts/post-deploy/manifest-round-trip.sh"))
            .env(
                "PATH",
                format!("{}:{}", dir.display(), std::env::var("PATH").unwrap()),
            )
            .env("QIP_BIN", dir.join("qip"))
            .env("PROJECT", "proj-x")
            .env("INSTANCE", "qip-dev-global")
            .env("DATABASE", "positions")
            .env("TABLE", "source_manifest_kv")
            .env("QIP_GCP_ENDPOINT", "http://proxy.invalid")
            .env("DEEPBRAIN_SA", "deepbrain@proj-x.iam.gserviceaccount.com")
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
    let (code, text) = run("ok: a manifest registered", 0);
    assert_eq!(code, Some(0), "{text}");
    let argv_text = std::fs::read_to_string(&argv).unwrap();
    assert_eq!(argv_text.trim(), "source-manifest round-trip");
    assert!(
        !argv_text.contains("sekrit-token"),
        "the token reached argv"
    );
    let env_text = std::fs::read_to_string(&env).unwrap();
    assert!(
        env_text.contains("QIP_MANIFEST_SPANNER_INSTANCE=qip-dev-global"),
        "{env_text}"
    );
    assert!(
        env_text.contains("QIP_MANIFEST_SPANNER_TABLE=source_manifest_kv"),
        "{env_text}"
    );
    assert!(
        env_text.contains("QIP_GCP_ACCESS_TOKEN_FILE="),
        "{env_text}"
    );
    assert!(
        !env_text.contains("sekrit-token"),
        "the token reached the environment"
    );
    let (code, text) = run("FAIL: the row read back is not the row written", 0);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("did not report ok"), "{text}");
    let (code, text) = run("ok: but the binary failed", 2);
    assert_eq!(code, Some(1), "{text}");
    assert!(text.contains("exited non-zero"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

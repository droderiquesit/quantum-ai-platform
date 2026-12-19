//! The release-standing check's identity holds one invoker grant and nothing
//! else (decision 33.413, R12-OBS-9156, lane B133 round 3).
//!
//! The Google service account (`release-verify.tf`), its Workload Identity
//! binding to the Kargo Job's Kubernetes service account, the catalogue's
//! `api.invokers` and `gitops/envs/dev/invokers.yaml` are four spellings of one
//! fact. This holds them equal and holds the grant to a single role on a single
//! service, with no anonymous principal.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;

fn read(relative: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

const GSA: &str = "qip-dev-release-verify@algorik-qip-dev.iam.gserviceaccount.com";

/// Every IAM member bound on qip-dev-api in the dev manifests, as
/// (role, member), read from the `IAMPolicyMember` documents.
fn api_grants() -> Vec<(String, String)> {
    let text = read("infrastructure/gitops/envs/dev/invokers.yaml");
    let mut grants = Vec::new();
    for document in text.split("\n---\n") {
        if !document.contains("kind: IAMPolicyMember")
            || !document.lines().any(|l| l.trim() == "name: qip-dev-api")
        {
            continue;
        }
        let field = |key: &str| {
            document
                .lines()
                .find_map(|l| l.trim().strip_prefix(&format!("{key}: ")))
                .unwrap_or_else(|| panic!("{key} in {document}"))
                .to_string()
        };
        grants.push((field("role"), field("member")));
    }
    grants
}

/// Mutations: a second member on qip-dev-api (the exact-set assertion), the role
/// widened (the role assertion), `allUsers` added (the anonymous assertion).
#[test]
fn the_api_has_exactly_two_invokers_the_console_and_the_release_verify_account_and_no_anonymous_one()
 {
    let grants = api_grants();
    assert!(
        grants.len() >= 2,
        "premise: the reader found the grants: {grants:?}"
    );
    let members: std::collections::BTreeSet<&str> =
        grants.iter().map(|(_, m)| m.as_str()).collect();
    assert_eq!(
        members,
        [
            "serviceAccount:qip-dev-console@algorik-qip-dev.iam.gserviceaccount.com",
            &format!("serviceAccount:{GSA}")[..],
        ]
        .into_iter()
        .collect(),
        "qip-dev-api's invokers are the console and the release-verify account, no others"
    );
    assert!(
        grants.iter().all(|(role, _)| role == "roles/run.invoker"),
        "{grants:?}"
    );
    for (_, member) in &grants {
        assert!(!member.contains("allUsers") && !member.contains("allAuthenticatedUsers"));
    }
    // The catalogue (the source of truth) names the same two, by reference.
    let catalogue = read("infrastructure/terraform/catalogue.tf");
    assert!(catalogue.contains("module.secrets.console_service_account_email"));
    assert!(
        catalogue.contains(
            "release_verify_invoker = \"serviceAccount:${google_service_account.release_verify.email}\""
        )
    );
}

/// The account holds no role anywhere but through that invoker list, and its
/// Workload Identity binding is one role for the one Kubernetes account the
/// Kargo overlay creates.
///
/// Mutations: bind the account at the project, change the WI role, change the
/// Kubernetes account's name or namespace in the overlay.
#[test]
fn the_account_is_bound_to_one_kubernetes_service_account_and_holds_no_other_role() {
    let tf = read("infrastructure/terraform/release-verify.tf");
    let overlay = read("infrastructure/gitops/kargo/overlays/dev/release-verify.yaml");
    assert!(tf.contains("account_id   = \"qip-${var.environment}-release-verify\""));
    // The binding lives in the control-plane module, the one place that names
    // the cluster's identity pool; the root only hands it the account.
    let module = read("infrastructure/terraform/modules/gitops-control-plane/main.tf");
    let binding = module
        .split(
            "resource \"google_service_account_iam_member\" \"release_verify_workload_identity\"",
        )
        .nth(1)
        .expect("the module declares the release-verify binding")
        .split("\n}\n")
        .next()
        .unwrap()
        .to_string();
    assert!(binding.contains("role               = \"roles/iam.workloadIdentityUser\""));
    assert!(binding.contains(
        "member             = \"serviceAccount:${var.project_id}.svc.id.goog[qip/qip-release-verify]\""
    ));
    assert!(read("infrastructure/terraform/main.tf").contains(
        "release_verify_service_account_id = google_service_account.release_verify.name"
    ));
    for other in [
        "google_project_iam_member",
        "google_project_iam_binding",
        "google_secret_manager",
        "roles/owner",
        "roles/editor",
    ] {
        assert!(!tf.contains(other), "release-verify.tf names {other}");
    }
    // Nowhere else in the root binds this account.
    for entry in std::fs::read_dir(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../infrastructure/terraform"),
    )
    .unwrap()
    {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "tf")
            && path.file_name().unwrap() != "release-verify.tf"
        {
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                if line.contains("google_service_account.release_verify")
                    && !line.trim_start().starts_with('#')
                {
                    assert!(
                        line.contains("release_verify.email")
                            || line.contains("release_verify.name"),
                        "{}:{} uses the account beyond naming it as an invoker: {line}",
                        path.display(),
                        n + 1
                    );
                }
            }
        }
    }
    // The Kubernetes side names the same account and the same Google account.
    assert!(overlay.contains("name: qip-release-verify\n  namespace: qip"));
    assert!(overlay.contains(&format!("iam.gke.io/gcp-service-account: {GSA}")));
    assert!(overlay.contains("serviceAccountName: qip-release-verify"));
}

/// The Job's image is the vendored cli at the digest the environment pins.
///
/// Mutation: change one hex digit of the overlay's digest.
#[test]
fn the_verification_jobs_image_is_the_digest_the_environment_pins() {
    let overlay = read("infrastructure/gitops/kargo/overlays/dev/release-verify.yaml");
    let kustomization = read("infrastructure/gitops/envs/dev/kustomization.yaml");
    let pinned = kustomization
        .split("- name: google-cloud-cli\n")
        .nth(1)
        .and_then(|rest| rest.lines().find_map(|l| l.trim().strip_prefix("digest: ")))
        .expect("premise: the environment pins google-cloud-cli");
    assert!(
        pinned.starts_with("sha256:") && pinned.len() == 71,
        "{pinned}"
    );
    assert!(
        overlay.contains(&format!("vendor/google-cloud-cli@{pinned}")),
        "the verification Job's image is not the pinned digest {pinned}"
    );
    assert!(!overlay.contains(":latest"));
}

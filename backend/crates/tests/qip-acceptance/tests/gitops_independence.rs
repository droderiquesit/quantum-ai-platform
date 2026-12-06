//! R12-RES-9176: running workloads outlive the GitOps management plane.
//!
//! On the loss of Argo CD, Kargo or the control-plane cluster a Cloud Run
//! service keeps serving only if nothing in its own configuration reaches
//! those controllers: a service whose env, mount or image names an Argo
//! endpoint, or a Terraform module that makes the service depend on the
//! cluster resource, turns "reconciliation pauses" into "the service
//! breaks". The `Job` hooks under `infrastructure/gitops/envs/` do name Argo
//! on purpose (they are sync hooks, not services), so the scan is scoped to
//! `RunService` manifests and to the `cloudrun` module, and never reads a
//! comment, which is where the controllers are explained.
//!
//! What this does not prove: that a service serves while Argo is scaled to
//! zero. That is the base-services game day, which the row waits on.

use qip_acceptance::files_with_extension;

const ENVIRONMENTS: [&str; 4] = ["dev", "test", "stage", "prod"];
const CLOUDRUN_MODULE: &str = "infrastructure/terraform/modules/cloudrun";

/// Names of the management plane. A Cloud Run service has no business
/// carrying any of them in a value it runs with.
const MANAGEMENT_PLANE: [&str; 6] = [
    "argo",
    "kargo",
    "gitops-control-plane",
    "control_plane",
    "google_container_cluster",
    "container.googleapis.com",
];

fn without_comments(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

fn management_plane_names(text: &str) -> Vec<&'static str> {
    let lowered = without_comments(text).to_lowercase();
    MANAGEMENT_PLANE
        .iter()
        .copied()
        .filter(|name| lowered.contains(name))
        .collect()
}

/// Every `RunService` manifest and the cloudrun module's Terraform, as
/// (path, text).
fn cloud_run_configuration() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for environment in ENVIRONMENTS {
        let directory = format!("infrastructure/gitops/envs/{environment}");
        for path in files_with_extension(&directory, "yaml") {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
            if text
                .lines()
                .any(|line| line.trim_end() == "kind: RunService")
            {
                found.push((path.display().to_string(), text));
            }
        }
    }
    // Every file kind the module can hold, tests and workflows included: a
    // service pinned to the plane from a `.tftest.hcl` is still pinned.
    for extension in ["tf", "hcl", "yml", "yaml", "json", "sh"] {
        for path in files_with_extension(CLOUDRUN_MODULE, extension) {
            let relative = path.display().to_string();
            found.push((relative.clone(), read_absolute(&relative)));
        }
    }
    found
}

fn read_absolute(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("cannot read {path}: {error}"))
}

/// Mutation: add `ARGOCD_SERVER` as an env name in `envs/dev/api.yaml`, or
/// `depends_on = [google_container_cluster.control_plane]` in the cloudrun
/// module — fails at "names the management plane". Mutation: delete the
/// `kind: RunService` line of one manifest — fails at the manifest count.
#[test]
fn no_cloud_run_service_configuration_names_the_gitops_management_plane() {
    let configuration = cloud_run_configuration();
    let manifests = configuration
        .iter()
        .filter(|(_, text)| {
            text.lines()
                .any(|line| line.trim_end() == "kind: RunService")
        })
        .count();
    assert!(
        manifests == 14,
        "found {manifests} RunService manifests; the scan would pass over a service it never read"
    );
    assert!(
        configuration
            .iter()
            .any(|(path, _)| path.ends_with("modules/cloudrun/main.tf")),
        "the cloudrun module's main.tf was not scanned"
    );
    for (path, text) in &configuration {
        assert!(
            management_plane_names(text).is_empty(),
            "{path} names the management plane {:?}; a service that depends on Argo CD or the \
             control-plane cluster stops serving when they are lost",
            management_plane_names(text)
        );
    }
}

/// The scan's own premise: it refuses a configuration that does name the
/// plane, and does not trip on the plane's name in a comment.
#[test]
fn the_management_plane_scan_sees_a_value_and_ignores_a_comment() {
    assert_eq!(
        management_plane_names("env:\n  - name: ARGOCD_SERVER\n"),
        vec!["argo"]
    );
    assert!(
        management_plane_names(
            "# reconciled by Argo CD on the control-plane cluster\nkind: RunService\n"
        )
        .is_empty()
    );
}

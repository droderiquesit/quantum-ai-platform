//! The regional segment bucket's first writer is the broker's own identity,
//! `objectCreator` on that bucket and nothing else (R12-GCP-8036, decision
//! 33.447).
//!
//! `objectCreator` adds an object and cannot list, read, overwrite or delete
//! one, so a stolen broker token can put a segment there and cannot take one
//! out or shorten the retention that protects it. The plan test cannot read
//! the member (the broker's email is computed, so unknown at plan); this suite
//! reads the source, where it is known, and holds the three things a plan
//! cannot: whose identity, which role, and that nothing else of the broker's
//! is a storage grant.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

const FABRIC: &str = "infrastructure/terraform/fabric.tf";

/// The body of the named resource, up to its closing brace at column zero.
fn resource_body<'a>(text: &'a str, kind: &str, name: &str) -> &'a str {
    let head = format!("resource \"{kind}\" \"{name}\" {{");
    let start = text
        .find(&head)
        .unwrap_or_else(|| panic!("{kind}.{name} is not declared in {FABRIC}"))
        + head.len();
    let end = start
        + text[start..]
            .find("\n}\n")
            .expect("an unterminated resource");
    &text[start..end]
}

#[test]
fn the_broker_is_the_segment_buckets_writer_with_objectcreator_and_only_that() {
    let text = qip_acceptance::read(FABRIC);
    let grant = resource_body(
        &text,
        "google_storage_bucket_iam_member",
        "fabricd_segment_writer",
    );
    let field = |name: &str| -> String {
        grant
            .lines()
            .find_map(|l| {
                let l = l.trim();
                l.strip_prefix(name)
                    .and_then(|r| r.trim_start().strip_prefix('='))
                    .map(|v| v.trim().to_string())
            })
            .unwrap_or_else(|| panic!("the grant has no {name}"))
    };
    assert_eq!(field("role"), "\"roles/storage.objectCreator\"");
    assert_eq!(field("bucket"), "module.data.segment_bucket");
    assert_eq!(
        field("member"),
        "\"serviceAccount:${google_service_account.fabricd[0].email}\"",
        "the segment writer is not the broker's own runtime identity"
    );
    // Gated on the bucket's flag, and on a broker, or the grant names a
    // bucket that was never created.
    assert!(
        field("count").contains("var.enable_cloud_storage")
            && field("count").contains("var.event_fabric_broker != null"),
        "the grant is not gated on both the broker and Cloud Storage: {}",
        field("count")
    );
}

#[test]
fn no_other_storage_grant_is_made_to_the_broker_identity() {
    // Premise: the broker's identity exists in this file, so "none other"
    // means something.
    let text = qip_acceptance::read(FABRIC);
    assert!(text.contains("resource \"google_service_account\" \"fabricd\""));
    let mut storage_grants = 0;
    for path in qip_acceptance::files_with_extension("infrastructure/terraform", "tf") {
        let body = std::fs::read_to_string(&path).expect("readable");
        for (at, _) in body.match_indices("resource \"google_storage_bucket_iam_") {
            let rest = &body[at..];
            let end = rest.find("\n}\n").unwrap_or(rest.len());
            let resource = &rest[..end];
            if resource.contains("google_service_account.fabricd") {
                storage_grants += 1;
                assert!(
                    resource.contains(
                        "\"google_storage_bucket_iam_member\" \"fabricd_segment_writer\""
                    ),
                    "{}: a storage grant to the broker identity other than the segment writer: {}",
                    path.display(),
                    resource.lines().next().unwrap_or("")
                );
            }
        }
    }
    assert_eq!(
        storage_grants, 1,
        "the broker holds {storage_grants} storage grants, not one"
    );
    // And nothing at project level beyond the telemetry pair.
    let project = resource_body(&text, "google_project_iam_member", "fabricd_telemetry");
    assert!(
        project.contains("roles/logging.logWriter")
            && project.contains("roles/monitoring.metricWriter"),
        "premise: the telemetry grant was not read"
    );
    assert!(
        !project.contains("storage."),
        "the broker's project-level grant names a storage role"
    );
}

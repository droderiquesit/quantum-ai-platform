//! The post-deploy check for R12-CICD-9112: what Kargo promoted is what
//! deploy.yml built once. `scripts/post-deploy/promoted-digest-equals-built.sh`
//! is run here on Stage lists shaped like `kubectl get stages -o json`
//! (`.status.freightHistory[0].items[].images[]`, the CRD's own shape), with
//! the matching digest admitted first and then each way it can differ.

#![allow(clippy::expect_used)]

use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

const SCRIPT: &str = "scripts/post-deploy/promoted-digest-equals-built.sh";

fn digest(digit: char) -> String {
    format!("sha256:{}", digit.to_string().repeat(64))
}

fn stage(name: &str, images: &[(&str, String)]) -> Value {
    json!({
        "metadata": {"name": name},
        "status": {"freightHistory": [{"items": {"warehouse": {"images": images.iter().map(|(repo, d)| json!({
            "repoURL": format!("europe-docker.pkg.dev/p/r/{repo}"), "digest": d, "tag": "x"
        })).collect::<Vec<_>>()}}}]}
    })
}

fn run(name: &str, stages: Value, built: &str) -> (Option<i32>, String) {
    let dir = std::env::temp_dir().join(format!("qip-promoted-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    std::fs::write(
        dir.join("stages.json"),
        json!({"items": stages}).to_string(),
    )
    .expect("stages");
    std::fs::write(dir.join("built.txt"), built).expect("built");
    let output = Command::new("bash")
        .arg(Path::new(&qip_acceptance::repository_root()).join(SCRIPT))
        .arg(dir.join("stages.json"))
        .arg(dir.join("built.txt"))
        .output()
        .unwrap_or_else(|error| panic!("bash could not run the verifier: {error}"));
    let _ = std::fs::remove_dir_all(&dir);
    (
        output.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

/// The same digest in every stage is admitted; a stage holding another digest
/// for the same image is refused, naming the stage and both digests.
///
/// Mutation: change the comparison to always equal (the second case then exits
/// 0), or compare only the first stage.
#[test]
fn a_promoted_digest_that_equals_the_built_one_is_admitted_and_a_differing_one_exits_1() {
    let built = format!("qip-api {}\nqip-portal {}\n", digest('a'), digest('b'));
    let good = json!([
        stage(
            "dev",
            &[("qip-api", digest('a')), ("qip-portal", digest('b'))]
        ),
        stage(
            "test",
            &[("qip-api", digest('a')), ("qip-portal", digest('b'))]
        ),
    ]);
    let (code, out) = run("good", good, &built);
    assert_eq!(code, Some(0), "{out}");
    assert!(
        out.contains("(4 compared)"),
        "premise: four images were compared: {out}"
    );

    let differing = json!([
        stage("dev", &[("qip-api", digest('a'))]),
        stage("test", &[("qip-api", digest('c'))]),
    ]);
    let (code, out) = run("differs", differing, &built);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("stage test") && out.contains(&digest('c')) && out.contains(&digest('a')),
        "the refusal names the stage and both digests: {out}"
    );
}

/// An image promoted that no build recorded, a Stage list with nothing
/// promoted (nothing proven), and a Stage with no digest are each a failure;
/// an unreadable or malformed input is status 2, never a pass.
///
/// Mutation: drop the unbuilt-image arm, the compared-nothing arm or the
/// digest shape check.
#[test]
fn an_unbuilt_image_an_empty_promotion_and_a_malformed_input_are_each_refused() {
    let built = format!("qip-api {}\n", digest('a'));
    let (code, out) = run(
        "unbuilt",
        json!([stage("dev", &[("qip-other", digest('a'))])]),
        &built,
    );
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("no build recorded"), "{out}");

    let never = json!([{"metadata": {"name": "dev"}, "status": {}}]);
    let (code, out) = run("nothing-promoted", never, &built);
    assert_eq!(code, Some(1), "{out}");
    assert!(out.contains("nothing was proven"), "{out}");

    let (code, out) = run(
        "no-digest",
        json!([stage("dev", &[("qip-api", String::new())])]),
        &built,
    );
    assert_eq!(code, Some(1), "{out}");

    for (name, bad) in [
        ("short", "qip-api sha256:abc\n"),
        ("empty", ""),
        ("bare", "qip-api\n"),
    ] {
        let (code, out) = run(
            name,
            json!([stage("dev", &[("qip-api", digest('a'))])]),
            bad,
        );
        assert_eq!(code, Some(2), "built list `{bad}` was admitted: {out}");
    }
}

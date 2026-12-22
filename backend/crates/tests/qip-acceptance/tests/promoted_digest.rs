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

const BUILT: &str = "scripts/post-deploy/built-digests.sh";
const WAREHOUSE: &str = "infrastructure/gitops/kargo/base/warehouse.yaml";

/// The images the warehouse subscribes to, as the last path component of each
/// `repoURL`.
fn warehouse_images() -> Vec<String> {
    qip_acceptance::read(WAREHOUSE)
        .lines()
        .filter_map(|line| line.trim().strip_prefix("repoURL:"))
        .map(|repo| {
            repo.trim()
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

/// Run `built-digests.sh` with a fake `gcloud` that answers each
/// `images describe` from `answers` (image name -> digest, absent = nothing).
fn run_built(
    name: &str,
    project: &str,
    sha: &str,
    answers: &[(&str, String)],
) -> (Option<i32>, String, String) {
    let dir = std::env::temp_dir().join(format!("qip-built-{}-{name}", std::process::id()));
    std::fs::create_dir_all(dir.join("bin")).expect("scratch");
    let mut cases = String::new();
    for (image, digest) in answers {
        cases.push_str(&format!("  */{image}:*) echo '{digest}' ;;\n"));
    }
    let fake = format!(
        "#!/usr/bin/env bash\n[ \"$1 $2 $3\" = \"artifacts docker images\" ] || exit 1\ncase \"$5\" in\n{cases}  *) exit 1 ;;\nesac\n"
    );
    std::fs::write(dir.join("bin/gcloud"), fake).expect("fake");
    Command::new("chmod")
        .arg("+x")
        .arg(dir.join("bin/gcloud"))
        .status()
        .expect("chmod");
    let output = Command::new("bash")
        .arg(Path::new(&qip_acceptance::repository_root()).join(BUILT))
        .arg(project)
        .arg(sha)
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", dir.join("bin").display()),
        )
        .output()
        .unwrap_or_else(|error| panic!("bash could not run built-digests.sh: {error}"));
    let _ = std::fs::remove_dir_all(&dir);
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

/// The writer of the verifier's input emits exactly one `<image> <digest>`
/// line for each image the warehouse subscribes to, refuses an image the
/// registry does not hold, and refuses a malformed project or commit.
///
/// Mutation: stop reading the warehouse (a fixed list), emit a line twice,
/// accept an empty digest, or skip the project check; each fails.
#[test]
fn built_digests_script_emits_one_line_per_warehouse_image() {
    let images = warehouse_images();
    assert!(
        images.len() >= 3,
        "premise: the warehouse names its images, read {images:?}"
    );
    let answers: Vec<(&str, String)> = images
        .iter()
        .enumerate()
        .map(|(at, image)| {
            (
                image.as_str(),
                digest(char::from(b'a' + u8::try_from(at).expect("few images"))),
            )
        })
        .collect();
    let (code, out, err) = run_built("all", "algorik-qip-dev", SHA, &answers);
    assert_eq!(code, Some(0), "{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines.len(),
        images.len(),
        "one line per warehouse image: {out}"
    );
    for (image, d) in &answers {
        assert!(
            lines.contains(&format!("{image} {d}").as_str()),
            "no `{image} {d}` line in {out}"
        );
    }

    let (code, _, err) = run_built(
        "missing",
        "algorik-qip-dev",
        SHA,
        &answers[..answers.len() - 1],
    );
    assert_eq!(
        code,
        Some(1),
        "an image the registry lacks was admitted: {err}"
    );
    assert!(err.contains(&images[images.len() - 1]), "{err}");
    assert_eq!(
        run_built("badproject", "Not A Project", SHA, &answers).0,
        Some(2)
    );
    assert_eq!(
        run_built("badsha", "algorik-qip-dev", "v1.0", &answers).0,
        Some(2)
    );
}

/// A Stage that holds an image the warehouse does not subscribe to is a
/// promotion nobody built: the verifier fed the writer's output exits 1.
///
/// Mutation: drop the unbuilt-image arm of the verifier.
#[test]
fn a_stage_promoted_an_image_outside_the_warehouse_set_exits_1() {
    let images = warehouse_images();
    let built: String = images
        .iter()
        .map(|image| format!("{image} {}\n", digest('a')))
        .collect();
    let mut held: Vec<(&str, String)> = images.iter().map(|i| (i.as_str(), digest('a'))).collect();
    let (code, out) = run("warehouse-set", json!([stage("dev", &held)]), &built);
    assert_eq!(
        code,
        Some(0),
        "premise: the warehouse set promoted as built passes: {out}"
    );
    held.push(("qip-edge-node", digest('a')));
    let (code, out) = run("outside-set", json!([stage("dev", &held)]), &built);
    assert_eq!(code, Some(1), "{out}");
    assert!(
        out.contains("qip-edge-node") && out.contains("no build recorded"),
        "{out}"
    );
}

/// Kargo keeps ten freight selections per Stage, newest first. The verifier
/// reads the current one, `freightHistory[0]`: an older selection that was
/// deployed and replaced is not what the Stage holds now.
///
/// Mutation: read `freightHistory[1]` in the script; the good-current case
/// then fails on the stale digest and the bad-current case passes.
#[test]
fn the_verifier_reads_the_current_freight_of_a_two_deep_history_and_not_the_older_one() {
    let built = format!("qip-api {}\n", digest('a'));
    let item = |d: String| json!({"items": {"warehouse": {"images": [{"repoURL": "r/p/qip-api", "digest": d, "tag": "x"}]}}});
    let history = |current: String, older: String| json!([{"metadata": {"name": "dev"}, "status": {"freightHistory": [item(current), item(older)]}}]);
    let (code, out) = run("current-good", history(digest('a'), digest('c')), &built);
    assert_eq!(
        code,
        Some(0),
        "the older, replaced selection was read: {out}"
    );
    let (code, out) = run("current-bad", history(digest('c'), digest('a')), &built);
    assert_eq!(
        code,
        Some(1),
        "a stale-but-matching older selection hid a wrong current one: {out}"
    );
}

/// The warehouse subscribes to the same images its freight criteria compares,
/// and each is an image `deploy.yml` builds: three independent statements of
/// one list. The writer reads the first, so a drift between the others would
/// make the verifier prove the wrong set.
///
/// Mutation: add an image to the subscriptions only, or to the criteria only,
/// or rename one in the registry path.
#[test]
fn the_warehouse_subscriptions_equal_the_images_its_criteria_compare_and_deploy_builds() {
    let warehouse = qip_acceptance::read(WAREHOUSE);
    let mut subscribed = warehouse_images();
    let mut compared: Vec<String> = warehouse
        .split("imageFrom('")
        .skip(1)
        .filter_map(|rest| rest.split('\'').next())
        .map(|repo| repo.rsplit('/').next().unwrap_or_default().to_string())
        .collect();
    subscribed.sort();
    compared.sort();
    compared.dedup();
    assert!(
        subscribed.len() >= 3,
        "premise: subscriptions were read: {subscribed:?}"
    );
    assert_eq!(
        subscribed, compared,
        "subscriptions and the freight criteria name different images"
    );
    let deploy = qip_acceptance::read(".github/workflows/deploy.yml");
    for image in &subscribed {
        assert!(
            deploy
                .lines()
                .any(|line| line.trim() == format!("- {image}")),
            "{image} is subscribed to but deploy.yml's build matrix has no such binary"
        );
    }
}

//! R12-SEC-10050: every workload holds only the grants it uses.
//!
//! `workload_identity.rs` bounds what each identity *may* be granted. What it
//! *uses* is only knowable from a deployed project, through Google's IAM
//! Recommender; `scripts/iam-usage-export.sh` exports that per account into
//! `docs/ops/iam-usage/<env>.json` after a deploy (decision 33.265). A reader
//! on 2026-12-11 refuted the row because nothing existed to carry a finding
//! from the project back into the tree, so "remove unused roles" was a
//! sentence with no check behind it.
//!
//! This suite is that check. It runs the export script against a committed
//! fixture of recorded gcloud output, so the export's shape is proven without
//! a project; and it holds every unused role in every committed export to a
//! disposition in `docs/ops/iam-usage/dispositions.txt`: removed from the
//! Terraform file that granted it, or kept with a reason.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::{read, repository_root};
use serde_json::Value;
use std::collections::BTreeSet;
use std::process::Command;

const DISPOSITIONS: &str = "docs/archive/ops/iam-usage/dispositions.txt";

/// The roles a Terraform text names outside comments, as `workload_identity.rs`
/// reads them.
fn roles_in(text: &str) -> BTreeSet<String> {
    let mut roles = BTreeSet::new();
    for line in text.lines() {
        let mut rest = line.split('#').next().unwrap_or("");
        while let Some(start) = rest.find("\"roles/") {
            let after = &rest[start + 1..];
            let end = after.find('"').unwrap_or(after.len());
            roles.insert(after[..end].to_string());
            rest = &after[end..];
        }
    }
    roles
}

/// Every reason an export and the dispositions disagree.
///
/// `granted_in` answers which roles a repository file names, so the check can
/// be driven against a synthetic tree as well as the real one.
fn findings(
    export: &Value,
    dispositions: &str,
    granted_in: &dyn Fn(&str) -> Option<BTreeSet<String>>,
) -> Vec<String> {
    let env = export["environment"].as_str().unwrap_or("");
    let mut problems = Vec::new();
    let lines: Vec<Vec<&str>> = dispositions
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .map(|line| line.splitn(5, char::is_whitespace).collect())
        .collect();
    let Some(accounts) = export["accounts"].as_object() else {
        return vec![format!("{env}: the export has no accounts object")];
    };
    for (email, entry) in accounts {
        let Some(unused) = entry["unused"].as_array() else {
            problems.push(format!("{env}: {email} has no unused list"));
            continue;
        };
        for role in unused.iter().filter_map(Value::as_str) {
            let matching: Vec<&Vec<&str>> = lines
                .iter()
                .filter(|l| l.len() >= 3 && l[0] == env && l[1] == email && l[2] == role)
                .collect();
            let [line] = matching.as_slice() else {
                problems.push(format!(
                    "{env}: {email} holds {role}, which the recommender found unused, and {} \
                     disposition line(s) name it; exactly one must say removed or kept",
                    matching.len()
                ));
                continue;
            };
            match (line.get(3).copied(), line.get(4).copied()) {
                (Some("removed"), Some(file)) => match granted_in(file.trim()) {
                    None => problems.push(format!(
                        "{env}: {email} {role} is marked removed from {file}, which is not in \
                         the tree"
                    )),
                    Some(roles) if roles.contains(role) => problems.push(format!(
                        "{env}: {email} {role} is marked removed, but {file} still grants it"
                    )),
                    Some(_) => {}
                },
                (Some("kept"), Some(reason)) if reason.split_whitespace().count() >= 5 => {}
                (Some("kept"), _) => problems.push(format!(
                    "{env}: {email} {role} is kept with no reason in words; a kept unused role \
                     is a grant nobody can defend later"
                )),
                (other, _) => problems.push(format!(
                    "{env}: {email} {role} has disposition {other:?}, not removed or kept"
                )),
            }
        }
    }
    problems
}

fn tree_roles(file: &str) -> Option<BTreeSet<String>> {
    if !file.starts_with("infrastructure/") || !file.ends_with(".tf") {
        return None;
    }
    std::fs::read_to_string(repository_root().join(file))
        .ok()
        .map(|text| roles_in(&text))
}

fn fixture_export() -> Value {
    let root = repository_root();
    let output = Command::new("bash")
        .arg(root.join("scripts/iam-usage-export.sh"))
        .args(["dev", "--offline"])
        .arg(root.join("docs/archive/ops/iam-usage/fixture"))
        .output()
        .expect("bash runs");
    assert!(
        output.status.success(),
        "the export script failed on the fixture: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("the export is JSON")
}

/// The export script, run offline against recorded gcloud output. Each
/// property is one a wrong transform would break silently: the project is the
/// committed dev one, people and groups are not workload identities, a
/// dismissed recommendation is not a finding, and a replacement's `add` is
/// not mistaken for a removal.
#[test]
fn the_export_script_renders_recorded_recommender_output_per_service_account() {
    let export = fixture_export();
    assert_eq!(export["environment"], "dev");
    assert_eq!(
        export["project"], "algorik-qip-dev",
        "the export names a project other than dev's committed project_id"
    );
    let accounts = export["accounts"].as_object().expect("an accounts object");
    let emails: Vec<&String> = accounts.keys().collect();
    assert_eq!(
        emails,
        [
            "qip-dev-api@example-project.iam.gserviceaccount.com",
            "qip-dev-deepbrain@example-project.iam.gserviceaccount.com"
        ],
        "the export holds something other than exactly the fixture's two service accounts; a \
         user: or group: member is a person, not a workload"
    );
    let api = &accounts["qip-dev-api@example-project.iam.gserviceaccount.com"];
    assert_eq!(
        api["unused"],
        serde_json::json!(["roles/storage.objectViewer"]),
        "the api's unused roles are wrong; the dismissed logWriter recommendation must not count"
    );
    assert_eq!(
        api["granted"],
        serde_json::json!(["roles/logging.logWriter", "roles/storage.objectViewer"])
    );
    // A replacement written as a whole new binding, `value` an object with a
    // role and members, beside a member that is not a string and a person:
    // the run must not crash, must record the workload's replacement, and
    // must drop the other two (a reader on 2026-12-11 found the export read
    // only the path-filter form and failed on this one).
    assert_eq!(
        api["replacement"],
        serde_json::json!(["roles/storage.objectCreator"]),
        "a replacement given as a binding object was not recorded for the service account"
    );
    let brain = &accounts["qip-dev-deepbrain@example-project.iam.gserviceaccount.com"];
    assert_eq!(
        brain["unused"],
        serde_json::json!(["roles/monitoring.metricWriter"])
    );
    assert_eq!(
        brain["replacement"],
        serde_json::json!(["roles/monitoring.timeSeriesWriter"]),
        "a replacement recommendation's add was not recorded as a replacement"
    );
}

/// The check every committed export is held to, driven against the fixture's
/// export: it must refuse an unused role with no disposition, a removal that
/// did not happen, and a keep with no reason, and admit each done properly.
#[test]
fn the_disposition_check_refuses_an_unanswered_unused_role_and_admits_an_answered_one() {
    let export = fixture_export();
    const API: &str = "qip-dev-api@example-project.iam.gserviceaccount.com";
    const BRAIN: &str = "qip-dev-deepbrain@example-project.iam.gserviceaccount.com";
    let tree = |file: &str| -> Option<BTreeSet<String>> {
        match file {
            "infrastructure/terraform/still.tf" => Some(
                ["roles/storage.objectViewer"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
            ),
            "infrastructure/terraform/gone.tf" => Some(BTreeSet::new()),
            _ => None,
        }
    };

    let none = findings(&export, "", &tree);
    assert_eq!(
        none.len(),
        2,
        "with no dispositions both unused roles must be findings: {none:?}"
    );

    let answered = format!(
        "dev {API} roles/storage.objectViewer removed infrastructure/terraform/gone.tf\n\
         dev {BRAIN} roles/monitoring.metricWriter kept replaced by timeSeriesWriter in the next change\n"
    );
    assert_eq!(findings(&export, &answered, &tree), Vec::<String>::new());

    let not_removed = answered.replace("gone.tf", "still.tf");
    let found = findings(&export, &not_removed, &tree);
    assert!(
        found.len() == 1 && found[0].contains("still grants it"),
        "a removal the file contradicts was admitted: {found:?}"
    );

    let unreasoned = format!(
        "dev {API} roles/storage.objectViewer removed infrastructure/terraform/gone.tf\n\
         dev {BRAIN} roles/monitoring.metricWriter kept\n"
    );
    let found = findings(&export, &unreasoned, &tree);
    assert!(
        found.len() == 1 && found[0].contains("no reason"),
        "a keep with no reason was admitted: {found:?}"
    );

    let other_env = answered.replace("dev ", "test ");
    assert_eq!(
        findings(&export, &other_env, &tree).len(),
        2,
        "a disposition for another environment answered dev's finding"
    );

    let twice = format!("{answered}{answered}");
    assert_eq!(
        findings(&export, &twice, &tree).len(),
        2,
        "two dispositions for one role were admitted; exactly one decides"
    );
}

/// Every committed export, against the committed dispositions and the
/// Terraform tree. No export is committed until dev is deployed and the
/// script is run (decision 33.265), so today this holds the directory's
/// shape; from the first export on, it holds every finding.
#[test]
fn every_unused_role_in_a_committed_export_has_a_disposition() {
    let dispositions = read(DISPOSITIONS);
    let dir = repository_root().join("docs/archive/ops/iam-usage");
    assert!(
        dir.join("README.md").is_file(),
        "premise: docs/ops/iam-usage/README.md says what lands here"
    );
    let mut exports = 0usize;
    for entry in std::fs::read_dir(&dir).expect("the directory is readable") {
        let path = entry.expect("an entry").path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        // observation.json is the window marker, not an export; it is read
        // by the_dev_export_is_required_once_the_observation_window_has_passed.
        if name == "observation.json" {
            continue;
        }
        let Some(env) = name.strip_suffix(".json") else {
            continue;
        };
        assert!(
            ["dev", "test", "stage", "prod"].contains(&env),
            "docs/ops/iam-usage/{name} is not named for an environment"
        );
        let export: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("read")).expect("JSON");
        assert_eq!(
            export["environment"], env,
            "docs/ops/iam-usage/{name} holds another environment's findings"
        );
        let problems = findings(&export, &dispositions, &tree_roles);
        assert!(problems.is_empty(), "{problems:#?}");
        exports += 1;
    }
    // The count is printed rather than asserted: zero is the truthful state
    // until the deploy, and a test that demanded one would be a test that
    // asked for a fabricated export.
    println!("committed IAM usage exports checked: {exports}");
}

/// The post-deploy step reads the IAM Recommender, so the project must have
/// it on. A check that can only run once somebody enables an API by hand is
/// the shape a reader refuted earlier rows for: a post-deploy check that
/// fails on the committed deployed configuration.
#[test]
fn the_recommender_the_export_reads_is_enabled_by_the_configuration() {
    let services = read("infrastructure/terraform/modules/services/main.tf");
    let code: Vec<String> = services
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim().to_string())
        .collect();
    let always = code
        .iter()
        .position(|line| line == "always = {")
        .expect("premise: the services module has an always map");
    let close = always
        + code[always..]
            .iter()
            .position(|line| line == "}")
            .expect("the always map closes");
    assert!(
        code[always..close]
            .iter()
            .any(|line| line.starts_with("\"recommender.googleapis.com\" =")),
        "recommender.googleapis.com is not in the services module's always map, so \
         scripts/iam-usage-export.sh fails on the deployed project"
    );
    let script = read("scripts/iam-usage-export.sh");
    assert!(
        script.contains("--recommender=google.iam.policy.Recommender"),
        "premise: the export reads the IAM policy recommender"
    );
}

/// Days since 1970-01-01 for a `YYYY-MM-DD` date, or None if it is not one.
/// Howard Hinnant's days_from_civil, so no date crate is needed.
fn day_number(date: &str) -> Option<i64> {
    let mut parts = date.split('-');
    let (y, m, d): (i64, i64, i64) = (
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    );
    if parts.next().is_some()
        || !(1..=12).contains(&m)
        || !(1..=31).contains(&d)
        || date.len() != 10
    {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Whether the committed export answers the observation window, given the
/// day dev was deployed, today, the window, and the export's own date (None
/// when no export is committed). Err names what is missing.
fn export_due(
    deployed_on: Option<i64>,
    today: i64,
    window_days: i64,
    exported_on: Option<i64>,
) -> Result<(), String> {
    let Some(deployed) = deployed_on else {
        return Ok(());
    };
    let closes = deployed + window_days;
    if today < closes {
        return Ok(());
    }
    match exported_on {
        None => Err(format!(
            "dev was deployed {} days ago and the {window_days}-day window has closed, but no \
             docs/ops/iam-usage/dev.json is committed",
            today - deployed
        )),
        Some(exported) if exported < closes => Err(format!(
            "the committed dev export was taken {} days before the {window_days}-day window \
             closed; export again after it",
            closes - exported
        )),
        Some(_) => Ok(()),
    }
}

/// The rule on fixed dates, so it is proven without waiting for a calendar.
#[test]
fn the_export_is_due_from_the_day_the_window_closes_and_not_before() {
    let deployed = day_number("2027-01-01").expect("a date");
    assert_eq!(day_number("1970-01-01"), Some(0), "premise: the epoch");
    assert_eq!(
        day_number("2027-04-01").map(|d| d - deployed),
        Some(90),
        "premise: 90 days"
    );
    assert_eq!(
        day_number("2027-13-01"),
        None,
        "a month that does not exist is refused"
    );
    assert!(
        export_due(None, deployed + 400, 90, None).is_ok(),
        "not deployed: nothing due"
    );
    assert!(
        export_due(Some(deployed), deployed + 89, 90, None).is_ok(),
        "day 89: not yet due"
    );
    assert!(
        export_due(Some(deployed), deployed + 90, 90, None).is_err(),
        "day 90 with no export was admitted"
    );
    assert!(
        export_due(Some(deployed), deployed + 120, 90, Some(deployed + 10)).is_err(),
        "an export taken inside the window was admitted as the answer to it"
    );
    assert!(export_due(Some(deployed), deployed + 120, 90, Some(deployed + 95)).is_ok());
}

/// R12-SEC-10050 (decision 33.265). Once docs/ops/iam-usage/observation.json
/// says dev was deployed, the suite stops passing on zero exports from the day
/// the 90-day window closes: a dev.json exported on or after that day must be
/// committed. Before the deploy, `deployed_on` is null and nothing is due,
/// which is the truthful state today; the release step sets the date in the
/// deploying change. A reader on 2026-12-11 found the disposition check
/// passed vacuously forever with no export, which is the failure this ends.
#[test]
fn the_dev_export_is_required_once_the_observation_window_has_passed() {
    let marker: Value = serde_json::from_str(&read("docs/archive/ops/iam-usage/observation.json"))
        .expect("the marker parses");
    assert_eq!(marker["environment"], "dev", "premise: the marker is dev's");
    let window = marker["window_days"].as_i64().expect("window_days");
    assert_eq!(
        window, 90,
        "the observation window is not the recommender's 90 days"
    );
    let deployed_on = match &marker["deployed_on"] {
        Value::Null => None,
        Value::String(date) => Some(
            day_number(date).unwrap_or_else(|| panic!("deployed_on {date:?} is not YYYY-MM-DD")),
        ),
        other => panic!("deployed_on is {other}, not null or a date"),
    };
    let today = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock after 1970")
        .as_secs() as i64
        / 86_400;
    let export_path = repository_root().join("docs/archive/ops/iam-usage/dev.json");
    let exported_on = export_path.is_file().then(|| {
        let export: Value =
            serde_json::from_str(&std::fs::read_to_string(&export_path).expect("read"))
                .expect("JSON");
        let date = export["exported_on"]
            .as_str()
            .expect("the export records exported_on");
        day_number(date).expect("exported_on is a date")
    });
    if let Err(problem) = export_due(deployed_on, today, window, exported_on) {
        panic!("{problem}");
    }
}

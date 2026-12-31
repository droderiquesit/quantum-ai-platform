//! The tenant foundation (ADR 0118): `infrastructure/foundation`, the root the
//! owner applies once, and `scripts/bootstrap-foundation.sh`, the one command
//! that applies it.
//!
//! The Terraform half is planned by `infrastructure/foundation/tests/`; what
//! lives here is what a plan cannot see — agreement with the platform root,
//! what the committed files must never hold, and how the script behaves before
//! it touches anything.

use qip_acceptance::{read, repository_root};

const FOUNDATION_VARIABLES: &str = "infrastructure/foundation/variables.tf";
const FOUNDATION_TFVARS: &str = "infrastructure/foundation/terraform.tfvars";
const SERVICES_MODULE: &str = "infrastructure/terraform/modules/services/main.tf";
const SCRIPT: &str = "scripts/bootstrap-foundation.sh";

/// The quoted `*.googleapis.com` names between a line opening `opening` and
/// the first line after it that closes the block with `closing`.
fn apis_in_block(text: &str, opening: &str, closing: &str) -> Vec<String> {
    let mut apis = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if !inside {
            inside = trimmed.starts_with(opening);
            continue;
        }
        if trimmed == closing {
            break;
        }
        if trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('"')
            && let Some((name, _)) = rest.split_once('"')
            && name.ends_with(".googleapis.com")
        {
            apis.push(name.to_string());
        }
    }
    apis.sort();
    apis
}

/// The foundation enables, in every environment project, exactly the APIs the
/// platform root's `modules/services` enables unconditionally.
///
/// Two lists of one fact. `bootstrap-deploy.sh` runs before the platform
/// root's first apply and needs IAM, STS and Storage on in a project the
/// foundation just created; an API the root later starts needing
/// unconditionally and the foundation does not enable is a first apply that
/// stops on `SERVICE_DISABLED` partway through, which is the failure
/// `modules/services` was written to end. An API here and not there is one the
/// platform never asked for, enabled in every project for nobody.
#[test]
fn the_foundation_enables_exactly_the_platform_roots_unconditional_apis() {
    let platform = apis_in_block(&read(SERVICES_MODULE), "always = {", "}");
    let foundation = apis_in_block(
        &read(FOUNDATION_VARIABLES),
        "variable \"platform_apis\"",
        "}",
    );
    // Premise: both parses found a list, so equality is not two empties.
    assert!(
        platform.len() >= 10 && foundation.len() >= 10,
        "the parse found {} platform APIs and {} foundation APIs; one of the two blocks moved \
         and this test would compare nothing",
        platform.len(),
        foundation.len()
    );
    assert_eq!(
        foundation, platform,
        "{FOUNDATION_VARIABLES}'s platform_apis and {SERVICES_MODULE}'s `always` set disagree"
    );
}

/// The committed foundation inputs hold no account identifier, and prod is
/// declared and off.
///
/// ORG_ID, BILLING_ACCOUNT_ID and the prefix are runtime inputs: an
/// organisation id or a billing account id in the tree is an account
/// identifier published with every clone (00-enterprise-governance.md). And a
/// prod project created by default would be the one environment every
/// workflow refuses, holding a billing link nobody uses.
#[test]
fn the_foundation_commits_no_account_identifier_and_keeps_prod_off() {
    let tfvars = read(FOUNDATION_TFVARS);
    let live: Vec<&str> = tfvars
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    // Premise: the file has assignments, so "no forbidden key" is not about
    // an empty file.
    assert!(
        live.iter().any(|line| line.starts_with("environments")),
        "{FOUNDATION_TFVARS} no longer declares `environments`"
    );
    for key in ["org_id", "billing_account_id", "prefix"] {
        assert!(
            !live
                .iter()
                .any(|line| line.split('=').next().map(str::trim) == Some(key)),
            "{FOUNDATION_TFVARS} commits `{key}`, a runtime input that must never be in the tree"
        );
    }

    // A billing account id has a fixed shape; none may appear in the root's
    // configuration or its committed values. The test harness's invented one
    // lives under `tests/` and is excluded by walking only the root's files.
    for file in [
        "infrastructure/foundation/main.tf",
        "infrastructure/foundation/variables.tf",
        "infrastructure/foundation/outputs.tf",
        "infrastructure/foundation/versions.tf",
        FOUNDATION_TFVARS,
    ] {
        let text = read(file);
        let bytes = text.as_bytes();
        let shaped = (0..bytes.len().saturating_sub(19)).any(|start| {
            let window = &bytes[start..start + 20];
            window.iter().enumerate().all(|(index, byte)| match index {
                6 | 13 => *byte == b'-',
                _ => byte.is_ascii_digit() || (b'A'..=b'F').contains(byte),
            })
        });
        assert!(!shaped, "{file} contains a billing-account-shaped id");
    }

    let prod = live
        .iter()
        .find(|line| line.starts_with("prod "))
        .unwrap_or_else(|| panic!("{FOUNDATION_TFVARS} does not declare prod"));
    let collapsed: String = prod.split_whitespace().collect();
    assert!(
        collapsed.contains("enabled=false"),
        "{FOUNDATION_TFVARS} turns prod on: {prod}"
    );
    let dev = live
        .iter()
        .find(|line| line.starts_with("dev "))
        .unwrap_or_else(|| panic!("{FOUNDATION_TFVARS} does not declare dev"));
    assert!(
        dev.split_whitespace()
            .collect::<String>()
            .contains("enabled=true"),
        "{FOUNDATION_TFVARS} turns dev off, so the owner's one command creates no project: {dev}"
    );
}

/// The script never creates a key, never auto-approves, never pushes, and
/// applies only the plan it showed.
///
/// Read on its executable lines: comments and `echo`s may name what it does
/// not do, and the instructions it prints for the owner name `git push`.
#[test]
fn the_foundation_script_never_mints_a_key_never_auto_approves_and_applies_only_the_plan_it_showed()
{
    let source = read(SCRIPT);
    let executable: Vec<&str> = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("echo"))
        .collect();
    // Premise: there is a script here at all.
    assert!(
        executable.len() > 50,
        "{SCRIPT} has {} executable lines",
        executable.len()
    );
    for forbidden in ["keys create", "auto-approve", "git push", "git commit"] {
        let hits: Vec<&&str> = executable
            .iter()
            .filter(|line| line.contains(forbidden))
            .collect();
        assert!(hits.is_empty(), "{SCRIPT} runs `{forbidden}`: {hits:?}");
    }
    let applies: Vec<&&str> = executable
        .iter()
        .filter(|line| line.split_whitespace().any(|word| word == "apply"))
        .collect();
    assert_eq!(
        applies,
        vec![&"tf apply -input=false \"${plan_file}\""],
        "{SCRIPT} applies something other than the saved plan it showed"
    );
    let confirm = source
        .find("confirm \"Apply exactly this plan?\"")
        .unwrap_or_else(|| panic!("{SCRIPT} applies without asking"));
    let apply = source
        .find("tf apply -input=false \"${plan_file}\"")
        .expect("the apply line was found above");
    let plan = source
        .find("tf plan -input=false")
        .unwrap_or_else(|| panic!("{SCRIPT} never shows a plan"));
    assert!(
        plan < confirm && confirm < apply,
        "{SCRIPT} must plan, then ask, then apply — in that order"
    );
}

fn on_path(tool: &str) -> std::path::PathBuf {
    let path = std::env::var("PATH").unwrap_or_default();
    path.split(':')
        .filter(|directory| !directory.is_empty())
        .map(|directory| std::path::Path::new(directory).join(tool))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| panic!("`{tool}` is not on PATH, and this test drives a shell script"))
}

/// The script refuses malformed arguments before it looks for a single tool,
/// and admits well-formed ones as far as the tool check — driven, not read.
///
/// The child's PATH holds only what the script uses before that check
/// (`dirname`, `sed`, `head`, `bash`), so `missing: gcloud …` is the
/// deterministic end of every admitted case and this test cannot reach a
/// cloud API on a machine that has `gcloud` installed. The shapes are the
/// foundation root's own validations; a script wider than them would create a
/// seed project and a bucket before Terraform refused the same prefix.
#[test]
fn the_foundation_script_refuses_malformed_arguments_before_any_tool_and_admits_well_formed_ones() {
    let bash = on_path("bash");
    let workspace = std::env::temp_dir().join(format!("qip-foundation-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&workspace);
    let bin = workspace.join("bin");
    std::fs::create_dir_all(&bin).expect("the sandboxed bin is creatable");
    for tool in ["dirname", "sed", "head", "bash"] {
        std::os::unix::fs::symlink(on_path(tool), bin.join(tool))
            .unwrap_or_else(|error| panic!("cannot place {tool} in the sandboxed PATH: {error}"));
    }
    let sandboxed = bin.display().to_string();
    let root = repository_root();
    let script = root.join(SCRIPT);
    let run = |arguments: &[&str]| {
        let output = std::process::Command::new(&bash)
            .arg(&script)
            .args(arguments)
            .current_dir(&root)
            .env_clear()
            .env("PATH", &sandboxed)
            .env("HOME", &sandboxed)
            .output()
            .unwrap_or_else(|error| panic!("{SCRIPT} could not be run: {error}"));
        let mut printed = String::from_utf8_lossy(&output.stdout).to_string();
        printed.push_str(&String::from_utf8_lossy(&output.stderr));
        (output.status.code().unwrap_or(-1), printed)
    };

    const BILLING: &str = "0A1B2C-3D4E5F-6A7B8C";
    let refused: [(&[&str], &str); 7] = [
        (&[], "no arguments"),
        (&["none", BILLING, "qip-"], "a prefix ending in a hyphen"),
        (
            &["none", BILLING, "abcdefghijklmnopqrstuvwxy"],
            "a 25-character prefix: <prefix>-stage is 31",
        ),
        (&["none", BILLING, "1qip"], "a prefix starting with a digit"),
        (
            &["none", "0a1b2c-3d4e5f-6a7b8c", "algorik-qip"],
            "a lower-case billing account",
        ),
        (
            &[
                "none",
                "billingAccounts/0A1B2C-3D4E5F-6A7B8C",
                "algorik-qip",
            ],
            "a prefixed billing account",
        ),
        (
            &["organizations/123", BILLING, "algorik-qip"],
            "a prefixed organisation id",
        ),
    ];
    for (arguments, why) in refused {
        let (code, printed) = run(arguments);
        assert!(
            code == 64 || code == 65,
            "{SCRIPT} did not refuse {why} as a usage or data error; it exited {code}: {printed}"
        );
        assert!(
            !printed.contains("missing:"),
            "{SCRIPT} reached the tool check with {why}; the refusal ran after work, not before: \
             {printed}"
        );
    }

    // Admission, both modes, against the committed tree. A guard that refused
    // everything would pass every case above.
    for org in ["none", "123456789012"] {
        let (code, printed) = run(&[org, BILLING, "algorik-qip"]);
        assert_eq!(
            code, 69,
            "{SCRIPT} did not stop at the tool check for well-formed arguments (org {org}); a \
             guard that refuses everything is not a guard. It printed: {printed}"
        );
        assert!(
            printed.contains("missing:") && printed.contains("gcloud"),
            "{SCRIPT} admitted org {org} and did not report the missing tools: {printed}"
        );
    }

    let _ = std::fs::remove_dir_all(&workspace);
}

/// The quoted strings inside the first `vpc_service_controls = {` block of
/// `text` at or after `from`, with whether it sets `enforced = true`.
fn perimeter_block(text: &str, from: usize) -> Option<(std::collections::BTreeSet<String>, bool)> {
    let start = from + text[from..].find("vpc_service_controls = {")?;
    let mut depth = 0usize;
    let mut end = None;
    for (offset, ch) in text[start..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(start + offset);
                    break;
                }
            }
            _ => {}
        }
    }
    let body = &text[start..end?];
    let strings = body
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(|line| {
            line.split('"')
                .skip(1)
                .step_by(2)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    let enforced = body
        .lines()
        .map(|line| line.split_whitespace().collect::<String>())
        .any(|line| line == "enforced=true");
    Some((strings, enforced))
}

#[test]
fn the_dev_perimeter_hunks_plan_exactly_the_values_the_root_harness_proves() {
    // R12-SEC-9129 and R12-SEC-10055 (decisions 33.272 and 33.296). Dev's
    // tfvars is a protected path, so the perimeter reaches it as three
    // protected patches applied at release: the dry-run first enable, the
    // Artifact Registry hunk beside its promotion rule, and the enforcing
    // hunk. The platform root's harness plans the values those hunks carry;
    // this holds the two to each other, so a hunk edited without its plan
    // (or a plan run edited without its hunk) fails here rather than at the
    // first apply.
    let root = repository_root();
    let lanes = root.join("docs/archive/blueprint/lanes");
    let dev = "infrastructure/environments/dev/terraform.tfvars";
    let scratch = std::env::temp_dir().join(format!("qip-9129-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let target = scratch.join(dev);
    std::fs::create_dir_all(target.parent().unwrap_or_else(|| panic!("a parent")))
        .expect("scratch dir");
    std::fs::copy(root.join(dev), &target).expect("copy");
    let apply = |name: &str| {
        let patch = lanes.join(name);
        assert!(patch.is_file(), "premise: {name} exists");
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .args(args)
                .arg(&patch)
                .current_dir(&scratch)
                .output()
                .expect("git runs")
                .status
                .success()
        };
        let patch_text = std::fs::read_to_string(&patch).expect("read the patch");
        let landed = qip_acceptance::patch_added_lines_hold(&patch_text, Some(&[dev]), |file| {
            std::fs::read_to_string(scratch.join(file)).ok()
        });
        if !landed && !git(&["apply", "--check", "-R"]) {
            assert!(
                git(&["apply", "--check"]),
                "{name} applies neither way: stale"
            );
            assert!(git(&["apply"]), "applying {name}");
        }
        read_scratch(&target)
    };
    fn read_scratch(path: &std::path::Path) -> String {
        std::fs::read_to_string(path).expect("read scratch tfvars")
    }

    let harness = read("infrastructure/terraform/tests/security.tftest.hcl");
    let run = |name: &str| {
        let at = harness
            .find(&format!("run \"{name}\""))
            .unwrap_or_else(|| panic!("premise: the root harness has run {name}"));
        perimeter_block(&harness, at).unwrap_or_else(|| panic!("{name} plans no perimeter"))
    };
    let placeholder = "ACCESS_POLICY_NUMBER".to_owned();
    let as_planned = |mut strings: std::collections::BTreeSet<String>| {
        // The harness plans a number where the hunk holds the placeholder
        // the release step replaces; every other string must be identical.
        assert!(
            strings.remove(&placeholder),
            "the hunk names no access-policy placeholder"
        );
        strings.insert("123456".to_owned());
        strings
    };

    apply("wave1204-B83-R12-SEC-9129-protected.patch");
    let first = apply("wave1204-B83-R12-SEC-10055-protected.patch");
    let (hunk, enforced) = perimeter_block(&first, 0).expect("the first enable sets a perimeter");
    assert!(
        !enforced,
        "the first enable is not a dry run (decision 33.296)"
    );
    assert!(
        hunk.contains("artifactregistry.googleapis.com"),
        "premise: the registry hunk restricts Artifact Registry"
    );
    let (planned, planned_enforced) =
        run("the_dev_first_enable_plans_a_dry_run_with_the_registry_restricted_beside_its_rule");
    assert!(!planned_enforced, "premise: the harness plans the dry run");
    assert_eq!(
        as_planned(hunk),
        planned,
        "the first-enable hunk and its plan disagree"
    );

    let second = apply("wave1204-B83-R12-SEC-9129-enforce-protected.patch");
    let (hunk, enforced) =
        perimeter_block(&second, 0).expect("the second hunk keeps the perimeter");
    assert!(
        enforced,
        "the second hunk does not enforce (decision 33.296)"
    );
    let (planned, planned_enforced) =
        run("the_dev_second_hunk_enforces_the_same_perimeter_and_keeps_no_dry_run");
    assert!(
        planned_enforced,
        "premise: the harness plans the enforced perimeter"
    );
    assert_eq!(
        as_planned(hunk),
        planned,
        "the enforcing hunk and its plan disagree"
    );

    // The placeholder is refused at plan, so a release that forgets to
    // replace it creates nothing rather than a perimeter in a guessed policy.
    let variables = read("infrastructure/terraform/variables.tf");
    assert!(
        variables.contains("regex(\"^[0-9]+$\", var.vpc_service_controls.access_policy)")
            && !placeholder.chars().all(|c| c.is_ascii_digit()),
        "the access-policy placeholder would pass the variable's validation"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn the_access_policy_is_scoped_to_the_platform_folder_and_its_number_is_the_output() {
    // R12-SEC-9129 (decision 33.272). The foundation's plan harness sees the
    // policy's single scope but not its value: the folder's id and the
    // policy's number are assigned at apply, and the harnesses here only
    // plan. Which folder the scope names, and what the output reports, are
    // therefore held on the configuration's text.
    let main: String = read("infrastructure/foundation/main.tf")
        .split_whitespace()
        .collect();
    let outputs: String = read("infrastructure/foundation/outputs.tf")
        .split_whitespace()
        .collect();
    let policy_at = main
        .find("resource\"google_access_context_manager_access_policy\"\"platform\"{")
        .expect("premise: the foundation declares the access policy");
    let policy = &main[policy_at..];
    let policy = &policy[..policy
        .find("depends_on")
        .expect("premise: the block closes")];
    assert!(
        policy.contains("scopes=[\"folders/${local.folder_id}\"]"),
        "the access policy is not scoped to exactly the platform folder: {policy}"
    );
    assert!(
        policy.contains("parent=\"organizations/${var.org_id}\""),
        "the access policy is not parented on the organisation"
    );
    assert!(
        outputs.contains(
            "value=local.access_policy_applied?google_access_context_manager_access_policy.platform[0].name:null"
        ),
        "access_policy_number does not report the planned policy's number"
    );
}

#[test]
fn the_foundation_editors_patch_sets_only_perimeter_editors_ready_true() {
    // R12-SEC-9129 (decisions 33.272 and 33.298). The re-apply that grants
    // qip-infra-<env> the policy editor role travels as a patch, applied
    // after the trust bundle is rendered. It must set that one switch true
    // and nothing else: a patch that also widened another foundation input
    // would ride into the owner's re-apply unreviewed.
    let root = repository_root();
    let name = "docs/archive/blueprint/lanes/wave1204-B83-R12-SEC-9129-foundation-editors.patch";
    let patch = root.join(name);
    let text = std::fs::read_to_string(&patch).expect("premise: the editors patch exists");
    let touched: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("+++ b/"))
        .collect();
    assert_eq!(
        touched,
        vec![FOUNDATION_TFVARS],
        "the editors patch touches a file other than the foundation's tfvars"
    );
    let removed: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with('-') && !line.starts_with("---"))
        .collect();
    assert!(
        removed.is_empty(),
        "the editors patch removes lines: {removed:?}"
    );
    let set: Vec<String> = text
        .lines()
        .filter_map(|line| line.strip_prefix('+'))
        .filter(|line| !line.starts_with("++"))
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split_whitespace().collect::<String>())
        .collect();
    assert_eq!(
        set,
        vec!["perimeter_editors_ready=true".to_string()],
        "the editors patch sets something other than perimeter_editors_ready = true"
    );

    // It applies to the committed file (or has been applied), and the result
    // holds the switch exactly once.
    let scratch = std::env::temp_dir().join(format!("qip-9129-editors-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    let target = scratch.join(FOUNDATION_TFVARS);
    std::fs::create_dir_all(target.parent().unwrap_or_else(|| panic!("a parent")))
        .expect("scratch dir");
    std::fs::copy(root.join(FOUNDATION_TFVARS), &target).expect("copy");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .arg(&patch)
            .current_dir(&scratch)
            .output()
            .expect("git runs")
            .status
            .success()
    };
    let landed =
        qip_acceptance::patch_added_lines_hold(&text, Some(&[FOUNDATION_TFVARS]), |file| {
            std::fs::read_to_string(scratch.join(file)).ok()
        });
    if !landed && !git(&["apply", "--check", "-R"]) {
        assert!(
            git(&["apply", "--check"]),
            "{name} applies neither way: stale"
        );
        assert!(git(&["apply"]), "applying {name}");
    }
    let applied = std::fs::read_to_string(&target).expect("read");
    assert_eq!(
        applied
            .lines()
            .filter(|line| line.split_whitespace().collect::<String>()
                == "perimeter_editors_ready=true")
            .count(),
        1,
        "the applied foundation tfvars does not set perimeter_editors_ready = true exactly once"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

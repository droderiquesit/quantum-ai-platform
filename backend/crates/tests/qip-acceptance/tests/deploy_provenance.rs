//! What `deploy.yml` will sign, proven by running its own gate steps.
//!
//! R12-CICD-9066: agent-produced code goes through Git, tests, attestation
//! and deployment policy like any other change, and a fork or pull-request
//! commit cannot be signed. The workflow's attestor holds the one key Binary
//! Authorization admits an image on, so the property that matters is which
//! commits reach the step that uses it.
//!
//! The automatic path's refusal is a shell step; it is extracted from the
//! committed workflow and executed under each event shape, rather than read,
//! because a script that reads correctly and exits 0 on every input is the
//! failure a text check cannot see.
#![allow(clippy::panic_in_result_fn)]

use std::process::Command;

use qip_acceptance::read;

#[test]
fn only_a_branch_of_this_repository_can_obtain_the_signing_identity() {
    // Mutation-verified 2026-12-06 (wave 1204 lane B08), each restored with
    // `cmp` identical, each failing the assertion below: dropping the
    // `startsWith('refs/heads/')` clause; widening it to `refs/`; dropping
    // the `attribute.repository ==` clause.
    // The workflow's checks are the first line; the identity federation is
    // the second, and holds even against an edited workflow. A pull request
    // authenticates as `refs/pull/<n>/merge` and a tag as `refs/tags/<t>`;
    // the provider admits neither.
    let cicd: String = read("infrastructure/terraform/modules/cicd/main.tf")
        .split_whitespace()
        .collect();
    // Since ADR 0718 decision 2 the agent actor terms follow these two;
    // both terms stay, first, and unchanged.
    assert!(
        cicd.contains(
            "attribute_condition=join(\"&&\",concat([\"attribute.repository=='${var.github_repository}'\",\"attribute.ref.startsWith('refs/heads/')\",],local.agent_actor_terms,))"
        ),
        "the GitHub provider admits a token from a pull-request or tag ref, so a run that is \
         not a branch of this repository can impersonate the account that signs"
    );
}

#[test]
fn the_portal_build_id_follows_the_commit_epoch_deploy_passes_and_is_never_a_constant() {
    // R12-CICD-10117. Next names `/_next/static/<id>/` and writes `BUILD_ID`
    // from a random id unless `generateBuildId` is pinned, so two builds of
    // one commit differed in 453 of 2,921 output files (measured
    // 2026-10-25). deploy.yml already passes the commit's epoch as
    // `SOURCE_DATE_EPOCH`. The id is useful only if the config reads it and
    // the Dockerfile's build stage declares it, because an undeclared build
    // arg never reaches `npm run build`. A constant id would also be
    // reproducible, and wrong: every path is served `immutable` for a year,
    // so a constant pins browsers to the first deploy's manifests.
    let config = read("frontend/portal/next.config.ts");
    let code: String = config
        .lines()
        .filter(|line| {
            let line = line.trim_start();
            !line.starts_with("//") && !line.starts_with('*') && !line.starts_with("/*")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let pinned = code
        .split("generateBuildId:")
        .nth(1)
        .unwrap_or_else(|| panic!("frontend/portal/next.config.ts does not set generateBuildId"));
    let body: String = pinned.chars().take(200).collect();
    assert!(
        body.contains("process.env.SOURCE_DATE_EPOCH"),
        "the portal's generateBuildId does not read SOURCE_DATE_EPOCH, so its build id does not \
         follow the commit: {body}"
    );
    assert!(
        body.contains("${process.env.SOURCE_DATE_EPOCH}"),
        "the portal's build id is not derived from SOURCE_DATE_EPOCH's value, so it is the same \
         for every commit: {body}"
    );

    let dockerfile = read("infrastructure/docker/portal.Dockerfile");
    let build_stage: Vec<&str> = dockerfile
        .lines()
        .skip_while(|line| !(line.starts_with("FROM ") && line.ends_with(" AS build")))
        .skip(1)
        .take_while(|line| !line.starts_with("FROM "))
        .collect();
    // Premise: the build stage was found and runs the build.
    assert!(
        build_stage
            .iter()
            .any(|line| line.trim() == "RUN npm run build"),
        "premise: portal.Dockerfile's build stage was not read"
    );
    let declared = build_stage
        .iter()
        .position(|line| line.trim() == "ARG SOURCE_DATE_EPOCH");
    let builds = build_stage
        .iter()
        .position(|line| line.trim() == "RUN npm run build");
    assert!(
        matches!((declared, builds), (Some(d), Some(b)) if d < b),
        "portal.Dockerfile's build stage does not declare ARG SOURCE_DATE_EPOCH before \
         `npm run build`, so deploy.yml's --build-arg never reaches next.config.ts"
    );
}

// --- R12-CICD-10117: the portal's second build, compared file by file ------
//
// Two `next build`s of one tree with one epoch differ in four files, each a
// per-build secret Next generates afresh. Owner decision 13: exclude them,
// do not inject a shared secret. deploy.yml rebuilds the portal uncached,
// exports both filesystems and runs `compare-image-trees.sh` over them with
// the committed exceptions list. The tests below execute that same script on
// trees they build, because a comparison that reads correctly and exits 0 on
// every input is the failure only running it can show.

const COMPARE_SCRIPT: &str = ".github/reproducibility/compare-image-trees.sh";
const PORTAL_EXCEPTIONS: &str = ".github/reproducibility/portal-exceptions.txt";
const PORTAL_DOCKERFILE: &str = "infrastructure/docker/portal.Dockerfile";

/// The four image paths decision 13 excuses, and nothing else.
const PER_BUILD_SECRETS: [&str; 4] = [
    "/app/portal/.next/prerender-manifest.json",
    "/app/portal/.next/server/preview-props.json",
    "/app/portal/.next/server/server-reference-manifest.js",
    "/app/portal/.next/server/server-reference-manifest.json",
];

/// The exceptions file's paths: every line that is neither blank nor a
/// comment, trimmed, in file order.
fn listed_exceptions() -> Vec<String> {
    read(PORTAL_EXCEPTIONS)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect()
}

/// A fresh, empty scratch directory for one test.
fn scratch_dir(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!(
        "qip-portal-reproducibility-{}-{name}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
    path
}

/// Write `contents` at the image path `path` under `root`.
fn put(root: &std::path::Path, path: &str, contents: &str) {
    let file = root.join(path.trim_start_matches('/'));
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", parent.display()));
    }
    std::fs::write(&file, contents)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", file.display()));
}

/// One build's filesystem: an ordinary part every build shares, a symlink,
/// and the four secret files carrying a value unique to `build`.
fn portal_tree(root: &std::path::Path, build: &str) {
    put(
        root,
        "/app/portal/server.js",
        "require('./.next/server');\n",
    );
    put(root, "/app/portal/.next/BUILD_ID", "qip-1761868800");
    put(
        root,
        "/app/portal/.next/static/qip-1761868800/_buildManifest.js",
        "self.__BUILD_MANIFEST={};\n",
    );
    put(root, "/etc/alpine-release", "3.22.2\n");
    for secret in PER_BUILD_SECRETS {
        put(root, secret, &format!("{{\"key\":\"{build}-{secret}\"}}"));
    }
    let link = root.join("usr/bin/node-link");
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", parent.display()));
    }
    std::os::unix::fs::symlink("/usr/local/bin/node", &link)
        .unwrap_or_else(|error| panic!("cannot link {}: {error}", link.display()));
}

/// Two builds of one commit as the measurement found them: identical except
/// for the four per-build secrets. The premise every case below starts from,
/// asserted rather than assumed, so a fixture that wrote the same secret
/// twice cannot make the admitting case pass for the wrong reason.
fn two_builds(name: &str) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
    let scratch = scratch_dir(name);
    let first = scratch.join("first");
    let second = scratch.join("second");
    portal_tree(&first, "first");
    portal_tree(&second, "second");
    for (index, secret) in PER_BUILD_SECRETS.iter().enumerate() {
        let relative = secret.trim_start_matches('/');
        let a = std::fs::read(first.join(relative)).unwrap_or_default();
        let b = std::fs::read(second.join(relative)).unwrap_or_default();
        // The message names the entry by its position in PER_BUILD_SECRETS
        // and prints nothing read from it. It used to interpolate the entry,
        // and main's static analysis refused that as a secret written to a
        // log (rust/cleartext-logging, severity 7.5); that one finding kept
        // main's ci red, and infra.yml applies nothing on a red commit.
        assert!(
            !a.is_empty() && a != b,
            "premise: the fixture's two builds must differ in entry {index} of \
             PER_BUILD_SECRETS, or the admitting case proves nothing about the exceptions"
        );
    }
    (scratch, first, second)
}

/// Run the committed comparison over `first` and `second` with the
/// committed exceptions list; its exit code and its stderr.
fn compare(first: &std::path::Path, second: &std::path::Path) -> (i32, String) {
    let root = qip_acceptance::repository_root();
    let script = root.join(COMPARE_SCRIPT);
    assert!(
        script.is_file(),
        "{COMPARE_SCRIPT} does not exist; deploy.yml's portal comparison has nothing to run"
    );
    let output = Command::new("bash")
        .arg(&script)
        .arg(root.join(PORTAL_EXCEPTIONS))
        .arg(first)
        .arg(second)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap_or_else(|error| panic!("cannot run bash: {error}"));
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The portal image keeps no package-manager log. `apk add` writes
/// `/var/log/apk.log` with the wall clock in it, so two builds of one commit
/// differ there and the reproducibility comparison refuses to push: deploy
/// runs 299 to 301 each ended "/var/log/apk.log differs between the two
/// builds; nothing is pushed", and no portal image was pushed for three
/// merges. The removal has to be in the instruction that runs `apk`, because
/// a later `RUN rm` hides the file in the final filesystem and leaves it in
/// the layer beneath.
///
/// This reads the Dockerfile; only a build proves the image. What it holds
/// is that the removal is not dropped from, or moved out of, that layer.
///
/// Mutation: delete the `rm -f /var/log/apk.log; \` line and this fails on
/// the removal; move the two lines to a `RUN` of their own and it fails the
/// same way, because that instruction no longer runs `apk`.
#[test]
fn every_portal_layer_that_runs_apk_removes_the_log_apk_leaves() {
    let dockerfile = read(PORTAL_DOCKERFILE);
    // One entry per instruction, continuation lines joined, comments dropped.
    let mut instructions: Vec<String> = Vec::new();
    let mut open = false;
    for line in dockerfile.lines() {
        let text = line.trim();
        if text.starts_with('#') || text.is_empty() {
            continue;
        }
        let body = text.trim_end_matches('\\').trim_end();
        if open {
            let last = instructions.last_mut().expect("an instruction is open");
            last.push(' ');
            last.push_str(body);
        } else {
            instructions.push(body.to_string());
        }
        open = text.ends_with('\\');
    }
    let with_apk: Vec<&String> = instructions
        .iter()
        .filter(|instruction| {
            instruction.starts_with("RUN ")
                && instruction
                    .split(|c: char| c.is_whitespace() || c == ';')
                    .any(|word| word == "apk")
                && instruction.contains("apk add")
        })
        .collect();
    assert!(
        !with_apk.is_empty(),
        "premise: no RUN instruction of portal.Dockerfile installs with apk, so this test \
         reads nothing; the upgrade moved and the scan is stale"
    );
    for instruction in with_apk {
        let install = instruction.find("apk add").expect("filtered on it");
        let removal = instruction.find("rm -f /var/log/apk.log;");
        assert!(
            removal.is_some_and(|at| at > install),
            "a portal layer installs with apk and does not remove /var/log/apk.log after it, \
             so two builds of one commit differ and nothing is pushed: {instruction}"
        );
        assert!(
            instruction.ends_with("test ! -e /var/log/apk.log"),
            "the layer removes apk's log and does not check that it is gone: {instruction}"
        );
    }
}

#[test]
fn the_portal_exceptions_list_names_exactly_the_four_per_build_secret_files() {
    // The list is what makes the check a check. A fifth line excuses a
    // difference nobody has explained; a list that lost one of the four
    // fails every portal build for a known reason and invites somebody to
    // switch the step off.
    let listed = listed_exceptions();
    assert_eq!(
        listed.len(),
        4,
        "{PORTAL_EXCEPTIONS} lists {} paths, {listed:?}; decision 13 excuses exactly four",
        listed.len()
    );
    let mut sorted = listed.clone();
    sorted.sort();
    let mut expected: Vec<String> = PER_BUILD_SECRETS.iter().map(|p| (*p).to_owned()).collect();
    expected.sort();
    assert_eq!(
        sorted, expected,
        "{PORTAL_EXCEPTIONS} does not name exactly the four per-build secret files"
    );
}

#[test]
fn two_portal_builds_differing_only_in_the_four_listed_secrets_are_admitted() {
    let (scratch, first, second) = two_builds("admitted");
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 0,
        "two builds differing only in the listed secrets were refused, so the check refuses \
         every portal build: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn a_portal_build_differing_in_an_unlisted_file_is_refused_and_the_file_is_named() {
    let (scratch, first, second) = two_builds("unlisted");
    put(
        &second,
        "/app/portal/server.js",
        "require('./.next/elsewhere');\n",
    );
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 1,
        "a build differing in server.js was not refused: {stderr}"
    );
    assert!(
        stderr.contains("/app/portal/server.js differs between the two builds"),
        "the refusal does not name the file that differed: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

#[test]
fn a_listed_secret_file_missing_from_either_build_is_refused() {
    for (which, missing) in [
        ("first", "/app/portal/.next/server/preview-props.json"),
        (
            "second",
            "/app/portal/.next/server/server-reference-manifest.js",
        ),
    ] {
        let (scratch, first, second) = two_builds(&format!("missing-{which}"));
        let tree = if which == "first" { &first } else { &second };
        std::fs::remove_file(tree.join(missing.trim_start_matches('/')))
            .unwrap_or_else(|error| panic!("cannot remove {missing}: {error}"));
        let (code, stderr) = compare(&first, &second);
        assert_eq!(
            code, 1,
            "{missing} gone from the {which} build was not refused: {stderr}"
        );
        assert!(
            stderr.contains(&format!(
                "listed exception {missing} is not a file in the {which} build"
            )),
            "the refusal does not name the listed file gone from the {which} build: {stderr}"
        );
        let _ = std::fs::remove_dir_all(&scratch);
    }
}

#[test]
fn a_file_present_in_only_one_portal_build_is_refused_and_named() {
    let (scratch, first, second) = two_builds("extra");
    put(&second, "/app/portal/.next/server/extra-chunk.js", "0\n");
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 1,
        "a file only the second build holds was not refused: {stderr}"
    );
    assert!(
        stderr.contains(
            "/app/portal/.next/server/extra-chunk.js is in the second build and missing from the first"
        ),
        "the refusal does not name the extra file: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

// ---- R12-CICD-9066: a non-default-branch dispatch cannot sign ----------
//
// `.github/**` is a protected path, so the guard is committed as
// `docs/blueprint/lanes/wave1204-B12-R12-CICD-9066-protected.patch` for a
// person to apply. This test holds the patch to its purpose in both states:
// before it is applied the patch is applied to a scratch copy of the files it
// touches; after, the committed files are read directly. Either way the guard
// step is extracted and executed under each ref, so a patch that reads right
// and admits every ref fails here.

const GUARD_PATCH: &str = "docs/archive/blueprint/lanes/wave1204-B12-R12-CICD-9066-protected.patch";
// Every file the patch touches, or `git apply` refuses the scratch copy. The
// first two are read by position below; the root module passes the default
// branch the cicd module no longer defaults, and the two test files pin the
// provider condition the patch rewrites. The last is the guard job's pin
// (decision 33.316): the patch carries its hunk, because the step it adds
// sits in deploy.yml's pinned gate job.
const GUARDED_FILES: [&str; 8] = [
    "infrastructure/terraform/modules/cicd/main.tf",
    "infrastructure/terraform/modules/cicd/variables.tf",
    "backend/crates/tests/qip-acceptance/tests/deploy_provenance.rs",
    "infrastructure/terraform/main.tf",
    "infrastructure/terraform/modules/cicd/tests/plan-identity.tftest.hcl",
    "infrastructure/terraform/tests/deploy-identity.tftest.hcl",
    "infrastructure/terraform/modules/cicd/tests/agent-actor.tftest.hcl",
    "scripts/agent-guard-pins/deploy.yml.txt",
];

/// The guarded files as they read once the patch is applied: the committed
/// text when it already is, a scratch application otherwise.
fn guarded_files_with_patch() -> Vec<(String, String)> {
    let root = qip_acceptance::repository_root();
    let patch = root.join(GUARD_PATCH);
    assert!(
        patch.is_file(),
        "premise: the protected patch exists at {GUARD_PATCH}"
    );
    let git = |dir: &std::path::Path, args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap_or_else(|error| panic!("git runs: {error}"))
            .status
            .success()
    };
    // One directory per call, not per process: the tests of this binary run
    // on parallel threads, and with one directory each call's
    // `remove_dir_all` could empty it under another call mid-apply, which
    // reads as a stale patch rather than as the race it is.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let scratch = std::env::temp_dir().join(format!("qip-9066-{}-{call}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    for file in GUARDED_FILES {
        let to = scratch.join(file);
        std::fs::create_dir_all(to.parent().unwrap_or_else(|| panic!("a parent")))
            .unwrap_or_else(|error| panic!("scratch dir: {error}"));
        std::fs::copy(root.join(file), &to).unwrap_or_else(|error| panic!("copy {file}: {error}"));
    }
    let patch_arg = patch.to_string_lossy().into_owned();
    let patch_text = std::fs::read_to_string(&patch)
        .unwrap_or_else(|error| panic!("read the protected patch: {error}"));
    let landed = qip_acceptance::patch_added_lines_hold(&patch_text, None, |file| {
        std::fs::read_to_string(scratch.join(file)).ok()
    });
    if landed
        || git(
            &scratch,
            &[
                "apply",
                "--check",
                "-R",
                "--include=infrastructure/*",
                &patch_arg,
            ],
        )
    {
        // Already applied: the scratch copy is the committed text.
    } else {
        assert!(
            git(
                &scratch,
                &["apply", "--check", "--include=infrastructure/*", &patch_arg]
            ),
            "the protected patch applies neither forwards nor backwards to the tree: it has gone stale"
        );
        assert!(
            git(
                &scratch,
                &["apply", "--include=infrastructure/*", &patch_arg]
            ),
            "applying the patch"
        );
    }
    GUARDED_FILES
        .iter()
        .map(|file| {
            let text = std::fs::read_to_string(scratch.join(file))
                .unwrap_or_else(|error| panic!("read {file}: {error}"));
            ((*file).to_string(), text)
        })
        .collect()
}

/// `attribute_condition`'s expression, from the parenthesis after the
/// name to the one that closes it, in whitespace-free text. Every
/// parenthesis inside a CEL string literal here is balanced, so depth
/// counting finds the close.
fn attribute_condition(main: &str) -> &str {
    let at = main
        .find("attribute_condition=")
        .unwrap_or_else(|| panic!("the provider declares no attribute_condition"));
    let open = at
        + main[at..]
            .find('(')
            .unwrap_or_else(|| panic!("attribute_condition opens no expression"));
    let mut depth = 0i32;
    for (offset, c) in main[open..].char_indices() {
        depth += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        if depth == 0 {
            return &main[open..=open + offset];
        }
    }
    panic!("attribute_condition's expression never closes")
}

/// The provider pins deploy.yml's token to the default branch, inside the
/// condition the pool evaluates. Read from the condition's own expression,
/// not the file: a term anywhere else in main.tf (a local, a comment, an
/// output) is text the pool never evaluates.
///
/// Mutations, made in the applied cicd main.tf, carried back into the patch
/// and restored with `cmp` — wave1204 lane B82, 2026-12-12:
///
/// - drop the job_workflow_ref term: fails, "deploy.yml is not pinned to
///   the default branch in the provider condition";
/// - `==` to `startsWith(...)` in the pin: fails, the same assertion;
/// - move the term out of `attribute_condition`, into a `locals` value:
///   passed while this test read the whole file with `contains`, and fails
///   now that it reads the condition's expression; into a comment beside
///   the condition: fails the same way.
#[test]
fn the_provider_binds_deploy_yml_to_the_default_branch_once_the_patch_is_applied() {
    let files = guarded_files_with_patch();
    let main: String = files[0].1.split_whitespace().collect();
    assert!(
        main.contains("\"attribute.job_workflow_ref\"=\"assertion.job_workflow_ref\""),
        "the provider does not map job_workflow_ref, so a condition naming it is rejected at apply"
    );
    let condition = attribute_condition(&main);
    assert!(
        condition.contains("attribute.repository=='${var.github_repository}'"),
        "premise: the slice is the provider's condition: {condition}"
    );
    assert!(
        condition.contains(
            "attribute.job_workflow_ref=='${var.github_repository}/.github/workflows/deploy.yml@refs/heads/${var.default_branch}'"
        ),
        "deploy.yml is not pinned to the default branch in the provider condition"
    );
    assert!(
        condition.contains("!attribute.job_workflow_ref.startsWith('${var.github_repository}/.github/workflows/deploy.yml@')"),
        "the pin must be conditional on the workflow being deploy.yml, or infra.yml is locked out"
    );
    assert!(
        condition.contains("refs/heads/${var.default_branch}')\""),
        "the deploy.yml pin is not the last term of the condition: a trailing `|| ...` would void it"
    );
    let variables = &files[1].1;
    assert!(
        variables.contains("variable \"default_branch\""),
        "default_branch is undeclared"
    );
}

// ---- R12-CICD-10117: the exceptions list cannot be widened by its spelling --
//
// The four-line list is what makes the portal comparison a check, and the
// tests above hold its committed text. These hold the script's reading of it:
// a list whose lines are spelled so that a person reading the diff sees four
// paths and the script excuses something else, or nothing. The failure it
// prevents is a widened exception that looks like the committed one: two
// paths on one line, a `..` that names a different file than the line shows,
// a symlink standing for a secret, a directory that excuses a subtree.

/// `compare`, over an exceptions list written for the case rather than the
/// committed one.
fn compare_with_list(
    name: &str,
    list: &str,
    first: &std::path::Path,
    second: &std::path::Path,
) -> (i32, String) {
    let root = qip_acceptance::repository_root();
    let list_file = scratch_dir(&format!("list-{name}")).join("exceptions.txt");
    std::fs::write(&list_file, list)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", list_file.display()));
    let output = Command::new("bash")
        .arg(root.join(COMPARE_SCRIPT))
        .arg(&list_file)
        .arg(first)
        .arg(second)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap_or_else(|error| panic!("cannot run bash: {error}"));
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// The committed list with `change` applied to its text.
fn committed_list_with(change: impl Fn(&str) -> String) -> String {
    change(&read(PORTAL_EXCEPTIONS))
}

/// Mutations, each fired on the script: delete the `*//*` / `*/../*` case arm
/// (the alias and trailing-slash cases fail); delete the duplicate check;
/// delete the `-L` test from the listed-exception loop (the symlink case
/// fails); delete the `[ ! -f ]` half of it (the directory case fails).
#[test]
fn an_exceptions_list_spelled_as_one_line_an_alias_a_symlink_or_a_directory_is_refused() {
    let (scratch, first, second) = two_builds("spelled");
    // A symlink that stands for a secret, present in both builds, so only the
    // list's spelling is wrong.
    for tree in [&first, &second] {
        // Relative, so it resolves inside the tree: an absolute target would
        // dangle on the host and be refused as "not a file" without the
        // script ever testing for a link.
        std::os::unix::fs::symlink(
            ".next/server/preview-props.json",
            tree.join("app/portal/alias.json"),
        )
        .unwrap_or_else(|error| panic!("cannot link in {}: {error}", tree.display()));
    }
    // Premise: the unmodified list is admitted over these same trees, so each
    // refusal below is the list's doing and not the fixture's.
    let (code, stderr) = compare_with_list(
        "control",
        &committed_list_with(str::to_owned),
        &first,
        &second,
    );
    assert_eq!(
        code, 0,
        "premise: the committed list admits the fixture: {stderr}"
    );
    let secret = PER_BUILD_SECRETS[1];
    let other = PER_BUILD_SECRETS[0];
    let cases: [(&str, String, i32, &str); 8] = [
        (
            "two-paths-on-one-line",
            committed_list_with(|text| {
                text.replace(&format!("{other}\n"), &format!("{other} {secret}\n"))
            }),
            1,
            "is not a file in the first build",
        ),
        (
            "a-comment-after-a-path-on-its-line",
            committed_list_with(|text| {
                text.replace(&format!("{other}\n"), &format!("{other} # why\n"))
            }),
            1,
            "is not a file in the first build",
        ),
        (
            "dot-dot-alias",
            committed_list_with(|text| {
                text.replace(
                    secret,
                    "/app/portal/.next/server/../server/preview-props.json",
                )
            }),
            2,
            "is not a plain path",
        ),
        (
            "double-slash-alias",
            committed_list_with(|text| {
                text.replace(secret, "/app/portal/.next//server/preview-props.json")
            }),
            2,
            "is not a plain path",
        ),
        (
            "trailing-slash",
            committed_list_with(|text| text.replace(secret, &format!("{secret}/"))),
            2,
            "is not a plain path",
        ),
        (
            "relative-path",
            committed_list_with(|text| text.replace(secret, secret.trim_start_matches('/'))),
            2,
            "is not an absolute image path",
        ),
        (
            "listed-twice",
            committed_list_with(|text| format!("{text}{secret}\n")),
            2,
            "is listed twice",
        ),
        (
            "symlink-for-a-secret",
            committed_list_with(|text| format!("{text}/app/portal/alias.json\n")),
            1,
            "listed exception /app/portal/alias.json is not a file in the first build",
        ),
    ];
    for (name, list, want, message) in cases {
        let (code, stderr) = compare_with_list(name, &list, &first, &second);
        assert_eq!(code, want, "{name}: wrong exit; stderr: {stderr}");
        assert!(
            stderr.contains(message),
            "{name}: stderr lacks `{message}`: {stderr}"
        );
    }
    // A directory excuses a subtree only if the script lets a non-file in.
    let (code, stderr) = compare_with_list(
        "directory",
        &committed_list_with(|text| format!("{text}/app/portal/.next/static\n")),
        &first,
        &second,
    );
    assert_eq!(code, 1, "a listed directory was admitted: {stderr}");
    assert!(
        stderr
            .contains("listed exception /app/portal/.next/static is not a file in the first build"),
        "the refusal does not name the listed directory: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

// ---- R12-CICD-10117: the comparison's other refusals, each run -------------
//
// The cases above run the script over differing bytes, a missing file and an
// extra file. These are the three refusals the script has that none of them
// reaches: a difference of mode or type with identical bytes, a symlink whose
// target differs, and a comparison that compared nothing. Each is a branch a
// delete would leave the other tests green.

/// Mutation: delete the `stat -c` comparison (`if [ "$a" != "$b" ]` to
/// `if false`); both cases below are then admitted and this fails.
#[test]
fn two_portal_builds_differing_only_in_mode_or_type_are_refused() {
    use std::os::unix::fs::PermissionsExt;
    // Same bytes, different permission bits.
    let (scratch, first, second) = two_builds("mode");
    let file = second.join("app/portal/server.js");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|error| panic!("cannot chmod {}: {error}", file.display()));
    let (code, stderr) = compare(&first, &second);
    assert_eq!(code, 1, "a mode-only difference was admitted: {stderr}");
    assert!(
        stderr.contains("/app/portal/server.js differs in type or mode"),
        "the refusal does not name the file whose mode differs: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);

    // A regular file in one build, a directory of the same name in the other.
    let (scratch, first, second) = two_builds("type");
    let victim = second.join("app/portal/.next/BUILD_ID");
    std::fs::remove_file(&victim)
        .unwrap_or_else(|error| panic!("cannot remove {}: {error}", victim.display()));
    std::fs::create_dir(&victim)
        .unwrap_or_else(|error| panic!("cannot create {}: {error}", victim.display()));
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 1,
        "a file replaced by a directory was admitted: {stderr}"
    );
    assert!(
        stderr.contains("/app/portal/.next/BUILD_ID differs in type or mode"),
        "the refusal does not name the path whose type differs: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Targets are relative and exist in both trees, so the refusal cannot be a
/// dangling link read as a missing file.
///
/// Mutation: delete the `readlink` comparison (`if [ "$(readlink ...` to
/// `if false`); this fails.
#[test]
fn a_symlink_pointing_at_a_different_target_in_the_second_build_is_refused() {
    let (scratch, first, second) = two_builds("symlink");
    for (tree, target) in [(&first, "server.js"), (&second, ".next/BUILD_ID")] {
        let link = tree.join("app/portal/current");
        std::os::unix::fs::symlink(target, &link)
            .unwrap_or_else(|error| panic!("cannot link {}: {error}", link.display()));
        assert!(
            tree.join("app/portal").join(target).is_file(),
            "premise: the target {target} exists in the tree it is linked in"
        );
    }
    let (code, stderr) = compare(&first, &second);
    assert_eq!(
        code, 1,
        "a link to a different target was admitted: {stderr}"
    );
    assert!(
        stderr.contains("/app/portal/current is a symlink to two different targets"),
        "the refusal does not name the link: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// Two empty trees agree about everything, which is not a reproducible build
/// but a broken export. (Two trees holding only the excused files are not
/// refused: their shared directories are compared, and the script counts them.)
///
/// Mutation: delete the `compared -eq 0` block (`if [ "$compared" -eq 0 ]` to
/// `if false`); both cases fail.
#[test]
fn two_empty_trees_are_refused_as_compared_nothing() {
    let scratch = scratch_dir("empty");
    let first = scratch.join("first");
    let second = scratch.join("second");
    std::fs::create_dir_all(&first).expect("first");
    std::fs::create_dir_all(&second).expect("second");
    let (code, stderr) = compare_with_list("empty-list", "# nothing excused\n", &first, &second);
    assert_eq!(code, 1, "two empty trees were admitted: {stderr}");
    assert!(
        stderr.contains("the comparison compared nothing"),
        "the refusal does not say nothing was compared: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

/// A glob in the exceptions list is a path that is not a file, so it is
/// refused and excuses nothing; a CRLF-ended list reads as the same four
/// paths, neither widened nor narrowed.
///
/// Mutation: make the script expand globs (`set +f` with an unquoted test) or
/// stop trimming `[:space:]`; the first or the second case fails.
#[test]
fn an_exceptions_list_with_a_glob_is_refused_and_one_with_crlf_endings_reads_as_the_same_four() {
    let (scratch, first, second) = two_builds("glob-crlf");
    let glob = committed_list_with(|text| format!("{text}/app/portal/.next/server/*.json\n"));
    let (code, stderr) = compare_with_list("glob", &glob, &first, &second);
    assert_eq!(code, 1, "a glob was admitted as an exception: {stderr}");
    assert!(
        stderr.contains("listed exception /app/portal/.next/server/*.json is not a file"),
        "the refusal does not name the glob: {stderr}"
    );
    let crlf = committed_list_with(|text| text.replace('\n', "\r\n"));
    let (code, stderr) = compare_with_list("crlf", &crlf, &first, &second);
    assert_eq!(
        code, 0,
        "a CRLF-ended copy of the committed list was refused, so the list reads differently from \
         the one a reviewer sees: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&scratch);
}

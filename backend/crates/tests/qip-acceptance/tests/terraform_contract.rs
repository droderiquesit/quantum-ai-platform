//! The constructs Terraform refuses, checked where Terraform cannot run.
//!
//! `infrastructure.rs` catches a configuration that parses perfectly and would
//! deploy something unsafe. This catches the other half: a configuration that
//! reads correctly to a person and that `terraform init` or `terraform plan`
//! rejects outright, so nothing deploys at all and the refusal is a message
//! nobody working in this repository can reproduce — there is no Terraform
//! binary here, and the first place the refusal appears is CI.
//!
//! That failure has already shipped here. `modules/cloudrun` declared
//! `variable "source"` — a name Terraform reserves for a module's own address
//! — and the whole suite passed straight through while every plan failed. The
//! rename to `image_source` and the reason are recorded at
//! `modules/cloudrun/variables.tf:272`. That comment protects one file;
//! `egress.rs` guards one `lifecycle` rule in the same file. Neither
//! generalises, and this file is the generalisation: every module, both
//! directions, and the caller-to-callee input correspondence that nothing
//! checked at all.
//!
//! Three of these properties find nothing today, which is the point — they are
//! regression guards. What stops a regression guard from becoming a guard over
//! nothing is the pair of fixture tests at the end: each drives the same
//! scanner over a fixture carrying the defect and asserts it is found. A scan
//! proven only by the tree it scans passes forever once the parser stops
//! parsing.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::repository_root;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// The names Terraform refuses as a `variable` because a `module` block
/// already gives them a meaning.
///
/// `source` is the one this repository has already been caught by; the
/// refusal is quoted verbatim in `modules/cloudrun/variables.tf`. The rest are
/// the remaining module-block meta-arguments, refused for the same reason and
/// equally invisible until `terraform init` runs.
const RESERVED_VARIABLE_NAMES: [&str; 8] = [
    "source",
    "version",
    "providers",
    "count",
    "for_each",
    "lifecycle",
    "depends_on",
    "locals",
];

/// The arguments a `module` block takes that are not module inputs.
///
/// These are Terraform's own, so they are never declared in the callee's
/// `variables.tf` and a correspondence check has to skip them.
const MODULE_META_ARGUMENTS: [&str; 6] = [
    "source",
    "count",
    "for_each",
    "depends_on",
    "providers",
    "version",
];

/// The `lifecycle` arguments Terraform evaluates before any value exists.
///
/// Each takes a literal — a static list, or a literal bool — and refuses
/// anything computed from an input with "A static list expression is required"
/// or its equivalent. The refusal is at validate time, so a tree carrying one
/// fails every commit rather than one plan.
const LITERAL_ONLY_LIFECYCLE_ARGUMENTS: [&str; 4] = [
    "ignore_changes",
    "replace_triggered_by",
    "prevent_destroy",
    "create_before_destroy",
];

/// The constructs that make a value computed rather than literal.
const COMPUTED_CONSTRUCTS: [&str; 6] = ["?", "var.", "local.", "each.", "count.", "data."];

/// A configuration with its comments removed.
///
/// A comment naming a construct is not the same as writing one, and a check
/// that cannot tell the difference makes it impossible to document why the
/// construct is refused — which is exactly what `modules/cloudrun` now does at
/// length.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The Terraform root directory.
fn terraform_root() -> PathBuf {
    repository_root().join("infrastructure/terraform")
}

/// Every committed `.tf` file under `infrastructure/terraform`.
///
/// Deliberately not `qip_acceptance::files_with_extension`: that recurses into
/// hidden directories, and `terraform init` fills `.terraform/` with whatever a
/// provider or a remote module brought with it. That directory is gitignored,
/// so a scan that reads it answers one way on a machine that has run `init` and
/// another in CI. The answer that matters is the committed one.
fn committed_terraform_files() -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![terraform_root()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with('.'))
            {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|extension| extension == "tf") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// One `module` block, as the caller wrote it.
#[derive(Debug)]
struct ModuleCall {
    /// The file the block is in, for a finding a person can go and look at.
    file: String,
    /// The block label.
    name: String,
    /// The line the block opens on, 1-based.
    line: usize,
    /// The `source` value, unquoted, when the block sets one.
    source: Option<String>,
    /// Every top-level argument the block passes, with its line.
    arguments: Vec<(String, usize)>,
}

/// The name a line assigns to, when the line is a top-level argument of the
/// block it sits in.
///
/// Two spaces of indent and no more. `terraform fmt --check` is a gate
/// (`.claude/rules/02-change-management.md`), and fmt puts every top-level
/// argument at exactly two spaces and every continuation — a list element, a
/// nested block's body — deeper. That makes the shallow depth the reliable
/// signal and a brace counter the fragile one: `catalogue.tf` holds a quoted
/// string containing an interpolation containing a quoted string, which a
/// counter has to get exactly right and this never has to read.
///
/// The known limit, stated rather than discovered: a heredoc body indented two
/// spaces and containing `key = value` would be read as an argument. No module
/// block in the tree contains a heredoc today, and the failure that would
/// cause is a loud one — a name reported as undeclared, which a person then
/// looks at — rather than a silent pass.
fn top_level_argument(line: &str) -> Option<String> {
    let rest = line.strip_prefix("  ")?;
    if rest.starts_with(' ') {
        return None;
    }
    let (name, _) = rest.split_once('=')?;
    let name = name.trim_end();
    // `console_enabled = var.console_egress_cidr != null` is an assignment
    // whose right-hand side holds a `!=`. Splitting on the *first* `=` already
    // puts that past the name; requiring the name to be a bare identifier is
    // what rejects a line that opens with a comparison instead.
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some(name.to_string())
}

/// The value of a `name = "value"` line, unquoted.
fn quoted_value(line: &str) -> Option<String> {
    let (_, value) = line.split_once('=')?;
    let value = value.trim();
    value
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .map(str::to_string)
}

/// Every `module` block in one file, with the arguments it passes.
///
/// Panics on a block that never closes rather than reading the rest of the
/// file as its arguments — the shape that would turn every assertion below
/// into one about the wrong block.
fn module_calls(file: &str, text: &str) -> Vec<ModuleCall> {
    let lines: Vec<&str> = text.lines().collect();
    let mut calls = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let Some(name) = lines[index]
            .strip_prefix("module \"")
            .and_then(|rest| rest.strip_suffix("\" {"))
        else {
            index += 1;
            continue;
        };
        let opened = index + 1;
        let mut arguments = Vec::new();
        let mut source = None;
        let mut cursor = index + 1;
        while cursor < lines.len() && lines[cursor] != "}" {
            if let Some(argument) = top_level_argument(lines[cursor]) {
                if argument == "source" {
                    source = quoted_value(lines[cursor]);
                }
                arguments.push((argument, cursor + 1));
            }
            cursor += 1;
        }
        assert!(
            cursor < lines.len(),
            "{file}: module \"{name}\" opened at line {opened} never closes at column zero; \
             everything below it would be read as its arguments"
        );
        calls.push(ModuleCall {
            file: file.to_string(),
            name: name.to_string(),
            line: opened,
            source,
            arguments,
        });
        index = cursor;
    }
    calls
}

/// The variables a `variables.tf` declares.
fn declared_variables(text: &str) -> BTreeSet<String> {
    without_comments(text)
        .lines()
        .filter_map(|line| {
            line.strip_prefix("variable \"")
                .and_then(|rest| rest.strip_suffix("\" {"))
                .map(str::to_string)
        })
        .collect()
}

/// The variables a `variables.tf` declares with no `default`.
///
/// Terraform refuses a plan whose module block omits one of these, and the
/// refusal names the variable and nothing about the caller that omitted it.
fn variables_without_a_default(text: &str) -> BTreeSet<String> {
    let stripped = without_comments(text);
    let lines: Vec<&str> = stripped.lines().collect();
    let mut required = BTreeSet::new();
    let mut index = 0;
    while index < lines.len() {
        let Some(name) = lines[index]
            .strip_prefix("variable \"")
            .and_then(|rest| rest.strip_suffix("\" {"))
        else {
            index += 1;
            continue;
        };
        let mut has_default = false;
        let mut cursor = index + 1;
        while cursor < lines.len() && lines[cursor] != "}" {
            if top_level_argument(lines[cursor]).as_deref() == Some("default") {
                has_default = true;
            }
            cursor += 1;
        }
        if !has_default {
            required.insert(name.to_string());
        }
        index = cursor.max(index + 1);
    }
    required
}

/// Every module block in the root, paired with the text of the callee's
/// `variables.tf`.
///
/// Carries the premise both correspondence tests depend on: the parse found
/// blocks, and it found arguments in them. A parser that had quietly stopped
/// matching would otherwise satisfy every assertion below by having nothing
/// left to compare.
fn root_module_calls() -> Vec<(ModuleCall, String)> {
    let root = terraform_root();
    let mut calls = Vec::new();
    for path in committed_terraform_files() {
        // Only the root calls modules;
        // `the_module_graph_stays_one_level_deep_and_entirely_local` is what
        // keeps that true.
        if path.parent() != Some(root.as_path()) {
            continue;
        }
        let file = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("<non-utf8>")
            .to_string();
        let text = without_comments(&std::fs::read_to_string(&path).expect("a readable .tf file"));
        for call in module_calls(&file, &text) {
            let source = call
                .source
                .clone()
                .unwrap_or_else(|| panic!("{file}: module \"{}\" declares no source", call.name));
            let variables = root
                .join(source.trim_start_matches("./"))
                .join("variables.tf");
            let declared = std::fs::read_to_string(&variables).unwrap_or_else(|error| {
                panic!(
                    "{file}: module \"{}\" sources {source}, whose variables.tf cannot be read: \
                     {error}",
                    call.name
                )
            });
            calls.push((call, declared));
        }
    }
    assert!(
        calls.len() >= 15,
        "only {} module blocks were parsed out of the Terraform root; the tree declared 19 when \
         this scan was written, so the parser has stopped matching and every check below is \
         comparing nothing",
        calls.len()
    );
    let arguments: usize = calls.iter().map(|(call, _)| call.arguments.len()).sum();
    assert!(
        arguments >= 180,
        "only {arguments} module arguments were parsed; 226 were present when this scan was \
         written, so the argument walk has stopped matching and the correspondence checks are \
         comparing almost nothing"
    );
    calls
}

// --- the correspondence nothing checked ------------------------------------

#[test]
fn every_argument_a_module_block_passes_is_a_variable_the_module_declares() {
    // Terraform refuses this at validate: "An argument named "x" is not
    // expected here." Nothing in this workspace could see it — the only
    // handling of a `module` block anywhere in the suite is a block-delimiter
    // split and a substring slice, and neither reads an argument name. A
    // rename in a module's variables.tf that missed one of its callers, or an
    // argument added to a call and never added to the module, blocks every
    // apply and no test here notices.
    let mut findings = Vec::new();
    for (call, declared_text) in root_module_calls() {
        let declared = declared_variables(&declared_text);
        let source = call.source.clone().unwrap_or_default();
        for (argument, line) in &call.arguments {
            if MODULE_META_ARGUMENTS.contains(&argument.as_str()) {
                continue;
            }
            if !declared.contains(argument) {
                findings.push(format!(
                    "{}:{line} module \"{}\" passes \"{argument}\", which {source} does not \
                     declare",
                    call.file, call.name
                ));
            }
        }
    }
    assert!(
        findings.is_empty(),
        "Terraform refuses each of these with \"An argument named ... is not expected here\", so \
         no plan runs at all until they are fixed: {findings:#?}"
    );
}

#[test]
fn every_module_input_without_a_default_is_passed_by_every_block_that_calls_it() {
    // The same refusal from the other side: "No value for required variable".
    // Adding a required input to a module and forgetting one of its callers is
    // the ordinary way this happens, and it is invisible in the diff of the
    // module, which is where the reviewer is looking.
    let mut findings = Vec::new();
    for (call, declared_text) in root_module_calls() {
        let passed: BTreeSet<&str> = call
            .arguments
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        let source = call.source.clone().unwrap_or_default();
        for required in variables_without_a_default(&declared_text) {
            if !passed.contains(required.as_str()) {
                findings.push(format!(
                    "{}:{} module \"{}\" omits required input \"{required}\" ({source})",
                    call.file, call.line, call.name
                ));
            }
        }
    }
    assert!(
        findings.is_empty(),
        "Terraform refuses each of these with \"No value for required variable\": {findings:#?}"
    );
}

// --- the names Terraform will not accept ------------------------------------

#[test]
fn no_module_variable_is_named_one_of_the_words_terraform_reserves() {
    // This has already happened. `modules/cloudrun` declared `variable
    // "source"` and Terraform refused it outright — "The variable name
    // "source" is reserved due to its special meaning inside module blocks" —
    // at init, before any plan. The suite passed; CI's Terraform job is what
    // caught it. The module was renamed to `image_source` and the reason is
    // written at `modules/cloudrun/variables.tf:272`, which protects that one
    // file and no other. The other seventeen modules are what this covers.
    let mut scanned = 0usize;
    let mut findings = Vec::new();
    for path in committed_terraform_files() {
        let text = without_comments(&std::fs::read_to_string(&path).expect("a readable .tf file"));
        for (index, line) in text.lines().enumerate() {
            scanned += 1;
            let Some(name) = line
                .strip_prefix("variable \"")
                .and_then(|rest| rest.strip_suffix("\" {"))
            else {
                continue;
            };
            // The whole name, never a substring: `image_source` ends in
            // `source` and is the *correction*, so a `contains` here would
            // report the fix as the defect.
            if RESERVED_VARIABLE_NAMES.contains(&name) {
                findings.push(format!(
                    "{}:{} variable \"{name}\"",
                    path.display(),
                    index + 1
                ));
            }
        }
    }
    // The premise: lines were read. A walk that reached no file would satisfy
    // the assertion below by never running it.
    assert!(
        scanned > 8000,
        "only {scanned} lines of Terraform were scanned; there were 10,974 when this scan was \
         written, so this proved nothing about the ones it did not read"
    );
    assert!(
        findings.is_empty(),
        "Terraform refuses each of these at init with \"The variable name ... is reserved due to \
         its special meaning inside module blocks\", and a caller could never pass it: \
         {findings:#?}"
    );
}

#[test]
fn every_lifecycle_argument_terraform_requires_to_be_literal_is_written_as_one() {
    // Also already shipped here: an `ignore_changes` computed with a ternary
    // from an input, refused with "A static list expression is required" and
    // failing validate on every commit that carried it. `egress.rs` guards
    // that one rule's *content* — that it still names the workload image.
    // This guards the *form*, in every module and the root: fourteen
    // literal-only lifecycle arguments, thirteen of which nothing scans.
    let mut examined = 0usize;
    let mut findings = Vec::new();
    for path in committed_terraform_files() {
        let text = without_comments(&std::fs::read_to_string(&path).expect("a readable .tf file"));
        for (index, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            let Some(argument) = LITERAL_ONLY_LIFECYCLE_ARGUMENTS
                .iter()
                .find(|argument| trimmed.starts_with(&format!("{argument} =")))
            else {
                continue;
            };
            examined += 1;
            // A ternary, or any reference to an input, a local, a data source
            // or an iteration variable. Terraform evaluates `lifecycle` before
            // values exist, so all of them are refused however sensible the
            // line reads.
            for construct in COMPUTED_CONSTRUCTS {
                if trimmed.contains(construct) {
                    findings.push(format!(
                        "{}:{} {argument} is computed from `{construct}`: {trimmed}",
                        path.display(),
                        index + 1
                    ));
                }
            }
        }
    }
    // The premise. A tree that had stopped declaring these arguments entirely
    // would pass by having nothing to look at, and the rules that make an
    // apply idempotent — the workload image, the managed instance count —
    // would be gone.
    assert!(
        examined >= 10,
        "only {examined} literal-only lifecycle arguments were found; there were 14 when this \
         scan was written, so either the rules are gone or the scan no longer sees them"
    );
    assert!(
        findings.is_empty(),
        "Terraform refuses a computed value in `lifecycle`, so every commit carrying one fails \
         validate and nothing deploys: {findings:#?}"
    );
}

#[test]
fn the_module_graph_stays_one_level_deep_and_entirely_local() {
    // Both correspondence checks read the root's calls and the callee's
    // variables.tf. A module block nested inside a module, or a `source`
    // pointing at a registry or a git URL, is a call this file never sees —
    // and it stays green while covering less, which is the failure mode that
    // reads as coverage.
    let root = terraform_root();
    let mut examined = 0usize;
    let mut nested = Vec::new();
    let mut remote = Vec::new();
    for path in committed_terraform_files() {
        let text = without_comments(&std::fs::read_to_string(&path).expect("a readable .tf file"));
        let in_root = path.parent() == Some(root.as_path());
        for call in module_calls(&path.display().to_string(), &text) {
            examined += 1;
            if !in_root {
                nested.push(format!("{}: module \"{}\"", path.display(), call.name));
                continue;
            }
            match call.source.as_deref() {
                Some(source) if source.starts_with("./modules/") => {}
                other => remote.push(format!(
                    "{}: module \"{}\" sources {other:?}",
                    path.display(),
                    call.name
                )),
            }
        }
    }
    assert!(
        examined >= 15,
        "only {examined} module blocks were seen anywhere in the tree; 19 were present when this \
         scan was written, so the scan has stopped seeing them and proves nothing about their \
         sources"
    );
    assert!(
        nested.is_empty(),
        "a module calls another module; the correspondence scan reads only the root's calls and \
         would silently stop covering these: {nested:#?}"
    );
    assert!(
        remote.is_empty(),
        "a module block sources something other than ./modules/<dir>; its variables are not in \
         this repository and the correspondence scan cannot read them: {remote:#?}"
    );
}

// --- the proof that the scan fires ------------------------------------------

/// A root file with both defects in it, and nothing else wrong.
///
/// The `source` is real, so the fixture exercises the same lookup the tree
/// does: `network` is passed a name it does not declare — `console_egress_cidr`
/// misspelled — and omits several it requires.
const A_ROOT_THAT_WOULD_NOT_PLAN: &str = "module \"network\" {
  source = \"./modules/network\"

  project_id         = var.project_id
  consol_egress_cidr = var.console_egress_cidr
}
";

#[test]
fn a_module_block_passing_an_argument_the_module_never_declared_is_found_by_this_scan() {
    // This is the mutation, kept rather than performed. The tree is shared
    // with other work and `infrastructure/**` belongs to another workstream,
    // so breaking a real module to watch a test fail and restoring it is a
    // window in which somebody else reads or commits the break. A fixture
    // carrying the defect proves the same thing and proves it on every run,
    // which is the stronger claim: the scan above finds nothing today, and
    // this is what says it would find something if there were something.
    let calls = module_calls("fixture.tf", A_ROOT_THAT_WOULD_NOT_PLAN);
    assert_eq!(calls.len(), 1, "the fixture parses as one module block");
    let declared = declared_variables(
        &std::fs::read_to_string(terraform_root().join("modules/network/variables.tf"))
            .expect("modules/network/variables.tf is readable"),
    );
    // The premise: the *correct* spelling is declared. A module that declared
    // neither name would make this test pass for the wrong reason.
    assert!(
        declared.contains("console_egress_cidr"),
        "modules/network no longer declares console_egress_cidr; this fixture's premise needs \
         rewriting rather than the scan"
    );
    let undeclared: Vec<&str> = calls[0]
        .arguments
        .iter()
        .map(|(name, _)| name.as_str())
        .filter(|name| !MODULE_META_ARGUMENTS.contains(name) && !declared.contains(*name))
        .collect();
    assert_eq!(
        undeclared,
        vec!["consol_egress_cidr"],
        "the scan did not find the misspelled argument, so it would not have found the one that \
         stopped every plan"
    );
}

#[test]
fn a_module_block_omitting_a_required_input_is_found_by_this_scan() {
    // The other direction, same reasoning: a fixture rather than a mutation of
    // a file another workstream owns.
    let text = std::fs::read_to_string(terraform_root().join("modules/network/variables.tf"))
        .expect("modules/network/variables.tf is readable");
    let required = variables_without_a_default(&text);
    // The premise, on the delimited name rather than a substring: `region` is
    // a substring of nothing here today, and writing it as a set membership is
    // what keeps that true if a `region_override` is ever added.
    assert!(
        required.contains("region"),
        "modules/network no longer requires `region` without a default; this fixture's premise \
         needs rewriting rather than the scan"
    );
    let calls = module_calls("fixture.tf", A_ROOT_THAT_WOULD_NOT_PLAN);
    let passed: BTreeSet<&str> = calls[0]
        .arguments
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert!(
        !passed.contains("region"),
        "the fixture passes `region`, so it cannot demonstrate the omission"
    );
    let omitted: Vec<&String> = required
        .iter()
        .filter(|name| !passed.contains(name.as_str()))
        .collect();
    assert!(
        omitted.contains(&&"region".to_string()),
        "the scan found no omitted required input in a block that omits several: {omitted:#?}"
    );
}

// --- the condition ADR 0030 set for itself, enforced ------------------------
//
// ADR 0030 put OpenObserve on the internet anonymously *because it was empty*,
// and wrote its own revisit trigger: "the moment any deployment sets
// `QIP_OPENOBSERVE_URL`". ADR 0033 is that trigger firing, and since
// 2026-09-26 it is applied for the invoker half: the RunService carries the
// load-balancer-only ingress `modules/openobserve` derives and no manifest
// grants the anonymous principal. Before that nothing checked the trigger —
// the comment beside the posture in `catalogue.tf` said it, and a comment
// stops nobody. The first catalogue entry to name the variable would have
// pointed the platform's telemetry at a store anyone on the internet can read
// and write, with every gate green. The tripwire stays: the posture that
// made it necessary is one manifest line away from returning.

/// The variable whose first appearance in a deployment is ADR 0030's trigger.
const OPENOBSERVE_URL_VARIABLE: &str = "QIP_OPENOBSERVE_URL";

/// Where the RunService manifests live since ADR 0036: one directory per
/// environment, each holding OpenObserve's manifest beside the catalogue's.
const GITOPS_ENVS: &str = "infrastructure/gitops/envs";
const ENVIRONMENTS: [&str; 4] = ["dev", "test", "stage", "prod"];

/// The `RunService` documents under every environment, as
/// `(file, environment, document text)`. Line-based, like the catalogue
/// reads here: a document is the text between `---` separators.
fn run_service_documents() -> Vec<(String, String, String)> {
    let mut documents = Vec::new();
    for environment in ENVIRONMENTS {
        let directory = terraform_root()
            .parent()
            .expect("the terraform root sits under infrastructure/")
            .parent()
            .expect("infrastructure/ sits under the repository root")
            .join(GITOPS_ENVS)
            .join(environment);
        assert!(
            directory.is_dir(),
            "{GITOPS_ENVS}/{environment} does not exist; ADR 0036 decision 4 puts OpenObserve's \
             RunService there, and until it lands this tripwire cannot read the posture"
        );
        let mut paths: Vec<PathBuf> = Vec::new();
        let mut stack = vec![directory];
        while let Some(current) = stack.pop() {
            for entry in std::fs::read_dir(&current).expect("readable").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "yaml" || e == "yml") {
                    paths.push(path);
                }
            }
        }
        paths.sort();
        for path in paths {
            let content = std::fs::read_to_string(&path).expect("readable");
            for document in content.split("\n---") {
                if document
                    .lines()
                    .any(|line| line.trim_end() == "kind: RunService")
                {
                    documents.push((
                        path.display().to_string(),
                        environment.to_string(),
                        document.to_string(),
                    ));
                }
            }
        }
    }
    documents
}

/// Whether OpenObserve is anonymously reachable — `ingress: INGRESS_TRAFFIC_ALL`
/// on its RunService — in every environment. The four must agree: a posture
/// that differs by environment is one this tripwire cannot reason about.
fn openobserve_is_anonymous() -> bool {
    let mut postures: Vec<(String, bool)> = Vec::new();
    for (file, environment, document) in run_service_documents() {
        let named = document
            .lines()
            .any(|line| line.trim_end() == format!("  name: qip-{environment}-openobserve"));
        if !named {
            continue;
        }
        let open = document
            .lines()
            .any(|line| line.trim() == "ingress: INGRESS_TRAFFIC_ALL");
        postures.push((file, open));
    }
    // Deployed only where the tfvars name its digest — dev today — so the
    // premise is at least one, and every environment that has it agrees.
    assert!(
        !postures.is_empty(),
        "no environment under {GITOPS_ENVS} deploys an OpenObserve RunService; the posture \
         this tripwire reads is nowhere"
    );
    let mut distinct: Vec<bool> = postures.iter().map(|(_, open)| *open).collect();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        1,
        "OpenObserve's posture differs by environment: {postures:?}"
    );
    distinct[0]
}

/// Every RunService container `env` entry naming `name`, as `file:line`.
///
/// The whole identifier: `- name: QIP_OPENOBSERVE_URL_FILE` is not the
/// variable, and the value after `name:` is compared as a token.
fn run_services_setting(name: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (file, _, document) in run_service_documents() {
        for (index, line) in document.lines().enumerate() {
            let entry = line.trim_start();
            let entry = entry.strip_prefix("- ").unwrap_or(entry);
            if entry
                .strip_prefix("name:")
                .is_some_and(|value| value.trim().trim_matches('"') == name)
            {
                found.push(format!("{file}:{}", index + 1));
            }
        }
    }
    found
}

/// The body of a column-zero `module "<name>" {` block, comments already
/// stripped by the caller, or `None` when the file declares no such block.
fn module_block_body<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let opening = format!("module \"{name}\" {{\n");
    let start = text.find(&opening)? + opening.len();
    let end = text[start..].find("\n}\n")?;
    Some(&text[start..start + end])
}

/// Every line, 1-based, whose left-hand side is exactly `name`.
///
/// The whole identifier, never a substring: `QIP_OPENOBSERVE_URL_FILE` would
/// contain the token, and the `env` and `secret_env` maps both write the
/// variable as `NAME = ...`, so the name up to the `=` is the delimited thing.
fn lines_setting(text: &str, name: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| {
            line.split_once('=')
                .is_some_and(|(lhs, _)| lhs.trim() == name && !lhs.trim().is_empty())
        })
        .map(|(index, _)| index + 1)
        .collect()
}

/// The tripwire, over a catalogue's text and the manifests' posture: refused
/// when OpenObserve is still anonymous and any deployment — a catalogue
/// entry, or a RunService's own env — sets the variable that would fill it.
///
/// The posture is the manifest's since ADR 0036 (`ingress: INGRESS_TRAFFIC_ALL`
/// on OpenObserve's RunService, where the catalogue's module block used to
/// say `open-anonymous`), so it is passed in rather than read from the
/// catalogue. Returns the refusal as an `Err` rather than panicking so the
/// fixture test below can prove it fires without the process aborting on
/// the fixture.
fn openobserve_stays_empty_while_anonymous(
    catalogue: &str,
    anonymous: bool,
    manifest_setters: &[String],
) -> Result<(), String> {
    if !anonymous {
        return Ok(());
    }
    let setters = lines_setting(catalogue, OPENOBSERVE_URL_VARIABLE);
    if setters.is_empty() && manifest_setters.is_empty() {
        return Ok(());
    }
    Err(format!(
        "catalogue.tf sets {OPENOBSERVE_URL_VARIABLE} at line(s) {setters:?} and the RunService \
         manifests set it at {manifest_setters:?} while OpenObserve's RunService is still \
         `ingress: INGRESS_TRAFFIC_ALL` with `allUsers` as its invoker (open-anonymous). \
         That is the trigger ADR 0030 set for itself — the store stops being empty the \
         moment a deployment sets this variable — and ADR 0033 is the decision it fires: \
         apply ADR 0033 (IAP, `public-edge`, named principals) before any workload points \
         its telemetry here, or re-argue the exposure in a new record. Do not set the \
         variable first."
    ))
}

#[test]
fn no_deployment_points_telemetry_at_openobserve_while_it_is_anonymous() {
    let catalogue = without_comments(
        &std::fs::read_to_string(terraform_root().join("catalogue.tf"))
            .expect("catalogue.tf is readable"),
    );
    // The premises, each stated so the assertion below cannot pass by
    // scanning the wrong thing. First: OpenObserve is deployed, and is
    // **not** anonymous, on its RunService in every environment.
    //
    // This premise read the other way until 2026-09-26 — it asserted the
    // service *was* anonymous, and told whoever applied ADR 0033 to retire
    // the tripwire. It is inverted instead. With the posture authenticated
    // the tripwire below is handed `false` and returns `Ok` whatever the
    // catalogue says, so a test left asserting only the tripwire would be
    // vacuous in exactly the direction that matters: `INGRESS_TRAFFIC_ALL`
    // restored on the manifest, and every deployment free to point its
    // telemetry at a store anyone can write to. Asserting the posture here
    // is what keeps this test able to fail.
    assert!(
        module_block_body(&catalogue, "openobserve").is_some(),
        "catalogue.tf no longer declares module \"openobserve\"; the workload's identity is gone \
         and this tripwire's subject with it"
    );
    let anonymous = openobserve_is_anonymous();
    assert!(
        !anonymous,
        "OpenObserve's RunService is INGRESS_TRAFFIC_ALL again — ADR 0030's anonymous posture, \
         which ADR 0033 ended. Put it back on the load-balancer-only ingress modules/openobserve \
         derives for the authenticated posture; if it must be public, that is a new record \
         amending ADR 0033, not a manifest edit"
    );
    // Second: the scanner sees the catalogue's variables at all. The three
    // built entries each set the autonomy ceiling, so a walk that found fewer
    // has stopped reading `env` maps and would find nothing below either.
    let ceilings = lines_setting(&catalogue, "QIP_AUTONOMY_CEILING");
    assert!(
        ceilings.len() >= 3,
        "only {ceilings:?} lines set QIP_AUTONOMY_CEILING; the three catalogue entries each \
         set it, so the scan has stopped reading env maps"
    );
    // Third: today nothing sets the variable — neither the catalogue nor a
    // RunService — which is what ADR 0030 relied on and `manifest_wiring.rs`
    // records for each binary. The manifest scan sees env entries at all:
    // every RunService sets the autonomy ceiling, so a walk finding fewer
    // than four has stopped reading env lists.
    let manifest_ceilings = run_services_setting("QIP_AUTONOMY_CEILING");
    assert!(
        manifest_ceilings.len() >= 4,
        "only {manifest_ceilings:?} RunService env entries set QIP_AUTONOMY_CEILING; the \
         manifest scan has stopped reading env lists"
    );
    assert!(
        lines_setting(&catalogue, OPENOBSERVE_URL_VARIABLE).is_empty(),
        "catalogue.tf now sets {OPENOBSERVE_URL_VARIABLE}; this test's premise that nothing \
         does is false, and the assertion below is the one that says what to do"
    );
    let manifest_setters = run_services_setting(OPENOBSERVE_URL_VARIABLE);
    if let Err(refusal) =
        openobserve_stays_empty_while_anonymous(&catalogue, anonymous, &manifest_setters)
    {
        panic!("{refusal}");
    }
}

#[test]
fn a_catalogue_entry_setting_the_openobserve_url_while_it_is_anonymous_is_refused() {
    // The mutation, kept rather than performed, for the reason the two
    // fixture tests above give: `infrastructure/**` is another workstream's
    // and a real edit is a window somebody else reads. The fixture is the
    // real catalogue with one line added to the API entry's `env` map, so
    // the parse being proven is the parse of the file as it is.
    let catalogue = without_comments(
        &std::fs::read_to_string(terraform_root().join("catalogue.tf"))
            .expect("catalogue.tf is readable"),
    );
    let anchor = "        QIP_AUTONOMY_CEILING = var.autonomy_ceiling\n";
    assert!(
        catalogue.contains(anchor),
        "the API entry no longer sets QIP_AUTONOMY_CEILING at the indentation this fixture \
         splices after; move the anchor rather than the tripwire"
    );
    let with_url = catalogue.replacen(
        anchor,
        &format!(
            "{anchor}        {OPENOBSERVE_URL_VARIABLE} = \"http://openobserve.internal:5080\"\n"
        ),
        1,
    );
    assert_eq!(
        lines_setting(&with_url, OPENOBSERVE_URL_VARIABLE).len(),
        1,
        "the fixture sets the variable exactly once and the scan must find that line"
    );
    let refusal = openobserve_stays_empty_while_anonymous(&with_url, true, &[])
        .expect_err("a catalogue setting the URL while OpenObserve is anonymous is refused");
    for named in [
        "ADR 0030",
        "ADR 0033",
        OPENOBSERVE_URL_VARIABLE,
        "open-anonymous",
    ] {
        assert!(
            refusal.contains(named),
            "the refusal does not name {named}, so the person reading it is not told which \
             record to apply: {refusal}"
        );
    }

    // The same fixture with the posture already moved is admitted: the
    // tripwire is about the combination, and a gate that refused the URL
    // under every posture would refuse the fix ADR 0033 prescribes.
    assert_eq!(
        openobserve_stays_empty_while_anonymous(&with_url, false, &[]),
        Ok(()),
        "the tripwire refuses the URL even once OpenObserve is behind IAP, so it would refuse \
         ADR 0033's own outcome"
    );
    // And a manifest setting it is refused the same way, naming the file.
    let from_manifest = openobserve_stays_empty_while_anonymous(
        &catalogue,
        true,
        &["infrastructure/gitops/envs/dev/api.yaml:40".to_string()],
    )
    .expect_err("a RunService setting the URL while OpenObserve is anonymous is refused");
    assert!(
        from_manifest.contains("envs/dev/api.yaml:40"),
        "the refusal does not name the manifest that set the variable: {from_manifest}"
    );

    // And the delimited match: a name that merely starts with the variable
    // is not the variable.
    let lookalike = catalogue.replacen(
        anchor,
        &format!("{anchor}        {OPENOBSERVE_URL_VARIABLE}_FILE = \"/etc/qip/collector\"\n"),
        1,
    );
    assert_eq!(
        openobserve_stays_empty_while_anonymous(&lookalike, true, &[]),
        Ok(()),
        "the scan matched `{OPENOBSERVE_URL_VARIABLE}_FILE` as the variable; the match is on a \
         substring, which is the trap the testing rules name"
    );
}

// --- the six `*_file` variables refuse a `..` segment explicitly ------------
//
// Security review MEDIUM-1: `^data/[A-Za-z0-9._/-]+\.json$` puts `.` and `/`
// both inside the character class, so `data/../infrastructure/anything.json`
// satisfies it — the class cannot tell a parent-directory hop from an
// ordinary subdirectory. Each variable's own `error_message` said the hop was
// refused; it was not. Reproduced against the real root with a scratch module
// holding the exact variable block (`terraform init`, `terraform plan
// -var risk_limits_file=data/../infrastructure/terraform/anything.json`):
// before the fix, `plan` printed `+ chosen =
// "data/../infrastructure/terraform/anything.json"` and exited 0; after it,
// `plan` refused with the message this test checks for, exit 1. `terraform
// validate`'s own graph evaluation does not exercise a caller-supplied value
// (it only sees each variable's `default`, which is `null`), so this needs a
// plan with `-var` — the same reason a scratch module was used to check it
// live rather than adding a permanent dependency on the `terraform` binary
// to this crate's test binary, which `ci.yml`'s `test` job does not install
// (only its separate `infrastructure` job does, via `hashicorp/setup-terraform`).
// This file's own convention is a textual contract check rather than a
// literal `terraform plan`, so the regression guard below is that: it reads
// the same source the live plan proved, rather than re-deriving it.

/// The variables sharing `^data/[A-Za-z0-9._/-]+\.json$`, named in the
/// security review's MEDIUM-1.
const FILE_PATH_VARIABLES: [&str; 7] = [
    "venue_registrations_file",
    "wallet_statement_file",
    "capital_fabric_file",
    "central_horizons_file",
    "risk_limits_file",
    "source_removals_file",
    "source_candidates_file",
];

/// Whether `path` would satisfy `^data/[A-Za-z0-9._/-]+\.json$` on the
/// character class alone, with no `regex` engine — this workspace holds
/// none (ADR 0002, ADR 0009). `data/` and `.json` are the pattern's only
/// fixed parts; everything between them need only be in the bracketed
/// class.
fn admitted_by_the_character_class_alone(path: &str) -> bool {
    let Some(middle) = path
        .strip_prefix("data/")
        .and_then(|rest| rest.strip_suffix(".json"))
    else {
        return false;
    };
    !middle.is_empty()
        && middle
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '/' | '-'))
}

#[test]
fn a_parent_directory_hop_would_satisfy_the_shared_character_class_on_its_own() {
    // Premise for the test below: the character class the six `*_file`
    // variables share admits a `..` segment by itself, because `.` and `/`
    // are both inside the brackets. If this premise were false, the
    // `strcontains` guard the next test looks for would be redundant rather
    // than the fix for a real gap.
    assert!(
        admitted_by_the_character_class_alone("data/../infrastructure/terraform/anything.json"),
        "the premise failed: the character class alone already refuses a parent-directory hop, \
         so this file's fix would be guarding against nothing"
    );
    assert!(
        !admitted_by_the_character_class_alone("/etc/anything.json"),
        "the premise failed: an absolute path already fails the character class alone, so it is \
         not the shape this test is about"
    );
}

/// The text of one `variable "{name}" { … }` block from a `variables.tf`
/// source, up to the first `\n}\n` — the same "closes at column zero" rule
/// `admitted_ceiling_levels` in `infrastructure.rs` uses, because nested
/// `validation` blocks close indented.
fn variable_block<'a>(source: &'a str, name: &str) -> &'a str {
    let marker = format!("variable \"{name}\" {{");
    let start = source
        .find(&marker)
        .unwrap_or_else(|| panic!("variables.tf no longer declares a \"{name}\" variable"));
    let body = &source[start..];
    match body.find("\n}\n") {
        Some(end) => &body[..end],
        None => body,
    }
}

#[test]
fn every_file_variable_refuses_a_path_traversal_segment_explicitly() {
    // Each of the six variables' own validation must refuse a `..` segment
    // by name, not merely by the character class the previous test showed
    // cannot tell it apart from an ordinary path. Checked on the delimited
    // call `!strcontains(var.{name}, "..")` rather than a bare `contains(".."
    // )` substring, because `strcontains` also appears as a substring of
    // nothing else here, but the point of naming the exact call is that a
    // rewrite to some other predicate would have to update this test rather
    // than pass it by accident.
    let variables = std::fs::read_to_string(terraform_root().join("variables.tf"))
        .expect("infrastructure/terraform/variables.tf is readable");
    let mut checked = 0usize;
    for name in FILE_PATH_VARIABLES {
        let block = variable_block(&variables, name);
        assert!(
            block.contains(&format!("!strcontains(var.{name}, \"..\")")),
            "{name}'s validation no longer refuses a `..` segment explicitly: {block}"
        );
        assert!(
            block.contains("refused outright"),
            "{name}'s error message no longer says a `..` segment is refused outright, so an \
             operator reading the refusal would not know why a value matching the character \
             class was rejected: {block}"
        );
        checked += 1;
    }
    assert_eq!(
        checked,
        FILE_PATH_VARIABLES.len(),
        "not every listed variable was found in variables.tf"
    );
}

/// R12-FINOPS-10134: every resource carries an `owner` and a `region` label,
/// and the owner is a validated input each environment states.
///
/// The failure this prevents: a bill or an orphaned resource that nobody can
/// trace to a team. `owner` has no default because a default is a guess that
/// labels an environment whose tfvars forgot the line as owned by whoever
/// wrote the default. The value is a team label; an `@` or an uppercase
/// letter would mean a personal identifier or an invalid label value.
///
/// Mutation: delete `owner = var.owner` from `local.labels` in main.tf, or the
/// `owner` line from one environment's tfvars.
#[test]
fn every_resource_label_set_names_an_owner_and_region_each_environment_states() {
    let root = terraform_root();
    let variables = std::fs::read_to_string(root.join("variables.tf")).expect("readable");
    let owner = variable_block(&variables, "owner");
    assert!(
        owner.contains("validation {") && owner.contains("regex(\"^[a-z]"),
        "the `owner` variable no longer validates itself as a lowercase label"
    );
    assert!(
        !owner.lines().any(|l| {
            let l = l.trim_start();
            l.starts_with("default ") || l.starts_with("default=")
        }),
        "the `owner` variable has a default; an environment that forgot to state it would be \
         labelled with a guess"
    );
    let main = without_comments(&std::fs::read_to_string(root.join("main.tf")).expect("readable"));
    let labels = main
        .split("labels = {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }").next())
        .expect("main.tf declares local.labels");
    let compact = |line: &str| line.split_whitespace().collect::<Vec<_>>().join("");
    let lines: Vec<String> = labels.lines().map(compact).collect();
    assert!(
        lines.iter().any(|l| l == "platform=\"qip\""),
        "premise: the label block read is local.labels"
    );
    for wanted in ["owner=var.owner", "region=var.region"] {
        assert!(
            lines.iter().any(|l| l == wanted),
            "local.labels no longer carries `{wanted}`"
        );
    }
    let mut seen = 0usize;
    for environment in ["dev", "test", "stage", "prod"] {
        let path = repository_root()
            .join("infrastructure/environments")
            .join(environment)
            .join("terraform.tfvars");
        let tfvars = without_comments(&std::fs::read_to_string(&path).expect("tfvars readable"));
        let value = tfvars
            .lines()
            .filter_map(|l| l.split_once('='))
            .find(|(key, _)| key.trim() == "owner")
            .map(|(_, v)| v.trim().trim_matches('"').to_string())
            .unwrap_or_else(|| panic!("{environment}'s terraform.tfvars states no `owner`"));
        assert!(
            !value.is_empty()
                && value.starts_with(|c: char| c.is_ascii_lowercase())
                && value
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-'),
            "{environment}'s owner `{value}` is not a lowercase label value"
        );
        seen += 1;
    }
    assert_eq!(seen, 4, "not every environment was checked");
}

/// R12-DATA-8127: the deep brain's batch load runs `CREATE_NEVER`, so a
/// dataset that holds no `resolved_outcomes` table refuses every load and the
/// warehouse is never fed, with nothing failing before the first real load.
/// The table is declared in `modules/data` behind `enable_bigquery`, in the
/// research dataset, with exactly the columns `row()` writes.
///
/// Mutation (2026-12-06): remove one schema column from the table, rename the
/// table id, or drop the `count` gate, and this fails; restored by `cmp`.
#[test]
fn the_resolved_outcomes_table_exists_in_the_research_dataset_with_the_columns_the_load_writes() {
    let root = repository_root();
    let tf = std::fs::read_to_string(root.join("infrastructure/terraform/modules/data/main.tf"))
        .expect("modules/data/main.tf readable");
    let rs =
        std::fs::read_to_string(root.join("backend/crates/apps/qip-deepbrain/src/warehouse.rs"))
            .expect("warehouse.rs readable");

    // The columns and the table name the Rust side loads.
    let row_fn = rs
        .split_once("fn row(")
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map(|(body, _)| body)
        .expect("premise: warehouse.rs has a row()");
    let written: BTreeSet<String> = row_fn
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let rest = l.strip_prefix('"')?;
            let (key, after) = rest.split_once('"')?;
            after.starts_with(':').then(|| key.to_string())
        })
        .collect();
    assert_eq!(
        written.len(),
        11,
        "premise: row() writes 11 columns: {written:?}"
    );
    let table_const = rs
        .lines()
        .find(|l| l.starts_with("pub const OUTCOMES_TABLE"))
        .and_then(|l| l.split('"').nth(1))
        .expect("premise: OUTCOMES_TABLE is declared");

    // The Terraform side: one table resource, gated, in the research dataset.
    let header = "resource \"google_bigquery_table\" \"resolved_outcomes\" {";
    let block = tf
        .split_once(header)
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map(|(body, _)| body)
        .expect("modules/data declares google_bigquery_table.resolved_outcomes");
    assert!(
        block.contains("count = var.enable_bigquery ? 1 : 0"),
        "the table is gated on enable_bigquery, as the dataset is"
    );
    assert!(
        block.contains("dataset_id = google_bigquery_dataset.research[0].dataset_id"),
        "the table lives in the research dataset"
    );
    assert!(
        block.contains(&format!("table_id   = \"{table_const}\"")),
        "the table id is the one the load targets: {table_const}"
    );
    let declared: BTreeSet<String> = block
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("{ name = \"")
                .and_then(|r| r.split_once('"'))
                .map(|(k, _)| k.to_string())
        })
        .collect();
    assert_eq!(
        declared, written,
        "the table's columns differ from the columns row() writes"
    );
}

/// Every `name = "x"` in a Terraform block, whatever the spacing or line
/// breaks around the `=`; a name that is the tail of another identifier
/// (`table_name`) is not one.
fn terraform_names(block: &str) -> BTreeSet<String> {
    let bytes = block.as_bytes();
    let mut found = BTreeSet::new();
    for (at, _) in block.match_indices("name") {
        if at > 0 && (bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_') {
            continue;
        }
        let rest = block[at + 4..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        if let Some((name, _)) = rest
            .trim_start()
            .strip_prefix('"')
            .and_then(|r| r.split_once('"'))
        {
            found.insert(name.to_ascii_lowercase());
        }
    }
    found
}

/// Every `"key"` followed by a colon (spaces allowed) in a Rust block.
fn quoted_keys(block: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut rest = block;
    while let Some((_, after)) = rest.split_once('"') {
        let Some((key, tail)) = after.split_once('"') else {
            break;
        };
        if tail.trim_start().starts_with(':') {
            found.insert(key.to_ascii_lowercase());
        }
        rest = tail;
    }
    found
}

/// Column names in a BigQuery schema held in a Terraform JSON file or in a
/// `schema` string (`jsonencode([...])` or a JSON document).
fn json_schema_columns(schema: &serde_json::Value) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    match schema {
        serde_json::Value::Object(map) => {
            if let Some(serde_json::Value::String(name)) = map.get("name") {
                found.insert(name.to_ascii_lowercase());
            }
            for value in map.values() {
                found.extend(json_schema_columns(value));
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                found.extend(json_schema_columns(item));
            }
        }
        serde_json::Value::String(text) => {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(text) {
                found.extend(json_schema_columns(&parsed));
            } else {
                // An HCL expression in a JSON string: read each `name` key.
                let mut rest = text.as_str();
                while let Some(at) = rest.find("\"name\"") {
                    let after = rest[at + 6..].trim_start();
                    let Some(after) = after.strip_prefix(':') else {
                        rest = &rest[at + 6..];
                        continue;
                    };
                    let after = after.trim_start();
                    let Some(after) = after.strip_prefix('"') else {
                        rest = &rest[at + 6..];
                        continue;
                    };
                    let Some((name, _)) = after.split_once('"') else {
                        break;
                    };
                    found.insert(name.to_ascii_lowercase());
                    rest = after;
                }
            }
        }
        _ => {}
    }
    found
}

/// Every `google_bigquery_table` declared in one Terraform JSON file, with
/// the columns its `schema` names.
fn json_bigquery_tables(value: &serde_json::Value) -> Vec<(String, BTreeSet<String>)> {
    let mut found = Vec::new();
    let Some(tables) = value
        .get("resource")
        .and_then(|r| r.get("google_bigquery_table"))
        .and_then(serde_json::Value::as_object)
    else {
        return found;
    };
    for (label, body) in tables {
        let Some(body) = body.as_object() else {
            continue;
        };
        let table = body
            .get("table_id")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(label)
            .to_string();
        let columns = body
            .get("schema")
            .map(json_schema_columns)
            .unwrap_or_default();
        found.push((table, columns));
    }
    found
}

/// R12-DATA-8123: tier K3 holds facts derived from a document, never the
/// document. The runtime guard is `qip_mesh::bigquery::refuse_document_columns`,
/// which `OutcomeSink::ship` calls on every staged row before the upload (the
/// load path never reaches `insert`). This test holds the other two things
/// that decide what reaches the table: no BigQuery table declared anywhere in
/// the Terraform tree names a refused column, and `row()` stages no such key
/// and exactly the declared schema. The list is read from the library, with
/// its full length asserted so that emptying it cannot pass.
///
/// Mutation (2026-12-06): rename `subject` to `raw_payload`, or add a `body`
/// column, in the table (compact, spaced or multi-line); put a refused key in
/// `row()` (with or without a space before the colon); delete a name from
/// `DOCUMENT_COLUMNS`; or drop the `refuse_document_columns` call from
/// `ship`; each fails this; restored by `cmp`.
#[test]
fn no_warehouse_table_or_staged_row_carries_a_document_column() {
    let root = repository_root();
    let mesh =
        std::fs::read_to_string(root.join("backend/crates/services/qip-mesh/src/bigquery.rs"))
            .expect("bigquery.rs readable");
    let refused: BTreeSet<String> = mesh
        .split_once("const DOCUMENT_COLUMNS")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(list, _)| {
            list.lines()
                .filter_map(|l| l.trim().strip_prefix('"')?.split_once('"'))
                .map(|(name, _)| name.to_ascii_lowercase())
                .collect()
        })
        .expect("premise: bigquery.rs declares DOCUMENT_COLUMNS");
    let expected: BTreeSet<String> = [
        "body",
        "text",
        "html",
        "content",
        "document",
        "article",
        "raw",
        "raw_payload",
        "full_text",
        "document_text",
        "article_text",
        "transcript",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    assert_eq!(
        refused, expected,
        "premise: the refused list changed; widening it is fine, but update this premise \
         deliberately, because narrowing it silently is the failure this guards"
    );

    let mut tables = 0;
    let mut outcomes = BTreeSet::new();
    let mut stack = vec![root.join("infrastructure/terraform")];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)
            .expect("terraform tree readable")
            .flatten()
        {
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_none_or(|n| n != ".terraform") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "tf") {
                let text = std::fs::read_to_string(&path).expect("tf readable");
                for block in text.split("resource \"google_bigquery_table\" ").skip(1) {
                    tables += 1;
                    let is_outcomes = block.starts_with("\"resolved_outcomes\"");
                    let block = block.split("\n}\n").next().unwrap_or("");
                    let columns = terraform_names(block);
                    assert!(
                        !columns.is_empty(),
                        "a BigQuery table in {} declares no column this test can read \
                         (a schema from file() or a variable hides it from the guard)",
                        path.display()
                    );
                    let clash: Vec<_> = columns.intersection(&refused).collect();
                    assert!(
                        clash.is_empty(),
                        "a warehouse table in {} declares document column(s) {clash:?}: tier K3 \
                         holds derived facts, never the document",
                        path.display()
                    );
                    if is_outcomes {
                        outcomes = columns;
                    }
                }
            } else if path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().ends_with(".tf.json"))
            {
                let text = std::fs::read_to_string(&path).expect("tf.json readable");
                let json: serde_json::Value = serde_json::from_str(&text)
                    .unwrap_or_else(|e| panic!("{} is not JSON: {e}", path.display()));
                for (table, columns) in json_bigquery_tables(&json) {
                    tables += 1;
                    let is_outcomes = table == "resolved_outcomes";
                    assert!(
                        !columns.is_empty(),
                        "a BigQuery table in {} declares no column this test can read \
                         (a schema from file() or a variable hides it from the guard)",
                        path.display()
                    );
                    let clash: Vec<_> = columns.intersection(&refused).collect();
                    assert!(
                        clash.is_empty(),
                        "a warehouse table in {} declares document column(s) {clash:?}: tier K3 \
                         holds derived facts, never the document",
                        path.display()
                    );
                    if is_outcomes {
                        outcomes = columns;
                    }
                }
            }
        }
    }
    assert!(tables >= 1, "premise: a BigQuery table is declared");
    assert!(
        outcomes.contains("hypothesis_id"),
        "premise: the resolved_outcomes schema was read: {outcomes:?}"
    );
    let fixture = serde_json::json!({
        "resource": {
            "google_bigquery_table": {
                "bad": {
                    "table_id": "bad",
                    "schema": "[{\"name\": \"hypothesis_id\"}, {\"name\": \"body\"}]"
                }
            }
        }
    });
    let fixture_tables = json_bigquery_tables(&fixture);
    assert_eq!(fixture_tables.len(), 1, "premise: one table in the fixture");
    assert!(
        fixture_tables[0].1.contains("body") && fixture_tables[0].1.contains("hypothesis_id"),
        "premise: the tf.json scan reads columns from a schema string: {fixture_tables:?}"
    );

    let rs =
        std::fs::read_to_string(root.join("backend/crates/apps/qip-deepbrain/src/warehouse.rs"))
            .expect("warehouse.rs readable");
    let row_fn = rs
        .split_once("fn row(")
        .and_then(|(_, rest)| rest.split_once("\n}\n"))
        .map(|(body, _)| body)
        .expect("premise: warehouse.rs has a row()");
    let staged = quoted_keys(row_fn);
    assert_eq!(
        staged, outcomes,
        "row() stages different columns from the declared resolved_outcomes schema"
    );
    let clash: Vec<_> = staged.intersection(&refused).collect();
    assert!(
        clash.is_empty(),
        "the staged row carries document column(s) {clash:?}"
    );

    // The runtime guard sits on the path that runs: before the upload.
    let ship = rs
        .split_once("pub fn ship(")
        .map(|(_, rest)| rest)
        .expect("premise: warehouse.rs has ship()");
    let guard = ship
        .find("refuse_document_columns(")
        .expect("ship() must call refuse_document_columns on each staged row");
    let upload = ship
        .find("self.staging.put(")
        .expect("premise: ship() uploads the staged file");
    assert!(guard < upload, "the guard runs after the upload");
}

/// R12-LEDGER-5006, r69 callers reader: the deployed ledger is told which
/// venues settle on a cycle, under the variable the binary reads, and the
/// default names exactly the venues the committed producers stamp their
/// fills with. Without the line a deployed ledger books every fill's cash at
/// once, so a purchase never reads as a pending payable; with a default
/// naming venues no fill carries, the same. The first draft of this default
/// named the universe's listing codes, and the desk fills at
/// `simulated-venue`, so it would have shipped a line that matched nothing.
///
/// The rendered script is checked by the module's own tftest
/// (`the_ledger_is_told_the_venues_that_settle_on_a_cycle`); this holds the
/// committed sources that render it to the binary and the producers.
///
/// Mutations, each restored byte-for-byte: drop the template line — the
/// first assertion fails; drop the `templatefile` binding — the second
/// fails; take `simulated-venue` out of the default — the producer
/// assertion fails.
#[test]
fn the_ledger_is_told_the_venues_the_committed_producers_fill_at() {
    use qip_execution_engine::broker::{Broker, SimulatedBroker};
    let module = terraform_root().join("modules/ledgerd");
    let read = |name: &str| {
        std::fs::read_to_string(module.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    };
    let variable = qip_ledgerd::config::SETTLEMENT_CYCLE_VENUES;
    assert!(
        read("startup.sh.tftpl")
            .lines()
            .any(|line| line == format!("{variable}=${{settlement_cycle_venues}}")),
        "the ledger's startup script does not write {variable}"
    );
    assert!(
        without_comments(&read("main.tf"))
            .contains("settlement_cycle_venues  = join(\",\", var.settlement_cycle_venues)"),
        "main.tf does not render the module's settlement_cycle_venues into the script"
    );
    let variables = without_comments(&read("variables.tf"));
    let block = variables
        .split("variable \"settlement_cycle_venues\"")
        .nth(1)
        .expect("the module declares settlement_cycle_venues");
    let default: BTreeSet<String> = block
        .lines()
        .find_map(|line| line.trim().strip_prefix("default"))
        .expect("settlement_cycle_venues has a default")
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect();
    // The producers: the desk's broker, and every venue key dev's execution
    // nodes declare.
    let mut producers = BTreeSet::from([SimulatedBroker::new(
        qip_execution_engine::broker::SimulationSettings::default(),
        0,
    )
    .name()
    .to_string()]);
    let tfvars = without_comments(
        &std::fs::read_to_string(
            repository_root().join("infrastructure/environments/dev/terraform.tfvars"),
        )
        .expect("dev's tfvars"),
    );
    let mut in_venues = false;
    for line in tfvars.lines().map(str::trim) {
        if line.starts_with("venues = {") {
            in_venues = true;
        } else if in_venues && line == "}" {
            in_venues = false;
        } else if in_venues && let Some(key) = line.split('"').nth(1) {
            producers.insert(key.to_string());
        }
    }
    assert!(
        producers.len() >= 2,
        "premise: the desk's broker and at least one node venue: {producers:?}"
    );
    assert_eq!(
        default, producers,
        "the ledger's settlement-cycle venues are not the venues the committed producers fill at"
    );
}

/// R12-RISK-4112, decisions 33.444 and 33.450: the grant arm of the
/// per-instrument disagreement narrowing is dormant on qip-api, an accepted
/// posture. A grant reads spreads the cycle measured over the instruments it
/// prices, and qip-api's committed configuration gives its cycle no price
/// history: no price-input setting anywhere in `catalogue.tf` outside the two
/// brains' entries (the api entry, `locals` and every other line included), and
/// no call to anything named `observe...` anywhere under `qip-api/src`, at any
/// depth and on any receiver, except the few sites reviewed below by file,
/// function and method. Until a price input exists the row's ceiling is
/// DEPLOY-READY, not COMPLETE. The day one is committed this fails and names
/// the row to revisit (assert, with a cycle over that input, the narrowed
/// grant of
/// `a_cycle_measured_disagreement_narrows_the_attested_grant_by_its_own_cells_instruments`).
///
/// Mutations: add `QIP_API_TAPE_PATH` to a `locals` map or to the api entry of
/// `catalogue.tf`, or an `observe...` call to any qip-api source file, at any
/// depth; each fails it.
#[test]
fn the_per_instrument_disagreement_grant_arm_is_dormant_on_qip_api_until_a_price_history_is_committed()
 {
    use qip_acceptance::price_inputs::{names, outside_the_brains, rust_sources_under};
    let root = repository_root();
    let names = names();
    assert_eq!(names.len(), 3, "premise: three price inputs are named");

    let catalogue = std::fs::read_to_string(root.join("infrastructure/terraform/catalogue.tf"))
        .expect("catalogue.tf is committed");
    let outside = without_comments(&outside_the_brains(&catalogue));
    assert!(
        outside.contains("cloud_run_catalogue") && outside.contains("api = {"),
        "premise: the api entry is still read after the brains are blanked"
    );
    for name in &names {
        assert!(
            !outside.contains(name.as_str()),
            "catalogue.tf names {name} outside the fast brain's and the deep brain's entries: \
             qip-api's cycle may hold a price history and R12-RISK-4112's grant arm is no \
             longer dormant (decisions 33.444, 33.450). Revisit the row"
        );
    }

    let sources = rust_sources_under(&root.join("backend/crates/apps/qip-api/src"));
    assert!(
        sources.len() >= 20,
        "premise: the scan read qip-api's sources ({})",
        sources.len()
    );
    let mut seen_allowed = std::collections::BTreeSet::new();
    let mut unreviewed = Vec::new();
    // The names to watch are read off the kernel: every public function that
    // reaches the writer of the price history, whatever it is called, beside
    // the `observe` prefix (decision 33.508).
    let kernel =
        std::fs::read_to_string(root.join("backend/crates/runtime/qip-kernel/src/platform.rs"))
            .expect("platform.rs is committed");
    let feeds = qip_acceptance::price_inputs::public_functions_reaching(&kernel, "absorb_records");
    assert!(
        feeds.contains("observe"),
        "premise: the kernel's public feeds are read: {feeds:?}"
    );
    for path in sources {
        let file = path
            .strip_prefix(root.join("backend/crates/apps/qip-api/src"))
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        for call in qip_acceptance::price_inputs::calls_matching(&text, &|name| {
            name.starts_with("observe") || feeds.contains(name)
        }) {
            match allowed_observation(&file, &call) {
                Some(reviewed) => {
                    seen_allowed.insert(reviewed);
                }
                None => unreviewed.push(format!(
                    "{file} calls `{}.{}` in `{}`",
                    call.receiver, call.method, call.function
                )),
            }
        }
    }
    assert!(
        unreviewed.is_empty(),
        "a price history can reach qip-api's cycle and R12-RISK-4112's grant arm is no longer \
         dormant (decisions 33.444, 33.450). Revisit the row, or review each call into \
         ALLOWED_OBSERVATIONS with its reason: {unreviewed:#?}"
    );
    // A row nothing matches any more is a row for code that is gone.
    for (file, function, method, _, _) in ALLOWED_OBSERVATIONS {
        assert!(
            seen_allowed.contains(&(file.to_string(), function.to_string(), method.to_string())),
            "ALLOWED_OBSERVATIONS names {file} `{function}` {method} and no such call exists"
        );
    }
}

/// The calls to `observe...` in qip-api that are reviewed, by file, function,
/// method and receiver text, and why none of them
/// feeds a price history to the platform's cycle. Every other one is refused.
/// The receiver column is the text the scan reads before the call; it is empty
/// where the call leads with a dot on its own line.
const ALLOWED_OBSERVATIONS: [(&str, &str, &str, &str, &str); 7] = [
    (
        "routes.rs",
        "dispatch",
        "observe_fresh",
        "platform",
        "the cycle route's SENSE step, reached only after `feed.sense(`: it runs only when the \
         process was given a feed, which is a price-input setting the catalogue scan reads",
    ),
    (
        "routes.rs",
        "dispatch",
        "observe_ledger_obligations",
        "platform",
        "the ledger's own fold of obligations, not a price",
    ),
    (
        "statement.rs",
        "observe_into",
        "observe_statement",
        "",
        "a custodian's holdings from a mounted file, not a price",
    ),
    (
        "statement.rs",
        "refresh",
        "observe_into",
        "statement",
        "the statement file re-read before an admitted cycle when it has moved, handed to the \
         holdings walk above",
    ),
    (
        "main.rs",
        "load_wallet_statement",
        "observe_into",
        "",
        "the same mounted statement, handed to the statement above",
    ),
    (
        "main.rs",
        "run",
        "observe",
        "&qip_core::deployment::DeploymentMarkers",
        "`DeploymentMarkers::observe`, which reads the process's deployment markers, not the platform",
    ),
    (
        "stream.rs",
        "since",
        "observe",
        "self.pulse",
        "the pulse monitor reading the platform's state, not feeding it",
    ),
];

/// The reviewed row a call matches, by file, function and method; and for the
/// feed route, that `feed.sense(` stands before the call in the same function.
fn allowed_observation(
    file: &str,
    call: &qip_acceptance::price_inputs::ObservingCall,
) -> Option<(String, String, String)> {
    ALLOWED_OBSERVATIONS
        .iter()
        .find(|(f, function, method, receiver, _)| {
            *f == file
                && call.method == *method
                && (call.function == *function || *function == "*")
                // The receiver is part of the review: `platform.observe(` and
                // `DeploymentMarkers::observe(` share a method name in one
                // function, and only one of them feeds the platform.
                && call.receiver == *receiver
        })
        .filter(|(_, _, method, _, _)| *method != "observe_fresh" || is_the_feed_route(file, call))
        .map(|(f, function, method, _, _)| {
            (f.to_string(), function.to_string(), method.to_string())
        })
}

/// The one site allowed to observe records into the platform: the cycle route
/// in `routes.rs`, `observe_fresh`, with `feed.sense(` **before** it in the same
/// function. It runs only when the process was given a feed, which is a
/// price-input setting, so the dormancy of the grant arm rests on the settings
/// the catalogue scan above reads and on nothing else.
fn is_the_feed_route(file: &str, call: &qip_acceptance::price_inputs::ObservingCall) -> bool {
    file == "routes.rs" && call.method == "observe_fresh" && call.before.contains("feed.sense(")
}

/// R12-RISK-4112, decision 33.505: the dormancy scan above reads calls named
/// `observe...`, which is every public way a record reaches the platform only
/// while that stays true. This pins it at the other end: the one private
/// function that takes records into the price history is `absorb_records`, and
/// the public functions that reach it are `observe...` and nothing else. A
/// method added tomorrow that feeds a price under another name is a method in
/// this list, and the scan above would not have seen it. (The corporate-action
/// adjuster rewrites history already held and is not a way in.)
///
/// Mutation: add `pub fn feed_prices(&mut self, r: Vec<SensedRecord>) -> usize {
/// self.absorb_records(r) }` to `platform.rs` and the naming assertion fails.
#[test]
fn the_only_public_ways_into_the_platforms_price_history_are_observe_methods() {
    use qip_acceptance::price_inputs::public_functions_reaching;
    let source = std::fs::read_to_string(
        repository_root().join("backend/crates/runtime/qip-kernel/src/platform.rs"),
    )
    .expect("platform.rs is committed");
    let ways = public_functions_reaching(&source, "absorb_records");
    assert!(
        ways.contains("observe") && ways.contains("observe_with_lineage"),
        "premise: the public feeds are found: {ways:?}"
    );
    let others: Vec<&String> = ways
        .iter()
        .filter(|name| !name.starts_with("observe"))
        .collect();
    assert!(
        others.is_empty(),
        "a public Platform method that is not named observe... reaches the price history's \
         writer, so the dormancy scan of qip-api's calls does not cover it: {others:?}"
    );
}

/// The reach scan sees a feed under any name, through a private helper, and
/// not prose or a function that merely sits beside the writer.
#[test]
fn the_reach_scan_finds_a_feed_under_any_name_and_not_a_function_beside_it() {
    use qip_acceptance::price_inputs::public_functions_reaching;
    let planted = "impl P {\n    pub fn feed(&mut self, r: R) {\n        self.helper(r);\n    }\n    fn helper(&mut self, r: R) {\n        self.absorb_records(r);\n    }\n    pub fn unrelated(&self) {\n        // absorb_records(r)\n        let s = \"self.absorb_records(r)\";\n    }\n    fn absorb_records(&mut self, r: R) {}\n}\n";
    let found = public_functions_reaching(planted, "absorb_records");
    assert_eq!(
        found,
        std::collections::BTreeSet::from(["feed".to_string()])
    );
}

/// An allowed file and function is not a licence for every receiver: a
/// `platform.observe(` planted in `main.rs` `run` or `stream.rs` `since`, the
/// two places a reviewed `observe` on another receiver stands, is refused.
///
/// Mutation: drop the receiver comparison from `allowed_observation` and both
/// planted calls are admitted.
#[test]
fn an_observe_on_the_platform_inside_an_allowed_file_and_function_is_refused() {
    use qip_acceptance::price_inputs::observing_calls;
    for (file, planted, reviewed) in [
        (
            "main.rs",
            "fn run() { platform.observe(r); }\n",
            "fn run() { let m = &qip_core::deployment::DeploymentMarkers::observe(x); }\n",
        ),
        (
            "stream.rs",
            "fn since() { platform.observe(r); }\n",
            "fn since() { let r = self.pulse.observe(x); }\n",
        ),
    ] {
        let calls = observing_calls(reviewed);
        assert_eq!(
            calls.len(),
            1,
            "premise: the reviewed call is seen: {reviewed}"
        );
        assert!(
            allowed_observation(file, &calls[0]).is_some(),
            "premise: the reviewed call is allowed in {file}: {reviewed}"
        );
        let calls = observing_calls(planted);
        assert_eq!(
            calls.len(),
            1,
            "premise: the planted call is seen: {planted}"
        );
        assert_eq!(
            allowed_observation(file, &calls[0]),
            None,
            "a feed of the platform was admitted by the file and function alone: {planted}"
        );
    }
}

/// A feed under a name that does not start with `observe` is seen by the call
/// scan once the kernel's reach names it, on any receiver, through an alias and
/// across a line break; a declaration, a comment and a string are not calls.
///
/// Mutation: make `calls_matching` ignore its matcher and read only the
/// `observe` prefix and the planted `seed_history` calls are not found.
#[test]
fn a_call_to_a_renamed_feed_is_seen_on_any_receiver_alias_and_line() {
    use qip_acceptance::price_inputs::calls_matching;
    let watched = |name: &str| name.starts_with("observe") || name == "seed_history";
    for planted in [
        "fn run() {\n    platform.seed_history(records);\n}\n",
        "fn run() {\n    state.platform.seed_history(records);\n}\n",
        "fn run() {\n    let p = &mut platform;\n    p.seed_history(r);\n}\n",
        "fn run() {\n    platform\n        .seed_history(records);\n}\n",
        "fn run() {\n    Platform::seed_history(&mut platform, r);\n}\n",
    ] {
        assert_eq!(
            calls_matching(planted, &watched).len(),
            1,
            "a call to a renamed feed was not seen: {planted}"
        );
    }
    for harmless in [
        "fn run() {\n    // platform.seed_history(records);\n}\n",
        "fn run() {\n    let note = \"platform.seed_history(r)\";\n}\n",
        "fn seed_history(platform: &mut P) {}\n",
        "fn run() {\n    reseed_history(x);\n    seed_history_later(y);\n}\n",
    ] {
        assert!(
            calls_matching(harmless, &watched).is_empty(),
            "something that is not a call was seen as one: {harmless:?}"
        );
    }
}

#[test]
fn the_observation_scan_sees_every_way_a_platform_is_fed_and_no_way_it_is_not() {
    use qip_acceptance::price_inputs::observing_calls;
    for planted in [
        "fn run() {\n    platform.observe(records);\n}\n",
        "fn run() {\n    platform.observe_fresh(records, \"x\", now);\n}\n",
        "fn run() {\n    platform.observe_with_lineage(records, lineage);\n}\n",
        "fn run() {\n    platform.observe_admitted(batch, now);\n}\n",
        "fn run() {\n    platform.observe_chain(links);\n}\n",
        "fn run() {\n    platform.observe_statement(holding);\n}\n",
        "fn run() {\n    platform.observe_borrow(reading);\n}\n",
        "fn run() {\n    state.platform.observe(records);\n}\n",
        "fn run() {\n    platform\n        .observe(records);\n}\n",
        "fn run() {\n    platform.observe (records);\n}\n",
        // An alias, whatever the receiver is called.
        "fn run() {\n    let p = &mut platform;\n    p.observe(r);\n}\n",
        "fn run() {\n    self.platform.lock().unwrap().observe(r);\n}\n",
        // An associated call.
        "fn run() {\n    Platform::observe(&mut platform, r);\n}\n",
        // A nested module.
        "mod inner {\n    pub fn feed(platform: &mut P) {\n        platform.observe(r);\n    }\n}\n",
        // A bare path reference: somebody else makes the call (reader r117).
        "fn run() {\n    let f = Platform::observe_fresh;\n}\n",
        "fn run() {\n    batches.iter().for_each(|b| go(b)).map(Platform::observe);\n}\n",
        "fn run() {\n    let f = Platform::observe;\n}\n",
    ] {
        assert_eq!(
            observing_calls(planted).len(),
            1,
            "a call that feeds the platform was not seen: {planted}"
        );
    }
    for harmless in [
        "fn run() {\n    // platform.observe(records);\n}\n",
        "fn run() {\n    let note = \"platform.observe(records)\";\n}\n",
        "fn observe_into(platform: &mut P) {}\n",
        "fn run() {\n    let at = parse_observed(x);\n    unobserved(y);\n}\n",
        "fn run() {}\n#[cfg(test)]\nmod tests {\n    fn t() { platform.observe(records); }\n}\n",
        // A module segment named like a feeder is not a reference to one.
        "use crate::observe::Thing;\nfn run() {}\n",
    ] {
        assert!(
            observing_calls(harmless).is_empty(),
            "something that does not feed the platform was seen as a call: {harmless:?}"
        );
    }
    let route = &observing_calls(
        "fn cycle() {\n    let s = feed.sense(now);\n    platform.observe_fresh(s, \"x\", now);\n}\n",
    )[0];
    assert!(
        is_the_feed_route("routes.rs", route),
        "the feed route is allowed"
    );
    assert!(
        !is_the_feed_route("main.rs", route),
        "the same call in another file was allowed"
    );
    let bare = &observing_calls("fn cycle() {\n    platform.observe_fresh(s, \"x\", now);\n}\n")[0];
    assert!(
        !is_the_feed_route("routes.rs", bare),
        "an observe_fresh not behind a feed was allowed"
    );
    // `feed.sense(` that stands only AFTER the call does not guard it.
    let after = &observing_calls(
        "fn cycle() {\n    platform.observe_fresh(s, \"x\", now);\n    let s = feed.sense(now);\n}\n",
    )[0];
    assert!(
        !is_the_feed_route("routes.rs", after),
        "a feed read after the call was taken as guarding it"
    );
}

#[test]
fn the_scan_walks_every_directory_under_qip_api_src_and_not_only_its_top() {
    use qip_acceptance::price_inputs::rust_sources_under;
    let dir = std::env::temp_dir().join(format!("qip-scan-walk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sub/deeper")).unwrap();
    std::fs::write(dir.join("top.rs"), "fn a() {}\n").unwrap();
    std::fs::write(dir.join("sub/mod.rs"), "fn b() {}\n").unwrap();
    std::fs::write(dir.join("sub/deeper/leaf.rs"), "fn c() {}\n").unwrap();
    std::fs::write(dir.join("sub/readme.md"), "not rust\n").unwrap();
    let found: Vec<String> = rust_sources_under(&dir)
        .iter()
        .map(|path| {
            path.strip_prefix(&dir)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        found,
        vec!["sub/deeper/leaf.rs", "sub/mod.rs", "top.rs"],
        "the walk missed a nested source or took a non-source"
    );
}

#[test]
fn the_catalogue_scan_reads_locals_and_the_api_entry_and_skips_only_the_two_brains() {
    use qip_acceptance::price_inputs::{assignment_of, outside_the_brains};
    let names = vec![
        "QIP_API_TAPE_PATH".to_string(),
        "QIP_CONNECTOR_SOURCE".to_string(),
    ];
    let catalogue = |extra_locals: &str, api_env: &str| {
        format!(
            "locals {{\n{extra_locals}}}\nlocals {{\n  cloud_run_catalogue = {{\n    api = {{\n      env = {{\n{api_env}      }}\n    }}\n    fastbrain = {{\n      env = {{\n        QIP_CONNECTOR_SOURCE = var.a\n      }}\n    }}\n    deepbrain = {{\n      env = {{\n        QIP_CONNECTOR_SOURCE = var.b\n      }}\n    }}\n  }}\n}}\n"
        )
    };
    let clean = catalogue("", "        OTHER = 1\n");
    assert_eq!(
        assignment_of(&outside_the_brains(&clean), &names),
        None,
        "the brains' own connector settings were read as qip-api's"
    );
    let planted_locals = catalogue(
        "  api_feed_env = {\n    QIP_API_TAPE_PATH = \"/x\"\n  }\n",
        "        OTHER = 1\n",
    );
    assert!(
        assignment_of(&outside_the_brains(&planted_locals), &names).is_some(),
        "a price input planted in a locals map was not found"
    );
    let planted_api = catalogue("", "        QIP_API_TAPE_PATH = \"/x\"\n");
    assert!(
        assignment_of(&outside_the_brains(&planted_api), &names).is_some(),
        "a price input planted in the api entry was not found"
    );
}

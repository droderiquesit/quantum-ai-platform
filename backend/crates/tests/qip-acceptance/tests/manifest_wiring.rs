//! Does the deployment configure the binary it runs?
//!
//! Every check here is about one seam: a deployment sets environment
//! variables, a binary reads environment variables, and nothing in either file
//! mentions the other. The two drift silently in both directions, and both
//! directions have already happened in this repository:
//!
//! * **A variable nothing reads.** The Kubernetes manifests set
//!   `QIP_AUTONOMY_CEILING` for three binaries while none of them read it. An
//!   operator lowering the ceiling changed nothing at all — and the manifest,
//!   the config map and the audit log all recorded a change. That is worse than
//!   an absent control, because an absent control is visibly absent.
//! * **A variable nothing sets.** `QIP_MESH_CELLS` and `QIP_MESH_PEER` appeared
//!   in no manifest at all, so the backbone was dead in every deployment while
//!   being complete and tested in process.
//! * **A variable nothing sets, that nothing refuses to start without.**
//!   `qip-fastbrain` reads `QIP_CONNECTOR_SOURCE` and `QIP_CONNECTOR_BASE_URL`
//!   to select a licensed live market source, and no manifest set either, so
//!   every deployed Fast Brain ran the synthetic exchange while the gap matrix
//!   recorded the capability as done. An optional variable nothing sets
//!   produces a healthy process running a fallback for ever, which is what the
//!   `READ_BUT_NOT_SET` allowlist below exists to make a decision rather than
//!   an accident.
//!
//! Neither is visible in a diff of either file alone, and neither produces an
//! error anywhere. That is what makes this a test rather than a review note.
//!
//! # Which deployment
//!
//! Two artefacts, and both are walked. `infrastructure/terraform/catalogue.tf`
//! is the Cloud Run catalogue: one entry per central workload, its `env` and
//! its `secret_mounts`, which is what a service actually receives (ADR 0024).
//! `modules/execution-node/templates/startup.sh.tftpl` writes the node's
//! `node.env`, which is what `qip-edge-node` receives on the one machine that
//! is not a container. A variable correct in one of them says nothing about
//! the other.
//!
//! # How the two sides are derived
//!
//! Both from the source, never from a list here. A list would be a third copy
//! of the same fact and would drift from both of the copies it was written to
//! reconcile.
//!
//! The deployment side is the `QIP_…` keys in an entry's `env`, plus the
//! `env_file_variable` of each mounted secret, plus the `KEY=value` lines of
//! `node.env`. The binary side is every `QIP_…` a binary could reach:
//! quote-delimited literals in its own crate, the `const NAME: &str = "QIP_…"`
//! declarations it references by identifier, and — because a composition root
//! may delegate the whole read — the literals in the module defining any
//! `Type::from_env` it calls.
//!
//! The bias is deliberate and worth naming: resolving a constant or a
//! `from_env` module can only *add* names to the read set, so the failure mode
//! of getting a rule slightly too broad is a variable this test tolerates,
//! never a deployment it wrongly rejects. Each rule therefore asserts it
//! contributed something, so a rule that silently stops resolving anything
//! fails here instead of quietly widening the test.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

// The workspace denies `panic_in_result_fn` because an assertion that aborts a
// `Result`-returning function is a bug in production code. These tests return
// `()` and assert; the lint does not apply, and neither does the reason for it.

use qip_acceptance::{files_with_extension, read, repository_root};
use std::collections::{BTreeMap, BTreeSet};

const CATALOGUE: &str = "infrastructure/terraform/catalogue.tf";
const NODE_STARTUP: &str =
    "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl";
const ROOT_VARIABLES: &str = "infrastructure/terraform/variables.tf";
/// The root module, for the one list that says which Secret Manager
/// containers exist. A mount names a secret; this is where it is created.
const ROOT_MAIN: &str = "infrastructure/terraform/main.tf";
/// The committed connector manifests. Each names the deployment variable its
/// credential is read from — never a credential — and that name is the only
/// place the pairing between a slot and a source is written down.
const CONNECTOR_MANIFESTS: &str =
    "backend/crates/services/qip-market-ingestion/src/connectors/manifests";
/// The Config Connector manifests ADR 0036 deploys the catalogue through:
/// one `RunService` per workload per environment under `envs/<env>/`. Each
/// is the catalogue entry rendered for that environment, and each is walked
/// here as a deployment of its own, because a variable the catalogue sets
/// and a manifest omits is set by nothing the reconciler applies.
const GITOPS_ENVS: &str = "infrastructure/gitops/envs";
const ENVIRONMENTS: [&str; 4] = ["dev", "test", "stage", "prod"];

// ---------------------------------------------------------------------------
// Allowlist
// ---------------------------------------------------------------------------

/// Variables a deployment sets that the binary does not read, with the reason.
///
/// One entry, and it is not a convenience. Every addition here is a control
/// that does nothing, so an entry has to argue that the workload is better off
/// with a variable it ignores than without it — and
/// `every_allowlisted_variable_is_still_set_and_still_unread` deletes the
/// entry's licence the moment either half stops being true.
const SET_BUT_NOT_READ: &[(&str, &str, &str)] = &[(
    "node.env",
    "QIP_EXECUTION_NODE_SHADOW",
    "A marker and not a control, and the startup script says so where it \
     writes it. What actually prevents a shadow-mode node from taking a venue \
     session is the absence of a venue egress rule and the absence of a \
     venue-credential binding, both decided in Terraform and visible in a \
     plan; `modules/execution-node` creates neither while `shadow_mode` is \
     true. The binary does not read this variable today. It stays set because \
     a machine's configuration should say out loud which mode its Terraform \
     put it in — an operator on the box reads node.env, not a plan — and \
     because the day the binary reads it, it reads it as a second layer behind \
     the firewall and never as the first. The entry ends when qip-edge-node \
     reads the value, which is work in crates/apps/, not here.",
)];

// ---------------------------------------------------------------------------
// The deployment
// ---------------------------------------------------------------------------

/// A configuration with its comments removed.
///
/// Load-bearing rather than tidiness: the catalogue argues with the reader at
/// length, and several of the comments name the exact variables being checked
/// — the header explains why it does *not* set `QIP_MESH_CELLS`. A check that
/// cannot tell a mention from a setting makes it impossible to document why a
/// variable is absent, which is the documentation most worth having.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The catalogue's workload entries, as `(name, body)`, comments stripped.
///
/// An entry opens at four spaces of indent with `name = {` and closes at a
/// line that is exactly `    }`. Brittle on purpose: a reformatted catalogue
/// makes this return nothing, and the assertion below is what turns that into
/// a loud failure rather than a check that quietly stops checking.
fn catalogue_workloads() -> Vec<(String, String)> {
    let text = without_comments(&read(CATALOGUE));
    let start = text
        .find("cloud_run_catalogue = {")
        .expect("catalogue.tf declares local.cloud_run_catalogue");
    let mut entries: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    for line in text[start..].lines().skip(1) {
        if line == "  }" {
            break;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 4 && line.trim_end().ends_with("= {") {
            let name = line.trim().trim_end_matches("= {").trim().to_string();
            current = Some((name, Vec::new()));
            continue;
        }
        if line == "    }" {
            if let Some((name, body)) = current.take() {
                entries.push((name, body.join("\n")));
            }
            continue;
        }
        if let Some((_, body)) = current.as_mut() {
            body.push(line);
        }
    }
    assert!(
        entries.len() >= 3,
        "only {} catalogue entries were found; the walk is not reaching them \
         and every check built on it would pass vacuously",
        entries.len()
    );
    entries
}

/// The value of a scalar field at the top level of a catalogue entry.
fn catalogue_field(body: &str, field: &str) -> String {
    body.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            let indent = line.len() - line.trim_start().len();
            (indent == 6 && key.trim() == field).then(|| value.trim().trim_matches('"').to_string())
        })
        .unwrap_or_else(|| panic!("the catalogue entry has no `{field}` field:\n{body}"))
}

/// The binaries whose catalogue entry carries the egress proxy.
///
/// A Cloud Run workload in this repository reaches the internet only through
/// the sidecar rendered from `infrastructure/egress/envoy.yaml`; the HTTP
/// client speaks plaintext HTTP/1.1 by design and needs the proxy in front of
/// it. So `egress_proxy = false` is not a tuning knob, it is the statement
/// that this workload has no outbound path to any vendor at all, and a
/// credential mounted on it is one it could never spend.
///
/// Both halves are asserted, because a rule that silently matched everything
/// or nothing would make its caller vacuous in opposite directions: at least
/// one workload must carry the proxy, and at least one must not.
fn binaries_with_an_egress_path() -> BTreeSet<String> {
    let mut with = BTreeSet::new();
    let mut without = 0usize;
    for (_, body) in catalogue_workloads() {
        let binary = catalogue_field(&body, "binary");
        if catalogue_field(&body, "egress_proxy") == "true" {
            with.insert(binary);
        } else {
            without += 1;
        }
    }
    assert!(
        !with.is_empty(),
        "no catalogue workload carries the egress proxy; the `egress_proxy` field is not being \
         read and every check built on it would skip everything"
    );
    assert!(
        without > 0,
        "every catalogue workload carries the egress proxy; the fast brain is supposed to be \
         the one that does not (ADR 0008), so either the catalogue changed or the field is not \
         being read"
    );
    with
}

/// The `QIP_` variables a catalogue entry sets: every `env` key, wherever it
/// sits in the entry — the fast brain's `env` is a `merge` of two maps — and
/// the `_FILE` variable of every mounted secret.
///
/// Exact names, collected into a set, because every comparison downstream is
/// membership rather than substring. `contains("QIP_MESH_PEER")` is true of a
/// deployment setting `QIP_MESH_PEER_TIMEOUT` and of a comment mentioning
/// either, and this file exists to catch a variable being one character
/// different from the one that is read.
fn variables_an_entry_sets(body: &str) -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    for line in body.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.starts_with("QIP_")
            && key
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        {
            set.insert(key.to_string());
        }
        if key == "env_file_variable" {
            set.insert(value.trim().trim_matches('"').to_string());
        }
    }
    set
}

/// The files a workload mounts only where a root variable names one, as
/// `workload => the QIP_…_PATH variables they carry`.
///
/// These live in `local.optional_config_files` rather than inside the entry's
/// own `config_files` block, and the position is load-bearing in both
/// directions. An entry's `config_files` block is a parity contract — every
/// `env_file_variable` in it is one every `RunService` must carry — so a
/// conditional file written there would demand a value from four manifests
/// rendered for environments that asked for none. Out here it is still the
/// catalogue setting the variable, which is why it is read back in as part of
/// what the catalogue entry sets: the file *is* mounted, on the environment
/// that names one, and pretending otherwise would let the API read a variable
/// no deployment could ever supply.
///
/// Every file here must sit inside a `var.x == null ? {} : {` arm. An
/// unconditional one would be a file every environment mounts and no manifest
/// carries, which is the drift this suite exists to catch, so it fails here
/// rather than in the manifest that omits it.
fn catalogue_optional_config_files() -> BTreeMap<String, BTreeSet<String>> {
    let text = without_comments(&read(CATALOGUE));
    let mut lines = text.lines();
    lines
        .find(|line| line.trim() == "optional_config_files = {")
        .expect(
            "catalogue.tf declares local.optional_config_files: the workload-keyed map of \
             committed files an environment mounts only where a root variable names one",
        );
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut workload: Option<String> = None;
    let mut conditional = false;
    for line in lines {
        let indent = line.len() - line.trim_start().len();
        if !line.trim().is_empty() && indent <= 2 {
            break;
        }
        if indent == 4
            && let Some((key, _)) = line.split_once('=')
        {
            workload = Some(key.trim().to_string());
            conditional = false;
        }
        if line.contains("== null ? {} : {") {
            conditional = true;
        }
        if line.trim() == "}," {
            conditional = false;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != "env_file_variable" {
            continue;
        }
        let variable = value.trim().trim_matches('"').to_string();
        assert!(
            conditional,
            "local.optional_config_files mounts {variable} outside a `var.x == null ? {{}} : {{` \
             arm, so every environment mounts it and no rendered manifest carries it"
        );
        let named = workload
            .clone()
            .unwrap_or_else(|| panic!("{variable} is declared under no workload key"));
        found.entry(named).or_default().insert(variable);
    }
    assert!(
        found.values().any(|names| !names.is_empty()),
        "local.optional_config_files names no file at all; either the block has been reshaped \
         and this walk reads nothing, or the two optional files have gone — and every check \
         built on it would now pass vacuously"
    );
    found
}

/// The variables the node's startup script writes into `node.env`.
///
/// The heredoc between `cat >"$CONF_DIR/node.env" <<EOF` and the next `EOF`,
/// one `KEY=value` per line. The values are Terraform template expressions
/// and are not interpreted; only the names matter here.
fn variables_the_node_sets() -> BTreeSet<String> {
    let startup = read(NODE_STARTUP);
    let block = startup
        .split("cat >\"$CONF_DIR/node.env\" <<EOF\n")
        .nth(1)
        .and_then(|rest| rest.split("\nEOF\n").next())
        .expect("the startup script writes node.env");
    let set: BTreeSet<String> = block
        .lines()
        .filter_map(|line| line.split_once('=').map(|(key, _)| key.trim().to_string()))
        .filter(|key| key.starts_with("QIP_"))
        .collect();
    assert!(
        set.len() >= 5,
        "only {set:?} were read out of node.env; the heredoc has moved and this \
         check is reading nothing"
    );
    set
}

/// The binary the node runs, from the unit's `ExecStart`.
fn node_binary() -> String {
    // The startup script writes two units: the egress proxy's, whose
    // ExecStart is the vendored Envoy, and the node's. Only the second runs
    // a binary this workspace builds, so the walk starts at its
    // Description line rather than at the first ExecStart in the file —
    // which is the proxy's, and would make every test here ask whether
    // `envoy` is a crate.
    let startup = read(NODE_STARTUP);
    let unit = startup
        .split("Description=qip execution node")
        .nth(1)
        .expect("the startup script writes a unit described as the execution node");
    unit.lines()
        .find_map(|line| line.trim().strip_prefix("ExecStart=/usr/local/bin/"))
        .map(|rest| rest.split_whitespace().next().unwrap_or(rest).to_string())
        .expect("the node's unit names the binary it runs")
}

/// Every deployed thing, as (where it is configured, the binary, the
/// variables it is given).
fn deployments() -> Vec<(String, String, BTreeSet<String>)> {
    let optional = catalogue_optional_config_files();
    let mut found: Vec<(String, String, BTreeSet<String>)> = catalogue_workloads()
        .into_iter()
        .map(|(name, body)| {
            let binary = catalogue_field(&body, "binary");
            assert!(
                repository_root()
                    .join(format!("backend/crates/apps/{binary}/src"))
                    .exists(),
                "the catalogue's {name} runs {binary}, which is not a crate under crates/apps"
            );
            // The entry's own lines, plus the optional files the catalogue
            // mounts on this workload where a root variable names one. Both
            // are the catalogue setting the variable; only the second is
            // absent from an environment that named no file.
            let mut sets = variables_an_entry_sets(&body);
            sets.extend(optional.get(&name).into_iter().flatten().cloned());
            sets.extend(variables_merged_from_catalogue_locals(&body));
            (format!("catalogue.tf:{name}"), binary, sets)
        })
        .collect();
    let node = node_binary();
    assert!(
        repository_root()
            .join(format!("backend/crates/apps/{node}/src"))
            .exists(),
        "the node's unit runs {node}, which is not a crate under crates/apps"
    );
    found.push(("node.env".to_string(), node, variables_the_node_sets()));
    found.extend(run_service_deployments());
    assert!(
        found.len() >= 4 + 3 * ENVIRONMENTS.len(),
        "only {} deployments were matched to a crate; the walk from a \
         deployment to the binary that builds it is finding nothing",
        found.len()
    );
    found
}

/// The `RunService` documents under one environment's directory, as
/// `(file, document text)`. Line-based, like every other walk here: a
/// document is the text between `---` separators, and it is a RunService
/// when it carries a column-zero `kind: RunService`.
fn run_service_documents(environment: &str) -> Vec<(String, String)> {
    let directory = format!("{GITOPS_ENVS}/{environment}");
    assert!(
        repository_root().join(&directory).is_dir(),
        "{directory} does not exist; ADR 0036 decision 4 puts one RunService per workload \
         there, and until it lands this walk has no manifest to read"
    );
    let mut documents = Vec::new();
    for extension in ["yaml", "yml"] {
        for path in files_with_extension(&directory, extension) {
            let content = std::fs::read_to_string(&path).expect("readable");
            let display = path
                .strip_prefix(repository_root())
                .unwrap_or(&path)
                .display()
                .to_string();
            for document in content.split("\n---") {
                if document
                    .lines()
                    .any(|line| line.trim_end() == "kind: RunService")
                {
                    documents.push((display.clone(), document.to_string()));
                }
            }
        }
    }
    documents
}

/// The `QIP_` variables a RunService sets: every `name: QIP_…` entry of a
/// container's `env` list. Exact identifiers, for the reason
/// `variables_an_entry_sets` gives.
fn variables_a_run_service_sets(document: &str) -> BTreeSet<String> {
    document
        .lines()
        .filter_map(|line| {
            let entry = line.trim_start();
            let entry = entry.strip_prefix("- ").unwrap_or(entry);
            let value = entry.strip_prefix("name:")?.trim().trim_matches('"');
            (value.starts_with("QIP_")
                && value
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
            .then(|| value.to_string())
        })
        .collect()
}

/// Every catalogue workload's RunService in every environment, as a
/// deployment: `(envs/<env>:<workload>, binary, variables)`.
fn run_service_deployments() -> Vec<(String, String, BTreeSet<String>)> {
    let catalogue = catalogue_workloads();
    let mut found = Vec::new();
    for environment in ENVIRONMENTS {
        let documents = run_service_documents(environment);
        for (name, body) in &catalogue {
            let binary = catalogue_field(body, "binary");
            let service = format!("qip-{environment}-{name}");
            let matching: Vec<&(String, String)> = documents
                .iter()
                .filter(|(_, document)| {
                    document
                        .lines()
                        .any(|line| line.trim_end() == format!("  name: {service}"))
                })
                .collect();
            assert_eq!(
                matching.len(),
                1,
                "{} RunService document(s) under {GITOPS_ENVS}/{environment} are named \
                 `{service}`; the catalogue's {name} is deployed by exactly one",
                matching.len()
            );
            let set = variables_a_run_service_sets(&matching[0].1);
            assert!(
                set.len() >= 3,
                "{} sets only {set:?} for {binary}; the env list is not being read",
                matching[0].0
            );
            found.push((format!("envs/{environment}:{name}"), binary, set));
        }
    }
    found
}

/// The variables a catalogue entry gives through a `local.<name>` it merges,
/// where that local is a map declared in catalogue.tf: each `QIP_…` key in
/// the local's body and each `env_file_variable = "QIP_…"` it names.
///
/// `desk_risk_tolerance_env` and, since decision 33.342, `api_ledger_env` and
/// `api_ledger_config_files` are such locals: switch-gated settings declared
/// once beside the catalogue rather than inline in each entry. A walk that
/// read only the entry's own lines saw qip-api read six variables nothing
/// set the moment dev turned `api_reads_ledger` on. Only locals declared in
/// catalogue.tf are followed, so the file a reader opens to see what a
/// workload is given remains the file this walk reads.
fn variables_merged_from_catalogue_locals(body: &str) -> BTreeSet<String> {
    let catalogue = without_comments(&read(CATALOGUE));
    let mut found = BTreeSet::new();
    for line in body.lines() {
        let Some(name) = line
            .trim()
            .strip_prefix("local.")
            .and_then(|rest| rest.strip_suffix(','))
            .filter(|name| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        else {
            continue;
        };
        let Some(start) = catalogue.find(&format!("\n  {name} = ")) else {
            continue;
        };
        let rest = &catalogue[start + 1..];
        let Some(open) = rest.find('{') else {
            continue;
        };
        let mut depth = 0usize;
        let mut end = rest.len();
        for (index, character) in rest[open..].char_indices() {
            match character {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + index;
                        break;
                    }
                }
                _ => {}
            }
        }
        for declared in rest[open..end].lines() {
            let Some((key, value)) = declared.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if key.starts_with("QIP_") {
                found.insert(key.to_string());
            } else if key == "env_file_variable" {
                let value = value.trim().trim_matches('"');
                if value.starts_with("QIP_") {
                    found.insert(value.to_string());
                }
            }
        }
    }
    found
}

/// The variables a catalogue entry sets only when a root variable is
/// non-null — the keys inside a `var.x == null ? {} : {` arm of its `env`
/// merge. A RunService is the entry rendered for one environment, and an
/// environment whose tfvars leave that variable null renders none of them;
/// that absence is the tfvars' reviewed decision, not a variable nothing
/// sets, and it is admitted for a RunService alone.
fn catalogue_conditional_variables() -> BTreeMap<String, BTreeSet<String>> {
    let optional = catalogue_optional_config_files();
    let mut by_workload = BTreeMap::new();
    for (name, body) in catalogue_workloads() {
        let mut names = BTreeSet::new();
        let mut inside = false;
        for line in body.lines() {
            if line.contains("== null ? {} : {") {
                inside = true;
                continue;
            }
            if inside && line.trim() == "}," {
                inside = false;
                continue;
            }
            if inside
                && let Some((key, _)) = line.split_once('=')
                && key.trim().starts_with("QIP_")
            {
                names.insert(key.trim().to_string());
            }
        }
        // And the optional configuration files, which are conditional in the
        // same way and for the same reason: the arm they sit in renders
        // nothing where the tfvars leave the root variable null.
        names.extend(optional.get(&name).into_iter().flatten().cloned());
        // And what a switch-gated local the entry merges gives: absent from
        // every RunService whose environment leaves the switch off.
        names.extend(variables_merged_from_catalogue_locals(&body));
        by_workload.insert(name, names);
    }
    by_workload
}

// ---------------------------------------------------------------------------
// The binaries
// ---------------------------------------------------------------------------

/// Whether `text` mentions `word` as a whole identifier.
fn mentions_identifier(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(index, _)| {
        let before = text[..index].chars().next_back();
        let after = text[index + word.len()..].chars().next();
        let boundary =
            |character: Option<char>| !character.is_some_and(|c| c.is_alphanumeric() || c == '_');
        boundary(before) && boundary(after)
    })
}

/// The quote-delimited `"QIP_…"` literals in a piece of source.
///
/// Delimited on both sides deliberately. `qip-edge-node` builds its list of
/// unmet production requirements out of strings that *begin* with a variable
/// name, and a rule that took everything after `"QIP_` would read that
/// sentence as a variable the binary reads.
fn variable_literals(text: &str) -> BTreeSet<String> {
    text.split("\"QIP_")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|name| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
        .map(|name| format!("QIP_{name}"))
        .collect()
}

/// The variables `qip_transport::tls::link_source` reads: the `pub const`
/// names `qip-tls`'s `lib.rs` and `cas.rs` declare, and only those — a doc
/// comment that mentions a variable is not a read.
///
/// `qip_transport::tls` is a re-export of the `qip-tls` crate since `b0141f2d`
/// cut the TLS policy out of the transport, so the declarations live there;
/// this scan read the transport's old `tls.rs` until 2026-10-11 and every
/// test that leans on it panicked on a missing file rather than a variable.
fn variables_read_through_link_source() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for file in [
        "backend/crates/libs/qip-tls/src/lib.rs",
        "backend/crates/libs/qip-tls/src/cas.rs",
    ] {
        for line in read(file).lines() {
            if line.starts_with("pub const ") && line.contains(": &str = \"QIP_") {
                names.extend(variable_literals(line));
            }
        }
    }
    assert!(
        names.contains("QIP_TLS_MODE") && names.contains("QIP_CAS_CA_POOL"),
        "the link's variables are no longer declared where this scan looks: {names:?}"
    );
    names
}

/// Every `.rs` file under one crate's `src`, as text.
fn sources_under(relative: &str) -> Vec<String> {
    files_with_extension(relative, "rs")
        .iter()
        .map(|path| std::fs::read_to_string(path).expect("a source file is readable"))
        .collect()
}

/// Every `const NAME: &str = "QIP_…";` in the workspace, by identifier.
fn variables_by_constant() -> BTreeMap<String, BTreeSet<String>> {
    let declarations = constants_declared_under("backend/crates");
    assert!(
        declarations.len() >= 10,
        "only {} environment-variable constants were found; the declaration \
         walk has stopped matching the form these are written in",
        declarations.len()
    );
    declarations
}

/// `text` with the contents of every string and char literal blanked.
///
/// For the delegation rule's identifier test, which asks whether a source
/// *uses* a constant. A word inside a message is not a use: round 2's
/// `qip-api/src/signing.rs` says "SHARED HMAC KEY" in a banner, `KEY` is the
/// fast brain's constant for `QIP_MARKET_DATA_KEY`, and the API was reported
/// as reading a vendor key it has never heard of.
fn without_string_literals(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                out.push('"');
                let mut escaped = false;
                for inner in chars.by_ref() {
                    if escaped {
                        escaped = false;
                    } else if inner == '\\' {
                        escaped = true;
                    } else if inner == '"' {
                        break;
                    }
                    out.push(if inner == '\n' { '\n' } else { ' ' });
                }
                out.push('"');
            }
            // `'"'` — the one char literal that would open a phantom string.
            '\'' if chars.peek() == Some(&'"') => {
                out.push('\'');
                chars.next();
                out.push(' ');
            }
            _ => out.push(c),
        }
    }
    out
}

/// The crate directory (`backend/crates/<group>/<crate>`) a path is in.
fn crate_directory_of(path: &str) -> Option<String> {
    let start = path.find("backend/crates/")?;
    let rest = &path[start..];
    let parts: Vec<&str> = rest.splitn(5, '/').collect();
    (parts.len() >= 4).then(|| parts[..4].join("/"))
}

/// [`constants_declared_under`] one crate directory, walked once per test
/// binary: the delegation rule asks it for every delegate of every
/// deployment, and this suite was already the slowest in the crate.
fn constants_declared_in_crate(directory: &str) -> BTreeMap<String, BTreeSet<String>> {
    type Cache = std::sync::Mutex<BTreeMap<String, BTreeMap<String, BTreeSet<String>>>>;
    static CACHE: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(BTreeMap::new()));
    if let Some(found) = cache
        .lock()
        .expect("the cache lock is not poisoned")
        .get(directory)
    {
        return found.clone();
    }
    let found = constants_declared_under(directory);
    cache
        .lock()
        .expect("the cache lock is not poisoned")
        .insert(directory.to_string(), found.clone());
    found
}

/// The `const NAME: &str = "QIP_…";` declarations under one directory.
fn constants_declared_under(directory: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut declarations: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in files_with_extension(directory, "rs") {
        if !path.to_string_lossy().contains("/src/") {
            continue;
        }
        let content = std::fs::read_to_string(&path).expect("a source file is readable");
        for line in content.lines() {
            let Some(rest) = line.split_once("const ").map(|(_, rest)| rest) else {
                continue;
            };
            let Some((identifier, tail)) = rest.split_once(':') else {
                continue;
            };
            if !tail.trim_start().starts_with("&str") {
                continue;
            }
            for variable in variable_literals(tail) {
                declarations
                    .entry(identifier.trim().to_string())
                    .or_default()
                    .insert(variable);
            }
        }
    }
    declarations
}

/// The types a binary constructs from the environment: the `X` in
/// `X::from_env(`.
fn types_read_from_the_environment(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (index, _) in text.match_indices("::from_env(") {
        let identifier: String = text[..index]
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        if identifier
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_uppercase())
        {
            found.insert(identifier);
        }
    }
    found
}

/// The credential variables the committed connector manifests name.
///
/// A connector's credential is named by its manifest — `auth.secret.variable`
/// and its companion's — and resolved through `qip_core::secret`, which reads
/// that variable or its `_FILE` variant out of the process environment when
/// the connector is opened. No composition root writes either name as a
/// literal: the root opens a source by id and the manifest supplies the rest,
/// which is the whole point of the manifest.
///
/// Read here so a mounted connector credential is not mistaken for a
/// deployment setting a variable nothing reads. The alternative was an
/// allowlist entry saying so, and it would have been false.
fn variables_named_by_connector_manifests() -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for path in files_with_extension(CONNECTOR_MANIFESTS, "json") {
        let content = std::fs::read_to_string(&path).expect("a connector manifest is readable");
        found.extend(variable_literals(&content));
    }
    assert!(
        !found.is_empty(),
        "no credential variable was read out of the connector manifests under \
         {CONNECTOR_MANIFESTS}; either the manifests have moved or none names a credential, and \
         a mounted connector secret would now read as a variable nothing consumes"
    );
    found
}

/// Every `QIP_` variable one binary can read, and by which rule.
struct VariablesRead {
    literal: BTreeSet<String>,
    by_constant: BTreeSet<String>,
    by_delegation: BTreeSet<String>,
    /// Named by a connector manifest this binary can open. Deliberately kept
    /// out of the narrow set the other direction uses: a binary that *can*
    /// open four connectors is not a binary every deployment must hand four
    /// credentials to, and the bias this file states — a rule may only add
    /// names to what a deployment is allowed to set — is what keeps that from
    /// becoming a demand.
    by_connector: BTreeSet<String>,
}

impl VariablesRead {
    fn all(&self) -> BTreeSet<String> {
        self.literal
            .union(&self.by_constant)
            .chain(self.by_delegation.iter())
            .chain(self.by_connector.iter())
            .cloned()
            .collect()
    }
}

fn variables_read_by(
    binary: &str,
    constants: &BTreeMap<String, BTreeSet<String>>,
) -> VariablesRead {
    let sources = sources_under(&format!("backend/crates/apps/{binary}/src"));
    assert!(
        !sources.is_empty(),
        "no source was found for {binary}; the walk from a deployment to the \
         crate that builds it is broken"
    );

    let mut literal = BTreeSet::new();
    let mut by_constant = BTreeSet::new();
    let mut by_delegation = BTreeSet::new();
    let mut by_connector = BTreeSet::new();
    let mut delegates = BTreeSet::new();

    for source in &sources {
        // A binary that opens a shipped connector reads whatever credential
        // that connector's manifest names, and names none of them itself.
        if mentions_identifier(source, "ConnectorFeed") {
            by_connector.extend(variables_named_by_connector_manifests());
        }
        // A binary that decides its link through `qip_transport::tls::
        // link_source` reads the link's variables through the lookup it hands
        // in, and names none of them itself: the mode, the hand-placed files
        // and, under `cas`, the CA Service settings (ADR 0112 §2). Without
        // this a deployment wiring `QIP_TLS_MODE=cas` would read as setting
        // variables nothing reads.
        if mentions_identifier(source, "link_source") {
            by_delegation.extend(variables_read_through_link_source());
        }
        // A binary that starts the shared desk shipper through
        // `qip_desk_ship::build` (or the fast brain's `ship::build`
        // re-export) reads the shipper's three fabric variables and the link's
        // through the lookup it hands in, and names none of them itself.
        if source.contains("ship::build(") {
            by_delegation.extend(
                ["QIP_FABRIC_URL", "QIP_FABRIC_TOKEN", "QIP_FABRIC_PARTITION"]
                    .into_iter()
                    .map(str::to_string),
            );
            by_delegation.extend(variables_read_through_link_source());
        }
        // A binary that starts the Cloud Monitoring push through
        // `qip_telemetry_drain::cloud_monitoring::start` reads the exporter's
        // variables through the lookup it hands in, and names none of them
        // itself (R12-OBS-9143). Without this rule four variables a deployed
        // binary reads were invisible here, so a deployment could set one
        // nobody had argued for and this suite would not notice.
        if source.contains("cloud_monitoring::start(") {
            by_delegation.extend(
                [
                    "QIP_METRICS_EXPORT_PROJECT",
                    "QIP_METRICS_EXPORT_ENDPOINT",
                    "QIP_METRICS_EXPORT_LOCATION",
                    "QIP_METRICS_EXPORT_INTERVAL_SECS",
                    "QIP_GOOGLE_TLS_ROOTS_PATH",
                ]
                .into_iter()
                .map(str::to_string),
            );
        }
        literal.extend(variable_literals(source));
        for (identifier, variables) in constants {
            if mentions_identifier(source, identifier) {
                by_constant.extend(variables.iter().cloned());
            }
        }
        delegates.extend(types_read_from_the_environment(source));
    }

    // A delegate defined in the binary's own crate wins: `MeshSettings` is
    // the name of two different types, and a workspace-wide search gave the
    // API the cell's variables.
    let workspace: Vec<(String, String)> = files_with_extension("backend/crates", "rs")
        .iter()
        .filter(|path| path.to_string_lossy().contains("/src/"))
        .map(|path| {
            (
                path.to_string_lossy().to_string(),
                std::fs::read_to_string(path).expect("a source file is readable"),
            )
        })
        .collect();
    let home = format!("backend/crates/apps/{binary}/src/");
    for delegate in &delegates {
        let marker = format!("impl {delegate} {{");
        let defining: Vec<&(String, String)> = workspace
            .iter()
            .filter(|(_, content)| content.contains(&marker))
            .collect();
        let own: Vec<&(String, String)> = defining
            .iter()
            .filter(|(path, _)| path.contains(&home))
            .copied()
            .collect();
        let chosen = if own.is_empty() { defining } else { own };
        for (path, content) in chosen {
            by_delegation.extend(variable_literals(content));
            // A constant is resolved the way rustc resolves it, as far as a
            // text scan can: a name the delegate's own crate declares means
            // that crate's declaration, not every same-named constant in the
            // workspace. Round 2's deep brain declared a second
            // `PLAN_VARIABLE` (`QIP_DEEPBRAIN_BREADTH_PLAN_PATH`), and the edge
            // node — whose `main.rs` uses its own `PLAN_VARIABLE`,
            // `QIP_STRATEGY_PLAN_PATH` — was reported as reading the deep
            // brain's breadth plan. A name declared nowhere in the crate
            // still resolves workspace-wide, so an imported constant is not
            // lost. And only a use in code counts, not a word in a message.
            let local = crate_directory_of(path)
                .map(|directory| constants_declared_in_crate(&directory))
                .unwrap_or_default();
            let code = without_string_literals(content);
            for (identifier, variables) in constants {
                if mentions_identifier(&code, identifier) {
                    let resolved = local.get(identifier).unwrap_or(variables);
                    by_delegation.extend(resolved.iter().cloned());
                }
            }
        }
    }

    VariablesRead {
        literal,
        by_constant,
        by_delegation,
        by_connector,
    }
}

/// The variables a binary refuses to start without.
fn variables_required_by(binary: &str) -> BTreeSet<String> {
    sources_under(&format!("backend/crates/apps/{binary}/src"))
        .iter()
        .flat_map(|source| {
            ["required(\"", "required_secret(\""]
                .iter()
                .flat_map(|call| {
                    source
                        .split(call)
                        .skip(1)
                        .filter_map(|rest| rest.split('"').next())
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .filter(|name| name.starts_with("QIP_"))
        .collect()
}

/// The variables a binary refuses to *start with*, read out of the refusal's
/// own message.
fn variables_refused_by(binary: &str) -> BTreeSet<String> {
    let sources = sources_under(&format!("backend/crates/apps/{binary}/src"));
    let mut refused = BTreeSet::new();
    for source in &sources {
        for name in variable_literals(source) {
            if sources
                .iter()
                .any(|text| text.contains(&format!("{name} is no longer read")))
            {
                refused.insert(name);
            }
        }
    }
    refused
}

/// Whether a deployment setting `set` satisfies a binary that reads `read`.
///
/// `qip_core::secret` accepts a `_FILE` variant of any credential variable, and
/// it is the one every deployment here uses for anything mounted from Secret
/// Manager: a signing key in the environment is a key in `/proc/<pid>/environ`,
/// in every child process and in every crash dump.
fn satisfies(read: &BTreeSet<String>, set: &str) -> bool {
    read.contains(set)
        || set
            .strip_suffix("_FILE")
            .is_some_and(|base| read.contains(base))
}

// ---------------------------------------------------------------------------
// Both directions of the seam
// ---------------------------------------------------------------------------

#[test]
fn every_variable_a_deployment_sets_is_one_the_binary_it_runs_actually_reads() {
    let constants = variables_by_constant();
    let mut checked = 0usize;
    let mut satisfied_by_the_file_variant = 0usize;
    let mut resolved_by_constant = 0usize;
    let mut resolved_by_delegation = 0usize;
    let mut resolved_by_connector_manifest = 0usize;

    for (place, binary, set) in deployments() {
        let read = variables_read_by(&binary, &constants);
        let literal = read.literal.clone();
        let all = read.all();
        assert!(
            all.len() >= 3,
            "{binary} appears to read only {all:?}; the source walk has stopped \
             finding variables and every deployment would now pass"
        );
        assert!(
            !set.is_empty(),
            "{place} sets no QIP_ variable for {binary}; the env is no longer \
             being parsed and this check would pass on anything"
        );

        for variable in &set {
            if SET_BUT_NOT_READ
                .iter()
                .any(|(file, name, _)| place.ends_with(file) && name == variable)
            {
                continue;
            }
            assert!(
                satisfies(&all, variable),
                "{place} sets {variable} for {binary} and that binary reads no \
                 such variable. A deployment that sets a variable nothing reads \
                 presents a control that does nothing: an operator who changes \
                 it sees a diff, a new revision and no effect whatsoever. It \
                 reads {all:?}."
            );
            if !all.contains(variable) {
                satisfied_by_the_file_variant += 1;
            }
            if !literal.contains(variable) && read.by_constant.contains(variable) {
                resolved_by_constant += 1;
            }
            if !literal.contains(variable)
                && !read.by_constant.contains(variable)
                && read.by_delegation.contains(variable)
            {
                resolved_by_delegation += 1;
            }
            // A mounted credential arrives as `<NAME>_FILE`, so the base name
            // is what the manifest rule has to have supplied.
            if let Some(base) = variable.strip_suffix("_FILE")
                && !literal.contains(base)
                && !read.by_constant.contains(base)
                && !read.by_delegation.contains(base)
                && read.by_connector.contains(base)
            {
                resolved_by_connector_manifest += 1;
            }
            checked += 1;
        }
    }

    // The premises. Each of these is a way this test could pass while
    // measuring nothing, and the last two are the resolution rules that keep
    // it from being an allowlist.
    assert!(
        checked >= 15,
        "only {checked} variables were checked across every deployment; the \
         catalogue or the source walk is finding almost nothing"
    );
    assert!(
        satisfied_by_the_file_variant >= 1,
        "no variable was satisfied by its `_FILE` variant, so the rule that \
         maps a mounted file back to the variable the binary reads is never \
         exercised and could have stopped working"
    );
    assert!(
        resolved_by_constant >= 1,
        "no variable was resolved through a `const NAME: &str = \"QIP_…\"` \
         declaration; `qip-fastbrain` reads QIP_STORAGE_TARGET through \
         `TARGET_VARIABLE` and nothing else would find it"
    );
    assert!(
        resolved_by_delegation >= 1,
        "no variable was resolved by following a `Type::from_env` call; \
         `qip-api` reads QIP_STORAGE_TARGET only through \
         `StorageSettings::from_env` and nothing else would find it"
    );
    assert!(
        resolved_by_connector_manifest >= 1,
        "no mounted credential was resolved through a connector manifest; the \
         API and the fast brain mount QIP_ALPACA_API_SECRET_KEY_FILE and its \
         companion, and the name they satisfy is written in \
         `connectors/manifests/alpaca-daily-bars.json` rather than in either \
         crate — if that rule stops resolving, the next mounted connector \
         credential reads as a variable nothing consumes"
    );
}

#[test]
fn every_variable_a_binary_refuses_to_start_without_is_set_by_the_deployment_that_runs_it() {
    // The other direction, and the one whose symptom is a crash loop rather
    // than a silent no-op: the cell manifest once set QIP_CELL_ID,
    // QIP_CELL_REGION and the envelope key but not QIP_VENUES, which
    // `qip-edge-node` also requires, so every pod exited 78 and was restarted
    // for ever.
    let mut checked = 0usize;
    for (place, binary, set) in deployments() {
        for variable in variables_required_by(&binary) {
            assert!(
                set.iter()
                    .any(|name| name == &variable || name == &format!("{variable}_FILE")),
                "{binary} refuses to start without {variable} and {place} does \
                 not set it. The process exits with a configuration error and \
                 is restarted for ever, which reads as a crash loop rather than \
                 as a missing value. It sets {set:?}."
            );
            checked += 1;
        }
    }
    assert!(
        checked >= 4,
        "only {checked} required variables were checked; the walk from a \
         deployment to the source of the binary it runs is finding nothing"
    );
}

#[test]
fn no_deployment_sets_a_variable_its_binary_refuses_to_start_with() {
    // Retiring a variable is a third way for the two sides to disagree, and it
    // is the one that looks most harmless in a diff: the cell manifest went on
    // setting QIP_MIRROR_PATH after `qip-edge-node` began refusing it, under a
    // comment saying the node now refuses it.
    let mut checked = 0usize;
    let mut binaries_with_a_retired_variable = 0usize;
    for (place, binary, set) in deployments() {
        let refused = variables_refused_by(&binary);
        if !refused.is_empty() {
            binaries_with_a_retired_variable += 1;
        }
        for variable in &refused {
            assert!(
                !set.contains(variable),
                "{place} sets {variable} and {binary} refuses to start when it \
                 is set, naming its replacement in the refusal."
            );
            checked += 1;
        }
    }
    assert!(
        binaries_with_a_retired_variable >= 1 && checked >= 1,
        "no retired variable was found in any deployed binary, so this test \
         proved nothing. `qip-edge-node` refuses QIP_MIRROR_PATH and the \
         refusal is matched by its message; if the message was reworded, this \
         walk needs rewording with it rather than deleting."
    );
}

#[test]
fn every_allowlisted_variable_is_still_set_and_still_unread() {
    // An allowlist that outlives its reason is worse than no allowlist: it
    // silently excuses whatever later takes the same name.
    let constants = variables_by_constant();
    let deployed = deployments();
    for (file, variable, reason) in SET_BUT_NOT_READ {
        assert!(
            reason.len() > 120,
            "the allowlist entry for {variable} in {file} does not argue its \
             case; an exception without a reason is an exception nobody can \
             review"
        );
        let mut found = false;
        for (place, binary, set) in &deployed {
            if !place.ends_with(file) {
                continue;
            }
            found = true;
            assert!(
                set.contains(*variable),
                "{file} no longer sets {variable}, so its allowlist entry \
                 excuses nothing and should be deleted"
            );
            let read = variables_read_by(binary, &constants).all();
            assert!(
                !satisfies(&read, variable),
                "{binary} now reads {variable}, so the allowlist entry in \
                 {file} is obsolete. Delete it: the general rule covers this \
                 variable now, and an obsolete exception is one that will \
                 excuse the next mistake with the same name."
            );
        }
        assert!(
            found,
            "the allowlist names {file}, which declares no deployment this \
             walk can see"
        );
    }
}

// ---------------------------------------------------------------------------
// The direction whose symptom is silence
// ---------------------------------------------------------------------------

/// A bound the platform keeps rather than a dial an environment turns.
const A_BOUND_NOT_A_DIAL: &str = "A bounded working set is a safety property, \
     not an environment preference: bounded retention and bounded buffers are \
     a standing decision in .claude/rules/10-product-direction.md. A dial on a \
     bound is raised on the night the bound fires, which is the night it is \
     working, and the result is an out-of-memory kill of the process holding \
     every cell's capital state rather than a refusal. Changing it should be a \
     code change carrying a test that says what the new bound survives.";

/// A path that needs a volume the workload does not have.
const NO_VOLUME_TO_ROOT_IT_IN: &str = "A storage root only means something on \
     a workload with somewhere to write. A Cloud Run instance has no volume \
     and keeps nothing across a restart, so a path here would be refused by \
     `StorageSettings::preflight` at boot — which is the correct refusal, and \
     a catalogue offering the value would be offering a way to stop the \
     service. Only the execution node sets it, because only the node has a \
     disk. The entry ends when a central workload gets a volume, which is a \
     decision of its own.";

/// The ambient journal's own path, which unset already places correctly.
const THE_AMBIENT_JOURNAL_FOLLOWS_THE_EVENT_LOG: &str = "Unset, the ambient \
     journal is exactly as durable as the platform's event log \
     (`JournalDestination::resolve`): beside it when the log is a file, in \
     memory when the log is, so an attention record never outlives or \
     undershoots the decisions it explains. A separate path only means \
     something on a workload with a volume to put it on, and a Cloud Run \
     instance has none — a value here would name a file that vanishes with \
     the instance while the log it annotates does not, which is the split \
     the default exists to prevent. The entry ends when the deep brain gets \
     a volume, which is a decision of its own.";

/// Discovery profiles, which only shape a pass no environment runs.
const PROFILES_FEED_A_DISCOVERY_PASS_NO_ENVIRONMENT_RUNS: &str = "The entity \
     profiles turn each discovery target into tagged queries for the \
     source-discovery pass (R12-DATA-2016), and that pass is off in every \
     environment: `deepbrain_discover_every` and `source_candidates_file` are \
     null in all four tfvars, and `variables.tf` calls turning either on alone \
     a knob with no effect. A mount offered here would be a third such knob — \
     profiles loaded, validated and never asked a question — reading in the \
     banner as a capability the node does not exercise. Wiring it is a \
     `config_files` arm from a `data/`-path root variable, made in the same \
     reviewed change that turns discovery on, with the cadence and the \
     candidate list it serves.";

/// The knowledge-pack store, which keeps what a connector poll produces.
const PACKS_COME_FROM_A_CONNECTOR_NO_ENVIRONMENT_POLLS: &str = "Knowledge \
     packs are derived from connector polls, and the deep brain opens the \
     pack store only inside its connector arm: with `deepbrain_connector` null \
     in every environment there is no poll to derive one from, so `store` \
     would be a durable store nothing writes, said in the banner as if it \
     kept something. Unset is `off`, which is the true state. Turning it on \
     is a retention decision about a bucket namespace that belongs in the \
     reviewed change that first gives an environment a connector.";

/// A bounded run, which is the opposite of what a service wants.
const A_BOUNDED_RUN_IS_A_CRASH_LOOP: &str = "These stop the process on their \
     own — a bounded run is how the binary is exercised by hand and in CI. \
     Cloud Run restarts what exits, so setting either from the catalogue turns \
     a long-running node into a restart loop that reads as a failing image, \
     and `run_is_bounded` says so in the banner where nobody would look for \
     the cause. The value belongs on the command that runs a bounded \
     experiment, never in the configuration of a workload meant to stay up.";

/// A per-investigation input, not an environment standing value.
const PER_INVESTIGATION_NOT_PER_ENVIRONMENT: &str = "A replay reads a recorded \
     file, so this names a path that has to exist in the instance: with no \
     volume mounted there is nothing to point it at, and the value would be a \
     configured path that resolves to nothing. Replay is also an \
     investigation, done deliberately against one recording, rather than a \
     standing property of an environment — a catalogue default would leave \
     every restart replaying the same file for ever.";

/// A recorded tape, which is a demonstration's input and not a feed.
const A_DEMONSTRATION_FIXTURE_NO_DEPLOYMENT_SHIPS: &str = "Optional, and \
     unset selects the synthetic feed, which is what every environment runs. \
     The tape is a recorded fixture — `data/datasets/loop-demonstration-tape.json` \
     — played on its own clock so a demonstration of the loop is reproducible \
     from one committed file; no deployment ships it, no image carries it, and \
     a Cloud Run instance has no volume to mount it from, so a value here would \
     be a configured path that resolves to nothing and the feed refuses it at \
     start-up. It also contradicts a replay: each root refuses both set at once \
     by name. A tape belongs on the command that runs a demonstration, never in \
     the configuration of a workload meant to sense a market.";

/// The API's own source selection, which no deployment makes yet.
///
/// The API's default is not the synthetic feed the brains fall back to: it
/// is no source at all, said in the banner, because the API is the process an
/// operator reads and generated prices there would be indistinguishable from
/// a sensed market.
const THE_API_SENSES_NOTHING_UNTIL_A_SOURCE_IS_CHOSEN: &str = "Optional, and \
     unset means the API senses nothing and says so in its banner — not a \
     synthetic exchange, because this is the process an operator reads and \
     generated prices here would be indistinguishable from a sensed market. \
     The tape is the same committed demonstration fixture the brains replay, \
     played on its own clock; no deployment ships it, no image carries it, \
     and a Cloud Run instance has no volume to mount it from, so a value here \
     would be a configured path that resolves to nothing and the feed refuses \
     it at start-up. The connector pair is the real path ADR 0034 decides, and \
     it is admitted by the data finder's licensing catalogue before any socket \
     opens; the catalogue sets it for the fast brain from \
     `var.market_data_connector` and for nothing else, and extending that arm \
     to the API is a catalogue change with its own plan evidence — the API's \
     egress sidecar has never been applied, and the one FX source this build \
     carries answers a 301 from the host its manifest names, so a value today \
     would start a process whose feed refuses to open at boot. Each root \
     refuses a tape and a connector set at once by name.";

/// A number the tests and the probes are written against.
const THE_PACE_THE_PROBES_ASSUME: &str = "The cadence, the budget and the \
     tolerance are one set of numbers: /ready returns 503 once cycles breach \
     the fast-path ceiling for longer than the breach tolerance, so an \
     environment that moved one of them from the catalogue would move the \
     line that makes readiness mean anything, without touching the tests that \
     pin it. The default is the reviewed number and changing it is a change \
     to the code that argues for it.";

/// The direct-vendor live feed, which cannot be half-configured.
const CREDENTIAL_BEARING_AND_UNLICENSED: &str = "The direct-vendor feed takes \
     six variables, one of which is a credential, and a credential reaches a \
     workload as a mounted file through secret_mounts — never as an \
     environment value. A catalogue offering the other five would therefore \
     offer only half a configuration, which `live_feed` refuses by name rather \
     than falling back, so the revision would not start. Wiring it is a \
     secret mount, an egress listener for the vendor's host, and a licensing \
     decision recorded before the source is used — not a catalogue key. The \
     connector path is the one that is selectable, because it needs no \
     credential.";

/// Order entry, which is the one thing a deployment must not aim.
const NOT_AN_ORDER_ENTRY_DIAL: &str = "This aims order entry, and the \
     deployment deliberately gives no way to aim it. Absent, `QIP_VENUE_ADAPTER` \
     selects the in-process matching engine — the simulated venue every \
     deployment of this binary has ever run — and the acknowledgement and \
     idempotency variables are the witnesses the REST adapter demands before \
     it will send anything anywhere. A value for any of the three would put \
     the distinction between a simulator and a venue into a file an \
     environment edits, which is exactly the boundary \
     .claude/rules/01-security-and-safety.md keeps structural. Bringing a node \
     up against a real venue is the runbook's deliberate, per-node act, and \
     shadow mode's firewall is what refuses it until then.";

/// The requote policy, which a deployment leaves unset on purpose.
const REPRICING_IS_A_PER_NODE_DECISION_NOT_A_DEFAULT: &str = "Absent, a resting \
     child order stays where the cell sent it until its time to live, and the \
     node's production requirements say so. `QIP_REPRICE` is `<tick>:<ticks>:<bps>` \
     — the instrument's price increment and two staleness thresholds — and the \
     right values are a property of the venue and the instruments a particular \
     node quotes, not of an environment: a one-cent tick written into every \
     node's template would be wrong for every book that is not priced in cents, \
     and the policy refuses a zero tick at start-up rather than at the first \
     pass. Shadow mode sends nothing, so a requote there is a cancel and a \
     replacement of an order no venue holds. Setting it is the runbook's \
     per-node act when a node is brought up against a book whose tick is known.";

/// A seed, whose default is derived and whose override is for reproduction.
const A_SEED_IS_DERIVED_NOT_DEPLOYED: &str = "The seed is derived from the \
     node's own identity so that two cells do not retry in lockstep, and the \
     variable exists to override that when a specific sequence has to be \
     reproduced in an investigation. Pinning it in the deployment would give \
     every instance of every environment the same jitter and the same \
     simulated rejections — a synchronised retry storm and a reproducible \
     sequence nobody asked to reproduce.";

/// The mesh, which this runtime cannot publish.
const THE_MESH_HAS_NO_PORT_ON_CLOUD_RUN: &str = "The in-tree mesh binds one \
     listener per cell on its own port — the address is the cell's identity on \
     that transport — and a Cloud Run service exposes exactly one port. So the \
     API cannot bind QIP_MESH_CELLS anywhere a node could reach, and a node \
     given a QIP_MESH_PEER would publish every delta into a port nothing \
     binds. Unset on both ends, the API builds no mesh and /api/v1/mesh \
     answers `available: false`, and the node starts detached, which ADR 0008 \
     makes a legitimate state — and there is no node today to attach. The \
     blueprint's control fabric is Pub/Sub (§46.1); wiring the centre-to-node \
     path on this runtime is that work, recorded in ADR 0024, not a port that \
     cannot be published. The entry ends when the fabric exists.";

/// The OpenObserve drain (ADR 0028), which nothing has vendored or applied
/// yet.
const NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET: &str = "The drain cannot \
     reach the collector ADR 0030 created, and the reason is a property of the \
     transport rather than a missing value. `qip_transport::Url::parse` \
     refuses every scheme but plaintext `http` by name -- this platform ships \
     no TLS stack, deliberately (ADR 0001) -- and ADR 0030 put OpenObserve on \
     the public internet, which is https. So a URL naming it is refused at \
     start-up with EX_CONFIG, and a URL naming anything else names something \
     that does not exist: the egress proxy's allowlist \
     (`infrastructure/egress/envoy.yaml`, seven hosts) does not carry the \
     service's own run.app address, and `qip-fastbrain` has no proxy at all \
     because `catalogue.tf` refuses it one at plan time (ADR 0008: nothing on \
     the hot path may consult a model, and port 9102 is that route). \
     Setting the variable on any of the three would therefore stop the \
     process or dial nothing, and the drain fails closed (principle 10) \
     rather than stopping, so a wrong target reads as quiet rather than as a \
     boot refusal -- which is exactly why it stays unset. What ends this \
     entry is a plaintext collector inside the VPC that the proxy's allowlist \
     names, or a TLS hop this process may use; both are infrastructure work \
     with their own evidence, not a value added here as a side effect.";

/// The hosted language model, built dark (ADR 0037).
const NO_ENVIRONMENT_NAMES_A_MODEL_UNTIL_ITS_TERMS_ARE_READ: &str = "ADR 0037 \
     accepts the Hugging Face adapter for the platform lane and applies none \
     of it: \"no environment sets it until the providers' terms are read and \
     the secret exists\". The deep brain reads the provider, the model and the \
     loopback listener, and resolves QIP_HF_TOKEN through `qip_core::secret` \
     with the `_FILE` indirection; with the provider unset the FallbackChain \
     holds the deterministic model alone, which is what every deployed \
     reasoning run narrates through today, and the banner says so. Setting the \
     three on the deep brain is a person's act in the order the ADR gives -- \
     read the terms of the providers the chosen model resolves to, create the \
     secret in Secret Manager and mount it as a file (ADR 0024), then set the \
     variables from root variables so an absent value still means templates \
     -- and the egress listener already exists, dark, so that the first of \
     those acts is reading terms rather than widening a proxy. The fast brain \
     and the API read none of the four, and \
     `only_the_deep_brain_reads_the_language_model_variables` refuses them \
     there.";

const NO_TERMS_HAVE_BEEN_READ_SO_THERE_IS_NOTHING_TO_ATTEST: &str = "The deep \
     brain reads a provider-terms attestation -- a file naming, per provider, \
     when that provider's terms were read and by whom -- and refuses to run a \
     hosted provider it holds no record for. No environment names a provider \
     at all, for the reason the four model variables above give, so the set of \
     providers needing an attestation is empty and a mounted file would be an \
     empty one. That is the narrow half of the argument. The load-bearing half \
     is that this file is evidence about a human act: ADR 0040 names the \
     reading of a vendor's terms as one of the things no agent's record can \
     move, and a deployment that mounted an attestation would be the \
     deployment asserting terms were read rather than the person who read \
     them. An operator sets this when they have read a provider's terms, in \
     the same order the model variables are set, and not before -- so leaving \
     it unset is not a capability withheld from an operator but the absence of \
     a claim nobody is yet entitled to make.";

/// The Cloud Monitoring push, which has no route, grant or policy yet.
const NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET: &str = "The \
     central binaries push their registry to Cloud Monitoring only when \
     QIP_METRICS_EXPORT_PROJECT names a project (R12-OBS-9143). No environment \
     has the three things a push needs: a route to monitoring.googleapis.com \
     (an egress-proxy listener, or direct egress with mounted Google roots), \
     roles/monitoring.metricWriter on the services' accounts, and alert \
     policies re-pointed at the pushed metric types. Setting the project \
     without them would start a thread that fails every interval and reads \
     as a configured exporter. Absent, the binaries say so at start and keep \
     their registries local, which is where they are today. The entries end \
     when an environment adds the route and the grant, from a root variable \
     so an absent value still means off.";

/// ADR 0120's operator presence, which waits on a person enrolling a key.
const NO_OPERATOR_KEY_IS_ENROLLED: &str = "qip-api verifies an operator's \
     WebAuthn assertion over a challenge it issued when all four of these are \
     set (R12-GOV-6125), and no environment enrols an operator: enrolment is a \
     file per person holding the public half of a key only that person's \
     authenticator holds, added by a reviewed change (ADR 0120 decision 1), \
     and nobody can write it for them. All four absent, qip-api says so at \
     start and every attested route refuses on the presence sentence, which \
     is the restrictive posture ADR 0065 already holds; a partial set stops \
     the process. The entry ends when a person's key is enrolled and the \
     catalogue sets the four from root variables and a mounted challenge key.";

const NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO: &str = "The fast brain ships \
     the desk's booked fills to a `qip-fabricd` partition when one is named, and \
     no environment runs a fabric broker a Cloud Run service can reach \
     (`event_fabric_broker` is null everywhere; there is no fabricd in the \
     catalogue and no token for one in Secret Manager). Absent, the process \
     starts and says `desk outcomes: NOT SHIPPED (QIP_FABRIC_URL unset)` in \
     its banner, `qip_desk_ship_configured` reads 0 and \
     `qip_desk_outcomes_pending` climbs to the feed's 10,000-record bound, past \
     which fills are counted `qip_desk_fills_unledgered_total{reason=\"capacity\"}`. \
     The entry ends when a fabric broker is deployed and its token is mounted \
     as a file.";

const THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED: &str = "The \
     fast brain reads the link's variables through `qip_transport::tls::link_source` \
     only when `QIP_FABRIC_URL` names a fabric, and none does \
     (NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO). Setting a link mode for a \
     link that is never built would read as a fabric link that does not exist. \
     The entries end together with that one: the catalogue then sets \
     `QIP_TLS_MODE=cas` and the CA Service settings the way the execution \
     node's template does.";

/// ADR 0110's signing and trust-bundle variables, before the keys exist.
const NO_KMS_KEY_OR_TRUST_BUNDLE_IS_APPLIED_YET: &str = "ADR 0110's order of \
     work puts the Cloud KMS keys, the publish workflow and the committed trust \
     bundle in Terraform after the code (step 3: plan shown, the owner \
     applies), and none is applied. Until then there is no key version to \
     name, no bundle to mount and no signed release pack to load, and each \
     binary's absent value is its stated interim posture rather than a \
     fallback: the API signs under the operator's shared key from Secret \
     Manager and says so in its banner, refused outside `local` from \
     `qip_transport::trust::SHARED_KEY_REMOVED_AFTER`; and with no release packs the \
     API names no distillate to any cell outside `local`, which is the \
     fail-closed reading of REFLEX-9011. `local` signing keys are refused \
     outside a local deployment by the binary itself. The entry ends when the \
     key ring's class keys and the bundle are applied and mounted.";

/// The deep brain's research-warehouse sink (R12-DATA-9054).
const NO_RESEARCH_WAREHOUSE_IS_NAMED_BY_ANY_DEPLOYMENT: &str = "The deep brain loads \
     graded theses into BigQuery by batch load from Cloud Storage (ADR 0240), and the \
     catalogue names its project, dataset, staging bucket, location, the proxy endpoint \
     and the metadata-server credential only where `local.deepbrain_warehouse` is \
     non-null, which needs both `enable_bigquery` and `enable_cloud_storage` and is no \
     environment today. The remaining credential spellings stay unset because the \
     catalogue chooses the metadata server, and `ManagedSettings::from_env` is asked \
     for the BigQuery target only, so the Cloud Storage bucket and the Memorystore pair \
     it also names are never read by this binary, though the source walk counts them \
     with the rest of the family.";

const NO_FABRIC_SRV_RESOLVER_IS_NAMED_BY_ANY_DEPLOYMENT: &str = "The edge node \
     bootstraps the fabric endpoint from the broker's SRV record only when a \
     resolver, a zone, a per-query timeout and an attempt count are all set \
     (R12-FABRIC-10016). No environment instantiates the event-fabric broker \
     module that publishes the record, and the timeout and attempt count are \
     figures nobody has given, so a deployment setting them would be choosing \
     them. Absent, the node uses QIP_FABRIC_URL, which is the last rung of the \
     ladder anyway. The entries end when a broker is deployed and the owner \
     names the resolver and the two figures.";

/// The Source Manifest Registry's Spanner database (R12-DATA-8014).
const NO_MANIFEST_REGISTRY_DATABASE_IS_NAMED_BY_ANY_DEPLOYMENT: &str = "Unset because \
     the registry needs a Spanner database and no environment has one: \
     `enable_spanner` is false everywhere (decision 33.121 accepts the design \
     only, with the flip waiting on a measured ledger load from a deployed \
     qip-ledgerd and the owner's ceiling), so there is no project, instance \
     or database to name. Unset, the deep brain keeps accepted manifests in \
     its bounded queue alone, as before; a half-named database stops the \
     process rather than reading as off. Set all three in the same change \
     that flips `enable_spanner`, and delete these entries with it.";

/// The deep brain's signed reflex release packs (R12-REASON-7203).
const NO_SIGNED_REFLEX_PACKAGE_IS_PUBLISHED_YET: &str = "The deep brain reads \
     signed reflex release packs from `QIP_DEEPBRAIN_REFLEX_PACKAGES_DIR` when it is \
     set, and ADR 0110's key ring and release-package publish workflow that would \
     write the first pack are not applied yet. Unset, the deep brain starts with no \
     published pack and refuses a held or malformed pack by name; there is no draft \
     directory to point at. The entry ends when the owner applies the signing keys and \
     the first reviewed pack is committed and published.";

const READ_BUT_NOT_SET: &[(&str, &str, &str)] = &[
    (
        "qip-deepbrain",
        "QIP_MANIFEST_SPANNER_INSTANCE",
        NO_MANIFEST_REGISTRY_DATABASE_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-deepbrain",
        "QIP_MANIFEST_SPANNER_DATABASE",
        NO_MANIFEST_REGISTRY_DATABASE_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-deepbrain",
        "QIP_MANIFEST_SPANNER_PROJECT",
        NO_MANIFEST_REGISTRY_DATABASE_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_REFLEX_PACKAGES_DIR",
        NO_SIGNED_REFLEX_PACKAGE_IS_PUBLISHED_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_TRUST_BUNDLE_PATH",
        NO_KMS_KEY_OR_TRUST_BUNDLE_IS_APPLIED_YET,
    ),
    (
        "qip-edge-node",
        "QIP_FABRIC_SRV_RESOLVER",
        NO_FABRIC_SRV_RESOLVER_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-edge-node",
        "QIP_FABRIC_SRV_ZONE",
        NO_FABRIC_SRV_RESOLVER_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-edge-node",
        "QIP_FABRIC_SRV_TIMEOUT_MS",
        NO_FABRIC_SRV_RESOLVER_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-edge-node",
        "QIP_FABRIC_SRV_ATTEMPTS",
        NO_FABRIC_SRV_RESOLVER_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-api",
        "QIP_OPERATOR_KEYS_DIR",
        NO_OPERATOR_KEY_IS_ENROLLED,
    ),
    (
        "qip-api",
        "QIP_OPERATOR_CHALLENGE_KEY",
        NO_OPERATOR_KEY_IS_ENROLLED,
    ),
    ("qip-api", "QIP_WEBAUTHN_RP_ID", NO_OPERATOR_KEY_IS_ENROLLED),
    (
        "qip-api",
        "QIP_WEBAUTHN_ORIGIN",
        NO_OPERATOR_KEY_IS_ENROLLED,
    ),
    (
        "qip-api",
        "QIP_METRICS_EXPORT_PROJECT",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-api",
        "QIP_METRICS_EXPORT_ENDPOINT",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-api",
        "QIP_METRICS_EXPORT_LOCATION",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-api",
        "QIP_METRICS_EXPORT_INTERVAL_SECS",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-fastbrain",
        "QIP_METRICS_EXPORT_PROJECT",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-fastbrain",
        "QIP_METRICS_EXPORT_ENDPOINT",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-fastbrain",
        "QIP_METRICS_EXPORT_LOCATION",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-fastbrain",
        "QIP_METRICS_EXPORT_INTERVAL_SECS",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_METRICS_EXPORT_PROJECT",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_METRICS_EXPORT_ENDPOINT",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_METRICS_EXPORT_LOCATION",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_METRICS_EXPORT_INTERVAL_SECS",
        NO_CLOUD_MONITORING_ROUTE_GRANT_OR_POLICY_EXISTS_YET,
    ),
    // QIP_ARTEFACT_SIGNER, QIP_TRUST_BUNDLE_PATH, QIP_KMS_KEY_VERSIONS_PATH
    // and QIP_GOOGLE_TLS_ROOTS_PATH on qip-api, and QIP_TRUST_BUNDLE_PATH on
    // qip-edge-node, were argued here until the KMS keys and the committed
    // bundle became Terraform (infrastructure/terraform/artefact-signing.tf).
    // The catalogue now sets the API's four from `artefact_trust_bundle_file`
    // (a `== null ? {} : {` arm, so each RunService omits them until its
    // environment commits a bundle) and node.env sets the node's bundle path
    // unconditionally, so the general rule covers all five.
    (
        "qip-api",
        "QIP_LOCAL_SIGNING_KEYS_PATH",
        NO_KMS_KEY_OR_TRUST_BUNDLE_IS_APPLIED_YET,
    ),
    (
        "qip-api",
        "QIP_MODEL_PACKS_PATH",
        NO_KMS_KEY_OR_TRUST_BUNDLE_IS_APPLIED_YET,
    ),
    (
        "qip-edge-node",
        "QIP_REPLAY_CONTROL_ARCHIVE",
        THE_REPLAY_ARCHIVE_IS_NAMED_BY_THE_OPERATOR_WHO_REPLAYS,
    ),
    // qip-api's and the deep brain's desks ship their fills through the same
    // shared shipper (`qip_desk_ship::build`) on their own chains, reading the
    // same fabric and link variables for the same reasons as the fast brain's
    // below.
    (
        "qip-api",
        "QIP_FABRIC_URL",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-api",
        "QIP_FABRIC_TOKEN",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-api",
        "QIP_FABRIC_PARTITION",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-api",
        "QIP_TLS_CERTIFICATE_CHAIN_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-api",
        "QIP_TLS_PRIVATE_KEY_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_FABRIC_URL",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-deepbrain",
        "QIP_FABRIC_TOKEN",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-deepbrain",
        "QIP_FABRIC_PARTITION",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-deepbrain",
        "QIP_TLS_MODE",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_TLS_CERTIFICATE_CHAIN_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_TLS_PRIVATE_KEY_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_TLS_TRUST_ROOTS_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_CAS_CA_POOL",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_CAS_CERTIFICATE_TEMPLATE",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_CAS_LIFETIME_SECS",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_GOOGLE_TLS_ROOTS_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_CLOUD_STORAGE_BUCKET",
        NO_RESEARCH_WAREHOUSE_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-deepbrain",
        "QIP_GCP_ACCESS_TOKEN",
        NO_RESEARCH_WAREHOUSE_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-deepbrain",
        "QIP_GCP_TOKEN_FILE",
        NO_RESEARCH_WAREHOUSE_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-deepbrain",
        "QIP_MEMORYSTORE_ADDRESS",
        NO_RESEARCH_WAREHOUSE_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    (
        "qip-deepbrain",
        "QIP_MEMORYSTORE_AUTH",
        NO_RESEARCH_WAREHOUSE_IS_NAMED_BY_ANY_DEPLOYMENT,
    ),
    // The fast brain's desk shipper (qip-desk-ship, re-exported as `ship`) carries the
    // desk's booked fills to qip-ledgerd over the fabric, with the edge node's
    // variables and the same link variables `link_source` reads for it.
    (
        "qip-fastbrain",
        "QIP_FABRIC_URL",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-fastbrain",
        "QIP_FABRIC_TOKEN",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-fastbrain",
        "QIP_FABRIC_PARTITION",
        NO_FABRIC_IS_DEPLOYED_FOR_THE_DESK_TO_SHIP_TO,
    ),
    (
        "qip-fastbrain",
        "QIP_TLS_MODE",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-fastbrain",
        "QIP_TLS_CERTIFICATE_CHAIN_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-fastbrain",
        "QIP_TLS_PRIVATE_KEY_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-fastbrain",
        "QIP_TLS_TRUST_ROOTS_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-fastbrain",
        "QIP_GOOGLE_TLS_ROOTS_PATH",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-fastbrain",
        "QIP_CAS_CA_POOL",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-fastbrain",
        "QIP_CAS_CERTIFICATE_TEMPLATE",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-fastbrain",
        "QIP_CAS_LIFETIME_SECS",
        THE_DESKS_FABRIC_LINK_IS_BUILT_ONLY_WHEN_A_FABRIC_IS_NAMED,
    ),
    (
        "qip-deepbrain",
        "QIP_MODEL_PROVIDER_ATTESTATION_PATH",
        NO_TERMS_HAVE_BEEN_READ_SO_THERE_IS_NOTHING_TO_ATTEST,
    ),
    // QIP_WALLET_STATEMENT_PATH was argued here — "no environment can mount
    // one honestly today" — and the argument was about the environments, not
    // about the deployment's ability to offer the value. The catalogue now
    // mounts a statement from `var.wallet_statement_file` where an
    // environment names one, every tfvars leaves it null with the reason
    // written beside it, and
    // `the_wallet_statement_is_mountable_from_a_root_variable_and_no_environment_names_one`
    // holds both halves. An entry here would now excuse a capability an
    // operator does have.
    (
        "qip-deepbrain",
        "QIP_LANGUAGE_MODEL_PROVIDER",
        NO_ENVIRONMENT_NAMES_A_MODEL_UNTIL_ITS_TERMS_ARE_READ,
    ),
    (
        "qip-deepbrain",
        "QIP_LANGUAGE_MODEL",
        NO_ENVIRONMENT_NAMES_A_MODEL_UNTIL_ITS_TERMS_ARE_READ,
    ),
    (
        "qip-deepbrain",
        "QIP_LANGUAGE_MODEL_BASE_URL",
        NO_ENVIRONMENT_NAMES_A_MODEL_UNTIL_ITS_TERMS_ARE_READ,
    ),
    (
        "qip-deepbrain",
        "QIP_HF_TOKEN",
        NO_ENVIRONMENT_NAMES_A_MODEL_UNTIL_ITS_TERMS_ARE_READ,
    ),
    (
        "qip-api",
        "QIP_MESH_CELLS",
        THE_MESH_HAS_NO_PORT_ON_CLOUD_RUN,
    ),
    (
        "qip-api",
        "QIP_ARBITRAGE_POLICY_PATH",
        THE_MESH_HAS_NO_PORT_ON_CLOUD_RUN,
    ),
    // The region membership (ADR 0039) is read only when the mesh is served,
    // and the mesh has no port here; setting it on a deployment with no
    // QIP_MESH_CELLS would file cells under regions for a centre that
    // ships no payload to any of them.
    (
        "qip-api",
        "QIP_MESH_REGIONS",
        THE_MESH_HAS_NO_PORT_ON_CLOUD_RUN,
    ),
    (
        "qip-api",
        "QIP_OPENOBSERVE_URL",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-fastbrain",
        "QIP_OPENOBSERVE_URL",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-fastbrain",
        "QIP_OPENOBSERVE_ORG",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-fastbrain",
        "QIP_OPENOBSERVE_INTERVAL_SECS",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-fastbrain",
        "QIP_OPENOBSERVE_AUTHORIZATION",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_OPENOBSERVE_URL",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_OPENOBSERVE_ORG",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_OPENOBSERVE_INTERVAL_SECS",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-deepbrain",
        "QIP_OPENOBSERVE_AUTHORIZATION",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-api",
        "QIP_OPENOBSERVE_ORG",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-api",
        "QIP_OPENOBSERVE_INTERVAL_SECS",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    (
        "qip-api",
        "QIP_OPENOBSERVE_AUTHORIZATION",
        NO_COLLECTOR_IS_VENDORED_OR_APPLIED_YET,
    ),
    ("qip-api", "QIP_MESH_INBOX_CAPACITY", A_BOUND_NOT_A_DIAL),
    ("qip-api", "QIP_MESH_SPOOL_CAPACITY", A_BOUND_NOT_A_DIAL),
    ("qip-api", "QIP_STORAGE_ROOT", NO_VOLUME_TO_ROOT_IT_IN),
    ("qip-deepbrain", "QIP_STORAGE_ROOT", NO_VOLUME_TO_ROOT_IT_IN),
    ("qip-fastbrain", "QIP_STORAGE_ROOT", NO_VOLUME_TO_ROOT_IT_IN),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_AMBIENT_JOURNAL",
        THE_AMBIENT_JOURNAL_FOLLOWS_THE_EVENT_LOG,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_DISCOVERY_PROFILES_PATH",
        PROFILES_FEED_A_DISCOVERY_PASS_NO_ENVIRONMENT_RUNS,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_KNOWLEDGE_PACKS",
        PACKS_COME_FROM_A_CONNECTOR_NO_ENVIRONMENT_POLLS,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_MAX_CYCLES",
        A_BOUNDED_RUN_IS_A_CRASH_LOOP,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_MAX_RUNTIME_SECS",
        A_BOUNDED_RUN_IS_A_CRASH_LOOP,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_MAX_CYCLES",
        A_BOUNDED_RUN_IS_A_CRASH_LOOP,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_MAX_RUNTIME_SECS",
        A_BOUNDED_RUN_IS_A_CRASH_LOOP,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_REPLAY_PATH",
        PER_INVESTIGATION_NOT_PER_ENVIRONMENT,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_REPLAY_PATH",
        PER_INVESTIGATION_NOT_PER_ENVIRONMENT,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_TAPE_PATH",
        A_DEMONSTRATION_FIXTURE_NO_DEPLOYMENT_SHIPS,
    ),
    (
        "qip-api",
        "QIP_API_TAPE_PATH",
        THE_API_SENSES_NOTHING_UNTIL_A_SOURCE_IS_CHOSEN,
    ),
    (
        "qip-api",
        "QIP_CONNECTOR_SOURCE",
        THE_API_SENSES_NOTHING_UNTIL_A_SOURCE_IS_CHOSEN,
    ),
    (
        "qip-api",
        "QIP_CONNECTOR_BASE_URL",
        THE_API_SENSES_NOTHING_UNTIL_A_SOURCE_IS_CHOSEN,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TAPE_PATH",
        A_DEMONSTRATION_FIXTURE_NO_DEPLOYMENT_SHIPS,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_ARCHIVE_EVERY",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_ATTENTION_BUDGET_PER_HOUR",
        "The attention router's hourly budget of raised signals (256 by default, \
         ResearchConfig::attention_budget_per_hour). The default is the size the \
         held queue was measured against; a deployment that sets it is choosing \
         how many signals an hour the desk can absorb, and no deployment has yet \
         measured that, so it stays at the default rather than a number nobody \
         derived. Zero is refused at start-up.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_FORECAST_SENTINEL",
        "The forecast sentinel's switch (ADR 0432, R12-AMBIENT-3066), `on` by \
         default and `on` or `off` only; anything else is refused at start-up. \
         No manifest sets it because the default is the deployed posture: the \
         variable exists so an operator can prove that turning the sentinel off \
         removes its forecast-miss signals, not so a deployment ships it off.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_CURIOSITY_SENTINEL",
        "The curiosity sentinel's switch (R12-AMBIENT-3073), `on` by default \
         and `on` or `off` only; anything else is refused at start-up. No \
         manifest sets it because the default is the deployed posture: the \
         variable exists so an operator can prove that turning the sentinel \
         off removes its unknown signals and the research they start, not so \
         a deployment ships it off.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_OPPORTUNITY_SENTINEL",
        "The opportunity sentinels' switch (ADR 0434, R12-AMBIENT-3069), `on` \
         by default and `on` or `off` only; anything else is refused at \
         start-up. No manifest sets it because the default is the deployed \
         posture: the variable exists so an operator can prove that turning \
         the sentinels off removes their signals, not so a deployment ships \
         them off.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_AMBIENT_MODELS",
        "The always-on ambient models' switch (ADR 0478, R12-AMBIENT-1180): \
         the scheduled forecast, path simulation and weak-signal scan. `on` by \
         default and `on` or `off` only; anything else is refused at start-up. \
         No manifest sets it because the default is the deployed posture: the \
         variable exists so an operator can prove that turning the models off \
         removes their scheduled signals, not so a deployment ships them off.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_EVOLUTION_CANDIDATES",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_EVOLUTION_EVERY",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_FAILURE_TOLERANCE",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_SHUTDOWN_BUDGET_SECS",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_ARCHIVE_EVERY",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_BREACH_TOLERANCE",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_CYCLE_BUDGET_MS",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_CYCLE_INTERVAL_MS",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_SHUTDOWN_BUDGET_MS",
        THE_PACE_THE_PROBES_ASSUME,
    ),
    (
        "qip-fastbrain",
        "QIP_FASTBRAIN_SEED",
        A_SEED_IS_DERIVED_NOT_DEPLOYED,
    ),
    (
        "qip-edge-node",
        "QIP_GATEWAY_SEED",
        A_SEED_IS_DERIVED_NOT_DEPLOYED,
    ),
    (
        "qip-edge-node",
        "QIP_MESH_SEED",
        A_SEED_IS_DERIVED_NOT_DEPLOYED,
    ),
    (
        "qip-edge-node",
        "QIP_MESH_PEER",
        THE_MESH_HAS_NO_PORT_ON_CLOUD_RUN,
    ),
    (
        "qip-edge-node",
        "QIP_VENUE_ADAPTER",
        NOT_AN_ORDER_ENTRY_DIAL,
    ),
    (
        "qip-edge-node",
        "QIP_VENUE_IDEMPOTENCY",
        NOT_AN_ORDER_ENTRY_DIAL,
    ),
    (
        "qip-edge-node",
        "QIP_VENUE_ORDER_ENTRY_ACKNOWLEDGED",
        NOT_AN_ORDER_ENTRY_DIAL,
    ),
    (
        "qip-edge-node",
        "QIP_REPRICE",
        REPRICING_IS_A_PER_NODE_DECISION_NOT_A_DEFAULT,
    ),
    (
        "qip-edge-node",
        "QIP_VENUE_SETTLEMENT",
        A_SETTLEMENT_CYCLE_MOVES_WITH_THE_LEDGERS_SETTING,
    ),
    (
        "qip-fastbrain",
        "QIP_MARKET_DATA_BASE_URL",
        CREDENTIAL_BEARING_AND_UNLICENSED,
    ),
    (
        "qip-fastbrain",
        "QIP_MARKET_DATA_KEY",
        CREDENTIAL_BEARING_AND_UNLICENSED,
    ),
    (
        "qip-fastbrain",
        "QIP_MARKET_DATA_KEY_HEADER",
        CREDENTIAL_BEARING_AND_UNLICENSED,
    ),
    (
        "qip-fastbrain",
        "QIP_MARKET_DATA_PATH",
        CREDENTIAL_BEARING_AND_UNLICENSED,
    ),
    (
        "qip-fastbrain",
        "QIP_MARKET_DATA_SYMBOLS",
        CREDENTIAL_BEARING_AND_UNLICENSED,
    ),
    (
        "qip-fastbrain",
        "QIP_MARKET_DATA_VENUE",
        CREDENTIAL_BEARING_AND_UNLICENSED,
    ),
    (
        "qip-edge-node",
        "QIP_MARKET_DATA_VENUE",
        CREDENTIAL_BEARING_AND_UNLICENSED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_CYCLE_INTERVAL_SECS",
        "The Deep Brain's own override of an interval the catalogue already \
         sets from the root's `cycle_interval_seconds`, which this binary \
         reads as QIP_CYCLE_INTERVAL_SECONDS. Setting both would be two claims \
         about one fact in one process, and the louder one would win silently \
         — the per-binary override exists for a bounded experiment that wants \
         a different pace without editing the value every workload shares.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_EVENT_LOG",
        "Absent, `event_log_destination` derives the log's place from the \
         storage the instance actually has: beside a durable store when there \
         is one, in memory when there is not, and the banner says which. A \
         path set here would be used whatever the storage target is, so on \
         this volumeless instance it would name a file on a read-only \
         filesystem and be a configured destination for the hash-chained \
         record that does not exist. It becomes settable the day the workload \
         has a volume, which is the same day QIP_STORAGE_ROOT does.",
    ),
    // CICD-096's signature and its key. Until 2026-10-07 the key was left
    // failing this test on purpose: unset, the check fell back to a key
    // written in qip-api's source. It now refuses a signature with no key,
    // and reads the key through `qip_core::secret`
    // (`qip_api::config_signature`).
    (
        "qip-api",
        "QIP_CONFIG_SIGNATURE",
        "Unset, `verify_config_signature` returns before it reads anything \
         else. The process starts exactly as it did before CICD-096: the \
         check is not configured, and that is not a weaker posture than any \
         deployment has had. Set, it is verified over every QIP_ variable \
         except itself and its key, and a mismatch stops the process. It \
         becomes a deployment's value when an operator signs the \
         deployment's configuration, which nobody has done yet.",
    ),
    (
        "qip-api",
        "QIP_CONFIG_SIGNATURE_KEY",
        "Read only when QIP_CONFIG_SIGNATURE is set, so unset beside an unset \
         signature is the unconfigured check above. Set beside a signature \
         with no key, `qip_api::config_signature::check` refuses to start. It \
         does not fall back to a default, so an unset key can never make a \
         forgeable signature pass. It is read through `qip_core::secret`, so \
         when a deployment does sign its configuration the key arrives as \
         QIP_CONFIG_SIGNATURE_KEY_FILE from Secret Manager, never as an \
         environment value.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_ELIGIBLE_JURISDICTIONS",
        "Unset, the discovery desk's eligible set is its one-jurisdiction \
         default. A set value replaces that default, and a value that parses \
         to nothing is refused at start-up rather than read as everywhere, so \
         leaving it unset never admits more than setting it would. Since \
         2026-10-11 the set is consulted: the run loop hands it to the \
         research loop (`qip_deepbrain::research`), whose desk refuses at \
         `ResearchQueue::admit` any research filed under a jurisdiction \
         outside it. Unset, that is the default's one jurisdiction, which is \
         also the research loop's default jurisdiction, so an unset pair \
         admits research and never admits more than a set pair would. \
         Setting it is a desk's jurisdiction decision a deployment has not \
         made.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_RESEARCH_EVERY",
        "Unset, the research loop sweeps every cycle. It reads `&Platform` \
         and never `&mut`, so it cannot place, size or cancel anything, and \
         its outputs are advisory records; a deployment that set it would \
         choose only how often the curriculum is refreshed. Zero disables \
         it, which is a decision for an operator shedding load, not a \
         default.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_AMBIENT_JOURNAL",
        "Unset, the ambient journal is as durable as the platform's own \
         event log: beside it when that log is a file, in memory when it \
         is. A deployment that set it would only move the file; a blank \
         value or a journal whose chain does not verify stops the process \
         (`qip-deepbrain/src/ambient_journal.rs`), so no value set here \
         can make the mesh's attention unrecorded.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_RESEARCH_JURISDICTION",
        "Unset, research is filed under the same one jurisdiction the \
         discovery desk's eligible set defaults to. Admission checks it \
         against that set and refuses rather than assumes, so no value set \
         here can admit research the eligible set does not allow.",
    ),
    // QIP_DEEPBRAIN_BREADTH_PLAN_PATH left this list with ADR 0245's dev
    // mount: catalogue.tf's `optional_config_files.deepbrain` sets it behind
    // `var.deepbrain_breadth_plan_file`, so the general rule covers it — set
    // where a tfvars names a plan, left to the tfvars everywhere else.
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_RESEARCH_COMPUTE",
        "Unset, a sweep may start ten compute units of research. The units \
         are the desk's declared cost model, not money and not a cloud \
         quota: a started item is a record that it may run, and nothing in \
         this binary spends against it yet. A value is refused if it is not \
         a non-negative number.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_RESEARCH_ACQUISITION_BP",
        "Unset, a sweep may launch 20000 bp of information acquisitions — \
         two at a decision's full value — in the Curiosity Engine's rank \
         order. An acquisition is a record that a re-sweep or a class's \
         declared acquisition is owed, not a fetch and not money; a smaller \
         value only launches fewer, and a non-integer is refused at start-up.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_RESEARCH_QPU",
        "Unset, the compute market grants no QPU unit, so quantum research \
         is off until a deployment budgets it. Every QPU grant also charges \
         its classical baseline to the CPU budget (ADR 0006), so setting it \
         can never buy a quantum result with nothing to compare it to. \
         Leaving it unset is the fail-closed posture; a negative value is \
         refused.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_RESEARCH_AGENT_BUDGETS",
        "Unset, no research agent holds a budget of its own and the market \
         bounds every agent by the per-resource budgets, as it did before the \
         variable existed. A value names reputation cells \
         (domain/horizon/regime) whose regime is the platform's runtime \
         classification, so a deployment value written before an operator \
         has watched which cells the market actually bids in would bound \
         cells that never appear and miss the ones that do. A malformed \
         entry or a cell named twice is refused at start-up.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_LAKE_RETENTION",
        "Unset, no connector arm captures into the tick lake. A value is a \
         reading of a vendor's retention terms per licensing class, and \
         nobody has read the shipped connectors' terms for retention yet; \
         a default here would be rights nobody evaluated. No deployment \
         polls a connector from this binary today in any case.",
    ),
    // R12-DATA-1041, 1037, 2022/2025/1105 and 2016: four switches over the
    // connector arms and the discovery desk, each off when unset.
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_KNOWLEDGE_PACKS",
        THE_CONNECTOR_DESKS_HAVE_NOTHING_TO_ACT_ON,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_REFETCH_EVERY",
        THE_CONNECTOR_DESKS_HAVE_NOTHING_TO_ACT_ON,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_SOURCE_ALPHA_EVERY",
        THE_CONNECTOR_DESKS_HAVE_NOTHING_TO_ACT_ON,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_DISCOVERY_PROFILES_PATH",
        "Unset, a discovery target generates no query and the pass reports \
         it unprofiled. A profile only directs a pass over a candidate \
         catalogue, and no environment mounts one \
         (`QIP_DEEPBRAIN_SOURCE_CANDIDATES_PATH` is null everywhere); a \
         profile file mounted first would be an operator's statement about \
         entities nothing will look for. Malformed, it stops the process.",
    ),
    // Round 2's tick learning desk (R12-TICK; `qip-deepbrain/src/tick_desk.rs`).
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_EVERY",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_ENTITLEMENTS",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_ENTITLEMENT_REGIONS",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_MAP_REGIONS",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_LOOKBACK_DAYS",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_LATENCY_MS",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_FEE_BPS",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_IMPACT_BPS",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_MEASURE_CODEC",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    // ADR 0438: the bound each capturing cell's clock holds against the
    // reference. No figure for it has been stated, so no deployment sets
    // one; unset, the tick desk computes no cross-region order and says so
    // in `cross_region_withheld`, rather than ordering on an assumed bound.
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_TICK_CELL_CLOCK_BOUND_NS",
        THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED,
    ),
    // Round 2's node-local settings, each read by `qip-edge-node` and set by
    // no `node.env`. No execution node is deployed (`execution_nodes = {}`
    // in every environment), so each is argued on what its absence does.
    (
        "qip-edge-node",
        "QIP_CELL_RISK_LIMITS",
        "Unset, the cell's Risk Gate runs the shipped limit set \
         (`qip-edge-node/src/risk.rs`), which is the restrictive default and \
         not an absence. A value is a per-desk document that may move a bound \
         and may not remove a shipped limit; nobody has written one, and an \
         environment-wide default would be a limit nobody calibrated.",
    ),
    // ADR 0110: the node verifies against the trust bundle the attested
    // image carries, and the template no longer fetches the shared key.
    // ADR 0112 §2: a deployed node's certificate is issued by CA Service
    // (`QIP_TLS_MODE=cas`, which the template sets) over a key generated in
    // memory; the hand-placed files are the workstation's path.
    (
        "qip-edge-node",
        "QIP_TLS_CERTIFICATE_CHAIN_PATH",
        HAND_PLACED_CERTIFICATES_ARE_A_WORKSTATION_PATH,
    ),
    (
        "qip-edge-node",
        "QIP_TLS_PRIVATE_KEY_PATH",
        HAND_PLACED_CERTIFICATES_ARE_A_WORKSTATION_PATH,
    ),
    (
        "qip-edge-node",
        "QIP_CAPITAL_ENVELOPE_KEY",
        "The shared HMAC key the node read before ADR 0110. Unset, the node \
         verifies policy, halts and grants against QIP_TRUST_BUNDLE_PATH, \
         which the template sets; set, a node's disk would again hold a key \
         that mints what it verifies, the risk ADR 0110 exists to remove. The \
         binary keeps reading it only until SHARED_KEY_REMOVED_AFTER \
         (`qip-transport/src/trust.rs`), after which it is refused.",
    ),
    (
        "qip-edge-node",
        "QIP_SPOOL_WRITER_CPU",
        "Unset, the spool writer is left to the scheduler and its placement \
         is read from the kernel and announced at start \
         (`event_fabric/placement.rs`). A value names one core of one machine \
         shape and stops the process if the kernel will not honour it, so it \
         belongs to a node whose shape and isolated cores someone has \
         measured — and no node is deployed.",
    ),
    (
        "qip-edge-node",
        "QIP_TICK_LAKE_CODEC",
        "Unset is `identity`. ADR 0113 §3 keeps zstd off the sealing path \
         until a measurement on a deployed node says the saving is worth the \
         CPU beside the decision thread; the deep brain's tick desk measures \
         it without writing a byte. Setting it everywhere would be the \
         decision the ADR deferred.",
    ),
    (
        "qip-edge-node",
        "QIP_TICK_RETENTION",
        "Unset, the lake keeps the simulator's own canonical depth and \
         nothing else (`event_fabric/drain.rs`): the simulated dataset is \
         generated in-process and breaches no venue's terms. A value names \
         what a licensed dataset's terms allow to be kept, which is a reading \
         of a contract nobody has made; a default here would be rights nobody \
         evaluated.",
    ),
    (
        "qip-deepbrain",
        "QIP_DEEPBRAIN_AGENCY_OUTBOX",
        "Unset, the agency's drafting outbox is written beside the event log \
         the deployment already sets (`<log>.outbox.jsonl`), on the same \
         volume and under the same retention, and is held in memory only \
         when the log itself is (`ambient_agency::destination`). The variable \
         is an override for a second location, and a default for it would put \
         a record of what the platform drafted somewhere its event log is \
         not. A blank value is refused rather than read as unset.",
    ),
];

/// Round 2's tick learning desk, all nine of its variables.
const THE_CONNECTOR_DESKS_HAVE_NOTHING_TO_ACT_ON: &str = "Unset, the desk is \
    off: no knowledge pack is kept, no referenced extent is re-fetched, no \
    source is scored. Each acts only on the deep brain's catalogued connector \
    arms, and no deployment polls a connector from this binary today, so a \
    value set here would select a desk with nothing to read. A value that is \
    not `store`/`off` or a cycle count stops the process.";

const THE_TICK_DESK_IS_OFF_UNTIL_ENTITLED: &str = "`QIP_DEEPBRAIN_TICK_EVERY` \
     unset or 0 leaves the desk off, and every other variable of the desk is \
     read only once it is on. Turning it on requires \
     `QIP_DEEPBRAIN_TICK_ENTITLEMENTS` — which licensed datasets the desk may \
     replay — and an entitlement with no regions leaves its card unissued \
     and its map unshipped. Those are licensing decisions per dataset, and \
     nobody has made one for a deployment: a default here would let the \
     desk read data under terms nobody granted it.";

/// The workload certificate as files rather than issued.
const HAND_PLACED_CERTIFICATES_ARE_A_WORKSTATION_PATH: &str = "Unset because \
     the node runs `QIP_TLS_MODE=cas`: its certificate is issued by CA \
     Service over a key generated in memory and renewed in place (ADR 0112 \
     §2), and `qip_transport::tls::link_source` refuses these files beside \
     `cas`. Set, a private key would sit on the node's disk for as long as the \
     file lived, which is what short-lived workload certificates exist to \
     avoid.";

/// The simulated venue's settlement calendar (ADR 0530).
const A_SETTLEMENT_CYCLE_MOVES_WITH_THE_LEDGERS_SETTING: &str = "Unset because \
     unset is `instant`, which is what the in-process venue was before it had a \
     settlement clock and what every deployed node's venue is. A cycle set here \
     alone would have the node report `Settled` records for fills the ledger \
     booked at the fill, and the first one parks the cell (ADR 0440 decision \
     5); it is set together with `qip-ledgerd`'s \
     `QIP_LEDGER_SETTLEMENT_CYCLE_VENUES` naming the same venue, by a change \
     that states both, and a catalogue default for one of the two would be \
     the drift ADR 0530 names.";

/// The node replay's control archive (ADR 0100 §8, SLICE-39).
const THE_REPLAY_ARCHIVE_IS_NAMED_BY_THE_OPERATOR_WHO_REPLAYS: &str = "Unset because \
     only the `qip-edge-node replay <spool-dir>` subcommand reads it, and a \
     deployment runs the node, never a replay: the variable names the \
     directory holding the fabric's indexed archive of the control stream for \
     the session an operator is replaying, which is that operator's to point \
     at. Set on the running service it would name a directory the node never \
     reads; unset under `replay`, a pass that consumed a control frame is \
     reported as diverged at that frame rather than replayed without it.";

/// The node-to-node coordination mesh.
#[test]
fn every_variable_a_deployed_binary_reads_is_set_by_the_deployment_or_argued_to_be_unset() {
    // The direction nothing checked, and the one whose symptom is silence.
    //
    // A variable a binary refuses to start without is caught by the check
    // above it. An *optional* variable no deployment sets produces a healthy
    // process running its fallback for ever — a Fast Brain producing
    // investment decisions from generated prices in every environment, with
    // the connector it was told to use reachable from nowhere.
    let constants = variables_by_constant();
    let deployed = deployments();

    let conditional = catalogue_conditional_variables();
    let mut set_by_the_deployment = 0usize;
    let mut argued_unset = 0usize;
    let mut left_to_the_tfvars = 0usize;
    let mut unexplained: BTreeSet<String> = BTreeSet::new();
    for (place, binary, set) in &deployed {
        // A RunService is the catalogue entry rendered for one environment;
        // the variables the entry sets only when a root variable is non-null
        // are absent where that environment's tfvars leave it null.
        let rendered_from = place
            .strip_prefix("envs/")
            .and_then(|rest| rest.split_once(':'))
            .map(|(_, workload)| workload.to_string());
        // The narrow read set: literals in the binary's own crate and the
        // literals of a type it constructs with `::from_env`. The constant
        // rule is deliberately excluded here — it is biased towards
        // over-reading, which is safe in the other direction and unsafe in
        // this one, where it would demand that a deployment set a variable
        // the binary never reads.
        let found = variables_read_by(binary, &constants);
        let read: BTreeSet<String> = found.literal.union(&found.by_delegation).cloned().collect();
        assert!(
            read.len() >= 3,
            "{binary} appears to read only {read:?}; the source walk has \
             stopped finding variables and this check would demand nothing"
        );
        let refused = variables_refused_by(binary);

        let mut unaccounted: BTreeSet<String> = BTreeSet::new();
        for variable in &read {
            if refused.contains(variable) {
                continue;
            }
            if set.contains(variable) || set.contains(&format!("{variable}_FILE")) {
                set_by_the_deployment += 1;
                continue;
            }
            if READ_BUT_NOT_SET
                .iter()
                .any(|(crate_name, name, _)| crate_name == binary && name == variable)
            {
                argued_unset += 1;
                continue;
            }
            if rendered_from
                .as_ref()
                .and_then(|workload| conditional.get(workload))
                .is_some_and(|names| names.contains(variable))
            {
                left_to_the_tfvars += 1;
                continue;
            }
            unaccounted.insert(variable.clone());
        }
        if !unaccounted.is_empty() {
            unexplained.insert(format!(
                "{place} runs {binary}, which reads {unaccounted:?}"
            ));
        }
    }

    assert!(
        unexplained.is_empty(),
        "{unexplained:?}. Each of those is a variable the binary reads, the \
         deployment that runs it does not set, and no entry in READ_BUT_NOT_SET \
         argues should be unset. An optional variable no deployment sets is a \
         capability no environment can select: the binary takes its fallback, \
         the revision is healthy, and nothing anywhere says the feature is off. \
         Either the catalogue should set it — from a root variable, so an \
         absent value still means the fallback — or say in the allowlist why \
         an operator is better off unable to."
    );
    assert!(
        set_by_the_deployment >= 10,
        "only {set_by_the_deployment} variable(s) matched a value a deployment \
         sets; the correspondence is no longer being measured"
    );
    assert!(
        argued_unset >= 1,
        "no variable was excused by READ_BUT_NOT_SET, so the allowlist arm is \
         never exercised and could have stopped matching"
    );
    // The connector pair is conditional in the catalogue and no environment
    // sets `market_data_connector` today, so every fast-brain RunService
    // omits it and the arm has to have fired; if every environment comes to
    // set the connector, this premise is the line to revisit.
    assert!(
        left_to_the_tfvars >= 1,
        "no variable was left to the tfvars' decision through a conditional \
         catalogue arm, so that rule is never exercised and could have \
         stopped matching"
    );
}

/// The variables that select a hosted language model (ADR 0037, decision 4).
const LANGUAGE_MODEL_VARIABLES: [&str; 4] = [
    "QIP_LANGUAGE_MODEL_PROVIDER",
    "QIP_LANGUAGE_MODEL",
    "QIP_LANGUAGE_MODEL_BASE_URL",
    "QIP_HF_TOKEN",
];

#[test]
fn only_the_deep_brain_reads_the_language_model_variables() {
    // ADR 0008 keeps every model off the fast path and ADR 0032 gives the
    // fast brain no proxy to reach one through; the API serves what the
    // brains recorded. The failure this prevents is the quiet one: a
    // convenience refactor moving the provider read into a shared settings
    // type, after which the fast brain would construct an adapter it can
    // reach nothing with — or, if a proxy ever appeared beside it, could.
    // Refused here by name, on the source walk the rest of this file trusts.
    let constants = variables_by_constant();

    // Premise: the deep brain reads all four, or the walk has stopped seeing
    // them and the refusals below would hold vacuously.
    let deep = variables_read_by("qip-deepbrain", &constants).all();
    for variable in LANGUAGE_MODEL_VARIABLES {
        assert!(
            deep.contains(variable),
            "qip-deepbrain no longer reads {variable}; either ADR 0037's platform lane was \
             removed, or the walk stopped resolving it and this test guards nothing"
        );
    }

    for binary in ["qip-fastbrain", "qip-api"] {
        let read = variables_read_by(binary, &constants).all();
        for variable in LANGUAGE_MODEL_VARIABLES {
            assert!(
                !read.contains(variable),
                "{binary} reads {variable}. Only the deep brain may construct a hosted \
                 language model (ADR 0037): nothing on the fast path consults a model (ADR \
                 0008) and the fast brain has no egress proxy by design (ADR 0032); the API \
                 serves what the brains recorded."
            );
        }
    }
}

#[test]
fn every_read_but_not_set_entry_is_still_read_and_still_unset() {
    let constants = variables_by_constant();
    let deployed = deployments();
    // Reading a binary's sources once per binary, and not once per entry,
    // which took this test over three minutes.
    let mut read_by: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (binary, variable, reason) in READ_BUT_NOT_SET {
        assert!(
            reason.len() > 120,
            "the allowlist entry for {variable} in {binary} does not argue its \
             case; an exception without a reason is one nobody can review"
        );
        let mut found = false;
        for (place, deployed_binary, set) in &deployed {
            if deployed_binary != binary {
                continue;
            }
            found = true;
            let read = read_by
                .entry(deployed_binary)
                .or_insert_with(|| variables_read_by(deployed_binary, &constants).all());
            assert!(
                read.contains(*variable),
                "{binary} no longer reads {variable}, so its allowlist entry \
                 excuses nothing and should be deleted"
            );
            assert!(
                !set.contains(*variable) && !set.contains(&format!("{variable}_FILE")),
                "{place} now sets {variable}, so the entry for it is obsolete. \
                 Delete it: the general rule covers this variable now, and an \
                 obsolete exception will excuse the next mistake with the same \
                 name."
            );
        }
        assert!(
            found,
            "the allowlist names {binary}, which no deployment this walk can \
             see runs"
        );
    }
}

#[test]
fn the_catalogue_lets_an_operator_select_the_live_market_connector_without_editing_it() {
    // The specific gap, asserted by name as well as by the general rule above.
    // The general check would catch a deletion of the merge; this one says
    // what the merge is for, and asserts the properties the general check has
    // no opinion about: the values come from one root variable rather than a
    // literal, both or neither, and the address is refused unless it is the
    // proxy on loopback.
    let workloads = catalogue_workloads();
    let (_, fastbrain) = workloads
        .iter()
        .find(|(name, _)| name == "fastbrain")
        .expect("the catalogue deploys the fast brain");
    for (variable, field) in [
        ("QIP_CONNECTOR_SOURCE", "source"),
        ("QIP_CONNECTOR_BASE_URL", "base_url"),
    ] {
        let sets_from_root = fastbrain.lines().any(|line| {
            let Some((key, value)) = line.split_once('=') else {
                return false;
            };
            key.trim() == variable && value.trim() == format!("var.market_data_connector.{field}")
        });
        assert!(
            sets_from_root,
            "the fast brain's entry does not set {variable} from the root's \
             market_data_connector.{field}, so no environment can select a \
             live market source"
        );
    }
    assert!(
        fastbrain.contains("var.market_data_connector == null ? {} : {"),
        "the connector pair is not gated on the root variable being set, so \
         the synthetic default is no longer deployable"
    );

    let variables = read(ROOT_VARIABLES);
    let block = variables
        .split("variable \"market_data_connector\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("the root declares market_data_connector");
    assert!(
        block.contains("default = null"),
        "market_data_connector has a default, so a deployment starts fetching \
         a vendor because the catalogue was applied"
    );
    assert!(
        block.contains("source   = string") && block.contains("base_url = string"),
        "market_data_connector no longer requires both keys, so half a \
         configuration can reach a service that refuses it at start-up"
    );
    assert!(
        block.contains("startswith(var.market_data_connector.base_url, \"http://127.0.0.1:\")"),
        "the connector's base URL may point somewhere other than the egress \
         proxy on loopback; `qip_transport::http` refuses https by name and an \
         address off the instance is a route that does not exist"
    );
}

/// One root variable's declaration, from `variables.tf`.
fn root_variable_block(name: &str) -> String {
    let variables = read(ROOT_VARIABLES);
    variables
        .split(&format!("variable \"{name}\" {{"))
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .unwrap_or_else(|| panic!("the root declares no variable named {name}"))
        .to_string()
}

/// What an environment's tfvars assigns to a root variable, comments removed
/// so a commented example is read as the absence it is.
fn tfvars_assignment(environment: &str, key: &str) -> Option<String> {
    let text = without_comments(&read(&format!(
        "infrastructure/environments/{environment}/terraform.tfvars"
    )));
    text.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(key)?;
        let rest = rest.trim_start().strip_prefix('=')?;
        Some(rest.trim().to_string())
    })
}

/// The Secret Manager containers the root creates, from `secret_names`.
fn secrets_the_root_creates() -> BTreeSet<String> {
    let root = without_comments(&read(ROOT_MAIN));
    let block = root
        .split("secret_names = [")
        .nth(1)
        .and_then(|rest| rest.split(']').next())
        .expect("main.tf passes secret_names to modules/secrets");
    let names: BTreeSet<String> = block
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect();
    assert!(
        names.len() >= 8,
        "only {names:?} were read out of secret_names; the list has been reshaped and every \
         check that a mounted secret exists would now pass vacuously"
    );
    names
}

/// The Secret Manager container a deployment variable's value is written to,
/// by the rule `qip_api::registration_views::secret_manager_name` applies:
/// the variable in lower case with `_` as `-`. Restated here rather than
/// imported, because a test that computed the name with the same function the
/// route uses would agree with the route about a name Terraform never
/// creates — which is the disagreement this pins.
fn secret_manager_name(variable: &str) -> String {
    variable.to_ascii_lowercase().replace('_', "-")
}

#[test]
fn the_api_is_given_the_committed_registrations_where_a_root_variable_names_a_file() {
    // The gap this closes, and it is the silent kind. `qip-api` assembles its
    // registration registry from `PlatformConfig::venue_registrations`; with
    // no root reading a file, that vector was empty in every deployment, so
    // every source needing an account was refused for ever and the only way
    // to change it was a runtime approval that no restart survives. A
    // deployment could not commit a registration at all, and nothing said so.
    let constants = variables_by_constant();

    // Premise: the API reads the variable in its own source. Without this the
    // assertions below are about a mount nothing consumes.
    let read_by_api = variables_read_by("qip-api", &constants);
    assert!(
        read_by_api.literal.contains("QIP_VENUE_REGISTRATIONS_PATH"),
        "qip-api no longer reads QIP_VENUE_REGISTRATIONS_PATH in its own crate; either the read \
         was removed or it moved somewhere this walk cannot see, and the catalogue below would \
         be mounting a file for nobody"
    );

    // The catalogue mounts it on the API, and only where a root variable
    // names a file: `catalogue_optional_config_files` refuses an entry that
    // is not inside a `== null ? {} : {` arm.
    let optional = catalogue_optional_config_files();
    let on_the_api = optional
        .get("api")
        .expect("local.optional_config_files declares the api workload");
    assert!(
        on_the_api.contains("QIP_VENUE_REGISTRATIONS_PATH"),
        "the catalogue mounts no venue registrations file on the API; it mounts {on_the_api:?}"
    );
    for (workload, names) in &optional {
        assert!(
            workload == "api" || !names.contains("QIP_VENUE_REGISTRATIONS_PATH"),
            "{workload} is also given the registrations file; only the API assembles the \
             registry, and a second reader is a second answer to who registered"
        );
    }

    // The bytes are the reviewed commit's, read with file() from a repository
    // path — the same rule the universe is held to. A path fetched at apply
    // would be a set of registrations no reviewer saw, each of which names a
    // person as having read a venue's terms.
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        catalogue.contains(
            "content           = file(\"${path.module}/../../${var.venue_registrations_file}\")"
        ),
        "the registrations file is not read with file() from the repository path the root \
         variable names; a plan cannot then prove the records a revision carries are the ones \
         that were reviewed"
    );

    // The root variable: null by default, so an environment that names
    // nothing mounts nothing, and refused unless it points inside the data
    // domain of this repository.
    let block = root_variable_block("venue_registrations_file");
    assert!(
        block.contains("default = null"),
        "venue_registrations_file has a non-null default, so an environment would mount \
         registrations it never asked for"
    );
    assert!(
        block.contains("^data/[A-Za-z0-9._/-]+\\\\.json$"),
        "venue_registrations_file no longer refuses a path outside data/; a plan could then \
         read bytes from anywhere on the machine that runs it"
    );

    // And no environment names one today, so no rendered manifest carries the
    // variable — which is what makes the API's refusal of every
    // account-bearing source the honest state rather than a broken mount.
    for environment in ENVIRONMENTS {
        assert_eq!(
            tfvars_assignment(environment, "venue_registrations_file"),
            None,
            "{environment} names a venue registrations file; if a person has committed one, the \
             RunService manifests under {GITOPS_ENVS}/{environment} must carry \
             QIP_VENUE_REGISTRATIONS_PATH and this premise is the line to revisit"
        );
    }
    let mut manifests = 0usize;
    for (place, _, set) in deployments() {
        if !place.starts_with("envs/") || !place.ends_with(":api") {
            continue;
        }
        manifests += 1;
        assert!(
            !set.contains("QIP_VENUE_REGISTRATIONS_PATH"),
            "{place} sets QIP_VENUE_REGISTRATIONS_PATH while its tfvars name no file, so the \
             API would start on a path with nothing mounted at it and refuse to boot"
        );
    }
    assert_eq!(
        manifests,
        ENVIRONMENTS.len(),
        "only {manifests} api manifests were seen; the walk is not reaching them"
    );
}

#[test]
fn the_wallet_statement_is_mountable_from_a_root_variable_and_no_environment_names_one() {
    // This variable spent its life in READ_BUT_NOT_SET, on the argument that
    // no environment could mount a statement honestly. That was true of the
    // environments and false as a statement about the deployment: an operator
    // whose custodian had reported had no way to give the file to the process
    // at all, and the allowlist entry read as though the platform had decided
    // they never should. The catalogue now offers it and every environment
    // declines it, which is a different fact and a reviewable one.
    let constants = variables_by_constant();
    let read_by_api = variables_read_by("qip-api", &constants);
    assert!(
        read_by_api
            .by_delegation
            .contains("QIP_WALLET_STATEMENT_PATH"),
        "qip-api no longer reads QIP_WALLET_STATEMENT_PATH through `StatementFeed::from_env`; \
         the mount below would then feed nothing"
    );

    let on_the_api = catalogue_optional_config_files();
    let on_the_api = on_the_api
        .get("api")
        .expect("local.optional_config_files declares the api workload");
    assert!(
        on_the_api.contains("QIP_WALLET_STATEMENT_PATH"),
        "the catalogue mounts no wallet statement on the API; it mounts {on_the_api:?}"
    );

    let block = root_variable_block("wallet_statement_file");
    assert!(
        block.contains("default = null"),
        "wallet_statement_file has a non-null default; a statement is a dated document and a \
         default one would be stale by definition"
    );

    // No environment names one, and each says why in its own file rather than
    // leaving the next reader to wonder — the argument that used to live in
    // the allowlist entry this test replaces.
    for environment in ENVIRONMENTS {
        assert_eq!(
            tfvars_assignment(environment, "wallet_statement_file"),
            None,
            "{environment} names a wallet statement; the kernel holds one fresh for a day, so a \
             committed file is a same-day act and this premise is the line to revisit"
        );
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            tfvars.contains("wallet_statement_file"),
            "{environment} does not mention wallet_statement_file at all. Unset is a decision \
             here — this environment trades on the simulated venue, which issues no statement — \
             and a decision nobody wrote down is one the next reader will make again from \
             scratch"
        );
    }

    // The allowlist no longer excuses it: an entry saying the variable cannot
    // be set would now be false, and an obsolete exception excuses the next
    // mistake with the same name.
    assert!(
        !READ_BUT_NOT_SET
            .iter()
            .any(|(binary, variable, _)| *binary == "qip-api"
                && *variable == "QIP_WALLET_STATEMENT_PATH"),
        "QIP_WALLET_STATEMENT_PATH is argued unset in READ_BUT_NOT_SET and the catalogue sets \
         it from var.wallet_statement_file; one of the two is wrong about the deployment"
    );
}

#[test]
fn the_risk_limits_file_is_mountable_from_a_root_variable_on_all_three_central_roots_and_no_environment_names_one()
 {
    // ADR 0061's deployment half. The kernel's `Platform::limits()` is
    // read-only and the acceptance suite refuses a setter, so a signed
    // recalibration reaches a process only as a file the root reads at boot
    // — which is a guarantee about the roots, not a capability, unless the
    // deployment can actually mount that file. It has to reach *all three*
    // central roots, because each assembles its own `Platform` on its own
    // set, and the fast brain had no optional-file map until this: a mount
    // on the API and the deep brain alone would loosen the desk's sizing
    // and leave the fast path refusing at the old bound.
    let constants = variables_by_constant();
    for binary in ["qip-api", "qip-fastbrain", "qip-deepbrain"] {
        let read = variables_read_by(binary, &constants);
        assert!(
            read.all().contains("QIP_RISK_LIMITS_PATH"),
            "{binary} no longer reads QIP_RISK_LIMITS_PATH through `RISK_LIMITS_PATH_VARIABLE`; \
             the mount below would then feed nothing"
        );
    }

    let optional = catalogue_optional_config_files();
    for workload in ["api", "fastbrain", "deepbrain"] {
        let files = optional.get(workload).unwrap_or_else(|| {
            panic!("local.optional_config_files declares no {workload} workload")
        });
        assert!(
            files.contains("QIP_RISK_LIMITS_PATH"),
            "the catalogue mounts no limits file on {workload}; it mounts {files:?}"
        );
    }
    let catalogue = read(CATALOGUE);
    assert!(
        catalogue.contains("local.optional_config_files.fastbrain,"),
        "the fast brain's config_files block does not merge its optional files; the arm in \
         local.optional_config_files renders a document no entry mounts"
    );

    let block = root_variable_block("risk_limits_file");
    assert!(
        block.contains("default = null"),
        "risk_limits_file has a non-null default; a deployment would then boot on a set nobody \
         signed for"
    );
    assert!(
        block.contains("^data/[A-Za-z0-9._/-]+\\\\.json$"),
        "risk_limits_file no longer refuses a path outside data/"
    );

    for environment in ENVIRONMENTS {
        assert_eq!(
            tfvars_assignment(environment, "risk_limits_file"),
            None,
            "{environment} names a limits file; if a recalibration has been signed and its \
             artefact committed, the RunService manifests under {GITOPS_ENVS}/{environment} \
             must carry QIP_RISK_LIMITS_PATH on all three roots and this premise is the line \
             to revisit"
        );
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            tfvars.contains("risk_limits_file"),
            "{environment} does not mention risk_limits_file at all. Unset is a decision here — \
             no recalibration has been signed — and a decision nobody wrote down is one the \
             next reader will make again from scratch"
        );
    }

    for binary in ["qip-api", "qip-fastbrain", "qip-deepbrain"] {
        assert!(
            !READ_BUT_NOT_SET
                .iter()
                .any(|(crate_name, variable, _)| *crate_name == binary
                    && *variable == "QIP_RISK_LIMITS_PATH"),
            "QIP_RISK_LIMITS_PATH is argued unset for {binary} in READ_BUT_NOT_SET and the \
             catalogue sets it from var.risk_limits_file; one of the two is wrong"
        );
    }
}

#[test]
fn a_source_removal_reaches_all_three_central_roots_and_every_environment_says_none_is_asked_for() {
    // Each root holds its own `Platform` and its own log. A takedown mounted
    // on the deep brain alone would leave the API and the fast brain reading
    // the source and believing what it said.
    let constants = variables_by_constant();
    let optional = catalogue_optional_config_files();
    for (binary, workload) in [
        ("qip-api", "api"),
        ("qip-fastbrain", "fastbrain"),
        ("qip-deepbrain", "deepbrain"),
    ] {
        assert!(
            variables_read_by(binary, &constants)
                .all()
                .contains("QIP_SOURCE_REMOVALS_PATH"),
            "{binary} does not read QIP_SOURCE_REMOVALS_PATH, so the mount feeds nothing"
        );
        assert!(
            optional
                .get(workload)
                .is_some_and(|files| files.contains("QIP_SOURCE_REMOVALS_PATH")),
            "the catalogue mounts no removals file on {workload}"
        );
    }
    assert!(root_variable_block("source_removals_file").contains("default = null"));
    for environment in ENVIRONMENTS {
        assert_eq!(tfvars_assignment(environment, "source_removals_file"), None);
        assert!(
            read(&format!(
                "infrastructure/environments/{environment}/terraform.tfvars"
            ))
            .contains("source_removals_file"),
            "{environment} does not say that no removal has been asked for"
        );
    }
}

#[test]
fn the_dark_region_window_is_settable_from_a_root_variable_on_the_api_alone_and_no_environment_states_one()
 {
    // ADR 0079's deployment half. `CentralConfig::region_dark_after` has no
    // default on purpose, so the derivation is off in every process until a
    // root states a window — and until this, no root did, so a control
    // built, proven and rendered on `/api/v1/regions` was armed nowhere.
    // `qip-api` is the root, because it is the one binary that ingests a
    // cell report (`IngestSink::absorb`) and produces the policy payload
    // (`pending_policy`): where `last_heard` is written and where a dark
    // region's share is frozen. Three facts a deployment has to get right,
    // each asserted rather than argued: the API reads the variable and the
    // brains do not; the catalogue offers it from a root variable through
    // the conditional arm, to the API alone; and every environment declines
    // it in writing, because this API serves no mesh and a window here would
    // arm a derivation over a centre that can hear no cell.
    let constants = variables_by_constant();
    let read_by_api = variables_read_by("qip-api", &constants);
    assert!(
        read_by_api.literal.contains("QIP_REGION_DARK_AFTER"),
        "qip-api no longer reads QIP_REGION_DARK_AFTER; the arm below would then render a \
         variable nothing reads, and the derivation would be off with a window stated"
    );
    for binary in ["qip-fastbrain", "qip-deepbrain"] {
        assert!(
            !variables_read_by(binary, &constants)
                .all()
                .contains("QIP_REGION_DARK_AFTER"),
            "{binary} reads QIP_REGION_DARK_AFTER. It builds no mesh and ingests no cell \
             report, so a window there is a number over an empty map and a banner claiming \
             a control that cannot fire; the API is the one root that owns the window"
        );
    }

    let conditional = catalogue_conditional_variables();
    let on_the_api = conditional
        .get("api")
        .expect("the catalogue declares the api workload");
    assert!(
        on_the_api.contains("QIP_REGION_DARK_AFTER"),
        "the API's catalogue entry does not render QIP_REGION_DARK_AFTER inside a \
         `var.x == null ? {{}} : {{` arm; it renders {on_the_api:?} conditionally. An \
         unconditional arm would hand a null environment an empty string the binary reads \
         as unset only by the grace of its trim"
    );
    for workload in ["fastbrain", "deepbrain"] {
        assert!(
            !conditional
                .get(workload)
                .is_some_and(|names| names.contains("QIP_REGION_DARK_AFTER")),
            "the {workload} entry renders QIP_REGION_DARK_AFTER; only the API ingests cell \
             reports"
        );
    }
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        catalogue.contains("QIP_REGION_DARK_AFTER = var.region_dark_after"),
        "the catalogue sets QIP_REGION_DARK_AFTER from something other than the root \
         variable; a literal here would be a window this catalogue chose for the operator"
    );

    let block = root_variable_block("region_dark_after");
    assert!(
        block.contains("default = null"),
        "region_dark_after has a non-null default; the ADR gives the window no default \
         because there is no measurement in this tree to pick one from"
    );
    assert!(
        block.contains("^[1-9][0-9]*$"),
        "region_dark_after no longer refuses zero, a negative or a fraction at plan time; the \
         binary would refuse them at start-up instead, one restart later"
    );

    for environment in ENVIRONMENTS {
        assert_eq!(
            tfvars_assignment(environment, "region_dark_after"),
            None,
            "{environment} states a dark-region window. This API serves no mesh, so the \
             derivation can hear no cell there; if the fabric now exists and QIP_MESH_CELLS \
             is set, this premise is the line to revisit"
        );
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        assert!(
            tfvars.contains("region_dark_after"),
            "{environment} does not mention region_dark_after at all. Unset is a decision \
             here — the derivation is off and /api/v1/regions says so — and a decision nobody \
             wrote down is one the next reader will make again from scratch"
        );
    }

    // The allowlist does not excuse it: the catalogue offers the value, so an
    // entry saying the variable cannot be set would be false, and an obsolete
    // exception excuses the next mistake with the same name.
    assert!(
        !READ_BUT_NOT_SET
            .iter()
            .any(|(crate_name, variable, _)| *crate_name == "qip-api"
                && *variable == "QIP_REGION_DARK_AFTER"),
        "QIP_REGION_DARK_AFTER is argued unset for qip-api in READ_BUT_NOT_SET and the \
         catalogue sets it from var.region_dark_after; one of the two is wrong"
    );
}

#[test]
fn a_workloads_rendered_manifest_mounts_exactly_the_secrets_its_catalogue_entry_declares() {
    // `infrastructure/CLAUDE.md` calls the catalogue "the source of truth for
    // both the identity Terraform creates and the manifest Argo CD applies".
    // It was one source of truth and two copies, and nothing compared them.
    //
    // The gap is not hypothetical. A secret mount was removed from the fast
    // brain's catalogue entry and the four rendered manifests kept it: every
    // infrastructure and wiring suite stayed green while the workload Argo
    // actually applies still received a venue credential the catalogue no
    // longer granted it. Argo applies the manifest, so the catalogue was the
    // copy that did not matter, and the fix that only touched it would have
    // been cosmetic.
    //
    // `_FILE` is the secret-mount convention here: a config file mounted from
    // a root variable ends `_PATH` and is legitimately per-environment, while
    // a secret mount is declared unconditionally in the entry and must appear
    // in every environment's manifest. So the comparison is exact — equality,
    // not containment, because a manifest mounting *more* than the catalogue
    // grants is the direction this test was written for.
    let mut catalogue: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut rendered: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for (place, _, set) in deployments() {
        let secrets: BTreeSet<String> = set
            .iter()
            .filter(|variable| variable.ends_with("_FILE"))
            .cloned()
            .collect();
        if let Some(name) = place.strip_prefix("catalogue.tf:") {
            catalogue.insert(name.to_string(), secrets);
        } else if let Some((env, name)) = place
            .strip_prefix("envs/")
            .and_then(|rest| rest.split_once(':'))
        {
            rendered.insert((name.to_string(), env.to_string()), secrets);
        }
    }
    // Premise, both halves: the catalogue was read, the manifests were read,
    // and at least one workload actually mounts a secret. Without the last of
    // these every comparison below would be `{} == {}`.
    assert!(
        !catalogue.is_empty() && !rendered.is_empty(),
        "the walk found {} catalogue entries and {} rendered manifests; it is not reading one \
         of the two sides and the comparison would be vacuous",
        catalogue.len(),
        rendered.len()
    );
    assert!(
        catalogue.values().any(|secrets| !secrets.is_empty()),
        "no catalogue workload mounts a secret at all; the `_FILE` filter is matching nothing \
         and every comparison below is between two empty sets"
    );
    let mut compared = 0usize;
    for ((name, env), manifest_secrets) in &rendered {
        let Some(entry_secrets) = catalogue.get(name) else {
            panic!(
                "envs/{env} renders a manifest for `{name}`, which is not a workload the \
                 catalogue declares; the manifest is the copy Argo applies, so this is a \
                 deployment the source of truth does not describe"
            );
        };
        assert_eq!(
            manifest_secrets, entry_secrets,
            "envs/{env}/{name}.yaml and the catalogue disagree about which secrets `{name}` is \
             mounted. Argo applies the manifest, so the manifest is what the workload actually \
             receives and the catalogue is the copy that lost. Re-render the manifest from the \
             catalogue rather than editing either one to match the other"
        );
        compared += 1;
    }
    assert!(
        compared >= ENVIRONMENTS.len(),
        "only {compared} rendered manifests were compared against the catalogue; there are \
         {} environments and the pairing is matching fewer than one each",
        ENVIRONMENTS.len()
    );
}

#[test]
fn every_connector_credential_slot_the_registrations_route_names_exists_and_reaches_the_binary_as_a_file()
 {
    // `GET /registrations` prints `gcloud secrets versions add
    // qip-alpaca-api-secret-key --data-file=-` to an operator who has just
    // read a venue's terms and created a key. The name in that command is
    // derived from the connector manifest's variable, and nothing connected
    // it to the list of secrets Terraform creates: the command named a
    // container that did not exist, so the runbook failed at the one moment
    // somebody followed it through — after the account was open and the key
    // was in their clipboard.
    let credentials = variables_named_by_connector_manifests();
    // Premise: the manifests name credentials at all, and the pair this
    // deployment mounts is among them.
    for variable in ["QIP_ALPACA_API_KEY_ID", "QIP_ALPACA_API_SECRET_KEY"] {
        assert!(
            credentials.contains(variable),
            "no connector manifest names {variable}; the manifests name {credentials:?}, and a \
             slot for a credential no manifest reads is a container nobody fills"
        );
    }

    let created = secrets_the_root_creates();
    for variable in &credentials {
        let slot = secret_manager_name(variable);
        assert!(
            created.contains(&slot),
            "a connector manifest reads {variable}, so the registrations route prints `gcloud \
             secrets versions add {slot} --data-file=-`, and secret_names in main.tf creates no \
             such container. The operator following the runbook is told to fill a slot that \
             does not exist. It creates {created:?}"
        );
    }

    // And the credential reaches the process as a file, on every deployment
    // of both binaries that could open a connector. Never as a value: a
    // credential in the environment is a credential in /proc/<pid>/environ,
    // in every child process and in every crash dump.
    //
    // "Could open a connector" means could actually reach the vendor. A
    // workload with no egress proxy has no outbound path at all, so requiring
    // it to mount a venue credential would require a secret for a call it
    // cannot make — and `the_fast_brain_cannot_reach_anything_that_could_serve_a_language_model`
    // in the infrastructure suite refuses that mount from the other side.
    // This is not a hypothetical reconciliation of two rules: the fast brain
    // was given the Alpaca pair, both suites were run, and they disagreed.
    //
    // The disagreement exposed something worth stating rather than hiding
    // behind the skip. The fast brain is the workload `var.market_data_connector`
    // sets `QIP_CONNECTOR_SOURCE` and `QIP_CONNECTOR_BASE_URL` on, and it is
    // the workload that cannot reach a vendor. So selecting a live source
    // today configures a fetch that can never happen, on the one binary that
    // is wired to attempt it. Which workload runs a live connector, and what
    // it is permitted to dial, is a topology question ADR 0008 constrains and
    // no record yet answers; until one does, this test holds the narrower
    // property it can honestly hold.
    let reachable = binaries_with_an_egress_path();
    let mut skipped_for_no_egress = 0usize;
    let mut checked = 0usize;
    for (place, binary, set) in deployments() {
        if binary != "qip-api" && binary != "qip-fastbrain" {
            continue;
        }
        if !reachable.contains(&binary) {
            skipped_for_no_egress += 1;
            continue;
        }
        for variable in ["QIP_ALPACA_API_KEY_ID", "QIP_ALPACA_API_SECRET_KEY"] {
            assert!(
                set.contains(&format!("{variable}_FILE")),
                "{place} runs {binary}, which can open the Alpaca connector, and does not mount \
                 {variable}_FILE. The connector then refuses to open on a credential it cannot \
                 read, on a deployment whose operator filled the slot the route named. It sets \
                 {set:?}"
            );
            assert!(
                !set.contains(variable),
                "{place} sets {variable} as an environment value; the credential reaches this \
                 process as a mounted file and `qip_core::secret` reads the _FILE variant"
            );
            checked += 1;
        }
    }
    assert!(
        checked >= 2 * (1 + ENVIRONMENTS.len()),
        "only {checked} credential mounts were checked; the catalogue entry and the four \
         rendered manifests of the one binary that can reach a vendor are five deployments, \
         each carrying two credentials, and the walk is reaching fewer"
    );
    // The skip is a claim about the deployment, so it is asserted rather than
    // assumed. If the fast brain ever gains an egress path this fires, and
    // the mount it then needs stops being excused by a branch nobody re-read.
    let fast_brain_deployments = 1 + ENVIRONMENTS.len();
    assert!(
        skipped_for_no_egress >= fast_brain_deployments,
        "only {skipped_for_no_egress} deployments were skipped for having no egress path; the \
         fast brain's catalogue entry and its four rendered manifests are five, so either it \
         has gained the proxy — in which case it now needs the credential mounted, and this \
         test should check it rather than skip it — or the skip is not matching what it thinks"
    );
}

#[test]
fn the_bearer_tokens_a_deployment_mounts_are_exactly_the_roles_the_route_table_requires() {
    // A third way for the two sides of this seam to disagree, and the one the
    // checks above cannot see: both halves are individually consistent and the
    // *set* is wrong.
    //
    // It was real. `Role::Approver` sat in `qip_api::auth::Role`, was minted
    // from QIP_TOKEN_APPROVER at start-up, and had `qip-token-approver` created
    // by `main.tf`, mounted by `catalogue.tf` and rendered into all four
    // environments' manifests — and no row of `qip_api::ROUTES` required it.
    // Every check in this file passed: the deployment set a variable the binary
    // did read, and the binary read a variable the deployment did set. The
    // credential authorised nothing, and the deployment could not tell.
    //
    // So the comparison is against the route table rather than against the
    // enum. A role is a credential's justification only if some row requires
    // it; a role no row requires is a secret created, IAM-granted, seeded and
    // rotated in every environment for a level of separation that does not
    // exist. Equality in both directions, because each direction is a distinct
    // failure: a token no role requires is the dead credential above, and a
    // required role with no token is a route nobody in that deployment can
    // call.
    let required: BTreeSet<String> = qip_api::ROUTES
        .iter()
        .map(|route| route.required_role.as_str().to_string())
        .collect();
    // Premises. A route table that stopped being readable, or a role naming
    // convention that stopped matching, would make every comparison below a
    // comparison of two empty sets.
    assert!(
        required.len() >= 4,
        "the route table requires only {required:?}; either the table is not \
         being read or the roles have collapsed, and this check would then \
         demand almost nothing of a deployment"
    );

    let mut compared = 0usize;
    for (place, binary, set) in deployments() {
        if binary != "qip-api" {
            // Only the API authenticates a bearer token, so only the API has
            // a role to justify one. A token variable appearing on any other
            // workload is caught by the read-versus-set checks above.
            assert!(
                !set.iter().any(|name| name.starts_with("QIP_TOKEN_")),
                "{place} runs {binary} and sets a QIP_TOKEN_ variable; no other \
                 binary authenticates a bearer token, so this mounts a \
                 credential nothing there can check"
            );
            continue;
        }
        // `<VARIABLE>` or the `_FILE` variant a secret mount projects, back to
        // the role name `Role::as_str` produces.
        let mounted: BTreeSet<String> = set
            .iter()
            .filter_map(|name| {
                name.strip_suffix("_FILE")
                    .unwrap_or(name.as_str())
                    .strip_prefix("QIP_TOKEN_")
            })
            .map(str::to_ascii_lowercase)
            .collect();
        assert_eq!(
            mounted, required,
            "{place} mounts bearer tokens for {mounted:?} and the route table \
             requires {required:?}. A token whose role no route requires \
             authorises nothing — it is created in Secret Manager, granted, \
             seeded and rotated, and grants its holder exactly what the role \
             below it grants. A required role with no token is the opposite \
             failure: routes at that authority that nobody deployed there can \
             call. Land both halves of a role change or neither."
        );
        compared += 1;
    }
    // The catalogue entry plus one rendered manifest per environment.
    let deployments_of_the_api = ENVIRONMENTS.len() + 1;
    assert!(
        compared >= deployments_of_the_api,
        "only {compared} deployments of qip-api were compared and there are \
         {deployments_of_the_api}; the walk is matching fewer deployments than \
         exist, so a manifest could carry a token this never looked at"
    );
}

#[test]
fn the_centre_declares_no_mesh_listener_because_cloud_run_publishes_one_port() {
    // The mesh was the general property's first violation: complete, tested,
    // and configured by nothing. On this runtime it is unconfigured for a
    // reason rather than by omission, and the reason has to stay written
    // where the variable would be set — a reader who finds QIP_MESH_CELLS
    // absent from the catalogue and no explanation will add it, and a
    // listener nothing can reach is the failure this suite was born from.
    for (name, body) in catalogue_workloads() {
        let set = variables_an_entry_sets(&body);
        assert!(
            !set.contains("QIP_MESH_CELLS"),
            "{name} sets QIP_MESH_CELLS. The API binds one listener per cell \
             on its own port and a Cloud Run service publishes exactly one, so \
             this is a listener no node can reach that reads as a mesh."
        );
    }
    let node = variables_the_node_sets();
    assert!(
        !node.contains("QIP_MESH_PEER"),
        "node.env sets QIP_MESH_PEER, so a node would publish every delta into \
         a port nothing binds"
    );
    let catalogue = read(CATALOGUE);
    assert!(
        catalogue.contains("`QIP_MESH_CELLS` on the API") && catalogue.contains("exactly one port"),
        "catalogue.tf no longer says why the mesh is not wired, so the next \
         reader will wire it to a port nothing can reach"
    );
    assert!(
        READ_BUT_NOT_SET
            .iter()
            .any(|(binary, variable, _)| *binary == "qip-api" && *variable == "QIP_MESH_CELLS"),
        "the mesh's absence is no longer argued in the allowlist"
    );
}

#[test]
fn the_node_takes_its_values_from_a_file_and_its_secrets_from_files_never_from_the_environment() {
    // The node is the one deployment whose configuration a person could read
    // off the machine. Its values live in node.env; its credentials are
    // fetched to a tmpfs and named by path, exactly the `_FILE` indirection
    // `qip_core::secret` reads — never written into the environment, where a
    // key is a key in /proc/<pid>/environ and in every crash dump.
    let startup = read(NODE_STARTUP);
    let set = variables_the_node_sets();
    // ADR 0110: the node verifies the centre against the committed trust
    // bundle baked into its image, and holds no shared key at all —
    // `qip-edge-node` refuses to start with both, because the key can mint
    // what the bundle verifies. This test required the envelope key's mount
    // until the bundle existed; it now requires the bundle and refuses the
    // key, by name and by path.
    assert!(
        set.contains("QIP_TRUST_BUNDLE_PATH"),
        "node.env does not name the trust bundle the node verifies against"
    );
    assert!(
        startup.contains("QIP_TRUST_BUNDLE_PATH=${trust_bundle_path}\n"),
        "node.env takes the trust bundle's path from somewhere other than the module's validated input"
    );
    assert!(
        !set.contains("QIP_CAPITAL_ENVELOPE_KEY_FILE")
            && !startup.contains("capital-envelope-key")
            && !startup.contains("capital_envelope_secret_id"),
        "the node still fetches or names the shared capital-envelope key beside the trust bundle"
    );
    // ADR 0112: every link the node owns is mutual TLS on a CA Service
    // workload certificate; there is no plaintext mode to select.
    assert!(
        startup.contains("\nQIP_TLS_MODE=cas\n"),
        "node.env does not put the node's links on CA Service workload certificates"
    );
    for variable in [
        "QIP_CAS_CA_POOL",
        "QIP_CAS_CERTIFICATE_TEMPLATE",
        "QIP_TLS_TRUST_ROOTS_PATH",
        "QIP_GOOGLE_TLS_ROOTS_PATH",
    ] {
        assert!(
            set.contains(variable),
            "node.env does not set {variable}, which the node's workload certificate needs"
        );
    }
    assert!(
        !set.contains("QIP_CAPITAL_ENVELOPE_KEY") && !set.contains("QIP_VENUE_CREDENTIAL"),
        "node.env carries a credential as a value"
    );
    // The one secret a node may still hold, the venue credential, reaches a
    // tmpfs at mode 0400 — and only where the module bound it.
    assert!(
        startup.contains("mount -t tmpfs -o size=8m,mode=0700,noswap tmpfs \"$RUN_DIR\"")
            && startup.contains("chmod 0400 \"$RUN_DIR/venue-credential\""),
        "the node's secrets are not on a tmpfs at mode 0400"
    );
    // And the ceiling is not set on the node: a cell's ceiling is structural,
    // and a fourth apparent decision point would weaken the three.
    assert!(
        !set.contains("QIP_AUTONOMY_CEILING"),
        "node.env sets QIP_AUTONOMY_CEILING, a fourth apparent decision point \
         on a boundary that is stronger with three"
    );
}

// ---------------------------------------------------------------------------
// The alerting layer, which had no name in common with the platform
// ---------------------------------------------------------------------------

#[test]
fn every_metric_an_alert_policy_queries_is_one_the_platform_emits() {
    // The alerting layer and the platform had no name in common.
    //
    // Before the kernel emitted anything, the four policies' metric names
    // appeared in **zero** Rust files. So the layer was not merely gated off
    // by `workload_metrics_exist = false` — it was unreachable by
    // construction. Two independent artefacts naming the same fact will
    // disagree, and the louder one will be wrong. This is the test that makes
    // them agree, in both directions.
    let policies = read("infrastructure/terraform/modules/observability/main.tf");
    // A policy on a series the central binaries push names it by the PromQL
    // spelling of the pushed type (ADR 0121 decision 3), which is a prefix in
    // front of the registry name. The prefix is taken off before the names
    // are read, so the name left behind is checked like any other; without
    // this the scan read `qip_qip_central_...` out of the prefix and refused
    // the first policy that was pointed at a series something delivers.
    let pushed_prefix = qip_observability::cloud_monitoring::promql_name("");
    assert_eq!(
        pushed_prefix, "custom_googleapis_com:qip_",
        "premise: the prefix a pushed series is queried under"
    );
    let policies = policies.replace(&pushed_prefix, "");

    let queried: BTreeSet<String> = policies
        .match_indices("qip_")
        .map(|(index, _)| {
            policies[index..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .collect();
    assert!(
        queried.len() >= 4,
        "only {} metric name(s) were read out of the alert policies; the scan \
         is not reaching them",
        queried.len()
    );

    let emitted = read("backend/crates/libs/qip-observability/src/metrics.rs");
    for metric in &queried {
        assert!(
            emitted.contains(&format!("\"{metric}\"")),
            "an alert policy queries {metric} and no metric declares that \
             name. Cloud Monitoring refuses a policy naming a descriptor it \
             has never ingested, so this policy cannot be created — and if it \
             could, it would watch a series nothing produces."
        );
    }

    // The other half. A policy naming a real series is necessary; a real
    // series that nothing pages on is the failure the observability rule
    // records as still open — a reconciliation break charted and paging no
    // one. These are the series a person must be woken for, on both planes,
    // and each must be both registered by the code and named by a policy.
    for (series, why) in SERIES_THAT_MUST_PAGE {
        assert!(
            emitted.contains(&format!("\"{series}\"")),
            "{series} is on the list of series that must page and nothing registers it: {why}"
        );
        assert!(
            queried.contains(series),
            "no alert policy names {series}: {why}. It is charted and pages no one, which \
             reads in the console as a project being watched."
        );
    }
}

/// R12-OBS-10057: every gated alert policy names only series the exporter
/// declares, and every central (pushed) alert series is either read back by
/// the post-deploy script or explicitly marked not-read-back there. A policy
/// on a pushed series that the reader script cannot see would be created only
/// after the gate flip and would watch a descriptor whose arrival no step
/// proved; one on a series the exporter does not declare could never exist.
///
/// Mutation: drop `qip_central_outcome_backlog_orders` from NOT_READ_BACK in
/// the script (fails naming the policy); rename a series in a policy query
/// (fails the declaration assertion); list a series in both SERIES and
/// NOT_READ_BACK (fails the disjointness assertion).
#[test]
fn every_gated_alert_policy_series_is_declared_and_each_central_one_is_read_back_or_marked() {
    use qip_observability::cloud_monitoring::promql_name;

    let module = read("infrastructure/terraform/modules/observability/main.tf");
    let registry = read("backend/crates/libs/qip-observability/src/metrics.rs");
    let script = read("scripts/post-deploy/central-metrics-export.sh");
    let words = |key: &str| -> BTreeSet<String> {
        script
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .and_then(|rest| rest.strip_suffix('"'))
            .unwrap_or_else(|| panic!("the script sets {key}"))
            .split_whitespace()
            .map(str::to_string)
            .collect()
    };
    let series_list = words("SERIES=\"");
    let not_read_back = words("NOT_READ_BACK=\"");
    let pushed_prefix = promql_name("");
    assert_eq!(
        pushed_prefix, "custom_googleapis_com:qip_",
        "premise: the PromQL spelling of the pushed metric type"
    );

    let mut gated = 0;
    let mut pushed_series: BTreeSet<(String, String)> = BTreeSet::new();
    for block in module
        .split("resource \"google_monitoring_alert_policy\"")
        .skip(1)
    {
        let block = block.split("\nresource \"").next().unwrap_or(block);
        if !block.contains("count = var.workload_metrics_exist") {
            continue;
        }
        gated += 1;
        let policy = block
            .lines()
            .next()
            .unwrap_or("")
            .split('"')
            .nth(1)
            .unwrap_or("<unnamed>")
            .to_string();
        let queries: Vec<&str> = block
            .lines()
            .filter(|line| line.trim_start().starts_with("query"))
            .collect();
        assert!(
            !queries.is_empty(),
            "{policy} is gated but its query was not found"
        );
        for query in queries {
            // Remove the pushed prefix so the scan reads only registry names.
            let stripped = query.replace(&pushed_prefix, "PUSHED:");
            let names: BTreeSet<String> = stripped
                .match_indices("qip_")
                .map(|(index, _)| {
                    stripped[index..]
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect::<String>()
                })
                .collect();
            assert!(
                !names.is_empty(),
                "{policy} query names no qip_ series: {query}"
            );
            for name in names {
                assert!(
                    registry.contains(&format!("\"{name}\"")),
                    "{policy} queries {name}, which the exporter does not declare: {query}"
                );
                if query.contains(&promql_name(&name)) {
                    pushed_series.insert((policy.clone(), name));
                }
            }
        }
    }
    assert!(
        gated >= 10,
        "premise: the gated alert policies were found, found {gated}"
    );
    assert!(
        !pushed_series.is_empty(),
        "premise: some gated policies query the pushed spelling"
    );
    assert!(
        !series_list.is_empty(),
        "premise: the script reads back series"
    );
    for (policy, name) in &pushed_series {
        assert!(
            series_list.contains(name) || not_read_back.contains(name),
            "{policy} queries the pushed series {name}, which central-metrics-export.sh \
             neither reads back nor marks not-read-back"
        );
    }
    for name in &not_read_back {
        assert!(
            registry.contains(&format!("\"{name}\"")),
            "NOT_READ_BACK names {name}, which the exporter does not declare"
        );
        assert!(
            !series_list.contains(name),
            "{name} is in both SERIES and NOT_READ_BACK"
        );
    }
    // The rule on fixtures: absent from both lists is refused; marking it
    // not-read-back accepts it.
    let accepted = |name: &str, read_back: &BTreeSet<String>, marked: &BTreeSet<String>| {
        read_back.contains(name) || marked.contains(name)
    };
    let empty: BTreeSet<String> = BTreeSet::new();
    assert!(!accepted("qip_belief_brier_score", &empty, &empty));
    assert!(accepted("qip_belief_brier_score", &empty, &not_read_back));
    assert!(not_read_back.contains("qip_central_outcome_backlog_orders"));
    assert!(
        script.contains("needs a LEARN cycle with resolved beliefs")
            && script.contains("needs a deployed cell report"),
        "the script must say what writes each not-read-back series and when to rerun"
    );
}

/// R12-RES-9173: the outcome-to-ledger backlog is alerted on the series the
/// platform delivers. The gauge is written by the central plane and reaches
/// Cloud Monitoring only through the process's own push, as
/// `custom.googleapis.com/qip/<name>`; a policy naming the bare registry
/// name queries a domain only a managed-Prometheus scrape fills, and the
/// collector that would scrape a Cloud Run service is refused. Such a policy
/// is created, stored and never evaluated, which reads in the console as a
/// backlog being watched.
///
/// Mutation: put the bare name back in the policy's query, and both
/// assertions on the query fail.
#[test]
fn the_outcome_backlog_alert_queries_the_series_the_central_binaries_push() {
    let module = read("infrastructure/terraform/modules/observability/main.tf");
    let start = module
        .find("resource \"google_monitoring_alert_policy\" \"outcome_backlog\"")
        .expect("premise: the outcome backlog policy is declared");
    let block = &module[start..];
    let end = block[1..]
        .find("\nresource \"")
        .map_or(block.len(), |index| index + 1);
    let block = &block[..end];
    let query = block
        .lines()
        .find(|line| line.trim_start().starts_with("query "))
        .expect("premise: the policy has a query");

    let series = qip_observability::metrics::names::CENTRAL_OUTCOME_BACKLOG;
    assert_eq!(series, "qip_central_outcome_backlog_orders");
    let pushed = qip_observability::cloud_monitoring::promql_name(series);
    assert!(
        query.contains(&format!("{pushed}{{")),
        "the policy does not query the pushed series {pushed}: {query}"
    );
    // The bare name is a suffix of the pushed one, so "contains the bare
    // name" proves nothing; what must not be there is the bare name with no
    // prefix in front of it.
    assert_eq!(
        query.matches(series).count(),
        query.matches(pushed.as_str()).count(),
        "the policy also queries the bare Prometheus name, which nothing delivers: {query}"
    );
    assert!(
        query.contains(&format!(
            "monitored_resource=\\\"{}\\\"",
            qip_observability::cloud_monitoring::RESOURCE_TYPE
        )),
        "the policy does not name the resource the push writes against: {query}"
    );
    assert!(
        block.contains("var.workload_metrics_exist ? 1 : 0"),
        "the policy is not gated on a series having been ingested"
    );
}

/// R12-OBS-3118: the calibration alert queries the pushed spelling of the
/// Brier score, and that spelling is the one the exporter's own encoding
/// writes. Two halves, because each alone can drift: the policy's text against
/// `promql_name`, and `promql_name`'s input (the metric type the encoder
/// writes for the series) against the encoder, which is built from a real
/// registry and a real snapshot here rather than read as a string.
///
/// Mutations: put the bare name back in the query (the pushed-spelling and
/// bare-name assertions fail); change the resource type in the query to
/// `global` (the resource assertion fails); change `METRIC_TYPE_PREFIX` (the
/// encoder assertion and the literal assertion fail); remove the series from
/// `SERIES_THAT_MUST_PAGE` (the paging test above it fails the other way, the
/// premise here does).
#[test]
fn the_calibration_alert_queries_the_spelling_the_exporter_writes() {
    let module = read("infrastructure/terraform/modules/observability/main.tf");
    let start = module
        .find("resource \"google_monitoring_alert_policy\" \"belief_calibration\"")
        .expect("premise: the calibration policy is declared");
    let block = &module[start..];
    let end = block[1..]
        .find("\nresource \"")
        .map_or(block.len(), |index| index + 1);
    let block = &block[..end];
    let query = block
        .lines()
        .find(|line| line.trim_start().starts_with("query "))
        .expect("premise: the policy has a query");
    assert!(
        SERIES_THAT_MUST_PAGE
            .iter()
            .any(|(series, _)| *series == "qip_belief_brier_score"),
        "premise: the calibration series is on the list that must page"
    );

    let series = qip_observability::metrics::names::BELIEF_BRIER_SCORE;
    assert_eq!(series, "qip_belief_brier_score");
    let pushed = qip_observability::cloud_monitoring::promql_name(series);
    assert_eq!(
        pushed, "custom_googleapis_com:qip_qip_belief_brier_score",
        "the PromQL spelling the owner's ruling names (decision 33, row OBS-3118)"
    );
    assert!(
        query.contains(&format!("{pushed}{{")),
        "the policy does not query the pushed series {pushed}: {query}"
    );
    assert_eq!(
        query.matches(series).count(),
        query.matches(pushed.as_str()).count(),
        "the policy also queries the bare Prometheus name, which nothing delivers: {query}"
    );
    assert!(
        query.contains(&format!(
            "monitored_resource=\\\"{}\\\"",
            qip_observability::cloud_monitoring::RESOURCE_TYPE
        )),
        "the policy does not name the resource the push writes against: {query}"
    );
    assert!(
        block.contains("var.workload_metrics_exist ? 1 : 0"),
        "the policy is not gated on a series having been ingested"
    );

    // What the exporter writes for that series: a gauge in a real registry,
    // encoded as the exporter encodes it.
    let metrics = qip_observability::metrics::Metrics::new("qip-deepbrain");
    metrics.gauge(series, std::collections::BTreeMap::new(), 0.2);
    let task = qip_observability::cloud_monitoring::MonitoredTask {
        project_id: "p".to_string(),
        location: "us-east4".to_string(),
        namespace: "qip".to_string(),
        job: "qip-deepbrain".to_string(),
        task_id: "t".to_string(),
    };
    let encoding = metrics.snapshot().to_cloud_monitoring_time_series(
        &task,
        qip_core::Timestamp::from_millis(1_000),
        qip_core::Timestamp::from_millis(61_000),
    );
    assert_eq!(
        encoding.time_series.len(),
        1,
        "premise: the gauge was encoded"
    );
    let written = encoding.time_series[0]["metric"]["type"]
        .as_str()
        .expect("the encoded series has a metric type")
        .to_string();
    assert_eq!(
        written, "custom.googleapis.com/qip/qip_belief_brier_score",
        "the type the exporter writes is not the one the query's spelling derives from"
    );
    assert_eq!(
        written.replacen('/', ":", 1).replace(['.', '/'], "_"),
        pushed,
        "the query's spelling is not Google's mapping of the type the exporter writes"
    );
}

/// The series a person must be woken for, and why.
///
/// A second copy of the policy list on purpose: a test that read the list
/// out of the policies it checks would agree with every deletion. Adding a
/// series that pages is therefore two edits and a reviewer who sees both.
///
/// The last two entries are the odd ones and belong here for the same reason
/// as the rest. They do not report a failure; they report a control refusing,
/// which means the platform has stopped trading a book it could not price. A
/// desk that is flat because a safety control fired is still a desk that is
/// flat, and nobody chose it — so it is worth waking someone for, and a
/// policy deleted as "it only fires when things are working" is the deletion
/// this list exists to make somebody argue for.
const SERIES_THAT_MUST_PAGE: [(&str, &str); 11] = [
    (
        "qip_kill_switch_tripped",
        "the platform has halted and no order will be sent until an operator clears it",
    ),
    (
        "qip_live_fills_total",
        "an order reached a real venue in an environment that should only ever trade on paper",
    ),
    (
        "qip_limit_breaches",
        "a risk limit has been breached and the book is not coming back inside on its own",
    ),
    (
        "qip_permission_denials_total",
        "an agent reached for a capability its manifest does not grant",
    ),
    (
        "qip_edge_halted",
        "an execution node is refusing to trade, by kill switch or by policy",
    ),
    (
        "qip_edge_reconciliation_breaks_total",
        "a node's book and its venue's record disagree",
    ),
    (
        "qip_central_reconciliation_breaks_total",
        "the central plane acted on a report whose exposure disagrees with the envelope it granted",
    ),
    (
        "qip_risk_figures_unevaluated",
        "a risk figure could not be computed, so the limits reading it recorded nothing and the \
         platform withheld sign-off rather than trade on a control that did not run",
    ),
    (
        "qip_proposals_unsigned_total",
        "ACT signed nothing off, and the label says which control withheld; on liquidity-read it \
         means the book could not be priced and the desk is flat without having chosen to be",
    ),
    (
        "qip_central_outcome_backlog_orders",
        "outcomes reported sent have not reached the ledger; a backlog that never drains is fills \
         nobody booked (RES-9173)",
    ),
    (
        "qip_belief_brier_score",
        "calibration is a production objective, and stated confidence worse than a coin flip is \
         sizing on noise (OBS-3118)",
    ),
];

#[test]
fn something_collects_the_metrics_the_alert_policies_depend_on_or_says_that_nothing_does_yet() {
    // Emitting is not ingesting. The kernel records, the health servers serve
    // a valid exposition, and the policies name the right series — and none
    // of that reaches Cloud Monitoring unless something scrapes the process.
    // On this runtime there are two halves, and only one has a collector.
    //
    // The node: the Ops Agent's Prometheus receiver, written by the startup
    // script, scraping the health port on loopback on the path the binary
    // serves.
    let startup = read(NODE_STARTUP);
    let receiver = startup
        .split("cat >\"$OPS_AGENT_CONF\" <<OPS_AGENT_EOF")
        .nth(1)
        .and_then(|rest| rest.split("\nOPS_AGENT_EOF\n").next())
        .expect("the startup script writes an Ops Agent configuration");
    assert!(
        receiver.contains("type: prometheus"),
        "the node's Ops Agent configuration declares no Prometheus receiver"
    );
    assert!(
        receiver.contains("metrics_path: /metrics"),
        "the receiver scrapes a path the health server does not serve"
    );
    assert!(
        receiver.contains("targets: [\"127.0.0.1:${health_port}\"]"),
        "the receiver scrapes something other than the node's own health port on loopback"
    );
    assert!(
        receiver.contains("receivers: [qip_edge]"),
        "the receiver is declared and wired into no pipeline, so it scrapes and ships nothing"
    );
    assert!(
        startup.contains("systemctl cat google-cloud-ops-agent.service >/dev/null 2>&1 || fail"),
        "a node without the Ops Agent starts anyway, and reaches nobody"
    );

    // The Cloud Run services: a collector is declared in modules/cloudrun
    // and runs only under a digest, and no environment names one. The gap
    // is written down rather than left to be discovered — with the reason,
    // which is the same rule the proxy had to satisfy first — and the note
    // must say both halves: what is declared and that no digest is pinned,
    // because a reader who finds the sidecar in the module and no caveat
    // will flip the gate.
    let gap = read("infrastructure/terraform/modules/observability/NOT-SCRAPED.md");
    assert!(
        gap.contains("cloud-run-gmp-sidecar")
            && gap.contains("collector_image_digest")
            && gap.contains("No digest is pinned"),
        "NOT-SCRAPED.md no longer records what the Cloud Run collector is, where it is declared, or that no digest names it"
    );
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        let pinned = tfvars.lines().any(|line| {
            line.trim_start()
                .starts_with("metrics_collector_image_digest")
        });
        assert!(
            !pinned,
            "{environment} pins a metrics collector digest that no reviewed line in \
             infrastructure/egress/vendored-images.txt has been mirrored and attested from; \
             a revision carrying it would be refused at admission"
        );
    }

    // And the gate stays closed until a scrape is a fact. No environment
    // flips it.
    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        let live = tfvars.lines().any(|line| {
            line.trim_start().starts_with("workload_metrics_exist") && line.contains("true")
        });
        assert!(
            !live,
            "{environment} sets workload_metrics_exist = true and nothing has been observed scraping a pod or a node"
        );
    }
}

#[test]
fn every_metric_name_the_platform_declares_is_one_something_records() {
    // The other half of the pair above, and the one the observability rule
    // states in as many words: "a registered constant nothing calls would
    // satisfy the acceptance test and still page nobody, so check the caller,
    // not the name."
    //
    // `qip_observability::metrics::names` carried **twenty-six** constants no
    // caller anywhere in the workspace referenced. That is not inert
    // inventory. A name in that module reads as a series this platform
    // publishes: an operator building a dashboard or a policy on
    // `qip_kill_switch_engaged_total` or `qip_agent_permission_denials_total`
    // — two of the twenty-six, and both second names for facts the kernel
    // already publishes under `qip_kill_switch_tripped` and
    // `qip_permission_denials_total` — would have queried a descriptor Cloud
    // Monitoring has never ingested, and got a chart that stays empty because
    // nothing is wrong.
    //
    // So the entry condition for this module is a caller. The twenty-one that
    // named facts the platform does not compute were deleted; the five that
    // named facts it computes and discarded are recorded in `Platform`.
    let declared = read("backend/crates/libs/qip-observability/src/metrics.rs");
    let names: Vec<String> = declared
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("pub const ")?;
            let ident = rest.split(':').next()?.trim();
            ident
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                .then(|| ident.to_string())
        })
        .collect();
    // Assert the premise before asserting anything about it: a parse that
    // found nothing would make every check below vacuously true, which is the
    // exact shape of test this repository has already been bitten by.
    assert!(
        names.len() > 30,
        "only {} metric name constant(s) were parsed out of metrics.rs; the scan is not reaching \
         them and the assertions below prove nothing",
        names.len()
    );

    // The names with no recording site and a reason, stated here rather than
    // left for a reader to rediscover. The exposition encoders have to be
    // proven against *some* series, and a fabricated name in that module would
    // be worse than one whose only caller is a test: it would read as a series
    // the platform publishes and be neither published nor explained.
    //
    // It was three. `PORTFOLIO_VALUE` and `PORTFOLIO_LEVERAGE` left the list
    // when `Platform::stage_act` began recording them from the same
    // `RiskState` the monitor ruled on, and the list did not shrink because
    // anybody remembered: the second assertion below failed and named them.
    // That is the whole reason this half exists — an allow-list nothing checks
    // rots into the same defect as the dead constants above, a published
    // series carrying a comment that says it is only a fixture.
    const FIXTURES_ONLY: [&str; 1] = ["EXECUTION_LATENCY_MS"];

    let sources: Vec<std::path::PathBuf> = files_with_extension("backend/crates", "rs")
        .into_iter()
        .filter(|path| !path.ends_with("qip-observability/src/metrics.rs"))
        .collect();
    assert!(
        sources.len() > 100,
        "only {} Rust source file(s) were found to search for callers",
        sources.len()
    );
    let corpus: String = sources
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .collect::<Vec<String>>()
        .join("\n");

    let mut uncalled: Vec<&str> = Vec::new();
    for name in &names {
        if FIXTURES_ONLY.contains(&name.as_str()) {
            continue;
        }
        if !corpus.contains(&format!("names::{name}")) {
            uncalled.push(name.as_str());
        }
    }
    assert!(
        uncalled.is_empty(),
        "these metric names are declared and nothing records them: {uncalled:?}. A name in \
         `names` reads as a series the platform publishes; delete it, or add the recording site \
         in the same change. If it is genuinely a test fixture, say so beside it and add it to \
         FIXTURES_ONLY, which is two edits and a reviewer who sees both."
    );

    // And the allow-list itself does not rot: an entry that gained a real
    // caller must leave, or the next reader will believe a published series is
    // only a fixture.
    for fixture in FIXTURES_ONLY {
        assert!(
            declared.contains(&format!("pub const {fixture}:")),
            "{fixture} is on the fixtures-only list and is no longer declared at all"
        );
        assert!(
            !production_records(&sources, fixture),
            "{fixture} is on the fixtures-only list and something outside a test now records it; \
             move it off the list, because a published series described as a fixture is the same \
             defect as a fixture described as a published series"
        );
    }
}

/// Whether any non-test source file records `name`.
///
/// "Non-test" is the crate's `src/` outside a `#[cfg(test)]` file and outside
/// `tests/`; a fixture proven only by an exposition test is the case this
/// distinguishes from a series the platform actually publishes.
fn production_records(sources: &[std::path::PathBuf], name: &str) -> bool {
    sources.iter().any(|path| {
        let is_test = path.components().any(|c| c.as_os_str() == "tests");
        // `critical_paths.rs` names the series each objective *reads*; its own
        // doc says "where nothing emits it yet, this is the name it must be
        // emitted under". Counting that mention as a recording site made a
        // fixtures-only series look published the moment an objective was
        // pointed at it, and an objective over a series nothing records is the
        // opposite of a recording site: it is a control that cannot fire.
        let names_a_source_series_only = path.ends_with("qip-observability/src/critical_paths.rs");
        !is_test
            && !names_a_source_series_only
            && std::fs::read_to_string(path)
                .is_ok_and(|text| text.contains(&format!("names::{name}")))
    })
}

// ---------------------------------------------------------------------------
// ARCH-070: the workload register
// ---------------------------------------------------------------------------

/// The machine-readable register of every workload the infrastructure
/// declares: who owns its state, what it speaks to, how it scales, and what
/// it does when a dependency is gone.
const WORKLOAD_REGISTER: &str = "infrastructure/workload-register.json";
const TERRAFORM_MODULES: &str = "infrastructure/terraform/modules";

/// The resource types that *are* a running workload rather than something a
/// workload uses: a service, a machine, a cluster, a serving endpoint. Each
/// is a type this tree already declares or once declared; a new kind of
/// runtime is added here in the change that introduces it, and until it is,
/// the root-level check below is what keeps one from arriving unregistered
/// by the side door.
///
/// The two single-machine types joined in W4.2, when the event-fabric broker
/// gained a machine and `modules/ledgerd` arrived: both are sole writers of a
/// chain and deliberately not instance groups, so a list that knew only
/// templates and groups would have let a single machine arrive unregistered.
const WORKLOAD_RESOURCES: [&str; 7] = [
    "google_cloud_run_v2_service",
    "google_compute_instance_template",
    "google_compute_instance_group_manager",
    "google_compute_instance",
    "google_compute_instance_from_template",
    "google_container_cluster",
    "google_vertex_ai_endpoint",
];

/// The scaling models an entry may name. Two of them are claims about a
/// Cloud Run service's instance bounds, which the manifests carry, so those
/// two are held to the manifests below and not taken on the register's word.
const SCALING_MODELS: [&str; 5] = [
    "request-scaled",
    "singleton",
    "fixed-per-cell",
    "managed-autopilot",
    "disabled",
];

/// Whether `text` declares a resource that is itself a running workload.
fn declares_a_workload(text: &str) -> bool {
    without_comments(text).lines().any(|line| {
        WORKLOAD_RESOURCES
            .iter()
            .any(|kind| line.starts_with(&format!("resource \"{kind}\" ")))
    })
}

/// The workload a `RunService` document deploys: its `metadata.name` with
/// the `qip-<env>-` prefix every manifest here carries removed.
fn run_service_workload(environment: &str, file: &str, document: &str) -> String {
    let prefix = format!("  name: qip-{environment}-");
    document
        .lines()
        .find_map(|line| line.strip_prefix(&prefix))
        .unwrap_or_else(|| {
            panic!("{file} holds a RunService not named qip-{environment}-<workload>")
        })
        .trim()
        .to_string()
}

/// Every workload the tree declares, with the file or directory that
/// declares it. Three sources, because a workload reaches this repository
/// three ways: an entry in the Cloud Run catalogue, a `RunService` manifest
/// (the portal and OpenObserve have one and no catalogue entry), and a
/// Terraform module that declares a machine, a cluster or an endpoint.
fn declared_workloads() -> BTreeMap<String, String> {
    let mut declared = BTreeMap::new();
    for (name, _) in catalogue_workloads() {
        declared.insert(name, CATALOGUE.to_string());
    }
    for environment in ENVIRONMENTS {
        for (file, document) in run_service_documents(environment) {
            let name = run_service_workload(environment, &file, &document);
            declared.entry(name).or_insert(file);
        }
    }
    let modules = repository_root().join(TERRAFORM_MODULES);
    for path in files_with_extension("infrastructure/terraform", "tf") {
        let text = std::fs::read_to_string(&path).expect("readable");
        if !declares_a_workload(&text) {
            continue;
        }
        let module = path
            .strip_prefix(&modules)
            .ok()
            .and_then(|inside| inside.components().next())
            .map(|component| component.as_os_str().to_string_lossy().to_string())
            .unwrap_or_else(|| {
                panic!(
                    "{} declares a workload resource outside {TERRAFORM_MODULES}; this walk \
                     names a workload by its module, so a root-level one has no name to be \
                     registered under. Move it into a module, or teach this walk its name",
                    path.display()
                )
            });
        declared
            .entry(module.clone())
            .or_insert(format!("{TERRAFORM_MODULES}/{module}"));
    }
    declared
}

/// A field of a register entry as trimmed text; empty when absent or not a
/// string, so one assertion covers "missing", "blank" and "the wrong type".
fn stated<'a>(entry: &'a serde_json::Value, field: &str) -> &'a str {
    entry[field].as_str().map_or("", str::trim)
}

#[test]
fn every_workload_the_infrastructure_declares_has_a_complete_entry_in_the_workload_register() {
    // v2.1 §27 (ARCH-070): every workload documents its state owner, its
    // upstream and downstream protocol, its scaling model and its degraded
    // mode. The failure this prevents is the one the catalogue could not see:
    // it recorded scaling and ingress for three Cloud Run entries, said
    // nothing about state or degradation, and left the execution node, the
    // control-plane cluster, the portal and OpenObserve out entirely — so
    // the workloads an incident is most likely to be about were the ones
    // with nothing written down.
    let declared = declared_workloads();
    // Premise: each of the three sources was actually reached. A walk that
    // found nothing would leave an empty register "complete".
    for (expected, source) in [
        ("api", "the Cloud Run catalogue"),
        ("portal", "a RunService manifest with no catalogue entry"),
        ("execution-node", "a Terraform module declaring a machine"),
    ] {
        assert!(
            declared.contains_key(expected),
            "the walk did not find `{expected}` through {source}; it is not reaching that \
             source, and every check below would pass on what is left: {declared:?}"
        );
    }

    let register: serde_json::Value =
        serde_json::from_str(&read(WORKLOAD_REGISTER)).expect("the register is JSON");
    let entries = register["workloads"]
        .as_array()
        .unwrap_or_else(|| panic!("{WORKLOAD_REGISTER} has no `workloads` list"));
    let mut registered: BTreeMap<String, &serde_json::Value> = BTreeMap::new();
    for entry in entries {
        let name = stated(entry, "workload").to_string();
        assert!(
            !name.is_empty(),
            "{WORKLOAD_REGISTER} has an entry with no `workload` name"
        );
        assert!(
            registered.insert(name.clone(), entry).is_none(),
            "{WORKLOAD_REGISTER} registers `{name}` twice; two entries for one workload are \
             two answers to who owns its state"
        );
    }

    for (name, source) in &declared {
        assert!(
            registered.contains_key(name),
            "{source} declares the workload `{name}` and {WORKLOAD_REGISTER} has no entry for \
             it. Add one stating its state owner, its upstream and downstream protocol, its \
             scaling model and its degraded mode"
        );
    }
    for name in registered.keys() {
        assert!(
            declared.contains_key(name),
            "{WORKLOAD_REGISTER} registers `{name}`, which nothing under infrastructure/ \
             declares; an entry for a workload that does not exist is documentation of nothing"
        );
    }

    for (name, entry) in &registered {
        for field in ["runtime", "declared_by", "state_owner", "degraded_mode"] {
            assert!(
                !stated(entry, field).is_empty(),
                "the register entry for `{name}` does not state its `{field}`"
            );
        }
        let declared_by = stated(entry, "declared_by");
        assert!(
            repository_root().join(declared_by).exists(),
            "the register entry for `{name}` says it is declared by {declared_by}, which does \
             not exist"
        );
        for direction in ["upstream", "downstream"] {
            let peers = entry[direction].as_array().map_or(&[][..], Vec::as_slice);
            assert!(
                !peers.is_empty(),
                "the register entry for `{name}` states no `{direction}`; a workload with \
                 none says so in an entry whose peer and protocol are `none`, so that silence \
                 is never mistaken for an answer"
            );
            for peer in peers {
                assert!(
                    !stated(peer, "peer").is_empty() && !stated(peer, "protocol").is_empty(),
                    "the register entry for `{name}` has an `{direction}` entry missing its \
                     peer or its protocol: {peer}"
                );
            }
        }
        let model = stated(&entry["scaling"], "model");
        assert!(
            SCALING_MODELS.contains(&model),
            "the register entry for `{name}` names the scaling model `{model}`, which is not \
             one of {SCALING_MODELS:?}"
        );
        assert!(
            !stated(&entry["scaling"], "detail").is_empty(),
            "the register entry for `{name}` names a scaling model and does not say why"
        );
    }

    // The two Cloud Run models are claims about instance bounds, and the
    // manifests are where the bounds live. Held to every environment's
    // manifest, so the register cannot call a service a singleton that a
    // reconciler would run four of.
    let mut on_cloud_run = BTreeSet::new();
    for environment in ENVIRONMENTS {
        for (file, document) in run_service_documents(environment) {
            let name = run_service_workload(environment, &file, &document);
            let bound = |key: &str| -> u64 {
                document
                    .lines()
                    .find_map(|line| line.trim().strip_prefix(key))
                    .and_then(|value| value.trim().parse().ok())
                    .unwrap_or_else(|| panic!("{file} carries no numeric `{key}`"))
            };
            let (floor, ceiling) = (bound("minInstanceCount:"), bound("maxInstanceCount:"));
            let expected = match (floor, ceiling) {
                (1, 1) => "singleton",
                (0, _) => "request-scaled",
                _ => panic!(
                    "{file} carries instance bounds {floor} to {ceiling}, which is neither a \
                     singleton nor scaled from zero; the register has no model for that, and \
                     one is added deliberately rather than inferred here"
                ),
            };
            assert_eq!(
                stated(&registered[&name]["scaling"], "model"),
                expected,
                "{file} runs `{name}` between {floor} and {ceiling} instances, and the \
                 register calls its scaling something else"
            );
            on_cloud_run.insert(name);
        }
    }
    assert!(
        on_cloud_run.len() >= 3,
        "only {} workloads had a manifest to hold their scaling model to; the walk is not \
         reaching the manifests",
        on_cloud_run.len()
    );
    for (name, entry) in &registered {
        let model = stated(&entry["scaling"], "model");
        assert!(
            on_cloud_run.contains(name) || !["singleton", "request-scaled"].contains(&model),
            "the register calls `{name}` {model}, which is a claim about a Cloud Run \
             service's instance bounds, and no RunService manifest exists to hold it to"
        );
    }
}

// --- OBS-020: application and control logs go to Cloud Logging --------------

/// Every `resource "<type>" "<name>" { … }` block in one Terraform file, as
/// `(type, name, body)`, comments stripped.
///
/// A block opens at a line beginning `resource "` and closes at the first
/// line that is exactly `}`. Brittle on purpose, like the catalogue scan
/// above: a reformatted module makes this return nothing, and every caller
/// asserts it found blocks before asserting anything about them.
fn terraform_resources(text: &str) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    let mut open: Option<(String, String, Vec<&str>)> = None;
    let stripped = without_comments(text);
    for line in stripped.lines() {
        if let Some((kind, name, body)) = open.as_mut() {
            if line == "}" {
                found.push((kind.clone(), name.clone(), body.join("\n")));
                open = None;
            } else {
                body.push(line);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("resource \"") {
            let mut parts = rest.split('"');
            let kind = parts.next().unwrap_or_default().to_string();
            let name = parts.nth(1).unwrap_or_default().to_string();
            open = Some((kind, name, Vec::new()));
        }
    }
    found
}

/// The quoted or bare value of `argument` in a resource body, trimmed.
fn terraform_argument(body: &str, argument: &str) -> Option<String> {
    body.lines().find_map(|line| {
        let (name, value) = line.trim().split_once('=')?;
        (name.trim() == argument).then(|| value.trim().to_string())
    })
}

/// The identity each module that creates a workload runs it as, and where.
/// `(file, the service accounts the file may declare, the member the grant
/// must name)`. The portal's identity is created in `modules/secrets` beside
/// the landing's and granted in the catalogue, so its row lists no accounts.
const WORKLOAD_LOG_WRITERS: [(&str, &[&str], &str); 3] = [
    (
        "infrastructure/terraform/modules/cloudrun/main.tf",
        &["workload"],
        "google_service_account.workload.email",
    ),
    (
        "infrastructure/terraform/modules/execution-node/main.tf",
        &["node"],
        "google_service_account.node.email",
    ),
    (
        "infrastructure/terraform/catalogue.tf",
        &[],
        "module.secrets.console_service_account_email",
    ),
];

#[test]
fn every_workload_identity_may_write_to_cloud_logging_in_its_own_project_and_no_sink_routes_logs_elsewhere()
 {
    // OBS-020, and until this test the placement was declared and unchecked:
    // the grants existed, `grep logWriter` over this crate found nothing, and
    // a refactor that dropped one would have produced a workload whose every
    // line was refused at the Logging API with nobody told — the failure the
    // catalogue's own comment calls "a workload nobody can operate".
    //
    // What is deliberately not claimed. The landing's identity holds no grant
    // of any kind, on purpose (`modules/secrets`: "an identity with a
    // credential it has no way to use is a standing grant with no purpose");
    // it is a static site and is not in the table above. And nothing here
    // shows a line arriving: no environment runs a workload under these
    // grants today.
    for (file, accounts, member) in WORKLOAD_LOG_WRITERS {
        let resources = terraform_resources(&read(file));
        let grants: Vec<&(String, String, String)> = resources
            .iter()
            .filter(|(kind, _, _)| kind == "google_project_iam_member")
            .collect();
        // The premise: the scan reads this file's grants at all.
        assert!(
            !grants.is_empty(),
            "{file}: no google_project_iam_member block was parsed, so nothing below is checked"
        );
        let declared: BTreeSet<&str> = resources
            .iter()
            .filter(|(kind, _, _)| kind == "google_service_account")
            .map(|(_, name, _)| name.as_str())
            .collect();
        assert_eq!(
            declared,
            accounts.iter().copied().collect::<BTreeSet<&str>>(),
            "{file} declares a different set of workload identities than this test covers; a new \
             identity needs its own log-writer grant and its own row here"
        );
        let writers: Vec<&&(String, String, String)> = grants
            .iter()
            .filter(|(_, _, body)| {
                terraform_argument(body, "role").as_deref() == Some("\"roles/logging.logWriter\"")
            })
            .collect();
        assert_eq!(
            writers.len(),
            1,
            "{file}: expected exactly one roles/logging.logWriter grant, found {}",
            writers.len()
        );
        let (_, name, body) = writers[0];
        assert_eq!(
            terraform_argument(body, "project").as_deref(),
            Some("var.project_id"),
            "{file}: `{name}` grants log writing somewhere other than the workload's own project"
        );
        assert_eq!(
            terraform_argument(body, "member"),
            Some(format!("\"serviceAccount:${{{member}}}\"")),
            "{file}: `{name}` does not grant log writing to the workload's own identity"
        );
    }

    // No sink routes logs anywhere but a Cloud Logging bucket. Zero sinks
    // exist today, so the premise is the scan itself: it reads the committed
    // tree and sees resources in it.
    let files: Vec<std::path::PathBuf> = files_with_extension("infrastructure/terraform", "tf")
        .into_iter()
        .filter(|path| !path.components().any(|c| c.as_os_str() == ".terraform"))
        .collect();
    assert!(
        files.len() > 20,
        "only {} Terraform file(s) were found to scan for sinks",
        files.len()
    );
    let mut scanned = 0usize;
    for path in &files {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        for (kind, name, body) in terraform_resources(&text) {
            scanned += 1;
            if kind.starts_with("google_logging_") && kind.ends_with("_sink") {
                let destination = terraform_argument(&body, "destination").unwrap_or_default();
                assert!(
                    destination.starts_with("\"logging.googleapis.com/"),
                    "{}: sink `{name}` routes logs to {destination}; application and control \
                     logs go to Cloud Logging buckets and nowhere else (OBS-020)",
                    path.display()
                );
            }
        }
    }
    assert!(
        scanned > 50,
        "only {scanned} resource block(s) were parsed out of the Terraform tree; the sink scan \
         is not reading it"
    );
}

/// The four deployed composition roots, and where each builds its telemetry.
const DEPLOYED_TELEMETRY_ROOTS: [&str; 4] = [
    "backend/crates/apps/qip-api/src/main.rs",
    "backend/crates/apps/qip-fastbrain/src/main.rs",
    "backend/crates/apps/qip-deepbrain/src/main.rs",
    "backend/crates/apps/qip-edge-node/src/lib.rs",
];

#[test]
fn every_deployed_process_echoes_its_structured_log_to_stderr_and_no_drain_ships_logs_elsewhere() {
    // The other half of OBS-020. A log-writer grant is no use to a record
    // that never leaves the process: the structured logger kept its records
    // in memory unless echo was on, and no root turned it on. Each root now
    // builds its telemetry with `Telemetry::foreground`, whose echo is proven
    // in `qip-observability/tests/telemetry.rs`.
    for root in DEPLOYED_TELEMETRY_ROOTS {
        let text = read(root);
        assert!(
            text.contains("= Telemetry::foreground(\"qip-"),
            "{root} no longer builds its telemetry with Telemetry::foreground, so its structured \
             log records stay in process memory"
        );
        assert!(
            !text.contains("= Telemetry::new("),
            "{root} builds a second, silent telemetry surface beside the echoing one"
        );
    }

    // And nothing ships application logs to a second store. The in-tree
    // drains post metrics and traces; ADR 0028 says logs go to OpenObserve
    // too, and which store is authoritative for logs is undecided. A drain
    // that began posting logs would decide it by accident, so the day one
    // does, this fails and the decision is made in a record first.
    //
    // One drain since ADR 0156 §5: the roots' `openobserve.rs` are thin modules
    // over `qip-telemetry-drain`, so the endpoint set is read from its single
    // definition, and each root is held to define no endpoint of its own.
    for root in [
        "qip-api",
        "qip-fastbrain",
        "qip-deepbrain",
        "qip-fabricd",
        "qip-ledgerd",
    ] {
        let thin = read(&format!("backend/crates/apps/{root}/src/openobserve.rs"));
        assert!(
            thin.contains("qip_telemetry_drain") && !thin.contains("with_path("),
            "{root}'s openobserve.rs defines endpoints of its own or no longer builds on the \
             shared drain"
        );
    }
    {
        let drain = "backend/crates/services/qip-telemetry-drain/src/lib.rs";
        let text = read(drain);
        // Every endpoint the drain builds, by the one form it builds them in.
        // The whole set is compared, so the premise — that the scan finds the
        // two it should — and the prohibition are one assertion: ADR 0028's
        // `/api/{org}/v1/logs`, or any other third path, fails it.
        let endpoints: BTreeSet<&str> = text
            .split("with_path(&format!(\"/api/{}/")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .collect();
        assert_eq!(
            endpoints,
            BTreeSet::from(["traces", "v1/metrics"]),
            "{drain} posts to a different set of endpoints than metrics and traces; a log \
             endpoint here would send application logs to a store other than Cloud Logging \
             (OBS-020)"
        );
    }
}

// --- OBS-026: flow logs on every subnet, request logs on every backend ------

/// The body of the first `<name> { … }` block nested in a resource body.
///
/// Closes at the first line that is only a closing brace, which is right for
/// the flat blocks this is used on (`log_config`) and would be wrong for one
/// that nests another; the callers assert on arguments inside it, so a block
/// cut short fails rather than passes.
fn nested_block(body: &str, name: &str) -> Option<String> {
    let mut lines = body.lines();
    lines.find(|line| line.trim() == format!("{name} {{"))?;
    Some(
        lines
            .take_while(|line| line.trim() != "}")
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

#[test]
fn every_subnet_keeps_flow_logs_and_every_load_balancer_backend_logs_its_requests() {
    // Two of OBS-026's four instruments, held for every resource of the kind
    // rather than for the ones somebody remembered: the plan "enables flow
    // logs on the subnets that carry Reflex, Fabric and mesh traffic … and
    // enables logging on every load balancer". Both were true and unchecked,
    // so a subnet added for a new plane without a `log_config` would have
    // been a network path nothing could reconstruct after an incident, and
    // nothing would have said so.
    //
    // Not claimed: Connectivity Tests, which this tree declares none of, and
    // Interconnect or VPN metrics, whose module is gated off everywhere.
    let files: Vec<std::path::PathBuf> = files_with_extension("infrastructure/terraform", "tf")
        .into_iter()
        .filter(|path| !path.components().any(|c| c.as_os_str() == ".terraform"))
        .collect();
    let mut subnets = 0usize;
    let mut backends = 0usize;
    for path in &files {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        for (kind, name, body) in terraform_resources(&text) {
            let log_config = nested_block(&body, "log_config");
            match kind.as_str() {
                "google_compute_subnetwork" => {
                    subnets += 1;
                    let sampling = log_config
                        .as_deref()
                        .and_then(|block| terraform_argument(block, "flow_sampling"))
                        .and_then(|value| value.parse::<f64>().ok());
                    assert!(
                        sampling.is_some_and(|rate| rate > 0.0),
                        "{}: subnet `{name}` keeps no flow logs (log_config.flow_sampling is \
                         {sampling:?}); every subnet records what talked to what (OBS-026)",
                        path.display()
                    );
                }
                "google_compute_backend_service" | "google_compute_region_backend_service" => {
                    backends += 1;
                    let enabled = log_config
                        .as_deref()
                        .and_then(|block| terraform_argument(block, "enable"));
                    assert_eq!(
                        enabled.as_deref(),
                        Some("true"),
                        "{}: load-balancer backend `{name}` does not log its requests \
                         (OBS-026)",
                        path.display()
                    );
                }
                _ => {}
            }
        }
    }
    // The premise: both kinds exist and the scan saw them. Four subnets and
    // two backends on the day this was written; a floor, so adding one does
    // not fail this, and removing the scan's ability to see any does.
    assert!(
        subnets >= 4 && backends >= 2,
        "the scan found {subnets} subnet(s) and {backends} load-balancer backend(s); it is not \
         reading the modules that declare them"
    );
}

// --- API-009: service inventory for Cloud Run workloads ------

#[test]
fn service_inventory_records_statelessness_role_and_cold_start_budgets() {
    // Blueprint API-009 states: "The service inventory records, for every
    // Cloud Run service, that it is stateless, what role it serves (webhook,
    // control API or other) and the cold-start/latency budget it was accepted
    // against."
    //
    // This test verifies the inventory document exists at the expected path
    // and contains the required sections for each Cloud Run service:
    // statelessness classification, role description, and cold-start/latency budgets.

    let inventory_content = read("docs/archive/api-service-inventory.md");

    // Verify the three Cloud Run services are documented
    let required_services = vec!["qip-api", "qip-fastbrain", "qip-deepbrain"];
    for service in required_services {
        assert!(
            inventory_content.contains(service),
            "Service '{}' not found in inventory; required for API-009",
            service
        );
    }

    // Verify each section has the required fields: Role, Statelessness,
    // Cold-Start Budget, Latency Budget
    let required_fields = vec![
        "Role",
        "Statelessness",
        "Cold-Start Budget",
        "Latency Budget",
    ];
    for field in required_fields {
        assert!(
            inventory_content.contains(field),
            "Field '{}' missing from inventory; required for API-009 verification",
            field
        );
    }

    // Verify the inventory has a verification section confirming API-009 compliance
    assert!(
        inventory_content.contains("API-009") && inventory_content.contains("Compliance"),
        "Inventory missing verification section for API-009"
    );
}

// --- API-010: venue execution never runs on Cloud Run ------

#[test]
fn no_cloud_run_workload_is_qip_edge_node() {
    // Blueprint API-010 states "No venue-execution path is placed on Cloud
    // Run." In this platform, venue execution means the simulated venue
    // (qip-edge-node's role on the execution-node). The verification is:
    // "No Cloud Run service in the plan runs the edge-node/Reflex execution
    // binary. Venue execution resolves only to the execution-node Compute
    // Engine module."
    //
    // This test asserts that the Cloud Run catalogue does not list
    // qip-edge-node. The execution-node's own reference to qip-edge-node is
    // held separately, in Terraform modules and infrastructure tests.
    let workloads = catalogue_workloads();
    for (name, _) in workloads {
        assert!(
            name != "qip-edge-node",
            "qip-edge-node is in the Cloud Run catalogue, but API-010 forbids venue execution \
             on Cloud Run; qip-edge-node runs only on the execution-node Compute Engine module"
        );
    }
}

/// R12-OBS-9140 (ADR 0156 §5). The OTLP exporter is defined in exactly one file
/// in the workspace, and no deployment manifest points any process at a
/// collector.
///
/// This replaces a test that pinned three ~780-line copies of the drain
/// byte-identical. The property that test held, that the exporters could not
/// drift, is now structural: there is one definition, in `qip-telemetry-drain`,
/// and a second one anywhere — an app growing its own copy again, a test
/// defining a stand-in — fails here by name. The credential refusals that a
/// drifted copy would have skipped (an empty value, an embedded line break)
/// live in that one place.
///
/// The second half holds ADR 0156 §5.4: `QIP_OPENOBSERVE_URL` is set by no
/// catalogue entry, no Config Connector manifest and no node startup script,
/// because no collector is vendored or attested, the egress bootstrap has no
/// listener for one and ingestion is unproven. The premise is that the
/// walk reached manifests, so an empty walk cannot pass.
///
/// Mutation: restore a `pub fn export_once(` in one app (the old copy). The
/// single-definition scan names both files and fails.
#[test]
fn the_otlp_exporter_is_defined_in_exactly_one_file_and_no_manifest_sets_a_collector_url() {
    let definitions: Vec<String> = files_with_extension("backend/crates", "rs")
        .iter()
        .filter_map(|path| {
            let text = std::fs::read_to_string(path).ok()?;
            text.lines()
                .any(|line| {
                    let line = line.trim_start();
                    !line.starts_with("//")
                        && (line.starts_with("pub fn export_once(")
                            || line.starts_with("fn export_once("))
                })
                .then(|| {
                    path.strip_prefix(repository_root())
                        .unwrap_or(path)
                        .to_string_lossy()
                        .to_string()
                })
        })
        .collect();
    assert_eq!(
        definitions,
        vec!["backend/crates/services/qip-telemetry-drain/src/lib.rs".to_string()],
        "the OTLP exporter must be defined once, in qip-telemetry-drain; found {definitions:?}"
    );

    // Every manifest the deployment is built from.
    let mut manifests: Vec<(String, String)> = Vec::new();
    for (relative, extension) in [
        ("infrastructure/gitops", "yaml"),
        ("infrastructure/terraform", "tf"),
        ("infrastructure/terraform", "tftpl"),
    ] {
        for path in files_with_extension(relative, extension) {
            if let Ok(text) = std::fs::read_to_string(&path) {
                manifests.push((path.to_string_lossy().to_string(), text));
            }
        }
    }
    assert!(
        manifests.len() >= 20 && manifests.iter().any(|(p, _)| p.ends_with("catalogue.tf")),
        "only {} manifests were read; the walk is not reaching the deployment",
        manifests.len()
    );
    for (path, text) in &manifests {
        for (number, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') {
                continue;
            }
            let assigns = trimmed.starts_with("QIP_OPENOBSERVE_URL =")
                || trimmed.starts_with("QIP_OPENOBSERVE_URL=")
                || trimmed == "name: QIP_OPENOBSERVE_URL"
                || trimmed.starts_with("- name: QIP_OPENOBSERVE_URL")
                || trimmed.starts_with("\"QIP_OPENOBSERVE_URL\"");
            assert!(
                !assigns,
                "{path}:{} points a process at a collector (`{trimmed}`). No collector is \
                 vendored or attested and the egress bootstrap has no listener for one \
                 (ADR 0156 5.4); the variable stays unset until a record says otherwise",
                number + 1
            );
        }
    }
}

/// The scout bucket's environment variable (R12-DATA-8014, decision 33.101):
/// the catalogue names the scout bucket only in test, where decision 33.101
/// places the scout job, and the test deep brain RunService carries that value
/// with the catalogue's bucket formula. The binary must read the variable the
/// manifest sets, or the value would be a control that does nothing.
///
/// Mutations: remove `QIP_SCOUT_BUCKET` from the test manifest (the set
/// assertion fails); remove the `local.deepbrain_scout` arm (the catalogue
/// assertion fails); drop `QIP_GCP_ENDPOINT` from the arm or the manifest (the
/// reader would refuse to start); delete its literal read in `scout_records.rs`
/// (the read assertion fails).
#[test]
fn the_scout_bucket_is_set_on_test_where_the_scout_job_runs() {
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        catalogue.contains("deepbrain_scout = var.environment == \"test\" ? {"),
        "catalogue does not gate the scout bucket to test"
    );
    assert!(
        catalogue.contains("bucket = \"qip-scout-${var.environment}-records-${var.region}\""),
        "catalogue does not compute the scout bucket name as the scout module does"
    );
    let opening = "local.deepbrain_scout == null ? {} : {";
    let at = catalogue
        .find(opening)
        .unwrap_or_else(|| panic!("catalogue renders no scout env arm"));
    let arm = &catalogue[at..at
        + catalogue[at..]
            .find("\n        },")
            .expect("the arm closes")];
    assert!(
        arm.contains("QIP_SCOUT_BUCKET        = local.deepbrain_scout.bucket"),
        "the deep brain's env arm does not set QIP_SCOUT_BUCKET: {arm}"
    );
    assert!(
        arm.contains("QIP_GCP_ENDPOINT        = local.gcp_endpoint")
            && arm.contains("QIP_GCP_METADATA_SERVER = \"1\""),
        "the scout arm names a bucket the reader cannot reach: {arm}"
    );
    let test_manifest = read(&format!("{GITOPS_ENVS}/test/deepbrain.yaml"));
    for entry in [
        "- name: QIP_SCOUT_BUCKET\n        value: qip-scout-test-records-europe-west2",
        "- name: QIP_GCP_ENDPOINT\n        value: http://127.0.0.1:9101",
        "- name: QIP_GCP_METADATA_SERVER\n        value: '1'",
    ] {
        assert!(
            test_manifest.contains(entry),
            "the test deep brain manifest does not set {entry}"
        );
    }
    let dev_manifest = read(&format!("{GITOPS_ENVS}/dev/deepbrain.yaml"));
    assert!(
        !dev_manifest.contains("QIP_SCOUT_BUCKET"),
        "dev names the scout bucket; the scout job runs in test alone"
    );
    let constants = variables_by_constant();
    let deep = variables_read_by("qip-deepbrain", &constants);
    assert!(
        deep.literal.contains("QIP_SCOUT_BUCKET"),
        "qip-deepbrain does not read QIP_SCOUT_BUCKET; the manifest value would be set \
         but read by nothing: {:?}",
        deep.literal
    );
}

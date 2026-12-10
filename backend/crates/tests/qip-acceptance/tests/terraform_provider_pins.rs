//! Every Google provider the Terraform declares is held to the platform's one
//! range, and every committed lock pins what the root lock pins.
//!
//! The rule is stated once, in `.claude/rules/domains/infrastructure.md`:
//! Terraform 1.9.8 and `hashicorp/google ~> 6.12`. Nothing checked it. Two
//! modules, `gitops-gateway` and `secrets`, declared `hashicorp/google-beta`
//! with no `version` at all, so `terraform init` in either takes the newest
//! release of every major. That is not hypothetical: on 2026-12-06 a lane ran
//! `terraform init` in `modules/gitops-gateway` and committed the lock it
//! wrote, which pinned google-beta **8.12.0** — two majors past the 6.50.0
//! the root lock and every other module lock pin — and the module's own
//! `terraform test` then ran against a provider no deployment uses. A major
//! bump of a provider renames and removes arguments; a test that passes on
//! 8.x says nothing about a plan on 6.x.
//!
//! Two properties, each with a fixture proving the scanner finds the defect,
//! because a scan proven only by the tree it reads passes forever once the
//! parser stops parsing:
//!
//! 1. Every `required_providers` entry whose source is `hashicorp/google` or
//!    `hashicorp/google-beta` states `version = "~> 6.12"`, read with
//!    comments removed, so a commented-out constraint is no constraint. A
//!    `.tf.json` file that declares providers is refused outright: this scan
//!    reads HCL, and a JSON declaration would be a way around it.
//! 2. Every committed `.terraform.lock.hcl` pins each Google provider at the
//!    version the root lock pins, and the root's pin is inside the range.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::repository_root;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The provider sources the platform admits, and the one range they take.
const GOOGLE_SOURCES: [&str; 2] = ["hashicorp/google", "hashicorp/google-beta"];
const RANGE: &str = "~> 6.12";

/// Every file under `dir` whose name ends with `suffix`, skipping the
/// `.terraform` directories `terraform init` writes (never committed, and
/// holding provider schemas this scan has no business reading).
fn files_ending(dir: &Path, suffix: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_string();
        if path.is_dir() {
            if name != ".terraform" {
                files_ending(&path, suffix, out);
            }
        } else if name.ends_with(suffix) {
            out.push(path);
        }
    }
}

/// The text with `#` and `//` line comments and `/* */` block comments
/// removed, leaving quoted strings intact.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let (mut i, mut in_string, mut in_block) = (0, false, false);
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if in_block {
            if c == '*' && next == Some('/') {
                in_block = false;
                i += 2;
            } else {
                if c == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            continue;
        }
        if in_string {
            out.push(c);
            if c == '\\' {
                if let Some(n) = next {
                    out.push(n);
                    i += 1;
                }
            } else if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match (c, next) {
            ('"', _) => {
                in_string = true;
                out.push(c);
                i += 1;
            }
            ('#', _) | ('/', Some('/')) => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                in_block = true;
                i += 2;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The body between the brace that opens at or after `from` and its match.
fn braced(text: &str, from: usize) -> Option<(usize, &str)> {
    let open = from + text[from..].find('{')?;
    let mut depth = 0usize;
    for (offset, c) in text[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    let close = open + offset;
                    return Some((close, &text[open + 1..close]));
                }
            }
            _ => {}
        }
    }
    None
}

/// `key = "value"` with the quotes removed, or `None` for any other shape.
fn assignment(fragment: &str) -> Option<(String, String)> {
    let (key, value) = fragment.split_once('=')?;
    let value = value.trim();
    let unquoted = value.strip_prefix('"')?.strip_suffix('"')?;
    Some((key.trim().to_string(), unquoted.to_string()))
}

/// One provider requirement: its local name, source and version, as
/// declared. The legacy shorthand `google = "~> 6.12"` names
/// `hashicorp/<name>` as its source.
#[derive(Debug, PartialEq, Eq)]
struct Requirement {
    name: String,
    source: Option<String>,
    version: Option<String>,
}

/// Every provider requirement in every `required_providers` block of `text`,
/// read with comments removed.
fn requirements(text: &str) -> Vec<Requirement> {
    let text = without_comments(text);
    let mut found = Vec::new();
    let mut cursor = 0;
    while let Some(at) = text[cursor..].find("required_providers") {
        let start = cursor + at + "required_providers".len();
        let Some((close, body)) = braced(&text, start) else {
            break;
        };
        let mut inner = 0;
        while inner < body.len() {
            let rest = &body[inner..];
            let Some(eq) = rest.find('=') else { break };
            let name = rest[..eq].trim().to_string();
            let after = rest[eq + 1..].trim_start();
            let consumed = inner + eq + 1 + (rest[eq + 1..].len() - after.len());
            if after.starts_with('{') {
                let Some((entry_close, entry)) = braced(body, consumed) else {
                    break;
                };
                let mut requirement = Requirement {
                    name: name.clone(),
                    source: None,
                    version: None,
                };
                for fragment in entry.split(['\n', ',']) {
                    match assignment(fragment) {
                        Some((key, value)) if key == "source" => requirement.source = Some(value),
                        Some((key, value)) if key == "version" => requirement.version = Some(value),
                        _ => {}
                    }
                }
                found.push(requirement);
                inner = entry_close + 1;
            } else {
                let line_end = after.find('\n').unwrap_or(after.len());
                if let Some((_, version)) = assignment(&format!("x = {}", &after[..line_end])) {
                    found.push(Requirement {
                        source: Some(format!("hashicorp/{name}")),
                        name,
                        version: Some(version),
                    });
                }
                inner = consumed + line_end;
            }
        }
        cursor = close + 1;
    }
    found
}

/// The requirements among `found` that name a Google source and do not state
/// the platform's range, each described for a failure message.
fn unpinned(found: &[Requirement]) -> Vec<String> {
    found
        .iter()
        .filter(|r| {
            r.source
                .as_deref()
                .is_some_and(|s| GOOGLE_SOURCES.contains(&s))
        })
        .filter(|r| r.version.as_deref() != Some(RANGE))
        .map(|r| {
            format!(
                "{} ({}) takes {:?}",
                r.name,
                r.source.as_deref().unwrap_or_default(),
                r.version
            )
        })
        .collect()
}

/// Provider address to pinned version, for every block of a lock file.
fn lock_pins(text: &str) -> BTreeMap<String, String> {
    let mut pins = BTreeMap::new();
    let mut cursor = 0;
    while let Some(at) = text[cursor..].find("provider \"") {
        let start = cursor + at + "provider \"".len();
        let Some(end) = text[start..].find('"') else {
            break;
        };
        let address = text[start..start + end].to_string();
        let Some((close, body)) = braced(text, start + end) else {
            break;
        };
        if let Some(version) = body
            .lines()
            .filter_map(assignment)
            .find(|(key, _)| key == "version")
            .map(|(_, v)| v)
        {
            pins.insert(address, version);
        }
        cursor = close + 1;
    }
    pins
}

/// Whether `version` satisfies `~> 6.12`: major 6, minor at least 12.
fn inside_range(version: &str) -> bool {
    let mut parts = version.split('.').map(|p| p.parse::<u64>().ok());
    matches!(
        (parts.next(), parts.next()),
        (Some(Some(6)), Some(Some(minor))) if minor >= 12
    )
}

#[test]
fn every_google_provider_the_terraform_declares_takes_the_platforms_one_range() {
    let root = repository_root().join("infrastructure");
    let mut tf = Vec::new();
    files_ending(&root, ".tf", &mut tf);
    let mut google_requirements = 0;
    let mut defects = Vec::new();
    for path in &tf {
        let text = std::fs::read_to_string(path).expect("readable");
        let found = requirements(&text);
        google_requirements += found
            .iter()
            .filter(|r| {
                r.source
                    .as_deref()
                    .is_some_and(|s| GOOGLE_SOURCES.contains(&s))
            })
            .count();
        for defect in unpinned(&found) {
            defects.push(format!("{}: {defect}", path.display()));
        }
    }
    // The premise: the scan reached the declarations. The root and five
    // modules declare google-beta on 2026-12-10, and more declare google; a
    // parser that silently stopped finding entries would pass the property.
    assert!(
        google_requirements >= 12,
        "only {google_requirements} Google provider requirements found under infrastructure/; \
         the scan is not reading required_providers"
    );
    assert!(
        defects.is_empty(),
        "Google providers declared outside {RANGE}, so `terraform init` takes whatever \
         release is newest: {defects:#?}"
    );

    let mut json = Vec::new();
    files_ending(&root, ".tf.json", &mut json);
    let declaring: Vec<_> = json
        .iter()
        .filter(|p| {
            std::fs::read_to_string(p)
                .expect("readable")
                .contains("required_providers")
        })
        .collect();
    assert!(
        declaring.is_empty(),
        "{declaring:?} declare providers in JSON, which this guard does not read; declare \
         them in a .tf file"
    );
}

/// Whether `text`, read with comments removed, declares a `google_*`
/// resource or data source, and so plans against the Google provider
/// whether or not it says which release.
fn uses_google(text: &str) -> bool {
    let text = without_comments(text);
    text.lines().any(|line| {
        let line = line.trim_start();
        ["resource", "data"].iter().any(|kind| {
            line.strip_prefix(kind)
                .map(str::trim_start)
                .is_some_and(|rest| rest.starts_with("\"google_"))
        })
    })
}

#[test]
fn every_directory_that_plans_google_resources_declares_the_provider_and_its_range() {
    // `modules/identity` declared `google_identity_platform_config` and no
    // `terraform` block at all. Terraform then implies `hashicorp/google`
    // with no constraint, which the per-entry scan above cannot see because
    // there is no entry, and its committed lock had taken google 8.0.0.
    let root = repository_root().join("infrastructure");
    let mut tf = Vec::new();
    files_ending(&root, ".tf", &mut tf);
    let mut by_directory: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for path in tf {
        let directory = path.parent().expect("a file has a directory").to_path_buf();
        by_directory.entry(directory).or_default().push(path);
    }
    let mut planning = 0;
    let mut undeclared = Vec::new();
    for (directory, files) in &by_directory {
        let texts: Vec<String> = files
            .iter()
            .map(|f| std::fs::read_to_string(f).expect("readable"))
            .collect();
        if !texts.iter().any(|t| uses_google(t)) {
            continue;
        }
        planning += 1;
        let declared = texts.iter().flat_map(|t| requirements(t)).any(|r| {
            r.source.as_deref() == Some("hashicorp/google") && r.version.as_deref() == Some(RANGE)
        });
        if !declared {
            undeclared.push(directory.display().to_string());
        }
    }
    // The premise: the root and its modules plan Google resources, so a walk
    // that found fewer than a handful of directories is not reading them.
    assert!(
        planning >= 10,
        "only {planning} directories plan google_* resources; the scan is not reading them"
    );
    assert!(
        undeclared.is_empty(),
        "directories plan google_* resources without declaring hashicorp/google {RANGE}, \
         so the provider is implied and unconstrained: {undeclared:#?}"
    );
}

#[test]
fn the_usage_scan_reads_resources_and_data_sources_and_not_comments() {
    assert!(uses_google("resource \"google_kms_key_ring\" \"r\" {}\n"));
    assert!(uses_google("  data   \"google_project\" \"p\" {}\n"));
    assert!(!uses_google(
        "# resource \"google_kms_key_ring\" \"r\" {}\n"
    ));
    // A block comment opens on its own line, so only comment removal keeps
    // the resource line inside it from reading as live.
    assert!(!uses_google(
        "/*\nresource \"google_kms_key_ring\" \"r\" {}\n*/\n"
    ));
    assert!(!uses_google("resource \"random_id\" \"r\" {}\n"));
}

#[test]
fn every_committed_lock_pins_the_google_providers_the_root_lock_pins() {
    let infrastructure = repository_root().join("infrastructure");
    let root_lock = infrastructure.join("terraform/.terraform.lock.hcl");
    let root_pins = lock_pins(&std::fs::read_to_string(&root_lock).expect("the root lock"));
    for source in GOOGLE_SOURCES {
        let address = format!("registry.terraform.io/{source}");
        let pinned = root_pins
            .get(&address)
            .unwrap_or_else(|| panic!("the root lock pins no {address}"));
        assert!(
            inside_range(pinned),
            "the root lock pins {address} at {pinned}, outside {RANGE}"
        );
    }

    let mut locks = Vec::new();
    files_ending(&infrastructure, ".terraform.lock.hcl", &mut locks);
    // The premise: more than the root lock was read.
    assert!(
        locks.len() >= 10,
        "only {} lock files found; the walk is not reaching the modules",
        locks.len()
    );
    let mut drift = Vec::new();
    for lock in &locks {
        let pins = lock_pins(&std::fs::read_to_string(lock).expect("readable"));
        for source in GOOGLE_SOURCES {
            let address = format!("registry.terraform.io/{source}");
            if let (Some(here), Some(root)) = (pins.get(&address), root_pins.get(&address))
                && here != root
            {
                drift.push(format!(
                    "{} pins {address} {here}; the root pins {root}",
                    lock.display()
                ));
            }
        }
    }
    assert!(
        drift.is_empty(),
        "module locks that test against a provider no deployment uses: {drift:#?}"
    );
}

#[test]
fn the_requirement_scan_finds_a_missing_a_commented_and_a_one_line_constraint() {
    // The fixture carries each defect this guard exists to refuse, beside one
    // well-formed entry it must accept, so a parser that stopped parsing
    // fails here rather than passing over the tree.
    let fixture = r#"
terraform {
  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 6.12"
    }
    google-beta = {
      source = "hashicorp/google-beta"
      # version = "~> 6.12"
    }
    other = { source = "hashicorp/google", version = ">= 6.0" }
    legacy = "~> 8.0"
    annotated = {
      source  = "hashicorp/google"
      version = "~> 6.12" // the platform's one range
    }
    /* retired = { source = "hashicorp/google", version = ">= 1.0" } */
  }
}
"#;
    // `annotated` and `retired` are the two shapes only comment removal
    // reads correctly: a trailing comment that would otherwise make a pinned
    // range unparseable, and a commented-out entry that would otherwise be
    // read as a live one with the wrong range.
    let found = requirements(fixture);
    assert_eq!(found.len(), 5, "every live entry is read: {found:#?}");
    let defects = unpinned(&found);
    assert_eq!(
        defects.len(),
        2,
        "the commented-out and the one-line wrong range are refused, the \
         well-formed entries and the non-Google shorthand are not: {defects:#?}"
    );
    assert!(defects.iter().any(|d| d.starts_with("google-beta ")));
    assert!(defects.iter().any(|d| d.starts_with("other ")));
}

#[test]
fn the_lock_scan_reads_each_providers_pinned_version() {
    let fixture = r#"
provider "registry.terraform.io/hashicorp/google" {
  version     = "6.50.0"
  constraints = "~> 6.12"
  hashes = ["h1:x="]
}

provider "registry.terraform.io/hashicorp/google-beta" {
  version = "8.12.0"
  hashes = ["h1:y="]
}
"#;
    let pins = lock_pins(fixture);
    assert_eq!(
        pins.get("registry.terraform.io/hashicorp/google-beta")
            .map(String::as_str),
        Some("8.12.0")
    );
    assert_eq!(
        pins.get("registry.terraform.io/hashicorp/google")
            .map(String::as_str),
        Some("6.50.0")
    );
    assert!(inside_range("6.50.0"));
    assert!(!inside_range("8.12.0"));
    assert!(!inside_range("6.11.0"));
}

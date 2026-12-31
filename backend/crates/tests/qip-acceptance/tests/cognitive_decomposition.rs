//! R12-ARCH-9012: the intelligence platform is decomposed into independently
//! scalable services, and the decomposition is the three central brains.
//!
//! The requirement's check is an inspection: "each named cognitive service is
//! a separately deployable binary with its own scaling settings". The named
//! services are `qip-api`, `qip-fastbrain` and `qip-deepbrain`, composed over
//! `qip-kernel` (the decision record is the ADR drafted in
//! `docs/blueprint/lanes/wave1204-B132-adr-specialist-brain-decomposition.md`
//! and numbered by the orchestrator; decision 33.13). This suite is what makes
//! the inspection repeatable and what makes a *fourth* split a reviewed
//! change rather than an unnoticed one: the catalogue's binary set must equal
//! the three, so a new central service that is not in an ADR fails here.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeSet;
use std::fs;

const BRAINS: [&str; 3] = ["api", "fastbrain", "deepbrain"];

fn read(relative: &str) -> String {
    let path = qip_acceptance::repository_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Every `binary` key in `text` (comments excluded) as `(key position found, value)`:
/// the value is `Some(name)` when the key is followed by `=` or `:` and a quoted
/// literal, `None` when it is followed by anything else (`binary = var.x`).
/// It scans the text rather than splitting a line on the first `=`, so
/// `binary="x"`, `"binary" = "x"` and a one-line map `{ binary = "x", ... }`
/// are all seen; the line form this replaced saw only `binary = "x"` alone on
/// a line and would have counted a split service declared another way as no
/// service at all.
fn binary_keys(text: &str) -> Vec<Option<String>> {
    let code: String = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#') && !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    let bytes = code.as_bytes();
    let word = |i: usize| bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_';
    let mut out = Vec::new();
    for (at, _) in code.match_indices("binary") {
        let end = at + "binary".len();
        let before_ok = at == 0 || !word(at - 1);
        let after_ok = end >= bytes.len() || !word(end);
        if !(before_ok && after_ok) {
            continue;
        }
        let mut rest = code[end..].trim_start_matches('"').trim_start();
        let Some(r) = rest.strip_prefix('=').or_else(|| rest.strip_prefix(':')) else {
            continue; // `binary` in prose, not a key
        };
        rest = r.trim_start();
        out.push(
            rest.strip_prefix('"')
                .and_then(|r| r.split('"').next())
                .map(str::to_string),
        );
    }
    out
}

/// The `binary = "qip-..."` names the catalogue declares, comments excluded.
fn catalogue_binaries() -> BTreeSet<String> {
    binary_keys(&read("infrastructure/terraform/catalogue.tf"))
        .into_iter()
        .map(|v| v.expect("a `binary` key whose value is not a string literal cannot be counted"))
        .collect()
}

/// An integer field read from a RunService manifest line such as `  maxInstanceCount: 3`.
fn field(manifest: &str, name: &str) -> Option<u32> {
    manifest.lines().find_map(|l| {
        l.trim()
            .strip_prefix(&format!("{name}:"))?
            .trim()
            .parse()
            .ok()
    })
}

#[test]
fn the_catalogues_central_binaries_are_exactly_the_three_brains() {
    let found = catalogue_binaries();
    let expected: BTreeSet<String> = BRAINS.iter().map(|b| format!("qip-{b}")).collect();
    assert!(
        !found.is_empty(),
        "premise: the catalogue was read and declares binaries"
    );
    assert_eq!(
        found, expected,
        "a central service was added or removed without the ADR that decomposition decision 33.13 says a split requires"
    );
}

#[test]
fn each_brain_is_its_own_binary_crate_composed_over_the_kernel() {
    for brain in BRAINS {
        let manifest = read(&format!("backend/crates/apps/qip-{brain}/Cargo.toml"));
        assert!(
            manifest.contains("[[bin]]"),
            "qip-{brain} declares no binary of its own"
        );
        assert!(
            manifest
                .lines()
                .any(|l| l.trim_start().starts_with("qip-kernel")),
            "qip-{brain} is not composed over qip-kernel"
        );
        let main = read(&format!("backend/crates/apps/qip-{brain}/src/main.rs"));
        assert!(main.contains("fn main"), "qip-{brain} has no entry point");
    }
}

#[test]
fn each_brain_is_a_separately_deployed_service_with_its_own_scaling_and_limits() {
    let mut scaling = BTreeSet::new();
    for brain in BRAINS {
        let manifest = read(&format!("infrastructure/gitops/envs/dev/{brain}.yaml"));
        assert!(
            manifest.contains("kind: RunService"),
            "{brain}.yaml is not a RunService"
        );
        assert!(
            manifest.contains(&format!("name: qip-dev-{brain}")),
            "{brain}.yaml names another service"
        );
        assert!(
            manifest.contains(&format!("image: qip-{brain}")),
            "{brain}.yaml runs another binary's image"
        );
        let min = field(&manifest, "minInstanceCount")
            .unwrap_or_else(|| panic!("{brain}: no minInstanceCount, so no scaling of its own"));
        let max = field(&manifest, "maxInstanceCount")
            .unwrap_or_else(|| panic!("{brain}: no maxInstanceCount, so no scaling of its own"));
        let concurrency = field(&manifest, "maxInstanceRequestConcurrency").expect("concurrency");
        assert!(
            max >= min && max >= 1,
            "{brain}: scaling bounds {min}..{max} are not a range"
        );
        assert!(
            manifest.contains("limits:")
                && manifest.contains("cpu:")
                && manifest.contains("memory:"),
            "{brain}: no resource limits of its own"
        );
        scaling.insert((min, max, concurrency));
    }
    assert!(
        scaling.len() >= 2,
        "all three brains carry identical scaling settings, so they are not scaled independently: {scaling:?}"
    );
}

#[test]
fn the_binary_parser_sees_every_declaration_form_and_ignores_prose_and_comments() {
    let forms = [
        "      binary        = \"qip-a\"",
        "      binary=\"qip-b\"",
        "  x = { binary = \"qip-c\", port = 1 }",
        "  \"binary\" = \"qip-d\"",
        "  binary: \"qip-e\"",
    ];
    let found: Vec<_> = forms.iter().flat_map(|f| binary_keys(f)).collect();
    assert_eq!(found.len(), 5, "every form is seen: {found:?}");
    assert!(binary_keys("# binary = \"qip-z\"").is_empty());
    assert!(binary_keys("state_owner = \"with this binary as its only writer\"").is_empty());
    assert_eq!(binary_keys("binary = var.image"), vec![None]);
}

#[test]
fn the_catalogue_declares_as_many_binary_keys_as_it_parses_to_names() {
    let keys = binary_keys(&read("infrastructure/terraform/catalogue.tf"));
    let names: BTreeSet<_> = keys.iter().flatten().cloned().collect();
    assert!(
        !keys.is_empty(),
        "premise: the catalogue declares binary keys"
    );
    assert_eq!(
        keys.len(),
        names.len(),
        "a binary key was dropped or declared twice: {keys:?}"
    );
}

/// ADR 0759 is the decision record for the decomposition. Its acceptance is the
/// protected patch under decision 33.13; this holds that the record names the
/// three services the catalogue test counts and that the index lists it, so
/// accepting it cannot accept a record that omits one of them.
#[test]
fn adr_0759_names_the_three_brains_and_the_index_lists_it() {
    let dir = qip_acceptance::repository_root().join("docs/archive/adr");
    let file = fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with("0759-"))
        .expect("premise: ADR 0759 exists");
    let adr = read(&format!("docs/archive/adr/{file}"));
    for brain in BRAINS {
        assert!(
            adr.contains(&format!("`qip-{brain}`")),
            "ADR 0759 does not name qip-{brain}"
        );
    }
    let index = read("docs/archive/adr/README.md");
    assert!(
        index
            .lines()
            .any(|l| l.starts_with("| [0759](") && l.contains(&file)),
        "docs/adr/README.md has no row linking {file}"
    );
}

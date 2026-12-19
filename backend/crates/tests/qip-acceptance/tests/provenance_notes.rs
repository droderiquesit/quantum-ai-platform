//! R12-CICD-10088 (decisions 33.384, 33.409): the two Container Analysis notes
//! the deploy attaches provenance to are created once, by a person, from
//! committed note files, by `scripts/create-provenance-notes.sh`.
//!
//! The provider cannot declare them (`google_container_analysis_note` takes an
//! attestation authority and nothing else, read in the v6.12.0 provider
//! documentation), so a script does, and these tests run that script against a
//! fake `gcloud` and `curl`: no test here, and no lane, calls a cloud API.

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod container_analysis_schema;

use qip_acceptance::{read, repository_root};
use std::path::{Path, PathBuf};
use std::process::Command;

const SCRIPT: &str = "scripts/create-provenance-notes.sh";
const NOTES: &str = "infrastructure/provenance/notes";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("qip-notes-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("bin")).expect("scratch");
    // The service derives a note's output-only kind from the detail its body
    // carries. The fake does the same, and stores what it was sent. What it
    // derives comes from the discovery document's statement that `kind` is
    // output only and set by the detail, NOT from an observed response: no
    // lane calls the service. `FAKE_KIND` makes it answer another kind, or
    // none, so the script's kind check is shown refusing both.
    let gcloud =
        "#!/usr/bin/env bash\n[ \"$1 $2\" = \"auth print-access-token\" ] && echo fake-token\n";
    let curl = r#"#!/usr/bin/env bash
echo "curl $*" >> "$FAKE_STATE/calls"
method=GET url="" data=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    -X) method=$2; shift ;;
    --data) data=${2#@}; shift ;;
    https://*) url=$1 ;;
  esac
  shift
done
case "$method $url" in
  "POST "*"/notes?noteId="*)
    id=${url##*noteId=}
    [ "${FAKE_DROP:-0}" = 1 ] && { echo '{}'; exit 0; }
    jq -c --arg id "$id" --arg force "${FAKE_KIND:-}" '. + {name: ("projects/p/notes/" + $id)} + (if $force == "none" then {} elif $force != "" then {kind: $force} else {kind: (if .build then "BUILD" elif .sbomReference then "SBOM_REFERENCE" elif .dsseAttestation then "DSSE_ATTESTATION" else "UNKNOWN" end)} end)' "$data" > "$FAKE_STATE/note-$id.json"
    echo '{}' ;;
  "GET "*"/notes/"*)
    id=${url##*/notes/}
    [ -f "$FAKE_STATE/note-$id.json" ] || exit 22
    cat "$FAKE_STATE/note-$id.json" ;;
  *) exit 22 ;;
esac
"#;
    for (name, text) in [("gcloud", gcloud), ("curl", curl)] {
        let path = dir.join("bin").join(name);
        std::fs::write(&path, text).expect("fake");
        Command::new("chmod")
            .arg("+x")
            .arg(&path)
            .status()
            .expect("chmod");
    }
    dir
}

fn run(dir: &Path, args: &[&str], extra: &[(&str, &str)]) -> (i32, String, String) {
    let mut command = Command::new("bash");
    command
        .arg(repository_root().join(SCRIPT))
        .args(args)
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", dir.join("bin").display()),
        )
        .env("FAKE_STATE", dir);
    for (key, value) in extra {
        command.env(key, value);
    }
    let output = command.output().expect("bash runs");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn posts(dir: &Path) -> usize {
    std::fs::read_to_string(dir.join("calls"))
        .unwrap_or_default()
        .lines()
        .filter(|line| line.contains("-X POST"))
        .count()
}

/// The note files are the bodies of the two notes, with the detail that gives
/// each its kind, no `kind` (output only), and the ids Terraform grants on.
///
/// Mutation: swap the two files' details; add a `kind`; rename a file. Each
/// fails here.
#[test]
fn the_committed_note_files_are_the_notes_terraform_grants_on_each_with_its_kinds_detail() {
    let main = read("infrastructure/terraform/modules/binaryauthorization/main.tf");
    let line = main
        .lines()
        .find(|l| l.trim_start().starts_with("provenance_note_ids"))
        .expect("the module names the notes");
    let ids: Vec<&str> = line
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|piece| piece.starts_with("qip-build-"))
        .collect();
    assert_eq!(
        ids,
        vec!["qip-build-provenance", "qip-build-sbom", "qip-build-scan"],
        "premise"
    );
    let mut files: Vec<String> = std::fs::read_dir(repository_root().join(NOTES))
        .expect("the notes directory")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    assert_eq!(
        files,
        ids.iter()
            .map(|id| format!("{id}.json"))
            .collect::<Vec<_>>(),
        "the note files are not exactly the notes Terraform grants on"
    );
    let details = [
        ("qip-build-provenance", "build"),
        ("qip-build-sbom", "sbomReference"),
        ("qip-build-scan", "dsseAttestation"),
    ];
    for (id, detail) in details {
        let value: serde_json::Value =
            serde_json::from_str(&read(&format!("{NOTES}/{id}.json"))).expect("json");
        assert!(
            value.get(detail).is_some_and(|d| d.is_object()),
            "{id} lacks `{detail}`"
        );
        assert!(
            value.get("kind").is_none(),
            "{id} names `kind`, which is output only"
        );
        for (_, other) in details.iter().filter(|(_, d)| *d != detail) {
            assert!(
                value.get(*other).is_none(),
                "{id} carries `{other}` too, so its kind is ambiguous"
            );
        }
    }
}

/// Run against the fake: both notes created with their kinds, a second run
/// creates nothing, and a note of the wrong kind, a write that stored nothing,
/// a body of the wrong detail, a bad project and an unknown note file are each
/// refused.
///
/// Mutation: delete the kind comparison; delete the read-back after the POST;
/// make the existing branch POST again; delete the project check. Each fails.
#[test]
fn the_script_creates_each_note_once_checks_its_kind_and_refuses_what_it_cannot_vouch_for() {
    let dir = scratch("admit");
    let (code, out, err) = run(&dir, &["qip-dev-project"], &[]);
    assert_eq!(code, 0, "an admissible run was refused: {err}");
    assert_eq!(posts(&dir), 3, "one create per note");
    assert!(
        out.contains("all three notes exist with their kinds"),
        "{out}"
    );
    let kind = |id: &str| -> String {
        let v: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join(format!("note-{id}.json"))).expect("stored"),
        )
        .expect("json");
        v["kind"].as_str().unwrap_or_default().to_string()
    };
    assert_eq!(kind("qip-build-provenance"), "BUILD");
    assert_eq!(kind("qip-build-sbom"), "SBOM_REFERENCE");
    assert_eq!(kind("qip-build-scan"), "DSSE_ATTESTATION");
    let (code, out, err) = run(&dir, &["qip-dev-project"], &[]);
    assert_eq!(code, 0, "a re-run was refused: {err}");
    assert_eq!(posts(&dir), 3, "a re-run created a note again");
    assert!(out.contains("already exists; left alone"), "{out}");

    // An existing note of the wrong kind.
    let wrong = scratch("wrong-kind");
    std::fs::write(
        wrong.join("note-qip-build-sbom.json"),
        r#"{"name":"projects/p/notes/qip-build-sbom","kind":"BUILD","build":{"builderVersion":"x"}}"#,
    )
    .expect("seed");
    let (code, _, err) = run(&wrong, &["qip-dev-project"], &[]);
    assert_eq!(code, 1, "a note of the wrong kind was admitted: {err}");
    assert!(err.contains("not SBOM_REFERENCE"), "{err}");

    // The service answering with another kind than the detail implies, and
    // with none: each is refused, and the second run shows the refusal is the
    // script's own check and not an accident of the first.
    for (force, expect) in [
        ("BUILD", "is kind 'BUILD', not SBOM_REFERENCE"),
        ("none", "is kind '', not BUILD"),
    ] {
        let odd = scratch("odd-kind");
        let (code, _, err) = run(&odd, &["qip-dev-project"], &[("FAKE_KIND", force)]);
        assert_eq!(
            code, 1,
            "a note whose reported kind is `{force}` was admitted: {err}"
        );
        assert!(err.contains(expect), "{err}");
        let _ = std::fs::remove_dir_all(odd);
    }

    // A write the service accepts and does not keep.
    let dropped = scratch("dropped");
    let (code, _, err) = run(&dropped, &["qip-dev-project"], &[("FAKE_DROP", "1")]);
    assert_eq!(code, 1, "a create that stored nothing was admitted: {err}");
    assert!(err.contains("cannot be read back"), "{err}");

    // A body of the wrong detail: the service would give it the other kind.
    let swapped = scratch("swapped");
    let notes = swapped.join("notes");
    std::fs::create_dir_all(&notes).expect("dir");
    std::fs::copy(
        repository_root()
            .join(NOTES)
            .join("qip-build-provenance.json"),
        notes.join("qip-build-sbom.json"),
    )
    .expect("copy");
    std::fs::copy(
        repository_root()
            .join(NOTES)
            .join("qip-build-provenance.json"),
        notes.join("qip-build-provenance.json"),
    )
    .expect("copy");
    let (code, _, err) = run(
        &swapped,
        &["qip-dev-project"],
        &[("NOTES_DIR", notes.to_str().unwrap())],
    );
    assert_eq!(code, 1, "a body of the wrong detail was admitted: {err}");
    assert!(err.contains("not SBOM_REFERENCE"), "{err}");

    // A project that is not one, no project, and a note file nobody named.
    for args in [vec!["Not A Project"], vec!["../x"], vec![]] {
        let (code, _, err) = run(&dir, &args, &[]);
        assert_eq!(code, 2, "{args:?} was admitted: {err}");
    }
    let unknown = scratch("unknown");
    let notes = unknown.join("notes");
    std::fs::create_dir_all(&notes).expect("dir");
    std::fs::write(notes.join("qip-other.json"), "{}").expect("file");
    let (code, _, err) = run(
        &unknown,
        &["qip-dev-project"],
        &[("NOTES_DIR", notes.to_str().unwrap())],
    );
    assert_eq!(code, 2, "an unknown note file was created: {err}");
    for d in [dir, wrong, dropped, swapped, unknown] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The note files are bodies of the schema's `Note`, and name no field it does
/// not declare, checked against the recorded Container Analysis schema (decision
/// 33.418), whose revision the check records. The failure this prevents: a note
/// file the service rejects at the first creation, with a field typed from memory.
///
/// Mutation: rename `builderVersion` to `builderVersions` in the provenance
/// note, `format` to `formatt` in the SBOM note, or add a made-up field; each
/// fails here naming it.
#[test]
fn the_note_files_name_only_fields_the_recorded_schema_declares_for_a_note() {
    let schema = container_analysis_schema::Schema::load();
    assert_eq!(
        schema.revision(),
        "20261210",
        "the recorded schema was re-trimmed: re-check the note files against revision {}",
        schema.revision()
    );
    for id in ["qip-build-provenance", "qip-build-sbom", "qip-build-scan"] {
        let value: serde_json::Value =
            serde_json::from_str(&read(&format!("{NOTES}/{id}.json"))).expect("json");
        let undeclared = schema.undeclared("Note", &value);
        assert!(
            undeclared.is_empty(),
            "{id}.json names fields the recorded schema (revision {}) does not declare: {undeclared:?}",
            schema.revision()
        );
    }
    // The checker itself: it refuses a field the schema lacks and builds only
    // from declared paths.
    let bad = serde_json::json!({"build": {"builderVersions": "x"}});
    assert_eq!(
        schema.undeclared("Note", &bad).len(),
        1,
        "a misspelt field was admitted"
    );
    let built = schema.build(
        "Note",
        &[
            ("shortDescription", "x".into()),
            ("sbomReference.format", "SPDX".into()),
        ],
    );
    assert!(schema.undeclared("Note", &built).is_empty());
}

/// The checker holds a property's `type`, `format` and `enum`, not only its
/// name. The failure this prevents: a body that names only declared fields and
/// still has the wrong shape (an object where the SBOM payload is a string, an
/// off-enum `kind`, a DSSE payload that is not base64, an int64 as a number),
/// which the service refuses and a names-only check admitted. Round 4's checker
/// read names alone.
///
/// Mutation: make `leaf_problem` return `None` for a stated enum, for format
/// byte, or for a type mismatch; or stop `check` reporting an object where a
/// named schema is expected. Each case below then passes a value it must not.
#[test]
fn schema_checker_refuses_a_value_of_the_wrong_type_or_enum() {
    let schema = container_analysis_schema::Schema::load();
    // Premise: a well-formed value of each shape is admitted, so a refusal
    // below is the type and not an unrelated fault.
    let good = serde_json::json!({
        "kind": "SBOM_REFERENCE",
        "sbomReference": {"payload": {"predicateType": "https://example.test/sbom", "subject": []}},
        "envelope": {"payload": "aGVsbG8=", "payloadType": "application/vnd.in-toto+json"}
    });
    assert_eq!(schema.undeclared("Occurrence", &good), Vec::<String>::new());
    let cases = [
        // A string where the payload is an object.
        (
            serde_json::json!({"sbomReference": {"payload": "not an object"}}),
            "sbomReference.payload",
        ),
        // An object where a string belongs.
        (serde_json::json!({"noteName": {"x": 1}}), "noteName"),
        // Off the Occurrence kind enum.
        (serde_json::json!({"kind": "SBOM"}), "not in the enum"),
        // A DSSE payload that is not base64.
        (
            serde_json::json!({"envelope": {"payload": "not base64!"}}),
            "format byte",
        ),
        // Base64 with a bad length.
        (
            serde_json::json!({"envelope": {"payload": "aGVsbG8"}}),
            "format byte",
        ),
    ];
    for (value, needle) in cases {
        let problems = schema.undeclared("Occurrence", &value);
        assert!(
            problems.iter().any(|p| p.contains(needle)),
            "{value} was admitted, or refused for another reason: {problems:?}"
        );
    }
}

/// The committed discovery copy is the fetched one: its digest is pinned in
/// `container_analysis_schema::SCHEMA_SHA256`, which `Schema::load` checks, so
/// this fails when the copy is edited and the digest is not, or the reverse.
///
/// Mutation: change one byte of the schema file; change the pinned digest.
#[test]
fn the_committed_discovery_copy_is_the_one_whose_digest_is_pinned() {
    let text = read(container_analysis_schema::SCHEMA_FILE);
    assert_eq!(
        qip_core::hash::sha256_hex(text.as_bytes()),
        container_analysis_schema::SCHEMA_SHA256
    );
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    for key in ["source_url", "read_date", "revision"] {
        assert!(
            value[key].as_str().is_some_and(|v| !v.is_empty()),
            "the copy no longer records its {key}"
        );
    }
}

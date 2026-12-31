//! The blueprint registers are views of their JSON sources, and nothing else.
//!
//! These tests hold the properties that make the traceability matrix a
//! register rather than a document. Every requirement gets exactly one row,
//! including before anyone has assessed it. COMPLETE counts toward
//! completion only when the row says COMPLETE, and a DEPLOY-READY row (owner
//! decision 29) is shown under its own name and never counted as COMPLETE.
//! A view edited by hand is caught, not silently kept. A malformed source is
//! refused, not skipped.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_cli::blueprint::{load, render_views, stale, write};
use std::path::{Path, PathBuf};

/// A throwaway repository root holding just the blueprint sources.
struct Root(PathBuf);

impl Root {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("qip-blueprint-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        for directory in [
            "docs/archive/blueprint/requirements",
            "docs/archive/blueprint/assessment",
            "docs/archive/architecture",
        ] {
            std::fs::create_dir_all(path.join(directory)).expect("create fixture directories");
        }
        Root(path)
    }

    fn put(&self, relative: &str, contents: &str) {
        std::fs::write(self.0.join(relative), contents).expect("write fixture file");
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn requirement(id: &str, priority: &str) -> String {
    format!(
        r#"{{"id":"{id}","domain":"LEDGER","title":"title of {id}","statement":"statement of {id}","kind":"invariant","priority":"{priority}","sources":[{{"doc":"M","page":"23","section":"§15"}}],"verification":{{"method":"unit","check":"x"}},"policy_flags":[]}}"#
    )
}

fn three_requirements(root: &Root) {
    root.put(
        "docs/archive/blueprint/requirements/LEDGER.json",
        &format!(
            "[{},{},{}]",
            requirement("LEDGER-001", "P0"),
            requirement("LEDGER-002", "P1"),
            requirement("LEDGER-003", "P2")
        ),
    );
}

fn matrix(root: &Root) -> String {
    let sources = load(root.path()).expect("sources load");
    render_views(&sources)
        .into_iter()
        .find(|view| view.path.ends_with("traceability-matrix.md"))
        .expect("the matrix is always rendered")
        .text
}

fn rows_for(matrix: &str, id: &str) -> usize {
    // Match the id as the whole first cell, so LEDGER-001 does not also count
    // a row for LEDGER-0010.
    matrix
        .lines()
        .filter(|line| line.starts_with(&format!("| {id} |")))
        .count()
}

#[test]
fn every_requirement_gets_exactly_one_matrix_row_before_anyone_has_assessed_it() {
    // An unassessed requirement with no row is invisible, and invisible
    // requirements are how a register overstates completion: the
    // denominator shrinks instead of the numerator growing.
    let root = Root::new("unassessed");
    three_requirements(&root);
    let matrix = matrix(&root);

    assert!(
        matrix.contains("**3 requirements; 3 applicable**"),
        "{matrix}"
    );
    for id in ["LEDGER-001", "LEDGER-002", "LEDGER-003"] {
        assert_eq!(rows_for(&matrix, id), 1, "{id} must have exactly one row");
    }
    assert!(
        matrix.contains("| UNASSESSED | 3 |"),
        "every row reads UNASSESSED: {matrix}"
    );
    assert!(
        matrix.contains("| Blueprint completion (COMPLETE) | 0 | 0.0% |"),
        "{matrix}"
    );
}

#[test]
fn completion_counts_only_rows_whose_status_is_complete_not_rows_that_merely_claim_tests() {
    // The premise first: one COMPLETE row and one PARTIAL row whose flags are
    // all true. A register that scored completion from "tested" would count
    // both.
    let root = Root::new("complete");
    three_requirements(&root);
    root.put(
        "docs/archive/blueprint/assessment/LEDGER.json",
        r#"[{"id":"LEDGER-001","status":"COMPLETE","implemented":true,"tested":true,"integrated":true},
            {"id":"LEDGER-002","status":"PARTIAL","implemented":true,"tested":true,"integrated":true}]"#,
    );
    let matrix = matrix(&root);

    assert!(
        matrix.contains("| Tested (a named test demonstrates it) | 2 | 66.7% |"),
        "{matrix}"
    );
    assert!(
        matrix.contains("| Blueprint completion (COMPLETE) | 1 | 33.3% |"),
        "only the COMPLETE row counts toward completion: {matrix}"
    );
    assert!(matrix.contains("| UNASSESSED | 1 |"), "{matrix}");
}

#[test]
fn an_obsolete_requirement_leaves_the_denominator_and_nothing_else_does() {
    let root = Root::new("obsolete");
    three_requirements(&root);
    root.put(
        "docs/archive/blueprint/assessment/LEDGER.json",
        r#"[{"id":"LEDGER-001","status":"COMPLETE"},{"id":"LEDGER-002","status":"OBSOLETE"},{"id":"LEDGER-003","status":"BLOCKED"}]"#,
    );
    let matrix = matrix(&root);

    // BLOCKED stays in the denominator on purpose: a refused requirement is
    // still a requirement the platform does not meet.
    assert!(
        matrix.contains("**3 requirements; 2 applicable**"),
        "{matrix}"
    );
    assert!(
        matrix.contains("| Blueprint completion (COMPLETE) | 1 | 50.0% |"),
        "{matrix}"
    );
    assert_eq!(
        rows_for(&matrix, "LEDGER-002"),
        1,
        "an obsolete requirement keeps its row"
    );
}

#[test]
fn a_view_edited_by_hand_is_reported_stale_and_a_render_restores_it() {
    let root = Root::new("stale");
    three_requirements(&root);
    let views = render_views(&load(root.path()).expect("sources load"));
    let written = write(root.path(), &views).expect("views write");
    assert_eq!(
        written.len(),
        views.len(),
        "a fresh root has every view stale"
    );
    assert!(
        stale(root.path(), &views).is_empty(),
        "nothing is stale right after a render"
    );

    let matrix_path = root
        .path()
        .join("docs/archive/blueprint/traceability-matrix.md");
    let edited = std::fs::read_to_string(&matrix_path)
        .expect("read matrix")
        .replace("| UNASSESSED | 3 |", "| COMPLETE | 3 |");
    std::fs::write(&matrix_path, edited).expect("hand-edit the matrix");

    assert_eq!(
        stale(root.path(), &views),
        vec!["docs/archive/blueprint/traceability-matrix.md"]
    );
    write(root.path(), &views).expect("re-render");
    assert!(stale(root.path(), &views).is_empty());
}

#[test]
fn a_source_that_is_not_an_array_is_refused_rather_than_skipped() {
    // A skipped file would render a catalogue with a domain missing, and the
    // matrix would report a smaller blueprint than the one adopted.
    let root = Root::new("malformed");
    three_requirements(&root);
    root.put(
        "docs/archive/blueprint/requirements/RISK.json",
        r#"{"id":"RISK-001"}"#,
    );
    let error = load(root.path()).expect_err("a non-array source must be refused");
    assert!(
        error.message().contains("RISK.json"),
        "the refusal names the file: {}",
        error.message()
    );
}

// --- ARCH-074: the v12.0 completeness targets --------------------------------

const TARGETS: &str = "docs/archive/blueprint/v12-completeness-targets.json";

/// The rendered targets view's rows, as `(cited cell, scored cell)` in order.
fn target_rows(root: &Root) -> Vec<(String, String)> {
    let sources = load(root.path()).expect("sources load");
    let view = render_views(&sources)
        .into_iter()
        .find(|view| view.path.ends_with("v12-completeness-targets.md"))
        .expect("a targets list renders a targets view")
        .text;
    view.lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| # "))
        .map(|line| {
            let cells: Vec<&str> = line.split(" | ").collect();
            (cells[2].to_string(), cells[3].to_string())
        })
        .collect()
}

#[test]
fn a_completeness_target_is_scored_complete_only_when_every_requirement_it_cites_is_complete_and_tested()
 {
    // The failure this prevents: a target reading COMPLETE because somebody
    // typed it, or because one of the rows it rests on was marked complete
    // with no test under it. A target has no status field at all; what it is
    // scored from is below, and each of the three ways to fall short is here.
    let root = Root::new("targets");
    three_requirements(&root);
    root.put(
        "docs/archive/blueprint/assessment/LEDGER.json",
        r#"[{"id":"LEDGER-001","status":"COMPLETE","tested":true},
            {"id":"LEDGER-002","status":"COMPLETE","tested":false},
            {"id":"LEDGER-003","status":"PARTIAL","tested":true}]"#,
    );
    root.put(
        TARGETS,
        r#"[{"target":"rests on evidence","requirements":["LEDGER-001"]},
            {"target":"rests on a row nobody tested","requirements":["LEDGER-001","LEDGER-002"]},
            {"target":"rests on a row that is not finished","requirements":["LEDGER-001","LEDGER-003"]}]"#,
    );
    let rows = target_rows(&root);
    // Premise: three targets rendered, each citing the status it was given.
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(rows[0].0, "LEDGER-001: COMPLETE");
    assert_eq!(
        rows[1].0,
        "LEDGER-001: COMPLETE; LEDGER-002: COMPLETE (untested)"
    );
    assert_eq!(rows[2].0, "LEDGER-001: COMPLETE; LEDGER-003: PARTIAL");

    assert_eq!(rows[0].1, "COMPLETE");
    assert_eq!(
        rows[1].1, "OPEN (1 of 2 complete)",
        "a row marked complete with no test under it counted toward a target"
    );
    assert_eq!(rows[2].1, "OPEN (1 of 2 complete)");
}

#[test]
fn a_completeness_target_that_cites_nothing_or_a_requirement_nobody_holds_is_refused_rather_than_rendered()
 {
    // A row with no evidence under it is a target scored on its own text.
    let root = Root::new("targets-refused");
    three_requirements(&root);
    root.put(
        TARGETS,
        r#"[{"target":"cites a ghost","requirements":["LEDGER-009"]}]"#,
    );
    let error = load(root.path()).expect_err("an unknown requirement id must be refused");
    assert!(
        error.message().contains("LEDGER-009"),
        "the refusal names the id: {}",
        error.message()
    );

    root.put(TARGETS, r#"[{"target":"cites nothing","requirements":[]}]"#);
    assert!(
        load(root.path()).is_err(),
        "a target citing no requirement was accepted"
    );

    // And the admitting half: the same list citing a real id loads.
    root.put(
        TARGETS,
        r#"[{"target":"cites a row","requirements":["LEDGER-001"]}]"#,
    );
    assert_eq!(
        target_rows(&root),
        [(
            "LEDGER-001: UNASSESSED".to_string(),
            "OPEN (0 of 1 complete)".to_string()
        )]
    );
}

// --- Owner decision 29: DEPLOY-READY -----------------------------------------

/// The cells of one Markdown table line, trimmed, without the empty strings
/// the leading and trailing pipes leave.
fn cells(line: &str) -> Vec<&str> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(str::trim).collect()
}

/// Four LEDGER requirements, one of each status the tests below need to tell
/// apart. NEEDS-VALIDATION is there so that the By domain table has a row the
/// "Other" column must still count: a fixture whose Other is always zero
/// cannot tell an Other that subtracts DEPLOY-READY from one that never
/// counted anything.
fn one_deploy_ready_row(root: &Root) {
    root.put(
        "docs/archive/blueprint/requirements/LEDGER.json",
        &format!(
            "[{},{},{},{}]",
            requirement("LEDGER-001", "P0"),
            requirement("LEDGER-002", "P1"),
            requirement("LEDGER-003", "P2"),
            requirement("LEDGER-004", "P2")
        ),
    );
    root.put(
        "docs/archive/blueprint/assessment/LEDGER.json",
        r#"[{"id":"LEDGER-001","status":"COMPLETE","implemented":true,"tested":true,"integrated":true,"deployable":true},
            {"id":"LEDGER-002","status":"DEPLOY-READY","implemented":true,"tested":true,"integrated":true,"deployable":false},
            {"id":"LEDGER-003","status":"PARTIAL","implemented":true,"tested":false},
            {"id":"LEDGER-004","status":"NEEDS-VALIDATION"}]"#,
    );
}

#[test]
fn a_deploy_ready_row_renders_under_its_own_status_and_its_own_domain_column() {
    // Decision 29 exists so the register can say how much of the platform
    // waits on nothing but the deployment. A DEPLOY-READY row that vanished
    // from the status table, or was folded into COMPLETE or into "Other" in
    // the By domain table, would leave that question exactly as unanswerable
    // as it was when such rows stayed PARTIAL.
    let root = Root::new("deploy-ready-render");
    one_deploy_ready_row(&root);
    let matrix = matrix(&root);
    let lines: Vec<&str> = matrix.lines().collect();

    // Premise: the row was read with the status it was given, not rendered
    // as UNASSESSED, so every count below is a count of a real DEPLOY-READY.
    let row = lines
        .iter()
        .find(|line| line.starts_with("| LEDGER-002 |"))
        .expect("LEDGER-002 has a matrix row");
    assert_eq!(cells(row)[3], "DEPLOY-READY", "{row}");

    // Its own line in the status table, directly after COMPLETE.
    let at = |wanted: &str| {
        lines
            .iter()
            .position(|line| *line == wanted)
            .unwrap_or_else(|| panic!("no line {wanted:?} in:\n{matrix}"))
    };
    let complete = at("| COMPLETE | 1 |");
    let deploy_ready = at("| DEPLOY-READY | 1 |");
    assert_eq!(
        deploy_ready,
        complete + 1,
        "DEPLOY-READY is listed directly after COMPLETE:\n{matrix}"
    );
    at("| PARTIAL | 1 |");
    at("| NEEDS-VALIDATION | 1 |");

    // Its own column in the By domain table, between COMPLETE and PARTIAL.
    let header = at(
        "| Domain | Reqs | COMPLETE | DEPLOY-READY | PARTIAL | MISSING | BLOCKED | Other | Implemented | Tested | E2E |",
    );
    let names = cells(lines[header]);
    let ledger = lines
        .iter()
        .find(|line| line.starts_with("| [LEDGER](#ledger) |"))
        .expect("LEDGER has a By domain row");
    let values = cells(ledger);
    assert_eq!(names.len(), values.len(), "{ledger}");
    let column = |name: &str| {
        let index = names
            .iter()
            .position(|n| *n == name)
            .unwrap_or_else(|| panic!("no {name} column"));
        values[index]
    };
    assert_eq!(column("Reqs"), "4", "{ledger}");
    assert_eq!(column("DEPLOY-READY"), "1", "{ledger}");
    assert_eq!(
        column("COMPLETE"),
        "1",
        "the DEPLOY-READY row was counted in the COMPLETE column: {ledger}"
    );
    assert_eq!(column("PARTIAL"), "1", "{ledger}");
    assert_eq!(
        column("Other"),
        "1",
        "Other holds the NEEDS-VALIDATION row and nothing else; the DEPLOY-READY \
         row must not be counted there as well as in its own column: {ledger}"
    );
}

#[test]
fn a_deploy_ready_row_never_counts_toward_complete_in_the_completion_measure_or_a_completeness_target()
 {
    // Decision 29: DEPLOY-READY "is not COMPLETE and is never counted as
    // COMPLETE". The row here is implemented, tested and integrated, so its
    // status is the only thing that keeps it out of completion. Counting it
    // would report as done a requirement whose remaining clauses are met only
    // by a deployment decision 39 keeps paused.
    let root = Root::new("deploy-ready-complete");
    one_deploy_ready_row(&root);
    root.put(
        TARGETS,
        r#"[{"target":"rests on a finished row","requirements":["LEDGER-001"]},
            {"target":"rests on a finished row and a deploy-ready one","requirements":["LEDGER-001","LEDGER-002"]},
            {"target":"rests on a deploy-ready row alone","requirements":["LEDGER-002"]}]"#,
    );
    let matrix = matrix(&root);

    // Premise: the DEPLOY-READY row is tested and integrated like the
    // COMPLETE row, so a measure that read those flags instead of the status
    // would count it.
    assert!(
        matrix.contains("| Tested (a named test demonstrates it) | 2 | 50.0% |"),
        "{matrix}"
    );
    assert!(
        matrix.contains("| Integrated (reached from a composition root) | 2 | 50.0% |"),
        "{matrix}"
    );
    assert!(
        matrix.contains("| Blueprint completion (COMPLETE) | 1 | 25.0% |"),
        "only the COMPLETE row counts toward completion, not the DEPLOY-READY one: {matrix}"
    );

    let rows = target_rows(&root);
    // Premise: three targets, each citing the status it was given, and a
    // target in this fixture can score COMPLETE at all.
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert_eq!(rows[0].0, "LEDGER-001: COMPLETE");
    assert_eq!(rows[1].0, "LEDGER-001: COMPLETE; LEDGER-002: DEPLOY-READY");
    assert_eq!(rows[2].0, "LEDGER-002: DEPLOY-READY");
    assert_eq!(rows[0].1, "COMPLETE");

    assert_eq!(
        rows[1].1, "OPEN (1 of 2 complete)",
        "a tested DEPLOY-READY row counted toward a §31.1 target"
    );
    assert_eq!(rows[2].1, "OPEN (0 of 1 complete)");
}

#[test]
fn a_register_with_a_row_at_a_misspelt_status_is_refused_naming_the_row_and_the_value_and_the_correct_spelling_loads()
 {
    // Before this refusal, a row at `DEPLOY_READY` loaded. It was left out
    // of the status table, which lists only the register's statuses, and
    // counted under "Other" in the By domain table, and `blueprint check`
    // passed. Decision 29 has one status written into many rows at once,
    // which is when a slip like that is made.
    let root = Root::new("misspelt-status");
    three_requirements(&root);
    let assess = |status: &str| {
        root.put(
            "docs/archive/blueprint/assessment/LEDGER.json",
            &format!(
                r#"[{{"id":"LEDGER-001","status":"COMPLETE"}},
                    {{"id":"LEDGER-002","status":"{status}"}},
                    {{"id":"LEDGER-003","status":"PARTIAL"}}]"#
            ),
        );
    };

    // Premise: the register is otherwise valid, so the refusal below is
    // about the one value that changes and nothing else.
    assess("DEPLOY-READY");
    assert!(
        matrix(&root)
            .lines()
            .any(|line| line == "| DEPLOY-READY | 1 |"),
        "the correctly spelt register loads and counts its DEPLOY-READY row"
    );

    assess("DEPLOY_READY");
    let error = load(root.path()).expect_err("a row at a misspelt status must be refused");
    let message = error.message();
    assert!(
        message.contains("LEDGER-002"),
        "the refusal names the row: {message}"
    );
    assert!(
        message.contains(r#""DEPLOY_READY""#),
        "the refusal names the value as written: {message}"
    );
    assert!(
        message.contains(
            "use one of COMPLETE, DEPLOY-READY, PARTIAL, MISSING, INCORRECT, BLOCKED, \
             OBSOLETE, NEEDS-VALIDATION, UNASSESSED"
        ),
        "the refusal lists the statuses it would accept: {message}"
    );
}

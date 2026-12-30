//! `qip release check` against the committed candidate and against copies of
//! the repository's evidence with one thing changed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_cli::release::{DEFAULT_CANDIDATE, check, lines};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

/// Judge the committed candidate after `edit`, written where only this test
/// looks. The path is absolute, so joining it to the root yields itself.
fn judge(name: &str, edit: impl Fn(&str) -> String) -> qip_cli::release::Verdict {
    let committed = std::fs::read_to_string(root().join(DEFAULT_CANDIDATE)).unwrap();
    let edited = edit(&committed);
    assert_ne!(edited, committed, "premise: {name} changed the candidate");
    let file = std::env::temp_dir().join(format!("qip-release-{name}-{}", std::process::id()));
    std::fs::write(&file, edited).unwrap();
    let verdict = check(Path::new(&root()), file.to_str().unwrap());
    let _ = std::fs::remove_file(&file);
    verdict.unwrap()
}

#[test]
fn the_committed_candidate_agrees_with_the_tree_and_is_not_ready_while_rows_are_blocked() {
    let verdict = check(&root(), DEFAULT_CANDIDATE).unwrap();
    assert!(verdict.rows > 60, "premise: the real candidate");
    assert!(verdict.drifted.is_empty(), "{:?}", verdict.drifted);
    // Live capital stays refused, so these rows can never read as ready.
    for id in ["R13-GOV-11008", "R13-COMMERCE-11009", "R13-EXEC-11010"] {
        assert!(
            verdict.unready.iter().any(|row| row.starts_with(id)),
            "{id}"
        );
    }
    assert!(!verdict.is_ready());
    assert!(lines(&verdict)[0].contains("NOT READY"));
}

#[test]
fn a_candidate_row_the_register_does_not_support_is_reported() {
    // The daily mandate is linked, so this row is not in `unreached` and the
    // only thing wrong with it is the test that no longer exists.
    let renamed = judge("renamed", |text| {
        text.replacen(
            "scoreboard.rs::the_daily_and_rol",
            "scoreboard.rs::a_renamed_daily",
            1,
        )
    });
    assert_eq!(renamed.drifted.len(), 1, "{:?}", renamed.drifted);
    assert!(renamed.drifted[0].starts_with("R13-OBS-11062: the test"));

    let moved = judge("moved", |text| {
        text.replacen(
            "\"backend/crates/services/qip-daily-mandate/src/risk.rs\"",
            "\"backend/crates/services/qip-daily-mandate/src/gone.rs\"",
            1,
        )
    });
    assert_eq!(moved.drifted.len(), 1, "{:?}", moved.drifted);
    assert!(moved.drifted[0].contains("gone.rs is not there"));

    let regraded = judge("regraded", |text| {
        let at = text.find("\"R13-OBS-11062\"").unwrap();
        let (before, after) = text.split_at(at);
        format!(
            "{before}{}",
            after.replacen("\"COMPLETE\"", "\"DEPLOY-READY\"", 1)
        )
    });
    assert_eq!(
        regraded.drifted,
        ["R13-OBS-11062: the candidate says DEPLOY-READY and the register says COMPLETE"]
    );
}

#[test]
fn a_built_requirement_no_binary_reaches_is_named_and_a_reached_one_is_not() {
    let verdict = check(&root(), DEFAULT_CANDIDATE).unwrap();
    // The paper profit report runs in qip-api.
    assert!(!verdict.unreached.contains(&"R13-OBS-11062".to_string()));
    let register = qip_cli::blueprint::load(&root()).unwrap();
    assert!(
        !verdict.unreached.is_empty(),
        "premise: some rows are unreached"
    );
    for id in &verdict.unreached {
        assert_ne!(register.assessment[id]["integrated"], true, "{id}");
    }
}

//! The A2 measurement for the arbitrage cycle family (R12-QUANT-4058).
//!
//! ADR 0150 decision A2 lets a new quantum family's encoding, baseline and
//! benchmark be written only after a committed note shows the platform's own
//! problem sizes lie above the exact-enumeration limit and at or below the
//! provider's qubit ceiling. Decision 12 of
//! `docs/blueprint/owner-decisions-2026-11-29.md` names the instance for this
//! family: one binary per tradable edge of the `ArbitrageGraph` a `qip-edge`
//! cell builds on the edge node's committed simulated configuration.
//!
//! This suite is that measurement, so the figure in
//! `docs/blueprint/lanes/wave1204-A07-a2-benefit-note-arbitrage-cycles.md`
//! is one a test holds and not one a note asserts. It asserts what the
//! committed configuration is before it counts, because a count of an empty
//! graph proves nothing unless the graph is empty for the reason given.
//!
//! No cycle family is written here, or anywhere, on this figure.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::venue::VenueId;
use qip_core::Timestamp;
use qip_edge_node::arbitrage::{
    MAX_CONVERSIONS, MAX_LEGS_VARIABLE, STRATEGY_VARIABLE, graph_from_whitelist,
};
use qip_kernel::central::{CentralConfig, CentralPlane, WhitelistOutcome};
use qip_optimization_engine::router::RoutingPolicy;
use std::path::{Path, PathBuf};

/// The variable `qip-api` reads the operator's arbitrage policy from. It is
/// a private constant of that binary's `main.rs`, so the test names it and
/// then proves `main.rs` reads this name and no other.
const POLICY_VARIABLE: &str = "QIP_ARBITRAGE_POLICY_PATH";

/// Every regular file under `dir`, recursively, skipping Terraform's own
/// working directories.
fn files_under(dir: &Path, into: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name == ".terraform") {
                continue;
            }
            files_under(&path, into);
        } else {
            into.push(path);
        }
    }
}

/// The committed deployment files that name `variable` as a whole token.
fn deployment_files_naming(variable: &str) -> Vec<String> {
    let root = qip_acceptance::repository_root();
    let mut files = Vec::new();
    files_under(&root.join("infrastructure"), &mut files);
    assert!(
        files.len() > 50,
        "premise: the walk read the deployment tree, found {} file(s)",
        files.len()
    );
    let token = |text: &str| {
        text.match_indices(variable).any(|(at, _)| {
            let after = text[at + variable.len()..].chars().next();
            let before = text[..at].chars().next_back();
            let part = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            !part(before) && !part(after)
        })
    };
    files
        .iter()
        .filter(|path| std::fs::read_to_string(path).is_ok_and(|text| token(&text)))
        .map(|path| path.strip_prefix(&root).unwrap().display().to_string())
        .collect()
}

/// The arbitrage graph a cell builds on the committed simulated
/// configuration has no tradable edge, because no committed deployment file
/// gives the centre an arbitrage policy: the count A2 asks for is zero, and
/// zero is not above the exact-enumeration limit.
///
/// Mutations: name `QIP_ARBITRAGE_POLICY_PATH` in a committed deployment
/// file (the no-policy premise fails, naming the file); remove the
/// empty-whitelist refusal from `graph_from_whitelist_in` (a graph is built
/// from no conversion and the refusal assertion fails).
#[test]
fn the_arbitrage_graph_on_committed_configuration_has_no_edge_so_it_is_below_the_benefit_window() {
    // The node is armed for a desk on committed configuration: the walk
    // finds the node's own two variables, so it would find the policy's.
    let armed = deployment_files_naming(STRATEGY_VARIABLE);
    assert!(
        armed
            .iter()
            .any(|file| file.ends_with("execution-node/templates/startup.sh.tftpl")),
        "premise: the execution node's committed template names {STRATEGY_VARIABLE}: {armed:?}"
    );
    assert!(
        !deployment_files_naming(MAX_LEGS_VARIABLE).is_empty(),
        "premise: and {MAX_LEGS_VARIABLE}"
    );
    // The centre is given no policy by any committed deployment file.
    let api_main = std::fs::read_to_string(
        qip_acceptance::repository_root().join("backend/crates/apps/qip-api/src/main.rs"),
    )
    .unwrap();
    assert!(
        api_main.contains(&format!(
            "const ARBITRAGE_POLICY_VARIABLE: &str = \"{POLICY_VARIABLE}\";"
        )),
        "premise: qip-api reads its arbitrage policy from {POLICY_VARIABLE}"
    );
    let policy_files = deployment_files_naming(POLICY_VARIABLE);
    assert!(
        policy_files.is_empty(),
        "a committed deployment file names {POLICY_VARIABLE}, so the centre holds an arbitrage \
         policy and the graph is no longer empty: re-take the A2 measurement from that policy's \
         conversions and rewrite the benefit note ({policy_files:?})"
    );

    // With no policy the centre's whitelist carries no conversion, and says
    // that is why.
    let plane = CentralPlane::new(&[7u8; 32], CentralConfig::default()).unwrap();
    assert!(
        plane.config().arbitrage.is_none(),
        "premise: the centre's default configuration carries no arbitrage policy"
    );
    let issue = plane
        .cycle_whitelist_for("newyork-1", Timestamp::from_secs(1_760_000_000))
        .unwrap();
    assert_eq!(issue.outcome, WhitelistOutcome::NoPolicy);
    let tradable_edges = issue.whitelist.conversions.len();
    assert_eq!(tradable_edges, 0, "the A2 figure for this family");

    // And the node builds no graph from it: there is no smaller graph than
    // none, so the count is not an artefact of where it was taken.
    let refusal = graph_from_whitelist(&issue.whitelist, &[VenueId::new("XNYS")])
        .expect_err("a graph was built from a whitelist with no conversion");
    assert_eq!(refusal.code(), "invalid");
    assert!(
        refusal.message().contains("no conversion"),
        "{}",
        refusal.message()
    );

    // The window, from the constants in force and not from the note.
    let floor = RoutingPolicy::default().exact_enumeration_limit;
    let ceiling = qip_quantum::statevector::MAX_QUBITS;
    assert!(
        floor < ceiling,
        "premise: the window ({floor}, {ceiling}] is not empty"
    );
    assert!(
        tradable_edges <= floor,
        "{tradable_edges} tradable edge(s) lie above the exact-enumeration limit {floor}: the \
         A2 condition may be met — read ADR 0150 A2 and ADR 0190 before writing any family"
    );
    // What an operator's policy could reach, so the note can say how far the
    // committed figure is from the window and what would move it.
    assert!(
        MAX_CONVERSIONS > ceiling,
        "premise: a policy may state more conversions than the window holds"
    );
}

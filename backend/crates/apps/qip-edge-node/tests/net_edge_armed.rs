//! R12-RISK-5044: the node arms the net-edge gate at the decided margin.
//!
//! The configuration the binary assembles is `qip_edge_node::cell_configuration`
//! (moved out of `main.rs` on 2026-11-29 so a test can call it). This used to
//! read `main.rs`'s source for the call; it now asserts the margin on the
//! configuration the function returns, and keeps one source check: that
//! `main.rs` still builds its cell through that function. An armed gate that
//! no root builds is a control that cannot fire, which is the gap this row was
//! graded on.

/// `main.rs::cell_configuration`'s body: the binary must still build its cell
/// through `qip_edge_node::cell_configuration`, the function asserted on below.
fn binary_configuration_body() -> String {
    let main = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs"),
    )
    .unwrap_or_else(|error| panic!("main.rs: {error}"));
    let body = main
        .split("fn cell_configuration")
        .nth(1)
        .unwrap_or_else(|| panic!("cell_configuration moved"));
    body.split("\nfn ").next().unwrap_or(body).to_string()
}

/// Whether `needle` occurs in code rather than in a comment: on a line whose
/// part before any `//` holds it, neither preceded nor followed by a
/// character that would make it part of a longer name or path. A plain
/// `contains` was satisfied by a comment quoting the call (R12-RES-8026).
fn in_code(source: &str, needle: &str) -> bool {
    let continues = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == ':';
    source.lines().any(|line| {
        let code = line.split("//").next().unwrap_or("");
        code.match_indices(needle).any(|(at, _)| {
            let before = code[..at].chars().next_back().is_none_or(|c| !continues(c));
            let after = code[at + needle.len()..]
                .chars()
                .next()
                .is_none_or(|c| !continues(c) || needle.ends_with('('));
            before && after
        })
    })
}

/// The configuration the binary runs, for one venue with no stated limits.
fn node_configuration() -> qip_edge::cell::CellConfig {
    qip_edge_node::cell_configuration(
        "london-1",
        "europe-west2",
        &[qip_contracts::venue::VenueId::new("XLON")],
        &qip_edge_node::quote_limits::VenueQuoteLimits::default(),
    )
    .unwrap_or_else(|error| panic!("the node's configuration assembles: {error}"))
}

#[test]
fn the_node_arms_the_net_edge_gate_at_the_decided_margin() {
    assert!(
        in_code(
            &binary_configuration_body(),
            "qip_edge_node::cell_configuration("
        ),
        "main.rs no longer builds its cell through qip_edge_node::cell_configuration"
    );
    assert_eq!(
        node_configuration().net_edge_margin_bp,
        Some(qip_edge::cell::NET_EDGE_MARGIN_BP),
        "cell_configuration no longer arms the net-edge gate"
    );
    assert_eq!(qip_edge::cell::NET_EDGE_MARGIN_BP, qip_core::dec!("25"));
}

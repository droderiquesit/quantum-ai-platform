//! R12-WORLD-9023 (ADR 0693): the node refuses a directional signal that
//! states no edge. Without this the net-edge gate is armed but judges only
//! the signals that volunteer an edge, and every committed strategy declares
//! none, so the gate would fire on nothing. Asserted on the configuration
//! `qip_edge_node::cell_configuration` returns, the function `main.rs` builds
//! its cell through, as `net_edge_armed.rs` does.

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
fn the_node_refuses_a_directional_signal_that_states_no_edge() {
    assert!(
        in_code(
            &binary_configuration_body(),
            "qip_edge_node::cell_configuration("
        ),
        "main.rs no longer builds its cell through qip_edge_node::cell_configuration"
    );
    let config = node_configuration();
    // Premise: the margin is armed in the same configuration, so the switch
    // has something to act on (it has no effect without a margin).
    assert!(
        config.net_edge_margin_bp.is_some(),
        "the net-edge margin is not armed, so the edgeless switch would do nothing"
    );
    assert!(
        config.edgeless_signals_refused,
        "cell_configuration no longer refuses edgeless directional signals"
    );
}

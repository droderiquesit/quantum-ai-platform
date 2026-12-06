//! R12-TICK-1177: the scope of "World + market intelligence fusion" maps to
//! code and named tests, and what is not built is on a pending list that fails
//! when the list and the tree disagree (owner decision of 2026-11-29, row
//! R12-TICK-1177).
//!
//! The requirement's scope is "time-align causal/world beliefs with market
//! state and learned tick embeddings". Two of those three items are built;
//! the third waits on an ADR 0157 depth licence (R12-MODEL-4007), and ADR 0182
//! decision 2 admits the form, not a source. A row whose only evidence is
//! prose lets that third item be forgotten in either direction: built and
//! never moved off the list, or listed and never built. This test reads the
//! tree, so either drift fails it. It is an inspection and says nothing about
//! the tick desk being on: `QIP_DEEPBRAIN_TICK_EVERY` is unset in every
//! committed deployment, which is why the row is not closed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

/// One scope item of the requirement and where it lives.
struct Mapped {
    item: &'static str,
    /// `(file under backend/crates, token the file must contain)`.
    code: &'static [(&'static str, &'static str)],
    /// `(file, test function)`; each must be a `#[test]` in that file.
    tests: &'static [(&'static str, &'static str)],
}

/// A scope item not built, and the tree marker that would show it had been.
struct Pending {
    item: &'static str,
    waits_on: &'static str,
    /// Files that must NOT contain `marker` while the item is pending.
    absent_from: &'static [&'static str],
    marker: &'static str,
}

const FUSION: &str = "runtime/qip-kernel/src/fusion.rs";
const DESK: &str = "apps/qip-deepbrain/src/tick_desk.rs";
const CLOCK: &str = "apps/qip-deepbrain/src/fusion_clock.rs";
const KERNEL_TESTS: &str = "runtime/qip-kernel/tests/fusion.rs";
const DESK_TESTS: &str = "apps/qip-deepbrain/tests/tick_desk.rs";
const ACCEPTANCE: &str = "tests/qip-acceptance/tests/fusion.rs";

/// The three scope items, in the requirement's words.
const SCOPE: [&str; 3] = [
    "time-align causal/world beliefs",
    "with market state",
    "and learned tick embeddings",
];

const MAPPED: &[Mapped] = &[
    Mapped {
        item: SCOPE[0],
        code: &[
            (FUSION, "pub fn fuse("),
            (FUSION, "events_at("),
            (CLOCK, "pub fn order_reactions("),
        ],
        tests: &[
            (
                KERNEL_TESTS,
                "nothing_recorded_or_printed_after_the_fusion_instant_is_read",
            ),
            (
                KERNEL_TESTS,
                "over_random_episodes_fusing_everything_equals_fusing_only_what_was_knowable",
            ),
            (
                ACCEPTANCE,
                "nothing_recorded_or_printed_after_the_fusion_instant_changes_the_fused_state",
            ),
            (
                DESK_TESTS,
                "a_reaction_inside_the_capture_clocks_doubt_is_unordered_and_the_same_reaction_on_a_good_clock_is_not",
            ),
        ],
    },
    Mapped {
        item: SCOPE[1],
        code: &[
            (FUSION, "pub struct TracePoint"),
            (FUSION, "pub spread_bps: f64"),
            (FUSION, "pub depth: Option<f64>"),
            (FUSION, "pub imbalance: Option<f64>"),
        ],
        tests: &[
            (
                KERNEL_TESTS,
                "each_market_input_the_trace_records_appears_in_the_measured_reaction",
            ),
            (
                KERNEL_TESTS,
                "a_world_belief_and_a_market_signal_fuse_into_one_belief_with_both_provenances",
            ),
        ],
    },
];

const PENDING: &[Pending] = &[Pending {
    item: SCOPE[2],
    waits_on: "an ADR 0157 depth licence (R12-MODEL-4007); ADR 0182 decision 2 admits the form, not a source",
    absent_from: &[FUSION, DESK],
    marker: "embedding",
}];

/// The composition-root chain: `main.rs` builds the desk, the desk calls
/// `fuse` and `order_reactions`. The desk is off in every committed
/// deployment, which this inspection does not hide.
const CHAIN: &[(&str, &str)] = &[
    (
        "apps/qip-deepbrain/src/main.rs",
        "tick_desk::TickDesk::new(",
    ),
    (DESK, "fuse("),
    (DESK, "order_reactions("),
];

fn read(relative: &str) -> String {
    let path: PathBuf = qip_acceptance::repository_root()
        .join("backend/crates")
        .join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `name` is a `#[test]` function in `text`: the attribute sits within the
/// three lines above its declaration.
fn is_a_test(text: &str, name: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    let declaration = format!("fn {name}(");
    lines.iter().enumerate().any(|(i, line)| {
        line.contains(&declaration)
            && lines[i.saturating_sub(3)..i]
                .iter()
                .any(|above| above.trim() == "#[test]")
    })
}

#[test]
fn every_scope_item_is_mapped_to_built_code_and_a_named_test_or_is_on_the_pending_list() {
    // Premise: every scope item is accounted for exactly once.
    let mut accounted: Vec<&str> = MAPPED.iter().map(|m| m.item).collect();
    accounted.extend(PENDING.iter().map(|p| p.item));
    accounted.sort_unstable();
    let mut scope = SCOPE.to_vec();
    scope.sort_unstable();
    assert_eq!(
        accounted, scope,
        "a scope item is neither mapped nor pending, or is both"
    );
    assert!(!MAPPED.is_empty(), "premise: something is built");

    for mapped in MAPPED {
        assert!(
            !mapped.code.is_empty() && !mapped.tests.is_empty(),
            "{} names no code or no test",
            mapped.item
        );
        for (file, token) in mapped.code {
            assert!(
                read(file).contains(token),
                "scope item `{}`: {file} no longer contains `{token}`",
                mapped.item
            );
        }
        for (file, name) in mapped.tests {
            assert!(
                is_a_test(&read(file), name),
                "scope item `{}`: `{name}` is not a #[test] in {file}",
                mapped.item
            );
        }
    }
    for (file, token) in CHAIN {
        assert!(
            read(file).contains(token),
            "the path from the deep brain's main to fuse is broken: {file} lacks `{token}`"
        );
    }
}

#[test]
fn a_pending_scope_item_fails_this_test_the_moment_the_tree_builds_it() {
    assert!(!PENDING.is_empty(), "premise: an item is pending");
    for pending in PENDING {
        for file in pending.absent_from {
            let text = read(file).to_lowercase();
            assert!(
                !text.contains(pending.marker),
                "scope item `{}` is listed as waiting on {}, but {file} now mentions `{}`: \
                 move it from PENDING to MAPPED with its code and a named test",
                pending.item,
                pending.waits_on,
                pending.marker
            );
        }
    }
}

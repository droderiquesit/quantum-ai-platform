//! R12-TICK-1177: the inspection of "World + market intelligence fusion"
//! (blueprint §3: time-align causal/world beliefs with market state and
//! learned tick embeddings).
//!
//! The requirement's check is that each scope item maps to code reached from
//! a composition root with a named test, and that a missing item fails
//! inspection. A scope item that was only ever recorded in a note could be
//! lost the next time the file moved, so this reads the tree: every mapped
//! item names the symbol, the caller on the path from `main.rs`, and the
//! test that exercises it, and each of those must still exist. The one item
//! with no code, the learned tick embedding, sits on a pending list that
//! fails the moment the tree gains a production caller, so the list cannot
//! stay true after the work lands and nobody updates it.

use std::path::{Path, PathBuf};

fn crates_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    let path = crates_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A `fn name(` declaration, matched on the delimited token so that
/// `fuse` does not match `defuse` or `fuse_all`.
fn declares_fn(text: &str, name: &str) -> bool {
    text.lines().any(|line| {
        let t = line.trim_start();
        let t = t.strip_prefix("pub ").unwrap_or(t);
        let t = t.strip_prefix("async ").unwrap_or(t);
        t.strip_prefix("fn ").is_some_and(|rest| {
            rest.starts_with(&format!("{name}(")) || rest.starts_with(&format!("{name}<"))
        })
    })
}

/// A scope item of the capability: the code, the call that reaches it from a
/// composition root, and the tests that exercise it.
struct Item {
    scope: &'static str,
    /// (file, function) the item lives in.
    code: (&'static str, &'static str),
    /// (file, text) a caller's source must contain.
    caller: (&'static str, &'static str),
    /// (file, test function) each must be declared in its file.
    tests: &'static [(&'static str, &'static str)],
}

const KERNEL_FUSION: &str = "runtime/qip-kernel/tests/fusion.rs";
const DESK_TESTS: &str = "apps/qip-deepbrain/tests/tick_desk.rs";

fn items() -> Vec<Item> {
    vec![
        Item {
            scope: "time-align world beliefs with the market as of one instant",
            code: ("runtime/qip-kernel/src/fusion.rs", "fuse"),
            caller: (
                "apps/qip-deepbrain/src/tick_desk.rs",
                "fuse(graph, &traces, now, &fusion_config)",
            ),
            tests: &[
                (
                    KERNEL_FUSION,
                    "nothing_recorded_or_printed_after_the_fusion_instant_is_read",
                ),
                (
                    KERNEL_FUSION,
                    "over_random_episodes_fusing_everything_equals_fusing_only_what_was_knowable",
                ),
            ],
        },
        Item {
            scope: "market state: mid, spread, depth and imbalance of the tick trace",
            code: ("runtime/qip-kernel/src/fusion.rs", "fuse"),
            caller: ("apps/qip-deepbrain/src/tick_desk.rs", "MarketTrace {"),
            tests: &[(
                KERNEL_FUSION,
                "each_market_input_the_trace_records_appears_in_the_measured_reaction",
            )],
        },
        Item {
            scope: "world belief and market signal fuse into one belief",
            code: ("runtime/qip-kernel/src/fusion.rs", "fuse"),
            caller: (
                "apps/qip-deepbrain/src/tick_desk.rs",
                "self.posteriors = fused.posteriors()",
            ),
            tests: &[(
                KERNEL_FUSION,
                "a_world_belief_and_a_market_signal_fuse_into_one_belief_with_both_provenances",
            )],
        },
        Item {
            scope: "reaction order judged under the capture clock's uncertainty",
            code: ("apps/qip-deepbrain/src/fusion_clock.rs", "order_reactions"),
            caller: (
                "apps/qip-deepbrain/src/tick_desk.rs",
                "crate::fusion_clock::order_reactions(",
            ),
            tests: &[(
                DESK_TESTS,
                "a_window_captured_under_a_degraded_clock_is_not_labelled_or_trained_on",
            )],
        },
    ]
}

/// Source files under the crates root, outside the one crate named, that a
/// production binary builds. Test files and the crate's own sources do not
/// count as a caller.
fn production_sources(skip_crate_dir: &str) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    let mut stack = vec![crates_root()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name == "tests" || name == "target" || name == skip_crate_dir {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs")
                && let Ok(text) = std::fs::read_to_string(&path)
            {
                found.push((path, text));
            }
        }
    }
    found
}

#[test]
fn the_deep_brain_binary_builds_the_tick_desk_that_calls_the_fusion() {
    let main = read("apps/qip-deepbrain/src/main.rs");
    let node = read("apps/qip-deepbrain/src/node.rs");
    // The premise of every mapped item: the composition root builds the desk
    // and the node loop hands it to the cycle. Without this a caller line in
    // tick_desk.rs would be reached from nothing.
    assert!(
        main.contains("qip_deepbrain::tick_desk::TickDesk::new("),
        "main.rs no longer builds the tick desk"
    );
    assert!(
        main.contains("tick: Some(&mut tick_desk)"),
        "main.rs no longer hands the tick desk to the node loop"
    );
    assert!(node.contains("fn tick_pass("), "node.rs lost the tick pass");
}

#[test]
fn each_scope_item_maps_to_code_a_caller_and_a_test_that_still_exist() {
    let all = items();
    assert!(
        all.len() >= 4,
        "the inspection lost scope items: {}",
        all.len()
    );
    for item in &all {
        let code = read(item.code.0);
        assert!(
            declares_fn(&code, item.code.1),
            "scope item `{}`: {} no longer declares fn {}",
            item.scope,
            item.code.0,
            item.code.1
        );
        let caller = read(item.caller.0);
        assert!(
            caller.contains(item.caller.1),
            "scope item `{}`: {} no longer contains `{}`",
            item.scope,
            item.caller.0,
            item.caller.1
        );
        assert!(
            !item.tests.is_empty(),
            "scope item `{}` names no test",
            item.scope
        );
        for (file, name) in item.tests {
            let text = read(file);
            assert!(
                declares_fn(&text, name),
                "scope item `{}`: {file} no longer declares test fn {name}",
                item.scope
            );
        }
    }
}

/// Scope items with no code. Each carries the licence or record it waits on
/// and the probe that says whether the tree has started to build it.
struct Pending {
    scope: &'static str,
    waits_on: &'static str,
    /// An identifier whose appearance in a production source outside the
    /// library that defines it means the item has a caller.
    caller_probe: &'static str,
    /// The crate directory that defines it, excluded from the search.
    defining_crate: &'static str,
}

const PENDING: &[Pending] = &[Pending {
    scope: "learned tick embeddings aligned with world beliefs",
    waits_on: "R12-MODEL-4007 (an ADR 0157 depth licence); the fit exists as qip_ai::state_embedding::StateEmbedder, library only",
    caller_probe: "StateEmbedder",
    defining_crate: "qip-ai",
}];

#[test]
fn the_pending_list_and_the_tree_agree_about_the_learned_tick_embedding() {
    assert!(
        !PENDING.is_empty(),
        "the pending list is empty: either the item landed or the list lost it"
    );
    let defining = read("libs/qip-ai/src/state_embedding.rs");
    for pending in PENDING {
        // Premise: the thing the probe looks for is real, so an empty result
        // means "nobody calls it", not "the probe names nothing".
        assert!(
            defining.contains(&format!("struct {}", pending.caller_probe)),
            "pending `{}`: {} is no longer defined, fix the probe",
            pending.scope,
            pending.caller_probe
        );
        let callers: Vec<String> = production_sources(pending.defining_crate)
            .into_iter()
            .filter(|(_, text)| text.contains(pending.caller_probe))
            .map(|(path, _)| path.display().to_string())
            .collect();
        assert!(
            callers.is_empty(),
            "pending `{}` (waits on {}) now has production callers {callers:?}: \
             move it from PENDING to items() with its caller and a test",
            pending.scope,
            pending.waits_on
        );
    }
}

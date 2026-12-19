//! R12-GOV-6127, decision 33.457: the ACT stage reaches the book only through
//! the door that takes a proof a DECIDE thesis minted.
//!
//! `Platform::submit_order` stays the door for an operator's or a caller's
//! hand-built order, whose hypotheses are that caller's own words. The claim
//! that an order the cycle releases stands on a reasoned hypothesis is the
//! claim that the stage cannot reach that door. A type holds the first half
//! (`submit_reasoned` cannot be called without a `ThesisAnchor`); this reads the
//! stage's source for the second, because nothing in the type system stops the
//! stage from calling the other door.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;

fn platform_source() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/platform.rs");
    std::fs::read_to_string(&path).expect("the kernel's platform source")
}

/// The text of `fn stage_act_orders`, up to the next function at its own
/// indentation.
fn stage_body(source: &str) -> &str {
    let start = source
        .find("    fn stage_act_orders(")
        .expect("premise: the ACT stage exists");
    let rest = &source[start + 1..];
    let end = rest
        .find("\n    fn ")
        .or_else(|| rest.find("\n    pub fn "))
        .expect("premise: another function follows the stage");
    &rest[..end]
}

/// Mutations: change the stage's `submit_reasoned(` call to `submit_released(`
/// (the second assertion fails and names the untyped door); to `submit_order(`
/// (the same); remove the call (the first fails, because a stage that submits
/// nothing is not the door either).
#[test]
fn the_act_stage_submits_through_the_typed_door_and_cannot_reach_the_untyped_ones() {
    let source = platform_source();
    let body = stage_body(&source);
    assert!(
        body.lines().count() > 50,
        "premise: the stage body was found whole, {} lines",
        body.lines().count()
    );
    assert!(
        body.contains(".submit_reasoned("),
        "the ACT stage does not submit through the door that takes a thesis anchor"
    );
    for untyped in [".submit_order(", ".submit_released("] {
        assert!(
            !body.contains(untyped),
            "the ACT stage reaches the untyped door `{untyped}`; an order it releases would no \
             longer be proved to stand on a DECIDE thesis"
        );
    }
}

/// The typed door cannot be named without an anchor, and an anchor has one
/// constructor. Mutation: give `ThesisAnchor` a public constructor or a
/// public field and this fails.
#[test]
fn a_thesis_anchor_has_one_constructor_and_it_reads_the_registry_decide_fills() {
    let source = platform_source();
    let at = source
        .find("pub(super) struct ThesisAnchor")
        .expect("premise: the anchor type exists");
    let declaration = &source[at..source[at..].find('}').map_or(source.len(), |end| at + end)];
    assert!(
        !declaration.contains("pub ") && !declaration.contains("pub(crate)"),
        "an anchor field is visible outside the justification module: {declaration}"
    );
    // The declaration and the one literal in `JustifiedHypotheses::anchor`.
    let constructions = source.matches("ThesisAnchor {").count();
    assert_eq!(
        constructions, 2,
        "an anchor is built somewhere besides `JustifiedHypotheses::anchor`: {constructions} \
         mentions of the struct literal where the declaration and one literal are expected"
    );
}

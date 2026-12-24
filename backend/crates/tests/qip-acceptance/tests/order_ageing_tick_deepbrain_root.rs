//! Does the deep brain age the desk's open orders between cycles?
//!
//! R12-GOV-6126 item 4, decision 33.522: `Platform::age_open_orders` cancels an
//! order unfilled past its time to live. The deep brain holds a `Platform`
//! (`qip-deepbrain/src/node.rs` `run_with` takes `&mut Platform` and `step`
//! calls `platform.run_cycle(now)`), ships its desk fills to qip-ledgerd under
//! `DESK_CHAIN`, and runs on a committed 300 s cadence, longer than the 60 s
//! order time to live. Its loop (`qip-deepbrain/src/node.rs`) cuts its sleep
//! into slices of at most `AGEING_TICK` and calls the method after each. This
//! reads that loop, with comments and strings removed, and holds the call to
//! the sleep loop: a call elsewhere (before the loop, or in a helper nobody
//! invokes) does not tick between cycles.
//!
//! Mutations, run: delete the call (the first test fails); move it above the
//! wait it follows (the first fails).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::price_inputs::code_above_the_tests;

fn node() -> String {
    code_above_the_tests(&qip_acceptance::read(
        "backend/crates/apps/qip-deepbrain/src/node.rs",
    ))
}

#[test]
fn the_deep_brain_ages_the_desks_open_orders_after_every_slice_of_its_sleep() {
    let code = node();
    let compact: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains(
            "for slice in sleep_slices(remaining, AGEING_TICK) {"
                .replace(' ', "")
                .as_str()
        ),
        "the loop no longer sleeps in slices of the ageing tick"
    );
    let at = compact
        .find("forsliceinsleep_slices(remaining,AGEING_TICK){")
        .expect("the sliced sleep is in the node loop");
    let body = &compact[at..];
    let wait = body
        .find("wait(slice,stop,QUIESCE_POLL);")
        .expect("the slice waits");
    let age = body
        .find("platform.age_open_orders(clock.now());")
        .expect("the loop never ages the desk's open orders");
    assert!(
        wait < age,
        "the ageing call comes before the wait it follows"
    );
    // The call must be inside the sliced sleep's body: braces opened and
    // closed between the wait and the call are balanced (the early-stop
    // `if` below), and the for loop's own closing brace has not been passed.
    let mut depth = 0i32;
    for c in body[wait..age].chars() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                assert!(
                    depth >= 0,
                    "the ageing call is outside the sliced sleep's loop: {}",
                    &body[wait..age]
                );
            }
            _ => {}
        }
    }
    assert_eq!(depth, 0, "the ageing call is inside an unclosed block");
}

#[test]
fn the_ageing_tick_is_derived_from_the_desks_time_to_live() {
    let code = node();
    let compact: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    assert!(
        compact.contains("AGEING_TICK:Duration=qip_kernel::platform::OPEN_ORDER_AGEING_TICK;"),
        "AGEING_TICK is no longer the kernel's tick, half the desk's time to live"
    );
}

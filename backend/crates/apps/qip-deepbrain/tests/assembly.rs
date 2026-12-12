//! R12-GCP-8106: the stress analysis the Risk brain produces comes from the
//! platform the deployed node assembles, not from a platform a test built
//! beside it. `assemble` is the function `main` calls; this drives a held book
//! through it to SIMULATE and reads the stress report back.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::deployment::Deployment;
use qip_core::error::Result;
use qip_core::time::{Duration, Timestamp};
use qip_core::{Context, Decimal, ObjectId, dec};
use qip_deepbrain::assembly::{Inputs, assemble};
use qip_execution_engine::order::Side;
use qip_financial::asset_class::{InstrumentType, Sector};
use qip_financial::costs::LiquidityProfile;
use qip_financial::object::FinancialObject;
use qip_financial::quality::{DataQuality, Provenance};
use qip_financial::universe::Universe;
use qip_kernel::PlatformConfig;
use qip_kernel::cycle::Stage;
use qip_market::bar::{Bar, Interval};
use qip_market_ingestion::adapter::SensedRecord;
use qip_observability::Telemetry;
use qip_risk::limits::{Limit, LimitKind, LimitSet};
use std::sync::Arc;

fn start() -> Timestamp {
    Timestamp::from_secs(1_760_000_000)
}

fn object(symbol: &str) -> ObjectId {
    ObjectId::from_string(format!("obj-{symbol}"))
}

fn universe() -> Universe {
    let mut universe = Universe::new();
    for symbol in ["AAA", "BBB"] {
        universe
            .insert(
                FinancialObject::builder(
                    object(symbol),
                    symbol,
                    InstrumentType::CommonStock,
                    LiquidityProfile::listed(Decimal::from_int(5_000_000), 3.0),
                )
                .venue("XNYS")
                .sector(Sector::InformationTechnology)
                .price(dec!("100"))
                .provenance(Provenance::synthetic("test", start()))
                .build(start())
                .expect("valid object"),
            )
            .expect("insertable");
    }
    universe
}

fn inputs(deployment: Deployment, key: Option<&str>) -> Inputs {
    let config = PlatformConfig::default();
    let (context, _clock) = Context::deterministic(start(), config.seed);
    Inputs {
        config,
        context,
        telemetry: Telemetry::silent(),
        universe: universe(),
        limits: LimitSet::new("assembly-test").with(
            Limit::new("max-leverage", LimitKind::MaxLeverage { limit: 2.0 })
                .with_rationale("gross exposure is capped at 2x equity"),
        ),
        language_model: Arc::new(qip_ai::language::DeterministicModel::default()),
        envelope_key: key.map(str::to_string),
        deployment,
        central_horizons: None,
        promotion_eligibility: None,
    }
}

fn observations(symbol: &str, phase: f64) -> Vec<SensedRecord> {
    let mut price = 100.0_f64;
    (0..120)
        .map(|i| {
            let noise = ((f64::from(i) * 0.7548776662 + phase) % 1.0 - 0.5) * 0.02;
            let open = price;
            price *= 1.0 + noise;
            SensedRecord::Bar(Box::new(Bar {
                object_id: object(symbol),
                venue: "XNYS".to_string(),
                interval: Interval::Day,
                open_time: start().saturating_sub(Duration::from_days(120 - i64::from(i))),
                open: Decimal::from_f64(open).expect("finite"),
                high: Decimal::from_f64(open.max(price) * 1.002).expect("finite"),
                low: Decimal::from_f64(open.min(price) * 0.998).expect("finite"),
                close: Decimal::from_f64(price).expect("finite"),
                volume: dec!("1000000"),
                trade_count: 5_000,
                vwap: Decimal::from_f64((open + price) / 2.0),
                quality: DataQuality::default(),
            }))
        })
        .collect()
}

#[test]
fn the_assembled_node_stresses_the_book_it_holds() -> Result<()> {
    let mut node = assemble(inputs(Deployment::Local, None))?.platform;
    // Premise: before a position and history exist there is no report, so the
    // report below was produced by the held book and not by assembly itself.
    node.run_cycle(start());
    assert!(node.stress_report().is_none());

    node.observe(observations("AAA", 0.0));
    node.observe(observations("BBB", 0.31));
    let order = node.order_from(
        object("AAA"),
        Side::Buy,
        dec!("100"),
        dec!("100"),
        "prop-assembly",
        vec!["hyp-assembly".to_string()],
        start(),
    );
    node.submit_order(order, start())?;
    let report = node.run_cycle(start().saturating_add(Duration::from_days(1)));

    let stress = node.stress_report().expect("the held book is stressed");
    assert!(!stress.scenarios.is_empty());
    assert!(stress.worst().unwrap().loss_fraction > 0.0);
    assert!(report.stage(Stage::Simulate).unwrap().produced > 0);
    Ok(())
}

#[test]
fn assembly_refuses_a_deployment_that_would_sign_on_the_seed_derived_key() {
    // The trust root is part of the composition: a deployed process with no
    // operator key stops here, which is what `main` relies on.
    let refused = assemble(inputs(Deployment::Dev, None)).unwrap_err();
    assert!(refused.message().contains("seed"), "{}", refused.message());
    let keyed = assemble(inputs(
        Deployment::Dev,
        Some("an-operator-key-for-the-test-00000000"),
    ));
    if let Err(error) = &keyed {
        panic!("{}", error.message());
    }
}

/// R12-GCP-8106: the central policy envelope — the budgets, the drawdown
/// schedule, the envelope validity and the §23.4 horizon policy the plane
/// sizes and signs grants under — is built by `assemble` from what `main`
/// read, not inline in `main` beside it. A test of `assemble` therefore reads
/// the terms the deployed node runs on.
///
/// Mutations: drop the `with_central` overlay from `assemble` (the horizons
/// are lost and the gate does not arm); build `central_config` without the
/// horizons (the same).
#[test]
fn the_assembled_node_runs_under_the_central_policy_envelope_main_read() -> Result<()> {
    use qip_kernel::central::{CentralConfig, HorizonPolicy};
    let policy: HorizonPolicy = serde_json::from_str(
        r#"{
            "available_inventory": 10000000,
            "deployable_capital": 0,
            "capital_not_reserved_for_calls": 0,
            "reserved_capital": 0,
            "claims": [
                { "strategy": "strat-test", "source": "test", "horizon": "hours_to_days" }
            ],
            "despite": null
        }"#,
    )
    .expect("the policy parses");

    // Premise: without a stated policy the assembled plane holds none, and
    // the gate stays unarmed, so the arming below is the policy's doing.
    let mut bare = assemble(inputs(Deployment::Local, None))?.platform;
    assert_eq!(bare.central().config().horizons, None);
    assert!(bare.arm_horizon_gate(start())?.is_none());

    // A caller's own central plane on `config` is replaced, not kept: the
    // envelope is the assembly's, whatever the caller set.
    let mut stated = inputs(Deployment::Local, None);
    stated.config = stated.config.with_central(CentralConfig {
        envelope_validity: Duration::from_secs(1),
        ..CentralConfig::default()
    });
    stated.central_horizons = Some(policy.clone());
    let mut node = assemble(stated)?.platform;

    let defaults = CentralConfig::default();
    let config = node.central().config();
    assert_eq!(config.horizons.as_ref(), Some(&policy));
    assert_eq!(config.envelope_validity, defaults.envelope_validity);
    assert_ne!(
        defaults.envelope_validity,
        Duration::from_secs(1),
        "premise: the caller's validity differs from the default"
    );
    assert_eq!(config.total_budget, defaults.total_budget);
    assert_eq!(config.per_strategy, defaults.per_strategy);
    assert_eq!(config.per_cell, defaults.per_cell);
    assert_eq!(config.drawdown, defaults.drawdown);
    assert!(
        node.arm_horizon_gate(start())?.is_some(),
        "the horizon policy main read did not arm the assembled plane's gate"
    );
    Ok(())
}

/// R12-GOV-6116: the register the root armed from the committed seed is the
/// one the assembled plane judges promotions against, beside the horizons and
/// not instead of them.
///
/// Mutation: drop `promotion_eligibility` from `central_config` (the plane is
/// unarmed and the first assertion fails).
#[test]
fn the_assembled_plane_carries_the_promotion_register_the_root_armed() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../../data/datasets/paper-eligibility.json"
    );
    let armed = qip_kernel::central::PromotionEligibility::load_seed(path, &universe())
        .expect("the committed seed arms for the test catalogue");
    let mut stated = inputs(Deployment::Local, None);
    stated.promotion_eligibility = Some(armed.clone());
    let assembled = assemble(stated).expect("assembles");
    assert_eq!(
        assembled
            .platform
            .central()
            .config()
            .promotion_eligibility
            .as_ref(),
        Some(&armed)
    );
    let unarmed = assemble(inputs(Deployment::Local, None)).expect("assembles");
    assert!(
        unarmed
            .platform
            .central()
            .config()
            .promotion_eligibility
            .is_none(),
        "premise: the fixture without a register assembles unarmed"
    );
}

/// R12-GOV-6116, round 49: the register the deployed root arms, built through
/// the one function `main.rs` calls, over the committed seed and the
/// committed catalogue as the node sizes against it. The register asks about
/// the foundry's venue beside the seed's own venues.
///
/// The root built this register inline until round 49, so dropping
/// `with_foundry_venue` there survived every test: the tests armed their own
/// copy. Mutation: drop `with_foundry_venue` inside
/// `assembly::armed_promotion_register` (the foundry venue is missing and
/// this fails).
#[test]
fn the_root_arming_includes_the_foundry_venue() -> Result<()> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../..");
    let catalogue = qip_financial::catalogue::load(
        &std::fs::read_to_string(format!("{root}/data/datasets/universe.json"))?,
        // Read as of an instant after the catalogue's own date; only its
        // instruments are used.
        Timestamp::from_secs(1_798_761_600),
    )?
    .universe;
    let (deployed, _) = qip_deepbrain::reference::node_assembly(
        catalogue,
        false,
        false,
        7,
        Duration::from_mins(1),
        start(),
    )?;
    let armed = qip_deepbrain::assembly::armed_promotion_register(
        &format!("{root}/data/datasets/paper-eligibility.json"),
        &deployed,
    )?;
    for venue in [qip_deepbrain::evolution::FOUNDRY_VENUE, "XCME", "OTC"] {
        assert!(
            armed.venues.iter().any(|v| v == venue),
            "the root's register does not ask about {venue}: {:?}",
            armed.venues
        );
    }
    Ok(())
}

/// R12-GOV-6116, round 53: `main.rs` arms the promotion register through
/// `assembly::armed_promotion_register` and nothing else, and hands that
/// register, untouched, to `assemble`.
///
/// The test above proves the function arms the foundry's venue; nothing
/// proved the root calls it. Round 53's tests lens found that reverting
/// `main.rs` to an inline `PromotionEligibility::load_seed` — the register
/// without the foundry venue — survived every test, which is round 49's gap
/// again one seam up: a fixed function the root has stopped calling. A
/// binary cannot be called from a test, so this pins the seam by its
/// whitespace-squeezed call text, as `contract_rule.rs` pins the platform's.
///
/// Comments are dropped before any check — line and block, nested, wherever
/// they start (`strip_comments`). A comment that names `load_seed` or
/// `with_foundry_venue` while explaining the seam is prose, not arming, and a
/// check that read prose would refuse the first comment that described the
/// code correctly. Until round 53's second pass only lines that open with
/// `//` were dropped, so the three seams copied into a `/* ... */` block read
/// as code and a root handing `assemble` no register passed; the sibling
/// below proves that copy now fails.
///
/// Mutations (each made in `main.rs`, which must still compile, since the
/// test binary builds beside the bin): the call replaced by an inline
/// `load_seed` fails the first seam; an inline `load_seed` shadowing the
/// armed register fails the `load_seed` check; a `with_foundry_venue`
/// re-applied after the match fails that check; a register rebuilt by
/// `from_seed_for_universe` fails the `PromotionEligibility` check;
/// `Some(promotion_eligibility).filter(|_| false)` at `assemble` fails the
/// hand-off seam; the three seams moved into a block comment while `run`
/// hands `None` fails the first seam (round 53, second pass).
#[test]
fn the_deep_brains_main_arms_promotion_only_through_armed_promotion_register() {
    // Code only, squeezed: every comment is dropped, then all whitespace, so
    // a reformat moves no seam.
    let code = |file: &str| squeezed(&root_source(file).code);
    let main = code("src/main.rs");
    let assembly = code("src/assembly.rs");
    // Premise: main.rs was read, and the comment filter left its code.
    assert!(
        main.contains("fnmain(") && main.contains("qip_deepbrain::assembly::assemble("),
        "premise: src/main.rs was not read as the deep brain's root"
    );
    // Premise: the spellings refused below are the ones the arming really
    // uses, so an absence is an absence of the call and not of a typo.
    for spelling in [
        "pubfnarmed_promotion_register(",
        "PromotionEligibility::load_seed(",
        "with_foundry_venue(",
    ] {
        assert!(
            assembly.contains(spelling),
            "premise: assembly.rs does not carry `{spelling}`"
        );
    }

    for seam in [
        // The register is the one function's, over the universe the platform
        // sizes against, passed through the `Ok` arm unchanged.
        "letpromotion_eligibility=matchqip_deepbrain::assembly::armed_promotion_register(\
         qip_kernel::central::PromotionEligibility::seed_path(",
        "),&platform_universe,){Ok(armed)=>armed,Err(error)=>{",
        // And it is that register `assemble` is handed.
        "promotion_eligibility:Some(promotion_eligibility),})?;",
    ] {
        assert!(
            main.contains(seam),
            "main.rs no longer arms promotion through \
             assembly::armed_promotion_register as the tests build it: `{seam}` is gone"
        );
    }
    assert!(
        !main.contains("load_seed"),
        "main.rs loads the eligibility seed itself; arm through \
         assembly::armed_promotion_register, which adds the foundry's venue"
    );
    assert!(
        !main.contains("with_foundry_venue"),
        "main.rs applies with_foundry_venue itself; the arming is \
         assembly::armed_promotion_register's alone, so the tests build what runs"
    );
    assert_eq!(
        main.matches("PromotionEligibility").count(),
        main.matches("PromotionEligibility::seed_path(").count(),
        "main.rs names PromotionEligibility outside its seed_path call, so it builds \
         or reshapes a register the tests do not"
    );
}

/// R12-GOV-6116, round 53, second pass: `main.rs` neither reshapes nor
/// disarms the register it armed, and does not keep the arming somewhere the
/// compiled root never runs.
///
/// The test above pins three squeezed seams and refuses `load_seed`,
/// `with_foundry_venue` and any `PromotionEligibility` outside `seed_path`.
/// An independent review proved two edits to `main.rs` that compile and pass
/// it while undoing the arming: the register reshaped after the match through
/// its public field (`let promotion_eligibility = { let mut armed =
/// promotion_eligibility; armed.venues.retain(..); armed };`, which drops the
/// foundry's venue), and the factory disarmed after assembly
/// (`std::mem::take(platform.central_mut().factory_mut())` put back
/// `.with_promotion_eligibility(None)`). Less realistic, but as silent: the
/// three seams copied into `#[cfg(any())]` dead code or a block comment while
/// `run` hands `assemble` no register. Each rule below closes one of those
/// shapes, read from the comment-free skeleton (string and character
/// contents dropped, so a message that names a token is not code naming it),
/// and each is as narrow as the shape:
///
/// - `promotion_eligibility` occurs exactly at its three sites — the
///   let-match that binds the armed register, and the field and value of the
///   hand-off to `assemble` — once each and nowhere else. Rebinding, a second
///   hand-off or a copy beside a live `None` names it again. Not over-broad:
///   that is today's code token for token, and a message or comment naming it
///   is not read.
/// - No `with_promotion_eligibility`, `factory_mut`, `central_mut` or
///   `set_central`, and no `.venues` field access. The first two are the
///   review's disarm; `central_mut` is the only road to the factory from a
///   root and `set_central` replaces the plane `assemble` armed, which
///   disarms as surely. Not over-broad: `main.rs` code names none of them
///   today, assembly installs the trust root through `set_central` inside
///   `trust::harden_central`, the kernel gave roots
///   `Platform::install_envelope_signer` so that none is handed
///   `central_mut` (`qip-api`'s boundary test refuses it), and a root has no
///   business reading a register's venues: what it should ask about is
///   `armed_promotion_register`'s answer.
/// - Every `promotion_eligibility` sits inside `fn run`'s body, and that body
///   carries no `cfg(` or `cfg_attr(` attribute. A gated copy inside `run`
///   or in a gated item beside it is code the compiled root never runs. Not
///   over-broad: `run`'s body has no conditional compilation today, and the
///   rest of `main.rs` — its `#[cfg(test)]` module among it — may keep or add
///   its own. `cfg!` is not refused: it compiles both arms, as `if false`
///   does, and a live `None` beside a dead arm already names the binding a
///   fourth time.
///
/// Mutations (each in `main.rs`; the bin compiled for each): the review's
/// reshape fails the site count and the `.venues` refusal; the review's
/// disarm fails `central_mut`, `factory_mut` and `with_promotion_eligibility`;
/// a `set_central` of a fresh plane fails that refusal; the seams copied into
/// a `#[cfg(any())]` block inside `run` while `run` hands `None` fail the
/// site count and the `cfg(` refusal; the same copy in a `#[cfg(any())]`
/// function beside `run` fails the site count and the inside-`run` rule.
/// Control: comments of every form naming every refused token pass.
#[test]
fn the_deep_brains_main_neither_reshapes_nor_disarms_nor_hides_the_register_it_arms() {
    let main = tokens(&root_source("src/main.rs").skeleton);

    // Premise: the body `main` runs is found, once, and closes.
    let headers = windows_at(&main, &["fn", "run", "(", ")"]);
    assert_eq!(
        headers.len(),
        1,
        "premise: main.rs declares `fn run()` once, the body `main` calls"
    );
    let open = headers
        .first()
        .and_then(|header| (*header..main.len()).find(|index| main[*index] == "{"))
        .expect("premise: `fn run()` has a body");
    let mut depth = 0_usize;
    let close = (open..main.len())
        .find(|index| {
            match main[*index].as_str() {
                "{" => depth += 1,
                "}" => depth -= 1,
                _ => {}
            }
            depth == 0
        })
        .expect("premise: `fn run()`'s body closes");
    let run = open..=close;

    let mut violations = Vec::new();

    // The three sites, each named, each once.
    let binding = windows_at(&main, &["let", "promotion_eligibility", "=", "match"]);
    let hand_off = windows_at(
        &main,
        &[
            "promotion_eligibility",
            ":",
            "Some",
            "(",
            "promotion_eligibility",
            ")",
        ],
    );
    for (site, found) in [
        ("the let-match binding the armed register", &binding),
        (
            "the hand-off `promotion_eligibility: Some(promotion_eligibility)`",
            &hand_off,
        ),
    ] {
        if found.len() != 1 {
            violations.push(format!("{site} occurs {} time(s), not once", found.len()));
        }
    }
    let sites: Vec<usize> = binding
        .iter()
        .map(|index| index + 1)
        .chain(hand_off.iter().flat_map(|index| [*index, index + 4]))
        .collect();
    for (index, token) in main.iter().enumerate() {
        if token != "promotion_eligibility" {
            continue;
        }
        if !sites.contains(&index) {
            violations.push(format!(
                "`promotion_eligibility` outside its three sites, so the register is rebound \
                 or a second path hands one: `{}`",
                around(&main, index)
            ));
        }
        if !run.contains(&index) {
            violations.push(format!(
                "`promotion_eligibility` outside `fn run`'s body, where the compiled root \
                 does not arm: `{}`",
                around(&main, index)
            ));
        }
    }

    // Nothing reaches the plane, the factory or a register's venues.
    for (index, token) in main.iter().enumerate() {
        let after_dot = |back: usize| {
            index
                .checked_sub(back)
                .and_then(|before| main.get(before))
                .is_some_and(|before| before == ".")
        };
        let why = match token.as_str() {
            "with_promotion_eligibility" => "re-arms or disarms the factory's register",
            "factory_mut" => "reaches the strategy factory promotions are judged by",
            "central_mut" => "reaches every mutator the central plane has",
            "set_central" => "replaces the central plane `assemble` armed",
            "venues" if after_dot(1) && !after_dot(2) => "reads or edits a register's venues",
            _ => continue,
        };
        violations.push(format!("`{token}` {why}: `{}`", around(&main, index)));
    }

    // Nothing in `run` is compiled conditionally.
    for index in run.clone() {
        if matches!(main[index].as_str(), "cfg" | "cfg_attr")
            && main.get(index + 1).is_some_and(|next| next == "(")
        {
            violations.push(format!(
                "conditional compilation inside `fn run`'s body, behind which a copy of the \
                 arming never runs: `{}`",
                around(&main, index)
            ));
        }
    }

    assert!(
        violations.is_empty(),
        "main.rs reshapes, disarms or hides the register it arms through \
         assembly::armed_promotion_register:\n{}",
        violations.join("\n")
    );
}

/// The stripper the root pins read through is a lexer, not a line filter:
/// nested block comments and trailing line comments go, while a `//` or `/*`
/// inside a string, a `"` inside a raw string or a character literal, and a
/// lifetime stay code. The skeleton keeps only the literals' delimiters.
///
/// Mutation: block comments counted without nesting (the inner `*/` closes
/// the comment) fails this, and so does a `"` arm that does not skip an
/// escaped character.
#[test]
fn the_root_pins_strip_comments_as_rust_lexes_them() {
    let source = "a /* b /* c */ d */ e // f\n\
                  g(\"h // i /* j \\\" k\", r#\"l \" m\"#, '\"', b'n', &'static o) /** p */ q";
    let stripped = strip_comments(source);
    assert_eq!(
        squeezed(&stripped.code),
        "aeg(\"h//i/*j\\\"k\",r#\"l\"m\"#,'\"',b'n',&'statico)q"
    );
    assert_eq!(
        squeezed(&stripped.skeleton),
        "aeg(\"\",\"\",'',b'',&'statico)q"
    );
}

/// One file of the deep brain's source with every comment removed, in two
/// views. `code` keeps string and character literals whole, as the seam
/// checks have always read them; `skeleton` keeps only their delimiters, so a
/// message that names a refused token is not read as code naming it.
struct Stripped {
    code: String,
    skeleton: String,
}

fn root_source(file: &str) -> Stripped {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    strip_comments(
        &std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{file}: {error}")),
    )
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect()
}

fn is_identifier(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Strip Rust comments as the compiler does, by lexing.
///
/// Round 53's first pass dropped lines that open with `//`, and its second
/// review proved that blind: the three seams copied into a `/* ... */` block
/// read as code, so a root handing `assemble` no register while a comment
/// carried the arming passed. Block comments nest, as Rust's do; a comment
/// separates tokens, as whitespace does. Strings are tracked so the `//` in
/// `"https://..."` opens no comment, raw strings so a `"` inside `r#"..."#`
/// closes nothing, and character literals so `'"'` opens no string; a
/// lifetime (`'static`) is none of these.
fn strip_comments(source: &str) -> Stripped {
    let chars: Vec<char> = source.chars().collect();
    let at = |index: usize| chars.get(index).copied();
    let literal = |start: usize, end: usize| -> String {
        chars[start..end.min(chars.len())].iter().collect()
    };
    // Where a raw string that opens at `start` (its `r`) ends, if one does.
    let raw_end = |start: usize| -> Option<usize> {
        let mut quote = start + 1;
        while at(quote) == Some('#') {
            quote += 1;
        }
        if at(quote) != Some('"') {
            return None;
        }
        let hashes = quote - start - 1;
        let mut index = quote + 1;
        loop {
            match at(index) {
                None => return Some(index),
                Some('"') if (1..=hashes).all(|hash| at(index + hash) == Some('#')) => {
                    return Some(index + 1 + hashes);
                }
                Some(_) => index += 1,
            }
        }
    };
    let mut out = Stripped {
        code: String::new(),
        skeleton: String::new(),
    };
    let mut i = 0;
    while let Some(c) = at(i) {
        let next = at(i + 1);
        // A raw string's `r` starts a token, or follows a `b` or `c` that does.
        let starts_token = |index: usize| {
            index
                .checked_sub(1)
                .and_then(at)
                .is_none_or(|before| !is_identifier(before))
        };
        let prefixed = i
            .checked_sub(1)
            .is_some_and(|prefix| matches!(at(prefix), Some('b' | 'c')) && starts_token(prefix));
        let raw = (c == 'r' && (starts_token(i) || prefixed))
            .then(|| raw_end(i))
            .flatten();
        let character = (c == '\'')
            .then(|| {
                if next == Some('\\') {
                    (i + 3..=chars.len())
                        .find(|end| at(*end).is_none_or(|c| c == '\''))
                        .map(|end| end + 1)
                } else if next.is_some_and(|c| c != '\'') && at(i + 2) == Some('\'') {
                    Some(i + 3)
                } else {
                    None
                }
            })
            .flatten();
        if c == '/' && next == Some('/') {
            while at(i).is_some_and(|c| c != '\n') {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0_usize;
            while let Some(c) = at(i) {
                if c == '/' && at(i + 1) == Some('*') {
                    depth += 1;
                    i += 2;
                } else if c == '*' && at(i + 1) == Some('/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
            out.code.push(' ');
            out.skeleton.push(' ');
        } else if c == '"' {
            let start = i;
            i += 1;
            while let Some(c) = at(i) {
                i += if c == '\\' { 2 } else { 1 };
                if c == '"' {
                    break;
                }
            }
            out.code.push_str(&literal(start, i));
            out.skeleton.push_str("\"\"");
        } else if let Some(end) = raw {
            out.code.push_str(&literal(i, end));
            out.skeleton.push_str("\"\"");
            i = end;
        } else if let Some(end) = character {
            out.code.push_str(&literal(i, end));
            out.skeleton.push_str("''");
            i = end;
        } else {
            out.code.push(c);
            out.skeleton.push(c);
            i += 1;
        }
    }
    out
}

/// The skeleton as tokens: an identifier (a maximal run of letters, digits
/// and `_`) is one token and every other non-blank character is its own, so
/// a count of `promotion_eligibility` counts that identifier, never
/// `with_promotion_eligibility`, and never a keyword a squeeze fused to it.
fn tokens(skeleton: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    for c in skeleton.chars() {
        if is_identifier(c) {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
        if !c.is_whitespace() {
            out.push(c.to_string());
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// Every index at which `pattern` starts in `tokens`.
fn windows_at(tokens: &[String], pattern: &[&str]) -> Vec<usize> {
    tokens
        .windows(pattern.len())
        .enumerate()
        .filter(|(_, window)| {
            window
                .iter()
                .zip(pattern)
                .all(|(token, want)| token == want)
        })
        .map(|(index, _)| index)
        .collect()
}

/// The tokens around `index`, squeezed, for a refusal that says where.
fn around(tokens: &[String], index: usize) -> String {
    tokens[index.saturating_sub(8)..(index + 9).min(tokens.len())].concat()
}

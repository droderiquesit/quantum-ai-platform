//! R12-RISK-1043 (owner decision 13 of 2026-11-29, reading ADR 0021): money
//! movement reaches the transfer gate's seven deterministic checks only as a
//! gate command an operator declared, and nothing in production code mints
//! one.
//!
//! The gate itself is proven where it runs: `qip-api/tests/fabric.rs` drives
//! declared transfers through `Platform::decide_fabric` and shows every one
//! over a cap vetoed whole. What that cannot show is the other half of the
//! bound, which is about code that does not exist: a gate command carries
//! three enforcement attestations and a stated corridor ruling, and a
//! process that built one from its own plan would be attesting to itself.
//! The capital engine's pre-positioning plan and the fabric's rebalance
//! proposals both build `TransferIntent` records, which are permitted and
//! attest nothing; the day one of them is wrapped in a `GateCommand` the
//! control starts weighing inputs the machine invented, and every existing
//! test still passes.
//!
//! So this suite reads the production source and holds four things:
//!
//! 1. no production line builds a `GateCommand` (a struct literal, or an
//!    `impl` that could hold a constructor);
//! 2. every production mention of the `Gate` variant of `FabricCommand` is a
//!    pattern that reads one, never an expression that makes one;
//! 3. `decide_fabric` is called from the declaration's apply loop, and
//!    otherwise only with a wallet command built at the call;
//! 4. the declaration is decoded and applied from `qip-api`'s `FabricFeed`
//!    and nowhere else.
//!
//! Together: the one way a `FabricCommand::Gate` value comes to exist in a
//! shipped process is serde decoding the operator's declaration file.
//!
//! A source scan and not a type-level guarantee, and it says so: the fields
//! of `GateCommand` are public because the declaration and the replay both
//! decode it, so the type system cannot hold this. The scan fails loudly on
//! a count when the shapes it reads change, rather than passing quietly.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::{Path, PathBuf};

const FABRIC_JOURNAL: &str = "services/qip-capital-fabric/src/journal.rs";
const DECLARATION: &str = "runtime/qip-kernel/src/fabric_declaration.rs";
const PLATFORM: &str = "runtime/qip-kernel/src/platform.rs";
const FABRIC_FEED: &str = "apps/qip-api/src/fabric.rs";

fn crates_root() -> PathBuf {
    qip_acceptance::repository_root().join("backend/crates")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every production source file: `src/` of every crate under the production
/// groups, never a crate's `tests/`, `benches/` or `examples/`.
fn production_files() -> Vec<PathBuf> {
    let root = crates_root();
    let mut files = Vec::new();
    for group in [
        "libs", "services", "runtime", "apps", "edge", "agents", "quant",
    ] {
        let Ok(members) = std::fs::read_dir(root.join(group)) else {
            continue;
        };
        for member in members.flatten() {
            rust_files(&member.path().join("src"), &mut files);
        }
    }
    files.sort();
    files
}

/// `(line number, code)` with every `#[cfg(test)]` item and every comment
/// removed. The scanner `order_placement_paths.rs` uses, for the reason it
/// gives: a `#[cfg(test)] mod` is skipped to its matching brace, not to end
/// of file.
fn production_lines(source: &str) -> Vec<(usize, String)> {
    let mut kept = Vec::new();
    let mut depth_to_close: Option<i64> = None;
    let mut pending_skip = false;
    for (index, raw) in source.lines().enumerate() {
        let code = raw.split("//").next().unwrap_or("").to_string();
        let trimmed = code.trim();
        if let Some(depth) = depth_to_close.as_mut() {
            *depth += code.matches('{').count() as i64 - code.matches('}').count() as i64;
            if *depth <= 0 {
                depth_to_close = None;
            }
            continue;
        }
        if trimmed.starts_with("#[cfg(test)]") {
            pending_skip = true;
            continue;
        }
        if pending_skip {
            if trimmed.starts_with("#[") || trimmed.is_empty() {
                continue;
            }
            pending_skip = false;
            let opened = code.matches('{').count() as i64;
            let closed = code.matches('}').count() as i64;
            if opened > closed {
                depth_to_close = Some(opened - closed);
            }
            continue;
        }
        kept.push((index + 1, code));
    }
    kept
}

fn relative(file: &Path) -> String {
    file.strip_prefix(crates_root())
        .expect("under backend/crates")
        .to_string_lossy()
        .replace('\\', "/")
}

/// Every production file as `(relative path, production lines)`.
fn production() -> Vec<(String, Vec<(usize, String)>)> {
    let files = production_files();
    assert!(
        files.len() > 100,
        "premise: the scan found the workspace's production source, not an empty directory: {} \
         file(s)",
        files.len()
    );
    files
        .iter()
        .map(|file| {
            let text = std::fs::read_to_string(file).expect("a source file is readable");
            (relative(file), production_lines(&text))
        })
        .collect()
}

/// Byte offsets of `token` in `code` where it stands as a whole path
/// segment: not preceded by an identifier character. `Declaration::parse(`
/// is a substring of `YieldShelfDeclaration::parse(`, and a match on the
/// substring would count the yield shelf's decode as the fabric's.
fn delimited(code: &str, token: &str) -> Vec<usize> {
    code.match_indices(token)
        .map(|(at, _)| at)
        .filter(|at| {
            code[..*at]
                .chars()
                .next_back()
                .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
        })
        .collect()
}

/// Whether the `Gate(` variant mention starting at `at` (the offset of the
/// opening parenthesis) is a pattern: its matching parenthesis is followed
/// by a match arm's `=>` or by the `=` of an `if let` or `let`. Anything
/// else is an expression, which makes a value.
fn reads_and_does_not_make(code: &str, open: usize) -> bool {
    let mut depth = 0i64;
    for (offset, c) in code[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let after = code[open + offset + 1..].trim_start();
                    return after.starts_with("=>")
                        || (after.starts_with('=') && !after.starts_with("=="));
                }
            }
            _ => {}
        }
    }
    false
}

/// Every production mention of the `Gate` variant: `FabricCommand::Gate(`
/// anywhere, and `Self::Gate(` inside the file that declares the enum.
/// Returns `(file, line, code, is a pattern)`.
fn gate_variant_mentions(
    production: &[(String, Vec<(usize, String)>)],
) -> Vec<(String, usize, String, bool)> {
    let mut found = Vec::new();
    for (file, lines) in production {
        for (line, code) in lines {
            let mut tokens = vec!["FabricCommand::Gate("];
            if file == FABRIC_JOURNAL {
                tokens.push("Self::Gate(");
            }
            for token in tokens {
                for at in delimited(code, token) {
                    let open = at + token.len() - 1;
                    found.push((
                        file.clone(),
                        *line,
                        code.trim().to_string(),
                        reads_and_does_not_make(code, open),
                    ));
                }
            }
        }
    }
    found
}

/// The classifier's own premise, on literals: it calls a construction a
/// construction and a pattern a pattern. Without this, a classifier that
/// answered "pattern" for everything would pass the scan below on any tree.
#[test]
fn the_scan_tells_a_gate_command_being_built_from_one_being_read() {
    let token = "FabricCommand::Gate(";
    let verdict = |code: &str| -> Vec<bool> {
        delimited(code, token)
            .into_iter()
            .map(|at| reads_and_does_not_make(code, at + token.len() - 1))
            .collect()
    };
    for pattern in [
        "        if let FabricCommand::Gate(gate) = &mut command",
        "            FabricCommand::Gate(gate) => FabricOutcome::Gate(self.execute_gate(gate)),",
        "        let FabricCommand::Gate(gate) = command else {",
    ] {
        assert_eq!(verdict(pattern), vec![true], "{pattern}");
    }
    for construction in [
        "        let command = FabricCommand::Gate(GateCommand {",
        "        platform.decide_fabric(FabricCommand::Gate(gate), now)?;",
        "        Ok(FabricCommand::Gate(command))",
        "        if command == FabricCommand::Gate(gate) {",
        "        FabricCommand::Gate(",
    ] {
        assert_eq!(verdict(construction), vec![false], "{construction}");
    }
    // The substring trap: a longer path ending in the token is not it.
    assert!(delimited("OtherFabricCommand::Gate(x)", token).is_empty());
    assert_eq!(
        delimited("YieldShelfDeclaration::parse(text)", "Declaration::parse(").len(),
        0
    );
    assert_eq!(
        delimited("let d = Declaration::parse(&text)?;", "Declaration::parse(").len(),
        1
    );
}

/// No production code builds a gate command. The only way one comes to exist
/// in a shipped process is the serde decode of the operator's declaration.
///
/// Mutations, each restored and compared identical: append to qip-kernel's
/// `pre_positioning.rs` a function returning `FabricCommand::Gate(command)`
/// — the variant assertion fails naming the file and line; append one
/// holding a `GateCommand { ..template }` literal — the literal assertion
/// fails.
#[test]
fn no_production_code_builds_a_gate_command() {
    let production = production();

    // Premise: the scan sees the type and the variant at all.
    let declared: Vec<String> = production
        .iter()
        .flat_map(|(file, lines)| {
            lines
                .iter()
                .filter(|(_, code)| !delimited(code, "struct GateCommand {").is_empty())
                .map(move |(line, _)| format!("{file}:{line}"))
        })
        .collect();
    assert_eq!(
        declared.len(),
        1,
        "premise: `GateCommand` is declared once: {declared:?}"
    );
    assert!(
        declared[0].starts_with(FABRIC_JOURNAL),
        "premise: and in the fabric's journal: {declared:?}"
    );

    // 1. No struct literal and no `impl` that could hold a constructor. A
    //    function whose return type is `GateCommand` is caught here too (its
    //    signature ends `GateCommand {`), which is wanted: a production
    //    function that returns one is a constructor by another name.
    let built: Vec<String> = production
        .iter()
        .flat_map(|(file, lines)| {
            lines
                .iter()
                .filter(|(_, code)| {
                    let literal = delimited(code, "GateCommand {").len()
                        - delimited(code, "struct GateCommand {").len().min(1)
                            * usize::from(code.contains("struct GateCommand {"));
                    literal > 0
                        || !delimited(code, "impl GateCommand").is_empty()
                        || !delimited(code, "GateCommand::").is_empty()
                })
                .map(move |(line, code)| format!("{file}:{line}: {}", code.trim()))
        })
        .collect();
    assert!(
        built.is_empty(),
        "production code builds a `GateCommand`. A gate command carries attestations an operator \
         establishes out of band; a process that builds one attests to itself (ADR 0021, owner \
         decision 13 of 2026-11-29). Declare it in the capital-fabric declaration file \
         instead:\n{}",
        built.join("\n")
    );

    // 2. Every mention of the variant reads one.
    let mentions = gate_variant_mentions(&production);
    let patterns: Vec<&(String, usize, String, bool)> =
        mentions.iter().filter(|mention| mention.3).collect();
    assert!(
        patterns.iter().any(|mention| mention.0 == FABRIC_JOURNAL)
            && patterns.iter().any(|mention| mention.0 == PLATFORM),
        "premise: the scan found the places that read a gate command (the journal's dispatch and \
         the kernel's ruling check), so an empty list of constructions is not an empty scan: \
         {mentions:?}"
    );
    let made: Vec<String> = mentions
        .iter()
        .filter(|mention| !mention.3)
        .map(|(file, line, code, _)| format!("{file}:{line}: {code}"))
        .collect();
    assert!(
        made.is_empty(),
        "production code makes a `FabricCommand::Gate` value. The transfer gate weighs only what \
         an operator declared (ADR 0021, owner decision 13 of 2026-11-29); state the transfer in \
         the capital-fabric declaration file instead:\n{}",
        made.join("\n")
    );
}

/// The gate is reached from the declaration and from nothing else:
/// `decide_fabric` is called by the declaration's apply loop, and otherwise
/// only with a wallet command built at the call; and the declaration is
/// decoded and applied from `qip-api`'s `FabricFeed` alone.
///
/// Mutations, each restored and compared identical: add to qip-kernel's
/// `pre_positioning.rs` a function calling `platform.decide_fabric(command,
/// now)` — the caller assertion fails naming it; add a second
/// `Declaration::parse(` caller in `qip-deepbrain` — the decode assertion
/// fails.
#[test]
fn the_gate_is_reached_only_through_the_declared_command_file() {
    let production = production();

    // `decide_fabric` callers. The definition is `fn decide_fabric(`; a call
    // is `.decide_fabric(`.
    let mut declared_calls = 0;
    let mut wallet_calls = 0;
    let mut other_calls = Vec::new();
    for (file, lines) in &production {
        for (position, (line, code)) in lines.iter().enumerate() {
            for _ in code.match_indices(".decide_fabric(") {
                if file == DECLARATION {
                    declared_calls += 1;
                    continue;
                }
                // A wallet command built at the call: the argument, on this
                // line or the next line of code, opens with the variant.
                let same = code
                    .split(".decide_fabric(")
                    .nth(1)
                    .unwrap_or("")
                    .trim_start()
                    .to_string();
                let next = lines
                    .get(position + 1)
                    .map(|(_, code)| code.trim_start().to_string())
                    .unwrap_or_default();
                let argument = if same.is_empty() { next } else { same };
                if file == PLATFORM && argument.starts_with("FabricCommand::Wallet(") {
                    wallet_calls += 1;
                } else {
                    other_calls.push(format!("{file}:{line}: {}", code.trim()));
                }
            }
        }
    }
    assert_eq!(
        declared_calls, 1,
        "premise: the declaration's apply loop calls `decide_fabric` once"
    );
    assert!(
        wallet_calls >= 1,
        "premise: the kernel's wallet reconciliation calls `decide_fabric` with a wallet command"
    );
    assert!(
        other_calls.is_empty(),
        "`decide_fabric` has a production caller that is neither the declaration's apply loop \
         nor a wallet command built at the call. Whatever it passes could be a gate command the \
         process made; route it through the capital-fabric declaration, or build the wallet \
         command at the call:\n{}",
        other_calls.join("\n")
    );

    // The decode and the apply, each from `FabricFeed` alone.
    for (token, what) in [
        ("Declaration::parse(", "decodes the declaration"),
        (".apply_counting(", "applies the declaration"),
        (".apply_into(", "applies the declaration"),
    ] {
        let callers: Vec<String> = production
            .iter()
            .filter(|(file, _)| file != DECLARATION)
            .flat_map(|(file, lines)| {
                lines
                    .iter()
                    .filter(|(_, code)| {
                        !delimited(code, token).is_empty() || {
                            token.starts_with('.') && code.contains(token)
                        }
                    })
                    .map(move |(line, _)| format!("{file}:{line}"))
            })
            .collect();
        if token == ".apply_into(" {
            // The wrapper has no production caller today; if it gains one it
            // must be the feed.
            assert!(
                callers.iter().all(|caller| caller.starts_with(FABRIC_FEED)),
                "something other than qip-api's FabricFeed {what}: {callers:?}"
            );
            continue;
        }
        assert_eq!(
            callers.len(),
            1,
            "premise: exactly one production site {what}: {callers:?}"
        );
        assert!(
            callers[0].starts_with(FABRIC_FEED),
            "something other than qip-api's FabricFeed {what}: {callers:?}"
        );
    }
}

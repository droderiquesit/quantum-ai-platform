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
//! So this suite reads the production source and pins, by name and by
//! count, every place the gate's types and entry points may appear:
//!
//! 1. `GateCommand` is named in one file, in three known shapes (its
//!    declaration, the variant that carries it, the gate's own parameter),
//!    so no literal, constructor, alias or typed decode of one exists;
//! 2. `FabricCommand` is named in three files; it is never aliased, glob
//!    imported or decoded outside the declaration; and every mention of its
//!    `Gate` variant is a pattern that reads one, never an expression or a
//!    function value that makes one;
//! 3. `decide_fabric` is called from the declaration's apply loop, and
//!    otherwise only with a wallet command built at the call;
//! 4. the fabric journal's `decide` is called from `decide_fabric` and from
//!    the replay of what it wrote, and `TransferGate::assess` from the
//!    journal's `execute_gate`, each exactly once;
//! 5. the declaration is decoded and applied from `qip-api`'s `FabricFeed`
//!    and nowhere else.
//!
//! Together: the one way a `FabricCommand::Gate` value comes to exist in a
//! shipped process is serde decoding the operator's declaration file, and
//! the one way to the seven checks is through `decide_fabric`.
//!
//! # What changed after the first review, and why
//!
//! The first version matched four literal spellings, line by line, and two
//! independent readers walked eight shapes past it: an alias, the variant
//! used as a function, a second serde decoder, a path call to
//! `decide_fabric`, a direct call to `TransferGate::assess`, a direct call
//! to the journal's `decide`, a typed decode of `GateCommand`, and anything
//! at all appended to three composition roots, whose test modules the
//! brace counter never closed because it counted braces inside string
//! literals. Each of those eight is a case in
//! `the_scan_refuses_every_shape_the_first_review_walked_past_it`, run
//! against the real tree with the snippet added in memory, so the scan is
//! tested on what defeated it and not only on what it was written for.
//!
//! # What a source scan still cannot see
//!
//! A source scan and not a type-level guarantee: `GateCommand`'s fields are
//! public because the declaration and the replay both decode it. It reads
//! tokens, so it does not see: a macro that assembles the names from pieces
//! (`paste`-style identifier building); a generic helper that decodes `T`
//! and is instantiated by inference at a call that never names the type and
//! does not reach `decide_fabric` or the journal's `decide`; a
//! `FabricRecord` (which carries a command) decoded somewhere and held
//! without being acted on; and code in a crate outside
//! `backend/crates/{libs,services,runtime,apps,edge,agents,quant}/*/src`.
//! None of these can act on the gate without passing one of the pinned
//! entry points, which is why the entry points are pinned by count.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The sealed home of `GateCommand` and the one `TransferGate::assess` call.
const GATE_COMMAND: &str = "services/qip-capital-fabric/src/gate_command.rs";
const FABRIC_JOURNAL: &str = "services/qip-capital-fabric/src/journal.rs";
const DECLARATION: &str = "runtime/qip-kernel/src/fabric_declaration.rs";
const PLATFORM: &str = "runtime/qip-kernel/src/platform.rs";
const FABRIC_FEED: &str = "apps/qip-api/src/fabric.rs";
const FABRIC_CRATE: &str = "services/qip-capital-fabric/src/";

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
    // `qip-capital-fabric/src/gate_tests/` holds the suites that call the
    // crate-private `TransferGate::assess`. They are a test module: lib.rs
    // declares it under `#[cfg(test)]`, which is asserted here so that the
    // exemption cannot outlive the declaration and hide shipped code.
    let fabric_lib = std::fs::read_to_string(root.join("services/qip-capital-fabric/src/lib.rs"))
        .expect("the fabric crate's lib.rs is readable");
    assert!(
        fabric_lib.contains("#[cfg(test)]\nmod gate_tests {"),
        "premise: gate_tests is declared under #[cfg(test)], so the scan may skip its files"
    );
    let test_module = root.join("services/qip-capital-fabric/src/gate_tests");
    files.retain(|file| !file.starts_with(&test_module));
    files.sort();
    files
}

fn relative(file: &Path) -> String {
    file.strip_prefix(crates_root())
        .expect("under backend/crates")
        .to_string_lossy()
        .replace('\\', "/")
}

/// `source` with every comment removed and the contents of every string and
/// character literal blanked, byte for byte in length where it matters to
/// nobody and in structure where it matters to the scan: no brace, quote or
/// name inside a literal or a comment survives.
///
/// The first version of this suite counted braces per line with no notion
/// of a literal, and a `'{'` or a `"}"` in a composition root left its test
/// module open to end of file, hiding everything after it. Handles line and
/// nested block comments, plain and raw strings (with any number of `#`),
/// byte strings, character literals and lifetimes.
fn code_only(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        // Line comment.
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // Block comment, nested.
        if c == '/' && next == Some('*') {
            let mut depth = 1;
            i += 2;
            while i < chars.len() && depth > 0 {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    if chars[i] == '\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        // Raw string: r"..." or r#"..."#, optionally prefixed by b.
        let raw_at = if c == 'r' {
            Some(i)
        } else if c == 'b' && next == Some('r') {
            Some(i + 1)
        } else {
            None
        };
        if let Some(r) = raw_at
            && (i == 0 || !ident(chars[i - 1]))
        {
            let mut j = r + 1;
            let mut hashes = 0;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            if chars.get(j) == Some(&'"') {
                j += 1;
                loop {
                    match chars.get(j) {
                        None => break,
                        Some('"') => {
                            let closing = (1..=hashes).all(|k| chars.get(j + k) == Some(&'#'));
                            if closing {
                                j += 1 + hashes;
                                break;
                            }
                            j += 1;
                        }
                        Some('\n') => {
                            out.push('\n');
                            j += 1;
                        }
                        Some(_) => j += 1,
                    }
                }
                out.push_str("\"\"");
                i = j;
                continue;
            }
        }
        // Plain or byte string.
        if c == '"' {
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    i += 1;
                }
                if chars.get(i) == Some(&'\n') {
                    out.push('\n');
                }
                i += 1;
            }
            i += 1;
            out.push_str("\"\"");
            continue;
        }
        // Character literal, told from a lifetime: a literal closes with a
        // quote one character (or one escape) later.
        if c == '\'' {
            if next == Some('\\') {
                let mut j = i + 2;
                while j < chars.len() && chars[j] != '\'' {
                    j += 1;
                }
                out.push_str("' '");
                i = j + 1;
                continue;
            }
            if chars.get(i + 2) == Some(&'\'') {
                out.push_str("' '");
                i += 3;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `code` (already through [`code_only`]) with every `#[cfg(test)]` item
/// removed: the attribute, any further attributes, and the item up to its
/// matching brace or its terminating semicolon.
///
/// Returns `Err` naming the line when an item never closes, so an unclosed
/// region is a failure of the scan and not a silent truncation of the file.
fn without_test_items(code: &str) -> Result<String, String> {
    const MARKER: &str = "#[cfg(test)]";
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    let mut consumed_lines = 1;
    while let Some(at) = rest.find(MARKER) {
        out.push_str(&rest[..at]);
        consumed_lines += rest[..at].matches('\n').count();
        let after = &rest[at + MARKER.len()..];
        // Walk to the end of the item: the first `;` at depth zero, or the
        // brace that closes the first one opened. Attribute brackets are
        // skipped so `#[allow(...)]` between marker and item changes nothing.
        let mut depth = 0i64;
        let mut bracket = 0i64;
        let mut end = None;
        for (offset, c) in after.char_indices() {
            match c {
                '[' if depth == 0 => bracket += 1,
                ']' if depth == 0 => bracket -= 1,
                '{' if bracket == 0 => depth += 1,
                '}' if bracket == 0 => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(offset + 1);
                        break;
                    }
                }
                ';' if depth == 0 && bracket == 0 => {
                    end = Some(offset + 1);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else {
            return Err(format!(
                "the `#[cfg(test)]` item opened at line {consumed_lines} never closes"
            ));
        };
        consumed_lines += after[..end].matches('\n').count();
        rest = &after[end..];
    }
    out.push_str(rest);
    Ok(out)
}

/// One production file: its path under `backend/crates` and its production
/// code flattened by [`flatten`], so a call or a pattern split over several
/// lines reads the same as one written on a single line.
struct Source {
    file: String,
    flat: String,
}

/// `code` with whitespace removed, except that one space is kept where
/// removing it would join two identifier characters: `FabricCommand as X`
/// must not become one word, or the scan could not tell a name from a
/// longer name that contains it.
fn flatten(code: &str) -> String {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = String::with_capacity(code.len());
    let mut gap = false;
    for c in code.chars() {
        if c.is_whitespace() {
            gap = true;
            continue;
        }
        if gap && ident(c) && out.chars().next_back().is_some_and(ident) {
            out.push(' ');
        }
        gap = false;
        out.push(c);
    }
    out
}

/// Read one file's production code, or say why it could not be read whole.
fn production_code(text: &str) -> Result<String, String> {
    without_test_items(&code_only(text))
}

/// Every production file, read whole. A file whose test region does not
/// close is a failure here, named, because everything after it would
/// otherwise be unread: that is how three composition roots were invisible
/// to the first version of this suite.
fn production() -> Vec<Source> {
    let files = production_files();
    assert!(
        files.len() > 100,
        "premise: the scan found the workspace's production source, not an empty directory: {} \
         file(s)",
        files.len()
    );
    let mut unread = Vec::new();
    let mut sources = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).expect("a source file is readable");
        match production_code(&text) {
            Ok(code) => sources.push(Source {
                file: relative(file),
                flat: flatten(&code),
            }),
            Err(why) => unread.push(format!("{}: {why}", relative(file))),
        }
    }
    assert!(
        unread.is_empty(),
        "the scan cannot read these files to their end, so it would be silent about whatever \
         follows:\n{}",
        unread.join("\n")
    );
    sources
}

/// Byte offsets of `name` in `flat` where it stands as a whole identifier:
/// neither preceded nor followed by an identifier character.
/// `Declaration::parse` is inside `YieldShelfDeclaration::parse`, and
/// `GateCommand` would be inside a `GateCommandLog`.
fn identifier(flat: &str, name: &str) -> Vec<usize> {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    flat.match_indices(name)
        .map(|(at, _)| at)
        .filter(|at| {
            flat[..*at].chars().next_back().is_none_or(|c| !is_ident(c))
                && flat[*at + name.len()..]
                    .chars()
                    .next()
                    .is_none_or(|c| !is_ident(c))
        })
        .collect()
}

/// Up to `width` characters of `flat` either side of `at`, for a message.
fn around(flat: &str, at: usize, width: usize) -> &str {
    let mut from = at.saturating_sub(width);
    while !flat.is_char_boundary(from) {
        from -= 1;
    }
    let mut to = (at + width).min(flat.len());
    while !flat.is_char_boundary(to) {
        to += 1;
    }
    &flat[from..to]
}

/// The name of the function whose body holds offset `at` in `flat`: the
/// nearest `fn name(` or `fn name<` before it.
fn enclosing_fn(flat: &str, at: usize) -> String {
    let before = &flat[..at];
    let mut best = String::new();
    let mut search = 0;
    while let Some(found) = before[search..].find("fn ") {
        let start = search + found;
        let preceded = before[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
        let name: String = before[start + 3..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();
        let after = before[start + 3 + name.len()..].chars().next();
        if preceded && !name.is_empty() && matches!(after, Some('(' | '<')) {
            best = name;
        }
        search = start + 3;
    }
    best
}

/// Whether the variant mention whose opening parenthesis is at `open` is a
/// pattern: its matching parenthesis is followed by a match arm's `=>` or by
/// the `=` of an `if let` or `let`. Anything else makes a value.
fn reads_and_does_not_make(flat: &str, open: usize) -> bool {
    let mut depth = 0i64;
    for (offset, c) in flat[open..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let after = &flat[open + offset + 1..];
                    return after.starts_with("=>")
                        || (after.starts_with('=') && !after.starts_with("=="));
                }
            }
            _ => {}
        }
    }
    false
}

/// Everything the scan refuses, over a set of sources. Each finding names
/// the file and shows the code around it. An empty result on the real tree
/// is the suite's claim; the premises that make an empty result mean
/// something are asserted by [`premises`].
fn findings(sources: &[Source]) -> Vec<String> {
    let mut found = Vec::new();
    let mut note = |file: &str, what: &str, flat: &str, at: usize| {
        found.push(format!("{file}: {what}: …{}…", around(flat, at, 48)));
    };

    for source in sources {
        let (file, flat) = (source.file.as_str(), source.flat.as_str());

        // 1. `GateCommand`: one file, three shapes.
        for at in identifier(flat, "GateCommand") {
            let before = &flat[..at];
            let after = &flat[at + "GateCommand".len()..];
            let known = file == GATE_COMMAND
                || (file == FABRIC_JOURNAL
                    && ((before.ends_with("Gate(") && after.starts_with("),"))
                        || (before.ends_with("command:&") && after.starts_with(")->"))
                        || (before.ends_with("gate_command::") && after.starts_with(';'))));
            if !known {
                note(
                    file,
                    "names `GateCommand` outside its declaration, its variant and the gate's \
                     own parameter (a literal, constructor, alias or typed decode of one)",
                    flat,
                    at,
                );
            }
        }

        // 2. `FabricCommand`: three files, no alias, no glob, no decode
        //    outside the declaration, and the `Gate` variant only read.
        for at in identifier(flat, "FabricCommand") {
            let before = &flat[..at];
            let after = &flat[at + "FabricCommand".len()..];
            if ![FABRIC_JOURNAL, DECLARATION, PLATFORM].contains(&file) {
                note(
                    file,
                    "names `FabricCommand`; only the fabric journal, the declaration and the \
                     kernel's platform may",
                    flat,
                    at,
                );
                continue;
            }
            if after.starts_with(" as ") {
                note(file, "aliases `FabricCommand`", flat, at);
            }
            if after.starts_with("::*") || after.starts_with("::{") {
                note(file, "imports `FabricCommand`'s variants", flat, at);
            }
            if before.ends_with('=') && after.starts_with(';') {
                note(file, "aliases `FabricCommand` as a type", flat, at);
            }
            let typed_decode = after.starts_with("=serde_json::from")
                || after.starts_with(">=serde_json::from")
                || before.ends_with("::<")
                || before.ends_with("::<Vec<");
            if typed_decode && file != DECLARATION {
                note(
                    file,
                    "decodes a `FabricCommand`; the declaration is the one decoder",
                    flat,
                    at,
                );
            }
            if let Some(rest) = after.strip_prefix("::Gate") {
                let whole = rest
                    .chars()
                    .next()
                    .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
                if whole {
                    let open = at + "FabricCommand::Gate".len();
                    if !rest.starts_with('(') {
                        note(
                            file,
                            "uses `FabricCommand::Gate` as a value or function, which makes a \
                             gate command from whatever it is applied to",
                            flat,
                            at,
                        );
                    } else if !reads_and_does_not_make(flat, open) {
                        note(file, "makes a `FabricCommand::Gate` value", flat, at);
                    }
                }
            }
        }
        // The variant through `Self`, inside the file that declares it.
        if file == FABRIC_JOURNAL {
            for at in identifier(flat, "Gate") {
                if !flat[..at].ends_with("Self::") {
                    continue;
                }
                let open = at + "Gate".len();
                if !flat[open..].starts_with('(') || !reads_and_does_not_make(flat, open) {
                    note(file, "makes a `Gate` value through `Self`", flat, at);
                }
            }
        }
        // A decoder in the declaration: exactly the one it has.
        if file == DECLARATION {
            let decodes = flat
                .matches("let command:FabricCommand=FabricCommand::from_declaration(")
                .count();
            let any = identifier(flat, "FabricCommand")
                .into_iter()
                .filter(|at| {
                    let after = &flat[at + "FabricCommand".len()..];
                    let before = &flat[..*at];
                    after.starts_with("=FabricCommand::from_declaration")
                        || after.starts_with("=serde_json::from")
                        || after.starts_with(">=serde_json::from")
                        || before.ends_with("::<")
                        || before.ends_with("::<Vec<")
                })
                .count();
            if any != decodes {
                note(
                    file,
                    "decodes a `FabricCommand` in a second place",
                    flat,
                    flat.find("serde_json::from").unwrap_or(0),
                );
            }
        }

        // 3. `decide_fabric`: the definition, the declaration's loop, and
        //    wallet commands built at the call.
        for at in identifier(flat, "decide_fabric") {
            let before = &flat[..at];
            let after = &flat[at + "decide_fabric".len()..];
            let known = (file == PLATFORM && before.ends_with("pub fn ") && after.starts_with('('))
                || (file == DECLARATION
                    && before.ends_with("platform.")
                    && after.starts_with("(command.clone(),now)"))
                || (file == PLATFORM
                    && before.ends_with("self.")
                    && after.starts_with("(FabricCommand::Wallet("));
            if !known {
                note(
                    file,
                    "reaches `decide_fabric` other than from the declaration's apply loop or \
                     with a wallet command built at the call",
                    flat,
                    at,
                );
            }
        }

        // 4. The journal's `decide`, the gate's `assess`, and the types
        //    that own them.
        for at in identifier(flat, "FabricJournal") {
            let after = &flat[at + "FabricJournal".len()..];
            if after.starts_with("::decide") || after.starts_with("::execute") {
                note(file, "calls the fabric journal by path", flat, at);
            }
        }
        for (at, _) in flat.match_indices("fabric.decide(") {
            let function = enclosing_fn(flat, at);
            let known = file == PLATFORM
                && function == "decide_fabric"
                && flat[at..].starts_with("fabric.decide(command)");
            if !known {
                note(
                    file,
                    "journals a fabric command without `decide_fabric`'s ruling check",
                    flat,
                    at,
                );
            }
        }
        // The gate arm of `decide_fabric` is the one caller of `decide_gate`,
        // which holds the ruling comparison and the ledger-lag raise.
        for (at, _) in flat.match_indices("fabric.decide_gate(") {
            let known = file == PLATFORM
                && enclosing_fn(flat, at) == "decide_fabric"
                && flat[at..].starts_with("fabric.decide_gate(command,&reading)");
            if !known {
                note(
                    file,
                    "journals a gate command without `decide_fabric`'s reading",
                    flat,
                    at,
                );
            }
        }
        for at in identifier(flat, "TransferGate") {
            let after = &flat[at + "TransferGate".len()..];
            if !file.starts_with(FABRIC_CRATE) {
                note(
                    file,
                    "names `TransferGate` outside the fabric crate",
                    flat,
                    at,
                );
                continue;
            }
            if after.starts_with("::assess")
                && !(file == GATE_COMMAND && enclosing_fn(flat, at) == "assess")
            {
                note(
                    file,
                    "assesses a transfer outside `GateCommand::assess`",
                    flat,
                    at,
                );
            }
        }

        // 5. The declaration's decode and apply: `FabricFeed` alone.
        for at in identifier(flat, "Declaration") {
            let after = &flat[at + "Declaration".len()..];
            if after.starts_with("::parse") && ![FABRIC_FEED, DECLARATION].contains(&file) {
                note(file, "decodes the capital-fabric declaration", flat, at);
            }
        }
        for name in ["apply_counting", "apply_into"] {
            for at in identifier(flat, name) {
                if ![FABRIC_FEED, DECLARATION].contains(&file) {
                    note(file, "applies the capital-fabric declaration", flat, at);
                }
            }
        }
    }
    found
}

/// How many times each pinned shape appears on the tree as read. The
/// findings above are "nothing forbidden"; these are "and the things that
/// are permitted were seen", without which an empty list of findings could
/// be an empty scan.
fn sightings(sources: &[Source]) -> BTreeMap<&'static str, usize> {
    let mut seen = BTreeMap::new();
    let mut count = |key: &'static str, n: usize| *seen.entry(key).or_insert(0) += n;
    for source in sources {
        let (file, flat) = (source.file.as_str(), source.flat.as_str());
        if file == GATE_COMMAND {
            count(
                "struct GateCommand",
                flat.matches("pub struct GateCommand{").count(),
            );
            count(
                "TransferGate::assess",
                flat.matches("TransferGate::assess(").count(),
            );
        }
        if file == FABRIC_JOURNAL {
            count(
                "execute_gate hands the command to its own assess",
                flat.matches("command.assess(corridor,&self.destinations)")
                    .count(),
            );
            count(
                "Gate(GateCommand)",
                flat.matches("Gate(GateCommand),").count(),
            );
            count(
                "FabricCommand::Gate read by the journal",
                flat.matches("FabricCommand::Gate(gate)=>").count(),
            );
        }
        if file == PLATFORM {
            count(
                "FabricCommand::Gate read by the kernel",
                flat.matches("if let FabricCommand::Gate(gate)=").count(),
            );
            count(
                "decide_fabric with a wallet command",
                flat.matches("self.decide_fabric(FabricCommand::Wallet(")
                    .count(),
            );
            count("fabric.decide", flat.matches("fabric.decide(").count());
            count(
                "fabric.decide_gate",
                flat.matches("fabric.decide_gate(").count(),
            );
            count(
                "fn decide_fabric",
                flat.matches("pub fn decide_fabric(").count(),
            );
        }
        if file == DECLARATION {
            count(
                "the declaration's decode",
                flat.matches("let command:FabricCommand=FabricCommand::from_declaration(")
                    .count(),
            );
            count(
                "the declaration's apply loop",
                flat.matches("platform.decide_fabric(command.clone(),now)")
                    .count(),
            );
        }
        if file == FABRIC_FEED {
            count(
                "FabricFeed parses",
                flat.matches("Declaration::parse(").count(),
            );
            count(
                "FabricFeed applies",
                flat.matches(".apply_counting(").count(),
            );
        }
    }
    seen
}

/// The real tree with `snippet` appended to `file`, in memory.
fn with_appended(sources: &[Source], file: &str, snippet: &str) -> Vec<Source> {
    let mut found = false;
    let appended: Vec<Source> = sources
        .iter()
        .map(|source| {
            let mut flat = source.flat.clone();
            if source.file == file {
                found = true;
                flat.push_str(&flatten(
                    &production_code(snippet).expect("the snippet's test regions close"),
                ));
            }
            Source {
                file: source.file.clone(),
                flat,
            }
        })
        .collect();
    assert!(found, "premise: {file} is a production file the scan reads");
    appended
}

/// The lexer and the test-item skip, on literals: the two things the first
/// version got wrong.
#[test]
fn the_reader_keeps_code_and_drops_literals_comments_and_test_items() {
    // A brace in a character literal, a string and a raw string, and a
    // comment, none of which may move the brace count; then code after the
    // test module, which must survive.
    let source = "fn a() { let open = '{'; let s = \"}}}\"; let r = r#\"{ \" {\"#; } // {\n\
                  /* { /* nested { */ } */\n\
                  #[cfg(test)]\nmod tests {\n    fn t() { let c = '{'; let s = \"{\"; }\n}\n\
                  fn after() { FabricCommand::Gate(x) }\n";
    let code = production_code(source).expect("every region closes");
    let flat = flatten(&code);
    assert!(
        flat.contains("fn after(){FabricCommand::Gate(x)}"),
        "{flat}"
    );
    assert!(!flat.contains("fn t()"), "the test module survived: {flat}");
    assert_eq!(
        flat.matches('{').count(),
        flat.matches('}').count(),
        "a literal or comment brace survived: {flat}"
    );
    // A lifetime is not a character literal.
    let lifetimes = flatten(&code_only("fn f<'a>(x: &'a str) -> &'a str { x }"));
    assert_eq!(lifetimes, "fn f<'a>(x:&'a str)->&'a str{x}");
    // `#[cfg(test)]` on a braceless item ends at its semicolon.
    let braceless = production_code("#[cfg(test)]\nmod tests;\nfn kept() {}\n").expect("closes");
    assert_eq!(flatten(&braceless), "fn kept(){}");
    // And a region that never closes is an error, not a truncation.
    assert!(production_code("#[cfg(test)]\nmod tests {\n fn t() {\n").is_err());
    // Whole identifiers only.
    assert!(identifier("YieldShelfDeclaration::parse(t)", "Declaration").is_empty());
    assert_eq!(identifier("Declaration::parse(t)", "Declaration").len(), 1);
    assert!(identifier("GateCommandLog", "GateCommand").is_empty());
}

/// On the tree as committed: nothing forbidden, and every permitted shape
/// seen the number of times it exists.
///
/// Mutations, each restored and compared identical: append to qip-kernel's
/// `pre_positioning.rs` a function returning `FabricCommand::Gate(command)`,
/// one holding a `GateCommand { ..template }` literal, or one calling
/// `platform.decide_fabric(command, now)`; append the first two to
/// `qip-api/src/main.rs`, after its test module — each fails here naming
/// the file.
#[test]
fn no_production_code_builds_a_gate_command_or_reaches_the_gate_around_the_declaration() {
    let sources = production();
    let seen = sightings(&sources);
    let expected: BTreeMap<&'static str, usize> = [
        ("struct GateCommand", 1),
        ("execute_gate hands the command to its own assess", 1),
        ("Gate(GateCommand)", 1),
        ("FabricCommand::Gate read by the journal", 1),
        ("FabricCommand::Gate read by the kernel", 1),
        ("TransferGate::assess", 1),
        ("decide_fabric with a wallet command", 2),
        ("fabric.decide", 1),
        ("fabric.decide_gate", 1),
        ("fn decide_fabric", 1),
        ("the declaration's decode", 1),
        ("the declaration's apply loop", 1),
        ("FabricFeed parses", 1),
        ("FabricFeed applies", 1),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        seen, expected,
        "premise: the scan sees each permitted shape as many times as it exists. A count that \
         moved means the code the scan reads has changed shape; read the change and update the \
         shape and the count together"
    );

    let found = findings(&sources);
    assert!(
        found.is_empty(),
        "production code builds a gate command, or reaches the transfer gate around the \
         operator's declaration. A gate command carries attestations an operator establishes \
         out of band; a process that builds one attests to itself (ADR 0021, owner decision 13 \
         of 2026-11-29). State the transfer in the capital-fabric declaration file \
         instead:\n{}",
        found.join("\n")
    );
}

/// The scan refuses each shape the first review walked past it, and the
/// four it was first written for, placed where the review placed them.
/// Each case adds one snippet to the real tree in memory and asserts the
/// scan names that file; the control is the untouched tree, which is clean.
///
/// Mutation: in `findings`, drop any one rule (for example the `as` alias
/// check, or the `::Gate` not followed by a parenthesis check) and the
/// matching case here fails.
#[test]
fn the_scan_refuses_every_shape_the_first_review_walked_past_it() {
    let sources = production();
    assert!(
        findings(&sources).is_empty(),
        "premise: the untouched tree is clean, so every finding below is the snippet's"
    );
    const KERNEL: &str = "runtime/qip-kernel/src/pre_positioning.rs";
    const API_ROOT: &str = "apps/qip-api/src/main.rs";
    let cases: [(&str, &str, &str); 19] = [
        // Five shapes inside files that may name `FabricCommand`, so each is
        // refused by its own rule and not by the list of files.
        (
            "an alias inside the kernel's platform",
            PLATFORM,
            "use qip_capital_fabric::journal::FabricCommand as Command;",
        ),
        (
            "the variant used as a function inside the kernel's platform",
            PLATFORM,
            "fn minted(gates: Vec<G>) -> Vec<C> { gates.into_iter().map(FabricCommand::Gate)\
             .collect() }",
        ),
        (
            "a path call to decide_fabric inside the kernel's platform",
            PLATFORM,
            "fn decided(p: &mut Platform, c: C, now: T) { let _ = Platform::decide_fabric(p, c, \
             now); }",
        ),
        (
            "a typed decode inside the kernel's platform",
            PLATFORM,
            "fn decoded(t: &str) -> R { let c: FabricCommand = serde_json::from_str(t)?; Ok(c) }",
        ),
        (
            "a turbofish decode inside the fabric journal",
            FABRIC_JOURNAL,
            "fn decoded(t: &str) -> R { serde_json::from_str::<FabricCommand>(t) }",
        ),
        (
            "an alias, then the variant through it",
            KERNEL,
            "use qip_capital_fabric::journal::FabricCommand as Command;\n\
             pub fn minted(gate: G) -> Command { Command::Gate(gate) }",
        ),
        (
            "the variant used as a function",
            KERNEL,
            "pub fn minted(gates: Vec<G>) -> Vec<C> {\n    gates.into_iter()\
             .map(qip_capital_fabric::journal::FabricCommand::Gate).collect()\n}",
        ),
        (
            "a second serde decoder of FabricCommand",
            "apps/qip-deepbrain/src/reference.rs",
            "pub fn decoded(text: &str) -> R {\n    serde_json::from_str::<qip_capital_fabric\
             ::journal::FabricCommand>(text)\n}",
        ),
        (
            "a path call to decide_fabric",
            KERNEL,
            "pub fn decided(platform: &mut P, command: C, now: T) {\n    let _ = crate::platform\
             ::Platform::decide_fabric(platform, command, now);\n}",
        ),
        (
            "a direct TransferGate::assess",
            "services/qip-capital-fabric/src/rebalance.rs",
            "pub fn assessed(i: &I) -> V { crate::gate::TransferGate::assess(i, c, d, k) }",
        ),
        (
            "the builder's own two shapes, after a composition root's test module",
            API_ROOT,
            "fn minted(platform: &mut P, template: G, now: T) -> R {\n    let command = \
             FabricCommand::Gate(GateCommand { now, ..template });\n    platform\
             .decide_fabric(command, now)?;\n    Ok(())\n}",
        ),
        (
            "a second entry to the journal, skipping decide_fabric",
            PLATFORM,
            "impl Platform { pub fn journal_fabric(&mut self, command: C) -> R { \
             self.fabric.decide(command) } }",
        ),
        (
            "a typed decode of GateCommand",
            "apps/qip-fabricd/src/mirror.rs",
            "fn decoded(text: &str) -> R {\n    let command: qip_capital_fabric::journal\
             ::GateCommand = serde_json::from_str(text)?;\n    Ok(command)\n}",
        ),
        (
            "a function returning the variant applied to its argument",
            KERNEL,
            "pub fn minted(command: G) -> C { qip_capital_fabric::journal::FabricCommand\
             ::Gate(command) }",
        ),
        (
            "a struct literal",
            KERNEL,
            "pub fn rebuilt(t: G) -> G { qip_capital_fabric::journal::GateCommand { now: t.now, \
             ..t } }",
        ),
        (
            "a second decide_fabric caller",
            KERNEL,
            "pub fn decided(platform: &mut P, c: C, now: T) { let _ = platform\
             .decide_fabric(c, now); }",
        ),
        (
            "a second decode of the declaration",
            "apps/qip-deepbrain/src/reference.rs",
            "pub fn parsed(text: &str) -> R { qip_kernel::fabric_declaration::Declaration\
             ::parse(text) }",
        ),
        (
            "a glob import of the variants",
            PLATFORM,
            "use qip_capital_fabric::journal::FabricCommand::*;\n\
             fn minted(g: G) -> C { Gate(g) }",
        ),
        (
            "a type alias inside an allowed file",
            FABRIC_JOURNAL,
            "pub type Movement = FabricCommand;",
        ),
    ];
    for (case, file, snippet) in cases {
        let found = findings(&with_appended(&sources, file, snippet));
        assert!(
            found
                .iter()
                .any(|finding| finding.starts_with(&format!("{file}:"))),
            "the scan did not refuse {case}, appended to {file}: {found:?}"
        );
    }
    // The composition roots are read to their end: the same snippet is
    // refused in each of the four files whose test modules the first
    // version never closed.
    let roots: BTreeSet<&str> = [
        "apps/qip-api/src/main.rs",
        "apps/qip-fastbrain/src/main.rs",
        "apps/qip-deepbrain/src/main.rs",
        "apps/qip-deepbrain/src/attestation.rs",
    ]
    .into_iter()
    .collect();
    for root in roots {
        let found = findings(&with_appended(
            &sources,
            root,
            "fn minted(g: G) -> C { FabricCommand::Gate(g) }",
        ));
        assert!(
            found
                .iter()
                .any(|finding| finding.starts_with(&format!("{root}:"))),
            "code appended to {root} is not read by the scan"
        );
    }
}

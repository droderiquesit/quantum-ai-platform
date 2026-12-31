//! R12-COVERAGE-7149: the fast reflex lane deploys without the slow cognitive
//! lane.
//!
//! `arch_001_independent_reflex.rs` proves the compiled graph: nothing
//! `qip-edge-node` links is a cognitive crate. A graph can be clean and a
//! deployment still coupled: a node that is handed a brain's address in its
//! environment, or a drill that starts the brains beside the node, would pass
//! that suite and still wait on one at run time. This suite holds the
//! deployed unit: the node's startup script, its configuration reads, the
//! committed game-day scenario that starts the node alone, and the
//! post-deploy script the release step runs against newyork-1 once it exists
//! (`scripts/game-day/node-independence.mjs`, whose own tests run in the
//! scripts job).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::fs;
use std::path::PathBuf;

fn read(relative: &str) -> String {
    let path: PathBuf = qip_acceptance::repository_root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The one token list `node-independence.mjs` reads too
/// (`scripts/game-day/node-independence-tokens.json`). Two hand-kept lists
/// drifted once: the script caught `brain` and `QIP_BRAIN` and this suite did
/// not, so only the release-time check would have noticed one in the node.
struct Tokens {
    brain_names: Vec<String>,
    alias_substrings: Vec<String>,
    alias_whole_tokens: Vec<String>,
    alias_left_bounded_prefixes: Vec<String>,
}

fn tokens() -> Tokens {
    let value: serde_json::Value =
        serde_json::from_str(&read("scripts/game-day/node-independence-tokens.json"))
            .expect("the token list is JSON");
    let list = |key: &str| -> Vec<String> {
        let found: Vec<String> = value[key]
            .as_array()
            .unwrap_or_else(|| panic!("{key} is a list"))
            .iter()
            .map(|v| v.as_str().expect("a string").to_ascii_lowercase())
            .collect();
        assert!(!found.is_empty(), "premise: {key} is not empty");
        found
    };
    Tokens {
        brain_names: list("brain_names"),
        alias_substrings: list("alias_substrings"),
        alias_whole_tokens: list("alias_whole_tokens"),
        alias_left_bounded_prefixes: list("alias_left_bounded_prefixes"),
    }
}

/// The code of each line of `text` with its comments removed, as a lexer would
/// see it rather than as a line-start test: `//` tails are cut (not the `//` in
/// `http://` or inside a string literal), `/* ... */` spans are cut wherever
/// they sit and nest, and code after a closing `*/` is kept. A leading `*` is a
/// comment only inside an open block comment, so a dereference like
/// `*slot = "http://qip-deepbrain:8080";` is code. A line left with nothing but
/// whitespace, or starting `#` (shell, TOML, tftpl comments), is dropped.
/// The old test (`starts_with('*')`, `/*`, `//`) hid every line that merely
/// began like a comment, so `/* c */ let u = "QIP_BRAIN_URL";` and a
/// dereference passed unseen.
fn code_lines(text: &str, mode: Mode) -> Vec<String> {
    /// What the lexer is inside when a line ends: strings and raw strings
    /// continue onto the next line, so a continuation line holding `// QIP_...`
    /// is string content, not a comment.
    #[derive(Clone, Copy, PartialEq)]
    enum In {
        Code,
        Str,
        Raw(usize),
    }
    let mut depth = 0usize;
    let mut state = In::Code;
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if mode == Mode::Hash {
            // Shell, TOML and tftpl: only a `#` line is a comment, and nothing
            // opens a block comment. A glob like `chmod 0444 /etc/qip/*` holds a
            // slash-star that must not hide the lines after it.
            if !t.is_empty() && !t.starts_with('#') {
                out.push(line.to_string());
            }
            continue;
        }
        let c: Vec<char> = line.chars().collect();
        let mut res = String::new();
        let mut i = 0;
        while i < c.len() {
            let next = c.get(i + 1).copied();
            if depth > 0 {
                if c[i] == '/' && next == Some('*') {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && next == Some('/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            match state {
                In::Str => {
                    res.push(c[i]);
                    if c[i] == '\\' && i + 1 < c.len() {
                        res.push(c[i + 1]);
                        i += 2;
                        continue;
                    }
                    if c[i] == '"' {
                        state = In::Code;
                    }
                    i += 1;
                    continue;
                }
                In::Raw(hashes) => {
                    res.push(c[i]);
                    if c[i] == '"' && (0..hashes).all(|k| c.get(i + 1 + k) == Some(&'#')) {
                        res.extend(std::iter::repeat_n('#', hashes));
                        i += 1 + hashes;
                        state = In::Code;
                    } else {
                        i += 1;
                    }
                    continue;
                }
                In::Code => {}
            }
            // A raw string opens at an `r` that is not the tail of a word.
            if c[i] == 'r' && (i == 0 || !(c[i - 1].is_ascii_alphanumeric() || c[i - 1] == '_')) {
                let mut j = i + 1;
                while c.get(j) == Some(&'#') {
                    j += 1;
                }
                if c.get(j) == Some(&'"') {
                    res.extend(&c[i..=j]);
                    state = In::Raw(j - i - 1);
                    i = j + 1;
                    continue;
                }
            }
            match c[i] {
                '"' => {
                    state = In::Str;
                    res.push('"');
                    i += 1;
                }
                // A char literal ('"', '\'', b'"'), not a lifetime: one char (or an
                // escape) then a closing quote. A lifetime has no closing quote.
                '\'' if next.is_some_and(|n| n != '\\') && c.get(i + 2) == Some(&'\'') => {
                    res.extend(&c[i..i + 3]);
                    i += 3;
                }
                '\'' if next == Some('\\')
                    && (i + 3..(i + 8).min(c.len())).any(|k| c[k] == '\'') =>
                {
                    let end = (i + 3..(i + 8).min(c.len()))
                        .find(|&k| c[k] == '\'')
                        .unwrap_or(i);
                    res.extend(&c[i..=end]);
                    i = end + 1;
                }
                '/' if next == Some('/') && (i == 0 || c[i - 1] != ':') => break,
                '/' if next == Some('*') => {
                    depth = 1;
                    i += 2;
                }
                ch => {
                    res.push(ch);
                    i += 1;
                }
            }
        }
        // In Rust a leading `#` is an attribute, not a comment: dropping the
        // line let `#[allow(dead_code)] const X: &str = "QIP_BRAIN_URL";` past
        // the scan whole. Comments were already cut above.
        if !res.trim().is_empty() {
            out.push(res);
        }
    }
    out
}

/// How a file's comments are read. Only Rust has block comments and `//`;
/// the startup unit and `Cargo.toml` have `#` comments and nothing else, and
/// reading them with the Rust lexer let `chmod 0444 /etc/qip/*` open a block
/// comment that hid every later line, `QIP_BRAIN_URL=x` included.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Rust,
    Hash,
}

fn mode_for(path: &str) -> Mode {
    if path.ends_with(".rs") {
        Mode::Rust
    } else {
        Mode::Hash
    }
}

/// Whether `needle` occurs in `lower` with no alphanumeric on the left (and,
/// when `bound_right`, none on the right): `QIP_DEEPBRAIN_URL` and
/// `qip-deepbrain` count; `a_deepbrainish_word` does not.
fn has_token(lower: &str, needle: &str, bound_right: bool) -> bool {
    lower.match_indices(needle).any(|(at, _)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + needle.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric())
            && (!bound_right || !after.is_some_and(|c| c.is_ascii_alphanumeric()))
    })
}

/// Non-comment lines of `text` naming a fast or deep brain, by whole token.
fn brain_lines(text: &str) -> Vec<String> {
    brain_lines_in(text, Mode::Rust)
}

fn brain_lines_in(text: &str, mode: Mode) -> Vec<String> {
    let t = tokens();
    code_lines(text, mode)
        .into_iter()
        .filter(|line| {
            let lower = line.to_ascii_lowercase();
            t.brain_names.iter().any(|n| has_token(&lower, n, true))
        })
        .collect()
}

/// A key or address naming the cognitive lane without saying fastbrain or
/// deepbrain: `QIP_COGNITION_URL`, `QIP_SLOW_LANE_ADDR`, `QIP_BRAIN_URL`,
/// `brain-host:8080`. A node that is told where the cognitive lane is can wait
/// for it however the key is spelled.
fn alias_lines(text: &str) -> Vec<String> {
    alias_lines_in(text, Mode::Rust)
}

fn alias_lines_in(text: &str, mode: Mode) -> Vec<String> {
    let t = tokens();
    code_lines(text, mode)
        .into_iter()
        .filter(|line| {
            let l = line.to_ascii_lowercase();
            t.alias_substrings.iter().any(|n| l.contains(n.as_str()))
                || t.alias_whole_tokens.iter().any(|n| has_token(&l, n, true))
                || t.alias_left_bounded_prefixes
                    .iter()
                    .any(|n| has_token(&l, n, false))
        })
        .collect()
}

/// The second, joined view of a Rust file (R12-COVERAGE-7149, reader r92).
/// The per-line scan reads one physical line at a time, so a brain name split
/// across two literals (`concat!("QIP_DEEP", "BRAIN_URL")`) or across a string
/// line continuation (`"QIP_DEEP\` newline `BRAIN_URL"`) never appears whole on
/// any line and passed unseen. This view takes the comment-free code, joins
/// backslash continuations (the backslash and the next line's leading
/// whitespace are dropped, as the compiler drops them inside a string), then
/// strips double quotes, commas, whitespace and `concat!(` so the pieces meet,
/// and matches the token list as plain substrings of the result.
///
/// Chosen over refusing `concat!`/`stringify!`/`format!` outright because the
/// stripped view needs no judgement about which macros build a `QIP_` name and
/// it measured no false positive on the current node sources (the deployed-node
/// test runs it over every module). Whole-token `brain` is left to the per-line
/// scan: with the whitespace gone a word boundary no longer exists, and a bare
/// substring `brain` would be noise.
fn joined_view(text: &str) -> String {
    let code = code_lines(text, Mode::Rust).join("\n");
    let mut joined = String::with_capacity(code.len());
    let mut chars = code.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'\n') {
            chars.next();
            while chars.peek().is_some_and(|n| n.is_whitespace()) {
                chars.next();
            }
        } else {
            joined.push(c);
        }
    }
    joined
        .replace("concat!(", "")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '"' && *c != ',')
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Token-list entries found in the joined view of a Rust file.
fn joined_hits(text: &str) -> Vec<String> {
    let t = tokens();
    let view = joined_view(text);
    t.brain_names
        .iter()
        .chain(&t.alias_substrings)
        .chain(&t.alias_left_bounded_prefixes)
        .filter(|n| view.contains(n.as_str()))
        .cloned()
        .collect()
}

// ---------------------------------------------------------------------------
// Decisions 33.435 / 33.436: four named refusals over whole shapes. A scan that
// decodes Rust string building case by case only ever catches the case the last
// reader named (rounds r88, r92, r93); these refuse the shape. They mirror
// `scripts/game-day/node-independence.mjs`, and what they leave out (a name
// assembled at run time from pieces no literal reveals) is the running half's
// to observe (33.192).
// ---------------------------------------------------------------------------

/// One string literal of a Rust file: `body` is the source text between the
/// quotes with escapes unprocessed, `start..end` its span in the comment-free
/// code.
struct Literal {
    body: String,
    raw: bool,
    start: usize,
    end: usize,
}

struct Lexed {
    code: Vec<char>,
    literals: Vec<Literal>,
    /// Spans of char literals, which a balanced-delimiter walk steps over (`'('`).
    chars: Vec<(usize, usize)>,
}

fn lex_literals(text: &str) -> Lexed {
    let code: Vec<char> = code_lines(text, Mode::Rust).join("\n").chars().collect();
    let is_word = |c: Option<&char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_');
    let mut literals = Vec::new();
    let mut chars = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let word_start = i == 0
            || !is_word(code.get(i - 1))
            || (code[i - 1] == 'b' && (i < 2 || !is_word(code.get(i - 2))));
        if code[i] == 'r' && word_start {
            let mut j = i + 1;
            while code.get(j) == Some(&'#') {
                j += 1;
            }
            if code.get(j) == Some(&'"') {
                let hashes = j - i - 1;
                let close: Vec<char> = std::iter::once('"')
                    .chain(std::iter::repeat_n('#', hashes))
                    .collect();
                let found = (j + 1..code.len()).find(|&k| code[k..].starts_with(&close));
                let stop = found.unwrap_or(code.len());
                let after = found.map_or(code.len(), |k| k + close.len());
                literals.push(Literal {
                    body: code[j + 1..stop].iter().collect(),
                    raw: true,
                    start: i,
                    end: after,
                });
                i = after;
                continue;
            }
        }
        if code[i] == '"' {
            let mut j = i + 1;
            while j < code.len() && code[j] != '"' {
                j += if code[j] == '\\' { 2 } else { 1 };
            }
            let stop = j.min(code.len());
            literals.push(Literal {
                body: code[i + 1..stop].iter().collect(),
                raw: false,
                start: i,
                end: j + 1,
            });
            i = j + 1;
            continue;
        }
        if code[i] == '\'' {
            if code.get(i + 1) == Some(&'\\') {
                if let Some(end) = (i + 3..(i + 8).min(code.len())).find(|&k| code[k] == '\'') {
                    chars.push((i, end + 1));
                    i = end + 1;
                    continue;
                }
            } else if code.get(i + 1).is_some() && code.get(i + 2) == Some(&'\'') {
                chars.push((i, i + 3));
                i += 3;
                continue;
            }
        }
        i += 1;
    }
    Lexed {
        code,
        literals,
        chars,
    }
}

fn starts_qip(body: &str) -> bool {
    body.get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case("qip_"))
}

/// The name a literal that starts `QIP_` carries: its leading identifier, so
/// `QIP_DROP_COPY_ENDPOINT for the fill channel` is `QIP_DROP_COPY_ENDPOINT`.
fn qip_name(body: &str) -> &str {
    let end = body
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(body.len());
    &body[..end]
}

/// Every literal in `text` that starts `QIP_` in any letter case, by name.
fn qip_literals(text: &str) -> Vec<String> {
    lex_literals(text)
        .literals
        .iter()
        .filter(|l| starts_qip(&l.body))
        .map(|l| qip_name(&l.body).to_string())
        .collect()
}

/// The committed list of `QIP_` names the node may read
/// (`scripts/game-day/node-env-names.json`, the one file the script reads too).
fn env_names() -> Vec<String> {
    let value: serde_json::Value =
        serde_json::from_str(&read("scripts/game-day/node-env-names.json"))
            .expect("the list of names the node may read is JSON");
    value["names"]
        .as_array()
        .expect("names is a list")
        .iter()
        .map(|v| v.as_str().expect("a string").to_string())
        .collect()
}

/// Rule (b): `QIP_` literals whose name is not on `names`.
fn unlisted_qip_literals(text: &str, names: &[String]) -> Vec<String> {
    qip_literals(text)
        .into_iter()
        .filter(|n| !names.contains(n))
        .collect()
}

/// Rule (c): `format!`, `concat!` or `stringify!` with a string-literal
/// argument that starts `QIP_` in any letter case, anywhere inside the macro's
/// delimiters.
fn macro_built_qip_names(text: &str) -> Vec<String> {
    let lexed = lex_literals(text);
    let code = &lexed.code;
    let mut spans: Vec<(usize, usize)> = lexed.literals.iter().map(|l| (l.start, l.end)).collect();
    spans.extend(&lexed.chars);
    spans.sort_unstable();
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || *c == '_');
    let mut hits = Vec::new();
    let mut i = 0;
    while i < code.len() {
        if let Some(&(_, end)) = spans.iter().find(|(s, e)| *s <= i && i < *e) {
            i = end;
            continue;
        }
        let name = ["format", "concat", "stringify"]
            .into_iter()
            .find(|n| code[i..].iter().take(n.len()).copied().eq(n.chars()));
        let Some(name) = name.filter(|_| i == 0 || !word(code.get(i - 1))) else {
            i += 1;
            continue;
        };
        let mut j = i + name.len();
        while code.get(j).is_some_and(|c| c.is_whitespace()) {
            j += 1;
        }
        if code.get(j) != Some(&'!') {
            i += 1;
            continue;
        }
        j += 1;
        while code.get(j).is_some_and(|c| c.is_whitespace()) {
            j += 1;
        }
        if !matches!(code.get(j), Some('(' | '[' | '{')) {
            i += 1;
            continue;
        }
        let open = j;
        let mut depth = 0usize;
        let mut end = code.len();
        let mut pos = open;
        while pos < code.len() {
            if let Some(&(_, skip_end)) = spans.iter().find(|(s, _)| *s == pos) {
                pos = skip_end;
                continue;
            }
            match code[pos] {
                '(' | '[' | '{' => depth += 1,
                ')' | ']' | '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = pos;
                        break;
                    }
                }
                _ => {}
            }
            pos += 1;
        }
        for l in &lexed.literals {
            if l.start > open && l.end <= end && starts_qip(&l.body) {
                hits.push(format!("{name}! with {}", l.body));
            }
        }
        i = open + 1;
    }
    hits
}

/// Rule (d): a `\x` or `\u` escape inside a non-raw string literal. `\\x` is an
/// escaped backslash followed by `x`, not an escape.
fn escaped_literals(text: &str) -> Vec<String> {
    lex_literals(text)
        .literals
        .into_iter()
        .filter(|l| {
            if l.raw {
                return false;
            }
            let b: Vec<char> = l.body.chars().collect();
            let mut k = 0;
            while k < b.len() {
                if b[k] == '\\' {
                    if matches!(b.get(k + 1), Some('x' | 'u')) {
                        return true;
                    }
                    k += 1;
                }
                k += 1;
            }
            false
        })
        .map(|l| l.body)
        .collect()
}

/// Rule (b)'s premises over a list: non-empty, no dead entry (each name is
/// written as a literal in `sources`), no entry carrying a brain token.
fn env_name_list_problems(names: &[String], sources: &[String]) -> Vec<String> {
    if names.is_empty() {
        return vec!["the list of names the node may read is empty".into()];
    }
    let written: Vec<String> = sources.iter().flat_map(|t| qip_literals(t)).collect();
    let mut problems = Vec::new();
    for name in names {
        if !written.contains(name) {
            problems.push(format!("dead entry {name}: no string literal carries it"));
        }
        if !brain_lines(name).is_empty() || !alias_lines(name).is_empty() {
            problems.push(format!("{name} carries a brain token"));
        }
    }
    problems
}

/// Which of the four rules refuse `text`, as `a`, `b`, `c`, `d`.
fn rules_refusing(text: &str, names: &[String]) -> Vec<&'static str> {
    let mut out = Vec::new();
    if !brain_lines(text).is_empty()
        || !alias_lines(text).is_empty()
        || !joined_hits(text).is_empty()
    {
        out.push("a");
    }
    if !unlisted_qip_literals(text, names).is_empty() {
        out.push("b");
    }
    if !macro_built_qip_names(text).is_empty() {
        out.push("c");
    }
    if !escaped_literals(text).is_empty() {
        out.push("d");
    }
    out
}

/// The sources rule (b) reads: the node's `src/` and `qip-peer-link`'s.
fn peer_link_scan_set() -> Vec<String> {
    rust_files("backend/crates/edge/qip-peer-link/src")
}

/// The four rules over one source file, as the failures it earns.
fn rule_failures(file: &str, text: &str, names: &[String], node: bool) -> Vec<String> {
    let mut out = Vec::new();
    for n in unlisted_qip_literals(text, names) {
        out.push(format!(
            "{file}: rule (b) literal {n} is not on the committed list"
        ));
    }
    if node {
        for h in macro_built_qip_names(text) {
            out.push(format!("{file}: rule (c) {h}"));
        }
        for h in escaped_literals(text) {
            out.push(format!("{file}: rule (d) escape in literal {h}"));
        }
    }
    out
}

#[test]
fn the_detector_sees_a_brain_address_and_ignores_a_comment_about_one() {
    assert_eq!(brain_lines("QIP_DEEPBRAIN_URL=http://x").len(), 1);
    assert_eq!(brain_lines("let a = \"qip-fastbrain:8080\";").len(), 1);
    // A `#` comment exists in the unit and Cargo.toml; in Rust a leading `#`
    // is an attribute and the line is read (reader round 88).
    assert!(brain_lines_in("# the node never calls qip-deepbrain", Mode::Hash).is_empty());
    assert!(brain_lines("// qip-fastbrain is not a dependency").is_empty());
    assert!(brain_lines("a_deepbrainish_word").is_empty());
}

/// Every `.rs` file under `dir`, recursively, as repository-relative paths.
fn rust_files(dir: &str) -> Vec<String> {
    let root = qip_acceptance::repository_root();
    let mut out = Vec::new();
    let mut stack = vec![root.join(dir)];
    while let Some(d) = stack.pop() {
        for entry in fs::read_dir(&d).unwrap_or_else(|e| panic!("{}: {e}", d.display())) {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(
                    path.strip_prefix(&root)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                );
            }
        }
    }
    out.sort();
    out
}

/// The scan set: the manifest, the unit, and every Rust module the node has.
/// Three files (`main.rs`, `pass.rs`, the unit) once stood for the whole node
/// while it had about forty modules, so a brain URL read in `mesh.rs` passed.
fn node_scan_set() -> Vec<String> {
    let mut files = rust_files("backend/crates/apps/qip-edge-node/src");
    files.push("backend/crates/apps/qip-edge-node/Cargo.toml".into());
    files.push("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl".into());
    files
}

#[test]
fn the_deployed_node_is_told_no_fast_or_deep_brain_endpoint() {
    let files = node_scan_set();
    assert!(
        files.len() > 30,
        "premise: every node module was enumerated, not three files: {}",
        files.len()
    );
    for must in [
        "src/mesh.rs",
        "src/main.rs",
        "Cargo.toml",
        "startup.sh.tftpl",
    ] {
        assert!(
            files.iter().any(|f| f.ends_with(must)),
            "premise: {must} is in the scan set"
        );
    }
    for file in &files {
        let text = read(file);
        assert!(
            !text.is_empty(),
            "premise: {file} was read and is not empty"
        );
        let hits = brain_lines_in(&text, mode_for(file));
        assert!(
            hits.is_empty(),
            "{file} names a cognitive-lane endpoint: {hits:?}"
        );
        let aliases = alias_lines_in(&text, mode_for(file));
        assert!(
            aliases.is_empty(),
            "{file} names the cognitive lane by an alias: {aliases:?}"
        );
        if mode_for(file) == Mode::Rust {
            let joined = joined_hits(&text);
            assert!(
                joined.is_empty(),
                "{file} names the cognitive lane in a name split by concat! or a line continuation: {joined:?}"
            );
        }
    }
}

/// R12-COVERAGE-7149, decision 33.436 rule (b): every string literal that
/// starts `QIP_` in the node's or `qip-peer-link`'s `src/` is on the committed
/// list. The node reads most names through constants in other modules, so the
/// rule checks where a name is written. Without it `"QIP_DEEPBRAIN_URL"` was
/// refused only by the brain token, and `"QIP_DEEPBR"` plus `"AIN_URL"` by
/// nothing.
#[test]
fn rule_b_every_qip_literal_in_the_node_and_peer_link_is_on_the_committed_list() {
    let names = env_names();
    assert!(
        !names.is_empty(),
        "premise: the list was read and is not empty"
    );
    let node = rust_files("backend/crates/apps/qip-edge-node/src");
    let peer = peer_link_scan_set();
    assert!(node.len() > 30, "premise: every node module was enumerated");
    assert!(
        peer.iter().any(|f| f.ends_with("src/wire.rs")),
        "premise: peer-link's wire.rs, where the mesh names are declared, is read: {peer:?}"
    );
    let mut written = 0;
    for file in node.iter().chain(&peer) {
        let text = read(file);
        written += qip_literals(&text).len();
        let unlisted = unlisted_qip_literals(&text, &names);
        assert!(
            unlisted.is_empty(),
            "{file} writes a QIP_ name the node is not listed to read: {unlisted:?}; add it to scripts/game-day/node-env-names.json only if the node should read it"
        );
    }
    assert!(
        written > 40,
        "premise: the scan saw the node's names: {written}"
    );
    // The refusals: an unlisted brain name, any letter case, and an unlisted split piece.
    assert_eq!(
        unlisted_qip_literals("let n = \"QIP_DEEPBRAIN_URL\";", &names).len(),
        1
    );
    assert_eq!(
        unlisted_qip_literals("let n = \"qip_deepbrain_url\";", &names).len(),
        1
    );
    assert_eq!(
        unlisted_qip_literals("let n = \"QIP_DEEPBR\".to_owned() + \"AIN_URL\";", &names).len(),
        1
    );
    // A listed name, a name with trailing prose, a non-QIP literal and a comment pass.
    assert!(unlisted_qip_literals("let n = \"QIP_VENUE_FEED\";", &names).is_empty());
    assert!(unlisted_qip_literals("let m = \"QIP_VENUE_FEED is not set\";", &names).is_empty());
    assert!(
        unlisted_qip_literals("let n = \"venue_feed\"; // \"QIP_DEEPBRAIN_URL\"", &names)
            .is_empty()
    );
}

/// The list's own premises. An empty list refuses everything and so guards
/// nothing; a dead entry is a name the node may read that nothing writes,
/// which is how a list outlives the code it describes; a brain token on the
/// list would admit the very name the other rules exist to refuse.
#[test]
fn rule_b_the_committed_list_is_non_empty_has_no_dead_entry_and_names_no_brain() {
    let names = env_names();
    let sources: Vec<String> = rust_files("backend/crates/apps/qip-edge-node/src")
        .iter()
        .chain(&peer_link_scan_set())
        .map(|f| read(f))
        .collect();
    assert!(sources.len() > 30, "premise: the sources were read");
    let problems = env_name_list_problems(&names, &sources);
    assert!(problems.is_empty(), "{problems:?}");
    let mut dead = names.clone();
    dead.push("QIP_NOT_WRITTEN_ANYWHERE".into());
    assert_eq!(env_name_list_problems(&dead, &sources).len(), 1);
    let mut brain = names.clone();
    brain.push("QIP_DEEPBRAIN_URL".into());
    let found = env_name_list_problems(&brain, &sources);
    assert!(
        found.iter().any(|p| p.contains("carries a brain token")),
        "{found:?}"
    );
    assert_eq!(env_name_list_problems(&[], &sources).len(), 1);
}

/// Rule (c). `format!("QIP_{}", "DEEPBRAIN_URL")` builds a name no literal
/// holds; the shape is refused instead of decoded.
#[test]
fn rule_c_format_concat_and_stringify_with_a_qip_literal_are_refused() {
    let node = rust_files("backend/crates/apps/qip-edge-node/src");
    assert!(node.len() > 30, "premise: every node module was enumerated");
    for file in &node {
        let hits = macro_built_qip_names(&read(file));
        assert!(hits.is_empty(), "{file}: {hits:?}");
    }
    for shape in [
        "let n = format!(\"QIP_{}\", \"DEEPBRAIN_URL\");",
        "const N: &str = concat!(\"QIP_DEEP\", \"BRAIN_URL\");",
        "let n = format!(\"{}\", \"qip_x\");",
        "let n = stringify!(\"Qip_x\");",
        "let n = format!(\n    \"QIP_{}\",\n    other(')'),\n);",
        "let n = std::format! [ \"QIP_{}\", a ];",
    ] {
        assert_eq!(macro_built_qip_names(shape).len(), 1, "{shape}");
    }
    // Not refused: a macro without such a literal, a QIP_ literal outside a macro,
    // a literal after the macro closed, and a macro named inside a string.
    for shape in [
        "let n = format!(\"{}:{}\", a, b);",
        "let n = \"QIP_VENUE_FEED\";",
        "let n = format!(\"{}\", a) + \"QIP_VENUE_FEED\";",
        "let n = \"format!(\\\"QIP_x\\\")\";",
        "let n = reformat!(\"QIP_x\");",
        "// format!(\"QIP_x\")",
    ] {
        assert!(macro_built_qip_names(shape).is_empty(), "{shape}");
    }
}

/// Rule (d). `"\x44EEPBRAIN"` is a brain name no token scan reads.
#[test]
fn rule_d_a_hex_or_unicode_escape_in_a_string_literal_is_refused() {
    let node = rust_files("backend/crates/apps/qip-edge-node/src");
    assert!(node.len() > 30, "premise: every node module was enumerated");
    for file in &node {
        let hits = escaped_literals(&read(file));
        assert!(hits.is_empty(), "{file}: {hits:?}");
    }
    for shape in [
        "let n = \"\\x44EEPBRAIN\";",
        "let n = \"\\u{44}EEPBRAIN\";",
        "let n = b\"\\x44EEP\";",
        "let n = \"a\\\\\\x44\";",
    ] {
        assert_eq!(escaped_literals(shape).len(), 1, "{shape}");
    }
    // Ordinary escapes, an escaped backslash before `x`, a raw string and a char are not it.
    for shape in [
        "let n = \"a\\nb\\t\\\"c\\\"\";",
        "let n = \"a\\\\xb\";",
        "let n = r\"\\x44\";",
        "let n = '\\u{44}';",
        "let n = \"x\"; // \"\\x44\"",
    ] {
        assert!(escaped_literals(shape).is_empty(), "{shape}");
    }
}

/// Every evading shape the readers named, and the rule that refuses it. Each is
/// refused by at least one rule; the isolating rows show a rule holding alone.
#[test]
fn each_evading_shape_is_refused_by_the_rule_that_owns_it() {
    let names = env_names();
    assert!(!names.is_empty(), "premise: the list was read");
    let rows: [(&str, &[&str]); 8] = [
        (
            "let n = format!(\"QIP_{}\", \"DEEPBRAIN_URL\");",
            &["a", "b", "c"],
        ),
        (
            "let n = \"QIP_DEEP\".to_owned() + \"BRAIN_URL\";",
            &["a", "b"],
        ),
        ("let n = \"\\x44EEPBRAIN\";", &["d"]),
        ("let n = \"QIP_DEEPBRAIN_URL\";", &["a", "b"]),
        (
            "const N: &str = concat!(\"QIP_DEEP\", \"BRAIN_URL\");",
            &["a", "b", "c"],
        ),
        // Rule (b) alone: split where no token, joined view or alias sees it.
        ("let n = \"QIP_DEEPBR\".to_owned() + \"AIN_URL\";", &["b"]),
        // Rule (c) alone: the name is listed, the macro is the finding.
        ("let n = format!(\"QIP_VENUE_FEED\");", &["c"]),
        // Nothing: a listed literal read the ordinary way.
        ("let n = \"QIP_VENUE_FEED\";", &[]),
    ];
    for (shape, want) in rows {
        assert_eq!(rules_refusing(shape, &names), want, "{shape}");
    }
}

/// The deployed node as a whole, rule by rule, with the file named. Mutation
/// shape: append an evading form to `mesh.rs` and this test fails naming it.
#[test]
fn the_deployed_node_passes_rules_b_c_and_d_in_every_file() {
    let names = env_names();
    let node = rust_files("backend/crates/apps/qip-edge-node/src");
    let peer = peer_link_scan_set();
    assert!(node.len() > 30, "premise: every node module was enumerated");
    assert!(
        node.iter().any(|f| f.ends_with("src/mesh.rs")),
        "premise: mesh.rs is read"
    );
    assert!(!peer.is_empty(), "premise: peer-link src was enumerated");
    let mut failures = Vec::new();
    for file in &node {
        failures.extend(rule_failures(file, &read(file), &names, true));
    }
    for file in &peer {
        failures.extend(rule_failures(file, &read(file), &names, false));
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_scan_sees_a_brain_name_split_by_concat_or_a_line_continuation() {
    // Each shape is a name no single physical line holds whole. The per-line
    // brain-name scan alone passed all of them (reader r92), so a node could
    // have been told where a brain is with the check green.
    let shapes = [
        "const X: &str = concat!(\"QIP_DEEP\", \"BRAIN_URL\");",
        "const X: &str = concat!(\"QIP_FAST\", \"BRAIN_URL\");",
        "const X: &str = \"QIP_DEEP\\\n    BRAIN_URL\";",
        "const X: &str = \"QIP_FAST\\\n    BRAIN_URL\";",
        "const X: &str = concat!(\n    \"QIP_DEE\",\n    \"PBRAIN_URL\",\n);",
    ];
    for shape in shapes {
        assert!(
            brain_lines(shape).is_empty(),
            "premise: the per-line brain scan alone sees nothing in {shape:?}"
        );
        assert!(
            !joined_hits(shape).is_empty(),
            "the joined view must see a split brain name in {shape:?}"
        );
    }
    // A split that also dodges the per-line alias scan (`BRAIN_URL` is a whole
    // `brain` token there), so the joined view is the only thing that can fire.
    let hidden = "const X: &str = concat!(\"QIP_DEEPBR\", \"AIN_URL\");";
    assert!(brain_lines(hidden).is_empty() && alias_lines(hidden).is_empty());
    assert!(!joined_hits(hidden).is_empty());
    // Ordinary code and a comment about a brain stay clean.
    assert!(
        joined_hits("let a = concat!(\"qip\", \"_edge\");\n// qip-deepbrain is not used")
            .is_empty()
    );
}

#[test]
fn the_scan_sees_a_brain_read_in_any_module_a_one_line_env_read_a_dependency_and_an_alias() {
    let mesh_style = "fn peer() {\n    let u = \"http://qip-deepbrain:8080\";\n}";
    assert_eq!(brain_lines(mesh_style).len(), 1);
    assert_eq!(
        brain_lines("let v = env::var(\"QIP_DEEP_BRAIN_URL\");").len(),
        1
    );
    assert_eq!(
        brain_lines("qip-fastbrain = { path = \"../qip-fastbrain\" }").len(),
        1
    );
    assert_eq!(
        alias_lines("let v = std::env::var(\"QIP_COGNITION_URL\");").len(),
        1
    );
    assert!(alias_lines("// cognition is not read here").is_empty());
}

/// R12-COVERAGE-7149: the Rust suite and `node-independence.mjs` refuse the
/// same aliases. They read one committed list, and this feeds the two
/// spellings the script's ALIAS caught and the Rust copy once did not.
/// The unit and `Cargo.toml` are read with `#` comments only. This is the text
/// shape of `startup.sh.tftpl`: a shell glob, then a line naming a brain.
#[test]
fn a_shell_glob_in_the_unit_does_not_hide_a_later_brain_line() {
    let unit = "chmod 0444 /etc/qip/*\nQIP_BRAIN_URL=x\n";
    let path = "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl";
    assert_eq!(alias_lines_in(unit, mode_for(path)).len(), 1);
    let unit_brain = "ls /opt/qip/*\nqip-deepbrain:8080\n";
    assert_eq!(brain_lines_in(unit_brain, mode_for(path)).len(), 1);
    let toml =
        "[dependencies]\n# a comment about qip-deepbrain\nqip-fastbrain = { path = \"x\" }\n";
    assert_eq!(brain_lines_in(toml, mode_for("Cargo.toml")).len(), 1);
    // The Rust lexer on the same text is the mistake: it opens a block comment.
    assert!(alias_lines_in(unit, Mode::Rust).is_empty());
}

/// Reader round 88: in Rust mode the scan dropped every line starting with
/// `#`, which is how a Rust attribute starts, so an attribute-led line naming
/// a brain was never read. Mutation: restore the unconditional `#` drop.
#[test]
fn an_attribute_led_code_line_is_scanned() {
    let text = "#[allow(dead_code)] const X: &str = \"QIP_BRAIN_URL\";";
    assert_eq!(alias_lines_in(text, Mode::Rust).len(), 1, "{text}");
    let brain = "#[rustfmt::skip] const U: &str = \"qip-deepbrain:8080\";";
    assert_eq!(brain_lines_in(brain, Mode::Rust).len(), 1, "{brain}");
    // A `#` line is still a comment in the unit and in Cargo.toml.
    assert!(alias_lines_in("# QIP_BRAIN_URL=x", Mode::Hash).is_empty());
}

/// A string literal continues across lines. The lexer once reset at each line
/// end, so a continuation line holding `// QIP_BRAIN_URL` was cut as a comment.
#[test]
fn a_multi_line_string_literal_is_not_cut_at_a_slash_slash_on_its_continuation_line() {
    let text = "let s = \"first line\n// QIP_BRAIN_URL\n\";\nlet x = 1;";
    assert_eq!(alias_lines(text).len(), 1, "{text}");
    let raw = "let s = r#\"first \" line\n// QIP_BRAIN_URL\n\"#;\nlet x = 1;";
    assert_eq!(alias_lines(raw).len(), 1, "{raw}");
    // After the string closes, comments are comments again.
    let after = "let s = \"a\nb\";\n// QIP_BRAIN_URL";
    assert!(alias_lines(after).is_empty(), "{after}");
}

#[test]
fn the_scan_sees_code_after_a_block_comment_and_a_leading_deref() {
    assert_eq!(
        brain_lines("/* x */ let u = \"qip-deepbrain:8080\";").len(),
        1
    );
    assert_eq!(alias_lines("/* x */ let u = \"QIP_BRAIN_URL\";").len(), 1);
    assert_eq!(
        brain_lines("*slot = \"http://qip-deepbrain:8080\";").len(),
        1
    );
    assert_eq!(alias_lines("*slot = \"QIP_BRAIN_URL\";").len(), 1);
    // Comments in every shape are still comments, and `//` inside a URL is not one.
    let block = "/* the node never reads\n * QIP_BRAIN_URL or qip-deepbrain\n */\nlet x = 1;";
    assert!(brain_lines(block).is_empty() && alias_lines(block).is_empty());
    assert!(brain_lines("let x = 1; // qip-deepbrain").is_empty());
    assert!(brain_lines("/* a /* nested */ qip-deepbrain */ let x = 1;").is_empty());
    assert_eq!(
        brain_lines("let u = \"http://qip-deepbrain:8080\"; // c").len(),
        1
    );
    assert_eq!(brain_lines("FOO=http://qip-deepbrain:8080").len(), 1);
    assert_eq!(
        brain_lines("let q = '\"'; let u = \"qip-deepbrain\";").len(),
        1
    );
}

#[test]
fn the_rust_scan_and_the_node_script_refuse_the_same_aliases() {
    for line in [
        "let v = std::env::var(\"QIP_BRAIN_URL\");",
        "let b = \"brain-host:8080\";",
        "let b = \"brains.internal\";",
        "let v = std::env::var(\"QIP_COGNITION_URL\");",
        "QIP_SLOW_LANE_ADDR=x",
    ] {
        assert_eq!(alias_lines(line).len(), 1, "alias_lines missed: {line}");
    }
    assert!(alias_lines("let brainstorm = 1;").is_empty());
    assert!(alias_lines("// QIP_BRAIN_URL is not read").is_empty());
    // The script reads the same file and the spec holds its side; here the file
    // itself must carry the tokens the issue named.
    let t = tokens();
    assert!(t.alias_whole_tokens.iter().any(|n| n == "brain"));
    assert!(
        t.alias_left_bounded_prefixes
            .iter()
            .any(|n| n == "qip_brain")
    );
}

/// R12-COVERAGE-7149: the release step reaches the node's health port the one
/// way its firewall allows. The node's IAP rule admits tcp:22 only, so a
/// tunnel to the health port is refused; the path is an SSH port forward
/// through IAP. The text and the rule are pinned to each other so editing
/// either alone fails.
#[test]
fn the_release_step_reaches_the_health_port_by_an_ssh_forward_the_iap_rule_admits() {
    let tf = read("infrastructure/terraform/modules/execution-node/main.tf");
    let rule_at = tf
        .find("resource \"google_compute_firewall\" \"iap_ssh\"")
        .expect("premise: the iap_ssh rule exists");
    let rule = &tf[rule_at..];
    let rule = &rule[..rule.find("\n}\n").expect("rule closes")];
    assert!(
        rule.contains("ports    = [\"22\"]") && rule.contains("35.235.240.0/20"),
        "premise: the IAP rule admits tcp:22 from the IAP range and nothing else: {rule}"
    );
    assert!(
        !rule.contains("health_port"),
        "the IAP rule must not admit the health port, else this test's premise changed"
    );
    let step = read("docs/archive/blueprint/lanes/wave1210-release-step.md");
    assert!(
        step.contains(
            "gcloud compute ssh <node> --tunnel-through-iap -- -L <p>:127.0.0.1:<health port>"
        ),
        "the release step names the SSH forward through IAP"
    );
    assert!(
        !step.contains("an IAP tunnel to the node's health port"),
        "the release step no longer promises a tunnel to a port the rule refuses"
    );
}

#[test]
fn the_independence_drill_starts_the_node_alone_and_without_a_brain_address() {
    let text = read("scripts/game-day/scenarios/independent-lane-deploy.json");
    let scenario: serde_json::Value = serde_json::from_str(&text).expect("the scenario is JSON");
    let processes = scenario["processes"].as_array().expect("processes");
    assert_eq!(
        processes.len(),
        1,
        "the drill starts exactly one process: the node"
    );
    assert_eq!(processes[0]["binary"], "qip-edge-node");
    let env = processes[0]["env"].as_object().expect("env");
    assert!(
        env.contains_key("QIP_VENUE_FEED"),
        "premise: the env block was read"
    );
    for key in env.keys() {
        assert!(
            !key.starts_with("QIP_FABRIC"),
            "{key}: the node is given no broker either, since the broker is the cognitive lane's transport"
        );
    }
    // The scenario's prose says the brains are absent, so only what the node is
    // *given* (its environment) is searched, not the sentence describing it.
    let given = serde_json::to_string_pretty(&processes[0]["env"]).unwrap();
    assert!(
        brain_lines(&given).is_empty(),
        "the node's environment names a brain: {given}"
    );
    let during = scenario["during"].as_array().expect("during");
    let names: Vec<&str> = during
        .iter()
        .map(|c| c["metric"]["name"].as_str().unwrap_or(""))
        .collect();
    assert!(
        names.contains(&"qip_edge_work_passes_total"),
        "it must judge passes, not liveness: {names:?}"
    );
    assert!(
        names.contains(&"qip_edge_halted"),
        "it must judge that the node is not halted: {names:?}"
    );
}

#[test]
fn the_post_deploy_script_and_its_committed_result_exist_and_the_result_is_met() {
    let script = read("scripts/game-day/node-independence.mjs");
    assert!(script.contains("qip_edge_work_passes_total") && script.contains("qip_edge_halted"));
    let dir = qip_acceptance::repository_root().join("docs/archive/ops/game-days/results");
    let met: Vec<_> = fs::read_dir(&dir)
        .expect("results dir")
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .ends_with("-independent-lane-deploy.json")
        })
        .map(|e| {
            serde_json::from_str::<serde_json::Value>(&fs::read_to_string(e.path()).unwrap())
                .unwrap()
        })
        .collect();
    assert!(!met.is_empty(), "a recorded run of the drill is committed");
    assert!(
        met.iter().any(|r| r["verdict"] == "met"),
        "the committed run met its checks"
    );
}

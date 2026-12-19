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
    let step = read("docs/blueprint/lanes/wave1210-release-step.md");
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
    let dir = qip_acceptance::repository_root().join("docs/ops/game-days/results");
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

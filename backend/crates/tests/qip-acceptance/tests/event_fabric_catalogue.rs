//! The committed local stream catalogue and its grants (ADR 0100 §5 and §7;
//! FABRIC-045/046/047/057/110, CONTRACT-037).
//!
//! `infrastructure/event-fabric/streams.local.json` is the ACL for the P0
//! control stream — capital grants, `PolicyDistributed`, `KillSwitchEngaged`
//! — and the one place seal cadence and peak byte rate are declared for the
//! first working slice. ADR 0100 §5: "declared in a committed stream
//! catalogue; nothing rests on a broker default". This suite reads the file
//! a deployment would read, through the same [`Catalogue::parse`] the broker
//! and the node use, so a catalogue that the parser refuses fails here
//! before any process refuses to start on it.
//!
//! What it holds that the parser alone does not:
//!
//! * **No key the parser ignores.** `Catalogue::parse` deserialises into a
//!   struct without `deny_unknown_fields`, so a misspelt `lag_limt` beside a
//!   correct `lag_limit`, or a declaration like `archive_required: true` that
//!   no type carries, parses cleanly and is read by nothing. A declaration
//!   nobody reads is the broker default FABRIC-057 refuses, wearing a
//!   committed file's clothes.
//! * **Exactly the grants the slice uses.** The parser refuses a malformed
//!   grant; it cannot refuse a well-formed grant nobody needed, or notice a
//!   needed one is missing. An earlier grant list omitted the node's consume
//!   grant on its own control key, so an enforcing broker would never have
//!   delivered the fixture capital grant to the cell it was for.
//! * **Archive-required is the retention class, not a separate flag.** The
//!   catalogue schema has no archive field, and this suite does not add one
//!   the parser would drop. A stream is archive-required exactly when
//!   `StreamPolicy::archive_required` says so for its declared retention
//!   class (§22.1's `Never` or `InMemoryFixed` are the two that are not): the
//!   log may roll a replaceable record by age, and may delete nothing else
//!   before it is archived. P2 is archive-required too, or a spool mixing P1
//!   and P2 never returns to baseline (ADR 0100 §8 test 8). SLICE-38's broker
//!   answers the identical question off the identical method, so the two
//!   never drift into disagreement about the same stream.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use qip_acceptance::{read, repository_root};
use qip_events::EventBody;
use qip_events::event_fabric::catalogue::{
    Catalogue, FrameDirection, FrameDurability, FrameSigning, KeyScope, Permission,
};
use qip_events::event_fabric::policy::{Mirroring, OverloadPolicy, QosClass};
use qip_mesh::spine::{CELL_DELTA_TOPIC, CapitalGrantFrame, HaltFrame, HedgeFrame, PolicyFrame};

const CATALOGUE: &str = "infrastructure/event-fabric/streams.local.json";
const MANAGED_CATALOGUE: &str = "infrastructure/event-fabric/streams.managed.json";
const SPINE_SOURCE: &str = "backend/crates/services/qip-mesh/src/spine.rs";
/// Every file of the spine's crate, not only `spine.rs`: a frame declared in
/// `delta.rs`, `state.rs` or a module added next year travels the same wire.
const MESH_SOURCES: &str = "backend/crates/services/qip-mesh/src";
/// The cell's end of the spine, where the upward delta's `EventBody` lives.
const EDGE_MESH_SOURCE: &str = "backend/crates/edge/qip-edge/src/mesh.rs";
/// Every file of the cell's crate, not only `mesh.rs`: an upward body
/// implemented in `cell.rs`, or in a child module `mesh/wire.rs` that
/// `mesh.rs` declares with `mod wire;`, travels the same spine.
const EDGE_SOURCES: &str = "backend/crates/edge/qip-edge/src";
/// The crates `qip-mesh` re-exports whole or by module, each with the source
/// directory both scans walk as if it were `qip-mesh`'s own: after `pub use
/// qip_peer as peer;` a `qip_peer::XFrame` is `qip_mesh::peer::XFrame`, a
/// frame on the spine crate's surface that no file under `qip-mesh/src`
/// declares. A crate re-exported that way and not listed here is refused by
/// [`qip_mesh_re_exports_no_glob_and_no_crate_whose_source_the_scans_do_not_walk`],
/// and a row naming a crate nothing re-exports is refused there too. So is
/// one item of a crate (`pub use qip_contracts::LooseDelta;`, whose
/// `EventBody` impl is in that crate's source) and a `pub extern crate x as
/// y;`, which re-exports the crate whole as a `pub use x as y;` does.
const RE_EXPORTED_CRATES: [(&str, &str); 1] = [("qip_peer", "backend/crates/libs/qip-peer/src")];
const SCHEMA_LOCK: &str = "backend/crates/libs/qip-events/schemas.lock.json";

/// The one cell the local slice runs. `reflex:<cell>` is its identity, and
/// its node must be started with this cell id for its own-key grants to
/// match the partition it writes.
const CELL: &str = "reflex:cell-local";

/// Every key a stream declaration carries, in `RawStream`'s own terms.
/// Fifteen policy fields, plus the stream's name and its admitted topics.
const STREAM_KEYS: [&str; 18] = [
    "name",
    "partitions",
    "qos_class",
    "partition_key",
    "ordering",
    "retention",
    "replication_factor",
    "mirroring",
    "overload_policy",
    "ack_profile",
    "byte_quota_per_producer",
    "message_quota_per_producer",
    "lag_limit",
    "entitlement_dataset",
    "entitlement_usage",
    "seal_age_ms",
    "peak_bytes_per_second",
    "topics",
];

/// The longest seal age an archive-required stream may declare in the
/// local slice. ADR 0100 §8 test 8 waits for the spool to return to
/// baseline after archive, and archive only follows a seal; a seal age of
/// minutes would make that test either slow or, with a shorter timeout,
/// silently unable to observe the release it exists to prove.
const MAX_ARCHIVE_REQUIRED_SEAL_AGE_MS: u64 = 2_000;

fn catalogue_text() -> String {
    read(CATALOGUE)
}

fn catalogue() -> Catalogue {
    match Catalogue::parse(catalogue_text().as_bytes()) {
        Ok(catalogue) => catalogue,
        Err(error) => panic!("{CATALOGUE} is refused by Catalogue::parse: {error}"),
    }
}

/// The four streams of the slice and their classes, as ADR 0100 §5 and the
/// slice plan name them.
fn expected_streams() -> BTreeMap<&'static str, QosClass> {
    BTreeMap::from([
        ("control.local", QosClass::P0Control),
        ("reflex-outcomes.local", QosClass::P1Outcomes),
        ("reflex-journal.local", QosClass::P2MarketJournal),
        ("telemetry.local", QosClass::P4Telemetry),
    ])
}

#[test]
fn the_committed_catalogue_validates_and_declares_every_field_of_every_stream() {
    let text = catalogue_text();
    let raw: serde_json::Value = serde_json::from_str(&text).expect("the catalogue is JSON");
    let raw_streams = raw["streams"].as_array().expect("a `streams` array");
    assert!(!raw_streams.is_empty(), "the catalogue declares no streams");

    // Every declared key, present and known. A missing key is refused by the
    // parser below too, but only this check refuses a key the parser would
    // silently drop.
    let known: BTreeSet<&str> = STREAM_KEYS.iter().copied().collect();
    for stream in raw_streams {
        let object = stream.as_object().expect("a stream is an object");
        let name = object
            .get("name")
            .and_then(|name| name.as_str())
            .unwrap_or("<unnamed>");
        let present: BTreeSet<&str> = object.keys().map(String::as_str).collect();
        let missing: Vec<&&str> = known.difference(&present).collect();
        let unknown: Vec<&&str> = present.difference(&known).collect();
        assert!(
            missing.is_empty(),
            "stream '{name}' does not declare {missing:?}; FABRIC-057 refuses a broker default"
        );
        assert!(
            unknown.is_empty(),
            "stream '{name}' carries {unknown:?}, which Catalogue::parse ignores — a declaration \
             nothing reads"
        );
    }
    let top: BTreeSet<&str> = raw
        .as_object()
        .expect("the catalogue is an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        top,
        BTreeSet::from(["grants", "spine_frames", "streams"]),
        "the catalogue holds a top-level key Catalogue::parse ignores"
    );
    // The same for a grant: a `key_scpoe` beside no `key_scope` is refused by
    // the parser, but a stray `expires` or `note` would be read as a
    // restriction by a person and as nothing by the broker.
    let grant_keys = BTreeSet::from(["identity", "key_scope", "permission", "stream"]);
    for grant in raw["grants"].as_array().expect("a `grants` array") {
        let present: BTreeSet<&str> = grant
            .as_object()
            .expect("a grant is an object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            present, grant_keys,
            "grant {grant} carries a key Catalogue::parse ignores, or lacks one"
        );
    }

    let catalogue = catalogue();
    let declared: BTreeMap<&str, QosClass> = catalogue
        .streams()
        .iter()
        .map(|(name, stream)| (name.as_str(), stream.policy.qos_class()))
        .collect();
    assert_eq!(
        declared,
        expected_streams(),
        "the catalogue must declare exactly the slice's four streams, each in its class"
    );
    assert_eq!(
        raw_streams.len(),
        declared.len(),
        "a stream is declared twice, and the parser kept only the last"
    );

    for (name, stream) in catalogue.streams() {
        let policy = &stream.policy;
        assert_eq!(
            policy.partition_key(),
            "cell",
            "stream '{name}' must be keyed by cell, so a gap or break parks one cell (ADR 0100 §4)"
        );
        for (field, value) in [
            ("byte_quota_per_producer", policy.byte_quota_per_producer()),
            (
                "message_quota_per_producer",
                policy.message_quota_per_producer(),
            ),
            ("lag_limit", policy.lag_limit()),
            ("seal_age_ms", policy.seal_age_ms()),
            ("peak_bytes_per_second", policy.peak_bytes_per_second()),
        ] {
            // Zero is present and well-typed, and would refuse every
            // producer, never seal, or size the node's spool for nothing.
            assert!(value > 0, "stream '{name}' declares {field} = 0");
        }
        // A paper-trading platform's own streams license nothing that could
        // base a live order on them or show them outside the desk.
        assert!(
            !matches!(policy.entitlement().usage(), "trade" | "redistribute"),
            "stream '{name}' entitles '{}', which this platform never needs",
            policy.entitlement().usage()
        );
    }
}

/// The frame-shaped type names a Rust source declares, read as tokens rather
/// than as lines that start with `pub struct `.
///
/// A reader on 2026-12-11 refuted the earlier line-prefix scan: it saw
/// `pub struct XFrame` at the start of a line and nothing else, so a
/// `pub(crate) struct XFrame`, a struct declared after an attribute on the
/// same line, an `enum XFrame`, or a `type XFrame = ...` alias all declared a
/// frame the catalogue test never asked about. This reads every `struct`,
/// `enum`, `union` or `type` keyword in the code (comments and string
/// literals removed first, so prose naming a frame is not a declaration) and
/// takes the identifier after it when that identifier ends in `Frame`.
///
/// A round-51 reader on 2026-12-12 refuted it twice more. A `pub use` is a
/// declaration of the crate's surface as much as a `struct` is: `pub use
/// elsewhere::ZFrame;` or `pub use elsewhere::Y as ZFrame;` puts a frame in
/// `qip_mesh` that no `struct` keyword in the crate names, so every `pub`,
/// `pub(crate)`, `pub(super)` or `pub(in …)` `use` item is read too, grouped
/// or not, and the name it binds — the alias after `as`, or else the last
/// path segment — is taken. And a raw string was read as code: `r"C:\dir\"`
/// ends at its second quote, but the ordinary-string arm took the `\"` for an
/// escape and swallowed every declaration after it, while `r#"one " quote;
/// struct NotAFrame;"#` was split at the inner quote and its prose read as a
/// declaration. See [`strip_non_code`].
fn declared_frame_types(source: &str) -> BTreeSet<String> {
    let code = strip_non_code(source);
    let tokens: Vec<String> = code
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|token| !token.is_empty())
        .map(str::to_string)
        .collect();
    let mut declared: BTreeSet<String> = tokens
        .windows(2)
        .filter(|pair| matches!(pair[0].as_str(), "struct" | "enum" | "union" | "type"))
        .map(|pair| pair[1].clone())
        .filter(|name| name.ends_with("Frame"))
        .collect();
    declared.extend(
        re_exported_names(&lexed(&code))
            .into_iter()
            .filter(|name| name.ends_with("Frame")),
    );
    declared
}

/// Where a raw string literal opens at `chars[i]`, the number of `#` it
/// carries: `r"…"`, `r#"…"#`, `br"…"` or `cr"…"`, and not the `r` ending an
/// identifier, nor a raw identifier such as `r#type`, which has no quote.
fn raw_string_hashes(chars: &[char], i: usize) -> Option<usize> {
    let identifier = |c: char| c.is_alphanumeric() || c == '_';
    if chars.get(i) != Some(&'r') {
        return None;
    }
    let starts_token = match i.checked_sub(1).map(|before| chars[before]) {
        None => true,
        Some('b' | 'c') => i < 2 || !identifier(chars[i - 2]),
        Some(before) => !identifier(before),
    };
    if !starts_token {
        return None;
    }
    let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
    (chars.get(i + 1 + hashes) == Some(&'"')).then_some(hashes)
}

/// Whether a raw identifier — `r#type`, `r#RawFrame`, `r#EventBody` — opens
/// at `chars[i]`: an `r` that starts a token, then `#`, then the first
/// character of an identifier rather than the `"` or `#` of a raw string.
fn raw_identifier_at(chars: &[char], i: usize) -> bool {
    let identifier = |c: char| c.is_alphanumeric() || c == '_';
    chars.get(i) == Some(&'r')
        && chars.get(i + 1) == Some(&'#')
        && chars
            .get(i + 2)
            .is_some_and(|&c| c.is_alphabetic() || c == '_')
        && i.checked_sub(1)
            .is_none_or(|before| !identifier(chars[before]))
}

/// One space for a stretch of source that is not code, and every newline the
/// stretch spanned, so the lines after it keep their numbers and a
/// `#[cfg(test)]` that was alone on its line still is.
fn blank(removed: &[char], code: &mut String) {
    code.push(' ');
    code.extend(removed.iter().filter(|&&c| c == '\n'));
}

/// A Rust source with its line comments, block comments, string literals,
/// raw string literals and character literals each replaced by a space, so
/// prose naming a declaration is not one and tokens on either side stay apart.
/// A raw string has no escapes and ends only at `"` followed by its own number
/// of `#` (see [`declared_frame_types`] for the two ways reading it as an
/// ordinary string went wrong).
///
/// Three more properties, each from the reader of `2d9fee2e1` on
/// 2026-12-12. Every newline inside what is removed is kept (see [`blank`]),
/// so a line of the result is the same line of the source:
/// [`event_body_impls`] hands the result to [`without_test_items`] (until
/// R12-FABRIC-10077's third pass, to the line-based shared
/// `qip_acceptance::production_text`), and the guards report a line a person
/// can open. Block
/// comments nest, as they do in Rust: `/* outer /* inner */ " */` is one
/// comment, and ending it at the first `*/` left a `"` that swallowed `pub
/// struct CommentFrame(u8);` after it. And the `r#` of a raw identifier is
/// dropped, so `pub struct r#RawFrame(u8);` declares `RawFrame` and `impl
/// qip_events::r#EventBody for T` names `EventBody`; read as tokens,
/// `r#RawFrame` was `r` then `RawFrame`, and the scan took `r` for the name.
fn strip_non_code(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let start = i;
        if let Some(hashes) = raw_string_hashes(&chars, i) {
            // Past the `r`, its hashes and the opening quote.
            i += hashes + 2;
            while i < chars.len()
                && !(chars[i] == '"' && (1..=hashes).all(|k| chars.get(i + k) == Some(&'#')))
            {
                i += 1;
            }
            i += 1 + hashes;
            blank(&chars[start..i.min(chars.len())], &mut code);
            continue;
        }
        if raw_identifier_at(&chars, i) {
            i += 2;
            continue;
        }
        match (chars[i], chars.get(i + 1).copied()) {
            ('/', Some('/')) => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                i += 2;
                let mut depth = 1usize;
                while i < chars.len() && depth > 0 {
                    match (chars[i], chars.get(i + 1)) {
                        ('/', Some('*')) => {
                            depth += 1;
                            i += 2;
                        }
                        ('*', Some('/')) => {
                            depth -= 1;
                            i += 2;
                        }
                        _ => i += 1,
                    }
                }
                blank(&chars[start..i.min(chars.len())], &mut code);
            }
            ('"', _) => {
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                i += 1;
                blank(&chars[start..i.min(chars.len())], &mut code);
            }
            // A character literal, so `'"'` opens no string.
            ('\'', Some('\\')) if chars.get(i + 3) == Some(&'\'') => {
                i += 4;
                code.push(' ');
            }
            ('\'', Some(_)) if chars.get(i + 2) == Some(&'\'') => {
                i += 3;
                code.push(' ');
            }
            (c, _) => {
                code.push(c);
                i += 1;
            }
        }
    }
    code
}

/// Code as tokens: each identifier whole and every other non-space character
/// alone, so `::`, `{`, `,`, `<` and `>` stay visible to the readers of `use`
/// trees and `impl` headers below.
fn lexed(code: &str) -> Vec<String> {
    lexed_with_lines(code).0
}

/// [`lexed`], with the 1-based line each token is on beside it, so a guard
/// can name the line it refuses.
fn lexed_with_lines(code: &str) -> (Vec<String>, Vec<usize>) {
    let mut tokens = Vec::new();
    let mut lines = Vec::new();
    let mut word = String::new();
    let mut line = 1;
    for c in code.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            tokens.push(std::mem::take(&mut word));
            lines.push(line);
        }
        if c == '\n' {
            line += 1;
        }
        if !c.is_whitespace() {
            tokens.push(c.to_string());
            lines.push(line);
        }
    }
    if !word.is_empty() {
        tokens.push(word);
        lines.push(line);
    }
    (tokens, lines)
}

fn is_identifier(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '_')
}

/// Whether the tokens before a `use` end in a visibility that exports it:
/// `pub`, or `pub(crate)`, `pub(super)`, `pub(in path)`.
fn is_public(before: &[String]) -> bool {
    match before.last().map(String::as_str) {
        Some("pub") => true,
        Some(")") => before
            .iter()
            .rposition(|token| token == "(")
            .is_some_and(|open| open > 0 && before[open - 1] == "pub"),
        _ => false,
    }
}

/// One leaf of a `use` tree: the index of its `use` keyword among the
/// tokens, whether the item is exported, the whole path it names with every
/// enclosing group's prefix applied (`*` last for a glob, a trailing `self`
/// folded into its parent), and the name it binds (`None` for a glob).
struct UseLeaf {
    keyword: usize,
    public: bool,
    path: Vec<String>,
    bound: Option<String>,
}

/// Every leaf of every `use` item in `tokens`, public or not, grouped and
/// nested or not: `use a::{b::{C as D, self}, *};` is three leaves, `a::b::C`
/// bound as `D`, `a::b` bound as `b`, and the glob `a::*`.
fn use_leaves(tokens: &[String]) -> Vec<UseLeaf> {
    let mut leaves = Vec::new();
    for (k, token) in tokens.iter().enumerate() {
        if token != "use" {
            continue;
        }
        let end = tokens[k..]
            .iter()
            .position(|token| token == ";")
            .map_or(tokens.len(), |offset| k + offset);
        let mut paths = Vec::new();
        read_use_tree(&tokens[k + 1..end], 0, &[], &mut paths);
        let public = is_public(&tokens[..k]);
        leaves.extend(paths.into_iter().map(|(path, bound)| UseLeaf {
            keyword: k,
            public,
            path,
            bound,
        }));
    }
    leaves
}

/// The use tree that starts at `tree[at]` under `prefix`, each leaf pushed as
/// (path, bound name); the index just past the tree is returned. Every arm
/// consumes at least one token, so a malformed tree ends the read rather
/// than looping.
fn read_use_tree(
    tree: &[String],
    mut at: usize,
    prefix: &[String],
    leaves: &mut Vec<(Vec<String>, Option<String>)>,
) -> usize {
    let mut path = prefix.to_vec();
    while let Some(token) = tree.get(at) {
        match token.as_str() {
            ":" => at += 1,
            "*" => {
                path.push("*".to_string());
                leaves.push((path, None));
                return at + 1;
            }
            "{" => {
                at += 1;
                while let Some(next) = tree.get(at) {
                    match next.as_str() {
                        "}" => return at + 1,
                        "," => at += 1,
                        _ => at = read_use_tree(tree, at, &path, leaves),
                    }
                }
                return at;
            }
            "," | "}" => return at,
            segment => {
                path.push(segment.to_string());
                at += 1;
                if tree.get(at).is_some_and(|token| token == ":") {
                    continue;
                }
                let alias = tree
                    .get(at)
                    .filter(|token| *token == "as")
                    .and_then(|_| tree.get(at + 1).cloned());
                if alias.is_some() {
                    at += 2;
                }
                if path.last().is_some_and(|segment| segment == "self") {
                    path.pop();
                }
                let bound = alias.or_else(|| path.last().cloned());
                leaves.push((path, bound));
                return at;
            }
        }
    }
    at
}

/// Every name a public `use` item binds, grouped or not: each leaf's alias
/// after `as`, or else its last path segment.
fn re_exported_names(tokens: &[String]) -> Vec<String> {
    use_leaves(tokens)
        .into_iter()
        .filter(|leaf| leaf.public)
        .filter_map(|leaf| leaf.bound)
        .filter(|name| is_identifier(name))
        .collect()
}

/// Every `.rs` file under `root`, recursively, sorted.
///
/// The round-51 reader refuted the spine-only scan: it read
/// `qip-mesh/src/spine.rs` alone, so a frame declared in `delta.rs`,
/// `state.rs` or a module added later was never asked about. A directory or
/// entry that cannot be read panics rather than being skipped, because a walk
/// that shrinks silently is the same gap with a longer name.
fn rust_sources_under(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = std::fs::read_dir(&directory)
            .unwrap_or_else(|error| panic!("cannot list {}: {error}", directory.display()));
        for entry in entries {
            let path = entry
                .unwrap_or_else(|error| {
                    panic!("cannot read an entry of {}: {error}", directory.display())
                })
                .path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

fn read_source(path: &Path) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// The frame types declared anywhere under `root`: the union of
/// [`declared_frame_types`] over every file [`rust_sources_under`] finds.
fn declared_frame_types_under(root: &Path) -> BTreeSet<String> {
    rust_sources_under(root)
        .iter()
        .flat_map(|path| declared_frame_types(&read_source(path)))
        .collect()
}

/// Past the `<…>` that opens at `tokens[open]`, nesting counted and the `>`
/// of an `->` in an `Fn` bound not taken for a close.
fn past_generics(tokens: &[String], open: usize) -> usize {
    let mut depth = 0usize;
    let mut at = open;
    while let Some(token) = tokens.get(at) {
        match token.as_str() {
            "<" => depth += 1,
            ">" if at > 0 && tokens[at - 1] == "-" => {}
            ">" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
        at += 1;
    }
    at
}

/// The last segment of the path starting at `tokens[at]` — `EventBody`,
/// `qip_events::EventBody`, `::crate::delta::WireDelta` — and where the path
/// ends; `None` when no identifier starts there.
fn path_end(tokens: &[String], at: usize) -> Option<(String, usize)> {
    let separator = |at: usize| {
        tokens.get(at).is_some_and(|t| t == ":") && tokens.get(at + 1).is_some_and(|t| t == ":")
    };
    let mut at = at;
    if separator(at) {
        at += 2;
    }
    let mut last = tokens.get(at).filter(|token| is_identifier(token))?;
    at += 1;
    while separator(at) {
        match tokens.get(at + 2).filter(|token| is_identifier(token)) {
            Some(segment) => {
                last = segment;
                at += 3;
            }
            None => break,
        }
    }
    Some((last.clone(), at))
}

/// The type each `impl EventBody for T` in a source names, in source order,
/// read as tokens: one line or split across many, with or without `impl<…>`
/// generics, a path before the trait or the type, or generics after it.
/// Comments, string and raw string literals are prose, and a `#[cfg(test)]`
/// item is skipped through [`without_test_items`], because a fixture body in
/// a test module never travels the spine — `qip-edge`'s `mesh.rs` tests hold
/// one, `Marker`, on `ServiceStarted`.
///
/// Once the trait is `EventBody`, a type this reader cannot name — a macro's
/// `$t`, say — is reported as its own tokens rather than skipped, so it fails
/// the catalogue check by name instead of passing it by absence.
///
/// The trait is any name the source binds to `EventBody` (see
/// [`event_body_names`]), not only the spelling `EventBody`: `use
/// qip_events::EventBody as Body; impl Body for T {}` implements the same
/// trait, and the reader of `2d9fee2e1` found the scan returned nothing for
/// it, nor for `impl qip_events::r#EventBody for T`.
///
/// Comments and literals are removed *before* the test items are, not
/// after, with the source's lines kept (see [`strip_non_code`]). Until the
/// third pass this scan handed that code to the shared
/// `qip_acceptance::production_text`, which counts braces line by line and
/// does not know a comment from code: a `#[cfg(test)]` module holding `fn
/// f() {} // see {` left its depth at one through the end of the file, a
/// `#[cfg(test)] use std::fmt; // tests only` hid the `;` that ends the item
/// so the skip ran on through the next braced one, a bare `#[cfg(test)]` line
/// inside a block comment skipped the item after the comment, and a raw
/// string whose second line starts `//` had that line dropped as a comment —
/// each of them losing the production `impl` that followed.
///
/// Stripping first did not close the last hole in that helper, and the
/// reader of `86c817ffa` found it: `production_text` skips whatever follows a
/// `#[cfg(test)]` line until a `;` or balanced braces, so a test-only struct
/// *field*, enum variant, match arm or struct-literal field — which ends at
/// a `,` and then at the enclosing `}`, neither of which ends the skip — ran
/// it on through the next braced item. In the house layout that item is the
/// struct's own `impl EventBody`, so `pub struct SecondDelta { pub sequence:
/// u64, #[cfg(test)] pub probe: u8, }` followed by `impl EventBody for
/// SecondDelta {…}` scanned as no impl at all. The test-only field is already
/// an idiom in this repository (`qip-kernel/src/refusal_seam.rs`). The helper
/// is shared by other suites and left as it is; this scan no longer calls it.
fn event_body_impls(source: &str) -> Vec<String> {
    event_body_impls_named(source, &event_body_names([source]))
}

/// Every name `sources` bind to `EventBody` through a `use`: `EventBody`
/// itself, the alias after `as` in a plain or grouped `use`, and — read to a
/// fixed point, across every source given — a name that imports one of those
/// again, so `pub(crate) use qip_events::EventBody as Body;` in `lib.rs` and
/// `use crate::Body;` in `mesh.rs` make `impl Body for T` in `mesh.rs` an
/// `EventBody` impl. A name is matched by its last path segment, so an
/// unrelated `Body` imported beside such an alias is read as the trait: the
/// scan then fails on an impl that is not one, by name, rather than passing
/// one that is.
fn event_body_names<'a>(sources: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let leaves: Vec<UseLeaf> = sources
        .into_iter()
        .flat_map(|source| use_leaves(&lexed(&strip_non_code(source))))
        .collect();
    let mut names = BTreeSet::from(["EventBody".to_string()]);
    loop {
        let more: Vec<String> = leaves
            .iter()
            .filter(|leaf| leaf.path.last().is_some_and(|last| names.contains(last)))
            .filter_map(|leaf| leaf.bound.clone())
            .filter(|bound| is_identifier(bound) && !names.contains(bound))
            .collect();
        if more.is_empty() {
            return names;
        }
        names.extend(more);
    }
}

/// [`event_body_impls`] with the names the trait goes by given, so a scan of
/// several files can resolve an alias one file binds and another uses.
fn event_body_impls_named(source: &str, names: &BTreeSet<String>) -> Vec<String> {
    let tokens = lexed(&without_test_items(&strip_non_code(source)));
    let mut found = Vec::new();
    for (k, token) in tokens.iter().enumerate() {
        if token != "impl" {
            continue;
        }
        let mut at = k + 1;
        if tokens.get(at).is_some_and(|token| token == "<") {
            at = past_generics(&tokens, at);
        }
        let Some((trait_name, after_trait)) = path_end(&tokens, at) else {
            continue;
        };
        if !names.contains(&trait_name) {
            continue;
        }
        let start = if tokens.get(after_trait).is_some_and(|token| token == "for") {
            after_trait + 1
        } else {
            after_trait
        };
        match path_end(&tokens, start).filter(|_| start > after_trait) {
            Some((type_name, _)) => found.push(type_name),
            None => found.push(
                tokens[start..]
                    .iter()
                    .take_while(|token| !matches!(token.as_str(), "{" | ";" | "where"))
                    .map(String::as_str)
                    .collect(),
            ),
        }
    }
    found
}

/// The keywords that open an item a `#[cfg(test)]` can gate. After the
/// attribute, any further attributes and a visibility, anything else — a
/// field's name, a variant, a match arm's pattern, an expression — is not an
/// item, and the attribute gates that alone. `async fn` and `unsafe impl`
/// are not read as items: the skip then drops nothing, and the scan reads
/// the test code, which fails by name rather than passing by absence.
const ITEM_KEYWORDS: [&str; 12] = [
    "mod",
    "fn",
    "impl",
    "use",
    "const",
    "static",
    "struct",
    "enum",
    "type",
    "trait",
    "extern",
    "macro_rules",
];

/// Code (comments and literals already removed by [`strip_non_code`]) with
/// each `#[cfg(test)]` *item* blanked: the attribute, any further attributes
/// after it, an optional visibility, and the item that keyword opens, through
/// its terminating `;` or the `}` that balances its body. Every newline is
/// kept, so a line of the result is the same line of the source.
///
/// A `#[cfg(test)]` that is not followed by one of [`ITEM_KEYWORDS`] — on a
/// struct field, an enum variant, a match arm, a struct-literal field or an
/// expression statement — drops nothing. That is the hole this replaces: the
/// shared `qip_acceptance::production_text` skipped whatever followed the
/// attribute until a `;` or balanced braces, so a field ending at `,` and
/// then at its struct's `}` ran the skip on through the next braced item —
/// the struct's own `impl EventBody`, in the house layout.
///
/// Two refusals keep a misread from swallowing code. A closer that leaves
/// the scope the attribute sat in ends the search with nothing dropped: no
/// item gated inside a block reaches past that block's `}`, so the field
/// `#[cfg(test)] pub r#type: u8,` — `type` once [`strip_non_code`] has
/// dropped the `r#` — is not taken for a `type` item running on to the next
/// `;` in the file. And an item whose end is never found is not dropped to
/// the end of the file but left whole, for the scan to read.
fn without_test_items(code: &str) -> String {
    let chars: Vec<char> = code.chars().collect();
    let (tokens, starts) = lexed_with_starts(&chars);
    let attribute = ["#", "[", "cfg", "(", "test", ")", "]"];
    let mut dropped = vec![false; chars.len()];
    let mut k = 0;
    while k < tokens.len() {
        let gated = attribute
            .iter()
            .enumerate()
            .all(|(offset, expected)| tokens.get(k + offset).is_some_and(|t| t == expected));
        if !gated {
            k += 1;
            continue;
        }
        match test_item_end(&tokens, k + attribute.len()) {
            Some(end) => {
                let to = starts[end] + tokens[end].chars().count();
                dropped[starts[k]..to].fill(true);
                k = end + 1;
            }
            None => k += attribute.len(),
        }
    }
    chars
        .iter()
        .zip(&dropped)
        .map(|(&c, &gone)| if gone && c != '\n' { ' ' } else { c })
        .collect()
}

/// [`lexed`], over characters, with the index of each token's first
/// character beside it, so [`without_test_items`] can blank a token range in
/// the text it came from.
fn lexed_with_starts(chars: &[char]) -> (Vec<String>, Vec<usize>) {
    let identifier = |c: char| c.is_alphanumeric() || c == '_';
    let mut tokens = Vec::new();
    let mut starts = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let start = at;
        if identifier(chars[at]) {
            while at < chars.len() && identifier(chars[at]) {
                at += 1;
            }
            tokens.push(chars[start..at].iter().collect());
            starts.push(start);
            continue;
        }
        if !chars[at].is_whitespace() {
            tokens.push(chars[at].to_string());
            starts.push(start);
        }
        at += 1;
    }
    (tokens, starts)
}

/// Where the item a `#[cfg(test)]` gates ends, `tokens[at]` being the first
/// token after the attribute: the index of its terminating `;`, or of the
/// `}` that balances its body; `None` when no item keyword follows, when a
/// closer leaves the attribute's scope first, or when the item never ends.
/// `use`, `static`, `type` and a `const` that is not a function end only at
/// their `;`, because `use a::{b, c};` and `const D: S = S { a: 1 };` each
/// close a `{}` before it.
fn test_item_end(tokens: &[String], mut at: usize) -> Option<usize> {
    let is = |at: usize, text: &str| tokens.get(at).is_some_and(|token| token == text);
    while is(at, "#") && is(at + 1, "[") {
        at = closing(tokens, at + 1) + 1;
    }
    if is(at, "pub") {
        at += 1;
        if is(at, "(") {
            at = closing(tokens, at) + 1;
        }
    }
    let keyword = tokens.get(at)?.as_str();
    if !ITEM_KEYWORDS.contains(&keyword) {
        return None;
    }
    let semicolon_only = match keyword {
        "use" | "static" | "type" => true,
        "const" => !["fn", "unsafe", "async", "extern"]
            .iter()
            .any(|qualifier| is(at + 1, qualifier)),
        _ => false,
    };
    let mut depth = 0usize;
    for (end, token) in tokens.iter().enumerate().skip(at) {
        match token.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth = depth.checked_sub(1)?;
                if depth == 0 && token == "}" && !semicolon_only {
                    return Some(end);
                }
            }
            ";" if depth == 0 => return Some(end),
            _ => {}
        }
    }
    None
}

/// The types that implement `EventBody` in the scanned files without being
/// catalogued spine frames themselves, each with the file it is in and the
/// catalogued frame it stands for. Small on purpose: every row is a decoder
/// or encoder of a contract the catalogue already names under another name.
///
/// `WireDelta` (`qip-mesh/src/delta.rs`) is the centre's private decoder of
/// the cell's upward delta — the second `EventBody` on `CELL_DELTA_TOPIC`,
/// beside `qip_edge::CellStateDelta`, which encodes it. One wire contract,
/// catalogued once, as `CellStateDelta`.
const EVENT_BODY_EXCEPTIONS: [(&str, &str, &str); 1] = [(
    "WireDelta",
    "backend/crates/services/qip-mesh/src/delta.rs",
    "CellStateDelta",
)];

/// The directories the spine's frame declarations are read from:
/// `qip-mesh/src`, and the source of every crate [`RE_EXPORTED_CRATES`]
/// lists, because what `qip-mesh` re-exports whole is on its surface.
fn declaration_roots() -> Vec<PathBuf> {
    let root = repository_root();
    std::iter::once(MESH_SOURCES)
        .chain(RE_EXPORTED_CRATES.iter().map(|(_, source)| *source))
        .map(|relative| root.join(relative))
        .collect()
}

/// The directories the `EventBody` scan walks: every declaration root, and
/// all of `qip-edge/src`.
///
/// The reader of `2d9fee2e1` refuted the `mesh.rs`-only read of `qip-edge`:
/// an upward body implemented in `cell.rs`, or in a child module file
/// `mesh/wire.rs` that `mesh.rs` declares with `mod wire;`, was never read.
fn event_body_roots() -> Vec<PathBuf> {
    let mut roots = declaration_roots();
    roots.push(repository_root().join(EDGE_SOURCES));
    roots
}

/// Every `.rs` file under each of `roots`, through [`rust_sources_under`],
/// as (repository-relative path, text).
fn walked_sources(roots: &[PathBuf]) -> Vec<(String, String)> {
    let root = repository_root();
    roots
        .iter()
        .flat_map(|directory| rust_sources_under(directory))
        .map(|path| {
            let shown = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            let text = read_source(&path);
            (shown, text)
        })
        .collect()
}

/// Every `impl EventBody for T` in `sources`, as (file, `T`), the names the
/// trait goes by resolved across all of them at once (see
/// [`event_body_names`]), so an alias bound in one file and implemented in
/// another is still the trait.
fn event_body_impls_across(sources: &[(String, String)]) -> Vec<(String, String)> {
    let names = event_body_names(sources.iter().map(|(_, text)| text.as_str()));
    sources
        .iter()
        .flat_map(|(file, text)| {
            event_body_impls_named(text, &names)
                .into_iter()
                .map(move |name| (file.clone(), name))
        })
        .collect()
}

/// Every `impl EventBody for T` under [`event_body_roots`] — `qip-mesh/src`,
/// the crates it re-exports and `qip-edge/src`, each walked recursively — as
/// (repository-relative file, `T`).
fn event_body_impls_in_spine_sources() -> Vec<(String, String)> {
    event_body_impls_across(&walked_sources(&event_body_roots()))
}

/// The index of the bracket that closes the `[`, `(` or `{` opening at
/// `tokens[open]`, nesting counted; the end of the tokens when none does.
fn closing(tokens: &[String], open: usize) -> usize {
    let (opener, closer) = match tokens.get(open).map(String::as_str) {
        Some("[") => ("[", "]"),
        Some("(") => ("(", ")"),
        _ => ("{", "}"),
    };
    let mut depth = 0usize;
    for (at, token) in tokens.iter().enumerate().skip(open) {
        if token == opener {
            depth += 1;
        } else if token == closer {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return at;
            }
        }
    }
    tokens.len()
}

/// What a walk that reads `*.rs` files by where they sit cannot see, found in
/// one source's code (comments and literals removed), as (line, construct):
///
/// * a `#[path = …]` module, or one under `cfg_attr`, whose file may sit
///   anywhere and be called anything — `frames.in` beside `lib.rs` is never
///   listed by a walk for `*.rs`;
/// * `include!`, which pastes in a file the walk never opens, from
///   `OUT_DIR` as easily as from `../`;
/// * `macro_rules!`, because an impl or a declaration a macro emits is not in
///   the text the scans read: `imp!(qip_events::EventBody, Sneaky)` with the
///   trait passed as a parameter, or `frame!(XFrame)` expanding to `pub
///   struct $n`, each scanned as nothing;
/// * a `derive(…)` naming `EventBody`, or a name `names` binds to it, which
///   would implement the trait with no `impl` written anywhere.
///
/// None is in the walked tree today, so refusing each costs nothing until a
/// change adds one, and then the change has to make the scans able to read it.
fn unreadable_constructs(source: &str, names: &BTreeSet<String>) -> Vec<(usize, String)> {
    let (tokens, lines) = lexed_with_lines(&strip_non_code(source));
    let is = |at: usize, text: &str| tokens.get(at).is_some_and(|token| token == text);
    let mut found = Vec::new();
    for (k, token) in tokens.iter().enumerate() {
        match token.as_str() {
            "#" => {
                let open = if is(k + 1, "!") { k + 2 } else { k + 1 };
                if is(open, "[")
                    && tokens[open..closing(&tokens, open)]
                        .windows(2)
                        .any(|pair| pair[0] == "path" && pair[1] == "=")
                {
                    found.push((lines[k], "#[path] module".to_string()));
                }
            }
            "include" | "macro_rules" if is(k + 1, "!") => {
                found.push((lines[k], format!("{token}!")));
            }
            "derive" if is(k + 1, "(") => {
                if tokens[k + 1..closing(&tokens, k + 1)]
                    .iter()
                    .any(|token| names.contains(token))
                {
                    found.push((lines[k], "derive(EventBody)".to_string()));
                }
            }
            _ => {}
        }
    }
    found
}

/// Every module name a crate's sources declare with `mod`, inline or by
/// file, so a `pub use spine::grant_key;` is read as a path into the crate
/// and not as a re-export of a crate called `spine`.
fn local_modules<'a>(sources: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let mut modules = BTreeSet::new();
    for source in sources {
        let tokens = lexed(&strip_non_code(source));
        for pair in tokens.windows(2) {
            if pair[0] == "mod" && is_identifier(&pair[1]) {
                modules.insert(pair[1].clone());
            }
        }
    }
    modules
}

/// Every glob a public `use` in one source re-exports, as (line, path):
/// `pub use x::*;` and `pub use x::{a, *};` alike. What a glob re-exports is
/// whatever the other module holds, by no name either scan can read.
fn glob_re_exports(source: &str) -> Vec<(usize, String)> {
    let (tokens, lines) = lexed_with_lines(&strip_non_code(source));
    use_leaves(&tokens)
        .into_iter()
        .filter(|leaf| leaf.public && leaf.path.last().is_some_and(|last| last == "*"))
        .map(|leaf| (lines[leaf.keyword], leaf.path.join("::")))
        .collect()
}

/// Every other crate a public `use` in one source re-exports whole or by
/// module, as (line, crate): `qip_peer` for `pub use qip_peer as peer;`, for
/// `pub use qip_peer::{self as peer};` and for `pub use qip_peer::wire;`.
/// A path is into another crate when its first segment is none of `crate`,
/// `self`, `super`, the standard library's three, or a module this crate
/// declares (`modules`, from [`local_modules`]); it re-exports a module when
/// it is the crate alone or its last segment is lower-case, which a type,
/// trait, constant or static is not under rustc's naming lints. A lower-case
/// function re-exported from another crate is read as a module too: that
/// asks for the crate to be walked when it need not be, which fails loudly
/// rather than passing a module through unread.
///
/// `pub extern crate qip_contracts as contracts;` re-exports the crate whole,
/// as `pub use qip_contracts as contracts;` does, and is read the same way:
/// the reader of `86c817ffa` found the guard read `use` items alone, so the
/// `extern crate` spelling put a crate on the surface unwalked (its e7).
fn crate_re_exports(source: &str, modules: &BTreeSet<String>) -> Vec<(usize, String)> {
    let (tokens, lines) = lexed_with_lines(&strip_non_code(source));
    let mut found: Vec<(usize, String)> = use_leaves(&tokens)
        .into_iter()
        .filter(|leaf| leaf.public)
        .filter_map(|leaf| {
            let first = other_crate(&leaf.path, modules)?;
            let last = leaf.path.last()?;
            let module = leaf.path.len() == 1 || last.starts_with(|c: char| c.is_lowercase());
            module.then(|| (lines[leaf.keyword], first.clone()))
        })
        .collect();
    for (k, token) in tokens.iter().enumerate() {
        if token != "extern"
            || tokens.get(k + 1).is_none_or(|next| next != "crate")
            || !is_public(&tokens[..k])
        {
            continue;
        }
        if let Some(krate) = tokens
            .get(k + 2)
            .filter(|name| is_identifier(name))
            .and_then(|name| other_crate(std::slice::from_ref(name), modules))
        {
            found.push((lines[k], krate.clone()));
        }
    }
    found.sort();
    found
}

/// The first segment of `path` when it names another crate: none of
/// `crate`, `self`, `super`, the standard library's three, or a module this
/// crate declares (`modules`, from [`local_modules`]).
fn other_crate<'a>(path: &'a [String], modules: &BTreeSet<String>) -> Option<&'a String> {
    let first = path.first()?;
    let inside = matches!(
        first.as_str(),
        "crate" | "self" | "super" | "std" | "core" | "alloc"
    ) || modules.contains(first);
    (!inside).then_some(first)
}

/// Every other crate a public `use` in one source re-exports one item of —
/// a type, trait, constant or static, by the upper-case last segment
/// [`crate_re_exports`] leaves to this — as (line, crate): `qip_contracts`
/// for `pub use qip_contracts::LooseDelta;`. A glob is [`glob_re_exports`]'s.
///
/// The reader of `86c817ffa` found the guard read only whole crates and
/// modules (its e9): `pub use qip_contracts::LooseDelta;` puts on
/// `qip_mesh`'s surface a type whose `impl EventBody` is in `qip-contracts`'
/// source, which neither scan walks, so a body moved out of `qip-mesh` and
/// re-exported to keep its path — the pattern `qip-edge/src/lib.rs` already
/// follows for the module `qip_execution_engine::conduct` — left both
/// catalogue tests unasked.
fn crate_item_re_exports(source: &str, modules: &BTreeSet<String>) -> Vec<(usize, String)> {
    let (tokens, lines) = lexed_with_lines(&strip_non_code(source));
    use_leaves(&tokens)
        .into_iter()
        .filter(|leaf| leaf.public)
        .filter_map(|leaf| {
            let first = other_crate(&leaf.path, modules)?;
            let last = leaf.path.last()?;
            let item =
                leaf.path.len() > 1 && last != "*" && !last.starts_with(|c: char| c.is_lowercase());
            item.then(|| (lines[leaf.keyword], first.clone()))
        })
        .collect()
}

/// The catalogue name an `EventBody` found in `file` stands for: the frame
/// its [`EVENT_BODY_EXCEPTIONS`] row names, or else its own.
fn catalogue_name<'a>(file: &str, type_name: &'a str) -> &'a str {
    EVENT_BODY_EXCEPTIONS
        .iter()
        .find(|(alias, home, _)| *alias == type_name && *home == file)
        .map_or(type_name, |(_, _, frame)| frame)
}

/// The scan above is held to the shapes a reader named. Each form declares a
/// frame the line-prefix scan it replaced did not see; the prose forms
/// declare none.
///
/// The round-51 reader's three forms are held here too: `pub use x::ZFrame;`
/// and `pub use x::Y as ZFrame;` each declare `ZFrame`, a grouped
/// `pub(crate) use` across lines declares its alias, a raw string ending in a
/// backslash does not swallow the declaration after it, and a raw string
/// holding `struct NotAFrame` behind a lone quote declares nothing.
///
/// Mutation: restrict `declared_frame_types` to the `struct` keyword alone —
/// fails at the `enum` and `type` forms.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// drop the `pub use` arm (the `re_exported_names` extend in
/// `declared_frame_types`) — fails at `pub use x::ZFrame;`; bind the name
/// before `as` instead of after it — fails at `pub use x::Y as ZFrame;`; drop
/// the raw-string arm of `strip_non_code` — fails at the `KFrame` form, its
/// `\"` taken for an escape that swallows the declaration after it, and, with
/// that form removed, at the `NotAFrame` raw string, its prose read as a
/// declaration.
///
/// The reader of `2d9fee2e1` added two more, held here: a nested block
/// comment holding a lone quote, `/* outer /* inner */ " */`, does not end at
/// its first `*/` and swallow the `CommentFrame` after it, and a comment
/// nesting `struct NotAFrame;` between its two closes declares nothing; and
/// `pub struct r#RawFrame(u8);` declares `RawFrame`, not `r`.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// drop the nesting arm of `strip_non_code`'s block comment (the `/*` that
/// counts `depth` up) — fails at the `CommentFrame` form, the `"` left after
/// the first `*/` swallowing the declaration; drop the `raw_identifier_at`
/// skip — fails at the `RawFrame` form, the scan taking `r` for the name.
/// The `pub use` reader is now [`use_leaves`], which [`re_exported_names`]
/// filters, so "bind the name before `as`" above is run in `read_use_tree`;
/// run again there on 2026-12-12 it still fails at `pub use x::Y as ZFrame;`.
/// Rerun against R12-FABRIC-10077's third-pass file the same day: drop the
/// `raw_identifier_at` skip — still fails at `RawFrame`; drop the nesting
/// arm — still fails at `CommentFrame`.
#[test]
fn the_spine_frame_scan_sees_every_declaration_shape_and_no_prose() {
    let declarations = [
        ("pub struct AFrame(pub u8);", "AFrame"),
        ("pub(crate) struct BFrame(u8);", "BFrame"),
        ("pub(super) struct CFrame { x: u8 }", "CFrame"),
        ("#[derive(Debug)] pub struct DFrame(u8);", "DFrame"),
        ("struct EFrame;", "EFrame"),
        ("pub enum FFrame { A }", "FFrame"),
        ("pub type GFrame = AFrame;", "GFrame"),
        ("mod inner { pub struct HFrame(u8); }", "HFrame"),
        ("pub\nstruct\nIFrame(u8);", "IFrame"),
        ("let q = '\"'; pub struct JFrame(u8);", "JFrame"),
        (r##"let p = r"C:\dir\"; pub struct KFrame(u8);"##, "KFrame"),
        ("pub use x::ZFrame;", "ZFrame"),
        ("pub use x::Y as ZFrame;", "ZFrame"),
        (
            "pub(crate) use x::{\n    W,\n    Y as LFrame,\n};",
            "LFrame",
        ),
        (
            "/* outer /* inner */ \" */\npub struct CommentFrame(u8);",
            "CommentFrame",
        ),
        ("pub struct r#RawFrame(u8);", "RawFrame"),
        ("pub use x::{self as MFrame};", "MFrame"),
    ];
    for (source, name) in declarations {
        assert_eq!(
            declared_frame_types(source),
            BTreeSet::from([name.to_string()]),
            "the scan does not see the frame declared by {source:?}"
        );
    }
    for prose in [
        "// pub struct NotAFrame(u8);",
        "/* struct NotAFrame; */",
        "let x = \"struct NotAFrame\";",
        "/// a struct NotAFrame in a doc comment",
        "pub struct Framed(u8);",
        "let q = '\"'; let s = \"a\"; // struct NotAFrame",
        r##"let s = r#"one " quote; struct NotAFrame;"#;"##,
        "pub use x::NotAFrame as Renamed;",
        "/* a /* b */ struct NotAFrame; */",
    ] {
        assert!(
            declared_frame_types(prose).is_empty(),
            "the scan reads a declaration into {prose:?}"
        );
    }
}

/// The walk is held to a tree it did not choose: a frame in a second file
/// and one in a nested module directory are seen beside the one in
/// `spine.rs`, and a file that is not Rust is not read.
///
/// Mutation, run on 2026-12-12 and restored byte for byte (`cmp`): keep only
/// `spine.rs` in `rust_sources_under` — fails here at "reads every .rs file",
/// at the walk premise of
/// `every_qip_mesh_spine_frame_type_is_catalogued_beside_the_fabric_streams`,
/// and at the `WireDelta` exception of the `EventBody` test, which the
/// shrunken walk no longer finds. Run again on 2026-12-12 after the walk took
/// in all of `qip-edge/src`: it still fails here and at that premise, and the
/// `EventBody` test now stops earlier, at its own walk premise for
/// `qip-edge/src`, as do the premises of
/// `no_walked_source_holds_a_path_module_include_or_macro_the_scans_cannot_read`
/// and `qip_mesh_re_exports_no_glob_and_no_crate_whose_source_the_scans_do_not_walk`.
#[test]
fn the_spine_frame_walk_reads_every_rust_file_under_the_crate_not_only_the_spine() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("spine-frame-walk-{}-{nanos}", std::process::id()));
    let files = [
        ("spine.rs", "pub struct AFrame(u8);"),
        ("delta.rs", "pub(crate) struct BFrame(u8);"),
        ("nested/inner.rs", "pub use x::Y as CFrame;"),
        ("notes.md", "pub struct NotAFrame;"),
    ];
    for (name, text) in files {
        let path = root.join(name);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("the fixture tree is writable");
        }
        std::fs::write(&path, text).expect("the fixture file is writable");
    }

    let walked = rust_sources_under(&root);
    let declared = declared_frame_types_under(&root);
    for (name, _) in files {
        std::fs::remove_file(root.join(name)).expect("the fixture file is removable");
    }
    std::fs::remove_dir(root.join("nested")).expect("the fixture subdirectory is removable");
    std::fs::remove_dir(&root).expect("the fixture root is removable");

    assert_eq!(
        walked,
        vec![
            root.join("delta.rs"),
            root.join("nested/inner.rs"),
            root.join("spine.rs"),
        ],
        "the walk reads every .rs file under the root, sorted, and nothing else"
    );
    assert_eq!(
        declared,
        BTreeSet::from([
            "AFrame".to_string(),
            "BFrame".to_string(),
            "CFrame".to_string(),
        ]),
        "the walk unions the frames every file declares"
    );
}

/// [`event_body_impls`] is held to the shapes an `impl` header takes, and to
/// the places one is not code.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`): drop
/// the `impl<…>` skip — fails at the `CBody` form; take the `>` of an `->` for
/// a close — fails at the `GBody` form; read the source without
/// `production_text` — fails at the `#[cfg(test)]` module here, and reads
/// `qip-edge`'s test fixture `Marker` into both catalogue tests; drop the
/// raw-string arm of `strip_non_code` — fails at the raw string here too.
///
/// The reader of `2d9fee2e1` found eight more ways an impl went unread, each
/// held here: the trait renamed on import, plainly (`HBody`), in a group
/// (`IBody`), renamed twice (`JBody`), or as a raw identifier (`KBody`); and
/// a production impl lost after a `#[cfg(test)]` item because
/// `qip_acceptance::production_text` read a comment or a literal as code —
/// a `use` whose `;` hides behind a trailing comment (`LBody`), a test
/// module with `// see {` (`MBody`) or `/* stray { */` (`NBody`), a bare
/// `#[cfg(test)]` line inside a block comment (`OBody`), and a raw string
/// whose second line starts `//` (`PBody`). An alias bound in one file and
/// implemented in another is held by the two-file case below (`QBody`).
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// drop the alias resolution (`event_body_names` returns `EventBody` alone)
/// — fails at `HBody`; resolve names per file inside
/// `event_body_impls_across` — fails at `QBody`; drop the `raw_identifier_at`
/// skip — fails at `KBody`; apply `production_text` before `strip_non_code`
/// instead of after it — fails at `LBody`, and, with each earlier case
/// removed in turn, at `MBody`, `NBody`, `OBody` and `PBody`; keep no newline in
/// `blank` — passes here and fails at the line numbers of the guard's
/// self-test, which is where the property is load-bearing.
///
/// The reader of `86c817ffa` found the shape stripping did not close: a
/// `#[cfg(test)]` on a struct field (its e1), an enum variant (e2), a match
/// arm (e3) or a struct-literal field ran `production_text`'s skip on
/// through the next braced item, which in the house layout is the struct's
/// own `impl EventBody`. Each is held here, `SecondDelta`, `ThirdDelta`,
/// `FourthDelta` and `RBody`, and `SBody` holds a test-only field named
/// `r#type`, whose keyword name must not open a `type` item that runs on to
/// `const NEXT`'s `;`. A test-only method holding an impl, and a test module
/// behind a further attribute and `pub(crate)`, are still skipped.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// hand the stripped code to `qip_acceptance::production_text` instead of
/// [`without_test_items`] — fails at `SecondDelta` (left `[]`), and, with
/// each earlier case removed in turn, at `ThirdDelta`, `FourthDelta`,
/// `RBody` and `SBody`; drop `test_item_end`'s scope refusal
/// (`checked_sub(1)?` made `saturating_sub(1)`) — fails at `SBody`, the
/// field read as a `type` item through `const NEXT`'s `;`. Rerun on the same
/// day against this file: the alias, per-file, raw-identifier and `blank`
/// mutations above fire where they say; apply the skip before
/// `strip_non_code` instead of after it — now passes at `LBody` (a token
/// skip finds the `;` before the comment), and fails at the `// see {`
/// prose module, whose comment brace leaves the module unended so it is not
/// dropped; read the source without the skip — fails at the `#[cfg(test)]`
/// module here, and reads `Marker` into both catalogue tests.
#[test]
fn the_event_body_impl_scan_sees_every_impl_shape_and_no_prose() {
    let impls = [
        ("impl EventBody for ABody {}", "ABody"),
        ("impl\n    EventBody\n    for\n    BBody\n{}", "BBody"),
        (
            "impl<T: Clone> EventBody for CBody<T> where T: Send {}",
            "CBody",
        ),
        ("impl qip_events::EventBody for DBody {}", "DBody"),
        (
            "impl ::qip_events::EventBody for crate::delta::EBody {}",
            "EBody",
        ),
        ("impl<'a> EventBody for FBody<'a> {}", "FBody"),
        (
            "impl<F: Fn() -> u8, G: Into<Vec<u8>>> EventBody for GBody<F, G> {}",
            "GBody",
        ),
        (
            "macro_rules! body { ($t:ident) => { impl EventBody for $t {} }; }",
            "$t",
        ),
        (
            "use qip_events::EventBody as Body;\nimpl Body for HBody {}",
            "HBody",
        ),
        (
            "use qip_events::{AnyEvent, EventBody as Body, Topic};\nimpl<T> Body for IBody<T> {}",
            "IBody",
        ),
        (
            "use qip_events::{event_fabric::{self}, EventBody as B};\nuse self::B as C;\nimpl crate::C for JBody {}",
            "JBody",
        ),
        ("impl qip_events::r#EventBody for KBody {}", "KBody"),
        (
            "#[cfg(test)]\nuse std::fmt; // tests only\nimpl EventBody for LBody {\n    const TOPIC: &str = \"x\";\n}",
            "LBody",
        ),
        (
            "#[cfg(test)]\nmod tests {\n    fn f() {} // see {\n}\nimpl EventBody for MBody {\n}",
            "MBody",
        ),
        (
            "#[cfg(test)]\nmod tests {\n    /* stray { */\n    fn f() {}\n}\nimpl EventBody for NBody {\n}",
            "NBody",
        ),
        (
            "/*\n#[cfg(test)]\n*/\nimpl EventBody for OBody {\n}",
            "OBody",
        ),
        (
            "const S: &str = r#\"prose\n//\"#; impl EventBody for PBody {}",
            "PBody",
        ),
        (
            "pub struct SecondDelta {\n    pub sequence: u64,\n    #[cfg(test)]\n    pub probe: u8,\n}\n\nimpl EventBody for SecondDelta {\n    const TOPIC: &'static str = \"cell.delta.second\";\n}",
            "SecondDelta",
        ),
        (
            "pub struct ThirdDelta {\n    pub kind: Kind,\n}\n\npub enum Kind {\n    Live,\n    #[cfg(test)]\n    Probe,\n}\n\nimpl EventBody for ThirdDelta {\n    const TOPIC: &'static str = \"cell.delta.third\";\n}",
            "ThirdDelta",
        ),
        (
            "pub struct FourthDelta;\n\npub fn weight(x: u8) -> u8 {\n    match x {\n        #[cfg(test)]\n        0 => 1,\n        _ => 2,\n    }\n}\n\nimpl EventBody for FourthDelta {\n    const TOPIC: &'static str = \"cell.delta.fourth\";\n}",
            "FourthDelta",
        ),
        (
            "pub fn fresh() -> RBody {\n    RBody {\n        a: 1,\n        #[cfg(test)]\n        b: 0,\n    }\n}\n\nimpl EventBody for RBody {}",
            "RBody",
        ),
        (
            "pub struct SBody {\n    #[cfg(test)]\n    pub r#type: u8,\n}\n\nimpl EventBody for SBody {}\n\nconst NEXT: u8 = 1;",
            "SBody",
        ),
    ];
    for (source, name) in impls {
        assert_eq!(
            event_body_impls(source),
            vec![name.to_string()],
            "the scan does not see the EventBody implemented by {source:?}"
        );
    }
    for prose in [
        "// impl EventBody for NotABody {}",
        "/* impl EventBody for NotABody {} */",
        "let s = \"impl EventBody for NotABody\";",
        r##"let s = r#"a " impl EventBody for NotABody {}"#;"##,
        "impl Display for NotABody {}",
        "impl EventBodyExt for NotABody {}",
        "impl<T: EventBody> Wrapper<T> {}",
        "#[cfg(test)]\nmod tests {\n    impl EventBody for NotABody {}\n}",
        "use other::Body;\nimpl Body for NotABody {}",
        "use qip_events::EventBody as Body;\nimpl BodyExt for NotABody {}",
        "#[cfg(test)]\nmod tests {\n    // see {\n    impl EventBody for NotABody {}\n}",
        "impl Book {\n    #[cfg(test)]\n    fn probe(&self) {\n        impl EventBody for NotABody {}\n    }\n}",
        "#[cfg(test)]\n#[allow(clippy::panic_in_result_fn)]\npub(crate) mod tests {\n    impl EventBody for NotABody {}\n}",
    ] {
        assert!(
            event_body_impls(prose).is_empty(),
            "the scan reads an EventBody impl into {prose:?}"
        );
    }

    let across = event_body_impls_across(&[
        (
            "lib.rs".to_string(),
            "pub(crate) use qip_events::EventBody as Body;".to_string(),
        ),
        (
            "cell.rs".to_string(),
            "use crate::Body;\nimpl Body for QBody {}".to_string(),
        ),
    ]);
    assert_eq!(
        across,
        vec![("cell.rs".to_string(), "QBody".to_string())],
        "an alias bound in lib.rs and implemented in cell.rs is not read as EventBody"
    );
}

/// [`without_test_items`] is held to what it drops: a `#[cfg(test)]` item of
/// each of [`ITEM_KEYWORDS`], after further attributes and a visibility or
/// not, inline or as a method, exactly — the code after it on the line it was
/// on — and nothing at all for a `#[cfg(test)]` that gates no item.
///
/// On the real tree, checked on 2026-12-12 with these functions copied
/// verbatim into a harness: across the 47 files the walk reads, the lines it
/// blanks are exactly the non-blank lines `qip_acceptance::production_text`
/// dropped — the 24 `#[cfg(test)]` modules and the one test-only method,
/// `realised_loss.rs:288-293` — no line is blanked in part, and no
/// `#[cfg(test)]` there gates a non-item. Across all of `backend/crates` two
/// do, both in `qip-kernel/src/refusal_seam.rs`, which this suite does not
/// walk: a field at `:29` and an `if` statement at `:37`. The field is the
/// e1 shape already in the tree. `production_text` drops lines 29-53 there,
/// the struct's `}` and the whole production `impl RefusedBookDecisions`
/// after it, so every suite that reads that file through it reads the impl
/// as absent.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// drop the keyword check — fails at the arm before a block arm, both arms
/// blanked; drop it and the scope refusal too — fails at the field (e1),
/// the field and its struct's `}` blanked; drop the scope refusal alone —
/// fails at the `r#type` field, blanked through `const N`'s `;`; end `use`,
/// `static`, `type` and a non-function `const` at balanced braces too —
/// fails at `use std::{fmt, io};`, its `;` left on line 2; drop an item
/// whose end is never found to the end of the text — fails at the unended
/// module, blanked whole.
#[test]
fn the_test_item_skip_drops_exactly_a_gated_item_and_nothing_else() {
    // (source, the code left with its newlines)
    let gated = [
        (
            "#[cfg(test)]\nmod tests {\n    fn f() {}\n}\nfn kept() {}",
            "\n\n\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\n#[allow(clippy::panic_in_result_fn)]\npub(crate) mod tests {\n}\nfn kept() {}",
            "\n\n\n\nfn kept() {}",
        ),
        ("#[cfg(test)] mod tests;\nfn kept() {}", "\nfn kept() {}"),
        (
            "impl S {\n    #[cfg(test)]\n    fn realised(&self) -> u8 {\n        1\n    }\n    fn kept(&self) {}\n}",
            "impl S {\n\n\n\n\n    fn kept(&self) {}\n}",
        ),
        (
            "#[cfg(test)]\nuse std::{fmt, io};\nfn kept() {}",
            "\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nconst D: S = S { a: 1 };\nfn kept() {}",
            "\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nconst C: [u8; 2] = [1, 2];\nfn kept() {}",
            "\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nconst fn one() -> u8 {\n    1\n}\nfn kept() {}",
            "\n\n\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nstatic S: u8 = 1;\nfn kept() {}",
            "\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nstruct P(u8);\nfn kept() {}",
            "\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\npub struct Q {\n    a: u8,\n}\nfn kept() {}",
            "\n\n\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nenum E {\n    A,\n}\nfn kept() {}",
            "\n\n\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\ntype T = Vec<u8>;\nfn kept() {}",
            "\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\ntrait Tr {\n    fn f(&self);\n}\nfn kept() {}",
            "\n\n\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nimpl S {\n    fn f(&self) {}\n}\nfn kept() {}",
            "\n\n\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nextern crate std as s;\nfn kept() {}",
            "\n\nfn kept() {}",
        ),
        (
            "#[cfg(test)]\nmacro_rules! m {\n    () => {};\n}\nfn kept() {}",
            "\n\n\n\nfn kept() {}",
        ),
        ("#[cfg(test)]\nfn f() {}\nfn kept() {}", "\n\nfn kept() {}"),
    ];
    for keyword in ITEM_KEYWORDS {
        let count = |text: &str| lexed(text).iter().filter(|token| *token == keyword).count();
        assert!(
            gated
                .iter()
                .any(|(source, left)| count(source) > count(left)),
            "premise: a gated case drops an item opened by `{keyword}`"
        );
    }
    for (source, left) in gated {
        assert_eq!(
            lexed_with_lines(&without_test_items(source)),
            lexed_with_lines(left),
            "the skip does not drop exactly the item {source:?} gates, keeping its lines"
        );
    }

    for untouched in [
        "pub struct S {\n    pub sequence: u64,\n    #[cfg(test)]\n    pub probe: u8,\n}\nimpl EventBody for S {}",
        "pub enum K {\n    Live,\n    #[cfg(test)]\n    Probe,\n}\nimpl EventBody for S {}",
        "match x {\n    #[cfg(test)]\n    0 => 1,\n    _ => 2,\n}",
        "match x {\n    #[cfg(test)]\n    0 => 1,\n    _ => {\n        2\n    }\n}",
        "S {\n    a: 1,\n    #[cfg(test)]\n    b: 0,\n}",
        "fn f() {\n    #[cfg(test)]\n    probe();\n    done();\n}",
        "pub struct S {\n    #[cfg(test)]\n    pub r#type: u8,\n}\nimpl EventBody for S {}\nconst N: u8 = 1;",
        "#[cfg(test)]\nmod tests {\n    fn f() {}\n",
        "#[cfg(not(test))]\nmod live {}",
    ] {
        let code = strip_non_code(untouched);
        assert_eq!(
            without_test_items(&code),
            code,
            "the skip drops code from {untouched:?}, where #[cfg(test)] gates no whole item"
        );
    }
}

/// ADR 0128 decision 5 (R12-FABRIC-10077): the spine's frames are catalogued
/// beside the fabric's streams, so "every internal asynchronous contract"
/// has one place a person reads. Every `*Frame` declared or re-exported in
/// any file under `qip-mesh/src`, and every `EventBody` the scan in
/// [`event_body_impls_in_spine_sources`] finds there and in `qip-edge`'s
/// `mesh.rs` — which is where the cell delta the spine carries up comes from,
/// rather than from a name written into this test — has an entry
/// in both committed catalogues; each entry's topic is the one the frame
/// type actually travels under; and no entry names a frame the spine does
/// not define, so the catalogue cannot describe a contract that is not there.
///
/// Each entry's signing class is pinned per frame, not only split by
/// direction: a reader on 2026-12-11 found that swapping `HaltFrame` from
/// `command_mac` to `payload_signature` in both catalogues passed, because
/// the earlier assertion asked only whether a downward frame was signed at
/// all. The classes are the ones each type is signed under:
/// `CapitalEnvelope::signature`, `PolicyPayload::signed_by`, the halt
/// command's MAC, and `HedgeNarrowing::signed_by` under the `envelope` key
/// (ADR 0110, ADR 0126 decision 4); the delta rests on the session.
///
/// Mutations, each run against this test on 2026-12-12 and restored:
/// delete the `HaltFrame` entry from `streams.local.json` — fails at
/// "catalogued"; change its topic to `policy.distributed` — fails at
/// "travels under"; set `HaltFrame`'s signing to `payload_signature` in both
/// catalogues — fails at "is signed"; set `CapitalGrantFrame`'s durability
/// to `superseding` — fails at "durability"; set its direction to `up` —
/// fails at "direction"; set `HedgeFrame`'s signing to `payload_signature`
/// in `streams.managed.json` alone — fails at "is signed" for that file;
/// add `pub(crate) struct FooFrame(u8);` to
/// `qip_mesh::spine` — fails at the premise.
///
/// Mutations for the round-51 gaps, each run on 2026-12-12 and restored byte
/// for byte (`cmp`): keep only `spine.rs` in the walk — fails at the walk
/// premise; with the walk intact, append `pub(crate) struct ScratchFrame(u8);`
/// to `qip-mesh/src/delta.rs` — fails at the premise naming `ScratchFrame`, a
/// frame the spine-only scan never read; set `PolicyFrame`'s topic to
/// `risk.approved` in `streams.managed.json` alone — fails at "travels under"
/// for that file and not the other; empty `EVENT_BODY_EXCEPTIONS` — fails at
/// "catalogued" for `WireDelta`; drop `qip-edge`'s `mesh.rs` from the
/// `EventBody` scan — fails at the delta premise. That last one first
/// **survived**: the premise asked whether the mapped set held
/// `CellStateDelta`, and `WireDelta`'s exception row supplies that name, so
/// the scan could stop reading `qip-edge` and the test still passed. The
/// premise now names the file.
///
/// Since the reader of `2d9fee2e1`, the frames are read from every
/// declaration root — `qip-mesh/src` and the source of each crate
/// [`RE_EXPORTED_CRATES`] lists, because `pub use qip_peer as peer;` puts all
/// of `qip_peer` on `qip_mesh`'s surface — and the `EventBody` scan reads all
/// of `qip-edge/src`, not only `mesh.rs`. Mutation, run on 2026-12-12 and
/// restored byte for byte (`cmp`): drop the `RE_EXPORTED_CRATES` chain from
/// `declaration_roots` — fails at the walk premise here naming
/// `qip-peer/src`.
/// Rerun on 2026-12-12 against R12-FABRIC-10077's third-pass file: that
/// mutation still fails here and at the walk premises of the `EventBody`
/// test and the guard test; drop `EDGE_SOURCES` from `event_body_roots` —
/// still fails at the delta premise here.
#[test]
fn every_qip_mesh_spine_frame_type_is_catalogued_beside_the_fabric_streams() {
    let root = repository_root();
    let sources = rust_sources_under(&root.join(MESH_SOURCES));
    assert!(
        sources.contains(&root.join(SPINE_SOURCE)) && sources.len() > 1,
        "premise: the walk over {MESH_SOURCES} reads spine.rs and the crate's other files, \
         and read {sources:?}"
    );
    let roots = declaration_roots();
    for (krate, source) in RE_EXPORTED_CRATES {
        assert!(
            roots.contains(&root.join(source)),
            "premise: the frame walk reads {source}, the source of {krate}, which qip-mesh \
             re-exports, and walks {roots:?}"
        );
    }
    let mut defined: BTreeSet<String> = roots
        .iter()
        .flat_map(|directory| declared_frame_types_under(directory))
        .collect();
    assert_eq!(
        defined,
        BTreeSet::from([
            "CapitalGrantFrame".to_string(),
            "HaltFrame".to_string(),
            "HedgeFrame".to_string(),
            "PolicyFrame".to_string(),
        ]),
        "premise: the spine's frame types are the three ADR 0128 names and ADR 0126's \
         hedge narrowing"
    );
    // The upward delta is not a frame type: the cell's `CellStateDelta`
    // travels as an `AnyEvent` under `CELL_DELTA_TOPIC`. It is read from the
    // `EventBody` scan, not written in here, so a second upward body joins the
    // set the catalogue must equal instead of passing beside a hard-coded one.
    // The premise names the file: `WireDelta`'s exception row also maps to
    // `CellStateDelta`, so asking only whether the mapped set holds the name
    // passed with `qip-edge` dropped from the scan altogether.
    let impls = event_body_impls_in_spine_sources();
    assert!(
        impls
            .iter()
            .any(|(file, name)| file == EDGE_MESH_SOURCE && name == "CellStateDelta"),
        "premise: the EventBody scan finds the cell's delta in {EDGE_MESH_SOURCE}, and found \
         {impls:?}"
    );
    defined.extend(
        impls
            .iter()
            .map(|(file, name)| catalogue_name(file, name).to_string()),
    );

    let expected_topics = BTreeMap::from([
        ("CapitalGrantFrame", <CapitalGrantFrame as EventBody>::TOPIC),
        ("PolicyFrame", <PolicyFrame as EventBody>::TOPIC),
        ("HaltFrame", <HaltFrame as EventBody>::TOPIC),
        ("HedgeFrame", <HedgeFrame as EventBody>::TOPIC),
        ("CellStateDelta", CELL_DELTA_TOPIC),
    ]);
    let expected_signing = BTreeMap::from([
        ("CapitalGrantFrame", FrameSigning::EnvelopeSignature),
        ("PolicyFrame", FrameSigning::PayloadSignature),
        ("HaltFrame", FrameSigning::CommandMac),
        ("HedgeFrame", FrameSigning::EnvelopeSignature),
        ("CellStateDelta", FrameSigning::Session),
    ]);

    for path in [CATALOGUE, MANAGED_CATALOGUE] {
        let catalogue = match Catalogue::parse(read(path).as_bytes()) {
            Ok(catalogue) => catalogue,
            Err(error) => panic!("{path} is refused by Catalogue::parse: {error}"),
        };
        let catalogued: BTreeSet<String> = catalogue
            .spine_frames()
            .iter()
            .map(|frame| frame.name.clone())
            .collect();
        for name in &defined {
            assert!(
                catalogued.contains(name),
                "{path}: spine frame {name} is not catalogued beside the fabric streams"
            );
        }
        // Both directions, and once each: a name catalogued that the spine
        // does not define, or one catalogued twice, is a contract that is not
        // there or one stated two ways.
        assert_eq!(
            catalogued, defined,
            "{path}: the catalogued spine frames are not exactly the spine's"
        );
        assert_eq!(
            catalogue.spine_frames().len(),
            defined.len(),
            "{path}: a spine frame is catalogued more than once"
        );
        for frame in catalogue.spine_frames() {
            let expected = expected_topics.get(frame.name.as_str()).unwrap_or_else(|| {
                panic!(
                    "{path}: catalogues '{}', which the spine does not define",
                    frame.name
                )
            });
            assert_eq!(
                frame.topic, *expected,
                "{path}: {} travels under {:?}, not the catalogued topic",
                frame.name, expected
            );
            let (direction, durability) = match frame.name.as_str() {
                "CapitalGrantFrame" => (FrameDirection::Down, FrameDurability::DurableOrdered),
                "CellStateDelta" => (FrameDirection::Up, FrameDurability::Superseding),
                _ => (FrameDirection::Down, FrameDurability::Superseding),
            };
            assert_eq!(
                frame.direction, direction,
                "{path}: {} declares the wrong direction",
                frame.name
            );
            assert_eq!(
                frame.durability, durability,
                "{path}: {} declares the wrong durability",
                frame.name
            );
            let signing = expected_signing
                .get(frame.name.as_str())
                .unwrap_or_else(|| {
                    panic!("{path}: no signing class is pinned for '{}'", frame.name)
                });
            assert_eq!(
                frame.signing, *signing,
                "{path}: {} is signed under the wrong class",
                frame.name
            );
            // Every downward frame is signed by its own payload; only the
            // upward delta rests on the session alone (ADR 0128 decision 1).
            assert_eq!(
                frame.signing == FrameSigning::Session,
                frame.direction == FrameDirection::Up,
                "{path}: {} — a downward frame carries its own signature",
                frame.name
            );
        }
    }
}

/// R12-FABRIC-10077, round 51: the frame scan keys on the identifier suffix
/// `Frame`, so a fifth carrier on the spine named without it was a contract
/// nobody catalogued, and `WireDelta`, the centre's second decoder on the
/// cell-delta topic, was never asked about at all. This keys on the trait
/// instead: every `impl EventBody for T` in `qip-mesh/src/**/*.rs` and in
/// `qip-edge/src/mesh.rs`, whatever `T` is called and however the header is
/// laid out, must be a spine frame both catalogues name, or a row of
/// [`EVENT_BODY_EXCEPTIONS`] — in the file that row names — standing for one
/// they do. A row the scan no longer finds is refused too: a stale exception
/// admits the next type of that name without anyone having looked at it.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// empty `EVENT_BODY_EXCEPTIONS` — fails at "neither a catalogued spine frame
/// nor a named exception" for `WireDelta` in `delta.rs`; add a second row for
/// a `GhostDelta` nothing implements — fails at "names no `impl EventBody`";
/// read the sources without `production_text` — fails at `Marker`,
/// `qip-edge`'s test fixture; drop `qip-edge`'s `mesh.rs` from the scan —
/// fails at the delta premise; keep only `spine.rs` in the walk — fails at the
/// `WireDelta` row, which the shrunken scan no longer finds.
///
/// The name is kept from when the scan read `qip-edge`'s `mesh.rs` alone. The
/// reader of `2d9fee2e1` refuted that: an upward body in `cell.rs`, or in a
/// child module file under `src/mesh/`, was never read. The scan now walks
/// every `.rs` file under `qip-edge/src`, recursively, as it walks
/// `qip-mesh/src` and the crates [`RE_EXPORTED_CRATES`] lists, and a
/// production impl found anywhere there is held to the same rule. The
/// `Marker` fixture in `mesh.rs`'s tests is still skipped, and the premise
/// still asks for `CellStateDelta` in `mesh.rs` by file.
///
/// Mutations for those gaps, each run on 2026-12-12 and restored byte for
/// byte (`cmp`): keep only `mesh.rs` of `qip-edge/src` in `walked_sources` —
/// fails at the walk premise naming the one file read; with the walk intact,
/// write `impl qip_events::EventBody for ScratchBody {}` into a scratch file
/// `qip-edge/src/scratch_body.rs` — fails at "neither a catalogued spine
/// frame nor a named exception" naming `ScratchBody` in that file, which the
/// `mesh.rs`-only scan never opened (the scratch file was then removed);
/// write `use qip_events::EventBody as Body; pub struct AliasBody; impl Body
/// for AliasBody {}` into a scratch file `qip-edge/src/scratch_alias.rs` —
/// fails naming `AliasBody`, which the scan read as nothing before aliases
/// were resolved (removed too); drop `EDGE_SOURCES` from `event_body_roots` —
/// fails at the walk premise here, at the premise of
/// `no_walked_source_holds_a_path_module_include_or_macro_the_scans_cannot_read`,
/// and at the delta premise of
/// [`every_qip_mesh_spine_frame_type_is_catalogued_beside_the_fabric_streams`],
/// which is where "drop `qip-edge`'s `mesh.rs` from the scan" above now
/// lands. "Keep only `spine.rs` in the walk" above now fails at the walk
/// premise here before it reaches the `WireDelta` row.
///
/// Since the reader of `86c817ffa`, `#[cfg(test)]` items are skipped by
/// [`without_test_items`], which drops an item and nothing else, so a
/// test-only field no longer hides the `impl EventBody` written after its
/// struct. Mutations, each run on 2026-12-12 against a scratch file
/// `qip-edge/src/scratch_field.rs` that no `mod` declares, holding `pub
/// struct ScratchFieldDelta { pub sequence: u64, #[cfg(test)] pub probe: u8,
/// }` and then `impl EventBody for ScratchFieldDelta`: with the skip — fails
/// here at "neither a catalogued spine frame nor a named exception" naming
/// `ScratchFieldDelta` in that file, and at "not catalogued" in
/// [`every_qip_mesh_spine_frame_type_is_catalogued_beside_the_fabric_streams`];
/// with `qip_acceptance::production_text` in its place and the five
/// self-test cases that then fail first (`SecondDelta` to `SBody`) removed —
/// both pass, the impl unread. The scratch file was removed and `git status`
/// was clean after each run, as after every pass-2 rerun on that day: keep
/// only `mesh.rs` of `qip-edge/src`, or drop `EDGE_SOURCES`, still fail at
/// the walk premises above.
#[test]
fn every_event_body_impl_in_qip_mesh_and_edge_mesh_is_a_catalogued_spine_frame_or_named_exception()
{
    let walked = walked_sources(&event_body_roots());
    let edge_prefix = format!("{EDGE_SOURCES}/");
    let edge_files: Vec<&str> = walked
        .iter()
        .map(|(file, _)| file.as_str())
        .filter(|file| file.starts_with(&edge_prefix))
        .collect();
    assert!(
        edge_files.contains(&EDGE_MESH_SOURCE) && edge_files.len() > 1,
        "premise: the EventBody scan walks every file under {EDGE_SOURCES}, not only mesh.rs, \
         and read {edge_files:?}"
    );
    for (krate, source) in RE_EXPORTED_CRATES {
        let prefix = format!("{source}/");
        assert!(
            walked.iter().any(|(file, _)| file.starts_with(&prefix)),
            "premise: the EventBody scan walks {source}, the source of {krate}, which qip-mesh \
             re-exports"
        );
    }
    let impls = event_body_impls_across(&walked);
    let in_spine: BTreeSet<&str> = impls
        .iter()
        .filter(|(file, _)| file == SPINE_SOURCE)
        .map(|(_, name)| name.as_str())
        .collect();
    let spine_frames = [
        "CapitalGrantFrame",
        "HaltFrame",
        "HedgeFrame",
        "PolicyFrame",
    ];
    assert!(
        spine_frames.iter().all(|name| in_spine.contains(name)),
        "premise: the scan finds the four spine frames' EventBody impls in {SPINE_SOURCE}, and \
         found {in_spine:?}"
    );
    assert!(
        impls
            .iter()
            .any(|(file, name)| file == EDGE_MESH_SOURCE && name == "CellStateDelta"),
        "premise: the scan reads {EDGE_MESH_SOURCE} and finds the cell delta's EventBody there, \
         and found {impls:?}"
    );

    for path in [CATALOGUE, MANAGED_CATALOGUE] {
        let catalogue = match Catalogue::parse(read(path).as_bytes()) {
            Ok(catalogue) => catalogue,
            Err(error) => panic!("{path} is refused by Catalogue::parse: {error}"),
        };
        let catalogued: BTreeSet<&str> = catalogue
            .spine_frames()
            .iter()
            .map(|frame| frame.name.as_str())
            .collect();
        for (file, name) in &impls {
            let exception = EVENT_BODY_EXCEPTIONS
                .iter()
                .find(|(alias, home, _)| alias == name && home == file);
            match exception {
                None => assert!(
                    catalogued.contains(name.as_str()),
                    "{path}: `impl EventBody for {name}` in {file} is neither a catalogued spine \
                     frame nor a named exception; catalogue it beside the fabric streams, or add \
                     it to EVENT_BODY_EXCEPTIONS naming the frame it stands for"
                ),
                Some((_, _, frame)) => {
                    assert!(
                        !catalogued.contains(name.as_str()),
                        "{path}: {name} is catalogued and is also an exception standing for \
                         {frame} — one contract stated two ways"
                    );
                    assert!(
                        catalogued.contains(frame),
                        "{path}: {name} in {file} stands for {frame}, which is not catalogued"
                    );
                }
            }
        }
    }
    for (alias, home, frame) in EVENT_BODY_EXCEPTIONS {
        assert!(
            impls
                .iter()
                .any(|(file, name)| name == alias && file == home),
            "the exception {alias} ({home}) for {frame} names no `impl EventBody` the scan finds; \
             a stale exception admits the next type of that name unchecked"
        );
    }
}

/// [`unreadable_constructs`] is held to the shapes the reader of `2d9fee2e1`
/// named, at the line each sits on, and admits the code around them that
/// hides nothing: a derive of other traits, a `let path =`, `include_str!`,
/// and each construct written in a comment or a string.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// drop the `#` arm — fails at the `#[path]` form; drop `include` from the
/// macro arm — fails at `include!`; drop `macro_rules` from it — fails at
/// `macro_rules!`; drop the `derive` arm — fails at `derive(EventBody)`; keep
/// no newline in `blank` — fails at the `#[path]` after a two-line comment
/// and a two-line string, reported on line 3 instead of 5.
///
/// Each rerun on 2026-12-12 against R12-FABRIC-10077's third-pass file
/// still fires where it says; with the `#` arm dropped and a scratch
/// `qip-mesh/src/scratch_path.rs` naming `scratch_frames.in` (holding
/// `PathFrame`), or with `macro_rules` dropped and a scratch macro emitting
/// `MacroFrame`, the real-tree guard and catalogue tests pass, so each arm
/// is what stands between such a file and an unread frame.
#[test]
fn the_unreadable_construct_guard_names_every_shape_that_hides_code_from_the_walk() {
    let names = BTreeSet::from(["EventBody".to_string(), "Body".to_string()]);
    let refused = [
        (
            "#[path = \"frames.in\"]\npub mod frames;",
            1,
            "#[path] module",
        ),
        (
            "#[cfg_attr(feature = \"gen\", path = \"gen.rs\")]\nmod generated;",
            1,
            "#[path] module",
        ),
        ("include!(\"../frames.rs\");", 1, "include!"),
        (
            "include!(concat!(env!(\"OUT_DIR\"), \"/frames.rs\"));",
            1,
            "include!",
        ),
        ("fn f() {}\nstd::include! { \"x.rs\" }", 2, "include!"),
        (
            "macro_rules! frame {\n    ($n:ident) => { pub struct $n(u8); };\n}\nframe!(XFrame);",
            1,
            "macro_rules!",
        ),
        (
            "#[derive(Debug, qip_events::EventBody)]\npub struct Sneaky;",
            1,
            "derive(EventBody)",
        ),
        (
            "#[cfg_attr(test, derive(Body))]\npub struct Sneaky;",
            1,
            "derive(EventBody)",
        ),
        (
            "/* one\ntwo */\nconst S: &str = \"three\nfour\";\n#[path = \"p.rs\"] mod p;",
            5,
            "#[path] module",
        ),
    ];
    for (source, line, what) in refused {
        assert_eq!(
            unreadable_constructs(source, &names),
            vec![(line, what.to_string())],
            "the guard does not name {what} at line {line} of {source:?}"
        );
    }
    for admitted in [
        "// #[path = \"x.rs\"] mod x;",
        "/* include!(\"x.rs\"); */",
        "let s = \"macro_rules! m {}\";",
        "#[derive(Clone, Debug, Serialize)]\npub struct Fine;",
        "let path = root.join(\"x\");",
        "#[doc = \"path = x\"]\nfn f() {}",
        "const S: &str = include_str!(\"x.txt\");",
        "#[serde(rename = \"path\")]\nstruct Field;",
    ] {
        assert!(
            unreadable_constructs(admitted, &names).is_empty(),
            "the guard refuses {admitted:?}, which hides nothing from the walk"
        );
    }
}

/// R12-FABRIC-10077, the reader of `2d9fee2e1`: both scans read `*.rs`
/// files by where they sit, so code that reaches the compiler by another road
/// is code neither reads. `#[path = "frames.in"] pub mod frames;` compiles a
/// file beside `lib.rs` that the walk never lists; `include!` pastes one in
/// from `../` or `OUT_DIR`; a `macro_rules!` expansion and a
/// `derive(EventBody)` write an impl or a declaration that no text holds. Each
/// is refused in every walked source — `qip-mesh/src`, the crates it
/// re-exports and `qip-edge/src` — naming the file and line, so the change
/// that adds one has to make the scans able to read it first.
///
/// None is in the tree today. The premise is that the guard read all three
/// crates and the derives in them, so an empty list is a guard that looked
/// and admitted what it saw rather than one that read nothing.
///
/// Mutations, each run on 2026-12-12 against a scratch file the walk lists
/// but no `mod` declares (so nothing compiles it), each scratch then removed:
/// `qip-mesh/src/scratch_path.rs` holding `#[path = "scratch_frames.in"] pub
/// mod scratch_frames;` — fails naming
/// `backend/crates/services/qip-mesh/src/scratch_path.rs:1: #[path] module`,
/// and with the `#` arm dropped as well passes, the module unread;
/// `qip-mesh/src/scratch_macro.rs` holding a `macro_rules! frame` that emits
/// `pub struct $n(u8);` and `frame!(MacroFrame);` — fails naming
/// `scratch_macro.rs:1: macro_rules!`, and with `macro_rules` dropped from
/// the guard passes, `MacroFrame` uncatalogued; `qip-edge/src/scratch_include.rs`
/// holding `include!("scratch_body.in");` — fails naming
/// `scratch_include.rs:1: include!`; `qip-edge/src/scratch_derive.rs` holding
/// `#[derive(Debug, EventBody)] pub struct ScratchDelta;` — fails naming
/// `scratch_derive.rs:1: derive(EventBody)`.
#[test]
fn no_walked_source_holds_a_path_module_include_or_macro_the_scans_cannot_read() {
    let walked = walked_sources(&event_body_roots());
    let files: Vec<&str> = walked.iter().map(|(file, _)| file.as_str()).collect();
    assert!(
        files.contains(&SPINE_SOURCE)
            && files.contains(&EDGE_MESH_SOURCE)
            && RE_EXPORTED_CRATES.iter().all(|(_, source)| {
                let prefix = format!("{source}/");
                files.iter().any(|file| file.starts_with(&prefix))
            }),
        "premise: the guard reads qip-mesh, the crates it re-exports and qip-edge, and read \
         {files:?}"
    );
    let derives = walked
        .iter()
        .filter(|(_, text)| {
            lexed(&strip_non_code(text))
                .windows(2)
                .any(|pair| pair[0] == "derive" && pair[1] == "(")
        })
        .count();
    assert!(
        derives > 0,
        "premise: the walked sources hold derives the guard reads and admits, and none was found"
    );
    let names = event_body_names(walked.iter().map(|(_, text)| text.as_str()));
    let refused: Vec<String> = walked
        .iter()
        .flat_map(|(file, text)| {
            unreadable_constructs(text, &names)
                .into_iter()
                .map(move |(line, what)| format!("{file}:{line}: {what}"))
        })
        .collect();
    assert!(
        refused.is_empty(),
        "neither the frame catalogue scan nor the EventBody scan can read what these put into \
         the crates; write it as plain source under src, or teach both scans to read it \
         first:\n{}",
        refused.join("\n")
    );
}

/// [`glob_re_exports`] and [`crate_re_exports`] are held to the shapes a
/// `pub use` re-export takes, and to the ones that re-export nothing a scan
/// misses: a private `use super::*;`, a path into the crate's own module, a
/// type from another crate, and the standard library. "A type from another
/// crate" was wrong, and the reader of `86c817ffa` showed it (its e9): the
/// type's `impl EventBody` lives in that crate's source. It is now
/// [`crate_item_re_exports`]'s, held below, and its case above still asserts
/// only that [`crate_re_exports`] does not read it as a module.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// make `glob_re_exports` keep no leaf — fails at `pub use x::*;`; drop
/// `modules.contains(first)` from `crate_re_exports` — fails at `pub use
/// spine::grant_key;`, read as a crate called `spine`, and in the real tree
/// names `delta` at `qip-mesh/src/lib.rs:66` and `spine` at `:75`; drop the
/// lower-case
/// rule, keeping only the crate alone — fails at `pub use other::frames;`.
///
/// The reader of `86c817ffa` added two shapes, held here: `pub extern crate
/// qip_contracts as contracts;` (its e7) re-exports a crate whole, and `pub
/// use qip_contracts::LooseDelta;` (its e9) re-exports one item whose impl is
/// in an unwalked crate.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// drop the `extern crate` arm of `crate_re_exports` — fails at `pub extern
/// crate qip_contracts as contracts;` (left `[]`); make
/// `crate_item_re_exports` keep no leaf — fails at `pub use
/// qip_contracts::LooseDelta;` (left `[]`). Rerun on the same day against
/// this file, with the first-segment rule now shared as `other_crate`: drop
/// `modules.contains(first)` from it — still fails at `pub use
/// spine::grant_key;`, and in the real tree now names `delta` at
/// `qip-mesh/src/lib.rs:66`, `spine` at `:75` and, through the item arm,
/// `adapters` at `:58` once per item; drop the lower-case rule — still fails
/// at `pub use other::frames;`; keep no glob leaf — still fails at `pub use
/// x::*;`.
#[test]
fn the_re_export_guard_names_a_glob_and_another_crate_and_nothing_else() {
    for (source, expected) in [
        ("pub use x::*;", vec![(1, "x::*".to_string())]),
        (
            "pub(crate) use x::{\n    a,\n    *,\n};",
            vec![(1, "x::*".to_string())],
        ),
        ("use super::*;", vec![]),
        ("pub use x::{a, b::C};", vec![]),
    ] {
        assert_eq!(
            glob_re_exports(source),
            expected,
            "the glob guard misreads {source:?}"
        );
    }
    let modules = BTreeSet::from(["spine".to_string()]);
    for (source, expected) in [
        ("pub use qip_peer as peer;", Some("qip_peer")),
        ("pub use ::other::{self as o};", Some("other")),
        ("pub use other::frames;", Some("other")),
        ("pub(crate) use other::wire::{Frame, codec};", Some("other")),
        ("\n\npub use qip_peer::{\n    self,\n};", Some("qip_peer")),
        ("pub use spine::grant_key;", None),
        ("pub use crate::delta::decode;", None),
        ("pub use qip_events::Thing;", None),
        ("pub use std::fmt;", None),
        ("use qip_peer as peer;", None),
        (
            "pub extern crate qip_contracts as contracts;",
            Some("qip_contracts"),
        ),
        (
            "pub(crate) extern crate qip_contracts;",
            Some("qip_contracts"),
        ),
        (
            "\n\npub extern\ncrate qip_contracts;",
            Some("qip_contracts"),
        ),
        ("extern crate qip_contracts as contracts;", None),
        ("pub extern crate self as mesh;", None),
        ("pub extern crate std;", None),
    ] {
        let line = source.chars().take_while(|&c| c == '\n').count() + 1;
        let expected: Vec<(usize, String)> = expected
            .map(|krate| (line, krate.to_string()))
            .into_iter()
            .collect();
        assert_eq!(
            crate_re_exports(source, &modules),
            expected,
            "the crate re-export guard misreads {source:?}"
        );
    }
    for (source, expected) in [
        ("pub use qip_contracts::LooseDelta;", Some("qip_contracts")),
        ("pub use qip_events::Thing;", Some("qip_events")),
        ("pub(crate) use ::other::Thing as Alias;", Some("other")),
        (
            "\n\npub use qip_peer::rebalance::{\n    RebalanceTask,\n    rebalancing_tasks,\n};",
            Some("qip_peer"),
        ),
        ("pub use spine::{CapitalGrantFrame, grant_key};", None),
        ("pub use crate::delta::WireDelta;", None),
        ("pub use std::time::Duration;", None),
        ("use qip_contracts::LooseDelta;", None),
        ("pub use qip_peer as peer;", None),
        ("pub use other::frames;", None),
        ("pub use qip_contracts::*;", None),
    ] {
        let line = source.chars().take_while(|&c| c == '\n').count() + 1;
        let expected: Vec<(usize, String)> = expected
            .map(|krate| (line, krate.to_string()))
            .into_iter()
            .collect();
        assert_eq!(
            crate_item_re_exports(source, &modules),
            expected,
            "the item re-export guard misreads {source:?}"
        );
    }
}

/// R12-FABRIC-10077, the reader of `2d9fee2e1`: what `qip-mesh` re-exports is
/// on its surface as much as what it declares, and the frame scan reads
/// declarations by file. Two re-exports put frames there that no file under
/// `qip-mesh/src` declares. A glob, `pub use x::*;`, re-exports whatever `x`
/// holds by no name either scan reads, and is refused. A crate or a module of
/// one, `pub use qip_peer as peer;` — in `lib.rs` today — makes every
/// `qip_peer::XFrame` a `qip_mesh::peer::XFrame`, so each such crate must be
/// a row of [`RE_EXPORTED_CRATES`], whose source both scans walk as their
/// own; an unlisted one is refused, and so is a row naming a crate nothing
/// re-exports. The same holds in the source of every listed crate, because
/// what it re-exports is on `qip_mesh::peer`'s surface in turn.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// empty `RE_EXPORTED_CRATES` — fails naming `qip_peer` at
/// `qip-mesh/src/lib.rs:51` and `qip-mesh/src/rebalance.rs:12`; with the list
/// intact, a scratch file `qip-mesh/src/scratch_reexport.rs` holding `pub use
/// qip_events as events;` — fails naming `scratch_reexport.rs:1: qip_events`;
/// a scratch file `qip-mesh/src/scratch_glob.rs` holding `pub use
/// qip_events::*;` — fails naming `scratch_glob.rs:1: pub use
/// qip_events::*` (each scratch file then removed); add a second row,
/// `qip_ghost`, over the same `qip-peer/src` — fails at the stale row naming
/// `qip_ghost`.
///
/// The reader of `86c817ffa` found two more roads onto the surface, and
/// both are now refused in `qip-mesh` and every listed crate's source, by
/// file and line, unless the crate is listed: one item of another crate,
/// `pub use qip_contracts::LooseDelta;`, whose `impl EventBody` is in that
/// crate's source (its e9), and `pub extern crate qip_contracts as
/// contracts;` (its e7). The item arm's premise is the real `RebalanceTask`
/// in `rebalance.rs`'s `pub use qip_peer::rebalance::{…};`, and a row is
/// stale only if no module, crate or item of it is re-exported. Today's tree
/// passes.
///
/// Mutations, each run on 2026-12-12 and restored byte for byte (`cmp`):
/// make `crate_item_re_exports` keep no leaf — fails at the item premise
/// (found `[]`); with the guards intact, scratch files
/// `qip-mesh/src/scratch_item.rs` holding `pub use
/// qip_contracts::LooseDelta;` and `qip-mesh/src/scratch_extern.rs` holding
/// `pub extern crate qip_contracts as contracts;` — fail naming
/// `scratch_extern.rs:1: qip_contracts` and `scratch_item.rs:1:
/// qip_contracts` (each removed, `git status` clean). Two parts are held
/// only by those scratch runs, not by a self-test, and each was run against
/// its scratch file: drop `crates.extend(items)` — passes with
/// `scratch_item.rs` present, the e9 shape admitted; drop the `extern crate`
/// arm — with `scratch_extern.rs` present only the self-test above fails,
/// and this test admits the e7 shape. Rerun on the same day:
/// empty `RE_EXPORTED_CRATES` — now names `qip_peer` at `lib.rs:51` and
/// twice at `rebalance.rs:12`, once per arm; the `qip_ghost` row still fails
/// as stale.
#[test]
fn qip_mesh_re_exports_no_glob_and_no_crate_whose_source_the_scans_do_not_walk() {
    let mut globs = Vec::new();
    let mut crates: Vec<(String, usize, String)> = Vec::new();
    let mut items: Vec<(String, usize, String)> = Vec::new();
    for directory in declaration_roots() {
        let walked = walked_sources(&[directory]);
        let modules = local_modules(walked.iter().map(|(_, text)| text.as_str()));
        for (file, text) in &walked {
            globs.extend(
                glob_re_exports(text)
                    .into_iter()
                    .map(|(line, path)| format!("{file}:{line}: pub use {path}")),
            );
            crates.extend(
                crate_re_exports(text, &modules)
                    .into_iter()
                    .map(|(line, krate)| (file.clone(), line, krate)),
            );
            items.extend(
                crate_item_re_exports(text, &modules)
                    .into_iter()
                    .map(|(line, krate)| (file.clone(), line, krate)),
            );
        }
    }
    let lib = format!("{MESH_SOURCES}/lib.rs");
    assert!(
        crates
            .iter()
            .any(|(file, _, krate)| *file == lib && krate == "qip_peer"),
        "premise: the guard reads `pub use qip_peer as peer;` in {lib} as a crate re-export, and \
         found {crates:?}"
    );
    let rebalance = format!("{MESH_SOURCES}/rebalance.rs");
    assert!(
        items
            .iter()
            .any(|(file, _, krate)| *file == rebalance && krate == "qip_peer"),
        "premise: the guard reads `RebalanceTask` in {rebalance}'s `pub use qip_peer::rebalance::\
         {{…}};` as an item re-export of qip_peer, and found {items:?}"
    );
    crates.extend(items);
    assert!(
        globs.is_empty(),
        "a glob re-export puts on qip-mesh's surface whatever the other module holds, by no name \
         the frame scan reads; re-export each item by name:\n{}",
        globs.join("\n")
    );
    let unlisted: Vec<String> = crates
        .iter()
        .filter(|(_, _, krate)| !RE_EXPORTED_CRATES.iter().any(|(listed, _)| listed == krate))
        .map(|(file, line, krate)| format!("{file}:{line}: {krate}"))
        .collect();
    assert!(
        unlisted.is_empty(),
        "these re-export another crate, a module of one or an item of one onto qip-mesh's \
         surface, and neither scan walks that crate's source, where the item's EventBody impl \
         or a frame lives; add it to RE_EXPORTED_CRATES:\n{}",
        unlisted.join("\n")
    );
    for (krate, source) in RE_EXPORTED_CRATES {
        assert!(
            crates.iter().any(|(_, _, found)| found == krate),
            "RE_EXPORTED_CRATES lists {krate} ({source}), which nothing walked re-exports; a \
             stale row walks a crate for no reason"
        );
    }
}

#[test]
fn every_schema_id_a_stream_admits_is_in_the_lock() {
    let lock: Vec<serde_json::Value> =
        serde_json::from_str(&read(SCHEMA_LOCK)).expect("the schema lock is a JSON array");
    let mut locked: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in &lock {
        let topic = row["topic"].as_str().expect("a lock row names its topic");
        let id = row["schema_id"].as_str().expect("a lock row carries an id");
        locked
            .entry(topic.to_string())
            .or_default()
            .push(id.to_string());
    }
    assert!(!locked.is_empty(), "the schema lock is empty");

    // What each stream admits, from the slice plan. Written here rather than
    // read from the catalogue, so a topic moved between streams is caught
    // even though both streams' ids would still be locked.
    let expected: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::from([
        (
            "control.local",
            BTreeSet::from([
                "risk.approved",
                "policy.distributed",
                "system.kill_switch_engaged",
            ]),
        ),
        (
            "reflex-outcomes.local",
            BTreeSet::from([
                "reflex.outcome_recorded",
                "reflex.chain_span",
                "reflex.fabric_gap",
                // ADR 0123: non-fill ledger operations, booked by qip-ledgerd.
                "ledger.operation_recorded",
            ]),
        ),
        (
            "reflex-journal.local",
            BTreeSet::from([
                "reflex.journal_recorded",
                "reflex.pass_marked",
                // ADR 0132 decision 4: one feature digest per pass, ticks
                // counted and digested, never shipped (R12-FABRIC-10102).
                "reflex.feature_digested",
                "reflex.market_event_applied",
                "reflex.fabric_gap",
            ]),
        ),
        ("telemetry.local", BTreeSet::new()),
    ]);

    let catalogue = catalogue();
    let mut admitted_anywhere = BTreeSet::new();
    let mut checked = 0usize;
    for (name, stream) in catalogue.streams() {
        let admitted: BTreeSet<&str> = stream.topics.iter().map(|topic| topic.name()).collect();
        assert_eq!(
            admitted.len(),
            stream.topics.len(),
            "stream '{name}' admits a topic twice"
        );
        assert_eq!(
            Some(&admitted),
            expected.get(name.as_str()),
            "stream '{name}' admits a different set of topics than the slice plans"
        );
        for topic in admitted {
            let ids = locked.get(topic).map(Vec::as_slice).unwrap_or_default();
            assert_eq!(
                ids.len(),
                1,
                "stream '{name}' admits '{topic}', which has {} rows in {SCHEMA_LOCK} — a body \
                 whose shape is unlocked can retype underneath the stream unnoticed",
                ids.len()
            );
            let id = &ids[0];
            assert!(
                id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit()),
                "'{topic}' is locked under '{id}', which is not a SHA-256 hex digest"
            );
            admitted_anywhere.insert(topic.to_string());
            checked += 1;
        }
    }
    assert!(
        checked > 0,
        "no stream admitted any topic; nothing was checked"
    );

    // And the other direction: a locked body no slice stream admits is a lock
    // row guarding nothing the slice carries.
    let mut locked_topics: BTreeSet<String> = locked.keys().cloned().collect();
    // The archive probe's body is locked and carried by a stream that is not in
    // the committed catalogue: it is in `probe.stream.json`, present only while a
    // deployment asks for it (ADR 0764), and `probe_stream.rs` holds that stream
    // to admitting exactly this topic. Named here, not skipped silently.
    assert!(
        locked_topics.remove("probe.recorded"),
        "premise: the lock holds the archive probe's row"
    );
    // The research task's body is the same case (ADR 0478): locked, and carried
    // by `research.local`, which no committed catalogue declares. A deployment
    // that turns the deep brain's publisher on adds that stream and its grant,
    // and the publisher refuses to start against a catalogue without them or
    // with the topic missing (`qip-deepbrain/tests/ambient_tasks.rs`). The day
    // the stream is committed this line fails, because the topic is then
    // admitted and no longer in the lock's half of the comparison.
    assert!(
        locked_topics.remove("research.task_published"),
        "premise: the lock holds the research task's row"
    );
    assert_eq!(
        admitted_anywhere, locked_topics,
        "the slice streams and the schema lock disagree about which bodies the slice carries"
    );
}

#[test]
fn no_slice_stream_is_replicated_mirrored_or_named_for_autonomy() {
    let catalogue = catalogue();
    assert!(
        !catalogue.streams().is_empty(),
        "no streams were declared, so nothing was checked"
    );
    for (name, stream) in catalogue.streams() {
        assert_eq!(
            stream.policy.replication_factor(),
            1,
            "stream '{name}' is replicated; C2's consensus record does not exist"
        );
        assert_eq!(
            stream.policy.mirroring(),
            Mirroring::None,
            "stream '{name}' is mirrored; fabric-mirror is BLOCKED(C8)"
        );
        // Every dot-delimited segment, not only the prefix the parser checks:
        // `reflex.live.x` is as easily read as the live toggle as `live.x`.
        for segment in name.split('.') {
            assert!(
                !matches!(segment, "autonomy" | "live" | "ceiling"),
                "stream '{name}' carries the reserved segment '{segment}'"
            );
        }
    }
}

/// The committed file's own word for a permission. `Permission` has no
/// `Ord`, and the table below is a set; an exhaustive match rather than a
/// `Debug` string, so a fourth permission is a compile error here rather
/// than a word this suite has never compared.
fn permission_word(permission: Permission) -> &'static str {
    match permission {
        Permission::Produce => "produce",
        Permission::Consume => "consume",
        Permission::Admin => "admin",
    }
}

/// The committed file's own word for a key scope; see [`permission_word`].
fn key_scope_word(key_scope: KeyScope) -> &'static str {
    match key_scope {
        KeyScope::OwnKey => "own_key",
        KeyScope::Any => "any",
    }
}

type GrantRow = (&'static str, &'static str, &'static str);

#[test]
fn every_process_identity_in_the_slice_holds_exactly_the_grants_the_slice_uses() {
    // The whole ACL of the slice, identity by identity, as (stream,
    // permission, key scope). The cell writes its outcomes and journal and
    // reads its own control key (SLICE-57); the fixture grant command is the
    // only P0 producer (SLICE-34); the ledger reads outcomes (ADR 0100 §8);
    // the operator can lag, isolate and release every stream and write none
    // (SLICE-37). Nothing produces to telemetry.local in this slice.
    //
    // `release-controller` and `ledger` hold `any` because neither is a cell:
    // the controller writes to the key of the cell a grant is for, and the
    // ledger reads every cell's outcomes. The parser refuses `any` for a
    // `reflex:` identity, and this table refuses it for anyone else not
    // listed here.
    let expected: BTreeMap<&str, BTreeSet<GrantRow>> = BTreeMap::from([
        (
            CELL,
            BTreeSet::from([
                ("reflex-outcomes.local", "produce", "own_key"),
                ("reflex-journal.local", "produce", "own_key"),
                ("control.local", "consume", "own_key"),
            ]),
        ),
        (
            "release-controller",
            BTreeSet::from([("control.local", "produce", "any")]),
        ),
        // Each desk writes its own chain of outcomes and nothing else: the
        // fast brain's, qip-api's and the deep brain's, own-key so a desk can
        // produce only to the partition of its own chain name.
        (
            "reflex:desk",
            BTreeSet::from([("reflex-outcomes.local", "produce", "own_key")]),
        ),
        (
            "reflex:desk-api",
            BTreeSet::from([("reflex-outcomes.local", "produce", "own_key")]),
        ),
        (
            "reflex:desk-deep",
            BTreeSet::from([("reflex-outcomes.local", "produce", "own_key")]),
        ),
        (
            "ledger",
            BTreeSet::from([("reflex-outcomes.local", "consume", "any")]),
        ),
        (
            "operator",
            BTreeSet::from([
                ("control.local", "admin", "any"),
                ("reflex-outcomes.local", "admin", "any"),
                ("reflex-journal.local", "admin", "any"),
                ("telemetry.local", "admin", "any"),
            ]),
        ),
    ]);
    assert!(
        expected.values().all(|rows| !rows.is_empty()),
        "the expected grant table has an identity with no grants"
    );

    let catalogue = catalogue();
    assert!(
        !catalogue.grants().is_empty(),
        "the catalogue grants nothing, so an enforcing broker would deliver nothing"
    );
    let mut held: BTreeMap<String, BTreeSet<(String, &str, &str)>> = BTreeMap::new();
    for grant in catalogue.grants() {
        assert!(
            !grant.identity.contains('*'),
            "'{}' is a wildcard identity",
            grant.identity
        );
        let fresh = held.entry(grant.identity.clone()).or_default().insert((
            grant.stream.clone(),
            permission_word(grant.permission),
            key_scope_word(grant.key_scope),
        ));
        assert!(
            fresh,
            "'{}' is granted {} on '{}' twice",
            grant.identity,
            permission_word(grant.permission),
            grant.stream
        );
    }

    let identities: BTreeSet<String> = expected
        .keys()
        .map(|identity| identity.to_string())
        .chain(held.keys().cloned())
        .collect();
    let mut wrong = Vec::new();
    for identity in &identities {
        let want: BTreeSet<(String, &str, &str)> = expected
            .get(identity.as_str())
            .into_iter()
            .flatten()
            .map(|(stream, permission, scope)| (stream.to_string(), *permission, *scope))
            .collect();
        let have = held.get(identity).cloned().unwrap_or_default();
        if want != have {
            wrong.push(format!(
                "{identity}: missing {:?}, unneeded {:?}",
                want.difference(&have).collect::<Vec<_>>(),
                have.difference(&want).collect::<Vec<_>>()
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "the committed grants are not the slice's grants:\n{}",
        wrong.join("\n")
    );
}

#[test]
fn p1_and_p2_are_archive_required_and_p4_is_the_only_sheddable_class() {
    let catalogue = catalogue();
    // Every stream's expected answer, so a fifth stream added without one is
    // refused rather than skipped.
    let expected_archive: BTreeMap<&str, bool> = BTreeMap::from([
        ("control.local", true),
        ("reflex-outcomes.local", true),
        ("reflex-journal.local", true),
        ("telemetry.local", false),
    ]);
    let names: BTreeSet<&str> = catalogue.streams().keys().map(String::as_str).collect();
    assert_eq!(
        names,
        expected_archive.keys().copied().collect::<BTreeSet<_>>(),
        "every declared stream needs an archive answer here"
    );

    let mut sheddable: BTreeSet<&str> = BTreeSet::new();
    for (name, stream) in catalogue.streams() {
        let policy = &stream.policy;
        let required = policy.archive_required();
        assert_eq!(
            Some(&required),
            expected_archive.get(name.as_str()),
            "stream '{name}' declares retention '{}', so archive-required = {required}",
            policy.retention().as_str()
        );
        if required {
            assert!(
                policy.seal_age_ms() <= MAX_ARCHIVE_REQUIRED_SEAL_AGE_MS,
                "archive-required stream '{name}' seals every {} ms; the archive path cannot \
                 run inside a test",
                policy.seal_age_ms()
            );
        }
        if policy.overload_policy() == OverloadPolicy::SampleOrShed {
            sheddable.insert(policy.qos_class().as_str());
            assert!(
                !required,
                "stream '{name}' is sheddable and archive-required; a shed record is never \
                 archived, so its spool never releases"
            );
        }
    }
    assert_eq!(
        sheddable,
        BTreeSet::from([QosClass::P4Telemetry.as_str()]),
        "P4 telemetry is the one class whose records may be sampled or shed without a Gap"
    );
}

const BROKER_VARIABLES: &str = "infrastructure/terraform/modules/event-fabric-broker/variables.tf";
const ROOT_VARIABLES: &str = "infrastructure/terraform/variables.tf";
const BYTES_PER_MIB: u128 = 1_048_576;

/// The default a Terraform text gives `journal_provisioned_throughput_mibps`,
/// read from the first line that names the variable and carries a number: the
/// module's `default = N`, or the root object's `optional(number, N)`.
fn journal_throughput_default(text: &str, optional_form: bool) -> u128 {
    const NAME: &str = "journal_provisioned_throughput_mibps";
    let mut in_block = false;
    for line in text.lines().map(str::trim_start) {
        if line.starts_with('#') {
            continue;
        }
        if optional_form {
            // `journal_provisioned_throughput_mibps = optional(number, N)`
            let mut head = line.split_whitespace();
            if head.next() == Some(NAME)
                && let Some(value) = line
                    .split("optional(number,")
                    .nth(1)
                    .and_then(|rest| rest.split(')').next())
                    .and_then(|digits| digits.trim().parse().ok())
            {
                return value;
            }
        } else if line.starts_with(&format!("variable \"{NAME}\"")) {
            in_block = true;
        } else if line.starts_with("variable ") {
            in_block = false;
        } else if in_block
            && line.split_whitespace().next() == Some("default")
            && let Some(value) = line.split('=').nth(1).and_then(|v| v.trim().parse().ok())
        {
            return value;
        }
    }
    panic!("no numeric default for {NAME} found");
}

/// R12-FABRIC-8097, owner ruling 2026-10-31 ("sized for sustained append/read
/// throughput" becomes a refusal): the broker's journal disk must provision at
/// least twice what the catalogues' streams can append at peak. Without it a
/// catalogue stream raised past the disk's throughput passes plan and every
/// test, and the journal falls behind the first sustained burst.
///
/// Mutation: raise one stream's `peak_bytes_per_second` in
/// `streams.managed.json` to 83886080 (80 MiB/s) — fails at "twice". Mutation:
/// lower either default below 3 — fails at "twice".
#[test]
fn the_broker_journal_throughput_covers_twice_the_catalogues_summed_peak() {
    let mut larger_sum: u128 = 0;
    for path in [CATALOGUE, MANAGED_CATALOGUE] {
        let parsed = Catalogue::parse(read(path).as_bytes())
            .unwrap_or_else(|error| panic!("{path} is refused by Catalogue::parse: {error}"));
        assert!(
            !parsed.streams().is_empty(),
            "{path} declares no stream, so its summed peak would be zero and the floor vacuous"
        );
        let sum: u128 = parsed
            .streams()
            .values()
            .map(|stream| u128::from(stream.policy.peak_bytes_per_second()))
            .sum();
        assert!(sum > 0, "{path} sums to a zero peak");
        larger_sum = larger_sum.max(sum);
    }

    let defaults = [
        (
            BROKER_VARIABLES,
            journal_throughput_default(&read(BROKER_VARIABLES), false),
        ),
        (
            ROOT_VARIABLES,
            journal_throughput_default(&read(ROOT_VARIABLES), true),
        ),
    ];
    for (path, mibps) in defaults {
        assert!(mibps > 0, "{path} defaults the journal throughput to zero");
        assert!(
            mibps * BYTES_PER_MIB >= 2 * larger_sum,
            "{path} provisions {mibps} MiB/s, below twice the catalogues' larger summed peak \
             of {larger_sum} bytes/s"
        );
    }
}

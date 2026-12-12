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

use qip_acceptance::{production_text, read, repository_root};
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
const SCHEMA_LOCK: &str = "backend/crates/libs/qip-events/schemas.lock.json";

/// The one cell the local slice runs. `reflex:<cell>` is its identity, and
/// its node must be started with this cell id for its own-key grants to
/// match the partition it writes.
const CELL: &str = "reflex:cell-local";

/// Every key a stream declaration carries, in `RawStream`'s own terms.
/// Fifteen policy fields, plus the stream's name and its admitted topics.
const STREAM_KEYS: [&str; 17] = [
    "name",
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

/// A Rust source with its line comments, block comments, string literals,
/// raw string literals and character literals each replaced by a space, so
/// prose naming a declaration is not one and tokens on either side stay apart.
/// A raw string has no escapes and ends only at `"` followed by its own number
/// of `#` (see [`declared_frame_types`] for the two ways reading it as an
/// ordinary string went wrong).
fn strip_non_code(source: &str) -> String {
    let mut code = String::with_capacity(source.len());
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if let Some(hashes) = raw_string_hashes(&chars, i) {
            // Past the `r`, its hashes and the opening quote.
            i += hashes + 2;
            while i < chars.len()
                && !(chars[i] == '"' && (1..=hashes).all(|k| chars.get(i + k) == Some(&'#')))
            {
                i += 1;
            }
            i += 1 + hashes;
            code.push(' ');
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
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i += 2;
                code.push(' ');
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
                code.push(' ');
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
    let mut tokens = Vec::new();
    let mut word = String::new();
    for c in code.chars() {
        if c.is_alphanumeric() || c == '_' {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            tokens.push(std::mem::take(&mut word));
        }
        if !c.is_whitespace() {
            tokens.push(c.to_string());
        }
    }
    if !word.is_empty() {
        tokens.push(word);
    }
    tokens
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

/// Every name a public `use` item binds, grouped or not: each leaf's alias
/// after `as`, or else its last path segment.
fn re_exported_names(tokens: &[String]) -> Vec<String> {
    let mut names = Vec::new();
    for (k, token) in tokens.iter().enumerate() {
        if token != "use" || !is_public(&tokens[..k]) {
            continue;
        }
        let end = tokens[k..]
            .iter()
            .position(|token| token == ";")
            .map_or(tokens.len(), |offset| k + offset);
        for leaf in tokens[k + 1..end].split(|token| matches!(token.as_str(), "," | "{" | "}")) {
            let bound = match leaf.iter().position(|token| token == "as") {
                Some(alias) => leaf.get(alias + 1),
                None => leaf.last(),
            };
            if let Some(name) = bound.filter(|name| is_identifier(name)) {
                names.push(name.clone());
            }
        }
    }
    names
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
/// item is skipped through [`production_text`], because a fixture body in a
/// test module never travels the spine — `qip-edge`'s `mesh.rs` tests hold
/// one, `Marker`, on `ServiceStarted`.
///
/// Once the trait is `EventBody`, a type this reader cannot name — a macro's
/// `$t`, say — is reported as its own tokens rather than skipped, so it fails
/// the catalogue check by name instead of passing it by absence.
fn event_body_impls(source: &str) -> Vec<String> {
    let tokens = lexed(&strip_non_code(&production_text(source)));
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
        if trait_name != "EventBody" {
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

/// Every `impl EventBody for T` in `qip-mesh/src/**/*.rs` and in
/// `qip-edge/src/mesh.rs`, as (repository-relative file, `T`).
fn event_body_impls_in_spine_sources() -> Vec<(String, String)> {
    let root = repository_root();
    let mut files = rust_sources_under(&root.join(MESH_SOURCES));
    files.push(root.join(EDGE_MESH_SOURCE));
    let mut found = Vec::new();
    for path in &files {
        let shown = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .display()
            .to_string();
        for name in event_body_impls(&read_source(path)) {
            found.push((shown.clone(), name));
        }
    }
    found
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
/// shrunken walk no longer finds.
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
    ] {
        assert!(
            event_body_impls(prose).is_empty(),
            "the scan reads an EventBody impl into {prose:?}"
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
#[test]
fn every_qip_mesh_spine_frame_type_is_catalogued_beside_the_fabric_streams() {
    let root = repository_root();
    let sources = rust_sources_under(&root.join(MESH_SOURCES));
    assert!(
        sources.contains(&root.join(SPINE_SOURCE)) && sources.len() > 1,
        "premise: the walk over {MESH_SOURCES} reads spine.rs and the crate's other files, \
         and read {sources:?}"
    );
    let mut defined = declared_frame_types_under(&root.join(MESH_SOURCES));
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
#[test]
fn every_event_body_impl_in_qip_mesh_and_edge_mesh_is_a_catalogued_spine_frame_or_named_exception()
{
    let impls = event_body_impls_in_spine_sources();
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
    let locked_topics: BTreeSet<String> = locked.keys().cloned().collect();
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

#![allow(clippy::unwrap_used, clippy::expect_used)]
//! The library layer's socket boundary (`.claude/rules/architecture/00-boundaries.md`).
//!
//! Only `qip-transport` and `qip-storage/src/redis.rs` may name a std::net
//! socket type under `libs/*/src`. A lib that opens a socket is a service in
//! the wrong directory, and until this test existed the rule was prose.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const SOCKET_TOKENS: [&str; 4] = ["TcpStream", "TcpListener", "UdpSocket", "ToSocketAddrs"];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .map(|e| e.expect("directory entry").path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Delimited-token match: `TcpStream` must not match inside `MockTcpStreamX`.
fn names_socket(src: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    src.lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .any(|line| {
            SOCKET_TOKENS.iter().any(|t| {
                line.match_indices(t).any(|(i, _)| {
                    !line[..i].ends_with(is_ident) && !line[i + t.len()..].starts_with(is_ident)
                })
            })
        })
}

/// Split a `use` tree's top-level comma-separated items, ignoring commas
/// nested inside a `{...}` group.
fn split_use_items(tree: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for c in tree.chars() {
        match c {
            '{' => {
                depth += 1;
                current.push(c);
            }
            '}' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' if depth == 0 => {
                if !current.trim().is_empty() {
                    items.push(current.trim().to_string());
                }
                current.clear();
            }
            _ => current.push(c),
        }
    }
    if !current.trim().is_empty() {
        items.push(current.trim().to_string());
    }
    items
}

fn join_use_path(prefix: &str, path: &str) -> String {
    let path = path.trim().trim_start_matches("::");
    if prefix.is_empty() {
        path.to_string()
    } else if path.is_empty() {
        prefix.to_string()
    } else {
        format!("{prefix}::{path}")
    }
}

/// Flatten one Rust `use` tree into `(full path, local name)` leaves.
///
/// This follows aliases (`TcpStream as Link`) and grouped/nested groups
/// (`std::net::{TcpStream as Link, UdpSocket}`), which are the shapes a
/// token scan misses when it only looks for `TcpStream::connect` literally.
fn flatten_use_tree(prefix: &str, tree: &str, out: &mut Vec<(String, String)>) {
    let tree = tree.trim().trim_end_matches(',');
    if tree.is_empty() {
        return;
    }
    if let (Some(open), Some(close)) = (tree.find('{'), tree.rfind('}'))
        && open < close
    {
        let before = tree[..open].trim().trim_end_matches("::");
        let inner = &tree[open + 1..close];
        let new_prefix = join_use_path(prefix, before);
        for item in split_use_items(inner) {
            flatten_use_tree(&new_prefix, &item, out);
        }
        // A suffix after a group (`a::{b, c}::d`) is not used in this tree;
        // if one appears, flattening its items without the suffix is still
        // conservative because the item names themselves remain visible.
        return;
    }
    let (path, alias) = match tree.find(" as ") {
        Some(at) => (&tree[..at], Some(tree[at + 4..].trim())),
        None => (tree, None),
    };
    let path = path.trim();
    if path == "*" || path.is_empty() {
        return;
    }
    if path == "self" {
        if !prefix.is_empty() {
            let local = alias
                .map(str::to_string)
                .unwrap_or_else(|| prefix.rsplit("::").next().unwrap_or(prefix).to_string());
            out.push((prefix.to_string(), local));
        }
        return;
    }
    let full = join_use_path(prefix, path);
    let local = alias
        .map(str::to_string)
        .unwrap_or_else(|| full.rsplit("::").next().unwrap_or(&full).to_string());
    out.push((full, local));
}

/// Whether a `use` leaf names a type or process constructor the cross-process
/// scan watches. Aliases of other names cannot hide a refused token.
fn refused_import_leaf(full: &str) -> bool {
    let leaf = full.rsplit("::").next().unwrap_or(full);
    match leaf {
        "TcpStream" | "TcpListener" | "UdpSocket" | "UnixStream" | "UnixDatagram"
        | "UnixListener" | "MeshPublisher" | "MeshTransport" | "RemoteSubscriber"
        | "HttpClient" | "TlsHttpClient" => true,
        "Command" => full == "std::process::Command",
        _ => false,
    }
}

fn use_tail(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if let Some(rest) = trimmed.strip_prefix("use ") {
        return Some(rest);
    }
    for prefix in ["pub use ", "pub(crate) use ", "pub(super) use "] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return Some(rest);
        }
    }
    None
}

/// Local aliases for watched imports in `source`, parsed from its `use`
/// declarations, including grouped and multiline trees.
fn import_aliases(source: &str) -> BTreeMap<String, String> {
    let lines: Vec<&str> = source.lines().collect();
    let mut aliases = BTreeMap::new();
    let mut i = 0usize;
    while i < lines.len() {
        let Some(rest) = use_tail(lines[i]) else {
            i += 1;
            continue;
        };
        let mut statement = rest.to_string();
        while !statement.contains(';') && i + 1 < lines.len() {
            i += 1;
            statement.push(' ');
            statement.push_str(lines[i]);
        }
        let statement = statement.split(';').next().unwrap_or(&statement);
        let statement = statement.split("//").next().unwrap_or(statement);
        // A multiline string literal can start a line with `use `; a real use
        // tree names paths and has no quote or backslash.
        if statement.contains('"') || statement.contains('\\') {
            i += 1;
            continue;
        }
        let mut leaves = Vec::new();
        flatten_use_tree("", statement, &mut leaves);
        for (full, local) in leaves {
            if !refused_import_leaf(&full) {
                continue;
            }
            let leaf = full.rsplit("::").next().unwrap_or(&full);
            if local != leaf {
                aliases.insert(local, full);
            }
        }
        i += 1;
    }
    aliases
}

/// Replace watched import aliases with their canonical paths, outside strings
/// and line comments, so `Link::connect` and `Command::new` through `Proc`
/// are read as the tokens the scan refuses.
fn canonicalize_aliases(source: &str, aliases: &BTreeMap<String, String>) -> String {
    if aliases.is_empty() {
        return source.to_string();
    }
    let mut out_lines = Vec::with_capacity(source.lines().count());
    for line in source.lines() {
        let mut out = String::with_capacity(line.len());
        let mut chars = line.chars().peekable();
        let mut in_string = false;
        let mut escaped = false;
        while let Some(c) = chars.next() {
            if in_string {
                out.push(c);
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    in_string = false;
                }
                continue;
            }
            if c == '"' {
                in_string = true;
                out.push(c);
                continue;
            }
            if c == '/' && chars.peek() == Some(&'/') {
                out.push(c);
                out.extend(chars);
                break;
            }
            if c.is_alphabetic() || c == '_' {
                let mut ident = String::new();
                ident.push(c);
                while let Some(&next) = chars.peek() {
                    if next.is_alphanumeric() || next == '_' {
                        ident.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if let Some(full) = aliases.get(&ident) {
                    out.push_str(full);
                } else {
                    out.push_str(&ident);
                }
            } else {
                out.push(c);
            }
        }
        out_lines.push(out);
    }
    out_lines.join("\n")
}

fn has_delimited(line: &str, token: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(token).any(|(i, _)| {
        !line[..i].ends_with(is_ident) && !line[i + token.len()..].starts_with(is_ident)
    })
}

fn token_lines(source: &str, token: &str) -> usize {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| has_delimited(line, token))
        .count()
}

/// The raw-send tokens a source names, after following aliased and grouped
/// imports. Used by the test on fixtures below and by the tree scan.
fn raw_send_findings(source: &str) -> Vec<(&'static str, usize)> {
    let canonical = canonicalize_aliases(source, &import_aliases(source));
    RAW_SEND_TOKENS
        .iter()
        .filter_map(|token| {
            let sites = token_lines(&canonical, token);
            (sites > 0).then_some((*token, sites))
        })
        .collect()
}

fn http_client_lines(source: &str) -> usize {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| has_delimited(line, "HttpClient") || has_delimited(line, "TlsHttpClient"))
        .count()
}

fn socket_openers(libs: &Path) -> (usize, Vec<String>) {
    let mut files = Vec::new();
    for lib in fs::read_dir(libs)
        .expect("libs dir")
        .map(|e| e.expect("entry").path())
    {
        let src = lib.join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    let found = files
        .iter()
        .filter(|f| names_socket(&fs::read_to_string(f).unwrap_or_default()))
        .map(|f| {
            f.strip_prefix(libs)
                .expect("under libs")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    (files.len(), found)
}

#[test]
fn only_the_named_libraries_open_sockets() {
    let libs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../libs");
    let (walked, found) = socket_openers(&libs);

    // Premise first: an empty walk would pass the assertion below vacuously.
    assert!(walked > 0, "walked no files under {}", libs.display());
    let allowed = |f: &str| f.starts_with("qip-transport/src/") || f == "qip-storage/src/redis.rs";
    assert!(
        found.iter().any(|f| f.starts_with("qip-transport/src/")),
        "qip-transport was not found opening sockets; the detector is blind: {found:?}"
    );
    assert!(
        found.iter().any(|f| f == "qip-storage/src/redis.rs"),
        "qip-storage/src/redis.rs was not found opening sockets; the detector is blind: {found:?}"
    );

    let offenders: Vec<_> = found.iter().filter(|f| !allowed(f)).collect();
    assert!(
        offenders.is_empty(),
        "libs other than the two named exceptions name a std::net socket: {offenders:?}"
    );
}

// --- the cell's pass path (CICD-018) -----------------------------------------

/// What a pass must never wait on. A sleep or a parked thread is a pass that
/// stops for a wall-clock reason; a spawned thread or a channel is work whose
/// completion the pass then waits for or never sees; a socket or a child
/// process of the cell's own is I/O outside `qip-transport`'s timeouts.
const BLOCKING_TOKENS: [&str; 9] = [
    "thread::sleep",
    "thread::spawn",
    "thread::park",
    "mpsc",
    "Condvar",
    "TcpStream",
    "TcpListener",
    "UdpSocket",
    "std::process",
];

/// The one file on the pass path that opens a file: the cell's journal, which
/// is the durable record the pass exists to write.
const JOURNAL: &str = "edge/qip-edge/src/journal.rs";

/// Every `(file, token)` under `dirs` that names `tokens` outside a comment,
/// as a delimited token, with the number of files walked.
fn names_any(crates: &Path, dirs: &[PathBuf], tokens: &[&str]) -> (usize, Vec<(String, String)>) {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut files = Vec::new();
    for dir in dirs {
        rust_files(dir, &mut files);
    }
    let mut found = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file).unwrap_or_default();
        let name = file
            .strip_prefix(crates)
            .expect("under crates/")
            .to_string_lossy()
            .replace('\\', "/");
        for token in tokens {
            let named = source
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .any(|line| {
                    line.match_indices(token).any(|(i, _)| {
                        !line[..i].ends_with(is_ident)
                            && !line[i + token.len()..].starts_with(is_ident)
                    })
                });
            if named {
                found.push((name.clone(), token.to_string()));
            }
        }
    }
    (files.len(), found)
}

// --- no fourth cross-process path (ADR 0128 decision 4) --------------------

/// A send across a process boundary that is none of the admitted seams,
/// as it would appear in an app crate's production source: a socket the
/// crate opens itself, a mesh publisher or subscriber outside the spine's
/// admitted files, or a child process spawned through `Command::new`.
///
/// No Pub/Sub or Kafka check is duplicated here: the existing guards
/// `event_fabric_bridge_boundary.rs::no_workspace_crate_declares_a_kafka_or_pub_sub_client_or_depends_on_the_bridge`
/// and `blueprint_arch.rs::terraform_creates_no_pubsub_or_kafka_resource_beyond_the_recorded_rotation_notice`
/// already refuse those clients and resources (owner decision 2026-11-29,
/// R12-FABRIC-10177).
const RAW_SEND_TOKENS: [&str; 11] = [
    "TcpStream::connect",
    "TcpStream::connect_timeout",
    "UdpSocket",
    "UnixStream",
    "UnixDatagram",
    "UnixListener",
    "tokio::net",
    "MeshPublisher",
    "MeshTransport",
    "RemoteSubscriber",
    "Command::new",
];

/// The four admitted seams, by symbol (ADR 0128 decision 4): a new
/// transport fails the scan by name because it is not one of these.
const ADMITTED_SEND_SEAMS: [&str; 4] = [
    "qip_mesh::spine",
    "qip_transport::event_fabric",
    "qip_peer_link",
    "HttpClient",
];

/// Every `(file, token)` a raw send is admitted at, and why — the whole
/// allow-list, by file, token and line count, so a new one fails the scan by
/// name:
///
/// * the shutdown self-pokes: a process connecting to its own listener to
///   unblock `accept` so the listener thread can see the shutdown flag, a
///   loopback poke of its own socket and not a send to another process
///   (ledgerd's server and metrics listeners, and fabricd's listener);
/// * the mesh spine's own publisher, which is the first admitted path
///   (ADR 0128 decision 1), in the service that is the spine and in the
///   cell's delta uplink, the spine's upward half;
/// * the mesh spine's `RemoteSubscriber`, the pulling half of the same
///   first admitted path, in the cell's downlink only;
/// * the peer link's wire, the third admitted path, which opens its own
///   socket because it is the one edge crate licensed to (ADR 0116);
/// * the `taskset` child process in `qip-edge-node`'s placement module:
///   process placement carries no contract (owner decision 2026-11-29,
///   R12-FABRIC-10177), and is admitted by file, token and count only.
///
/// `qip-streaming`'s `MeshTransport` and the registry's mesh arm were deleted
/// under ADR 0128 and the owner's 2026-10-31 decision 11 (R12-FABRIC-10177),
/// so neither is admitted here; any production source naming them is now an
/// offender.
///
/// The third element is the number of recording lines a token may have in
/// the file, so a second send added beside an admitted one is a finding and
/// not hidden by the first. Type-name tokens are counted too, closing the
/// hole where an allow-listed file could add another publisher or subscriber
/// without changing the finding.
const ADMITTED_RAW_SENDS: [(&str, &str, Option<usize>); 7] = [
    ("apps/qip-ledgerd/src/lib.rs", "TcpStream::connect", Some(2)),
    ("apps/qip-fabricd/src/lib.rs", "TcpStream::connect", Some(1)),
    ("services/qip-mesh/src/spine.rs", "MeshPublisher", Some(6)),
    ("edge/qip-edge/src/mesh.rs", "MeshPublisher", Some(5)),
    ("edge/qip-edge/src/mesh.rs", "RemoteSubscriber", Some(3)),
    (
        "edge/qip-peer-link/src/wire.rs",
        "TcpStream::connect_timeout",
        Some(1),
    ),
    (
        "apps/qip-edge-node/src/event_fabric/placement.rs",
        "Command::new",
        Some(1),
    ),
];

/// Every production `(file, route, admitted lines)` site allowed to name
/// `qip_transport`'s synchronous HTTP client (`HttpClient` or
/// `TlsHttpClient`), and the committed synchronous route each file serves.
///
/// ADR 0128 decision 4 admits the HTTP client only for a named synchronous
/// route. A file that is not listed here, or that names the client on a
/// different number of lines, fails the scan; each listed file must still
/// name its route in production source so the allow-list cannot rot into a
/// list of bare file names. The `fetched` helper carries no route of its own
/// but is the one send wrapper for the vendor adapters (`rest`, `depth`,
/// `narrative`, `alternative`) and is admitted for that route.
const ADMITTED_HTTP_SITES: [(&str, &str, usize); 18] = [
    (
        "apps/qip-api/src/ledger_obligations.rs",
        "/api/v1/ledger/obligations",
        6,
    ),
    ("apps/qip-api/src/signing.rs", "KmsSigner::limits()", 2),
    (
        "apps/qip-cli/src/event_fabric/grant.rs",
        "KmsSigner::limits()",
        2,
    ),
    ("apps/qip-fabricd/src/spanner.rs", "/v1/{path}", 3),
    ("services/qip-brokers/src/rest.rs", "/v1/orders", 3),
    ("services/qip-chain/src/rpc.rs", "jsonrpc", 3),
    ("services/qip-data-finder/src/probe.rs", "/robots.txt", 3),
    (
        "services/qip-language-providers/src/huggingface.rs",
        "CHAT_COMPLETIONS_PATH",
        2,
    ),
    (
        "services/qip-market-ingestion/src/alternative.rs",
        "/v1/alternative",
        3,
    ),
    (
        "services/qip-market-ingestion/src/connector/transport.rs",
        "manifest.endpoint.base_url",
        3,
    ),
    (
        "services/qip-market-ingestion/src/depth.rs",
        "/v1/depth/snapshot",
        3,
    ),
    (
        "services/qip-market-ingestion/src/fetched.rs",
        "pub(crate) fn get(",
        2,
    ),
    (
        "services/qip-market-ingestion/src/narrative.rs",
        "/v1/narrative",
        3,
    ),
    (
        "services/qip-market-ingestion/src/rest.rs",
        "/v1/market-data",
        3,
    ),
    (
        "services/qip-mesh/src/bigquery.rs",
        "/bigquery/v2/projects/{}/queries",
        3,
    ),
    (
        "services/qip-telemetry-drain/src/cloud_monitoring.rs",
        "/v3/projects/{}/timeSeries",
        5,
    ),
    (
        "services/qip-telemetry-drain/src/lib.rs",
        "/api/{}/v1/metrics",
        8,
    ),
    ("services/qip-training/src/vertex.rs", "/v1/{resource}", 4),
];

/// The crate groups the scan walks: every crate that is not a library.
/// `libs/` is left to `only_the_named_libraries_open_sockets`, which holds
/// the two libraries licensed to own sockets (ADR 0100, the redis module)
/// to their names.
const SCANNED_GROUPS: [&str; 4] = ["apps", "services", "runtime", "edge"];

/// ADR 0128 decision 4 (R12-FABRIC-10177): no crate outside the libraries
/// sends across a process except through the mesh spine, the fabric
/// producer, the peer link or a request through the transport's HTTP client
/// to a named synchronous route. Every other way out of a process — a socket
/// the crate opens, a `tokio` socket, a mesh publisher or subscriber outside
/// its admitted files, or a child process spawned through `Command::new` —
/// is refused by name, in production source only (`#[cfg(test)]` modules are
/// stripped), with `ADMITTED_RAW_SENDS` as the whole allow-list. Imports are
/// parsed through aliases and grouped trees, so `Link::connect` after
/// `use std::net::TcpStream as Link;` is the same finding as the literal
/// path. `ADMITTED_HTTP_SITES` admits `HttpClient`/`TlsHttpClient` only at
/// sites naming a committed synchronous route.
///
/// Pub/Sub and Kafka are covered by the existing guards
/// `event_fabric_bridge_boundary.rs::no_workspace_crate_declares_a_kafka_or_pub_sub_client_or_depends_on_the_bridge`
/// and `blueprint_arch.rs::terraform_creates_no_pubsub_or_kafka_resource_beyond_the_recorded_rotation_notice`,
/// not by a third check here. Until 2026-10-31 the scan walked `apps/` only
/// and missed `connect_timeout`; a service or runtime crate that sent, which
/// an app then called through a typed API, put no token where the scan looked.
///
/// Mutations: add `let _ = std::net::TcpStream::connect("127.0.0.1:1");` to
/// a production `fn` in `crates/apps/qip-api/src/main.rs` — fails at the
/// offenders assertion naming that file; put `use std::net::TcpStream as
/// Link;` plus `Link::connect("127.0.0.1:1")` in `qip-api/src/main.rs` —
/// fails naming `TcpStream::connect`; put an unlisted `Command::new` or
/// `RemoteSubscriber` in a scanned crate — fails naming it; add a
/// `UnixDatagram` — fails naming it; add an `HttpClient` route at an
/// unlisted file or a second route site in a listed file — fails at the
/// HTTP route allow-list; add a second connect beside ledgerd's admitted
/// self-poke — fails at the site count; remove the peer link's entry —
/// fails naming `edge/qip-peer-link/src/wire.rs`; set `SCANNED_GROUPS` back
/// to `["apps"]` — fails at the premise that the scan sees
/// `services/qip-mesh/src/spine.rs`.
#[test]
fn no_crate_outside_the_libraries_sends_across_a_process_except_through_the_spine_the_fabric_producer_the_peer_link_or_a_named_synchronous_route()
 {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for group in SCANNED_GROUPS {
        rust_files(&crates.join(group), &mut files);
    }
    // `(file, token, recording lines)`.
    let mut found: Vec<(String, String, usize)> = Vec::new();
    let mut seams_used: BTreeSet<&str> = BTreeSet::new();
    let mut http_sites: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut walked = 0usize;
    for file in &files {
        let name = file
            .strip_prefix(&crates)
            .expect("under crates/")
            .to_string_lossy()
            .replace('\\', "/");
        // Production source only: `src/` files, with every `#[cfg(test)]`
        // module stripped, so a test's loopback socket is not a finding
        // and a real one cannot hide in one.
        if !name.contains("/src/") {
            continue;
        }
        let source = qip_acceptance::production_text(&fs::read_to_string(file).unwrap_or_default());
        let canonical = canonicalize_aliases(&source, &import_aliases(&source));
        walked += 1;
        for seam in ADMITTED_SEND_SEAMS {
            if canonical.contains(seam) {
                seams_used.insert(seam);
            }
        }
        for token in RAW_SEND_TOKENS {
            let sites = token_lines(&canonical, token);
            if sites > 0 {
                found.push((name.clone(), token.to_string(), sites));
            }
        }
        let http = http_client_lines(&canonical);
        if http > 0 {
            http_sites.insert(name.clone(), (http, canonical));
        }
    }
    assert!(
        walked > 0,
        "walked no production files under {}",
        crates.display()
    );
    // Premise: the admitted seams are live in the scanned crates, so the
    // list is the platform's and not an aspiration; and the scan sees every
    // admitted site, so a green below is a scan that looked.
    for seam in ADMITTED_SEND_SEAMS {
        assert!(
            seams_used.contains(seam),
            "no scanned crate names the admitted seam {seam}; the list is stale"
        );
    }
    for (file, token, sites) in ADMITTED_RAW_SENDS {
        let seen = found
            .iter()
            .find(|(f, t, _)| f == file && t == token)
            .map(|(_, _, n)| *n);
        assert!(
            seen.is_some(),
            "the scan did not see {file}'s {token}; it is blind, or the allow-list is stale"
        );
        if let (Some(admitted), Some(seen)) = (sites, seen) {
            assert_eq!(
                seen, admitted,
                "{file} names {token} on {seen} lines and {admitted} are admitted: a send \
                 was added beside the admitted one, or one was removed and the list is stale"
            );
        }
    }
    let offenders: Vec<_> = found
        .iter()
        .filter(|(file, token, _)| {
            !ADMITTED_RAW_SENDS
                .iter()
                .any(|(f, t, _)| f == file && t == token)
        })
        .map(|(file, token, _)| (file, token))
        .collect();
    assert!(
        offenders.is_empty(),
        "a crate outside the libraries sends across a process outside the spine, the fabric \
         producer, the peer link and the HTTP client: {offenders:?}"
    );

    // The synchronous HTTP client is admitted only at sites whose route names
    // a committed synchronous route (ADR 0128 decision 4). A file outside
    // the list, a file that no longer names its route, or a new route site in
    // a listed file is a finding.
    let admitted_http: BTreeSet<&str> = ADMITTED_HTTP_SITES
        .iter()
        .map(|(file, _, _)| *file)
        .collect();
    for (file, route, admitted) in ADMITTED_HTTP_SITES {
        let (seen, source) = http_sites.get(file).unwrap_or_else(|| {
            panic!(
                "the scan did not see {file}'s HttpClient route site; it is blind, or the allow-list is stale"
            )
        });
        assert!(
            source.contains(route),
            "{file} names HttpClient but not its committed synchronous route {route:?}"
        );
        assert_eq!(
            *seen, admitted,
            "{file} names HttpClient on {seen} lines and {admitted} route site(s) are admitted: a \
             route was added beside the committed one, or one was removed and the list is stale"
        );
    }
    let unlisted: Vec<_> = http_sites
        .keys()
        .filter(|file| !admitted_http.contains(file.as_str()))
        .collect();
    assert!(
        unlisted.is_empty(),
        "a crate names qip_transport's synchronous HttpClient at a route not in \
         ADMITTED_HTTP_SITES: {unlisted:?}"
    );
}

/// R12-FABRIC-10177 (owner decision 2026-11-29, ADR 0128): the scan follows
/// aliased and grouped imports, names a UnixDatagram, a RemoteSubscriber and
/// an unlisted `Command::new`, and the deleted MeshTransport/registry mesh arm
/// is absent from qip-streaming. Each fixture proves the detector fires on the
/// syntax that hid from the old literal token scan; the tree assertions prove
/// the deletion.
///
/// Mutations: delete the alias map or flatten_use_tree arm — the first three
/// fixtures stop finding TcpStream::connect; drop Command::new/RemoteSubscriber
/// from RAW_SEND_TOKENS — the matching fixtures stop finding them; re-add
/// `MeshTransport` to qip-streaming — the absence assertions fail.
#[test]
fn the_cross_process_scan_names_an_aliased_or_grouped_socket_a_unix_datagram_a_remote_subscriber_an_unlisted_command_and_no_mesh_transport_in_qip_streaming()
 {
    let aliased =
        "use std::net::TcpStream as Link;\nfn f() { let _ = Link::connect(\"127.0.0.1:1\"); }\n";
    assert!(
        raw_send_findings(aliased)
            .iter()
            .any(|(token, sites)| *token == "TcpStream::connect" && *sites > 0),
        "an aliased TcpStream::connect was not named: {:?}",
        raw_send_findings(aliased)
    );

    let grouped = "use std::net::{TcpStream as Link, UdpSocket as Datagram};\nfn f() { let _ = Link::connect(\"127.0.0.1:1\"); }\n";
    let grouped_findings = raw_send_findings(grouped);
    assert!(
        grouped_findings
            .iter()
            .any(|(token, _)| *token == "TcpStream::connect"),
        "a grouped aliased TcpStream::connect was not named: {grouped_findings:?}"
    );

    let multiline_group = "use std::net::{\n    TcpStream as Link,\n};\nfn f() { let _ = Link::connect(\"127.0.0.1:1\"); }\n";
    assert!(
        raw_send_findings(multiline_group)
            .iter()
            .any(|(token, _)| *token == "TcpStream::connect"),
        "a multiline grouped aliased TcpStream::connect was not named"
    );

    let unix = "use std::os::unix::net::UnixDatagram as Datagram;\nfn f() { let _ = Datagram::bind(\"/tmp/x\"); }\n";
    assert!(
        raw_send_findings(unix)
            .iter()
            .any(|(token, _)| *token == "UnixDatagram"),
        "a UnixDatagram import was not named: {:?}",
        raw_send_findings(unix)
    );

    let listener = "use std::os::unix::net::UnixListener as Listen;\nfn f() { let _ = Listen::bind(\"/tmp/x\"); }\n";
    assert!(
        raw_send_findings(listener)
            .iter()
            .any(|(token, _)| *token == "UnixListener"),
        "a UnixListener import was not named: {:?}",
        raw_send_findings(listener)
    );

    let subscriber =
        "use qip_transport::mesh::{RemoteSubscriber as Downlink};\nfn f(_: Downlink) {}\n";
    assert!(
        raw_send_findings(subscriber)
            .iter()
            .any(|(token, _)| *token == "RemoteSubscriber"),
        "a RemoteSubscriber import was not named: {:?}",
        raw_send_findings(subscriber)
    );

    let command = "use std::process::{Command as Proc};\nfn f() { let _ = Proc::new(\"sh\"); }\n";
    assert!(
        raw_send_findings(command)
            .iter()
            .any(|(token, _)| *token == "Command::new"),
        "an aliased Command::new was not named: {:?}",
        raw_send_findings(command)
    );

    let http_alias = "use qip_transport::http::HttpClient as H;\nfn f() { let _ = H::new(Default::default()); }\n";
    let http_canonical = canonicalize_aliases(http_alias, &import_aliases(http_alias));
    assert_eq!(
        http_client_lines(&http_canonical),
        2,
        "an aliased HttpClient was not followed: {http_canonical}"
    );

    assert!(
        raw_send_findings("fn clean() {}\n").is_empty(),
        "the fixture scan reports a clean source as offending"
    );

    // The deletion the owner decision orders: qip-streaming has no
    // MeshTransport source and no registry mesh arm.
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let streaming_src = crates.join("services/qip-streaming/src");
    assert!(
        !streaming_src.join("mesh.rs").exists(),
        "qip-streaming/src/mesh.rs exists again"
    );
    let mut streaming_files = Vec::new();
    rust_files(&streaming_src, &mut streaming_files);
    assert!(
        streaming_files.len() > 5,
        "walked only {} qip-streaming files",
        streaming_files.len()
    );
    let registry = qip_acceptance::production_text(
        &fs::read_to_string(streaming_src.join("registry.rs")).unwrap_or_default(),
    );
    assert!(
        !registry.contains("Mesh"),
        "qip-streaming's registry still names a mesh variant or arm"
    );
    let leaks: Vec<String> = streaming_files
        .iter()
        .filter(|file| {
            let source =
                qip_acceptance::production_text(&fs::read_to_string(file).unwrap_or_default());
            source.contains("MeshTransport") || source.contains("TransportKind::Mesh")
        })
        .map(|file| file.display().to_string())
        .collect();
    assert!(
        leaks.is_empty(),
        "qip-streaming still names the deleted MeshTransport or registry mesh arm: {leaks:?}"
    );
}

/// CICD-018's third seeded case: "adds a blocking call on the hot path".
///
/// The dependency rules in `architecture.rs` stop the cell reaching a model or
/// a store. Nothing stopped a `std::thread::sleep` being written straight
/// into `qip-routing`, which needs no dependency at all — and a pass that
/// sleeps is a cell that is late on every venue at once.
///
/// What this cannot see, stated so the green is not over-read: a lock held
/// across I/O, and a call into `qip-transport` whose timeout is too long.
/// Those are behaviours, not tokens.
///
/// Mutation: add `std::thread::sleep(std::time::Duration::ZERO);` to a
/// function in `crates/edge/qip-routing/src/lib.rs`. The `found.is_empty()`
/// assertion fails naming that file and `thread::sleep`.
#[test]
fn no_crate_on_the_cells_pass_path_sleeps_spawns_a_thread_or_opens_a_socket_of_its_own() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("crates/ exists");

    // The pass path: every crate of the regional cell, and the two engines a
    // pass calls before an order exists.
    //
    // Less the peer link. ADR 0116 put `qip-peer-link` under `edge/` because
    // it opens sockets and so cannot be a library, but it is Lane 1, off the
    // pass by construction: no crate on the pass may depend on it or name it
    // (`mesh_lane.rs`, MESH-013), and its threads and sockets are the whole
    // point of it. Named, not pattern-matched, so a second exclusion is a
    // diff a reviewer sees, and held to existing so it cannot go stale.
    const OFF_THE_PASS: &str = "qip-peer-link";
    assert!(
        crates.join("edge").join(OFF_THE_PASS).join("src").is_dir(),
        "{OFF_THE_PASS} is no longer under crates/edge; drop the exclusion"
    );
    let mut pass_path: Vec<PathBuf> = fs::read_dir(crates.join("edge"))
        .expect("crates/edge")
        .map(|entry| entry.expect("entry").path())
        .filter(|dir| !dir.ends_with(OFF_THE_PASS))
        .map(|dir| dir.join("src"))
        .filter(|src| src.is_dir())
        .collect();
    pass_path.push(crates.join("services/qip-risk-engine/src"));
    pass_path.push(crates.join("services/qip-execution-engine/src"));
    pass_path.sort();

    // Premise one: the detector sees the tokens where they are known to be.
    // `qip-transport` sleeps between retries and spawns its server's workers,
    // by design and off the pass path; a detector that finds neither there
    // would find nothing anywhere.
    let (_, known) = names_any(
        &crates,
        &[crates.join("libs/qip-transport/src")],
        &BLOCKING_TOKENS,
    );
    for token in ["thread::sleep", "thread::spawn", "TcpStream"] {
        assert!(
            known.iter().any(|(_, found)| found == token),
            "the detector did not find `{token}` in qip-transport, where it is; it is blind"
        );
    }

    // Premise two: the walk covered the cell itself.
    let (walked, found) = names_any(&crates, &pass_path, &BLOCKING_TOKENS);
    assert!(
        walked > 50
            && pass_path
                .iter()
                .any(|dir| dir.ends_with("edge/qip-edge/src")),
        "walked only {walked} files over {pass_path:?}"
    );
    assert!(
        found.is_empty(),
        "a crate on the cell's pass path names a blocking primitive: {found:?}. A pass waits on \
         nothing; move the wait to the composition root (qip-edge-node) or behind qip-transport"
    );

    // And the file system: the journal, and only the journal.
    let (_, files) = names_any(&crates, &pass_path, &["std::fs"]);
    let files: Vec<&str> = files.iter().map(|(file, _)| file.as_str()).collect();
    assert_eq!(
        files,
        vec![JOURNAL],
        "std::fs is named on the pass path somewhere other than the cell's journal, or the \
         journal no longer writes a file and this exemption is stale"
    );
}

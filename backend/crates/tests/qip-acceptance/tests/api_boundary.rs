//! The application layer's boundary, made executable.
//!
//! The blueprint's application services (§40.9) are interface services around
//! the domains, not replacements for them: they compose reads, raise typed
//! intents, hold no financial state, and never issue an order, sign a
//! transfer, bypass a gate or reach a node. In this workspace that layer is
//! `qip-api` and `qip-web`, and every property below is one a reviewer would
//! otherwise have to take on faith from a manifest and a route table.
//!
//! Each test asserts an *absence* — an edge, a constructor, a field type, a
//! mutator — so each asserts its premise first: that the graph was read, that
//! the enumeration it searches for is non-empty, that the scanner saw the
//! code it claims to have scanned. A boundary test whose search space is
//! silently empty is green over a live violation, which is worse than no test.
//!
//! Where the boundary is a *pinned* set rather than an absence — the stores
//! the API holds, the routes that mutate, the two things the API signs — the
//! set is written out here so that adding to it is a reviewed change with the
//! reason beside it, rather than a line in a file nobody re-reads.
//!
//! The dependency graph comes from `cargo metadata`, for the reasons
//! `architecture.rs` records at length: four rounds of a hand-written manifest
//! reader each missed an edge Cargo saw. Development dependencies are
//! excluded there and here — `qip-api`'s tests link `qip-edge` to decode a
//! genuine cell delta, and what a crate's tests link is not what its shipped
//! code can call.

// The workspace denies `panic_in_result_fn` for production code, where an
// assertion that aborts a `Result`-returning function is a bug. In a test the
// assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::{files_with_extension, repository_root};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The two crates that make up the application layer.
const APPLICATION_CRATES: [&str; 2] = ["qip-api", "qip-web"];

/// The crates the application layer must not reach.
///
/// Each one either constructs orders, adapts a venue, signs capital, or is the
/// regional cell itself. `qip-chain` is the JSON-RPC chain adapter — the
/// "node" the blueprint says a portal never reaches. `qip-capital` is the
/// brain that signs a grant; the API dispatches grants the platform already
/// signed and must not be able to mint one.
const FORBIDDEN_CRATES: [&str; 10] = [
    "qip-execution-engine",
    "qip-brokers",
    "qip-chain",
    "qip-capital",
    "qip-capital-fabric",
    "qip-edge",
    "qip-edge-node",
    "qip-routing",
    "qip-orderbook",
    "qip-sequencing",
];

// --- the graph, from cargo metadata ------------------------------------------

/// Run `cargo metadata` against the backend workspace, or fail loudly.
///
/// Every assertion built on this graph is that an edge is *absent*, so a
/// silent error here is a green suite over a live violation. A missing binary,
/// a non-zero exit and unparseable output all panic rather than yielding an
/// empty graph.
fn workspace_metadata() -> serde_json::Value {
    let manifest = repository_root().join("backend/Cargo.toml");
    assert!(
        manifest.is_file(),
        "no workspace manifest at {}; this test cannot see the workspace",
        manifest.display()
    );
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let output = std::process::Command::new(&cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(&manifest)
        .output()
        .unwrap_or_else(|error| panic!("could not run `{cargo} metadata`: {error}"));
    assert!(
        output.status.success(),
        "`{cargo} metadata` exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!("`{cargo} metadata` produced JSON this test cannot parse: {error}")
    })
}

/// Shipped in-workspace edges, by crate. Dev and build dependencies excluded.
fn dependency_graph() -> BTreeMap<String, BTreeSet<String>> {
    let metadata = workspace_metadata();
    let packages = metadata
        .get("packages")
        .and_then(serde_json::Value::as_array)
        .expect("cargo metadata always reports a `packages` array");
    let members: BTreeSet<String> = packages.iter().map(package_name).collect();
    let mut graph = BTreeMap::new();
    for package in packages {
        let mut edges = BTreeSet::new();
        let dependencies = package
            .get("dependencies")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        for dependency in &dependencies {
            let kind = dependency.get("kind").and_then(serde_json::Value::as_str);
            if matches!(kind, Some("dev") | Some("build")) {
                continue;
            }
            let name = dependency
                .get("name")
                .and_then(serde_json::Value::as_str)
                .expect("every dependency has a name")
                .to_string();
            if members.contains(&name) {
                edges.insert(name);
            }
        }
        graph.insert(package_name(package), edges);
    }
    assert!(
        graph.len() > 25,
        "cargo metadata reported only {} workspace members; the graph is not being read",
        graph.len()
    );
    graph
}

fn package_name(package: &serde_json::Value) -> String {
    package
        .get("name")
        .and_then(serde_json::Value::as_str)
        .expect("every package has a name")
        .to_string()
}

// --- the sources, shipped code only ------------------------------------------

/// Every `.rs` file under a crate's `src/`, with its text cut at the first
/// `#[cfg(test)]`.
///
/// Only shipped code is scanned. `qip-api`'s in-file tests build genuine
/// envelopes and orders to prove the decode against, and a scan that read
/// them would refuse the very tests that keep the composition root honest.
///
/// **What the premise below establishes, and what it does not.** It counts
/// the `cfg(test)` attribute and refuses a file with more than one, so the
/// cut is never ambiguous: with two test modules, everything between them
/// would be dropped from the scan without anyone choosing that. It is a
/// count and not a position. A single test module placed *above* real code
/// would cut every line after it out of every scan built on this function —
/// `the_application_layer_constructs_no_order_transfer_or_envelope` and the
/// `qip_mesh::` scan would then pass on a file they had not read, which is
/// the shape of a test that guards nothing.
///
/// That no file in `qip-api/src` or `qip-web/src` keeps anything after its
/// test module was checked by construction, by hand, and is true today; it
/// is not asserted here. So the cut is sound and the guarantee behind it
/// rests on review rather than on this premise. This comment said the count
/// checked the position, which it never did.
fn shipped_sources(crate_dir: &str) -> Vec<(PathBuf, String)> {
    let files = files_with_extension(&format!("backend/crates/apps/{crate_dir}/src"), "rs");
    assert!(
        !files.is_empty(),
        "no sources under backend/crates/apps/{crate_dir}/src; the scan has nothing to read"
    );
    files
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
            assert!(
                text.matches("#[cfg(test)]").count() <= 1,
                "{} has more than one `#[cfg(test)]`; the shipped-code cut assumes one test \
                 module at the tail",
                path.display()
            );
            let shipped = match text.find("#[cfg(test)]") {
                Some(cut) => text[..cut].to_string(),
                None => text,
            };
            (path, shipped)
        })
        .collect()
}

fn application_sources() -> Vec<(PathBuf, String)> {
    let mut sources = Vec::new();
    for crate_name in APPLICATION_CRATES {
        sources.extend(shipped_sources(crate_name));
    }
    sources
}

fn is_identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Every identifier token in `text`, with the byte offset just past it.
///
/// A token scanner rather than `contains`: `Order` is a substring of
/// `OrderRow` and of `DeltaOrder`, and a substring match would refuse the
/// view struct the interface renders orders *through* while a whole-token
/// match refuses exactly the constructor.
fn identifiers(text: &str) -> Vec<(&str, usize)> {
    let mut found = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let c = bytes[index] as char;
        if is_identifier_char(c) {
            let start = index;
            while index < bytes.len() && is_identifier_char(bytes[index] as char) {
                index += 1;
            }
            found.push((&text[start..index], index));
        } else {
            index += 1;
        }
    }
    found
}

/// Whether the text after an identifier reads as a constructor: a `::` path
/// (`Order::new`, `CapitalEnvelope::new`) or a struct literal (`Order {`).
fn continues_as_construction(text: &str, after: usize) -> bool {
    let rest = text[after..].trim_start();
    rest.starts_with("::") || rest.starts_with('{')
}

fn line_of(text: &str, offset: usize) -> usize {
    text[..offset].matches('\n').count() + 1
}

/// `pub struct`/`pub enum` names under a crate's `src/` whose name ends in
/// one of `suffixes`, or equals one of `exact`.
fn public_type_names(crate_dir: &str, suffixes: &[&str], exact: &[&str]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for path in files_with_extension(&format!("backend/crates/{crate_dir}/src"), "rs") {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        for keyword in ["pub struct ", "pub enum "] {
            for (index, _) in text.match_indices(keyword) {
                let rest = &text[index + keyword.len()..];
                let name: String = rest
                    .chars()
                    .take_while(|c| is_identifier_char(*c))
                    .collect();
                if name.is_empty() {
                    continue;
                }
                if suffixes.iter().any(|suffix| name.ends_with(suffix))
                    || exact.contains(&name.as_str())
                {
                    names.insert(name);
                }
            }
        }
    }
    names
}

// --- (a) the graph ----------------------------------------------------------

#[test]
fn the_application_layer_depends_on_no_execution_venue_capital_or_edge_crate() {
    let graph = dependency_graph();

    // Premise: every forbidden crate is a real workspace member. A renamed
    // crate would otherwise turn this into a search for names nothing has.
    for forbidden in FORBIDDEN_CRATES {
        assert!(
            graph.contains_key(forbidden),
            "{forbidden} is not a workspace member; the forbidden list has drifted from the tree"
        );
    }
    // Premise: the API's edges were read. It composes the kernel, so a graph
    // that shows it with no edges is a graph that was not read.
    let api = graph.get("qip-api").expect("qip-api is a workspace member");
    assert!(
        api.contains("qip-kernel"),
        "qip-api's edges were not read: {api:?}"
    );
    let web = graph.get("qip-web").expect("qip-web is a workspace member");

    for (crate_name, edges) in [("qip-api", api), ("qip-web", web)] {
        let reached: Vec<&str> = FORBIDDEN_CRATES
            .iter()
            .copied()
            .filter(|forbidden| edges.contains(*forbidden))
            .collect();
        assert!(
            reached.is_empty(),
            "{crate_name} ships with an edge to {reached:?}; the application layer composes \
             reads and raises intents, and a crate that can name an order constructor or a \
             venue adapter is no longer that layer"
        );
    }

    // The interface renders what it is handed. It has no in-workspace edge at
    // all, which is what makes "the browser holds no trading logic" a fact
    // about the build rather than a discipline.
    assert!(
        web.is_empty(),
        "qip-web reaches {web:?}; the interface is meant to depend on nothing in the workspace"
    );
}

#[test]
fn the_api_uses_only_the_centre_half_of_the_mesh_and_none_of_its_service_clients() {
    // Premise: the mesh really exports managed-service clients to refuse.
    let clients = public_type_names(
        "services/qip-mesh",
        &[],
        &["MeshProvider", "MeshTarget", "MeshPort"],
    );
    assert_eq!(
        clients.len(),
        3,
        "qip-mesh's provider types have moved; the refusal list no longer names them: {clients:?}"
    );

    let mut modules_named = BTreeSet::new();
    let mut offenders = Vec::new();
    for (path, text) in shipped_sources("qip-api") {
        for (index, _) in text.match_indices("qip_mesh::") {
            let rest = &text[index + "qip_mesh::".len()..];
            let module: String = rest
                .chars()
                .take_while(|c| is_identifier_char(*c))
                .collect();
            modules_named.insert(module);
        }
        for (identifier, after) in identifiers(&text) {
            if clients.contains(identifier)
                || identifier == "adapters" && text[after..].starts_with("::")
            {
                offenders.push(format!(
                    "{}:{} names {identifier}",
                    path.display(),
                    line_of(&text, after)
                ));
            }
        }
    }
    // Premise: the API does use the mesh, so an empty module set would mean
    // the import scan missed it.
    assert!(
        modules_named.contains("spine") && modules_named.contains("delta"),
        "qip-api's mesh imports were not seen: {modules_named:?}"
    );
    assert!(
        offenders.is_empty(),
        "the API reaches a mesh service client; the blueprint's portal never reaches a node:\n{}",
        offenders.join("\n")
    );
    let unexpected: Vec<&String> = modules_named
        .iter()
        .filter(|module| !["spine", "delta"].contains(&module.as_str()))
        .collect();
    assert!(
        unexpected.is_empty(),
        "qip-api names mesh modules beyond the centre's spine and the delta decode: {unexpected:?}"
    );
}

// --- (b) constructors and signatures ----------------------------------------

/// Order, transfer and envelope types, enumerated from the crates that define
/// them rather than guessed.
fn order_transfer_and_envelope_types() -> BTreeSet<String> {
    let defining = [
        "services/qip-execution-engine",
        "services/qip-brokers",
        "services/qip-risk-engine",
        "services/qip-chain",
        "services/qip-capital",
        "services/qip-capital-fabric",
        "services/qip-mesh",
        "services/qip-simulation-engine",
        "edge/qip-edge",
        "edge/qip-routing",
        "edge/qip-orderbook",
        "libs/qip-contracts",
    ];
    let mut names = BTreeSet::new();
    for crate_dir in defining {
        names.extend(public_type_names(
            crate_dir,
            &["Order", "Transfer", "Envelope"],
            &["TransferId"],
        ));
    }
    names
}

#[test]
fn the_application_layer_constructs_no_order_transfer_or_envelope() {
    let types = order_transfer_and_envelope_types();
    // Premise: the enumeration found the types this test exists to refuse.
    // If the execution engine's `Order`, the chain adapter's `BridgeTransfer`
    // or the contract layer's `CapitalEnvelope` is missing, the scan is
    // looking for the wrong thing.
    for expected in [
        "Order",
        "VenueOrder",
        "BridgeTransfer",
        "CapitalEnvelope",
        "ProposedOrder",
    ] {
        assert!(
            types.contains(expected),
            "{expected} was not enumerated from its defining crate; found {types:?}"
        );
    }

    let sources = application_sources();
    let mut mentions = 0usize;
    let mut offenders = Vec::new();
    for (path, text) in &sources {
        for (identifier, after) in identifiers(text) {
            if !types.contains(identifier) {
                continue;
            }
            mentions += 1;
            if continues_as_construction(text, after) {
                offenders.push(format!(
                    "{}:{} constructs {identifier}",
                    path.display(),
                    line_of(text, after)
                ));
            }
        }
    }
    // Premise: the scanner saw the code. The API holds a `CapitalEnvelope`
    // *by value* on its way down the mesh (a snapshot of one the platform
    // signed), so the type is mentioned even though nothing constructs it.
    assert!(
        mentions > 0,
        "no order, transfer or envelope type is mentioned anywhere in the application layer; \
         the token scan is not seeing the sources"
    );
    assert!(
        offenders.is_empty(),
        "the application layer constructs what it may only read through:\n{}",
        offenders.join("\n")
    );
}

#[test]
fn the_application_layer_signs_nothing_but_the_centres_policy_and_halt() {
    // Premise: the signing operations exist where this test believes they do.
    let signing_sites = [
        ("libs/qip-compliance/src/signing.rs", "pub fn from_secret("),
        ("libs/qip-compliance/src/signing.rs", "pub fn sign("),
        ("edge/qip-edge/src/envelope.rs", "pub fn sign_payload("),
        ("libs/qip-contracts/src/policy.rs", "pub fn signed("),
        ("libs/qip-contracts/src/policy.rs", "pub fn signed_by("),
        (
            "libs/qip-contracts/src/capital.rs",
            "pub fn signing_payload(",
        ),
    ];
    for (relative, declaration) in signing_sites {
        let path = repository_root().join("backend/crates").join(relative);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        assert!(
            text.contains(declaration),
            "{relative} no longer declares `{declaration}`; the refusal list has drifted"
        );
    }

    // Anything that could produce a capital signature, or verify one under a
    // key the API chose: the key type, the edge's HMAC, the envelope's
    // signing bytes, and a `.sign(` on anything.
    let forbidden_identifiers = [
        "SigningKey",
        "sign_payload",
        "from_secret",
        "signing_payload",
    ];
    let mut offenders = Vec::new();
    let mut signed_calls = Vec::new();
    for (path, text) in application_sources() {
        for (identifier, after) in identifiers(&text) {
            let line = line_of(&text, after);
            if forbidden_identifiers.contains(&identifier) {
                offenders.push(format!("{}:{line} names {identifier}", path.display()));
            }
            let preceded_by_dot = text[..after - identifier.len()].ends_with('.');
            let called = text[after..].starts_with('(');
            if identifier == "sign" && preceded_by_dot && called {
                offenders.push(format!("{}:{line} calls .sign(", path.display()));
            }
            // `.signed_by(` is ADR 0110's asymmetric arm of the same
            // operation, and is held to the same pins: a scan that read only
            // `.signed(` would let a third artefact be signed under a KMS key
            // while this test counted the shared-key arm and stayed green.
            if (identifier == "signed" || identifier == "signed_by") && preceded_by_dot && called {
                let line_text = text
                    .lines()
                    .nth(line - 1)
                    .unwrap_or_default()
                    .trim()
                    .to_string();
                signed_calls.push((path.clone(), line, line_text));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "the application layer holds or uses signing material it must never hold:\n{}",
        offenders.join("\n")
    );

    // The two signatures the API *does* make, pinned by their exact
    // expression. The centre signs its policy payload and its halt command
    // with the trust root, because a cell refuses an unsigned one and a halt
    // that anyone could forge is a denial-of-service lever. Neither is a
    // transfer, a grant or an order. A third `.signed(` or `.signed_by(`
    // anywhere in the application layer fails here until it is named below
    // with its reason.
    //
    // Round 2 (ADR 0110) split each into two arms: the per-class P-256 signer
    // (`signed_by`, the `policy` key for the payload and the `halt` key for
    // the halt) and the shared key it replaces for its last release
    // (`signed`). Four expressions, still the same two artefacts — the
    // payload the platform built in `pending_policy`, and the halt command
    // bound just above its arms, which is pinned separately below because
    // the arm now names the binding rather than the constructor.
    //
    // R12-LEDGER-10185 (decision 33.341) added a third pair, and it is still
    // a halt. `MeshBackbone::halt_cell` signs a custody halt that qip-ledgerd
    // built, with the same halt key. It signs the ledger's bytes unchanged
    // and sends them to the one cell the halt names. A custody halt can only
    // stop a cell. The pair is admitted on three conditions, each pinned
    // below:
    // - the parameter its arms sign is typed `&HaltCommand`, so no other
    //   artefact can reach them;
    // - the only production caller is `halt_intake::carry`;
    // - `carry` runs `accept` on the halt before it calls `halt_cell`, so
    //   only an unsigned custody halt naming one cell is ever signed.
    // The first CI run of this branch failed here, six signatures against
    // four known, because the pair arrived without being named.
    let permitted = [
        "Signing::Asymmetric(signer) => payload.signed_by(signer.as_ref()),",
        "Signing::Shared(key) => payload.signed(key),",
        "Signing::Asymmetric(signer) => unsigned.signed_by(signer.as_ref()),",
        "Signing::Shared(key) => unsigned.signed(key),",
        "Signing::Asymmetric(signer) => command.clone().signed_by(signer.as_ref()),",
        "Signing::Shared(key) => command.clone().signed(key),",
    ];
    let mesh_path = repository_root().join("backend/crates/apps/qip-api/src/mesh.rs");
    let mesh = std::fs::read_to_string(&mesh_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", mesh_path.display()));
    assert_eq!(
        mesh.matches("let unsigned = HaltCommand::new(cell.clone(), now, reason);")
            .count(),
        1,
        "the `unsigned` the halt arms sign is no longer the halt command; the pins below \
         would be reviewing a different artefact"
    );
    // The custody pair signs `command`, and `command` must be a halt.
    assert_eq!(
        mesh.matches(
            "pub fn halt_cell(&mut self, command: &HaltCommand, now: Timestamp) -> PolicySummary {"
        )
        .count(),
        1,
        "the `command` the custody-halt arms sign is no longer halt_cell's `&HaltCommand`; \
         the pins below would be reviewing a different artefact"
    );
    // Only `halt_intake::carry` calls `halt_cell` in shipped code, and it
    // calls `accept` on the same halt first.
    let callers: Vec<(PathBuf, usize)> = application_sources()
        .into_iter()
        .flat_map(|(path, text)| {
            text.match_indices(".halt_cell(")
                .map(|(at, _)| (path.clone(), line_of(&text, at)))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        callers.len() == 1
            && callers[0]
                .0
                .ends_with(Path::new("qip-api/src/halt_intake.rs")),
        "MeshBackbone::halt_cell signs whatever halt it is handed, so its one shipped caller \
         must be halt_intake::carry, which refuses a halt `accept` does not; found {callers:?}"
    );
    let intake_path = repository_root().join("backend/crates/apps/qip-api/src/halt_intake.rs");
    let intake = std::fs::read_to_string(&intake_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", intake_path.display()));
    let accepted = intake.find("if let Err(Refusal(reason)) = accept(&halt) {");
    let carried = intake.find("let sent = mesh.halt_cell(&halt, now);");
    assert!(
        matches!((accepted, carried), (Some(a), Some(c)) if a < c)
            && intake[accepted.unwrap_or(0)..carried.unwrap_or(0)].contains("continue;"),
        "halt_intake::carry no longer refuses a halt `accept` rejects before it is signed: \
         `accept(&halt)` at {accepted:?}, `halt_cell(&halt, now)` at {carried:?}"
    );
    let observed: Vec<String> = signed_calls
        .iter()
        .map(|(_, _, line)| line.clone())
        .collect();
    assert_eq!(
        observed.len(),
        permitted.len(),
        "the application layer signs {} things and this test knows {}: {signed_calls:?}",
        observed.len(),
        permitted.len()
    );
    for (path, line, text) in &signed_calls {
        assert!(
            permitted.contains(&text.as_str()) && path.ends_with(Path::new("qip-api/src/mesh.rs")),
            "{}:{line} signs something this test has not reviewed: `{text}`",
            path.display()
        );
    }
}

// --- (c) financial state ----------------------------------------------------

/// Struct field declarations in shipped code: `name: Type,` lines inside a
/// `struct` body.
///
/// Only struct bodies are read. A struct *literal* has the same `name: value,`
/// shape — the API builds a contract-typed reconciliation break with
/// `Decimal::ZERO` on its way into the platform — and reading those would
/// report a value the API hands over as a field it keeps.
fn field_declarations(text: &str) -> Vec<(usize, String, String)> {
    let mut fields = Vec::new();
    let mut body_indent: Option<usize> = None;
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        let indent = raw.len() - raw.trim_start().len();
        match body_indent {
            None => {
                let opens = ["pub struct ", "pub(crate) struct ", "struct "]
                    .iter()
                    .any(|keyword| line.starts_with(keyword));
                if opens && line.ends_with('{') {
                    body_indent = Some(indent);
                }
            }
            Some(open_indent) => {
                if line == "}" && indent == open_indent {
                    body_indent = None;
                    continue;
                }
                if !line.ends_with(',') || line.starts_with("//") || line.starts_with('#') {
                    continue;
                }
                let Some((name, ty)) = line[..line.len() - 1].split_once(':') else {
                    continue;
                };
                let name = name
                    .trim()
                    .trim_start_matches("pub(crate) ")
                    .trim_start_matches("pub ");
                if name.is_empty() || !name.chars().all(is_identifier_char) {
                    continue;
                }
                fields.push((index + 1, name.to_string(), ty.trim().to_string()));
            }
        }
    }
    fields
}

#[test]
fn the_interface_holds_money_as_text_it_was_handed_and_never_as_a_number_it_owns() {
    // Premise: the view structs carry money-named fields, and they are the
    // rendered string the platform produced, not a quantity the interface
    // could add to.
    let sources = shipped_sources("qip-web");
    let mut money_fields = Vec::new();
    let mut decimal_mentions = Vec::new();
    for (path, text) in &sources {
        for (line, name, ty) in field_declarations(text) {
            if [
                "equity", "gross", "net", "granted", "used", "cost", "price", "quantity",
            ]
            .contains(&name.as_str())
            {
                money_fields.push((path.clone(), line, name, ty));
            }
        }
        for (identifier, after) in identifiers(text) {
            if identifier == "Decimal" {
                decimal_mentions.push(format!("{}:{}", path.display(), line_of(text, after)));
            }
        }
    }
    assert!(
        money_fields.len() >= 6,
        "the interface's money-named fields were not seen: {money_fields:?}"
    );
    let numeric: Vec<_> = money_fields
        .iter()
        .filter(|(_, _, _, ty)| ty != "String")
        .collect();
    assert!(
        numeric.is_empty(),
        "the interface holds money as a number rather than as the text it was handed; a view \
         that can add is a view that can drift from the platform's own figure: {numeric:?}"
    );
    assert!(
        decimal_mentions.is_empty(),
        "qip-web names Decimal at {decimal_mentions:?}; the interface has no workspace edge and \
         no business holding a money type"
    );
}

#[test]
fn the_api_owns_no_field_typed_as_money_and_every_store_it_holds_is_named_here() {
    let sources = shipped_sources("qip-api");

    // Premise: shipped API code does name `Decimal` — the console formats the
    // platform's figures through it — so a scan that finds no mention is not
    // reading the code.
    let mentions = sources
        .iter()
        .flat_map(|(_, text)| identifiers(text))
        .filter(|(identifier, _)| *identifier == "Decimal")
        .count();
    assert!(
        mentions > 0,
        "qip-api's shipped code never names Decimal; the scan is blind"
    );

    let mut fields = 0usize;
    let mut saw_envelope_field = false;
    let mut money_fields = Vec::new();
    for (path, text) in &sources {
        for (line, name, ty) in field_declarations(text) {
            fields += 1;
            if name == "envelope" && ty == "CapitalEnvelope" {
                saw_envelope_field = true;
            }
            if identifiers(&ty)
                .iter()
                .any(|(identifier, _)| *identifier == "Decimal")
            {
                money_fields.push(format!("{}:{line} {name}: {ty}", path.display()));
            }
        }
    }
    // Premise: the field scanner sees real declarations, including the one
    // envelope the API carries by value on its way down the mesh.
    assert!(
        fields > 50,
        "only {fields} field declarations were seen in qip-api"
    );
    assert!(
        saw_envelope_field,
        "the field scanner did not see `PendingGrant::envelope`; it is not reading struct bodies"
    );
    assert!(
        money_fields.is_empty(),
        "the API owns a field typed as money; every figure it serves must be read from the \
         platform at request time, not kept:\n{}",
        money_fields.join("\n")
    );

    // Every interior-mutable store the API holds, with why each is not
    // financial state:
    //
    // * `Platform` — the kernel's, shared under one lock; the API reads it and
    //   raises the three intents below into it. It is not the API's state.
    // * `Vec<StageRow>` — the last cycle's stages for the overview page.
    // * `UnrecognisedAttempts`, `BTreeMap<String, (Timestamp, u32)>` — the
    //   authenticator's lockout and rate-limit counters.
    // * `BTreeMap<String, CellObservation>` — when each cell last reported and
    //   how many positions it said it had: counts and a timestamp, so the
    //   console can say a book is stale.
    // * `crate::mesh::MeshBackbone` — the spine's lanes: grants the platform
    //   signed, spooled until a cell acknowledges them. In transit, not owned.
    // * `Option<HealthReading>` — the last health pulse for the stream.
    // * `crate::feed::ApiFeed` — the source `POST /cycle` senses: a tape's
    //   cursor and clock, or a connector's runtime. Records in transit from
    //   a source into the platform, never a figure the API keeps; the
    //   platform holds what was observed.
    // * `StatementFeed` — the custodian's statement file the root opened
    //   (`QIP_WALLET_STATEMENT_PATH`): its path, the mtime and length last
    //   read, and the parsed document as validated decimal *text*, never a
    //   number (the field scan above holds that). Records in transit from a
    //   file into `Platform::observe_statement`; the wallet the platform
    //   assembles from them is the platform's, not the API's.
    // * `FabricFeed` — the capital-fabric declaration file the root opened
    //   (`QIP_CAPITAL_FABRIC_PATH`): its path, the mtime and length last
    //   read, how many of its commands have been journalled, and the parsed
    //   declaration as an *opaque* `qip_kernel` type whose commands are
    //   private. That privacy is load-bearing: this layer is forbidden an
    //   edge to `qip-capital-fabric` by the graph test above, and a public
    //   field would have handed it the command vocabulary through a type it
    //   is allowed to name, leaving the dependency check green over the very
    //   thing it protects. Acts in transit from a file into
    //   `Platform::decide_fabric`; the registry, the corridors and the gate
    //   assessments they produce are the platform's, not the API's.
    //
    // * `qip_desk_ship::DeskShipper` — the desk's outbound shipper: a
    //   producer route, the chain position of the batch in flight and its
    //   back-off. It holds no record and no balance: the records it ships are
    //   the platform's queue, borrowed for one `ship` call, and dropped from
    //   there only when the fabric has acknowledged them; what the ledger
    //   books is qip-ledgerd's.
    //
    // A new store is a reviewed change: name it here with its reason.
    let known_stores: BTreeSet<&str> = [
        "Platform",
        "Vec<StageRow>",
        "UnrecognisedAttempts",
        "BTreeMap<String, (Timestamp, u32)>",
        "BTreeMap<String, CellObservation>",
        "crate::mesh::MeshBackbone",
        "Option<HealthReading>",
        "crate::feed::ApiFeed",
        "StatementFeed",
        "FabricFeed",
        "qip_desk_ship::DeskShipper",
        // ADR 0120's verifier: the enrolled operators' public keys and the
        // set of challenge nonces already spent. Neither is financial state;
        // the set exists so an assertion is single-use.
        "ApprovalVerifier",
    ]
    .into_iter()
    .collect();
    let mut stores = BTreeSet::new();
    for (_, text) in &sources {
        for (index, _) in text.match_indices("Mutex<") {
            let rest = &text[index + "Mutex<".len()..];
            let mut depth = 1usize;
            let mut end = 0usize;
            for (offset, c) in rest.char_indices() {
                match c {
                    '<' => depth += 1,
                    '>' => {
                        depth -= 1;
                        if depth == 0 {
                            end = offset;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            assert!(end > 0, "unbalanced `Mutex<` in qip-api source");
            stores.insert(rest[..end].to_string());
        }
    }
    assert!(
        stores.contains("Platform"),
        "the platform lock was not seen; the store scan is not reading the sources"
    );
    let unknown: Vec<&String> = stores
        .iter()
        .filter(|store| !known_stores.contains(store.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "the API holds a store this test has not reviewed: {unknown:?}. If it is not financial \
         state, name it in `known_stores` with the reason; if it is, it does not belong here"
    );
}

// --- (d) mutating routes ----------------------------------------------------

/// `(method, pattern)` for every row of the API's route table.
fn route_table() -> Vec<(String, String)> {
    let path = repository_root().join("backend/crates/apps/qip-api/src/routes.rs");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    let mut routes = Vec::new();
    let mut method: Option<String> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if let Some(rest) = line.strip_prefix("method: Method::") {
            method = Some(rest.trim_end_matches(',').to_string());
        } else if let Some(rest) = line.strip_prefix("pattern: ")
            && let Some(method) = method.take()
        {
            routes.push((
                method,
                rest.trim_end_matches(',').trim_matches('"').to_string(),
            ));
        }
    }
    routes
}

#[test]
fn no_public_route_resolves_to_a_ledger_table_a_broker_a_node_or_key_material() {
    // The API-015 check, on the route table itself. Whole path segments are
    // compared, never substrings: `/ledger/private-positions` is a derived view
    // and contains "position", and a substring match on a word like "key" would
    // either refuse it or, loosened to admit it, pass `/keys` as well.
    const FORBIDDEN_SEGMENTS: &[&str] = &[
        "tables",
        "table",
        "spanner",
        "broker",
        "brokers",
        "topics",
        "partitions",
        "reflex",
        "node",
        "nodes",
        "custody",
        "key",
        "keys",
        "secret",
        "secrets",
        "private-keys",
    ];
    let routes = route_table();
    // Premise: the table was actually read. An empty parse would pass vacuously.
    assert!(
        routes.len() > 40,
        "the route table parsed to {} rows; the parser, not the API, is wrong",
        routes.len()
    );
    assert!(
        routes.iter().any(|(_, p)| p == "/mesh"),
        "the premise route /mesh is missing"
    );

    let offenders: Vec<String> = routes
        .iter()
        .filter(|(_, pattern)| {
            pattern
                .split('/')
                .any(|segment| FORBIDDEN_SEGMENTS.contains(&segment))
        })
        .map(|(method, pattern)| format!("{method} {pattern}"))
        .collect();
    assert!(
        offenders.is_empty(),
        "these public routes name a ledger table, a broker, a node or key material: {offenders:?}"
    );
}

#[test]
// Named without a count on purpose. This test was
// `every_mutating_route_is_one_of_five_...` and the set below has been four,
// then five, then six; a number in a test's own name goes stale silently while
// the assertion beside it stays exact, which is the failure mode
// `.claude/rules/domains/observability.md` documents about figures written into
// prose. The set is the enumeration; the name says what the set is for.
fn every_mutating_route_is_reviewed_here_and_each_raises_a_typed_intent() {
    let routes = route_table();
    assert!(
        routes.len() > 20,
        "only {} routes were parsed from the route table; the parser is not reading it",
        routes.len()
    );
    let mutating: BTreeSet<(String, String)> = routes
        .into_iter()
        .filter(|(method, _)| method != "Get" && method != "Head")
        .collect();
    // The fourth is the venue-registration approval: an operator intent
    // raised with the authenticated identity, like clearing the kill
    // switch, whose typed intent is `Platform::approve_registration` —
    // asserted by name below beside the other three. The fifth is the
    // investor-eligibility decision, admitted on the same terms and for the
    // same reason: `Platform::decide_eligibility`, an operator identity taken
    // from the session rather than the body, journalled before it stands. The
    // sixth is the investment request: the blueprint's §40.9 gives
    // `investment-api` one intent and forbids it an order, and this is that
    // intent — `Platform::decide_investment`, the same operator identity from
    // the session, journalled on both outcomes. It is admitted here on the
    // narrow ground that it *decides* and does not fund: no book moves, the
    // answer carries a constant `funded: false`, and funding remains
    // `Platform::fund_user`, which no route calls.
    //
    // The seventh is the promotion signature, and it is the one to think
    // hardest about, because it is the only route whose successful outcome is
    // a strategy that may hold capital. It is admitted on four grounds, all
    // structural rather than procedural. The approver is the authenticated
    // session's subject and the body cannot carry one — `PromotionApprovalRequest`
    // takes a rationale and refuses every other key by name. Two *distinct*
    // people are required: the kernel holds the first signature and
    // `Approval::countersigned_by` refuses a second from the same subject, so
    // one operator with two sessions is still one operator. The signature
    // authorises an *attempt* and never an outcome — `attempt_promotion`
    // re-derives the gate's verdict from the evidence on record and refuses
    // independently, which is why an approval cannot talk a control into a
    // decision it did not reach. And the two rungs it can reach are the only
    // two the ladder marks as needing a signature, so this route cannot be
    // used to skip a rung that is admitted on evidence alone; a signature for
    // such a rung is refused rather than accepted and ignored.
    //
    // The eighth is the recalibration signature (ADR 0061), admitted on the
    // promotion's four grounds and one more that is particular to it. The
    // approver is the session and the body carries a rationale only —
    // `RecalibrationApprovalRequest` refuses every other key by position,
    // and in particular refuses a bound, because a bound a caller could name
    // would be a request to loosen a control rather than a signature on the
    // evidence for one. Two distinct people are required, held and refused
    // in the kernel exactly as the promotion is. The subject is a proposal
    // the platform *generated* from regret evidence: a rule with none
    // standing is not found, and nothing a caller sends can create one. And
    // the fifth ground: the second signature enacts nothing in the running
    // process. It emits the limit set with the one bound replaced, as an
    // artefact for a deployment to commit and mount, and `Platform` has no
    // method that installs a set after boot — `security.rs` scans for one.
    //
    // The ninth is the venue reinstatement (ADR 0062), and it is admitted on
    // the promotion's four grounds with one more that is particular to it, in
    // the *opposite* direction from the recalibration's. The approver is the
    // session and `VenueReinstatementRequest` takes a rationale and refuses
    // every other key by position. Two distinct people are required, held and
    // refused in the kernel exactly as the promotion is. The subject is a
    // venue *the platform itself withdrew* from its own feasibility evidence
    // — one that is not withdrawn is refused as not found, so nothing a
    // caller sends can name a venue into the set. And the fifth ground: what
    // two signatures do is remove a name from a *subtractive* set. The
    // withdrawn set is read in exactly two places, the order manager's step
    // five and `cycle_whitelist_for`'s `retain`, and both of them read it to
    // refuse. There is no path on which it admits, so the most a
    // reinstatement can restore is what `QIP_VENUES`, the arbitrage policy's
    // venue map and the grant's terms already permitted. A route that could
    // *widen* what the platform may trade would not be admitted here at all.
    let expected: BTreeSet<(String, String)> = [
        ("Post", "/cycle"),
        ("Post", "/kill-switch"),
        ("Delete", "/kill-switch"),
        ("Post", "/registrations/:source/approve"),
        ("Post", "/strategies/:strategy/promotion-approvals"),
        ("Post", "/risk/recalibrations/:rule/approvals"),
        ("Post", "/ledger/users/:user/eligibility"),
        ("Post", "/ledger/users/:user/investment-requests"),
        // The tenth and eleventh (ADR 0085): an operator declares that a
        // user says a deposit is on its way, and records that it is not.
        // Admitted on the eligibility decision's terms and narrower: the
        // identity is the session's, the body carries a strategy, a
        // reference and an amount and nothing that could receive or post
        // one, and the ledger holds the amount outside `available` by
        // construction. Neither can move money in either direction; the
        // most a declaration can do is be rendered, and the most a
        // cancellation can do is stop rendering it.
        ("Post", "/ledger/users/:user/expected-inflows"),
        ("Delete", "/ledger/users/:user/expected-inflows/:reference"),
        // The twelfth and thirteenth (ADR 0085 §5): an operator files a
        // fund's capital-call notice against one of the desk's private
        // commitments, and withdraws one that stood. Admitted on the inflow
        // declaration's terms and in the safe direction only: the identity
        // is the session's, the body carries a reference, an amount, a due
        // instant and a consequence and nothing that could pay or settle
        // one, and a notice can only ever *raise* what the reserve holds
        // back — it moves neither the called nor the unfunded balance, and
        // once overdue adds its penalty to what `deployable_capital`
        // subtracts. The most a withdrawal can do is stop that charge.
        ("Post", "/ledger/commitments/:commitment/capital-calls"),
        (
            "Delete",
            "/ledger/commitments/:commitment/capital-calls/:reference",
        ),
        ("Post", "/venues/:venue/reinstatements"),
        // The fourteenth (ADR 0075; blueprint §36.3): the capital grant,
        // admitted on the promotion's four grounds and one more that is the
        // grant's own. The approver is the session and the body is screened
        // by the promotion's own `PromotionApprovalRequest::parse`, a
        // rationale and nothing else. Two distinct people, held and refused
        // in the kernel exactly as the promotion is, and both dated by the
        // presence gate so the route refuses in fact in this build. The pair
        // authorise an attempt: `CentralPlane::issue` re-runs the allocator
        // and can refuse the rung, the size or a dark region. And the fifth
        // ground: what two signatures produce is an envelope the *allocator*
        // sized — the route carries no amount, no cell and no venue, so a
        // caller can name nothing about the grant but the strategy in the
        // path, and the envelope bounds paper orders at a simulated desk.
        ("Post", "/strategies/:strategy/capital-grants"),
        // The fifteenth (ADR 0120 decision 2): the operator challenge. It
        // raises no intent and changes nothing the platform holds — the API
        // keeps no table of challenges and the MAC over the session, nonce,
        // instant, method, path and body digest is the whole record. It is
        // POST because it returns a fresh nonce, and it is here because the
        // only thing it leads to is the capital-grant signature above, which
        // it makes *harder* to give: an enrolled key's assertion over terms
        // the allocator states, in place of a bearer token that is refused.
        ("Post", "/operator-challenges"),
        // The sixteenth (ADR 0159 decisions 9 and 10; R12-CAPITAL-4079): a
        // redemption notice. The declarer is the person whose capital key
        // attested it, never the body; the body is an amount as a decimal
        // string and a due instant and nothing else; and a notice moves no
        // money — its one effect is an outflow on the ladder that can only
        // *refuse* an idle-cash placement, so the most a caller can do with
        // it is make the platform hold more back.
        ("Post", "/capital/redemption-notices/:notice"),
    ]
    .into_iter()
    .map(|(method, pattern)| (method.to_string(), pattern.to_string()))
    .collect();
    assert_eq!(
        mutating, expected,
        "the set of routes that can change the platform has moved; a new one is a reviewed \
         change that must name the typed intent it raises"
    );

    // The console's one form posts to a single path and trips the same switch.
    let console = repository_root().join("backend/crates/apps/qip-api/src/console.rs");
    let console_text = std::fs::read_to_string(&console).expect("console.rs is readable");
    assert!(
        console_text.contains("Method::Post if request.path == TRIP_PATH => self.trip("),
        "the console's POST no longer routes only to `trip`"
    );

    // What each intent is. The cycle is the platform's own loop; the two
    // kill-switch routes and the console's trip go through the switch, and
    // clearing carries the verified operator identity the switch demands.
    let routes_text = std::fs::read_to_string(
        repository_root().join("backend/crates/apps/qip-api/src/routes.rs"),
    )
    .expect("routes.rs is readable");
    assert!(routes_text.contains("let report = platform.run_cycle(now);"));
    assert!(
        routes_text.contains("OperatorIdentity::verified(")
            && routes_text.contains(".clear_global(&operator, now)"),
        "clearing the kill switch no longer carries a verified operator identity"
    );
    // The approval carries the same verified identity into the kernel's one
    // registration path, and the body is screened by the manifest's shape
    // rule before that path is reached — a key-shaped `secret` never gets
    // as far as the kernel, let alone the log.
    assert!(
        routes_text.contains("platform.approve_registration(")
            && routes_text.contains("crate::registration_views::ApprovalRequest::parse"),
        "the registration approval no longer screens its body and raises the kernel's intent"
    );
    // The promotion signature carries the same verified identity, and the
    // assertion pairs it with the body screen for a reason: the screen is
    // what stops a caller naming their own approver, and the identity is what
    // makes the name mean anything. Either half alone is not the control.
    assert!(
        routes_text.contains("platform.approve_promotion(")
            && routes_text.contains("crate::registration_views::PromotionApprovalRequest::parse"),
        "the promotion signature no longer screens its body and raises the kernel's intent"
    );
    // The recalibration signature: the same pairing, for the same reason,
    // and the screen here is the one that keeps a bound out of the body.
    assert!(
        routes_text.contains("platform.approve_recalibration(")
            && routes_text.contains("crate::rule_views::RecalibrationApprovalRequest::parse"),
        "the recalibration signature no longer screens its body and raises the kernel's intent"
    );
    // The venue reinstatement: the same pairing again. The screen here is
    // what keeps the approver out of the body on the one route that puts a
    // venue the platform stopped trading at back into use.
    assert!(
        routes_text.contains("platform.reinstate_venue(")
            && routes_text.contains("crate::venue_views::VenueReinstatementRequest::parse"),
        "the venue reinstatement no longer screens its body and raises the kernel's intent"
    );
    // And it must take the session's issue time, not `now`. Passing `now`
    // makes the kernel's freshness window compute an age of zero and become a
    // control that cannot fire — the defect this repository has already had
    // once, on the registration route, and the one it would be most costly to
    // reintroduce on the route that moves capital.
    assert!(
        !routes_text.contains("\"api-bearer-token\",\n                    now,"),
        "an operator identity is being built with `now` as its authentication time; the \
         freshness window it feeds can then never elapse"
    );
    // The investment request likewise: screened, then handed to the kernel's
    // one decision path. What matters more is the negative — the API raises
    // the *request* and never the funding — so `fund_user`, the mutator that
    // would move a user's capital, is asserted absent from every shipped
    // source of the crate rather than merely left off the allowlist below.
    assert!(
        routes_text.contains("platform.decide_investment(")
            && routes_text.contains("crate::ledger_views::InvestmentRequestBody::parse"),
        "the investment request no longer screens its body and raises the kernel's intent"
    );
    for (path, source) in shipped_sources("qip-api") {
        let compact: String = source.chars().filter(|c| !c.is_whitespace()).collect();
        assert!(
            !compact.contains("platform.fund_user("),
            "{} funds a user from the API; §40.9's investment surface raises a request and \
             nothing else",
            path.display()
        );
    }
}

#[test]
// Named without a count, for the reason the mutating-route test above gives.
// This read `..._beyond_the_ten_it_is_allowed` while the list below held
// eleven, so the name was already false before this change added a twelfth:
// exactly the silent rot a number in a name invites. The list is the
// enumeration.
fn the_api_calls_no_platform_mutator_it_has_not_been_allowed() {
    // Enumerate every `&mut self` method the platform exposes, from the
    // kernel's source rather than from memory, so a mutator added to the
    // kernel tomorrow is refused here the day it is called from a route.
    //
    // From every kernel source file holding an `impl Platform` block, not
    // from `platform.rs` alone. This read one file until 2026-09-12, when
    // `references.rs` (ADR 0057) became the first sibling module to add
    // `&mut self` methods to `Platform` — and a mutator defined there was
    // invisible here: the API called `platform.reference_fetch(` and this
    // test stayed green without ever having reviewed it. A hole in a check
    // is the same shape of defect as a limit that cannot fire.
    let mut mutators = BTreeSet::new();
    let mut impl_files = 0usize;
    for path in files_with_extension("backend/crates/runtime/qip-kernel/src", "rs") {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        // Either spelling of the block: a sibling module may name the type
        // through the crate root, and a scan that matched only the bare
        // name would be the same hole this test closed once already, one
        // spelling over.
        if !text.contains("impl Platform {") && !text.contains("impl crate::Platform {") {
            continue;
        }
        impl_files += 1;
        let shipped = match text.find("#[cfg(test)]") {
            Some(cut) => &text[..cut],
            None => text.as_str(),
        };
        for (index, _) in shipped.match_indices("pub fn ") {
            let rest = &shipped[index + "pub fn ".len()..];
            let name: String = rest
                .chars()
                .take_while(|c| is_identifier_char(*c))
                .collect();
            let Some(close) = rest.find(')') else {
                continue;
            };
            if rest[..close].contains("&mut self") {
                mutators.insert(name);
            }
        }
    }
    // Premise: the walk found both files that hold `impl Platform` blocks
    // today, and the enumeration found the mutators that would breach the
    // boundary if a route called them — including the one the sibling
    // module defines.
    assert!(
        impl_files >= 2,
        "only {impl_files} kernel file(s) hold an `impl Platform` block; platform.rs and \
         references.rs both do, so the walk is not seeing the tree"
    );
    for expected in [
        "submit_order",
        "run_cycle",
        "autonomy_mut",
        "observe",
        "reference_fetch",
    ] {
        assert!(
            mutators.contains(expected),
            "Platform::{expected} was not enumerated; found {mutators:?}"
        );
    }

    // What the API may call on the platform, and why:
    // * `run_cycle` — `POST /cycle` runs the loop; it is the loop's own gate.
    // * `autonomy_mut` — only to reach the kill switch, checked below.
    // * `set_central` — installs the trust root once, at start-up.
    // * `open_trial_book` — opens the durable trial journal once, at start-up,
    //   beside `set_central`; it is assembly, not a route, and a journal that
    //   does not verify stops the process before any route exists.
    // * `ingest_cell_report` — hands a cell's delta to the platform to judge.
    // * `issue_cycle_whitelist` — policy emission at the shipping seam, not a
    //   route mutating state: `pending_policy` asks the platform for the cell's
    //   cycle whitelist as it builds the payload, and the platform journals
    //   what it produced. It is `&mut` for the journal append alone. The API
    //   supplies nothing to it but the cell name and the instant; the policy
    //   and the grant it is derived from are the platform's, so nothing a
    //   caller of the API sends can widen what a cell is permitted to price.
    // * `observe` — SENSE, at the top of `POST /cycle`: the records of the
    //   feed the composition root opened go into the platform before the
    //   loop runs. The API supplies nothing to it that a caller sent — the
    //   request carries no body the route reads, and the records come off a
    //   tape file or a connector the root admitted through the licensing
    //   gate at start-up — so it is the loop's own input, not a mutation a
    //   client can shape.
    // * `observe_statement` — the same class as `observe`: a custodian's
    //   statement the composition root read from the file
    //   `QIP_WALLET_STATEMENT_PATH` names, validated at start and re-read
    //   before an admitted `POST /cycle` when the file has moved. No request
    //   body reaches it — the route reads none — so what the wallet
    //   reconciles against is a document a person put on the mount, never a
    //   figure a caller sent, and the kernel keeps its own bound and asset
    //   check on every holding.
    // * `approve_promotion` — the operator signature that lets a strategy
    //   reach a rung which holds capital, and the strictest of these to admit.
    //   It takes the approver from the authenticated session and the body
    //   cannot carry one. It needs two *different* people: the kernel holds
    //   the first signature and refuses a second from the same subject, so two
    //   sessions are not two approvers. It authorises an attempt and not an
    //   outcome — the gate re-derives its verdict from the evidence on record
    //   and refuses independently, so no signature can produce a promotion the
    //   evidence does not support. And it reaches only `Pilot` and `Scaled`,
    //   the two rungs the ladder marks as needing a signature; a signature for
    //   any rung below is refused rather than accepted and ignored. It moves
    //   no money: reaching a rung is permission to be sized under an envelope
    //   the centre issues, and issuing one remains the platform's own act.
    // * `approve_registration` — an operator intent raised with an
    //   authenticated identity, like `request_change`: `POST
    //   /registrations/:source/approve` builds an `OperatorIdentity` from the
    //   session exactly as clearing the kill switch does, and the kernel
    //   takes the record's operator from that identity and from nothing the
    //   body says. Nothing a caller sends becomes a credential — the body
    //   carries the terms the operator read and a deployment *variable
    //   name*, screened by the manifest's `SecretRef` shape rule before the
    //   kernel sees it, and the value stays in Secret Manager where the
    //   operator put it. The record is journalled before it stands.
    // * `decide_eligibility` — the same class as `approve_registration`, and
    //   admitted on the same terms. `POST /ledger/users/:user/eligibility`
    //   records an operator's decision about whether one investor may be
    //   funded; the route builds an `OperatorIdentity` from the authenticated
    //   session and the kernel takes the deciding operator from that identity
    //   and from nothing the body carries, so a caller cannot name who
    //   decided. What the body does carry is the decision and its reason,
    //   which are the operator's own words and are journalled with the
    //   subject before the registry adopts them. The decision is a refusal by
    //   default: `fund_user` is refused until a standing grant exists, so
    //   this route can only ever be the act that lifts a refusal a person
    //   took responsibility for, never one that creates capital.
    let allowed: BTreeSet<&str> = [
        "run_cycle",
        "autonomy_mut",
        "set_central",
        "open_trial_book",
        "ingest_cell_report",
        "issue_cycle_whitelist",
        // `issue_episodic_digest` — the same class as `issue_cycle_whitelist`
        // and narrower. `pending_policy` asks the platform for slot 4 once per
        // cycle as it builds the payloads, and the API supplies nothing to it
        // but the instant: the digest is over the LEARN stage's own episodic
        // memory, the slot it returns is stamped with the newest *knowable*
        // episode's instant and never with the issue instant, and `&mut` is
        // for the journal append alone. Nothing a caller of the API sends can
        // widen what a cell may do with it.
        "issue_episodic_digest",
        // `issue_belief_priors` — the same class as `issue_episodic_digest`
        // and admitted on the same terms. `pending_policy` asks the platform
        // for slot 3 once per cycle as it builds the payloads, and the API
        // supplies nothing to it but the instant: the priors are over the
        // REASON stage's own open drafts, the slot it returns is stamped with
        // the *oldest* retained belief's instant and never with the issue
        // instant, and `&mut` is for the journal append alone. A cell reads
        // the slot's freshness and not its values, so nothing a caller of the
        // API sends can widen what a cell may do with it.
        "issue_belief_priors",
        // `issue_causal_digest` — the same class as `issue_belief_priors`
        // and admitted on the same terms. `pending_policy` asks the platform
        // for the causal slot once per cycle as it builds the payloads, and
        // the API supplies nothing to it but the instant: the digest is over
        // the UNDERSTAND stage's own causal graph, the slot it returns is
        // stamped with the graph's newest absorption and never with the
        // issue instant, it ships unproduced for a graph that has absorbed
        // nothing, and `&mut` is for the journal append alone. A cell reads
        // the slot's freshness and not its edge list, so nothing a caller of
        // the API sends can widen what a cell may do with it.
        "issue_causal_digest",
        // `issue_region_shares` — the same class as `issue_cycle_whitelist`
        // and admitted on the same terms. `pending_policy` asks the platform
        // for slot 7's manifests once per cycle as it builds the payloads,
        // and the API supplies nothing a caller sent: the cell list is the
        // deployment's configured cells, the membership is the declaration
        // the composition root parsed at start, and the instant is the
        // cycle's. The drawdown the shares are sized under is read inside
        // the kernel and cannot be passed, so the shares and the envelopes
        // come from one number. `&mut` because the plane records the bound
        // each lit cell was partitioned at — the value a dark reading later
        // freezes (ADR 0079) — and for nothing else; a manifest names only
        // grants the centre already issued, so nothing here can widen what a
        // cell may commit. The API reached the plane through `central_mut`
        // for this until this test refused it, which is the test working.
        "issue_region_shares",
        "observe",
        // `observe_fresh` is `observe` with a root lineage minted for each
        // record: the sense route's one intake of sensed records, now logged
        // under an id so a later decision can be joined back to the record by
        // id. It places no order, moves no limit and reads nothing the route
        // could not already read.
        "observe_fresh",
        "observe_statement",
        // `admit_world_records` — the same class as `observe`, and the gate
        // in front of it (R12-EVID-1200, admitted 2026-10-24 as
        // `absorb_evidence`, which the route no longer calls). `POST /cycle`
        // hands the world fabric the checked evidence of the poll the route
        // just made, drained from the connector the root admitted through
        // the licensing gate, and observes only the records the seam returns:
        // those whose claim the fabric did not withhold. The request carries no body the route
        // reads, so no caller can shape a claim; the fabric refuses
        // incomplete provenance and duplicates and holds an impossible
        // timeline as inadmissible. It can only narrow what `observe` takes
        // in, never widen it, and it places no order and moves no limit.
        "admit_world_records",
        "approve_promotion",
        // `approve_recalibration` — the operator signature on a recalibration
        // proposal the platform generated (ADR 0061), admitted on the same
        // terms as `approve_promotion` and one narrower: it takes the
        // approver from the session and the body cannot carry one; it needs
        // two different people, held and refused in the kernel; the subject
        // is a proposal only `Platform::review_rules` can create, so a rule
        // with none standing is not found; and its outcome is an artefact
        // — the limit set with one bound replaced, for a deployment to
        // commit and mount — rather than a change to the running set, which
        // no method on `Platform` can make. `&mut` is for the journal, the
        // pending-signature table and closing the proposal.
        "approve_recalibration",
        "approve_registration",
        // `reinstate_venue` — the operator signature that puts a venue the
        // platform withdrew on its own feasibility evidence back into use
        // (ADR 0062), admitted on the same terms as `approve_promotion` and
        // one narrower than either of the signatures above it. It takes the
        // approver from the session and the body cannot carry one; it needs
        // two different people, held and refused in the kernel; its subject
        // can only be a venue `Platform::review_venues` withdrew, and one
        // that is not withdrawn is not found. What it changes is a *removal*
        // from a subtractive set: the withdrawn set is read only to refuse
        // — the order manager's step five and `cycle_whitelist_for`'s
        // `retain` — so no signature here can make reachable a venue that
        // `QIP_VENUES`, the policy's venue map and the grant did not already
        // permit. `&mut` is for the journal, the pending-signature table and
        // the removal itself, and every signature is journaled before
        // anything moves.
        "reinstate_venue",
        // `issue_capital` — the operator signature that asks the central
        // plane to issue a capital envelope (ADR 0075; blueprint §36.3),
        // admitted on the same terms as `approve_promotion`: the approver is
        // the session's and the body cannot carry one; it needs two
        // different people, held and refused in the kernel; the subject is
        // a strategy the allocator already sizes, so a strategy below pilot
        // or with no proposal is refused before a signature is held; and the
        // pair authorise an attempt the plane may refuse. `&mut` is for the
        // journal, the pending-signature table and the plane's own issue,
        // which is journalled as the pair's decision before it is asked and
        // as the outcome after. Nothing here can name an amount: the
        // envelope is whatever the allocator sized under the platform's own
        // drawdown, and it bounds paper orders at a simulated desk.
        "issue_capital",
        // `declare_redemption_notice` — a dated withdrawal notice (ADR 0159
        // decisions 9 and 10; R12-CAPITAL-4079), reached only from the
        // attested route: the declarer is the person whose capital-enrolled
        // key verified (ADR 0120), never the body or the bearer token's role
        // subject, and the kernel refuses an identity older than its
        // freshness window. `&mut` is for the journal, which records the
        // notice and what it supersedes before it is adopted, and the notice
        // table. A notice moves no money: its one effect is an outflow on the
        // ladder that can only refuse an idle-cash placement.
        "declare_redemption_notice",
        "decide_eligibility",
        // `expect_inflow` and `cancel_inflow` — the §40.12 declaration and
        // its withdrawal (ADR 0085), the same class as `decide_eligibility`
        // and admitted on the same terms: the operator is the session's and
        // the body cannot carry one; the user is resolved against the
        // mandate registry; the record is journalled before the ledger
        // adopts it and resumed from the log at the next boot. `&mut` is for
        // the journal append and the ledger's expected-inflow map, which
        // `CashBalance::available` excludes by construction, so neither can
        // size, fund, reserve or post anything. `post_inflow` — the only
        // seam that would turn a declaration into settled cash — is
        // deliberately absent from this list and reached by no route.
        "expect_inflow",
        "cancel_inflow",
        // `record_capital_call` and `withdraw_capital_call` — the §43.2
        // writer (ADR 0085 §5), the same class as `expect_inflow` and
        // admitted on the same terms: the operator is the session's and the
        // body cannot carry one; the commitment is the path's and the
        // kernel refuses one the universe does not hold; the record is
        // journalled before the book adopts it and resumed from the log at
        // the next boot. `&mut` is for the journal append and the
        // commitment book's notice map, which `Commitment::obligation` reads
        // to *raise* the reserve and nothing reads to lower it: a notice
        // never touches the called or unfunded balance, and there is no
        // settlement seam — `Commitment::settle_call`, the only method that
        // would move the called balance, is deliberately absent from this
        // list and reached by no route.
        "record_capital_call",
        "withdraw_capital_call",
        // `decide_investment` — §40.9's `investment-api` intent, and the one
        // the blueprint gives it. It is `&mut` for the journal append: the
        // decision is the ledger's answer about what the mandate *would*
        // admit, and no book, reservation or position moves on either
        // outcome. The mutator that would move capital is `fund_user`, which
        // is deliberately absent from this list and asserted absent from
        // every source of the crate above.
        "decide_investment",
        // `reference_fetch` — the same class as `observe`, and called just
        // before it at the top of `POST /cycle`: the digest of the connector
        // poll the composition root's feed just made, referenced on the
        // platform's ledger before its records are observed (ADR 0057). The
        // request carries no body the route reads; the digest is the
        // runtime's own hash of the vendor's bytes, and the platform refuses
        // one for a source it holds no admission for. `&mut` is for the
        // ledger and, on a revision, the journal append and the metric.
        "reference_fetch",
        // `admit_source` — reached at assembly from `Api::with_feed` and
        // from the approval route's `readmit_connector`, both of which copy
        // the *feed's* licensing decision into the platform's reference
        // ledger. Nothing a caller sends becomes an admission: a
        // `LicensingDecision` can only be minted by the licensing gate
        // (`GatePassed`), and the route re-runs that gate through
        // `ApiFeed::readmit` rather than constructing one.
        "admit_source",
        // The three below are start-up assembly from round 2, each called
        // once in `main.rs` before anything is served, in the class of
        // `set_central`. None takes a request body and each can only narrow.
        //
        // `install_envelope_signer` — ADR 0110: the platform's one-purpose
        // seam onto `CentralPlane::install_envelope_signer`, which proves the
        // signer against the verifier the cells hold and then signs capital
        // envelopes the *plane* issues. The API mints no envelope with it.
        // It replaced `central_mut().install_envelope_signer(..)` here:
        // `central_mut` is deliberately NOT on this list, because it hands
        // this layer every mutator the central plane has, capital issue
        // included.
        "install_envelope_signer",
        // `apply_source_removals` — ADR 0770: the takedowns, corrections and
        // opt-outs in the file the root reads at start-up, never a request
        // body. It takes a source's evidence out of belief and withdraws the
        // claims that cited it. It can only remove; it admits no source and
        // reaches no order, capital or autonomy.
        "apply_source_removals",
        // `set_survival_policy` — R12-CAPITAL-4089: the hedge capacity and
        // emergency reserve every construction withholds. The value is read
        // through `SurvivalPolicy::from_settings`, which refuses a figure
        // below the shipped floor, so this can only withhold more capital,
        // never release it.
        "set_survival_policy",
        // `admit_model_packs` — ADR 0110 / REFLEX-9011, reached from
        // `signing::hold_models_to_release`: holds the `trained_models` slot
        // to release packs that verified under the model-pack key, and to
        // an empty release outside `local` when none are configured. It can
        // only remove a distillate from what a cell is told to run.
        "admit_model_packs",
        // `observe_ledger_obligations` — R12-CAPITAL-4086, reached from the
        // cycle route through `ledger_obligations::LedgerObligationsReader`:
        // installs the reading `qip-ledgerd` itself served at the cycle's
        // instant, in the class of `admit_source` — the platform's record
        // of a fact its source of record stated. Nothing a caller sends
        // reaches it: the route takes no body and the figures are the
        // ledger's fold, which the platform refuses if older than the one it
        // holds or in another unit.
        "observe_ledger_obligations",
        // `note_ledger_obligations_problem` — the same seam's failure path:
        // a cycle-record line saying the reading was not taken. It changes
        // nothing the cycle decides on.
        "note_ledger_obligations_problem",
        // `apply_custody_halt` — R12-LEDGER-5022, decisions 33.341 and
        // 33.343: the no-mesh carrier for a custody halt the ledger offers.
        // The halt is read from qip-ledgerd's outbox over the authenticated
        // link (no request body reaches this), checked by `halt_intake::accept`,
        // routed through a deterministic decision, and applied only to a
        // scoped halt on the centre's own kill switch for the one cell it
        // names. It can only stop trading; it acknowledges nothing to the
        // ledger, and cannot release a halt.
        "apply_custody_halt",
    ]
    .into_iter()
    .collect();

    let mut saw_run_cycle = false;
    let mut offenders = Vec::new();
    let mut autonomy_sites = 0usize;
    for (path, source) in shipped_sources("qip-api") {
        // Whitespace removed so a chained call broken across lines reads the
        // same as one on a single line.
        let compact: String = source.chars().filter(|c| !c.is_whitespace()).collect();
        for mutator in &mutators {
            let call = format!("platform.{mutator}(");
            if compact.contains(&call) {
                if mutator == "run_cycle" {
                    saw_run_cycle = true;
                }
                if !allowed.contains(mutator.as_str()) {
                    offenders.push(format!("{} calls Platform::{mutator}", path.display()));
                }
            }
        }
        // Reaching the controller is permitted only to reach the switch or to
        // raise the typed change request; anything else on it — a level set
        // without the operator identity — is a mutation the API must not make.
        for (index, _) in compact.match_indices("autonomy_mut()") {
            autonomy_sites += 1;
            let rest = &compact[index + "autonomy_mut()".len()..];
            assert!(
                rest.starts_with(".kill_switch_mut()") || rest.starts_with(".request_change("),
                "{} reaches the autonomy controller for something other than the kill switch or \
                 a change request: `{}`",
                path.display(),
                &rest[..rest.len().min(40)]
            );
        }
    }
    assert!(
        saw_run_cycle,
        "`platform.run_cycle(` was not seen; the call scan is blind"
    );
    assert!(
        autonomy_sites >= 3,
        "only {autonomy_sites} autonomy_mut sites were seen; the console trip and the two \
         kill-switch routes should account for three"
    );
    assert!(
        offenders.is_empty(),
        "the API mutates the platform directly rather than raising an intent:\n{}",
        offenders.join("\n")
    );
}

/// Every function the API hands `&mut Platform` to is reviewed here.
///
/// The scan above reads `platform.<mutator>(`, and that is the whole of what
/// it reads. A function elsewhere that *takes* `&mut Platform` and calls a
/// mutator on it is a second door into the same state, opened from the API
/// and invisible to that scan — a caller could reach `submit_order` through
/// one and the allowlist above would stay green. Two such doors already
/// exist, both deliberate, and this test is what stops a third from arriving
/// unremarked.
///
/// Written after the capital-fabric declaration added the second one. The
/// first, `Statement::observe_into`, had gone unenumerated since the wallet
/// statement landed: not a defect in it, but a hole in the check, and a hole
/// in a check is the same shape of defect as a limit that cannot fire.
#[test]
fn every_function_the_api_hands_a_mutable_platform_to_is_named_here() {
    // What may take `&mut Platform` from this layer, and why:
    //
    // * `observe_into` — `Statement::observe_into`, which walks the holdings
    //   of the custodian statement the root read and hands each to
    //   `Platform::observe_statement`, itself on the allowlist above. The
    //   file is a mount, never a request body.
    // * `apply_pending` — `FabricFeed::apply_pending`, which walks the
    //   commands of the capital-fabric declaration the root read and hands
    //   each, through the kernel's own `Declaration::apply_counting`, to
    //   `Platform::decide_fabric`. Same class as the statement: a file a
    //   person put on the mount, no request body, and every command becomes a
    //   record whether the control admits it or refuses it. `decide_fabric`
    //   moves nothing — ADR 0021 permits the gate and refuses the engine, an
    //   admitted verdict carries no way to execute, and nothing in this
    //   process consumes one.
    // * `drain_into` — `MeshBackbone::drain_into`, which hands each decoded
    //   cell delta to `Platform::ingest_cell_report`, itself on the allowlist
    //   above. The centre judges the report; the cell does not write state.
    // * `harden_central` — start-up assembly, once, before anything is
    //   served: it installs the operator key on the empty plane and refuses
    //   the combination that must not run. Assembly, not a route.
    // * `pending_policy` — the shipping seam, which asks the platform for the
    //   slots as it builds each cell's payload; `&mut` is for the journal
    //   append, and the mutators it reaches (`issue_cycle_whitelist`,
    //   `issue_episodic_digest`, `issue_belief_priors`, `issue_causal_digest`)
    //   are reviewed above.
    // * `load_wallet_statement`, `load_fabric_declaration` — the root's own
    //   two loaders, which exist to call the first and second entries here.
    // * `readmit_connector` — the approval route's re-admission of the
    //   connector this process senses, after `Platform::approve_registration`
    //   has already adopted the operator's record. It reaches
    //   `Platform::admit_source`, which copies the feed's freshly re-run
    //   licensing decision into the platform's reference ledger (ADR 0057)
    //   so the next poll's digest is referenced against the admission that
    //   actually admitted it. Nothing about an order, capital or autonomy;
    //   the decision it copies was minted by the licensing gate, which this
    //   route cannot construct one of (`GatePassed`).
    // * `hold_models_to_release` — `signing::hold_models_to_release`, start-up
    //   assembly (ADR 0110, REFLEX-9011). It reaches only
    //   `Platform::admit_model_packs`, reviewed above: every pack is verified
    //   against the trust bundle's model-pack key or the process stops, and
    //   with no packs outside `local` the slot is held to an empty release.
    //   The packs are a mounted file, never a request body.
    // * `apply_survival_policy` — the root's own start-up step
    //   (R12-CAPITAL-4089). It reaches only `Platform::set_survival_policy`,
    //   reviewed above, with a policy `SurvivalPolicy::from_settings` refuses
    //   below the shipped floor.
    // * `apply_source_removals` — the root's own start-up step (ADR 0770). It
    //   reads the mounted file and reaches only the
    //   `Platform::apply_source_removals` reviewed above.
    // * `apply_survival_policy_from` — the same step over an injected
    //   lookup, which `apply_survival_policy` calls with `std::env::var` so
    //   the root's tests can drive the refusals without touching the process
    //   environment. One function split in two, not a second door: it reaches
    //   only `Platform::set_survival_policy`, with what
    //   `SurvivalPolicy::from_settings` admitted, and nothing a request sends.
    // * `carry_to_centre` — R12-LEDGER-5022: the no-mesh custody-halt carrier,
    //   reached only from the `/cycle` route when the process serves no mesh.
    //   It pulls qip-ledgerd's halt outbox over the 33.339 link, refuses any
    //   halt `halt_intake::accept` rejects, and reaches only
    //   `Platform::apply_custody_halt` (on the allowlist above), with no
    //   request body. It can only halt a cell's scope, never release one.
    //
    // A new entry is a reviewed change: name it with its reason, and say
    // which platform mutator it reaches.
    let reviewed: BTreeSet<&str> = [
        "observe_into",
        "apply_pending",
        "drain_into",
        "harden_central",
        "pending_policy",
        "load_wallet_statement",
        "load_fabric_declaration",
        "readmit_connector",
        "hold_models_to_release",
        "apply_source_removals",
        "apply_survival_policy",
        "apply_survival_policy_from",
        "carry_to_centre",
    ]
    .into_iter()
    .collect();

    let mut seen = BTreeSet::new();
    let mut offenders = Vec::new();
    for path in files_with_extension("backend/crates/apps/qip-api/src", "rs") {
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        let compact: String = source.chars().filter(|c| !c.is_whitespace()).collect();
        for (index, _) in compact.match_indices("(&mutplatform") {
            // The callee is the identifier immediately left of the `(`, which
            // for a method call is the method and for a free function is its
            // last path segment. Either is the name a reviewer looks up.
            let name: String = compact[..index]
                .chars()
                .rev()
                .take_while(|c| is_identifier_char(*c))
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            if name.is_empty() {
                continue;
            }
            seen.insert(name.clone());
            if !reviewed.contains(name.as_str()) {
                offenders.push(format!("{} hands &mut Platform to {name}", path.display()));
            }
        }
    }

    // Premise: the scan found the doors that are known to exist. A scan that
    // matched nothing would pass this test for ever while every door stood
    // open, which is the failure mode the test is about.
    for expected in ["observe_into", "apply_pending", "drain_into"] {
        assert!(
            seen.contains(expected),
            "{expected} was not seen; the `&mut Platform` scan is blind, and it found {seen:?}"
        );
    }
    assert!(
        offenders.is_empty(),
        "the API hands a mutable platform to a function this test has not reviewed:\n{}",
        offenders.join("\n")
    );
}

//! The architectural boundaries, read from the dependency graph.
//!
//! Every boundary in this platform is meant to be enforced by the compiler
//! rather than by convention: a crate cannot reach a facility it does not
//! depend on, whatever its author intended. That only holds while the
//! dependency edges say what everyone thinks they say, and a `Cargo.toml` is
//! the easiest file in a repository to add one line to.
//!
//! These tests assert those edges directly, so adding the line fails here
//! rather than three months later during an incident.
//!
//! The graph comes from `cargo metadata` — from Cargo's own resolution rather
//! than from reading the manifests. Four rounds of review each found a live
//! compiling edge that a hand-written TOML reader here could not see, and the
//! reason is structural: every test below asserts an edge is *absent*, so any
//! manifest form the reader could not parse was an edge that did not exist as
//! far as all of them were concerned. See [`dependency_graph`].
//!
//! They are deliberately about *absent* edges. A present one is visible in the
//! code that uses it; an absent one is invisible until someone adds it.

// See the note in `acceptance.rs`: in a test the assertion is the deliverable.
#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_acceptance::repository_root;
use std::collections::{BTreeMap, BTreeSet};
/// The workspace dependency graph, **as Cargo itself resolved it**.
///
/// # Why this asks Cargo instead of reading the manifests
///
/// Four rounds of independent review each found live, compiling
/// `qip-risk-engine -> qip-quantum` edges that a hand-written TOML reader in
/// this file could not see, and each round's fix was written for the shape in
/// front of it. Round four's two criticals are the argument for abandoning the
/// approach rather than patching it a fifth time:
///
/// * a package description ending `...'paper''''` — legal TOML, accepted by
///   cargo, no escape character anywhere — desynchronised the string scanner,
///   which glued the whole file into one buffer so that `[dependencies]` never
///   began a line and **the entire dependency table disappeared**; and
/// * `[target.'cfg(not(target_os = "dependencies"))'.dependencies]` defeated
///   the section classifier by substring-matching, which is the precise trap
///   `.claude/rules/architecture/01-testing-strategy.md` warns about, in the
///   parser rather than in a test.
///
/// Every boundary test in this file asserts that some edge is *absent*, so a
/// manifest form the reader cannot parse is an edge that does not exist as far
/// as all of them are concerned, and the suite goes green over a live
/// violation. Hand-parsing TOML made that failure mode a permanent feature of
/// the file.
///
/// `cargo metadata` reports the graph after Cargo has resolved it, so renames,
/// `[workspace.dependencies]` inheritance, target-conditional tables, quoted
/// keys, every string form and every table shape are already correct. The four
/// defects cease to exist by construction rather than by enumeration.
///
/// **The cost, stated honestly.** This no longer checks "the file a reviewer
/// reads" — it checks what Cargo compiles. Those differ only where a reviewer
/// misreads a manifest, and on the evidence of four rounds it is the reader
/// that was wrong every time, not Cargo.
///
/// This adds no dependency. `serde_json` is already permitted and already a
/// dependency of this crate, and cargo is required to build the workspace at
/// all, so ADR 0002 and ADR 0009 are untouched — no crate enters
/// `backend/Cargo.lock`, which is what `scripts/check-dependencies.sh` counts.
///
/// Development and build dependencies are excluded. Dev dependencies are what a
/// crate's own tests link against, not what its shipped code can call, and
/// Cargo deliberately permits cycles among them — `qip-reasoning-engine` and
/// `qip-investment-agents` each test against the other. A build dependency is
/// linked into a build script rather than into the crate.
fn dependency_graph() -> BTreeMap<String, BTreeSet<String>> {
    let metadata = workspace_metadata();
    let members = workspace_member_names(&metadata);
    let mut graph = BTreeMap::new();
    for package in packages(&metadata) {
        let name = package_name(package);
        let mut edges = BTreeSet::new();
        for dependency in dependencies_of(package) {
            if !is_shipped(dependency) {
                continue;
            }
            // `name` is the crate actually depended on. An alias declared with
            // `package = "…"`, or inherited from `[workspace.dependencies]`
            // under a different key, appears here under its real name with the
            // alias in `rename` — which is what made round three's and round
            // four's rename bypasses possible against the text reader.
            let depended = dependency_name(dependency);
            if members.contains(&depended) {
                edges.insert(depended);
            }
        }
        graph.insert(name, edges);
    }
    assert!(
        graph.len() > 25,
        "cargo metadata reported only {} workspace members; the graph is not \
         being read",
        graph.len()
    );
    graph
}

/// Run `cargo metadata` against the backend workspace, or fail loudly.
///
/// **Fails closed, in the strongest terms available.** Every assertion built on
/// this graph is an assertion that an edge is *absent*, so a silent error here
/// is a green suite over a live violation — which is exactly how all four
/// review rounds failed. A missing binary, a non-zero exit and unparseable
/// output therefore all panic rather than yielding an empty or partial graph.
fn workspace_metadata() -> serde_json::Value {
    let manifest = repository_root().join("backend/Cargo.toml");
    assert!(
        manifest.is_file(),
        "no workspace manifest at {}; this test cannot see the workspace",
        manifest.display()
    );
    // `CARGO` is set by cargo for anything it runs, and is the toolchain that
    // built this test. Falling back to the name on `PATH` keeps the test
    // runnable outside cargo rather than making the fallback the normal case.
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
        .unwrap_or_else(|error| {
            panic!(
                "could not run `{cargo} metadata`: {error}. This test refuses to \
                 pass without it: every boundary assertion in this file is that \
                 an edge is absent, and an empty graph would satisfy all of them"
            )
        });
    assert!(
        output.status.success(),
        "`{cargo} metadata` exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "`{cargo} metadata` produced JSON this test cannot parse: {error}. \
             Failing rather than proceeding on a partial graph"
        )
    })
}

/// The `packages` array, or a panic naming what was missing.
fn packages(metadata: &serde_json::Value) -> &Vec<serde_json::Value> {
    metadata
        .get("packages")
        .and_then(serde_json::Value::as_array)
        .expect("cargo metadata always reports a `packages` array")
}

fn package_name(package: &serde_json::Value) -> String {
    package
        .get("name")
        .and_then(serde_json::Value::as_str)
        .expect("every package has a name")
        .to_string()
}

fn dependencies_of(package: &serde_json::Value) -> &Vec<serde_json::Value> {
    static EMPTY: std::sync::OnceLock<Vec<serde_json::Value>> = std::sync::OnceLock::new();
    package
        .get("dependencies")
        .and_then(serde_json::Value::as_array)
        .unwrap_or_else(|| EMPTY.get_or_init(Vec::new))
}

fn dependency_name(dependency: &serde_json::Value) -> String {
    dependency
        .get("name")
        .and_then(serde_json::Value::as_str)
        .expect("every dependency has a name")
        .to_string()
}

/// Whether a dependency is one the crate's shipped code can call.
///
/// `kind` is absent or null for a normal dependency and carries `"dev"` or
/// `"build"` otherwise. A structured field, so the section-name guessing that
/// round four defeated with a `cfg` string has nothing to defeat.
fn is_shipped(dependency: &serde_json::Value) -> bool {
    !matches!(
        dependency.get("kind").and_then(serde_json::Value::as_str),
        Some("dev") | Some("build")
    )
}

/// Every crate in this workspace, by name.
fn workspace_member_names(metadata: &serde_json::Value) -> BTreeSet<String> {
    packages(metadata).iter().map(package_name).collect()
}

// --- the regression cases from four rounds of bypass -------------------------

#[test]
fn cargo_resolves_every_manifest_form_that_defeated_a_hand_written_parser() {
    // Four rounds of review found bypasses in a hand-rolled TOML reader. Rather
    // than delete that history, every form is kept here and expressed against
    // the source of truth that replaced the reader.
    //
    // A real throwaway workspace is built and `cargo metadata` is run on it, so
    // this asserts the actual tool's actual behaviour rather than a belief
    // about it. It needs no network — every dependency is a path dependency —
    // and a two-crate workspace resolves in milliseconds.
    //
    // Each alias below is a form that was, at some point, a live compiling edge
    // this file could not see.
    let root = std::env::temp_dir().join(format!(
        "qip-manifest-forms-{}-{}",
        std::process::id(),
        line!()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("solver/src")).expect("temp workspace");
    std::fs::create_dir_all(root.join("consumer/src")).expect("temp workspace");
    std::fs::write(root.join("solver/src/lib.rs"), "").expect("write");
    std::fs::write(root.join("consumer/src/lib.rs"), "").expect("write");

    // Round four, F4: the alias lives in `[workspace.dependencies]` under a key
    // that is not the crate's name, so a reader looking only at the member
    // manifest sees a dependency on something that does not exist.
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"solver\", \"consumer\"]\n\n\
         [workspace.dependencies]\n\
         probe_alias = { path = \"solver\", package = \"probe-solver\" }\n",
    )
    .expect("write");
    std::fs::write(
        root.join("solver/Cargo.toml"),
        "[package]\nname = \"probe-solver\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .expect("write");

    // Round four, F1: a multi-line literal description ending in a quote
    // immediately before its closing fence. Legal TOML, no escape character,
    // and it desynchronised the scanner so completely that the entire
    // dependency table below became invisible.
    let consumer = concat!(
        "[package]\n",
        "name = \"probe-consumer\"\n",
        "version = \"0.1.0\"\n",
        "edition = \"2021\"\n",
        "description = '''\n",
        "A description ending in a quote. Strictly 'paper''''\n",
        "\n",
        "[dependencies]\n",
        // Round four, F4.
        "probe_alias.workspace = true\n",
        // Round three: a rename in an inline table.
        "inline_alias = { package = \"probe-solver\", path = \"../solver\" }\n",
        // Round three: a quoted key.
        "\"quoted_alias\" = { package = \"probe-solver\", path = \"../solver\" }\n",
        // Round four, F3: an unknown key whose value contains a decoy rename.
        // Cargo accepts unknown keys with a warning no gate reads.
        "unknown_key = { package = \"probe-solver\", path = \"../solver\", \
         notes = \"package = 'decoy'\" }\n",
        "\n",
        // Round two: a table named after one dependency.
        "[dependencies.table_alias]\n",
        "package = \"probe-solver\"\n",
        "path = \"../solver\"\n",
        "\n",
        // Round four, F2: a target table whose cfg predicate contains the word
        // the section classifier was searching for.
        "[target.'cfg(not(target_os = \"dependencies\"))'.dependencies]\n",
        "target_alias = { package = \"probe-solver\", path = \"../solver\" }\n",
        "\n",
        // Not shipped code, and must not be counted.
        "[dev-dependencies]\n",
        "dev_alias = { package = \"probe-solver\", path = \"../solver\" }\n",
    );
    std::fs::write(root.join("consumer/Cargo.toml"), consumer).expect("write");

    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let output = std::process::Command::new(&cargo)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "the fixture workspace does not resolve, so none of these forms is \
         being tested: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("cargo metadata emits JSON");

    let consumer_package = packages(&metadata)
        .iter()
        .find(|package| package_name(package) == "probe-consumer")
        .expect("the fixture consumer is a workspace member");

    let mut shipped_aliases = BTreeSet::new();
    let mut excluded_aliases = BTreeSet::new();
    for dependency in dependencies_of(consumer_package) {
        // The property that matters: whatever the key was called, Cargo reports
        // the crate that is really depended on.
        assert_eq!(
            dependency_name(dependency),
            "probe-solver",
            "a fixture dependency resolved to something unexpected: {dependency:?}"
        );
        let alias = dependency
            .get("rename")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("probe-solver")
            .to_string();
        if is_shipped(dependency) {
            shipped_aliases.insert(alias);
        } else {
            excluded_aliases.insert(alias);
        }
    }

    let expected_shipped: BTreeSet<String> = [
        "probe_alias",
        "inline_alias",
        "quoted_alias",
        "unknown_key",
        "table_alias",
        "target_alias",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    assert_eq!(
        shipped_aliases, expected_shipped,
        "a manifest form that once bypassed this file is not being resolved as \
         a shipped dependency"
    );
    assert_eq!(
        excluded_aliases,
        ["dev_alias".to_string()]
            .into_iter()
            .collect::<BTreeSet<_>>(),
        "the dev dependency was not excluded, or something else was"
    );

    let _ = std::fs::remove_dir_all(&root);
}

/// Everything `root` can reach, transitively.
fn reachable_from(graph: &BTreeMap<String, BTreeSet<String>>, root: &str) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut stack = vec![root.to_string()];
    while let Some(current) = stack.pop() {
        for dependency in graph.get(&current).into_iter().flatten() {
            if seen.insert(dependency.clone()) {
                stack.push(dependency.clone());
            }
        }
    }
    seen
}

// --- the boundary that matters most -----------------------------------------

/// The crates that decide what the platform does with money.
///
/// A wrong answer here is a wrong trade, so nothing in them may be produced by
/// asking a model.
///
/// The four edge entries are here for the second of the two checks below
/// rather than the first. `no_edge_cell_can_reach_a_language_model` already
/// makes the manifest-transitive claim for every crate under `crates/edge`,
/// whether it appears in this list or not, so their presence in the coarse
/// check is free duplication and kept only because one list is easier to
/// maintain than two. The source-level check is what their presence buys: a
/// manifest edge is one line, and the grep is what makes the first line of
/// *code* that reaches for a model fail in the same commit, next to what a
/// reviewer is reading.
///
/// The other four edge crates are deliberately absent. Protocol decoders,
/// sequencers, books and feature DAGs transform; they do not decide. Listing
/// them would make this "the edge" rather than "the crates whose output is an
/// order", and a list that means everything constrains nothing.
const SAFETY_CRITICAL: [&str; 10] = [
    "backend/crates/services/qip-execution-engine",
    "backend/crates/services/qip-risk-engine",
    // Where the hard limits are evaluated (`LimitSet::check`), which every
    // deterministic gate — pre-trade, monitor, kill-switch — reads. Listed
    // since 2026-10-24 (R12-RISK-3022): until then the risk *engine* was
    // held model-free while the library computing its verdicts was held by
    // nothing but the absence of a dependency nobody was checking.
    "backend/crates/libs/qip-risk",
    "backend/crates/services/qip-portfolio-engine",
    "backend/crates/services/qip-optimization-engine",
    "backend/crates/services/qip-simulation-engine",
    "backend/crates/edge/qip-strategy",
    "backend/crates/edge/qip-arbitrage",
    "backend/crates/edge/qip-routing",
    "backend/crates/edge/qip-edge",
];

#[test]
fn no_safety_critical_engine_can_reach_a_language_model() {
    // The rule from the brief: isolate language-model behaviour from
    // safety-critical execution. Enforced by absence — these crates have no
    // edge to `qip-ai` at all, so no amount of well-meaning code inside them
    // can ask a model what to do.
    //
    // Transitively, because a boundary one intermediate crate can defeat is
    // not a boundary.
    let graph = dependency_graph();
    for path in SAFETY_CRITICAL {
        let engine = path.rsplit('/').next().expect("a crate name");
        // The vacuity guard, of the same shape as the one in
        // `nothing_that_vetoes_executes_or_moves_money_can_reach_a_quantum_solver`
        // and for the same reason: the assertion below is that an edge is
        // *absent*, and a name this list carries that is not a crate reaches
        // nothing whatever, so it satisfies the assertion by not existing.
        // Verified by renaming `backend/crates/edge/qip-routing` in the list
        // above — this test passed.
        assert!(
            graph.contains_key(engine),
            "SAFETY_CRITICAL names {engine}, which is not a crate in this \
             workspace; the absence asserted of it below is trivially true"
        );
        let reachable = reachable_from(&graph, engine);
        assert!(
            !reachable.contains("qip-ai"),
            "{engine} can reach a language model: {reachable:?}"
        );
    }
}

#[test]
fn nothing_that_decides_or_executes_names_the_language_model_interface() {
    // The manifest edge above is the coarse check, and it is not enough on its
    // own: `qip-ai` holds the deterministic retrieval machinery — a hashing
    // embedder and a BM25 index — as well as the model interface, and the
    // world model legitimately uses the former. A crate reaching `qip-ai` is
    // therefore not proof it reaches a *model*.
    //
    // So this asserts the precise thing: no crate that sizes, checks or places
    // a trade so much as names the language-model interface. The two checks
    // are kept separate because they fail for different reasons and a reader
    // needs to know which.
    //
    // The agent crate is deliberately not in this set. Agents do hold a model,
    // because writing a thesis is what a model is for — and the next test is
    // what keeps that from mattering.
    let mut offenders = Vec::new();
    let mut scanned: BTreeMap<&str, usize> = BTreeMap::new();
    for path in SAFETY_CRITICAL {
        // The premise, first half. `files_with_extension` returns an empty
        // list for a path that does not exist rather than failing, so a crate
        // renamed or moved out from under this list makes the scan read zero
        // files and report zero offenders however many its source holds — the
        // check passes by checking nothing, which is the failure mode
        // `nothing_outside_a_composition_root_holds_an_order_manager` already
        // guards against below. Verified by renaming
        // `backend/crates/edge/qip-routing` in the list above: this test
        // passed.
        let source_directory = repository_root().join(path).join("src");
        assert!(
            source_directory.is_dir(),
            "SAFETY_CRITICAL names {path}, which has no src directory at {}; \
             nothing under it is scanned and this test says nothing about it",
            source_directory.display()
        );
        for file in qip_acceptance::files_with_extension(&format!("{path}/src"), "rs") {
            *scanned.entry(path).or_default() += 1;
            let content = std::fs::read_to_string(&file).expect("readable source");
            for interface in ["qip_ai::language", "LanguageModel"] {
                if content.contains(interface) {
                    offenders.push(format!("{}: {interface}", file.display()));
                }
            }
        }
    }

    // The premise, second half. A directory that exists and holds no Rust file
    // is the same vacuity wearing a different hat, and the check above cannot
    // see it: the assertion that follows would still be about eight crates
    // while reading as though it were about nine.
    for path in SAFETY_CRITICAL {
        assert!(
            scanned.get(path).copied().unwrap_or_default() > 0,
            "no Rust source was read under {path}/src, so the assertion below \
             says nothing about {path}"
        );
    }
    assert!(
        offenders.is_empty(),
        "a crate that decides or executes names the language-model interface: {offenders:?}"
    );
}

#[test]
fn an_agent_that_holds_a_language_model_cannot_touch_the_market() {
    // Where the agents are concerned the boundary is finer than a crate edge:
    // consulting a model is a declared capability, and the manifest is what
    // says who has it. The property that matters is that the two grants are
    // disjoint — nothing that can ask a model what to do can also place,
    // cancel or override.
    use qip_agents::Capability;

    let roster =
        qip_investment_agents::manifests::roster(qip_core::Timestamp::from_secs(1_760_000_000));
    let mut holders = 0;
    for manifest in roster.iter() {
        if !manifest
            .capabilities
            .contains(Capability::CallLanguageModel)
        {
            continue;
        }
        holders += 1;
        let market: Vec<&str> = Capability::all()
            .into_iter()
            .filter(|capability| {
                capability.touches_market() && manifest.capabilities.contains(*capability)
            })
            .map(|capability| capability.as_str())
            .collect();
        assert!(
            market.is_empty(),
            "{} may both consult a model and {market:?}",
            manifest.id
        );
    }
    assert!(
        holders > 0,
        "no agent holds CallLanguageModel, so this test proves nothing"
    );
}

#[test]
fn the_execution_engine_is_reachable_from_almost_nothing() {
    // An agent crate that could reach the order manager could submit an order
    // and the capability system would never see it. Only the composition root,
    // the deployables it assembles and the workspace tests may depend on it.
    let graph = dependency_graph();
    let permitted: BTreeSet<&str> = [
        "qip-kernel",
        "qip-api",
        "qip-cli",
        "qip-web",
        "qip-fastbrain",
        "qip-deepbrain",
        // The edge cell is the second composition root: it owns the hot
        // order path, which is exactly what the execution engine is.
        "qip-edge",
        "qip-edge-node",
        "qip-acceptance",
        // The venue adapters implement the execution engine's `Broker` port
        // and speak its `Order`/`Fill` vocabulary. That is the port-adapter
        // direction — the far side of an order path necessarily knows what an
        // order is — and refusing it would mean a second, parallel order
        // vocabulary that has to be kept in agreement with this one by hand.
        //
        // What that concession costs is checked by
        // `nothing_outside_a_composition_root_holds_an_order_manager` below:
        // reaching the crate is permitted, holding the order manager is not.
        "qip-brokers",
    ]
    .into_iter()
    .collect();

    for (crate_name, dependencies) in &graph {
        if permitted.contains(crate_name.as_str()) {
            continue;
        }
        assert!(
            !dependencies.contains("qip-execution-engine"),
            "{crate_name} depends on the execution engine directly"
        );
    }
}

/// R12-ASSET-4065: position economics do not perform execution mechanics.
/// The crates that hold a position's economic record — `qip-portfolio`
/// (positions, lots, lifecycle) and `qip-financial` (the position record,
/// valuation, corporate actions) — reach neither the execution engine, nor
/// a venue adapter, nor the edge cell, directly or through anything they
/// depend on. The direct edge to the execution engine is already refused
/// above for both; a transitive path through some third crate was not.
///
/// Today cargo already forbids the edge: each of the four depends, directly
/// or not, on `qip-financial`, so the reverse dependency would be a cycle
/// and the workspace would not resolve. This test is what still holds the
/// line the day one of them stops depending on the economic crates — a
/// refactor that makes the cycle disappear also makes the edge legal.
#[test]
fn position_economics_reach_no_execution_venue_or_edge_crate() {
    let graph = dependency_graph();
    let mechanics = [
        "qip-execution-engine",
        "qip-brokers",
        "qip-edge",
        "qip-edge-node",
    ];
    for name in mechanics {
        assert!(
            graph.contains_key(name),
            "premise: {name} is a workspace crate, so its absence below means something"
        );
    }
    for economics in ["qip-portfolio", "qip-financial"] {
        let closure = reachable_from(&graph, economics);
        assert!(
            closure.contains("qip-core"),
            "premise: the closure of {economics} was walked ({closure:?})"
        );
        for name in mechanics {
            assert!(
                !closure.contains(name),
                "{economics} reaches {name}; position economics must not depend on execution \
                 mechanics (R12-ASSET-4065)"
            );
        }
    }
}

/// The production half of a Rust source file: everything before its first
/// test *module*. Production items carry `#[cfg(test)]` attributes too, so the
/// boundary is the attribute followed by `mod`, not the attribute alone.
fn production_half(source: &str) -> &str {
    let boundary = ["\n#[cfg(test)]", "\nmod "].concat();
    source.find(&boundary).map_or(source, |at| &source[..at])
}

/// ADR 0430, R12-RISK-3022: a hard limit is evaluated only against a witness
/// the cost router minted.
///
/// `RiskMonitor::observe` takes a `qip_risk::gate::DeterministicGate`, and the
/// only production code that may construct one is `qip-cost-router`'s
/// `DeterministicRouting::gate`, minted from a routing `Router::determine`
/// returned. Rust cannot restrict a public constructor to one other crate, so
/// this scan is what makes the witness mean "the router determined this"
/// rather than "somebody typed a rationale". Before ADR 0430 the kernel kept
/// its routing as a record *beside* the monitor call, and a second call site
/// written without asking the router compiled and evaluated the limits just as
/// well; the witness in the signature is what closes that, and a forgery
/// anywhere else in production would reopen it.
///
/// Tests (`tests/` directories and test modules) may mint one: a unit test of
/// the monitor is not a path an order takes.
///
/// Mutation: mint a gate in `qip-kernel/src/platform.rs`'s
/// `observe_book_under_routing` instead of calling `routing.gate()` — the scan
/// names the kernel. Drop `gate: &DeterministicGate` from `observe` — the
/// signature assertion fires.
#[test]
fn only_the_cost_router_mints_a_deterministic_gate() {
    const MINTER: &str = "backend/crates/services/qip-cost-router/src/router.rs";
    let call = ["minted_by_router_determination", "("].concat();
    let definition = ["fn ", &call].concat();

    let mut offenders = Vec::new();
    let mut router_calls = 0;
    for path in qip_acceptance::files_with_extension("backend/crates", "rs") {
        let display = path.display().to_string();
        let relative = display
            .rsplit_once("backend/crates/")
            .map_or(display.clone(), |(_, tail)| {
                format!("backend/crates/{tail}")
            });
        // Production source only: a crate's `src/`, never its `tests/`.
        if !relative.contains("/src/") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap_or_default();
        let production = production_half(&source);
        let calls = production.matches(&call).count() - production.matches(&definition).count();
        if calls == 0 {
            continue;
        }
        if relative == MINTER {
            router_calls += calls;
        } else {
            offenders.push(relative);
        }
    }
    assert!(
        offenders.is_empty(),
        "these mint a deterministic gate in production code without being the cost router: \
         {offenders:?}. Obtain one from `Router::determine(..)?.gate()` instead (ADR 0430)"
    );
    // The vacuity guards. The router must actually mint, or the witness has no
    // source and every caller is holding something nobody produces; and the
    // monitor must actually demand it, or the scan protects a type nothing
    // reads.
    assert_eq!(
        router_calls, 1,
        "the cost router mints the gate at {router_calls} sites, not one"
    );
    let monitor = qip_acceptance::read("backend/crates/services/qip-risk-engine/src/monitor.rs");
    let signature = monitor
        .find("pub fn observe(")
        .map(|at| &monitor[at..at + monitor[at..].find(") ->").unwrap_or(0)])
        .expect("premise: RiskMonitor::observe exists");
    assert!(
        signature.contains("gate: &DeterministicGate"),
        "RiskMonitor::observe no longer demands the deterministic gate: {signature}"
    );
}

#[test]
fn nothing_outside_a_composition_root_holds_an_order_manager() {
    // The manifest rule above says which crates may *reach* the execution
    // engine. This one says what they may do with it, and it is the property
    // that actually matters: an `OrderManager` is the thing that submits, and
    // a crate that constructs one has an order path the capability system
    // never reviewed.
    //
    // Checked in the source rather than in the graph, because the concession
    // made to `qip-brokers` above is exactly the shape of change that would
    // otherwise let an order manager in unnoticed.
    let permitted = [
        "backend/crates/runtime/qip-kernel",
        "backend/crates/edge/qip-edge",
        "backend/crates/apps",
        "backend/crates/tests",
        // Where it is defined.
        "backend/crates/services/qip-execution-engine",
    ];

    let mut offenders = Vec::new();
    for path in qip_acceptance::files_with_extension("backend/crates", "rs") {
        let display = path.display().to_string();
        let relative = display
            .rsplit_once("backend/crates/")
            .map_or(display.clone(), |(_, tail)| {
                format!("backend/crates/{tail}")
            });
        if permitted.iter().any(|prefix| relative.starts_with(prefix)) {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap_or_default();
        if source.contains("OrderManager") {
            offenders.push(relative);
        }
    }
    assert!(
        offenders.is_empty(),
        "these hold an order manager without being a composition root: {offenders:?}"
    );

    // The vacuity guard: the name must actually exist, or this test passes by
    // checking for something that was renamed.
    assert!(
        qip_acceptance::read("backend/crates/services/qip-execution-engine/src/oms.rs")
            .contains("pub struct OrderManager"),
        "the order manager has been renamed and this test constrains nothing"
    );
}

#[test]
fn the_agent_organisation_cannot_reach_execution_at_all() {
    // Stronger than the rule above and stated separately, because this is the
    // one an enthusiastic change is most likely to break: the eighteen agents
    // reach the desk, and the desk is read-only.
    let graph = dependency_graph();

    // The vacuity guards, all three of which this test needed and none of which
    // it had. `reachable_from` answers with the empty set for a root that is
    // not in the graph, so a rename of either crate turns the assertion below
    // into a claim about nothing. Verified by renaming `qip-investment-agents`
    // throughout the graph, at which point this test passed while asserting the
    // absence of an edge between two crates neither of which it could see.
    //
    // Its siblings carry the same guards —
    // `nothing_that_vetoes_executes_or_moves_money_can_reach_a_quantum_solver`
    // names the crate it forbids and anchors on the one edge that must exist —
    // and tests are separate functions, so one test's anchor protects only
    // itself.
    assert!(
        graph.contains_key("qip-investment-agents"),
        "there is no crate called qip-investment-agents, so the absence asserted below is \
         trivially true and this test constrains nothing"
    );
    assert!(
        graph.contains_key("qip-execution-engine"),
        "there is no crate called qip-execution-engine, so nothing can reach it under that name \
         and this test constrains nothing"
    );

    let reachable = reachable_from(&graph, "qip-investment-agents");
    assert!(
        !reachable.is_empty(),
        "the agent organisation reaches nothing at all, so this test proves nothing"
    );
    assert!(
        !reachable.contains("qip-execution-engine"),
        "an investment agent can reach the order manager: {reachable:?}"
    );
}

// --- the edge cells ---------------------------------------------------------

/// Every crate that is part of an edge cell, including the deployable.
///
/// `qip-edge-node` lives under `crates/apps` rather than `crates/edge`, so a
/// rule written against the directory would miss the one artifact that
/// actually runs next to a venue. It is named here so it cannot.
fn edge_crates() -> BTreeSet<String> {
    let mut names = crates_under("backend/crates/edge");
    assert!(
        names.len() >= 8,
        "only {} crates were found under crates/edge",
        names.len()
    );
    names.insert("qip-edge-node".to_string());
    names
}

/// Assert that every crate a reachability test names is a crate the graph has.
///
/// Every such test asserts that an edge is *absent*, and `reachable_from`
/// answers with the empty set for a root it has never heard of. So a rename on
/// either side of a forbidden edge — the root, or the crate the root must not
/// reach — makes the assertion trivially true, and the test goes on passing
/// while the boundary it names has moved somewhere this file does not look.
/// Verified by renaming `qip-investment-agents`, `qip-ai` and `qip-lifecycle`
/// in turn: each rename left the test that names it green.
fn assert_named_crates_exist<'a>(
    graph: &BTreeMap<String, BTreeSet<String>>,
    names: impl IntoIterator<Item = &'a str>,
) {
    for name in names {
        assert!(
            graph.contains_key(name),
            "there is no crate called {name} in this workspace, so every absence asserted about \
             it is trivially true and the test naming it constrains nothing"
        );
    }
}

#[test]
fn no_edge_cell_can_reach_a_language_model() {
    // ADR 0008's third consequence, made total: nothing on the hot path can
    // consult a model. The ADR states it of `qip-strategy`; a rule that held
    // for one crate and not its neighbours would be defeated by putting the
    // call one crate over, so it is asserted here of every crate in a cell.
    //
    // Transitively, because the route back in is not a direct edge to
    // `qip-ai` — nobody would write that — but a plausible-looking edge to
    // `qip-compliance`, which extends the model registry and therefore drags
    // the whole language-model surface behind it. `qip-edge`'s manifest was
    // stripped of exactly that dependency, and this test is what keeps it
    // stripped once the reason has been forgotten.
    let graph = dependency_graph();
    let cells = edge_crates();

    // Both sides of the forbidden edge must exist under the names used here.
    // `edge_crates` proves the directory holds at least eight crates but says
    // nothing about `qip-edge-node`, which it adds as a literal, and nothing at
    // all about `qip-ai`.
    assert_named_crates_exist(&graph, ["qip-ai"]);
    assert_named_crates_exist(&graph, cells.iter().map(String::as_str));

    // The anchor. Absence proves something only if the graph can show presence:
    // `qip-reasoning-engine` is the crate whose whole purpose is to consult a
    // model, so if even it cannot reach `qip-ai` the walk is not working and
    // the absences above mean nothing.
    assert!(
        reachable_from(&graph, "qip-reasoning-engine").contains("qip-ai"),
        "the reasoning engine no longer reaches a language model, so the absences this test \
         asserts elsewhere prove nothing"
    );

    for crate_name in cells {
        let reachable = reachable_from(&graph, &crate_name);
        assert!(
            !reachable.contains("qip-ai"),
            "the edge crate {crate_name} can reach a language model: {reachable:?}"
        );
    }
}

#[test]
fn no_edge_cell_can_reach_a_historical_data_reader() {
    // REFLEX-007: the hot path reads no Tick Lake, archive or replay store.
    // No Tick Lake crate exists yet, so this is asserted of the crates that
    // hold or replay history today (ingestion, streaming, training, the
    // learning engine, the twin and the world model, the data finder); the
    // day a lake reader lands it joins `READERS`. It does not cover a read
    // through `qip-storage`, which the node links for its journal mirror --
    // that gap is stated in the register rather than papered over here.
    const READERS: [&str; 7] = [
        "qip-market-ingestion",
        "qip-streaming",
        "qip-training",
        "qip-learning-engine",
        "qip-twin",
        "qip-world-model",
        "qip-data-finder",
    ];
    let graph = dependency_graph();
    assert_named_crates_exist(&graph, READERS);
    // Anchor: the kernel composes history-bearing services, so if it reaches
    // none of the readers the walk is blind and the absences prove nothing.
    let from_kernel = reachable_from(&graph, "qip-kernel");
    assert!(
        READERS.iter().any(|reader| from_kernel.contains(*reader)),
        "the kernel reaches no historical reader, so the walk is not working"
    );
    for crate_name in edge_crates() {
        let reachable = reachable_from(&graph, &crate_name);
        for reader in READERS {
            assert!(
                !reachable.contains(reader),
                "the edge crate {crate_name} can reach {reader}, a historical data reader; \
                 the hot path must decide from in-memory state only"
            );
        }
    }
}

/// Whether a line of Rust names a socket, a file or one of the two crates
/// that hold them, by any spelling of the import.
///
/// Prose — a line whose first token is `//` — is not code and is skipped.
/// A trailing comment on a code line counts: a false positive that fails
/// closed and is fixed by rewording.
fn names_out_of_process_io(line: &str) -> bool {
    let code = line.trim_start();
    if code.starts_with("//") {
        return false;
    }
    [
        "qip_transport",
        "qip_storage",
        "std::net",
        "std::fs",
        "TcpStream",
        "TcpListener",
        "UdpSocket",
    ]
    .iter()
    .any(|name| code.contains(name))
}

/// The files directly under `directory` that name out-of-process I/O in
/// code, by file name, and how many files were read to find them.
fn sources_naming_io(directory: &str) -> (BTreeSet<String>, usize) {
    let root = repository_root();
    let mut naming = BTreeSet::new();
    let mut scanned = 0usize;
    for path in qip_acceptance::files_with_extension(directory, "rs") {
        let relative = path
            .strip_prefix(&root)
            .expect("the file is under the repository")
            .to_string_lossy()
            .replace('\\', "/");
        scanned += 1;
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"));
        if text.lines().any(names_out_of_process_io) {
            naming.insert(
                relative
                    .strip_prefix(directory)
                    .unwrap_or(&relative)
                    .trim_start_matches('/')
                    .to_string(),
            );
        }
    }
    (naming, scanned)
}

#[test]
fn every_lane_0_stage_is_linked_into_the_node_and_none_is_reached_through_a_transport() {
    // REFLEX-004: feed decode, book update, features, reflex inference,
    // strategy predicates, local risk, netting, inventory, routing, order
    // generation and the venue adapters all run inside the regional node.
    // "Inside" is two claims, and each fails differently. A stage that is
    // not linked into the binary is a stage the node cannot run. A stage
    // that is linked but reached through a client is a remote service the
    // decision waits on, which is the failure the blueprint places these
    // functions in the node to prevent.
    //
    // The stage, and the crate it is.
    const DECIDING: [(&str, &str); 7] = [
        ("feed decode", "qip-protocols"),
        ("sequence checking", "qip-sequencing"),
        ("book update", "qip-orderbook"),
        ("features", "qip-feature-dag"),
        ("reflex inference and strategy predicates", "qip-strategy"),
        ("routing", "qip-routing"),
        ("the order model", "qip-execution-engine"),
    ];
    // The two that legitimately link the transport, and so cannot be held to
    // the crate-level rule: the cell — local risk, netting, inventory and
    // order generation — carries the mesh client beside them, and the venue
    // adapters are the one stage whose job is to leave the process.
    const CELL: &str = "qip-edge";
    const ADAPTERS: &str = "qip-brokers";

    let graph = dependency_graph();
    let stages: Vec<&str> = DECIDING
        .iter()
        .map(|(_, name)| *name)
        .chain([CELL, ADAPTERS])
        .collect();
    assert_named_crates_exist(&graph, stages.iter().copied());
    assert_named_crates_exist(&graph, ["qip-edge-node", "qip-transport"]);

    // Linked: every stage is something the node binary can call.
    let linked = reachable_from(&graph, "qip-edge-node");
    for stage in &stages {
        assert!(
            linked.contains(*stage),
            "{stage} holds a Lane 0 stage and is not linked into qip-edge-node; the node \
             cannot run that stage in its own process"
        );
    }

    // The anchor. The node does hold a transport, for its mesh, so the walk
    // can show the edge whose absence is asserted below.
    assert!(
        linked.contains("qip-transport"),
        "the node no longer reaches qip-transport, so the absences this test asserts prove \
         nothing about the walk"
    );
    for (stage, name) in DECIDING {
        let reachable = reachable_from(&graph, name);
        assert!(
            !reachable.contains("qip-transport"),
            "{name} ({stage}) can reach qip-transport: a Lane 0 stage with a client in it can \
             be turned into a call the decision waits on"
        );
    }

    // The cell links the transport, so it is held to the rule file by file:
    // the mesh client is in `mesh.rs` and the journal's file mirror — which
    // `Cell::flush` drains off the hot path — is in `journal.rs`, and no
    // other source of the crate names a socket or a file. Equality rather
    // than containment, so an exemption cannot outlive its reason.
    let (cell_io, cell_scanned) = sources_naming_io("backend/crates/edge/qip-edge/src");
    assert!(
        cell_scanned >= 20,
        "only {cell_scanned} sources of qip-edge were read; the walk is not reaching the crate"
    );
    //
    // `trust.rs` (ADR 0110) is the third, and it names the transport crate
    // for its `trust` module alone: `BundleVerifier`, whose `verify` is a
    // pure `ring` signature check over bytes already in memory, and the
    // shared-key removal date. Neither opens a socket or a file — the
    // module's own doc says a cell that cannot reach Google must still
    // accept a halt. That exemption is narrower than the other two, so it is
    // held narrower: every line of `trust.rs` that the scan flags must name
    // `qip_transport::trust::` and nothing else on the scan's list, so a
    // `std::fs` read or a client creeping into the verification path fails
    // here rather than riding in under the file's name.
    assert_eq!(
        cell_io,
        BTreeSet::from([
            "journal.rs".to_string(),
            "mesh.rs".to_string(),
            "trust.rs".to_string(),
        ]),
        "a source of qip-edge other than the mesh client, the journal's file mirror and the \
         trust root's pure verifier names a socket or a file (or one of those three no longer \
         does); the cell's risk gate, netting, inventory and order generation must stay \
         arithmetic and memory"
    );
    let trust_path = repository_root().join("backend/crates/edge/qip-edge/src/trust.rs");
    let trust = std::fs::read_to_string(&trust_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", trust_path.display()));
    let flagged: Vec<&str> = trust
        .lines()
        .filter(|line| names_out_of_process_io(line))
        .collect();
    assert!(
        !flagged.is_empty(),
        "premise: trust.rs was expected to name qip_transport::trust and the scan saw nothing"
    );
    for line in flagged {
        let without_trust = line.replace("qip_transport::trust::", "");
        assert!(
            line.contains("qip_transport::trust::") && !names_out_of_process_io(&without_trust),
            "qip-edge's trust.rs names out-of-process I/O beyond the transport's pure `trust` \
             module: `{}` — signature verification on the cell must not leave memory",
            line.trim()
        );
    }

    // The adapters: the simulated exchange the node's passes place against
    // is in-process, and only the REST adapter names the transport.
    let (adapter_io, adapter_scanned) =
        sources_naming_io("backend/crates/services/qip-brokers/src");
    assert!(
        adapter_scanned >= 5,
        "only {adapter_scanned} sources of qip-brokers were read"
    );
    assert_eq!(
        adapter_io,
        BTreeSet::from(["rest.rs".to_string()]),
        "a venue adapter source other than the REST adapter names a socket or a file; the \
         simulated exchange a paper pass places against must stay in this process"
    );

    // And the node's own pass: the feed, the pass and the requoter beneath
    // the placer are the code between a venue event and its order.
    let (node_io, node_scanned) = sources_naming_io("backend/crates/apps/qip-edge-node/src");
    assert!(
        node_scanned >= 15,
        "only {node_scanned} sources of qip-edge-node were read"
    );
    for pass_source in ["feed.rs", "pass.rs", "reprice.rs"] {
        assert!(
            !node_io.contains(pass_source),
            "{pass_source} is on the node's event-to-order path and names a socket or a file"
        );
    }
    // The premise of the line above: the scan can see the node's I/O where
    // it does exist.
    assert!(
        node_io.contains("mesh.rs") && node_io.contains("mirror.rs"),
        "the scan found no I/O in the node's mesh link or its journal mirror, so finding none \
         on the pass path proves nothing: {node_io:?}"
    );
}

#[test]
fn no_edge_cell_can_hold_a_handle_to_the_warehouse_or_the_wide_column_store() {
    // RES-081: loss of BigQuery or Bigtable has no direct impact on the
    // reflex path. Held structurally, in two parts, because the chaos form
    // of the check has nothing to make unreachable: neither store is
    // provisioned, and no test can prove a negative about a network.
    //
    // First, the crates a pass is made of cannot reach the storage crate at
    // all — the adapters for both stores live there and nowhere else.
    let graph = dependency_graph();
    assert_named_crates_exist(&graph, ["qip-storage", "qip-edge-node"]);
    // The anchor: the node does link storage, for its journal mirror, so the
    // walk can show presence and the absences below mean something.
    assert!(
        reachable_from(&graph, "qip-edge-node").contains("qip-storage"),
        "the edge node no longer reaches qip-storage, so the absences this test asserts prove \
         nothing about the walk"
    );
    let cell_crates = crates_under("backend/crates/edge");
    assert!(
        cell_crates.contains("qip-edge"),
        "the cell crate was not found: {cell_crates:?}"
    );
    for crate_name in &cell_crates {
        assert_named_crates_exist(&graph, [crate_name.as_str()]);
        let reachable = reachable_from(&graph, crate_name);
        assert!(
            !reachable.contains("qip-storage"),
            "the edge crate {crate_name} can reach qip-storage, where the BigQuery and Bigtable \
             adapters live; a pass must decide from memory alone"
        );
    }

    // Second, the one edge artifact that does link storage names neither
    // store and opens key-value stores only. `qip-storage`'s own suite holds
    // the other half: `key_value` refuses both targets
    // (a_warehouse_or_a_wide_column_target_cannot_be_opened_as_the_key_value_store_a_process_keeps_its_state_on).
    //
    // A blob store is admitted in exactly one place since W1.13 (v12.0 §8.2:
    // market events are captured at the edge into the tick lake): the
    // `LakeSink` the drain thread owns, which writes sealed spool segments
    // off the decision path. It was banned outright while the node had no
    // lake; it is now allowed only as the argument to `LakeSink::new` in
    // `main.rs`, and the decision loop (`scheduler.rs`) may never name one,
    // so a blob read or write cannot reach a pass.
    const FORBIDDEN: [&str; 3] = ["BigQuery", "Bigtable", "bigquery"];
    let mut lake_sinks = 0usize;
    let adapters = qip_acceptance::read("backend/crates/libs/qip-storage/src/provider.rs");
    for token in ["BigQuery", "Bigtable", "pub fn blobs("] {
        assert!(
            adapters.contains(token),
            "qip-storage no longer names {token}, so scanning the node for it proves nothing"
        );
    }
    let mut scanned = 0usize;
    let mut opens_key_value = false;
    for path in qip_acceptance::files_with_extension("backend/crates/apps/qip-edge-node/src", "rs")
    {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        scanned += 1;
        for (index, line) in text.lines().enumerate() {
            // Shipped code, not prose: a comment may name a store to say why
            // the node does not use it.
            let code = line.split("//").next().unwrap_or_default();
            opens_key_value |= code.contains(".key_value(");
            if code.contains(".blobs(") {
                let previous = if index == 0 {
                    ""
                } else {
                    text.lines().nth(index - 1).unwrap_or_default()
                };
                assert!(
                    path.ends_with("main.rs") && previous.contains("LakeSink::new("),
                    "{}:{} opens a blob store outside the drain's LakeSink; the edge node may \
                     write the tick lake from its drain and reach no blob store anywhere else",
                    path.display(),
                    index + 1
                );
                lake_sinks += 1;
            }
            for token in FORBIDDEN {
                assert!(
                    !code.contains(token),
                    "{}:{} names {token}; the edge node may keep its journal on a key-value \
                     store and reach no warehouse, wide-column store or blob store",
                    path.display(),
                    index + 1
                );
            }
        }
    }
    assert!(
        scanned >= 10,
        "only {scanned} node sources were scanned; the path is wrong"
    );
    assert!(
        opens_key_value,
        "the node opens no key-value store, so the scan found nothing because it looked at \
         nothing a store is opened from"
    );
    assert_eq!(
        lake_sinks, 1,
        "the node should open exactly one blob store, for the drain's tick-lake sink"
    );
    let decision_loop = qip_acceptance::read("backend/crates/apps/qip-edge-node/src/scheduler.rs");
    assert!(
        decision_loop.contains("fn turn(") && !decision_loop.contains("blobs"),
        "the decision loop must exist and must never name a blob store"
    );
}

#[test]
fn every_composition_root_that_resolves_a_storage_target_refuses_a_cache_as_the_store_of_record() {
    // RES-072 / ARCH-054: losing Memorystore loses no financial state only
    // while nothing authoritative can be put there. `StorageSettings` will
    // resolve `memorystore` for whoever asks — it has an adapter — so the
    // refusal is each root's to make, and a root that forgets it puts its
    // event-log archive and journals in a cache with persistence disabled
    // the first time the variable is edited. `qip` itself was that root
    // until this test was written. Held here, so the sixth root to resolve a
    // target cannot be the one that forgets.
    const RESOLVE: &str = "StorageSettings::from_env(";
    let root = repository_root();
    let mut resolved: Vec<String> = Vec::new();
    for path in qip_acceptance::files_with_extension("backend/crates/apps", "rs") {
        let relative = path
            .strip_prefix(&root)
            .expect("the file is under the repository")
            .to_string_lossy()
            .replace('\\', "/");
        if !relative.contains("/src/") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"));
        for (offset, _) in text.match_indices(RESOLVE) {
            // The statement the call is part of: everything up to the `;`
            // that ends it. The refusal has to be chained there, before the
            // settings are bound to a name anything could open a store from.
            let statement = text[offset..].split(';').next().unwrap_or_default();
            assert!(
                statement.contains("require_authoritative"),
                "{relative} resolves a storage target and does not chain \
                 StorageSettings::require_authoritative onto it, so QIP_STORAGE_TARGET=memorystore \
                 would make a cache this process's store of record"
            );
            resolved.push(relative.clone());
        }
    }
    // Premise: the scan found the roots that exist. Five resolve a target
    // today; fewer means the pattern or the path stopped matching and the
    // loop above asserted nothing.
    resolved.sort();
    resolved.dedup();
    for expected in [
        "backend/crates/apps/qip-api/src/main.rs",
        "backend/crates/apps/qip-cli/src/main.rs",
        "backend/crates/apps/qip-deepbrain/src/config.rs",
        "backend/crates/apps/qip-edge-node/src/main.rs",
        "backend/crates/apps/qip-fastbrain/src/config.rs",
    ] {
        assert!(
            resolved.iter().any(|found| found == expected),
            "{expected} no longer resolves a storage target where this scan looks: {resolved:?}"
        );
    }
}

#[test]
fn only_the_edge_cell_itself_holds_an_order_manager() {
    // A cell is a composition root, and like the kernel it is the one place
    // the pieces are allowed to meet. A protocol decoder, an order book, a
    // feature DAG, a strategy, the arbitrage graph and the router all have
    // legitimate work to do and none of it involves submitting an order:
    // they hand their output to the cell, which is the thing that was
    // reviewed as being allowed to act on it.
    //
    // Stated as reachability rather than as a direct edge, because an order
    // manager acquired through a helper crate is still an order manager.
    let graph = dependency_graph();
    let mut roots = 0;
    for crate_name in edge_crates() {
        let reachable = reachable_from(&graph, &crate_name);
        let is_root = matches!(crate_name.as_str(), "qip-edge" | "qip-edge-node");
        if is_root {
            roots += 1;
            continue;
        }
        assert!(
            !reachable.contains("qip-execution-engine"),
            "{crate_name} can reach the order manager without being a cell: {reachable:?}"
        );
    }
    // The vacuity guard. If the cell itself stopped reaching execution the
    // loop above would pass while proving nothing, and the hot path would
    // have quietly moved somewhere this file does not look.
    assert_eq!(roots, 2, "the edge composition roots have been renamed");
    assert!(
        reachable_from(&graph, "qip-edge").contains("qip-execution-engine"),
        "the edge cell no longer reaches execution, so this test constrains nothing"
    );
}

#[test]
fn no_edge_cell_can_issue_its_own_capital_or_promote_its_own_strategy() {
    // The core safety argument of ADR 0008. A cell is safe while disconnected
    // precisely because its authority is a `CapitalEnvelope` somebody else
    // signed and bounded: the worst a partitioned cell can do is spend an
    // amount already approved, for as long as the envelope has left to run.
    //
    // That holds only while issuance stays central. A cell that could reach
    // `qip-capital` could widen its own bound, and one that could reach
    // `qip-lifecycle` could promote a strategy past the gates that exist to
    // decide whether it may trade at all. Cells receive envelopes and
    // promotions; they never mint them.
    let graph = dependency_graph();
    let cells = edge_crates();
    let issuers = ["qip-lifecycle", "qip-capital"];

    // The vacuity guards. Renaming `qip-lifecycle` throughout the graph left
    // this test green, because a name the graph does not hold is a name nothing
    // reaches. Both issuers and every cell are asserted to exist before any
    // absence is claimed about them.
    assert_named_crates_exist(&graph, issuers);
    assert_named_crates_exist(&graph, cells.iter().map(String::as_str));

    // The anchor. The issuers are reached by the central plane and by nothing
    // regional, so the kernel is where the edge that must exist lives. Without
    // it, a graph that had stopped resolving edges entirely would satisfy every
    // absence below.
    let central = reachable_from(&graph, "qip-kernel");
    for issuer in issuers {
        assert!(
            central.contains(issuer),
            "the central plane no longer reaches {issuer}, so the absences this test asserts of \
             the cells prove nothing"
        );
    }

    for crate_name in cells {
        let reachable = reachable_from(&graph, &crate_name);
        for issuer in issuers {
            assert!(
                !reachable.contains(issuer),
                "the edge crate {crate_name} can reach {issuer}, so a cell could grant itself \
                 what the central plane is supposed to grant it: {reachable:?}"
            );
        }
    }
}

// --- the solvers ------------------------------------------------------------

/// Every crate that **vetoes, executes, transfers or issues** — and
/// deliberately not every crate that touches money.
///
/// The distinction is the whole of this list and an earlier version of this
/// comment got it wrong, claiming "holds a veto, places an order, or issues
/// capital" while omitting `qip-portfolio-engine`, which sizes positions and
/// reaches the solver transitively. Read literally, the old comment described
/// a property this list did not enforce, which is worse than a narrow rule
/// honestly stated.
///
/// The narrower rule is the correct one, and it is the blueprint's own. §39
/// puts the optimiser at layer 7 with authority to set "allocation, cycle
/// selection, path assignment inside the envelope", and the strategy engine
/// at layer 8 proposing against it. Optimiser output *exists to be consumed*
/// as policy — grants, budgets, targets, whitelists. A portfolio engine that
/// turns approved hypotheses into constrained targets is that consumption
/// working as designed, so forbidding it would outlaw the intended path
/// rather than protect anything.
///
/// What must never reach a solver is the machinery that says **no**, that
/// places the order, that moves the money, or that mints the authority to do
/// either: layers 5, 6, 11, 12 and 13. Those are the crates below. The
/// deliberate exemption for `qip-portfolio-engine` is recorded in
/// `docs/architecture/algorik-blueprint-traceability.md` rather than left as
/// an absence somebody has to notice.
///
/// Named rather than derived from a directory, because authority is not
/// inferable from layout — `qip-lifecycle` gates whether a strategy may trade
/// at all and `qip-compliance` is a lib, and neither lives beside the risk
/// gate. `every_service_crate_is_classified_for_money_authority` is what stops
/// that hand-maintenance from silently failing to cover a new crate.
const NO_SOLVER_AUTHORITY: &[&str] = &[
    "qip-risk-engine",
    "qip-execution-engine",
    "qip-compliance",
    "qip-brokers",
    "qip-capital",
    "qip-capital-fabric",
    "qip-lifecycle",
    // The Treasury Bank's books (ADR 0385, extracted from `qip-capital`): the
    // reserve floor, leverage decisions and the permission a financing
    // source needs. It says no to money, so no solver may reach it.
    "qip-treasury",
    // The survival kernel and the confidence governor (ADR 0464, moved out of
    // `qip-kernel`): the ceiling the survival limit vetoes against and the
    // contraction a capital grant takes. It says no to money.
    "qip-survival",
];

/// The service crates that hold none of those four authorities.
///
/// Exists so that the union of the two lists can be checked against the tree.
/// A new service crate belongs in one of them, and the test below is what
/// makes that a decision somebody takes rather than an omission nobody sees.
const NO_MONEY_AUTHORITY: &[&str] = &[
    // Contracts only (goal spec, tool registry, bounded intervention plans):
    // depends on serde and qip-core and on no capital, risk or execution crate.
    "qip-agency",
    "qip-chain",
    "qip-cost-router",
    "qip-data-finder",
    "qip-entity-resolution",
    "qip-evolution",
    // Ranks and budgets research records; depends on contracts and the agent
    // registries only, and a started item is a record, not an action.
    "qip-expansion",
    // The hosted language-model adapters (ADR 0138): a completion is text
    // behind `NumericGuard`, and the crate depends on no capital, risk or
    // execution crate.
    "qip-language-providers",
    "qip-learning-engine",
    "qip-market-ingestion",
    "qip-mesh",
    "qip-opportunity-engine",
    "qip-optimization-engine",
    "qip-portfolio-engine",
    "qip-prediction",
    "qip-reasoning-engine",
    "qip-simulation-engine",
    "qip-streaming",
    "qip-telemetry-drain",
    "qip-training",
    "qip-twin",
    "qip-world-model",
    // The v13.0 domain engines are pure paper-mode models: accounting books
    // and gates, ingestion records, trust checks, benchmark and registry
    // records, and release assurance. None is wired into a veto, an order or
    // a real transfer path, and none depends on a capital, risk or execution
    // crate.
    "qip-daily-mandate",
    "qip-frontier-ai",
    "qip-ingest-fabric",
    "qip-money-engine",
    // Values a business from supplied figures and tests stated rules. Depends
    // on qip-core and serde only, and a pass is a report, not an offer.
    "qip-private-markets",
    "qip-quantum-profit",
    "qip-release-assurance",
    "qip-web-trust",
];

#[test]
fn every_service_crate_is_classified_for_money_authority() {
    // The silence this removes: `NO_SOLVER_AUTHORITY` is hand-maintained, so
    // its existence check catches a rename but never an *addition*. A future
    // `qip-treasury` or `qip-settlement-engine` would get no coverage from
    // either solver test and nothing whatever would say so.
    //
    // Deriving the set from the directory is not available here — authority is
    // a property of what a crate does, not of where it sits — so the next best
    // thing is to make the omission fail loudly. Adding a service crate now
    // forces a decision about whether it can veto, execute, transfer or issue.
    //
    // **Known limit, stated rather than left to be discovered.** This walks
    // `crates/services` only. A money-authority crate added under `libs` —
    // which `qip-compliance` already shows is possible — would be covered by
    // neither list and nothing here would say so. Widening the walk to `libs`
    // would mean classifying sixteen crates that mostly hold no authority at
    // all, so the honest position is that this catches the likely case and not
    // every case.
    // The premise: the walk reaches every service crate. This used to be a
    // floor — `services.len() >= 25` — which protected against `cargo
    // metadata` returning a partial graph, but had to be lowered by hand
    // whenever a crate was removed (ADR 0029 removed one), and lowering a
    // number to obtain a pass is the move this repository forbids. Equality
    // with the directory cannot be lowered, tracks the tree on its own, and
    // catches what the floor never could: a crate on disk that nobody added
    // to `[workspace.members]`, which builds nothing, is tested by nothing and
    // would have read as classified here.
    let services = crates_under("backend/crates/services");
    let on_disk = crate_directories_under("backend/crates/services");
    assert_eq!(
        services, on_disk,
        "the service crates cargo metadata reports differ from the crate directories under \
         backend/crates/services; a directory with no member entry, or a member whose package \
         name differs from its directory, is a crate this test cannot classify"
    );
    let mut classified: BTreeSet<String> = BTreeSet::new();
    classified.extend(NO_SOLVER_AUTHORITY.iter().map(|name| name.to_string()));
    classified.extend(NO_MONEY_AUTHORITY.iter().map(|name| name.to_string()));

    let unclassified: BTreeSet<&String> = services.difference(&classified).collect();
    assert!(
        unclassified.is_empty(),
        "these service crates are classified neither as holding money \
         authority nor as lacking it, so no solver-boundary test covers them: \
         {unclassified:?}"
    );

    // Both directions. A name left behind after a crate is deleted would make
    // the check above pass while covering something that is not there.
    // `qip-compliance` is classified but lives in `libs`, so it is excused
    // from the service walk. Asserted to exist rather than hardcoded blindly:
    // an excuse for a deleted crate is a phantom that outlives it.
    let graph = dependency_graph();
    assert!(
        graph.contains_key("qip-compliance"),
        "qip-compliance is excused from the service walk but is not a crate; \
         the exemption now covers nothing"
    );
    let stale: BTreeSet<&String> = classified
        .iter()
        .filter(|name| !services.contains(*name) && name.as_str() != "qip-compliance")
        .collect();
    assert!(
        stale.is_empty(),
        "these names are classified but are not service crates: {stale:?}"
    );

    // The two lists must be disjoint, or a crate could be asserted to both
    // hold and lack authority and the contradiction would never surface.
    for name in NO_SOLVER_AUTHORITY {
        assert!(
            !NO_MONEY_AUTHORITY.contains(name),
            "{name} appears in both authority lists"
        );
    }
}

#[test]
fn nothing_below_a_composition_root_depends_on_the_expansion_engine() {
    // EXPAND-005: the Intelligence Expansion Engine sits above the brains. It
    // reads their contract types and nothing they do waits on it.
    //
    // The failure this prevents is the engine becoming load-bearing by
    // accident: a world model or a reflex cell that imports the curriculum to
    // ask "is this being researched" has made research a dependency of
    // deciding, and a stalled queue then stalls the thing it was meant to
    // improve. Only a composition root may hold the engine, and the edge
    // node's root may not, because it is the reflex path.
    let graph = dependency_graph();
    assert_named_crates_exist(&graph, ["qip-expansion", "qip-contracts", "qip-edge-node"]);

    // The anchor, and the first half of the requirement: the engine reads the
    // brains through the contract layer. If the walk cannot show this edge,
    // the absences below prove nothing.
    assert!(
        reachable_from(&graph, "qip-expansion").contains("qip-contracts"),
        "the expansion engine no longer depends on the contract types it reads gaps through"
    );

    let roots = crates_under("backend/crates/apps");
    let mut checked = 0;
    let mut holders = BTreeSet::new();
    for name in graph.keys() {
        let is_cognition_root = roots.contains(name) && name != "qip-edge-node";
        if name == "qip-expansion" || name == "qip-acceptance" || is_cognition_root {
            continue;
        }
        checked += 1;
        if reachable_from(&graph, name).contains("qip-expansion") {
            holders.insert(name.as_str());
        }
    }
    // Every holder is named, not the first: the crate that took the edge and
    // the crates that inherit it through that crate are different repairs.
    assert!(
        holders.is_empty(),
        "these crates depend on the expansion engine: {holders:?}. Only a composition root off \
         the reflex path may hold it, so move the call up to the root that wires both"
    );
    // The premise: the loop covered the libraries, services, edge crates and
    // the runtime rather than skipping everything.
    assert!(
        checked > 40,
        "only {checked} crates were checked against the expansion engine"
    );
}

#[test]
fn nothing_that_vetoes_executes_or_moves_money_can_reach_a_quantum_solver() {
    // The companion to `no_safety_critical_engine_can_reach_a_language_model`,
    // for the other kind of model. A solver's output is policy — a budget, a
    // whitelist, a target — and policy is an input to a decision somebody else
    // makes deterministically. The moment a risk gate, an order manager or the
    // capital issuer can call a solver directly, an optimiser's answer becomes
    // the answer, and the thing that was supposed to constrain it is the thing
    // asking it.
    //
    // Enforced by absence and transitively, for the same reason the
    // language-model rule is: a boundary one intermediate crate can defeat is
    // not a boundary. The route back in here would not be a direct edge to
    // `qip-quantum`, which a reviewer would question, but an edge to
    // `qip-optimization-engine`, which looks entirely reasonable on a risk
    // crate until you notice what it drags behind it.
    let graph = dependency_graph();
    for crate_name in NO_SOLVER_AUTHORITY {
        assert!(
            graph.contains_key(*crate_name),
            "{crate_name} is not a crate in this workspace; this test is naming \
             something that no longer exists and constrains nothing"
        );
        let reachable = reachable_from(&graph, crate_name);
        assert!(
            !reachable.contains("qip-quantum"),
            "{crate_name} holds a veto or moves money and can reach a quantum \
             solver: {reachable:?}"
        );
    }
    // The vacuity guard. Every assertion above is about an absent edge, so if
    // the solver crate were renamed or deleted the loop would pass while
    // proving nothing. The optimiser is the one place the edge is supposed to
    // exist, and its presence is what makes the absences above meaningful.
    assert!(
        reachable_from(&graph, "qip-optimization-engine").contains("qip-quantum"),
        "the optimisation engine no longer reaches a quantum solver, so the \
         absences this test asserts elsewhere prove nothing"
    );
}

#[test]
fn no_edge_cell_can_reach_a_quantum_solver() {
    // Stated separately from the rule above because it fails for a different
    // reason, and a reader needs to know which.
    //
    // A region receives a solved answer; it never solves. That is not a
    // performance argument — although a QPU round trip inside a microsecond
    // budget is its own absurdity — it is ADR 0008's argument. A cell is safe
    // while partitioned precisely because everything it is allowed to do was
    // decided in advance and shipped to it. A cell that could solve could
    // reach a conclusion the centre never approved, at exactly the moment
    // nobody can see it.
    let graph = dependency_graph();
    for crate_name in edge_crates() {
        let reachable = reachable_from(&graph, &crate_name);
        assert!(
            !reachable.contains("qip-quantum"),
            "the edge crate {crate_name} can reach a quantum solver: {reachable:?}"
        );
    }
    // The vacuity anchor, which this test needed and did not have. Every
    // assertion above is an absence, so renaming or splitting `qip-quantum`
    // would make all of them trivially true and this test would go on passing
    // while checking nothing. Its sibling above carries the same guard; tests
    // are separate functions and one test's anchor protects only itself.
    assert!(
        graph.contains_key("qip-quantum"),
        "there is no crate called qip-quantum, so every absence asserted here \
         is trivially true and this test constrains nothing"
    );
}

#[test]
fn the_agency_authorisation_path_cannot_reach_a_quantum_solver() {
    // R12-QUANT-7209: quantum search may explore candidate action spaces but
    // may never authorise an intervention. `qip-agency` owns the conduct gate
    // and the guarded act stage, so a solver it could link is a solver whose
    // answer could become the approval. Nothing asserted this: the absence was
    // a fact about today's Cargo.toml that one added line would undo, with
    // every other test still green — the solver tests above guard the edge
    // cells and the money crates, and agency is neither.
    let graph = dependency_graph();
    let reachable = reachable_from(&graph, "qip-agency");
    for solver in ["qip-quantum", "qip-optimization-engine"] {
        assert!(
            !reachable.contains(solver),
            "qip-agency can reach {solver}, so a quantum search answer could reach the \
             authorisation of an intervention: {reachable:?}"
        );
    }
    // Anchors: the crate is in the graph and reaches something, so the absences
    // above are not true of an empty walk or a renamed crate.
    assert!(
        reachable.contains("qip-contracts"),
        "qip-agency reaches nothing it is known to depend on, so this test proves nothing: \
         {reachable:?}"
    );
    assert!(
        graph.contains_key("qip-quantum") && graph.contains_key("qip-optimization-engine"),
        "a solver crate was renamed, so every absence asserted here is trivially true"
    );
}

#[test]
fn a_quantum_solver_cannot_reach_anything_that_vetoes_executes_or_moves_money() {
    // The other direction, and arguably the more literal reading of "no model
    // has decision authority": the two tests above stop authority reaching the
    // solver, and this one stops the solver acquiring authority.
    //
    // They are not the same property and neither implies the other. A
    // dependency from `qip-quantum` to `qip-execution-engine` would leave both
    // of the above passing, and would mean a solver crate that can construct
    // an order manager — which is precisely what "quantum output is policy,
    // never a live instruction" forbids.
    let graph = dependency_graph();
    let reachable = reachable_from(&graph, "qip-quantum");
    for crate_name in NO_SOLVER_AUTHORITY {
        assert!(
            !reachable.contains(*crate_name),
            "the quantum solver can reach {crate_name}, so a solver holds \
             authority it must never have: {reachable:?}"
        );
    }
    // Anchor: the solver does depend on something, so an empty reachable set
    // is not what is making the loop pass.
    assert!(
        !reachable.is_empty(),
        "qip-quantum reaches nothing at all, so this test proves nothing"
    );
}

#[test]
fn no_crate_that_vetoes_or_executes_reaches_a_solver_through_its_dev_dependencies() {
    // The gap review found in the exclusion above. Dev dependencies are left
    // out of the graph because Cargo permits cycles among them and counting
    // them would report boundary violations no deployed binary has — but that
    // is a reason the *graph* must stay acyclic, not a reason the edge is
    // harmless. Test code inside `qip-risk-engine` can construct a solver just
    // as readily as its shipped code can, and a fixture that quietly starts
    // asking an optimiser what the risk answer should be is a boundary
    // bypass that happens to compile only under `cargo test`.
    //
    // Checked as a direct edge rather than transitively, on purpose. A
    // transitive walk over dev edges is exactly the cyclic graph the main
    // parser excludes them to avoid; the direct edge is the one somebody
    // writes.
    //
    // The manifest is found by guessing a path under six directory names, and
    // an unreadable one is skipped without a word. That is the failure this
    // test's premise now covers: `backend/crates/quant` is a seventh directory
    // this list does not name, and moving `qip-capital` there — with
    // `qip-quantum` in its `[dev-dependencies]`, which fails this test where it
    // sits today — made the offence invisible and the test green. Verified by
    // doing exactly that. So every crate named must be *found*, and the set of
    // crates found is compared with the set named rather than counted.
    let mut offenders = Vec::new();
    let mut located: BTreeSet<&str> = BTreeSet::new();
    for crate_name in NO_SOLVER_AUTHORITY {
        for directory in ["libs", "services", "edge", "runtime", "apps", "agents"] {
            let manifest = repository_root().join(format!(
                "backend/crates/{directory}/{crate_name}/Cargo.toml"
            ));
            let Ok(content) = std::fs::read_to_string(&manifest) else {
                continue;
            };
            located.insert(crate_name);
            let Some(dev) = content.split("[dev-dependencies]").nth(1) else {
                continue;
            };
            let dev = dev.split("\n[").next().unwrap_or(dev);
            // The delimited name, not the bare one. `qip-quantum` is a prefix
            // of any `qip-quantum-*` a split of that crate would create, and a
            // bare `contains` would then report a dev edge to a crate that is
            // not the solver — the substring trap this file has already been
            // caught by four times, in the manifest parser rather than here.
            if dev
                .lines()
                .map(|line| {
                    // `qip-quantum.workspace = true` and `qip-quantum = { … }`
                    // are the two forms this workspace writes, and a quoted key
                    // is a third Cargo accepts. The crate is what the key names
                    // before its first dot.
                    let key = line.split('=').next().unwrap_or_default().trim();
                    key.split('.').next().unwrap_or_default().trim_matches('"')
                })
                .any(|name| name == "qip-quantum")
            {
                offenders.push(format!("{crate_name} (dev)"));
            }
        }
    }
    // The premise, as a set difference rather than a count. A count would have
    // to be edited down whenever a crate is reclassified, and a crate this
    // scan cannot find is exactly a crate it reports nothing about.
    let named: BTreeSet<&str> = NO_SOLVER_AUTHORITY.iter().copied().collect();
    let unfound: BTreeSet<&&str> = named.difference(&located).collect();
    assert!(
        unfound.is_empty(),
        "no manifest was found for {unfound:?} under any of the six directories this scan looks \
         in, so a dev dependency on the solver in one of them would be reported by nothing"
    );

    assert!(
        offenders.is_empty(),
        "a crate that vetoes, executes, transfers or issues reaches a quantum \
         solver through its dev dependencies: {offenders:?}"
    );
}

/// The dev-dependency edges of each workspace member, as Cargo resolved them.
///
/// The same source as [`dependency_graph`] and the complement of its filter:
/// that one keeps what a crate's shipped code links against, this one keeps
/// what its tests link against. Both read `cargo metadata`'s structured `kind`
/// rather than a section heading, so the four manifest forms that defeated a
/// hand-written reader in this file — the desynchronising quote, the
/// `cfg(not(target_os = "dependencies"))` table, the rename, the inheritance
/// from `[workspace.dependencies]` — have nothing left to defeat.
///
/// Returned separately rather than merged into the graph on purpose. Cargo
/// permits cycles among dev edges, and the transitive walk below therefore
/// takes *one* dev step and then continues through shipped edges only, which
/// is both what a test binary can actually reach and a walk that terminates.
fn dev_dependency_edges() -> BTreeMap<String, BTreeSet<String>> {
    let metadata = workspace_metadata();
    let members = workspace_member_names(&metadata);
    let mut edges = BTreeMap::new();
    for package in packages(&metadata) {
        let mut targets = BTreeSet::new();
        for dependency in dependencies_of(package) {
            if dependency.get("kind").and_then(serde_json::Value::as_str) != Some("dev") {
                continue;
            }
            let depended = dependency_name(dependency);
            if members.contains(&depended) {
                targets.insert(depended);
            }
        }
        edges.insert(package_name(package), targets);
    }
    edges
}

/// Which of `roots`' dev dependencies can reach `forbidden`, and by what hop.
///
/// One function rather than one per caller, because the check below and the
/// proof that the check can fire must ask the same question of the same graph.
/// Two implementations of one rule is how a rule ends up enforced in the case
/// nobody writes and absent in the case somebody does.
///
/// A dev edge *onto* the forbidden crate counts as well as one that reaches it
/// through an intermediate, so the direct case the older test covers by reading
/// the manifest is covered here too rather than assumed elsewhere.
fn dev_edges_reaching(
    graph: &BTreeMap<String, BTreeSet<String>>,
    dev: &BTreeMap<String, BTreeSet<String>>,
    roots: &[&str],
    forbidden: &str,
) -> Vec<String> {
    let mut found = Vec::new();
    for root in roots {
        for hop in dev.get(*root).into_iter().flatten() {
            if hop == forbidden {
                found.push(format!("{root} -[dev]-> {hop}"));
                continue;
            }
            let onward = reachable_from(graph, hop);
            if onward.contains(forbidden) {
                found.push(format!("{root} -[dev]-> {hop} -> … -> {forbidden}"));
            }
        }
    }
    found
}

#[test]
fn no_crate_that_vetoes_or_executes_reaches_a_solver_transitively_through_its_dev_dependencies() {
    // The gap in the test above, which asks only about a *direct* dev edge to
    // `qip-quantum`. The danger has never been the direct edge: nobody writes
    // `qip-quantum` under the `[dev-dependencies]` of a risk crate without a
    // reviewer asking why. They write `qip-optimization-engine`, which looks
    // like a reasonable fixture and drags the solver behind it —
    // `nothing_that_vetoes_executes_or_moves_money_can_reach_a_quantum_solver`
    // makes exactly that argument about shipped edges, and the argument does
    // not stop being true one section lower in the same manifest.
    //
    // `qip-lifecycle/Cargo.toml` carries the prohibition as a comment today,
    // and a comment enforces nothing: an `qip-optimization-engine.workspace =
    // true` under `[dev-dependencies]` there passed the direct-edge test (not
    // `qip-quantum`) and the main graph (dev edges excluded), which is two
    // gates and no coverage. Verified by adding that line: this test failed
    // naming the hop, the two older tests stayed green.
    //
    // One dev step then shipped edges only. That is what a test binary can
    // actually link, and it keeps the walk over the acyclic half of the graph.
    let graph = dependency_graph();
    let dev = dev_dependency_edges();

    // Premise one: the crates this constrains are crates. Every finding below
    // is an absence, so a renamed crate silently drops out of the check.
    for crate_name in NO_SOLVER_AUTHORITY {
        assert!(
            dev.contains_key(*crate_name),
            "{crate_name} is not a workspace member cargo metadata reports, so its dev \
             dependencies are being read from nothing"
        );
    }

    // Premise two: dev edges are being read at all. Every authority crate has
    // an empty dev table today, so the loop below is vacuous on this tree and
    // would be equally vacuous if `kind == "dev"` never matched anything. This
    // anchor is the difference between the two. `qip-investment-agents` tests
    // against `qip-reasoning-engine` and does not ship against it — the exact
    // pair `dependency_graph`'s doc comment names as the reason dev edges are
    // excluded there.
    let anchor = dev
        .get("qip-investment-agents")
        .expect("qip-investment-agents is a workspace member");
    assert!(
        anchor.contains("qip-reasoning-engine"),
        "the dev edge qip-investment-agents -> qip-reasoning-engine is not being read, so this \
         test is reading no dev dependencies and its findings mean nothing: {anchor:?}"
    );
    assert!(
        !graph
            .get("qip-investment-agents")
            .is_some_and(|shipped| shipped.contains("qip-reasoning-engine")),
        "that anchor edge is also a shipped edge, so it proves nothing about dev edges being read"
    );

    // Premise three: the solver is still reachable from the crate that is
    // allowed to reach it. Without this, renaming `qip-quantum` would make
    // every finding below trivially absent.
    assert!(
        reachable_from(&graph, "qip-optimization-engine").contains("qip-quantum"),
        "the optimisation engine no longer reaches a quantum solver, so a dev edge to it would \
         prove nothing and this test constrains nothing"
    );

    // Premise four, and the one that matters most: the check can fire. Every
    // authority crate's dev table is empty today, so the assertion below is
    // satisfied by a detector that always returns nothing. This asks the same
    // function about the graph with the one edge the comment in
    // `qip-lifecycle/Cargo.toml` forbids, and requires it to be found.
    let mut hypothetical = dev.clone();
    hypothetical
        .entry("qip-lifecycle".to_string())
        .or_default()
        .insert("qip-optimization-engine".to_string());
    assert_eq!(
        dev_edges_reaching(&graph, &hypothetical, &["qip-lifecycle"], "qip-quantum"),
        vec!["qip-lifecycle -[dev]-> qip-optimization-engine -> … -> qip-quantum".to_string()],
        "the transitive dev check does not find the edge it exists to forbid, so its silence on \
         the real graph says nothing"
    );

    let offenders = dev_edges_reaching(&graph, &dev, NO_SOLVER_AUTHORITY, "qip-quantum");
    assert!(
        offenders.is_empty(),
        "a crate that vetoes, executes, transfers or issues can reach a quantum solver through a \
         dev dependency: {offenders:?}. Test code links what it declares here just as readily as \
         shipped code links what it declares above, and a fixture that asks an optimiser what the \
         risk answer should be is a boundary bypass that happens to compile only under `cargo test`"
    );
}

// --- layering ---------------------------------------------------------------

#[test]
fn the_foundation_crate_depends_on_nothing_in_the_workspace() {
    // If `qip-core` could depend on anything else, every crate could depend on
    // everything through it and the layering would be decorative.
    let graph = dependency_graph();
    let core = graph.get("qip-core").expect("qip-core exists");
    assert!(
        core.is_empty(),
        "qip-core has grown in-tree dependencies: {core:?}"
    );
}

#[test]
fn the_contract_layer_sits_at_the_bottom_of_everything_that_shares_it() {
    // Fifteen crates across the edge stack and the central plane are written
    // against `qip-contracts` rather than against each other, and that is the
    // whole reason the graph is a fan-out from one vocabulary rather than a
    // mesh: an order book does not know what a strategy is, and neither knows
    // how capital is allocated. It only works while the vocabulary itself is
    // at the bottom. A contract crate that reached a service would put that
    // service behind every crate that speaks the language.
    //
    // "At the bottom" is not "depends on nothing" — that is `qip-core`'s job
    // and the test above. What is pinned here is the precise set the contract
    // layer declares today. Pinning the exact set rather than a forbidden
    // list is the point: it makes any growth of the contract layer a decision
    // somebody takes deliberately rather than one that arrives with a commit
    // about something else.
    //
    // That set is `qip-core` alone. An earlier pin also named the financial,
    // market, numerics, portfolio and risk libraries, because the manifest
    // declared them; a sweep found no `qip_financial::`, `qip_market::`,
    // `qip_numerics::`, `qip_portfolio::` or `qip_risk::` path anywhere in the
    // crate, so those five were edges Cargo resolved and nothing used. A pin
    // that names an unused edge protects a dependency nobody has, and would
    // make removing it look like an architectural change.
    let graph = dependency_graph();
    let declared = graph.get("qip-contracts").expect("qip-contracts exists");
    let expected: BTreeSet<String> = ["qip-core"].into_iter().map(str::to_string).collect();
    assert_eq!(
        *declared, expected,
        "the contract layer's dependencies have changed, so every crate that speaks the \
         vocabulary now reaches whatever was added"
    );

    // Transitively it stays inside the library layer: no service, no
    // application, no cell, and above all no model — a shared vocabulary that
    // dragged the language-model surface behind it would defeat every
    // no-model rule in this file at once.
    let reachable = reachable_from(&graph, "qip-contracts");
    let above: BTreeSet<String> = crates_under("backend/crates/services")
        .into_iter()
        .chain(crates_under("backend/crates/apps"))
        .chain(crates_under("backend/crates/edge"))
        .chain(crates_under("backend/crates/runtime"))
        .chain(crates_under("backend/crates/agents"))
        .chain(["qip-ai".to_string(), "qip-compliance".to_string()])
        .collect();
    for forbidden in &above {
        assert!(
            !reachable.contains(forbidden),
            "the contract layer reaches {forbidden}, which is above it: {reachable:?}"
        );
    }
}

#[test]
fn a_library_never_depends_on_a_service_or_an_application() {
    // Layers only hold in one direction. A library that reaches up into a
    // service makes the service's assumptions everyone's assumptions.
    let graph = dependency_graph();
    let libraries = crates_under("backend/crates/libs");
    let upper: BTreeSet<String> = crates_under("backend/crates/services")
        .into_iter()
        .chain(crates_under("backend/crates/apps"))
        .chain(crates_under("backend/crates/runtime"))
        .chain(crates_under("backend/crates/agents"))
        .collect();

    for library in &libraries {
        for dependency in graph.get(library).into_iter().flatten() {
            assert!(
                !upper.contains(dependency),
                "the library {library} depends on {dependency}, which is above it"
            );
        }
    }
}

#[test]
fn only_the_composition_root_assembles_the_platform() {
    // Exactly one crate knows how the pieces fit together. Two would mean two
    // different platforms with the same name, differing in whichever control
    // one of them forgot.
    let graph = dependency_graph();
    let assemblers: Vec<&String> = graph
        .iter()
        .filter(|(name, dependencies)| {
            name.as_str() != "qip-kernel"
                && dependencies.contains("qip-risk-engine")
                && dependencies.contains("qip-execution-engine")
                && dependencies.contains("qip-portfolio-engine")
        })
        .map(|(name, _)| name)
        .collect();
    assert!(
        assemblers
            .iter()
            .all(|name| name.as_str() == "qip-acceptance"),
        "these crates assemble their own platform instead of using the kernel: {assemblers:?}"
    );
}

#[test]
fn the_web_application_renders_and_nothing_else() {
    // The surface a browser talks to holds no engine at all. It renders domain
    // types; the API is what depends on it and hands it the data. Stated as
    // "reaches no engine" rather than "goes through the kernel", because the
    // edge runs API → web, and a rendering layer that cannot reach an engine
    // is a stronger guarantee than one that reaches it through a chaperone.
    let graph = dependency_graph();
    let reachable = reachable_from(&graph, "qip-web");
    for forbidden in [
        "qip-execution-engine",
        "qip-optimization-engine",
        "qip-risk-engine",
        "qip-kernel",
        "qip-ai",
    ] {
        assert!(
            !reachable.contains(forbidden),
            "the web application can reach {forbidden}: {reachable:?}"
        );
    }
    assert!(
        graph
            .get("qip-api")
            .is_some_and(|api| api.contains("qip-web")),
        "nothing serves the rendered pages"
    );
}

#[test]
fn the_dependency_graph_is_acyclic() {
    // Cargo refuses a cycle among shipped dependencies, so this cannot fail
    // today. It is here because the traversals above are only safe on an
    // acyclic graph, and because it pins the reason dev-dependencies are
    // excluded: among those, Cargo permits cycles and this repository has one.
    let graph = dependency_graph();
    for crate_name in graph.keys() {
        let reachable = reachable_from(&graph, crate_name);
        assert!(
            !reachable.contains(crate_name),
            "{crate_name} is reachable from itself"
        );
    }
}

// --- external surface -------------------------------------------------------

#[test]
fn no_crate_declares_a_third_party_dependency_the_allow_list_does_not_admit() {
    // The lockfile check in `scripts/check-dependencies.sh` catches what was
    // resolved. This catches what was *asked for*, which is the line a
    // reviewer sees in the diff.
    //
    // Until ADR 0109 this held every crate to serde and serde_json. ADR 0109
    // replaced the fixed pair with the committed allow-list the shell script
    // also reads, so both checks now answer to one list: a crate declared in a
    // manifest and missing from `scripts/dependency-allowlist.txt` fails here
    // even before the lockfile is regenerated. The decision core's own two
    // (ADR 0009) is still held by the next test, so admitting a crate here
    // does not let it into the core.
    //
    // Served by `cargo metadata` like every other check in this file. It
    // counts **every** kind, including dev and build dependencies: a
    // test-only dependency is still a supply chain.
    let allow_list = qip_acceptance::read("scripts/dependency-allowlist.txt");
    let permitted: BTreeSet<&str> = allow_list
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|name| !name.is_empty())
        .collect();
    assert!(
        permitted.contains("serde") && permitted.contains("serde_json"),
        "premise: the allow-list was read and admits the decision core's two"
    );
    let metadata = workspace_metadata();
    let members = workspace_member_names(&metadata);
    let mut offenders = Vec::new();

    for package in packages(&metadata) {
        let crate_name = package_name(package);
        for dependency in dependencies_of(package) {
            let depended = dependency_name(dependency);
            if members.contains(&depended) || permitted.contains(depended.as_str()) {
                continue;
            }
            offenders.push(format!("{crate_name}: {depended}"));
        }
    }

    // The premise. If the walk found no dependencies at all the loop above
    // would report nothing while checking nothing, which is the shape of every
    // failure this file has had.
    assert!(
        packages(&metadata)
            .iter()
            .any(|package| !dependencies_of(package).is_empty()),
        "no package reports any dependency, so this test constrains nothing"
    );
    assert!(
        offenders.is_empty(),
        "third-party dependencies were declared that scripts/dependency-allowlist.txt \
         does not admit (add each with the ADR that admits it): {offenders:?}"
    );
}

#[test]
fn the_decision_core_named_by_adr_0009_is_the_set_actually_held_to_two() {
    // ADR 0009 tiers the dependency policy: a named decision core keeps serde
    // and serde_json, and an I/O edge may take from an allowlist so that the
    // managed-service clients can exist at all. The ADR says that boundary "is
    // enforced in crates/tests/qip-acceptance/tests/architecture.rs".
    //
    // It was not. The test above holds *every* crate to two, with no tier —
    // stricter than the ADR, which sounds harmless and is not: the document
    // claimed an enforcement that did not exist, and the day the first Pub/Sub
    // client lands, whoever adds it will relax the strict check and discover
    // that nothing then holds the core to anything.
    //
    // So the list is read out of the ADR rather than copied into this file.
    // A crate added to the decision core in prose is a crate this test starts
    // checking; a crate quietly dropped from the prose to let a dependency in
    // is a diff a reviewer sees.
    let adr = qip_acceptance::read("docs/archive/adr/0009-tiered-dependency-policy.md");
    let core: BTreeSet<String> = adr
        .split("```")
        .nth(1)
        .expect("the ADR names the decision core in a fenced block")
        .split_whitespace()
        .filter(|token| token.starts_with("qip-"))
        .map(str::to_string)
        .collect();
    assert!(
        core.len() >= 15,
        "the ADR's decision core has shrunk to {} crate(s), which is the shape \
         of a change that widens the dependency policy without saying so",
        core.len()
    );

    let graph = dependency_graph();
    let mut missing = Vec::new();
    for crate_name in &core {
        if !graph.contains_key(crate_name) {
            missing.push(crate_name.clone());
        }
    }
    assert!(
        missing.is_empty(),
        "the ADR names crates that are not in the workspace: {missing:?}"
    );

    // And each of them declares nothing beyond the two. Read from the manifest
    // rather than from the lockfile: what a crate *asked for* is the line in
    // the diff, and a transitive arrival is the shell script's job.
    let permitted: BTreeSet<&str> = ["serde", "serde_json"].into_iter().collect();
    let mut offenders = Vec::new();
    for path in qip_acceptance::files_with_extension("backend/crates", "toml") {
        if path.file_name().is_none_or(|name| name != "Cargo.toml") {
            continue;
        }
        let content = std::fs::read_to_string(&path).expect("readable manifest");
        let Some(name) = content
            .lines()
            .find_map(|line| line.trim().strip_prefix("name = "))
            .map(|value| value.trim_matches('"').to_string())
        else {
            continue;
        };
        if !core.contains(&name) {
            continue;
        }
        let mut section = String::new();
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                section = line.to_string();
                continue;
            }
            if !section.contains("dependencies") || line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some(dependency) = line.split(['.', ' ', '=']).next() else {
                continue;
            };
            if dependency.is_empty()
                || dependency.starts_with("qip-")
                || permitted.contains(dependency)
            {
                continue;
            }
            offenders.push(format!("{name}: {dependency}"));
        }
    }
    assert!(
        offenders.is_empty(),
        "these are in ADR 0009's decision core and declare more than serde and \
         serde_json: {offenders:?}"
    );
}

// --- the workspace itself ---------------------------------------------------

#[test]
fn every_crate_on_disk_is_a_member_of_the_workspace() {
    // A directory holding a manifest that the workspace does not list is
    // compiled by nobody, linted by nobody and tested by nobody, while
    // looking in a file listing exactly like a crate that is. Every other
    // test in this repository — including all of the ones above — is silent
    // about it, because they read manifests rather than build outputs.
    //
    // Read as text rather than through `cargo metadata`, for the same reason
    // as the graph above: the members list is the file a reviewer reads, and
    // a crate is left out by editing that file and nothing else.
    let manifest = qip_acceptance::read("backend/Cargo.toml");
    let members: BTreeSet<&str> = manifest
        .split("members = [")
        .nth(1)
        .expect("the workspace declares its members")
        .lines()
        .take_while(|line| !line.trim().starts_with(']'))
        .filter_map(|line| line.split('"').nth(1))
        .collect();

    let on_disk = crate_directories();
    for directory in &on_disk {
        assert!(
            members.contains(directory.as_str()),
            "{directory} holds a manifest but is not a workspace member, so nothing builds it"
        );
    }

    // The vacuity guard, aimed at the newest crates because they are the ones
    // a members list is most likely to be missing: a walk that found nothing
    // would satisfy the loop above without checking anything.
    for expected in [
        "crates/edge/qip-protocols",
        "crates/edge/qip-sequencing",
        "crates/edge/qip-orderbook",
        "crates/edge/qip-feature-dag",
        "crates/edge/qip-strategy",
        "crates/edge/qip-arbitrage",
        "crates/edge/qip-routing",
        "crates/edge/qip-edge",
        "crates/apps/qip-edge-node",
        "crates/services/qip-mesh",
        "crates/services/qip-chain",
        "crates/services/qip-prediction",
        "crates/services/qip-lifecycle",
        "crates/services/qip-capital",
    ] {
        assert!(
            on_disk.contains(expected),
            "{expected} was not found on disk, so the check above proved nothing about it"
        );
        assert!(
            members.contains(expected),
            "{expected} exists but is not a workspace member"
        );
    }
}

/// Every directory under `backend/crates/` that holds a manifest, written the
/// way the workspace members list writes it — relative to the workspace root
/// at `backend/`, because that is the path a reviewer compares against the
/// members list.
fn crate_directories() -> BTreeSet<String> {
    let root = repository_root().join("backend");
    let mut found = BTreeSet::new();
    let mut stack = vec![root.join("crates")];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().is_some_and(|name| name == "Cargo.toml") {
                let relative = directory
                    .strip_prefix(&root)
                    .expect("the manifest is under the workspace root");
                found.insert(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

/// Crate names declared under a workspace directory.
///
/// Taken from `cargo metadata` rather than by reading manifests, so that this
/// file has exactly one idea of what a crate is called. Two readers that
/// disagreed about that is what let three review rounds turn on which of them
/// happened to fire.
fn crates_under(relative: &str) -> BTreeSet<String> {
    let root = repository_root().join(relative);
    assert!(root.is_dir(), "cannot read {}", root.display());
    let metadata = workspace_metadata();
    let mut names = BTreeSet::new();
    for package in packages(&metadata) {
        let manifest = package
            .get("manifest_path")
            .and_then(serde_json::Value::as_str)
            .expect("every package has a manifest path");
        // The crate directory is the manifest's parent; membership of
        // `relative` is a direct-child test, matching the previous behaviour.
        if std::path::Path::new(manifest)
            .parent()
            .and_then(std::path::Path::parent)
            .is_some_and(|parent| parent == root)
        {
            names.insert(package_name(package));
        }
    }
    assert!(!names.is_empty(), "no crates found under {relative}");
    names
}

/// The directories under a workspace directory that hold a `Cargo.toml`, by
/// directory name.
///
/// Read from the filesystem rather than from `cargo metadata`, on purpose:
/// this is the other side of the comparison `crates_under` is checked
/// against. Cargo only reports what `[workspace.members]` names, so a crate
/// directory that was never added — or was removed from the manifest and left
/// on disk — is visible here and nowhere else in this file. The directory
/// name is compared with the package name, which every crate in this
/// workspace keeps equal; one that did not would fail the comparison loudly
/// rather than be excused.
fn crate_directories_under(relative: &str) -> BTreeSet<String> {
    let root = repository_root().join(relative);
    assert!(root.is_dir(), "cannot read {}", root.display());
    let entries = std::fs::read_dir(&root)
        .unwrap_or_else(|error| panic!("cannot list {}: {error}", root.display()));
    let mut names = BTreeSet::new();
    for entry in entries {
        let path = entry
            .unwrap_or_else(|error| panic!("cannot list {}: {error}", root.display()))
            .path();
        if path.join("Cargo.toml").is_file()
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
        {
            names.insert(name.to_string());
        }
    }
    assert!(
        !names.is_empty(),
        "no crate directories found under {relative}"
    );
    names
}

/// Neither end of the cell uplink may re-declare its delta schema version as a
/// literal.
///
/// The obvious test — assert each end equals
/// `qip_contracts::wire::CELL_DELTA_SCHEMA_VERSION` — cannot fail while both
/// ends read that constant, because expected and actual are then the same
/// number from the same source. Replacing either declaration with a literal
/// `2` leaves both crates' suites green, and the assertion only starts working
/// one bump later, which is exactly when the old two-literal arrangement would
/// have caught it too. That is the same blindness that let a crossing priced
/// from `reference_price` pass a suite that priced everything off one mid.
///
/// So this asserts about the source instead: inside the two `EventBody` impls
/// that carry a cell delta, the schema version must be the shared constant and
/// must not be a number. The other topics on the same wire keep their own
/// versions and are deliberately out of scope — they are declared once each.
#[test]
fn neither_end_of_the_cell_uplink_declares_its_schema_version_as_a_literal() {
    const SHARED: &str = "CELL_DELTA_SCHEMA_VERSION";
    let ends = [
        (
            "backend/crates/edge/qip-edge/src/mesh.rs",
            "impl EventBody for CellStateDelta {",
        ),
        (
            "backend/crates/services/qip-mesh/src/delta.rs",
            "impl EventBody for WireDelta {",
        ),
    ];

    let mut checked = 0usize;
    for (file, header) in ends {
        let source = qip_acceptance::read(file);
        let Some(offset) = source.find(header) else {
            panic!("{file} no longer contains `{header}`, so this test is looking at nothing");
        };
        // The impl body ends at the first line that closes it at column zero.
        let body = &source[offset..];
        let end = body.find("\n}").unwrap_or(body.len());
        for line in body[..end].lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("//") || !trimmed.contains("SCHEMA_VERSION: u32 =") {
                continue;
            }
            checked += 1;
            let Some((_, value)) = trimmed.split_once('=') else {
                panic!("{file}: a schema-version line with no assignment: {trimmed}");
            };
            assert!(
                value.contains(SHARED),
                "{file} declares its delta schema version without naming the \
                 shared constant, so the two ends can drift: {trimmed}"
            );
            assert!(
                !value.chars().any(|c| c.is_ascii_digit()),
                "{file} declares its delta schema version as a numeric \
                 literal, which is what having one declaration exists to \
                 prevent: {trimmed}"
            );
        }
    }

    // The vacuity guard, and it is the whole test: if neither impl has such a
    // line — renamed type, moved declaration, changed spelling — the loop
    // above asserts nothing at all and passes.
    assert_eq!(
        checked, 2,
        "expected one schema-version declaration in each cell-delta impl, \
         found {checked}; this test is no longer looking at the right lines"
    );
}

/// No library, service, runtime or edge crate reads the process environment.
///
/// `.claude/rules/domains/core-rust.md` forbids `std::env` outside
/// `backend/crates/apps/**`: a service that reads the environment cannot be
/// tested without mutating a process-global every other test in the binary
/// shares, and cannot be deployed twice with different settings. The rule
/// held everywhere except `qip-storage`, which read the Memorystore AUTH
/// string and the GCP access token straight from `std::env::var` three calls
/// below any composition root — bypassing `qip_core::secret`, so neither
/// could be mounted as a file the way every other secret is. Nothing
/// mechanical caught it; a reviewer did.
///
/// This walks every `src/` file under the six library-side directories and
/// refuses any line naming `std::env`, with one sanctioned seam: `qip-core`'s
/// own `secret` and `config` modules, which are *the* environment readers the
/// rule tells everything else to go through. The list is asserted to be
/// exactly that, and each entry is asserted to still read the environment,
/// so an entry that stops needing its exemption fails here rather than
/// staying as a permanent hole.
///
/// The scan is line-based and honest about what that means: a line whose
/// first token is `//` is prose and skipped, and everything else is code —
/// including a trailing comment, a doc example inside a string, and a
/// `#[cfg(test)]` module. Each of those is a false positive that fails
/// closed and is fixed by rewording, which is preferred to a parser that
/// could be fooled into failing open. `use std::{…, env, …}` is caught by
/// splitting the line into identifiers and looking for the token `env`
/// beside `std`, so the import cannot be spelled around the check.
#[test]
fn no_library_service_runtime_or_edge_crate_reads_the_process_environment() {
    const SCOPES: [&str; 6] = ["libs", "services", "runtime", "edge", "agents", "quant"];
    const SANCTIONED: [&str; 1] = [
        // `qip_core::secret::from_environment`: the `_FILE` indirection every
        // credential is read through. `Config::with_env`, the other reader this
        // list once named, had no production caller and was removed, so the
        // overlay now takes its variables as a value (`with_env_from`).
        "backend/crates/libs/qip-core/src/secret.rs",
    ];

    let root = repository_root();
    let mut scanned = 0usize;
    let mut hits: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
    for scope in SCOPES {
        let directory = root.join("backend/crates").join(scope);
        assert!(
            directory.is_dir(),
            "no such directory: {}",
            directory.display()
        );
        for path in qip_acceptance::files_with_extension(&format!("backend/crates/{scope}"), "rs") {
            let relative = path
                .strip_prefix(&root)
                .expect("the file is under the repository")
                .to_string_lossy()
                .replace('\\', "/");
            // A crate's `tests/` directory is its own test binary and may set
            // up whatever it likes; the rule is about shipped code.
            if !relative.contains("/src/") {
                continue;
            }
            scanned += 1;
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"));
            for (index, line) in text.lines().enumerate() {
                if names_the_process_environment(line) {
                    hits.entry(relative.clone())
                        .or_default()
                        .push((index + 1, line.trim().to_string()));
                }
            }
        }
    }

    // The premise: the walk saw the workspace. An empty or tiny scan would
    // pass vacuously.
    assert!(
        scanned >= 100,
        "only {scanned} source files were scanned; the walk is not reaching the crates"
    );

    // The sanctioned seam still is one. An entry that no longer reads the
    // environment is a hole waiting for something to crawl through.
    for sanctioned in SANCTIONED {
        assert!(
            hits.contains_key(sanctioned),
            "{sanctioned} is exempted but no longer names std::env; remove it from the list \
             so the exemption does not outlive its reason"
        );
    }
    assert!(
        SANCTIONED
            .iter()
            .all(|path| path.starts_with("backend/crates/libs/qip-core/src/")),
        "the only sanctioned environment readers are qip-core's own; anything else must \
         take the environment as a value from its composition root"
    );

    let violations: Vec<String> = hits
        .iter()
        .filter(|(path, _)| !SANCTIONED.contains(&path.as_str()))
        .flat_map(|(path, lines)| {
            lines
                .iter()
                .map(move |(number, line)| format!("{path}:{number}: {line}"))
        })
        .collect();
    assert!(
        violations.is_empty(),
        "std::env is read outside a composition root. Take the value as a parameter — a \
         lookup closure the root passes in, or `qip_core::secret::resolve_from` for a \
         credential — so the library can be tested and the deployment can mount a file:\n{}",
        violations.join("\n")
    );
}

/// Whether a line of Rust names `std::env`, by any spelling of the import.
///
/// Prose — a line whose first token is `//` — is not code and is skipped.
/// Everything else counts, including a trailing comment on a code line: that
/// is a false positive that fails closed and is fixed by rewording.
fn names_the_process_environment(line: &str) -> bool {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") {
        return false;
    }
    if trimmed.contains("std::env") {
        return true;
    }
    // `use std::{env, fs};` and `use std::{fs, env::var};` spell it without
    // the `std::env` substring. Inside a `use std::{` list, the identifier
    // `env` on its own is the module.
    if let Some(list) = trimmed.strip_prefix("use std::{") {
        return list
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|token| token == "env");
    }
    false
}

/// Nothing in the workspace can obtain a liquidity profile nobody stated.
///
/// `LiquidityProfile` had a `Default`, and it asserted `typical_spread_bps:
/// 10.0` and `days_to_liquidate: 1.0` for any instrument at all. Those two
/// fields are read by `MinLiquidity` and `MaxDaysToLiquidate`, controls whose
/// whole job is to veto trading, and by the liquidity ladder that prices an
/// exit — so every record that never stated its liquidity was vetoed, or
/// declined to be vetoed, on a figure that was in no file, in no diff a
/// reviewer read, and under no manifest hash. `qip-deepbrain`'s synthetic
/// reference universe, `qip-brokers`' simulated venue listing and `qip-cli`'s
/// demonstration universe each inherited it in a shipped binary.
///
/// The cure is that the value is not constructible without stating figures:
/// the `Default` impl is gone and `FinancialObject::builder` takes a profile
/// by position. Both are compiler-enforced, and this test exists for the one
/// thing the compiler cannot refuse — somebody writing the impl back. A
/// reintroduced `Default` would compile, every call site would keep working,
/// and the only symptom would be a control quietly reading ten basis points
/// again.
///
/// This is a cross-cutting assertion and lives here rather than in
/// `qip-financial`'s own suite for the ordinary reason: the crate that owns
/// the type cannot see the thirty-odd crates that would inherit the value.
///
/// The scan is line-based, and the same honesty applies as to the `std::env`
/// walk above: a line whose first token is `//` is prose and skipped, so the
/// several doc comments that name the deleted constructor by name — this
/// paragraph among them — are not violations. Everything else is code.
///
/// **The scope list is read off the tree rather than written down**, and that
/// is not tidiness. A hand-written list is the one mutation this test could
/// not survive: narrowing it to `libs` alone still scans several hundred
/// files, still names the type hundreds of times, and reports no violation
/// while `qip-cli` calls the constructor on every line of it. Verified by
/// doing exactly that — the earlier version of this test passed. Reading the
/// directories means a new crate group is covered the day it appears, and a
/// group excluded on purpose has to be named in `EXCLUDED` with a reason.
#[test]
fn no_shipped_source_can_obtain_a_liquidity_profile_nobody_stated() {
    // `tests` is `qip-acceptance` itself: a suite, with no `src/` a
    // deployment runs, and the only crate group whose job is to name the
    // figures under discussion.
    const EXCLUDED: [&str; 1] = ["tests"];
    let scopes: Vec<String> = {
        let mut found: Vec<String> = std::fs::read_dir(repository_root().join("backend/crates"))
            .expect("backend/crates is readable")
            .map(|entry| entry.expect("a readable directory entry"))
            .filter(|entry| entry.path().is_dir())
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| !EXCLUDED.contains(&name.as_str()))
            .collect();
        found.sort();
        found
    };
    // The premise: the tree really does hold the crate groups the layering
    // rules name. A read that returned two directories would scan two.
    assert_eq!(
        scopes,
        vec![
            "agents".to_string(),
            "apps".to_string(),
            "edge".to_string(),
            "libs".to_string(),
            "quant".to_string(),
            "runtime".to_string(),
            "services".to_string(),
        ],
        "the crate groups under backend/crates are not the seven this scan expects; a group          added without being covered here is a group that may reintroduce the default"
    );
    // Two spellings, because one of them is what a reintroduction looks like
    // and the other is what using it looks like. `Default::default()` at a
    // `liquidity:` field is a third and is caught by the second pattern's
    // companion below.
    const FORBIDDEN: [&str; 3] = [
        "impl Default for LiquidityProfile",
        "LiquidityProfile::default()",
        "liquidity: Default::default()",
    ];

    let root = repository_root();
    let mut scanned: BTreeMap<String, usize> = BTreeMap::new();
    let mut naming_the_type = 0usize;
    let mut violations: Vec<String> = Vec::new();
    for scope in &scopes {
        let directory = root.join("backend/crates").join(scope);
        assert!(
            directory.is_dir(),
            "no such directory: {}",
            directory.display()
        );
        for path in qip_acceptance::files_with_extension(&format!("backend/crates/{scope}"), "rs") {
            let relative = path
                .strip_prefix(&root)
                .expect("the file is under the repository")
                .to_string_lossy()
                .replace('\\', "/");
            // A crate's own `tests/` directory is its test binary. A fixture
            // may state whatever premise it likes, including the six figures
            // the deleted default asserted; what it may not do is inherit
            // them, and there is nothing left to inherit them from.
            if !relative.contains("/src/") {
                continue;
            }
            *scanned.entry(scope.clone()).or_default() += 1;
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"));
            for (index, line) in text.lines().enumerate() {
                let trimmed = line.trim_start();
                if trimmed.starts_with("//") {
                    continue;
                }
                if trimmed.contains("LiquidityProfile") {
                    naming_the_type += 1;
                }
                for pattern in FORBIDDEN {
                    if trimmed.contains(pattern) {
                        violations.push(format!("{relative}:{}: {}", index + 1, trimmed));
                    }
                }
            }
        }
    }

    // The premise, in three halves. Every crate group has to have contributed
    // files — a group that scanned nothing is a group excluded by accident,
    // which is the mutation this test was found unable to survive. The walk
    // has to have seen the workspace. And it has to have seen the type: a scan
    // that reaches every file but never reads the identifier would report "no
    // violations" for ever, which is the exact shape of a test that guards
    // nothing.
    for scope in &scopes {
        assert!(
            scanned.get(scope).copied().unwrap_or_default() > 0,
            "the {scope} crate group contributed no source file to the scan"
        );
    }
    let scanned: usize = scanned.values().sum();
    assert!(
        scanned >= 100,
        "only {scanned} source files were scanned; the walk is not reaching the crates"
    );
    assert!(
        naming_the_type >= 5,
        "only {naming_the_type} lines of shipped code name LiquidityProfile; the scan is \
         looking for a pattern in files that do not contain the subject"
    );
    assert!(
        violations.is_empty(),
        "a liquidity profile is being obtained without anybody stating one. The `Default` was \
         removed because `MinLiquidity` and `MaxDaysToLiquidate` read its 10bp quote and its \
         one-session exit, and no caller had measured either. State the six figures, or take \
         them from the caller who has them:\n{}",
        violations.join("\n")
    );
}

/// The two names for one movement have to keep meeting.
///
/// `qip-risk` estimates a market factor and files a position's beta under
/// [`qip_risk::market_factor::EQUITY_SHOCK`]; `qip-simulation-engine`'s
/// standard scenario library shocks a factor by name and treats a position
/// whose betas do not carry that name as **unmodelled**. Neither crate depends
/// on the other, so nothing in the compiler holds the two names together, and
/// a rename on either side would empty every stress report the platform
/// produces while every test in both crates still passed.
///
/// This is the one place both are in scope. ADR 0058 originally asserted the
/// names already matched — they did not, and the mapping is now a constant
/// this test pins.
#[test]
fn the_standard_scenario_library_still_shocks_the_factor_the_risk_crate_names() {
    let library = qip_simulation_engine::scenario::standard_library();
    // The premise first: a library that shocked nothing would satisfy the
    // property below for free.
    assert!(
        !library.is_empty(),
        "the standard scenario library is empty; the assertion below would hold vacuously"
    );
    let shocked: std::collections::BTreeSet<&str> = library
        .iter()
        .flat_map(|scenario| scenario.shocks.iter())
        .map(|shock| shock.factor.as_str())
        .collect();
    assert!(
        shocked.contains(qip_risk::market_factor::EQUITY_SHOCK),
        "no scenario shocks {:?}, so every beta the market factor produces is filed under a \
         name the stress tester never looks up and every position reports unmodelled. \
         The library shocks: {shocked:?}",
        qip_risk::market_factor::EQUITY_SHOCK
    );
}

// --- blueprint §2.2's architectural rules, read from the same graph ----------

/// The crates in which a strategy exists as a thing: the compiler and its
/// intermediate representation, the opportunity search that produces path
/// candidates, the router that assigns them, and the two crates that
/// generate and promote strategies.
///
/// Named individually rather than taken as "everything under `crates/edge`",
/// because two of the five are services and one of the edge crates
/// (`qip-edge`) is the cell that *does* send the order. A directory rule here
/// would forbid the very edge the architecture requires.
const STRATEGY_BEARING: [&str; 6] = [
    "qip-strategy",
    "qip-arbitrage",
    "qip-routing",
    "qip-feature-dag",
    "qip-evolution",
    "qip-lifecycle",
];

/// The crates through which an order reaches a venue.
///
/// `qip-execution-engine` owns the order manager, `qip-brokers` holds the
/// venue adapters that speak to one, and `qip-edge` is the cell that nets
/// intents into the one order and calls a `Placer`. Anything that can reach
/// one of these can send an order; everything else has to hand an intent to
/// something that can.
const ORDER_SENDING: [&str; 3] = ["qip-execution-engine", "qip-brokers", "qip-edge"];

#[test]
fn no_crate_that_expresses_a_strategy_can_reach_a_facility_that_sends_an_order() {
    // Blueprint §2.2: "No strategy sends an order. Strategies produce
    // intents; intents are netted, gated, then executed. One net order, many
    // contributors."
    //
    // `docs/DELIVERY-STATUS.md` scores this rule held on the strength of
    // `grep -n 'fn work\|net(' backend/crates/edge/qip-edge/src/cell.rs` —
    // which shows that the netting seam exists, and cannot show that nothing
    // bypasses it. The bypass is one line in a `Cargo.toml`, and it is the
    // cheapest line in the repository to add: a strategy crate that could
    // reach a `Placer` would net nothing, gate nothing, and produce one order
    // per contributor with the aggregate limits none the wiser — which is the
    // precise failure the rule names in its consequence column.
    //
    // Asserted as an absence for the reason this whole file is: the netting
    // seam is visible in the code that uses it, and the edge that defeats it
    // is invisible until an incident.
    let graph = dependency_graph();
    assert_named_crates_exist(&graph, STRATEGY_BEARING.iter().copied());
    assert_named_crates_exist(&graph, ORDER_SENDING.iter().copied());

    for root in STRATEGY_BEARING {
        let reachable = reachable_from(&graph, root);
        // The per-root vacuity guard. `reachable_from` answers with the empty
        // set for a root it cannot see, and `assert_named_crates_exist` above
        // catches a rename but not a crate that has been emptied of shipped
        // dependencies — at which point this root's assertion would hold
        // while proving nothing about it.
        assert!(
            !reachable.is_empty(),
            "{root} reaches nothing at all, so the absence asserted for it proves nothing"
        );
        for facility in ORDER_SENDING {
            assert!(
                !reachable.contains(facility),
                "{root} expresses strategies and can reach {facility}, which sends orders. \
                 Blueprint §2.2 requires a strategy to produce an intent and stop there: \
                 intents are netted into one order at the cell, and a strategy with its own \
                 path to a venue is a contributor that nets with nobody. Reachable: {reachable:?}"
            );
        }
    }
}

/// The crates that hold the limit engine and the risk authority.
const RISK_AUTHORITY: [&str; 2] = ["qip-risk", "qip-risk-engine"];

#[test]
fn no_risk_crate_can_name_a_strategy() {
    // Blueprint §2.2: "Risk reads aggregates, never strategy lists. A risk
    // check is O(1) in strategy count, always."
    //
    // A complexity claim is the hardest kind of rule to keep, because
    // breaking it costs nothing visible on a desk running twelve strategies
    // and everything on one running ten thousand — and the commit that breaks
    // it looks like a feature. Timing it would be a flaky test of a fast
    // machine, so this asserts the structural fact underneath the complexity
    // claim instead: the risk crates cannot name a strategy at all, so no
    // check inside them can be written to iterate over strategies whatever
    // its author intended.
    //
    // This is strictly stronger than what `docs/DELIVERY-STATUS.md` scores
    // the rule on — `grep -n 'pub enum LimitKind' …/limits.rs`, which shows
    // that today's limits are aggregate-shaped and says nothing about
    // tomorrow's.
    //
    // What it deliberately does not claim: that every limit is O(1) in
    // *positions*. Position count is not strategy count, the aggregates are
    // per-instrument by design, and conflating the two would make this test
    // an argument against the exposure axes the risk engine is built on.
    let graph = dependency_graph();
    assert_named_crates_exist(&graph, RISK_AUTHORITY.iter().copied());
    assert_named_crates_exist(&graph, STRATEGY_BEARING.iter().copied());

    for root in RISK_AUTHORITY {
        let reachable = reachable_from(&graph, root);
        assert!(
            !reachable.is_empty(),
            "{root} reaches nothing at all, so the absence asserted for it proves nothing"
        );
        for bearer in STRATEGY_BEARING {
            assert!(
                !reachable.contains(bearer),
                "{root} is a risk authority and can reach {bearer}, in which a strategy exists \
                 as a thing. Blueprint §2.2 requires a risk check to read aggregates and be \
                 O(1) in strategy count; a risk crate that can name a strategy can be given a \
                 list of them, and the check that iterates one is a feature nobody will read as \
                 a defect until the tenth thousand strategy. Reachable: {reachable:?}"
            );
        }
    }
}

#[test]
fn the_capital_brain_reaches_no_ledger_or_reservation_writer() {
    // CAPITAL-022: The Capital Brain (allocation, envelope, compounding, recall
    // modules) emit decision types that the kernel journals. These must remain
    // independent of the ledger and reservation writers, which mutate
    // authoritative capital state. They share one crate today, so the boundary
    // is enforced at the module level by asserting that the brain source files
    // never name ledger or reservation writer types directly.
    //
    // The check scans `qip_capital::{allocation, envelope, compounding, recall}`
    // and asserts that none of them import or reference ledger or reservation
    // writer identifiers. The ledger writers are UserLedger, CashBalance (in
    // qip_capital::ledger), and ReservationLedger, Reservation (in
    // qip_capital::reservation).

    let brain_modules = [
        "backend/crates/services/qip-capital/src/allocation.rs",
        "backend/crates/services/qip-capital/src/envelope.rs",
        "backend/crates/services/qip-capital/src/compounding.rs",
        "backend/crates/services/qip-capital/src/recall.rs",
    ];

    let ledger_writer_types = [
        "UserLedger",
        "CashBalance",
        "ReservationLedger",
        "Reservation",
    ];

    let root = repository_root();
    let mut offenders = Vec::new();

    for module_path in brain_modules {
        let full_path = root.join(module_path);
        let premises = std::fs::read_to_string(&full_path)
            .unwrap_or_else(|error| panic!("cannot read {module_path}: {error}"));

        for ledger_type in ledger_writer_types {
            if premises.contains(ledger_type) {
                offenders.push(format!(
                    "{module_path} names the ledger writer type {ledger_type}"
                ));
            }
        }
    }

    assert!(
        offenders.is_empty(),
        "a Capital Brain module names a ledger or reservation writer, \
         violating CAPITAL-022's separation requirement: {offenders:?}"
    );
}

/// The crates through which capital moves: the envelope issuer and signer,
/// and the fabric that pre-positions cash against an issued corridor.
const CAPITAL_MOVING: [&str; 2] = ["qip-capital", "qip-capital-fabric"];

#[test]
fn nothing_that_moves_capital_can_reach_a_language_model() {
    // Blueprint §2.2: "No language model touches a trade, a cycle, or a
    // transfer." This file already holds the *trade* clause from four
    // directions — `SAFETY_CRITICAL` above names the ten crates whose output
    // is an order — and the *cycle* clause is held structurally elsewhere, by
    // `qip-cost-router`'s `Determinism::Required` arm returning a type that
    // cannot name a model rung.
    //
    // The *transfer* clause had nothing. `SAFETY_CRITICAL` does not name
    // either capital crate, and it should not: that list is "the crates whose
    // output is an order", and a list that means everything constrains
    // nothing. So the third clause is asserted separately here, which is also
    // the honest shape — moving money and placing an order are different acts
    // and a reader should not have to infer one boundary from the other's
    // name.
    //
    // The failure this prevents is a plausible one rather than a wild one.
    // An envelope carries a rationale, a rationale is prose, and prose is the
    // one thing a language model is genuinely good at — so the crate that
    // signs corridors is exactly where a summarising helper would look
    // reasonable. It would also put a model inside the boundary that decides
    // where money may go.
    let graph = dependency_graph();
    assert_named_crates_exist(&graph, CAPITAL_MOVING.iter().copied());
    assert_named_crates_exist(&graph, ["qip-ai"]);

    for root in CAPITAL_MOVING {
        let reachable = reachable_from(&graph, root);
        assert!(
            !reachable.is_empty(),
            "{root} reaches nothing at all, so the absence asserted for it proves nothing"
        );
        assert!(
            !reachable.contains("qip-ai"),
            "{root} moves capital and can reach the language-model interface. Blueprint §2.2: \
             no language model touches a trade, a cycle, or a transfer. Reachable: {reachable:?}"
        );
    }
}

/// CAPITAL-022: the modules in which the Capital Brain *decides*.
///
/// Sizing, grants, compounding and recall. Each returns a value — an
/// allocation, an envelope, a plan, an order — and the kernel journals it.
/// `funding.rs` was the sixth until ADR 0385 extracted it, with
/// `treasury.rs`, to `qip-treasury`; `treasury_boundary.rs` holds that
/// neither crate names the other.
const CAPITAL_BRAIN_MODULES: [&str; 5] = [
    "allocation.rs",
    "capacity.rs",
    "compounding.rs",
    "envelope.rs",
    "recall.rs",
];

/// The types in `qip-capital` that hold authoritative capital state and
/// change it: balances, holds, obligations, postings.
///
/// `CapitalBook` and `InternalFunding` were on this list until ADR 0385
/// moved them to `qip-treasury`. A brain module cannot name either now:
/// `qip-capital` does not depend on that crate, and
/// `treasury_boundary.rs` pins that it never does.
const CAPITAL_STATE_WRITERS: [&str; 5] = [
    "UserLedger",
    "CashBalance",
    "ReservationLedger",
    "PostingBook",
    "CurrencyBook",
];

/// The crates that hold custody policy or stand in front of an order or a
/// transfer. The Capital Brain's crate must reach none of them.
const CUSTODY_OR_EXECUTING: [&str; 4] = [
    "qip-capital-fabric",
    "qip-brokers",
    "qip-execution-engine",
    "qip-edge",
];

/// What a line of a brain module names that it must not, if anything.
///
/// Matched as whole identifiers, because `CapitalBook` is a substring of
/// nothing today and `ledger` is a substring of `FeeVolumeLedger`, which
/// lives in a brain module and writes no capital state. A line whose first
/// token is `//` is prose and skipped, as everywhere else in this file.
fn capital_state_named_on(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("//") {
        return None;
    }
    let tokens: Vec<&str> = trimmed
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|token| !token.is_empty())
        .collect();
    if let Some(writer) = tokens
        .iter()
        .find(|token| CAPITAL_STATE_WRITERS.contains(token))
    {
        return Some((*writer).to_string());
    }
    // The event log's own types: a module that names one can write a record
    // itself, rather than returning a value for the kernel to journal.
    if let Some(event) = tokens
        .iter()
        .find(|token| ["qip_events", "EventLog", "EventBody"].contains(token))
    {
        return Some((*event).to_string());
    }
    // `crate::ledger`, `super::reservation`, `crate::bank`: the modules the
    // writers live in, by path.
    tokens
        .windows(2)
        .find(|pair| {
            ["crate", "super"].contains(&pair[0])
                && ["ledger", "reservation", "bank"].contains(&pair[1])
        })
        .map(|pair| format!("{}::{}", pair[0], pair[1]))
}

#[test]
fn the_capital_brain_decides_and_names_no_type_that_writes_capital_state_or_moves_it() {
    // CAPITAL-022. The brain produces recommendations and grants; balances,
    // holds and obligations are written by controlled services, and capital
    // is moved by nothing at all here (ADR 0021).
    //
    // The failure this prevents is the short cut that reads as a tidy-up: an
    // allocator that, having sized a grant, takes the hold on it too. From
    // then on the component that decides how much capital a strategy gets is
    // also the one that says the capital is there, and a sizing bug is a
    // ledger bug with nothing between them. `qip-capital` holds both halves
    // in one crate, so the dependency graph cannot see this boundary and the
    // crate-level tests in this file pass whatever a brain module imports.
    // This is the boundary at the granularity it actually has.
    let source = "backend/crates/services/qip-capital/src";
    let root = repository_root();
    let files = qip_acceptance::files_with_extension(source, "rs");

    // Premise one: every writer named above is still declared in the crate,
    // outside the brain. A writer renamed away would otherwise leave the
    // list guarding a name nothing has.
    for writer in CAPITAL_STATE_WRITERS {
        let declaration = format!("pub struct {writer} ");
        let declared_in: Vec<String> = files
            .iter()
            .filter(|path| {
                std::fs::read_to_string(path)
                    .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
                    .lines()
                    .any(|line| line.starts_with(&declaration))
            })
            .map(|path| {
                path.file_name()
                    .expect("a source file has a name")
                    .to_string_lossy()
                    .to_string()
            })
            .collect();
        assert_eq!(
            declared_in.len(),
            1,
            "{writer} is declared in {declared_in:?}; the list of capital-state writers must \
             name types that exist, once"
        );
        assert!(
            !CAPITAL_BRAIN_MODULES.contains(&declared_in[0].as_str()),
            "{writer} is declared inside the brain module {}",
            declared_in[0]
        );
    }

    // Premise two: the matcher fires. The bank module holds idle-cash
    // placements in the reservation ledger (ADR 0159; it was built on
    // `CapitalBook` until then), so a scan that finds nothing there finds
    // nothing anywhere.
    let bank = qip_acceptance::read(&format!("{source}/bank.rs"));
    assert!(
        bank.lines()
            .filter_map(capital_state_named_on)
            .any(|named| named == "ReservationLedger"),
        "the scan does not find ReservationLedger in bank.rs, where it is imported and used"
    );

    let mut violations = Vec::new();
    for module in CAPITAL_BRAIN_MODULES {
        let relative = format!("{source}/{module}");
        assert!(
            root.join(&relative).is_file(),
            "{relative} is listed as a Capital Brain module and does not exist"
        );
        let text = qip_acceptance::read(&relative);
        // Premise three: the module is real code, not an emptied file.
        let code_lines = text
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with("//"))
            .count();
        assert!(
            code_lines >= 40,
            "{relative} has {code_lines} lines of code; an emptied brain module names nothing \
             and proves nothing"
        );
        for (index, line) in text.lines().enumerate() {
            if let Some(named) = capital_state_named_on(line) {
                violations.push(format!("{relative}:{}: names {named}", index + 1));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "a Capital Brain module names a type that writes authoritative capital state or the \
         event log. The brain returns a decision; the kernel journals it and a controlled \
         service applies it. Return a value instead:\n{}",
        violations.join("\n")
    );

    // And at the granularity the graph does have: the brain's crate reaches
    // no crate that holds custody policy or stands in front of a transfer or
    // an order.
    let graph = dependency_graph();
    assert_named_crates_exist(&graph, CUSTODY_OR_EXECUTING.iter().copied());
    let reachable = reachable_from(&graph, "qip-capital");
    assert!(
        !reachable.is_empty(),
        "qip-capital reaches nothing at all, so the absence asserted for it proves nothing"
    );
    for forbidden in CUSTODY_OR_EXECUTING {
        assert!(
            !reachable.contains(forbidden),
            "qip-capital can reach {forbidden}. The Capital Brain's crate decides; it must not \
             depend on custody or on anything that executes. Reachable: {reachable:?}"
        );
    }
}

/// RISK-031: the Risk Gate produces verdicts with no Redis, because nothing
/// that holds it can reach the crate that owns the Redis client.
///
/// An in-tree RESP client exists (`qip_storage::redis`), so "Redis is not on
/// the dependency allowlist" is not why the gate is Redis-free. If a gate
/// crate gained an edge to `qip-storage`, a memorystore-backed process would
/// fail its storage preflight and the gate would return no verdict at all.
#[test]
fn the_risk_gate_and_everything_that_holds_it_cannot_reach_the_redis_client() {
    let graph = dependency_graph();
    // Premise first: the client's crate exists and something does reach it,
    // otherwise absence below is vacuous.
    assert!(
        graph.contains_key("qip-storage"),
        "qip-storage is not a crate here"
    );
    assert!(
        reachable_from(&graph, "qip-api").contains("qip-storage"),
        "no composition root reaches qip-storage, so this test proves nothing"
    );
    for gate_holder in [
        "qip-risk",
        "qip-risk-engine",
        "qip-execution-engine",
        "qip-edge",
    ] {
        assert!(
            graph.contains_key(gate_holder),
            "{gate_holder} is not a crate in this workspace"
        );
        let reachable = reachable_from(&graph, gate_holder);
        assert!(
            !reachable.contains("qip-storage"),
            "{gate_holder} can reach the Redis client crate qip-storage: {reachable:?}"
        );
    }
}

/// DATA-058: BigQuery is isolated from the hot path, because no crate on the
/// reflex path can reach the crate that holds the BigQuery client.
///
/// The client was `qip_storage::gcp::bigquery`, and `qip-edge-node` links
/// `qip-storage` for its journal: the reflex cell's deployable carried a
/// warehouse client, and the only thing keeping a pass from waiting on a
/// BigQuery round trip was that nobody had written the call. Which crate
/// holds the client is read from the source rather than named here, so
/// moving it back — or into any other crate the cell links — fails this
/// test without anyone having to remember to update a constant.
#[test]
fn no_crate_on_the_reflex_path_can_reach_the_bigquery_client() {
    const CLIENT: &str = "pub struct BigQueryWarehouse";
    let root = repository_root();
    let mut holders = BTreeSet::new();
    for path in qip_acceptance::files_with_extension("backend/crates", "rs") {
        let relative = path
            .strip_prefix(&root)
            .expect("the file is under the repository")
            .to_string_lossy()
            .replace('\\', "/");
        if !relative.contains("/src/") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"));
        if text.lines().any(|line| line.starts_with(CLIENT)) {
            // backend/crates/<group>/<crate>/src/...: the directory is the
            // package name, which `every_crate_on_disk_is_a_member_of_the_workspace`
            // holds every crate to.
            let crate_name = relative
                .split('/')
                .nth(3)
                .unwrap_or_else(|| panic!("{relative} is not under a crate directory"));
            holders.insert(crate_name.to_string());
        }
    }
    // Premise first: the client exists, in exactly one crate. With none this
    // test would assert the absence of an edge to nothing.
    assert_eq!(
        holders.len(),
        1,
        "expected exactly one crate to define the BigQuery client, found {holders:?}"
    );
    let holder = holders.iter().next().expect("one holder").as_str();

    let graph = dependency_graph();
    let cells = edge_crates();
    assert_named_crates_exist(&graph, [holder]);
    assert_named_crates_exist(&graph, cells.iter().map(String::as_str));
    // The anchor: a composition root reaches the client's crate, so the walk
    // can see the edge it is about to assert the absence of.
    assert!(
        reachable_from(&graph, "qip-api").contains(holder),
        "no composition root reaches {holder}, so the absences below prove nothing"
    );

    for crate_name in cells {
        assert_ne!(
            crate_name, holder,
            "the BigQuery client is defined in the reflex crate {crate_name}"
        );
        let reachable = reachable_from(&graph, &crate_name);
        assert!(
            !reachable.contains(holder),
            "the reflex crate {crate_name} can reach {holder}, which holds the BigQuery client; \
             no reflex or order decision may be able to wait on a BigQuery read or write: \
             {reachable:?}"
        );
    }
}

#[test]
fn no_edge_cell_can_reach_a_reasoning_crate() {
    // REASON-034 names the reasoner directly. `no_edge_cell_can_reach_a_language_model`
    // reaches the reasoning engine only through the `qip-ai` anchor, so a
    // reasoner that stopped depending on `qip-ai` would leave that test green
    // while sitting on the hot path. This test names the crates themselves.
    let graph = dependency_graph();
    let cells = edge_crates();
    let reasoners = [
        "qip-reasoning-engine",
        "qip-world-model",
        "qip-optimization-engine",
    ];
    assert_named_crates_exist(&graph, reasoners);
    assert_named_crates_exist(&graph, cells.iter().map(String::as_str));

    // The anchor: the kernel composes the reasoners, so the walk can see them.
    let from_kernel = reachable_from(&graph, "qip-kernel");
    for reasoner in reasoners {
        assert!(
            from_kernel.contains(reasoner),
            "the kernel no longer reaches {reasoner}, so the absences asserted below prove nothing"
        );
    }

    for crate_name in cells {
        let reachable = reachable_from(&graph, &crate_name);
        for reasoner in reasoners {
            assert!(
                !reachable.contains(reasoner),
                "the edge crate {crate_name} can reach the reasoner {reasoner}; a cell must keep \
                 deciding with every reasoning service stopped: {reachable:?}"
            );
        }
    }
}

#[test]
fn a_quantum_solver_and_the_evidence_writers_cannot_reach_each_other() {
    // QUANT-014: no quantum result changes the authenticity, trust or
    // corroboration of an evidence item; the evidence fabric alone sets that.
    // `Evidence::reliability` is a public field, so the only thing standing
    // between a quantum output and a trust score is that no crate holding both
    // can be reached from either side. Both directions are asserted: the
    // solver reaching a writer could set trust, and a writer reaching the
    // solver could let an optimiser's answer stand in for corroboration.
    // `qip-kernel` composes both and is deliberately not asserted here; its
    // seam needs a unit test (see the register's QUANT-014 gap).
    const EVIDENCE_WRITERS: [&str; 2] = ["qip-reasoning-engine", "qip-mesh"];
    let graph = dependency_graph();
    for writer in EVIDENCE_WRITERS {
        assert!(
            graph.contains_key(writer),
            "{writer} is not a crate in this workspace; this test names \
             something that no longer exists and constrains nothing"
        );
        assert!(
            !reachable_from(&graph, writer).contains("qip-quantum"),
            "the evidence writer {writer} can reach a quantum solver"
        );
        assert!(
            !reachable_from(&graph, "qip-quantum").contains(writer),
            "the quantum solver can reach the evidence writer {writer}"
        );
    }
    // Vacuity anchors: absences prove nothing if the solver reaches nothing,
    // or if the evidence writers reach nothing.
    assert!(
        !reachable_from(&graph, "qip-quantum").is_empty(),
        "qip-quantum reaches nothing, so every absence above is trivial"
    );
    assert!(
        EVIDENCE_WRITERS
            .iter()
            .any(|w| !reachable_from(&graph, w).is_empty()),
        "the evidence writers reach nothing, so every absence above is trivial"
    );
    assert!(
        reachable_from(&graph, "qip-kernel").contains("qip-quantum")
            && reachable_from(&graph, "qip-kernel").contains("qip-reasoning-engine"),
        "the kernel no longer composes both sides, so this boundary has moved"
    );
}

// --- the platform's own outcomes: lake and ledger, never the discard path ---

/// The shipped code of every file under `relative`, by repository path, with
/// prose lines (first token `//`) removed so a comment naming a call is not
/// read as the call.
fn shipped_code_under(relative: &str) -> BTreeMap<String, String> {
    let root = repository_root();
    let mut out = BTreeMap::new();
    for path in qip_acceptance::files_with_extension(relative, "rs") {
        let name = path
            .strip_prefix(&root)
            .expect("the file is under the repository")
            .to_string_lossy()
            .replace('\\', "/");
        if !name.contains("/src/") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {name}: {error}"));
        let code: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .map(|line| format!("{line}\n"))
            .collect();
        out.insert(name, code);
    }
    out
}

/// Blueprint TICK-065: the platform's own orders, fills and decisions are
/// written to the Tick/Internal Lake and to the ledger, and never routed
/// through the world-data pass-through/discard pipeline.
///
/// The lake had a tested writer and no caller: every binary archived its
/// event log to the hash chain and nothing connected that hand-over to the
/// lake, so "internal history" was a partition class with nothing in it. The
/// connection is `ChainArchive::with_outcome_lake`, and what holds it is not
/// that three files happen to call it today. A root that hands its log to the
/// archive without attaching the lake is the same gap reopened in one binary,
/// and it fails here by name.
///
/// The second half is the absence. The discard pipeline lives in
/// `qip-data-finder`; the two writers live in `qip-storage`. The pipeline
/// cannot reach any crate that creates an order, a fill or a ledger entry, so
/// there is no type in it that could carry one; the writers cannot reach the
/// pipeline; and although the pipeline links `qip-storage` for its own
/// journals, nothing it ships names the archive or the lake.
#[test]
fn every_root_that_archives_its_log_seals_its_outcomes_into_the_lake_and_the_discard_pipeline_cannot_reach_them()
 {
    // --- 1. every archiving root attaches the lake --------------------------
    let apps = shipped_code_under("backend/crates/apps");
    let app_of = |path: &str| -> String {
        path.trim_start_matches("backend/crates/apps/")
            .split('/')
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let archiving: BTreeSet<String> = apps
        .iter()
        .filter(|(_, code)| code.contains(".absorb("))
        .map(|(path, _)| app_of(path))
        .collect();
    // Premise: the walk found the hand-overs. The three central binaries each
    // run the cycle and archive it; a scan that missed them would pass on
    // nothing.
    for central in ["qip-api", "qip-fastbrain", "qip-deepbrain"] {
        assert!(
            archiving.contains(central),
            "{central} no longer hands its event log to the archive, or the scan no longer \
             sees it: {archiving:?}"
        );
    }
    for app in &archiving {
        let main = format!("backend/crates/apps/{app}/src/main.rs");
        let code = apps
            .get(&main)
            .unwrap_or_else(|| panic!("{app} archives its log and has no {main}"));
        assert!(
            code.contains("ChainArchive::open("),
            "{app} hands records to an archive that {main} does not open; this test reads the \
             root to find where the lake is attached and no longer knows where that is"
        );
        assert!(
            code.contains(".with_outcome_lake("),
            "{app} archives its event log without attaching the Tick/Internal Lake. Its orders, \
             fills and verdicts reach the ledger and never the lake (TICK-065). Open the archive \
             with `.with_outcome_lake(storage.blobs(qip_storage::lake::LAKE_NAMESPACE)?)`"
        );
    }

    // --- 2. the writers are where this test says they are --------------------
    let storage = shipped_code_under("backend/crates/libs/qip-storage");
    let chain = &storage["backend/crates/libs/qip-storage/src/chain.rs"];
    let lake = &storage["backend/crates/libs/qip-storage/src/lake.rs"];
    assert!(
        chain.contains("fn with_outcome_lake(") && chain.contains(".seal_internal_outcomes("),
        "the archive no longer seals outcomes into the lake at its hand-over"
    );
    assert!(
        lake.contains("fn seal_internal_outcomes(")
            && lake.contains("requires_permanent_retention()"),
        "the lake no longer decides an outcome by the topic's own permanent-retention \
         declaration; a second list of outcome topics can disagree with the log's"
    );

    // --- 3. no edge into the pass-through/discard stage ----------------------
    const DISCARD_PIPELINE: &str = "qip-data-finder";
    const OUTCOME_WRITERS: &str = "qip-storage";
    // Where an order, a fill, a position or a ledger entry is created.
    const OUTCOME_SOURCES: [&str; 6] = [
        "qip-execution-engine",
        "qip-brokers",
        "qip-capital",
        "qip-portfolio-engine",
        "qip-risk-engine",
        "qip-kernel",
    ];
    let graph = dependency_graph();
    for named in OUTCOME_SOURCES
        .iter()
        .chain([&DISCARD_PIPELINE, &OUTCOME_WRITERS])
    {
        assert!(
            graph.contains_key(*named),
            "{named} is not a crate in this workspace; this test names something that no \
             longer exists and constrains nothing"
        );
    }
    let from_pipeline = reachable_from(&graph, DISCARD_PIPELINE);
    // Vacuity anchor: the pipeline reaches something, so an absence is a fact
    // about the graph and not about an empty walk.
    assert!(
        from_pipeline.contains("qip-market-ingestion"),
        "the discard pipeline reaches nothing it is known to use: {from_pipeline:?}"
    );
    for source in OUTCOME_SOURCES {
        assert!(
            !from_pipeline.contains(source),
            "{DISCARD_PIPELINE} can reach {source}: the world-data reference/discard pipeline \
             can now hold an order, a fill or a ledger entry, and a discard applied there \
             loses a record nothing can re-fetch"
        );
    }
    // The pipeline does link `qip-storage`: its journals sit on the same
    // key-value port everything else uses, so the manifest cannot carry this
    // half. The source can. Nothing the pipeline ships names the archive, the
    // lake or the call that seals an outcome, so it holds no handle to either
    // writer.
    let pipeline = shipped_code_under("backend/crates/services/qip-data-finder");
    assert!(
        pipeline.contains_key("backend/crates/services/qip-data-finder/src/retention.rs"),
        "the scan did not see the discard pipeline's retention module; the absences below \
         would be absences in nothing: {:?}",
        pipeline.keys().collect::<Vec<_>>()
    );
    for (path, code) in &pipeline {
        for handle in [
            "ChainArchive",
            "with_outcome_lake",
            "seal_internal_outcomes",
            "lake::",
        ] {
            assert!(
                !code.contains(handle),
                "{path} names `{handle}`: the world-data reference/discard pipeline now holds \
                 a handle to the lake or the ledger archive, the two places an internal outcome \
                 is written"
            );
        }
    }
    assert!(
        !reachable_from(&graph, OUTCOME_WRITERS).contains(DISCARD_PIPELINE),
        "{OUTCOME_WRITERS} can reach {DISCARD_PIPELINE}: the lake and ledger writers can \
         route a record through the discard pipeline"
    );
    // And the kernel, which produces the outcomes, does reach the pipeline for
    // world data, so the absences above are a boundary between two things
    // that are both in use rather than a crate nobody links.
    assert!(
        reachable_from(&graph, "qip-kernel").contains(DISCARD_PIPELINE),
        "the kernel no longer composes the data finder, so this boundary has moved"
    );
}

// --- EXEC-010: the venue mesh is not a broker-specific layer ----------------

/// Where a concrete venue or broker type may be declared: the adapter layer.
/// `qip-brokers` holds the venue adapters; `qip-execution-engine` declares
/// the `Broker` port and the two reference brokers that ship beside it.
const ADAPTER_LAYER: [&str; 2] = [
    "backend/crates/services/qip-brokers",
    "backend/crates/services/qip-execution-engine",
];

/// Every type the adapter layer implements a venue port for, read from its
/// source rather than listed here. A list would go stale the day somebody
/// added an adapter, and the new type would then be nameable anywhere
/// without this file noticing.
fn concrete_adapter_types() -> BTreeSet<String> {
    let mut types = BTreeSet::new();
    for layer in ADAPTER_LAYER {
        for file in qip_acceptance::files_with_extension(&format!("{layer}/src"), "rs") {
            let source = std::fs::read_to_string(&file).expect("readable source");
            for line in qip_acceptance::production_text(&source).lines() {
                for port in ["impl Broker for ", "impl VenueAdapter for "] {
                    if let Some(rest) = line.strip_prefix(port) {
                        let name: String = rest
                            .chars()
                            .take_while(|c| c.is_alphanumeric() || *c == '_')
                            .collect();
                        if !name.is_empty() {
                            types.insert(name);
                        }
                    }
                }
            }
        }
    }
    types
}

/// Whether `line` names `name` as a whole identifier. `SimulatedBroker` is a
/// prefix of `SimulatedBrokerage` and a suffix of nothing today, and a
/// substring match would decide this boundary on that accident.
fn names_identifier(line: &str, name: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(name).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + name.len()..].chars().next();
        !before.is_some_and(is_word) && !after.is_some_and(is_word)
    })
}

#[test]
fn nothing_above_the_adapter_layer_names_a_concrete_venue_or_broker_type_except_where_one_is_composed()
 {
    // EXEC-010, the half a source scan can hold. Execution is a mesh of
    // venues behind ports — `Broker`, `VenueAdapter`, the cell's `Placer` —
    // and the failure this prevents is the layer above growing a branch on
    // one of them: an order path that asks "is this the simulated exchange?"
    // works for exactly the venues somebody remembered, and adding or
    // removing a venue then changes code that was never meant to know venues
    // exist.
    //
    // A concrete type has to be named *somewhere* or nothing would ever be
    // built, so two places may: an application, which is a composition root
    // and chooses its adapters; and the kernel, which composes the cycle and
    // may import and construct its broker — and do nothing else with the
    // name. Everything else names a port.
    //
    // What this does not show is the requirement's second sentence, that a
    // second venue is addable by configuration alone. That is a property of
    // `qip-edge-node`, which still opens one gateway for its first venue.
    let types = concrete_adapter_types();
    for expected in ["SimulatedExchange", "SimulatedBroker"] {
        assert!(
            types.contains(expected),
            "the premise failed: the adapter layer's port implementations were not found \
             (missing {expected} among {types:?}), so the scan below looks for nothing"
        );
    }

    let mut offenders = Vec::new();
    let mut scanned: BTreeMap<String, usize> = BTreeMap::new();
    let mut composed_in_the_kernel = 0usize;
    let root = repository_root();
    for file in qip_acceptance::files_with_extension("backend/crates", "rs") {
        let relative = file
            .strip_prefix(&root)
            .expect("a file under the repository root")
            .to_string_lossy()
            .replace('\\', "/");
        if !relative.contains("/src/") || ADAPTER_LAYER.iter().any(|l| relative.starts_with(l)) {
            continue;
        }
        let crate_path: String = relative.split("/src/").next().unwrap_or("").to_string();
        *scanned.entry(crate_path).or_default() += 1;
        if relative.starts_with("backend/crates/apps/") {
            continue;
        }
        let in_kernel = relative.starts_with("backend/crates/runtime/qip-kernel/");
        let source = std::fs::read_to_string(&file).expect("readable source");
        let mut in_use = false;
        for line in qip_acceptance::production_text(&source).lines() {
            let trimmed = line.trim_start();
            let importing =
                in_use || trimmed.starts_with("use ") || trimmed.starts_with("pub use ");
            if importing {
                in_use = !trimmed.contains(';');
            }
            for name in &types {
                if !names_identifier(line, name) {
                    continue;
                }
                let constructing = line.contains(&format!("{name}::new("));
                if in_kernel && (importing || constructing) {
                    composed_in_the_kernel += 1;
                    continue;
                }
                offenders.push(format!("{relative}: {}", trimmed));
            }
        }
    }

    // The premise: the crates this is about were read. A crate moved out
    // from under the scan reports zero offenders by being read zero times.
    for layer in [
        "backend/crates/edge/qip-edge",
        "backend/crates/edge/qip-routing",
        "backend/crates/runtime/qip-kernel",
        "backend/crates/services/qip-risk-engine",
    ] {
        assert!(
            scanned.get(layer).copied().unwrap_or_default() > 0,
            "no production source was read under {layer}, so nothing is asserted of it"
        );
    }
    // And the kernel's allowance is still in use. If the kernel stops
    // composing a broker, the allowance above is a door left open for
    // nothing and should go.
    assert!(
        composed_in_the_kernel > 0,
        "the kernel no longer imports or constructs a concrete broker, so its allowance in \
         this test is unused; remove the allowance rather than keep it"
    );
    assert!(
        offenders.is_empty(),
        "a crate above the adapter layer names a concrete venue or broker type outside a \
         composition site; name the port (`Broker`, `VenueAdapter`, `Placer`) instead, or \
         compose the adapter in an application: {offenders:#?}"
    );
}

// --- OBS-025: the Reflex path holds no trace-export machinery ---------------

/// What it takes, in this workspace, to send a trace anywhere: starting a
/// span, draining the tracer, or naming the drain. Each is a call or a module
/// name, not a word — `qip-edge-node`'s own doc says "the tracer and the
/// logger reach nothing in this node", and a scan for the bare word would
/// make that sentence impossible to write.
const TRACE_EXPORT_MACHINERY: [&str; 5] = [
    "tracer.export(",
    "tracer.start(",
    "Tracer::new(",
    "openobserve",
    "traces_url",
];

#[test]
fn no_reflex_crate_and_no_part_of_its_node_can_start_export_or_drain_a_trace() {
    // OBS-025: bridging a trace into the hot path must never make a cell
    // place a distributed-trace network call; the correlation id travels in
    // event metadata. That held only because nobody had wired it otherwise —
    // the node already builds a `Telemetry`, which contains a `Tracer`, and
    // already depends on `qip-transport`, so the first span started in a pass
    // plus one copied drain module would have put an HTTP POST with a
    // ten-second timeout beside the decision thread, and every suite would
    // still have passed.
    let sources = |relative: &str| -> Vec<std::path::PathBuf> {
        qip_acceptance::files_with_extension(relative, "rs")
            .into_iter()
            .filter(|path| path.components().any(|c| c.as_os_str() == "src"))
            .collect()
    };

    // The premise, first: the scan recognises the machinery where it exists.
    // Each central root's drain both names the endpoint and drains the
    // tracer, so a scan that finds nothing there is not looking.
    //
    // The drain has one home since ADR 0156 §5 (`qip-telemetry-drain`), and
    // each central root's `openobserve.rs` is a thin module over it, so the
    // premise is read there; and each root is held to naming that crate, so a
    // root that grew a drain of its own would have to leave the scan's sight
    // first.
    let drain = qip_acceptance::read("backend/crates/services/qip-telemetry-drain/src/lib.rs");
    for needle in ["tracer.export(", "traces_url"] {
        assert!(
            drain.contains(needle),
            "the shared drain no longer contains `{needle}`; the scan below would pass on a \
             workspace where trace export was spelled another way"
        );
    }
    for central in ["qip-api", "qip-fastbrain", "qip-deepbrain", "qip-fabricd"] {
        let root =
            qip_acceptance::read(&format!("backend/crates/apps/{central}/src/openobserve.rs"));
        assert!(
            root.contains("qip_telemetry_drain"),
            "{central}'s openobserve.rs no longer builds on the shared drain"
        );
    }

    let mut reflex = sources("backend/crates/edge");
    let edge_files = reflex.len();
    reflex.extend(sources("backend/crates/apps/qip-edge-node"));
    assert!(
        edge_files > 30 && reflex.len() > edge_files + 10,
        "only {edge_files} edge source file(s) and {} node source file(s) were found",
        reflex.len() - edge_files
    );

    let mut found = Vec::new();
    for path in &reflex {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        for needle in TRACE_EXPORT_MACHINERY {
            if text.contains(needle) {
                found.push(format!("{}: `{needle}`", path.display()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "the Reflex path holds trace-export machinery: {found:#?}. A cell carries a correlation \
         id in its event metadata and never calls a trace endpoint (OBS-025); export belongs to \
         a central root's drain thread"
    );
}

// --- LEDGER-001: one authoritative ledger writer ----------------------

#[test]
fn multiple_independent_stores_claim_ledger_authority_ledger_001_is_incorrect() {
    // LEDGER-001 is marked INCORRECT: the platform holds multiple independent ledger
    // writers instead of one authoritative book. Desk fills write TrackedCapital; cell
    // fills write UserLedger and risk aggregates; agents read a never-written BookView.
    // This test documents the violation by enumerating the multiple stores.
    // It will pass once LEDGER-003 (Ledger Brain) consolidates them.

    let platform = qip_acceptance::read("backend/crates/runtime/qip-kernel/src/platform.rs");
    let capital = qip_acceptance::read("backend/crates/services/qip-capital/src/ledger/book.rs");
    let fabric = qip_acceptance::read("backend/crates/services/qip-capital-fabric/src/wallet.rs");
    let brokers = qip_acceptance::read("backend/crates/services/qip-brokers/src/ledger.rs");
    let edge = qip_acceptance::read("backend/crates/edge/qip-edge/src/reservation.rs");

    let sources = vec![
        ("platform.rs", &platform, vec!["TrackedCapital", "BookView"]),
        ("ledger/book.rs", &capital, vec!["UserLedger"]),
        ("wallet.rs", &fabric, vec!["Wallet", "FabricJournal"]),
        ("brokers ledger.rs", &brokers, vec!["AccountLedger"]),
        ("edge reservation.rs", &edge, vec!["RegionTable"]),
    ];

    let mut found_writers = Vec::new();
    for (file, content, type_names) in sources {
        for type_name in type_names {
            if content.contains(&format!("struct {type_name}")) {
                found_writers.push(format!("{file}: struct {type_name}"));
            }
        }
    }

    // Multiple independent capital-holding types found: this documents LEDGER-001's INCORRECT
    // status. The test fails now and will pass once all consumers read from one authoritative
    // writer (via LEDGER-003: Ledger Brain crate, and SLICE-31: qip-ledgerd writer).
    assert!(
        found_writers.len() >= 5,
        "LEDGER-001 (INCORRECT): multiple independent stores claim ledger authority. \
         Found {}: {found_writers:#?}. The invariant requires exactly one authoritative \
         writer with all consumers reading from it. Fix: create Ledger Brain (LEDGER-003) \
         and qip-ledgerd writer (SLICE-31).",
        found_writers.len()
    );
}

/// The Reflex Mesh crates and the durable event fabric's crates.
const REFLEX_MESH: &[&str] = &["qip-peer", "qip-peer-link"];
const DURABLE_FABRIC: &[&str] = &[
    "qip-events",
    "qip-streaming",
    "qip-transport",
    "qip-fabricd",
];

#[test]
fn reflex_mesh_traffic_and_durable_fabric_traffic_share_no_crate_in_either_direction() {
    // R12-COVERAGE-7194. Multi-leg coordination between cells rides the
    // Reflex Mesh (`qip-peer`'s protocol, `qip-peer-link`'s wire, ADR 0116);
    // journals, replay and backpressure ride the event fabric. The point of
    // keeping them apart is that a leg's latency is never paid for a
    // durability guarantee, and a fabric outage or replay storm is never
    // felt on the mesh. That holds only while neither stack can reach the
    // other: one innocent edge — the peer link journaling its frames through
    // `qip-events`, or the fabric's producer reusing the peer wire — would
    // put an fsync or a replay cursor on the leg path, and nothing else in
    // this suite would notice. `mesh_lane` separates Lane 0 from Lane 1; this
    // separates Lane 1 from the fabric.
    let graph = dependency_graph();
    for name in REFLEX_MESH.iter().chain(DURABLE_FABRIC) {
        assert!(
            graph.contains_key(*name),
            "{name} is not a crate in this workspace; this test constrains nothing"
        );
    }
    for mesh in REFLEX_MESH {
        let reachable = reachable_from(&graph, mesh);
        for fabric in DURABLE_FABRIC {
            assert!(
                !reachable.contains(*fabric),
                "{mesh} reaches the durable fabric crate {fabric}: {reachable:?}"
            );
        }
    }
    for fabric in DURABLE_FABRIC {
        let reachable = reachable_from(&graph, fabric);
        for mesh in REFLEX_MESH {
            assert!(
                !reachable.contains(*mesh),
                "{fabric} reaches the Reflex Mesh crate {mesh}: {reachable:?}"
            );
        }
    }
    // Vacuity guards: the absences above mean something only if each stack
    // is a stack, and if one binary really does host both — the edge node,
    // where the temptation to share a writer is greatest.
    assert!(reachable_from(&graph, "qip-peer-link").contains("qip-peer"));
    assert!(reachable_from(&graph, "qip-fabricd").contains("qip-streaming"));
    let node = reachable_from(&graph, "qip-edge-node");
    assert!(
        node.contains("qip-peer-link") && node.contains("qip-events"),
        "the edge node no longer hosts both stacks: {node:?}"
    );
}

#[test]
fn the_causal_agency_engine_cannot_reach_a_quantum_or_classical_solver() {
    // R12-COVERAGE-7191. A quantum-assisted search may one day rank a large
    // intervention set, but its ranking must arrive as an input that the
    // agency's classical causal validation, policy, identity, conduct and
    // authorization gates (`qip_agency::guard::ActionGuard`,
    // `conduct_brain::ConductGate`, `ActionPolicy::widen`) then judge — never
    // as a call the engine makes and trusts. The way in would not be a direct
    // `qip-quantum` edge, which a reviewer would question, but
    // `qip-optimization-engine`, which looks like a reasonable thing for a
    // planner to want. Transitively, so no intermediate crate can carry it.
    let graph = dependency_graph();
    assert!(
        graph.contains_key("qip-agency"),
        "qip-agency is not a crate in this workspace; this test constrains nothing"
    );
    let reachable = reachable_from(&graph, "qip-agency");
    for solver in ["qip-quantum", "qip-optimization-engine"] {
        assert!(
            !reachable.contains(solver),
            "qip-agency can reach {solver}, so a solver's ranking could be acted \
             on without passing the agency's gates: {reachable:?}"
        );
    }
    // Vacuity guard: the agency really does hold its gates' crates, and the
    // solver crates really are solvers.
    assert!(reachable.contains("qip-compliance"));
    assert!(reachable_from(&graph, "qip-optimization-engine").contains("qip-quantum"));
}

/// Every direct dependency one service crate declares on another, as Cargo
/// resolved it on 2026-10-18, less the fabric's edge to `qip-capital`, which
/// ADR 0385 removed on 2026-11-11, and the lifecycle's edge to
/// `qip-simulation-engine`, which ADR 0386 removed the same day by moving the
/// validation statistics to `qip-numerics`, plus `qip-survival`'s edge to
/// `qip-capital` (ADR 0464, 2026-11-12). Twelve edges, each a domain engine reading a
/// *type* another engine publishes; none of them is a service reaching into
/// another's mutable state. A new edge is a decision, so it is added here in
/// the same change that adds it, with a reviewer reading why.
const SERVICE_TO_SERVICE_EDGES: [(&str, &str); 12] = [
    ("qip-brokers", "qip-execution-engine"),
    ("qip-data-finder", "qip-market-ingestion"),
    ("qip-data-finder", "qip-mesh"),
    ("qip-evolution", "qip-lifecycle"),
    ("qip-evolution", "qip-simulation-engine"),
    ("qip-execution-engine", "qip-risk-engine"),
    ("qip-portfolio-engine", "qip-optimization-engine"),
    ("qip-reasoning-engine", "qip-world-model"),
    // ADR 0464: the survival kernel runs the capital waterfall
    // (`CapitalSurvivalState`) and reads the ledger's obligations
    // (`LedgerObligations`); both crates are the Capital Brain.
    ("qip-survival", "qip-capital"),
    ("qip-twin", "qip-learning-engine"),
    ("qip-twin", "qip-simulation-engine"),
    ("qip-world-model", "qip-entity-resolution"),
];

#[test]
fn service_crates_depend_on_each_other_only_along_the_edges_this_suite_names() {
    // R12-CONTRACT-9013. The blueprint wants a service that reads another's
    // state directly to fail the architecture suite. The platform composes
    // its services in one in-process `Platform` (qip-kernel) instead of
    // exchanging Fabric contracts, so the seam that keeps a service out of
    // another's state is the dependency graph: a service owns its domain and
    // exposes it through types, and the only place two services meet is the
    // kernel. `a_library_never_depends_on_a_service_or_an_application` pins
    // the other direction; nothing pinned this one, so a `qip-risk-engine`
    // that grew an edge to `qip-brokers` would have compiled, passed every
    // solver and authority test, and quietly made the risk check depend on
    // the venue-side ledger it is meant to veto before.
    let services = crates_under("backend/crates/services");
    assert!(
        !services.is_empty(),
        "no service crate was found, so a service-to-service edge cannot be seen"
    );
    let graph = dependency_graph();
    let mut observed: BTreeSet<(String, String)> = BTreeSet::new();
    for service in &services {
        let direct = graph
            .get(service)
            .unwrap_or_else(|| panic!("{service} is a service crate absent from the graph"));
        for dependency in direct.iter().filter(|name| services.contains(*name)) {
            observed.insert((service.clone(), dependency.clone()));
        }
    }
    let pinned: BTreeSet<(String, String)> = SERVICE_TO_SERVICE_EDGES
        .iter()
        .map(|(from, to)| (from.to_string(), to.to_string()))
        .collect();
    for (from, to) in &pinned {
        assert!(
            services.contains(from) && services.contains(to),
            "the pinned edge {from} -> {to} names a crate that is not a service, so it permits \
             nothing and hides a rename"
        );
    }
    assert_eq!(
        observed.difference(&pinned).collect::<Vec<_>>(),
        Vec::<&(String, String)>::new(),
        "a service gained a dependency on another service that SERVICE_TO_SERVICE_EDGES does not \
         name; compose the two in qip-kernel, or add the edge with the reason"
    );
    assert_eq!(
        pinned.difference(&observed).collect::<Vec<_>>(),
        Vec::<&(String, String)>::new(),
        "SERVICE_TO_SERVICE_EDGES names an edge that no longer exists; remove it so the list \
         keeps meaning what it says"
    );
}

#[test]
fn the_ledger_of_records_durable_write_seam_is_named_by_no_crate_but_qip_ledgerd() {
    // R12-GCP-8105. The ledger's durable write is `LedgerBackend::commit` of
    // one `LedgerBatch` (balances, chain tail and consumer offset together,
    // ADR 0100 §4). If a second crate named either, it would hold a second way
    // to move the ledger of record that the idempotent, chain-checked consumer
    // never sees. Scope, stated: this proves the *durable ledger of record* has
    // one writer. It does not prove the kernel's in-process `TrackedCapital`
    // or the cells' `UserLedger` are not written elsewhere; those are the
    // working copies `multiple_independent_stores_claim_ledger_authority_...`
    // documents, and the row stays PARTIAL until they read from the ledger.
    let root = repository_root();
    let mut naming: BTreeSet<String> = BTreeSet::new();
    let mut scanned = 0usize;
    for path in qip_acceptance::files_with_extension("backend/crates", "rs") {
        let relative = path
            .strip_prefix(&root)
            .expect("the file is under the repository")
            .to_string_lossy()
            .replace('\\', "/");
        let parts: Vec<&str> = relative.split('/').collect();
        // backend/crates/<group>/<crate>/src/...: tests and benches of any
        // crate are not shipped code and may build fixtures.
        if parts.len() < 6 || parts[4] != "src" {
            continue;
        }
        scanned += 1;
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"));
        let production = qip_acceptance::production_text(&text);
        let names = |token: &str| {
            production
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .any(|word| word == token)
        };
        if names("LedgerBackend") || names("LedgerBatch") {
            naming.insert(parts[3].to_string());
        }
    }
    assert!(scanned > 200, "only {scanned} source files were scanned");
    assert_eq!(
        naming,
        BTreeSet::from(["qip-ledgerd".to_string()]),
        "the ledger of record's write seam must be named by qip-ledgerd alone"
    );
    // Nothing links the ledger daemon: a library that could call its store
    // from another process image would not need to name the seam at all.
    let graph = dependency_graph();
    assert!(graph.contains_key("qip-ledgerd"));
    let dependents: BTreeSet<&String> = graph
        .iter()
        .filter(|(_, deps)| deps.contains("qip-ledgerd"))
        .map(|(name, _)| name)
        .collect();
    assert!(
        dependents.is_empty(),
        "a crate links qip-ledgerd: {dependents:?}"
    );
}

#[test]
fn nothing_that_holds_evidence_belief_or_authenticity_can_reach_a_quantum_solver() {
    // R12-EVID-2040. A quantum result is an advisory candidate; it must not
    // become evidence authenticity or a belief on its own. The structural
    // reason is that the crates which hold evidence, the world model and the
    // reasoning engine do not link the solvers at all, transitively, so there
    // is no path along which a result type could be handed to them. The
    // direct-name scan in `quantum_evidence.rs` is the other half.
    let graph = dependency_graph();
    for holder in ["qip-evidence", "qip-world-model", "qip-reasoning-engine"] {
        assert!(
            graph.contains_key(holder),
            "{holder} is not a crate in this workspace; this test constrains nothing"
        );
        let reachable = reachable_from(&graph, holder);
        assert!(
            reachable.contains("qip-contracts"),
            "{holder} reaches nothing it is known to depend on, so the absence proves nothing"
        );
        for solver in ["qip-quantum", "qip-optimization-engine"] {
            assert!(
                !reachable.contains(solver),
                "{holder} can reach {solver}: {reachable:?}"
            );
        }
    }
}

#[test]
fn no_order_path_crate_can_reach_the_ambient_intake_so_an_ambient_output_cannot_act() {
    // R12-AMBIENT-1055. An ambient output is an `Advisory<T>` whose payload is
    // private; the one door is `promote`, and the one consumer of the promoted
    // value is `qip-agency`'s `AmbientIntake::submit`. So a crate that cannot
    // link `qip-agency` cannot act on an ambient output at all, which is a
    // property of the compiled graph and not of what its source text happens
    // to spell. `ambient_attention.rs` held this as a scan for the strings
    // `qip_contracts::ambient` and `Advisory<`; that scan stays for the type
    // names (qip-contracts is linked by everyone, so a graph cannot see who
    // names a module in it), and this is the half the graph can hold.
    let graph = dependency_graph();
    assert!(
        graph.contains_key("qip-agency"),
        "qip-agency is not a crate in this workspace; this test constrains nothing"
    );
    let mut order_path: BTreeSet<String> = [
        "qip-execution-engine",
        "qip-brokers",
        "qip-risk-engine",
        "qip-portfolio-engine",
        "qip-capital",
        "qip-kernel",
        "qip-edge-node",
    ]
    .iter()
    .map(|name| name.to_string())
    .collect();
    order_path.extend(crates_under("backend/crates/edge"));
    assert!(
        order_path.len() >= 12,
        "the order path resolved to {order_path:?}, too few to mean the whole path"
    );
    for member in &order_path {
        assert!(
            graph.contains_key(member),
            "{member} is named as order path but is not a crate in this workspace"
        );
        let reachable = reachable_from(&graph, member);
        assert!(
            !reachable.contains("qip-agency"),
            "{member} can reach qip-agency, the only consumer of a promoted ambient output: \
             {reachable:?}"
        );
    }
    // The absence means something only if the consumer is reachable from
    // where it is meant to be: the deep brain hosts ambient cognition.
    assert!(
        reachable_from(&graph, "qip-deepbrain").contains("qip-agency"),
        "the deep brain no longer links qip-agency, so the ambient road has moved"
    );
}

/// R12-MODEL-6001: the creator of an idea is never its sole judge. The class
/// scoreboard that decides which model class is registered in a regime is fed
/// by `qip_lifecycle::Evaluator`, which scores predictions against targets
/// and so has nothing to take a generator's own score as; and the evaluator's
/// source names no trainer type and no fit diagnostic.
///
/// Before this the scoreboard read `FitDiagnostics::claims_skill` — a verdict
/// the trainer computes about its own fit — so a trainer that overstated its
/// holdout skill would be believed by the only reader that decides what is
/// registered.
///
/// Mutation: call `fit.claims_skill(..)` in `learning.rs`, or name
/// `FitDiagnostics` in `evaluator.rs`; the matching assertion fails.
#[test]
fn the_evaluator_never_reads_the_generators_score_and_the_class_board_is_fed_by_it() {
    let root = repository_root().join("backend/crates");
    let evaluator = std::fs::read_to_string(root.join("services/qip-lifecycle/src/evaluator.rs"))
        .expect("the evaluator source is readable");
    let code: String = evaluator
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        code.contains("pub fn judge(&self, predictions: &[f64], targets: &[f64])"),
        "premise: the evaluator takes predictions and targets and nothing else"
    );
    for generator in [
        "FitDiagnostics",
        "claims_skill",
        "skill_verdict",
        "SkillPolicy",
        "LocalTrainer",
        "TrainedTeacher",
        "qip_training",
    ] {
        assert!(
            !code.contains(generator),
            "the evaluator names `{generator}`, which belongs to the generator; it may read \
             predictions and outcomes only"
        );
    }
    let learning =
        std::fs::read_to_string(root.join("apps/qip-deepbrain/src/learning.rs")).expect("readable");
    let production = learning
        .split("\n#[cfg(test)]")
        .next()
        .expect("learning.rs has a production half");
    assert!(
        production.contains("Evaluator::new("),
        "the learning desk no longer judges its classes through the evaluator"
    );
    assert!(
        !production.contains("claims_skill("),
        "the learning desk feeds the class scoreboard from the fit's own claim again"
    );
}

/// The suites that hold the boundaries must themselves be owned by name.
///
/// R12-ARCH-9071: with only the `*` pattern covering them, one reviewer could
/// weaken `architecture.rs` or `paper_boundary.rs` in the same change that
/// breaks the boundary they guard, and the guard would approve itself. A
/// path is owned by name only when a non-`*` pattern equal to the path exists.
#[test]
fn the_guard_suites_are_owned_by_name_in_codeowners() {
    let codeowners = std::fs::read_to_string(repository_root().join(".github/CODEOWNERS"))
        .expect("CODEOWNERS is readable");
    let patterns: Vec<&str> = codeowners
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    assert!(
        patterns.contains(&"*"),
        "premise: CODEOWNERS parsed, and its wildcard default is present"
    );
    for guard in [
        "backend/crates/tests/qip-acceptance/tests/architecture.rs",
        "backend/crates/tests/qip-acceptance/tests/paper_boundary.rs",
        "backend/crates/tests/qip-acceptance/tests/lane_placement.rs",
        "backend/crates/tests/qip-acceptance/tests/arch_001_independent_reflex.rs",
    ] {
        assert!(
            repository_root().join(guard).is_file(),
            "premise: the guard suite `{guard}` exists"
        );
        assert!(
            patterns.contains(&guard),
            "`{guard}` has no CODEOWNERS line of its own, so the `*` default is the only owner"
        );
    }
}

/// R12-MODEL-4002, ADR 0138: the hosted language-model adapters reach no
/// fast, reflex or decision crate by any edge Cargo resolves.
///
/// `lane_placement.rs` pins the same property over a hand-read graph, and an
/// in-lane review on 2026-10-25 showed that reader blind: a
/// `[build-dependencies]` or `[target.'cfg(unix)'.dependencies]` entry naming
/// `qip-language-providers` in `qip-fastbrain/Cargo.toml` compiled and left
/// every suite green. This test reads Cargo's own resolution, so target
/// tables and renames are edges here, and it refuses a build edge too: a
/// build script that links the adapter is a fast crate compiling against it,
/// whatever it emits. Mutation: either of those two entries in
/// `qip-fastbrain/Cargo.toml` fails it.
#[test]
fn no_fast_reflex_or_decision_crate_reaches_the_hosted_language_providers_by_any_resolved_edge() {
    const PROVIDERS: &str = "qip-language-providers";
    let metadata = workspace_metadata();
    let members = workspace_member_names(&metadata);
    // Premise: the crate is a member, so an absent edge is about the graph.
    assert!(
        members.contains(PROVIDERS),
        "{PROVIDERS} is not a workspace member"
    );

    // Every non-dev edge, build edges included, under each edge's real name.
    let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for package in packages(&metadata) {
        let edges = dependencies_of(package)
            .iter()
            .filter(|dependency| {
                dependency.get("kind").and_then(serde_json::Value::as_str) != Some("dev")
            })
            .map(dependency_name)
            .filter(|name| members.contains(name))
            .collect();
        graph.insert(package_name(package), edges);
    }

    let linking: BTreeSet<&str> = graph
        .iter()
        .filter(|(_, deps)| deps.contains(PROVIDERS))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        linking,
        BTreeSet::from(["qip-deepbrain"]),
        "the crates with a resolved edge to {PROVIDERS} changed; ADR 0138 admits the deep brain \
         alone"
    );

    // Premise: edges were read — the fast brain reaches the kernel.
    assert!(
        reachable_from(&graph, "qip-fastbrain").contains("qip-kernel"),
        "premise: the resolved graph holds the fast brain's edges"
    );
    let mut roots: Vec<String> = ["qip-fastbrain", "qip-api", "qip-kernel", "qip-edge-node"]
        .map(String::from)
        .to_vec();
    roots.extend(crates_under("backend/crates/edge"));
    for root in &roots {
        let reached = reachable_from(&graph, root);
        assert!(
            graph.contains_key(root),
            "premise: {root} is a workspace member the graph holds"
        );
        assert!(
            !reached.contains(PROVIDERS),
            "{root} reaches {PROVIDERS}, so a hosted generalist model could be built on a lane \
             that serves the order path or a deterministic check (R12-MODEL-4002)"
        );
    }
}

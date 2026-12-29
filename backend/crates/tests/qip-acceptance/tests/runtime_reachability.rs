//! Requirements-to-runtime traceability gate.
//!
//! A completion assessment found hundreds of requirements marked implemented
//! whose code no binary could reach: tested in isolation, called by nothing
//! that ships. "Implemented" and "running" had drifted apart and nothing in the
//! build said so. This suite makes the gap a build failure at two grains.
//!
//! **Part A, crate level (hard gate).** Every non-test crate must be in the
//! transitive `[dependencies]` closure of some crate under `crates/apps/`. A
//! crate outside it cannot execute in any deployed process whatever its tests
//! say. The only exemptions are named in `NOT_A_RUNTIME_CRATE`, each with a
//! reason; an exemption that has become reachable fails too, and so does a
//! register row that calls an exempt crate's code integrated or deployable.
//! An exemption therefore costs the register its claim, and cannot be used to
//! keep one.
//!
//! **Part B, symbol level (ratchet, best effort).** A crate can be linked and
//! still never call the thing a requirement is about. `PROBES` names
//! production entry points and the text of a call that reaches them. The scan
//! looks for that call in non-test source outside the defining file. Probes in
//! `EXPECTED_UNWIRED` are the known backlog: they do not fail the build while
//! unwired, but they fail the moment they are wired (remove them from the
//! list) and any probe not listed that is found unwired fails. The backlog
//! can only shrink.
//!
//! Limits, stated so the gate is not read as more than it is. The scan is
//! textual: comments, string literals, `#[cfg(test)]`/`#[test]` items,
//! out-of-line test modules, and `tests/`, `benches/`, `examples/` are
//! excluded, but a call that exists in production source is not proven to be
//! *executed* (it may sit in a function nothing calls), a call through a
//! re-exporting alias or a macro is not seen, and a renamed dependency
//! (`package = "..."`) is not followed in Part A. "Wired" here means "a
//! production call site exists", which is necessary for reachability and not
//! sufficient for it.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

fn crates_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("backend/crates exists beside the acceptance crate")
}

// ---------------------------------------------------------------- Part A

/// Crates that no app depends on, and why that is acceptable. Every entry
/// must be unreachable today (checked) so a stale exemption cannot linger.
const NOT_A_RUNTIME_CRATE: &[(&str, &str)] = &[
    // A test-suite crate: it depends on everything in `[dev-dependencies]` so
    // it can assert across seams, and nothing may depend on it.
    ("qip-acceptance", "cross-cutting test suite; never shipped"),
    // The v13.0 engines, added 2026-12-23: decision logic with its own tests
    // and no caller. Each needs an app to link it and call it, and the day one
    // does, `the_exemption_list_holds_only_crates_that_are_still_unreachable`
    // makes it leave this list. Until then its register rows may not say
    // `integrated` or `deployable`, which
    // `no_register_row_calls_an_unlinked_crate_integrated_or_deployable` holds.
    (
        "qip-daily-mandate",
        "v13.0 daily mandate: no app runs its clock, hunt or daily report yet",
    ),
    (
        "qip-frontier-ai",
        "v13.0 frontier AI: no app admits a model or routes a call through it yet",
    ),
    (
        "qip-ingest-fabric",
        "v13.0 ingestion fabric: no app fetches through it, and the scout zone it describes is \
         in no root",
    ),
    (
        "qip-money-engine",
        "v13.0 Money Engine: no app books a profit centre in it yet",
    ),
    (
        "qip-quantum-profit",
        "v13.0 quantum for profit: no app qualifies or costs a quantum job through it yet",
    ),
    (
        "qip-release-assurance",
        "v13.0 release evidence: only its own tests read the committed candidate",
    ),
    (
        "qip-web-trust",
        "v13.0 web trust: no app passes a scraped claim through it yet",
    ),
];

struct CrateInfo {
    dir: PathBuf,
    deps: BTreeSet<String>,
}

/// Read `name` and the `[dependencies]` names (including `target.*` tables and
/// the `[dependencies.x]` table form) with plain string handling. `[dev-` and
/// `[build-` dependencies are deliberately not followed: they do not link into
/// a shipped binary.
fn parse_manifest(text: &str) -> (Option<String>, BTreeSet<String>) {
    let mut name = None;
    let mut deps = BTreeSet::new();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            section = line.trim_matches(|c| c == '[' || c == ']').to_string();
            // `[dependencies.qip-x]` names the dependency in the header.
            if let Some(rest) = section.strip_prefix("dependencies.") {
                deps.insert(rest.trim().to_string());
            }
            continue;
        }
        let is_dep_table = section == "dependencies"
            || (section.starts_with("target.") && section.ends_with(".dependencies"));
        if section == "package" && line.starts_with("name") {
            if let Some((_, v)) = line.split_once('=') {
                name = Some(v.trim().trim_matches('"').to_string());
            }
        } else if is_dep_table {
            let key: String = line
                .chars()
                .take_while(|c| !matches!(c, ' ' | '=' | '.' | '\t'))
                .collect();
            if !key.is_empty() {
                deps.insert(key);
            }
        }
    }
    (name, deps)
}

fn load_crates(root: &Path) -> BTreeMap<String, CrateInfo> {
    let mut out = BTreeMap::new();
    for group in fs::read_dir(root).expect("read crates root").flatten() {
        if !group.path().is_dir() {
            continue;
        }
        for member in fs::read_dir(group.path()).expect("read group").flatten() {
            let manifest = member.path().join("Cargo.toml");
            let Ok(text) = fs::read_to_string(&manifest) else {
                continue;
            };
            let (name, deps) = parse_manifest(&text);
            let name = name.unwrap_or_else(|| panic!("{} has no package name", manifest.display()));
            out.insert(
                name,
                CrateInfo {
                    dir: member.path(),
                    deps,
                },
            );
        }
    }
    out
}

/// Crates reachable from `roots` through `[dependencies]`, roots included.
fn closure(crates: &BTreeMap<String, CrateInfo>, roots: &[String]) -> BTreeSet<String> {
    let mut seen: BTreeSet<String> = roots.iter().cloned().collect();
    let mut stack: Vec<String> = roots.to_vec();
    while let Some(c) = stack.pop() {
        if let Some(info) = crates.get(&c) {
            for d in &info.deps {
                if crates.contains_key(d) && seen.insert(d.clone()) {
                    stack.push(d.clone());
                }
            }
        }
    }
    seen
}

fn app_roots(root: &Path, crates: &BTreeMap<String, CrateInfo>) -> Vec<String> {
    let apps = root.join("apps");
    crates
        .iter()
        .filter(|(_, i)| i.dir.starts_with(&apps))
        .map(|(n, _)| n.clone())
        .collect()
}

/// Unreachable crates not covered by `exempt`.
fn unreachable_crates(
    crates: &BTreeMap<String, CrateInfo>,
    roots: &[String],
    exempt: &BTreeSet<&str>,
) -> Vec<String> {
    let reach = closure(crates, roots);
    crates
        .keys()
        .filter(|n| !reach.contains(*n) && !exempt.contains(n.as_str()))
        .cloned()
        .collect()
}

#[test]
fn every_non_test_crate_is_reachable_from_an_app() {
    let root = crates_root();
    let crates = load_crates(&root);
    let roots = app_roots(&root, &crates);
    assert!(
        roots.len() >= 8,
        "premise: the apps directory holds the eight binaries, found {roots:?}"
    );
    assert!(
        crates.len() > 40,
        "premise: the scan found the workspace's crates, found {}",
        crates.len()
    );
    let exempt: BTreeSet<&str> = NOT_A_RUNTIME_CRATE.iter().map(|(n, _)| *n).collect();
    let orphans = unreachable_crates(&crates, &roots, &exempt);
    println!("unreachable non-test crates: {orphans:?}");
    assert!(
        orphans.is_empty(),
        "crates no app links, directly or transitively: {orphans:?}. Either an app \
         (or a crate an app depends on) must list each under [dependencies] and \
         call it, or the crate belongs in NOT_A_RUNTIME_CRATE with a reason"
    );
}

#[test]
fn the_exemption_list_holds_only_crates_that_are_still_unreachable() {
    let root = crates_root();
    let crates = load_crates(&root);
    let reach = closure(&crates, &app_roots(&root, &crates));
    for (name, why) in NOT_A_RUNTIME_CRATE {
        assert!(!why.is_empty(), "{name} is exempt without a reason");
        assert!(
            crates.contains_key(*name),
            "{name} is exempt but no such crate exists; remove the entry"
        );
        assert!(
            !reach.contains(*name),
            "{name} is now reachable from an app; remove it from NOT_A_RUNTIME_CRATE"
        );
    }
}

/// `(row id, crate)` for every row that cites one of `unlinked`'s own files as
/// evidence and still says `integrated` or `deployable`.
///
/// Read from the evidence and not from the row's prose: a row may mention a
/// crate it does not rest on, but the evidence is what it is scored from.
fn overclaimed(
    rows: &[serde_json::Value],
    unlinked: &BTreeMap<String, String>,
) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for row in rows {
        let claims = ["integrated", "deployable"]
            .iter()
            .any(|flag| row[flag].as_bool() == Some(true));
        if !claims {
            continue;
        }
        let evidence: Vec<&str> = row["evidence"]
            .as_array()
            .map(|cited| cited.iter().filter_map(|e| e.as_str()).collect())
            .unwrap_or_default();
        for (name, directory) in unlinked {
            if evidence.iter().any(|cited| cited.contains(directory)) {
                let id = row["id"].as_str().unwrap_or("<no id>").to_string();
                found.push((id, name.clone()));
            }
        }
    }
    found
}

/// The failure this prevents has happened: on 2026-12-29 sixty-two v13.0 rows
/// said `integrated: true` and `deployable: true` for seven crates no binary
/// linked, so the register reported a money engine that nothing ran.
///
/// Mutation: set `integrated` back to true on `R13-CAPITAL-11001` (this fails
/// naming it), or drop the evidence match in `overclaimed` (the fixture fails).
#[test]
fn no_register_row_calls_an_unlinked_crate_integrated_or_deployable() {
    let root = crates_root();
    let crates = load_crates(&root);
    let unlinked: BTreeMap<String, String> = NOT_A_RUNTIME_CRATE
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| *name != "qip-acceptance")
        .map(|name| {
            let info = crates
                .get(name)
                .unwrap_or_else(|| panic!("{name} is exempt but no such crate exists"));
            let inside = info
                .dir
                .strip_prefix(&root)
                .expect("a workspace crate is under backend/crates");
            (
                name.to_string(),
                format!("backend/crates/{}/", inside.to_string_lossy()),
            )
        })
        .collect();

    // The rule on fixtures, so it holds on the day the list is empty.
    let fixture: BTreeMap<String, String> = BTreeMap::from([(
        "qip-x".to_string(),
        "backend/crates/services/qip-x/".to_string(),
    )]);
    let row = |integrated: bool, deployable: bool, evidence: &str| {
        serde_json::json!({
            "id": "R0", "integrated": integrated, "deployable": deployable,
            "evidence": [evidence],
        })
    };
    let cited = "backend/crates/services/qip-x/src/lib.rs";
    for claim in [row(true, false, cited), row(false, true, cited)] {
        assert_eq!(
            overclaimed(&[claim], &fixture),
            [("R0".to_string(), "qip-x".to_string())]
        );
    }
    let neighbour = "backend/crates/services/qip-xy/src/lib.rs";
    assert!(
        overclaimed(
            &[row(false, false, cited), row(true, true, neighbour)],
            &fixture
        )
        .is_empty(),
        "a row that claims nothing, or that rests on a crate with a longer name, was refused"
    );

    let directory = root.join("../../docs/blueprint/assessment");
    let mut rows: Vec<serde_json::Value> = Vec::new();
    for entry in fs::read_dir(&directory)
        .expect("the assessment directory is readable")
        .flatten()
    {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let text = fs::read_to_string(&path).expect("an assessment file is readable");
            let parsed: Vec<serde_json::Value> = serde_json::from_str(&text)
                .unwrap_or_else(|error| panic!("{} does not parse: {error}", path.display()));
            rows.extend(parsed);
        }
    }
    assert!(
        rows.len() > 1500,
        "premise: the register's rows were read, found {}",
        rows.len()
    );
    for (name, directory) in &unlinked {
        assert!(
            rows.iter()
                .any(|row| row["evidence"].as_array().is_some_and(|cited| cited
                    .iter()
                    .any(|e| e.as_str().is_some_and(|e| e.contains(directory))))),
            "premise: no register row cites {directory}, so nothing here was checked for {name}"
        );
    }
    let overclaimed = overclaimed(&rows, &unlinked);
    assert!(
        overclaimed.is_empty(),
        "register rows call code that no app links integrated or deployable: {overclaimed:?}. \
         Link the crate from an app and take it off NOT_A_RUNTIME_CRATE, or set both flags false"
    );
}

/// The binaries the Cloud Run catalogue deploys, read from its `binary =`
/// lines so a workload added to the catalogue is covered the day it lands.
fn cloud_run_binaries() -> Vec<String> {
    let catalogue =
        fs::read_to_string(crates_root().join("../../infrastructure/terraform/catalogue.tf"))
            .expect("infrastructure/terraform/catalogue.tf is readable");
    catalogue
        .lines()
        .filter_map(|line| {
            let value = line
                .trim()
                .strip_prefix("binary")?
                .trim_start()
                .strip_prefix('=')?;
            Some(value.trim().trim_matches('"').to_string())
        })
        .collect()
}

#[test]
fn no_cloud_run_binary_links_code_that_constructs_a_connection_to_a_venue() {
    // R12-GCP-8114: no Cloud Run workload can place an order at a venue; only
    // the execution node can. Read as *venue* placement, because the
    // requirement's own heading is "never venue execution" and paper
    // placement against the in-process `SimulatedBroker` is what the platform
    // is (ADR 0003). An independent skeptic of the promotion found nothing
    // guarding it: qip-fastbrain depends on qip-brokers, which exports the
    // REST order-entry adapter, and no test refused a Cloud Run binary
    // constructing one.
    //
    // Structural first: no catalogue binary links qip-brokers, the crate that
    // holds the REST order-entry adapter, or qip-edge-node, whose gateways
    // wrap it. The fast brain linked qip-brokers for its `Secret` type alone
    // until that type moved to `qip_core::secret` (2026-10-24). A second
    // skeptic showed why the structural half matters: a name scan alone is a
    // deny-list that an alias or a new adapter type walks round.
    //
    // Then a backstop over every crate the binaries do link: no production
    // source outside the type's own crate names `RestOrderEntryAdapter` or
    // `LiveBroker` at all, aliased or not.
    //
    // Mutation: `qip-brokers` or `qip-edge-node` added to the fast brain's
    // [dependencies], or a production line naming `RestOrderEntryAdapter`
    // anywhere under `qip-fastbrain/src`.
    let root = crates_root();
    let crates = load_crates(&root);
    let binaries = cloud_run_binaries();
    assert!(
        binaries.len() >= 3 && binaries.iter().all(|b| crates.contains_key(b)),
        "premise: the catalogue's binaries {binaries:?} are not the workspace crates it deploys"
    );
    let reach = closure(&crates, &binaries);
    assert!(
        reach.contains("qip-execution-engine") && reach.contains("qip-kernel"),
        "premise: the Cloud Run closure no longer links the desk's crates, so the walk is \
         not reading the graph the binaries are built from: {reach:?}"
    );
    for venue_crate in ["qip-brokers", "qip-edge-node"] {
        assert!(
            crates.contains_key(venue_crate),
            "premise: {venue_crate} is not a workspace crate, so its absence below proves nothing"
        );
        assert!(
            !reach.contains(venue_crate),
            "a Cloud Run binary links {venue_crate}, which holds a path to a venue outside the \
             process"
        );
    }

    let sources = production_sources(&root, &crates);
    // Premise: the scan sees a constructor where one is used today.
    assert!(
        sources.iter().any(|(rel, text)| {
            rel == "apps/qip-edge-node/src/gateway.rs"
                && text.contains("RestOrderEntryAdapter::new")
        }),
        "premise: the scan no longer finds the edge node's own RestOrderEntryAdapter::new"
    );
    let linked: Vec<String> = reach
        .iter()
        .filter_map(|name| crates.get(name))
        .filter_map(|info| info.dir.strip_prefix(&root).ok())
        .map(|dir| format!("{}/", dir.to_string_lossy()))
        .collect();
    let mut found = Vec::new();
    for (rel, text) in &sources {
        if !linked.iter().any(|dir| rel.starts_with(dir.as_str())) {
            continue;
        }
        for (needle, defined_in) in [
            // Each type's own crate may name it, re-exports included;
            // `LiveBroker` has no transport and reports itself unavailable.
            ("RestOrderEntryAdapter", "services/qip-brokers/src/"),
            ("LiveBroker", "services/qip-execution-engine/src/"),
        ] {
            if !rel.starts_with(defined_in) && text.contains(needle) {
                found.push(format!("{rel}: {needle}"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "code a Cloud Run binary links constructs a connection to a venue: {found:?}"
    );
}

#[test]
fn the_manifest_parser_ignores_dev_dependencies_and_follows_tables() {
    // Premise for the gate: a dev-dependency edge must not make a crate look
    // shipped, or the whole of Part A passes vacuously through qip-acceptance.
    let (name, deps) = parse_manifest(
        "[package]\nname = \"x\"\n[dependencies]\nqip-a.workspace = true\n\
         qip-b = { path = \"../b\" }\n[dependencies.qip-c]\npath = \"../c\"\n\
         [target.'cfg(unix)'.dependencies]\nqip-d = \"1\"\n\
         [dev-dependencies]\nqip-e.workspace = true\n[build-dependencies]\nqip-f = \"1\"\n",
    );
    assert_eq!(name.as_deref(), Some("x"));
    let got: Vec<&str> = deps.iter().map(String::as_str).collect();
    assert_eq!(got, ["qip-a", "qip-b", "qip-c", "qip-d"]);
}

// ---------------------------------------------------------------- Part B

struct Probe {
    /// Human name of the requirement's entry point.
    symbol: &'static str,
    /// File that defines it; call sites in this file do not count, because a
    /// definition's own recursion or doc example is not a caller.
    defined_in: &'static str,
    /// Text of a call that reaches it, matched at an identifier boundary.
    needle: &'static str,
}

const PROBES: &[Probe] = &[
    Probe {
        symbol: "rank_acquisitions",
        defined_in: "libs/qip-contracts/src/ambient.rs",
        needle: "rank_acquisitions(",
    },
    Probe {
        symbol: "HostedProvider::connected",
        defined_in: "libs/qip-quantum/src/provider.rs",
        needle: "HostedProvider::connected(",
    },
    // The ingestion correlation id reaches the platform only through this
    // path: the fast brain's run loop holds one SensePath, whose bridge feeds
    // Platform::observe_with_lineage. If the node stops constructing it, the
    // fast brain is back to observe() with no lineage.
    Probe {
        symbol: "PlatformBridge (via SensePath)",
        defined_in: "runtime/qip-kernel/src/bus_bridge.rs",
        needle: "SensePath::new(",
    },
    Probe {
        symbol: "ConductGate::from_policy",
        defined_in: "services/qip-agency/src/conduct_brain.rs",
        needle: "ConductGate::from_policy(",
    },
    Probe {
        symbol: "ToolRegistry::new",
        defined_in: "libs/qip-contracts/src/action.rs",
        needle: "ToolRegistry::new(",
    },
    Probe {
        symbol: "AttentionRouter",
        defined_in: "libs/qip-contracts/src/ambient.rs",
        needle: "AttentionRouter::new(",
    },
    // `Federation` itself is built through `#[derive(Default)]` on
    // `FederationStage`, so the construction a text scan can see is the stage's.
    Probe {
        symbol: "Federation (via FederationStage)",
        defined_in: "runtime/qip-kernel/src/federation_stage.rs",
        needle: "FederationStage::new(",
    },
    Probe {
        symbol: "set_survival_policy",
        defined_in: "runtime/qip-kernel/src/platform.rs",
        needle: "set_survival_policy(",
    },
    Probe {
        symbol: "drain_evidence",
        defined_in: "services/qip-market-ingestion/src/connector_feed.rs",
        needle: ".drain_evidence(",
    },
    // R12-CONTRACT-7089: the envelope is the unit both ends of the fabric
    // read. The producer's drain opens every record before it sends one
    // (qip-edge-node drain.rs); the ledger's consumer opens every ledger
    // record it applies (qip-ledgerd consumer.rs). Two probes, because one
    // caller disappearing must not hide behind the other.
    Probe {
        symbol: "FabricEnvelope::open_all (producer drain)",
        defined_in: "libs/qip-events/src/event_fabric/envelope.rs",
        needle: "FabricEnvelope::open_all(",
    },
    Probe {
        symbol: "FabricEnvelope::open_decoded (ledger consumer)",
        defined_in: "libs/qip-events/src/event_fabric/envelope.rs",
        needle: "FabricEnvelope::open_decoded(",
    },
    // The desk's booked fills reach `qip-ledgerd` only through this chain, and
    // before it existed `Platform::take_desk_outcomes` had no production
    // caller at all: the feed filled to its bound and every later fill was
    // counted unledgered. Three probes, because the run loop dropping the
    // call, the shipper dropping the acknowledgement and the shipper
    // building its records some other way are three different ways to put
    // that back.
    Probe {
        symbol: "DeskShipper::ship",
        defined_in: "runtime/qip-desk-ship/src/lib.rs",
        needle: "shipper.ship(",
    },
    Probe {
        symbol: "Platform::acknowledge_desk_outcomes",
        defined_in: "runtime/qip-kernel/src/platform.rs",
        needle: ".acknowledge_desk_outcomes(",
    },
    Probe {
        symbol: "desk_fabric::fabric_record",
        defined_in: "runtime/qip-kernel/src/desk_fabric.rs",
        needle: "fabric_record(",
    },
    // The kernel's evidence intake is reached through the seam that wraps
    // it: since 2026-10-24 (R12-EVID-1200) every root's connector arm calls
    // `admit_world_records`, which absorbs the poll's evidence and returns
    // only the records the fabric stood behind, and nothing outside the
    // kernel calls `absorb_evidence` directly.
    Probe {
        symbol: "admit_world_records (kernel evidence intake)",
        defined_in: "runtime/qip-kernel/src/evidence_intake.rs",
        needle: "platform.admit_world_records(",
    },
];

/// The known backlog: probes with no production call site. Each entry is a
/// requirement implemented and tested but reached by no binary
/// (docs/blueprint/v12-completion-plan.md, Wave 1). Wiring one makes this
/// test fail until the entry is deleted, so the list shrinks and never grows.
const EXPECTED_UNWIRED: &[&str] = &[
    // The hosted quantum provider is constructed only by tests/hosted.rs;
    // no app builds a connected provider.
    "HostedProvider::connected",
];

/// Replace comments and string/char literals with spaces, newlines kept so
/// line numbers survive.
fn blank_comments_and_strings(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < b.len() && b[i] != '\n' {
                out.push(' ');
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < b.len() {
                if b[i] == '/' && b.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if b[i] == '*' && b.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(blank(b[i]));
                    i += 1;
                }
            }
        } else if c == 'r' && (i == 0 || !(b[i - 1].is_alphanumeric() || b[i - 1] == '_')) && {
            let mut j = i + 1;
            while b.get(j) == Some(&'#') {
                j += 1;
            }
            b.get(j) == Some(&'"')
        } {
            let mut hashes = 0;
            let mut j = i + 1;
            while b[j] == '#' {
                hashes += 1;
                j += 1;
            }
            j += 1; // opening quote
            while j < b.len() {
                if b[j] == '"' && (0..hashes).all(|k| b.get(j + 1 + k) == Some(&'#')) {
                    j += 1 + hashes;
                    break;
                }
                j += 1;
            }
            for &ch in &b[i..j.min(b.len())] {
                out.push(blank(ch));
            }
            i = j;
        } else if c == '"' {
            out.push(' ');
            i += 1;
            while i < b.len() && b[i] != '"' {
                if b[i] == '\\' && i + 1 < b.len() {
                    out.push(blank(b[i]));
                    i += 1;
                }
                out.push(blank(b[i]));
                i += 1;
            }
            out.push(' ');
            i += 1;
        } else if c == '\'' {
            // A char literal closes within a few chars; a lifetime does not.
            let close = if next == Some('\\') {
                (i + 2..(i + 12).min(b.len())).find(|&k| b[k] == '\'')
            } else if b.get(i + 2) == Some(&'\'') {
                Some(i + 2)
            } else {
                None
            };
            if let Some(k) = close {
                for _ in i..=k {
                    out.push(' ');
                }
                i = k + 1;
            } else {
                out.push(c);
                i += 1;
            }
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Blank every item introduced by `#[cfg(test...)]` or `#[test]`. Returns the
/// stripped text and the names of out-of-line `mod x;` declarations that were
/// test-only, so their files can be skipped. Input must already have comments
/// and strings blanked, so braces balance.
fn strip_test_items(src: &str) -> (String, Vec<String>) {
    let mut chars: Vec<char> = src.chars().collect();
    let mut test_mods = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '#' && chars.get(i + 1) == Some(&'[') {
            let rest: String = chars[i..chars.len().min(i + 24)].iter().collect();
            let compact: String = rest.chars().filter(|c| !c.is_whitespace()).collect();
            if compact.starts_with("#[cfg(test") || compact.starts_with("#[test]") {
                // Skip to the end of this attribute, then through the item.
                let mut j = i;
                let mut depth = 0i32;
                while j < chars.len() {
                    match chars[j] {
                        '[' => depth += 1,
                        ']' => {
                            depth -= 1;
                            if depth == 0 {
                                j += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                let item_start = j;
                let mut end = chars.len();
                let mut k = item_start;
                while k < chars.len() {
                    if chars[k] == ';' {
                        end = k + 1;
                        let item: String = chars[item_start..k].iter().collect();
                        let words: Vec<&str> = item.split_whitespace().collect();
                        if let Some(n) = words
                            .iter()
                            .position(|w| *w == "mod")
                            .and_then(|p| words.get(p + 1))
                        {
                            test_mods.push((*n).to_string());
                        }
                        break;
                    }
                    if chars[k] == '{' {
                        let mut d = 0;
                        while k < chars.len() {
                            if chars[k] == '{' {
                                d += 1;
                            } else if chars[k] == '}' {
                                d -= 1;
                                if d == 0 {
                                    break;
                                }
                            }
                            k += 1;
                        }
                        end = (k + 1).min(chars.len());
                        break;
                    }
                    k += 1;
                }
                for c in &mut chars[i..end] {
                    if *c != '\n' {
                        *c = ' ';
                    }
                }
                i = end;
                continue;
            }
        }
        i += 1;
    }
    (chars.into_iter().collect(), test_mods)
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Production sources: `(path relative to crates root, stripped text)`.
fn production_sources(root: &Path, crates: &BTreeMap<String, CrateInfo>) -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut stripped: Vec<(PathBuf, String)> = Vec::new();
    let mut test_only: BTreeSet<PathBuf> = BTreeSet::new();
    for (name, info) in crates {
        if name == "qip-acceptance" {
            continue;
        }
        let mut files = Vec::new();
        walk(&info.dir.join("src"), &mut files);
        for f in files {
            let Ok(text) = fs::read_to_string(&f) else {
                continue;
            };
            let (clean, mods) = strip_test_items(&blank_comments_and_strings(&text));
            let dir = f.parent().map(Path::to_path_buf).unwrap_or_default();
            for m in mods {
                test_only.insert(dir.join(format!("{m}.rs")));
                test_only.insert(dir.join(&m).join("mod.rs"));
            }
            stripped.push((f, clean));
        }
    }
    stripped
        .into_iter()
        .filter(|(p, _)| !test_only.contains(p))
        .map(|(p, t)| {
            let rel = p
                .strip_prefix(root)
                .map(|r| r.to_string_lossy().into_owned())
                .unwrap_or_default();
            (rel, t)
        })
        .collect()
}

/// First production call site of `probe` outside its defining file.
fn find_call(probe: &Probe, sources: &[(String, String)]) -> Option<(String, usize)> {
    for (rel, text) in sources {
        if rel == probe.defined_in {
            continue;
        }
        for (n, line) in text.lines().enumerate() {
            let mut from = 0;
            while let Some(off) = line[from..].find(probe.needle) {
                let at = from + off;
                let before = line[..at].chars().next_back();
                let is_def = line[..at].trim_end().ends_with("fn");
                let boundary = probe.needle.starts_with('.') || !before.is_some_and(is_ident);
                if boundary && !is_def {
                    return Some((rel.clone(), n + 1));
                }
                from = at + probe.needle.len();
            }
        }
    }
    None
}

fn evaluate(
    probes: &[Probe],
    expected_unwired: &[&str],
    sources: &[(String, String)],
) -> Result<String, String> {
    let mut table = String::from("symbol | defining file | status | caller\n");
    let mut errors = Vec::new();
    for p in probes {
        let call = find_call(p, sources);
        let listed = expected_unwired.contains(&p.symbol);
        let (status, caller) = match &call {
            Some((f, l)) => ("wired", format!("{f}:{l}")),
            None => ("UNWIRED", "-".to_string()),
        };
        table.push_str(&format!(
            "{} | {} | {} | {}\n",
            p.symbol, p.defined_in, status, caller
        ));
        match (&call, listed) {
            (Some(_), true) => errors.push(format!(
                "`{}` is now wired (caller {}); remove it from EXPECTED_UNWIRED so the \
                 backlog ratchets down",
                p.symbol, caller
            )),
            (None, false) => errors.push(format!(
                "`{}` has no production call site outside {} and is not on \
                 EXPECTED_UNWIRED; wire it, or add it to the list with the plan item \
                 that owns it",
                p.symbol, p.defined_in
            )),
            _ => {}
        }
    }
    for name in expected_unwired {
        if !probes.iter().any(|p| p.symbol == *name) {
            errors.push(format!(
                "EXPECTED_UNWIRED names `{name}` which is not a probe; remove it or add the probe"
            ));
        }
    }
    if errors.is_empty() {
        Ok(table)
    } else {
        Err(format!("{table}\n{}", errors.join("\n")))
    }
}

/// Every process that books desk fills ships them, each on its own chain. The
/// probe above is satisfied by any one caller, and for a while there was
/// exactly one: the fast brain shipped, while qip-api and the deep brain
/// booked fills into a queue nothing drained. Checked per binary, in
/// production code with test items stripped: each composition root builds
/// the shared shipper for its own chain constant, its platform is configured
/// on that same chain, and something in the binary's crate calls `.ship(`.
///
/// Mutation: delete the `shipper.ship(` call from qip-api's cycle handler —
/// the qip-api row fails.
#[test]
fn every_process_that_books_desk_fills_ships_them_on_its_own_chain() {
    let root = crates_root();
    let crates = load_crates(&root);
    let sources = production_sources(&root, &crates);
    // (crate dir, the chain constant as the binary names it)
    let roots = [
        ("apps/qip-fastbrain/", "qip_fastbrain::ship::PRODUCER_ID"),
        ("apps/qip-api/", "qip_api::DESK_CHAIN"),
        ("apps/qip-deepbrain/", "qip_deepbrain::node::DESK_CHAIN"),
    ];
    for (dir, chain) in roots {
        let files: Vec<&(String, String)> = sources
            .iter()
            .filter(|(rel, _)| rel.starts_with(dir))
            .collect();
        assert!(
            !files.is_empty(),
            "premise: read {dir}'s production sources"
        );
        let all: String = files
            .iter()
            .map(|(_, t)| t.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let compact: String = all.split_whitespace().collect();
        assert!(
            compact.contains("ship::build(") || compact.contains("qip_desk_ship::build("),
            "{dir} never builds the desk shipper"
        );
        assert!(
            compact.contains(&chain.split_whitespace().collect::<String>()),
            "{dir} never names its desk chain {chain}"
        );
        assert!(
            all.contains("shipper.ship("),
            "{dir} builds a desk shipper and never ships with it"
        );
    }
    // The fast brain ships on the default chain; the other two must configure
    // theirs, or their platforms book on `desk` and fork it.
    for dir in ["apps/qip-api/", "apps/qip-deepbrain/"] {
        let named = sources
            .iter()
            .filter(|(rel, _)| rel.starts_with(dir))
            .any(|(_, t)| t.contains(".with_desk_chain("));
        assert!(
            named,
            "{dir}'s platform is not configured on its own desk chain"
        );
    }
}

#[test]
fn the_unwired_backlog_is_exactly_the_listed_symbols_and_only_shrinks() {
    let root = crates_root();
    let crates = load_crates(&root);
    let sources = production_sources(&root, &crates);
    assert!(
        sources.len() > 200,
        "premise: the scan read the workspace's production sources, read {}",
        sources.len()
    );
    for p in PROBES {
        assert!(
            root.join(p.defined_in).is_file(),
            "probe `{}` names a defining file that does not exist: {}",
            p.symbol,
            p.defined_in
        );
    }
    match evaluate(PROBES, EXPECTED_UNWIRED, &sources) {
        Ok(table) => println!("{table}"),
        Err(report) => panic!("{report}"),
    }
}

#[test]
fn the_scanner_ignores_comments_strings_and_test_items() {
    // Premise for the ratchet: a call that exists only in a comment, a string
    // or a #[cfg(test)] module must not count as wiring, or a probe goes
    // "wired" on the strength of its own documentation.
    let src = "// foo_probe(\nfn a() { let s = \"foo_probe(\"; let c = '\"'; }\n\
               #[cfg(test)]\nmod tests { fn t() { foo_probe(); } }\n\
               fn real() { bar_probe(); }\n";
    let (clean, _) = strip_test_items(&blank_comments_and_strings(src));
    assert!(!clean.contains("foo_probe"), "leaked: {clean}");
    assert!(clean.contains("bar_probe("), "over-stripped: {clean}");
    assert_eq!(clean.lines().count(), src.lines().count());
}

#[test]
fn the_ratchet_fires_both_ways() {
    let probe = [Probe {
        symbol: "p",
        defined_in: "a.rs",
        needle: "p_call(",
    }];
    let called = vec![
        ("a.rs".to_string(), "fn p_call() { p_call(); }".to_string()),
        ("b.rs".to_string(), "fn f() { p_call(); }".to_string()),
    ];
    let uncalled = vec![("a.rs".to_string(), "fn p_call() {}".to_string())];
    assert!(evaluate(&probe, &[], &called).is_ok());
    assert!(evaluate(&probe, &["p"], &uncalled).is_ok());
    let stale = evaluate(&probe, &["p"], &called).expect_err("wired but listed must fail");
    assert!(stale.contains("remove it from EXPECTED_UNWIRED"), "{stale}");
    let unlisted = evaluate(&probe, &[], &uncalled).expect_err("unwired and unlisted must fail");
    assert!(unlisted.contains("not on EXPECTED_UNWIRED"), "{unlisted}");
}

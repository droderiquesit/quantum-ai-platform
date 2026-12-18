//! Decision 33.126 on the consumer side, and where 33.343 put the spine.
//!
//! 33.126 rules the qip-mesh spine the only control carrier: grants, policy,
//! halts and hedges reach a cell down the spine and nowhere else, and no
//! second carrier on the fabric's P0 `control.local` stream is admitted.
//! Every guard in the tree held the producer side of that ruling and none
//! held the consumer side. `qip-edge-node` still ships `ControlConsumer`, a
//! complete `control.local` reader with its own start barrier, built and
//! tested and constructed by nothing that runs. One line in a composition
//! root would make it a second carrier, and nothing would fail. The
//! catalogue side had the same gap: a down-spine topic added to any other
//! stream is a second road for control frames, and no test said which
//! stream may carry them.
//!
//! 33.343 then moved the spine onto `qip-api`'s one Cloud Run port, beside
//! the console's routes. The console gateway forwards only paths it builds
//! under one versioned prefix, and the spine's paths must lie outside it, or
//! a browser session could name a cell's lane through the gateway.
//!
//! Three properties, one test each. Each reads the shipped tree or the
//! committed catalogue rather than a copy of either, and each asserts the
//! premise that it is reading what it thinks it is reading.

// In a test the assertion is the deliverable; the workspace denies
// `panic_in_result_fn` for production code, where it would be a bug.
#![allow(clippy::panic_in_result_fn)]

use qip_acceptance::{files_with_extension, production_text, read, repository_root};
use qip_events::EventBody;
use qip_mesh::spine::{CapitalGrantFrame, HaltFrame, HedgeFrame, PolicyFrame};
use qip_transport::mesh::{CELLS_PREFIX, HEALTH_PATH, Leaf, POLL_PATH, PUBLISH_PATH, lane_path};
use std::collections::{BTreeMap, BTreeSet};

/// Where `ControlConsumer` is defined. The one file allowed to name it.
const CONTROL_CONSUMER_HOME: &str = "backend/crates/apps/qip-edge-node/src/event_fabric/control.rs";

/// The type whose construction outside its own module would be a second
/// control carrier.
const CONTROL_CONSUMER: &str = "ControlConsumer";

/// The two committed catalogues. A stream declared in one and not the other
/// is a drift the catalogue suites catch; this suite reads both so that a
/// second carrier added to either is found.
const CATALOGUES: [&str; 2] = [
    "infrastructure/event-fabric/streams.local.json",
    "infrastructure/event-fabric/streams.managed.json",
];

/// The one stream 33.126 names, and the only one whose topics a spine down
/// frame may share.
const CONTROL_STREAM: &str = "control.local";

/// The console gateway, whose path joiner is the only way a browser request
/// reaches `qip-api`.
const CONSOLE_GATEWAY: &str = "frontend/portal/src/lib/server/upstream.ts";

/// Whether `text` names `identifier` as a whole token: not as the tail of a
/// longer name (`MyControlConsumer`) nor the head of one
/// (`ControlConsumerConfig`), either of which is a different type.
fn names_identifier(text: &str, identifier: &str) -> bool {
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(identifier).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + identifier.len()..].chars().next();
        !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
    })
}

/// Every shipped Rust source file, as its repository-relative path and its
/// production text: `src/` of every crate, comments and `#[cfg(test)]` items
/// removed. Integration tests, benches and examples are not shipped.
fn shipped_sources() -> BTreeMap<String, String> {
    let root = repository_root();
    files_with_extension("backend/crates", "rs")
        .into_iter()
        .filter_map(|path| {
            let relative = path.strip_prefix(&root).ok()?.display().to_string();
            let parts: Vec<&str> = relative.split('/').collect();
            // backend/crates/<group>/<crate>/src/...
            (parts.len() > 5 && parts.get(4) == Some(&"src")).then_some(relative)
        })
        .map(|relative| {
            let text = production_text(&read(&relative));
            (relative, text)
        })
        .collect()
}

/// The body of the first `impl <type> {` block in `text`, by brace depth.
fn impl_block<'a>(text: &'a str, type_name: &str) -> Option<&'a str> {
    let header = format!("impl {type_name} {{");
    let start = text.find(&header)? + header.len();
    let mut depth = 1usize;
    for (offset, character) in text[start..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[start..start + offset]);
                }
            }
            _ => {}
        }
    }
    None
}

/// The names of the functions in `text` whose return type names any of
/// `types`, each read from its whole signature (`fn` to the opening brace),
/// so a signature split across lines is read the same as one that is not.
fn functions_returning<'a>(text: &'a str, types: &[&str]) -> Vec<&'a str> {
    text.match_indices("fn ")
        .filter(|(at, _)| {
            !text[..*at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
        .filter_map(|(at, _)| {
            let signature = text[at..].split('{').next()?;
            let name = signature["fn ".len()..]
                .split(|c: char| !(c.is_alphanumeric() || c == '_'))
                .next()?;
            let (_, returns) = signature.split_once("->")?;
            types
                .iter()
                .any(|type_name| names_identifier(returns, type_name))
                .then_some(name)
        })
        .collect()
}

#[test]
fn no_shipped_composition_root_constructs_the_control_local_consumer() {
    // Decision 33.126, consumer side. The defect this prevents: a composition
    // root that builds `ControlConsumer` and spawns it beside the mesh
    // downlinks. Both paths verify through the same downlink code, so every
    // test of the cell still passes, and the cell now takes control from two
    // carriers whose orderings nobody reconciled. 33.343 keeps the consumer
    // with no production caller and names this suite as what pins it there.
    //
    // Construction is a call to `ControlConsumer::new`, because that is the
    // type's only constructor and nothing else in its module calls it. So
    // the property is that no shipped file other than the type's own names
    // the type at all, and the premise is that the constructor really is the
    // only door.
    let home = production_text(&read(CONTROL_CONSUMER_HOME));
    assert!(
        home.contains(&format!("pub struct {CONTROL_CONSUMER} {{")),
        "premise: {CONTROL_CONSUMER_HOME} no longer defines `{CONTROL_CONSUMER}`, so a scan \
         for the name proves nothing about the control.local consumer; point this suite at \
         wherever it moved"
    );
    let methods = impl_block(&home, CONTROL_CONSUMER).unwrap_or_else(|| {
        panic!("premise: {CONTROL_CONSUMER_HOME} has no `impl {CONTROL_CONSUMER} {{` block")
    });
    assert_eq!(
        functions_returning(methods, &["Self", CONTROL_CONSUMER]),
        ["new"],
        "premise: the methods of `{CONTROL_CONSUMER}` that return one are not `new` alone, so a \
         composition root could build one through another door; extend this guard to it"
    );
    assert_eq!(
        functions_returning(&home, &[CONTROL_CONSUMER]),
        Vec::<&str>::new(),
        "premise: a function in {CONTROL_CONSUMER_HOME} outside the type's own methods returns \
         a `{CONTROL_CONSUMER}`, so a composition root could build one by calling it"
    );
    for door in [
        format!("{CONTROL_CONSUMER}::new("),
        "Self::new(".to_string(),
    ] {
        assert!(
            !home.contains(&door),
            "{CONTROL_CONSUMER_HOME} calls `{door}` in production code, so a helper in the \
             consumer's own module builds one and any root that calls the helper carries \
             control.local without naming the type"
        );
    }

    let shipped = shipped_sources();
    // Premise: the walk reads every composition root. A walk that missed
    // `apps/` would pass with a root constructing the consumer.
    let roots: Vec<&String> = shipped
        .keys()
        .filter(|path| path.starts_with("backend/crates/apps/") && path.ends_with("/src/main.rs"))
        .collect();
    assert!(
        roots.len() >= 7
            && roots
                .iter()
                .any(|path| path.as_str() == "backend/crates/apps/qip-edge-node/src/main.rs"),
        "premise: the walk found the composition roots {roots:?}; it should read every app's \
         main.rs, the edge node's among them"
    );
    assert!(
        shipped
            .get("backend/crates/apps/qip-edge-node/src/main.rs")
            .is_some_and(|text| text.contains("fn main(")),
        "premise: the edge node's main.rs reads as empty production text, so the comment and \
         test stripping removed everything and the scan below would pass on nothing"
    );
    assert!(
        shipped.contains_key(CONTROL_CONSUMER_HOME),
        "premise: the walk does not read the consumer's own module"
    );

    let offenders: Vec<&String> = shipped
        .iter()
        .filter(|(path, _)| path.as_str() != CONTROL_CONSUMER_HOME)
        .filter(|(_, text)| names_identifier(text, CONTROL_CONSUMER))
        .map(|(path, _)| path)
        .collect();
    assert!(
        offenders.is_empty(),
        "shipped code outside {CONTROL_CONSUMER_HOME} names `{CONTROL_CONSUMER}`: {offenders:?}. \
         Decision 33.126 admits no second control carrier on control.local, and 33.343 keeps \
         this consumer with no production caller; a cell takes its grants, policy and halts \
         from the mesh spine alone"
    );
}

/// The topics each committed catalogue's streams declare, by stream, read as
/// raw JSON so that a catalogue the parser would refuse is still read.
fn stream_topics(path: &str) -> BTreeMap<String, BTreeSet<String>> {
    let document: serde_json::Value = serde_json::from_str(&read(path))
        .unwrap_or_else(|error| panic!("{path} is not JSON: {error}"));
    let streams = document
        .get("streams")
        .and_then(serde_json::Value::as_array)
        .unwrap_or_else(|| panic!("{path} declares no `streams` array"));
    let mut found: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for stream in streams {
        let name = stream
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_else(|| panic!("{path}: a stream has no name: {stream}"));
        let topics = stream
            .get("topics")
            .and_then(serde_json::Value::as_array)
            .unwrap_or_else(|| panic!("{path}: stream {name} has no `topics` array"));
        let entry = found.entry(name.to_string()).or_default();
        for topic in topics {
            let topic = topic
                .as_str()
                .unwrap_or_else(|| panic!("{path}: stream {name} lists a non-string topic"));
            entry.insert(topic.to_string());
        }
    }
    found
}

/// The topics of every spine frame a catalogue declares travelling down.
fn catalogued_down_topics(path: &str) -> BTreeSet<String> {
    let document: serde_json::Value = serde_json::from_str(&read(path))
        .unwrap_or_else(|error| panic!("{path} is not JSON: {error}"));
    document
        .get("spine_frames")
        .and_then(serde_json::Value::as_array)
        .unwrap_or_else(|| panic!("{path} declares no `spine_frames` array"))
        .iter()
        .filter(|frame| frame.get("direction").and_then(serde_json::Value::as_str) == Some("down"))
        .filter_map(|frame| frame.get("topic").and_then(serde_json::Value::as_str))
        .map(str::to_string)
        .collect()
}

#[test]
fn only_control_local_declares_a_spine_down_topic() {
    // Decision 33.126, catalogue side. A grant, a policy payload, a halt or a
    // hedge is a spine frame, and each travels on its own topic. A stream
    // other than control.local declaring one of those topics is a road on
    // which a producer granted that stream could put a control frame, and a
    // consumer of that stream would read it. That is the second carrier the
    // ruling forbids, arriving as a JSON edit rather than as code.
    //
    // The down topics are taken from the frame types' own `EventBody::TOPIC`,
    // and the catalogue's down frames are added to them. Neither source alone
    // is enough: a catalogue entry whose direction was flipped to `up` would
    // drop its topic from a catalogue-only set, and a frame the catalogue
    // lists but the code does not yet define would be missed by a code-only
    // set.
    let mut down: BTreeSet<String> = [
        CapitalGrantFrame::TOPIC,
        PolicyFrame::TOPIC,
        HaltFrame::TOPIC,
        HedgeFrame::TOPIC,
    ]
    .iter()
    .map(|topic| topic.name().to_string())
    .collect();
    // Premise: the four frame types name four distinct topics.
    assert_eq!(
        down.len(),
        4,
        "premise: the four down spine frames share a topic ({down:?}), so this set no longer \
         says which topics carry control"
    );

    for path in CATALOGUES {
        down.extend(catalogued_down_topics(path));
        let streams = stream_topics(path);
        // Premise: the control stream exists and carries the down frames the
        // ruling puts on it, so the property below is about real topics.
        let control = streams
            .get(CONTROL_STREAM)
            .unwrap_or_else(|| panic!("premise: {path} declares no {CONTROL_STREAM} stream"));
        for frame in [
            CapitalGrantFrame::TOPIC,
            PolicyFrame::TOPIC,
            HaltFrame::TOPIC,
        ] {
            assert!(
                control.contains(frame.name()),
                "premise: {path}: {CONTROL_STREAM} does not declare {}, so the spine's own \
                 topics are not where this suite expects them",
                frame.name()
            );
        }
        assert!(
            streams.len() > 1,
            "premise: {path} declares only {CONTROL_STREAM}, so there is no other stream for \
             this check to judge"
        );

        let elsewhere: Vec<String> = streams
            .iter()
            .filter(|(name, _)| name.as_str() != CONTROL_STREAM)
            .flat_map(|(name, topics)| {
                topics
                    .iter()
                    .filter(|topic| down.contains(topic.as_str()))
                    .map(move |topic| format!("{name} declares {topic}"))
            })
            .collect();
        assert!(
            elsewhere.is_empty(),
            "{path}: a stream other than {CONTROL_STREAM} declares a spine down topic: \
             {elsewhere:?}. Decision 33.126 admits no second control carrier; a grant, policy, \
             halt or hedge topic on another stream is a road for one"
        );
    }
}

/// The versioned prefix the console gateway forwards under, read from the
/// gateway's own source rather than restated here.
fn gateway_prefix() -> String {
    let source = read(CONSOLE_GATEWAY);
    let declaration = "export const API_VERSION_PREFIX = \"";
    let start = source.find(declaration).unwrap_or_else(|| {
        panic!(
            "premise: {CONSOLE_GATEWAY} no longer declares API_VERSION_PREFIX, so the prefix \
                 the gateway confines itself to is unknown"
        )
    }) + declaration.len();
    let prefix = source[start..]
        .split('"')
        .next()
        .unwrap_or_default()
        .to_string();
    assert!(
        prefix.starts_with('/') && prefix.len() > 1,
        "premise: {CONSOLE_GATEWAY}'s API_VERSION_PREFIX reads as {prefix:?}, not a path"
    );
    prefix
}

#[test]
fn the_mesh_wire_is_served_outside_the_prefix_the_console_gateway_can_name() {
    // Decision 33.343 serves the spine on qip-api's port, the port the
    // console gateway forwards to. A lane path the gateway could build would
    // let a signed-in browser poll a cell's inbox, acknowledging grants the
    // cell never applied, with the gateway's own credential attached. The
    // gateway builds every path as `<prefix>/<segments>` and refuses `..`, so
    // a mesh path outside the prefix is one no browser request can reach.
    let prefix = gateway_prefix();
    let gateway = read(CONSOLE_GATEWAY);
    // Premise: the confinement this test leans on is still the gateway's.
    // A joiner that stopped prefixing, or stopped refusing a parent segment,
    // would make "outside the prefix" mean nothing.
    assert!(
        gateway.contains("return `${API_VERSION_PREFIX}/${segments.join(\"/\")}`;"),
        "premise: {CONSOLE_GATEWAY}'s resolveUpstreamPath no longer joins every path under \
         API_VERSION_PREFIX, so the prefix is not the boundary this test assumes"
    );
    assert!(
        gateway.contains("segment === \"..\""),
        "premise: {CONSOLE_GATEWAY} no longer refuses a `..` segment, so a path under the \
         prefix could climb out of it and reach the mesh routes anyway"
    );

    let mut wire: Vec<String> = vec![
        CELLS_PREFIX.to_string(),
        PUBLISH_PATH.to_string(),
        POLL_PATH.to_string(),
        HEALTH_PATH.to_string(),
    ];
    for leaf in Leaf::ALL {
        let path = lane_path("newyork-1", leaf).unwrap_or_else(|error| {
            panic!("premise: a lane path for newyork-1 is refused: {error}")
        });
        assert!(
            path.starts_with(CELLS_PREFIX),
            "premise: the lane path {path} does not start with CELLS_PREFIX {CELLS_PREFIX}"
        );
        wire.push(path);
    }
    for path in &wire {
        assert!(
            !path.starts_with(&prefix),
            "the mesh path {path} lies under {prefix}, the prefix {CONSOLE_GATEWAY} forwards \
             every browser request under; decision 33.343 puts the spine outside it so no \
             console session can name a cell's lane"
        );
    }
}

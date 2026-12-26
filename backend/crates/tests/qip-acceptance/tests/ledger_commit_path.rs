//! What feeds the ledger's objectives is read off the code that feeds it, not
//! off a count of mentions (R12-OBS-9162, lane B133 round 4, reader round r97).
//!
//! Three properties, each a way an objective reads as measured while nothing
//! measures it: the consumer's idle poll takes its mismatch-age reading, the
//! store records a successful commit at each of its commit sites and nowhere
//! else, and the consumer reads the stream the catalogue names.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::PathBuf;

fn read(relative: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    std::fs::read_to_string(root.join(relative)).unwrap_or_else(|e| panic!("{relative}: {e}"))
}

const CONSUMER: &str = "backend/crates/apps/qip-ledgerd/src/consumer.rs";
const STORE: &str = "backend/crates/apps/qip-ledgerd/src/store.rs";

/// Production code with comments and the test module removed, whitespace collapsed to single spaces so a reformatted or
/// one-line form reads the same. A doc comment that quotes a call, and a test
/// that makes one, do not count as the production call. A `//` inside a string
/// literal is kept, so a URL literal before a call on the same line does not
/// hide the call.
pub fn production(source: &str) -> String {
    let mut without_comments = String::with_capacity(source.len());
    for line in source.lines() {
        let chars: Vec<char> = line.chars().collect();
        let mut at = 0usize;
        let mut in_string = false;
        while at < chars.len() {
            let c = chars[at];
            if in_string {
                without_comments.push(c);
                if c == '\\' && at + 1 < chars.len() {
                    without_comments.push(chars[at + 1]);
                    at += 2;
                    continue;
                }
                if c == '"' {
                    in_string = false;
                }
                at += 1;
                continue;
            }
            if c == '"' {
                in_string = true;
                without_comments.push(c);
                at += 1;
                continue;
            }
            // A char literal such as '"', '\'' or 'x' is not a lifetime `'a`.
            if c == '\'' {
                if at + 3 < chars.len() && chars[at + 1] == '\\' && chars[at + 3] == '\'' {
                    for held in &chars[at..at + 4] {
                        without_comments.push(*held);
                    }
                    at += 4;
                    continue;
                }
                if at + 2 < chars.len() && chars[at + 1] != '\'' && chars[at + 2] == '\'' {
                    for held in &chars[at..at + 3] {
                        without_comments.push(*held);
                    }
                    at += 3;
                    continue;
                }
            }
            if c == '/' && at + 1 < chars.len() && chars[at + 1] == '/' {
                break;
            }
            without_comments.push(c);
            at += 1;
        }
        without_comments.push(' ');
    }
    let normalised = without_comments
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    // Cut at the test module, not at the first `#[cfg(test)]`: a single
    // test-only item earlier in a file must not hide the production code after it.
    normalised
        .split("#[cfg(test)] mod tests")
        .next()
        .unwrap_or(&normalised)
        .to_string()
}

/// The body of `fn <name>` in normalised production text: from its signature to
/// the next `fn ` at the same nesting, found by brace counting.
pub fn function_body(production: &str, signature: &str) -> String {
    let start = production
        .find(signature)
        .unwrap_or_else(|| panic!("premise: `{signature}` is in the source"));
    let rest = &production[start..];
    let open = rest.find('{').expect("a body");
    let mut depth = 0usize;
    for (offset, c) in rest[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return rest[..open + offset + 1].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("`{signature}` never closes");
}

/// The empty-poll arm of `Worker::step`: `Ok(None) => { ... }` of the fetch.
fn idle_arm(step: &str) -> String {
    let start = step
        .find("Ok(None) => {")
        .expect("premise: step has an empty-poll arm");
    let rest = &step[start..];
    let open = rest.find('{').unwrap();
    let mut depth = 0usize;
    for (offset, c) in rest[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return rest[..open + offset + 1].to_string();
                }
            }
            _ => {}
        }
    }
    panic!("the empty-poll arm never closes");
}

/// The idle poll reads the mismatch age on every iteration, unconditionally:
/// the age of a park grows while nothing is delivered, so a ledger that read it
/// only when records arrived would show a stale age as the one thing it knows.
/// And the store's reading is the one that reaches the telemetry.
///
/// Mutations: guard `self.store.record_mismatch_age()` in the empty-poll arm
/// with `if self.last_batch.is_some()`; delete the call; delete the
/// `telemetry.mismatch_age_seconds(` call in the store's reading.
#[test]
fn the_empty_poll_takes_its_mismatch_age_reading_unconditionally_and_the_store_records_it() {
    let consumer = production(&read(CONSUMER));
    let step = function_body(&consumer, "pub fn step(&mut self) -> Step");
    let idle = idle_arm(&step);
    let call = "self.store.record_mismatch_age();";
    assert!(
        idle.contains(call),
        "the empty-poll arm does not take the mismatch-age reading: {idle}"
    );
    // Unconditional: no `if` between the arm's opening and the call.
    let before_call = &idle[..idle.find(call).unwrap()];
    assert!(
        !before_call.contains("if ") && !before_call.contains("match "),
        "the reading is guarded in the empty-poll arm: {before_call}"
    );

    let store = production(&read(STORE));
    let recorder = function_body(&store, "pub fn record_mismatch_age(&self)");
    assert!(
        recorder.contains("self.telemetry.mismatch_age_seconds("),
        "the store's reading does not reach the telemetry: {recorder}"
    );
    let before_telemetry = &recorder[..recorder
        .find("self.telemetry.mismatch_age_seconds(")
        .unwrap()];
    assert!(
        !before_telemetry.contains("return"),
        "the store's reading can return before it reaches the telemetry: {before_telemetry}"
    );
}

/// The store records a successful commit at exactly the three sites that book a
/// delivery, in whatever shape the call is written, and no helper, alias or
/// second spelling exists outside them: a fourth site would count a commit the
/// store did not make, and a lost one would book deliveries without the series.
///
/// Mutations: `let t = &self.telemetry; t.commit("success");` in place of one
/// site (the exact-three count falls to two and the alias scan fails); the same
/// call written on one line with its neighbour; a fourth `commit("success")`.
#[test]
fn the_store_records_a_successful_commit_at_exactly_its_three_commit_sites() {
    let store = production(&read(STORE));
    let direct = store.matches("self.telemetry.commit(\"success\")").count();
    assert_eq!(
        direct, 3,
        "the three ways the store books a delivery each record a success; found {direct}"
    );
    // Every spelling of the call, however reached: the method name with the
    // literal, anywhere. A `let t = &self.telemetry; t.commit("success")` has
    // the literal and not the receiver text above.
    let any_spelling = store.matches(".commit(\"success\")").count();
    assert_eq!(
        any_spelling, direct,
        "a commit(\"success\") exists that is not `self.telemetry.commit(\"success\")`: \
         an alias or a helper, which the sites above do not account for"
    );
    assert!(
        !store.contains("\"success\"") || store.matches("\"success\"").count() == direct,
        "the literal \"success\" is used outside the commit sites"
    );
    // The telemetry's own method records the counter the objective reads.
    let telemetry = production(&read("backend/crates/apps/qip-ledgerd/src/telemetry.rs"));
    let commit = function_body(&telemetry, "pub fn commit(&self, outcome: &str)");
    assert!(commit.contains("names::LEDGER_COMMITS"), "{commit}");
}

/// The consumer reads the stream the catalogue names for outcomes: the library
/// takes it from the configuration, the configuration requires it, the machine's
/// script writes it from the module's variable, and the root derives that
/// variable from the catalogue's one `p1_outcomes` stream. A name typed in the
/// consumer would agree with the catalogue until somebody renamed one.
///
/// Mutations: put a string literal for the stream in `lib.rs`; stop requiring
/// `FABRIC_STREAM` in the configuration; write another variable name in the
/// script; derive the root's name from another `qos_class`.
#[test]
fn the_consumer_reads_the_stream_the_catalogue_names_for_outcomes() {
    let lib = production(&read("backend/crates/apps/qip-ledgerd/src/lib.rs"));
    assert!(
        lib.contains("stream: config.fabric_stream.clone()"),
        "the consumer is not built from the configured stream"
    );
    assert!(
        !lib.contains("reflex-outcomes"),
        "a stream name is typed in the ledger's library"
    );
    let config = production(&read("backend/crates/apps/qip-ledgerd/src/config.rs"));
    assert!(
        config.contains(
            "let fabric_stream = required(variables, FABRIC_STREAM, \"the P1 outcomes stream's name\")?;"
        ),
        "the configuration does not require the stream"
    );
    assert!(config.contains("pub const FABRIC_STREAM: &str = \"QIP_LEDGER_FABRIC_STREAM\";"));
    let script = read("infrastructure/terraform/modules/ledgerd/startup.sh.tftpl");
    assert!(
        script
            .lines()
            .any(|line| line.trim() == "QIP_LEDGER_FABRIC_STREAM=${fabric_stream}"),
        "the machine's script does not write the stream from the module's variable"
    );
    let fabric = read("infrastructure/terraform/fabric.tf");
    let derive = fabric
        .split("ledger_fabric_stream = one([")
        .nth(1)
        .and_then(|rest| rest.split("])").next())
        .expect("premise: the root derives the stream with one([...])");
    assert!(
        derive.contains("streams.local.json")
            && derive.contains("stream.qos_class == \"p1_outcomes\""),
        "the root does not take the ledger's stream from the catalogue's p1_outcomes stream: {derive}"
    );
    let catalogue: serde_json::Value =
        serde_json::from_str(&read("infrastructure/event-fabric/streams.local.json")).unwrap();
    let p1: Vec<&str> = catalogue["streams"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|stream| stream["qos_class"] == "p1_outcomes")
        .filter_map(|stream| stream["name"].as_str())
        .collect();
    assert_eq!(
        p1.len(),
        1,
        "premise: exactly one p1_outcomes stream: {p1:?}"
    );
    let drain = read("backend/crates/apps/qip-edge-node/src/event_fabric/drain.rs");
    let bindings = read("backend/crates/libs/qip-events/src/event_fabric/bindings.rs");
    assert!(drain.contains("pub const OUTCOMES_STREAM: &str = bindings::REFLEX_OUTCOMES_STREAM;"));
    assert!(
        bindings.contains(&format!(
            "pub const REFLEX_OUTCOMES_STREAM: &str = \"{}\";",
            p1[0]
        )),
        "the stream the node produces to is not the catalogue's {}",
        p1[0]
    );
}

/// The empty poll records the lag reading as well as the mismatch age, so that
/// an idle ledger has lag checks in Monitoring and `ledger-slo.sh` can tell it
/// from a ledger nothing scrapes. Holds on the tree the idle-lag patch leaves;
/// the tree before it records the lag only when a batch arrives.
///
/// Mutations: guard the call with `if self.last_batch.is_some()`; delete it;
/// move it out of the empty-poll arm into the batch path.
#[test]
fn the_empty_poll_records_the_lag_reading_unconditionally() {
    let consumer = production(&read(CONSUMER));
    let step = function_body(&consumer, "pub fn step(&mut self) -> Step");
    let idle = idle_arm(&step);
    let call = "self.telemetry.lag(&self.label, 0);";
    assert!(
        idle.contains(call),
        "the empty-poll arm records no lag reading: {idle}"
    );
    let before_call = &idle[..idle.find(call).unwrap()];
    assert!(
        !before_call.contains("if ") && !before_call.contains("match "),
        "the lag reading is guarded in the empty-poll arm: {before_call}"
    );
}

/// A URL literal before a commit call on the same line stays in the production
/// text, and a real comment after it is still dropped. A quote character
/// literal (`'"'`) does not open a string.
///
/// Mutation: revert `production` to cut each line at the first `//`; the commit
/// call after `https://` is lost and the count assertion fails.
#[test]
fn production_keeps_a_url_literal_before_a_commit_call_on_the_same_line() {
    let kept = production(
        "fn book() { let url = \"https://example.test/ledger\"; self.telemetry.commit(\"success\"); }\n",
    );
    assert!(
        kept.contains("https://example.test/ledger"),
        "the URL literal was cut as a comment: {kept}"
    );
    assert!(
        kept.contains("self.telemetry.commit(\"success\")"),
        "the commit call after a URL literal on the same line was lost: {kept}"
    );
    assert_eq!(
        kept.matches("commit(\"success\")").count(),
        1,
        "one commit call kept and none invented: {kept}"
    );
    let dropped = production(
        "fn book() { let quote = '\"'; let url = \"https://a//b\"; // self.telemetry.commit(\"success\");\n}\n",
    );
    assert!(dropped.contains("https://a//b"), "{dropped}");
    assert!(!dropped.contains("commit(\"success\")"), "{dropped}");
}

/// The lag reading the idle poll records is the series `ledger-slo.sh` asks
/// Cloud Monitoring for: the empty-poll arm calls `lag` with zero records, the
/// telemetry names `names::LEDGER_LAG_CHECKS`, the declared objective reads
/// that same series, and the post-deploy script queries it as a counter.
///
/// Mutations: make the idle reading nonzero; move it out of the empty-poll
/// arm; point the telemetry's lag check at another series name; rename the
/// script's lag entry.
#[test]
fn the_idle_lag_reading_names_the_series_ledger_slo_queries() {
    use qip_observability::critical_paths::{LEDGER_LAG_OBJECTIVE, ledger_objectives};
    use qip_observability::metrics::names;
    let consumer = production(&read(CONSUMER));
    let step = function_body(&consumer, "pub fn step(&mut self) -> Step");
    let idle = idle_arm(&step);
    assert!(
        idle.contains("self.telemetry.lag(&self.label, 0);"),
        "the idle poll does not record a zero lag reading: {idle}"
    );
    let telemetry = production(&read("backend/crates/apps/qip-ledgerd/src/telemetry.rs"));
    let lag = function_body(
        &telemetry,
        "pub fn lag(&self, partition: &str, records: u64)",
    );
    assert!(lag.contains("names::LEDGER_LAG_CHECKS"), "{lag}");
    assert!(lag.contains("LEDGER_LAG_OBJECTIVE"), "{lag}");
    let declared = ledger_objectives()
        .into_iter()
        .find(|path| path.slo.name == LEDGER_LAG_OBJECTIVE)
        .expect("premise: the ledger-lag objective is declared");
    assert_eq!(
        declared.source_series,
        names::LEDGER_LAG_CHECKS,
        "the declared objective does not read the series the telemetry records"
    );
    let script = read("scripts/post-deploy/ledger-slo.sh");
    let series = script
        .lines()
        .find_map(|line| line.strip_prefix("SERIES=\""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("premise: ledger-slo.sh sets SERIES");
    let lag_entry = format!("{}:counter", names::LEDGER_LAG_CHECKS);
    assert!(
        series
            .split_whitespace()
            .any(|entry| entry == lag_entry.as_str()),
        "ledger-slo.sh does not query the lag check series: {series}"
    );
}

//! The broker module's startup script writes every variable `qip-fabricd`
//! refuses to start without (R12-FABRIC-8076, R12-FABRIC-7136).
//!
//! `qip-fabricd`'s `Config::parse_with` calls `required(variables, NAME, ..)`
//! for each variable below, and a missing one stops the process before it
//! binds a port. `startup.sh.tftpl` writes the environment file the unit
//! reads, and it did not write `QIP_EVENT_FABRIC_HEALTH_LISTEN`, so a deployed
//! broker would have refused to start and the first sign would have been a
//! client that could not connect. Nothing connected the two files; this suite
//! does, reading the names from `config.rs`'s own constants and never from a
//! list typed here, so a variable added to the broker tomorrow is held
//! against the template without anyone remembering to add it.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeMap;

use qip_acceptance::read;

const CONFIG: &str = "backend/crates/apps/qip-fabricd/src/config.rs";
const TEMPLATE: &str = "infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl";

/// `pub const NAME: &str = "VALUE";` → NAME → VALUE.
fn constants(source: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    for line in source.lines() {
        let Some(rest) = line.trim().strip_prefix("pub const ") else {
            continue;
        };
        let Some((name, tail)) = rest.split_once(": &str = \"") else {
            continue;
        };
        if let Some((value, _)) = tail.split_once("\";") {
            found.insert(name.to_string(), value.to_string());
        }
    }
    found
}

/// The environment variables `Config::parse_with` reads with `required(..)`.
fn required_variables(source: &str) -> Vec<String> {
    let constants = constants(source);
    let start = source
        .find("pub fn parse_with(")
        .expect("config.rs defines Config::parse_with");
    let body = &source[start..];
    let mut names = Vec::new();
    let mut cursor = 0;
    while let Some(at) = body[cursor..].find("required(") {
        let open = cursor + at + "required(".len();
        cursor = open;
        // The second argument: `required(variables, NAME, ...)`, possibly
        // split over lines by rustfmt.
        let mut arguments = body[open..].split(',');
        let _variables = arguments.next();
        let name = arguments.next().unwrap_or("").trim();
        if let Some(value) = constants.get(name) {
            names.push(value.clone());
        }
    }
    names
}

/// Lines of the template that assign `NAME=` in the environment file, with
/// the line before each, so a conditional write can be told from a plain one.
fn writes<'a>(template: &'a str, name: &str) -> Vec<(&'a str, &'a str)> {
    let lines: Vec<&str> = template.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with(&format!("{name}=")))
        .map(|(index, line)| (*line, if index == 0 { "" } else { lines[index - 1] }))
        .collect()
}

/// Variables the template does not yet write unconditionally, each owned by
/// another row. Each is asserted to still be missing, so closing one fails
/// this list and forces its removal rather than leaving a stale excuse.
const KNOWN_GAPS: &[(&str, &str)] = &[
    // QIP_EVENT_FABRIC_PARTITIONS left this list in round 104 (decision
    // 33.429): the template now writes the root's one P1 partition count, and
    // `fabric_partitions` proves broker and ledger read that same count. A
    // count invented here would change which partition every key routes to on
    // an existing data directory, which is why it was a gap and not a default.
    //
    // Written only when the module is given identities, yet required always:
    // a broker with none refuses to start. Decision 33.331 owns the producers.
    ("QIP_EVENT_FABRIC_IDENTITIES_FILE", "conditional"),
];

#[test]
fn the_broker_startup_script_writes_every_variable_the_broker_requires() {
    let required = required_variables(&read(CONFIG));
    // Premise: the scan found the set it is meant to guard. A parser that
    // returned nothing would pass this test over an empty list.
    for expected in [
        "QIP_EVENT_FABRIC_DATA_DIR",
        "QIP_EVENT_FABRIC_CATALOGUE",
        "QIP_EVENT_FABRIC_LISTEN",
        "QIP_EVENT_FABRIC_HEALTH_LISTEN",
    ] {
        assert!(
            required.iter().any(|name| name == expected),
            "config.rs scan did not find {expected} among {required:?}"
        );
    }

    let template = read(TEMPLATE);
    let mut missing = Vec::new();
    for name in &required {
        let gap = KNOWN_GAPS.iter().find(|(known, _)| known == name);
        let written = writes(&template, name);
        match gap {
            None if written.is_empty() => missing.push(name.clone()),
            None => {}
            Some((_, "absent")) => assert!(
                written.is_empty(),
                "{name} is now written; remove it from KNOWN_GAPS"
            ),
            Some((_, _conditional)) => assert!(
                !written.is_empty()
                    && written
                        .iter()
                        .all(|(_, before)| before.starts_with("%{ if")),
                "{name} is no longer a conditional write; remove it from KNOWN_GAPS"
            ),
        }
    }
    assert!(
        missing.is_empty(),
        "qip-fabricd requires {missing:?} and {TEMPLATE} does not write them; the broker would refuse to start"
    );
}

#[test]
fn the_broker_health_listener_is_loopback_and_not_the_protocol_port() {
    let template = read(TEMPLATE);
    let health = writes(&template, "QIP_EVENT_FABRIC_HEALTH_LISTEN");
    assert_eq!(health.len(), 1, "one health listener line: {health:?}");
    let value = health[0].0.split_once('=').expect("an assignment").1;
    // Restrictive default: no firewall rule admits a health port from another
    // machine, so it binds where nothing remote can reach it.
    assert!(value.starts_with("127.0.0.1:"), "{value}");
    assert!(value.contains("${health_port}"), "{value}");
    assert!(!value.contains("${broker_port}"), "{value}");
}

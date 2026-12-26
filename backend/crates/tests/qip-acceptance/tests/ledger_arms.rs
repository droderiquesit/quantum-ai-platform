//! Does the ledger machine's rendered environment arm every path the binary
//! has, or name each one it leaves unarmed? (R12-LEDGER-5014, decision 33.442.)
//!
//! `ledger_start` proves the environment file satisfies `LedgerConfig::parse`.
//! That is the floor: a binary can read a variable that guards a whole arm of
//! behaviour (a signed-export loop, a metrics listener) and still parse and
//! start without it, and an arm no deployment can switch on is a feature that
//! reads as shipped. Both directions are held here, on the text:
//!
//! * every `QIP_*` constant `config.rs` declares is either written by the
//!   module's startup script (as itself or as its `_FILE` form) or named below
//!   with the reason it is deliberately unarmed. A new constant with neither
//!   fails, so adding an arm is also adding its deployment or its excuse.
//! * every variable the script writes is read somewhere in the Rust source, so
//!   the module cannot write a setting nobody reads.
//!
//! The list of unarmed arms is the point of this file: it is what a reader
//! needs to know before saying "the ledger exports" or "the ledger serves
//! metrics".
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::collections::BTreeSet;
use std::fs;

const CONFIG: &str = "backend/crates/apps/qip-ledgerd/src/config.rs";
const TEMPLATE: &str = "infrastructure/terraform/modules/ledgerd/startup.sh.tftpl";
const SOURCE_ROOT: &str = "backend/crates";

/// Constants the binary reads that the module deliberately does not set, each
/// with why. Entries for constants a pending patch adds are in
/// [`UNARMED_AFTER_PATCHES`]: they are tolerated absent from `config.rs` until
/// the release step applies the patch, and are held exactly once it has.
const UNARMED: [(&str, &str); 3] = [
    (
        "QIP_LEDGER_POLL_MS",
        "optional: the idle wait of a partition worker has a default (200 ms) that no deployment has \
         reason to change; unarmed in the sense that nothing sets it, harmless in effect",
    ),
    (
        "QIP_LEDGER_FABRIC_TOKEN",
        "the broker token reaches the process only as a file, through QIP_LEDGER_FABRIC_TOKEN_FILE; the \
         direct form is what a key in the environment would be, which this platform refuses",
    ),
    (
        "QIP_LEDGER_SPANNER_TABLE",
        "optional: the table has a default name the module's database is created with; a deployment \
         that renamed it would set this, and none does",
    ),
];

/// Arms a patch adds. Unarmed on the committed configuration by decision
/// 33.438: the listener's port is chosen before anything sets it; and the
/// export interval is optional, with a default no deployment has reason to
/// change (R12-LEDGER-8141: the module now writes the export bucket and
/// key-file path, so those two are read-after-patch below instead).
const UNARMED_AFTER_PATCHES: [(&str, &str); 1] = [(
    "QIP_LEDGER_EXPORT_INTERVAL_SECS",
    "optional: the signed export loop's interval (R12-LEDGER-8141) has a default of one hour \
     that no deployment has reason to change; unarmed in the sense that nothing sets it, \
     harmless in effect",
)];

/// Variables the script writes that no Rust source names, each with why. Empty
/// since decision 33.448 removed `QIP_LEDGER_ACCOUNT_ID`, which this test
/// found: written, validated at plan time, and read by nothing. The module may
/// now write only what the binary reads.
const WRITTEN_BUT_UNREAD: [(&str, &str); 0] = [];

/// Variables the module writes that a pending patch makes the binary read:
/// tolerated unread until it lands, and then they need no entry (the test
/// below does not require them to stay listed). QIP_LEDGER_METRICS_LISTEN is
/// R12-OBS-9162's listener patch and the export pair is R12-LEDGER-8141's
/// export job (`wave1204-B27-R12-LEDGER-8141-export-job.patch`), which the
/// module's startup script already names.
const READ_AFTER_PATCHES: [&str; 3] = [
    "QIP_LEDGER_METRICS_LISTEN",
    "QIP_LEDGER_EXPORT_BUCKET",
    "QIP_LEDGER_EXPORT_KEY_FILE",
];

fn read(relative: &str) -> String {
    fs::read_to_string(qip_acceptance::repository_root().join(relative))
        .unwrap_or_else(|error| panic!("could not read {relative}: {error}"))
}

/// Every `pub const NAME: &str = "QIP_...";` in `config.rs`.
fn constants_read() -> BTreeSet<String> {
    read(CONFIG)
        .lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("pub const ")?;
            let (_, value) = rest.split_once(": &str = \"")?;
            let value = value.strip_suffix("\";")?;
            value.starts_with("QIP_").then(|| value.to_string())
        })
        .collect()
}

/// The keys of the heredoc the script writes `/etc/qip/ledgerd.env` with.
fn variables_written() -> BTreeSet<String> {
    let template = read(TEMPLATE);
    let opening = "cat > /etc/qip/ledgerd.env <<EOF\n";
    let start = template
        .find(opening)
        .expect("the script no longer writes ledgerd.env as a heredoc")
        + opening.len();
    let body = &template[start..];
    let body = &body[..body.find("\nEOF\n").expect("the heredoc has no terminator")];
    body.lines()
        .filter_map(|line| line.split_once('=').map(|(key, _)| key.to_string()))
        .collect()
}

fn names(list: &[(&str, &str)]) -> BTreeSet<String> {
    list.iter().map(|(name, _)| (*name).to_string()).collect()
}

#[test]
fn every_variable_the_binary_reads_is_set_by_the_module_or_named_as_unarmed_with_a_reason() {
    let read_by_binary = constants_read();
    let written = variables_written();
    assert!(
        read_by_binary.len() >= 15 && written.len() >= 15,
        "premise: both sides were read ({} constants, {} written)",
        read_by_binary.len(),
        written.len()
    );
    let unarmed = names(&UNARMED);
    let after_patches = names(&UNARMED_AFTER_PATCHES);
    let mut unexplained = Vec::new();
    for name in &read_by_binary {
        let set = written.contains(name) || written.contains(&format!("{name}_FILE"));
        if !set && !unarmed.contains(name) && !after_patches.contains(name) {
            unexplained.push(name.clone());
        }
    }
    assert!(
        unexplained.is_empty(),
        "the binary reads {unexplained:?}, the module sets none of them and no entry says they are \
         deliberately unarmed: an arm no deployment can switch on"
    );
    // An excuse must still excuse something: set variables are not unarmed, and
    // an entry for a constant the binary no longer reads is obsolete. Entries
    // for patch-added constants are exempt from the second until the patch lands.
    for name in &unarmed {
        assert!(
            read_by_binary.contains(name),
            "{name} is listed unarmed and the binary no longer reads it; delete the entry"
        );
        assert!(
            !written.contains(name),
            "{name} is listed unarmed and the module now sets it; delete the entry"
        );
    }
    for name in &after_patches {
        assert!(
            !written.contains(name),
            "{name} is listed unarmed and the module now sets it; delete the entry"
        );
    }
    for (name, reason) in UNARMED.iter().chain(UNARMED_AFTER_PATCHES.iter()) {
        assert!(
            reason.len() > 80,
            "the entry for {name} does not argue its case"
        );
    }
}

fn rust_sources_naming(variable: &str) -> bool {
    let root = qip_acceptance::repository_root().join(SOURCE_ROOT);
    let needle = format!("\"{variable}\"");
    let mut stack = vec![root];
    while let Some(directory) = stack.pop() {
        for entry in fs::read_dir(&directory).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if name != "target" && name != "tests" && !name.starts_with('.') {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|e| e == "rs")
                && fs::read_to_string(&path).is_ok_and(|text| text.contains(&needle))
            {
                return true;
            }
        }
    }
    false
}

#[test]
fn every_variable_the_module_writes_is_read_by_some_source_or_named_as_unread() {
    let written = variables_written();
    let unread_allowed = names(&WRITTEN_BUT_UNREAD);
    let mut unread = Vec::new();
    for name in &written {
        // `X_FILE` is the `_FILE` indirection `qip_core::secret` derives from
        // `X`: it is read wherever `X` is, without the suffix being a literal.
        let base = name.strip_suffix("_FILE").unwrap_or(name);
        let read = rust_sources_naming(name) || rust_sources_naming(base);
        if !read && !unread_allowed.contains(name) && !READ_AFTER_PATCHES.contains(&name.as_str()) {
            unread.push(name.clone());
        }
    }
    assert!(
        unread.is_empty(),
        "the module writes {unread:?} and no Rust source names them: a setting that does nothing"
    );
    for name in &unread_allowed {
        assert!(
            written.contains(name),
            "{name} is listed written-but-unread and the module no longer writes it; delete the entry"
        );
        assert!(
            !rust_sources_naming(name),
            "{name} is listed written-but-unread and a source now reads it; delete the entry"
        );
    }
    for (name, reason) in WRITTEN_BUT_UNREAD.iter() {
        assert!(
            reason.len() > 80,
            "the entry for {name} does not argue its case"
        );
    }
}

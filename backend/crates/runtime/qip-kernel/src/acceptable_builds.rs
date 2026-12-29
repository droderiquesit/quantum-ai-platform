//! The build identities the centre accepts a cell to run (R12-RISK-4101, ADR
//! 0155 section 14).
//!
//! A node's build identity is the SHA-256 of the `qip-edge-node` binary its
//! unit starts, written by the image bake to `/etc/qip/build-identity` and
//! checked by `provision.sh` against `MANIFEST.sha256`. The centre's
//! acceptable set is the digest the attested image payload records. The
//! owner's ruling of 2026-10-31 says how the centre receives it: qip-api reads
//! a declared file; an unset file leaves the `acceptable_builds` slot
//! unproduced (which changes nothing at a cell); a file that is named but
//! unreadable stops qip-api; and a malformed line is refused rather than
//! skipped, because a set that silently dropped a digest would halt the cell
//! that digest belongs to on a way that looks like a clean declaration.
//!
//! The file is plain text: one 64-character SHA-256 hex digest per line. Blank
//! lines and lines whose first non-space character is `#` are ignored, so the
//! file can carry a header naming the image run it came from. The digest is
//! lower-cased before it is stored so a digest written in capitals names the
//! same binary. A declared file that yields no digest is refused: unset the
//! variable to leave the slot unproduced.

use qip_contracts::policy::{BuildSet, Slot};
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use std::collections::BTreeSet;
use std::path::Path;

/// Parse the text of a declared build-set file.
///
/// Every non-blank, non-comment line must be exactly one SHA-256 hex digest;
/// anything else is refused naming the line. An empty set is refused: unset
/// the variable to leave the slot unproduced.
pub fn parse(text: &str) -> Result<BuildSet> {
    let mut builds = BTreeSet::new();
    for (index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.len() != 64 || !line.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Error::invalid(format!(
                "build-set line {} is {:?}; each line is one 64-character SHA-256 hex digest \
                 of a qip-edge-node binary, or a blank or # comment line",
                index + 1,
                raw
            )));
        }
        builds.insert(line.to_ascii_lowercase());
    }
    if builds.is_empty() {
        return Err(Error::invalid(
            "the declared build set names no build identity; unset the variable to leave \
             acceptable_builds unproduced, or name at least one SHA-256 digest so a cell \
             running it is not halted by an empty set",
        ));
    }
    Ok(BuildSet { builds })
}

/// Read and parse the declared build-set file at `path`.
pub fn read_file(path: &Path) -> Result<BuildSet> {
    let text = std::fs::read_to_string(path).map_err(|error| {
        Error::invalid(format!(
            "the declared build set at {} cannot be read: {error}; a declared file that is \
             unreadable stops the centre rather than leaving the item unproduced",
            path.display()
        ))
    })?;
    parse(&text).map_err(|error| {
        Error::invalid(format!(
            "the declared build set at {}: {}",
            path.display(),
            error.message()
        ))
    })
}

/// The policy slot the centre ships: produced with the declared set at `now`,
/// or unproduced while no file is declared.
pub fn slot(builds: &BuildSet, now: Timestamp) -> Slot<BuildSet> {
    Slot::produced(builds.clone(), now)
}

#[cfg(test)]
// The workspace denies `panic_in_result_fn` for production code; in a test an
// assertion is the failure report, and `?` keeps the fixture readable.
#[allow(clippy::panic_in_result_fn)]
mod tests {
    use super::*;

    #[test]
    fn a_declared_file_of_digests_parses_and_comments_and_case_are_read() -> Result<()> {
        let digest = "a".repeat(64);
        let upper = format!("  {}  ", digest.to_uppercase());
        let text = format!("# the bake of 2026-12-26\n\n{digest}\n{upper}\n");
        let set = parse(&text)?;
        assert_eq!(set.builds.len(), 1);
        assert!(set.builds.contains(&digest));
        Ok(())
    }

    #[test]
    fn a_line_that_is_not_a_sha256_digest_is_refused_naming_it() {
        let digest = "b".repeat(64);
        for bad in [
            "not-a-digest".to_string(),
            format!("{digest} extra"),
            format!("{}z", "c".repeat(63)),
            "d".repeat(63),
        ] {
            let error = parse(&format!("{digest}\n{bad}\n")).expect_err("a malformed line");
            assert!(
                error.message().contains("line 2") || error.message().contains("build-set line"),
                "{bad:?}: {}",
                error.message()
            );
        }
    }

    #[test]
    fn an_empty_or_comment_only_file_is_refused() {
        for text in ["", "\n", "# only a comment\n"] {
            let error = parse(text).expect_err("an empty declared set");
            assert!(
                error.message().contains("names no build identity"),
                "{}",
                error.message()
            );
        }
    }

    #[test]
    fn an_unreadable_file_is_refused_and_its_path_is_named() {
        // A name inside this crate that nothing creates, so the test reads no
        // process environment to find somewhere to look.
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("qip-acceptable-builds-missing");
        let error = read_file(&path).expect_err("a missing file");
        assert!(
            error.message().contains("cannot be read") && error.message().contains("missing"),
            "{}",
            error.message()
        );
    }

    #[test]
    fn a_parsed_set_is_produced_into_the_slot_at_the_issues_instant() -> Result<()> {
        let digest = "e".repeat(64);
        let set = parse(&format!("{digest}\n"))?;
        let at = Timestamp::from_secs(1_790_000_000);
        let slot = slot(&set, at);
        assert_eq!(slot.value(), Some(&set));
        assert_eq!(slot.produced_at(), Some(at));
        Ok(())
    }
}

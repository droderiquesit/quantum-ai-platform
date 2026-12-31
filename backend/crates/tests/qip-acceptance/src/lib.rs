//! `qip-acceptance` — workspace-level tests.
//!
//! This crate has no library code. It exists so that tests spanning several
//! crates, and tests checking things outside the Rust code entirely, have
//! somewhere to live that participates in `cargo test --workspace`.
//!
//! The tests are in `tests/`:
//!
//! * `infrastructure.rs` checks the Terraform and Kubernetes configuration
//!   structurally. `terraform validate` catches a malformed configuration;
//!   these catch a well-formed one that would deploy something unsafe.
//! * `documentation.rs` checks that what the documentation claims matches what
//!   the code does. Documentation that has drifted is worse than none, because
//!   someone will believe it.
//! * `architecture.rs` reads the dependency graph and asserts the edges that
//!   are *absent*. A present edge is visible in the code that uses it; an
//!   absent one is invisible until someone adds it.
//! * `acceptance.rs` is the end-to-end scenario.
//! * `resilience.rs` is the same platform under load, a degraded feed and an
//!   operator pulling things out from under it.

pub mod price_inputs;

/// The repository root, found by walking up from this crate.
///
/// Tests read files from the repository, and `CARGO_MANIFEST_DIR` is the only
/// path that is correct whether `cargo test` was run from the root or from the
/// crate.
// Test-support crate: every caller is a test, where a panic is the failure report.
#[allow(clippy::expect_used)]
pub fn repository_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .expect("the crate is four levels below the repository root: backend/crates/tests/qip-acceptance")
        .to_path_buf()
}

/// Read a file relative to the repository root, failing loudly if it is
/// missing.
///
/// A test that silently skips when its input is absent is a test that passes
/// after someone deletes the thing it was checking.
pub fn read(relative: &str) -> String {
    let path = repository_root().join(relative);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
}

/// Whether every line a patch adds is already present, in order, in the
/// files it names, as read by `read` (`None` when the file is absent).
///
/// A tree that has moved past a patch (a later patch in the release chain
/// edited neighboring lines) can hold the patch without `git apply --check
/// -R` succeeding. The release-step helper scratch trees use this so such a
/// tree counts as landed instead of stale. `only`, when given, limits the
/// check to the named paths (for a scratch copy that carries a subset of
/// the files a patch touches). A patch with no added line, or every added
/// line blank, is never reported landed and still goes through the reverse
/// or forward `git apply` path.
#[allow(clippy::expect_used)] // test-support crate
pub fn patch_added_lines_hold(
    patch: &str,
    only: Option<&[&str]>,
    mut read: impl FnMut(&str) -> Option<String>,
) -> bool {
    let mut files: Vec<(String, Vec<String>)> = Vec::new();
    let mut current: Option<(String, Vec<String>)> = None;
    for line in patch.lines() {
        if let Some(rest) = line.strip_prefix("+++ b/") {
            if let Some(done) = current.take() {
                files.push(done);
            }
            let path = rest.split('\t').next().unwrap_or(rest).to_string();
            current = Some((path, Vec::new()));
        } else if line.starts_with("+++ ") {
            continue;
        } else if let Some((_, added)) = current.as_mut()
            && let Some(rest) = line.strip_prefix('+')
        {
            added.push(rest.to_string());
        }
    }
    if let Some(done) = current.take() {
        files.push(done);
    }
    let mut checked = false;
    for (path, added) in files {
        if let Some(only) = only
            && !only.contains(&path.as_str())
        {
            continue;
        }
        let significant: Vec<&str> = added
            .iter()
            .map(String::as_str)
            .filter(|line| !line.trim().is_empty())
            .collect();
        // An archived workflow holds nothing, whatever the patch adds to it.
        if significant.is_empty() || path.starts_with(".github/workflows/") {
            continue;
        }
        checked = true;
        let Some(text) = read(&path) else {
            return false;
        };
        let lines: Vec<&str> = text.lines().collect();
        let mut at = 0usize;
        for need in significant {
            match lines[at..].iter().position(|line| *line == need) {
                Some(offset) => at += offset + 1,
                None => return false,
            }
        }
    }
    checked
}

/// Where the file a release-step patch names is today.
///
/// The patches under `docs/archive/blueprint/lanes` were written before the
/// documents moved into `docs/archive`, so they name `docs/adr/…` for a file
/// that is now `docs/archive/adr/…`. A scratch tree puts the moved text back
/// at the path the patch names, and the patch is judged on what it says.
#[must_use]
pub fn patch_source(tree: &std::path::Path, file: &str) -> std::path::PathBuf {
    let named = tree.join(file);
    match file.strip_prefix("docs/") {
        Some(rest) if !named.exists() => tree.join("docs/archive").join(rest),
        _ => named,
    }
}

/// Release patches with a hunk against text that went, or was rewritten, when
/// the workflows were archived on 2026-12-31: a test of an archived workflow,
/// or the ruleset that named its jobs. Only that file's hunks are left out.
const REWRITTEN_UNDER_A_PATCH: &[(&str, &[&str])] = &[
    (
        "l6-sec-9068-credential-workflows-protected.patch",
        &["--exclude=scripts/agent-guard.test.mjs"],
    ),
    (
        "wave1204-B10-SEC-9122-protected.patch",
        &["--exclude=backend/crates/tests/qip-acceptance/tests/infrastructure.rs"],
    ),
    (
        "wave1204-B131-R12-CICD-9098-locked-everywhere.patch",
        &[
            "--exclude=backend/crates/tests/qip-acceptance/tests/event_fabric_schema_lock.rs",
            "--exclude=backend/crates/tests/qip-acceptance/tests/fuzz_gate.rs",
            "--exclude=backend/crates/tests/qip-acceptance/tests/infrastructure.rs",
            "--exclude=backend/crates/tests/qip-acceptance/tests/pipeline_scripts.rs",
            "--exclude=backend/crates/tests/qip-acceptance/tests/prod_guard.rs",
        ],
    ),
    (
        "wave1204-B131-R12-CICD-9112-negative-control.patch",
        &["--exclude=backend/crates/tests/qip-acceptance/tests/infrastructure.rs"],
    ),
    (
        "wave1204-B131-R12-CICD-9101-partition-contexts.patch",
        &[
            "--exclude=.github/rulesets/main-integrity.json",
            "--exclude=backend/crates/tests/qip-acceptance/tests/branch_rules.rs",
        ],
    ),
    (
        "wave1204-B132-R12-GCP-8035-prod-guard-protected.patch",
        &["--exclude=backend/crates/tests/qip-acceptance/tests/release_step_patches.rs"],
    ),
];

/// `git apply` options that leave out the hunks with nothing to apply to.
///
/// Every workflow the release patches change is archived, and a few tests
/// went or were rewritten with them ([`REWRITTEN_UNDER_A_PATCH`]). The rest
/// of each patch, which is all of it that reaches the platform, is still held
/// to the tree.
#[must_use]
pub fn without_archived_hunks(patch: &str) -> Vec<&'static str> {
    // A patch that only edits archived files is then empty, not an error.
    let mut options = vec!["--allow-empty", "--exclude=.github/workflows/*"];
    for (name, excluded) in REWRITTEN_UNDER_A_PATCH {
        if patch.ends_with(name) {
            options.extend(*excluded);
        }
    }
    options
}

/// Every command one CI job runs on a full plan, one string each, prefixed by
/// its directory when that is not the repository root.
///
/// algorik-ci.yml's jobs name no gate: each runs `./eng verify job <name>`.
/// So a test asking "does the pipeline run this" asks the code that decides,
/// not the YAML, where every answer would be a comment.
///
/// # Panics
///
/// Panics when python3 or the engine cannot answer, or names no command.
#[must_use]
pub fn eng_job_commands(job: &str) -> Vec<String> {
    const PRINT: &str = "import sys\n\
         from engctl import verify\n\
         from engctl.core import ROOT\n\
         plan = {'full': True, 'crates': [], 'suites': [], 'paths': None}\n\
         steps = verify.commands(ROOT, sys.argv[1], plan)\n\
         print(*[(s.cwd + ': ' if s.cwd != '.' else '') + ' '.join(s.command) for s in steps], sep='\\n')";
    let output = std::process::Command::new("python3")
        .args(["-B", "-c", PRINT, job])
        .env("PYTHONPATH", repository_root().join("scripts/eng"))
        .current_dir(repository_root())
        .output()
        .unwrap_or_else(|error| panic!("python3 did not start: {error}"));
    assert!(
        output.status.success(),
        "the engine has no job `{job}`: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let commands: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    assert!(!commands.is_empty(), "job `{job}` runs nothing");
    commands
}

/// Every file under a directory, recursively, with the given extension.
pub fn files_with_extension(relative: &str, extension: &str) -> Vec<std::path::PathBuf> {
    let root = repository_root().join(relative);
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == extension) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The production text of a Rust source file: comment lines dropped and every
/// `#[cfg(test)]` item skipped by brace depth, wherever in the file it sits.
///
/// For the scans that assert a name is *absent* from production code. Cutting
/// at the first `#[cfg(test)]` instead would stop reading at a test-only
/// helper near the top of a file and call everything below it unscanned
/// production clean; keeping the tests would report a fixture as a violation.
/// A caller asserts the result is non-empty for a file it expects to hold
/// production code, because a helper that returned nothing would make every
/// absence trivially true.
///
/// Braces inside string and character literals do not count. Until
/// 2026-10-31 they did, and a test fixture reading `"{ this is not a limits
/// file"` in three composition roots left the test module's depth at one
/// through the end of the file, so anything written below that module would
/// have been stripped as test code and never scanned. Nothing was below it
/// then; the point is that nothing could have been found there.
pub fn production_text(source: &str) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        if line.trim_start().starts_with("//") {
            continue;
        }
        if line.trim() != "#[cfg(test)]" {
            kept.push(line);
            continue;
        }
        // Skip the attributed item. One with no body ends at its semicolon;
        // one with a body ends where its braces balance.
        let mut depth = 0usize;
        let mut opened = false;
        let mut in_string = Text::Code;
        for body in lines.by_ref() {
            // A comment line inside the item has no code braces, and a
            // quotation mark in one is prose, not an open string.
            if in_string == Text::Code && body.trim_start().starts_with("//") {
                continue;
            }
            let (opens, closes) = code_braces(body, &mut in_string);
            depth += opens;
            opened |= depth > 0;
            depth = depth.saturating_sub(closes);
            if (opened && depth == 0) || (!opened && body.trim_end().ends_with(';')) {
                break;
            }
        }
    }
    kept.join("\n")
}

/// Where a scan of one line stands between lines: in code, inside an
/// ordinary `"…"` string, or inside a raw string `r"…"` / `r#"…"#` whose
/// closing quote must be followed by that many `#`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Text {
    Code,
    Quoted,
    Raw(usize),
}

/// The braces on one line that are code, not text: `{` and `}` outside every
/// string and `'…'` character literal. `state` carries an open string
/// literal across lines and comes back updated. A lifetime (`'a`) is not a
/// character literal: a `'` is one only when the closing `'` follows within
/// one character or one escape. A raw string has no escapes and ends only at
/// `"` followed by its own number of `#`, so a lone `"` or a trailing `\`
/// inside one is text.
fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn code_braces(line: &str, state: &mut Text) -> (usize, usize) {
    let chars: Vec<char> = line.chars().collect();
    let (mut opens, mut closes) = (0usize, 0usize);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match *state {
            Text::Quoted => match c {
                '\\' => i += 1,
                '"' => *state = Text::Code,
                _ => {}
            },
            Text::Raw(hashes) => {
                if c == '"' && (1..=hashes).all(|k| chars.get(i + k) == Some(&'#')) {
                    *state = Text::Code;
                    i += hashes;
                }
            }
            Text::Code => match c {
                '"' => *state = Text::Quoted,
                // `r"…"` or `br"…"`, not the `r` inside an identifier.
                'r' if i == 0 || chars[i - 1] == 'b' || !is_ident_char(chars[i - 1]) => {
                    let mut hashes = 0;
                    while chars.get(i + 1 + hashes) == Some(&'#') {
                        hashes += 1;
                    }
                    if chars.get(i + 1 + hashes) == Some(&'"') {
                        *state = Text::Raw(hashes);
                        i += 1 + hashes;
                    }
                }
                '\'' => {
                    let close = if chars.get(i + 1) == Some(&'\\') {
                        i + 3
                    } else {
                        i + 2
                    };
                    if chars.get(close) == Some(&'\'') {
                        i = close;
                    }
                }
                '{' => opens += 1,
                '}' => closes += 1,
                _ => {}
            },
        }
        i += 1;
    }
    (opens, closes)
}

#[cfg(test)]
mod tests {
    use super::production_text;

    /// A brace inside a test fixture's string once swallowed everything
    /// below the test module; a production item written after it was
    /// unscanned. Mutation: count braces with `matches('{')` again in
    /// `production_text` — the trailing `fn after_tests` is stripped and
    /// this fails.
    #[test]
    fn a_brace_inside_a_test_strings_literal_does_not_swallow_the_production_code_below_it() {
        let source = "fn before() {}\n#[cfg(test)]\nmod tests {\n    const BAD: &str = \"{ not json\";\n    const C: char = '{';\n    fn t<'a>() {}\n}\nfn after_tests() {}\n";
        let kept = production_text(source);
        assert!(kept.contains("fn before()"));
        assert!(!kept.contains("not json"), "{kept}");
        assert!(kept.contains("fn after_tests()"), "{kept}");
    }

    /// A string literal spanning lines carries its state across them, so a
    /// brace on its second line is still text. Mutation: reset the state to
    /// `Text::Code` at the top of each line in `production_text`'s skip loop
    /// — the `{` on the second line opens a depth nothing closes and
    /// `fn production` is stripped.
    #[test]
    fn a_string_literal_spanning_lines_keeps_its_braces_as_text() {
        let source = "#[cfg(test)]\nmod tests {\n    const S: &str = \"line one\n{ line two\";\n}\nfn production() {}\n";
        let kept = production_text(source);
        assert!(kept.contains("fn production()"), "{kept}");
        assert!(!kept.contains("line two"), "{kept}");
    }

    /// A raw string with an odd number of quotes, or one ending in a
    /// backslash, has no escapes and ends only at its own closing sequence;
    /// read as an ordinary string either leaves the scanner inside a string
    /// it never leaves, and everything below the test module is stripped.
    /// Mutation: in `code_braces`, make `'r'` fall through to the ordinary
    /// `'"'` arm (delete the `'r'` arm) — `fn production` is stripped.
    #[test]
    fn a_raw_string_with_an_odd_quote_or_a_trailing_backslash_does_not_swallow_the_code_below() {
        let odd = "#[cfg(test)]\nmod tests {\n    const S: &str = r#\"name=\"\"#;\n    const T: &str = r\"C:\\dir\\\";\n    const U: &str = br\"{\";\n}\nfn production() {}\n";
        let kept = production_text(odd);
        assert!(kept.contains("fn production()"), "{kept}");
        assert!(!kept.contains("name="), "{kept}");
    }

    /// A comment line inside a test module is prose: an unbalanced `"` in
    /// it opens no string and a `{` in it opens no block. Mutation: feed
    /// comment lines to `code_braces` (drop the `starts_with("//")` skip in
    /// the item loop) — the `"` in the doc line opens a string the `}`
    /// closes nothing in, and `fn production` is stripped.
    #[test]
    fn a_comment_inside_a_test_module_opens_no_string_and_no_block() {
        let source = "#[cfg(test)]\nmod tests {\n    /// matches a lone \" and a stray {\n    fn t() {}\n}\nfn production() {}\n";
        let kept = production_text(source);
        assert!(kept.contains("fn production()"), "{kept}");
        assert!(!kept.contains("fn t()"), "{kept}");
    }
}

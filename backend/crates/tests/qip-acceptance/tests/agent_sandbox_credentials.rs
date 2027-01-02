//! R12-SEC-9068: a job that runs a change's own code holds the contents:read
//! token and nothing else, and the job an agent works in holds that and its
//! model credential.
//!
//! The subject was `agent-sandbox.yml`, now archived. Two workflows took its
//! place: `algorik-ci.yml` runs whatever a pull request contains, and
//! `algorik-control.yml`'s `work` job runs the agents. A credential reaching
//! either is refused here, in the Rust gate, by a reader that shares no code
//! with the engine's own checks.

#![allow(clippy::panic)]

fn read(name: &str) -> String {
    qip_acceptance::read(&format!(".github/workflows/{name}"))
}

/// Non-comment, non-empty lines.
fn code_lines(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .collect()
}

/// The lines of one job.
fn job<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let key = format!("  {name}:");
    let lines: Vec<&str> = code_lines(text)
        .into_iter()
        .skip_while(|l| *l != key)
        .skip(1)
        .take_while(|l| l.starts_with("    "))
        .collect();
    assert!(!lines.is_empty(), "premise: there is a `{name}` job");
    lines
}

/// Every key under every `permissions:` line.
fn grants(lines: &[&str]) -> Vec<String> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if let Some(inline) = line.trim().strip_prefix("permissions:") {
            if !inline.trim().is_empty() {
                found.push(inline.trim().to_string());
            }
            found.extend(
                lines[i + 1..]
                    .iter()
                    .take_while(|l| indent(l) > indent(line))
                    .map(|l| l.trim().to_string()),
            );
        }
    }
    found
}

/// Mutation: add `issues: write` to the `work` job, or a `permissions:` block
/// with `id-token: write` to a job of algorik-ci.yml.
#[test]
fn the_jobs_that_run_a_changes_own_code_are_granted_reads_and_nothing_else() {
    let ci = read("algorik-ci.yml");
    assert_eq!(
        grants(&code_lines(&ci)),
        ["contents: read"],
        "algorik-ci.yml runs a pull request's code and may hold contents: read alone"
    );
    let control = read("algorik-control.yml");
    assert_eq!(
        grants(&job(&control, "work")),
        ["contents: read", "pull-requests: read", "checks: read"],
        "the job agents work in may read and may not write; `publish` writes, and runs no agent"
    );
    assert_eq!(
        grants(&job(&control, "review")),
        ["contents: read", "pull-requests: read", "checks: read"],
        "the reviewer's job may read and may not write"
    );
}

/// Mutation: name a secret in algorik-ci.yml, or the repository's or the
/// board's token in the `work` job.
#[test]
fn a_pull_requests_code_meets_no_secret_and_an_agent_meets_only_its_own_credential() {
    let ci = read("algorik-ci.yml");
    let lines = code_lines(&ci);
    assert!(
        lines.iter().any(|l| l.trim().starts_with("runs-on:")),
        "premise: the file has jobs to judge"
    );
    for line in lines {
        for credential in ["secrets.", "secrets:", "id-token", "environment:"] {
            assert!(
                !line.contains(credential),
                "algorik-ci.yml reaches a credential (`{credential}`): {line}"
            );
        }
    }
    let control = read("algorik-control.yml");
    let (work, review) = (job(&control, "work"), job(&control, "review"));
    let secrets = |lines: &[&str]| -> Vec<String> {
        lines
            .iter()
            .flat_map(|l| l.split("secrets.").skip(1))
            .map(|rest| {
                let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'));
                rest[..end.unwrap_or(rest.len())].to_string()
            })
            .collect()
    };
    let named = secrets(&work);
    // One for each model provider the engine may use (2027-01-02). The engine
    // gives a worker only the one its route names, and its own tests hold that.
    assert_eq!(
        named,
        ["CLAUDE_CODE_OAUTH_TOKEN", "OPENROUTER_API_KEY", "HF_TOKEN"],
        "an agent's job names a secret other than the model credentials, each once"
    );
    assert_eq!(
        secrets(&review),
        ["CLAUDE_CODE_OAUTH_TOKEN"],
        "only Claude reviews, so its job holds no other key"
    );
    assert!(
        !work.iter().chain(&review).any(|l| l.contains("id-token")),
        "an agent's job can sign in as the repository"
    );
}

/// Mutation: set `persist-credentials: true` on one checkout.
#[test]
fn every_checkout_beside_a_changes_own_code_drops_the_repository_token() {
    let (ci, control) = (read("algorik-ci.yml"), read("algorik-control.yml"));
    let mut checkouts = 0;
    for (name, lines) in [
        ("algorik-ci.yml", code_lines(&ci)),
        ("algorik-control.yml's work job", job(&control, "work")),
        ("algorik-control.yml's review job", job(&control, "review")),
    ] {
        for (i, line) in lines.iter().enumerate() {
            if !line.trim().starts_with("- uses: actions/checkout@") {
                continue;
            }
            checkouts += 1;
            assert!(
                lines[i + 1..]
                    .iter()
                    .take_while(|l| !l.trim().starts_with("- "))
                    .any(|l| l.trim() == "persist-credentials: false"),
                "a checkout in {name} keeps the token, so the code beside it could push"
            );
        }
    }
    assert!(
        checkouts >= 12,
        "premise: only {checkouts} checkouts were read"
    );
}

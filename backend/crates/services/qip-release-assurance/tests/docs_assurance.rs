//! Integration checks tying the v13.0 runbooks, owner switches and security
//! records to the register and code they describe.
//!
//! These tests read the committed documents, so a runbook that drops its
//! first actions, a switch ceiling that drifts from the code register or a
//! threat model that stops naming a subsystem fails here instead of at the
//! moment an operator opens the page.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Decimal;
use qip_release_assurance::switches::V13Capability;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn read(relative: &str) -> String {
    std::fs::read_to_string(repo_root().join(relative))
        .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"))
}

/// The text between `start` and `end`, refusing a missing `start`.
fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let opening = text
        .find(start)
        .unwrap_or_else(|| panic!("the document does not contain {start:?}"));
    let rest = &text[opening + start.len()..];
    match rest.find(end) {
        Some(closing) => &rest[..closing],
        None => rest,
    }
}

/// Group a positive integer with commas so `1000` matches `1,000` in prose.
fn with_commas(value: i128) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[test]
fn the_owner_switches_runbook_matches_the_code_switch_register() {
    let runbook = read("docs/archive/ops/runbooks/owner-switches.md");
    let section = between(
        &runbook,
        "## v13.0 capability switches",
        "\n## The SAST blocking threshold",
    );
    assert!(
        !section.trim().is_empty(),
        "the owner-switches runbook has no v13.0 capability switch section"
    );
    for capability in V13Capability::ALL {
        let spec = capability.spec();
        let heading = format!("### `{}`", spec.switch_id);
        let start = section
            .find(&heading)
            .unwrap_or_else(|| panic!("the runbook does not name the switch {}", spec.switch_id));
        let rest = &section[start + heading.len()..];
        let block = match rest.find("\n### ") {
            Some(next) => &rest[..next],
            None => rest,
        };
        assert!(
            block.contains("**State: off.**"),
            "{} must be listed as off by default in the runbook",
            spec.switch_id
        );
        let whole = spec.cost_ceiling_usd_per_month.raw() / Decimal::ONE.raw();
        let amount = format!("USD {} per month", with_commas(whole));
        assert!(
            block.contains("**Cost ceiling:**"),
            "{} has no cost ceiling line in the runbook",
            spec.switch_id
        );
        assert!(
            block.contains(&amount),
            "{} costs {amount} in the code register but the runbook says something else",
            spec.switch_id
        );
        let lowered = block.to_lowercase();
        assert!(
            lowered.contains("owner decision"),
            "{} must say enabling it needs a recorded owner decision",
            spec.switch_id
        );
        assert!(
            lowered.contains("rollback"),
            "{} must name a rollback path",
            spec.switch_id
        );
    }
}

#[test]
fn every_v13_failure_mode_has_an_indexed_runbook_with_first_actions_and_escalation() {
    let index = read("docs/archive/ops/README.md");
    let failure_modes = [
        ("v13-poisoned-source.md", "poisoned"),
        ("v13-crawler-egress-loss.md", "egress"),
        ("v13-model-provider-outage.md", "outage"),
        ("v13-qpu-job.md", "qpu"),
        ("v13-loss-budget-trip.md", "loss budget"),
        ("v13-model-promotion-rollback.md", "rollback"),
        ("v13-profit-centre-reconciliation.md", "reconciliation"),
    ];
    assert_eq!(failure_modes.len(), 7, "the seven v13.0 failure modes");
    for (file, topic) in failure_modes {
        let link = format!("](runbooks/{file})");
        assert!(
            index.contains(&link),
            "docs/ops/README.md does not index the runbook {file}"
        );
        let relative = format!("docs/archive/ops/runbooks/{file}");
        let body = read(&relative);
        let lowered = body.to_lowercase();
        assert!(
            lowered.contains(topic),
            "{file} does not mention its failure topic {topic:?}"
        );
        for heading in [
            "## what it means",
            "## first actions",
            "## escalation",
            "## paper boundary",
        ] {
            assert!(
                lowered.contains(heading),
                "{file} is missing the section {heading:?}"
            );
        }
        let actions = between(&body, "## First actions", "## Escalation");
        let numbered = actions
            .lines()
            .filter(|line| {
                let trimmed = line.trim_start();
                trimmed
                    .chars()
                    .next()
                    .is_some_and(|first| first.is_ascii_digit())
                    && trimmed.contains(". ")
            })
            .count();
        assert!(
            numbered >= 2,
            "{file} lists only {numbered} numbered first actions"
        );
        let escalation = between(&body, "## Escalation", "## Paper boundary");
        assert!(
            escalation.to_lowercase().contains("owner"),
            "{file} escalation names nobody an operator can reach"
        );
        assert!(
            escalation
                .lines()
                .any(|line| line.trim_start().starts_with('-')),
            "{file} escalation has no named escalation lines"
        );
        let boundary = between(&body, "## Paper boundary", "\n## ");
        let boundary = boundary.to_lowercase();
        assert!(
            boundary.contains("live order") && boundary.contains("real money"),
            "{file} does not restate the paper-trading boundary"
        );
    }
}

#[test]
fn the_v13_threat_model_and_independent_review_cover_each_subsystem() {
    let subsystems = [
        "crawler fleet and parsers",
        "model gateway",
        "agentic tool runner",
        "training corpus",
        "profit-centre accounting",
    ];
    let threats = [
        "misuse",
        "prompt injection",
        "poisoning",
        "supply chain",
        "data leakage",
    ];
    let threat_model = read("docs/archive/security/v13-threat-model.md").to_lowercase();
    let review = read("docs/archive/security/v13-independent-review.md").to_lowercase();
    for subsystem in subsystems {
        assert!(
            threat_model.contains(subsystem),
            "the v13.0 threat model does not cover {subsystem}"
        );
        assert!(
            review.contains(subsystem),
            "the v13.0 independent review does not cover {subsystem}"
        );
    }
    for threat in threats {
        assert!(
            threat_model.contains(threat),
            "the v13.0 threat model does not cover {threat}"
        );
        assert!(
            review.contains(threat),
            "the v13.0 independent review does not check {threat}"
        );
    }
    assert!(
        review.contains("independent security reviewer"),
        "the review record does not name an independent reviewer role"
    );
    assert!(
        review.contains("2026-12-23"),
        "the review record is not dated"
    );
    assert!(
        review.contains("findings") && review.contains("open"),
        "the review record does not track findings and their status"
    );
    assert!(
        review.contains("paper"),
        "the review record does not restate the paper boundary"
    );
    let security_index = read("docs/archive/security/README.md");
    for link in [
        "(v13-threat-model.md)",
        "(v13-independent-review.md)",
        "(post-quantum-cryptography.md)",
    ] {
        assert!(
            security_index.contains(link),
            "docs/security/README.md does not link {link}"
        );
    }
}

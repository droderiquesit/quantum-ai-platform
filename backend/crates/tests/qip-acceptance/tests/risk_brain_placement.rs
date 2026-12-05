//! R12-GCP-8106 (ADR 0114 Amendment 1): the risk brain is a warm Cloud Run
//! service in its environment's region, in the manifest each environment
//! actually applies.
//!
//! Terraform plans the brain's identity and address
//! (`infrastructure/terraform/tests/risk-brain-placement.tftest.hcl` plans
//! both against the stated region and the catalogue's floor of one). The
//! Cloud Run service itself is Config Connector's (ADR 0036), declared in
//! `infrastructure/gitops/envs/<env>/deepbrain.yaml`. The `gitops` suite
//! holds that manifest's instance bounds to the catalogue's, whatever they
//! are; nothing held its `location` to the region the environment's tfvars
//! state, so a manifest left in another region after a tfvars change
//! deployed the brain away from the identity, subnet and stores planned for
//! it, with every test passing.
//!
//! Read as text on purpose: the tfvars are the owner's switches and the
//! manifest is what the control plane applies, and this suite reads both
//! exactly as committed.

#![allow(clippy::unwrap_used, clippy::expect_used)]

const ENVIRONMENTS: [&str; 4] = ["dev", "test", "stage", "prod"];

/// The value of a top-level `key = "value"` assignment in a tfvars file.
/// The key is matched as the whole first token of a line that is not
/// indented: `region` must not match `secondary_region`, and must not match
/// a `region = ...` nested inside a trust zone.
fn tfvars_string(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let (name, value) = line.split_once('=')?;
            if name.starts_with(char::is_whitespace) || name.trim() != key {
                return None;
            }
            let value = value.split('#').next().unwrap_or("").trim();
            Some(value.trim_matches('"').to_string())
        })
        .collect()
}

/// Every value of `key:` at exactly `indent` spaces in a YAML document.
fn yaml_scalars(text: &str, indent: usize, key: &str) -> Vec<String> {
    let prefix = format!("{}{key}:", " ".repeat(indent));
    text.lines()
        .filter_map(|line| line.strip_prefix(&prefix))
        .filter(|rest| rest.starts_with(' ') || rest.is_empty())
        .map(|rest| rest.trim().trim_matches('\'').trim_matches('"').to_string())
        .collect()
}

/// The readers' own premise, on literals.
#[test]
fn the_readers_match_whole_keys_and_not_substrings_or_nested_ones() {
    let tfvars = "secondary_region = null\nregion           = \"us-east4\" # the one region\n  \
                  region = \"nested\"\n";
    assert_eq!(tfvars_string(tfvars, "region"), vec!["us-east4"]);
    let yaml = "spec:\n  location: us-east4\n    location: nested\n  locations: other\n";
    assert_eq!(yaml_scalars(yaml, 2, "location"), vec!["us-east4"]);
}

/// In every environment, the deep brain's manifest places one warm instance
/// in the region the environment's tfvars state.
///
/// Mutations, each restored and compared identical: change
/// `location: us-east4` to `location: europe-west2` in
/// `infrastructure/gitops/envs/dev/deepbrain.yaml` — the region assertion
/// fails naming dev; change `minInstanceCount: 1` to `0` there — the warm
/// assertion fails.
#[test]
fn every_environments_risk_brain_manifest_is_one_warm_instance_in_the_environments_region() {
    let mut regions = std::collections::BTreeSet::new();
    for environment in ENVIRONMENTS {
        let tfvars = qip_acceptance::read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        let stated = tfvars_string(&tfvars, "region");
        assert_eq!(
            stated.len(),
            1,
            "premise: {environment}'s tfvars state exactly one region: {stated:?}"
        );
        let region = &stated[0];
        assert!(
            !region.is_empty() && region != "null",
            "premise: {environment}'s region is a value: {region:?}"
        );
        regions.insert(region.clone());

        let manifest = qip_acceptance::read(&format!(
            "infrastructure/gitops/envs/{environment}/deepbrain.yaml"
        ));
        assert_eq!(
            yaml_scalars(&manifest, 0, "kind"),
            vec!["RunService"],
            "premise: {environment}'s deepbrain manifest is one Cloud Run service"
        );
        assert_eq!(
            yaml_scalars(&manifest, 2, "location"),
            vec![region.clone()],
            "{environment}'s deepbrain manifest is not placed in the region its tfvars state \
             ({region}); the identity, subnet and stores Terraform plans for it are in {region}"
        );
        assert_eq!(
            (
                yaml_scalars(&manifest, 6, "minInstanceCount"),
                yaml_scalars(&manifest, 6, "maxInstanceCount"),
            ),
            (vec!["1".to_string()], vec!["1".to_string()]),
            "{environment}'s deepbrain manifest is not exactly one warm instance: a floor of \
             zero is a brain that retires when idle and never runs again, and a second instance \
             is a second writer of the same chain"
        );
    }
    assert!(
        regions.len() > 1,
        "premise: the environments do not all state one region, so a manifest that matched is \
         matching its own environment and not a constant: {regions:?}"
    );
}

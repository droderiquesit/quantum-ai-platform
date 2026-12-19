//! The desk shipper's link, refused where it must be (R12-LEDGER-5018, decision
//! 33.473): on a deployed environment the fabric link is workload TLS or the
//! process does not start. A plaintext link to a non-loopback endpoint, an
//! unset mode and a `cas` mode with no CA settings each stop `build` rather
//! than ship records over a link nobody authenticated. `local` keeps its
//! plaintext, which is the developer's own machine.
#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_core::deployment::Deployment;

const TOKEN: &str = "fixture-token-for-the-link-test-00000000000000";

fn committed_catalogue() -> String {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../infrastructure/event-fabric/streams.local.json")
        .display()
        .to_string()
}

fn build(deployment: Deployment, url: &str, mode: Option<&str>) -> qip_core::error::Result<bool> {
    let catalogue = committed_catalogue();
    let url = url.to_string();
    let mode = mode.map(str::to_string);
    let lookup = move |name: &str| -> Option<String> {
        match name {
            "QIP_FABRIC_URL" => Some(url.clone()),
            "QIP_FABRIC_TOKEN" => Some(TOKEN.to_string()),
            "QIP_DESK_SHIP_CATALOGUE_PATH" => Some(catalogue.clone()),
            "QIP_TLS_MODE" => mode.clone(),
            _ => None,
        }
    };
    let clock: std::sync::Arc<dyn qip_core::Clock> = std::sync::Arc::new(qip_core::SystemClock);
    qip_desk_ship::build("qip-test", "desk-deep", deployment, &clock, &lookup)
        .map(|(shipper, _)| format!("{shipper:?}").contains("Shipping"))
}

/// Mutation: make `build` take `LinkSecurity::Plaintext` for every `None`
/// source regardless of deployment and the first two refusals start passing.
#[test]
fn a_deployed_shipper_with_no_workload_tls_is_refused_and_a_local_one_is_not() {
    for deployment in [Deployment::Dev, Deployment::Test, Deployment::Stage] {
        let refusal = build(deployment, "http://10.0.36.10:9200", None)
            .expect_err("a deployed shipper with no TLS mode started");
        assert!(
            refusal.message().contains("QIP_TLS_MODE") || refusal.message().contains("plaintext"),
            "the refusal does not say what to set: {}",
            refusal.message()
        );
        let explicit = build(deployment, "http://10.0.36.10:9200", Some("plaintext"))
            .expect_err("a deployed plaintext link started");
        assert!(
            explicit.message().to_lowercase().contains("plaintext")
                || explicit.message().contains("local"),
            "{}",
            explicit.message()
        );
    }
    // The premise the refusals rest on: the same configuration is accepted
    // where plaintext is the developer's own choice.
    assert!(
        build(Deployment::Local, "http://127.0.0.1:9", Some("plaintext"))
            .expect("a local plaintext link starts"),
        "premise: local plaintext starts"
    );
}

/// Mutation: let `CasSettings::from_lookup` default its pool and template and
/// the `cas` arm below starts instead of stopping.
#[test]
fn a_cas_link_with_no_certificate_authority_settings_stops_the_start() {
    let refusal = build(Deployment::Dev, "https://10.0.36.10:9200", Some("cas"))
        .expect_err("a cas link with no CA settings started");
    assert!(
        refusal.message().contains("QIP_CAS"),
        "the refusal does not name the CA settings: {}",
        refusal.message()
    );
}

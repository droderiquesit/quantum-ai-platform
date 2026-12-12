//! The deep brain's platform assembly, callable by `main` and by a test
//! (R12-GCP-8106).
//!
//! The Risk brain runs as a warm Cloud Run service producing stress analysis
//! and central policy envelopes. That claim was only ever tested against
//! `Platform::new` in `qip-kernel`, because the real assembly lived inline in
//! `main`: a test under `qip-deepbrain/tests` could build its own platform and
//! so proved the kernel a second time. [`assemble`] is the platform half of
//! that composition — the model provider, the brain registry and the trust
//! root — moved here unchanged in behaviour, so `main` and the test run the
//! same function. The central plane's configuration is built here too, from
//! the horizon policy `main` read, so the policy envelope the node sizes and
//! signs grants under is the one a test of [`assemble`] reads rather than one
//! `main` built inline beside it. Everything that reads the environment, binds a port or
//! opens storage stays in `main`; this takes resolved values.

use crate::brains;
use crate::brains::BrainRegistry;
use crate::trust::{self, KeyProvenance};
use qip_core::Context;
use qip_core::deployment::Deployment;
use qip_core::error::{Error, Result};
use qip_financial::universe::Universe;
use qip_kernel::central::{CentralConfig, HorizonPolicy};
use qip_kernel::{Platform, PlatformConfig};
use qip_observability::Telemetry;
use qip_risk::limits::LimitSet;
use std::sync::Arc;

/// Resolved inputs; nothing here is read from the environment.
pub struct Inputs {
    pub config: PlatformConfig,
    pub context: Context,
    pub telemetry: Telemetry,
    pub universe: Universe,
    pub limits: LimitSet,
    pub language_model: Arc<dyn qip_ai::language::LanguageModel>,
    /// The operator's envelope key, when the deployment provides one.
    pub envelope_key: Option<String>,
    pub deployment: Deployment,
    /// The §23.4 horizon policy the deployment states, already parsed, or
    /// `None` where it states none. Overlaid by [`central_config`]; any
    /// central plane the caller set on `config` is replaced.
    pub central_horizons: Option<HorizonPolicy>,
    /// The compliance register promotions are judged against (R12-GOV-6116),
    /// armed by the root from the committed seed. Overlaid by
    /// [`central_config`] beside the horizons.
    pub promotion_eligibility: Option<qip_kernel::central::PromotionEligibility>,
}

/// What assembly produced.
pub struct Assembled {
    pub platform: Platform,
    pub brains: BrainRegistry,
    pub provenance: KeyProvenance,
}

/// The promotion register as the deployed deep brain arms it (R12-GOV-6116,
/// decision 33.326): the seed's records for every venue and class
/// `universe` holds, plus the foundry's venue (`evolution::FOUNDRY_VENUE`).
/// Every strategy the foundry mints is declared at that venue, so a promotion
/// is a deployment there, and a register that did not ask about it would
/// admit a strategy at a venue nobody recorded.
pub fn with_foundry_venue(
    mut armed: qip_kernel::central::PromotionEligibility,
) -> qip_kernel::central::PromotionEligibility {
    let venue = crate::evolution::FOUNDRY_VENUE.to_string();
    if !armed.venues.contains(&venue) {
        armed.venues.push(venue);
        armed.venues.sort();
    }
    armed
}

/// The promotion register the deployed root arms (R12-GOV-6116, decision
/// 33.326): the committed paper seed at `seed_path`, armed for the catalogue
/// the node sizes against, and armed for the foundry's venue too.
///
/// `main.rs` calls this and nothing else. Until round 49 the root built the
/// register inline, so dropping the foundry venue there survived every test:
/// the tests armed their own copy. A test that builds through this function
/// builds what the root builds.
pub fn armed_promotion_register(
    seed_path: &str,
    universe: &Universe,
) -> Result<qip_kernel::central::PromotionEligibility> {
    Ok(with_foundry_venue(
        qip_kernel::central::PromotionEligibility::load_seed(seed_path, universe)?,
    ))
}

/// The central plane's configuration the deep brain runs under: the kernel's
/// defaults with the deployment's horizon policy overlaid.
///
/// Overlaid rather than stated in full because this node states no view on
/// the whole-book budget or the drawdown schedule, and a configuration that
/// had to restate every field to change one would drift from the default it
/// copied.
pub fn central_config(
    horizons: Option<HorizonPolicy>,
    promotion_eligibility: Option<qip_kernel::central::PromotionEligibility>,
) -> CentralConfig {
    CentralConfig {
        horizons,
        promotion_eligibility,
        ..CentralConfig::default()
    }
}

/// Build the platform as the deployed node does, and harden its trust root.
pub fn assemble(mut inputs: Inputs) -> Result<Assembled> {
    inputs.config = inputs.config.with_central(central_config(
        inputs.central_horizons.take(),
        inputs.promotion_eligibility.take(),
    ));
    let mut platform = Platform::with_model_provider(
        inputs.config,
        inputs.context,
        inputs.telemetry,
        inputs.universe,
        inputs.limits,
        inputs.language_model,
        Box::new(qip_training::serve::InTreeProvider),
    )?;
    let brains = brains::standard(platform.organisation())?;
    let provenance = trust::harden_central(
        &mut platform,
        inputs.envelope_key.as_deref(),
        inputs.deployment,
    )
    .map_err(|error| Error::invalid(format!("configuration: {}", error.message())))?;
    Ok(Assembled {
        platform,
        brains,
        provenance,
    })
}

impl std::fmt::Debug for Inputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The envelope key is deliberately not printed.
        f.debug_struct("Inputs")
            .field("deployment", &self.deployment)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Assembled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Assembled")
            .field("provenance", &self.provenance)
            .finish_non_exhaustive()
    }
}

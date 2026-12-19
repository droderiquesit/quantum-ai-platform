//! The breadth plane: the Market Factory, event markets and physical
//! commerce, installed from one deployment plan and run inside the cycle
//! (R12-EXEC-5080/-5081, R12-COVERAGE-5107, R12-EVENT-5082 to -5089,
//! R12-COMMERCE-5090 to -5097).
//!
//! All three were libraries nothing called. A composition root now reads a
//! [`BreadthPlan`] and hands it to [`Platform::install_breadth`]; from then
//! on DISCOVER polls the event and commerce sources and SIMULATE prices,
//! paper-trades, and runs the Market Factory's validity monitor, each
//! journaling what it did to the hash-chained event log in the same pass.
//!
//! # Off unless a plan says otherwise
//!
//! A platform with no plan installed runs exactly as before: every hook
//! below returns at its first line. A plan section that cannot be honoured
//! — a source other than the synthetic ones, a permission that does not
//! parse, a market the register does not admit, a broker that offers no
//! listing venue — refuses the whole installation naming the section, so a
//! deployment that asked for breadth and got half of it stops at start-up.
//!
//! # Nothing is created without an admission
//!
//! Every market and instrument the plane brings into existence rests on the
//! three-authority register of `qip_execution_engine::creation` — venue,
//! product and jurisdiction — read from the plan through the same
//! [`crate::market_factory_stage::register`] for both sections that create
//! one. The Market Factory consumes an admission per step; the event plane's
//! own market and each of its outcome instruments need one for `create`
//! before the synthetic venue that holds them is built, and the admissions
//! are journaled with their references (R12-COVERAGE-5107). Until
//! 2026-10-24 the event plane built its venue, and so its market and three
//! instruments, with no admission of any kind. The plane then holds the same
//! register and asks it again at every listing (`list`) and every paper
//! quote (`seed`), and [`Platform::revise_event_market_permissions`] — which
//! the deep brain's permission watch calls beside the factory's — replaces
//! it, so a revocation withdraws the market at the next pass.
//!
//! # Paper, by structure
//!
//! The Market Factory lists only through the desk broker's listing venue,
//! which only the simulated broker offers. Event and commerce positions live
//! in their planes' own paper books; nothing here reaches the order manager,
//! capital, or sizing. Both sources are synthetic and research-only, and
//! their records say so.

use std::collections::BTreeMap;

use qip_contracts::VenueId;
use qip_core::error::{Error, Result};
use qip_core::{Duration, Timestamp};
use qip_events::{EventBody, Topic};
use qip_execution_engine::creation::{
    CreationAction, CreationAdmission, CreationPermissions, CreationRequest,
};
use qip_execution_engine::market_creation::PricingRule;
use qip_prediction::access::{AccessBook, EntityRecord, Jurisdiction, VenuePolicy};
use qip_prediction::{
    DEMO_MARKET_ID, DEMO_OUTCOME_INSTRUMENTS, OracleIdentity, OracleKind, SyntheticPredictionVenue,
    SyntheticVenueConfig,
};
use serde::{Deserialize, Serialize};

use crate::commerce_research::{CommercePlan, CommerceResearch, SyntheticCommerceFeed};
use crate::cycle::StageOutcome;
use crate::event_markets::EventMarketPlane;
use crate::market_factory_stage::{FactoryPlan, FactoryStage, PermissionEntry, register};
use crate::platform::Platform;
use qip_observability::metrics::labels;

/// Creation permission-register revisions, by `outcome`: `applied` or
/// `revoked_all` (the fail-closed answer to an unreadable register) for the
/// Market Factory, `applied_events` or `revoked_all_events` for the event
/// plane.
pub const MARKET_PERMISSIONS_REVISED: &str = "qip_market_permissions_revised_total";

/// The only source name this build can open for either plane.
pub const SYNTHETIC_SOURCE: &str = "synthetic";

/// The event-markets section of a breadth plan.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventMarketPlan {
    /// `synthetic` is the only source this build can open.
    pub source: String,
    /// The entity paper orders are admitted for.
    pub entity: String,
    /// Venue policies for the access book. Empty refuses every order.
    #[serde(default)]
    pub policies: Vec<VenuePolicy>,
    /// Entity records for the access book. Empty refuses every order.
    #[serde(default)]
    pub entities: BTreeMap<String, EntityRecord>,
    /// The jurisdiction the plane's own market and its outcome instruments
    /// are created in, matched exactly against `permissions`. Defaulted only
    /// so a section that omits it parses and is then refused at
    /// installation with the reason, rather than failing to parse: an empty
    /// jurisdiction matches no recorded permission.
    #[serde(default)]
    pub jurisdiction: String,
    /// The creation register for the plane's own market and each outcome
    /// instrument: the same entries, and the same three authorities, the
    /// Market Factory's section records. Each instrument needs `create` from
    /// the venue, the product rules and the jurisdiction to be built, `list`
    /// to be taken in when the venue lists it, and `seed` for a paper quote
    /// to rest on it. Empty refuses the section (R12-COVERAGE-5107).
    #[serde(default)]
    pub permissions: Vec<PermissionEntry>,
}

/// One instrument of the event plane's own market admitted for creation, as
/// the event log holds it: on whose word the market and each instrument the
/// synthetic venue quotes came to exist.
///
/// Journaled because an admission that gated the install and was then
/// dropped would leave the log unable to say why a market exists — the
/// Market Factory's records carry their approvals for the same reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventMarketCreationAdmitted {
    pub venue: String,
    pub product: String,
    pub jurisdiction: String,
    /// `authority: reference`, one per authority, in authority order.
    pub approvals: Vec<String>,
}

impl EventMarketCreationAdmitted {
    fn from_admission(admission: &CreationAdmission) -> Self {
        let request = admission.request();
        Self {
            venue: request.venue.clone(),
            product: request.product.clone(),
            jurisdiction: request.jurisdiction.clone(),
            approvals: admission
                .references()
                .iter()
                .map(|(authority, reference)| format!("{}: {reference}", authority.as_str()))
                .collect(),
        }
    }
}

impl EventBody for EventMarketCreationAdmitted {
    /// A governed product decision with its approval references, like the
    /// Market Factory's: only this platform has it.
    const TOPIC: Topic = Topic::ComplianceEvaluated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!(
            "event-market-creation:{}:{}",
            self.venue, self.product
        ))
    }
}

/// What a deployment asks the breadth plane to run. Every section optional.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BreadthPlan {
    #[serde(default)]
    pub market_factory: Option<FactoryPlan>,
    #[serde(default)]
    pub event_markets: Option<EventMarketPlan>,
    #[serde(default)]
    pub commerce: Option<CommercePlan>,
}

impl BreadthPlan {
    /// Parse a plan, refusing unknown fields: a misspelt section is a
    /// section silently not run.
    pub fn from_json(text: &str) -> Result<Self> {
        serde_json::from_str(text).map_err(|error| {
            Error::invalid(format!(
                "configuration: the breadth plan does not parse: {error}"
            ))
        })
    }

    pub fn is_empty(&self) -> bool {
        self.market_factory.is_none() && self.event_markets.is_none() && self.commerce.is_none()
    }
}

/// What each plane holds once installed. Empty on every platform until a
/// plan is installed.
#[derive(Debug, Default)]
pub struct BreadthPlane {
    factory: Option<FactoryStage>,
    events: Option<EventMarketPlane>,
    pub(crate) commerce: Option<CommerceResearch>,
    /// A Market Factory section held back because the book could not yet
    /// be measured when the plan was installed (R12-EXEC-5081, owner
    /// decision 33.286), with the access book its event-contract markets
    /// are checked against. Taken, never retried, the first time it is
    /// offered to a measured book: see
    /// [`Platform::install_deferred_market_factory`].
    deferred_factory: Option<(FactoryPlan, Option<AccessBook>)>,
}

impl BreadthPlane {
    pub fn is_idle(&self) -> bool {
        self.factory.is_none()
            && self.events.is_none()
            && self.commerce.is_none()
            && self.deferred_factory.is_none()
    }
}

/// The oracle the synthetic event venue's reports are judged against: an
/// optimistic oracle, challengeable for two hours, whose report is refused
/// below nine-tenths confidence.
fn synthetic_oracle() -> Result<OracleIdentity> {
    OracleIdentity::new(
        "synthetic-prediction-oracle",
        OracleKind::Optimistic,
        Duration::from_hours(2),
        0.9,
    )
}

/// The refusal of a factory section on a desk whose broker lists nowhere.
const NO_LISTING_VENUE: &str = "configuration: the breadth plan asks for a market factory and \
     the desk broker offers no listing venue; markets are created on the simulated venue only";

/// Refuse a factory section holding an event-contract market its plan's
/// access book does not permit creating from its jurisdiction
/// (R12-EVENT-5087).
fn admit_event_contracts(section: &FactoryPlan, access: Option<&AccessBook>) -> Result<()> {
    for market in section
        .markets
        .iter()
        .filter(|market| market.event_contract)
    {
        let book = access.ok_or_else(|| {
            Error::invalid(format!(
                "configuration: market {} is an event contract and the plan has no \
                 event-markets section, so no access book could permit its creation",
                market.product
            ))
        })?;
        book.admit_event_creation(
            &VenueId::new(market.venue.as_str()),
            &Jurisdiction::new(&market.jurisdiction)?,
        )
        .map_err(|error| {
            Error::invalid(format!(
                "configuration: event market {} refused: {}",
                market.product,
                error.message()
            ))
        })?;
    }
    Ok(())
}

/// The access book an event-markets section describes. Empty refuses
/// every paper order, and the creation of every Market Factory market
/// flagged `event_contract` (R12-EVENT-5087), which it gates by venue and
/// jurisdiction.
///
/// It does not gate the event plane's own market. This said an empty book
/// refused "every creation" until 2026-10-24, while the plane's market and
/// its three outcome instruments were built with no admission at all. Those
/// are admitted by the section's `permissions` register, in
/// [`admit_event_market`], and by nothing in this book.
fn access_book(section: &EventMarketPlan) -> AccessBook {
    let mut access = AccessBook::new();
    for policy in &section.policies {
        access.set_policy(policy.clone());
    }
    for (id, record) in &section.entities {
        access.set_entity(id, record.clone());
    }
    access
}

/// The kill-switch scope a Market Factory ladder is admitted under, so an
/// operator can halt market making without halting the desk.
pub const MARKET_FACTORY_SCOPE: &str = "market-factory";

/// Admit the event plane's own market and every outcome instrument its
/// venue quotes for `create` at `venue` in the section's jurisdiction, from
/// the section's register — or refuse, naming every instrument refused.
///
/// Called before the synthetic venue is built, because building it is what
/// brings [`DEMO_MARKET_ID`] and its instruments into existence; the ids
/// are read from `qip_prediction`'s constants, which are the ones the venue
/// builds them from. Every instrument is asked about before any refusal is
/// returned, as `CreationPermissions::admit` names every missing authority:
/// a refusal that named the first would make four admissions a sequence of
/// four refusals.
fn admit_event_market(
    section: &EventMarketPlan,
    permissions: &CreationPermissions,
    venue: &VenueId,
) -> Result<Vec<EventMarketCreationAdmitted>> {
    let mut admitted = Vec::new();
    let mut refused = Vec::new();
    for product in std::iter::once(DEMO_MARKET_ID).chain(DEMO_OUTCOME_INSTRUMENTS) {
        let request = CreationRequest::new(
            CreationAction::Create,
            venue.as_str(),
            product,
            section.jurisdiction.as_str(),
        );
        match permissions.admit(&request) {
            Ok(admission) => admitted.push(EventMarketCreationAdmitted::from_admission(&admission)),
            Err(error) => refused.push(format!("{product}: {}", error.message())),
        }
    }
    if !refused.is_empty() {
        return Err(Error::denied(format!(
            "configuration: the event-markets section's market {DEMO_MARKET_ID} and its outcome \
             instruments may be created at {venue} only under a recorded venue, product and \
             jurisdiction permission to create each, and {} of {} are not admitted in \
             jurisdiction `{}`; record them under the section's `permissions`. No venue, market \
             or instrument was created: {}",
            refused.len(),
            refused.len() + admitted.len(),
            section.jurisdiction,
            refused.join("; ")
        )));
    }
    Ok(admitted)
}

/// The event plane a section describes, the admissions its market was
/// created under, and its banner line. Builds nothing the platform shares:
/// the venue is in-memory and synthetic, so a refusal here or later leaves
/// nothing behind once the value is dropped.
fn open_event_plane(
    section: &EventMarketPlan,
    access: AccessBook,
    seed: u64,
    now: Timestamp,
) -> Result<(EventMarketPlane, Vec<EventMarketCreationAdmitted>, String)> {
    if section.source != SYNTHETIC_SOURCE {
        return Err(refuse_source("event-market", &section.source));
    }
    let config = SyntheticVenueConfig::demo(seed)?;
    let permissions = event_register(&section.permissions)?;
    let admitted = admit_event_market(section, &permissions, &config.venue)?;
    let venue = SyntheticPredictionVenue::new(config, now)?;
    let plane = EventMarketPlane::open(
        Box::new(venue),
        None,
        access,
        section.entity.clone(),
        synthetic_oracle()?,
        permissions,
        section.jurisdiction.clone(),
    )?;
    let line = format!(
        "event markets from {} ({}, research only): {} instrument(s) admitted for creation in {}; \
         paper orders admitted for {} through {} venue polic(ies)",
        plane.source().name,
        plane.posture().as_str(),
        admitted.len(),
        section.jurisdiction,
        section.entity,
        section.policies.len()
    );
    Ok((plane, admitted, line))
}

/// The event-markets section's creation register, refused whole naming the
/// section when an entry does not parse.
fn event_register(entries: &[PermissionEntry]) -> Result<CreationPermissions> {
    register(entries).map_err(|error| {
        Error::invalid(format!(
            "configuration: the event-markets section's permissions do not parse: {}",
            error.message()
        ))
    })
}

fn refuse_source(section: &str, source: &str) -> Error {
    Error::invalid(format!(
        "configuration: the breadth plan's {section} source is `{source}`, and only \
         `{SYNTHETIC_SOURCE}` can be opened in this build: no real {section} source has a \
         licensing evaluation, and one is refused before it is polled"
    ))
}

impl Platform {
    /// Install a breadth plan, refusing it whole if any section cannot be
    /// honoured. Returns one line per installed section, for the banner.
    pub fn install_breadth(&mut self, plan: &BreadthPlan, now: Timestamp) -> Result<Vec<String>> {
        if !self.breadth.is_idle() {
            return Err(Error::invalid(
                "a breadth plan is already installed; a second would run beside the first",
            ));
        }
        let seed = self.config().seed;
        let access = plan.event_markets.as_ref().map(access_book);
        // The event and commerce planes are built first. Both are in-memory
        // planes over synthetic sources, so a refusal in either — a source
        // with no licensing evaluation, a market its register does not
        // admit — returns before anything the platform shares has been
        // touched. The factory goes last because it is the one section that
        // writes to a venue the platform shares: it lists and seeds on the
        // desk broker's simulated venue. Until 2026-10-24 it went first, so
        // an event section refused after it left the factory's books resting
        // on that venue for a plan the caller was told was refused.
        let events = match &plan.event_markets {
            Some(section) => Some(open_event_plane(
                section,
                access.clone().unwrap_or_default(),
                seed,
                now,
            )?),
            None => None,
        };
        let commerce = match &plan.commerce {
            Some(section) => {
                if section.source != SYNTHETIC_SOURCE {
                    return Err(refuse_source("commerce", &section.source));
                }
                let mut research = CommerceResearch::open(
                    Box::new(SyntheticCommerceFeed::new(seed, now)),
                    None,
                    section.clone(),
                )?;
                // The ledger the previous process journalled, before this
                // plane issues a unit id (R12-COMMERCE-5096).
                self.resume_commerce_ledger(&mut research)?;
                let line = format!(
                    "commerce research from {} ({}, research only): purchases through account {} \
                     under a ceiling of {}",
                    research.source().name,
                    research.posture().as_str(),
                    section.account.id,
                    section.total_ceiling
                );
                Some((research, line))
            }
            None => None,
        };
        let factory = match &plan.market_factory {
            Some(section) => {
                // R12-RISK-3022: the ladders' limit check is routed as a
                // deterministic decision first, minted here so this function
                // stays a root of the kernel walks that read the pre-trade
                // path (qip-acceptance order_route_risk_gate).
                let gate = self.determine_pretrade(MARKET_FACTORY_SCOPE)?.gate();
                Some(self.build_market_factory(&gate, section, access.as_ref(), now)?)
            }
            None => None,
        };
        // Banner lines in the plan's own section order, whatever order the
        // sections were built in.
        let mut lines = Vec::new();
        let factory = factory.map(|(stage, line)| {
            lines.push(line);
            stage
        });
        let (events, created) = match events {
            Some((plane, created, line)) => {
                lines.push(line);
                (Some(plane), created)
            }
            None => (None, Vec::new()),
        };
        let commerce = commerce.map(|(research, line)| {
            lines.push(line);
            research
        });
        self.breadth = BreadthPlane {
            factory,
            events,
            commerce,
            deferred_factory: None,
        };
        // Every creation reaches the log before anything else runs, so a
        // market exists only with the record of what admitted it: the event
        // plane's admissions, then the factory's installation steps.
        for admission in created {
            self.journal_record(admission, "kernel/event-markets", now)?;
        }
        let records = self
            .breadth
            .factory
            .as_mut()
            .map(FactoryStage::drain)
            .unwrap_or_default();
        for record in records {
            self.journal_record(record, "kernel/market-factory", now)?;
        }
        Ok(lines)
    }

    /// Build the Market Factory from a plan's section: every event-contract
    /// market's access check, the desk's limit check over each ladder, and
    /// create, list and seed on the simulated venue. Shared by
    /// [`Self::install_breadth`] and [`Self::install_market_factory`], so a
    /// factory installed late goes through every check one installed at
    /// start-up does.
    fn build_market_factory(
        &mut self,
        gate: &qip_risk::gate::DeterministicGate,
        section: &FactoryPlan,
        access: Option<&AccessBook>,
        now: Timestamp,
    ) -> Result<(FactoryStage, String)> {
        // R12-EVENT-5087: an event market is created only where the
        // access book permits creation from its jurisdiction, and
        // the check comes before the factory touches the venue.
        admit_event_contracts(section, access)?;
        // R12-RISK-4093: a seeded ladder is orders at a venue, so each
        // is measured against the desk's limits over the book as it
        // stands — working orders included — before it rests, by the
        // same order manager every desk order passes through. Taken
        // before the venue is borrowed, because the book is the
        // platform's and the venue is the broker's.
        // R12-RISK-3022: the ladders' limit check runs under the gate its
        // caller minted from a deterministic routing; `admit_ladder` will
        // not run it without one.
        let risk_state = self.risk_state();
        let orders = &mut self.orders;
        let autonomy = &self.autonomy;
        let mut ladders = |product: &str, venue: &str, rule: &PricingRule| {
            orders.admit_ladder(
                gate,
                product,
                venue,
                rule,
                MARKET_FACTORY_SCOPE,
                autonomy,
                &risk_state,
                now,
            )
        };
        let venue = self
            .broker
            .listing_venue()
            .ok_or_else(|| Error::denied(NO_LISTING_VENUE))?;
        let stage = FactoryStage::install(section, venue, &mut ladders, now).map_err(|error| {
            Error::invalid(format!(
                "configuration: the market factory refused the plan: {}",
                error.message()
            ))
        })?;
        let line = format!(
            "market factory at {}: {} market(s) created, listed and seeded",
            stage.factory().venue(),
            stage.factory().markets().count()
        );
        Ok((stage, line))
    }

    /// Whether the book cannot yet be measured: any of the three tail
    /// figures the shipped limit set reads is filed unevaluated, because the
    /// book holds fewer than two returns (owner decision 33.286). A Market
    /// Factory's ladders are refused on such a book, so a deep brain defers
    /// the factory rather than stop at start-up (R12-EXEC-5081).
    pub fn tail_risk_unmeasured(&self) -> bool {
        let state = self.risk_state();
        [
            qip_risk::limits::VALUE_AT_RISK_FIGURE,
            qip_risk::limits::EXPECTED_SHORTFALL_FIGURE,
            qip_risk::limits::VOLATILITY_FIGURE,
        ]
        .iter()
        .any(|figure| state.unevaluated.contains_key(*figure))
    }

    /// Install a breadth plan as [`Self::install_breadth`] does, except that
    /// a Market Factory section offered to a book whose tail figures cannot
    /// yet be measured is held back rather than refused (R12-EXEC-5081,
    /// owner decision 33.286). The deep brain installs its plan before its
    /// first cycle, when the book holds no returns, and the shipped limit
    /// set refuses every ladder on such a book; through `install_breadth`
    /// the committed plan therefore stopped the process at start-up, and no
    /// deployment could run a factory at all.
    ///
    /// Only that one condition defers. Every other refusal of the plan,
    /// factory included, still refuses it here: a factory that would be
    /// refused for any reason but an unmeasured book is not deferred into a
    /// refusal nobody is waiting for. The other sections install now, and
    /// the factory is offered to the book by
    /// [`Self::install_deferred_market_factory`] once a cycle has measured
    /// it. Nothing is listed, seeded or journaled for the factory until then.
    pub fn install_breadth_deferring_factory(
        &mut self,
        plan: &BreadthPlan,
        now: Timestamp,
    ) -> Result<Vec<String>> {
        let Some(section) = plan
            .market_factory
            .as_ref()
            .filter(|_| self.tail_risk_unmeasured())
        else {
            return self.install_breadth(plan, now);
        };
        if !self.breadth.is_idle() {
            return Err(Error::invalid(
                "a breadth plan is already installed; a second would run beside the first",
            ));
        }
        // Everything the book does not decide is decided now, so a section
        // that would be refused for another reason is refused at start-up
        // and never waits for a measurement.
        let access = plan.event_markets.as_ref().map(access_book);
        admit_event_contracts(section, access.as_ref())?;
        FactoryStage::precheck(section).map_err(|error| {
            Error::invalid(format!(
                "configuration: the market factory refused the plan: {}",
                error.message()
            ))
        })?;
        if self.broker.listing_venue().is_none() {
            return Err(Error::denied(NO_LISTING_VENUE));
        }
        let mut rest = plan.clone();
        rest.market_factory = None;
        let mut lines = if rest.is_empty() {
            Vec::new()
        } else {
            self.install_breadth(&rest, now)?
        };
        lines.insert(
            0,
            format!(
                "market factory deferred: {} market(s) wait for a measured book (owner decision \
                 33.286); offered to the first cycle whose tail figures are evaluated",
                section.markets.len()
            ),
        );
        self.breadth.deferred_factory = Some((section.clone(), access));
        Ok(lines)
    }

    /// Whether a Market Factory section is held back waiting for a measured
    /// book.
    pub fn market_factory_deferred(&self) -> bool {
        self.breadth.deferred_factory.is_some()
    }

    /// Offer a deferred Market Factory section to the book.
    ///
    /// `Ok(None)` when nothing is deferred, or the book still cannot be
    /// measured, in which case the section stays held. Otherwise the section
    /// is taken and goes through every check [`Self::install_breadth`]
    /// applies — event access, the desk's limits over each ladder, the
    /// listing venue — and its steps are journaled the same way;
    /// `Ok(Some(line))` names what was created.
    ///
    /// A refusal is final for this process: the section is not held again,
    /// so it is reported once rather than retried every cycle, and nothing
    /// is installed — [`FactoryStage::install`] takes back every book it
    /// listed before it refuses. The deep brain names the refusal on the
    /// cycle line; a restart is the way to offer the plan again.
    ///
    /// `permissions` is the register as it stands now, re-read by the
    /// caller, and replaces the one the section was deferred with: a
    /// permission withdrawn while the factory waited is one no market is
    /// created, listed or seeded under. The markets are the deferred
    /// section's, because adding a market is a decision made at start-up.
    pub fn install_deferred_market_factory(
        &mut self,
        permissions: &[PermissionEntry],
        now: Timestamp,
    ) -> Result<Option<String>> {
        if self.breadth.deferred_factory.is_none() || self.tail_risk_unmeasured() {
            return Ok(None);
        }
        let Some((mut section, access)) = self.breadth.deferred_factory.take() else {
            return Ok(None);
        };
        section.permissions = permissions.to_vec();
        // R12-RISK-3022, minted here for the reason `install_breadth` mints
        // its own: the function deciding is a root of the kernel walks.
        let gate = self.determine_pretrade(MARKET_FACTORY_SCOPE)?.gate();
        let (stage, line) = self
            .build_market_factory(&gate, &section, access.as_ref(), now)
            .map_err(|error| {
                Error::invalid(format!(
                    "the deferred market factory was refused and will not be offered again by \
                     this process: {}",
                    error.message()
                ))
            })?;
        self.breadth.factory = Some(stage);
        let records = self
            .breadth
            .factory
            .as_mut()
            .map(FactoryStage::drain)
            .unwrap_or_default();
        for record in records {
            self.journal_record(record, "kernel/market-factory", now)?;
        }
        Ok(Some(line))
    }

    /// The book the desk's simulated venue rests for `object_id`, as the
    /// Market Factory listed it — `None` when nothing is listed there or the
    /// broker is not one a factory may list on. A copy, so nothing reaches
    /// the venue through it. Without it no caller could see whether a market
    /// the factory journaled as seeded was ever put on the venue, and a test
    /// of seeding that read the factory's own record passed with the venue
    /// holding nothing (R12-EXEC-5080). `&mut self` only because the broker
    /// exposes its listing venue mutably.
    pub fn listed_book(&mut self, object_id: &str) -> Option<qip_market::book::OrderBook> {
        self.broker
            .listing_venue()
            .and_then(|venue| venue.listed_book(object_id).cloned())
    }

    /// Route the fills of an accepted order on a created product to the
    /// Market Factory that created it (R12-EXEC-5080 slice 3, R12-EXEC-1169).
    ///
    /// A buy lifts the market's ask side, so each of its fills debits the
    /// product's inventory by the quantity filled; a sell hits the bids and
    /// debits nothing, because inventory is only ever debited. A product no
    /// factory created is not routed at all. A fill the factory refuses, one
    /// past the inventory it held, is a break the factory has already
    /// journaled, and it is said on the cycle here as well: the fill happened
    /// at the venue and stays booked, so the refusal cannot undo it, only name
    /// it.
    pub(crate) fn route_created_product_fills(
        &mut self,
        fills: &[qip_execution_engine::order::Fill],
        object_id: &str,
        side: qip_execution_engine::order::Side,
        now: Timestamp,
    ) {
        if !matches!(side, qip_execution_engine::order::Side::Buy) || fills.is_empty() {
            return;
        }
        let Some(stage) = self.breadth.factory.as_mut() else {
            return;
        };
        if stage.factory().market(object_id).is_none() {
            return;
        }
        let Some(venue) = self.broker.listing_venue() else {
            self.note_capture_problem(format!(
                "{object_id} is a created product and the desk's venue lists no books, so its \
                 fills could not be settled against the market's inventory"
            ));
            return;
        };
        let mut unsettled = Vec::new();
        for fill in fills {
            if let Err(error) = stage.settle_fill(object_id, fill.quantity, venue, now) {
                unsettled.push(format!(
                    "a fill of {} on the created product {object_id} was not settled against \
                     its inventory: {}",
                    fill.quantity,
                    error.message()
                ));
            }
        }
        for problem in unsettled {
            self.note_capture_problem(problem);
        }
        let records = self
            .breadth
            .factory
            .as_mut()
            .map(crate::market_factory_stage::FactoryStage::drain)
            .unwrap_or_default();
        for record in records {
            if let Err(error) = self.journal_record(record, "kernel/market-factory", now) {
                self.note_capture_problem(format!(
                    "a market-factory record was computed and not journalled: {}",
                    error.message()
                ));
            }
        }
    }

    /// The Market Factory, when a plan installed one.
    pub fn market_factory(&self) -> Option<&FactoryStage> {
        self.breadth.factory.as_ref()
    }

    /// The Market Factory, for an operator replacing its permission register.
    pub fn market_factory_mut(&mut self) -> Option<&mut FactoryStage> {
        self.breadth.factory.as_mut()
    }

    /// Replace the Market Factory's permission register with `entries`, as
    /// the deep brain does each cycle from its plan file (R12-EXEC-5081).
    ///
    /// The next SIMULATE review judges every live market against the new
    /// register, and one whose create, list or seed permission is gone is
    /// flagged and withdrawn. That is the only path from an operator's
    /// revocation to a withdrawn market; before it the register was fixed
    /// at install. Refuses with no factory installed, and refuses a
    /// register that does not parse, leaving the old one in place, so the
    /// caller decides how to fail; the deep brain revokes everything.
    /// Returns the number of entries applied.
    pub fn revise_market_permissions(
        &mut self,
        entries: &[crate::market_factory_stage::PermissionEntry],
    ) -> Result<usize> {
        let register = crate::market_factory_stage::register(entries)?;
        let stage = self.breadth.factory.as_mut().ok_or_else(|| {
            Error::invalid("no market factory is installed, so there is no register to revise")
        })?;
        stage.set_permissions(register);
        self.telemetry
            .metrics
            .count(MARKET_PERMISSIONS_REVISED, labels([("outcome", "applied")]));
        Ok(entries.len())
    }

    /// Revoke every Market Factory permission. Every live market lapses and
    /// is withdrawn at the next review. This is the fail-closed answer to a
    /// register nobody can read. A no-op without a factory.
    pub fn revoke_market_permissions(&mut self) {
        if let Some(stage) = self.breadth.factory.as_mut() {
            stage.set_permissions(qip_execution_engine::creation::CreationPermissions::new());
            self.telemetry.metrics.count(
                MARKET_PERMISSIONS_REVISED,
                labels([("outcome", "revoked_all")]),
            );
        }
    }

    /// Replace the event plane's creation register with `entries`, as the
    /// deep brain does each cycle from its plan file (R12-COVERAGE-5107).
    ///
    /// The next DISCOVER or SIMULATE pass withdraws every event market whose
    /// `create` or `list` permission is gone and rests no quote without
    /// `seed`. Until 2026-10-24 the register was read once, at install, for
    /// `create` alone, and nothing an operator revoked reached a running
    /// plane. Refuses with no event plane installed, and refuses a register
    /// that does not parse, leaving the old one in place; the deep brain
    /// then revokes everything. Returns the number of entries applied.
    pub fn revise_event_market_permissions(
        &mut self,
        entries: &[PermissionEntry],
    ) -> Result<usize> {
        let register = event_register(entries)?;
        let plane = self.breadth.events.as_mut().ok_or_else(|| {
            Error::invalid("no event-market plane is installed, so there is no register to revise")
        })?;
        plane.set_creation_permissions(register);
        self.telemetry.metrics.count(
            MARKET_PERMISSIONS_REVISED,
            labels([("outcome", "applied_events")]),
        );
        Ok(entries.len())
    }

    /// Revoke every event-plane creation permission: every event market is
    /// withdrawn at the next pass. The fail-closed answer to a register
    /// nobody can read. A no-op without an event plane.
    pub fn revoke_event_market_permissions(&mut self) {
        if let Some(plane) = self.breadth.events.as_mut() {
            plane.set_creation_permissions(CreationPermissions::new());
            self.telemetry.metrics.count(
                MARKET_PERMISSIONS_REVISED,
                labels([("outcome", "revoked_all_events")]),
            );
        }
    }

    /// The event-market plane, when a plan installed one.
    pub fn event_markets(&self) -> Option<&EventMarketPlane> {
        self.breadth.events.as_ref()
    }

    /// The event-market plane, for an operator replacing its access book.
    pub fn event_markets_mut(&mut self) -> Option<&mut EventMarketPlane> {
        self.breadth.events.as_mut()
    }

    /// The commerce research plane, when a plan installed one.
    pub fn commerce_research(&self) -> Option<&CommerceResearch> {
        self.breadth.commerce.as_ref()
    }

    /// DISCOVER's breadth half: poll the event and commerce sources.
    pub(crate) fn breadth_discover(&mut self, now: Timestamp, outcome: &mut StageOutcome) {
        if self.breadth.is_idle() {
            return;
        }
        if let Some(plane) = self.breadth.events.as_mut() {
            match plane.discover(now) {
                Ok(found) => {
                    outcome.produced += found.opportunities.len();
                    outcome.detail.push_str(&format!(
                        "; event markets: {} listed, {} book(s), {} set arbitrage(s)",
                        found.listed.len(),
                        found.books,
                        found.opportunities.len()
                    ));
                    outcome.problems.extend(found.problems.iter().cloned());
                    self.journal_breadth(found, "kernel/event-markets", now, outcome);
                }
                Err(error) => outcome
                    .problems
                    .push(format!("event markets: {}", error.message())),
            }
        }
        if let Some(research) = self.breadth.commerce.as_mut() {
            match research.discover(now) {
                Ok(found) => {
                    outcome.produced += found.candidates.len();
                    outcome.detail.push_str(&format!(
                        "; commerce: {} observation(s), {} candidate(s), {} counterfeit",
                        found.observations,
                        found.candidates.len(),
                        found.counterfeit.len()
                    ));
                    outcome.problems.extend(found.problems.iter().cloned());
                    self.journal_breadth(
                        found,
                        crate::commerce_ledger_journal::COMMERCE_ORIGIN,
                        now,
                        outcome,
                    );
                }
                Err(error) => outcome
                    .problems
                    .push(format!("commerce: {}", error.message())),
            }
        }
    }

    /// SIMULATE's breadth half: price and paper-trade event markets, run the
    /// commerce pipeline, and review every created market's validity.
    pub(crate) fn breadth_simulate(&mut self, now: Timestamp, outcome: &mut StageOutcome) {
        if self.breadth.is_idle() {
            return;
        }
        if let Some(plane) = self.breadth.events.as_mut() {
            match plane.simulate(now) {
                Ok(run) => {
                    outcome.produced += run.valuations.len();
                    outcome.detail.push_str(&format!(
                        "; event markets: {} priced, {} paper fill(s), {} quote(s), {} refused",
                        run.valuations.len(),
                        run.fills.len(),
                        run.quotes.len(),
                        run.refusals.len()
                    ));
                    outcome.problems.extend(run.problems.iter().cloned());
                    self.journal_breadth(run, "kernel/event-markets", now, outcome);
                }
                Err(error) => outcome
                    .problems
                    .push(format!("event markets: {}", error.message())),
            }
        }
        if let Some(research) = self.breadth.commerce.as_mut() {
            match research.simulate(now) {
                Ok(run) => {
                    outcome.produced += run.assessed.len();
                    outcome.detail.push_str(&format!(
                        "; commerce: {} assessed, {} purchase(s), {} listed, {} sold",
                        run.assessed.len(),
                        run.purchases.len(),
                        run.listed.len(),
                        run.sold.len()
                    ));
                    outcome.problems.extend(run.problems.iter().cloned());
                    self.journal_breadth(
                        run,
                        crate::commerce_ledger_journal::COMMERCE_ORIGIN,
                        now,
                        outcome,
                    );
                }
                Err(error) => outcome
                    .problems
                    .push(format!("commerce: {}", error.message())),
            }
            // Whatever the pass moved, booked at the desk ledger, including
            // the receipts of a pass that then failed: those units are in the
            // commerce ledger either way (R12-COMMERCE-5096).
            let moves = self
                .breadth
                .commerce
                .as_mut()
                .map(crate::commerce_research::CommerceResearch::take_inventory_moves)
                .unwrap_or_default();
            // Journalled before the movements are queued, so the ledger a
            // restart resumes is never behind the movements it re-queues.
            outcome.problems.extend(self.journal_commerce_ledger(now));
            let problems = self.queue_inventory_moves(moves, now);
            outcome.problems.extend(problems);
        }
        if self.breadth.factory.is_some() {
            let marks = self
                .breadth
                .factory
                .as_ref()
                .map(|stage| stage.marks(self.price_history()))
                .unwrap_or_default();
            let reviewed = match (self.broker.listing_venue(), self.breadth.factory.as_mut()) {
                (Some(venue), Some(stage)) => stage.review(&marks, venue, now),
                _ => Err(Error::denied(
                    "the desk broker no longer offers a listing venue, so no created market \
                     could be reviewed",
                )),
            };
            match reviewed {
                Ok(findings) => {
                    outcome.detail.push_str(&format!(
                        "; market factory: {} market(s) withdrawn",
                        findings.len()
                    ));
                }
                Err(error) => outcome
                    .problems
                    .push(format!("market factory: {}", error.message())),
            }
            let records = self
                .breadth
                .factory
                .as_mut()
                .map(FactoryStage::drain)
                .unwrap_or_default();
            for record in records {
                self.journal_breadth(record, "kernel/market-factory", now, outcome);
            }
        }
    }

    fn journal_breadth<B: EventBody>(
        &mut self,
        body: B,
        origin: &str,
        now: Timestamp,
        outcome: &mut StageOutcome,
    ) {
        if let Err(error) = self.journal_record(body, origin, now) {
            outcome.problems.push(format!(
                "{origin}: a record was computed and not journalled: {}",
                error.message()
            ));
        }
    }
}

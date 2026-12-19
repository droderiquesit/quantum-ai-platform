//! The Market Factory in the cycle (R12-EXEC-5080, -5081; R12-COVERAGE-5107).
//!
//! `qip_execution_engine::market_creation::MarketFactory` creates, lists and
//! seeds a market on the simulated venue and withdraws one that stops being
//! valid. This module is where a deployment's plan reaches it: the plan's
//! permissions are recorded into the three-authority register, each planned
//! market is taken through create, list and seed under its own admission at
//! installation, and the validity monitor runs every SIMULATE stage against
//! the platform's own latest marks. Every step the factory takes is journaled
//! to the event log as a [`MarketFactoryRecorded`] record, drained from the
//! factory in the same call that took it.
//!
//! # Paper only
//!
//! The factory reaches the venue through the desk broker's
//! `Broker::listing_venue`, which only the simulated broker answers; a
//! platform composed over any other broker installs no factory and says so.
//! The factory itself refuses an admission for any venue but the simulated
//! one it is bound to.
//!
//! # Marks
//!
//! A seeded market is marked by the latest observed price of the instrument
//! its plan names as its `mark_source` — the platform's own price history,
//! which is an `f64` statistic, crossed into `Decimal` here and only here,
//! rounded to the venue's nine places. A market whose source has never been
//! observed is unmarked, and the monitor withdraws an unmarked market rather
//! than leave it quoting prices nobody checked.

use std::collections::BTreeMap;

use qip_core::error::{Error, Result};
use qip_core::{Decimal, Timestamp};
use qip_events::{EventBody, Topic};
use qip_execution_engine::broker::ListingVenue;
use qip_execution_engine::creation::{
    CreationAction, CreationAuthority, CreationPermissions, CreationRequest,
};
use qip_execution_engine::market_creation::{
    FactoryRecord, LadderAdmission, MarketFactory, PricingRule, ValidityFinding,
};
use serde::{Deserialize, Serialize};

/// One recorded permission, as a plan states it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermissionEntry {
    /// `venue`, `product` or `jurisdiction`.
    pub authority: String,
    /// `create`, `list` or `seed`.
    pub action: String,
    pub venue: String,
    pub product: String,
    pub jurisdiction: String,
    /// The rulebook entry, product approval or legal opinion it rests on.
    pub reference: String,
}

/// One market a plan asks the factory to bring into existence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketEntry {
    pub venue: String,
    pub product: String,
    pub jurisdiction: String,
    pub reference_price: Decimal,
    pub half_spread: Decimal,
    pub level_step: Decimal,
    pub level_size: Decimal,
    pub levels: u32,
    pub tolerance: Decimal,
    /// Inventory committed at seeding.
    pub inventory: Decimal,
    /// The instrument whose latest observed price marks this market.
    pub mark_source: String,
    /// Whether this market is an event contract (R12-EVENT-5087). An event
    /// market is created only where the event plane's access book records a
    /// creation permission for its venue and jurisdiction, on top of the
    /// three authorities every market needs; a plan asking for one without
    /// an event-markets section is refused.
    #[serde(default)]
    pub event_contract: bool,
}

/// The factory section of a deployment's breadth plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FactoryPlan {
    pub permissions: Vec<PermissionEntry>,
    pub markets: Vec<MarketEntry>,
    /// The committed records the permissions cite, each carried verbatim so
    /// a plan mounted as one file (ADR 0245) still holds what its
    /// permissions rest on. Read by [`FactoryPlan::trace`]; empty in a plan
    /// that cites nothing, which `trace` refuses.
    #[serde(default)]
    pub records: Vec<PermissionRecord>,
}

/// One committed record a permission cites: its repository path and its
/// text, byte for byte (owner decision 33.111).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermissionRecord {
    /// Repository-relative path of the committed file the text came from.
    pub path: String,
    /// The file's text. Its SHA-256 is what a permission's reference names.
    pub body: String,
}

/// The posture every cited record must declare. A simulated-venue market's
/// permissions rest on simulated records, and a record that does not say so
/// in these words is not one (owner decision 33.111).
pub const SIMULATED_POSTURE: &str = "SIMULATED / paper";

/// What separates a reference's path from the SHA-256 of the text it names.
pub const REFERENCE_HASH_SEPARATOR: &str = "#sha256=";

/// The record kind each authority's permission must rest on. A venue id in a
/// list, an instrument in a plan or a cell's region is none of these.
fn record_kind(authority: &str) -> Option<&'static str> {
    match authority {
        "venue" => Some("simulated venue rulebook entry"),
        "product" => Some("simulated product approval"),
        "jurisdiction" => Some("simulated jurisdiction record"),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordBody {
    posture: String,
    authority: String,
    kind: String,
    issued_under: String,
    /// What the record is and is not, in words a reader checks it against.
    note: String,
    permits: Vec<RecordPermit>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct RecordPermit {
    action: String,
    venue: String,
    product: String,
    jurisdiction: String,
}

impl FactoryPlan {
    /// Refuse the section unless every permission traces to a carried,
    /// committed record that itself states that permission (owner decision
    /// 33.111, R12-EXEC-5081).
    ///
    /// Until this existed a permission's `reference` was any non-blank
    /// string, so `"rulebook 4.2"` admitted a market as well as a rulebook
    /// would, and nothing a reader could open stood behind the venue's,
    /// the product's or the jurisdiction's consent. Each reference must now
    /// read `<path>#sha256=<hex>`; the plan must carry a record at that path
    /// whose text hashes to that hex; the record must declare
    /// [`SIMULATED_POSTURE`], the permission's own authority, the kind that
    /// authority rests on, the decision it was issued under, and list the
    /// permission's action, venue, product and jurisdiction among what it
    /// permits. A rulebook cannot stand in for a legal opinion, and a hash
    /// that matches a record permitting something else admits nothing.
    ///
    /// Pure: the text is in the plan, so the check needs no file and gives
    /// the same answer at start-up and on every re-read.
    pub fn trace(&self) -> Result<()> {
        let mut records: BTreeMap<&str, &str> = BTreeMap::new();
        for record in &self.records {
            check_record_path(&record.path)?;
            if records
                .insert(record.path.as_str(), record.body.as_str())
                .is_some()
            {
                return Err(Error::invalid(format!(
                    "configuration: the market_factory section carries the record `{}` twice; \
                     carry each committed record once",
                    record.path
                )));
            }
        }
        if self.permissions.is_empty() {
            return Err(Error::invalid(
                "configuration: the market_factory section records no permission; a factory \
                 with no traced permission can create nothing",
            ));
        }
        for entry in &self.permissions {
            trace_entry(entry, &records)?;
        }
        Ok(())
    }
}

fn check_record_path(path: &str) -> Result<()> {
    let refused = path.trim().is_empty()
        || path != path.trim()
        || path.starts_with('/')
        || path.contains('\\')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..");
    if refused {
        return Err(Error::invalid(format!(
            "configuration: a market-factory record path `{path}` is not a plain \
             repository-relative path; cite the committed file as it sits in the tree"
        )));
    }
    Ok(())
}

fn trace_entry(entry: &PermissionEntry, records: &BTreeMap<&str, &str>) -> Result<()> {
    let what = format!(
        "the {} permission to {} {} at {} in {}",
        entry.authority, entry.action, entry.product, entry.venue, entry.jurisdiction
    );
    let refuse = |why: String| {
        Err(Error::invalid(format!(
            "configuration: {what} is untraced: {why}. Cite a committed SIMULATED / paper record \
             as <path>{REFERENCE_HASH_SEPARATOR}<hex> and carry its text in the section's \
             records (owner decision 33.111)"
        )))
    };
    let Some((path, hash)) = entry.reference.split_once(REFERENCE_HASH_SEPARATOR) else {
        return refuse(format!(
            "its reference `{}` names no record and no hash",
            entry.reference
        ));
    };
    let well_formed = hash.len() == 64
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
    if !well_formed {
        return refuse(format!(
            "`{hash}` is not a lowercase SHA-256 in hexadecimal"
        ));
    }
    check_record_path(path)?;
    let Some(body) = records.get(path) else {
        return refuse(format!("the section carries no record at `{path}`"));
    };
    let actual = qip_core::hash::sha256_hex(body.as_bytes());
    if actual != hash {
        return refuse(format!(
            "the record at `{path}` hashes to {actual}, not to the {hash} the reference names"
        ));
    }
    let record: RecordBody = match serde_json::from_str(body) {
        Ok(record) => record,
        Err(error) => return refuse(format!("the record at `{path}` does not parse: {error}")),
    };
    if record.posture != SIMULATED_POSTURE {
        return refuse(format!(
            "the record at `{path}` declares posture `{}`, not `{SIMULATED_POSTURE}`",
            record.posture
        ));
    }
    if record.authority != entry.authority {
        return refuse(format!(
            "the record at `{path}` is the {} authority's, not the {}'s",
            record.authority, entry.authority
        ));
    }
    let Some(kind) = record_kind(&entry.authority) else {
        return refuse(format!("`{}` is not a creation authority", entry.authority));
    };
    if record.kind != kind {
        return refuse(format!(
            "the record at `{path}` is a `{}`, and a {} permission rests on a `{kind}`",
            record.kind, entry.authority
        ));
    }
    if record.issued_under.trim().is_empty() || record.note.trim().is_empty() {
        return refuse(format!(
            "the record at `{path}` names no decision it was issued under, or says nothing of \
             what it is"
        ));
    }
    let wanted = RecordPermit {
        action: entry.action.clone(),
        venue: entry.venue.clone(),
        product: entry.product.clone(),
        jurisdiction: entry.jurisdiction.clone(),
    };
    if !record.permits.contains(&wanted) {
        return refuse(format!(
            "the record at `{path}` does not permit {} {} at {} in {}",
            entry.action, entry.product, entry.venue, entry.jurisdiction
        ));
    }
    Ok(())
}

/// One factory step, as the event log holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MarketFactoryRecorded {
    pub record: FactoryRecord,
}

impl EventBody for MarketFactoryRecorded {
    /// A governed product decision with its approval references: only this
    /// platform has it, so it rides an irreplaceable topic.
    const TOPIC: Topic = Topic::ComplianceEvaluated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!(
            "market-factory:{}:{}",
            self.record.venue, self.record.sequence
        ))
    }
}

/// The factory, its permission register, and where each market is marked.
#[derive(Debug)]
pub struct FactoryStage {
    factory: MarketFactory,
    permissions: CreationPermissions,
    mark_sources: BTreeMap<String, String>,
}

fn authority(name: &str) -> Result<CreationAuthority> {
    CreationAuthority::ALL
        .into_iter()
        .find(|authority| authority.as_str() == name)
        .ok_or_else(|| {
            Error::invalid(format!(
                "configuration: a market-factory permission names authority `{name}`; write \
                 venue, product or jurisdiction"
            ))
        })
}

fn action(name: &str) -> Result<CreationAction> {
    CreationAction::ALL
        .into_iter()
        .find(|action| action.as_str() == name)
        .ok_or_else(|| {
            Error::invalid(format!(
                "configuration: a market-factory permission names action `{name}`; write create, \
                 list or seed"
            ))
        })
}

/// A permission register from a plan's entries, refused whole on the first
/// entry naming an unknown action or authority or recording nothing.
pub fn register(entries: &[PermissionEntry]) -> Result<CreationPermissions> {
    let mut permissions = CreationPermissions::new();
    for entry in entries {
        let request = CreationRequest::new(
            action(&entry.action)?,
            entry.venue.as_str(),
            entry.product.as_str(),
            entry.jurisdiction.as_str(),
        );
        permissions.record(authority(&entry.authority)?, &request, &entry.reference)?;
    }
    Ok(permissions)
}

impl FactoryStage {
    /// Record the plan's permissions and take every planned market through
    /// create, list and seed on `venue`. Refused whole on the first step any
    /// market fails, naming it: a plan that half-installed would leave the
    /// venue holding markets the plan's reader believes were refused.
    ///
    /// `ladders` measures each market's ladder against the desk's limits and
    /// mints the verdict `MarketFactory::seed` rests it on; the composition
    /// root passes `OrderManager::admit_ladder` over the book as it stands.
    /// A ladder it refuses refuses the plan, like any other failed step.
    pub fn install(
        plan: &FactoryPlan,
        venue: &mut dyn ListingVenue,
        ladders: &mut dyn FnMut(&str, &str, &PricingRule) -> Result<LadderAdmission>,
        now: Timestamp,
    ) -> Result<Self> {
        let permissions = register(&plan.permissions)?;
        let mut factory = MarketFactory::for_venue(venue)?;
        let mut mark_sources = BTreeMap::new();
        // Every book this installation put on the venue, so a refusal part
        // way through takes them all back off it. The venue is the desk
        // broker's and outlives a refused plan: until 2026-10-24 a second
        // market refused at its seed left the first one listed and seeded
        // there, resting a ladder for a plan whose caller was told it was
        // refused, under a factory that was then dropped and so could
        // neither review nor withdraw it.
        let mut placed: Vec<String> = Vec::new();
        let installed = Self::take_through(
            plan,
            &permissions,
            &mut factory,
            &mut mark_sources,
            &mut placed,
            venue,
            ladders,
            now,
        );
        if let Err(error) = installed {
            for product in &placed {
                venue.withdraw_book(product);
            }
            return Err(error);
        }
        Ok(Self {
            factory,
            permissions,
            mark_sources,
        })
    }

    /// Every check [`Self::install`] makes that does not depend on the book
    /// or the venue: the permission register parses, each market's pricing
    /// rule is valid, and the register admits its create, list and seed.
    /// Run where a factory is deferred until the book can be measured
    /// (R12-EXEC-5081), so that a section refused for any other reason is
    /// refused when it is offered, not when the book is next measured.
    /// What it cannot judge is whether the desk's limits admit each ladder
    /// over the book as it will then stand; that is the deferred part.
    pub fn precheck(plan: &FactoryPlan) -> Result<()> {
        let permissions = register(&plan.permissions)?;
        for market in &plan.markets {
            let named = |error: Error| {
                Error::denied(format!(
                    "market {} at {}: {}",
                    market.product,
                    market.venue,
                    error.message()
                ))
            };
            PricingRule::new(
                market.reference_price,
                market.half_spread,
                market.level_step,
                market.level_size,
                market.levels,
                market.tolerance,
            )
            .map_err(named)?;
            for action in [
                CreationAction::Create,
                CreationAction::List,
                CreationAction::Seed,
            ] {
                permissions
                    .admit(&CreationRequest::new(
                        action,
                        market.venue.as_str(),
                        market.product.as_str(),
                        market.jurisdiction.as_str(),
                    ))
                    .map_err(named)?;
            }
        }
        Ok(())
    }

    /// Create, list and seed every planned market, recording in `placed`
    /// each product whose book reached the venue before the step that
    /// might fail after it.
    #[allow(clippy::too_many_arguments)]
    fn take_through(
        plan: &FactoryPlan,
        permissions: &CreationPermissions,
        factory: &mut MarketFactory,
        mark_sources: &mut BTreeMap<String, String>,
        placed: &mut Vec<String>,
        venue: &mut dyn ListingVenue,
        ladders: &mut dyn FnMut(&str, &str, &PricingRule) -> Result<LadderAdmission>,
        now: Timestamp,
    ) -> Result<()> {
        for market in &plan.markets {
            let step = |action: CreationAction| {
                permissions.admit(&CreationRequest::new(
                    action,
                    market.venue.as_str(),
                    market.product.as_str(),
                    market.jurisdiction.as_str(),
                ))
            };
            let rule = PricingRule::new(
                market.reference_price,
                market.half_spread,
                market.level_step,
                market.level_size,
                market.levels,
                market.tolerance,
            )?;
            let named = |error: Error| {
                Error::denied(format!(
                    "market {} at {}: {}",
                    market.product,
                    market.venue,
                    error.message()
                ))
            };
            // A book already resting under this product is not this
            // installation's to replace, and not its to withdraw on a
            // refusal either; refused before anything is written, so the
            // rollback above only ever removes what this plan put there.
            if venue.listed_book(market.product.as_str()).is_some() {
                return Err(named(Error::denied(format!(
                    "{} already rests a book for {}, and a planned market is listed only where                      nothing rests; withdraw it first, or plan the market under an id of its own",
                    venue.venue_name(),
                    market.product
                ))));
            }
            factory
                .create(
                    &step(CreationAction::Create).map_err(named)?,
                    rule.clone(),
                    now,
                )
                .map_err(named)?;
            let listing = step(CreationAction::List).map_err(named)?;
            placed.push(market.product.clone());
            factory.list(&listing, venue, now).map_err(named)?;
            let ladder =
                ladders(market.product.as_str(), market.venue.as_str(), &rule).map_err(named)?;
            factory
                .seed(
                    &step(CreationAction::Seed).map_err(named)?,
                    &ladder,
                    market.inventory,
                    venue,
                    now,
                )
                .map_err(named)?;
            mark_sources.insert(market.product.clone(), market.mark_source.clone());
        }
        Ok(())
    }

    pub fn factory(&self) -> &MarketFactory {
        &self.factory
    }

    pub fn permissions(&self) -> &CreationPermissions {
        &self.permissions
    }

    /// Replace the permission register, as an operator revoking or renewing
    /// one does. The next review judges every live market against it.
    pub fn set_permissions(&mut self, permissions: CreationPermissions) {
        self.permissions = permissions;
    }

    /// The marks the monitor reads: each market's source's latest observed
    /// price. The `f64` to `Decimal` crossing is here, rounded to nine
    /// places; a non-finite or unrepresentable observation is no mark.
    pub fn marks(&self, prices: &BTreeMap<String, Vec<f64>>) -> BTreeMap<String, Decimal> {
        self.mark_sources
            .iter()
            .filter_map(|(product, source)| {
                let last = prices.get(source)?.last().copied()?;
                if !last.is_finite() {
                    return None;
                }
                Decimal::from_f64(last).map(|mark| (product.clone(), mark.round_dp(9)))
            })
            .collect()
    }

    /// Run the validity monitor.
    pub fn review(
        &mut self,
        marks: &BTreeMap<String, Decimal>,
        venue: &mut dyn ListingVenue,
        now: Timestamp,
    ) -> Result<Vec<ValidityFinding>> {
        self.factory.review(&self.permissions, marks, venue, now)
    }

    /// Route the fills an accepted order made on `product` to the Market
    /// Factory that created it (R12-EXEC-5080 slice 3): the kernel's call into
    /// `MarketFactory::route_fills`, which settles each fill once, debits only
    /// what a buy took from the ask side, and reads the venue's resting depth
    /// back against the inventory left.
    pub fn route_fills(
        &mut self,
        product: &str,
        side: qip_execution_engine::order::Side,
        fills: &[qip_execution_engine::order::Fill],
        venue: &mut dyn ListingVenue,
        now: Timestamp,
    ) -> Result<qip_execution_engine::market_creation::Routed> {
        self.factory.route_fills(product, side, fills, venue, now)
    }

    /// Every step taken since the last drain.
    pub fn drain(&mut self) -> Vec<MarketFactoryRecorded> {
        self.factory
            .drain_journal()
            .into_iter()
            .map(|record| MarketFactoryRecorded { record })
            .collect()
    }
}

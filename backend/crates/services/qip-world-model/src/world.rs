//! The world model: the aggregate that absorbs observations and answers
//! questions about what the platform believes.

use crate::evidence::EvidenceRecord;
use crate::fabric::{EvidenceFabric, EvidenceVerdict, JournaledClaim, KeyOutcome};
use qip_ai::embedding::{Embedder, HashingEmbedder};
use qip_ai::retrieval::{Document, RetrievalResult, SearchIndex};
use qip_core::error::{Error, Result};
use qip_core::{Context, Duration, Timestamp};
use qip_entity_resolution::entity::{Entity, EntityKind, EntityRecord};
use qip_entity_resolution::resolver::Resolver;
use qip_financial::intelligence::{
    AlternativeDataPoint, FundamentalUpdate, MacroObservation, NewsItem,
};
use qip_market::bar::Bar;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use crate::causal::{
    CausalEdge, CausalGraph, Mechanism, PropagationResult, Reestimation, SupportingClaim,
};
use crate::features::{Feature, FeatureStore, FeatureValue};
use crate::graph::{Fact, KnowledgeGraph, Node, NodeKind, refuse_a_body};
use crate::relationship::{Relationship, RelationshipKind};
use crate::resolution_source::ResolutionSourceClaim;
use crate::state::{Change, ChangeKind, WorldDiff, WorldState};
use crate::vocabulary::{AltMetric, MacroSeries, SubjectKind, names};

/// The share of its confidence a stale source's statements keep once the
/// source is retired (R12-RES-7097). Half, so a belief that rested only on
/// it falls below whatever it previously cleared without being thrown away:
/// staleness is a reason to trust a figure less, not evidence it was false.
pub const STALE_SOURCE_CONFIDENCE: f64 = 0.5;

/// Published when the world model absorbs something material.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldModelUpdated {
    pub subject: String,
    pub change_kind: String,
    pub description: String,
    pub materiality: f64,
    pub at: Timestamp,
}

impl qip_events::EventBody for WorldModelUpdated {
    const TOPIC: qip_events::Topic = qip_events::Topic::WorldModelUpdated;
    const SCHEMA_VERSION: u32 = 1;
}

/// How many supporting causal claims the model keeps for re-estimation.
///
/// A bounded working set, like every other buffer here: the event log is the
/// record, and a re-estimation window that grew without limit would make the
/// cost of absorbing evidence depend on how long the process had been up.
/// The oldest claim leaves first, so what survives is exactly the newest
/// evidence — the subset a re-estimation inside any horizon would prefer.
pub const CAUSAL_SUPPORT_RETAINED: usize = 512;

/// The surprise against consensus at which a reported fundamental is
/// journalled as a change in the world rather than only recorded as a
/// feature — a fraction of the expectation, so five per cent.
///
/// The figure is not new; it was the bare `0.05` inside `absorb_fundamental`,
/// compared with a hand-written `surprise.abs() > 0.05` while
/// [`FundamentalUpdate::is_significant_surprise`] sat in `qip-financial`
/// saying the same thing and reaching nobody. Two independent statements of
/// one rule disagree eventually and the louder one is wrong; this names the
/// figure and hands it to the predicate that owns the comparison.
///
/// One behavioural difference came with that, and it is stated rather than
/// buried: the predicate is `>=` and the open-coded test was `>`, so a
/// fundamental landing at exactly five per cent from consensus is now
/// material where it was not. At the boundary the inclusive reading is the
/// one the rest of the platform already uses, and a rule whose two copies
/// disagreed on one point was the defect being removed.
pub const MATERIAL_FUNDAMENTAL_SURPRISE: f64 = 0.05;

/// The platform's model of the world.
#[derive(Debug)]
pub struct WorldModel {
    graph: KnowledgeGraph,
    causal: CausalGraph,
    features: FeatureStore,
    resolver: Resolver,
    index: SearchIndex,
    /// Changes recorded in absorption order, for diffing.
    journal: Vec<Change>,
    /// The causal evidence absorbed so far, newest last, capped at
    /// [`CAUSAL_SUPPORT_RETAINED`]. What [`CausalGraph::reestimate`] reads.
    causal_support: VecDeque<SupportingClaim>,
    /// Every world-source claim admitted so far, checked, linked and
    /// weighed — see [`crate::fabric`]. Bounded by its own capacity.
    evidence: EvidenceFabric,
}

impl Default for WorldModel {
    fn default() -> Self {
        Self::new()
    }
}

/// What removing a source would leave, not yet in force.
#[derive(Clone, Debug)]
pub struct SourceRemovalPlan {
    source: String,
    evidence: EvidenceFabric,
    beliefs_narrowed: Vec<String>,
    beliefs_withdrawn: Vec<String>,
}

/// What a removal took out of the world model.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceRemoved {
    pub relationships_retracted: usize,
    pub nodes_dropped: usize,
    /// Beliefs that also rested on another source and now rest on that alone.
    pub beliefs_narrowed: Vec<String>,
    /// Beliefs with nothing left to rest on.
    pub beliefs_withdrawn: Vec<String>,
}

impl WorldModel {
    pub fn new() -> Self {
        let embedder: Arc<dyn Embedder> = Arc::new(HashingEmbedder::default());
        let mut model = Self {
            graph: KnowledgeGraph::new(),
            causal: CausalGraph::new(),
            features: FeatureStore::new(),
            resolver: Resolver::default(),
            index: SearchIndex::new().with_embedder(embedder),
            journal: Vec::new(),
            causal_support: VecDeque::new(),
            evidence: EvidenceFabric::default(),
        };
        model.define_standard_features();
        model
    }

    /// The features the platform always computes, spelled by the vocabulary.
    fn define_standard_features(&mut self) {
        for feature in [
            Feature::new(names::CLOSE, "last traded price", "market-ingestion")
                .with_staleness(Duration::from_days(5)),
            Feature::new(
                names::REALISED_VOLATILITY_20D,
                "20-day realised volatility",
                "quant",
            )
            .with_staleness(Duration::from_days(5)),
            Feature::new(names::VOLUME, "session volume", "market-ingestion")
                .with_staleness(Duration::from_days(5)),
            Feature::new(names::REVENUE, "reported quarterly revenue", "fundamentals")
                // Fundamentals arrive weeks after the period they describe, and
                // the lag is the whole reason point-in-time access matters.
                .with_lag(Duration::from_days(30))
                .with_staleness(Duration::from_days(200)),
            Feature::new(
                names::REVENUE_SURPRISE,
                "revenue against consensus",
                "fundamentals",
            )
            .with_lag(Duration::from_days(30))
            .with_staleness(Duration::from_days(200)),
            Feature::new(names::SENTIMENT, "aggregate news sentiment", "world-model")
                .with_subject_kind(SubjectKind::Entity)
                .with_staleness(Duration::from_days(10)),
            Feature::new(names::MACRO_LEVEL, "macroeconomic series level", "macro")
                .with_lag(Duration::from_days(15))
                .with_staleness(Duration::from_days(120)),
            Feature::new(
                names::MACRO_SURPRISE,
                "macro release against consensus",
                "macro",
            )
            .with_lag(Duration::from_days(15))
            .with_staleness(Duration::from_days(120)),
        ] {
            self.features.define(feature);
        }
        // The series the macro analyst reads, keyed by economy. Monthly at
        // best, published weeks after the period, so the staleness bound is
        // the same one the raw macro series carries.
        for series in MacroSeries::ALL {
            self.features.define(
                Feature::new(
                    series.feature(),
                    format!("{} by economy", series.series_code()),
                    "macro",
                )
                .with_subject_kind(SubjectKind::Economy)
                .with_lag(Duration::from_days(15))
                .with_staleness(Duration::from_days(120)),
            );
        }
        // The series the alternative-data analyst reads, keyed by the
        // reading's subject. The producer is the dataset — the name the
        // licence is held under — so the analyst can see whose series it is
        // reading before it decides whether it may.
        for metric in AltMetric::ALL {
            self.features.define(
                Feature::new(
                    metric.feature(),
                    format!("{} from the {} dataset", metric.feature(), metric.dataset()),
                    metric.dataset(),
                )
                .with_subject_kind(SubjectKind::Instrument)
                .with_staleness(Duration::from_days(30)),
            );
        }
    }

    /// The evidence fabric: what the poisoning detector and the REASON
    /// stage read claims, contests and source records from.
    pub fn evidence(&self) -> &EvidenceFabric {
        &self.evidence
    }

    /// Derive the evidence fabric again from the claims a journal holds as
    /// admitted, in journal order (R12-EVID-2038).
    ///
    /// A restarted process that skipped this began with a fabric that had
    /// seen nothing: every contest the evidence had raised, both sides of
    /// every contradiction and the claim that resolved each, gone from the
    /// first cycle, and a later claim on either side admitted as if it were
    /// the first. Refused when the fabric already holds claims, because
    /// replaying the journal onto them would corroborate it with itself;
    /// the fabric is left as it was on any refusal.
    pub fn rebuild_evidence(&mut self, claims: Vec<JournaledClaim>) -> Result<()> {
        if !self.evidence.is_empty() || self.evidence.version() != 0 {
            return Err(Error::invalid(
                "the evidence fabric is rebuilt from the journal at assembly, before any claim \
                 is admitted; this one already holds claims",
            ));
        }
        self.evidence = Self::evidence_from(claims)?;
        Ok(())
    }

    /// The fabric `claims` describe, on the one configuration this model runs.
    fn evidence_from(claims: Vec<JournaledClaim>) -> Result<EvidenceFabric> {
        EvidenceFabric::default().rebuild(claims)
    }

    /// Work out what removing `source` leaves, without changing anything.
    ///
    /// `surviving` is every journaled claim the removal does not cover. The
    /// fabric is derived again from those rather than edited in place: a
    /// deleted claim had already corroborated others, opened contests and
    /// moved source histories, and an edit that took out the claim and left
    /// what it did would keep the source's influence and lose its name. It is
    /// also exactly what a restart derives, so the two cannot disagree.
    ///
    /// Separate from [`Self::commit_source_removal`] so a refusal here comes
    /// before the caller writes the removal to its log.
    pub fn plan_source_removal(
        &self,
        source: &str,
        surviving: Vec<JournaledClaim>,
    ) -> Result<SourceRemovalPlan> {
        let mut evidence = Self::evidence_from(surviving)?;
        let mut beliefs_narrowed = Vec::new();
        let mut beliefs_withdrawn = Vec::new();
        for (belief, claims) in self.evidence.graph().beliefs() {
            let from_source = |claim: &String| {
                self.evidence
                    .get(claim)
                    .is_some_and(|held| held.record.source_identity == source)
            };
            let kept: std::collections::BTreeSet<String> = claims
                .iter()
                .filter(|claim| evidence.get(claim).is_some())
                .cloned()
                .collect();
            // A claim gone for any other reason already broke this belief's
            // trace. Rebinding it to what is left would turn a refusal into a
            // shorter answer, so it is withdrawn instead.
            let explained = claims
                .iter()
                .all(|claim| kept.contains(claim) || from_source(claim));
            if kept.is_empty() || !explained {
                beliefs_withdrawn.push(belief.to_string());
            } else {
                if kept.len() < claims.len() {
                    beliefs_narrowed.push(belief.to_string());
                }
                evidence.bind_belief(belief, &kept)?;
            }
        }
        Ok(SourceRemovalPlan {
            source: source.to_string(),
            evidence,
            beliefs_narrowed,
            beliefs_withdrawn,
        })
    }

    /// Put a plan in force: swap in the fabric, retract what the source
    /// stated in the graph and drop the values it supplied.
    pub fn commit_source_removal(
        &mut self,
        plan: SourceRemovalPlan,
        at: Timestamp,
    ) -> SourceRemoved {
        self.evidence = plan.evidence;
        let relationships = self.graph.retract_source(&plan.source, at);
        for key in &relationships {
            self.journal.push(Change::new(
                ChangeKind::RelationshipRetracted,
                key.clone(),
                format!(
                    "source `{}` removed; its statement is no longer believed",
                    plan.source
                ),
                0.5,
                at,
            ));
        }
        SourceRemoved {
            relationships_retracted: relationships.len(),
            nodes_dropped: self.graph.forget_source_nodes(&plan.source).len(),
            beliefs_narrowed: plan.beliefs_narrowed,
            beliefs_withdrawn: plan.beliefs_withdrawn,
        }
    }

    /// Admit one world-source claim through the evidence fabric — the
    /// temporal, geographic, authenticity and contradiction checks, and the
    /// provenance graph — and return what the fabric decided.
    ///
    /// The seam a composition root forwards the connector runtime's
    /// evidence through (`qip_market_ingestion`'s `PollReport::evidence`).
    pub fn absorb_evidence(
        &mut self,
        record: EvidenceRecord,
        document_hash: Option<&str>,
        now: Timestamp,
    ) -> Result<(EvidenceVerdict, KeyOutcome)> {
        self.evidence.admit(record, document_hash, now)
    }

    /// Bind a belief to the admitted claims it rests on, so the provenance
    /// graph can be walked from the belief to every source document hash
    /// (R12-EVID-2033). Refuses a claim the fabric does not hold.
    pub fn bind_belief(
        &mut self,
        belief: &str,
        claims: &std::collections::BTreeSet<String>,
    ) -> Result<()> {
        self.evidence.bind_belief(belief, claims)
    }

    pub fn graph(&self) -> &KnowledgeGraph {
        &self.graph
    }

    pub fn graph_mut(&mut self) -> &mut KnowledgeGraph {
        &mut self.graph
    }

    pub fn causal(&self) -> &CausalGraph {
        &self.causal
    }

    pub fn features(&self) -> &FeatureStore {
        &self.features
    }

    pub fn features_mut(&mut self) -> &mut FeatureStore {
        &mut self.features
    }

    pub fn resolver(&self) -> &Resolver {
        &self.resolver
    }

    pub fn index(&self) -> &SearchIndex {
        &self.index
    }

    pub fn changes(&self) -> &[Change] {
        &self.journal
    }

    /// Register an entity and add it to the graph.
    ///
    /// Refused, before the journal or the resolver sees it, where the graph
    /// refuses the node: an entity whose name is long enough to be a
    /// document is not an entity (WORLD-057).
    pub fn add_entity(&mut self, entity: Entity) -> Result<()> {
        let node = Node::entity(
            entity.entity_id.as_str(),
            entity.kind,
            &entity.canonical_name,
            entity.created_at,
        );
        self.graph.add_node(node)?;
        self.journal.push(Change::new(
            ChangeKind::EntityAdded,
            entity.entity_id.as_str(),
            format!("entity `{}` added", entity.canonical_name),
            0.3,
            entity.created_at,
        ));
        self.resolver.insert(entity);
        Ok(())
    }

    /// Stop believing what a quarantined source said (R12-RES-7097).
    ///
    /// Every fact the source stated is retracted from `at` — kept, so a
    /// decision made while it was believed stays explicable — and each
    /// relationship touched is journaled as a retraction naming the source,
    /// so the change that moved a belief is visible and not inferred.
    /// Returns how many relationships lost a version.
    pub fn quarantine_source(&mut self, source: &str, at: Timestamp) -> usize {
        let keys = self.graph.retract_source(source, at);
        for key in &keys {
            self.journal.push(Change::new(
                ChangeKind::RelationshipRetracted,
                key.clone(),
                format!("source `{source}` quarantined; its statement is no longer believed"),
                0.5,
                at,
            ));
        }
        keys.len()
    }

    /// Hold what a stale source said less firmly (R12-RES-7097).
    ///
    /// The counterpart of [`Self::quarantine_source`] for a source retired
    /// because its data went stale rather than because it was poisoned:
    /// every fact it stated is restated at [`STALE_SOURCE_CONFIDENCE`] of
    /// its confidence from `at`, and each relationship touched is journaled
    /// as a revised belief naming the source. Returns how many relationships
    /// moved.
    pub fn mark_source_stale(&mut self, source: &str, at: Timestamp) -> Result<usize> {
        let keys = self
            .graph
            .downweight_source(source, STALE_SOURCE_CONFIDENCE, at)?;
        for key in &keys {
            self.journal.push(Change::new(
                ChangeKind::BeliefRevised,
                key.clone(),
                format!(
                    "source `{source}` retired as stale; its statement is held at \
                     {STALE_SOURCE_CONFIDENCE} of its confidence"
                ),
                0.5,
                at,
            ));
        }
        Ok(keys.len())
    }

    /// Assert a relationship, adding it to the graph.
    pub fn relate(
        &mut self,
        relationship: Relationship,
        valid_from: Timestamp,
        recorded_at: Timestamp,
        confidence: f64,
    ) -> Result<()> {
        let description = format!(
            "{} {} {}",
            relationship.from,
            relationship.kind.as_str(),
            relationship.to
        );
        let subject = relationship.key();
        // Refused before anything is written: a fact with no valid confidence
        // or source must leave neither a graph row nor a journal entry.
        self.graph.assert_fact(Fact::new(
            relationship,
            valid_from,
            recorded_at,
            confidence,
        )?);
        self.journal.push(Change::new(
            ChangeKind::RelationshipAdded,
            subject,
            description,
            0.4,
            recorded_at,
        ));
        Ok(())
    }

    /// Record the authority a thesis is settled against, and the edge from
    /// the thesis to it. Returns the authority's node id.
    ///
    /// # Why there is no write instant in this signature
    ///
    /// Both instants come from the claim, which took them from the
    /// proposition's own provenance, and this function has no clock to reach
    /// for instead. That is deliberate and structural: a node stamped at write
    /// time reports every authority as first known at the instant the replay
    /// ran, [`Fact::holds`] then admits an edge the platform did not hold, and
    /// the backtest that results is better than the platform was. A rule a
    /// signature enforces beats one a comment asks for.
    ///
    /// # Ensure-only, for the reason `recorded_at` exists
    ///
    /// The node is written once. [`Node::recorded_at`] answers "when did the
    /// platform first learn this authority settles anything", and a second
    /// sighting must not rewrite it — the same discipline the runtime applies
    /// to an instrument node. A source that later publishes more than it did
    /// at first sighting is a changed fact with no recorded instant of change,
    /// so the attribute keeps what was known then and the *edge* carries what
    /// this settlement used. The thesis end is ensured too, so the edge runs
    /// between two nodes rather than out of nothing.
    pub fn record_resolution_source(&mut self, claim: &ResolutionSourceClaim) -> Result<String> {
        let id = claim.node_id();
        if self.graph.node(&id).is_none() {
            self.graph.add_node(
                Node::new(
                    &id,
                    NodeKind::ResolutionSource,
                    claim.name(),
                    claim.knowable_at(),
                )
                .with_attribute("authority", claim.authority())
                .with_attribute("publishes", claim.published_list()),
            )?;
        }
        if self.graph.node(claim.settles()).is_none() {
            self.graph.add_node(Node::new(
                claim.settles(),
                NodeKind::Thesis,
                claim.settles(),
                claim.knowable_at(),
            ))?;
        }
        self.relate(
            Relationship::new(
                claim.settles(),
                &id,
                RelationshipKind::ResolvedBy,
                1.0,
                claim.published_list(),
            ),
            claim.authoritative_from(),
            claim.knowable_at(),
            1.0,
        )?;
        Ok(id)
    }

    /// Record a causal claim.
    ///
    /// The claim is also retained as its own supporting evidence, so a later
    /// [`Self::absorb_causal_support`] re-estimates against what the graph
    /// already believes rather than against whatever happens to arrive next.
    /// It does not re-estimate here: the edge was written a line ago with the
    /// strength its evidence measured, and re-estimating it against itself
    /// would compute the number it already holds while marking every *other*
    /// link decayed on the strength of one unrelated claim.
    /// Refuses an edge naming no cause or no effect, before anything is
    /// written — not the journal entry, not the supporting claim, not the edge
    /// — so a refused claim leaves the model exactly as it was. See
    /// [`CausalEdge::validate`] for the whole-platform order stop a blank end
    /// caused three stages downstream, and why refusing here rather than
    /// absorbing it is the smaller failure.
    /// Apply a measured market reaction to a world event to the causal graph
    /// (R12-WORLD-6015); see [`crate::granger::apply_reaction`].
    pub fn apply_reaction(
        &mut self,
        reaction: &crate::reaction::ReactionEpisode,
        event_direction: f64,
        mechanism: crate::causal::Mechanism,
        now: Timestamp,
    ) -> Result<crate::granger::ReactionOutcome> {
        crate::granger::apply_reaction(&mut self.causal, reaction, event_direction, mechanism, now)
    }

    pub fn claim_causal(&mut self, edge: CausalEdge) -> Result<()> {
        // An edge citing a quantum result is refused first, through the
        // graph, so the refusal is the graph's own record and the kernel can
        // count it apart from a blank end (R12-QUANT-4044). `validate` would
        // refuse it too, as `add` and `reestimate` do, but silently.
        self.causal.refuse_quantum_citation(&edge)?;
        edge.validate()?;
        let description = format!(
            "{} affects {} via {}",
            edge.cause,
            edge.effect,
            edge.mechanism.as_str()
        );
        let at = edge.recorded_at;
        let subject = format!("{}->{}", edge.cause, edge.effect);
        // Not clamped, and no longer needs to be: `validate` above refuses a
        // strength or a confidence that is not a real fraction, so their
        // product is one too. The clamp that stood here could not have held
        // the range anyway — it ran on a value that had already been through
        // `f64::clamp` twice, and `NAN.clamp(0.0, 1.0)` is `NAN` — so it read
        // as a control while passing through the one value it existed to stop.
        let materiality = edge.transmission();
        self.retain_causal_support(
            SupportingClaim::new(
                edge.cause.clone(),
                edge.effect.clone(),
                edge.mechanism,
                edge.strength,
                edge.recorded_at,
            )
            .with_evidence(edge.evidence.clone()),
        );
        self.causal.add(edge);
        self.journal.push(Change::new(
            ChangeKind::CausalClaimAdded,
            subject,
            description,
            materiality,
            at,
        ));
        Ok(())
    }

    /// Record that the temporal-precedence test behind a link was re-run
    /// under `regime` and did not clear its bar — blueprint §9.1's
    /// conditions layer, written from the same pass that writes the edges.
    ///
    /// Returns how many edges the link had to mark; zero where the link was
    /// never claimed.
    ///
    /// # Why this is not a second writer in the sense the graph warns about
    ///
    /// `CausalGraph`'s note on writers is about a *read* path that also
    /// writes. This is the negative arm of the same pass that writes the
    /// positive one: `Platform::discover_temporal_precedence` runs one test
    /// per pair and, until now, threw away every result that did not clear
    /// the bar. Discarding it is what left §9.1's conditions layer with
    /// nothing to fill it — the platform was already computing the evidence
    /// and dropping it on the floor.
    ///
    /// A failure that does not retire journals nothing and moves no
    /// freshness: see [`CausalGraph::record_condition_failure`] for why a
    /// graph whose edges are failing must not read as a graph that was just
    /// refreshed. A failure that *retires* an edge (ADR 0087) is journaled,
    /// once per edge, under [`ChangeKind::CausalEdgeRetired`], because from
    /// that instant every propagation in the platform stops running along it
    /// and a change of that size with nothing in the record naming it is the
    /// failure this crate exists to refuse. Freshness still does not move:
    /// a retirement is the graph losing a claim, not absorbing one.
    ///
    /// Returns how many edges the link had to mark — the count the kernel's
    /// stage detail prints — and nothing about retirement, which the journal
    /// and [`CausalGraph::retired`] carry. The return type is the kernel's
    /// seam and is left as it is.
    pub fn record_causal_condition_failure(
        &mut self,
        cause: &str,
        effect: &str,
        regime: &str,
        known_at: Timestamp,
    ) -> Result<usize> {
        let report = self
            .causal
            .record_condition_failure(cause, effect, regime, known_at)?;
        for retired in &report.retired {
            self.journal.push(Change::new(
                ChangeKind::CausalEdgeRetired,
                format!("{}->{}", retired.cause, retired.effect),
                format!(
                    "{} link retired: its own test failed {} consecutive pass(es) under regime \
                     {:?} since {}; it no longer propagates, explains or re-estimates, and a \
                     re-established link is a new edge",
                    retired.mechanism.as_str(),
                    retired.retirement.consecutive_failures,
                    retired.retirement.regime,
                    retired.retirement.run_began.to_rfc3339()
                ),
                retired.transmission,
                known_at,
            ));
        }
        Ok(report.marked)
    }

    /// Absorb evidence about a causal link, and re-estimate the causal graph
    /// from every claim still inside the freshness horizon.
    ///
    /// # The trigger, and why it is this one
    ///
    /// This seam, and deliberately no other. The causal graph is re-estimated
    /// exactly when causal evidence arrives, because that is the only moment
    /// anything about a transmission has changed. The other absorb seams —
    /// [`Self::absorb_bar`], [`Self::absorb_news`], [`Self::absorb_fundamental`],
    /// [`Self::absorb_macro`], [`Self::absorb_alternative_data`] — carry no
    /// reading of a transmission at all, and triggering on them would be
    /// actively wrong twice over: a pass over every edge per bar, arriving at
    /// the numbers already held, and every link marked decayed on a feed tick
    /// that said nothing about any of them. A price moving is not evidence
    /// that a mechanism changed; treating it as such is how a correlation
    /// becomes a thesis.
    ///
    /// # The horizon is the contract's
    ///
    /// [`CAUSAL_GRAPH_HORIZON`](qip_contracts::degradation::CAUSAL_GRAPH_HORIZON),
    /// not a second number chosen here. Re-estimating over a wider window
    /// would refresh the very fact `CausalGraphFreshness::assess` then judges
    /// against the narrower one — the graph would read fresh at the centre on
    /// evidence the centre's own rule calls too old, and two claims about the
    /// same fact disagree with the louder one winning.
    ///
    /// Records what the re-estimation did in the journal, once per strength
    /// that moved and once per link the *first* time it is found unsupported,
    /// so the discovery stage sees a link losing its evidence and a repeated
    /// re-estimation does not repeat the entry. Returns the full report:
    /// decayed links are the caller's to act on, not a log line.
    pub fn absorb_causal_support(
        &mut self,
        claim: SupportingClaim,
        now: Timestamp,
    ) -> Result<Reestimation> {
        self.retain_causal_support(claim);
        let report = self.causal.reestimate(
            self.causal_support.iter().cloned(),
            qip_contracts::degradation::CAUSAL_GRAPH_HORIZON,
            now,
        )?;
        for update in &report.updated {
            self.journal.push(Change::new(
                ChangeKind::BeliefRevised,
                format!("{}->{}", update.cause, update.effect),
                format!(
                    "{} strength re-estimated from {} claim(s): {:.3} to {:.3}",
                    update.mechanism.as_str(),
                    update.claims,
                    update.previous,
                    update.updated
                ),
                (update.updated - update.previous).abs(),
                now,
            ));
        }
        for edge in &report.decayed {
            if edge.previously_marked.is_some() {
                continue;
            }
            self.journal.push(Change::new(
                ChangeKind::BeliefRevised,
                format!("{}->{}", edge.cause, edge.effect),
                format!(
                    "no claim inside the horizon supports this {} link; its newest evidence is \
                     from {}",
                    edge.mechanism.as_str(),
                    edge.recorded_at.to_rfc3339()
                ),
                edge.transmission,
                now,
            ));
        }
        Ok(report)
    }

    /// The causal evidence retained for re-estimation, oldest first.
    pub fn causal_support(&self) -> &VecDeque<SupportingClaim> {
        &self.causal_support
    }

    /// Retain a supporting claim, evicting the oldest to stay bounded.
    fn retain_causal_support(&mut self, claim: SupportingClaim) {
        while self.causal_support.len() >= CAUSAL_SUPPORT_RETAINED {
            self.causal_support.pop_front();
        }
        self.causal_support.push_back(claim);
    }

    /// Absorb a news item: resolve its entities, index it, update sentiment.
    ///
    /// # What is refused, and why whole (WORLD-057)
    ///
    /// The headline becomes an event node's label, the item id its node id,
    /// the provenance source every fact's source and every mention possibly
    /// an entity's name, so each is held to [`crate::graph::EXCERPT_LIMIT`]
    /// here, in the form the graph will see it, before the resolver, the
    /// graph, the index or the journal has seen the item. An item carrying a
    /// body in any of them is refused whole rather than truncated: a
    /// truncated article is still a copied excerpt, and an item half-written
    /// (the index entry kept, the facts dropped) is a record nobody can
    /// reason about. The caller reports the refusal; a dropped item looks
    /// exactly like a feed that never published.
    pub fn absorb_news(&mut self, item: &NewsItem, context: &Context) -> Result<Vec<String>> {
        let event_id = format!("news:{}", item.item_id);
        refuse_a_body("a news item", "headline", &item.headline)?;
        refuse_a_body("a news item", "item id", &event_id)?;
        refuse_a_body("a news item", "provenance source", &item.provenance.source)?;
        for mention in &item.entities {
            refuse_a_body("a news item", "entity mention", &mention.text)?;
        }

        let now = context.now();
        let mut resolved = Vec::new();

        for mention in &item.entities {
            let record = EntityRecord::new(
                format!("{}:{}", item.item_id, mention.text),
                EntityKind::Company,
                &mention.text,
                item.provenance.source.clone(),
                item.published_at,
            );
            let (decision, _) = self.resolver.resolve(&record, context);
            if let Some(entity_id) = decision.entity_id() {
                let id = entity_id.as_str().to_string();
                // The mention's own confidence is the claim's confidence. A
                // mention whose confidence or provenance source the graph
                // refuses (out of range, NaN, no source) is dropped whole,
                // before any node is written: it used to be stored at 1.0.
                let Ok(concerns) = Fact::new(
                    Relationship::new(
                        &event_id,
                        &id,
                        RelationshipKind::ConcernsEntity,
                        mention.confidence,
                        item.provenance.source.clone(),
                    ),
                    item.published_at,
                    now,
                    mention.confidence,
                ) else {
                    continue;
                };
                if self.graph.node(&id).is_none()
                    && let Some(entity) = self.resolver.get(entity_id)
                {
                    let node = Node::entity(&id, entity.kind, &entity.canonical_name, now);
                    self.graph.add_node(node)?;
                }
                resolved.push(id.clone());

                // The item becomes an event node linked to the entity: it
                // happened when it was published and was learned now, and
                // the node carries both (WORLD-003).
                if self.graph.node(&event_id).is_none() {
                    self.graph.add_node(
                        Node::event(&event_id, &item.headline, item.published_at, now)
                            .with_attribute("source", item.source.as_str()),
                    )?;
                }
                self.graph.assert_fact(concerns);

                // Sentiment is a feature of the entity, available when the item
                // was published rather than when it was written.
                if mention.is_primary {
                    self.features.record(
                        "sentiment",
                        &id,
                        FeatureValue {
                            value: item.sentiment.effective(),
                            valid_at: item.published_at,
                            available_at: item.published_at,
                            confidence: item.evidential_weight(),
                            imputed: item.quality.is_imputed,
                            sources: vec!["world_stream:news".to_string()],
                        },
                    );
                }
            }
        }

        // The headline, and the manifest's locator so a reader can go and get
        // the article this platform did not keep. The full text used to be
        // indexed here; it reached this working set because `NewsItem` carried
        // it, and `NewsItem` carried it into the permanent event log as well —
        // blueprint §56.4 rules 34 and 36 forbid exactly that, and the record
        // now holds a hash and an address instead. Nothing lost a reader in
        // the change: `WorldModel::search_as_of` has no caller outside this
        // crate and its tests.
        self.index.add(
            Document::new(
                format!("news:{}", item.item_id),
                item.headline.clone(),
                item.published_at,
            )
            .with_attribute("source", item.source.as_str())
            .with_attribute("kind", "news")
            .with_attribute("original", item.manifest.locator())
            .with_reliability(item.evidential_weight()),
        );

        if item.sentiment.is_material() {
            self.journal.push(Change::new(
                ChangeKind::EntityUpdated,
                resolved
                    .first()
                    .cloned()
                    .unwrap_or_else(|| item.item_id.clone()),
                format!("material news: {}", item.headline),
                item.sentiment.effective().abs().clamp(0.0, 1.0),
                item.published_at,
            ));
        }

        Ok(resolved)
    }

    /// Absorb a reported fundamental as point-in-time features.
    pub fn absorb_fundamental(&mut self, update: &FundamentalUpdate) {
        // A fundamental is true for the period it covers but only usable when
        // it is published, which is what the two timestamps record. Whether
        // the vendor observed it or filled it in travels with it: a value
        // stamped observed here regardless of `quality.is_imputed` reads
        // downstream as a reported number, and no point-in-time query can
        // tell the two apart afterwards.
        let value = FeatureValue {
            value: update.value.to_f64(),
            valid_at: update.period_end,
            available_at: update.provenance.ingestion_time,
            confidence: update.quality.score(),
            imputed: update.quality.is_imputed,
            sources: vec!["world_stream:fundamental".to_string()],
        };
        self.features
            .record(&update.metric, &update.entity_id, value);

        if let Some(surprise) = update.surprise() {
            self.features.record(
                &format!("{}_surprise", update.metric),
                &update.entity_id,
                FeatureValue {
                    value: surprise,
                    valid_at: update.period_end,
                    available_at: update.provenance.ingestion_time,
                    confidence: update.quality.score(),
                    imputed: update.quality.is_imputed,
                    sources: vec!["world_stream:fundamental".to_string()],
                },
            );
            // The predicate that owns this comparison, rather than a second
            // copy of it written here. See [`MATERIAL_FUNDAMENTAL_SURPRISE`].
            if update.is_significant_surprise(MATERIAL_FUNDAMENTAL_SURPRISE) {
                self.journal.push(Change::new(
                    ChangeKind::FeatureMoved,
                    update.entity_id.clone(),
                    format!(
                        "{} surprised consensus by {:.1}%",
                        update.metric,
                        surprise * 100.0
                    ),
                    surprise.abs().clamp(0.0, 1.0),
                    update.provenance.ingestion_time,
                ));
            }
        }
    }

    /// Absorb a macro observation.
    ///
    /// Every release lands under [`names::MACRO_LEVEL`] keyed by the vendor's
    /// series id — the raw record. A release the vocabulary recognises
    /// ([`MacroSeries::recognise`]) also lands under the analyst's name keyed
    /// by the observation's region, which is the key the macro analyst reads
    /// by: the instrument's geography. Until this second write existed the
    /// macro analyst had never once found a series, on any deployment.
    ///
    /// # The raw write decides for the whole observation
    ///
    /// [`names::MACRO_LEVEL`] keyed by the series id is written first and its
    /// outcome is the verdict: if the store will not key by this series, the
    /// analyst's copy is not written, no surprise is recorded, and — the part
    /// that matters most — nothing is journalled. A journal entry interpolates
    /// the series id into a sentence that reaches the UNDERSTAND stage detail
    /// and the console, so a key too hostile or too long to be a store key is
    /// exactly a key too hostile to render. The store counts what it refused
    /// ([`FeatureStore::refusals`], surfaced by [`Self::statistics`]); this is
    /// where the refusal stops being about one map and becomes about the
    /// record.
    pub fn absorb_macro(&mut self, observation: &MacroObservation) {
        // A synthetic tape's release is labelled at its source, so every
        // reader of its level or surprise can tell it was simulated
        // (ADR 0256).
        let mut sources = vec!["world_stream:macro".to_string()];
        if observation.provenance.licensing == qip_financial::quality::LicensingClass::Synthetic {
            sources.push(crate::now::MACRO_SIMULATED_SOURCE.to_string());
        }
        let value = FeatureValue {
            value: observation.value,
            valid_at: observation.reference_date,
            available_at: observation.provenance.ingestion_time,
            confidence: observation.quality.score(),
            imputed: observation.quality.is_imputed,
            sources: sources.clone(),
        };
        if self
            .features
            .record(names::MACRO_LEVEL, &observation.series_id, value.clone())
            .is_refused()
        {
            return;
        }
        if let Some(series) = MacroSeries::recognise(&observation.series_id, &observation.region) {
            self.features
                .record(series.feature(), &observation.region, value);
        }
        if let Some(surprise) = observation.surprise() {
            self.features.record(
                names::MACRO_SURPRISE,
                &observation.series_id,
                FeatureValue {
                    value: surprise,
                    valid_at: observation.reference_date,
                    available_at: observation.provenance.ingestion_time,
                    confidence: observation.quality.score(),
                    imputed: observation.quality.is_imputed,
                    sources,
                },
            );
            if surprise.abs() > 0.1 {
                self.journal.push(Change::new(
                    ChangeKind::FeatureMoved,
                    observation.series_id.clone(),
                    format!("{} surprised by {surprise:+.2}", observation.series_id),
                    surprise.abs().clamp(0.0, 1.0),
                    observation.provenance.ingestion_time,
                ));
            }
        }
    }

    /// Absorb an alternative-data reading as a point-in-time feature.
    ///
    /// A reading whose metric the vocabulary names lands under that name,
    /// keyed by the reading's subject, in the series whose definition names
    /// the dataset as its producer — the dataset travels as provenance, not
    /// as a path prefix nothing reads. A metric the vocabulary does not name
    /// is still recorded, under `alt/{dataset}/{metric}`, because a dataset
    /// nobody has vocabularised must not vanish; nothing reads it, and the
    /// name says so.
    ///
    /// Refused, not stored: a vocabulary metric from a dataset other than the
    /// one the vocabulary holds it under. The analyst's licence check is by
    /// dataset, so a reading laundered under the licensed name would pass
    /// it. The refusal names both datasets and what to do instead.
    pub fn absorb_alternative_data(&mut self, point: &AlternativeDataPoint) -> Result<()> {
        let value = FeatureValue {
            value: point.value,
            valid_at: point.observed_at,
            available_at: point.provenance.ingestion_time,
            confidence: point.quality.score(),
            imputed: point.quality.is_imputed,
            sources: vec!["world_stream:alternative".to_string()],
        };
        match AltMetric::recognise(&point.dataset, &point.metric)? {
            Some(metric) => {
                self.features
                    .record(metric.feature(), &point.subject_id, value);
            }
            None => {
                let feature = format!("alt/{}/{}", point.dataset, point.metric);
                if self.features.definition(&feature).is_none() {
                    self.features.define(
                        Feature::new(
                            &feature,
                            "alternative data series outside the vocabulary; read by nothing",
                            point.dataset.clone(),
                        )
                        .with_staleness(Duration::from_days(30)),
                    );
                }
                self.features.record(&feature, &point.subject_id, value);
            }
        }
        Ok(())
    }

    /// Absorb a bar as price and volume features.
    /// Absorb a bar, stating when this platform could first have acted on it.
    ///
    /// `known_at` is not the bar's close time. A bar closes at the venue and
    /// arrives here later — over a wire, through a vendor, after a batch — and
    /// the gap is routinely hundreds of milliseconds. Stamping availability at
    /// the close would make every feature derived from the bar readable before
    /// it existed, which is a look-ahead a point-in-time read cannot catch
    /// because the record itself claims to have been available.
    ///
    /// A caller computing a bar from ticks it has already absorbed passes the
    /// close time and is right to; a caller reading a feed passes the arrival
    /// time. Requiring the argument is what makes the difference a decision
    /// rather than a default nobody revisits.
    ///
    /// A `known_at` before the close is clamped forward: a bar cannot have
    /// been knowable before the period it summarises had finished, and the
    /// combination always means a clock or a parser rather than a fast feed.
    pub fn absorb_bar(&mut self, bar: &Bar, known_at: Timestamp) {
        let object = bar.object_id.as_str();
        let valid_at = bar.close_time();
        let available_at = if known_at < valid_at {
            valid_at
        } else {
            known_at
        };
        self.features.record(
            "close",
            object,
            FeatureValue::new(bar.close.to_f64(), valid_at, available_at),
        );
        self.features.record(
            "volume",
            object,
            FeatureValue::new(bar.volume.to_f64(), valid_at, available_at),
        );
    }

    /// Absorb many bars in one pass, each with its own knowability instant.
    ///
    /// Exactly [`WorldModel::absorb_bar`]'s semantics — the same clamp, the
    /// same two features — batched so that a feed handing over history costs
    /// one merge per series rather than one sorted insert per bar. History
    /// typically arrives newest-first, which is the worst case for repeated
    /// insertion: each bar would move everything already stored, and at feed
    /// rates that quadratic cost is what separates absorbing a replay from
    /// timing out on it.
    pub fn absorb_bars<'a>(&mut self, bars: impl IntoIterator<Item = (&'a Bar, Timestamp)>) {
        let mut closes: BTreeMap<String, Vec<FeatureValue>> = BTreeMap::new();
        let mut volumes: BTreeMap<String, Vec<FeatureValue>> = BTreeMap::new();
        for (bar, known_at) in bars {
            let valid_at = bar.close_time();
            // The same clamp as `absorb_bar`, for the same reason: a bar
            // cannot have been knowable before the period it summarises had
            // finished.
            let available_at = if known_at < valid_at {
                valid_at
            } else {
                known_at
            };
            let object = bar.object_id.as_str().to_string();
            closes
                .entry(object.clone())
                .or_default()
                .push(FeatureValue::new(
                    bar.close.to_f64(),
                    valid_at,
                    available_at,
                ));
            volumes.entry(object).or_default().push(FeatureValue::new(
                bar.volume.to_f64(),
                valid_at,
                available_at,
            ));
        }
        for (subject, values) in closes {
            self.features.record_many("close", &subject, values);
        }
        for (subject, values) in volumes {
            self.features.record_many("volume", &subject, values);
        }
    }

    /// Recompute realised volatility for an object from its close history.
    pub fn recompute_volatility(&mut self, object_id: &str, window: usize, now: Timestamp) {
        let history = self.features.history("close", object_id, now);
        if history.len() < window + 1 {
            return;
        }
        let closes: Vec<f64> = history
            .iter()
            .rev()
            .take(window + 1)
            .rev()
            .map(|v| v.value)
            .collect();
        let returns = qip_numerics::stats::log_returns(&closes);
        if returns.len() < 2 {
            return;
        }
        // Annualised from daily observations.
        let volatility = qip_numerics::stats::stddev(&returns) * 252.0f64.sqrt();
        self.features.record(
            "realised_volatility_20d",
            object_id,
            FeatureValue::new(volatility, now, now),
        );
    }

    /// Retrieve evidence relevant to a query, as known at a point in time.
    pub fn retrieve(&self, query: &str, limit: usize, as_of: Timestamp) -> Vec<RetrievalResult> {
        self.index.search_as_of(query, limit, as_of)
    }

    /// Propagate a shock through the causal graph.
    pub fn propagate(
        &self,
        origin: &str,
        shock: f64,
        max_order: usize,
        at: Timestamp,
        known_at: Timestamp,
    ) -> PropagationResult {
        // A tenth of a percent of the original move is the floor: below that,
        // an "effect" is indistinguishable from the noise in any price.
        self.causal
            .propagate(origin, shock, max_order, 0.001, at, known_at)
    }

    /// The state of the world as believed at a point in both time dimensions.
    pub fn state_at(&self, valid_at: Timestamp, known_at: Timestamp) -> WorldState {
        let facts = self.graph.facts_at(valid_at, known_at);
        let features: BTreeMap<String, f64> = self
            .features
            .definitions()
            .flat_map(|definition| {
                self.features
                    .cross_section(&definition.name, valid_at, known_at)
                    .into_iter()
                    .map(move |(subject, value)| {
                        (format!("{}/{}", definition.name, subject), value)
                    })
            })
            .collect();

        WorldState {
            valid_at,
            known_at,
            entity_count: self.graph.nodes_of_kind(NodeKind::Entity).len(),
            object_count: self.graph.nodes_of_kind(NodeKind::FinancialObject).len(),
            relationship_count: facts.len(),
            causal_claim_count: self
                .causal
                .edges()
                .iter()
                .filter(|e| e.recorded_at <= known_at)
                .count(),
            contradiction_count: self.graph.contradictions_at(known_at).len(),
            features,
            hubs: self
                .graph
                .most_connected(5, valid_at, known_at)
                .into_iter()
                .map(|(node, degree)| (node.id.clone(), degree))
                .collect(),
        }
    }

    /// What changed between two instants.
    pub fn diff(&self, from: Timestamp, to: Timestamp) -> WorldDiff {
        let mut changes: Vec<Change> = self
            .journal
            .iter()
            .filter(|c| c.at > from && c.at <= to)
            .cloned()
            .collect();

        // Feature moves are computed rather than journalled, because a value
        // changing is only interesting relative to its own history.
        for definition in self.features.definitions() {
            let before = self.features.cross_section(&definition.name, from, from);
            let after = self.features.cross_section(&definition.name, to, to);
            let previous: BTreeMap<&String, f64> = before.iter().map(|(s, v)| (s, *v)).collect();
            for (subject, value) in &after {
                let Some(old) = previous.get(subject) else {
                    continue;
                };
                if old.abs() < 1e-12 {
                    continue;
                }
                let relative = (value - old) / old.abs();
                if relative.abs() < 0.02 {
                    continue;
                }
                changes.push(Change::new(
                    ChangeKind::FeatureMoved,
                    format!("{}/{subject}", definition.name),
                    format!(
                        "{} for {subject} moved {:+.1}%",
                        definition.name,
                        relative * 100.0
                    ),
                    relative.abs().clamp(0.0, 1.0),
                    to,
                ));
            }
        }

        changes.sort_by(|a, b| {
            a.at.cmp(&b.at)
                .then_with(|| a.subject.cmp(&b.subject))
                .then_with(|| a.description.cmp(&b.description))
        });
        WorldDiff { from, to, changes }
    }

    /// Absorbed-record counts, for the system surface.
    pub fn statistics(&self) -> BTreeMap<String, usize> {
        BTreeMap::from([
            ("nodes".to_string(), self.graph.node_count()),
            ("facts".to_string(), self.graph.fact_count()),
            ("causal_claims".to_string(), self.causal.len()),
            // Inside `causal_claims`, not beside it: a retired edge stays in
            // the graph (ADR 0087), so the total alone reads the same before
            // and after a retirement, and a surface that showed only the
            // total would show a graph that never lost a claim.
            (
                "causal_claims_retired".to_string(),
                self.causal
                    .edges()
                    .iter()
                    .filter(|e| e.is_retired())
                    .count(),
            ),
            ("features".to_string(), self.features.feature_count()),
            ("feature_values".to_string(), self.features.value_count()),
            // Both dimensions of the feature store, because they fail
            // differently: `feature_values` grows within a series and is
            // bounded by eviction, `feature_series` grows by key and is
            // bounded by refusal. A store at its series limit reads exactly
            // like a healthy one on the value count alone.
            ("feature_series".to_string(), self.features.series_count()),
            (
                "feature_keys_refused".to_string(),
                usize::try_from(self.features.refusals()).unwrap_or(usize::MAX),
            ),
            ("entities".to_string(), self.resolver.len()),
            ("documents".to_string(), self.index.len()),
            ("changes".to_string(), self.journal.len()),
        ])
    }
}

/// Seed the demo world: the companies, their supply chain, and the causal
/// claims that let a shock at one propagate to the others.
pub fn seed_demo_world(model: &mut WorldModel, context: &Context) -> Result<()> {
    let now = context.now();
    let known_from = now.saturating_sub(Duration::from_days(365));

    for (entity_id, name, country, sector) in [
        (
            "ent-northwind",
            "Northwind Semiconductor Corporation",
            "US",
            "information_technology",
        ),
        (
            "ent-vantage",
            "Vantage Devices Incorporated",
            "US",
            "information_technology",
        ),
        ("ent-kestrel", "Kestrel Materials PLC", "GB", "materials"),
        ("ent-meridian", "Meridian Energy Holdings", "US", "energy"),
        ("ent-atlas", "Atlas Federal Bancorp", "US", "financials"),
    ] {
        let entity = Entity::new(
            qip_core::EntityId::from_string(entity_id),
            EntityKind::Company,
            name,
            known_from,
        )
        .with_country(country)
        .with_attribute("sector", sector);
        model.add_entity(entity)?;
    }

    for (entity_id, name) in [("ctry-us", "United States"), ("ctry-gb", "United Kingdom")] {
        model.add_entity(Entity::new(
            qip_core::EntityId::from_string(entity_id),
            EntityKind::Country,
            name,
            known_from,
        ))?;
    }

    // The supply chain: Kestrel supplies Northwind, which supplies Vantage.
    model.relate(
        Relationship::new(
            "ent-kestrel",
            "ent-northwind",
            RelationshipKind::Supplies,
            0.35,
            "filings",
        ),
        known_from,
        known_from,
        0.9,
    )?;
    model.relate(
        Relationship::new(
            "ent-northwind",
            "ent-vantage",
            RelationshipKind::Supplies,
            0.55,
            "filings",
        ),
        known_from,
        known_from,
        0.92,
    )?;
    model.relate(
        Relationship::new(
            "ent-northwind",
            "ent-meridian",
            RelationshipKind::Competitor,
            0.1,
            "research",
        ),
        known_from,
        known_from,
        0.4,
    )?;
    for (entity, country) in [
        ("ent-northwind", "ctry-us"),
        ("ent-vantage", "ctry-us"),
        ("ent-meridian", "ctry-us"),
        ("ent-atlas", "ctry-us"),
        ("ent-kestrel", "ctry-gb"),
    ] {
        model.relate(
            Relationship::new(
                entity,
                country,
                RelationshipKind::DomiciledIn,
                1.0,
                "reference",
            ),
            known_from,
            known_from,
            1.0,
        )?;
    }

    // Causal claims. Each carries a mechanism, a lag and evidence.
    model.claim_causal(
        CausalEdge::new(
            "ent-northwind",
            "ent-vantage",
            Mechanism::SupplyChain,
            0.45,
            Duration::from_days(3),
            known_from,
        )?
        .with_confidence(0.75)?
        .with_evidence(vec!["filing:vantage-10k-supplier-concentration".into()]),
    )?;
    model.claim_causal(
        CausalEdge::new(
            "ent-kestrel",
            "ent-northwind",
            Mechanism::InputCost,
            0.30,
            Duration::from_days(7),
            known_from,
        )?
        .with_confidence(0.65)?
        .with_evidence(vec!["filing:northwind-10k-input-costs".into()]),
    )?;
    model.claim_causal(
        CausalEdge::new(
            "ent-northwind",
            "ent-meridian",
            Mechanism::CompetitiveSubstitution,
            0.15,
            Duration::from_days(5),
            known_from,
        )?
        .with_confidence(0.45)?
        .with_evidence(vec!["research:sector-substitution-note".into()]),
    )?;
    model.claim_causal(
        CausalEdge::new(
            "US.CPI.YOY",
            "ent-atlas",
            Mechanism::DiscountRate,
            0.55,
            Duration::from_days(1),
            known_from,
        )?
        .with_confidence(0.8)?
        .with_evidence(vec!["research:bank-rate-sensitivity".into()]),
    )?;

    Ok(())
}

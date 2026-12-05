//! Non-market intelligence inputs: news, fundamentals, macro and alternative
//! data.
//!
//! These are the records the Deep Brain reasons over. They live beside the
//! financial object model rather than inside an ingestion service because both
//! producers and consumers need the vocabulary: an adapter emits them, the
//! world model absorbs them, and the reasoning engine cites them as evidence.
//!
//! Every record carries [`crate::quality::Provenance`], so a thesis can always
//! be traced back to the exact source and timestamp of what it rests on.

use qip_core::{Decimal, Timestamp};
use qip_events::{EventBody, Topic};
use serde::{Deserialize, Serialize};

use crate::identifiers::Identifiers;
use crate::manifest::SourceManifest;
use crate::quality::{DataQuality, Provenance};

/// Directional reading of a piece of text, in `[-1, 1]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct Sentiment {
    /// Negative through positive.
    pub polarity: f64,
    /// How confident the scorer is, in `[0, 1]`.
    pub confidence: f64,
    /// Whether the item is a surprise relative to expectations, in `[0, 1]`.
    pub novelty: f64,
}

impl Sentiment {
    pub fn neutral() -> Self {
        Self {
            polarity: 0.0,
            confidence: 0.5,
            novelty: 0.0,
        }
    }

    /// Polarity weighted by confidence — what downstream models should use, so
    /// a confident mild reading outranks an uncertain extreme one.
    pub fn effective(&self) -> f64 {
        self.polarity.clamp(-1.0, 1.0) * self.confidence.clamp(0.0, 1.0)
    }

    pub fn is_material(&self) -> bool {
        self.effective().abs() > 0.3 && self.novelty > 0.3
    }
}

/// What kind of thing an entity is.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    #[default]
    Company,
    Person,
    Country,
    Sector,
    Industry,
    Commodity,
    Currency,
    Index,
    Venue,
    CentralBank,
    Regulator,
    Fund,
    SupplyChain,
    Product,
    Contract,
    Weather,
    Logistics,
    Market,
}

impl EntityKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Company => "company",
            Self::Person => "person",
            Self::Country => "country",
            Self::Sector => "sector",
            Self::Industry => "industry",
            Self::Commodity => "commodity",
            Self::Currency => "currency",
            Self::Index => "index",
            Self::Venue => "venue",
            Self::CentralBank => "central_bank",
            Self::Regulator => "regulator",
            Self::Fund => "fund",
            Self::SupplyChain => "supply_chain",
            Self::Product => "product",
            Self::Contract => "contract",
            Self::Weather => "weather",
            Self::Logistics => "logistics",
            Self::Market => "market",
        }
    }
}

/// An entity named in a document, with where and how strongly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntityMention {
    /// Surface form as it appeared in the text.
    pub text: String,
    /// What kind of thing the entity is.
    #[serde(default)]
    pub kind: EntityKind,
    /// Resolved canonical entity, once identity resolution has run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    /// Confidence in the resolution, in `[0, 1]`.
    pub confidence: f64,
    /// Whether the entity is the subject of the document or merely referenced.
    pub is_primary: bool,
    /// Identifiers the entity is known by in various systems.
    #[serde(
        default,
        skip_serializing_if = "crate::identifiers::Identifiers::is_empty"
    )]
    pub identifiers: Identifiers,
    /// Sentiment directed at this entity specifically, which can differ from
    /// the document's overall tone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sentiment: Option<Sentiment>,
}

/// Where a document came from, which governs how much weight it earns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NewsSource {
    /// Statutory filing: the highest-reliability source.
    RegulatoryFiling,
    /// Company press release or investor communication.
    CompanyAnnouncement,
    /// Central bank or government statistical release.
    OfficialStatistics,
    /// Established newswire.
    Newswire,
    /// Sell-side or independent research.
    Research,
    /// Earnings call or investor presentation transcript.
    Transcript,
    /// Social or forum content.
    Social,
}

impl NewsSource {
    /// Prior weight on the source's reliability, in `[0, 1]`.
    ///
    /// Used as the starting confidence for evidence drawn from it. A filing is
    /// a legal statement; a forum post is a rumour. The reasoning engine must
    /// not treat them alike.
    pub fn reliability(&self) -> f64 {
        match self {
            Self::RegulatoryFiling => 0.98,
            Self::OfficialStatistics => 0.97,
            Self::CompanyAnnouncement => 0.9,
            Self::Transcript => 0.88,
            Self::Newswire => 0.82,
            Self::Research => 0.7,
            Self::Social => 0.25,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::RegulatoryFiling => "regulatory_filing",
            Self::CompanyAnnouncement => "company_announcement",
            Self::OfficialStatistics => "official_statistics",
            Self::Newswire => "newswire",
            Self::Research => "research",
            Self::Transcript => "transcript",
            Self::Social => "social",
        }
    }
}

/// A textual item: filing, release, wire story, transcript.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NewsItem {
    pub item_id: String,
    pub headline: String,
    /// Where the article text is, and what it hashed to when it was read.
    ///
    /// **Not the text.** This record is an [`EventBody`]: every news item the
    /// platform ingested was copied verbatim into the hash-chained event log,
    /// which is permanent and sealed against edit, so a vendor's licensed,
    /// non-displayable prose went in and could never come out. Blueprint §7.2
    /// and §56.4 rules 34 and 36 say the opposite — retain the entities, the
    /// facts and a manifest with a content hash; discard the copy — and this
    /// field is the type system holding that line rather than a reviewer
    /// holding it: with no `String` to put the article in, no adapter can
    /// archive one by writing the obvious code.
    ///
    /// The headline stays because it is what the platform *says* about the
    /// document — the graph's node label, the catalyst's description — and a
    /// node labelled by a hash is a node no operator can read.
    pub manifest: SourceManifest,
    pub source: NewsSource,
    /// When the item was published.
    pub published_at: Timestamp,
    pub entities: Vec<EntityMention>,
    pub sentiment: Sentiment,
    /// Free-form topic tags, e.g. `guidance`, `m&a`, `monetary_policy`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub topics: Vec<String>,
    pub provenance: Provenance,
    /// No `#[serde(default)]`: [`DataQuality::default`] is a *perfect*
    /// measurement, which clears [`crate::quality::DECISION_QUALITY_FLOOR`].
    /// A vendor that says nothing about quality must not produce the same
    /// record as one that measured everything.
    pub quality: DataQuality,
    /// Whether the source has become unretrievable (withdrawn, access denied,
    /// or unavailable). Any findings derived from this item should be marked
    /// as based on unretrievable evidence.
    #[serde(default)]
    pub evidence_unretrievable: bool,
}

impl NewsItem {
    /// Entities the item is actually about, as opposed to those merely named.
    pub fn primary_entities(&self) -> Vec<&EntityMention> {
        self.entities.iter().filter(|e| e.is_primary).collect()
    }

    /// How much weight this item deserves as evidence: source reliability,
    /// discounted by data quality and by how confidently entities resolved.
    pub fn evidential_weight(&self) -> f64 {
        let resolution = if self.entities.is_empty() {
            0.5
        } else {
            self.entities.iter().map(|e| e.confidence).sum::<f64>() / self.entities.len() as f64
        };
        self.source.reliability() * self.quality.score() * resolution
    }
}

impl EventBody for NewsItem {
    const TOPIC: Topic = Topic::NewsReceived;
    // 1 → 2: version 1 carried the article text in a `body` field and no
    // manifest. The two are not the same record with a field renamed — a v1
    // payload is a copy of a document and a v2 payload is a reference to one —
    // so a v1 record must fail to decode as v2 rather than arrive with an
    // invented hash. `Envelope::decode` refuses a payload whose version is
    // *higher* than the reader's; this direction is held by `manifest` having
    // no serde default, which is deliberate: a defaulted manifest would name
    // no source and hash nothing, and would read downstream as a document the
    // platform had referenced.
    const SCHEMA_VERSION: u32 = 2;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!("{}:{}", self.provenance.source, self.item_id))
    }
}

/// A reported company fundamental.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FundamentalUpdate {
    /// Canonical entity the figure belongs to.
    pub entity_id: String,
    /// Metric name, e.g. `revenue`, `eps_diluted`, `free_cash_flow`.
    pub metric: String,
    pub value: Decimal,
    /// Unit or currency code the value is expressed in.
    pub unit: String,
    /// End of the period the figure covers.
    pub period_end: Timestamp,
    pub period: FiscalPeriod,
    /// Consensus expectation, where one existed before the release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consensus: Option<Decimal>,
    /// Same metric for the prior comparable period.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_value: Option<Decimal>,
    /// True when the figure restates a previously reported one.
    #[serde(default)]
    pub is_restatement: bool,
    pub provenance: Provenance,
    /// No `#[serde(default)]`: [`DataQuality::default`] is a *perfect*
    /// measurement, which clears [`crate::quality::DECISION_QUALITY_FLOOR`].
    /// A vendor that says nothing about quality must not produce the same
    /// record as one that measured everything.
    pub quality: DataQuality,
    /// Whether the source has become unretrievable (withdrawn, access denied,
    /// or unavailable). Any models trained on this update should be marked
    /// as based on unretrievable evidence.
    #[serde(default)]
    pub evidence_unretrievable: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FiscalPeriod {
    Quarter,
    HalfYear,
    Year,
    TrailingTwelveMonths,
}

impl FundamentalUpdate {
    /// Surprise against consensus, as a fraction of the expectation.
    ///
    /// `None` when there was no consensus — an absent expectation is not a
    /// zero surprise, and conflating the two manufactures signal.
    pub fn surprise(&self) -> Option<f64> {
        let consensus = self.consensus?;
        if consensus.is_zero() {
            return None;
        }
        Some((self.value - consensus).to_f64() / consensus.abs().to_f64())
    }

    /// Growth against the prior comparable period.
    pub fn growth(&self) -> Option<f64> {
        let prior = self.prior_value?;
        if prior.is_zero() {
            return None;
        }
        Some((self.value - prior).to_f64() / prior.abs().to_f64())
    }

    /// Whether the surprise is large enough to be worth investigating.
    pub fn is_significant_surprise(&self, threshold: f64) -> bool {
        self.surprise().is_some_and(|s| s.abs() >= threshold)
    }
}

impl EventBody for FundamentalUpdate {
    const TOPIC: Topic = Topic::FundamentalUpdated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!(
            "{}:{}:{}:{}",
            self.entity_id,
            self.metric,
            self.period_end.as_nanos(),
            u8::from(self.is_restatement)
        ))
    }
}

/// A macroeconomic observation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MacroObservation {
    /// Series identifier, e.g. `US.CPI.YOY`, `EA.POLICY_RATE`.
    pub series_id: String,
    /// ISO country or region code.
    pub region: String,
    pub value: f64,
    pub unit: String,
    /// The date the observation refers to.
    pub reference_date: Timestamp,
    /// Consensus forecast ahead of the release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consensus: Option<f64>,
    /// Previously published value for the prior period.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<f64>,
    /// True when this revises an already-published figure.
    ///
    /// Revisions are the classic point-in-time trap: a backtest that reads the
    /// revised value is reading data that did not exist at decision time.
    #[serde(default)]
    pub is_revision: bool,
    pub provenance: Provenance,
    /// No `#[serde(default)]`: [`DataQuality::default`] is a *perfect*
    /// measurement, which clears [`crate::quality::DECISION_QUALITY_FLOOR`].
    /// A vendor that says nothing about quality must not produce the same
    /// record as one that measured everything.
    pub quality: DataQuality,
    /// Whether the source has become unretrievable (withdrawn, access denied,
    /// or unavailable). Any forecasts trained on this observation should be
    /// marked as based on unretrievable evidence.
    #[serde(default)]
    pub evidence_unretrievable: bool,
}

impl MacroObservation {
    /// Surprise against consensus, in the series' own units.
    pub fn surprise(&self) -> Option<f64> {
        self.consensus.map(|c| self.value - c)
    }

    /// Change against the previous published figure.
    pub fn change(&self) -> Option<f64> {
        self.previous.map(|p| self.value - p)
    }
}

impl EventBody for MacroObservation {
    const TOPIC: Topic = Topic::MacroUpdated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!(
            "{}:{}:{}",
            self.series_id,
            self.reference_date.as_nanos(),
            self.provenance.ingestion_time.as_nanos()
        ))
    }
}

/// A reading from a non-traditional dataset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AlternativeDataPoint {
    /// Dataset name, e.g. `satellite.parking_lot_counts`.
    pub dataset: String,
    /// Entity or region the reading concerns.
    pub subject_id: String,
    /// Metric within the dataset.
    pub metric: String,
    pub value: f64,
    pub unit: String,
    /// When the underlying phenomenon was observed.
    pub observed_at: Timestamp,
    /// Typical lead over the reported fundamental this proxies for, in days.
    ///
    /// The reason alternative data is bought at all: it is informative before
    /// the official number lands.
    #[serde(default)]
    pub lead_days: f64,
    /// Historical correlation with the fundamental it proxies for.
    #[serde(default)]
    pub proxy_correlation: f64,
    /// What official metric this is a proxy for, when it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxies_for: Option<String>,
    pub provenance: Provenance,
    /// No `#[serde(default)]`: [`DataQuality::default`] is a *perfect*
    /// measurement, which clears [`crate::quality::DECISION_QUALITY_FLOOR`].
    /// A vendor that says nothing about quality must not produce the same
    /// record as one that measured everything.
    pub quality: DataQuality,
    /// Whether the source has become unretrievable (withdrawn, access denied,
    /// or unavailable). Any strategies trained on this reading should be
    /// marked as based on unretrievable evidence.
    #[serde(default)]
    pub evidence_unretrievable: bool,
}

impl AlternativeDataPoint {
    /// Whether the reading is strong enough a proxy to act on.
    ///
    /// Alternative data is noisy and expensive; a weak proxy is worse than
    /// nothing because it looks like information.
    pub fn is_actionable(&self) -> bool {
        self.proxy_correlation.abs() >= 0.4
            && self.quality.meets(crate::quality::DECISION_QUALITY_FLOOR)
            && self.proxies_for.is_some()
    }
}

impl EventBody for AlternativeDataPoint {
    const TOPIC: Topic = Topic::AlternativeDataReceived;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!(
            "{}:{}:{}:{}",
            self.dataset,
            self.subject_id,
            self.metric,
            self.observed_at.as_nanos()
        ))
    }
}

/// A change to instrument reference data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReferenceDataUpdate {
    pub object_id: String,
    /// Field that changed, e.g. `lot_size`, `sector`, `venue`.
    pub field: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_value: Option<String>,
    pub new_value: String,
    pub effective_from: Timestamp,
    pub provenance: Provenance,
    /// Whether the source has become unretrievable (withdrawn, access denied,
    /// or unavailable). Any strategies using this reference data should be
    /// marked as based on unretrievable evidence.
    #[serde(default)]
    pub evidence_unretrievable: bool,
}

impl EventBody for ReferenceDataUpdate {
    const TOPIC: Topic = Topic::ReferenceDataUpdated;
    const SCHEMA_VERSION: u32 = 1;

    fn idempotency_key(&self) -> Option<String> {
        Some(format!(
            "{}:{}:{}",
            self.object_id,
            self.field,
            self.effective_from.as_nanos()
        ))
    }
}

/// Emitted when a record fails validation, so bad data is visible rather than
/// silently dropped.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DataQualityFailure {
    /// Adapter that produced the offending record.
    pub source: String,
    /// Topic the record would have been published on.
    pub intended_topic: String,
    /// Subject of the record, where identifiable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    pub issues: Vec<String>,
    pub detected_at: Timestamp,
    /// Whether the record was rejected outright or admitted with a lower score.
    pub rejected: bool,
}

impl EventBody for DataQualityFailure {
    const TOPIC: Topic = Topic::DataQualityFailed;
    const SCHEMA_VERSION: u32 = 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identifiers::IdentifierKind;

    #[test]
    fn entity_kind_variants_have_string_representations() {
        assert_eq!(EntityKind::Company.as_str(), "company");
        assert_eq!(EntityKind::Person.as_str(), "person");
        assert_eq!(EntityKind::Country.as_str(), "country");
        assert_eq!(EntityKind::Sector.as_str(), "sector");
        assert_eq!(EntityKind::Venue.as_str(), "venue");
        assert_eq!(EntityKind::CentralBank.as_str(), "central_bank");
        assert_eq!(EntityKind::SupplyChain.as_str(), "supply_chain");
        assert_eq!(EntityKind::Weather.as_str(), "weather");
    }

    #[test]
    fn entity_mention_includes_kind_and_identifiers() {
        let mention = EntityMention {
            text: "Apple Inc.".to_string(),
            kind: EntityKind::Company,
            entity_id: Some("entity_123".to_string()),
            confidence: 0.95,
            is_primary: true,
            identifiers: Identifiers::new().with(IdentifierKind::Isin, "US0378331005"),
            sentiment: None,
        };

        assert_eq!(mention.kind, EntityKind::Company);
        assert!(mention.identifiers.contains(IdentifierKind::Isin));
        assert_eq!(
            mention.identifiers.get(IdentifierKind::Isin),
            Some("US0378331005")
        );
    }

    #[test]
    fn same_name_different_kind_entities_are_distinct() {
        let company_mention = EntityMention {
            text: "Sterling".to_string(),
            kind: EntityKind::Company,
            entity_id: None,
            confidence: 0.8,
            is_primary: true,
            identifiers: Identifiers::new(),
            sentiment: None,
        };

        let currency_mention = EntityMention {
            text: "Sterling".to_string(),
            kind: EntityKind::Currency,
            entity_id: None,
            confidence: 0.9,
            is_primary: false,
            identifiers: Identifiers::new(),
            sentiment: None,
        };

        // Same text, different kind → entities should not be equal
        assert_ne!(company_mention, currency_mention);
        assert_ne!(company_mention.kind, currency_mention.kind);
    }

    #[test]
    fn entity_mention_kind_defaults_to_company() {
        let json = r#"{"text":"Test Corp","confidence":0.5,"is_primary":true}"#;
        let mention: EntityMention = serde_json::from_str(json).expect("deserialization");
        // Default kind should be Company when not specified
        assert_eq!(mention.kind, EntityKind::Company);
    }

    #[test]
    fn entity_mention_identifiers_skip_serialization_when_empty() {
        let mention = EntityMention {
            text: "Apple Inc.".to_string(),
            kind: EntityKind::Company,
            entity_id: Some("entity_123".to_string()),
            confidence: 0.95,
            is_primary: true,
            identifiers: Identifiers::new(),
            sentiment: None,
        };

        let json = serde_json::to_string(&mention).expect("serialization");
        // Empty identifiers should not appear in JSON
        assert!(!json.contains("identifiers"));
    }

    #[test]
    fn entity_mention_identifiers_included_in_serialization_when_present() {
        let mention = EntityMention {
            text: "Apple Inc.".to_string(),
            kind: EntityKind::Company,
            entity_id: Some("entity_123".to_string()),
            confidence: 0.95,
            is_primary: true,
            identifiers: Identifiers::new().with(IdentifierKind::Isin, "US0378331005"),
            sentiment: None,
        };

        let json = serde_json::to_string(&mention).expect("serialization");
        assert!(json.contains("identifiers"));
        assert!(json.contains("isin"));
    }

    #[test]
    fn news_item_with_different_kind_entities() {
        let mention_apple = EntityMention {
            text: "Apple".to_string(),
            kind: EntityKind::Company,
            entity_id: Some("company_apple".to_string()),
            confidence: 0.98,
            is_primary: true,
            identifiers: Identifiers::new().with(IdentifierKind::Isin, "US0378331005"),
            sentiment: Some(Sentiment {
                polarity: 0.3,
                confidence: 0.7,
                novelty: 0.5,
            }),
        };

        let mention_usd = EntityMention {
            text: "USD".to_string(),
            kind: EntityKind::Currency,
            entity_id: Some("currency_usd".to_string()),
            confidence: 1.0,
            is_primary: false,
            identifiers: Identifiers::new(),
            sentiment: None,
        };

        let entities = [mention_apple, mention_usd];

        assert_eq!(entities.len(), 2);
        assert_eq!(entities[0].kind, EntityKind::Company);
        assert_eq!(entities[1].kind, EntityKind::Currency);
    }

    /// R12-DATA-8011: the durable record of an ingested document has no field
    /// able to hold the source's text. `NewsItem` carried the article in a
    /// `body` field until schema version 2, and every story read went into
    /// the sealed event log for good; the type is now what holds the line, and
    /// this test is what notices when somebody puts a text field back — the
    /// obvious code for a new adapter that wants "the article" is to add one.
    ///
    /// Two checks, because each misses what the other catches. The key set is
    /// pinned exactly, so *any* new top-level field — however it is named —
    /// fails here and makes its author read this comment. And the article's
    /// own bytes must not appear anywhere in the serialised record, so a text
    /// field smuggled in under an innocent name, or into the manifest, fails
    /// too.
    #[test]
    fn an_ingested_news_item_serialises_no_field_able_to_hold_the_source_text() {
        let article: &[u8] = b"Fourth-quarter shipments rose nineteen percent on new contracts.";
        let at = Timestamp::from_millis(1_700_000_000_000);
        let item = NewsItem {
            item_id: "item-1".to_string(),
            headline: "Supplier raises outlook".to_string(),
            manifest: SourceManifest::of(
                "test-newswire",
                "http://vendor.test/docs#item-1",
                at,
                article,
                crate::manifest::ManifestV2::new(
                    None,
                    qip_contracts::governance::Entitlement::Granted {
                        dataset: "test-newswire".to_string(),
                        usage: qip_contracts::governance::Usage::Research,
                        expires_at: Timestamp::from_secs(4_000_000_000),
                    },
                    None,
                    Timestamp::from_secs(4_000_000_000),
                    "test-parser",
                    "1",
                    crate::manifest::Refetch::Locator,
                )
                .expect("six well-formed fields"),
            )
            .expect("a manifest of a non-empty read"),
            source: NewsSource::Newswire,
            published_at: at,
            entities: Vec::new(),
            sentiment: Sentiment {
                polarity: 0.4,
                confidence: 0.8,
                novelty: 0.5,
            },
            topics: vec!["guidance".to_string()],
            provenance: Provenance::new("test-newswire", at, at),
            quality: DataQuality::clean(),
            evidence_unretrievable: false,
        };
        let json = serde_json::to_value(&item).expect("a news item serialises");
        let keys: std::collections::BTreeSet<&str> = json
            .as_object()
            .expect("a news item serialises as an object")
            .keys()
            .map(String::as_str)
            .collect();
        // Premise: the record serialised the fields it has, not an empty shell
        // that would pass every absence check below.
        assert!(keys.contains("manifest") && keys.contains("headline"));
        let expected: std::collections::BTreeSet<&str> = [
            "item_id",
            "headline",
            "manifest",
            "source",
            "published_at",
            "entities",
            "sentiment",
            "topics",
            "provenance",
            "quality",
            "evidence_unretrievable",
        ]
        .into_iter()
        .collect();
        assert_eq!(
            keys, expected,
            "NewsItem's durable field set changed; a field able to hold source text must not \
             reach the event log (blueprint §7.2, §56.4 rules 34 and 36)"
        );
        for forbidden in ["body", "text", "html", "content", "article", "raw"] {
            assert!(
                !keys.contains(forbidden),
                "NewsItem serialised a `{forbidden}` field"
            );
        }
        let serialised = serde_json::to_string(&item).expect("a news item serialises");
        let source_text = std::str::from_utf8(article).expect("the fixture is UTF-8");
        assert!(
            !serialised.contains(source_text),
            "the article's own text reached the serialised record: {serialised}"
        );
    }
}

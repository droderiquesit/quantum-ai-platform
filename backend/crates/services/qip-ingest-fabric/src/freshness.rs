//! Freshness classes, targets and measured lag (R13-DATA-11021).
//!
//! Each source class declares a freshness class, a target and a crawl
//! cadence. A stale document used as current is a wrong fact with good
//! provenance, so freshness lag is measured, exported per class, and an
//! observation past its class target is marked stale and rejected as fresh
//! input.

use crate::coverage::SourceClass;
use qip_core::{Duration, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Freshness classes from blueprint §35.7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FreshnessClass {
    MarketVenueOnChain,
    NewsAndPublicWeb,
    FilingsRegulatoryCourts,
    OfficialStatisticsCentralBanks,
    RegistriesPatentsProcurement,
    CommerceAndPhysicalFeeds,
}

impl FreshnessClass {
    pub const ALL: [FreshnessClass; 6] = [
        Self::MarketVenueOnChain,
        Self::NewsAndPublicWeb,
        Self::FilingsRegulatoryCourts,
        Self::OfficialStatisticsCentralBanks,
        Self::RegistriesPatentsProcurement,
        Self::CommerceAndPhysicalFeeds,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MarketVenueOnChain => "market_venue_onchain",
            Self::NewsAndPublicWeb => "news_public_web",
            Self::FilingsRegulatoryCourts => "filings_regulatory_courts",
            Self::OfficialStatisticsCentralBanks => "official_statistics_central_banks",
            Self::RegistriesPatentsProcurement => "registries_patents_procurement",
            Self::CommerceAndPhysicalFeeds => "commerce_physical_feeds",
        }
    }

    /// Maximum age of an observation still treated as fresh for the class.
    pub fn target(self) -> Duration {
        match self {
            Self::MarketVenueOnChain => Duration::from_secs(60),
            Self::NewsAndPublicWeb => Duration::from_mins(30),
            Self::FilingsRegulatoryCourts => Duration::from_hours(1),
            Self::OfficialStatisticsCentralBanks => Duration::from_mins(15),
            Self::RegistriesPatentsProcurement => Duration::from_hours(24),
            Self::CommerceAndPhysicalFeeds => Duration::from_hours(12),
        }
    }

    /// Declared crawl cadence for the class.
    pub fn cadence(self) -> Duration {
        match self {
            Self::MarketVenueOnChain => Duration::from_secs(30),
            Self::NewsAndPublicWeb => Duration::from_mins(15),
            Self::FilingsRegulatoryCourts => Duration::from_mins(30),
            Self::OfficialStatisticsCentralBanks => Duration::from_mins(15),
            Self::RegistriesPatentsProcurement => Duration::from_hours(12),
            Self::CommerceAndPhysicalFeeds => Duration::from_hours(6),
        }
    }
}

/// The freshness class declared for each of the nine source classes.
pub fn class_for(source_class: SourceClass) -> FreshnessClass {
    match source_class {
        SourceClass::MarketAndReference | SourceClass::CryptoAndOnChain => {
            FreshnessClass::MarketVenueOnChain
        }
        SourceClass::MacroAndOfficialStatistics => FreshnessClass::OfficialStatisticsCentralBanks,
        SourceClass::CorporateAndLegal => FreshnessClass::FilingsRegulatoryCourts,
        SourceClass::NewsAndResearch | SourceClass::PublicWebAndCommunities => {
            FreshnessClass::NewsAndPublicWeb
        }
        SourceClass::Commerce | SourceClass::PhysicalWorld => {
            FreshnessClass::CommerceAndPhysicalFeeds
        }
        SourceClass::LicensedAlternative => FreshnessClass::RegistriesPatentsProcurement,
    }
}

/// Result of comparing an observation's age with its class target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreshnessAssessment {
    pub freshness_class: FreshnessClass,
    pub lag: Duration,
    pub target: Duration,
    pub stale: bool,
}

/// One measured freshness observation for the exported lag series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreshnessSample {
    pub source_id: String,
    pub source_class: SourceClass,
    pub freshness_class: FreshnessClass,
    pub lag: Duration,
    pub target: Duration,
    pub stale: bool,
}

/// Assess an observation whose publication time is `published_at` and whose
/// retrieval time is `retrieved_at`. A retrieval before publication is refused
/// rather than clamped: it is a clock or provenance defect.
pub fn assess(
    freshness_class: FreshnessClass,
    published_at: Timestamp,
    retrieved_at: Timestamp,
) -> Result<FreshnessAssessment> {
    if retrieved_at < published_at {
        return Err(Error::invalid(
            "an observation cannot be retrieved before it was published",
        ));
    }
    let lag = retrieved_at.since(published_at);
    let target = freshness_class.target();
    Ok(FreshnessAssessment {
        freshness_class,
        lag,
        target,
        stale: lag > target,
    })
}

/// A recorder for the exported freshness lag series.
#[derive(Debug, Clone, Default)]
pub struct FreshnessMonitor {
    samples: Vec<FreshnessSample>,
}

impl FreshnessMonitor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one observation and return its assessment.
    pub fn observe(
        &mut self,
        source_id: &str,
        source_class: SourceClass,
        published_at: Timestamp,
        retrieved_at: Timestamp,
    ) -> Result<FreshnessAssessment> {
        if source_id.trim().is_empty() {
            return Err(Error::invalid("a freshness observation needs a source id"));
        }
        let freshness_class = class_for(source_class);
        let assessment = assess(freshness_class, published_at, retrieved_at)?;
        self.samples.push(FreshnessSample {
            source_id: source_id.to_string(),
            source_class,
            freshness_class,
            lag: assessment.lag,
            target: assessment.target,
            stale: assessment.stale,
        });
        Ok(assessment)
    }

    /// Admit an observation only while it is fresh. A stale observation is
    /// refused so no later stage can treat it as fresh data.
    pub fn admit_as_fresh(
        &mut self,
        source_id: &str,
        source_class: SourceClass,
        published_at: Timestamp,
        retrieved_at: Timestamp,
    ) -> Result<FreshnessAssessment> {
        let assessment = self.observe(source_id, source_class, published_at, retrieved_at)?;
        if assessment.stale {
            return Err(Error::guard(format!(
                "{source_id}: observation lag {} exceeds {} freshness target {}",
                assessment.lag.as_millis(),
                assessment.freshness_class.label(),
                assessment.target.as_millis()
            )));
        }
        Ok(assessment)
    }

    pub fn samples(&self) -> &[FreshnessSample] {
        &self.samples
    }

    /// Export the freshness lag series per class as Prometheus exposition.
    pub fn export_series(&self) -> String {
        let mut by_class: BTreeMap<&'static str, Vec<&FreshnessSample>> = BTreeMap::new();
        for sample in &self.samples {
            by_class
                .entry(sample.freshness_class.label())
                .or_default()
                .push(sample);
        }
        let mut lines = Vec::new();
        for (label, samples) in by_class {
            for sample in samples {
                let seconds = sample.lag.as_secs_f64();
                lines.push(format!(
                    "qip_ingest_freshness_lag_seconds{{class=\"{label}\",source=\"{}\"}} {seconds:.3}",
                    sample.source_id
                ));
            }
        }
        lines.join("\n")
    }
}

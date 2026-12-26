//! Ingestion coverage, freshness, error and quarantine observability
//! (R13-OBS-11024).
//!
//! An ingestion fleet nobody can see cannot be operated or trusted. The
//! fabric reports coverage by region, language and class, freshness lag, fetch
//! and parse error rate, valid evidence per source, cost per useful evidence
//! item and quarantine count, with audit logs that trace a fetch by manifest
//! hash to the evidence it produced.

use crate::coverage::{Region, SourceClass};
use crate::freshness::FreshnessClass;
use qip_core::{Decimal, Duration, Error, Result};
use std::collections::BTreeMap;

/// The audit link from one fetch (by manifest hash) to one evidence item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceLink {
    pub manifest_hash: String,
    pub source_id: String,
    pub locator: String,
    pub evidence_id: String,
}

/// The ingestion observability recorder.
#[derive(Debug, Clone, Default)]
pub struct IngestionMetrics {
    coverage_by_region_language_class: BTreeMap<(Region, String, SourceClass), u64>,
    freshness_lag_seconds: BTreeMap<FreshnessClass, Vec<f64>>,
    fetches_total: u64,
    fetch_errors: u64,
    parse_errors: u64,
    valid_evidence_by_source: BTreeMap<String, u64>,
    total_cost: Decimal,
    useful_evidence: u64,
    quarantined_total: u64,
    audit: Vec<EvidenceLink>,
}

impl IngestionMetrics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_coverage(
        &mut self,
        region: Region,
        language: &str,
        class: SourceClass,
        cells: u64,
    ) -> Result<()> {
        if language.trim().is_empty() {
            return Err(Error::invalid("coverage metric needs a language"));
        }
        if cells == 0 {
            return Err(Error::invalid(
                "coverage metric cell count must be positive",
            ));
        }
        *self
            .coverage_by_region_language_class
            .entry((region, language.to_string(), class))
            .or_default() += cells;
        Ok(())
    }

    pub fn record_freshness(&mut self, class: FreshnessClass, lag: Duration) -> Result<()> {
        if lag.as_nanos() < 0 {
            return Err(Error::invalid("freshness lag cannot be negative"));
        }
        self.freshness_lag_seconds
            .entry(class)
            .or_default()
            .push(lag.as_secs_f64());
        Ok(())
    }

    pub fn record_fetch(&mut self) {
        self.fetches_total = self.fetches_total.saturating_add(1);
    }

    pub fn record_fetch_error(&mut self) {
        self.fetches_total = self.fetches_total.saturating_add(1);
        self.fetch_errors = self.fetch_errors.saturating_add(1);
    }

    pub fn record_parse_error(&mut self) {
        self.parse_errors = self.parse_errors.saturating_add(1);
    }

    pub fn record_evidence(
        &mut self,
        source_id: &str,
        evidence_id: &str,
        manifest_hash: &str,
        locator: &str,
    ) -> Result<()> {
        if source_id.trim().is_empty()
            || evidence_id.trim().is_empty()
            || manifest_hash.trim().is_empty()
            || locator.trim().is_empty()
        {
            return Err(Error::invalid(
                "an evidence audit link needs source, evidence, manifest hash and locator",
            ));
        }
        *self
            .valid_evidence_by_source
            .entry(source_id.to_string())
            .or_default() += 1;
        self.audit.push(EvidenceLink {
            manifest_hash: manifest_hash.to_string(),
            source_id: source_id.to_string(),
            locator: locator.to_string(),
            evidence_id: evidence_id.to_string(),
        });
        Ok(())
    }

    pub fn record_cost(&mut self, amount: Decimal) -> Result<()> {
        if amount < Decimal::ZERO {
            return Err(Error::invalid("recorded ingestion cost cannot be negative"));
        }
        self.total_cost += amount;
        Ok(())
    }

    pub fn record_useful_evidence(&mut self, count: u64) -> Result<()> {
        if count == 0 {
            return Err(Error::invalid("useful evidence count must be positive"));
        }
        self.useful_evidence = self
            .useful_evidence
            .checked_add(count)
            .ok_or_else(|| Error::numeric("useful evidence count overflow"))?;
        Ok(())
    }

    pub fn record_quarantine(&mut self) {
        self.quarantined_total = self.quarantined_total.saturating_add(1);
    }

    pub fn fetches_total(&self) -> u64 {
        self.fetches_total
    }

    pub fn fetch_error_rate(&self) -> f64 {
        if self.fetches_total == 0 {
            0.0
        } else {
            self.fetch_errors as f64 / self.fetches_total as f64
        }
    }

    pub fn parse_error_rate(&self) -> f64 {
        if self.fetches_total == 0 {
            0.0
        } else {
            self.parse_errors as f64 / self.fetches_total as f64
        }
    }

    pub fn quarantined_total(&self) -> u64 {
        self.quarantined_total
    }

    pub fn valid_evidence(&self, source_id: &str) -> u64 {
        self.valid_evidence_by_source
            .get(source_id)
            .copied()
            .unwrap_or(0)
    }

    /// Cost per useful evidence item. Undefined without useful evidence, and
    /// refused rather than reported as zero.
    pub fn cost_per_useful_evidence(&self) -> Result<Decimal> {
        if self.useful_evidence == 0 {
            return Err(Error::numeric(
                "cost per useful evidence is undefined with no useful evidence",
            ));
        }
        let count = Decimal::from_int(
            i64::try_from(self.useful_evidence)
                .map_err(|_| Error::numeric("useful evidence count is too large"))?,
        );
        self.total_cost
            .checked_div(count)
            .ok_or_else(|| Error::numeric("cost per useful evidence overflow"))
    }

    /// Trace a fetch by its manifest hash to the evidence it produced.
    pub fn trace_by_manifest_hash(&self, manifest_hash: &str) -> Result<&[EvidenceLink]> {
        let start = self
            .audit
            .iter()
            .position(|link| link.manifest_hash == manifest_hash);
        let Some(start) = start else {
            return Err(Error::not_found(format!(
                "no evidence is linked to manifest hash {manifest_hash}"
            )));
        };
        let end = self
            .audit
            .iter()
            .rposition(|link| link.manifest_hash == manifest_hash)
            .map(|index| index + 1)
            .unwrap_or(start + 1);
        Ok(&self.audit[start..end])
    }

    /// Export the ingestion metrics as Prometheus exposition text. Every
    /// listed metric is emitted with its current value.
    pub fn export_prometheus(&self) -> Result<String> {
        let mut lines: Vec<String> = Vec::new();

        for ((region, language, class), cells) in &self.coverage_by_region_language_class {
            lines.push(format!(
                "qip_ingest_coverage_cells{{region=\"{}\",language=\"{language}\",class=\"{}\"}} {cells}",
                region.label(),
                class.label()
            ));
        }

        for (class, samples) in &self.freshness_lag_seconds {
            if samples.is_empty() {
                continue;
            }
            let total: f64 = samples.iter().sum();
            let mean = total / samples.len() as f64;
            lines.push(format!(
                "qip_ingest_freshness_lag_seconds{{class=\"{}\"}} {mean:.3}",
                class.label()
            ));
        }

        lines.push(format!("qip_ingest_fetches_total {}", self.fetches_total));
        lines.push(format!(
            "qip_ingest_fetch_error_rate {:.6}",
            self.fetch_error_rate()
        ));
        lines.push(format!(
            "qip_ingest_parse_error_rate {:.6}",
            self.parse_error_rate()
        ));

        for (source, count) in &self.valid_evidence_by_source {
            lines.push(format!(
                "qip_ingest_valid_evidence{{source=\"{source}\"}} {count}"
            ));
        }

        let cost_per_evidence = self.cost_per_useful_evidence()?;
        lines.push(format!(
            "qip_ingest_cost_per_useful_evidence {:.6}",
            cost_per_evidence.to_f64()
        ));
        lines.push(format!(
            "qip_ingest_quarantined_total {}",
            self.quarantined_total
        ));

        Ok(lines.join("\n"))
    }
}

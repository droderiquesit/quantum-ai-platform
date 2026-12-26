//! Distributed crawl frontier with a persistent cursor (R13-DATA-11014).
//!
//! An unprioritised or non-resumable crawler either floods sources or repeats
//! work after every failure. The frontier holds seeds, sitemaps, feeds, APIs
//! and discovered links in one priority order, limits each domain's
//! concurrency and fetch rate, backs off and opens a circuit breaker on
//! failure, and persists a cursor so a restart resumes without refetching a
//! completed item.

use crate::freshness::FreshnessClass;
use qip_core::{Decimal, Duration, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Where a frontier item came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ItemKind {
    Seed,
    Sitemap,
    Feed,
    Api,
    DiscoveredLink,
}

/// One schedulable crawl item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontierItem {
    pub id: String,
    pub locator: String,
    pub domain: String,
    pub source_id: String,
    pub kind: ItemKind,
    pub freshness: FreshnessClass,
    pub value_of_information: Decimal,
    pub source_reputation: Decimal,
}

/// Per-domain politeness and failure policy.
#[derive(Debug, Clone)]
pub struct DomainLimits {
    pub max_concurrent: usize,
    pub max_fetches_per_window: u32,
    pub window: Duration,
    pub max_failures_before_open: u32,
    pub cooldown: Duration,
    pub base_backoff: Duration,
    pub max_retries: u32,
}

impl Default for DomainLimits {
    fn default() -> Self {
        Self {
            max_concurrent: 2,
            max_fetches_per_window: 5,
            window: Duration::from_secs(60),
            max_failures_before_open: 3,
            cooldown: Duration::from_mins(5),
            base_backoff: Duration::from_secs(10),
            max_retries: 3,
        }
    }
}

/// A granted fetch lease; completing or failing it releases the domain slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    pub item_id: String,
    pub domain: String,
}

/// What happens after a failed fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryDecision {
    Deferred { attempt: u32, retry_at: Timestamp },
    CircuitOpen { until: Timestamp },
    Exhausted,
}

/// A durable cursor: what has completed and what is still pending. In-flight
/// items are kept in pending so a crash refetches only work that had not
/// completed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrontierCursor {
    pub version: u32,
    pub pending: Vec<FrontierItem>,
    pub completed: BTreeSet<String>,
    pub exhausted: BTreeSet<String>,
}

#[derive(Debug, Clone, Default)]
struct DomainState {
    window_start: Option<Timestamp>,
    window_count: u32,
    active: usize,
    consecutive_failures: u32,
    circuit_open_until: Option<Timestamp>,
    next_attempt_at: Option<Timestamp>,
    attempts: BTreeMap<String, u32>,
}

/// The frontier scheduler.
#[derive(Debug, Clone)]
pub struct CrawlFrontier {
    limits: DomainLimits,
    pending: BTreeMap<String, FrontierItem>,
    in_flight: BTreeMap<String, FrontierItem>,
    completed: BTreeSet<String>,
    exhausted: BTreeSet<String>,
    domains: BTreeMap<String, DomainState>,
}

fn urgency(class: FreshnessClass) -> u8 {
    match class {
        FreshnessClass::MarketVenueOnChain => 6,
        FreshnessClass::OfficialStatisticsCentralBanks => 5,
        FreshnessClass::NewsAndPublicWeb => 4,
        FreshnessClass::FilingsRegulatoryCourts => 3,
        FreshnessClass::CommerceAndPhysicalFeeds => 2,
        FreshnessClass::RegistriesPatentsProcurement => 1,
    }
}

impl CrawlFrontier {
    pub fn new(limits: DomainLimits) -> Self {
        Self {
            limits,
            pending: BTreeMap::new(),
            in_flight: BTreeMap::new(),
            completed: BTreeSet::new(),
            exhausted: BTreeSet::new(),
            domains: BTreeMap::new(),
        }
    }

    /// Add an item to the frontier. A completed item is never enqueued again.
    pub fn enqueue(&mut self, item: FrontierItem) -> Result<()> {
        if item.id.trim().is_empty()
            || item.locator.trim().is_empty()
            || item.domain.trim().is_empty()
            || item.source_id.trim().is_empty()
        {
            return Err(Error::invalid(
                "a frontier item needs an id, locator, domain and source",
            ));
        }
        if self.completed.contains(&item.id) {
            return Err(Error::invalid(format!(
                "item {} is already completed and is not refetched",
                item.id
            )));
        }
        if self.pending.contains_key(&item.id) || self.in_flight.contains_key(&item.id) {
            return Err(Error::invalid(format!(
                "item {} is already in the frontier",
                item.id
            )));
        }
        self.pending.insert(item.id.clone(), item);
        Ok(())
    }

    /// Pending item ids in deterministic priority order: value of information
    /// descending, freshness urgency descending, source reputation descending,
    /// then id ascending.
    pub fn pending_in_priority_order(&self) -> Vec<&FrontierItem> {
        let mut items: Vec<&FrontierItem> = self.pending.values().collect();
        items.sort_by(|a, b| {
            b.value_of_information
                .cmp(&a.value_of_information)
                .then_with(|| urgency(b.freshness).cmp(&urgency(a.freshness)))
                .then_with(|| b.source_reputation.cmp(&a.source_reputation))
                .then_with(|| a.id.cmp(&b.id))
        });
        items
    }

    /// Claim one item by id. The domain's circuit breaker, backoff,
    /// concurrency and rate limits are all checked before a lease is granted;
    /// exceeding any of them is refused.
    pub fn claim(&mut self, item_id: &str, now: Timestamp) -> Result<Lease> {
        if self.completed.contains(item_id) {
            return Err(Error::invalid(format!(
                "item {item_id} is already completed"
            )));
        }
        if self.in_flight.contains_key(item_id) {
            return Err(Error::invalid(format!(
                "item {item_id} is already in flight"
            )));
        }
        let Some(item) = self.pending.get(item_id).cloned() else {
            return Err(Error::not_found(format!(
                "item {item_id} is not pending in the frontier"
            )));
        };
        let limits = self.limits.clone();
        let state = self.domains.entry(item.domain.clone()).or_default();

        if let Some(open_until) = state.circuit_open_until {
            if now < open_until {
                return Err(Error::guard(format!(
                    "circuit breaker is open for domain {} until {}",
                    item.domain,
                    open_until.to_rfc3339()
                )));
            }
            state.circuit_open_until = None;
            state.consecutive_failures = 0;
        }
        if let Some(next) = state.next_attempt_at
            && now < next
        {
            return Err(Error::denied(format!(
                "domain {} is in backoff until {}",
                item.domain,
                next.to_rfc3339()
            )));
        }
        if state.active >= limits.max_concurrent {
            return Err(Error::guard(format!(
                "domain {} already has {} fetches in flight",
                item.domain, state.active
            )));
        }
        let window_open = state
            .window_start
            .is_some_and(|start| now < start.saturating_add(limits.window));
        if !window_open {
            state.window_start = Some(now);
            state.window_count = 0;
        }
        if state.window_count >= limits.max_fetches_per_window {
            return Err(Error::guard(format!(
                "domain {} exceeded its rate limit of {} fetches per window",
                item.domain, limits.max_fetches_per_window
            )));
        }
        state.window_count += 1;
        state.active += 1;
        self.pending.remove(item_id);
        self.in_flight.insert(item_id.to_string(), item.clone());
        Ok(Lease {
            item_id: item.id,
            domain: item.domain,
        })
    }

    /// Claim the highest-priority item whose domain currently permits a
    /// fetch, or `None` when every pending item is gated.
    pub fn claim_next(&mut self, now: Timestamp) -> Result<Option<Lease>> {
        let ids: Vec<String> = self
            .pending_in_priority_order()
            .into_iter()
            .map(|item| item.id.clone())
            .collect();
        for id in ids {
            if let Ok(lease) = self.claim(&id, now) {
                return Ok(Some(lease));
            }
        }
        Ok(None)
    }

    /// Complete a lease. The item is recorded as completed and never
    /// refetched; the domain slot is released and its failure streak reset.
    pub fn complete(&mut self, lease: Lease) -> Result<()> {
        let Some(item) = self.in_flight.remove(&lease.item_id) else {
            return Err(Error::invalid(format!(
                "no in-flight fetch for item {}",
                lease.item_id
            )));
        };
        if item.domain != lease.domain {
            return Err(Error::invalid(
                "lease domain does not match the in-flight item",
            ));
        }
        if let Some(state) = self.domains.get_mut(&lease.domain) {
            state.active = state.active.saturating_sub(1);
            state.consecutive_failures = 0;
            state.next_attempt_at = None;
            state.attempts.remove(&lease.item_id);
        }
        self.completed.insert(lease.item_id);
        Ok(())
    }

    /// Record a failed fetch: the item returns to pending with exponential
    /// backoff, and repeated failures open the domain's circuit breaker.
    pub fn fail(&mut self, lease: Lease, now: Timestamp) -> Result<RetryDecision> {
        let Some(item) = self.in_flight.remove(&lease.item_id) else {
            return Err(Error::invalid(format!(
                "no in-flight fetch for item {}",
                lease.item_id
            )));
        };
        if item.domain != lease.domain {
            return Err(Error::invalid(
                "lease domain does not match the in-flight item",
            ));
        }
        let limits = self.limits.clone();
        let state = self.domains.entry(lease.domain.clone()).or_default();
        state.active = state.active.saturating_sub(1);
        state.consecutive_failures = state.consecutive_failures.saturating_add(1);
        let attempts = state
            .attempts
            .get(&lease.item_id)
            .copied()
            .unwrap_or(0)
            .saturating_add(1);
        state.attempts.insert(lease.item_id.clone(), attempts);
        if attempts > limits.max_retries {
            self.exhausted.insert(lease.item_id);
            return Ok(RetryDecision::Exhausted);
        }
        let shift = i32::try_from(attempts.saturating_sub(1))
            .unwrap_or(0)
            .min(20);
        let backoff_nanos = limits.base_backoff.as_nanos().saturating_mul(1i64 << shift);
        let retry_at = now.saturating_add(Duration::from_nanos(backoff_nanos));
        state.next_attempt_at = Some(retry_at);
        self.pending.insert(lease.item_id.clone(), item);
        if state.consecutive_failures >= limits.max_failures_before_open {
            let until = now.saturating_add(limits.cooldown);
            state.circuit_open_until = Some(until);
            return Ok(RetryDecision::CircuitOpen { until });
        }
        Ok(RetryDecision::Deferred {
            attempt: attempts,
            retry_at,
        })
    }

    pub fn completed_count(&self) -> usize {
        self.completed.len()
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn is_completed(&self, item_id: &str) -> bool {
        self.completed.contains(item_id)
    }

    /// Persist the cursor. Pending and in-flight items are both written as
    /// pending, so a restart resumes uncompleted work and never repeats a
    /// completed fetch.
    pub fn snapshot(&self) -> FrontierCursor {
        let mut pending: Vec<FrontierItem> = self
            .pending
            .values()
            .chain(self.in_flight.values())
            .cloned()
            .collect();
        pending.sort_by(|a, b| a.id.cmp(&b.id));
        FrontierCursor {
            version: 1,
            pending,
            completed: self.completed.clone(),
            exhausted: self.exhausted.clone(),
        }
    }

    /// Restore the frontier from a persisted cursor.
    pub fn restore(cursor: FrontierCursor, limits: DomainLimits) -> Result<Self> {
        if cursor.version != 1 {
            return Err(Error::schema(format!(
                "unsupported frontier cursor version {}",
                cursor.version
            )));
        }
        let mut frontier = Self::new(limits);
        frontier.completed = cursor.completed;
        frontier.exhausted = cursor.exhausted;
        for item in cursor.pending {
            if frontier.completed.contains(&item.id) {
                return Err(Error::schema(format!(
                    "cursor lists item {} as both pending and completed",
                    item.id
                )));
            }
            if frontier.pending.insert(item.id.clone(), item).is_some() {
                return Err(Error::schema(
                    "cursor lists the same pending item more than once",
                ));
            }
        }
        Ok(frontier)
    }

    pub fn exhausted(&self) -> &BTreeSet<String> {
        &self.exhausted
    }
}

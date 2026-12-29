//! Asynchronous QPU job lifecycle (§36.4).
//!
//! QPU work is an asynchronous research job: submit, poll, timeout, cancel,
//! retry with a cap, verify classically, and record quality, cost and latency.
//! It never blocks the reflex path, never sits in the decision core, and never
//! holds a risk decision past its deadline. Every job cost is posted to the
//! requesting strategy's subledger.

use crate::portfolio::{Workload, WorkloadPortfolio};
use crate::routing::{DecisionInput, RawCandidate, verify_candidate};
use qip_core::{Decimal, Error, Result, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The maximum number of retries one QPU job may take.
pub const MAX_RETRIES: u32 = 3;

/// QPU jobs are asynchronous and never on the hot path.
pub const BLOCKS_REFLEX_PATH: bool = false;

/// Where a QPU job is in its lifecycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobState {
    Queued,
    Running,
    Succeeded,
    TimedOut,
    Cancelled,
    Failed,
    Verified,
}

impl JobState {
    /// Terminal states cannot be polled or cancelled again.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::TimedOut | Self::Cancelled | Self::Failed | Self::Verified
        )
    }
}

/// A submitted request for one asynchronous QPU job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRequest {
    pub job_id: String,
    pub strategy_id: String,
    pub workload: Workload,
    /// Expected value the job can add if it finds the answer.
    pub expected_value: Decimal,
    /// Estimated job cost.
    pub estimated_cost: Decimal,
    pub submitted_at: Timestamp,
    pub deadline: Timestamp,
    pub max_retries: u32,
}

impl JobRequest {
    /// Validate a request. A job whose expected value does not exceed its
    /// cost is refused (not submitted); the retry cap is bounded and the
    /// deadline must be after submission.
    pub fn validate(&self) -> Result<()> {
        if self.job_id.trim().is_empty() || self.strategy_id.trim().is_empty() {
            return Err(Error::invalid(
                "a job request needs a job id and a strategy id",
            ));
        }
        if self.estimated_cost.is_negative() {
            return Err(Error::invalid("a job cost cannot be negative"));
        }
        if self.expected_value <= self.estimated_cost {
            return Err(Error::denied(format!(
                "job {} has expected value {} not above its cost {}; it is not submitted",
                self.job_id, self.expected_value, self.estimated_cost
            )));
        }
        if self.deadline <= self.submitted_at {
            return Err(Error::invalid("a job deadline must be after submission"));
        }
        if self.max_retries > MAX_RETRIES {
            return Err(Error::invalid(format!(
                "max_retries {} exceeds the cap of {MAX_RETRIES}",
                self.max_retries
            )));
        }
        Ok(())
    }
}

/// A cost posted to a strategy's subledger for one QPU job or attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostPosting {
    pub job_id: String,
    pub strategy_id: String,
    pub amount: Decimal,
    pub posted_at: Timestamp,
}

/// The requesting strategies' subledger for QPU cost.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyCostLedger {
    postings: BTreeMap<String, Vec<CostPosting>>,
}

impl StrategyCostLedger {
    /// Post a non-negative job cost to the requesting strategy's subledger.
    pub fn post(
        &mut self,
        job_id: &str,
        strategy_id: &str,
        amount: Decimal,
        posted_at: Timestamp,
    ) -> Result<CostPosting> {
        if amount.is_negative() {
            return Err(Error::invalid("a cost posting cannot be negative"));
        }
        let posting = CostPosting {
            job_id: job_id.to_string(),
            strategy_id: strategy_id.to_string(),
            amount,
            posted_at,
        };
        self.postings
            .entry(strategy_id.to_string())
            .or_default()
            .push(posting.clone());
        Ok(posting)
    }

    /// Total cost posted to a strategy. Checked addition: an overflow is an
    /// error, not a wrapped total.
    pub fn total_for_strategy(&self, strategy_id: &str) -> Result<Decimal> {
        let mut total = Decimal::ZERO;
        for posting in self.postings_for_strategy(strategy_id) {
            total = total
                .checked_add(posting.amount)
                .ok_or_else(|| Error::numeric("strategy cost total overflow"))?;
        }
        Ok(total)
    }

    /// Every posting for a strategy, in post order.
    pub fn postings_for_strategy(&self, strategy_id: &str) -> &[CostPosting] {
        self.postings.get(strategy_id).map_or(&[], Vec::as_slice)
    }
}

/// One tracked QPU job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpuJob {
    pub request: JobRequest,
    pub state: JobState,
    pub attempts: u32,
    pub incurred_cost: Decimal,
    pub quality: Option<Decimal>,
    pub last_polled_at: Option<Timestamp>,
}

/// The update a poll supplies about a job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobUpdate {
    /// The provider is still working on the job.
    StillRunning,
    /// The job finished; the raw result still needs classical verification.
    Completed { cost: Decimal, quality: Decimal },
    /// The job failed; a retryable failure may be retried within the cap.
    Failed { cost: Decimal, retryable: bool },
}

/// The result of one poll or cancel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollOutcome {
    Running,
    Retrying { attempt: u32 },
    Succeeded { quality: Decimal },
    TimedOut,
    Failed,
    Cancelled,
}

/// The asynchronous QPU job service: jobs plus the requesting strategies'
/// cost subledger. Its API never waits on a job; `poll` takes the current time
/// and the provider's update, so a caller can never block the reflex path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QpuJobService {
    jobs: BTreeMap<String, QpuJob>,
    ledger: StrategyCostLedger,
}

impl QpuJobService {
    /// An empty job service with an empty cost subledger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether this service can block the reflex path; always false, and a
    /// structural property of the asynchronous API.
    pub fn blocks_hot_path(&self) -> bool {
        BLOCKS_REFLEX_PATH
    }

    /// The cost subledger.
    pub fn ledger(&self) -> &StrategyCostLedger {
        &self.ledger
    }

    /// One job by id.
    pub fn job(&self, job_id: &str) -> Result<&QpuJob> {
        self.jobs
            .get(job_id)
            .ok_or_else(|| Error::not_found(format!("QPU job {job_id} does not exist")))
    }

    /// Submit a job. Validation refuses an over-cap retry count, a deadline
    /// not after submission, a negative cost and a job whose expected value is
    /// not above its cost. Returns immediately with the job queued: nothing
    /// runs synchronously.
    pub fn submit(&mut self, request: JobRequest) -> Result<&QpuJob> {
        request.validate()?;
        if self.jobs.contains_key(&request.job_id) {
            return Err(Error::invalid(format!(
                "QPU job {} is already submitted",
                request.job_id
            )));
        }
        let job_id = request.job_id.clone();
        self.jobs.insert(
            job_id.clone(),
            QpuJob {
                request,
                state: JobState::Queued,
                attempts: 0,
                incurred_cost: Decimal::ZERO,
                quality: None,
                last_polled_at: None,
            },
        );
        self.job(&job_id)
    }

    fn add_cost(
        &mut self,
        job_id: &str,
        strategy_id: &str,
        amount: Decimal,
        now: Timestamp,
    ) -> Result<()> {
        self.ledger.post(job_id, strategy_id, amount, now)?;
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| Error::not_found(format!("QPU job {job_id} does not exist")))?;
        job.incurred_cost = job
            .incurred_cost
            .checked_add(amount)
            .ok_or_else(|| Error::numeric("job incurred cost overflow"))?;
        Ok(())
    }

    /// Poll a job with the current time and the provider update.
    ///
    /// A poll at or after the deadline times out and cancels the job and
    /// ignores any late result. A completed job is charged and waits for
    /// classical verification. A retryable failure retries up to the request's
    /// capped retry count, and every attempt's cost is posted.
    pub fn poll(&mut self, job_id: &str, now: Timestamp, update: JobUpdate) -> Result<PollOutcome> {
        let (state, deadline, estimated_cost, max_retries, attempts, strategy_id) = {
            let job = self.job(job_id)?;
            (
                job.state,
                job.request.deadline,
                job.request.estimated_cost,
                job.request.max_retries,
                job.attempts,
                job.request.strategy_id.clone(),
            )
        };
        if state.is_terminal() || state == JobState::Succeeded {
            return Err(Error::denied(format!(
                "QPU job {job_id} is already in state {state:?}"
            )));
        }
        if now >= deadline {
            let job = self.job(job_id)?;
            let already_costed = job.incurred_cost.is_positive();
            if !already_costed {
                self.add_cost(job_id, &strategy_id, estimated_cost, now)?;
            }
            let job = self
                .jobs
                .get_mut(job_id)
                .ok_or_else(|| Error::not_found(format!("QPU job {job_id} does not exist")))?;
            job.state = JobState::TimedOut;
            job.last_polled_at = Some(now);
            return Ok(PollOutcome::TimedOut);
        }
        match update {
            JobUpdate::StillRunning => {
                let job = self
                    .jobs
                    .get_mut(job_id)
                    .ok_or_else(|| Error::not_found(format!("QPU job {job_id} does not exist")))?;
                job.state = JobState::Running;
                job.last_polled_at = Some(now);
                Ok(PollOutcome::Running)
            }
            JobUpdate::Completed { cost, quality } => {
                if cost.is_negative() {
                    return Err(Error::invalid("job cost cannot be negative"));
                }
                self.add_cost(job_id, &strategy_id, cost, now)?;
                let job = self
                    .jobs
                    .get_mut(job_id)
                    .ok_or_else(|| Error::not_found(format!("QPU job {job_id} does not exist")))?;
                job.state = JobState::Succeeded;
                job.quality = Some(quality);
                job.last_polled_at = Some(now);
                Ok(PollOutcome::Succeeded { quality })
            }
            JobUpdate::Failed { cost, retryable } => {
                if cost.is_negative() {
                    return Err(Error::invalid("job cost cannot be negative"));
                }
                self.add_cost(job_id, &strategy_id, cost, now)?;
                let job = self
                    .jobs
                    .get_mut(job_id)
                    .ok_or_else(|| Error::not_found(format!("QPU job {job_id} does not exist")))?;
                job.last_polled_at = Some(now);
                if retryable && attempts < max_retries {
                    job.attempts = attempts + 1;
                    job.state = JobState::Queued;
                    Ok(PollOutcome::Retrying {
                        attempt: job.attempts,
                    })
                } else {
                    job.state = JobState::Failed;
                    Ok(PollOutcome::Failed)
                }
            }
        }
    }

    /// Cancel a queued or running job. A job already finished, failed,
    /// timed out or verified cannot be cancelled.
    pub fn cancel(&mut self, job_id: &str, now: Timestamp) -> Result<PollOutcome> {
        let state = self.job(job_id)?.state;
        if !matches!(state, JobState::Queued | JobState::Running) {
            return Err(Error::denied(format!(
                "QPU job {job_id} cannot be cancelled from state {state:?}"
            )));
        }
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| Error::not_found(format!("QPU job {job_id} does not exist")))?;
        job.state = JobState::Cancelled;
        job.last_polled_at = Some(now);
        Ok(PollOutcome::Cancelled)
    }

    /// Classically verify the result of a succeeded job and turn it into a
    /// decision input. Refuses a job that is not succeeded, a verification
    /// after the job deadline, a missing classical baseline and a failed
    /// classical check. A tie returns the classical baseline.
    pub fn verify(
        &mut self,
        job_id: &str,
        portfolio: &WorkloadPortfolio,
        raw: &RawCandidate,
        now: Timestamp,
    ) -> Result<DecisionInput> {
        let (state, deadline, workload) = {
            let job = self.job(job_id)?;
            (job.state, job.request.deadline, job.request.workload)
        };
        if state != JobState::Succeeded {
            return Err(Error::denied(format!(
                "QPU job {job_id} is in state {state:?}, not succeeded; there is no result to verify"
            )));
        }
        if now >= deadline {
            return Err(Error::denied(format!(
                "QPU job {job_id} passed its deadline; a late result is not used"
            )));
        }
        let decision = verify_candidate(workload, portfolio, raw)?;
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| Error::not_found(format!("QPU job {job_id} does not exist")))?;
        job.state = JobState::Verified;
        job.last_polled_at = Some(now);
        Ok(decision)
    }
}

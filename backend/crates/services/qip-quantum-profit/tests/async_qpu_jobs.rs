//! R13-QUANT-11027: asynchronous QPU jobs are costed, cancellable and never
//! on the hot path.

#![allow(clippy::panic_in_result_fn)]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::error::Result;
use qip_core::{Decimal, Timestamp};
use qip_quantum_profit::benchmark::{ProviderRegistry, Substrate};
use qip_quantum_profit::job::{
    BLOCKS_REFLEX_PATH, JobRequest, JobState, JobUpdate, PollOutcome, QpuJobService,
    StrategyCostLedger,
};
use qip_quantum_profit::portfolio::{Workload, WorkloadPortfolio};
use qip_quantum_profit::routing::{ComputeRouter, DecisionInput, RawCandidate};

fn request(id: &str, strategy: &str) -> JobRequest {
    JobRequest {
        job_id: id.into(),
        strategy_id: strategy.into(),
        workload: Workload::PortfolioSelection,
        expected_value: Decimal::from_int(100),
        estimated_cost: Decimal::from_int(10),
        submitted_at: Timestamp::from_secs(1_000),
        deadline: Timestamp::from_secs(1_600),
        max_retries: 2,
    }
}

#[test]
fn a_job_whose_expected_value_is_not_above_its_cost_is_not_submitted() -> Result<()> {
    let mut service = QpuJobService::new();
    let mut equal = request("job-equal", "strategy-a");
    equal.expected_value = Decimal::from_int(10);
    let refused = service.submit(equal);
    assert!(
        refused.is_err(),
        "a job whose expected value equals its cost has no edge and must not be submitted"
    );

    let mut below = request("job-below", "strategy-a");
    below.expected_value = Decimal::from_int(9);
    assert!(service.submit(below).is_err());

    // Premise: a job with positive expected edge is accepted and queued.
    let accepted = service.submit(request("job-ok", "strategy-a"))?;
    assert_eq!(accepted.state, JobState::Queued);
    assert_eq!(
        service.job("job-ok")?.state,
        JobState::Queued,
        "submitting returns immediately with the job queued, before any work runs"
    );

    // The retry cap and deadline are validated too.
    let mut over_cap = request("job-cap", "strategy-a");
    over_cap.max_retries = 4;
    assert!(service.submit(over_cap).is_err());
    let mut no_deadline = request("job-deadline", "strategy-a");
    no_deadline.deadline = no_deadline.submitted_at;
    assert!(service.submit(no_deadline).is_err());
    Ok(())
}

#[test]
fn a_slow_qpu_job_times_out_cancels_without_touching_the_cycle_and_posts_its_cost_to_the_requesting_strategy()
-> Result<()> {
    let mut service = QpuJobService::new();
    let blocks_hot_path: bool = BLOCKS_REFLEX_PATH;
    assert!(!blocks_hot_path);
    assert!(
        !service.blocks_hot_path(),
        "QPU jobs must never block the reflex or decision path"
    );
    service.submit(request("job-slow", "strategy-slow"))?;

    let poll_outcome = service.poll(
        "job-slow",
        Timestamp::from_secs(1_010),
        JobUpdate::StillRunning,
    )?;
    assert_eq!(poll_outcome, PollOutcome::Running);

    // The job's deadline arrives before the result does. A late completion is
    // ignored: the job times out, cancels and charges its estimated cost.
    let outcome = service.poll(
        "job-slow",
        Timestamp::from_secs(1_600),
        JobUpdate::Completed {
            cost: Decimal::from_int(3),
            quality: Decimal::from_int(150),
        },
    )?;
    assert_eq!(outcome, PollOutcome::TimedOut);
    let job = service.job("job-slow")?;
    assert_eq!(job.state, JobState::TimedOut);
    assert_eq!(job.quality, None, "a late result must not be kept");
    assert_eq!(job.incurred_cost, Decimal::from_int(10));

    let ledger = service.ledger();
    assert_eq!(ledger.postings_for_strategy("strategy-slow").len(), 1);
    assert_eq!(
        ledger.total_for_strategy("strategy-slow")?,
        Decimal::from_int(10),
        "the timed-out job's cost must appear in the requesting strategy's subledger"
    );
    assert!(
        ledger.postings_for_strategy("strategy-other").is_empty(),
        "another strategy must not be charged for this job"
    );
    assert!(
        service
            .poll(
                "job-slow",
                Timestamp::from_secs(1_601),
                JobUpdate::StillRunning
            )
            .is_err()
    );

    // The cycle is untouched: a classical decision route remains available.
    let portfolio = WorkloadPortfolio::with_standard_workloads();
    let registry = ProviderRegistry::new();
    let route = ComputeRouter::route(
        &portfolio,
        &registry,
        "any-provider",
        Workload::PortfolioSelection,
        false,
    )?;
    assert_eq!(route.substrate, Substrate::Classical);
    assert!(route.classical_baseline_required);
    Ok(())
}

#[test]
fn a_failed_job_retries_up_to_the_cap_and_every_attempt_cost_is_posted_to_the_strategy()
-> Result<()> {
    let mut service = QpuJobService::new();
    let mut req = request("job-retry", "strategy-retry");
    req.max_retries = 2;
    service.submit(req)?;

    let first = service.poll(
        "job-retry",
        Timestamp::from_secs(1_010),
        JobUpdate::Failed {
            cost: Decimal::from_int(2),
            retryable: true,
        },
    )?;
    assert_eq!(first, PollOutcome::Retrying { attempt: 1 });
    let second = service.poll(
        "job-retry",
        Timestamp::from_secs(1_020),
        JobUpdate::Failed {
            cost: Decimal::from_int(2),
            retryable: true,
        },
    )?;
    assert_eq!(second, PollOutcome::Retrying { attempt: 2 });
    let third = service.poll(
        "job-retry",
        Timestamp::from_secs(1_030),
        JobUpdate::Failed {
            cost: Decimal::from_int(2),
            retryable: true,
        },
    )?;
    assert_eq!(
        third,
        PollOutcome::Failed,
        "the retry cap must stop the job from retrying forever"
    );
    assert_eq!(service.job("job-retry")?.state, JobState::Failed);
    assert_eq!(service.job("job-retry")?.attempts, 2);

    let ledger = service.ledger();
    assert_eq!(ledger.postings_for_strategy("strategy-retry").len(), 3);
    assert_eq!(
        ledger.total_for_strategy("strategy-retry")?,
        Decimal::from_int(6),
        "every attempt's cost must be posted to the requesting strategy"
    );

    // A non-retryable failure ends the job at once.
    let mut irreversible = request("job-bad", "strategy-b");
    irreversible.max_retries = 3;
    service.submit(irreversible)?;
    let outcome = service.poll(
        "job-bad",
        Timestamp::from_secs(1_010),
        JobUpdate::Failed {
            cost: Decimal::from_int(1),
            retryable: false,
        },
    )?;
    assert_eq!(outcome, PollOutcome::Failed);
    assert_eq!(service.job("job-bad")?.attempts, 0);
    Ok(())
}

#[test]
fn a_completed_job_is_used_only_after_classical_verification_and_a_late_verification_is_refused()
-> Result<()> {
    let portfolio = WorkloadPortfolio::with_standard_workloads();
    let mut service = QpuJobService::new();
    service.submit(request("job-done", "strategy-v"))?;

    // A job that has not completed has no result to verify.
    let raw_winner = RawCandidate {
        substrate: Substrate::Hardware,
        value: Some(Decimal::from_int(130)),
        classical_baseline: Some(Decimal::from_int(120)),
        classical_check_passed: true,
    };
    assert!(
        service
            .verify(
                "job-done",
                &portfolio,
                &raw_winner,
                Timestamp::from_secs(1_050)
            )
            .is_err(),
        "a queued job cannot be verified"
    );

    let completed = service.poll(
        "job-done",
        Timestamp::from_secs(1_050),
        JobUpdate::Completed {
            cost: Decimal::from_int(3),
            quality: Decimal::from_int(130),
        },
    )?;
    assert_eq!(
        completed,
        PollOutcome::Succeeded {
            quality: Decimal::from_int(130)
        }
    );
    assert_eq!(service.job("job-done")?.state, JobState::Succeeded);
    assert_eq!(
        service.ledger().total_for_strategy("strategy-v")?,
        Decimal::from_int(3)
    );

    let decision = service.verify(
        "job-done",
        &portfolio,
        &raw_winner,
        Timestamp::from_secs(1_100),
    )?;
    match decision {
        DecisionInput::EnsembleFeature(candidate) => {
            assert_eq!(candidate.value(), Decimal::from_int(130));
            assert_eq!(candidate.classical_baseline(), Decimal::from_int(120));
            assert!(candidate.improvement().is_positive());
        }
        other => panic!("expected an ensemble feature, got {other:?}"),
    }
    assert_eq!(service.job("job-done")?.state, JobState::Verified);

    // A verification arriving at or after the job deadline is refused and the
    // result stays unused.
    service.submit(request("job-late", "strategy-v"))?;
    service.poll(
        "job-late",
        Timestamp::from_secs(1_050),
        JobUpdate::Completed {
            cost: Decimal::from_int(3),
            quality: Decimal::from_int(140),
        },
    )?;
    let late = service.verify(
        "job-late",
        &portfolio,
        &RawCandidate {
            substrate: Substrate::Hardware,
            value: Some(Decimal::from_int(140)),
            classical_baseline: Some(Decimal::from_int(120)),
            classical_check_passed: true,
        },
        Timestamp::from_secs(1_600),
    );
    assert!(
        late.is_err(),
        "a late verification must not hold or change a decision past the deadline"
    );
    assert_eq!(service.job("job-late")?.state, JobState::Succeeded);

    // A missing baseline fails verification even for a completed job.
    let missing_baseline = service.verify(
        "job-late",
        &portfolio,
        &RawCandidate {
            substrate: Substrate::Hardware,
            value: Some(Decimal::from_int(140)),
            classical_baseline: None,
            classical_check_passed: true,
        },
        Timestamp::from_secs(1_100),
    );
    assert!(missing_baseline.is_err());

    // Cancellation works while queued and is refused afterwards.
    service.submit(request("job-cancel", "strategy-c"))?;
    assert_eq!(
        service.cancel("job-cancel", Timestamp::from_secs(1_010))?,
        PollOutcome::Cancelled
    );
    assert!(
        service
            .cancel("job-cancel", Timestamp::from_secs(1_020))
            .is_err()
    );
    assert!(
        service
            .cancel("job-done", Timestamp::from_secs(1_020))
            .is_err()
    );

    // A direct ledger check: postings are grouped by strategy and summed.
    let mut ledger = StrategyCostLedger::default();
    ledger.post(
        "manual-job",
        "s-check",
        Decimal::from_int(4),
        Timestamp::from_secs(1),
    )?;
    assert_eq!(ledger.total_for_strategy("s-check")?, Decimal::from_int(4));
    assert!(
        ledger
            .post(
                "manual-job",
                "s-check",
                Decimal::from_int(-1),
                Timestamp::from_secs(2)
            )
            .is_err()
    );
    Ok(())
}

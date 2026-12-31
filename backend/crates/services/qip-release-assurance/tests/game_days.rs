//! R13-RES-11047: scheduled v13.0 game days, each with a committed record of
//! measured recovery time and data loss.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_release_assurance::game_day::{
    GameDayRecord, GameDayScenario, RECORD_SCHEMA, Verdict, missing_scenarios, run, run_all,
    validate_game_day_records,
};
use std::path::PathBuf;

fn records_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../..")
        .join("docs/archive/ops/game-days")
}

#[test]
fn every_v13_game_day_scenario_recovers_within_its_objective() {
    for scenario in GameDayScenario::ALL {
        let record = run(scenario);
        assert_eq!(record.schema, RECORD_SCHEMA);
        assert_eq!(record.scenario, scenario.id());
        assert_eq!(record.failure_mode, scenario.failure_mode());
        assert_eq!(record.objective_rto_ms, scenario.objective_rto_ms());
        assert_eq!(
            record.verdict,
            Verdict::Met,
            "{} must recover within its objective",
            scenario.id()
        );
        assert!(
            record.recovery_ms > 0 && record.recovery_ms <= record.objective_rto_ms,
            "{} recovery {} ms outside 0..={}",
            scenario.id(),
            record.recovery_ms,
            record.objective_rto_ms
        );
        assert!(!record.steps.is_empty());
        assert_eq!(
            record.steps.last().unwrap().at_ms,
            record.recovery_ms,
            "{} recovery time is the measured time of its last step",
            scenario.id()
        );
    }
    let all = run_all();
    assert_eq!(all.len(), GameDayScenario::ALL.len());
    for (record, scenario) in all.iter().zip(GameDayScenario::ALL) {
        assert_eq!(*record, run(scenario));
    }
    validate_game_day_records(&all).expect("all six scenarios validate");
}

#[test]
fn the_runner_measures_data_loss_and_quarantine_withdrawals_rather_than_zero_filling() {
    let provider = run(GameDayScenario::ModelProviderOutage);
    assert_eq!(
        provider.data_loss_records, 0,
        "a retried call loses no durable record"
    );
    let poisoned = run(GameDayScenario::PoisonedSourceQuarantine);
    assert_eq!(
        poisoned.data_loss_records, 1,
        "one poisoned claim is withdrawn from the world model and counted"
    );
    let scout = run(GameDayScenario::CrawlerScoutZoneLoss);
    assert_eq!(
        scout.data_loss_records, 0,
        "persisted cursors lose no records"
    );
    let qpu = run(GameDayScenario::QpuTimeoutCancel);
    assert_eq!(
        qpu.data_loss_records, 0,
        "a cancelled job loses no durable record"
    );
    let rollback = run(GameDayScenario::BadModelRollback);
    assert_eq!(
        rollback.data_loss_records, 1,
        "one bad model pack is removed"
    );
    let stop = run(GameDayScenario::LossBudgetStop);
    assert_eq!(
        stop.data_loss_records, 0,
        "a deterministic stop loses no record"
    );
}

#[test]
fn the_game_day_harness_refuses_a_record_set_missing_a_scenario() {
    let all = run_all();
    validate_game_day_records(&all).expect("the full schedule validates");
    for scenario in GameDayScenario::ALL {
        let missing: Vec<GameDayRecord> = all
            .iter()
            .filter(|record| record.scenario != scenario.id())
            .cloned()
            .collect();
        assert_eq!(missing.len(), 5);
        assert_eq!(missing_scenarios(&missing), vec![scenario]);
        let refusal = validate_game_day_records(&missing)
            .expect_err("a record set missing a scenario must fail the harness");
        let text = format!("{refusal}");
        assert!(
            text.contains(scenario.id()),
            "the refusal names the missing scenario: {text}"
        );
    }
    let empty: Vec<GameDayRecord> = Vec::new();
    assert!(validate_game_day_records(&empty).is_err());
    assert_eq!(missing_scenarios(&empty).len(), 6);
}

#[test]
fn a_game_day_record_missing_recovery_time_or_data_loss_is_refused() {
    let record = run(GameDayScenario::ModelProviderOutage);
    let value = serde_json::to_value(&record).unwrap();

    let mut no_recovery = value.clone();
    no_recovery.as_object_mut().unwrap().remove("recovery_ms");
    assert!(
        serde_json::from_value::<GameDayRecord>(no_recovery).is_err(),
        "a record without recovery_ms must not deserialise"
    );

    let mut no_loss = value.clone();
    no_loss.as_object_mut().unwrap().remove("data_loss_records");
    assert!(
        serde_json::from_value::<GameDayRecord>(no_loss).is_err(),
        "a record without data_loss_records must not deserialise"
    );

    let mut no_steps = value;
    no_steps.as_object_mut().unwrap().remove("steps");
    assert!(serde_json::from_value::<GameDayRecord>(no_steps).is_err());

    let mut wrong_time = run(GameDayScenario::ModelProviderOutage);
    wrong_time.recovery_ms += 1;
    let mut with_rest = run_all();
    with_rest[0] = wrong_time;
    let refusal = validate_game_day_records(&with_rest)
        .expect_err("a recovery time that is not the measured last step is refused");
    assert!(format!("{refusal}").contains("measured"), "{refusal}");

    let mut duplicate = run_all();
    duplicate[1] = duplicate[0].clone();
    assert!(
        validate_game_day_records(&duplicate).is_err(),
        "two records for one scenario are refused"
    );

    let mut unknown = run_all();
    unknown[0].scenario = "made-up-scenario".to_string();
    assert!(
        validate_game_day_records(&unknown).is_err(),
        "an unknown scenario is refused"
    );

    let mut wrong_schema = run_all();
    wrong_schema[0].schema = "other/v1".to_string();
    assert!(validate_game_day_records(&wrong_schema).is_err());
}

#[test]
fn the_committed_v13_game_day_records_cover_every_scenario_with_measured_numbers() {
    let directory = records_dir();
    assert!(
        directory.is_dir(),
        "game-day directory missing at {}",
        directory.display()
    );
    let mut records = Vec::new();
    for scenario in GameDayScenario::ALL {
        let path = directory.join(format!("v13-{}.json", scenario.id()));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("missing committed record {}: {error}", path.display()));
        let record: GameDayRecord = serde_json::from_str(&text)
            .unwrap_or_else(|error| panic!("invalid committed record {}: {error}", path.display()));
        assert_eq!(
            record,
            run(scenario),
            "{} must be the runner's measured record, not an edited copy",
            path.display()
        );
        assert_eq!(record.schema, RECORD_SCHEMA);
        records.push(record);
    }
    validate_game_day_records(&records).expect("the committed record set validates");
    assert_eq!(records.len(), 6);
}

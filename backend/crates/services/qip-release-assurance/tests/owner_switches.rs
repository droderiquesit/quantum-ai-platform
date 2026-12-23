//! R13-GOV-11044: every v13.0 capability has its own switch, off by default,
//! with a stated cost ceiling, and turns on only with a recorded owner decision.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Decimal;
use qip_release_assurance::switches::{OwnerDecision, SwitchBoard, V13Capability};

#[test]
fn every_v13_capability_starts_off_under_its_named_switch_with_a_cost_ceiling() {
    let board = SwitchBoard::all_off();
    board
        .validate_defaults()
        .expect("the default board holds every v13.0 switch, all off, each with a ceiling");

    let mut ids: Vec<&str> = Vec::new();
    for capability in V13Capability::ALL {
        let switch = board
            .state(capability)
            .unwrap_or_else(|| panic!("{capability:?} has a switch"));
        assert_eq!(switch.switch_id, capability.switch_id());
        assert!(!switch.enabled, "{} must start off", switch.switch_id);
        assert!(
            switch.enabled_by.is_none(),
            "{} must have no enabling decision by default",
            switch.switch_id
        );
        assert!(
            switch.cost_ceiling_usd_per_month.is_positive(),
            "{} must state a positive cost ceiling",
            switch.switch_id
        );
        assert!(
            !switch.cost_ceiling_note.trim().is_empty(),
            "{} must explain what the ceiling covers",
            switch.switch_id
        );
        assert!(
            !board.is_enabled(capability),
            "{capability:?} must not be enabled on a fresh board"
        );
        ids.push(switch.switch_id.as_str());
    }
    ids.sort_unstable();
    assert_eq!(
        ids,
        vec![
            "v13_crawler_fleet",
            "v13_model_providers",
            "v13_profit_compounding",
            "v13_qpu_jobs",
        ],
        "the four switch ids the owner-switches runbook names"
    );
    assert_eq!(SwitchBoard::default(), board);
}

#[test]
fn enabling_a_capability_without_a_recorded_owner_decision_is_refused() {
    let mut board = SwitchBoard::all_off();
    for capability in V13Capability::ALL {
        let refusal = board
            .enable(capability, None)
            .expect_err("enabling without a recorded owner decision must be refused");
        let text = format!("{refusal}");
        assert!(
            text.contains(capability.switch_id()),
            "the refusal names the switch: {text}"
        );
        assert!(
            !board.is_enabled(capability),
            "a refused enable leaves the switch off"
        );

        let empty_id = OwnerDecision::recorded("  ", "owner", "2026-12-23");
        assert!(
            board.enable(capability, Some(&empty_id)).is_err(),
            "an owner decision with an empty id must not enable a switch"
        );
        let no_owner = OwnerDecision::recorded("OD-1", "", "2026-12-23");
        assert!(
            board.enable(capability, Some(&no_owner)).is_err(),
            "an owner decision with no recorder must not enable a switch"
        );
        let undated = OwnerDecision::recorded("OD-1", "owner", "");
        assert!(
            board.enable(capability, Some(&undated)).is_err(),
            "an owner decision with no date must not enable a switch"
        );
        assert!(!board.is_enabled(capability));
    }
}

#[test]
fn a_recorded_owner_decision_enables_only_its_capability_and_can_be_rolled_back() {
    let mut board = SwitchBoard::all_off();
    let decision = OwnerDecision::recorded("OD-2026-12-23-1", "owner", "2026-12-23");
    board
        .enable(V13Capability::QpuJobs, Some(&decision))
        .expect("a recorded owner decision enables the named switch");

    assert!(board.is_enabled(V13Capability::QpuJobs));
    for other in [
        V13Capability::CrawlerFleet,
        V13Capability::ModelProviders,
        V13Capability::ProfitCompounding,
    ] {
        assert!(
            !board.is_enabled(other),
            "enabling one capability must not enable {other:?}"
        );
    }
    let switch = board.state(V13Capability::QpuJobs).unwrap();
    assert_eq!(switch.enabled_by.as_deref(), Some("OD-2026-12-23-1"));

    let second = OwnerDecision::recorded("OD-2026-12-23-2", "owner", "2026-12-23");
    assert!(
        board.enable(V13Capability::QpuJobs, Some(&second)).is_err(),
        "an already-enabled switch is not silently re-enabled under a second decision"
    );

    board
        .disable(V13Capability::QpuJobs)
        .expect("the switch rolls back off");
    assert!(!board.is_enabled(V13Capability::QpuJobs));
    assert!(
        board
            .state(V13Capability::QpuJobs)
            .unwrap()
            .enabled_by
            .is_none()
    );
    board
        .validate_defaults()
        .expect("after rollback every switch is off again");
}

#[test]
fn a_cost_ceiling_is_a_stated_decimal_amount_not_a_missing_field() {
    for capability in V13Capability::ALL {
        let spec = capability.spec();
        assert!(!spec.default_enabled);
        assert!(spec.cost_ceiling_usd_per_month > Decimal::ZERO);
        let state = SwitchBoard::all_off().state(capability).cloned().unwrap();
        assert_eq!(
            state.cost_ceiling_usd_per_month,
            spec.cost_ceiling_usd_per_month
        );
        assert_eq!(state.cost_ceiling_note, spec.cost_ceiling_note);
    }
}

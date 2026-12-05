//! The shared settlement convention: one term set for both halves.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use qip_contracts::settlement::SettlementConvention;

const ALL: [SettlementConvention; 3] = [
    SettlementConvention::T0,
    SettlementConvention::T1,
    SettlementConvention::T2,
];

#[test]
fn each_convention_counts_its_own_settlement_days_and_spells_itself_distinctly() {
    let days: Vec<u32> = ALL.iter().map(|c| c.days()).collect();
    assert_eq!(days, vec![0, 1, 2]);
    let labels: Vec<&str> = ALL.iter().map(|c| c.as_str()).collect();
    assert_eq!(labels, vec!["T+0", "T+1", "T+2"]);
}

/// Mutation, 2026-12-04: the `"T+1"` arm of `SettlementConvention::parse`
/// returning `T0` failed here at the `assert_eq!` (left `T0`, right `T1`).
#[test]
fn every_spelling_the_convention_writes_parses_back_to_itself() {
    for c in ALL {
        assert_eq!(SettlementConvention::parse(c.as_str()).unwrap(), c);
    }
}

/// Mutation, 2026-12-04, twice: `"T+3"` added to the `T2` arm of `parse`, and
/// `""` added to the `T0` arm (a blank defaulting to same-day). Each failed
/// here at the `is_err` assertion.
#[test]
fn a_convention_nobody_defined_is_refused_rather_than_defaulted() {
    for bad in ["T+3", "", "instant", "T+"] {
        assert!(SettlementConvention::parse(bad).is_err(), "{bad:?}");
    }
}

/// Mutation, 2026-12-04: `rename_all = "UPPERCASE"` on the enum failed here
/// (left `"T2"`, right `"t2"`).
#[test]
fn the_wire_form_is_snake_case_so_the_centre_and_a_cell_read_the_same_value() {
    let json = serde_json::to_string(&SettlementConvention::T2).unwrap();
    assert_eq!(json, "\"t2\"");
    let back: SettlementConvention = serde_json::from_str(&json).unwrap();
    assert_eq!(back, SettlementConvention::T2);
}

/// The readers' finding of 2026-12-05: only `T2`'s wire form was pinned, so a
/// `#[serde(rename = "T+1")]` on `T1` passed every settlement test in three
/// crates. The centre and a cell read each other's convention off the wire;
/// one variant spelled differently is a venue whose proceeds land on a day
/// the other half does not expect. Mutation: that rename on `T1`, or on `T0`.
#[test]
fn every_convention_has_its_own_snake_case_wire_form_and_reads_back_from_it() {
    let wire: Vec<String> = ALL
        .iter()
        .map(|c| serde_json::to_string(c).unwrap())
        .collect();
    assert_eq!(wire, vec!["\"t0\"", "\"t1\"", "\"t2\""]);
    for (c, json) in ALL.iter().zip(&wire) {
        let back: SettlementConvention = serde_json::from_str(json).unwrap();
        assert_eq!(&back, c, "{json}");
    }
    // The label is not the wire form: a record carrying it is refused.
    assert!(serde_json::from_str::<SettlementConvention>("\"T+1\"").is_err());
}

/// `parse` accepts four spellings of each convention and trims what
/// surrounds them; the round-trip test fed it only what `as_str` writes, so
/// nine of the twelve spellings and the trim could be deleted with the suite
/// green. A composition root reads this from configuration, where `t1` and a
/// trailing newline are what an operator types. Mutations: an arm reduced to
/// its `T+n` spelling; `text.trim()` replaced by `text`.
#[test]
fn every_accepted_spelling_parses_to_its_convention_with_or_without_surrounding_space() {
    let spellings: [(SettlementConvention, [&str; 4]); 3] = [
        (SettlementConvention::T0, ["T+0", "t+0", "T0", "t0"]),
        (SettlementConvention::T1, ["T+1", "t+1", "T1", "t1"]),
        (SettlementConvention::T2, ["T+2", "t+2", "T2", "t2"]),
    ];
    for (convention, accepted) in spellings {
        for text in accepted {
            assert_eq!(
                SettlementConvention::parse(text).unwrap(),
                convention,
                "{text:?}"
            );
            let padded = format!("  {text}\n");
            assert_eq!(
                SettlementConvention::parse(&padded).unwrap(),
                convention,
                "{padded:?}"
            );
        }
    }
    // Space inside a spelling is not surrounding space, and is refused.
    assert!(SettlementConvention::parse("T +1").is_err());
}

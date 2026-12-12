//! R12-GOV-6116, decision 33.318: the committed paper eligibility seed holds
//! a record for every venue and product class a deployed binary arms, and
//! every one of them is served in that binary's deployed configuration only
//! by a simulated source.
//!
//! ADR 0155 section 24 requires a paper record for every simulated venue. A
//! register armed for a venue the seed does not name refuses every promotion
//! (fail closed), and until this decision the deep brain's synthetic arm
//! armed XCME and OTC and the seed named neither, so no deployed deep brain
//! could promote anything. The opposite failure is the one that matters
//! more: a record for a venue a deployed binary reaches through a vendor
//! connector or a venue gateway would make the platform look permitted
//! somewhere real (ADR 0003). So each record is held to two facts read from
//! the code and the committed deployment configuration, not from the seed:
//!
//! * **Armed.** The venues and classes each binary arms are computed through
//!   the binary's own assembly: qip-api arms the committed catalogue
//!   (`data/datasets/universe.json`); the deep brain arms
//!   `reference::node_assembly` over the same catalogue on the synthetic
//!   arm, which is the arm every deployment selects (no tape and no replay
//!   variable in its `catalogue.tf` entry), and declares its foundry's
//!   strategies at `evolution::FOUNDRY_VENUE`.
//! * **Simulated.** Neither binary's `catalogue.tf` entry names a vendor
//!   connector except under a `var.<connector> == null ? {} :` guard whose
//!   variable defaults to null and is assigned in no environment's tfvars;
//!   neither names a venue gateway; and every catalogue instrument at a
//!   seeded venue is licensed `internal` or `synthetic`, never a vendor's.
//!
//! Mutations: drop the XCME record from the seed (the deep brain's armed
//! XCME is missing and its register refuses); add a vendor-licensed XCME
//! instrument to the catalogue (XCME is no longer served only by a simulated
//! source); drop the `var.deepbrain_connector == null ? {} :` guard (the
//! deep brain names a vendor connector unconditionally); give the deep
//! brain's entry a tape path (it is off its synthetic arm); grant one record
//! the `US` jurisdiction (both tests fail). Each fails here.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)] // integration tests may unwrap: a panic is the failure report

use qip_compliance::eligibility::EligibilityRecord;
use qip_core::Timestamp;
use qip_financial::quality::LicensingClass;
use qip_kernel::central::PromotionEligibility;
use qip_kernel::central::factory::AlphaFamily;
use std::collections::BTreeSet;
use std::path::PathBuf;

const SEED: &str = "data/datasets/paper-eligibility.json";
const CATALOGUE: &str = "data/datasets/universe.json";
const CATALOGUE_TF: &str = "infrastructure/terraform/catalogue.tf";
const VARIABLES_TF: &str = "infrastructure/terraform/variables.tf";
const ENVIRONMENTS: [&str; 4] = ["dev", "test", "stage", "prod"];

/// Inside every record's window: 2027-01-01, after the newest grant
/// (2026-12-12) and before the earliest expiry (2027-06-30).
fn inside() -> Timestamp {
    Timestamp::from_secs(1_798_761_600)
}

fn root() -> PathBuf {
    qip_acceptance::repository_root()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn records() -> Vec<EligibilityRecord> {
    serde_json::from_str(&read(SEED)).expect("the seed is a list of eligibility records")
}

/// The seed's subjects of one kind (`venue` or `product`).
fn seeded(kind: &str) -> BTreeSet<String> {
    let raw: serde_json::Value = serde_json::from_str(&read(SEED)).unwrap();
    raw.as_array()
        .unwrap()
        .iter()
        .filter(|record| record["subject"]["kind"] == kind)
        .map(|record| record["subject"]["id"].as_str().unwrap().to_string())
        .collect()
}

fn catalogue() -> qip_financial::Universe {
    qip_financial::catalogue::load(&read(CATALOGUE), inside())
        .expect("the committed catalogue loads")
        .universe
}

/// One binary's armed set, computed by its own assembly.
struct Armed {
    binary: &'static str,
    universe: qip_financial::Universe,
    /// Venues the binary declares strategies at beyond its universe.
    declared: BTreeSet<String>,
}

impl Armed {
    fn venues(&self) -> BTreeSet<String> {
        let mut venues: BTreeSet<String> = self.universe.iter().map(|r| r.venue.clone()).collect();
        venues.extend(self.declared.iter().cloned());
        venues
    }

    fn products(&self) -> BTreeSet<String> {
        self.universe
            .iter()
            .map(|r| r.asset_class.as_str().to_string())
            .collect()
    }
}

fn armed() -> Vec<Armed> {
    let (deep, synthetic) = qip_deepbrain::reference::node_assembly(
        catalogue(),
        false,
        false,
        7,
        qip_core::Duration::from_mins(1),
        inside(),
    )
    .expect("the deep brain's synthetic arm assembles");
    assert!(synthetic.is_some(), "premise: the synthetic arm was taken");
    // Premise: the synthetic arm arms venues the catalogue does not hold, so
    // the seed's new records answer a real armed list and not an empty one.
    let catalogued: BTreeSet<String> = catalogue().iter().map(|r| r.venue.clone()).collect();
    assert!(
        deep.iter().any(|r| !catalogued.contains(&r.venue)),
        "premise: the synthetic arm adds a venue beyond the catalogue"
    );
    vec![
        Armed {
            binary: "qip-api",
            universe: catalogue(),
            declared: BTreeSet::new(),
        },
        Armed {
            binary: "qip-deepbrain",
            universe: deep,
            declared: BTreeSet::from([qip_deepbrain::evolution::FOUNDRY_VENUE.to_string()]),
        },
    ]
}

/// The lines of one workload's entry in `catalogue.tf`'s Cloud Run catalogue.
fn workload_block(name: &str) -> String {
    let text = read(CATALOGUE_TF);
    let open = format!("    {name} = {{");
    let start = text
        .find(&format!("\n{open}\n"))
        .unwrap_or_else(|| panic!("{CATALOGUE_TF} has no `{open}` entry"));
    let rest = &text[start + 1..];
    let end = rest[open.len()..]
        .find("\n    }\n")
        .map_or(rest.len(), |at| at + open.len());
    rest[..end].to_string()
}

/// The non-comment HCL lines of `text`.
fn code_lines(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
}

/// Whether `binary` is configured to reach a vendor connector or a venue
/// gateway in any environment, with the reason when it is.
fn non_simulated_source(binary: &str) -> Option<String> {
    let block = workload_block(match binary {
        "qip-api" => "api",
        "qip-deepbrain" => "deepbrain",
        other => panic!("no catalogue entry for {other}"),
    });
    let lines: Vec<&str> = code_lines(&block).collect();
    for (index, line) in lines.iter().enumerate() {
        let key = line.trim_start();
        if key.starts_with("QIP_BROKER")
            || key.starts_with("QIP_VENUE")
            || key.starts_with("QIP_GATEWAY")
        {
            return Some(format!("{binary} names a venue gateway: {key}"));
        }
        if !key.starts_with("QIP_CONNECTOR_SOURCE") {
            continue;
        }
        // The guard is the line that opens the map the key sits in, directly
        // above it: an earlier guard in the entry guards some other map.
        let guard = index
            .checked_sub(1)
            .map(|above| lines[above].trim())
            .filter(|line| line.starts_with("var.") && line.ends_with("== null ? {} : {"))
            .map(str::to_string);
        let Some(guard) = guard else {
            return Some(format!(
                "{binary} names a vendor connector unconditionally: {key}"
            ));
        };
        let variable = guard
            .trim_start_matches("var.")
            .split_whitespace()
            .next()
            .unwrap()
            .to_string();
        let declared = read(VARIABLES_TF);
        let block_start = declared
            .find(&format!("variable \"{variable}\" {{"))
            .unwrap_or_else(|| panic!("{variable} is not declared"));
        let block_end = declared[block_start..]
            .find("\n}\n")
            .map_or(declared.len(), |at| block_start + at);
        if !code_lines(&declared[block_start..block_end])
            .any(|line| line.trim().replace(' ', "") == "default=null")
        {
            return Some(format!("{variable} does not default to null"));
        }
        for environment in ENVIRONMENTS {
            let path = format!("infrastructure/environments/{environment}/terraform.tfvars");
            if code_lines(&read(&path))
                .any(|line| line.trim_start().starts_with(&format!("{variable} ")))
                || code_lines(&read(&path))
                    .any(|line| line.trim_start().starts_with(&format!("{variable}=")))
            {
                return Some(format!("{path} assigns {variable}"));
            }
        }
    }
    // Either variable takes the deep brain off its synthetic arm
    // (`reference::node_assembly`), so the venues it arms would no longer be
    // the synthetic environment's.
    let arm_switches = ["QIP_DEEPBRAIN_TAPE_PATH", "QIP_DEEPBRAIN_REPLAY_PATH"];
    if binary == "qip-deepbrain"
        && let Some(key) = lines.iter().find(|line| {
            arm_switches
                .iter()
                .any(|s| line.trim_start().starts_with(s))
        })
    {
        return Some(format!(
            "{binary} is deployed off its synthetic arm: {}",
            key.trim()
        ));
    }
    None
}

#[test]
fn every_venue_and_class_a_deployed_binary_arms_is_seeded_and_served_only_by_a_simulated_source() {
    let venues = seeded("venue");
    let products = seeded("product");
    let catalogue = catalogue();
    let mut armed_anywhere = BTreeSet::new();
    for binary in armed() {
        // Premise: the binary arms something, so the checks below are
        // about a real list.
        assert!(
            !binary.venues().is_empty(),
            "{} arms no venue",
            binary.binary
        );

        // Seeded: every armed venue and class has a record, and the
        // binary's own register, armed the way its root arms it, admits the
        // family its sweeps declare.
        for venue in binary.venues() {
            assert!(
                venues.contains(&venue),
                "{} arms {venue} and the seed has no record for it",
                binary.binary
            );
        }
        for product in binary.products() {
            assert!(
                products.contains(&product),
                "{} arms product class {product} and the seed has no record for it",
                binary.binary
            );
        }
        let eligibility =
            PromotionEligibility::from_seed_for_universe(&read(SEED), SEED, &binary.universe)
                .expect("the root's arming");
        let mut declared_venues = eligibility.venues.clone();
        declared_venues.extend(binary.declared.iter().cloned());
        eligibility
            .register
            .admit_deployment(
                AlphaFamily::MomentumAndTrend.as_str(),
                &eligibility.products,
                &declared_venues,
                &eligibility.jurisdiction,
                inside(),
            )
            .unwrap_or_else(|refusal| {
                panic!(
                    "{}'s register refuses: {}",
                    binary.binary,
                    refusal.message()
                )
            });

        // Simulated: the binary's deployed configuration reaches no vendor
        // connector and no venue gateway, and no catalogue instrument at a
        // venue it arms is a vendor's.
        if let Some(reason) = non_simulated_source(binary.binary) {
            panic!("{reason}");
        }
        for venue in binary.venues() {
            for record in catalogue.iter().filter(|r| r.venue == venue) {
                let licensing = record.provenance.licensing;
                assert!(
                    matches!(
                        licensing,
                        LicensingClass::Internal | LicensingClass::Synthetic
                    ),
                    "{} arms {venue}, and the catalogue's {} there is licensed {licensing:?}: a \
                     vendor's instrument, not a simulated one",
                    binary.binary,
                    record.symbol
                );
            }
        }
        armed_anywhere.extend(binary.venues());
    }
    // And the converse: the seed names no venue nothing arms, so a record
    // cannot stand for a real venue no binary serves.
    for venue in &venues {
        assert!(
            armed_anywhere.contains(venue),
            "the seed records {venue}, which no deployed binary arms"
        );
    }
}

#[test]
fn every_record_grants_the_paper_jurisdiction_only() {
    let records = records();
    assert!(!records.is_empty(), "premise: the seed holds records");
    for record in &records {
        assert_eq!(
            record.jurisdictions,
            BTreeSet::from(["paper".to_string()]),
            "{} names a jurisdiction other than paper",
            record.subject
        );
    }
}

#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_core::Decimal;
use qip_ingest_fabric::coverage::{
    CoverageMatrix, GeographyClass, Region, SourceClass, UN_MEMBERS, UN_OBSERVERS, geographies,
    languages,
};
use std::collections::BTreeSet;

#[test]
fn the_matrix_enumerates_all_un_members_observers_territories_and_offshore_centres() {
    // A claim of worldwide coverage must enumerate every state, not a sample.
    assert_eq!(
        UN_MEMBERS.len(),
        193,
        "the UN member enumeration must hold all 193 member states"
    );
    let member_names: BTreeSet<&str> = UN_MEMBERS.iter().map(|(name, _)| *name).collect();
    assert_eq!(member_names.len(), 193, "UN member names must be unique");
    assert_eq!(UN_OBSERVERS.len(), 2, "there are two UN observer states");

    let geos = geographies();
    assert!(
        geos.len() > 200,
        "geography axis holds only {} entries",
        geos.len()
    );
    for (name, _) in UN_MEMBERS {
        let geography = geos
            .iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("UN member {name} is missing from the coverage matrix"));
        assert!(
            geography.has_class(GeographyClass::UnMember),
            "UN member {name} is not classified as a member"
        );
    }
    for (name, _) in UN_OBSERVERS {
        let geography = geos
            .iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("UN observer {name} is missing from the coverage matrix"));
        assert!(
            geography.has_class(GeographyClass::UnObserver),
            "UN observer {name} is not classified as an observer"
        );
    }
    let cayman = geos
        .iter()
        .find(|entry| entry.name == "Cayman Islands")
        .expect("Cayman Islands is a major territory and offshore centre");
    assert!(cayman.has_class(GeographyClass::Territory));
    assert!(cayman.has_class(GeographyClass::OffshoreFinancialCentre));
    let jersey = geos
        .iter()
        .find(|entry| entry.name == "Jersey")
        .expect("Jersey is an offshore financial centre");
    assert!(jersey.has_class(GeographyClass::OffshoreFinancialCentre));
    assert!(jersey.has_class(GeographyClass::Territory));
    assert!(
        geos.iter()
            .all(|geography| Region::ALL.contains(&geography.region)),
        "every geography must belong to a known region"
    );
}

#[test]
fn the_declared_language_set_has_at_least_sixty_unique_languages_and_nine_source_classes() {
    assert_eq!(
        SourceClass::ALL.len(),
        9,
        "blueprint §35.1 names nine source classes"
    );
    let langs = languages();
    assert!(
        langs.len() >= 60,
        "the declared language set holds only {} languages",
        langs.len()
    );
    let codes: BTreeSet<&str> = langs.iter().map(|language| language.code).collect();
    assert_eq!(codes.len(), langs.len(), "language codes must be unique");
    assert!(
        langs
            .iter()
            .all(|language| !language.name.is_empty() && !language.script.is_empty()),
        "every language must name itself and its script"
    );
    let matrix = CoverageMatrix::new();
    assert_eq!(matrix.source_classes(), SourceClass::ALL);
    assert_eq!(matrix.geography_axis().len(), geographies().len());
    assert_eq!(matrix.language_axis().len(), langs.len());
    assert_eq!(
        matrix.total_cells(),
        geographies().len() * langs.len() * SourceClass::ALL.len(),
        "the matrix must enumerate every geography x language x class cell"
    );
}

#[test]
fn an_uncovered_cell_is_a_ranked_gap_and_a_covered_cell_is_not() {
    let mut matrix = CoverageMatrix::new();
    let before = matrix.ranked_gaps();
    assert!(!before.is_empty(), "a matrix with no sources has gaps");
    assert!(
        before
            .windows(2)
            .all(|pair| pair[0].value_of_information >= pair[1].value_of_information),
        "gaps must be ranked from highest to lowest value of information"
    );
    assert!(
        before
            .iter()
            .all(|gap| gap.value_of_information > Decimal::ZERO),
        "every gap must carry a positive value of information"
    );

    matrix
        .register_source(
            "src-exchange",
            "United States of America",
            "en",
            SourceClass::MarketAndReference,
        )
        .expect("a known geography, declared language and class is registered");
    assert!(
        matrix.is_covered(
            "United States of America",
            "en",
            SourceClass::MarketAndReference
        ),
        "the registered cell is covered"
    );
    assert_eq!(
        matrix.sources_for(
            "United States of America",
            "en",
            SourceClass::MarketAndReference
        ),
        ["src-exchange".to_string()]
    );
    let gaps = matrix.ranked_gaps();
    assert_eq!(
        gaps.len(),
        before.len() - 1,
        "exactly one cell moved from gap to covered"
    );
    assert!(
        !gaps.iter().any(|gap| {
            gap.geography == "United States of America"
                && gap.language == "en"
                && gap.class == SourceClass::MarketAndReference
        }),
        "a covered cell must not appear as a gap"
    );
    let uncovered = gaps
        .iter()
        .find(|gap| {
            gap.geography == "Kenya"
                && gap.language == "sw"
                && gap.class == SourceClass::NewsAndResearch
        })
        .expect("an uncovered cell must be recorded as a ranked gap");
    assert!(
        uncovered.value_of_information > Decimal::ZERO,
        "a recorded gap has a measured value of information"
    );
    assert!(
        gaps.windows(2)
            .all(|pair| pair[0].value_of_information >= pair[1].value_of_information),
        "gaps stay ranked after registration"
    );

    let counts = matrix.covered_by_region_language_class();
    assert_eq!(
        counts.get(&(
            Region::Americas,
            "en".to_string(),
            SourceClass::MarketAndReference
        )),
        Some(&1),
        "coverage is countable by region, language and class"
    );
    assert!(
        matrix
            .register_source("src-x", "Atlantis", "en", SourceClass::NewsAndResearch)
            .is_err(),
        "a geography outside the matrix is refused instead of creating a cell"
    );
    assert!(
        matrix
            .register_source("src-x", "Kenya", "xx", SourceClass::NewsAndResearch)
            .is_err(),
        "a language outside the declared set is refused"
    );
}

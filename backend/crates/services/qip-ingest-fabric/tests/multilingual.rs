#![allow(clippy::unwrap_used, clippy::expect_used)]

use qip_ingest_fabric::multilingual::{
    Entity, EntityResolver, Script, TranslationProvenance, detect_language, detect_script,
    evidence_from_original, evidence_from_translation,
};

#[test]
fn a_non_english_source_yields_evidence_naming_the_original_language_and_translation_engine() {
    let french = "La société a publié ses résultats annuels avec une hausse du chiffre d'affaires";
    let detection = detect_language(french).expect("French text is detected");
    assert_eq!(detection.language_code, "fr");
    assert_eq!(detection.script, Script::Latin);
    assert!(detection.matched_terms > 0);

    let translation = TranslationProvenance::new("in-tree-translate", "2.1.0")
        .expect("engine and version are recorded");
    assert!(
        translation.derived,
        "a translation is a derived representation"
    );
    let evidence = evidence_from_translation(
        "claim-fr-1",
        "The company published its annual results with higher revenue",
        &detection,
        "en",
        translation.clone(),
    )
    .expect("translated evidence is produced");
    assert_eq!(
        evidence.original_language, "fr",
        "original language is kept"
    );
    assert_eq!(evidence.original_script, Script::Latin);
    assert_eq!(evidence.representation_language, "en");
    let recorded = evidence
        .translation
        .as_ref()
        .expect("translation provenance is present");
    assert_eq!(recorded.engine, "in-tree-translate");
    assert_eq!(recorded.version, "2.1.0");
    assert!(recorded.derived);

    // An untranslated original-language claim keeps the original as its
    // representation and carries no translation record.
    let original = evidence_from_original("claim-fr-2", french, &detection)
        .expect("original-language evidence is produced");
    assert_eq!(original.original_language, "fr");
    assert_eq!(original.representation_language, "fr");
    assert!(original.translation.is_none());

    // A translation record that claims not to be derived, or names no engine,
    // is refused rather than silently treated as the original.
    let mut forged = translation;
    forged.derived = false;
    assert!(
        evidence_from_translation("claim-fr-3", "text", &detection, "en", forged).is_err(),
        "a non-derived translation record is refused"
    );
    assert!(TranslationProvenance::new("", "1.0").is_err());
}

#[test]
fn the_resolver_matches_aliases_across_languages_scripts_and_entity_mentions() {
    let mut resolver = EntityResolver::new();
    resolver
        .register(
            Entity::new("entity-apple", "Apple Inc.")
                .expect("entity")
                .with_alias("Apple")
                .with_alias("苹果公司")
                .with_alias("أبل")
                .with_language("en")
                .with_language("zh")
                .with_language("ar"),
        )
        .expect("register");
    assert_eq!(resolver.len(), 1);
    assert_eq!(
        resolver.resolve("Apple").map(|entity| entity.id.as_str()),
        Some("entity-apple")
    );
    assert_eq!(
        resolver
            .resolve("La société Apple a publié ses résultats")
            .map(|entity| entity.id.as_str()),
        Some("entity-apple"),
        "a mention in a French sentence resolves the alias"
    );
    assert_eq!(
        resolver
            .resolve("أعلنت أبل عن نتائجها السنوية")
            .map(|entity| entity.id.as_str()),
        Some("entity-apple"),
        "an Arabic mention resolves the Arabic alias"
    );
    assert_eq!(
        resolver
            .resolve("苹果公司发布年度业绩")
            .map(|entity| entity.id.as_str()),
        Some("entity-apple"),
        "a Chinese mention resolves the Chinese alias"
    );
    assert!(resolver.resolve("Some Other Company").is_none());
    assert!(
        resolver
            .register(Entity::new("entity-apple", "Duplicate").expect("entity"))
            .is_err(),
        "duplicate entity ids are refused"
    );
}

#[test]
fn language_and_script_detection_cover_major_scripts_and_refuse_unknown_text() {
    assert_eq!(
        detect_script("公司发布了年度业绩报告").expect("Han script"),
        Script::Han
    );
    assert_eq!(
        detect_script("Компания опубликовала результаты").expect("Cyrillic script"),
        Script::Cyrillic
    );
    assert_eq!(
        detect_language("公司发布了年度业绩报告")
            .expect("Chinese is detected")
            .language_code,
        "zh"
    );
    assert_eq!(
        detect_language("أعلنت الشركة عن نتائجها السنوية")
            .expect("Arabic is detected")
            .language_code,
        "ar"
    );
    assert_eq!(
        detect_language("The company reported annual results with higher revenue")
            .expect("English is detected")
            .language_code,
        "en"
    );
    assert_eq!(
        detect_language("La sociedad publicó sus resultados anuales con una subida")
            .expect("Spanish is detected")
            .language_code,
        "es"
    );
    assert!(
        detect_language("zzzz qqqq xxxx").is_err(),
        "text with no matching language table is refused rather than guessed"
    );
    assert!(detect_language("   ").is_err());
}

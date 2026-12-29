//! R13-MODEL-11052: training corpora carry source rights and exclusion
//! records; training refuses an unlicensed or excluded document; an exported
//! model pack names its corpus manifest and rights.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use qip_frontier_ai::corpus::{DocumentRights, TermsUse, TrainingCorpus, TrainingPurpose};
use std::collections::BTreeSet;

fn rights(
    id: &str,
    licence: &str,
    terms: TermsUse,
    purposes: &[TrainingPurpose],
    excluded: bool,
    opt_out: bool,
) -> DocumentRights {
    DocumentRights {
        document_id: id.to_string(),
        licence: licence.to_string(),
        terms,
        allowed_purposes: purposes.iter().copied().collect(),
        excluded,
        opt_out,
    }
}

#[test]
fn training_refuses_an_unlicensed_or_excluded_document() {
    let mut unlicensed = TrainingCorpus::new("corpus-unlicensed", TrainingPurpose::ModelTraining)
        .expect("a named corpus");
    unlicensed
        .add_document(rights(
            "doc-1",
            "   ",
            TermsUse::PermitsTraining,
            &[TrainingPurpose::ModelTraining],
            false,
            false,
        ))
        .expect("the document is recorded");
    let error = unlicensed
        .train()
        .expect_err("training must refuse an unlicensed document");
    assert!(
        error.to_string().contains("no recorded licence"),
        "the refusal must name the missing licence: {error}"
    );

    let mut forbidding = TrainingCorpus::new("corpus-forbidding", TrainingPurpose::ModelTraining)
        .expect("a named corpus");
    forbidding
        .add_document(rights(
            "doc-2",
            "CC-BY-NC-4.0",
            TermsUse::ForbidsTraining,
            &[TrainingPurpose::ModelTraining],
            false,
            false,
        ))
        .expect("the document is recorded");
    let error = forbidding
        .train()
        .expect_err("training must refuse forbidding terms");
    assert!(
        error.to_string().contains("forbid model training"),
        "the refusal must name the terms: {error}"
    );

    let mut excluded = TrainingCorpus::new("corpus-excluded", TrainingPurpose::ModelTraining)
        .expect("a named corpus");
    excluded
        .add_document(rights(
            "doc-3",
            "internal-1",
            TermsUse::PermitsTraining,
            &[TrainingPurpose::ModelTraining],
            true,
            false,
        ))
        .expect("the document is recorded");
    let error = excluded
        .train()
        .expect_err("training must refuse an excluded document");
    assert!(error.to_string().contains("exclusion list"));

    let mut opted_out = TrainingCorpus::new("corpus-opt-out", TrainingPurpose::ModelTraining)
        .expect("a named corpus");
    opted_out
        .add_document(rights(
            "doc-4",
            "internal-1",
            TermsUse::PermitsTraining,
            &[TrainingPurpose::ModelTraining],
            false,
            true,
        ))
        .expect("the document is recorded");
    let error = opted_out
        .train()
        .expect_err("training must refuse an opted-out document");
    assert!(error.to_string().contains("opted out"));
}

#[test]
fn training_refuses_a_document_on_the_exclusion_list() {
    let mut corpus = TrainingCorpus::new("corpus-exclusions", TrainingPurpose::ModelTraining)
        .expect("a named corpus");
    corpus
        .add_document(rights(
            "doc-used",
            "internal-1",
            TermsUse::PermitsTraining,
            &[TrainingPurpose::ModelTraining],
            false,
            false,
        ))
        .expect("the document is recorded");
    corpus
        .add_document(rights(
            "doc-opted-out",
            "CC-BY-4.0",
            TermsUse::PermitsTraining,
            &[TrainingPurpose::ModelTraining],
            false,
            false,
        ))
        .expect("the second document is recorded");
    assert!(
        corpus.train().is_ok(),
        "premise: both documents are permitted before the exclusion is added"
    );

    corpus
        .exclude("doc-opted-out")
        .expect("the exclusion list is recorded");
    let error = corpus
        .train()
        .expect_err("a listed exclusion must stop the training run");
    assert!(
        error.to_string().contains("exclusion list"),
        "the refusal must name the exclusion list: {error}"
    );
    assert!(
        corpus
            .export_model_pack("pack-refused", "1.0.0", "reflex-model")
            .is_err(),
        "a pack cannot be exported when training is refused"
    );
}

#[test]
fn an_exported_model_pack_names_the_corpus_manifest_and_its_rights() {
    let mut corpus = TrainingCorpus::new("corpus-2026-12-q4", TrainingPurpose::ModelTraining)
        .expect("a named corpus");
    corpus
        .add_document(rights(
            "doc-a",
            "CC-BY-4.0",
            TermsUse::PermitsTraining,
            &[TrainingPurpose::ModelTraining, TrainingPurpose::Evaluation],
            false,
            false,
        ))
        .expect("doc-a");
    corpus
        .add_document(rights(
            "doc-b",
            "internal-research-1",
            TermsUse::PermitsTraining,
            &[TrainingPurpose::ModelTraining],
            false,
            false,
        ))
        .expect("doc-b");
    corpus
        .exclude("doc-opted-out")
        .expect("the exclusion is recorded");
    assert_eq!(corpus.documents.len(), 2, "premise: two documents used");

    let pack = corpus
        .export_model_pack("pack-reflex-trend", "1.2.0", "reflex-trend")
        .expect("a permitted corpus exports a model pack");
    assert_eq!(pack.pack_id, "pack-reflex-trend");
    assert_eq!(pack.version, "1.2.0");
    assert_eq!(
        pack.corpus.manifest_id, "corpus-2026-12-q4",
        "the pack must name its corpus manifest"
    );
    assert_eq!(pack.corpus.purpose, TrainingPurpose::ModelTraining);
    assert_eq!(pack.corpus.document_count, 2);
    assert!(
        pack.corpus.licences.contains("CC-BY-4.0")
            && pack.corpus.licences.contains("internal-research-1"),
        "the pack must carry every source licence: {:?}",
        pack.corpus.licences
    );
    assert!(
        pack.corpus
            .allowed_purposes
            .contains(&TrainingPurpose::ModelTraining),
        "the pack must carry the allowed purposes"
    );
    assert!(
        pack.corpus.excluded_documents.contains("doc-opted-out"),
        "the pack must carry the exclusion record"
    );
    let licences: BTreeSet<&String> = pack.corpus.licences.iter().collect();
    assert_eq!(licences.len(), 2, "premise: both licences are distinct");
}

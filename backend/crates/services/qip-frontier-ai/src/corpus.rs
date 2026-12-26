//! Training-corpus rights and model-pack provenance.
//!
//! A model trained on a document whose licence forbids training carries that
//! defect into every pack it ships. Every training corpus therefore records a
//! manifest of its source documents, licences, terms, allowed purposes and
//! exclusion list, and training refuses any document whose terms forbid the
//! use or that a person opted out.

use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a document is being used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainingPurpose {
    ModelTraining,
    Evaluation,
    Inference,
}

/// What a source's terms say about training use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TermsUse {
    PermitsTraining,
    ForbidsTraining,
    Unreviewed,
}

/// The recorded rights for one source document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentRights {
    pub document_id: String,
    pub licence: String,
    pub terms: TermsUse,
    pub allowed_purposes: BTreeSet<TrainingPurpose>,
    pub excluded: bool,
    pub opt_out: bool,
}

impl DocumentRights {
    /// Refuse unless this document may be used for `purpose`.
    ///
    /// Order of refusals: missing identity, exclusion, opt-out, missing
    /// licence, unreviewed terms, terms that forbid training, purpose not in
    /// the allowed set. Nothing is assumed and nothing is clamped.
    pub fn check(&self, purpose: TrainingPurpose) -> Result<()> {
        if self.document_id.trim().is_empty() {
            return Err(Error::invalid("a document must have an id"));
        }
        if self.excluded {
            return Err(Error::denied(format!(
                "document {} is on the exclusion list; training refuses it",
                self.document_id
            )));
        }
        if self.opt_out {
            return Err(Error::denied(format!(
                "document {} opted out; training refuses it",
                self.document_id
            )));
        }
        if self.licence.trim().is_empty() {
            return Err(Error::denied(format!(
                "document {} has no recorded licence; training refuses an unlicensed document",
                self.document_id
            )));
        }
        match self.terms {
            TermsUse::Unreviewed => {
                return Err(Error::denied(format!(
                    "document {} terms have not been reviewed; training refuses it",
                    self.document_id
                )));
            }
            TermsUse::ForbidsTraining if purpose == TrainingPurpose::ModelTraining => {
                return Err(Error::denied(format!(
                    "document {} terms forbid model training; training refuses it",
                    self.document_id
                )));
            }
            TermsUse::PermitsTraining | TermsUse::ForbidsTraining => {}
        }
        if !self.allowed_purposes.contains(&purpose) {
            return Err(Error::denied(format!(
                "document {} is not allowed for {:?}; training refuses it",
                self.document_id, purpose
            )));
        }
        Ok(())
    }
}

/// The provenance a model pack carries from its training corpus.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CorpusProvenance {
    pub manifest_id: String,
    pub purpose: TrainingPurpose,
    pub document_count: usize,
    pub licences: BTreeSet<String>,
    pub allowed_purposes: BTreeSet<TrainingPurpose>,
    pub excluded_documents: BTreeSet<String>,
}

/// An exported model pack with its corpus provenance record attached.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelPack {
    pub pack_id: String,
    pub version: String,
    pub model_name: String,
    pub corpus: CorpusProvenance,
}

/// A training corpus manifest: the documents and the exclusion list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingCorpus {
    pub manifest_id: String,
    pub purpose: TrainingPurpose,
    pub documents: Vec<DocumentRights>,
    pub exclusions: BTreeSet<String>,
}

/// What a permitted training run used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingReport {
    pub manifest_id: String,
    pub documents_used: Vec<String>,
    pub licences: BTreeSet<String>,
}

impl TrainingCorpus {
    pub fn new(manifest_id: &str, purpose: TrainingPurpose) -> Result<Self> {
        if manifest_id.trim().is_empty() {
            return Err(Error::invalid(
                "a training corpus must record a manifest id",
            ));
        }
        Ok(Self {
            manifest_id: manifest_id.to_string(),
            purpose,
            documents: Vec::new(),
            exclusions: BTreeSet::new(),
        })
    }

    /// Record a document's rights. A duplicate document id is refused.
    pub fn add_document(&mut self, rights: DocumentRights) -> Result<()> {
        if rights.document_id.trim().is_empty() {
            return Err(Error::invalid("a document must have an id"));
        }
        if self
            .documents
            .iter()
            .any(|document| document.document_id == rights.document_id)
        {
            return Err(Error::invalid(format!(
                "document {} is already in manifest {}",
                rights.document_id, self.manifest_id
            )));
        }
        self.documents.push(rights);
        Ok(())
    }

    /// Add a document id to the exclusion/opt-out list.
    pub fn exclude(&mut self, document_id: &str) -> Result<()> {
        if document_id.trim().is_empty() {
            return Err(Error::invalid(
                "an exclusion list entry must name a document",
            ));
        }
        self.exclusions.insert(document_id.to_string());
        Ok(())
    }

    /// Check every document's rights for this corpus's purpose.
    ///
    /// Training refuses the whole run when any document is unlicensed,
    /// excluded, opted out, has unreviewed or forbidding terms, or does not
    /// allow the purpose. An empty corpus is refused too: a manifest with no
    /// documents has no rights to record.
    pub fn train(&self) -> Result<TrainingReport> {
        if self.documents.is_empty() {
            return Err(Error::invalid(format!(
                "manifest {} lists no documents; there is nothing to train on",
                self.manifest_id
            )));
        }
        let mut documents_used = Vec::new();
        let mut licences = BTreeSet::new();
        for document in &self.documents {
            if self.exclusions.contains(&document.document_id) {
                return Err(Error::denied(format!(
                    "document {} is on manifest {}'s exclusion list; training refused",
                    document.document_id, self.manifest_id
                )));
            }
            document.check(self.purpose)?;
            documents_used.push(document.document_id.clone());
            licences.insert(document.licence.clone());
        }
        Ok(TrainingReport {
            manifest_id: self.manifest_id.clone(),
            documents_used,
            licences,
        })
    }

    /// Export the trained model pack, carrying the corpus manifest and rights.
    /// Export refuses when training would.
    pub fn export_model_pack(
        &self,
        pack_id: &str,
        version: &str,
        model_name: &str,
    ) -> Result<ModelPack> {
        if pack_id.trim().is_empty() || version.trim().is_empty() || model_name.trim().is_empty() {
            return Err(Error::invalid(
                "a model pack must name its id, version and model",
            ));
        }
        let report = self.train()?;
        let mut allowed_purposes = BTreeSet::new();
        for document in &self.documents {
            allowed_purposes.extend(document.allowed_purposes.iter().copied());
        }
        Ok(ModelPack {
            pack_id: pack_id.to_string(),
            version: version.to_string(),
            model_name: model_name.to_string(),
            corpus: CorpusProvenance {
                manifest_id: self.manifest_id.clone(),
                purpose: self.purpose,
                document_count: report.documents_used.len(),
                licences: report.licences,
                allowed_purposes,
                excluded_documents: self.exclusions.clone(),
            },
        })
    }
}

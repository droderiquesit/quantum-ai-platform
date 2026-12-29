//! Frontier-to-reflex distillation: signed, attested, independently evaluated
//! bounded packages.
//!
//! A validated slow-lane discovery becomes a symbolic constraint or a small
//! reflex model compiled into a bounded package. The package carries its
//! independent evaluation record and an attestation signed over its canonical
//! bytes. The reflex path accepts only a signed package whose evaluation
//! passed and whose signature verifies; it never calls a frontier model.

use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use qip_core::hash::{hmac_sha256, sha256_hex, to_hex};
use serde::{Deserialize, Serialize};

/// The kind of distilled artifact.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryKind {
    SymbolicConstraint,
    SpecialistModel,
    ReflexModel,
}

/// The bounded runtime envelope the package must fit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundedLimits {
    pub max_runtime_ms: u64,
    pub max_memory_bytes: u64,
    pub max_inputs: usize,
}

/// The deterministic content of a distilled package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistilledContent {
    /// Symbolic constraints: named rules the reflex path checks directly.
    SymbolicConstraints(Vec<String>),
    /// A bounded linear reflex model: score = sum(input * weight), take the
    /// positive side of `threshold`.
    ReflexLinear {
        features: Vec<String>,
        weights: Vec<i64>,
        threshold: i64,
    },
}

/// The independent evaluation that must pass before promotion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IndependentEvaluation {
    pub evaluator: String,
    pub passed: bool,
    pub score: f64,
    pub evaluated_at: Timestamp,
    pub summary: String,
}

/// An attestation over the package's canonical bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attestation {
    pub digest_hex: String,
    pub signer: String,
    pub signed_at: Timestamp,
}

/// The package body before it is signed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DistilledPackage {
    pub package_id: String,
    pub version: String,
    pub source_discovery_id: String,
    pub kind: DiscoveryKind,
    pub limits: BoundedLimits,
    pub content: DistilledContent,
    pub evaluation: IndependentEvaluation,
}

impl DistilledPackage {
    fn validate(&self) -> Result<()> {
        if self.package_id.trim().is_empty()
            || self.version.trim().is_empty()
            || self.source_discovery_id.trim().is_empty()
        {
            return Err(Error::invalid(
                "a distilled package must name its id, version and source discovery",
            ));
        }
        if self.limits.max_runtime_ms == 0
            || self.limits.max_memory_bytes == 0
            || self.limits.max_inputs == 0
        {
            return Err(Error::invalid(
                "a bounded package must state positive runtime, memory and input limits",
            ));
        }
        match (&self.kind, &self.content) {
            (DiscoveryKind::SymbolicConstraint, DistilledContent::SymbolicConstraints(rules)) => {
                if rules.is_empty() || rules.iter().any(|rule| rule.trim().is_empty()) {
                    return Err(Error::invalid(
                        "a symbolic constraint package must contain at least one non-empty rule",
                    ));
                }
            }
            (
                DiscoveryKind::SpecialistModel | DiscoveryKind::ReflexModel,
                DistilledContent::ReflexLinear {
                    features, weights, ..
                },
            ) => {
                if features.is_empty()
                    || features.len() != weights.len()
                    || features.iter().any(|feature| feature.trim().is_empty())
                {
                    return Err(Error::invalid(
                        "a linear reflex model needs matching, named features and weights",
                    ));
                }
            }
            _ => {
                return Err(Error::invalid(
                    "the package kind does not match its distilled content",
                ));
            }
        }
        if self.evaluation.evaluator.trim().is_empty() || self.evaluation.summary.trim().is_empty()
        {
            return Err(Error::invalid(
                "an independent evaluation must name its evaluator and summary",
            ));
        }
        if !self.evaluation.score.is_finite() {
            return Err(Error::invalid(
                "an evaluation score must be a finite number",
            ));
        }
        Ok(())
    }
}

fn canonical_bytes(package: &DistilledPackage) -> Result<Vec<u8>> {
    serde_json::to_vec(package)
        .map_err(|error| Error::schema(format!("package could not be canonicalised: {error}")))
}

/// A package with optional attestation and signature fields. `None` in either
/// field is an unsigned package, which the reflex path refuses.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackageArtifact {
    pub package: DistilledPackage,
    pub attestation: Option<Attestation>,
    pub signature_hex: Option<String>,
}

/// Sign and attest a distilled package whose independent evaluation passed.
///
/// The signature is an in-tree HMAC-SHA-256 over the package's canonical JSON
/// bytes, keyed by the caller's signing key. A package that has not passed its
/// independent evaluation cannot be signed.
pub fn sign_package(
    package: DistilledPackage,
    signing_key: &[u8],
    signer: &str,
    signed_at: Timestamp,
) -> Result<PackageArtifact> {
    package.validate()?;
    if signing_key.is_empty() {
        return Err(Error::invalid("a package signing key must be non-empty"));
    }
    if signer.trim().is_empty() {
        return Err(Error::invalid("an attestation must name its signer"));
    }
    if !package.evaluation.passed {
        return Err(Error::denied(format!(
            "package {} has not passed independent evaluation; signing and promotion are refused",
            package.package_id
        )));
    }
    let bytes = canonical_bytes(&package)?;
    let digest_hex = sha256_hex(&bytes);
    let signature_hex = to_hex(&hmac_sha256(signing_key, &bytes));
    Ok(PackageArtifact {
        package,
        attestation: Some(Attestation {
            digest_hex,
            signer: signer.to_string(),
            signed_at,
        }),
        signature_hex: Some(signature_hex),
    })
}

/// The executable form of a verified distilled package. It holds no model
/// gateway or registry handle, so the reflex path has no way to call a
/// frontier model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReflexProgram {
    pub package_id: String,
    pub version: String,
    pub kind: DiscoveryKind,
    pub limits: BoundedLimits,
    pub content: DistilledContent,
}

impl ReflexProgram {
    /// Evaluate a bounded linear reflex model. Symbolic constraint packages
    /// are checked by their named rules and have no numeric evaluation here.
    pub fn evaluate(&self, inputs: &[i64]) -> Result<bool> {
        if inputs.len() > self.limits.max_inputs {
            return Err(Error::invalid(format!(
                "reflex package {} accepts at most {} inputs, got {}",
                self.package_id,
                self.limits.max_inputs,
                inputs.len()
            )));
        }
        match &self.content {
            DistilledContent::SymbolicConstraints(_) => Err(Error::invalid(
                "symbolic constraint packages are evaluated by their rules, not by a linear \
                 score",
            )),
            DistilledContent::ReflexLinear {
                features,
                weights,
                threshold,
            } => {
                if inputs.len() < weights.len() {
                    return Err(Error::invalid(format!(
                        "reflex package {} needs {} feature values, got {}",
                        self.package_id,
                        weights.len(),
                        inputs.len()
                    )));
                }
                let mut score: i64 = 0;
                for (value, weight) in inputs.iter().zip(weights.iter()) {
                    let term = value
                        .checked_mul(*weight)
                        .ok_or_else(|| Error::numeric("reflex score overflowed"))?;
                    score = score
                        .checked_add(term)
                        .ok_or_else(|| Error::numeric("reflex score overflowed"))?;
                }
                let _ = features;
                Ok(score >= *threshold)
            }
        }
    }
}

/// The reflex path's loading gate: it accepts only an attested, signed package
/// whose evaluation passed and whose signature verifies under the key it was
/// signed with.
#[derive(Clone, Debug, Default)]
pub struct ReflexRuntime;

impl ReflexRuntime {
    pub fn new() -> Self {
        Self
    }

    /// Verify and load a distilled package for the reflex path.
    ///
    /// Refusals, in order: unsigned (no attestation or no signature), failed
    /// evaluation, invalid content, digest mismatch (content changed after
    /// attestation), signature mismatch (wrong key or tampering).
    pub fn load(&self, artifact: &PackageArtifact, signing_key: &[u8]) -> Result<ReflexProgram> {
        if signing_key.is_empty() {
            return Err(Error::invalid(
                "a package verification key must be non-empty",
            ));
        }
        let Some(attestation) = &artifact.attestation else {
            return Err(Error::denied(format!(
                "package {} is unsigned (no attestation); the reflex path refuses an unsigned \
                 package",
                artifact.package.package_id
            )));
        };
        let Some(signature) = &artifact.signature_hex else {
            return Err(Error::denied(format!(
                "package {} is unsigned (no signature); the reflex path refuses an unsigned \
                 package",
                artifact.package.package_id
            )));
        };
        artifact.package.validate()?;
        if !artifact.package.evaluation.passed {
            return Err(Error::denied(format!(
                "package {} has not passed independent evaluation; promotion is refused",
                artifact.package.package_id
            )));
        }
        let bytes = canonical_bytes(&artifact.package)?;
        let digest_hex = sha256_hex(&bytes);
        if digest_hex != attestation.digest_hex {
            return Err(Error::denied(format!(
                "package {} attestation digest does not match its content; the package changed \
                 after attestation",
                artifact.package.package_id
            )));
        }
        let expected = to_hex(&hmac_sha256(signing_key, &bytes));
        if signature != &expected {
            return Err(Error::denied(format!(
                "package {} signature does not verify; tampered or signed with another key",
                artifact.package.package_id
            )));
        }
        Ok(ReflexProgram {
            package_id: artifact.package.package_id.clone(),
            version: artifact.package.version.clone(),
            kind: artifact.package.kind,
            limits: artifact.package.limits.clone(),
            content: artifact.package.content.clone(),
        })
    }
}

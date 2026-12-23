//! Post-quantum cryptography readiness (§36.6).
//!
//! The platform keeps an inventory of long-lived secrets, signing keys and
//! record-integrity mechanisms. Each inventory entry names a hybrid
//! post-quantum target, a migration plan and the test that holds the entry
//! present. This is a security programme independent of any quantum compute
//! job; no entry claims a hybrid scheme is deployed.

use qip_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Whether any hybrid post-quantum scheme is deployed today. It is not: the
/// inventory and migration plan exist first, and each entry is a plan.
pub const HYBRID_DEPLOYED: bool = false;

/// The classes of long-lived cryptographic material that need a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CryptoClass {
    LongLivedSecret,
    SigningKey,
    RecordIntegrityMechanism,
}

impl CryptoClass {
    /// Every class the inventory must cover.
    pub const ALL: [Self; 3] = [
        Self::LongLivedSecret,
        Self::SigningKey,
        Self::RecordIntegrityMechanism,
    ];

    /// Stable label for reports.
    pub const fn label(self) -> &'static str {
        match self {
            Self::LongLivedSecret => "long-lived secret",
            Self::SigningKey => "signing key",
            Self::RecordIntegrityMechanism => "record-integrity mechanism",
        }
    }
}

/// How far the hybrid migration for an entry has been planned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HybridStatus {
    /// A hybrid scheme is supported and can be adopted directly.
    HybridSupported,
    /// A migration plan is recorded; the classical scheme stays in force until
    /// the plan is tested and adopted.
    MigrationPlanned,
}

/// One long-lived cryptographic item in the inventory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CryptoInventoryEntry {
    pub id: String,
    pub class: CryptoClass,
    pub purpose: String,
    pub today: String,
    pub hybrid_scheme: String,
    pub status: HybridStatus,
    pub migration_plan: String,
    pub test_reference: String,
}

fn entry(
    id: &str,
    class: CryptoClass,
    purpose: &str,
    today: &str,
    hybrid_scheme: &str,
    status: HybridStatus,
    migration_plan: &str,
) -> CryptoInventoryEntry {
    CryptoInventoryEntry {
        id: id.to_string(),
        class,
        purpose: purpose.to_string(),
        today: today.to_string(),
        hybrid_scheme: hybrid_scheme.to_string(),
        status,
        migration_plan: migration_plan.to_string(),
        test_reference: "qip-quantum-profit/tests/post_quantum.rs::every_inventory_entry_names_a_hybrid_or_migration_plan_and_a_test and ::the_inventory_covers_every_long_lived_class".to_string(),
    }
}

/// The committed inventory of long-lived secrets, signing keys and
/// record-integrity mechanisms.
pub fn inventory() -> Vec<CryptoInventoryEntry> {
    vec![
        entry(
            "tls-session-secrets",
            CryptoClass::LongLivedSecret,
            "Mutual-TLS 1.3 sessions and pinned trust roots between cells, the centre and cloud services",
            "TLS 1.3 with X25519 key exchange and Ed25519 certificates; pinned GTS roots",
            "X25519MLKEM768 hybrid key exchange and ML-DSA-65 + Ed25519 certificates where the TLS stack supports them",
            HybridStatus::MigrationPlanned,
            "Track hybrid group and hybrid certificate support in the pinned TLS stack; adopt the hybrid group in the mutual-TLS policy after vector tests, keeping the classical group until the hybrid path passes",
        ),
        entry(
            "artefact-signing-keys",
            CryptoClass::SigningKey,
            "Release artefact, image and trust-bundle signatures that outlive a single deployment",
            "Ed25519 and cloud KMS asymmetric signing keys",
            "Dual ML-DSA-65 + Ed25519 signatures over long-lived artefacts while verifiers migrate",
            HybridStatus::MigrationPlanned,
            "Add a dual-signature verification path beside the existing verifier, verify published ML-DSA vectors, then require both signatures on releases; keep Ed25519 verification until every consumer reads both",
        ),
        entry(
            "event-log-hash-chain",
            CryptoClass::RecordIntegrityMechanism,
            "Hash-chained event log and sealed records replayed from the journal",
            "SHA-256 hash chain over canonical event records",
            "SHA-256 chain retained with periodic ML-DSA-65 + Ed25519 signed checkpoints",
            HybridStatus::MigrationPlanned,
            "Record checkpoint signing in the event-log writer and verify checkpoints in replay; the existing per-record chain stays in force because a longer hash is not the only integrity control",
        ),
        entry(
            "evidence-record-signatures",
            CryptoClass::SigningKey,
            "Detached signatures over evidence records and evidence-fabric receipts",
            "Ed25519 detached signatures",
            "Dual ML-DSA-65 + Ed25519 detached signatures",
            HybridStatus::MigrationPlanned,
            "Extend the evidence verifier to accept and require the hybrid signature pair on new records, after published-vector tests; old records verify under Ed25519 alone until re-sealed",
        ),
        entry(
            "operator-credentials-and-envelope-keys",
            CryptoClass::LongLivedSecret,
            "Operator tokens, session credentials and HMAC-signed capital envelopes",
            "256-bit random operator tokens stored as salted SHA-256 hashes; HMAC-SHA256 capital envelopes",
            "256-bit symmetric secrets retained for secrecy; HMAC envelopes migrate to hybrid ML-DSA-65 + Ed25519 signatures",
            HybridStatus::MigrationPlanned,
            "Keep 256-bit symmetric secrets (Grover-resistant at that length), and move envelope signing to the hybrid asymmetric pair beside the existing verifier in a reviewed change with vector tests",
        ),
    ]
}

/// Validate the inventory: non-empty, every entry names its purpose, its
/// current mechanism, a hybrid scheme, a migration plan and a test, and every
/// long-lived class is covered. A blank plan or missing class is refused.
pub fn validate_inventory(entries: &[CryptoInventoryEntry]) -> Result<()> {
    if entries.is_empty() {
        return Err(Error::invalid(
            "the post-quantum inventory is empty; a security programme with no entries proves nothing",
        ));
    }
    let mut covered: BTreeSet<CryptoClass> = BTreeSet::new();
    for item in entries {
        if item.id.trim().is_empty()
            || item.purpose.trim().is_empty()
            || item.today.trim().is_empty()
            || item.hybrid_scheme.trim().is_empty()
            || item.migration_plan.trim().is_empty()
            || item.test_reference.trim().is_empty()
        {
            return Err(Error::invalid(format!(
                "crypto inventory entry {:?} has no complete hybrid plan and test",
                item.id
            )));
        }
        covered.insert(item.class);
    }
    for class in CryptoClass::ALL {
        if !covered.contains(&class) {
            return Err(Error::invalid(format!(
                "crypto inventory covers no {} entry",
                class.label()
            )));
        }
    }
    Ok(())
}

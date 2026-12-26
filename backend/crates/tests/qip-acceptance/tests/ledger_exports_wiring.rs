//! R12-LEDGER-8141 (decision 33.362): signed ledger exports land in their own
//! retention-locked bucket, written only by the ledger's service account, and
//! the signing key reaches the ledger as a file fetched from its own Secret
//! Manager secret.
//!
//! The Terraform harnesses plan the module and root assertions; this suite
//! reads the committed sources for the properties a plan cannot state as
//! plainly: the bucket is not the evidence bucket or under it, the lock is the
//! evidence bucket's seven years, the grant is `objectCreator` alone, and the
//! startup script never puts the signing key in the environment file.
#![allow(clippy::unwrap_used, clippy::expect_used)] // a panic is the failure report

use qip_acceptance::read;

const EXPORTS: &str = "infrastructure/terraform/ledger_exports.tf";
const MAIN: &str = "infrastructure/terraform/main.tf";
const STARTUP: &str = "infrastructure/terraform/modules/ledgerd/startup.sh.tftpl";
const MODULE_MAIN: &str = "infrastructure/terraform/modules/ledgerd/main.tf";

fn body<'a>(text: &'a str, kind: &str, name: &str) -> &'a str {
    let head = format!("resource \"{kind}\" \"{name}\" {{");
    let start = text
        .find(&head)
        .unwrap_or_else(|| panic!("no {kind}.{name} resource"));
    let rest = &text[start..];
    let end = rest.find("\n}\n").unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn the_export_bucket_is_the_ledgers_own_locked_seven_year_bucket_encrypted_with_its_key() {
    let exports = read(EXPORTS);
    let bucket = body(&exports, "google_storage_bucket", "ledger_exports");
    assert!(
        bucket.contains("name     = \"qip-ledger-exports-${var.environment}-${var.project_id}\""),
        "the export bucket is not named qip-ledger-exports-<environment>-<project>: {bucket}"
    );
    assert!(
        !bucket.contains("qip-evidence") && !exports.contains("qip-evidence-"),
        "the export bucket is the evidence bucket or under it; decision 33.362 gives exports their own bucket"
    );
    assert!(
        bucket.contains("retention_period = 2557 * 24 * 60 * 60")
            && bucket.contains("is_locked        = true"),
        "the export bucket is not retention-locked for the evidence bucket's seven years"
    );
    assert!(
        bucket.contains("uniform_bucket_level_access = true")
            && bucket.contains("public_access_prevention    = \"enforced\"")
            && bucket.contains("versioning {\n    enabled = true\n  }")
            && bucket.contains("force_destroy               = false")
            && bucket.contains("prevent_destroy = true"),
        "the export bucket is missing uniform access, public-access prevention, versioning or destroy protection"
    );
    assert!(
        bucket.contains("default_kms_key_name = google_kms_crypto_key.ledger_exports[0].id"),
        "the export bucket is not encrypted under its own customer-managed key"
    );

    let key = body(&exports, "google_kms_crypto_key", "ledger_exports");
    assert!(
        key.contains("key_ring = module.secrets.key_ring_id")
            && key.contains("rotation_period = \"7776000s\"")
            && key.contains("protection_level = var.kms_protection_level")
            && key.contains("prevent_destroy = true"),
        "the export bucket's key is not on the platform key ring with the platform rotation, protection and destroy protection"
    );
    let agent = body(
        &exports,
        "google_kms_crypto_key_iam_member",
        "ledger_exports_storage_agent",
    );
    assert!(
        agent.contains("roles/cloudkms.cryptoKeyEncrypterDecrypter")
            && agent
                .contains("google_storage_project_service_account.ledger_exports[0].email_address"),
        "the Cloud Storage service agent is not the key's one encrypter/decrypter"
    );
    assert!(
        exports
            .matches("count = var.ledgerd == null ? 0 : 1")
            .count()
            >= 5,
        "an export resource is not gated on a declared ledger; nothing may exist until the owner deploys"
    );
}

#[test]
fn the_ledger_writes_exports_as_object_creator_and_reads_its_key_as_a_file() {
    let exports = read(EXPORTS);
    let writer = body(
        &exports,
        "google_storage_bucket_iam_member",
        "ledger_exports_writer",
    );
    assert!(
        writer.contains("role   = \"roles/storage.objectCreator\"")
            && writer.contains("bucket = google_storage_bucket.ledger_exports[0].name")
            && writer
                .contains("member = \"serviceAccount:${module.ledgerd[0].service_account_email}\""),
        "the export bucket's writer is not the ledger's own account as objectCreator on that one bucket"
    );
    assert!(
        !exports.contains("roles/storage.objectAdmin")
            && !exports.contains("roles/storage.objectUser")
            && !exports.contains("roles/storage.admin"),
        "the ledger export bucket grants a role that can read, overwrite or delete exports"
    );
    let secret_grant = body(
        &exports,
        "google_secret_manager_secret_iam_member",
        "ledger_export_key",
    );
    assert!(
        secret_grant.contains("secret_id = module.secrets.secret_ids[\"qip-ledger-export-key\"]")
            && secret_grant.contains("role      = \"roles/secretmanager.secretAccessor\"")
            && secret_grant.contains(
                "member    = \"serviceAccount:${module.ledgerd[0].service_account_email}\""
            ),
        "the export signing-key grant is not secretAccessor on the ledger's own secret for the ledger's account alone"
    );

    let main = read(MAIN);
    assert!(
        main.contains("var.ledgerd == null ? [] : [\"qip-ledger-export-key\"]"),
        "the root does not create the export signing-key secret while a ledger is declared"
    );

    let startup = read(STARTUP);
    assert!(
        startup.contains("QIP_LEDGER_EXPORT_BUCKET=${export_bucket}\n")
            && startup.contains("QIP_LEDGER_EXPORT_KEY_FILE=/etc/qip/export-key\n"),
        "the startup script does not write the export bucket and the key-file path to the binary's environment file"
    );
    assert!(
        startup.contains("/usr/local/bin/qip-fetch-secret \"${project_id}\" \"${export_key_secret_id}\" /etc/qip/export-key")
            && startup.contains("chown qip-ledger:qip-ledger /etc/qip/export-key\nchmod 0400 /etc/qip/export-key"),
        "the startup script does not fetch the export signing key to a 0400 file owned by the qip-ledger user"
    );
    assert!(
        !startup
            .lines()
            .any(|line| line.starts_with("QIP_LEDGER_EXPORT_KEY=")),
        "the export signing key is written as an environment value"
    );
}

#[test]
fn the_module_and_the_root_name_the_same_export_bucket_and_secret() {
    let module = read(MODULE_MAIN);
    assert!(
        module.contains(
            "export_bucket_name   = \"qip-ledger-exports-${var.environment}-${var.project_id}\""
        ) && module.contains("export_key_secret_id = \"qip-ledger-export-key-${var.environment}\""),
        "the ledger module does not derive the export bucket and secret names from the environment and project"
    );
    assert!(
        module.contains("export_bucket            = local.export_bucket_name")
            && module.contains("export_key_secret_id     = local.export_key_secret_id"),
        "the module does not hand the derived export names to the startup template"
    );
    let exports = read(EXPORTS);
    assert!(
        exports.contains("name     = \"qip-ledger-exports-${var.environment}-${var.project_id}\""),
        "the root's export bucket name differs from the module's derived name"
    );
}

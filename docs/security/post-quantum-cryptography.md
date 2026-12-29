# Post-quantum cryptography inventory and plan

Requirement: R13-SEC-11030 (v13.0 §36.6). Date: 2026-12-23.

This page is the cryptographic inventory, hybrid migration plan and test map
for long-lived secrets, signing keys and record-integrity mechanisms. It is a
security programme and does not depend on any quantum compute job.

**Honest status.** No hybrid post-quantum scheme is deployed today. The code
constant `HYBRID_DEPLOYED` in `qip-quantum-profit/src/pqc.rs` is `false`, every
inventory entry in the code is a plan, and the existing classical mechanisms
stay in force until a migration is tested and adopted in a reviewed change.
Nothing on this page claims that a hybrid scheme is running.

## Inventory

The machine-readable inventory lives in
`backend/crates/services/qip-quantum-profit/src/pqc.rs` (`pqc::inventory`).

| Id | Class | What it protects today | Today | Hybrid target | Status |
|---|---|---|---|---|---|
| `tls-session-secrets` | long-lived secret | Mutual-TLS 1.3 sessions and pinned trust roots between cells, the centre and cloud services | TLS 1.3 with X25519 key exchange and Ed25519 certificates; pinned GTS roots | X25519MLKEM768 hybrid key exchange and ML-DSA-65 + Ed25519 certificates where the TLS stack supports them | migration planned |
| `artefact-signing-keys` | signing key | Release artefact, image and trust-bundle signatures that outlive one deployment | Ed25519 and cloud KMS asymmetric signing keys | Dual ML-DSA-65 + Ed25519 signatures over long-lived artefacts while verifiers migrate | migration planned |
| `event-log-hash-chain` | record-integrity mechanism | Hash-chained event log and sealed records replayed from the journal | SHA-256 hash chain over canonical event records | SHA-256 chain retained with periodic ML-DSA-65 + Ed25519 signed checkpoints | migration planned |
| `evidence-record-signatures` | signing key | Detached signatures over evidence records and evidence-fabric receipts | Ed25519 detached signatures | Dual ML-DSA-65 + Ed25519 detached signatures | migration planned |
| `operator-credentials-and-envelope-keys` | long-lived secret | Operator tokens, session credentials and HMAC-signed capital envelopes | 256-bit random operator tokens stored as salted SHA-256 hashes; HMAC-SHA256 capital envelopes | 256-bit symmetric secrets retained for secrecy; HMAC envelopes migrate to hybrid ML-DSA-65 + Ed25519 signatures | migration planned |

All three classes — long-lived secret, signing key and record-integrity
mechanism — are covered. The validator refuses an empty inventory, any entry
with a blank purpose, current mechanism, hybrid scheme, migration plan or test
reference, and any missing class.

## Migration plan

1. **Keep the inventory current.** A new long-lived key, secret or
   record-integrity mechanism is added to `pqc::inventory` in the same change
   that introduces it, with its hybrid target and migration step.
2. **Prefer hybrid schemes where supported.** For long-lived artefacts, the
   target is a hybrid pair of a classical scheme and a post-quantum scheme
   (for example X25519MLKEM768 for key exchange, ML-DSA-65 + Ed25519 for
   signatures). Symmetric 256-bit secrets are kept at that length because
   Grover's search remains infeasible there.
3. **Migrate behind a dual verifier.** Each migration adds hybrid signing or
   verification beside the existing path, proves it against published vectors,
   and only then requires the hybrid form for new records or releases. Old
   records keep verifying under the classical scheme until re-sealed.
4. **No silent swap.** A migration is a reviewed change with its tests; it
   never removes the classical verifier before every consumer reads the hybrid
   form.
5. **Record-keeping stays intact.** The SHA-256 event-log chain is not removed
   in favour of a longer hash or a signature; signed checkpoints sit beside it.

## Tests

Run the test suite for the crate:

```sh
cd backend && cargo test -p qip-quantum-profit --test post_quantum
```

The suite holds:

- `every_inventory_entry_names_a_hybrid_or_migration_plan_and_a_test` — builds
  the inventory, asserts it is non-empty, validates it, then blanks an entry's
  migration plan and confirms validation refuses it.
- `the_inventory_covers_long_lived_secrets_signing_keys_and_record_integrity_mechanisms`
  — asserts all three classes are present and removes one class to confirm the
  validator refuses it.
- `the_hybrid_programme_is_planned_not_claimed_deployed` — asserts that no
  hybrid scheme is claimed deployed, and that this page lists every inventory
  id so the document and the code cannot drift apart.

The `test_reference` on every inventory entry names the test that holds it
present.

## What this page does not claim

- That any inventory item is already protected by a hybrid post-quantum
  scheme. None is.
- That the migration is complete, or that a supplier's post-quantum support
  has been verified here.
- That a classical scheme is broken today. The programme is readiness and
  planning; no urgent replacement is claimed.

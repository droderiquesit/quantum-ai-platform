# Research: Authority and Halt

Sources: blueprint §3.10, 7.3, chapters 35 and 36, §45.6, 45.7, 45.9; the component audit in `docs/product/AUDIT.md`; the code named below.

### R1. Extend or replace the existing controls

- **Decision**: build one new authority service beside the existing controls and move callers to it one at a time.
- **Rationale**: the kill switch, incident log, approval chain and capital gates are tested, and each covers one trading path. None has proposals, single-use permission, ordered halt states or a console.
- **Alternatives**: widen `qip-compliance` (mixes trading approvals with enterprise authority); replace all at once (removes working protection before its successor is proven).

### R2. Canonical form of a proposal

- **Decision**: JSON with sorted keys, amounts and large integers as strings, no floating point. SHA-256. Checked against the published vectors of the JSON Canonicalization Scheme for the subset used.
- **Rationale**: the blueprint names that scheme (`REF-141`); refusing floats avoids its number rules entirely.
- **Alternatives**: hash the serializer's output (key order is not guaranteed); a binary format (a person cannot read what they sign).

### R3. One winner under concurrency

- **Decision**: a check and its reservation are one conditional write in the store; the table or key constraint is a backstop.
- **Rationale**: the blueprint ran this on PostgreSQL 16 with concurrent sessions (§45.9). The local store serializes writers.
- **Alternatives**: check then write (two callers pass); a lock service (one more thing that can fail open).

### R4. Halting without the message channel

- **Decision**: the effect side reads the halt record directly before each effect and again inside the transaction that consumes a warrant. Others may cache it for at most 30 seconds, so a halt is confirmed everywhere within 60. A sequence number exposes a missed update. Unreadable means `H2`.
- **Rationale**: §45.9 and `INV-08`. It makes the guarantee exact: a committed halt stops every warrant not yet consumed.
- **Alternatives**: broadcast only (a partition hides the halt).

### R5. Signing

- **Decision**: reuse the per-class signing keys with expiry and revocation, adding a warrant class. Workstations use a throwaway key that a deployed program refuses.
- **Rationale**: exists and is tested.
- **Alternatives**: a shared secret (whoever verifies could also issue).

### R6. Rules as data

- **Decision**: a versioned, signed rule file with a closed set of conditions. Every rule carries an allow, a deny and a missing-data example, and loading fails if one is absent.
- **Rationale**: the blueprint requires rules as data with three cases each. A closed set keeps it checkable.
- **Alternatives**: a general policy language (a new dependency and more power than needed); rules in code (not reviewable by the owner).

### R7. Proving a person

- **Decision**: an approval or release can be built only from a verified passkey assertion bound to that purpose and content. There is no constructor that takes just a name.
- **Rationale**: constitution VI prefers a guarantee the types hold.
- **Alternatives**: trusting an authenticated session (a stolen session could approve).

### R8. Which store when deployed

- **Decision**: **not made**. `OD-STORE` in `docs/product/SHARED-DESIGN.md`. Work up to the deployment task does not depend on it.

### R9. What was not checked

Response times and the real cost of the store are unmeasured. The seventeen protected activities of §36.4 and the legal meaning of an approval need the owner's advisers.

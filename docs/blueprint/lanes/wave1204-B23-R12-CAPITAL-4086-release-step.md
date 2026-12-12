# R12-CAPITAL-4086 release step: qip-api reads qip-ledgerd (decision 33.342)

Folded into `wave1210-release-step.md` on 2026-12-12; that section is
authoritative and carries the corrections the formal readers asked for.
This file is the lane's original text. Rows:
R12-CAPITAL-4086 and R12-CAPITAL-4087 (decision 33.35, reshaped by 33.342).

## Preconditions

All three must already be true. Each is its own release act.

- **The CA Service pool is applied (SEC-10054).** Its certificates are the
  bytes this step hashes and seeds. Without them, the roots directory has
  nothing to be named by.
- **qip-ledgerd is deployed (33.17).** Apply
  `wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch` and deploy the
  ledger, with qip-api's name in `QIP_LEDGER_ADMITTED_PEERS` (`fabric.tf`
  `ledger_admitted_peers`, which already names it). R12-LEDGER-10041,
  R12-ARCH-7135 and R12-FABRIC-9182 are the rows that make that possible.
- **The ledger half of R12-LEDGER-10185 is in B28's tree**
  (`wave1204-B23-R12-LEDGER-10185-ledgerd-custody-halt-outbox.patch`).
  qip-api pulls the custody-halt outbox over this same link before every
  cycle. Against a ledger without that route, every cycle records an
  outbox read failure as a problem.

## A workflow change this lane does not make

`.github/workflows/infra.yml`'s seed step keeps three lists: `generated`,
`owner_supplied` and `committed`. `qip-acceptance`'s gitops suite refuses a
RunService that references a slot on none of them. With the flip applied,
dev's `api.yaml` references `qip-ledger-trust-roots-dev`, so the suite would
fail. This lane proved it, running the suite on a scratch tree with the
patches applied. The slot belongs on `owner_supplied`, the list the seed
step reports and never writes: a person writes it in step 4, from the
applied pool. It is not `generated` (its value is not random) and not
`committed` (no file in the repository holds it). That one-word workflow
edit is a protected change for the lane that owns the workflow sequence,
and it must land with the flip.

## Steps

Run these by a person, in this order.

1. **Take the pool's certificates from the applied state, never from a
   typed value.**

   ```
   terraform -chdir=infrastructure/terraform output -raw ledger_trust_roots_pem \
     > /tmp/ledger-trust-roots.pem
   ```

   The output is null until `api_reads_ledger` is true. Take it after
   step 3's plan has been applied once, or from the same expression with
   the switch on.

2. **Fill the flip patch's one open field.** This is the roots directory,
   at its two places: the env value and the mount path.

   ```
   scripts/ledger-trust-roots-dir.sh /tmp/ledger-trust-roots.pem \
     docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-ledger-reads-protected.patch \
     > /tmp/ledger-reads.patch
   ```

   The script names the directory as `modules/cloudrun` does: the first
   sixteen hex characters of the SHA-256 of the file's hex SHA-256. It
   refuses an empty or non-PEM file, and a patch already filled.
   `qip-acceptance`'s `ledger_reads_flip` proves the derivation and that
   the filled patch applies.

3. **Apply the filled patch.** `git apply /tmp/ledger-reads.patch`. It sets
   three things:
   - dev's `api_reads_ledger = true`;
   - dev's `permitted_paths` `application-identity -> ledger` (`read`, port
     8090);
   - `infrastructure/gitops/envs/dev/api.yaml`: `QIP_LEDGERD_URL`,
     `QIP_TLS_MODE=cas`, the three `QIP_CAS_*` settings,
     `QIP_TLS_TRUST_ROOTS_PATH` and its volume.

   No acceptance file changes with it. The catalogue sets the six variables
   under the switch, so manifest_wiring needs no exception for them in any
   environment, before or after the flip.

   Show the plan, then a person applies it. The plan creates:
   - the private zone for the ledger's certificate name, and its A record;
   - the `qip-ledger-trust-roots` slot, and qip-api's read on it;
   - the roots file's configuration object;
   - the path's two firewall rules.

4. **Seed the roots slot from the same bytes.**

   ```
   gcloud secrets versions add qip-ledger-trust-roots-dev \
     --project <dev project> --data-file=/tmp/ledger-trust-roots.pem
   ```

   These are public certificates, not a credential. The slot exists so the
   manifest can mount them as a file.

5. **Ship the manifest with a new revision.** The manifest change is a
   template change. Cloud Run refuses a changed template under a revision
   name that already exists, and `api.yaml` names its revision by the
   image digest. So the manifest change rides the next Kargo promotion of
   qip-api, which writes a new revision name, rather than a sync on its
   own. A manifest on main is a deployment once Argo CD syncs it. That is
   why this step is a release act and not a merge.

6. **Check.** qip-api's start-up banner says
   `ledger obligations: read from https://qip-dev-ledgerd.algorik-qip-dev.iam.gserviceaccount.com:8090 …`,
   and not `NOT READ`. The first cycle after it records no
   `ledger obligations` problem. The ledger's
   `qip_ledger_custody_halt_oldest_unacknowledged_seconds` gauge reads
   zero, or falls to zero within a cycle of a halt being raised.

## Cost

Within the ledgerd line of 33.17/33.35: one private DNS zone, one secret,
and one small configuration object. No new machine.

## Paper boundary

Unchanged. The link reads balances and the custody-halt outbox, and writes
one acknowledgement. A custody halt can only stop a cell. The Terraform
live-value refusal, `AutonomyLevel::deployable` in the three roots, and the
Cell and `Determinism::Required` types are untouched.

# Dev deploy readiness, 2026-11-29 — what was found and what the owner applies

Build session for `docs/blueprint/deploy-brief-2026-11-29.md`'s "Not ready
yet" list (items 2–5) and its owner step 10. Nothing here was dispatched,
applied, planned against a cloud or billed. Decision 39 stands. Prod is not
touched. Every protected change is a patch file in this directory, checked
with `git apply --check` against `main`. Each was checked alone and in every
order with the others at `f978334`, and all four together again at `67185c3`.

| Patch | Protected paths | Task |
|---|---|---|
| `sast-unsafe-deserialization-barriers-protected.patch` | `.github/codeql/qip-models/` | 4: CI green on push |
| `l6-sec-7014-bundle-date-protected.patch` | `environments/dev/terraform.tfvars` | 3: signing horizon |
| `l6-sec-10053-kms-split-protected.patch` | `variables.tf`, `build-pool.tf`, dev and test tfvars, `deploy.yml`, `vendor.yml` (plus unprotected `main.tf`, modules, outputs, tftest, one acceptance test) | 3: HSM split |
| `node-enable-newyork-1-protected.patch` | `environments/dev/terraform.tfvars` | 5: node enable, brief step 10 |

Apply the first three at brief step 4. Apply the fourth only at step 10, after
its two placeholders are filled.

## 1. The `deploy.yml` registry 403: billing, not IAM

**Finding.** Runs 287 (`40099736039`) and 288 (`40120711664`) authenticated
as `qip-ci-dev@algorik-qip-dev.iam.gserviceaccount.com` through
`projects/101249892564/locations/global/workloadIdentityPools/qip-github-dev/providers/github`,
built and scanned every image, and then every `docker push` died at the
registry's token endpoint:

```
failed to authorize: failed to fetch oauth token: unexpected status from GET request to
https://us-east4-docker.pkg.dev/v2/token?scope=repository%3Aalgorik-qip-dev%2Fqip-dev%2Fqip-api%3Apull&scope=repository%3Aalgorik-qip-dev%2Fqip-dev%2Fqip-api%3Apull%2Cpush&service=us-east4-docker.pkg.dev: 403 Forbidden
```

Docker discards the response body, so these two runs cannot say why. Two
later runs against the same project say it, from two other clients:

- `vendor.yml` run 33 (`41147706493`, 2026-10-31), the same token endpoint,
  a client that prints the body:
  `DENIED: This API method requires billing to be enabled. Please enable billing on project #101249892564 …`
- every `drift.yml` run from run 1 (`41206981727`, 2026-10-31) to run 30
  (`46283865810`, 2026-11-29), as `qip-infra-dev`, reading the state bucket:
  `UserProjectAccountProblem … The project to be billed is associated with an absent billing account.`

The IAM grant is in the tree and unchanged: `modules/registry/main.tf`
`google_artifact_registry_repository_iam_member.ci_push` gives
`roles/artifactregistry.writer` to `var.ci_service_account`, and no commit
between the last good push (deploy run 284, 2026-10-19) and run 287 touched
`modules/registry` or `modules/cicd` (`git log --since=2026-10-18
--until=2026-10-25 -- infrastructure/terraform/modules/registry
infrastructure/terraform/modules/cicd` prints nothing).

**Root cause.** The identity is `qip-ci-dev`, the registry is
`us-east4-docker.pkg.dev/algorik-qip-dev/qip-dev`, and the missing thing is
not a permission. The project's billing account is absent, and Artifact
Registry refuses every authenticated method on a project without billing.
**No IAM change is written, because none is needed**: a grant written to make
this error go away would widen access and fix nothing.

**One caveat, stated rather than smoothed over.** The direct evidence of
"billing absent" starts on 2026-10-31. Runs 287 and 288 are a week earlier
(2026-10-24), and their own logs cannot distinguish billing from anything
else that yields a bare 403 at that endpoint. Nothing in the tree changed in
between, and decision 39 (2026-11-15) records billing as paused, so billing
is the cause the evidence supports. It is not proven for 2026-10-24
specifically.

**Owner step.** Re-enable billing on `algorik-qip-dev` (brief step 1). Then
re-dispatch `deploy.yml`; the push needs nothing from this lane.

## 2. The Argo CD image: base bumped to v3.5.4 (committed, not protected)

`vendor.yml` run 32 (`39087301496`) refused `vendor/argocd-patched`
`d0c25213…` on CVE-2026-77459, a CRITICAL in Argo CD's own binary, fixed in
3.5.4. Committed in `0df4ef1`:

| File | Change |
|---|---|
| `infrastructure/egress/vendored-images.txt` | base line: `quay.io/argoproj/argocd@sha256:49dff79439bb38b1b942b19a113fe1fec7e6b6c671ddf9fe6a4a7c46bde0b77b vendor/argocd v3.5.4` |
| `infrastructure/egress/derived-images.txt` | tag `v3.5.4-patched` (the tag is for humans; the overlay names the digest) |
| `infrastructure/gitops/bootstrap/argocd/upstream/install.yaml` | v3.5.4's file byte for byte, sha256 `1feb02cc…e5e010`; differs from v3.5.2's in exactly eight lines, each an image tag |
| `infrastructure/gitops/bootstrap/argocd/SOURCE.md` | the new sha and digest, and why 3.5.4 rather than `stable` (3.6.3) |
| `infrastructure/gitops/bootstrap/argocd/overlays/dev/kustomization.yaml` | a comment: the pinned `d0c25213…` is the refused 3.5.2 build, to be replaced |

The digest is the `docker-content-digest` of quay's v3.5.4 manifest list,
read 2026-11-29. The same request for v3.5.2 returned `e2aadfae…`, the value
the line held. The Dockerfile is unchanged and still rebuilds kustomize and
deletes git-lfs, because CVE-2025-68121 is not fixed upstream.

**Not done, and why.** The dev overlay still pins `d0c25213…`. Only a
`vendor.yml` run can produce a v3.5.4 derived digest, and agents may not
dispatch it. No scanner ran in this session, so whether v3.5.4 carries any
other CRITICAL is unknown until that run.

**Owner step.** Dispatch `vendor.yml` for dev. Take the digest from
`::notice title=derived image ready::vendor/argocd-patched = sha256:…` and
replace `d0c25213…` in `overlays/dev/kustomization.yaml` in its own commit.

## 3. The signing-key horizon and R12-SEC-10053 (two protected patches)

### `l6-sec-7014-bundle-date-protected.patch`

One line in `infrastructure/environments/dev/terraform.tfvars:301`:
`bundle_not_after` goes from `2027-10-31T00:00:00Z` to
`2027-04-30T00:00:00Z`, the date the owner ruled (R12-SEC-9137, restated under
R12-SEC-7014, 2026-10-31). The earlier date is the restrictive direction. No
test or code pins either date.

### `l6-sec-10053-kms-split-protected.patch`

Implements the 2026-10-31 WRITE_PATCH ruling, revised by the 2026-11-29 decision
record. Fifteen files:

- **`variables.tf`**: `kms_protection_level` (SOFTWARE by default, one value
  for every key) is replaced by `signing_key_protection_level` (default and
  only value `HSM`) and `cmek_protection_level` (default `HSM`; `SOFTWARE`
  only when `environment` is dev or test; EXTERNAL and EXTERNAL_VPC refused as
  before).
- **The seven sites.** `main.tf`'s secrets, registry, evidence and backup take
  the CMEK level, and so do `build-pool.tf:52` and `audit-logs.tf:72`.
  `module.binary_authorization` takes the signing level and
  `retain_software_attestor = var.environment == "dev"`.
- **`modules/binaryauthorization`**: a new key, `qip-<env>-attestor-hsm`, at
  the signing level and with `prevent_destroy`, beside the old one. The old
  key keeps its level as a literal `"SOFTWARE"`, takes
  `count = var.retain_software_attestor ? 1 : 0`, and is moved to
  `attestor[0]` with a `moved` block, so dev's apply plans no destroy and
  `prevent_destroy` is never asked. A module validation refuses
  `retain_software_attestor` outside dev. The attestor lists both public keys
  in dev and only the HSM key elsewhere. CI gets `signerVerifier` on the HSM
  key. Its grant on the old key is kept, not widened, so a signer revert needs
  no apply. `attestor_key_version` and `signing_key_id` now name the HSM key.
  New outputs: `software_attestor_key_version` and
  `planned_signing_key_levels`.
- **Same algorithm as before** (`RSA_SIGN_PKCS1_4096_SHA512`). The ruling's
  closure mentions an EC key. That would be a second change to review, and no
  ruling requires it, so it is not made.
- **`outputs.tf`**: `kms_protection_level` becomes `cmek_protection_level`,
  plus `signing_key_protection_level`.
- **dev and test tfvars**: `cmek_protection_level = "SOFTWARE"`. Without
  this, dev's applied CMEK keys would plan replacements that `prevent_destroy`
  refuses.
- **`.github/workflows/deploy.yml` and `vendor.yml`**: the derived
  `key_version` names `${ring}-attestor-hsm`. `scripts/deploy-frontends.sh`
  reads the Terraform output and follows it unchanged.
- **`tests/kms-protection.tftest.hcl`**: twelve runs. Dev plans
  `["HSM", "SOFTWARE"]` signing keys and SOFTWARE CMEK. Stage plans `["HSM"]`
  and HSM CMEK by default. Test admits SOFTWARE CMEK. The plan refuses
  SOFTWARE CMEK in stage and in prod, and refuses a SOFTWARE or lower-case
  signing level in dev and in prod. The four older CMEK refusals are kept.
  Each assertion reads the planned key, not the variable.
- **`qip-acceptance/tests/infrastructure.rs`**: the key-class check also
  classes `attestor[0]` and `attestor_hsm` as deployment-signing, with the
  same CI-only assertion.

Evidence, on `main` with the patch applied, Terraform 1.9.8, mocked providers:

```
terraform validate                          Success! The configuration is valid.
terraform test (root, all 16 files)         Success! 139 passed, 0 failed.
terraform test kms-protection.tftest.hcl    Success! 12 passed, 0 failed.
```

Mutations, each restored byte for byte (sha256 compared) and the suite green again:

| Mutation | Result |
|---|---|
| CMEK environment check admits `stage` | `software_cmek_in_stage_stops_the_plan... fail` / `Missing expected failure` |
| old SOFTWARE key `count = 1` everywhere | `stage_plans_hsm_cmek_by_default_and_no_software_signing_key... fail`, `test_admits_software_cmek... fail` |
| signing level admits SOFTWARE | `a_software_signing_key_in_dev_stops_the_plan... fail` / `Missing expected failure` |
| `infrastructure.rs` key-class edit reverted | `no_principal_holds_a_grant_on_keys_of_two_classes` panicked: `ci_signs: a CMEK key grants "roles/cloudkms.signerVerifier"` |

`qip-acceptance` on the patched tree, built into its own target directory so
that it read that tree: gitops 53, identity_separation 5, infrastructure 170,
paper_boundary 5, pipeline_waivers 8, terraform_contract 12, all passed.

**What the patch does not prove.** Nothing in it has spoken to Cloud KMS.
Whether Google accepts the `moved` address change for a `prevent_destroy` key
without a replacement is what dev's plan will show. That plan must read
`0 to destroy`. If it plans any destroy, stop.

**Owner order.** Apply both patches (brief step 4). Run `infra.yml up` for dev
and read the plan: four artefact keys, one new attestor-hsm key, no destroy.
Then deploy. After every running image is re-attested with the HSM key,
disable the old key's version by hand. Never destroy it. Expect one more HSM
key version on the bill. The billed plan's §3 gives about $2.50 a month per
version; that price is not re-checked here.

## 4. CI on push to main: red on SAST, from a scanner upgrade

**Finding.** No push-started `ci` run on main has been green since run 1428
(`a7871b29`, 2026-11-16). The latest, run 1477 on `67185c37`, failed one job:
`sast / Analyze (rust)`. Run 1475 on `f9783340` failed the same job, with:

```
BLOCKING: rust/unsafe-deserialization at backend/crates/libs/qip-storage/src/redis.rs:1055, security-severity 9.8 >= 7
BLOCKING: rust/unsafe-deserialization at backend/crates/libs/qip-transport/src/mesh.rs:1047, security-severity 9.8 >= 7
BLOCKING: rust/unsafe-deserialization at backend/crates/libs/qip-transport/src/mesh.rs:1241, security-severity 9.8 >= 7
static analysis refused: 3 finding(s) at or above 7 (high), 0 problem(s).
```

Every push-started run from 1435 through 1477 failed `sast / Analyze (rust)`.
Run 1457 failed a test job too, and runs 1430 and 1432 failed only test jobs.
The cause is the scanner, not the code. Run 1428 used `CodeQL CLI version
2.27.4` and passed. Run 1435 used `codeql-bundle-v2.27.5`, and its Rust query
pack adds `rust/unsafe-deserialization`. The three flagged lines did not change
in between. Each is `serde_json::from_slice` on bytes read from a socket. Each
read is bounded and refused at the length header: `ClientLimits::max_body` in
`qip_transport::http::read_response`, and the Redis `Budget` in
`qip_storage::redis::read_reply`.

**Not done, and why.** Raising `scripts/sast-baseline.json` or the 7.0
threshold would weaken the gate, so neither is changed. Renaming or reshaping
the code to dodge the analyser is refused by the model pack's own README. No
code change makes CodeQL see a size bound.

**Fix, as a protected patch:**
`sast-unsafe-deserialization-barriers-protected.patch`. It follows the
repository's existing precedent (ADR 0117 Amendment 3): two `barrierModel` rows
of kind `unsafe-deserialization`, one on each bounded reader. Each row's
evidence, and the conditions that would make it false, go in
`.github/codeql/qip-models/README.md`. Both files are under `.github/**`, so the
patch needs a person's approving review.

Evidence on `f978334`, from CodeQL 2.27.5 run locally. The database was built
with `--build-mode=none` and `paths-ignore: vendor/templates`, as in CI. The
analysis used the `security-and-quality` suite with the repository's model
pack, and its output went through `node scripts/sast-gate.mjs --policy
scripts/sast-policy.json`:

| Tree | Results | Gate |
|---|---|---|
| main as committed | 96 | `static analysis refused: 3 finding(s) at or above 7 (high)` (the same three as CI) |
| with the patch | 93 | `static analysis: no finding at or above security-severity 7 (high) in 1 SARIF file(s); 47 below the bar.` |
| without the `read_response` row | — | `mesh.rs:1047` and `mesh.rs:1241` come back |
| without the `read_reply` row | — | `redis.rs:1055` comes back |

The only results the patch removes are those three. No other result moved.

**What this does not prove.** The local database is not CI's database.
Whether CI's `sast` job goes green is known only from the first push after the
owner applies the patch. CI has other jobs, and no other job was red on run
1477. Main's CI cannot be green until the patch lands, so brief step 6 depends
on it.

## 5. `node-enable-newyork-1-protected.patch`

Brief step 10, in dev tfvars only:

- `execution_nodes_enabled = true`.
- `boot_image = "OWNER-FILLS-projects/algorik-qip-dev/global/images/qip-execution-node-c4-highcpu-8-<commit12>-r<run>"`.
- `region_allocation = "OWNER-FILLS-a-positive-decimal"`.

Each placeholder carries an `OWNER FILLS` comment. **No `shadow_mode` line**:
`main.tf` passes `shadow_mode = true` as a literal.

Both placeholders fail closed. With the patch applied, a mocked plan with
`-var-file=../environments/dev/terraform.tfvars` stops on the root's
validation: `An execution node's boot_image must be an image
.github/workflows/image.yml …`. The allocation check in
`execution-nodes-enabled.tf` matches `^[0-9]+(\.[0-9]+)?$`, and
`terraform console` returns `false` for the placeholder.

The owner replaces both values: the `self_link` from `image.yml`'s dev run,
and an allocation the owner chooses after reading ADR 0045. Apply the patch
only after the trust bundle is committed (brief step 8): `execution-nodes-enabled.tf`
also refuses a node without it.

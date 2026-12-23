# Full blueprint review, 2026-12-23

Every row in the register was read: 1,584 rows in all, 1,518 from v12.0 and GCP
v3.0 (`R12-*`) and 66 from v13.0 (`R13-*`). The assessment JSON files under
`docs/blueprint/assessment/` are the status authority. The rules of owner
decision 29 (`docs/blueprint/owner-decisions-2026-11-30.md`) define
`DEPLOY-READY`.

## Answer

No. Not every row is ready to deploy.

| Status | R12 | R13 | Total |
|---|---:|---:|---:|
| COMPLETE | 606 | 63 | 669 |
| DEPLOY-READY | 74 | 0 | 74 |
| PARTIAL | 749 | 0 | 749 |
| MISSING | 57 | 0 | 57 |
| BLOCKED | 31 | 3 | 34 |
| NEEDS-VALIDATION | 1 | 0 | 1 |
| **Total** | **1,518** | **66** | **1,584** |

- **669 rows are COMPLETE**: production code and proving tests are in the tree.
- **74 rows are DEPLOY-READY**: built and tested, and waiting only on the
  deployment. Owner decision 39 keeps the deployment paused, and owner decision
  33 keeps that choice with the owner. These 74 are the rows that are ready to
  deploy when the owner dispatches the deployment step.
- **743 of 1,584 rows are built** (669 COMPLETE plus 74 DEPLOY-READY). The other
  841 rows are not ready to deploy.

The 841 open rows in detail:

| Class | Rows | What the row waits on |
|---|---:|---|
| BUILD | 587 | Code or tests in this repository. The work is known and needs no owner decision. |
| EXTERNAL | 95 | An outside party: a vendor, a licence record, a credential, a dataset or a person. |
| NOT-CLOSABLE | 156 | A standing ruling or ADR refuses the row as written. |
| R13 BLOCKED | 3 | Live capital or external action, refused by the paper-trading boundary. |

The 587 BUILD rows are 553 PARTIAL, 33 MISSING and 1 NEEDS-VALIDATION
(`R12-REFLEX-1196`). The 3 R13 BLOCKED rows are `R13-GOV-11008`,
`R13-COMMERCE-11009` and `R13-EXEC-11010`. The 31 R12 BLOCKED rows stand on
accepted ADRs (live capital, external action, Kubernetes workloads and similar).
The class figures start from `docs/blueprint/lanes/wave1130-classification.json`
and are adjusted for the thirteen rows moved by this review. One BUILD row,
`R12-GCP-9120`, also needs a numbered owner decision for its `fleet.yml`
exemption; the other rows need no owner answer, and decision 33 answered the
questions on 2026-12-10.

## Rows closed or advanced in this review

Two independent readers checked each proposed change, one for the callers lens
and one for the tests lens. Both upheld every status below. Each new test was
mutation-verified: a deliberate break failed it for the right reason, and the
restored file passed.

| Row | Before | After | Change |
|---|---|---|---|
| R12-TICK-1125 | PARTIAL | COMPLETE | `ReplayExecution` stamps a resting limit's expiry at arrival plus TTL; `engine_digest` covers every span start and end in nanoseconds and the expiry; pinned digests updated. |
| R12-CICD-10045 | PARTIAL | DEPLOY-READY | The string-aware font-import scan, `mts` and `cts` extensions and corpus cases are in the tree; the round-199 build items were already present and were mutation-checked. |
| R12-GCP-9086 | PARTIAL | DEPLOY-READY | The drift workflow scanner joins backslash continuations, allow-lists `terraform init` and `plan`, refuses a subcommand-less `terraform` token and refuses cloud CLI write lines; fixture tests added. |
| R12-CICD-7119 | PARTIAL | DEPLOY-READY | The deploy provenance test's stub `gh` runs the workflow's own `--jq` filter with real `jq` over fixture JSON and adds empty-run, look-alike job and failed-gate cases. |
| R12-RES-9176 | PARTIAL | DEPLOY-READY | The manifest scan refuses inline and flow-style kustomization `resources`, reads every metadata `annotations` block and fails closed on nested blocks; the YAML escape and re-stated digest checks hold. |
| R12-LEDGER-5018 | PARTIAL | DEPLOY-READY | The node-to-ledger `ledger_read_egress` firewall and its Terraform test are in `modules/execution-node`; the 15-patch ledger chain test applies each patch in order; the receipt test passes. The held postings-route patch is part of the release step. |
| R12-LEDGER-5006 | PARTIAL | DEPLOY-READY | The ledgerd module renders `QIP_LEDGER_SETTLEMENT_CYCLE_VENUES` with a committed venue default and its Terraform test; a committed-config ledger returns a desk purchase as a pending payable. |
| R12-DATA-9185 | PARTIAL | DEPLOY-READY | The Spanner scaling Terraform test now has failing runs for a floor (1500) and a ceiling (2500) that are not whole nodes; deleting either `% 1000` clause fails the named run. Spanner stays off until the owner deployment. |
| R12-OBS-9146 | PARTIAL | DEPLOY-READY | `fabric-quorum.sh` reports zero committed acks as UNMEASURED and exits 0 unless `REQUIRE_ACKS=1` (decision 33.467); the broker bake installs the attested Envoy, its manifest list matches the pinned workflow and provisioning installs each payload in order. |
| R12-OBS-10057 | PARTIAL | DEPLOY-READY | All twelve alert policies stay count-gated on `workload_metrics_exist`; a new manifest test pins every gated policy series to a declared registry name and each central pushed series to the read-back list or the not-read-back list with its reason; the gate-flip patch turns dev on only and applies after the export chain. |
| R12-RES-7113 | PARTIAL | DEPLOY-READY | New decision-loop tests hold the held-control queue at or below `MAX_INBOUND_CAPACITY` on every frozen turn, apply the latest sequence after spool recovery, and count the held policy in `qip_edge_event_fabric_control_refused_total{reason="fabric_exhausted"}`. |
| R12-LEDGER-5014 | PARTIAL | DEPLOY-READY | The `ledger_read_egress` firewall and the 15-patch chain test were already in the tree; a new acceptance test runs the lineage-check spec (27 tests) and proves three adjacent mutations fail it. The operator CLI and ledger exports are held release patches. |
| R12-SEC-9128 | PARTIAL | DEPLOY-READY | Both round-53 items were already in the tree: the release step connects to `10.67.16.10:9200`, the broker template and `qip-fabricd` bind the Reflex listener, and the release-step test refuses the Fabric address. The assessment gap was stale. |

Five rows stay PARTIAL with their reader build items closed:

- **R12-RISK-4112 and R12-RISK-4114**: the price-input scan now uses a read-only
  `BTreeMap` allow-list, flags `&mut` borrows, destructuring and indexed
  assignment, counts path-qualified and bare function references, and has
  planted feed tests. The grant half still cannot run in a shipped binary:
  `Principal::presence` always returns `Unattested` and the API grant route
  refuses before `issue_capital`. That waits on the per-person credential under
  ADR 0065, ADR 0076 and ADR 0121, which is not in the deploy brief or a
  protected patch.
- **R12-MESH-5052 and R12-MESH-5065**: verified that no code item remains; the
  served peer-mesh JSON keys match `scripts/post-deploy/peer-mesh.sh` and the
  key test passes. The rows stay PARTIAL because no market source seeds the
  simulated venue on the committed configuration, then on release acts and
  `clock_bound_ms`.
- **R12-GCP-9120**: the drift scanner now strips YAML `run:` and `if:` prefixes
  and pins `fleet.yml` as a named exemption with its dev-only, own-root,
  saved-plan and confirm fences. The row stays PARTIAL: the exemption needs the
  owner's numbered decision in `owner-decisions-2026-12-10.md`, the protected
  destroy-window patch (33.161) is not applied, and deployment evidence remains.

One row moved back to BUILD work:

- **R12-CICD-10088**: the container analysis schema checker and its tests pass
  and the re-cut release patch is byte-identical at `0b76ac19e` and the current
  head (`sha256 e41d474f...`). It stays PARTIAL until `release-patch-order.txt`
  and the whole-release chain test from lane B130 exist and apply the patch.

## Register repairs

- Every requirement id has exactly one assessment row: 1,584 requirement ids and
  1,584 rows, with no missing or orphan row.
- 30 rows with status COMPLETE or DEPLOY-READY had `implemented` or `tested`
  false; both were set true to match the status and the evidence they already
  cite.
- 171 evidence entries in 107 rows named moved files or relative paths. They were
  rewritten to the current files, mostly in `qip-survival`, `qip-treasury`,
  `qip-peer`, `qip-peer-link`, `qip-events`, `qip-evidence`, `qip-tls` and
  `qip-contracts`. 14 path-like entries remain unchanged: 13 are ADR citations
  without the file name (`docs/adr/0145` and similar), and one names the old
  `qip-edge` conduct file, which now lives in `qip-execution-engine`.
- Views were re-rendered with `qip blueprint render`; `qip blueprint check`
  reports them up to date.

## What still needs work

The 587 BUILD rows are the build queue, ordered in
`docs/blueprint/lanes/wave1210-priority.md` (668 rows at 2026-12-10, less its
completed rows and the rows moved here). Examples of the remaining work are
packaging and deployment wiring, production callers for library code, and tests
that a deployed configuration exercises. The 95 EXTERNAL rows and 156
NOT-CLOSABLE rows stay open by their class and need no build lane now. The 74
DEPLOY-READY rows wait on the owner's deployment step (the deploy brief names
the tranches), and the 3 R13 BLOCKED rows stay refused by the paper-trading
boundary.

## Checks run in this review

- `cargo fmt --all --check` passed.
- Focused tests passed: `drift_plan` 11, `deploy_provenance` 27,
  `gitops_independence` 9, `grant_distribution_posture` 14,
  `build_pool_frontends` 6, `build_pool_guard` 11, `tick_replay` 6, `qip-cli`
  `simulate` 5, `provenance_notes` 5, `release_step_patches` ledger chain 1,
  `commerce_receipt_ledger` 2, `ledger_pending_payable` 1, `post_deploy_scripts`
  38 (including peer-mesh 3 and quorum modes), `decision_loop` 34, `saga` 1,
  `qip-edge` decomposition, `infra_change_window` 7, `ledger_lineage_check` 1,
  the `manifest_wiring` gated alert-policy test, the selected
  `release_step_patches` OBS and SEC tests, `qip-fabricd` `listen` 3,
  `qip-edge-node` decomposition and `qip-simulation-engine` library tests,
  `qip-acceptance` documentation 30, `qip-cli` blueprint, and
  `qip-release-assurance` tests.
- Terraform `fmt -check`, `validate` and `test` passed in
  `modules/execution-node` (93 tests), `modules/ledgerd` (23 tests) and
  `modules/data` `scaling.tftest.hcl` (8 tests).
- Clippy `-D warnings` passed on the changed `qip-acceptance` test targets and
  on `qip-edge-node --test decision_loop`.
- `./scripts/check-dependencies.sh` reported 42 permitted packages;
  `./scripts/check-secrets.sh` found nothing.
- Not run: the full workspace test suite, workspace-wide clippy, GitHub Actions
  CI, frontend lint or build, and any real `terraform plan` or `apply`. The
  deployment stays paused under owner decision 39.

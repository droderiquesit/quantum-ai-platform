# Wave 1210: what the release step carries

Owner decision 33 (2026-12-10) keeps one decision with the owner: whether and
when to deploy. Everything else is decided in
`docs/blueprint/owner-decisions-2026-12-10.md`. Two kinds of choice there
still need the owner's release step, because the orchestrator may not do
either one:

- **A protected file changed.** Agents do not edit `.github/**`, `.claude/**`,
  `scripts/check-*.sh`, the dependency allow-list, `infrastructure/terraform/variables.tf`,
  `infrastructure/environments/**`, an existing ADR, or the guard suites. Each
  such change is written as a patch and applied by a person at release.
- **Money spent.** Each cost-bearing choice is a design that is off by
  default, and its monthly ceiling is listed below. Nothing is spent until the
  owner deploys the environment it belongs to.

This file is the checklist for that step. It is generated from
`wave1210-decisions.json`, and each line names the decision that holds the
rationale. A patch line describes the change to make. The patch file itself
is written by the builder lane that builds the row, as
`wave1204-<lane>-<row>-protected.patch`, and is not ready until that lane
and its reader have run.

## Protected changes (191 decisions)

- **33.321** Apply `infrastructure/terraform/modules/cicd` first, before every other identity change: `infra.yml` up for **dev, then test, then stage**, each its own apply (prod is never applied from this pool). It precedes 33.52 (wave1204-B12-R12-CICD-9066-protected.patch), 33.63 (wave1204-B20-R12-CICD-9103-protected.patch), 33.292 (l6-sec-9068-credential-workflows-protected.patch), 33.264 (wave1204-B12-R12-SEC-10002-protected.patch) and 33.271 (wave1204-B10-SEC-9122-protected.patch). Until an environment has had that apply, its CI, infrastructure and plan accounts are reachable from any branch push that names a bound workflow. See "The pipeline identities" below. Rows: R12-CICD-9066, R12-CICD-9103, R12-SEC-9068.
- **33.1** Accept ADR 0725: Status line of docs/adr/0725-... changed to Accepted (existing ADR file, protected), applied in the release step. Rows: R12-AGENCY-3028.
- **33.2** Name ADR 0417's producer: New ADR file plus its docs/adr/README.md index row, as a protected patch (the index is protected). Rows: R12-AGENCY-7027.
- **33.3** Apply lane_placement.rs guard patch: qip-acceptance tests/lane_placement.rs: one exact-path admission plus mutation tests, folded into the release step. Rows: R12-AGENCY-7027.
- **33.4** Accept ADR admitting ResearchTaskRaised topic: New ADR file and index row as a protected patch. Rows: R12-AMBIENT-10108.
- **33.5** Apply patch granting deepbrain produce on research stream: Event-fabric catalogue and dev tfvars patch: deepbrain produce on one research stream and its QIP_FABRIC endpoint. Rows: R12-AMBIENT-10108.
- **33.7** Set QIP_DEEPBRAIN_REFETCH_EVERY: deepbrain environment entry in infrastructure/environments/dev/terraform.tfvars (protected), folded into the release step. Rows: R12-AMBIENT-1040.
- **33.8** Accept held per-subject value design: The four environment tfvars files (protected), as one patch in the release step. Rows: R12-AMBIENT-3073.
- **33.10** Accept priced ADR for LB, Cloud Armor, CDN: New ADR file and index row (protected patch). Rows: R12-API-9057 and R12-API-9058.
- **33.13** Accept ADR splitting cognitive services out of qip-kernel: New ADR file and index row (protected patch): `git apply docs/blueprint/lanes/wave1204-B136-R12-ARCH-9012-adr-0759-accept-protected.patch` sets ADR 0759's Status to Accepted and its `docs/adr/README.md` row to `*Accepted*`; `release_step_patches::adr_0759_acceptance_patch_flips_status_and_index_together` holds it. Rows: R12-ARCH-1001, R12-ARCH-9012.
- **33.410** Accept ADR 0757 (the keyed mesh spine): protected patch `git apply docs/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-adr-0757-accept-protected.patch` sets ADR 0757's Status to Accepted and its `docs/adr/README.md` row to `*Accepted*`; `release_step_patches::adr_0757_acceptance_patch_flips_status_and_index_together` holds it. Rows: R12-FABRIC-10077.
- **33.14** Choose centre-to-node path: dev tfvars trust_zones["control-fabric"], event_fabric_broker and the deploy.yml matrix entry (protected), one patch in the release step: `docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch`, applied after `node-enable-newyork-1-protected.patch` and `wave1204-B82-R12-EXEC-5075-protected.patch` (the R12-SEC-9128 section below gives the order). Rows: R12-ARCH-1001, R12-CONTRACT-7063.
- **33.15** Choose committed strategy and pricing for execution node: dev tfvars node patch: boot_image, region_allocation, execution_nodes_enabled, bake subnet (protected), folded into brief step 10. Order (decision 33.305): docs/blueprint/lanes/node-enable-newyork-1-protected.patch goes after docs/blueprint/lanes/wave1204-B82-R12-EXEC-5075-protected.patch (33.113). Rows: R12-ARCH-9014, R12-OBS-9159.
- **33.16** Accept ADR adding Lane 2 advisory slot to PolicyPayload: New ADR file, ADR 0035 status line and index rows (protected), plus dev tfvars second-node declaration with execution_nodes_enabled false. Rows: R12-ARCH-1191.
- **33.17** Apply qip-ledgerd deploy matrix and dev tfvars patch: .github/workflows/deploy.yml matrix entry for qip-ledgerd; dev tfvars ledgerd, trust_zones["ledger"], enable_spanner; new ADR and index row. The matrix entry, ADR 0010's row and amendment, infrastructure.rs's exclusions and dev's ledgerd `boot_image` (OWNER-FILLS, the self-link the bake prints) are `docs/blueprint/lanes/wave1204-B28-ledgerd-deploy-image-protected.patch`, applied after `node-enable-newyork-1-protected.patch`, `wave1204-B82-R12-EXEC-5075-protected.patch`, `wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch` (33.14, whose matrix and exclusion hunks it follows) and `wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch` (whose `ledgerd` block it edits), in that order; `git apply --check` passes on that chain and qip-acceptance `release_step_patches` holds the order. Post-deploy check for R12-LEDGER-5006: after a desk purchase reaches the deployed ledger, `GET <ledgerd>:8090/api/v1/ledger/obligations?unit=USD&as_of=<now>` from inside the ledger trust zone returns `pending_payables` above zero, and zero after the venue's Settled. Rows: R12-ARCH-7135, R12-LEDGER-5006.
- **33.19** Accept ADR amending ADR 0183 (non-listed asset classes): Amendment text for ADR 0183 and status line of ADR 0719 (existing ADR files, protected), in the release step. Rows: R12-ASSET-1015.
- **33.20** Accept ADR 0756: docs/blueprint/lanes/wave1204-B21-R12-ASSET-1160-protected.patch (ADR file and index row), status line Accepted. Rows: R12-ASSET-1160.
- **33.21** Apply patch wave1204-B21-R12-ASSET-1160: wave1204-B21-R12-ASSET-1160-protected.patch applied as part of the release step. Rows: R12-ASSET-1160.
- **33.25** Rule ADR 0183 exit-plan covers every submit path: Amendment note on ADR 0183 (existing ADR file, protected), in the release step. Rows: R12-ASSET-4069.
- **33.26** Accept amendment to ADR 0228 decision 4: ADR 0228 amendment text (existing ADR file, protected), in the release step. Rows: R12-ASSET-4070.
- **33.30** Accept ADR 0045: ADR 0045 status line and dev tfvars region_allocation (protected), in the release step. Rows: R12-CAPITAL-1100, R12-GCP-7002.
- **33.35** Set QIP_LEDGERD_URL in dev tfvars: dev tfvars QIP_LEDGERD_URL and qip-acceptance manifest_wiring.rs NO_LEDGERD_IS_DEPLOYED edit (protected), release step. Reshaped by 33.342: the variable goes in the GitOps manifest through `api_reads_ledger`, not a tfvars line; see the R12-CAPITAL-4086 section below. Rows: R12-CAPITAL-4086, R12-CAPITAL-4087.
- **33.36** Accept ADR fixing funding/collateral optimiser objective: New ADR file and index row (protected patch). Rows: R12-CAPITAL-4090.
- **33.39** Accept ADR amending ADR 0148 decision 6: ADR 0148 amendment text (existing ADR file, protected), in the release step. Rows: R12-CAPITAL-9051.
- **33.40** Fund Cloud Build private pool: dev tfvars cloud_build_private_pool_enabled = true and infrastructure/terraform/build-pool.tf no_external_ip = true (both protected), applied after dev serves. Rows: R12-CICD-10045, R12-CICD-10160, R12-CICD-8008, R12-CICD-9097, R12-GCP-10012.
- **33.42** Set secondary_region and fund it: dev tfvars secondary_region (protected), release step. Rows: R12-CICD-10046, R12-RES-9177.
- **33.44** Fund agent fleet at ADR 0102 ceiling: ADR 0102 status line (existing ADR file, protected), release step. Rows: R12-CICD-9076, R12-SEC-9077.
- **33.45** POST rulesets as repository admin: .github/rulesets/main-integrity.json and main-review.json changes (protected), plus the admin POST, in the release step. Rows: R12-CICD-9101, R12-GOV-9067.
- **33.46** Set releaseStandingURL and credential for paper Stage: infrastructure/gitops/kargo stage config releaseStandingURL (set from the apply output at release), protected path. Rows: R12-CICD-9111, R12-CICD-9112.
- **33.47** Accept ADR stating secondary registry monthly ceiling: New ADR file and index row (protected patch). Rows: R12-CICD-10046.
- **33.48** Apply patch l9-CICD-10117: nothing remains to apply; every hunk is in the tree (wave 1204 lane B131). Rows: R12-CICD-10117.
- **33.52** Apply patch wave1204-B12-R12-CICD-9066: wave1204-B12-R12-CICD-9066-protected.patch, release step. Rows: R12-CICD-9066.
- **33.53** Apply WIF provider terraform: The same patch as the previous decision; the apply is an infra.yml dispatch. Rows: R12-CICD-9066.
- **33.54** Accept ADR for per-task ephemeral identity: ADR 0713 status line (existing ADR file, protected), release step. Rows: R12-CICD-9076.
- **33.55** Apply agent-sandbox.yml spend step patch: agent-sandbox.yml and agent-guard spend patch, release step. Rows: R12-CICD-9082.
- **33.56** Rule lane-manifest ownership: scripts/agent-policy.json lane_manifest path and trailer_required_after, with docs/blueprint/lanes/l6-cicd-9083-lane-manifest.patch (protected), release step; at apply, node scripts/lanes/generate-round.mjs --apply writes the manifest and the instant together (decision 33.328). Rows: R12-CICD-9083.
- **33.59** Apply deploy.yml _REPRODUCIBLE=tree patch: deploy.yml _REPRODUCIBLE=tree patch, release step. Rows: R12-CICD-9097.
- **33.60** Apply patch wave1204-A01-R12-CICD-9098: superseded by wave1204-B131-R12-CICD-9098-locked-everywhere.patch, which carries A01's five ci.yml edits, both deploy.yml gates and the assertion (the A01 file is no longer applied). Rows: R12-CICD-9098.
- **33.61** Add test-job contexts to main-integrity.json: .github/rulesets/main-integrity.json (protected), with the admin POST. Rows: R12-CICD-9101.
- **33.62** Accept ADR for plan-only identity: New ADR file and index row (protected patch). Rows: R12-CICD-9103.
- **33.63** Apply plan.yml patch: plan.yml and its acceptance suite, release step. Rows: R12-CICD-9103.
- **33.64** Apply plan-only identity and state-read grant: scripts bootstrap grant (protected), release step. Rows: R12-CICD-9103.
- **33.66** Apply deploy.yml SBOM/provenance patch: deploy.yml SBOM/provenance attach patch, applied after the probe passes. Rows: R12-CICD-9108.
- **33.67** Accept ADR 0713 or Config Connector substitution: ADR 0713 status line (existing ADR file, protected), release step. Rows: R12-CICD-9111.
- **33.69** Provision second environment for refusal step: .github/workflows/deploy.yml negative-control input and its acceptance test (protected), release step. Rows: R12-CICD-9112.
- **33.71** State CapitalEnvelope owner, mandate, collateral: ADR 0126 amendment text (existing ADR file, protected), release step. Rows: R12-CONTRACT-7066.
- **33.74** Rule OpportunityToken crosses between brains: ADR 0154 note (existing ADR file, protected), release step. Rows: R12-CONTRACT-7068.
- **33.76** Name ADR 0192 benchmark row for second capability class: ADR 0192 benchmark table row (existing ADR file, protected), release step. Rows: R12-COVERAGE-7170.
- **33.79** Enable discovery cadence deepbrain_discover_every: infrastructure/environments/test/terraform.tfvars: deepbrain_discover_every = "288"; source_candidates_file = "data/datasets/source-candidates.json". Status-line note on ADR 0180 d2 (existing file) pointing to the new ADR. ADR index row for the new ADR (number claimed in docs/adr/README.md first). Rows: R12-AMBIENT-3073, R12-AMBIENT-3106, R12-AMBIENT-9033, R12-COVERAGE-7151, R12-DATA-1102, R12-DATA-1103, R12-DATA-1106, R12-DATA-2003, R12-DATA-2015, R12-DATA-2018, R12-DATA-2019, R12-DATA-2023, R12-DATA-2026, R12-DATA-2027, R12-DATA-2028, R12-DATA-2029, R12-EVID-1154.
- **33.80** Accept and fund Bigtable ADR: Status-line patches on ADR 0707 d1 and ADR 0708 d4 (existing files) marking Bigtable reopened by the new ADR; ADR index row. Admitting bigtable to the storage_target validation list in infrastructure/terraform/variables.tf when the adapter lands. Rows: R12-ARCH-8029, R12-DATA-10035, R12-DATA-10080, R12-DATA-10164, R12-DATA-10206, R12-DATA-8006, R12-DATA-8016, R12-DATA-8122, R12-DATA-8126, R12-DATA-9053, R12-DATA-9184, R12-FABRIC-8080, R12-MODEL-10083, R12-RES-9174.
- **33.81** Mount candidate source catalogue: infrastructure/terraform/main.tf secret_names entry for the candidates container; .github/workflows/infra.yml seed step writing it; the deepbrain.yaml GitOps manifest volume mount; test tfvars source_candidates_file (shared with the cadence patch). Rows: R12-COVERAGE-7151, R12-DATA-1102, R12-DATA-1103, R12-DATA-2003, R12-DATA-2018, R12-DATA-2026, R12-DATA-2027, R12-DATA-2028, R12-DATA-2029.
- **33.82** Accept gRPC client ADR: scripts/dependency-allowlist.txt: one line per package of the tonic/prost closure as printed by cargo tree at implementation, each naming the new ADR. check-dependencies.sh itself is not edited. ADR index row. Rows: R12-DATA-10035, R12-DATA-10080, R12-DATA-10206, R12-DATA-8016, R12-DATA-8122, R12-DATA-8126, R12-DATA-9053, R12-FABRIC-8080.
- **33.83** Accept Spanner Graph / graph store ADR: infrastructure/terraform/variables.tf: new enable_spanner_graph variable default false and its wiring; status lines on ADR 0709 d3 and ADR 0714 d2 (existing files); ADR index row; dev tfvars flip applied only at the owner's deploy. Rows: R12-CICD-10168, R12-DATA-8006, R12-DATA-8015, R12-DATA-9052, R12-MODEL-10083, R12-MODEL-10167, R12-WORLD-8129.
- **33.84** Accept Knowledge Catalog ADR: infrastructure/terraform/variables.tf: enable_knowledge_catalog default false; status lines on ADR 0707 d2 and ADR 0709 d1; ADR index row. Rows: R12-DATA-10037, R12-DATA-10164, R12-DATA-8006, R12-DATA-8128, R12-GCP-8037.
- **33.85** Sanction probe egress route for discovery: Scout module move and switch as in the scout-patch decision; new ADR amending ADR 0144 to cover discovery probes; envoy.yaml listeners are not protected and are built by the BUILD lane. Rows: R12-DATA-1102, R12-DATA-1103, R12-DATA-2023.
- **33.86** Admit a Spanner client under ADR 0109: none Rows: R12-DATA-8015, R12-DATA-9052.
- **33.87** Flip enable_bigtable: infrastructure/environments/dev/terraform.tfvars: enable_bigtable = true, applied only in the release step. Rows: R12-DATA-10206.
- **33.88** State legal retention obligations for financial records: none (statement goes in the retention policy under docs/ops and a test pinning financial classes to the locked archive class) Rows: R12-DATA-1039.
- **33.89** State venue licence terms for tick retention: none Rows: R12-DATA-1039.
- **33.90** Accept ADR amending ADR 0180 d1: Status-line note on ADR 0180 d1 (existing file); ADR index row. Rows: R12-DATA-1106.
- **33.91** Answer decision 14 ruling on Cloud Storage: infrastructure/environments/dev/terraform.tfvars: enable_cloud_storage = true (line 377) and storage_target for the lake, applied at release. Rows: R12-DATA-7013.
- **33.92** Accept Vertex store ADR: variables.tf: enable_model_registry default false; status line on ADR 0708 d1; ADR index row. Rows: R12-DATA-8006.
- **33.93** Rule on scout bucket exception: qip-acceptance infrastructure.rs service-account register lines for the scout and trigger accounts; data_infrastructure_guards.rs BUCKET_CLASSES entry for the new class; both are additions that tighten the register. Rows: R12-DATA-8112.
- **33.94** Apply b52-14-scout-terraform patch: infrastructure/terraform/variables.tf enable_scout default false; test tfvars enable_scout = true; the guard-suite register lines named in the bucket decision. Rows: R12-DATA-8112.
- **33.95** Approve billed dev apply and load of resolved_outcomes: covered by the Cloud Storage switch patch; no further patch. Rows: R12-DATA-8127.
- **33.96** Accept ADR superseding ADR 0113 AlloyDB clause: variables.tf enable_alloydb default false; status lines on ADR 0113 AlloyDB clause and ADR 0707 d3; ADR index row. Rows: R12-DATA-8130.
- **33.97** Admit Postgres-wire-and-TLS client: scripts/dependency-allowlist.txt lines for the tokio-postgres closure, each naming the new ADR; ADR index row. Rows: R12-DATA-8130.
- **33.98** State Spanner autoscaling floor: dev tfvars enable_spanner = true applied at release; the ledger store ADR under ADR 0720 d3 is the new ADR, ADR index row. Rows: R12-DATA-9185.
- **33.99** Enable execution node with bucket storage target: dev tfvars boot_image (:265), region_allocation (:270), execution_nodes_enabled (:305), bake subnet (:327), enable_cloud_storage (:377), as listed in the brief. Rows: R12-DATA-9187.
- **33.100** Read compaction clause against ADR 0181: none Rows: R12-DATA-9187.
- **33.101** Enable connector arm deepbrain_connector: infrastructure/environments/test/terraform.tfvars: deepbrain_connector with the named source and the proxy base_url, enable_scout = true. Dev line 549 stays commented. Rows: R12-DATA-7021, R12-EVID-10106, R12-EVID-10107, R12-EVID-1038, R12-EVID-1107, R12-EVID-1108, R12-EVID-1109, R12-EVID-1110, R12-EVID-1111, R12-EVID-1112, R12-EVID-1154, R12-EVID-2032, R12-EVID-2033, R12-EVID-2036, R12-EVID-2038, R12-EXPAND-6011, R12-EXPAND-6027, R12-EXPAND-6029.
- **33.102** Accept ADR opening cognition-zone egress with NAT cost: infrastructure/environments/{dev,test,stage,prod}/terraform.tfvars: add the scout job and its external_egress entry with identical data-source keys in all four environments, so blueprint_arch dev_declares_no_more_data_sources_than_any_later_environment still holds (R12-GCP-10144). infrastructure/terraform/variables.tf: the scout enable variable, default off. docs/adr/README.md row and the new ADR's Accepted status line, after its number is claimed in the index. Rows: R12-DATA-7021, R12-EVID-10106, R12-EVID-10107, R12-EVID-1038, R12-EVID-1107, R12-EVID-1108, R12-EVID-1109, R12-EVID-1110, R12-EVID-1111, R12-EVID-1112, R12-EVID-1154, R12-EVID-1200, R12-EVID-2032, R12-EVID-2033, R12-EXPAND-6027.
- **33.103** Accept ADR in lanes/R12-EVID-2031-adr.md: Claim the next ADR number in docs/adr/README.md in its own commit, then write the ADR file as Accepted. Index row and status line are applied in the release patch. Rows: R12-EVID-1200, R12-EVID-2031.
- **33.104** Admit second licensed source on shared subject: None beyond decision 1's patch. If the second host is added to envoy.yaml, it is an exact-host entry like the NWS one. Rows: R12-EVID-1109.
- **33.105** Add NWS listener to envoy.yaml: None. envoy.yaml is not a protected file, but a gitops or egress acceptance test must pin the host list. If one under .claude, .github or scripts/check-*.sh is needed, it goes in the release patch. Rows: R12-EVID-1111.
- **33.106** Choose ADR option for single-source world records: New ADR claimed in the index; its Accepted status line goes in the release patch. Rows: R12-EVID-2030.
- **33.108** Name chain and proof format for chain-proof authenticity: ADR 0139 follow-on recorded as a new ADR; index row and status line in the release patch. Rows: R12-EVID-2034.
- **33.110** Choose operator qip-cli admission route: None. Rows: R12-EVID-2038.
- **33.111** Accept ADR for simulated-venue market references (market_factory): New ADR claimed in the index; Accepted status line and index row in the release patch. If the deployed deepbrain.yaml mount lives under infrastructure/environments, that mount goes in the same patch. Rows: R12-ARCH-1008, R12-CAPITAL-1020, R12-EXEC-1169, R12-EXEC-5081.
- **33.113** State per-venue quote limits: apply docs/blueprint/lanes/wave1204-B82-R12-EXEC-5075-protected.patch, which carries four hunks. They are infrastructure/terraform/variables.tf (the optional `venue_quote_limits` attribute of `execution_nodes`), infrastructure/terraform/main.tf (the `venue_quote_limits = each.value.venue_quote_limits` pass-through in `module "execution_node"`), infrastructure/environments/dev/terraform.tfvars (dev's figure `simulated-1=2048:1024:256:1024:32:256:60000`), and infrastructure/terraform/tests/execution-node-enable.tftest.hcl (the fixture field and the run `the_dev_nodes_quote_limits_reach_both_render_sites`). The module variable, the startup.sh.tftpl line and their tftest are already in the tree (lane work). qip-acceptance `the_roots_quote_limit_wiring_and_devs_figure_are_the_decided_ones` reads the tree once any root piece is applied. Order (decision 33.305): apply it before docs/blueprint/lanes/node-enable-newyork-1-protected.patch (33.15). Its dev hunk now sits after `cross_region_mirror_path`, clear of node-enable's context, so either order applies. qip-acceptance `the_quote_limit_patch_applies_before_node_enable_and_keeps_every_node_field` applies the two in this order. Rows: R12-EXEC-5075.
- **33.118** Accept ADR amending ADR 0192 d1: Amendment recorded as a new ADR; index row and status line in the release patch (ADR 0192 itself is not edited). Rows: R12-EXPAND-1014.
- **33.119** Accept ADR amending ADR 0193 d3: New amending ADR; index row and status line in the release patch. Rows: R12-EXPAND-6066.
- **33.120** Accept ADR amending ADR 0346 decision 5: New amending ADR; index row and status line in the release patch. Rows: R12-EXPAND-6067.
- **33.121** Accept and fund Spanner (ledger store / managed log) ADR: infrastructure/environments/{dev,test,stage,prod}/terraform.tfvars: enable_spanner, ledgerd, event_fabric_broker with three addresses, trust_zones["ledger"], standby_enabled only after the node deploy. infrastructure/terraform/variables.tf: spanner max processing units default 1000. docs/adr/README.md row and the new ADR's Accepted status line. A superseding record for ADR 0035 and ADR 0684's backup figure as new ADRs. Image bake step in .github/workflows if one is needed. The dev quorum hunk (three brokers in us-east4-a/b/c and `managed_log`) is `docs/blueprint/lanes/wave1204-B28-R12-FABRIC-8076-quorum-protected.patch`, applied after node-enable, EXEC-5075 and B23's broker, fabric-token and broker-reflex patches. Its `managed_log.spanner_database` is an OWNER-FILLS placeholder the module refuses, until R12-FABRIC-7136 (a)-(c) create the managed log's database, grant and broker egress; the broker count (item 3) stays the owner's, at USD 190/month per broker (33.123). Post-deploy check: `scripts/post-deploy/fabric-quorum.sh` (each committed quorum acknowledgement is matched by a `fabric_batches` row). Rows: R12-ARCH-8029, R12-COVERAGE-7192, R12-DATA-8014, R12-DATA-9052, R12-DATA-9185, R12-FABRIC-10027, R12-FABRIC-10161, R12-FABRIC-10178, R12-FABRIC-7011, R12-FABRIC-7035, R12-FABRIC-7054, R12-FABRIC-7136, R12-FABRIC-8027, R12-FABRIC-8073, R12-FABRIC-8075, R12-FABRIC-8076, R12-FABRIC-8080, R12-FABRIC-8085, R12-FABRIC-8086, R12-FABRIC-8091, R12-FABRIC-8092, R12-FABRIC-8096, R12-FABRIC-9118, R12-FABRIC-9182, R12-GCP-8037, R12-LEDGER-10041, R12-LEDGER-10163, R12-LEDGER-10179, R12-LEDGER-7009, R12-LEDGER-8007, R12-LEDGER-8132, R12-LEDGER-8137, R12-LEDGER-8140, R12-OBS-9146, R12-REFLEX-10024, R12-RES-10152, R12-RES-7112, R12-RES-8038, R12-RES-8103, R12-RES-9168, R12-RES-9169.
- **33.122** Accept ADR moving P2 above RF1: docs/adr/0111 status/amendment line (existing ADR); the new ADR number is claimed in the shared index by the orchestrator. Rows: R12-FABRIC-10178, R12-FABRIC-8093.
- **33.124** Set event_fabric_broker in prod tfvars: infrastructure/environments/prod/terraform.tfvars: event_fabric_broker (5 addresses, 3 zones, managed_log), trust_zones["control-fabric"], enable_spanner=true, spanner_min/max_processing_units=1000. Rows: R12-FABRIC-8004, R12-FABRIC-8096.
- **33.125** State fabric SRV resolver address: If fabric_087's expected list lives in a guard suite, a protected patch adds the four names to it. Rows: R12-FABRIC-10016.
- **33.128** Fund test environment running fabricd: infrastructure/environments/test/terraform.tfvars (see next decision). Rows: R12-FABRIC-10145.
- **33.129** Set event_fabric_broker in test tfvars: infrastructure/environments/test/terraform.tfvars: event_fabric_broker (1 address) and trust_zones["control-fabric"]. Rows: R12-FABRIC-10145.
- **33.130** Decide egress proxy for fabric broker: infrastructure/environments/dev/terraform.tfvars enable_cloud_storage=true; .github/workflows/deploy.yml job for fabricd (decision 12). Rows: R12-FABRIC-10156.
- **33.131** Approve baked broker image: .github/workflows/image.yml matrix entry for the fabricd image. Rows: R12-FABRIC-7011.
- **33.132** Set event_fabric_broker in dev tfvars: infrastructure/environments/dev/terraform.tfvars event_fabric_broker (3 addresses) and trust_zones["control-fabric"]. Rows: R12-FABRIC-7011.
- **33.133** Accept ADR widening CPUAffinity: docs/adr/0082 amendment note (existing ADR). Rows: R12-FABRIC-7058.
- **33.134** Authorise qip-fabricd in deploy.yml matrix: .github/workflows/deploy.yml matrix entries for qip-fabricd and qip-ledgerd. Rows: R12-FABRIC-8004.
- **33.135** Accept ADR amending ADR 0111 s2 for P3 RF2/3: docs/adr/0111 amendment (existing ADR). Rows: R12-FABRIC-8094.
- **33.136** Apply patch l6-ncc-hubs-parked: docs/blueprint/lanes/l6-ncc-hubs-parked.patch applied; it carries the gcp_placement guard update. Rows: R12-FABRIC-8099.
- **33.139** Accept and fund BigQuery: docs/adr/0707 status/amendment line; scripts/dependency-allowlist.txt lines for tonic and prost naming the admitting ADR; dev tfvars enable_bigtable stays false until the owner flips it. Rows: R12-FINOPS-9186, R12-MODEL-10083.
- **33.141** Set event_fabric_broker in protected tfvars: Same dev tfvars patch as decision 10. Rows: R12-FINOPS-10028.
- **33.143** Apply patch wave1204-B12-R12-FINOPS-8040: wave1204-B12-R12-FINOPS-8040-protected.patch (.github/workflows/image.yml). Rows: R12-FINOPS-8040.
- **33.144** Enable Spanner or Bigtable via measured-need ADR: dev tfvars enable_spanner=true (decision 47). Rows: R12-FINOPS-8041.
- **33.145** Apply patch wave1204-A13-R12-FINOPS-9189: wave1204-A13-R12-FINOPS-9189 patch. Rows: R12-FINOPS-9189.
- **33.146** Apply HA VPN fallback root wiring patch: HA VPN fallback root wiring patch (infrastructure/terraform/variables.tf and main.tf). Rows: R12-GCP-10011.
- **33.147** Apply protected patch build-pool.tf (no_external_ip = true): infrastructure/terraform/build-pool.tf (passes no_external_ip = true). Rows: R12-GCP-10012.
- **33.148** Apply protected dev tfvars patch declaring fabric broker or ledgerd: infrastructure/environments/dev/terraform.tfvars. Rows: R12-GCP-10060.
- **33.151** Supply certificate_authority.organization: docs/adr/0045 status line Proposed to Accepted; dev tfvars region_allocation and certificate_authority.organization. Rows: R12-GCP-7002.
- **33.153** Apply prod tfvars patch declaring execution regions: docs/adr/0035 status/supersession line; infrastructure/environments/prod/terraform.tfvars execution_nodes. Rows: R12-GCP-8035.
- **33.155** Accept ADR amending ADR 0118 (engineering and security planes): docs/adr/0118 amendment line. Rows: R12-GCP-8051.
- **33.156** Amend ADR 0113 section 4: docs/adr/0113 s4 amendment line. Rows: R12-GCP-8051.
- **33.158** Choose which object is the risk envelope: infrastructure/environments/dev/terraform.tfvars only if the floor is set there rather than in catalogue.tf. Rows: R12-GCP-8106.
- **33.161** Apply infra.yml destroy-window patch: `git apply docs/blueprint/lanes/wave1204-B11-R12-GCP-9120-protected.patch` (infra.yml and its guard pin `scripts/agent-guard-pins/infra.yml.txt`). Rows: R12-GCP-9120.
- **33.163** Choose how asset_changes sink becomes readable (with 33.303 and 33.304): apply docs/blueprint/lanes/wave1204-B82-R12-GOV-10005-protected.patch. It carries the topic retention and the one subscription in audit-logs.tf, blueprint_arch's ALLOWED_PUBSUB_RESOURCES admitting that subscription, the asset-change-sink harness, dev's `pam_entitlements["asset-change-reader"]`, and (decision 33.312) a `pam_entitlements` validation in variables.tf refusing a requester or approver at a `gserviceaccount.com` address with its two refusals planned in tests/pam.tftest.hcl. Then make one mechanical copy, the same kind as 33.298's access-policy number. Apply `infrastructure/foundation` first (it creates qip-security-readers and qip-security-approvers) and copy its outputs `security_readers_group` and `security_approvers_group` into dev's entry in place of `group:QIP_SECURITY_READERS` and `group:QIP_SECURITY_APPROVERS`. Dev's plan refuses the placeholders until then. qip-acceptance `the_dev_asset_change_reader_entitlement_is_the_one_this_harness_plans` holds the entry to the harness. Decision 33.312: enable `privilegedaccessmanager.googleapis.com` by hand beside `cloudasset` and `bigquery` (deploy brief step 3), and run `scripts/require-enabled-apis.sh <dev project> cloudasset.googleapis.com bigquery.googleapis.com privilegedaccessmanager.googleapis.com` before `infra.yml up`; it refuses while any is off. The infra identity's role `qipInfraEntitlements_dev` (modules/cicd, `infra_entitlements`) lands through the root's `module "cicd"`. Who applies it and when: the infra identity can create and bind it itself, because it holds `roles/iam.roleAdmin` and `roles/resourcemanager.projectIamAdmin`, so the same `up` that creates the entitlement creates the role. That races IAM propagation the way `qipInfraWarehouseFeeds` did: a 403 on the entitlement create can stop that `up` once, and a re-dispatch passes. To avoid the race, the owner applies once with `scripts/bootstrap-deploy.sh dev`, whose identity holds owner, before the first `infra.yml up` that carries this patch. Cost (decision 33.163, priced in the deploy brief): the 7-day retention of qip-dev-asset-changes and qip-dev-asset-changes-security has a ceiling of USD 4/month, expected under USD 0.05. PAM service agent (decision 33.323): the foundation apply above also grants service-org-<organisation number>@gcp-sa-pam.iam.gserviceaccount.com roles/privilegedaccessmanager.serviceAgent on the dev project (`pam_service_agent`); if that binding is refused naming a member that does not exist, run "Set up PAM" for the dev project in the console once and apply the foundation again. Post-deploy checks: (1) `gcloud pam entitlements describe asset-change-reader --location=global --project=<dev>` shows roles/pubsub.subscriber, requesters exactly security_readers_group and approvers exactly security_approvers_group (a SERVICE_DISABLED error: enable the API and re-dispatch up; a 403 on privilegedaccessmanager.entitlements.*: the infra identity lacks qipInfraEntitlements_dev, re-dispatch up once for propagation or apply with scripts/bootstrap-deploy.sh dev; never grant an admin role to clear either). (2) `gcloud asset feeds list --project=<dev>` shows qip-dev-resources and qip-dev-iam-policies publishing to qip-dev-asset-changes. (3) After one planned change, `gcloud pubsub subscriptions pull qip-dev-asset-changes-security --project=<dev> --limit=1`, as the infra identity, receives an asset-change message; quote its asset name. (4) Decision 33.322: `scripts/security-group-members.sh qip-security-readers@<domain> qip-security-approvers@<domain>` exits 0, listing only people; it exits 1 naming any gserviceaccount.com member, case-folded, any service-account member, and any nested group it cannot expand. Re-run it whenever either group's membership changes. Rows: R12-GOV-10005.
- **33.166** Narrow decision 35 so planner roles lose merge rights: scripts/agent-policy.json integrator role; .github/rulesets/main-integrity.json and main-review.json POSTed by the owner. Rows: R12-GOV-9067.
- **33.168** Apply patch l5-edge-GOV-9075: l5-edge-GOV-9075.patch Rows: R12-GOV-9075.
- **33.169** Decide store for deployed qip-ledgerd: docs/adr/0720 status Proposed to Accepted; dev tfvars ledgerd, trust_zones["ledger"], enable_spanner, spanner units, QIP_LEDGERD_URL; deploy.yml and image.yml entries. At release the owner accepts ADR 0758 (Status Proposed to Accepted); it amends ADR 0530 decision 6, ADR 0010's qip-ledgerd row and ADR 0720 decisions 2 and 3 (decision 33.358). Rows: R12-ARCH-7135, R12-CAPITAL-1099, R12-CAPITAL-4087, R12-CONTRACT-7089, R12-COVERAGE-7184, R12-GCP-8105, R12-LEDGER-10179, R12-LEDGER-5011, R12-LEDGER-5006, R12-LEDGER-5013, R12-LEDGER-5018, R12-MESH-5066, R12-OBS-9162, R12-REFLEX-5047.
- **33.170** Apply enable_spanner tfvars patch: infrastructure/environments/dev/terraform.tfvars. Release order for dev's tfvars: (1) docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-enable-spanner-protected.patch, then (2) docs/blueprint/lanes/wave1204-B82-R12-LEDGER-8140-protected.patch, which sets the 33.173 backup schedule true. The module refuses that without step 1. qip-acceptance `the_spanner_patches_apply_in_release_order_and_leave_spanner_and_its_backup_on` applies them in this order. Rows: R12-LEDGER-10041, R12-LEDGER-10163, R12-LEDGER-7009, R12-LEDGER-8007, R12-LEDGER-8132, R12-LEDGER-8137, R12-LEDGER-8140.
- **33.171** Amend ADR 0130 decision 5: docs/adr/0130 decision 5 amendment line. Rows: R12-LEDGER-1197.
- **33.173** Approve Spanner backup retention and cost: docs/adr/0684 amendment line, root variables.tf `spanner_backup_schedule`, root main.tf wiring and dev's backup flip, all in docs/blueprint/lanes/wave1204-B82-R12-LEDGER-8140-protected.patch, which sets dev's `spanner_backup_schedule = true` and is step 2 of the 33.170 order. The owner approves the USD 210/month ceiling inside the deploy decision (33.300). Rows: R12-LEDGER-8140.
- **33.174** Supersede ADR 0035: second region and execution node: Release-step patch: ADR 0035 status line to 'superseded in part by <new ADR>'; infrastructure/environments/dev/terraform.tfvars execution_nodes entries for europe-west3 and asia-northeast1 (execution_nodes_enabled stays false until the owner's deploy), secondary/mirror region and peer_mesh with fronting addresses and clock_bound_ms; region_allocation per node at the most restrictive positive value, delegated; qip-acceptance gcp_placement.rs guard moved in the same change as the rule check the ADR names; apply the parked NCC patch regenerated with filter validation. Rows: R12-ARCH-1070, R12-ARCH-1191, R12-CONTRACT-7092, R12-COVERAGE-7158, R12-COVERAGE-7192, R12-FABRIC-10027, R12-FABRIC-7046, R12-FABRIC-8083, R12-FABRIC-8093, R12-FABRIC-8099, R12-GCP-10009, R12-GCP-8035, R12-GCP-8036, R12-GCP-8051, R12-GCP-8053, R12-GCP-8056, R12-GCP-8057, R12-GCP-8058, R12-MESH-10075, R12-MESH-10113, R12-MESH-10166, R12-MESH-1018, R12-MESH-1072, R12-MESH-1073, R12-MESH-1074, R12-MESH-1075, R12-MESH-1166, R12-MESH-1167, R12-MESH-1190, R12-MESH-5042, R12-MESH-5052, R12-MESH-5065, R12-MESH-5069, R12-MESH-8003, R12-OBS-9148, R12-OBS-9160, R12-REFLEX-1196, R12-REFLEX-8063, R12-REFLEX-9180, R12-RES-10151, R12-RES-7095, R12-RES-7114, R12-RES-8039, R12-RES-9171.
- **33.175** Supply committed ArbitragePolicy: None for the policy file itself (new data file). The env wiring is the patch in the next decision. Rows: R12-MESH-10113, R12-MESH-1167, R12-MESH-5042, R12-MESH-5053, R12-MESH-5055, R12-MESH-5056, R12-MESH-5057, R12-MESH-5066.
- **33.176** Ship ArbitragePolicy path to edge node: Release-step patch: variables.tf new root variable and infrastructure/environments/dev/terraform.tfvars value for the policy secret volume and QIP_ARBITRAGE_POLICY_PATH on qip-api; remove the QIP_ARBITRAGE_POLICY_PATH exception in qip-acceptance manifest_wiring.rs in the same change that proves the fabric path; keeps the dev-declares-no-data-source guard untouched. Rows: R12-MESH-10113, R12-MESH-1167, R12-MESH-5042, R12-MESH-5053, R12-MESH-5055, R12-MESH-5057, R12-QUANT-4033.
- **33.177** Admit quinn under ADR 0109: scripts/dependency-allowlist.txt lines for quinn and its transitive closure naming the new ADR; Cargo.toml/Cargo.lock change; ADR status line. check-dependencies.sh must still say 'all permitted'. Rows: R12-MESH-10075, R12-MESH-8003.
- **33.178** Accept ADR 0689: ADR 0689 status line to 'Accepted in part (items 1 and 4)' and an amendment note under ADR 0008, in the release patch. Rows: R12-MESH-5062, R12-REFLEX-7061.
- **33.179** Accept ADR 0681: ADR 0681 status line from Proposed to Accepted, in the release patch. Rows: R12-MESH-5055.
- **33.181** Fund Vertex AI training: infrastructure/environments/dev/terraform.tfvars enable_vertex_ai = true (and the budget alert value) at deploy; ADR 0716 d3 note 'funded by <new ADR>' in the release patch. Rows: R12-FINOPS-10139, R12-FINOPS-9188, R12-MODEL-10064, R12-MODEL-1082, R12-MODEL-9002.
- **33.182** Apply model-pack upload step patch: .github/workflows/deploy.yml upload step plus the ordering suite, as the existing R12-CICD-10046 patch against the post-9068 workflow; applied at release, then deployment evidence. Rows: R12-MODEL-10084.
- **33.183** Rule ADR 0122 lockfile needs own ADR 0109 admission: New allow-list file and any change to scripts/check-dependencies.sh or scripts/dependency-allowlist.txt are protected: supplied as a patch applied at release. Rows: R12-MODEL-1082.
- **33.184** Register StrategyFoundry candidates at desk broker venue: If the paper seed register lives in a protected path, a patch adding the desk venue as one named paper-jurisdiction entry. Rows: R12-MODEL-1198.
- **33.187** Accept ADR amending ADR 0436 / extending ADR 0648: ADR 0436 and ADR 0648 status lines get 'amended by <new ADR>' in the release patch. Rows: R12-MODEL-4022.
- **33.190** Dispatch model-pack-publish with second approver: Release step: dev tfvars artefact_signing horizon (:301 bundle_not_after 2027-04-30T00:00:00Z per brief) and artefact_trust_bundle_file; no new patch for the dispatch itself. Before it (33.297): the ADR 0110 model-pack author writes the first pack and it is committed under data/model-packs/ by reviewed pull request, after artefact_signing and the 33.259 trust-bundle hunk, whose bundle is rendered by `terraform -chdir=infrastructure/terraform output -json artefact_trust_bundle | jq . > infrastructure/trust/dev.json` into infrastructure/trust/dev.json (33.330); no agent authors a pack. Post-deploy check for R12-MODEL-10084, after the run: take <digest> from the line the upload step prints, `uploaded model-pack version sha256-<digest>` (in the run's log for the step `upload the signed pack to the deployment repository`), then `gcloud artifacts generic download --project <dev project_id> --location <dev region> --repository qip-deployments-dev --package model-pack --version sha256-<digest> --destination "$dir"` and `sha256sum "$dir"/*`; the printed hash must equal <digest>, and must equal `sha256sum` of the run's signed-model-pack artifact. Rows: R12-MODEL-9009, R12-MODEL-10084.
- **33.191** Provide strategy plan with inline model: dev tfvars strategy_plan_path set in the node patch (see decision 'Set strategy_plan_path in dev tfvars'). Rows: R12-MODEL-9009.
- **33.192** Deploy execution node newyork-1: Dev tfvars: boot_image :265, region_allocation :270, execution_nodes_enabled :305, bake subnet :327; image.yml bake of an attested qip-edge-node image; CA Service pool first (brief steps 9-10). Rows: R12-ARCH-9014, R12-COVERAGE-7149, R12-FINOPS-8040, R12-OBS-1172, R12-OBS-9155.
- **33.193** Accept and fund OTLP collector: ADR 0156 amendment status line; gitops/tfvars wiring of QIP_OPENOBSERVE_URL in the release step. Rows: R12-OBS-10089, R12-OBS-7115.
- **33.194** Deploy qip-api and a reporting cell: Dev tfvars node patch; QIP_MESH_CELLS on qip-api in the gitops/deploy manifests; Kargo resume under ADR 0093. Rows: R12-OBS-1172.
- **33.195** Accept ADR amending ADR 0156 decision 4 (QIP_OPENOBSERVE_URL): ADR 0156 status/amendment line; manifest_wiring guard suite update requiring IAP and credential when the URL is set. Rows: R12-OBS-7017.
- **33.196** Accept priced OpenObserve ingestion: none beyond the collector wiring patch. Rows: R12-OBS-7017.
- **33.197** Approve ADR 0033 IAP posture: ADR 0033 status line; infrastructure IAP wiring in the release step. Rows: R12-OBS-7017.
- **33.198** Choose wallet statement or mesh for objective: docs/blueprint/lanes/wave1204-A14-R12-OBS-7127-protected.patch (observability.md rule text) applied in the release step. Rows: R12-OBS-7127.
- **33.201** Accept ADR 0683: docs/adr/0683 status line to Accepted (existing ADR file, protected). Rows: R12-OBS-9074.
- **33.355** Apply the deep brain's journalled-build patch: `git apply docs/blueprint/lanes/wave1204-B23-R12-OBS-9074-deepbrain-journalled-build.patch` (apps/qip-deepbrain src and test, held out of the tree under 33.333), then `cargo test -p qip-deepbrain --test runbook_set`. Rows: R12-OBS-9074.
- **33.203** Set strategy_plan_path in dev tfvars: infrastructure/environments/dev/terraform.tfvars strategy_plan_path (currently "" at :272), added to the node patch. Rows: R12-OBS-9152.
- **33.204** Deploy qip-api and set dev Stage releaseStandingURL: infrastructure/gitops/kargo dev Stage releaseStandingURL (release step). Rows: R12-OBS-9156.
- **33.206** Provide centre link for capital grant and region allocation: docs/adr/0045 status line to Accepted; dev tfvars region_allocation :270 in the node patch. Rows: R12-OBS-9159.
- **33.211** Accept ADR 0236: docs/adr/0236 status line; README row. Rows: R12-OBS-9165.
- **33.212** Apply workflow recording-steps patch: .github/workflows/ci.yml, deploy.yml, drift.yml recording steps (written by the build lane). Rows: R12-OBS-9165.
- **33.213** Admit GPU/TPU router arm and fund Vertex accelerator: ADR 0122 d4 amendment record and ADR 0706 status lines; enable_vertex_ai stays false in dev tfvars until the owner's deploy patch. Rows: R12-MODEL-7007, R12-QUANT-10066, R12-QUANT-10095, R12-QUANT-1013, R12-QUANT-10173, R12-QUANT-10190, R12-QUANT-10208, R12-QUANT-9041, R12-QUANT-9043, R12-QUANT-9044.
- **33.214** Admit TPU dependency record: Dependency allow-list line naming the ADR, if the offline lane's pins are tracked in scripts/dependency-allowlist.txt. Rows: R12-QUANT-10066, R12-QUANT-10173.
- **33.215** Accept ADR for Spot queue-scaled job pool: none unless enabling it needs tfvars; that is the owner's later patch. Rows: R12-QUANT-10067.
- **33.216** Accept ADR amending ADR 0150 A6: QIP_ARBITRAGE_POLICY_PATH set in the node patch; ADR 0150 amendment status line. Rows: R12-QUANT-4033.
- **33.217** Admit evidence-graph clustering family: ADR 0150 A2 note status line. Rows: R12-QUANT-4039.
- **33.219** Admit IBM QPU hardware (O06): Egress allow-list host for the provider in the release step, if the egress bootstrap is protected. Rows: R12-QUANT-4046.
- **33.224** Admit JAX/PyTorch stack: Dependency allow-list line naming the ADR, if the offline lane's pins are tracked in scripts/dependency-allowlist.txt. Rows: R12-QUANT-9044.
- **33.225** Apply model-pack-publish.yml patch (t5-04, decision 17): .github/workflows/model-pack-publish.yml via docs/blueprint/lanes/t5-04-R12-REASON-7203.patch Rows: R12-REASON-10099, R12-REASON-7203, R12-SEC-9068.
- **33.265** IAM usage measurement for R12-SEC-10050, riding the owner's single dev deploy (no separate deploy): in the deploying change set `deployed_on` in docs/ops/iam-usage/observation.json to the deploy date; after the deploy run scripts/iam-usage-export.sh dev and commit docs/ops/iam-usage/dev.json with a dispositions.txt line per unused role; once the 90-day observation window has passed, export again, then remove unused roles in a follow-up Terraform change. qip-acceptance's iam_usage suite fails from day 90 after deployed_on until an export dated after the window is committed. Cost ceiling: none (the Recommender API is free). Rows: R12-SEC-10050.
- **33.292** Apply the credential-workflows patch under 33.225: docs/blueprint/lanes/l6-sec-9068-credential-workflows-protected.patch (.github/workflows/model-pack-publish.yml guard step, scripts/agent-policy.json dispatch list, scripts/agent-guard.test.mjs), applied after t5-04-R12-REASON-7203.patch and before 33.182's MODEL-10084 patch; then run node --test scripts/agent-guard.test.mjs. Order checked 2026-12-11 by lane B79: 9068 applies before and after t5-04, and wave1204-B20-R12-MODEL-10084-protected.patch applies after 9068 alone, but not after t5-04 (model-pack-publish.yml:324) in either order; lane B79 regenerated 33.182's patch on 2026-12-11 on top of t5-04 and this patch, so the order is t5-04, this patch, then 33.182's. Since decision 33.319 this patch also puts plan.yml on the refused list and gives it its guard step, so it applies after wave1204-B20-R12-CICD-9103-protected.patch too. Rows: R12-SEC-9068.
- **33.295** R12-GOV-10004's release acts, in order: number and accept docs/blueprint/lanes/wave1204-B22-adr-us-eu-resource-locations.md (33.287); apply docs/blueprint/lanes/wave1204-B22-R12-GOV-10004-protected.patch (root variables.tf allowed_resource_locations, the project-scope gcp.resourceLocations policy in main.tf, test/stage/prod tfvars; no dev hunk, because dev's project_key_policies_enabled is false and dev's residency is the folder policy); apply infrastructure/foundation through scripts/bootstrap-foundation.sh; then infra.yml up. Cost ceiling: no new spend. Post-deploy check (dev): gcloud org-policies describe gcp.resourceLocations --folder=<platform folder> --effective lists in:us-locations and in:eu-locations only. Rows: R12-GOV-10004.
- **33.297** First model pack: written by the ADR 0110 model-pack author, committed under data/model-packs/ by reviewed pull request after artefact_signing and the 33.259 trust-bundle hunk, before the 33.190 dispatch; no agent authors a pack. Cost none. Rows: R12-MODEL-10084.
- **33.230** Accept ADR 0722 d1 sequence: docs/adr/0722 status line to Accepted. Rows: R12-REFLEX-10024.
- **33.231** Cost and approve C4 fabric broker: Dev tfvars trust_zones[control-fabric] and event_fabric_broker; deploy.yml matrix entry; bake path (release step). Rows: R12-REFLEX-10024.
- **33.232** Accept ADR 0721: docs/adr/0721 status line to Accepted; ADR 0110 amendment note. Rows: R12-REFLEX-10085.
- **33.234** Accept ADR amending ADR 0207 d3: ADR 0207 amendment status line; ADR 0612 extension. Rows: R12-REFLEX-6012.
- **33.236** Accept ADR naming cost of -lssd local-SSD shape: ADR 0211 amendment status line. Rows: R12-REFLEX-8065.
- **33.237** Declare second node in protected tfvars: Dev tfvars execution_nodes second entry; ADR 0035 supersession record status line. Rows: R12-REFLEX-9180.
- **33.238** Fund fenced standby execution node: Dev tfvars standby_enabled and zone (release step). Rows: R12-REFLEX-10024, R12-REFLEX-9117, R12-RES-10152, R12-RES-8038, R12-RES-9168, R12-WORLD-9023.
- **33.240** Accept ADR for automatic revert on refused gate: .github/workflows/deploy.yml revert step; infrastructure/gitops slo-gate wiring; ADR record status line. Rows: R12-RES-10119.
- **33.241** Accept ADR 0237: docs/adr/0237 status line; README row. Rows: R12-RES-10130.
- **33.242** Enable gitops and workloads in stage tfvars: infrastructure/environments/stage/terraform.tfvars gitops and workloads enabled. Rows: R12-RES-10148.
- **33.243** Fund a stage deployment: Same stage tfvars patch. Rows: R12-RES-10148.
- **33.244** Deploy both regions and dispatch quarterly drill: ADR 0035 supersession record status line; dev tfvars second region; drill schedule dispatch in .github (release step). Rows: R12-RES-10151.
- **33.246** Apply infra.yml monthly test rebuild patch: .github/workflows/infra.yml monthly schedule for test (up then teardown). Rows: R12-RES-10158.
- **33.247** Fund monthly test-environment rebuild: Same infra.yml patch. Rows: R12-RES-10158.
- **33.251** Accept priced ADR for three brokers per region: Dev tfvars three broker_zones (release step). Rows: R12-RES-9169.
- **33.253** Accept ADR recording platform-credential expiry: ADR status line. Rows: R12-RISK-4101.
- **33.254** Apply patch l1-risk-4101 image.yml: .github/workflows/image.yml via l1-risk-4101 patch. Rows: R12-RISK-4101.
- **33.255** Accept ADR amending ADR 0146 decision 6: ADR 0146 amendment status line. Rows: R12-RISK-4103.
- **33.259** Apply artefact_signing KMS in dev: Release step applies, in order: docs/blueprint/lanes/l6-sec-7014-bundle-date-protected.patch, then l6-sec-10053-kms-split-protected.patch, then t5-04-R12-REASON-7203.patch (model-pack-publish.yml signing step), then the dev tfvars hunk enabling artefact_signing. Post-apply (33.330): render the trust bundle with `terraform -chdir=infrastructure/terraform output -json artefact_trust_bundle | jq . > infrastructure/trust/dev.json`, which writes infrastructure/trust/dev.json; commit that file, then apply docs/blueprint/lanes/wave1204-B79-R12-SEC-7014-trust-bundle-post-apply-protected.patch, which uncomments artefact_trust_bundle_file = "infrastructure/trust/dev.json". Rows: R12-MODEL-9009, R12-REASON-10099, R12-REASON-7203, R12-SEC-7014, R12-SEC-9109, R12-SEC-9127, R12-SEC-9137.
- **33.260** Apply patch l6-sec-10053-kms-split: docs/blueprint/lanes/l6-sec-10053-kms-split-protected.patch (variables.tf, dev and test tfvars, deploy.yml, vendor.yml) applied at release after the 7014 bundle-date patch. Rows: R12-SEC-10053, R12-SEC-9109, R12-SEC-9127, R12-SEC-9137.
- **33.261** Fund HSM keys: None beyond decisions 1, 2 and 5; the funding is the deploy brief line. Rows: R12-SEC-10053, R12-SEC-7014, R12-SEC-9137.
- **33.262** Fund DLP discovery: NOT in the release patch (decision 33.262 says so; this line said "applied at release" until 2026-12-11). Order: the dev deploy holds a lake bucket (the enable_cloud_storage hunk, docs/blueprint/lanes/wave1204-B80-R12-SEC-9134-enable-cloud-storage-protected.patch); a builder names the monthly discovery cost by measurement; then, post-deploy, the owner applies docs/blueprint/lanes/wave1204-B80-R12-SEC-9134-sdp-protected.patch (sensitive_data_protection = {}) with that named ceiling; one discovery run is committed. Rows: R12-SEC-10056, R12-SEC-9134. Apply docs/blueprint/lanes/wave1204-B130-R12-SEC-9134-dlp-key-decrypt-grant.patch with it: without a decrypt grant on the two CMEK keys the discovery agent profiles nothing and a run reads as a clean lake. It is `roles/cloudkms.cryptoKeyDecrypter`, for the DLP service agent only, on the archive and warehouse keys only, and only while `sensitive_data_protection` is set; it is an IAM widening, held for the review the row asks for rather than landed.
- **33.263** Apply patch l6-sec-7014-bundle-date: docs/blueprint/lanes/l6-sec-7014-bundle-date-protected.patch (dev tfvars :301) applied before decision 2's patch. Rows: R12-SEC-9109, R12-SEC-9137.
- **33.264** Apply patch wave1204-B12-R12-SEC-10002: docs/blueprint/lanes/wave1204-B12-R12-SEC-10002-protected.patch (infrastructure/terraform/variables.tf). Rows: R12-SEC-10002.
- **33.266** Rule how logs half is met given OBS-020: None. The new ADR is a new file; its Accepted status line, if kept Proposed by the builder, goes into the release patch. Rows: R12-SEC-10056.
- **33.267** Authorise dispatching agent-sandbox.yml on main: l6-sec-10157-protected.patch is already applied (the drill step is in .github/workflows/agent-sandbox.yml, and the patch no longer applies to the tree), so it is not pending. Before the dispatch, apply docs/blueprint/lanes/wave1204-B80-R12-SEC-10157-drill-held-crate.patch (wave1204-B80-R12-LEDGER-10041-check-held-crate.patch, which it was cut after, is already in the tree; both 10157 patches were re-cut on 2026-12-19 against the tree as it stands and apply with `git apply --check`) and then docs/blueprint/lanes/wave1204-B80-R12-SEC-10157-protected.patch, which replace the exit-code-only drill with the evidence-requiring judge and upload its record; the committed record is a copy of that artifact. Rows: R12-SEC-10157.
- **33.269** Admit Vertex model id and turn fleet billing on: docs/adr/0102 Status line and docs/adr/README.md row set to Accepted, applied at release. Rows: R12-SEC-9077.
- **33.271** Apply SEC-9122 patch: docs/blueprint/lanes/wave1204-B10-SEC-9122-protected.patch (variables.tf, .github/workflows/infra.yml), applied with the SEC-10002 patch. Rows: R12-SEC-9122.
- **33.272** Accept record amending ADR 0118 decision 1: ADR status line (Accepted) plus a dev tfvars hunk setting vpc_service_controls.access_policy to the number the foundation apply prints. Rows: R12-SEC-9129.
- **33.273** Enable enable_cloud_storage: Dev tfvars hunk: enable_cloud_storage = true, storage_target. A .github workflow patch adding a fabricd image build. Rows: R12-DATA-7013, R12-FABRIC-10156, R12-TICK-2042, R12-TICK-2055.
- **33.274** Turn on tick desk: docs/adr/0151 Status line (superseded) in the release patch; dev tfvars hunk rendering the two variables. Rows: R12-CONTRACT-7072, R12-TICK-2069, R12-TICK-2083.
- **33.275** Accept ADR for lake_market bucket split: New ADR Status line to Accepted and README row in the release patch; guard suite change is part of the builder's patch. Rows: R12-TICK-2055, R12-TICK-2056.
- **33.276** Fund replay Cloud Run Job: See decision 25. Rows: R12-TICK-7020, R12-TICK-9036.
- **33.277** Accept ADR amending ADR 0118 decision 2: New ADR Status line to Accepted and README row (release patch). Rows: R12-TICK-10146.
- **33.278** Apply variables.tf patch for replay preconditions: New patch for infrastructure/terraform/variables.tf, written under docs/blueprint/lanes/, applied at release before the replay-pool patch. Rows: R12-TICK-10146.
- **33.280** Choose tick retention config: Only if the value is rendered from a tfvars key; otherwise the template change is unprotected. Rows: R12-TICK-2050.
- **33.282** Accept ADR 0609: docs/adr/0609 Status line and docs/adr/README.md row to Accepted (release patch). Rows: R12-TICK-2084.
- **33.283** Apply patch for enable_replay_pool: New patch for infrastructure/terraform/variables.tf and infrastructure/environments/dev/terraform.tfvars, under docs/blueprint/lanes/, applied at release. Rows: R12-TICK-7020.
- **33.284** Accept amendment of ADR 0444 decision 5: New amendment record Status line to Accepted and README row (release patch); ADR 0444 file itself is not edited. Rows: R12-WORLD-3034.
- **33.285** Committed paper rule naming promoted distillate as expected edge: None expected; a dev tfvars hunk only if the standby flag is turned on at release. Rows: R12-WORLD-9023.
- **33.298** The dev VPC Service Controls perimeter, in the order of the section below: `wave1204-B83-R12-SEC-9129-foundation-editors.patch` (infrastructure/foundation/terraform.tfvars, perimeter_editors_ready = true) with the foundation re-apply, then `wave1204-B83-R12-SEC-9129-protected.patch`, then `wave1204-B83-R12-SEC-10055-protected.patch`, then `wave1204-B83-R12-SEC-9129-enforce-protected.patch` after seven days. Ingress stays exactly qip-ci-dev and qip-infra-dev; qip-plan-dev is not admitted. Rows: R12-SEC-9129, R12-SEC-10055.
- **33.301** Security Command Center findings to a responder (the organisation number from the foundation's `org_id` output): `wave1204-B83-R12-SEC-9132-protected.patch` (root variables.tf scc_finding_notifications, main.tf wiring, tests/scc-notifications.tftest.hcl, dev tfvars enable_security_command_center = true). Replace ORG_NUMBER with `terraform -chdir=infrastructure/foundation output -raw org_id`; both validations refuse the placeholder. Apply only after SCC Premium is activated at the organisation, at the ceiling 33.300 prices. Rows: R12-SEC-9132.

## Cost ceilings (90 decisions)

Every figure is a ceiling, not a forecast, and every line is off by default.
"To be priced in the deploy brief" means no committed record states a price.
The deploy brief must price that line before the deployment that turns it on.
The Spanner figure is the cited USD 2,705-2,800 a month. It supersedes the
uncited USD 100 in 33.17 and 33.35.

| Decision | What | Monthly ceiling | Rows |
|---|---|---|---|
| 33.5 | Apply patch granting deepbrain produce on research stream | USD 190 per month (fabricd estimate in deploy-brief-2026-11-29.md, upper end), off by default, spent only on the owner's deploy | R12-AMBIENT-10108 |
| 33.10 | Accept priced ADR for LB, Cloud Armor, CDN | ceiling to be priced in the deploy brief; off by default | R12-API-9057 and R12-API-9058 |
| 33.12 | Choose invoker-check route | ceiling to be priced in the deploy brief; one-off, billed per second, deleted after the run | R12-API-8113 |
| 33.14 | Choose centre-to-node path | USD 190 per month (fabricd estimate, deploy-brief-2026-11-29.md), off by default | R12-ARCH-1001, R12-CONTRACT-7063 |
| 33.15 | Choose committed strategy and pricing for execution node | USD 300 per month (execution node newyork-1 estimate, deploy-brief-2026-11-29.md), off by default | R12-ARCH-9014, R12-OBS-9159 |
| 33.16 | Accept ADR adding Lane 2 advisory slot to PolicyPayload | USD 300 per month for the second node (same estimate as the first, deploy-brief-2026-11-29.md), off by default | R12-ARCH-1191 |
| 33.17 | Apply qip-ledgerd deploy matrix and dev tfvars patch | USD 100 per month (100 processing units regional at assumed list price about USD 0.09/hour plus storage; not fetched, to be re-priced in the deploy brief; the deploy stops if the plan prices higher), off by default | R12-ARCH-7135, R12-LEDGER-5006 |
| 33.35 | Set QIP_LEDGERD_URL in dev tfvars | within the ledgerd line, USD 100 per month (decision 16) | R12-CAPITAL-4086, R12-CAPITAL-4087 |
| 33.40 | Fund Cloud Build private pool | ceiling to be priced in the deploy brief; per-minute billing, nothing standing, off by default | R12-CICD-10045, R12-CICD-10160, R12-CICD-8008, R12-CICD-9097, R12-GCP-10012 |
| 33.41 | Deploy base services to dev | USD 730 per month for base services; USD 1290 for the first tranche (deploy-brief-2026-11-29.md); off until the owner dispatches | R12-CICD-10088, R12-CICD-10117, R12-CICD-7119, R12-GCP-7005 |
| 33.42 | Set secondary_region and fund it | USD 10 per month (about 20 GB at assumed list price plus key; to be re-priced in the deploy brief) | R12-CICD-10046, R12-RES-9177 |
| 33.43 | Resume Kargo/Argo CD control plane (ADR 0093 suspension) | within the base services line, USD 730 per month (deploy-brief-2026-11-29.md) | R12-CICD-10118, R12-OBS-1172 |
| 33.44 | Fund agent fleet at ADR 0102 ceiling | USD 775 per month (USD 25 per day, ADR 0102), off by default | R12-CICD-9076, R12-SEC-9077 |
| 33.47 | Accept ADR stating secondary registry monthly ceiling | USD 10 per month | R12-CICD-10046 |
| 33.65 | Resume billing and redeploy dev | USD 1290 per month first tranche (deploy-brief-2026-11-29.md), spent only on the owner's deploy | R12-CICD-9108 |
| 33.69 | Provision second environment for refusal step | ceiling to be priced in the deploy brief; build minutes only | R12-CICD-9112 |
| 33.79 | Enable discovery cadence deepbrain_discover_every | ceiling to be priced in the deploy brief; off by default (null in every committed tfvars until the release patch); test baseline $475-730/month per deploy-brief-2026-11-29.md base-services row applies only if the owner deploys test | R12-AMBIENT-3073, R12-AMBIENT-3106, R12-AMBIENT-9033, R12-COVERAGE-7151, R12-DATA-1102, R12-DATA-1103, R12-DATA-1106, R12-DATA-2003, R12-DATA-2015, R12-DATA-2018, R12-DATA-2019, R12-DATA-2023, R12-DATA-2026, R12-DATA-2027, R12-DATA-2028, R12-DATA-2029, R12-EVID-1154 |
| 33.80 | Accept and fund Bigtable ADR | $9,830/month (billed-plan-2026-10-19.md item 6, autoscaler ceiling); expected $950-1,300/month at the floor (ADR 0708:28); off by default, spent only on the owner's deploy | R12-ARCH-8029, R12-DATA-10035, R12-DATA-10080, R12-DATA-10164, R12-DATA-10206, R12-DATA-8006, R12-DATA-8016, R12-DATA-8122, R12-DATA-8126, R12-DATA-9053, R12-DATA-9184, R12-FABRIC-8080, R12-MODEL-10083, R12-RES-9174 |
| 33.83 | Accept Spanner Graph / graph store ADR | $8,140/month (billed-plan-2026-10-19.md item 7, as applied by owner-decisions-2026-11-29.md:460); off by default | R12-CICD-10168, R12-DATA-8006, R12-DATA-8015, R12-DATA-9052, R12-MODEL-10083, R12-MODEL-10167, R12-WORLD-8129 |
| 33.84 | Accept Knowledge Catalog ADR | ceiling to be priced in the deploy brief; off by default | R12-DATA-10037, R12-DATA-10164, R12-DATA-8006, R12-DATA-8128, R12-GCP-8037 |
| 33.85 | Sanction probe egress route for discovery | ceiling to be priced in the deploy brief (one Cloud Run job, a scheduler trigger and one bucket; no NAT); off by default | R12-DATA-1102, R12-DATA-1103, R12-DATA-2023 |
| 33.87 | Flip enable_bigtable | $9,830/month (billed-plan-2026-10-19.md item 6) at the autoscaler ceiling; expected $950-1,300 | R12-DATA-10206 |
| 33.91 | Answer decision 14 ruling on Cloud Storage | $6/month (deploy-brief-2026-11-29.md Cloud Storage buckets row); off by default | R12-DATA-7013 |
| 33.92 | Accept Vertex store ADR | ceiling to be priced in the deploy brief; off by default | R12-DATA-8006 |
| 33.94 | Apply b52-14-scout-terraform patch | ceiling to be priced in the deploy brief; off by default | R12-DATA-8112 |
| 33.95 | Approve billed dev apply and load of resolved_outcomes | ceiling to be priced in the deploy brief | R12-DATA-8127 |
| 33.96 | Accept ADR superseding ADR 0113 AlloyDB clause | ceiling to be priced in the deploy brief; off by default | R12-DATA-8130 |
| 33.98 | State Spanner autoscaling floor | $8,140/month (billed-plan-2026-10-19.md item 7); off by default | R12-DATA-9185 |
| 33.99 | Enable execution node with bucket storage target | $306/month ($255-300 node estimate plus $6 Cloud Storage, deploy-brief-2026-11-29.md); off by default | R12-DATA-9187 |
| 33.101 | Enable connector arm deepbrain_connector | ceiling to be priced in the deploy brief (scout job, scheduler, bucket; no NAT); off by default | R12-DATA-7021, R12-EVID-10106, R12-EVID-10107, R12-EVID-1038, R12-EVID-1107, R12-EVID-1108, R12-EVID-1109, R12-EVID-1110, R12-EVID-1111, R12-EVID-1112, R12-EVID-1154, R12-EVID-2032, R12-EVID-2033, R12-EVID-2036, R12-EVID-2038, R12-EXPAND-6011, R12-EXPAND-6027, R12-EXPAND-6029 |
| 33.102 | Accept ADR opening cognition-zone egress with NAT cost | USD 10/month (one NAT gateway plus one static IP plus at most 20 GiB data; $5-6 per billed-plan-2026-10-19.md:236, margin added). Off by default, spent only when the owner deploys. | R12-DATA-7021, R12-EVID-10106, R12-EVID-10107, R12-EVID-1038, R12-EVID-1107, R12-EVID-1108, R12-EVID-1109, R12-EVID-1110, R12-EVID-1111, R12-EVID-1112, R12-EVID-1154, R12-EVID-1200, R12-EVID-2032, R12-EVID-2033, R12-EXPAND-6027 |
| 33.121 | Accept and fund Spanner (ledger store / managed log) ADR | USD 2,800/month hard ceiling (1 node = $2,705 at the cited rate plus storage, per billed-plan-2026-10-19.md section 7; confirm the nam3 rate in the deploy brief). Backup storage and the brokers' VMs are priced in the deploy brief and are not counted in this ceiling. Off by default, spent only when the owner deploys. | R12-ARCH-8029, R12-COVERAGE-7192, R12-DATA-8014, R12-DATA-9052, R12-DATA-9185, R12-FABRIC-10027, R12-FABRIC-10161, R12-FABRIC-10178, R12-FABRIC-7011, R12-FABRIC-7035, R12-FABRIC-7054, R12-FABRIC-7136, R12-FABRIC-8027, R12-FABRIC-8073, R12-FABRIC-8075, R12-FABRIC-8076, R12-FABRIC-8080, R12-FABRIC-8085, R12-FABRIC-8086, R12-FABRIC-8091, R12-FABRIC-8092, R12-FABRIC-8096, R12-FABRIC-9118, R12-FABRIC-9182, R12-GCP-8037, R12-LEDGER-10041, R12-LEDGER-10163, R12-LEDGER-10179, R12-LEDGER-7009, R12-LEDGER-8007, R12-LEDGER-8132, R12-LEDGER-8137, R12-LEDGER-8140, R12-OBS-9146, R12-REFLEX-10024, R12-RES-10152, R12-RES-7112, R12-RES-8038, R12-RES-8103, R12-RES-9168, R12-RES-9169 |
| 33.122 | Accept ADR moving P2 above RF1 | $0 incremental; rides the one nam3 Spanner instance capped at $2,705/month (decision 47) | R12-FABRIC-10178, R12-FABRIC-8093 |
| 33.123 | Record monthly price for fabric broker machines | $190 per broker per month; prod set $950 | R12-FABRIC-8004, R12-FABRIC-8096 |
| 33.124 | Set event_fabric_broker in prod tfvars | $3,655/month prod if ever applied (5 brokers $950 + Spanner floor $2,705); not applicable while prod stays refused | R12-FABRIC-8004, R12-FABRIC-8096 |
| 33.128 | Fund test environment running fabricd | $920/month (baseline $730 upper bound + one broker $190) | R12-FABRIC-10145 |
| 33.129 | Set event_fabric_broker in test tfvars | $190/month | R12-FABRIC-10145 |
| 33.130 | Decide egress proxy for fabric broker | $6/month (archive buckets, brief) | R12-FABRIC-10156 |
| 33.131 | Approve baked broker image | ceiling to be priced in the deploy brief (image storage only) | R12-FABRIC-7011 |
| 33.132 | Set event_fabric_broker in dev tfvars | $570/month brokers (3 x $190) on top of the shared $2,705 instance | R12-FABRIC-7011 |
| 33.135 | Accept ADR amending ADR 0111 s2 for P3 RF2/3 | $0 incremental on the $2,705 instance | R12-FABRIC-8094 |
| 33.136 | Apply patch l6-ncc-hubs-parked | ceiling to be priced in the deploy brief | R12-FABRIC-8099 |
| 33.139 | Accept and fund BigQuery | BigQuery $4,380/month hard cap; Bigtable $1,300/month if enabled; Spanner Graph $0 incremental | R12-FINOPS-9186, R12-MODEL-10083 |
| 33.140 | Rule whether ledgerd falls under GCP-015 | ceiling to be priced in the deploy brief (one e2-standard-2 reservation) | R12-FINOPS-10028 |
| 33.141 | Set event_fabric_broker in protected tfvars | $570/month (decision 10) | R12-FINOPS-10028 |
| 33.144 | Enable Spanner or Bigtable via measured-need ADR | $2,705/month (shared with decision 47) | R12-FINOPS-8041 |
| 33.146 | Apply HA VPN fallback root wiring patch | ceiling to be priced in the deploy brief | R12-GCP-10011 |
| 33.147 | Apply protected patch build-pool.tf (no_external_ip = true) | ceiling to be priced in the deploy brief | R12-GCP-10012 |
| 33.148 | Apply protected dev tfvars patch declaring fabric broker or ledgerd | $3,275/month dev (brokers $570 + Spanner $2,705), plus the ledger machine | R12-GCP-10060 |
| 33.153 | Apply prod tfvars patch declaring execution regions | $900/month if ever applied (3 x $300, deploy brief upper bound) | R12-GCP-8035 |
| 33.158 | Choose which object is the risk envelope | $130/month (one Cloud Run service floor; deploy brief $380-385 for three brains) | R12-GCP-8106 |
| 33.169 | Decide store for deployed qip-ledgerd | $2,705/month hard stop | R12-ARCH-7135, R12-CAPITAL-1099, R12-CAPITAL-4087, R12-CONTRACT-7089, R12-COVERAGE-7184, R12-GCP-8105, R12-LEDGER-10179, R12-LEDGER-5006, R12-LEDGER-5011, R12-LEDGER-5013, R12-LEDGER-5018, R12-MESH-5066, R12-OBS-9162, R12-REFLEX-5047 |
| 33.170 | Apply enable_spanner tfvars patch | $2,705/month | R12-LEDGER-10041, R12-LEDGER-10163, R12-LEDGER-7009, R12-LEDGER-8007, R12-LEDGER-8132, R12-LEDGER-8137, R12-LEDGER-8140 |
| 33.173 | Approve Spanner backup retention and cost | USD 210/month ceiling (expected USD 48/month): seven 100 GiB backups at the nam3 multi-region backup rate of $0.000410959 per GiB-hour ($0.30 per GiB-month), priced in the deploy brief under decision 33.300 | R12-LEDGER-8140 |
| 33.174 | Supersede ADR 0035: second region and execution node | Per added node about USD 255-300 (deploy-brief-2026-11-29 estimate, us-east4; non-US uplift 10-13% per same brief) plus fronting forwarding rule; mirror broker USD 155-190 (brief estimate); standby Cloud Run near zero at min-instances 0; NCC hub and inter-region data transfer: ceiling to be priced in the deploy brief. Tranche A (one extra node, mirror, fronting) is roughly USD 410-490 per month on those estimates; tranche B adds one node. All off by default, spent only when the owner deploys. | R12-ARCH-1070, R12-ARCH-1191, R12-CONTRACT-7092, R12-COVERAGE-7158, R12-COVERAGE-7192, R12-FABRIC-10027, R12-FABRIC-7046, R12-FABRIC-8083, R12-FABRIC-8093, R12-FABRIC-8099, R12-GCP-10009, R12-GCP-8035, R12-GCP-8036, R12-GCP-8051, R12-GCP-8053, R12-GCP-8056, R12-GCP-8057, R12-GCP-8058, R12-MESH-10075, R12-MESH-10113, R12-MESH-10166, R12-MESH-1018, R12-MESH-1072, R12-MESH-1073, R12-MESH-1074, R12-MESH-1075, R12-MESH-1166, R12-MESH-1167, R12-MESH-1190, R12-MESH-5042, R12-MESH-5052, R12-MESH-5065, R12-MESH-5069, R12-MESH-8003, R12-OBS-9148, R12-OBS-9160, R12-REFLEX-1196, R12-REFLEX-8063, R12-REFLEX-9180, R12-RES-10151, R12-RES-7095, R12-RES-7114, R12-RES-8039, R12-RES-9171 |
| 33.181 | Fund Vertex AI training | USD 300 per month (delegated: at most USD 10 per day), inside ADR 0102's USD 25/day = USD 750/month outer ceiling; enforced by a budget alert and QueueQuotas; off by default | R12-FINOPS-10139, R12-FINOPS-9188, R12-MODEL-10064, R12-MODEL-1082, R12-MODEL-9002 |
| 33.192 | Deploy execution node newyork-1 | $300/month (upper end of deploy-brief-2026-11-29 estimate) | R12-ARCH-9014, R12-COVERAGE-7149, R12-FINOPS-8040, R12-OBS-1172, R12-OBS-9155 |
| 33.193 | Accept and fund OTLP collector | $130/month (upper bound of the brief's workload-metrics row, an estimate; to be priced exactly in the deploy brief) | R12-OBS-10089, R12-OBS-7115 |
| 33.194 | Deploy qip-api and a reporting cell | $730/month base services plus $300/month node (deploy-brief-2026-11-29), not additional to those decisions | R12-OBS-1172 |
| 33.196 | Accept priced OpenObserve ingestion | $130/month shared with the OTLP collector decision (not additive) | R12-OBS-7017 |
| 33.197 | Approve ADR 0033 IAP posture | ceiling to be priced in the deploy brief (one HTTPS load balancer plus IAP; no price is cited in the tree) | R12-OBS-7017 |
| 33.204 | Deploy qip-api and set dev Stage releaseStandingURL | inside the base tranche, $730/month (deploy-brief-2026-11-29) | R12-OBS-9156 |
| 33.208 | Rule partition under-replication measurement | $2,705/month managed-log floor, shared with the Spanner log decision and not additive (ADR 0720 line 76; deploy-brief-2026-11-29) | R12-OBS-9160 |
| 33.213 | Admit GPU/TPU router arm and fund Vertex accelerator | ceiling to be priced in the deploy brief; runtime budget literal stays 0 until then | R12-MODEL-7007, R12-QUANT-10066, R12-QUANT-10095, R12-QUANT-1013, R12-QUANT-10173, R12-QUANT-10190, R12-QUANT-10208, R12-QUANT-9041, R12-QUANT-9043, R12-QUANT-9044 |
| 33.215 | Accept ADR for Spot queue-scaled job pool | ceiling to be priced in the deploy brief; max instances 0 until the measurement is recorded | R12-QUANT-10067 |
| 33.219 | Admit IBM QPU hardware (O06) | $0/month (free-tier usage only; any paid plan needs a new record, and no price is cited in the tree) | R12-QUANT-4046 |
| 33.227 | Accept ADR funding dedicated symbolic compute | $130/month (one Cloud Run service, derived from the brief's $380-385 for three brains) | R12-REASON-9005 |
| 33.228 | Accept ADR for cross-zone lease store | $6/month (upper end of the brief's Cloud Storage buckets row) | R12-REFLEX-10024, R12-RES-8038 |
| 33.231 | Cost and approve C4 fabric broker | $190/month (upper end of the brief's estimate) | R12-REFLEX-10024 |
| 33.236 | Accept ADR naming cost of -lssd local-SSD shape | ceiling to be priced in the deploy brief | R12-REFLEX-8065 |
| 33.237 | Declare second node in protected tfvars | $300/month (deploy-brief-2026-11-29 node estimate) | R12-REFLEX-9180 |
| 33.238 | Fund fenced standby execution node | $300/month per standby (node estimate, deploy-brief-2026-11-29) | R12-REFLEX-10024, R12-REFLEX-9117, R12-RES-10152, R12-RES-8038, R12-RES-9168, R12-WORLD-9023 |
| 33.242 | Enable gitops and workloads in stage tfvars | $730/month (deploy-brief-2026-11-29 base services upper bound) | R12-RES-10148 |
| 33.243 | Fund a stage deployment | $730/month | R12-RES-10148 |
| 33.244 | Deploy both regions and dispatch quarterly drill | $3,195/month for the second region | R12-RES-10151 |
| 33.247 | Fund monthly test-environment rebuild | $25/month | R12-RES-10158 |
| 33.251 | Accept priced ADR for three brokers per region | $3,085/month per region ($2,705 managed log plus two extra brokers at $190) | R12-RES-9169 |
| 33.259 | Apply artefact_signing KMS in dev | USD 15/month (the four HSM signing keys at USD 10-11 per owner-decisions-2026-11-29.md :410, plus one attestor HSM key version; the extra headroom is delegated) | R12-MODEL-9009, R12-REASON-10099, R12-REASON-7203, R12-SEC-7014, R12-SEC-9109, R12-SEC-9127, R12-SEC-9137 |
| 33.260 | Apply patch l6-sec-10053-kms-split | Within the USD 15/month HSM ceiling set under decision 1 | R12-SEC-10053, R12-SEC-9109, R12-SEC-9127, R12-SEC-9137 |
| 33.261 | Fund HSM keys | USD 15/month | R12-SEC-10053, R12-SEC-7014, R12-SEC-9137 |
| 33.262 | Fund DLP discovery | ceiling to be priced in the deploy brief | R12-SEC-10056, R12-SEC-9134 |
| 33.269 | Admit Vertex model id and turn fleet billing on | USD 750/month (ADR 0102's USD 25/day x 30), off by default | R12-SEC-9077 |
| 33.270 | Decide separate gateway identity for aiplatform.user | ceiling to be priced in the deploy brief (scale-to-zero Cloud Run, no minimum instances) | R12-SEC-9078 |
| 33.273 | Enable enable_cloud_storage | ceiling to be priced in the deploy brief (storage billed on bytes held; the 30-day Coldline and 90-day Delete rules bound it) | R12-DATA-7013, R12-FABRIC-10156, R12-TICK-2042, R12-TICK-2055 |
| 33.274 | Turn on tick desk | ceiling to be priced in the deploy brief (deep brain compute already in the dev deploy; no licence) | R12-CONTRACT-7072, R12-TICK-2069, R12-TICK-2083 |
| 33.276 | Fund replay Cloud Run Job | USD 105/month | R12-TICK-7020, R12-TICK-9036 |
| 33.283 | Apply patch for enable_replay_pool | USD 105/month | R12-TICK-7020 |
| 33.285 | Committed paper rule naming promoted distillate as expected edge | ceiling to be priced in the deploy brief (standby node, default off) | R12-WORLD-9023 |
| 33.300 | Activate Security Command Center Premium, pay-as-you-go, for `wave1204-B83-R12-SEC-9132-protected.patch` | USD 155/month for dev: Google's PAYG list rates read 2026-12-11 from cloud.google.com/security-command-center/pricing (organisation-level Compute Engine, Autopilot and Cloud Run USD 0.0057 per vCPU-hour, registry scanning USD 0.20 per scan; project-level about a quarter dearer), on the assumed usage in `docs/blueprint/deploy-brief-2026-11-29.md` (USD 132.74 organisation-level, USD 153.11 project-level). No USD 15,000/year subscription | R12-SEC-9132 |
| 33.352 | crawler egress probe | USD 5 per month in dev | R12-SEC-10013 |

## The dev VPC Service Controls perimeter (decisions 33.272, 33.296, 33.298)

In this order. Each step waits on the one before it.

1. **33.298, 33.272.** Once `scripts/bootstrap-deploy.sh` has created
   `qip-infra-dev` and the trust bundle is rendered, apply
   `wave1204-B83-R12-SEC-9129-foundation-editors.patch` and re-apply
   `infrastructure/foundation` through `scripts/bootstrap-foundation.sh`.
   Read back `terraform -chdir=infrastructure/foundation output -raw
   access_policy_number`.
2. **33.272, 33.296.** Apply `wave1204-B83-R12-SEC-9129-protected.patch`,
   replacing `ACCESS_POLICY_NUMBER` with that number. The variable's
   validation refuses the placeholder, so a missed substitution plans
   nothing. The perimeter's first enable is a dry run.
3. **33.296.** Only after step 2: apply
   `wave1204-B83-R12-SEC-10055-protected.patch`, which adds
   `artifactregistry.googleapis.com` to the same restricted list, beside
   the promotion rule `security.tf` derives.
4. Dispatch `infra.yml` `up` for dev, showing the plan before the apply.
5. **33.296.** After seven days of the dry-run violation log
   (`gcloud logging read` on `VpcServiceControlAuditMetadata` with
   `dryRun=true`, `--freshness=7d`) shows no unexpected violation, apply
   `wave1204-B83-R12-SEC-9129-enforce-protected.patch` and dispatch `up`
   again.

**Review rule (33.296).** Once an environment's committed tfvars has said
`enforced = true` for its `vpc_service_controls`, no later hunk may set it
to `false` or remove it. A reviewer refuses any such hunk, and no
environment's final state is a dry run.

## Operator key enrolment (decision 33.288)

A person enrols their own operator key: a reviewed change adds a file
holding the public half of a key their authenticator holds (ADR 0120
decision 1). The deployment then sets all four of `QIP_OPERATOR_KEYS_DIR`,
`QIP_OPERATOR_CHALLENGE_KEY` (a mounted secret file), `QIP_WEBAUTHN_RP_ID`
and `QIP_WEBAUTHN_ORIGIN` for `qip-api`; a partial set stops the process.
Until then every attested route refuses. This closes R12-CAPITAL-4079 and
R12-CAPITAL-4088 once their readers have upheld them.

## R12-SEC-9128: the closing mutual-TLS link (decision 33.307)

The link that closes the row is ADR 0112's edge-node to fabricd hop: the dev
`newyork-1` execution node (`qip-edge-node`) and the event-fabric broker
(`qip-fabricd`). Both templates already write `QIP_TLS_MODE=cas` and the
pool, template and lifetime they request with
(`modules/execution-node/templates/startup.sh.tftpl`,
`modules/event-fabric-broker/startup.sh.tftpl`), so no tfvars change is
needed for the TLS mode itself. Each machine comes in through a patch that
another decision already holds. In order:

1. **The pool.** `certificate_authority` is already committed in dev tfvars
   (organisation "Algorik", decision 33.151). The owner's infra.yml plan
   then up creates `qip-dev-internal`, its root `qip-dev-root` and the
   template `qip-dev-workload` in us-east4. Ceiling USD 250/month (the CA
   Service pool funded under R12-SEC-10054, not counted again).
2. **The consumers.** Apply, in this order, with `git apply`:
   1. `docs/blueprint/lanes/node-enable-newyork-1-protected.patch`
      (decision 33.15: execution_nodes_enabled = true for newyork-1;
      ceiling USD 300/month, the node estimate in deploy-brief-2026-11-29.md);
   2. `docs/blueprint/lanes/wave1204-B82-R12-EXEC-5075-protected.patch`;
   3. `docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch`
      (decision 33.14: dev's `trust_zones["control-fabric"]` and
      `event_fabric_broker` at 10.0.36.10 in us-east4-a, the deploy.yml
      matrix entry for `qip-fabricd`, the acceptance suite's matching
      change and an ADR 0010 amendment; ceiling USD 190/month, the fabricd
      estimate in the same brief). Its `boot_image` is an OWNER FILLS
      placeholder the module's validation refuses, so the plan stops until
      the owner writes the self-link of the baked `qip-fabricd` image
      (decision 33.131);
   4. `docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-bake-protected.patch`,
      which adds `.github/workflows/image-broker.yml`: it bakes the attested
      `qip-fabricd` with the reviewed `qip-fabricd.service` and
      `provision.sh` from `infrastructure/images/event-fabric-broker/` and
      the trust files out of the same image, and prints the self-link step 3
      waits on. It is refused to agents like `image.yml` and pinned the same
      way. Dispatch it after `deploy.yml` has built and attested
      `qip-fabricd` at the commit to bake. It applies on the workflow-sequence
      tree, after `wave1204-B20-R12-CICD-9103-protected.patch` and
      `wave1204-B20-R12-MODEL-10084-protected.patch` add `plan.yml` and
      `model-pack-publish.yml` to the policy's refused list; it is not part of
      the dev tfvars chain and need not be applied with it (decision 33.14).
   5. `docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-fabric-token-protected.patch`
      (decision 33.331), after patch 3: root `variables.tf` admits
      `event_fabric_broker.identities`, and dev's broker carries an
      OWNER FILLS hash line the broker module refuses until it is real.
      `modules/secrets` already creates `qip-fabric-token-newyork-1-dev`
      (the node's token secret, under the key and rotation every platform
      secret carries) and the node module grants `secretAccessor` on it to
      the node's account alone. Then, by a
      person, in this order:
      - generate the token where it is used and nowhere else:
        `token="$(openssl rand -hex 32)"`;
      - write it as the secret's first version, from standard input so it
        is in no file and no shell history:
        `printf '%s' "$token" | gcloud secrets versions add qip-fabric-token-newyork-1-dev --project <dev project> --data-file=-`;
      - take its hash, the only form of it that enters the repository:
        `printf '%s' "$token" | sha256sum | cut -d' ' -f1`, and write that
        64-character value over the placeholder in dev's
        `event_fabric_broker.identities["reflex:cell-local"]`;
      - `unset token`, then plan and apply as above.
      The node fetches the token to its tmpfs; the broker holds only the
      hash. No node is pointed at the broker yet (decision 33.338): the
      node is on the Reflex VPC and the broker on Fabric, nothing joins
      them, so `QIP_FABRIC_URL` and `QIP_FABRIC_TOKEN_FILE` are written
      only once the broker's Reflex interface exists. The token is still
      provisioned now, because the node's boot fetches it whenever a broker
      is declared. Mutual TLS stays on the link when it exists: the token
      does not replace it.
   6. `docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-reflex-access-protected.patch`
      (decision 33.338), after patch 5: root `variables.tf` admits
      `event_fabric_broker.reflex_access`, and dev's broker gains a second
      interface on the Reflex VPC in `10.67.16.0/28`, beside the node's
      `10.67.0.0/20`. The broker admits TCP 9200 there from the node's
      service account alone, originates nothing on Reflex, and does not
      forward. With it the node's `node.env` names
      `QIP_FABRIC_URL=https://10.67.16.10:9200` and its token's file. That
      host is the broker's Reflex address, host 10 of the range
      (`fabric.tf`'s `fabric_reflex_addresses`), and the broker listens on
      it: with `reflex_access` set, its template reads the second
      interface's address and writes a second protocol listener on it,
      which step 3 checks before the run. The design is the ADR draft
      `docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-adr-NNNN-broker-reflex-interface.md`;
      it narrows GCP-009's partition by one port in one direction, so read
      it before applying.

   `qip-acceptance`'s `release_step_patches` applies the three in this
   order on every run and fails if the third stops applying; patches 5 and
   6 are applied in their order by their own tests. Then deploy
   both. Each machine's grant to request a certificate is derived in
   security.tf from its service account, with no tfvars entry.
3. **The evidence run.** Run it once the three checks below pass, and
   check them in this order.
   - **The broker's Reflex interface is present.** Patch 6 is applied,
     planned and applied, so dev's `event_fabric_broker.reflex_access`
     reads `subnet_cidr = "10.67.16.0/28"`. Derive the broker's Reflex
     address from that range the way the root does: `fabric.tf`'s
     `fabric_reflex_addresses` takes host 10 for the first broker,
     `cidrhost("10.67.16.0/28", 10)`, which is `10.67.16.10`. It is the
     host in the node's `QIP_FABRIC_URL` (item 6). On the broker,
     `curl -fs -H 'Metadata-Flavor: Google' http://metadata.google.internal/computeMetadata/v1/instance/network-interfaces/1/ip`
     prints `10.67.16.10`.
   - **The broker's replies leave by Reflex.** The guest's default route
     leaves its first interface, the Fabric one, and the node's
     `10.67.0.0/20` is not the broker-access range, so without a rule the
     broker's replies to the node would leave by Fabric and never arrive.
     With `reflex_access` set, the template reads the second interface's
     gateway and MAC from the metadata server, refusing to start if either
     read fails or is malformed, finds the device whose MAC matches, and
     before the broker starts installs a rule sending everything from
     `$reflex_ip` to table 338, whose default route is that gateway out of
     that device. On the broker, `ip -4 rule show` lists
     `from 10.67.16.10 lookup 338` once, and `ip -4 route show table 338`
     shows the default route via the Reflex gateway on the device whose
     `link/ether` in `ip -o link` is the Reflex MAC. The repository proves
     only that the template installs the rule and the route; the
     `/dev/tcp` check below is what proves they work on the applied
     machine. The rule's priority is 338, below the main table's rule at
     32766; at 32766 or above the main table would answer first and the
     replies would leave by Fabric again, and `release_step_patches` and
     the module's terraform test refuse any such value. Both read the
     priority and the table as the numbers written on the template's
     lines and refuse either written as a variable, which a later
     assignment could move: the review of the rework appended `+=00` to
     the variable they were and moved the priority to 33800 past both.
     The rule and the route are re-checked between boots, not installed
     at boot alone. The startup script writes them as
     `/etc/qip/reflex-route.sh`, over the address, gateway and device it
     read (`/etc/qip/reflex-route.vars`), runs it once before the broker
     starts, and starts `qip-reflex-route.timer`, which runs the same
     script every 15 seconds. The script does nothing while the rule at
     priority 338 and table 338's default route via the Reflex gateway
     are both present, and installs both again when either is missing. A
     network manager that removes rules and routes it did not configure
     (systemd-networkd does, by default, when it restarts or reconfigures
     the link) would otherwise take them away while the listener still
     answers and the broker's health stays ready. The template assumes
     nothing about which manager the baked Debian 12 image runs: the timer
     undoes a removal within about 15 seconds under any of them. This was
     chosen over a readiness check in `qip-fabricd` because it restores
     the route rather than only reporting it gone, and because it is the
     smaller change, the template alone, held by render assertions in the
     module's terraform test. On the broker, `systemctl list-timers
     qip-reflex-route.timer` shows the timer and its next run, and
     `journalctl -u qip-reflex-route.service` shows each run. A removal
     still leaves the replies on Fabric for up to 15 seconds, so read
     `ip -4 rule show` once more immediately before the evidence run.
   - **The broker listens on that address.** With `reflex_access` set, the
     broker's template (`modules/event-fabric-broker/startup.sh.tftpl`)
     reads the same metadata value into `$reflex_ip`, refuses to start if
     the read fails, and writes
     `QIP_EVENT_FABRIC_LISTEN_REFLEX=$reflex_ip:${broker_port}` beside the
     unchanged Fabric listener. `qip-fabricd` binds both before it reports
     ready, under one certificate and one peer list. On the broker,
     `/etc/qip/fabricd.env` names `QIP_EVENT_FABRIC_LISTEN_REFLEX=10.67.16.10:9200`.
     From the node, `timeout 5 bash -c '</dev/tcp/10.67.16.10/9200'` exits
     0. One connection proves the listener, the Reflex firewall rule and
     the broker's route back to the node together. If it does not exit 0,
     stop and report it; the run below would fail at the same connection.

   The run targets the broker's Reflex address and never its Fabric
   address (`network-interfaces/0`). Under decision 33.338 the node is on
   the Reflex VPC, its one egress rule is the broker's Reflex `/32` on
   9200, and no route joins Reflex to Fabric, so the Fabric address is
   unroutable from the node.

   The run itself is on the node, with the pool's roots its startup
   script already wrote (`$CONF_DIR/tls-trust-roots.pem`, CONF_DIR being
   `/etc/qip/execution-node`), so the run needs only bash and openssl on the
   node's image and no gcloud or jq. Copy the script to the node (it is
   public text and reads nothing secret) and run
   `scripts/cas-leaf-evidence.sh --connect 10.67.16.10:9200 --root-pem /etc/qip/execution-node/tls-trust-roots.pem --out sec-9128-evidence.json`.
   The run must exit 0, and the evidence file must read
   `"passed": true`: issuer equal to the pool root, a lifetime equal to the
   template's 86400s, serverAuth and clientAuth present, and CA:FALSE.
   Commit the evidence file beside the row. There is no run in the other
   direction. dev's node opens no TLS listener (`peer_mesh = null`), so
   nothing serves the node's leaf to fetch, and an earlier version of this
   step that asked for one named an address no template opens. The node's
   leaf is exercised by the broker admitting it: the broker's listener
   requires a client certificate that chains to the pool and names an
   admitted peer. qip-acceptance's `cas_leaf_evidence` suite holds the
   script's checks to the template. `release_step_patches` holds each
   connection this section makes from the node to the broker's Reflex
   address derived from the patched dev range, in every spelling it
   reads: the script's `--connect`, spaced or with `=`; the `/dev/tcp`
   check; an `openssl s_client`'s `-connect`; `nc`, with `-z` or
   without; in a `curl` or `wget` command, a URL, an address with no
   scheme, and the address `--connect-to` or `--resolve` sends the
   connection to; in a `curl` command, the value of a proxy or URL
   option (`--proxy`, `--preproxy`, `-x`, `--url` and the SOCKS ones),
   joined with `=` (for `-x`, with nothing) as well as spaced;
   `telnet`; a `socat` TCP or OpenSSL address; and each
   `QIP_FABRIC_URL` value, in the shell's, the `export`, HCL's and
   YAML's spellings, as an environment list's `name` and `value`, and
   as the cell after it in a markdown table row when that cell names a
   place. A tool is read wherever it starts a command, including after
   a path to it and after `sudo` or `env`. A
   command is read whole in a code span or a fenced block, and in prose
   only where its first argument is an option or an address, so a
   sentence that names a tool before a link is not read as a command.
   The metadata server and loopback are excepted, on either machine. Any
   other command in this section is read as the node's, so a broker-side
   command naming another address is refused, which fails loudly rather
   than letting a node-side command through. It holds that address to the listener line the broker's
   template writes from its second interface only when `reflex_access` is
   set, and that template to the reply route above, under the same guard,
   at a rule priority below the main table's 32766 written as a number on
   the rule line, and installed by the script the boot runs before the
   broker starts and the timer runs after.
   It holds each `cidrhost` derivation, each address named inside the
   range and each `QIP_FABRIC_URL` to the same derivation. It reads text
   and templates: whether the applied broker answers on that address is
   the `/dev/tcp` check's to show, and the run's.

## The peer mesh in dev (decision 33.174, lanes B85 and B108)

One patch serves every MESH row that waits on `peer_mesh` in dev:
`docs/blueprint/lanes/wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch`.
It sets `peer_mesh` on both dev node entries and writes the second node,
`chicago-1` (us-central1, shadow, simulated feed, no NAT,
`region_allocation = "1"` delegated), with `held = true`. It adds three things
to the root: a per-node `held` (the variables.tf type, the main.tf filter and
two `execution-node-enable.tftest.hcl` runs), and the `peer_mesh.front_address`
type field. It also writes ADR 0035's superseded-in-part line, naming the draft
`docs/blueprint/lanes/wave1204-B85-adr-second-execution-node.md`. Each node's
peer is keyed by the peer's cell id (`chicago-1`, `newyork-1`). The
execution-node module binds that cell to the certificate name CA Service
issues the peer's node, `qip-exec-<cell>-dev.<project>.iam.gserviceaccount.com`.
Each node states its own `front_address`, `10.67.0.10` for newyork-1 and
`10.68.0.10` for chicago-1, which is the address the other dials.

What the code now does (lane B108, no longer a wait):

- Frames are admitted. `qip-peer-link` binds each authenticated certificate
  name to the one cell it may speak for (`cell=certificate-name@ip:port` in
  `QIP_PEER_MESH_PEERS`), so a peer's own frames pass `sender_is` and a frame
  naming any other cell is still refused.
- A node with a peer mesh under `QIP_TLS_MODE=cas` starts: the mesh is read by
  `qip_peer_link::PeerMesh` and joined to the identity CA Service issues.
- Two nodes that name each other no longer livelock in the TLS handshake:
  the client handshake is driven beside the listener.
- The front address is reserved in each node's subnet and put on its
  machine's nic0 by the node's instance template. It is kept across a
  replacement (`stateful_internal_ip`, RECREATE with no surge, so the node is
  down for the gap). There is no forwarding rule, which `gcp_placement`
  refuses, and no named per-instance configuration, which made a second
  machine. Off unless `front_address` is stated.

Release order. Each step is an owner act, in this order:

1. Apply the dev tfvars chain in the R12-SEC-9128 section above:
   `node-enable-newyork-1-protected.patch`,
   `wave1204-B82-R12-EXEC-5075-protected.patch`,
   `wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch`, in
   that order.
2. Apply the peer-mesh patch after them, with a person's review (decision
   33.337). It does not apply before them. qip-acceptance
   `the_peer_mesh_patch_applies_after_the_dev_chain_and_pairs_the_two_nodes`
   applies the four in this order on every run. It asserts that each node
   names the other alone, by cell id, at an address inside the other's subnet
   that equals the other's `front_address`. It also asserts that the module
   binds each cell to its certificate name.
   Decision 33.354: the same patch carries a hunk for qip-acceptance
   `infrastructure.rs`, moving `adr_0035_authorises_one_shadow_node_in_dev_and_none_anywhere_else`
   so dev may hold `newyork-1` in us-east4, or that and `chicago-1` in
   us-central1 with `held = true`, and test, stage and prod stay empty. It
   moves only in this patch, never ahead of it, so the guard and the dev
   node map cannot be applied apart. The superseding ADR draft is
   `wave1204-B85-adr-second-execution-node.md` (decision 33.174).
   `the_adr_0035_guard_moves_with_the_peer_mesh_patch_and_admits_exactly_the_two_dev_nodes`
   runs the moved rule on the patched tfvars. Run
   `cargo test -p qip-acceptance --no-fail-fast` after the patch is applied.
3. Plan, read and apply dev (`infra.yml up`) with newyork-1 enabled. chicago-1
   is held and is not planned.
4. Release chicago-1's hold (`held = false`) only once newyork-1 has run and a
   shadow-period finding is committed (ADR 0035, decision 33.337). Then run
   the same plan, read and apply.
5. Measure the deployed pair's p99 one-way clock offset and write
   `clock_bound_ms` from it as a protected tfvars patch (decisions 33.336,
   33.353). Until then the binary's 5 ms default refuses a cross-region
   epoch. This is an owner measurement: no node serves its per-peer clock
   samples (`/health` serves `clocks_measured` only, `/metrics` the nearest
   peer's round trip only), so the bound is not read off the binary.
   Method, on both nodes over IAP SSH, every 15 s for 24 h after step 4:
   record `chronyc tracking`'s "System time" offset (the node's own error
   against its Google time source) and `qip_edge_peer_round_trip_ms` from
   `curl -s localhost:8080/metrics`. For each instant, the pair's
   disagreement is bounded by |offset newyork-1| + |offset chicago-1|, and
   the node joins an epoch while that plus half the round trip is within the
   bound. Take the p99 of |offset newyork-1| + |offset chicago-1| + half the
   round trip over the window, round it up to a whole
   millisecond, and keep it within 1..=1000 (the binary refuses anything
   else). Commit the samples beside the patch, so the figure can be checked.
6. Run `scripts/post-deploy/peer-mesh.sh` (PROJECT, ENVIRONMENT=dev,
   NODES="newyork-1:us-east4-a:10.67.0.10 chicago-1:us-central1-a:10.68.0.10").
   It fails on the first of these:
   - a group running other than one machine, or a machine not holding its
     front address;
   - a node with no peer_mesh body, with nothing sent, received or applied,
     or with any refusal;
   - no measured clock, or no positive `qip_edge_peer_round_trip_ms`;
   - plaintext to the peer's TLS port answered with anything but nothing or
     a TLS alert.

What the committed configuration cannot show, and why. The deployed node's
simulated venue holds no book: nothing in production seeds it (no caller of
`SimulatedGateway::seed_touch` or `tape::TapeDriver` outside tests). So the
node publishes no quote and authorises no leg, and no epoch is originated,
reserved or fired, whatever the clock bound. qip-edge-node
`on_the_committed_configuration_two_linked_nodes_exchange_and_measure_but_originate_no_epoch`
is the evidence. The check script prints `cycles_originated`, `reservations`,
`fires`, `declines`, `fills` and `unwinds` without judging them. They become
checks only once a market source seeds the simulated venue and step 5 has
written the bound.

The NCC hub stays unapplied (no cited monthly price, ADR 0710 d2, ADR 0711
d1-d3), so `l6-ncc-hubs-parked.patch` is not in this order and
`gcp_placement.rs` does not move.

## Workflow patches, as one checked sequence (decision 33.316)

Every pending release patch that changes a file under `.github/workflows/`,
in the order the release step applies them. Each guard job a workflow refused
to agents runs is pinned at `scripts/agent-guard-pins/<workflow>.txt`, and its
workflow-level `env:` at `<workflow>.env.txt` (decision 33.309, as amended).
A patch that changes a pinned job carries the matching pin hunk. Lane B79
added those hunks to five patches on 2026-12-11: CICD-9066, FINOPS-8040,
GCP-9120, SEC-9122 and SEC-10053. Each changed only by its pin hunk.

qip-acceptance `every_workflow_patch_in_the_release_sequence_keeps_the_pins_true`
and its node twin read the list between the markers below. They apply it in
order on a scratch copy of the tree and, after each patch, hold every refused
workflow to its pins. Each line is a path from the repository root. A patch
that touches `.github/workflows/` and is not on this list is not part of the
release step.

<!-- workflow-sequence:start -->
docs/blueprint/lanes/wave1204-B12-R12-CICD-9066-protected.patch
docs/blueprint/lanes/wave1204-B20-R12-CICD-9082-protected.patch
docs/blueprint/lanes/wave1204-B20-R12-CICD-9097-protected.patch
docs/blueprint/lanes/wave1204-B131-R12-CICD-9098-locked-everywhere.patch
docs/blueprint/lanes/wave1204-B131-R12-CICD-9098-sandbox-manifest-path.patch
docs/blueprint/lanes/l6-cicd-9083-lane-manifest.patch
docs/blueprint/lanes/wave1204-B20-R12-CICD-9103-protected.patch
docs/blueprint/lanes/wave1204-B12-R12-FINOPS-8040-protected.patch
docs/blueprint/lanes/wave1204-B11-R12-GCP-9120-protected.patch
docs/blueprint/lanes/l6-sec-10053-kms-split-protected.patch
docs/blueprint/lanes/t5-04-R12-REASON-7203.patch
docs/blueprint/lanes/l6-sec-9068-credential-workflows-protected.patch
docs/blueprint/lanes/l6-cicd-9072-role-model-trailers-protected.patch
docs/blueprint/lanes/wave1204-B10-SEC-9122-protected.patch
docs/blueprint/lanes/wave1204-B20-R12-MODEL-10084-protected.patch
docs/blueprint/lanes/wave1204-B133-R12-REASON-7203-reflex-path-protected.patch
docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch
docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-bake-protected.patch
docs/blueprint/lanes/wave1204-B133-R12-OBS-9146-broker-bake-envoy-protected.patch
docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-infra-owner-supplied-protected.patch
docs/blueprint/lanes/wave1204-B132-R12-ARCH-9071-agent-boundary-selfcheck-protected.patch
docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-and-sbom.patch
docs/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-seed-list-protected.patch
docs/blueprint/lanes/wave1204-B80-R12-SEC-10157-protected.patch
docs/blueprint/lanes/wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch
docs/blueprint/lanes/wave1204-B83-R12-RISK-4101-build-set-protected.patch
docs/blueprint/lanes/wave1204-B131-R12-CICD-9112-negative-control.patch
docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-refuse-runner-build.patch
docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-base-registry-substitution.patch
docs/blueprint/lanes/wave1204-B131-R12-CICD-8030-apps-placeholder-gate.patch
docs/blueprint/lanes/cicd-9107-protected.patch
<!-- workflow-sequence:end -->

Left off the list, from the 2026-12-11 sweep of every patch in
`docs/blueprint/lanes/` that touches `.github/workflows/`. Each is named
without its `.patch` suffix, so that no test reading this file for release
patches takes it for one:

- Already in the tree (each applies in reverse): `cicd-9106-protected`,
  `l6-cicd-10203-sha-pins`, `l6-sec-10157-protected`,
  `l9-P1`, `l9-P5`, `l9-P6` and `l9-P7`.
- Applying neither forward nor in reverse, and named by no decision above:
  `L02-owner-patch-2026-10-19`, `l1-commerce-breadth-plan-dev`,
  `l6-cicd-7116-7119-protected`, `l6-cicd-9066-protected`,
  `l6-gcp-9120-protected`, `l6-res-9177-secondary-registry`,
  `l9-CICD-8032` and `l9-CICD-9095`. These are superseded
  history. The same work is in the tree or in a `wave1204-` patch on the list.
- `l9-CICD-10117` (decision 33.48) does not apply. Its two
  `.github/reproducibility/` files are already in the tree, and its
  `deploy.yml` hunk fails at :935. It needs its lane to say whether it has
  landed. Until then it is not on the list.
- `cicd-9107-protected` was here until it was rewritten to the 2026-11-29
  ruling (decision 18's R12-CICD-9107 entry); it is now the last line of the
  list above, and changes no pinned job.

Two findings from applying the list that are not about pins. Both are
reported to the orchestrator:

- After CICD-9103, `plan.yml` requests an OIDC token. Decision 33.319 puts
  it on `dispatch_refused_for_agents` with no exemption, as `drift.yml` is.
  The SEC-9068 patch carries the policy line, `plan.yml`'s guard step before
  anything authenticates, and its job pin. So SEC-9068 now applies after
  CICD-9103.
- After `l6-cicd-9083-lane-manifest`, `lane_manifest.trailer_required_after`
  is its owner-fill placeholder. Decision 33.320: it is filled at apply,
  below, and the sequence tests assert the placeholder is there and then
  write a fixed past instant in their scratch copy, so the lane-trailer
  test runs on the applied list.

### The lane manifest and the trailer instant, at apply (decision 33.320)

The CICD-9083 patch (`l6-cicd-9083-lane-manifest`, decision 33.56) points
`scripts/agent-policy.json`'s `lane_manifest.path` at
`scripts/lanes/round-wave1204.json` and ships
`REPLACE-WITH-THE-INSTANT-OF-THE-APPLY-COMMIT` as `trailer_required_after`.
Neither is in the patch, because neither can be known before the apply
commit. **The owner applying the release step** does both, in the apply
commit, from a clone with its whole history:

Decision 33.328 makes this one command, so the instant cannot be forgotten,
written before the manifest exists, or written in the future:

```
node scripts/lanes/generate-round.mjs --apply --round wave1204 \
  --orchestrator claude/wave1204-integration-1796940926
```

It writes `scripts/lanes/round-wave1204.json`, points `lane_manifest.path`
at it, and writes the run's own instant (ISO 8601 UTC) as
`trailer_required_after`. It refuses and writes nothing if the manifest does
not validate. If the running round has moved on, name it and its integration
branch instead. Tell every lane the trailer is required before running it,
because from that instant every agent commit names its lane.

`agent-lanes.test.mjs`'s "the committed lane manifest names every lane that
merged since the previous manifest" refuses a manifest missing a lane that
merged. `agent-guard.test.mjs`'s "the committed policy turns the lane
trailer on" refuses the placeholder, a null and a future instant.
`round-wave1031.json` is kept only as a test fixture, at
`scripts/lanes/fixtures/round-wave1031.json`.

### The pipeline identities, first among the identity changes (decision 33.321)

The pipeline's pool admitted any branch of this repository, and its members
were keyed on the token's `workflow` claim, which is the file's `name:` line.
So a branch push of a new file declaring `name: infra` and `id-token: write`
minted `qip-infra-<env>` (secretmanager.admin, projectIamAdmin) with no guard
step. And `qip-plan-<env>` was bound to the whole repository and reads the
state bucket. `infrastructure/terraform/modules/cicd` (in the tree, not a
patch) now keys every `workloadIdentityUser` member on
`attribute.workflow_file`. The provider maps that only from a
`job_workflow_ref` naming this repository's bound file at
`refs/heads/main`, and the `workflow` claim is not mapped at all.

**Apply `modules/cicd` first among the identity changes** (the 33.321 line
at the top of the protected changes): `infra.yml` up for dev, then test, then
stage, each its own apply. That comes before 33.52 (CICD-9066), 33.63
(CICD-9103), 33.292 (SEC-9068), 33.264 (SEC-10002) and 33.271 (SEC-9122).
**The exposure stands in each environment until its own apply.** Nothing
committed closes it before then. After it, `infra.yml`,
`drift.yml`, `fleet.yml`, `image.yml`, `deploy.yml` and `vendor.yml`
authenticate only when run from `main`. A dispatch from another branch fails
to authenticate, and that is the intended change. `plan.yml` (CICD-9103) is
`workflow_dispatch` from `main` with the branch to plan as its input. Before
it authenticates, it refuses an agent actor, a run from any other ref, and a
branch any of whose commits since it left `main` carries an agent marker.

**The residual, stated plainly.** `plan.yml` runs `terraform plan` on the
branch's code under `qip-plan-<env>`, which reads the state bucket, and state
holds values Terraform generated. The only gate on whose code that is, is the
agent markers on the branch's commits. A person-authored commit plans with
state read. An agent that commits as its person carries no marker and is not
seen. Dispatching `plan.yml` therefore means trusting every commit on the
named branch as much as a person's own. No ADR draft covers decision 33.321,
so this paragraph and `plan.yml`'s header are where the residual is written.

Held by qip-acceptance `workload_identity`'s
`no_impersonation_member_is_keyed_on_a_workflow_name_the_repository_or_another_ref`
and `modules/cicd/tests/workflow-file-binding.tftest.hcl`.

### The deep brain's factory plan in dev (R12-EXEC-5081, decisions 33.111, 33.112, 33.317)

`wave1204-B79-R12-EXEC-5081-dev-mount-protected.patch` does three things:
1. Moves dev's `deepbrain_breadth_plan_file` to
   `data/breadth/dev-commerce-and-factory-paper.json`.
2. Moves the deep brain's mount in `infrastructure/gitops/envs/dev/deepbrain.yaml`
   to `/etc/qip/7ae9c3c4a7f5a7df/`, the directory that file's bytes hash to
   (ADR 0245).
3. Accepts lane B82's market-reference ADR, with its status line and index row.

**The ADR's number is assigned here, at the release step, under decision
33.287.** The patch writes `NNNN` in the ADR's file name, heading and index
row. The owner replaces it with the next number after main's highest when the
patch is applied, in the order the drafts were written. A lane does not write
it, and `the_factory_mount_patch_carries_the_adr_placeholder_not_a_number`
fails if the patch carries a number.

On a cold start the factory is deferred, not refused (33.317), and the deep
brain's health body names it `deferred`, `installed` or `refused`.
`the_factory_mount_patch_moves_dev_to_the_factory_plan_at_its_hash` holds the
path and the mount together.

## R12-CAPITAL-4086: qip-api reads qip-ledgerd (decision 33.342)

Folded in from `wave1204-B23-R12-CAPITAL-4086-release-step.md` (lane B23, 0fc2148).

Rows: R12-CAPITAL-4086 and R12-CAPITAL-4087 (decision 33.35, reshaped by 33.342).

### Preconditions

All three must already be true. Each is its own release act.

- **The CA Service pool is applied (SEC-10054).** Its certificates are the
  bytes this step hashes and seeds. Without them, the roots directory has
  nothing to be named by.
- **qip-ledgerd is deployed (33.17).** Apply
  `wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch` and deploy the
  ledger, with qip-api's name in `QIP_LEDGER_ADMITTED_PEERS` (`fabric.tf`
  `ledger_admitted_peers`, which already names it). R12-LEDGER-10041,
  R12-ARCH-7135 and R12-FABRIC-9182 are the rows that make that possible.
- **The ledger half of R12-LEDGER-10185 is already in the tree.** The
  custody-halt outbox routes are in qip-ledgerd's `store.rs` and
  `read_api.rs`, so no patch remains to apply for them. The lane file
  `wave1204-B23-R12-LEDGER-10185-ledgerd-custody-halt-outbox` (a `.patch`)
  is history: it applies neither forward nor in reverse, and applying it
  is not a release act. qip-api pulls the custody-halt outbox over this
  same link before every cycle, so the ledger deployed under 33.17 must be
  built from a revision that carries those routes.

### The workflow change that lands with the flip

`.github/workflows/infra.yml`'s seed step keeps three lists: `generated`,
`owner_supplied` and `committed`. `qip-acceptance`'s gitops suite refuses a
RunService that references a slot on none of them. With the flip applied,
dev's `api.yaml` references `qip-ledger-trust-roots-dev`, so the suite would
fail. This lane proved it, running the suite on a scratch tree with the
patches applied. The slot belongs on `owner_supplied`, the list the seed
step reports and never writes: a person writes it in step 4, from the
applied pool. It is not `generated` (its value is not random) and not
`committed` (no file in the repository holds it). That one-word workflow
edit is written as
`docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-infra-owner-supplied-protected.patch`,
with the matching hunk in `scripts/agent-guard-pins/infra.yml.txt` because
the seed step sits inside the pinned `terraform` job. It is the last entry
of the workflow sequence below, and it is applied in step 3 beside the flip.
Applied without the flip it is harmless: the seed step skips an owner slot
whose secret does not exist, and the secret exists only while
`api_reads_ledger` is on.

### Steps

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

3. **Apply the filled patch and the seed-list patch.** `git apply /tmp/ledger-reads.patch`,
   then `git apply docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-infra-owner-supplied-protected.patch`
   (it puts `qip-ledger-trust-roots` on `owner_supplied`). The flip sets
   three things:
   - dev's `api_reads_ledger = true`;
   - dev's `permitted_paths` `application-identity -> ledger` (`read`, port
     8090);
   - `infrastructure/gitops/envs/dev/api.yaml`: `QIP_LEDGERD_URL`,
     `QIP_TLS_MODE=cas`, the three `QIP_CAS_*` settings,
     `QIP_TLS_TRUST_ROOTS_PATH` and its volume.

   With them, a person applies
   `docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-custody-halt-series-qip-api.patch`.
   It changes `apps/qip-api/src`, which no agent role edits (33.333), so it
   is applied here and not by a lane. It records the two
   `qip_api_custody_halts_*` series step 6 reads. The qip-api image that
   step 5's promotion ships must be built from a tree with this patch in
   it, or step 6 finds neither series.

   Also apply
   `docs/blueprint/lanes/wave1204-B136-R12-LEDGER-5022-custody-halt-no-mesh-apps.patch`
   after the ORCH `-keyed-mesh`, `-custody-halt-ack` and B23 custody-halt
   patches. R12-LEDGER-5022 adds the no-mesh carrier: `halt_intake::carry_to_centre`
   and `Platform::apply_custody_halt` pull qip-ledgerd's custody-halt outbox
   on a `/cycle` that serves no mesh (decision 33.351), apply an accepted halt
   to the centre's own kill-switch scope for the one cell it names, record
   both `qip_api_custody_halts_pulled_total` and
   `qip_api_custody_halts_acknowledged_total`, and acknowledge nothing to the
   ledger (decision 33.343). The patch applies alone to the current tree and
   after the ORCH patches; its qip-api test passes on the patched tree, the
   `api_boundary` reviews name both `apply_custody_halt` and `carry_to_centre`,
   and `release_step_series` admits the two series on dev. The qip-api image
   step 5 ships must be built from a tree with this patch in it too.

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
   `ledger obligations` problem in the cycle's record. That problem is
   where a failed read of the ledger's obligations is reported.

   **The custody-halt pull runs without a mesh (R12-LEDGER-5022).** The
   qip-api image step 5's promotion ships must be built from a tree with
   `wave1204-B136-R12-LEDGER-5022-custody-halt-no-mesh-apps.patch` in it.
   On dev, `api.yaml` sets no `QIP_MESH_CELLS` (decision 33.351), so each
   `/cycle` calls `halt_intake::carry_to_centre`: it reads qip-ledgerd's
   custody-halt outbox over the ledger link, applies each accepted halt to
   the centre's own kill-switch scope for the one cell it names, and
   acknowledges nothing, because only a cell's own delta can say it halted
   (decision 33.343). On every pull that read the outbox it records
   `qip_api_custody_halts_pulled_total`, and it records
   `qip_api_custody_halts_acknowledged_total` only for a halt a cell's own
   delta confirmed.

   Run, from a machine that can reach the service's internal ingress, as a
   person holding `roles/run.invoker` on the service:

   ```
   API_URL=https://qip-dev-api-101249892564.us-east4.run.app \
   PROJECT=algorik-qip-dev ENVIRONMENT=dev REQUIRE=1 \
   scripts/post-deploy/custody-halt.sh
   ```

   The script reads `/api/v1/metrics` with a Monitor token and never prints a
   token. It proves: a request with no bearer token is refused (401); a
   Monitor token is answered 200; both `qip_api_custody_halts_pulled_total`
   and `qip_api_custody_halts_acknowledged_total` are on the scrape after the
   first cycle; and the acknowledged count does not exceed the pulled one.
   Either series absent is reported UNMEASURED, exit 0, and exit 1 under
   `REQUIRE=1`.

   Do not read the ledger's own custody-halt age gauge, at this release
   or later. Nothing on the committed deployment can scrape it:
   - qip-ledgerd serves `/metrics` only behind its mutual-TLS listener;
   - `fabric.tf` admits qip-api's certificate name alone;
   - `modules/ledgerd` runs no Ops Agent receiver;
   - `workload_metrics_exist` is false.

   The two qip-api series above are the custody-halt check on the committed
   configuration.

### Cost

Within the ledgerd line of 33.17/33.35: one private DNS zone, one secret,
and one small configuration object. No new machine.

### Paper boundary

Unchanged. The link reads balances and the custody-halt outbox, and writes
one acknowledgement. A custody halt can only stop a cell. The Terraform
live-value refusal, `AutonomyLevel::deployable` in the three roots, and the
Cell and `Determinism::Required` types are untouched.

## R12-SEC-10013: the crawler egress probe (decision 33.352)

Folded in from `wave1204-B23-R12-SEC-10013-release-step.md` (lane B23,
d861e3d).

Rows: R12-SEC-10013.

The crawler half of the egress control has no planned connectivity test.
The root's tests take their source from a module output, and a Cloud Run
revision is not one: the manifests own the services and Config Connector
names the revisions. So the probe is a script a person runs after the
apply. `scripts/probe-crawler-egress.sh` does the following:
- it reads every RunService that carries the `qip-egress` sidecar from
  `infrastructure/gitops/envs/<env>/` (today `qip-dev-api` and
  `qip-dev-deepbrain`);
- it asks each live service for its latest ready revision;
- from each revision it creates two Network Intelligence Center tests:
  Google APIs on 443, expected `REACHABLE`, and the forbidden address on
  443, expected `UNREACHABLE`;
- it exits 1 on any other answer, `AMBIGUOUS` and `UNDETERMINED` included.

Its destinations come from the root output `crawler_egress_probe`, read off
the same locals the planned tests use.

### Preconditions

- **The Network Management API is on in the project.** The root enables
  `networkmanagement.googleapis.com` in every environment
  (`module "services"`, `enable_connectivity_tests = true`), so the
  environment's apply in the steps below turns it on. No one enables it by
  hand.
- **The person running it can create and read the tests:**
  `roles/networkmanagement.admin` on the project, and `roles/run.viewer` to
  read the revisions.
- **The crawlers are serving.** The fleet root, the platform root and the
  Envoy sidecar are applied and promoted, as `infrastructure/CLAUDE.md`
  orders it: `up`, then CI green, then `deploy.yml`, then `apps`. The
  script refuses a service with no ready revision before it creates
  anything.

### Steps

1. Apply `infrastructure/fleet` (owner apply, after a reviewed plan), then
   read both of its egress probes' results. Record the run URL.
2. Run `infra.yml` `up`, `deploy.yml` and `apps` for dev. Record each run
   URL.
3. From a checkout at the deployed commit:

   ```
   terraform -chdir=infrastructure/terraform output -json crawler_egress_probe \
     > /tmp/crawler-egress-probe.json
   scripts/probe-crawler-egress.sh dev /tmp/crawler-egress-probe.json
   ```

   Commit its output with the run URLs. Each `<service>-to-internet-<run>`
   line reading `expected=UNREACHABLE result=UNREACHABLE` is the record of
   the refused direct route.
4. From the same window, commit one allowed and one refused firewall log
   entry for a crawler. Every zone egress rule writes
   `INCLUDE_ALL_METADATA`.

The script refuses prod. A person runs that check there by hand, if ever.

### Cost (decision 33.352)

The ceiling is **USD 5 a month in dev**.
- Each run creates two tests per `qip-egress` service: four a run today.
- At Google's list price of USD 0.15 per test run (read 2026-12-13), after
  the small monthly free allowance, a run costs at most USD 0.60.
- The ceiling admits about eight runs a month. The probe runs once per
  release in dev.
- Re-read the price before raising the ceiling.

### Paper boundary

Unchanged. The probe reads paths and creates analysis records, and nothing
else. The Terraform live-value refusal, `AutonomyLevel::deployable` in the
three roots, and the Cell and `Determinism::Required` types are untouched.

## Lane B133: the registry caller, the ledger metrics listener, the reflex publish path

Order inside the release step (each `git apply --check` passed on the tree the
lane left; each is proven by the tests the lane JSON names):

- `wave1204-B133-R12-DATA-8014-manifest-registry-caller-apps.patch`: the deep
  brain keeps accepted manifests in the Spanner registry when
  `QIP_MANIFEST_SPANNER_{PROJECT,INSTANCE,DATABASE}` are named, and
  `qip source-manifest round-trip` is the post-deploy proof (register one
  `qip-post-deploy-probe` manifest and read it back through the deployed
  table and identity; it covers the adapter path, not an ingested manifest).
  Now in the tree (2026-12-23) together with the scout-bucket reader and its
  `qip source-manifest round-trip` command; no apply step. Apply the registry
  environment patch with the dev `enable_spanner` hunk; then set the three
  variables on the deep brain. Delete the three `READ_BUT_NOT_SET` entries
  for them in `manifest_wiring.rs` in the same change that sets them.
- `wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch`: the
  ledger's loopback `/metrics` listener the startup template's Ops Agent
  receiver scrapes. Now in the tree (2026-12-23); no apply step. Bake the
  ledgerd image with it.
- `wave1204-B133-R12-REASON-7203-reflex-path-protected.patch`: on the workflow
  sequence above, after the MODEL-10084 patch (it edits the workflow and its
  pin). A reflex package is reviewed at `data/reflex-packages/<name>.json`,
  which a person commits; no agent writes `data/**`.
## R12-FABRIC-10077: the keyed mesh spine (decision 33.343, item 14)

Lane B130. Rows: R12-FABRIC-10077. Nothing here is applied; `execution_nodes_enabled`
stays false until the owner flips it in the same release.

### Preconditions

- The three apps patches are applied, in this order (see
  `wave1204-ORCH-R12-FABRIC-10077-patches.md`): `-keyed-mesh`, `-custody-halt-ack`,
  `-node-cloud-run-link`.
- The dev chain is applied through the broker's Reflex interface:
  `node-enable-newyork-1-protected.patch`, `wave1204-B82-R12-EXEC-5075-protected.patch`,
  the B23 event-fabric-broker, fabric-token and broker-reflex-access patches.
  The release patch sets the keyed spine only where `execution_nodes_enabled`
  is true, so it follows `node-enable`.
- ADR 0757 is accepted: apply
  `wave1204-B130-R12-FABRIC-10077-adr-0757-accept-protected.patch` (decision
  33.410). It and the ADR 0759 acceptance patch each carry one line of context
  in the index, so they apply in either order;
  `release_step_patches::the_two_adr_acceptance_patches_apply_in_either_order`
  holds that.
- `wave1204-B23-R12-CAPITAL-4086-infra-owner-supplied-protected.patch` is
  applied first. The seed-list hunks of this release (`infra.yml` and its guard
  pin) are their own patch, `wave1204-B130-R12-FABRIC-10077-keyed-spine-seed-list-protected.patch`,
  on the workflow sequence above after that one, because they extend the
  `owner_supplied` line it writes and two patches editing one line cannot both
  be undone in any other order. Apply it before the release patch. The
  CAPITAL-4086 `ledger-reads` flip does not conflict with the release patch:
  its `api.yaml` env entries sit above the block that flip edits, and
  `git apply --check` of the flip passes on the result.

### Steps

1. Generate each served cell's token and its hash line, one cell at a time,
   where the token will be written to its secret and nowhere else:

   ```
   scripts/mesh-token-generate.sh newyork-1 /dev/shm/mesh-token-newyork-1 >> /dev/shm/mesh-token-hashes
   ```

   It prints only `<cell> <sha256>`. The token file is mode 0600 and is never
   overwritten.
2. After `infra.yml up` has created the secrets, write each token as the first
   version of `qip-mesh-token-<cell>-dev` (`gcloud secrets versions add ...
   --data-file=/dev/shm/mesh-token-<cell>`) and the accumulated hash file as the
   first version of `qip-mesh-token-hashes-dev`; shred the token files. The hash
   file holds exactly the served cells, one line each.
3. Apply `wave1204-B130-R12-FABRIC-10077-keyed-spine-seed-list-protected.patch` and then
   `docs/blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-release-protected.patch`.
   It sets, together: qip-api's `QIP_MESH_SERVE=keyed`, `QIP_MESH_CELLS` (dev's
   declared nodes), `QIP_MESH_TOKEN_HASHES_FILE` and its Secret Manager mount,
   `min = max = 1` in dev's manifest (the API is one instance while it serves
   the spine), each node's account as a `run.invoker` of the API, the
   `qip-mesh-token-hashes` seed-list entry (`infra.yml` and its guard pin), and,
   on the execution node, the https centre URL (`QIP_MESH_PEER`), the token
   fetched to tmpfs (`QIP_MESH_TOKEN_FILE`) and the already-written
   `QIP_GOOGLE_TLS_ROOTS_PATH`. It also retires the
   `THE_KEYED_SPINE_AWAITS_ITS_RELEASE` allowlist rows in `manifest_wiring.rs`
   and replaces `the_centre_declares_no_mesh_listener_because_cloud_run_publishes_one_port`,
   whose premise (one listener per cell) the decision removes, with a stricter
   keyed-only guard. The manifest and `execution_nodes_enabled` must land in
   one commit: a manifest without the hash secret cannot start its revision.
4. Show the dev plan with `execution_nodes_enabled` false, then true, and read
   both before any apply.

### Post-deploy check (33.343's release proof)

`scripts/post-deploy/mesh-spine.sh`: `node` (200 with and 403 without an ID
token, a wrong token refused, another cell's token refused when a second cell
is served, the run.app chain at the pinned roots), `project` (min = max = 1),
and `watch`, which fails only on the uplink (the cell's delivered deltas rise
over a closed circuit) and reports the downlink SKIPPED unless a grant or
policy frame was verified in the window: dev runs no policy publisher
(`QIP_ARBITRAGE_POLICY_PATH` is unset), so the downlink is not claimed there
(decision 33.410). Read-only. The halt's confirmation within one cycle plus one second is
not covered by it: engaging a halt is mutating, and it stays with the
custody-halt drill.

### Paper boundary

Untouched. The patch changes how the spine is addressed and authenticated; grants,
policy, halts and hedges are still accepted only by the cell's own `verify_with`.

## R12-LEDGER-5010: the operator funding route (lane B25)

`Platform::fund_user` had no caller outside tests, so the mandate
subscription it queues for the ledger (ADR 0153 decision 4) was a producer
nothing ran. The kernel now has `Platform::fund_user_as`, which an operator's
authority reaches and which journals the authorising person
(`FundingAuthorisedEntry`). The route that calls it changes
`apps/qip-api/src`, which no agent role edits (33.333), so a person applies
`docs/blueprint/lanes/wave1204-B25-R12-LEDGER-5010-operator-funding-route-qip-api.patch`.
It adds `POST /ledger/users/:user/funding`, an attested capital-class act (the
same ADR 0120 key as the capital grant), refused for a bearer token alone. It
also raises the two route-guard counts in `tests/api.rs` that name the
attested routes (2 to 3) and gives the funding route its call in
`OPERATOR_CALLS`.

- Order: independent of every other patch in this register. It edits
  `routes.rs`, `ledger_views.rs`, `tests/api.rs` and `tests/mesh.rs` only.
- The route is useful once step "Operator key enrolment" above has run. Until
  then it refuses, as every attested route does.
- Not built: a transfer between books, venues or regions. Nothing in the tree
  observes one (`qip-capital-fabric` has no execution engine, ADR 0021), so
  the ledger has no transfer to book. See lane B25's `decisions_proposed`.

## R12-LEDGER-8141: signed ledger exports to the locked bucket (lane B27)

`docs/blueprint/lanes/wave1204-B27-R12-LEDGER-8141-export-job.patch` changes
`backend/crates/apps/qip-ledgerd/src` (decision 33.333 leaves an app's source to
a patch): a new `export.rs` (the job, the signed manifest, `replay_balances`),
the `QIP_LEDGER_EXPORT_BUCKET` / `QIP_LEDGER_EXPORT_KEY_FILE` /
`QIP_LEDGER_EXPORT_INTERVAL_SECS` settings, the loop started beside the
consumers, and its tests in `tests/store.rs` and `config.rs`. Proven in a
scratch worktree: `git apply --check` exits 0 on this branch, and
`cargo test -p qip-ledgerd --no-fail-fast` passes with it applied.

Updated 2026-12-26: the export job walks the sharded watermark index
(`LedgerStore::watermark_chain`), refuses a broken chain or a replaced
watermark history, holds the export's watermark to the chain head, and records
the head watermark's signature in the manifest; the mutation-verified tests are
in the patch and `ledger_export_patch`.

Order: it is independent of every protected patch and applies on any tree that
holds `apps/qip-ledgerd`. It does nothing until the deployment sets the three
variables, so it is safe to apply before the ledgerd deploy (33.17/33.169).

In the tree since 2026-12-26 (no step): `infrastructure/terraform/ledger_exports.tf`
declares the retention-locked export bucket (seven years, locked, owned by the
ledger, not a prefix of the evidence bucket), the `ledger_exports` key and the
ledger account's `objectCreator` on that bucket and no more;
`modules/ledgerd` writes `QIP_LEDGER_EXPORT_BUCKET` and
`QIP_LEDGER_EXPORT_KEY_FILE` and fetches the key to `/etc/qip/export-key`
(mode 0400, refusing to start without it); the secret
`qip-ledger-export-key-<environment>` exists only while `var.ledgerd` declares
a ledger. Terraform harnesses pass (fmt/validate 0; `modules/ledgerd` 28;
`tests/ledgerd-start.tftest.hcl` 3).

Acts that remain for the release step, none of them in this patch:

1. Apply the updated `wave1204-B27-R12-LEDGER-8141-export-job.patch`
   (decision 33.333).
2. Write the first version of Secret Manager secret
   `qip-ledger-export-key-dev` (a person; the startup script refuses to start
   without it).
3. Deploy qip-ledgerd with a declared ledger, which creates the bucket and key
   in Terraform; the module's startup writes the three variables.

Post-deploy check (read-only, runs only against the deployment): list
`ledger-exports/manifest-` in the bucket, fetch the newest manifest and its
body, and verify with the auditor's `replay_balances` under the key that the
body's SHA-256 equals the signed digest and that the replayed balances equal
`GET /api/v1/ledger/trial-balance` read at the chain position the manifest records.

## Lane B132: six rows that a reader refuted (decisions 33.13, 33.143, 33.153, 33.169, 33.174, 33.192)

Everything below is read-only or a patch; no step here applies, deploys or
enables anything. Order within the lane matters in two places, stated.

### R12-ARCH-9071: what stands in for "owner approval on the head SHA"

`l6-arch-9071-protected.patch` is **already applied** (`scripts/agent-policy.json`
lists the four guard suites in `protected_paths.globs`, and
`scripts/agent-guard.test.mjs` holds the list equal to CODEOWNERS). It is not a
release carry and no 33.x list needs it. What is left to carry is
`wave1204-B132-R12-ARCH-9071-agent-boundary-selfcheck-protected.patch`, on the
workflow sequence above: it adds a `workflow_dispatch` trigger and the job
`guard-suite refusal self-check` to `agent-boundary.yml`.

The two things the requirement's check is read from, named exactly:

1. **The review**: an `APPROVED` review by a login with `write`, `maintain` or
   `admin` permission on `droderiquesit/quantum-ai-platform`, whose `commit_id`
   equals the pull request's head SHA, on the pull request that carries a
   change to any of the four guard suites. That is what `agent-guard.mjs`'s
   `approvedByAPerson` counts, and what the boundary job reads.
2. **The run**: the `agent boundary` workflow's run on that pull request, job
   `agent boundary` concluding `success` on the same head SHA, **and** the
   same workflow's job `guard-suite refusal self-check` concluding `success`
   (on that run, or on a `workflow_dispatch` run from the Actions tab). The
   second job is what proves, with no pull request staged, that an unapproved
   agent change to each guard suite is refused: it fails if the policy stops
   protecting any of them.

Release-step acts: apply the patch; dispatch `agent boundary` once and quote
its run URL and the two job conclusions in the row. Nothing else.

### R12-COVERAGE-7149 and R12-COVERAGE-7184: post-deploy checks (decisions 33.192, 33.169)

Run after the node and the ledger machine exist. All read; none writes.

```
node scripts/game-day/node-independence.mjs --node http://127.0.0.1:<health port>
node scripts/game-day/ambient-storm.mjs --deepbrain http://127.0.0.1:<p1> \
  --node http://127.0.0.1:<p2> --ledger http://127.0.0.1:<p3> --window-ms 600000
scripts/post-deploy/verify-node-disk.sh   # PROJECT, REGION, ENVIRONMENT set
```

Each address is loopback: `gcloud run services proxy qip-dev-deepbrain` for the
deep brain; for the node, an SSH port forward through IAP, because the node's
IAP firewall rule (`iap_ssh` in `modules/execution-node/main.tf`) admits tcp:22
only and a tunnel straight to the health port would be refused:
`gcloud compute ssh <node> --tunnel-through-iap -- -L <p>:127.0.0.1:<health port>`
(the health port is `var.health_port`, 8080 by default), then
`--node http://127.0.0.1:<p>`. The ledger machine serves
`/metrics` only behind mutual TLS (ADR 0112), so `--ledger` needs a local
forwarder that presents the workload certificate; until one is committed that
check is the part of R12-COVERAGE-7184 that cannot run. The window must cover
at least one deep-brain sweep (`QIP_CYCLE_INTERVAL_SECONDS`, 300 in dev).

### Patches this lane adds, and where each goes

- `wave1204-B132-R12-FINOPS-8040-image-nvme-test.patch`: a new test file only;
  apply **after** `wave1204-B12-R12-FINOPS-8040-protected.patch`, whose
  `image.yml` change the test reads. Alone on the current tree the test would
  fail, which is why it is a patch and not a commit.
- `wave1204-B132-R12-GCP-8035-prod-regions-protected.patch`: prod tfvars and
  the ADR 0035 status line; apply **after**
  `wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch`, whose
  superseded-in-part lines sit beside the status line it amends; it does not
  apply to the tree before it.
- `wave1204-B132-R12-GCP-8035-prod-guard-protected.patch` (the `infrastructure.rs`
  guard and its `release_step_patches.rs` assertion): apply **after**
  `wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch`, whose guard hunk it
  extends; it does not apply to the tree before it. Apply both GCP-8035 patches
  in one release, after the MESH patch: between them the guard and the tfvars
  disagree.
- `wave1204-B132-adr-specialist-brain-decomposition.md` and
  `wave1204-B132-adr-prod-execution-regions.md`: ADR drafts; the orchestrator
  claims the numbers, then the `docs/adr/README.md` index rows and the status
  lines are the protected part.
- `l6-node-prereqs-protected` (named without its suffix, as the list above does) is obsolete: its hunks (the trust roots,
  `artefact_signing` and `certificate_authority` lines) are already in dev's
  tfvars, and it no longer applies.

## R12-SEC-9131: the folder's egress floor (decision 33.390, lane B134)

Nothing here is applied by a lane. The foundation root is the owner's.

### Preconditions

- `infrastructure/foundation` tests pass at the commit applied:
  `terraform test` there prints `Success! 32 passed, 0 failed` (read this lane).
- `qip-acceptance`'s `egress` suite passes, which holds the foundation's
  GitHub blocks, Google API range and private space equal to the platform's.
- **Both lists, or neither (33.390).** A range the platform permits must sit in
  every environment's `external_egress` *and* in the foundation's
  `hierarchical_firewall_egress_allowed_cidrs`; a range in one list only is
  refused by `a_range_recorded_in_both_lists_is_admitted_and_in_one_list_is_refused`
  and by the real-tree comparison. Today both are empty.

### Order

1. Read the plan: `scripts/bootstrap-foundation.sh <ORG_ID> <BILLING_ACCOUNT_ID> <PREFIX>`
   shows it and stops for approval. Expect three new
   `google_compute_firewall_policy_rule` resources
   (`delegate_egress_to_the_platform_allowlist`, `deny_other_egress_ipv4`,
   `deny_other_egress_ipv6`) and no change to the ingress rules.
2. Apply it as the owner. The caller needs `roles/compute.orgFirewallPolicyAdmin`
   on the folder (and `roles/compute.orgSecurityResourceAdmin` to associate).
3. Run the post-deploy check below.

### Cost (decision 33.390)

The ceiling is **USD 5 a month in dev**. Hierarchical firewall policy rules
carry no per-rule charge that this repository can read; the only spend is
Cloud Logging ingestion of the two deny rules' logs, at the list price of USD
0.50 per GiB after the 50 GiB a month each project ingests free (price read
from memory of Google's list, **not re-read this lane: re-read it before
applying**). A denied flow is a few hundred bytes, the project's own
default-deny already logs the same flows today, and no workload in dev makes
outbound calls outside the allowlist, so the expected volume is far below the
free allowance. Ten GiB of denied-flow logs would cost USD 0 under the
allowance; the USD 5 ceiling is the 10 GiB that would be billed with no
allowance left.

### Post-deploy check (read-only; runs only against the applied folder)

```
POLICY=$(terraform -chdir=infrastructure/foundation output -raw firewall_policy_id)
ORG=$(terraform -chdir=infrastructure/foundation output -raw org_id)
gcloud compute firewall-policies rules list \
  --firewall-policy="$POLICY" --organization="$ORG" \
  --format='value(priority,direction,action,enableLogging)'
```

Expected exactly these rows among the policy's rules: `1100 EGRESS goto_next`,
`2100 EGRESS deny True`, `2101 EGRESS deny True` (beside the ingress rules at
1000, 2000 and 2001). The policy's short name is
`terraform -chdir=infrastructure/foundation output -raw firewall_policy_short_name`.
The folder id for the association is `output -raw folder_id`.

### Paper boundary

Unchanged. The floor only narrows what a project could already reach. The
Terraform live-value refusal, `AutonomyLevel::deployable` in the three roots,
and the Cell and `Determinism::Required` types are untouched.

## R12-SEC-9064: the scout zone's own VPC (decision 33.391, lane B134)

Off in test, stage and prod. The two patches below turn it on in dev, the one
environment applied.

### Order

1. Apply `docs/blueprint/lanes/wave1204-B134-R12-SEC-9064-scout-vpc-protected.patch`
   (`git apply --check` first). It declares the root variable `scout_vpc_enabled`
   (default false) and passes it to `modules/network`. The tree already hands
   `module.network.scout_vpc_id` to `modules/trust-zones`. It touches the root
   `variables.tf` tail and the `module "network"` block only.
2. Apply `docs/blueprint/lanes/wave1204-B134-R12-SEC-9064-scout-vpc-dev-tfvars-protected.patch`
   **after step 1** (it sets the variable step 1 declares; the order is held by
   `release_step_patches::the_dev_tfvars_patch_turns_the_scout_vpc_on_in_dev_alone_and_after_the_root_patch`).
   It appends `scout_vpc_enabled = true` to dev's tfvars. This replaces the
   earlier wording that a person edits the tfvars by hand.
3. Read the plan. Expect, in dev: one network `qip-dev-scout`, one deny-ingress
   firewall, one private DNS zone with two records and one policy association.
   Dev declares no `ingestion-discovery` zone today, so no subnet moves and no
   second Cloud Router appears; both follow when a later change declares the
   zone, and moving an existing subnet replaces it.
4. **Release act (decision 33.412): re-read Google's list prices** for Cloud DNS
   private zones and Cloud Logging before applying. The ADR's figure of about
   USD 1 a month is from memory; the apply waits on that re-read.
5. **Release act: ADR 0762's acceptance.** The drafted ADR is numbered and
   accepted at the release step, not by this lane.

### Cost

About USD 1 a month for dev once step 4's re-read confirms it. See the drafted
ADR's cost section.

### Post-deploy check (read-only; runs only after steps 1 and 2 are applied and
the root apply has run, against project `algorik-qip-dev`)

```
gcloud compute networks describe qip-dev-scout --project=algorik-qip-dev --format='value(name)'
gcloud compute networks peerings list --network=qip-dev-scout --project=algorik-qip-dev
```

The first prints `qip-dev-scout` (the network does not exist before the
patches and the root apply, which is why the check cannot run first; the root
exports no output for it, so the name is the module's `qip-<env>-scout`). The
second prints nothing. Once dev declares an
`ingestion-discovery` zone, `gcloud compute networks subnets list
--project=algorik-qip-dev --filter="name~tz-ingestion-discovery"
--format="value(network)"` must end in `/networks/qip-dev-scout`.

### Paper boundary

Unchanged. A network placement cannot submit an order. The Terraform
live-value refusal, `AutonomyLevel::deployable` in the three roots, and the Cell
and `Determinism::Required` types are untouched.

## Lane B29: the qip-edge-node cell configuration (R12-GOV-6120, R12-EXEC-1067)

Two patches change `apps/qip-edge-node/src`, which no agent role edits
(33.333), so a person applies them here, in this order, from the repository
root:

1. `git apply docs/blueprint/lanes/wave1204-B29-R12-GOV-6120-node-catalogue-authority.patch`
   (decision 33.366). Adds `product_classes`: the class of every instrument in
   `data/datasets/universe.json`, embedded at compile time, and the switch that
   makes the cell refuse an envelope stating no authority bounds. An
   instrument the catalogue does not list is refused under `envelope_product`.
   Then `cargo test -p qip-edge-node --test product_classes`.
2. `git apply docs/blueprint/lanes/wave1204-B29-R12-EXEC-1067-node-arms-book-ownership.patch`
   (decision 33.365). Arms `CellConfig::with_book_ownership_required` in the
   node's cell configuration. Re-cut by lane B83 (round 11) to anchor on lines
   that exist with and without step 1, so it applies alone and after or before
   step 1 and lane B83's two node patches; `release_step_patches`
   `the_book_ownership_arming_patch_applies_alone_and_in_either_order_with_its_neighbours`
   holds that. Then `cargo test -p qip-edge-node --test book_ownership`.

- Order: after the kernel and cell changes lane B29 put in the tree
  (the issuer states the authority block; the cell gate exists), and
  **step 2 after the `qip-api` `pending_policy` producer of the `books` slot
  is applied** (not built: lane B29's remaining item). Armed before that
  producer, the node holds no `books` slot and may only reduce a position, so
  it opens nothing. The release step that applies step 2 without the producer
  has chosen a node that does not open positions.
- Step 1 changes the node's configuration digest (`config_digest`), so a
  session recorded before it is refused by `replay-manifests` as a different
  configuration.
- The catalogue is read from the build, not a mounted path, and the image
  build now carries it: `infrastructure/docker/Dockerfile` (not a protected
  path, so committed directly rather than by patch) copies
  `data/datasets/universe.json` to `/data/datasets/universe.json` in the build
  stage, before `COPY backend/ .`, because the patch's
  `include_str!("../../../../../data/datasets/universe.json")` resolves to `/`
  inside the image, where only `backend/` used to be copied. The earlier note
  here, that the image "must be built from a tree holding" the file, was not
  enough: the tree held it and the build stage still did not. No environment
  variable is added, so `manifest_wiring` needs no exception.
  `qip-acceptance`'s `release_step_patches` test
  `every_include_reaching_outside_backend_has_a_copy_in_the_build_stage` applies
  this patch in a scratch tree and fails if the `COPY` is missing.
- `docs/blueprint/lanes/l1-ledger-5014-chain-opened-wip.patch` is superseded
  (decision 33.364) and is not applied: the lineage walk joins on the order id
  and journal sequence the records already carry.
- The composition root that should call `Platform::declare_treasury` is
  `qip-api` (it owns the `Platform` whose `issue_region_shares` the mesh
  policy producer drives); until it does, the reserve floor is undeclared and
  no liquidity claim is made (decision 33.363). Its patch is not written.

## R12-RISK-4112/4114/4115: operator presence wiring and the spent-nonce journal (lane B25, round 2)

Reader round 74 found qip-api's attested routes (the capital grant, the
redemption notice, the mandate funding) refuse on every committed
configuration: the catalogue gave qip-api none of the four presence settings,
no keys directory existed in the image, and the used-nonce set was in memory
only. Two patches close the code and wiring; the rest are a person's acts.

Apply, in this order, after the funding patch above:

1. `docs/blueprint/lanes/wave1204-B25-R12-LEDGER-5010-operator-funding-route-qip-api.patch`
   (the funding route; the nonce patch is written on top of it).
2. `docs/blueprint/lanes/wave1204-B25-R12-GOV-6125-spent-nonce-journal-qip-api.patch`:
   `Api::attest` journals the spent challenge nonce before the act runs, and
   `main` reads the spent set back and seeds the verifier before serving.
   `apps/qip-api/src`, so a person applies it (33.333).
3. `docs/blueprint/lanes/wave1204-B25-R12-GOV-6125-operator-presence-wiring-protected.patch`:
   `catalogue.tf` renders `QIP_OPERATOR_KEYS_DIR`, `QIP_WEBAUTHN_RP_ID` and
   `QIP_WEBAUTHN_ORIGIN` and mounts the challenge key through `_FILE` from
   the new `qip-operator-challenge-key` slot, all behind
   `operator_presence_enabled` (off everywhere); the Dockerfile bakes
   `infrastructure/operator-keys/`; a new acceptance test holds the wiring and
   the image path; `manifest_wiring.rs` drops three entries and keeps one for
   the challenge key, which its scan cannot see behind a conditional mount.

Release acts that remain a person's and that nothing here can do for them:

- Enrol each operator: commit the hex public key under
  `infrastructure/operator-keys/capital/<subject>` (never a placeholder; a
  directory that enrols nobody stops qip-api).
- Name the relying party and origin: `operator_webauthn_rp_id` and
  `operator_webauthn_origin` in the environment's tfvars (OWNER-FILLS).
- Seed `qip-operator-challenge-key` with one version
  (`openssl rand -hex 32 | gcloud secrets versions add ... --data-file=-`).
- Set `operator_presence_enabled = true` last, in the same change that
  commits the first key, and ship it with a new revision.
- Not run: `terraform fmt -check` and `terraform validate`, because no
  terraform binary exists on the lane's machine. A person runs both before
  applying patch 3.

## Lane B25 round 3: the patch order, and what each one needs (33.333)

Five patches, applied in this order, each `git apply --check` clean on the tree
the ones before it leave:

1. `wave1204-B25-R12-LEDGER-5010-operator-funding-route-qip-api.patch`
2. `wave1204-B25-R12-GOV-6125-spent-nonce-journal-qip-api.patch`: **needs
   patch 1 applied first.** It is written on top of it (the replay test reuses
   the funding route and the `attested_request` helper patch 1 introduces).
3. `wave1204-B25-R12-GOV-6125-operator-presence-wiring-protected.patch`
4. `wave1204-B25-R12-RISK-4116-joint-tail-reserve-roots-apps.patch`: every
   deployed root (`qip-api`, `qip-fastbrain`, `qip-deepbrain`) calls
   `Platform::set_joint_tail_reserve_applied(true)`; a new acceptance test
   refuses a root that builds a platform without it. `qip-cli` is named as a
   local tool and left alone. It only withholds more capital.
5. `wave1204-B25-R12-CAPITAL-9047-declare-treasury-qip-api.patch`: qip-api
   declares the treasury's reserve floor from `QIP_TREASURY_RESERVE_FLOOR`
   (unset declares nothing). The figure is a person's; setting it is a release
   act (a root variable in the catalogue and the tfvars, not written here).
   Written after patch 3: both edit `manifest_wiring.rs`'s allowlist.

Patch 4 and the lane B29 arming patch both touch qip-api's `main.rs`; B29's
is released after these.

## Lane B133: the registry caller, the ledger metrics listener, the reflex publish path

## Lane B133 round 3: the broker's Spanner egress and the fabric log database

- `wave1204-B133-R12-OBS-9146-spanner-egress-protected.patch`: one route
  (`/v1/projects/` on the shared `gcp` listener), its cluster and the root's
  `egress_allowed_upstreams` entry for `spanner.googleapis.com`, with the pins.
  Apply with the quorum chain; independent of the tfvars patch.
- `wave1204-B133-R12-OBS-9146-fabric-log-database-protected.patch`: replaces the
  owner placeholder in dev's `managed_log` block with
  `projects/algorik-qip-dev/instances/qip-dev-global/databases/fabric_log`,
  after the quorum patch and B80's `enable_spanner`. The database itself, the
  broker's `roles/spanner.databaseUser` grant on it and the broker's proxy unit
  are in the tree behind `enable_spanner` and `event_fabric_broker`.
- `wave1204-B133-R12-DATA-8014-manifest-registry-caller-apps.patch`: the deep
  brain keeps accepted manifests in the Spanner registry when
  `QIP_MANIFEST_SPANNER_{PROJECT,INSTANCE,DATABASE}` are named, and
  `qip source-manifest round-trip` is the post-deploy proof (register one
  `qip-post-deploy-probe` manifest and read it back through the deployed
  table and identity; it covers the adapter path, not an ingested manifest).
  Now in the tree (2026-12-23) together with the scout-bucket reader and its
  `qip source-manifest round-trip` command; no apply step. Apply the registry
  environment patch with the dev `enable_spanner` hunk; then set the three
  variables on the deep brain. Delete the three `READ_BUT_NOT_SET` entries
  for them in `manifest_wiring.rs` in the same change that sets them.
- `wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch`: the
  ledger's loopback `/metrics` listener the startup template's Ops Agent
  receiver scrapes. Now in the tree (2026-12-23); no apply step. Bake the
  ledgerd image with it.
- `wave1204-B133-R12-REASON-7203-reflex-path-protected.patch`: on the workflow
  sequence above, after the MODEL-10084 patch (it edits the workflow and its
  pin). A reflex package is reviewed at `data/reflex-packages/<name>.json`,
  which a person commits; no agent writes `data/**`.

## Lane B135: the ledger's start-up settings, Spanner route and boot image (R12-LEDGER-10041, 10163, 10179, 5011, 5013, 5018, 5014)

Order within this lane, and against the other lanes' patches. None of these
applies, deploys or enables anything.

**Already in the tree (no step).** `modules/ledgerd` now writes
`QIP_LEDGER_FABRIC_URL`, `_STREAM`, `_PARTITIONS`, `QIP_LEDGER_FABRIC_TOKEN_FILE`
and `QIP_GCP_ENDPOINT`, starts a one-host Envoy from
`infrastructure/egress/envoy-ledgerd.yaml`, and grants the ledger's account
`secretAccessor` on `qip-fabric-token-ledgerd` and nothing wider. The root
(`fabric.tf`) creates that secret and passes the inputs. It needs a boot image
that carries what `infrastructure/images/ledgerd/` describes, so nothing starts
until step 2 and an apply.

1. **After B28's `wave1204-B28-ledgerd-deploy-image-protected.patch`** (the
   deploy matrix entry, ADR 0010 and the `infrastructure.rs` exclusions) and
   B23's broker bake patch, last on the workflow sequence: `git apply
   docs/blueprint/lanes/wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch`.
   Files it touches, so the orchestrator can order it against lane B131's
   `.github` patches: `.github/workflows/image-ledger.yml` (new),
   `scripts/agent-guard-pins/image-ledger.yml.txt` and
   `scripts/agent-guard-pins/image-ledger.yml.env.txt` (new), and
   `scripts/agent-policy.json` (one line: `image-ledger.yml` joins
   `dispatch_refused_for_agents.workflows`). It does not touch `image.yml` or
   `deploy.yml`. **The patch is written against the tree the workflow sequence leaves**
   (every patch above it in the sequence applied), so it does not apply to a
   bare head: its `agent-policy.json` hunk adds `image-ledger.yml` after
   `image-broker.yml`, which B23's bake patch puts there. Then dispatch
   `image-ledger.yml` for dev; it prints the self-link for `ledgerd.boot_image`.
2. **Dev tfvars**, from the existing chain (node-enable, EXEC-5075, B23 broker,
   B80 ledgerd, B80 enable-spanner): set `ledgerd.boot_image` to that
   self-link. Read the plan.
3. **Release acts that are not patches:** write the first version of Secret
   Manager secret `qip-fabric-token-ledgerd`, and add its sha256 line to the
   broker's `identities` under the ledger's identity (decision 33.331's
   pattern). State the broker's `QIP_EVENT_FABRIC_PARTITIONS` as 1
   (proposed; R12-FABRIC-9182). Write the first version of Secret Manager
   secret `qip-ledger-export-key-dev` (the export signing key,
   R12-LEDGER-8141); the ledger startup script fetches it to
   `/etc/qip/export-key` and refuses to start without it.
4. `git apply docs/blueprint/lanes/wave1204-B135-R12-LEDGER-5014-cli-lineage.patch`
   (decision 33.333: `qip-cli/src`). Independent of every protected patch; it
   adds `qip ledger-lineage` and extends
   `vertical_slice_cell_ledger`'s lineage test. `cargo test -p qip-cli` and
   `cargo test -p qip-acceptance --test vertical_slice_cell_ledger` pass with
   it applied.
5. Superseded, not applied: `l1-ledger-5014-chain-opened-wip.patch` (33.364).

Post-deploy check (existing, read-only): `node scripts/game-day/ledger-spanner-check.mjs
--project <dev> --environment dev --since <instant>` (docs/ops/game-days/ledger-spanner.md).

Terraform harnesses for the ledger machine pass on this tree (2026-12-26):
`terraform fmt -check` and `validate` exit 0; `modules/ledgerd` tests 28
passed; `tests/ledgerd-start.tftest.hcl` 3 passed;
`tests/ledger-spanner.tftest.hcl` 4 passed.

### Lane B135, round 2 (2026-12-19): the lineage producers, the desk-operations stream, the partition count

Register of the three new patches, in the order they apply. None deploys or
enables anything. `git apply --check` was run in a scratch worktree, each in
order, after the lineage patch.

1. `wave1204-B27-R12-LEDGER-8141-export-job.patch` (existing). **Its `lib.rs`
   hunk declares `pub mod export;` and the patch carries no `export.rs`**, so
   `qip-ledgerd` does not compile with it applied alone; lane B27 owns the
   missing file. Step 3 below is cut to apply after it.
2. `wave1204-B135-R12-LEDGER-5014-cli-lineage.patch` (round 1).
3. `wave1204-B135-R12-LEDGER-5014-ledger-export.patch`: `qip-ledgerd
   export-lineage-events --ledger-dir <archive> --out events.json`, over
   `LedgerStore::fill_events`, on a copy of the archive. Files: `qip-ledgerd/src/
   {lineage_export.rs (new), lib.rs, main.rs}`. Its `lib.rs` line sits after
   B27's `pub mod export;`, so it applies only after step 1; without B27 the
   same line goes after `pub mod cycles;`.
4. `wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch`: `qip-edge-node
   journal-export --spool <dir> --out entries.json` (spool opened on a copy,
   refusing two different entries for one sequence), plus
   `vertical_slice_cell_ledger.rs`'s new test that runs real cell -> spool and
   ledger -> both exports -> `qip ledger-lineage` with no hand-built JSON. It
   needs step 3 for the ledger export it calls.
5. `wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch`
   (`infrastructure/terraform/variables.tf` and `fabric.tf`): the flag
   `desk_operations_stream`, false everywhere, which adds the stream in
   `infrastructure/event-fabric/desk-operations.stream.json` and its one
   produce grant for identity `desk-operations`. Applies to the branch head;
   independent of the others. Setting the flag, minting the shipper's token and
   pointing the shipper at the stream (its producer is still hard-wired to
   `reflex-outcomes.local`, `qip-desk-ship`) are separate acts, not built here.
6. `wave1204-B135-R12-LEDGER-5011-ledgerd-account-id-protected.patch`
   (round 7, 33.448 leftover): drops the unused `account_id` attribute from
   the root `ledgerd` object and rewrites the one sentence that named it.
   Applies after B80's enable-spanner patch and the 5018 desk-operations
   patch, whose hunk is at the end of the file; no environment tfvars sets
   the attribute. Proof:
   `release_step_patches::the_ledgerd_account_id_patch_applies_after_the_ledger_patches_and_removes_only_that_attribute`.

Not a patch: the broker now writes `QIP_EVENT_FABRIC_PARTITIONS`, taken with the
ledger's count from the catalogue's per-stream `partitions` (all four streams
declare 1).

## R12-SEC-9078: the model gateway service (decision 33.270, lane B83)

Nothing here is applied, built or deployed by a lane. It is the person's
sequence, and each step is theirs.

1. **Number the ADR.** `docs/blueprint/lanes/wave1204-B83-adr-model-gateway-service.md`
   is unnumbered; the orchestrator claims its number in the shared index
   first (33.287).
2. **Build and push the gateway image, pinned by digest.**
   `podman build -f infrastructure/fleet/gateway/Dockerfile -t fleet-gateway scripts/`,
   push to the fleet repository (`fleet`, immutable tags), and read the digest
   the registry reports. A tag is never the reference.
3. **Apply the fleet root with the plan shown.** Set `gateway_image` to that
   digest and `gateway_enabled = true` in the fleet root's variables, then
   `terraform plan` and show it. The plan must add `fleet-gateway`, its
   `roles/aiplatform.user` binding, the Cloud Run service, the worker's
   `roles/run.invoker` on that service, and the private `run.app.` zone, and
   it must **remove** the worker's `roles/aiplatform.user`. A plan that does
   not remove it is not this change. `worker_may_call_models = false` remains
   the harder stop.
4. **Run one packet** with the gateway enabled (the Job now carries
   `FLEET_MODEL_GATEWAY_URL`), at the ceilings ADR 0102 states.
5. **Run the post-deploy check.**
   `PROJECT=<project> REGION=<region> scripts/post-deploy/model-gateway.sh`.
   Read-only: it reads the gateway's audit log for a forwarded 200, the two
   connectivity tests, and the project IAM policy for who holds
   `roles/aiplatform.user`. `qip-acceptance`'s `post_deploy_scripts` suite pins
   what it reads.

Cost ceiling (33.270): inside ADR 0102's USD 5/day non-model reserve
(USD 150/month); the gateway scales to zero with no minimum instances. To be
priced in the deploy brief.

### R12-RISK-4103: the deep brain's ambient door (decision 33.406)

`docs/blueprint/lanes/wave1204-B83-R12-RISK-4103-deepbrain-ambient-inputs.patch`
changes `backend/crates/apps/qip-deepbrain/src/ambient_agency.rs` and its
test `tests/ambient_agency.rs` (33.333): the door opens on
`IntakeConfig::committed`, logs each absent input at start-up, keeps the lines
(`AmbientAgency::startup_notices`) and a test asserts them. **After this patch the production door
writes no draft** (decision 33.425): no producer computes externality, so
`AmbientAgency::over_with` reads it at its restrictive value and withholds every
draft (as does the tree today: the door is held shut in `qip-agency`); its
notice says HELD SHUT. `over_with_externality` is a construction-time seam for
a producer, beside `AmbientIntake::attach_externality` (decision 33.437), which
the tree's own tests use. Apply with `git apply` after `git apply --check`. Re-cut
on integration `bcb6dc24c` after 33.437 changed the test file; proven there
with `cargo test -p qip-deepbrain --lib --test ambient_agency` in a scratch
worktree (281 and 14 passed, 0 failed). Its two tests are
`opening_the_ambient_agency_says_it_is_held_shut_until_externality_is_produced`
and `the_production_ambient_door_writes_no_draft_while_no_producer_exists`. It has no ordering constraint
against the other patches in this document.

## R12-RISK-4101: the node's build identity (decisions 33.254, 33.416, lane B83)

What a person does, and in what order. Nothing here is applied by a lane.

1. **Bake from a tree that carries the writer.** `infrastructure/images/execution-node/provision.sh`
   writes `/etc/qip/build-identity` (the SHA-256 of the installed
   `qip-edge-node`, 0444 root:root) and stops the bake if that digest differs
   from `MANIFEST.sha256`'s line for the binary. The execution-node startup
   script stops a boot whose image lacks the file, so an image baked before this
   commit **cannot boot a node built from this tree**: rebake first, then apply
   the module that carries the check (`infrastructure/terraform/modules/execution-node`).
   No node exists in any environment today (`execution_nodes = {}`; dev's is
   declared with `execution_nodes_enabled = false`), so nothing is stranded.
2. **Apply the `image.yml` build-set patch** under 33.254 only after its
   independent reader has confirmed it adds the build-set identity output and
   changes no gate, permission or signing step. The patch is
   `wave1204-B83-R12-RISK-4101-build-set-protected` (in `docs/blueprint/lanes/`),
   seventeen added lines and no removed one: it hashes `qip-edge-node` in the
   payload, refuses a payload whose `MANIFEST.sha256` does not carry that same
   digest, exposes it as the step output `build_identity`, and prints it in the
   run summary. It is on the workflow sequence above, after FINOPS-8040.
3. **Order deviation, accepted (33.416).** ADR 0155 section 14 states the
   rollout order consumer, producer, writer. The writer lands before the
   producer. Until a produced `acceptable_builds` set exists nothing narrows,
   and a node reports its `deployment` halt series (present, not absent).

Batch 2026-12-26: apply
`docs/blueprint/lanes/wave1226-R12-RISK-4101-policy-sources-apps.patch` to
qip-api (before or after the other qip-api patches; it edits policy_sources.rs,
lib.rs, main.rs, mesh.rs, manifest_wiring.rs). Write the declared build-set
file from the attested bake's `build_identity` output (one digest per line),
set `QIP_ACCEPTABLE_BUILDS_PATH` on qip-api, and set
`QIP_VENUE_CREDENTIALS_PATH` only when an operator record of venue credential
expiries exists; unset leaves both slots unproduced. Post-deploy check: the
`qip-edge-node` deployment halt series and credential gauge as above.

## Lane B83: the node-side patches for R12-GOV-6127 and R12-RES-10127

Both change `backend/crates/apps/qip-edge-node`, which a lane does not edit
(decision 33.333), so each is a patch with its tests. Both apply to a tree that
holds the `qip-edge` changes beside them (`Cell::admit_replacement` returning
`ReplacementAdmitted`; `Cell::observe_ledger_lag`). Neither touches a workflow,
a tfvars file or a deployed setting.

1. `docs/blueprint/lanes/wave1204-B83-R12-GOV-6127-reprice-admission-apps.patch`:
   `SimulatedGateway::place_resting` takes the `ReplacementAdmitted` that only
   `Cell::admit_replacement` returns, and the repricer passes it. A
   replacement that skipped the cell's grounds, conduct, fence and Risk Gate no
   longer compiles, where before it was a call site a reviewer had to read.
2. `docs/blueprint/lanes/wave1204-B83-R12-RES-10127-ledger-lag-apps.patch`
   (decision 33.458): the `ledger_lag` module and its poller, wired into the
   decision turn and `main.rs`. The poller scrapes the ledger's own metrics
   listener over `qip-transport` (plaintext HTTP/1.1, 2 s timeout) on a thread
   of its own every 5 s, and hands the cell the worst partition's
   `qip_ledger_lag_records`. A reading older than 15 s (three intervals), a
   failed scrape, an error status, and a text with no lag series each hold the
   cell as over the ceiling, under their own cause (`Stale` or `ScrapeFailed`),
   so an operator can tell a ledger that is behind from a node that cannot read
   it. The node reads the address from `QIP_LEDGER_METRICS_URL`. **No
   environment sets it**: no ledger is deployed and no node exists, so the
   variable is argued unset in `manifest_wiring`'s `READ_BUT_NOT_SET`, to be
   deleted with the change that deploys both. Unset, a node reads no ledger lag
   and halts on none.

The ledger-lag patch also carries the `READ_BUT_NOT_SET` entry for
`QIP_LEDGER_METRICS_URL` in `manifest_wiring.rs`, because that suite fails an
entry for a variable the committed binary does not read. Neither patch touches a workflow, a tfvars file or a deployed setting. Both
apply cleanly before and after the other patches that edit
`qip-edge-node/src/main.rs`, which is why the variable is read at the wiring
site and not in `Config::from_env`.

### R12-RES-10131: the uplink circuit as the region outlook

`docs/blueprint/lanes/wave1204-B83-R12-RES-10131-uplink-outlook-apps.patch` (a
`qip-edge-node` apps patch, a release act with the two lane B83 sends before it):
the decision turn hands the cell the uplink's circuit as the last flush read it,
and a circuit that is not `Closed` makes every other region unreadable to the
cell until it closes. It touches no workflow, tfvars or deployed setting, and it
applies before or after the other node patches.

### Round 11 (lane B83): what is in the tree, and the one patch that is not

The manifest digest shape of R12-FABRIC-7060 is in the tree with the two test
fixtures that read it (`qip-edge-node` lane0, `qip-api` mesh), so there is no
apply step for either. The lane's held-control tests are not carried as a patch:
two of the three were written into `qip-edge-node/tests/decision_loop.rs` on
2026-12-23, and the third, that a halt is applied on every turn the loop holds
control, is there beside them.
`wave1204-B83-R12-RES-10127-ledger-lag-apps.patch` now reads the ledger's read API
over mutual TLS (decision 33.474) and its address patch is not yet written.

### R12-RES-10127: the post-deploy read (decision 33.470)

`PROJECT=<project> ENVIRONMENT=dev scripts/post-deploy/ledger-lag-halt.sh`, run by
a person after a node and a ledger are both up. It reads each node's own
`/metrics` over IAP SSH for `qip_edge_halted{source="ledger_lag"}`. An absent
series is UNMEASURED and exits 0: the node has run no turn since it was told
where the ledger is, or was told nothing. `0` is not held. `1` is reported as
HELD and fails only under `REQUIRE=1`, for after the ledger and the node have
both been up long enough that a held cell is a fault. No node is a failure.
**Not yet written: the patch that sets `QIP_LEDGER_METRICS_URL` in the node's
startup template.** The ledger's metrics listener is loopback-only by refusal
(`qip-ledgerd` config), so the node cannot reach it; see the round-11 report for
the two ways out. Until one is ruled, no node is given an address and every node
reads UNMEASURED.

## Lane B131: the CICD patches, and the provenance-notes act (decisions 33.372, 33.384, 33.409)

Every patch lane B131 wrote, each named by its file, in the order the release
takes them. The workflow ones are also on the checked sequence above (9098 in
its place, 10088 last); the rest touch no workflow. `qip-acceptance`
`the_release_step_names_every_patch_lane_b131_lists_and_the_provenance_acts_in_order`
fails if one is missing here.

1. `docs/blueprint/lanes/wave1204-B131-R12-CICD-9098-locked-everywhere.patch`
   (decision 33.60): `--locked` on every resolving cargo step, with the
   scanner that holds it. Supersedes the A01 patch, which is removed.
2. `docs/blueprint/lanes/wave1204-B131-R12-CICD-9101-partition-contexts.patch`
   (decisions 33.45, 33.61): the three test-partition contexts, as GitHub
   truncates them to 100 characters, in `main-integrity.json`. Then the
   repository admin POSTs `main-integrity.json` and `main-review.json`.
3. `docs/blueprint/lanes/wave1204-B131-R12-CICD-10046-dev-secondary-region.patch`
   (decisions 33.42, 33.47): dev `secondary_region = "us-central1"`. The ADR
   draft `wave1204-B131-adr-secondary-registry-ceiling.md` is numbered and
   accepted first.
4. The `qip-release-standing` Secret (decision 33.46), created by a person; no
   value is committed. Dev's `releaseStandingURL` is already in the tree
   (decision 33.204), so the standing-URL patch lane B131 wrote is retired and
   not applied.
5. The provenance act, in this order. Each step needs the one before it:
   1. A person creates the three Container Analysis notes in the build (dev)
      project, following `docs/ops/provenance-notes.md`: `qip-build-provenance`
      (kind `BUILD`), `qip-build-sbom` (kind `SBOM_REFERENCE`) and
      `qip-build-scan` (kind `DSSE_ATTESTATION`, the Trivy scan result), by running
      `scripts/create-provenance-notes.sh <the build project's id>` with their
      own identity. It creates each note from the committed files in
      `infrastructure/provenance/notes/` when absent, leaves an existing one
      alone, and refuses a note of the wrong kind. Terraform cannot own them
      (the provider's note resource takes an attestation authority only).
   2. Apply `docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-notes-flag.patch`
      (dev `provenance_notes_exist = true`). Applied before the notes exist,
      Terraform fails on a binding to a note that is not there.
   3. `infra.yml` `up`, with its plan shown first and applied by a person.
   4. Apply `docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-and-sbom.patch`
      (already on the workflow sequence above) and run `deploy.yml` on dev.
      The post-deploy checks (R12-CICD-10088, R12-CICD-9108), run by a person
      after that deploy and not by any lane: `.github/provenance/verify-attached.sh`
      for each pushed digest, and the row's own close,
      `gcloud artifacts docker images describe <image>@<digest> --show-sbom-references`,
      whose output must list the SBOM reference the step attached.
6. `docs/blueprint/lanes/wave1204-B131-R12-CICD-9112-negative-control.patch`
   (decision 33.69; last on the workflow sequence): the dispatch-only
   `negative-control.yml`, which holds `contents: read` and no deploy identity,
   and `.github/reproducibility/image-ids-agree.sh`, the comparison deploy.yml's
   second-build step now calls. The release act is one dispatch of
   `negative-control`, whose first job step must go green by seeing the
   refusal fire (R12-CICD-9112's "a second build fails the check", observed).
   It builds and pushes nothing and spends build minutes only.
7. `docs/blueprint/lanes/wave1204-B131-R12-CICD-7116-sast-mesh-anchored.patch`
   (decision 33.333: it changes `apps/*/src`, so a person applies it): renames
   `connect_trusted_with`, `CapitalDownlink::connect_trusted`,
   `PolicyDownlink::connect_trusted` and both `from_source_trusted` to
   `*_anchored`, in `qip-edge`, the edge node's `mesh.rs` and `replay.rs` and
   the three test files that call them, and adds the `sast_mesh_source`
   suite. Apply it **after** `wave1204-ORCH-R12-FABRIC-10077-node-cloud-run-link.patch`
   (and so after the other two keyed-mesh patches before it), which edits the
   same lines of the node's `mesh.rs`: `git apply --check` passes in that
   order and fails in the reverse one. The check that closes the row is the
   hosted `sast / Analyze (rust)` run on main, which reads no model extension
   and no narrowed query; CodeQL is not installed where this was written.
8. The private build pool (decisions 33.40, 33.147, 33.287; rows R12-CICD-10045,
   R12-CICD-8008, R12-CICD-10160), in this order. The draft
   `wave1204-B131-adr-private-build-pool.md` is read first: its ceiling is the
   deploy brief's decision 33.147 line (ruling 33.460), which must state the
   figure before the flip, and it says why there is no crates.io remote
   (Artifact Registry has no Cargo remote, ruling 33.466).
   1. Number and accept the ADR draft, once the deploy brief states the 33.147 ceiling.
   2. Apply `docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-private-egress-switch.patch`
      (root `build-pool.tf`, protected): a switch `cloud_build_private_pool_private_egress`,
      false everywhere, that creates the Docker Hub remote, writes the egress rules
      (crates.io's two hosts, registry.npmjs.org, dl-cdn.alpinelinux.org, the region's registry and gcr.io on 443, Google APIs on the restricted VIP on 443 and the metadata server on 80, deny the rest; `modules/build-pool/egress.tf` has the reasons) and
      passes `no_external_ip` and the remote's name to the module, which refuses
      the flag without the remote and the rules. It changes nothing
      until a tfvars line sets it, and no patch here sets it.
   3. Apply `docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-flip.patch`
      (dev's `cloud_build_private_pool_enabled = true`, and the `build_pool_flip`
      suite), after step 2 because the suite reads the switch.
   4. `infra.yml` `up` for dev, plan shown first and applied by a person.
   5. **Release act, not a lane act:** dispatch `deploy.yml` on dev. Its images
      job builds in `qip-dev-build` (it logs the pool id and never falls back
      to a runner), which is what R12-CICD-10045's check and R12-CICD-8008's
      "images are built in a private pool" ask to see.
   6. **Release act, not a lane act:** Kargo promotes that digest through the
      stages once the control plane is resumed (ADR 0093 suspension, decision
      33.43). R12-CICD-8008 and R12-CICD-10160 close on that promotion, not on
      the patches.
   7. Base images through the remote (R12-CICD-10045, reader r106). Two
      patches, applied together and after the dev deploy of step 5 shows the
      image id still agrees:
      `docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-dockerfile-base-registry-arg.patch`
      (all three pool Dockerfiles take their base through `ARG BASE_REGISTRY`,
      empty by default so the runner path is unchanged; `build_pool_sources`
      drops its list of implicit Docker Hub bases and refuses any pool `FROM`
      without the prefix, a Hub host anywhere, or a non-empty default, including
      the split-line and flagged forms) and, on the workflow sequence right
      after the refuse-runner patch,
      `docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-base-registry-substitution.patch`
      (the identity step derives `base_registry` from the committed build
      project, region and environment, empty off the pool; the pool submit
      passes it as `_BASE_REGISTRY`; the Cloud Build recipe hands it on as the
      build argument and refuses an empty or foreign value; the
      `build_pool_base_registry` suite runs the identity step's decision and the
      recipe's own check). With both applied nothing is set by hand in the
      build environment.
   8. Private egress (decision 33.469), ordered after the flip of step 3:
      apply `docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-private-egress-on.patch`
      (dev's `cloud_build_private_pool_private_egress = true`, and the
      `build_pool_flip` suite's second test), `infra.yml` `up` for dev with the
      plan shown first, and then a pool build. Whether the pool's traffic
      traverses the Engineering VPC at all, so that the egress rules govern it,
      is unshown; the build's log is the evidence. Read it with
      `BUILD_ID=<the first pool build> PROJECT=<dev project> REGION=<region> scripts/post-deploy/pool-crates-fetch.sh`
      (or `LOG_FILE=<saved log>`). It prints `UNMEASURED` and exits 0 before
      any pool build and for a fully cached one, fails always on a network
      error, and under `REQUIRE=1` (set it for the first uncached build) fails
      unless the log shows the crates index updated and crates fetched. The
      front-end images run `npm ci` against `registry.npmjs.org` (decision
      33.521; every package in both lockfiles resolves from it), which the
      crates check never sees, so read the portal's pool build too:
      `REQUIRE=1 BUILD_ID=<the portal build> PROJECT=<dev project> REGION=<region> scripts/post-deploy/pool-npm-fetch.sh`
      (or `LOG_FILE=<saved log>`), which fails always on an npm network error
      and under `REQUIRE=1` fails unless the log shows `added <n> packages`. It
      also fails on an `apk` fetch failure in the same log ("network error",
      "temporary error", "unable to select packages"): the portal's final stage
      runs `apk add` against `dl-cdn.alpinelinux.org` (decision 33.523).
      An Artifact Registry npm remote would need a build-time credential and
      stays a later decision. Before the switch is applied the checks are not
      run.
9. `docs/blueprint/lanes/wave1204-B131-R12-CICD-10045-refuse-runner-build.patch`
   (decision 33.460; workflow sequence, after the 9112 patch): a deploy.yml step
   that fails an image built on the runner while dev's tfvars require the
   private pool, before the rebuild, push, scan, signature and attestation, and
   the `build_pool_runner_refusal` suite. Apply it with step 8.3's flip, so
   the refusal and the flag that makes it bite arrive together.
10. `docs/blueprint/lanes/wave1204-B131-R12-CICD-9098-sandbox-manifest-path.patch`
    (workflow sequence, right after the 9098 patch): `agent-sandbox.yml` takes
    its manifest only as `scripts/lanes/<name>.json`, the one directory the
    locked-cargo scan reads, and the example in its input says so.
11. A person-run post-deploy step for R12-CICD-9112, after the first dev
    promotion (no lane runs it): write the built digests, read the Stages and
    compare, with
    `scripts/post-deploy/built-digests.sh <dev project id> <commit> > built.txt`,
    `kubectl get stages.kargo.akuity.io -n qip -o json > stages.json` and
    `scripts/post-deploy/promoted-digest-equals-built.sh stages.json built.txt`.
    The first lists one `<image> <digest>` line per image the Kargo warehouse
    subscribes to; the second exits 1 on any Stage whose current freight holds
    another digest, or an image nobody built. Its input shape is the Kargo
    CRD's (`.status.freightHistory[0].items[].images[]`), read from the
    committed install manifest and not from a real cluster.
12. `docs/blueprint/lanes/l6-cicd-8031-secrets-fixtures-protected.patch`
    (R12-CICD-8031, decision 17): `scripts/check-secrets.sh` stops excluding
    every `tests/` path and reads `scripts/secrets-fixtures.txt` instead, a
    list of `<path><TAB><sha256 of the line>`, one occurrence excused per path;
    it also carries four reviewed historical findings in
    `scripts/secrets-reviewed.txt` and the new suite `secrets_fixtures`
    (3 tests). No workflow is touched. Apply it after
    `wave1204-secrets-reviewed-15d1c4d-protected.patch`, whose appended line it
    sits behind; the other order fails to apply. The history scan needs
    `fetch-depth: 0`, which `ci.yml`'s secrets job already sets.
13. `docs/blueprint/lanes/l6-cicd-9072-role-model-trailers-protected.patch`
    (R12-CICD-9072, decisions 17, 33.480 and 33.495; on the workflow sequence
    right after `l6-sec-9068-credential-workflows-protected.patch`, which
    follows `l6-cicd-9083-lane-manifest.patch`: its hunks sit on the text those
    leave in `scripts/agent-guard.test.mjs`). Sixteen files: `scripts/agent-guard.mjs`
    (step 1a resolves each coder and reviewer role's model from its committed
    `.claude/agents/<role>.md` and refuses a change whose reviewing role shares
    a model with a coding role in it; there is no model trailer; step 1d requires
    `Agent-Role` once `lane_manifest.trailer_required_after` is set, and a
    commit naming more than one role is refused; in range mode the commits that
    arrived through one pull request are compared as one change, which the
    per-commit judgement could never do), its test,
    the acceptance tests `cicd_gates::a_reviewer_agent_never_runs_on_a_model_a_coder_agent_runs_on`
    (and the old distinct-models test, now asserting the two reviewing roles pin
    the same model) and `agent_boundary_agents` (the pull-request guard's
    workflow checks out `.claude/agents` and passes `--agents`; refused when
    either is missing), `agent-boundary.yml` itself, `deploy.yml`'s gate job (reader r112: its
    `.agent-guard` checkout also takes `.claude/agents` from the default branch, and
    `agent-guard.mjs range` is told `--agents .agent-guard/.claude/agents`, so the
    range path judges reviewer independence from definitions the commit being
    deployed cannot change) with its verbatim pin `scripts/agent-guard-pins/deploy.yml.txt`,
    the second `agent_boundary_agents` test that holds both halves for every
    workflow that runs a range, and the `.claude/agents`
    hunk, which the owner applies: the eight coder agents pin a model and
    `code-reviewer` pins the one `security-engineer` already uses.
    Decision 33.495 names the two preconditions: the owner applies the
    `.claude/agents` hunk, and the workflow that runs the guard's `change` mode
    checks the definitions out and passes `--agents` (this patch). Two things
    stay release acts and are left as they are: `trailer_required_after` keeps
    9083's placeholder until the apply commit's instant is written in the apply
    commit, together with the committed round manifest (decision 33.320); and the
    row closes only once both preconditions have landed and that instant is set.
14. `docs/blueprint/lanes/wave1204-B131-R12-CICD-8030-apps-placeholder-gate.patch`
    (R12-CICD-8030, TO-PIN ruling; also the last line of the workflow sequence
    above): `infra.yml`'s `apps` action runs
    `scripts/validate-attestations.sh --deploy <environment>` before it applies
    the Application, so an overlay that still names `TO-PIN` is refused for that
    environment and no other. The script, its parser fixtures, the policy
    module's `tests/exempt-patterns.tftest.hcl` and the behavioural tests are
    in the tree already; the patch carries the workflow step and
    `apps_overlay_gate`. The placeholder stays until a digest from an attested
    `vendor.yml` or `deploy.yml` run replaces it; test, stage and prod each
    still carry four, so their `apps` dispatches are refused until then.
15. `docs/blueprint/lanes/cicd-9107-protected.patch` (R12-CICD-9107, ruling of
    2026-11-29; the last line of the workflow sequence): one `deploy.yml` step
    after the notification step that runs `scripts/oci-layout-bundle.sh`,
    `cargo package --workspace --locked --no-verify` and
    `scripts/publish-to-registry.sh`, so `qip-deployments-<env>` and
    `qip-rust-<env>` each hold versions named `sha256-<hex of the file>`, and
    a last step that marks them released (item 16). The
    workspace manifest's path dependencies already carry `version`, and four
    dev-dependency edges that formed cycles with normal ones carry a path and
    no version, all in the tree. The first publish run is a deploy act:
    `deploy.yml` on dev, then read each repository back with
    `gcloud artifacts versions list --repository=<repo> --location=<region>`
    and compare the version names with `sha256sum` of the files in the run's
    artifacts. Storage is about 40 MB a commit, about $0.004 a month for the
    crates; the cost and its source are in the step's comment.
16. The crate and bundle retention of R12-CICD-9107 (decision 33.484) needs no
    patch of its own. `modules/registry` is in the tree, active by default:
    a package named `released-*` is kept, anything else is deleted at 90 days,
    and the bundle repository's delete reaches only the `deployment-bundle`
    package. The marking is item 15's patch: its last `deploy.yml` step
    publishes the same versions again under `released-<package>` after the
    rollout. Apply item 15's patch before the first publish, `infra.yml` `up`
    for dev with the plan shown first, and read what a deploy left with
    `gcloud artifacts versions list --repository=qip-deployments-<env> --package=released-deployment-bundle --location=<region>`
    (and the same for `qip-rust-<env>`, packages `released-qip-*`). The bound is
    the deploy brief's "Crate and bundle retention" section.
17. The canary-revert drill (R12-CICD-9115, decision 33.486, ADR 0763), a
    release act on dev once the control plane is resumed and a promotion of new
    freight into dev has a canary to refuse. Decision 33.486 accepts ADR 0763
    and, as decision 33.287 sets out for drafts, its `Status` line changes to
    Accepted in the release patch; `docs/adr/` is protected, so a person makes
    that one-line change (there is no lane patch for it). Then add
    `- path: drills/refuse-canary.yaml` under `patches:` in
    `infrastructure/gitops/envs/dev/kustomization.yaml`, commit, promote new
    freight into dev, and read the result from a checkout of the default branch
    with `REQUIRE=1 ENVIRONMENT=dev PROMOTION=<the promotion's name> scripts/post-deploy/canary-revert-drill.sh`
    (it prints `UNMEASURED` and exits 0 before any drill). Then remove the patch
    line, or every canary in dev is refused. It needs no patch of this lane's:
    the gate's branch, the input and the script are in the tree.

Not in this list, each named without its `.patch` suffix so that no test
reading this file for release patches takes it for one:
`wave1204-A01-R12-CICD-9098-protected`, removed; `l9-CICD-10117`, every hunk
of which is already in the tree; `l6-res-9177-secondary-registry`, likewise.

### Lane B135, round 3 (2026-12-19): the module guard, B27's missing file, the desk-operations binding

- **New guard (decision 33.431).** `release_step_patches::every_module_a_patch_declares_is_shipped_by_it_or_already_in_the_tree`
  reads every patch under `docs/blueprint/lanes/` and refuses a `mod name;` it
  adds with no `name.rs` / `name/mod.rs` created by the patch or in the tree.
  Run first on the tree it failed naming only `wave1204-B27-R12-LEDGER-8141-export-job.patch`.
- **B27's patch now ships `src/export.rs`** (rebuilt from the row's design;
  `tests/store.rs` carries its tests and a key-redaction test). It and the next
  two are re-cut to apply after B133's metrics-listener patch, which adds a
  neighbouring `pub mod` line, a struct field and a block in the same places in
  `qip-ledgerd/src/lib.rs`. Register order for the ledger's apps patches:
  1. `wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch`
  2. `wave1204-B27-R12-LEDGER-8141-export-job.patch`
  3. `wave1204-B135-R12-LEDGER-5014-cli-lineage.patch`
  4. `wave1204-B135-R12-LEDGER-5014-ledger-export.patch`
  5. `wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch`
  All five pass `git apply --check` in that order on a scratch worktree of this
  branch; with them applied `cargo test -p qip-ledgerd -p qip-edge-node -p qip-cli`
  is 97 binaries, 643 passed, 0 failed, and `vertical_slice_cell_ledger` is 10 passed.
- **The 5018 patch is re-cut** (`...-5018-desk-operations-stream-protected.patch`):
  `qip_events_config_base` and the conditional `qip_events_config` are now in a
  `locals` block and the broker module's `qip_events_config` argument reads
  `local.qip_events_config`. Applies to this branch's head.
- **Per-stream partitions (33.429)** are rendered by `qip-streaming`'s
  `Service::apply_catalogue` (a service crate, in the tree, not a patch):
  `qip-fabricd` needed no patch. `origin/wave1204-B130` touches nothing under
  `qip-fabricd`.
- **Decision 33.430 is only half built**; see lane record `round3`.

## Lane B25 round 4: the books producer (R12-EXEC-1067, decisions 33.365, 33.426)

`docs/blueprint/lanes/wave1204-B25-R12-EXEC-1067-books-producer-qip-api.patch`
is the sixth qip-api patch and applies after the five above (it is written on
the tree they leave). `Api`'s mesh policy producer (`pending_policy`) now
produces the `books` slot: each served cell is shipped the books of the
venues its own region hosts (the lowest cell id of a region owns the region's
books), a cell whose region hosts none is shipped an empty produced set, and a
venue declared under no region, or a region with no served cell, is refused and
named in the cycle's `books` lines.

- It reads the venue-to-region declaration `QIP_MESH_VENUE_REGIONS`
  (`venue=region;venue=region`) where `QIP_MESH_REGIONS` is read. A venue
  under two regions, a region the membership does not grant, and a declaration
  with no membership stop the process.
- **Declaring the values is a release act**, not written here: the venue to
  region pairs, beside `QIP_MESH_REGIONS`. Neither is set in any environment
  (the mesh has no port on Cloud Run, `manifest_wiring` allowlists both).
- The lane B29 arming patch (`wave1204-B29-R12-EXEC-1067-node-arms-book-ownership`)
  releases **after** this one: an armed node with no books slot opens no
  position.
- Not built: the handover sequencing of decision 33.365 (the old owner's
  narrower set first). The assignment is recomputed every cycle from the
  declaration, which changes only at a restart; a restart that moves a venue
  between regions would publish both sets at once.

## wave1204-B25 round 5: R12-CAPITAL-9047 floor declaration (register entry)

The treasury reserve floor reaches the plane through
`QIP_TREASURY_RESERVE_FLOOR` (patch 5, round 4). Carrying a value for it in a
deployed environment needs a root Terraform variable and the per-environment
tfvars line. Both are protected paths and a release act, so this lane writes
neither: until a person declares the floor, `declare_treasury` is never called
with one and the coordinator's liquidity claim on the shipped shares is zero.
The funding-requirement stage test is in the tree
(`qip-kernel/tests/platform_outcomes.rs::the_funding_a_cycles_pre_positioning_could_not_source_is_what_the_platform_hands_the_plane`),
with mutations recorded in commit 1e3817375 and lane B25 round 5; the
collateral stage test in `collateral.rs` passes (lane B29 round 2). The
coordinator still needs `QIP_MESH_REGIONS` declared, or a tableless one-cell
path in qip-api's policy producer, before `issue_region_shares` calls it on
the deployed configuration.

## Lane B133, round 3 addendum: the deep brain's manifest, the registry grant and the ledger chain

Applied in this order on the tree the dev chain leaves, each after the patch
above it; `git apply --check` passes on the whole chain and
`release_step_patches` holds the order.

1. `docs/blueprint/lanes/wave1204-B80-R12-LEDGER-10041-enable-spanner-protected.patch`
   and `docs/blueprint/lanes/wave1204-B80-R12-SEC-9134-enable-cloud-storage-protected.patch`
   (B80's switches, which make `local.manifest_registry` and
   `local.deepbrain_warehouse` live in dev).
2. `docs/blueprint/lanes/wave1204-B133-R12-DATA-8014-manifest-registry-caller-apps.patch`,
   then `docs/blueprint/lanes/wave1204-B133-R12-DATA-8014-registry-env-protected.patch`
   (the registry's caller and the catalogue arm).
3. `docs/blueprint/lanes/wave1204-B133-R12-OBS-9146-spanner-egress-protected.patch`
   (the Spanner route in the egress bootstrap, its allowlist entry, and the new
   bootstrap hash in the eight RunService manifests that mount it), then
   `docs/blueprint/lanes/wave1204-B133-R12-OBS-9146-fabric-log-database-protected.patch`.
4. `docs/blueprint/lanes/wave1204-B133-R12-DATA-8014-deepbrain-manifest-protected.patch`
   (R12-DATA-8014: `QIP_MANIFEST_SPANNER_PROJECT`, `_INSTANCE`, `_DATABASE`,
   and `QIP_GCP_ENDPOINT` and `QIP_GCP_METADATA_SERVER` in dev's deep brain),
   then `docs/blueprint/lanes/wave1204-B133-R12-DATA-8127-warehouse-manifest-protected.patch`
   (R12-DATA-8127: `QIP_BIGQUERY_PROJECT`, `_DATASET`, `_STAGING_BUCKET`,
   `_LOCATION`; the endpoint pair comes from the patch above, which is why it
   follows it and follows B80's cloud-storage patch).
5. The ledger chain, on the workflow-sequence tree: B23's
   `wave1204-B23-R12-SEC-9128-broker-bake-protected.patch`, then
   `node-enable-newyork-1-protected.patch`,
   `wave1204-B82-R12-EXEC-5075-protected.patch` and
   `wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch`, then B28's
   `wave1204-B28-ledgerd-deploy-image-protected.patch` (decision 33.415), then
   B135's `wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch`.

The deep brain's Spanner `databaseUser` grant on the `positions` database is
in the tree (`main.tf`'s `ledger_writers`, keyed `deepbrain`), not in a patch:
it creates a binding only where `enable_spanner` is true, which step 1 does.
`scripts/game-day/ledger-spanner-check.mjs` admits that one member and no other.

What the producer of the ledger's commit series is, on dev after the chain: the
execution node's `qip-edge-node` (`QIP_VENUE_FEED=simulated`, `QIP_FABRIC_URL`
from the node's `fabric` input) drains P1 batches to `reflex-outcomes.local`
through its outbox; `qip-ledgerd` consumes that stream
(`QIP_LEDGER_FABRIC_STREAM`, the one `p1_outcomes` stream of
`event-fabric/streams.local.json`) and every applied record is a
`LedgerStore::apply`, which records `qip_ledger_commits_total` and the commit
latency. Whether the simulated node produces an outcome in a given window is
not something the tree can say, so `scripts/post-deploy/ledger-slo.sh` reports
the two commit series UNMEASURED, and not failed, on a ledger whose lag checks
reached Monitoring; `REQUIRE_COMMITS=1` fails on the same absence once a
delivery should have been committed.

## wave1204-B25 round 5 additions: patch 4 regenerated, 4114 posture held (decision 33.441)

Patch order is unchanged (1 to 6, `git apply --check` clean in that order on a
fresh worktree at the round-5 head). Patch 4,
`wave1204-B25-R12-RISK-4116-joint-tail-reserve-roots-apps.patch`, was
regenerated: its acceptance test now takes the body of `fn run()`,
brace-matched on code-only text, and accepts the call only as a whole
statement at that body's top nesting depth after the line that binds
`platform` (`let mut platform`, or the deep brain's destructuring), so a call in
a helper `run` never calls, or inside a branch, or ahead of the binding, is
refused. The three root `main.rs` edits in the patch are unchanged.

R12-RISK-4114 builds no route. A deployed qip-api holds no price input, so
every grant is issued at `OOD_FLOOR` with the shift marked unmeasured, which
decision 33.441 accepts in writing. The day a person commits a tape or
connector for qip-api, `grant_distribution_posture.rs` fails on whichever file
carries it (the scan now covers every file under `infrastructure/` and
`.github/`) and says what to replace it with.

## wave1204-B25 round 5, R12-RISK-4112: DEPLOY-READY under decision 33.444

The sizing half of 4112 runs in the default cycle. The grant half (the
per-cell, per-instrument disagreement narrowing of an attested capital grant)
is dormant on every committed configuration: operator presence is off until
the presence patches are applied, and qip-api's cycle holds no price history,
so it measures no per-instrument spread. Decision 33.444 accepts that posture
in writing, and the row's ceiling is DEPLOY-READY. Release acts, in this order:

1. `wave1204-B25-R12-LEDGER-5010-operator-funding-route-qip-api.patch`
2. `wave1204-B25-R12-GOV-6125-spent-nonce-journal-qip-api.patch`
3. `wave1204-B25-R12-GOV-6125-operator-presence-wiring-protected.patch`
4. the decision 33.288 operator key enrolment (a person enrols each capital
   operator's authenticator under `infrastructure/operator-keys/`).

`terraform_contract.rs` now holds the dormant posture as a test: it fails the
day a tape or connector setting is committed for the api workload, or a call
that observes records into the platform is added to qip-api's sources, and it
names this row. Until a price input exists a deployed grant is also narrowed
to the floor and says the shift is unmeasured (decision 33.441), which is
separate from this row's per-instrument arm.

### Lane B135, round 4 (2026-12-19)

- `wave1204-B27-R12-LEDGER-8141-export-job.patch` is re-cut once more: its
  `tests/store.rs` gains `a_ledger_whose_stored_balances_differ_from_its_history_does_not_sign_an_export`
  (a backend that reads balances back edited). Same register order as round 3;
  the five ledger apps patches pass `git apply --check` in that order.
- `qip-desk-ship` (a runtime crate, in the tree) now has a production caller for
  the stream-coverage refusal: `build` reads `QIP_DESK_SHIP_CATALOGUE_PATH` (a file
  path, optional) and, when set, `DeskShipper::shipping_covered` refuses to
  start a shipper whose `reflex:<chain>` identity holds no produce grant on
  its stream. **Unset it checks nothing**, so no root is protected by it until a
  composition root's manifest sets the variable: that is an apps/manifest
  change, not written here. Proposed ruling: once a deployment mounts the
  catalogue, make the variable required wherever `QIP_FABRIC_URL` is.
- The per-stream partition rendering (round 3) changed what a stream declares
  when the committed catalogue states a count, which broke four tests in
  `qip-cli/tests/event_fabric_admin.rs` that point a producer at a partition
  computed from their own count of 4; they now read the stream's declared count
  from the catalogue. Found by running the workspace after the change, not
  before: round 3's gate lines did not run `qip-cli`.

#### Round 4 additions (decision 33.442: the signed export stays unarmed)

- **Register order for the ledger's apps patches is now six**, each checked
  with `git apply --check` after the one before it on a scratch worktree:
  1. `wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch`
  2. `wave1204-B27-R12-LEDGER-8141-export-job.patch`
  3. `wave1204-B135-R12-LEDGER-5014-cli-lineage.patch`
  4. `wave1204-B135-R12-LEDGER-5014-ledger-export.patch` (local archive only)
  5. `wave1204-B135-R12-LEDGER-5014-fill-events-route.patch` (new)
  6. `wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch`
- **`GET /api/v1/ledger/fill-events`** (patch 5) is how a deployed ledger on
  Spanner is exported: its body is the array `qip ledger-lineage --events`
  reads. Same mTLS and admitted-peers rules as every read route. The archive
  export (patch 4) serves a workstation or a restored archive only; it is not
  what a deployed ledger uses, and the lineage claim no longer rests on it.
- **`qip ledger-lineage` now refuses an empty events file** (exit 1) instead of
  printing "0 event(s) walked" and exiting 0 (a hunk of patch 6).
- **New post-deploy check, registered:** `scripts/game-day/ledger-lineage-check.mjs`
  (with `.spec.mjs`, imported by `harness.test.mjs`, listed in
  `blueprint_rules.rs`). Run `node scripts/game-day/ledger-lineage-check.mjs
  --node <execution node name> --zone <its zone> --project <the environment's
  project id> --ledger https://<ledger address>:8090 --server-name <the ledger's
  certificate name>`: the check reads `/api/v1/ledger/fill-events` itself, **on the
  node over IAP SSH, as the node**, with `qip-edge-node ledger-read` and the
  workload certificate the node's own process holds (decisions 33.517 and 33.518;
  item 13 below names the patch and the admission it needs). No certificate or key
  is on an operator's machine, and there is no `curl` with one to run. A body
  already in hand is read with `--events fill-events.json` instead. It runs the **ledger-only walk**: every event's
  lineage keys present and well-formed, the postings balanced per unit, the
  settlement state one the ledger writes; the record says `walk: "ledger-only"`
  and that the full walk was not run. Against a deployed node, so an empty export
  can be told from a quiet node (decision 33.497):
  the same invocation with `--health-port 8080` (8080 is the default and the module's
  `health_port`; pass it when the variable was changed). A node that cannot be
  read over IAP SSH exits 1 as `node-unreachable`, never as UNMEASURED; the record
  carries `node_input.node` and `node_input.port`. With `--journal entries.json` (and
  `--qip <binary>`) it spawns `qip ledger-lineage` and takes that exit code
  (decision 33.453). Exit codes: 0 held; 1 malformed or full walk failed; 3
  "ledger booked no fills: no producer on this configuration", a record of its
  own. **The claim needs fills, and only an execution node produces them**, so
  the release acts are the execution-node enable patch and a node deploy; there
  is no node-less dev route to this claim.
- **The signed export loop (B27, R12-LEDGER-8141) is unarmed on the committed
  configuration**: the module sets no `QIP_LEDGER_EXPORT_*`. `qip-acceptance`
  `ledger_arms` holds that by name, and fails on any constant the binary reads
  that the module neither sets nor lists as unarmed with a reason.

## Lane B130, rounds 7 to 9: held patches and what each waits on

Each is a held patch with its tests inside `release_step_patches.rs`, none is
applied, nothing here is deployed, and the order below is the safe one.

1. **R12-SEC-10157.** `wave1204-B80-R12-SEC-10157-drill-held-crate.patch`, then
   `wave1204-B80-R12-SEC-10157-protected.patch` (on the workflow sequence).
   Then the owner's dispatch of agent-sandbox.yml (33.267).
2. **R12-SEC-9134.** `wave1204-B130-R12-SEC-9134-dlp-key-decrypt-grant.patch`
   with `wave1204-B80-R12-SEC-9134-sdp-protected.patch`, after the dev deploy
   holds a lake bucket (33.262). It is an IAM widening held for review.
3. **R12-FINOPS-9186.**
   `wave1204-B130-R12-FINOPS-9186-bigquery-reservations-protected.patch`
   (declares an empty root variable and wires it; plans nothing). A deployment
   then names an assignee per workload, which starts a cost with a $4,380
   monthly cap (33.139). The ADR is `wave1204-B130-adr-bigquery-standard-reservations.md`,
   numbered at the release step (33.287).
4. **R12-GCP-10060 (decisions 33.150, 33.452, 33.463).** Order, because the
   probes are advisory and the only forbidden-path evidence is a governed
   machine's own: each machine's patch comes AFTER the image it boots, and
   both come BEFORE the probe switch.
   1. `wave1204-B23-R12-SEC-9128-broker-bake-protected.patch` (the
      `qip-fabricd` bake), then
      `wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch` (the
      broker's dev declaration; its `boot_image` is the owner's, written after
      the bake prints the self-link);
   2. `wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch` (the ledger's dev
      declaration), then `wave1204-B28-ledgerd-deploy-image-protected.patch`
      (the deploy matrix entry; it edits the ledger block the first one writes,
      so it cannot go before it), then
      `wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch` (the
      `qip-ledgerd` bake, which follows both). The ledger's declaration is
      applied before the ledger's bake patch because the patches depend on each
      other in that direction; the image itself is baked, and its self-link
      written into `boot_image`, before the plan;
   3. the plan refuses the broker and the ledger until each `boot_image` is
      the baked image's self-link. The bake prints the image it made and
      `scripts/release-step/write-boot-image.sh <block> <self_link>` writes it
      into that block's one `boot_image` line (`event_fabric_broker`, `ledgerd`
      or `execution_nodes.<id>`), exactly as the deploy writes a digest; no image
      family stands in, because a family is a moving tag (decision 33.483).
      Bake, write, then plan. The chain, in the workflow sequence's own order
      (which puts the broker's dev patch before its bake patch; both orders
      apply), is held end to end by
      `the_whole_10060_chain_applies_in_order_with_and_without_the_node_enable_patch`,
      with and without the node-enable patch under it;
   4. `wave1204-B130-R12-GCP-10060-dev-tfvars-protected.patch` (one line:
      `connectivity_probes_enabled = true`), then the owner's `infra.yml plan`
      for dev, recorded on the row (33.149).
   The probe patch alone plans NO governed forbidden path (a plan test records
   it); the broker and ledger machines' `-to-internet` tests are what carry one,
   so a dev without both is one whose forbidden paths are unchecked. The row is
   therefore not deploy-ready on the probe patch alone: the forbidden-path read
   is a post-deploy check that needs the broker and ledger machines to exist.
   Then `PROJECT=<id> ENVIRONMENT=dev REQUIRE_FORBIDDEN=1 scripts/post-deploy/connectivity-probes.sh`
   reads every labelled connectivity test back against its own analysis. Run it
   with `REQUIRE_FORBIDDEN=1` only after the broker and ledgerd release acts
   above: before them it says UNMEASURED and exits 0, and with the switch set a
   dev with no such machine is a failed release check, not a quiet pass
   (decisions 33.463, 33.467). The
   API and node probes are advisory and reachable-only (decision 33.452): no
   forbidden path is claimed from an address no firewall tag governs.
   What is proven at plan and what is not (decision 33.149): the plan tests
   `tests/connectivity-tests.tftest.hcl` record that the broker's and the ledger's
   `-to-internet` tests are declared, named for their machine and labelled
   `expect=unreachable`, and `tests/connectivity-probes.tftest.hcl` that the API
   has none. They say nothing about what Google's analysis will answer: that is
   observed only at the owner's plan and apply, by the reader above, which the
   `post_deploy_scripts` suite exercises against a stub `gcloud` for each wrong
   state (the API test missing or wrong, the API's forbidden test present, a label
   the analysis contradicts, a machine with no governed test read, no machine).
5. **R12-GCP-8053, 8056, 8057, 8058, 10009 (decisions 33.174, 33.478, 33.482,
   33.488, 33.500).** In this order, and the star can be released without the
   rest:
   1. `wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch`, which
      declares the broker and with it the control-fabric zone the spokes export
      from. Before everything below: the star patch is anchored on the three
      `permitted_paths`, `external_egress` and `public_ingress` lines, which
      this patch does not touch, and the order is held by a test that applies
      the workflow sequence, then the machinery, then the star.
   2. `wave1204-B130-R12-GCP-8053-ncc-hubs-spokes-protected.patch`, which
      supersedes `l6-ncc-hubs-parked.patch` (apply one, never both), after the
      second-region ADR is numbered. It is machinery only: nothing is joined
      until a tfvars names a spoke. The root refuses at plan a latency spoke for
      a region that declares no control-fabric subnet, an export outside that
      subnet, and an export inside the GKE control plane's range.
   3. `wave1204-B130-R12-GCP-8056-ncc-star-spokes-tfvars-protected.patch`,
      releasable now because each network exists: star centre `engineering`,
      edges `service` and `data`. Naming them starts the charge, $73 a spoke:
      three star spokes alone are $219 a month at $0.10 an hour, inside decision
      33.478's combined ceiling of $386. The costs and their cited prices are in
      `deploy-brief-2026-11-29.md`, "Network Connectivity Center". After the
      owner's apply:
      `PROJECT=<id> ENVIRONMENT=dev REQUIRE_NCC=1 scripts/post-deploy/ncc-hubs.sh`
      accepts the star alone (UNMEASURED before the apply, a failure under
      `REQUIRE_NCC=1` when no hub exists, decision 33.467).
   4. The held second-region fabric patch (NOT BUILT: it creates
      `<project>-us-central1`, its `qip-dev-fabric` network and the 10.1.36.0/24
      control-fabric subnet, decision 33.488; creating the project is the owner's
      release act and the patch that does it is build work).
   5. `wave1204-B130-R12-GCP-8057-ncc-latency-spokes-tfvars-protected.patch`,
      only after 4: the two region spokes (us-east4, us-central1) and the second
      region's declared subnet. The two latency spokes are $146 of the $386 and
      neither exports 10.0.36.0/28.

## Lane B133, round 4: the release-standing verification, the Monitoring route and the mirror objectives

R12-OBS-9156 (decision 33.413, ADR 0093 resume). Each is a person's act, in
this order, and none is done by a patch:

1. Resume the dev control plane (ADR 0093) with `infra.yml` `up`.
2. **Install the Argo Rollouts CRDs on the dev control plane.** Kargo's
   verification runs AnalysisTemplates, which are instances of an Argo Rollouts
   CRD the bootstrap does not carry (upstream's bytes, mirrored and attested
   like the other vendored manifests); a manifest for a CRD that is not there
   fails the `apps` sync. Confirm with `kubectl get crd analysistemplates.argoproj.io`.
3. Create the Secret `qip-release-standing` in namespace `qip`, as
   `docs/ops/runbooks/release-standing-secret.md` says; the Job mounts it as a
   file.
4. Deploy qip-api (`deploy.yml`), so the address the check asks answers.
5. Apply `docs/blueprint/lanes/wave1204-B133-R12-OBS-9156-stage-verification-release.patch`,
   which lists the template and service account in the dev Kargo overlay, removes
   the two bare `verify-release-standing` steps from dev's `paper` Stage and gives
   that Stage a `verification` naming `release-standing`, with the qip-api address
   as its argument. Then dispatch `apps`.

Note what the swap changes. The bare steps ran before `record-gate`, so a
refused standing recorded nothing. A verification runs after the promotion
completes: the gate commit exists, and the freight reaches `stage` only once it
is *verified* in `paper`. The refusal is the same, the place it bites moves from
the commit to the freight's availability.

The other round-4 patches, applied with the rest of the B133 chain:

- `docs/blueprint/lanes/wave1204-B133-R12-OBS-10057-monitoring-egress-protected.patch`,
  after the Spanner egress patch (it edits the same bootstrap and carries the
  eight manifest hash hunks for the new content).
- `docs/blueprint/lanes/wave1204-B133-R12-OBS-9160-mirror-objectives-apps.patch`
  (decision 33.333: an apps file ships as a patch), standalone.

## Lane B135 round 5 (decisions 33.448, 33.449)

- 33.448: the ledgerd module no longer writes `QIP_LEDGER_ACCOUNT_ID`; the startup line, the module `account_id` variable and the root pass-through are gone, and `ledger_arms` `WRITTEN_BUT_UNREAD` is empty. Root `variables.tf` `ledgerd.account_id` (protected) is now unused; dropping it is an optional protected-path follow-up, no patch registered.
- 33.449: `qip_desk_ship::build` refuses when `QIP_FABRIC_URL` is set and `QIP_DESK_SHIP_CATALOGUE_PATH` is not, naming the variable. No manifest sets the fabric URL for a desk shipper today, so there is no manifest patch to register; `desk_ship_catalogue` keeps that true.
- No new apps patch and no register-order change in this round.

## Lane B135 round 6 (decisions 33.453, 33.137; reader r98/r99)

- LEDGER-5014 (33.453, option a): `ledger-lineage-check.mjs` now records "ledger booked no fills: no producer on this configuration" as its own kind (`no-fills-booked`) with exit 3, distinct from a malformed event or a body that is not fill events (exit 1). With `--journal` it spawns `qip ledger-lineage --journal .. --events ..` (`--qip` names the binary) and takes its exit code. A route answering operations instead of fill events fails as malformed. The claim needs the execution-node enable patch and a node deploy; the "node-less dev" wording is removed from this file and from the check header.
- LEDGER-5018: the desk-operations patch still `git apply --check`s clean against the integration head and against this branch's HEAD (checked after this round's `fabric.tf` edit). No central manifest sets `QIP_FABRIC_URL` yet, so the 33.449 refusal reaches no deployed process until one does; there is no manifest to patch, and `desk_ship_catalogue` fails the day one sets the URL without the catalogue.
- FABRIC-9182 (33.137, 33.429): the broker module takes `sustained_peak_bytes_per_second` (the root passes the sum of the catalogue's `peak_bytes_per_second`) and refuses a plan where it exceeds 50% of `journal_provisioned_throughput_mibps`; tftest runs reject over and zero and admit a good plan. `fabric_partitions.rs` pins only the P1 count; per-stream counts are by design.
- Not built: a check on the broker count (3 versus 1 for zone loss during maintenance). The headroom figure in 33.137 is per single broker, so the count does not enter the 50% arithmetic, and no environment declares `event_fabric_broker`, so a count check would be vacuous. Proposed for the owner: say whether 33.137 also requires three brokers.

## Lane B135 round 7 (orchestrator round 6: 5014 producer, 33.448 leftover)

- **Root `ledgerd.account_id` removed (33.448 leftover):** protected patch `wave1204-B135-R12-LEDGER-5011-ledgerd-account-id-protected.patch` drops the attribute and rewrites the one sentence that named it. It touches only `infrastructure/terraform/variables.tf`, applies after B80's enable-spanner patch and the 5018 desk-operations patch (the 5018 hunk is at the end of the file), and no environment tfvars sets the attribute. Register it after the 5018 patch. Proof: `release_step_patches::the_ledgerd_account_id_patch_applies_after_the_ledger_patches_and_removes_only_that_attribute`.
- **R12-LEDGER-5014, the fill producer.** Committed producers of ledger fill events: (1) the execution node's cell, `qip-edge-node` `FabricSink` (`src/event_fabric/drain.rs`), configured by `modules/execution-node/templates/startup.sh.tftpl`; (2) the desk's shipper, `qip-desk-ship` `DeskShipper` (`src/lib.rs`), driven from the fast brain's cycle loop in `qip-fastbrain/src/node.rs`, proved end to end in-process by `vertical_slice_ship.rs` (desk fill, broker on the committed catalogue, ledger partition worker, ledger store). Neither reaches the ledger **on dev's committed configuration**: (1) needs `execution_nodes_enabled` and a deployed node (none is), and (2) needs `QIP_FABRIC_URL` and a token in a central manifest, which no manifest sets, and a Cloud Run to broker path that no module designs (the broker sits on the Fabric network; the designed producer path is the node's Reflex interface). Nothing was built for (2): wiring it is a networking decision, not the smallest paper-path step, so the claim stays as ruled in 33.453 (option a): it needs the node-enable patch and a node deploy.

6. **R12-GCP-8036, decisions 33.456, 33.462, 33.468, 33.481 (the node's push to
   OpenObserve).** Four things, in this order, after the node-enable patch and
   once the OpenObserve service exists:
   1. `wave1204-B130-R12-GCP-8036-node-openobserve-drain-apps.patch`, an apps
      patch (33.333) that changes no guard: the node calls only `spawn_metrics`,
      the metrics-only entry point of `qip-telemetry-drain`, which takes a
      registry and no tracer and names no OBS-025 string. The entry point, the
      identity-token support and the egress `collector` listener are already in
      the tree. The ADR amendment is
      `wave1204-B130-adr-0121-amendment-node-and-openobserve.md`, numbered at
      the release step (33.287).
      **Bake after it.** The patch changes `qip-edge-node`, which the node's boot
      image carries, so the image must be baked again from the tree with the patch
      applied (`image-node.yml`) and the node's `boot_image` replaced with the new
      self-link through `scripts/release-step/write-boot-image.sh` (decision 33.483),
      before step 2's lines can start a push: an image baked earlier has no push
      code and reads none of the four variables.
   2. `wave1204-B130-R12-GCP-8036-node-collector-url-guard.patch`: the node's
      account becomes the sole `run.invoker` of the OpenObserve service
      (`catalogue.tf` and `gitops/envs/dev/invokers.yaml`, held equal by the
      infrastructure suite), and the node's startup writes `QIP_OPENOBSERVE_URL`,
      `_ORG`, `_AUDIENCE` and `_AUTHORIZATION_FILE` behind `metrics_push != null`,
      and only when the ingest credential's file arrived. It amends the ADR
      0156 5.4 guard in that one place, which a person reads first.
   3. `PROJECT=<id> ZONE=<zone> INSTANCE=<node vm> OPENOBSERVE_URL=https://<collector>.run.app scripts/post-deploy/openobserve-ingest-user.sh`
      (once, by a person from their own gcloud login). **Who, where, under which
      identity:** the two calls that touch the collector (create one ingest-only
      user with the root user's credentials; ask, as that user, to read the
      stream list) run ON THE NODE over IAP SSH, as the node's own account, with
      an identity token the node's own metadata server mints, because the
      service's ingress is internal and its one invoker is the node's account in
      the committed configuration. The person is NOT an invoker and mints no token
      on their laptop. Their login needs Secret Manager read on the root user's
      two secrets, version-add on `qip-openobserve-node-ingest`, and IAP SSH to
      the node; the root credentials and the new password reach the node on the
      ssh session's standard input and never an argument. It refuses to store the
      credential unless the collector refuses the new user a read, and stores
      nothing when the token cannot be minted, the create is refused or the node
      cannot be reached. The root user is never used for ingest. The node fetches
      the stored value into tmpfs at its next boot (or restart), so the push
      starts then. The node must therefore exist and have booted once before this
      step.
   4. `PROJECT=<id> ZONE=<zone> INSTANCE=<node vm> OPENOBSERVE_URL=... scripts/post-deploy/node-metrics-arrive.sh`,
      which runs on the node over IAP SSH and decides from the node's own count
      of pushes the collector accepted (UNMEASURED until it has counted one;
      `REQUIRE_METRIC=1` once the node has run longer than a push interval,
      decision 33.467). The collector's search is printed beside it and decides
      nothing, because an ingest-only user may not search.
   Unobserved, and stated on the patch: whether a request from the node's
   Private Google Access subnet counts as internal ingress (Google's two pages
   give both halves and not the sentence joining them), and whether OpenObserve's
   `user` role is ingest-only in the version deployed (step 3 checks it at run
   time).
   **Companion patch (batch 2026-12-26):**
   `docs/blueprint/lanes/wave1226-R12-OBS-7115-node-drain-keyed-apps.patch`
   applies AFTER item 1 above (`wave1204-B130-R12-GCP-8036-node-openobserve-drain-apps.patch`):
   it changes only `metrics_push.rs` to `PushConfig::read_keyed("qip-edge-node",
   QIP_CELL_REGION, QIP_CELL_ID)` and adds `tests/metrics_push_keyed.rs`. It
   adds no package, touches no guard and writes no setting; the node then
   exports keyed series under the same region and cell as qip-api,
   qip-fastbrain and qip-deepbrain. `QIP_OPENOBSERVE_URL` stays unset until the
   33.193 wiring.
7. **R12-FABRIC-10016, decision 33.125 (the edge node's SRV discovery).**
   `wave1204-B130-R12-FABRIC-10016-srv-discovery-guard.patch`, after the
   node-enable patch (and beside the collector-URL patch above, which it was
   applied after in the chain test). It writes the four `QIP_FABRIC_SRV_*`
   settings into the node's `node.env` together or not at all, behind the
   broker's zone: resolver 169.254.169.254:53 (with the port: the node's parser takes
   an ip:port and refuses a bare address, which stopped a node holding every
   setting), the broker module's private zone domain, 1000 ms, 3 attempts. It ends
   the four `read but not set` entries in `manifest_wiring.rs` and flips ADR 0613 to
   Accepted, so a person reads the guard hunk first. The node resolves in a second
   private zone of the same name, visible on the Reflex network alone, whose records
   are the broker's Reflex addresses (the one `local.fabric_url` names); the Fabric
   zone stays on the Fabric network, because a node answered with the Fabric address
   could not route to it (decision 33.501). Names only: no firewall rule and no
   route. The patch carries the apps test that feeds the template's four values to
   the node's own parser, and the root plan test for both zones. Nothing renders
   until `event_fabric_broker` is declared with its Reflex interface and a node is
   provisioned. After the node has started with it:
   `PROJECT=<id> ZONE=<zone> INSTANCE=<node vm> scripts/post-deploy/fabric-srv-source.sh`
   reads the node's `qip_fabric_address_source` over IAP SSH: ok when the rung in
   force is the SRV record, UNMEASURED before a node has started (or while it is on
   the configured rung from before the zone existed), and a failure under
   `REQUIRE_SRV=1`.
8. **R12-FABRIC-1027, R12-FABRIC-8092 (the broker's archive).** The broker
   module, the data module and `fabric.tf` already carry the build (no patch):
   the landing bucket and the retention-locked archive are rendered into the
   broker's environment file together with the loopback proxy, and the broker's
   account holds object creator and viewer on the archive (the Cloud Storage
   service agent holds the key), only where `enable_cloud_storage` is on. The release
   act is `wave1204-B130-R12-FABRIC-8092-dev-archive-storage-protected.patch`
   (`enable_cloud_storage = true` in dev), which creates a bucket whose
   seven-year retention lock cannot be undone, then
   `LANDING_BUCKET=... ARCHIVE_BUCKET=... scripts/post-deploy/fabric-archive-objects.sh`
   (UNMEASURED until the broker has sealed a segment; `REQUIRE_ARCHIVED=1` after).
   `storage_target` is not changed by that patch: `cloud_storage` is a managed
   port that refuses construction, and naming it would stop every central
   service. That is the owner's call.

9. **R12-FABRIC-1027, decisions 33.492 and 33.512 (the broker's third interface, for
   qip-fastbrain and qip-deepbrain, the services that ship).** The module half is in the tree and off while its variable is null:
   a subnet the broker module owns on the service network, one reserved address per
   broker, an ingress rule from the two clients' zone subnets only (intelligence
   and cognition, read from the shipper list; qip-api has no path to control-fabric), a deny-egress rule above every allow, no forwarding, and a refusal of
   a machine type with fewer vCPUs than interfaces. The protected half is
   `wave1204-B130-R12-FABRIC-1027-service-interface-protected.patch`, after the broker's
   Reflex patch: the root variable's `service_access` field and dev's value,
   `10.0.40.0/28`, a range no other file or patch names. Nothing further is built for the clients: with `desk_ships_to_fabric` on, the shippers carry
   their certificate and token (decisions 33.331, 33.490) and, once the interface exists,
   `QIP_FABRIC_URL` is the broker's service address and not the Fabric one (a root plan
   test holds both). The daemon half is
   `wave1204-B130-R12-FABRIC-1027-fabricd-service-listener-apps.patch` (decision 33.333),
   standalone: `QIP_EVENT_FABRIC_LISTEN_SERVICE` names a third address, parsed like the
   Reflex one (an IP socket address, never a wildcard, never a repeat of another
   listener's), bound before the broker reports ready, stopped with the data plane, and
   its stopping alone ends `wait` and turns health to 503. Nothing writes the variable
   until the template half lands, so applying this patch alone changes nothing a
   running broker does. The template half is
   `wave1204-B130-R12-FABRIC-1027-broker-service-route-template.patch`, applied after
   it and never before (a guard refuses a written fabric variable the daemon does not
   read): the broker's startup script reads the interface's address, gateway and MAC at
   its index (2 beside the Reflex interface, 1 without), installs the reply route out of
   it through table 492 at rule priority 492 with a timer that re-checks it every 15
   seconds, and writes `QIP_EVENT_FABRIC_LISTEN_SERVICE`, all only when the interface
   is declared. The broker's boot image is not touched, but a broker machine already
   running keeps its old startup script until it is replaced.

9a. **R12-FABRIC-1027 (decisions 33.475, 33.490, 33.492, 33.512): turn the shippers on in
   dev.** `wave1204-B130-R12-FABRIC-1027-desk-ships-to-fabric-dev-protected.patch` sets
   `desk_ships_to_fabric = true` in dev's tfvars and nothing else; test, stage and prod
   set neither it nor `service_access`. (Numbered 9a, not 10, so that the items after it
   keep the numbers other documents cite.) **Order.** It applies after
   `wave1204-B130-R12-FABRIC-1027-service-interface-protected.patch` (item 9, which gives dev
   `service_access` and so the service address the shippers are told), the B23 broker dev patch (`wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch`),
   `wave1204-B135-R12-LEDGER-5018-shipper-token-hashes-protected.patch` (the two hashes) and
   `wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch`. The broker must
   already run the daemon and template halves of item 9 on a rebuilt machine, or
   there is nothing listening on the service address. **Two owner acts precede the apply
   that carries it:** seed the first version of `qip-fabric-token-desk-fastbrain` and
   `qip-fabric-token-desk-deepbrain` (Terraform creates the secrets and never their
   values), and replace the two `OWNER-FILLS-sha256-of-the-...-fabric-token` values in the
   broker's `identities` map with the sha256 of each seeded token; the broker module
   refuses the plan until it does. **Owner and operator acts for the IAP read.** The broker
   template metadata sets `enable-oslogin = "TRUE"` beside `block-project-ssh-keys`
   (`tests/iap-ssh.tftest.hcl` asserts both), so IAP SSH authenticates a person by OS
   Login. The operator who runs the check needs `roles/iap.tunnelResourceAccessor` on the
   broker, `roles/compute.osLogin` or `roles/compute.osAdminLogin` for their account, and
   `roles/iam.serviceAccountUser` where they act as a service account. The template
   metadata is an instance-template change, so the broker machine is replaced (its
   template changes under `create_before_destroy`) before the check: run it only after the
   replacement broker serves. The broker boot image already has `curl`: the startup
   template runs `curl` for the metadata server, and
   `post_deploy_scripts.rs::every_iap_ssh_post_deploy_script_targets_a_module_with_the_door_and_os_login`
   holds that. **The check after the apply (decision 33.520).** It reads
   the broker, not the brains: both brains are internal-ingress with no run.invoker an
   operator holds, and this grants none and opens no ingress, so a request to their run.app
   address is refused whether or not they ship. Run, from a machine that can reach IAP,
   `PROJECT=<id> ZONE=<the broker's zone> INSTANCE=<the broker VM>
   scripts/post-deploy/fabric-service-clients.sh`. It reads the broker's own `/metrics` on
   the broker machine over IAP SSH, through the rule `modules/event-fabric-broker` now writes
   (decision 33.524: `google_compute_firewall.iap_ssh`, tcp 22 from `35.235.240.0/20` alone,
   target the module's own `event-fabric-broker` tag, one rule while the broker is enabled;
   before it the tree held that door on the execution node only, so the read would have
   timed out on the deployed configuration; `tests/iap-ssh.tftest.hcl` holds the port, the
   exact source range and the tag) (loopback, the module's `health_port`, 9201 by default; a
   test pins the script's default to the module's and the template's) and counts accepted
   produce requests under the desk's two identities, `reflex:desk` and `reflex:desk-deep`
   (the desk fragment's produce grants; a test holds the list to them), from
   `qip_event_fabric_produce_total{identity,outcome}`. That series is new and the broker
   must run the binary that records it: `wave1204-B130-R12-FABRIC-1027-broker-produce-by-identity-apps.patch`
   (an apps patch, decision 33.333; the identity label is a name the committed identity
   table holds, never a caller's string, and the recording site in `qip-streaming` is in the
   tree), after which the broker image is baked again. The check says UNMEASURED, exit 0,
   for an identity the broker has accepted nothing from yet (`REQUIRE_CLIENTS=1` turns that
   into a failure), fails when a shipper's produce was refused and never accepted, and fails
   when the broker cannot be read at all, which is not the same as nothing having shipped.
   It never reads qip-api, which has no sanctioned path to control-fabric.

10. **R12-FABRIC-8092 (ADR 0764, decisions 33.494 and 33.499): the archive probe.**
   The topic, its body, the lock rows and the stream fragment
   (`infrastructure/event-fabric/probe.stream.json`) are in the tree and change no
   deployment: the fragment is in the broker's catalogue only while `probe_stream`
   is true. `wave1204-B130-R12-FABRIC-8092-probe-stream-flag-protected.patch` declares
   that flag (false everywhere) and layers it on the desk-operations merge, so it
   applies after `wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch`.
   With both flags false the broker's catalogue is the committed file byte for byte.
   The probe is a person's act, not a pipeline's: turn the flag on for one apply, run
   the node's probe mode, read the archive, turn it off. The probe mode is
   `wave1204-B130-R12-FABRIC-8092-node-probe-archive-apps.patch` (decision 33.333): the
   subcommand `qip-edge-node probe-archive` sends one marked record to `probe.local`,
   sends the identical request again as a retry, requires the broker to answer the
   second at the same offset with the high watermark unmoved, and reads the archive
   watermark every 500 ms for at most 20 s. Its three answers are PROVEN, UNMEASURED
   (the bound passed; not a failure) and REFUSED (the broker kept the retry twice, or
   refused the probe). The node image must be baked again after the patch. Then
   `PROJECT=<id> ZONE=<zone> INSTANCE=<node vm> scripts/post-deploy/fabric-archive-probe.sh`
   runs it over IAP SSH as the node's own unit environment and identity (no operator
   identity is admitted by name, decision 33.494); `REQUIRE_PROBE=1` turns UNMEASURED
   into a failure. The retry here is the identical request resent, which is what a
   producer's retry is on the wire; the SDK's own retry loop is not exercised, because a
   second `FabricTransport` implementation to lose an acknowledgement is refused by a
   guard.

11. **R12-FABRIC-9182 (decisions 33.333 and 33.511, reader r111): the daemons' partition
   ceiling.** `wave1204-B130-R12-FABRIC-9182-daemon-partition-boundary.patch`, an apps
   patch (33.333): qip-fabricd's and qip-ledgerd's config tests parse 1 and 1024 and
   require them admitted before the refusals, so `>=` written for the `>` that refuses
   a count past the ceiling fails. It touches only those two `config.rs` files, applies
   on its own and in either order with `wave1204-B130-R12-FABRIC-1027-fabricd-service-listener-apps.patch`
   (the same file), and changes no behaviour of either daemon. That the two constants
   are the module's ceiling is held separately by
   `fabric_partitions.rs::the_module_partition_ceiling_is_the_one_fabricd_and_ledgerd_enforce`.
   The daemons' binaries are rebuilt from the tree with it applied; nothing is deployed
   by it.

12. **R12-LEDGER-5018 (decisions 33.473 and 33.515, reader r113): the ledger reads the
   desk-operations stream.** `wave1204-B130-R12-LEDGER-5018-ledger-operations-pair-protected.patch`
   gives `modules/ledgerd` the variables `fabric_operations_stream` and
   `fabric_operations_partitions`, written by its start-up script as
   `QIP_LEDGER_FABRIC_OPERATIONS_STREAM` and `_PARTITIONS` under one condition, both or
   neither, and refuses at plan a stream with no count, a count with no stream, a name
   that is the outcomes stream, a name carrying shell syntax, and a count outside
   1 to 1024. The root passes the pair exactly when `desk_operations_stream` and
   `desk_ships_to_fabric` are both true, with the name and count of the catalogue
   fragment the broker is handed, and passes nothing in the other three combinations.
   Until it, the module wrote neither name, so turning the shippers on filled a stream
   no ledger read and no `inventory:<location>` account took a debit.
   **Order.** It applies after `wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch`
   (it reads `var.desk_operations_stream` and the fragment local that patch adds) and
   after the seven ledger apps patches, in this order:
   `wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch`,
   `wave1204-B27-R12-LEDGER-8141-export-job.patch`,
   `wave1204-B135-R12-LEDGER-5014-cli-lineage.patch`,
   `wave1204-B135-R12-LEDGER-5014-ledger-export.patch`,
   `wave1204-B135-R12-LEDGER-5014-fill-events-route.patch`,
   `wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch`, then
   `wave1204-B135-R12-LEDGER-5018-operations-stream-consumer.patch`.
   The pair patch follows the last of them because `ledger_arms.rs` fails on a constant the binary reads that the script does not
   write, and `ledger_start.rs` hands the rendered file to `LedgerConfig::parse`, which
   only the consumer patch teaches the pair. It also adds `QIP_LEDGER_EXPORT_KEY` to
   `ledger_arms.rs`'s unarmed-after-patches list, because the chain before it left
   that constant (the direct form of the export signing key, which the binary refuses to
   read) in neither list. Applied alone it applies textually and `ledger_start.rs` does
   not compile; that is the order, not a defect. No flag is set and nothing is applied
   by it: the ledger reads the pair at its next start, an act that follows the owner's
   apply of the two flags.

   **The receipt check's fetch (decisions 33.515, 33.517 and 33.518).** The same register
   entry's receipt check, `wave1204-B135-R12-LEDGER-5018-receipt-check.patch` (after
   `wave1204-B80-R12-SEC-10157-drill-held-crate.patch`, as before), carries
   `scripts/game-day/ledger-receipt-fetch.mjs`:
   `node scripts/game-day/ledger-receipt-fetch.mjs --node <vm> --zone <zone> --project <project>
   --ledger https://<ledger address>:8090 --server-name <the ledger's certificate name>`.
   Its two reads, `/api/v1/ledger/postings?account=inventory:<location>` and
   `/api/v1/ledger/trial-balance`, are made on the node by the same read as the lineage
   check's (item 13), and handed to the check. The location is the committed plan's
   `commerce.logistics.warehouse` in `data/breadth/dev-commerce-paper.json` (the name the
   desk books a receipt into), never a route city and never typed: `--location` only
   confirms it. Any fault in reading is a failed check (exit 1) and never UNMEASURED: a
   node that cannot be reached, a refused certificate, a timeout, a non-200, a cut or
   empty body, a wrong content type. The postings route carries no operation kind, so
   the check counts every debit into the account and a returned unit counts as a
   receipt; the record's `limits` says so, and the row claims a debit exists, not that
   a receipt does.

13. **R12-LEDGER-5018 and R12-LEDGER-5014 (decisions 33.517 and 33.518): the one node-side
   ledger read.** The ledger's read API admits a caller by the name on its CA Service
   workload certificate, and the node's certificate key exists only in the node's memory
   (ADR 0112), so the read runs where the certificate is: on the node, over IAP SSH, as the
   node. `wave1204-B130-R12-LEDGER-5018-node-ledger-read-apps.patch` (decision 33.333,
   an apps patch) adds `qip-edge-node ledger-read --ledger https://<address>:<port>
   --server-name <the certificate name> --read trial-balance|fill-events|postings
   [--account inventory:<location>]`: three GETs and nothing else (it cannot be pointed at
   the ledger's one write route), a verified server name (the certificate carries a DNS name
   and the ledger is reached by address; `qip_transport::TlsHttpClient::send_as` checks the
   stated name in full), explicit 10-second timeouts, a 1 MiB body bound, and an answer that
   prints the status, the content type and the byte count before the body so that a refused
   read cannot be mistaken for an empty one and a cut one can be seen. It applies after
   `wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch` and after
   `wave1204-B130-R12-FABRIC-8092-node-probe-archive-apps.patch` (it uses that patch's
   `fabric_link`; the walk patch goes before the probe patch, because both edit the same
   dispatch). The node image is baked again after it. **Two things the node needs.** It must be
   admitted to read, which item 14 does and the tree does not yet (it admits qip-api alone
   until that patch), without being admitted to acknowledge a custody halt. And it must be
   told nothing else: the ledger's address and certificate name are arguments of the check,
   not node configuration. The node runs the command as its own unit (`sudo systemd-run --pipe --wait
   --uid=qip-node -p EnvironmentFile=/etc/qip/execution-node/node.env
   /usr/local/bin/qip-edge-node ledger-read ...`, the archive probe's shape); a test pins
   that user, environment file, binary and the node's CA-issued certificate setting to the
   execution-node startup template. The checks that use it are
   `scripts/game-day/ledger-lineage-check.mjs` (item 5 of the lineage register; `--node
   --zone --project --ledger --server-name`) and `scripts/game-day/ledger-receipt-fetch.mjs`
   (item 12). Nothing here is applied or deployed.

14. **Decision 33.519: the nodes read the ledger and do not acknowledge for it.** The read
   API is not read-only for an admitted peer: `POST /api/v1/ledger/custody-halts/ack` is
   checked only against the one admission list, so admitting the nodes to read would have let
   every node acknowledge a custody halt. Two held patches split it, and the nodes are
   admitted only by the second, so there is no tree in which they read on one list.
   (a) `wave1204-B130-R12-LEDGER-5018-ledger-ack-peers-apps.patch` (decision 33.333, apps):
   `QIP_LEDGER_ACK_PEERS`, an optional list that must be a subset of
   `QIP_LEDGER_ADMITTED_PEERS` (the daemon refuses a name the read list lacks, naming it),
   checked on the acknowledgement route alone; a node's identity gets 403 there and 200 on a
   read, and unset leaves the acknowledgement to every admitted peer, as it was. It applies
   after the seven ledger apps patches (item 12 lists their order).
   (b) `wave1204-B130-R12-LEDGER-5018-ledger-read-peers-protected.patch`, after (a) and after
   `wave1204-B130-R12-LEDGER-5018-ledger-operations-pair-protected.patch`: the module's
   `ack_peers` variable (a subset of `admitted_peers`, refused otherwise) written as the
   environment line under its own condition, and the root's `ledger_admitted_peers` (qip-api
   and the execution nodes) beside `ledger_ack_peers` (qip-api alone), with plan tests both
   ways. The node's `ledger-read` (item 13) is served by that admission and by nothing the tree
   carries today: until (b) the tree admits qip-api alone, and the fetch of item 13 is refused at
   the ledger's handshake. `ledger-read` sends GET only, to three paths held in a constant,
   and refuses anything else before a socket opens.
   (c) Decision 33.523: the execution-node module opens one egress rule to the ledger's read
   address on one port (a single /32, count 0 without an address), and (b) also passes that
   address from the root and grants the execution zone `["append","read"]` on the ledger.
   (d) Decision 33.525 (the postings defect found in 33.523): the ledger's `postings` route
   scanned cell chains only, so a receipt booked through `record_operation` answered `no postings
   found` and the receipt check of item 12 could never leave UNMEASURED.
   `wave1204-B130-R12-LEDGER-5018-postings-serve-operations-apps.patch` (ledgerd, decision
   33.333, after (a) and before the pair patch) adds `LedgerStore::operation_events` and makes
   the same route append `operation:<hex operation id> debit|credit <amount> <unit>` lines,
   only for the whole range (`from` 0, `to` unbounded: an operation has no delivery offset, so
   a bounded range still answers none). No new route, so the node's `ALLOWED_PATHS` stays three
   and the fetch's URL is unchanged; `wave1204-B135-R12-LEDGER-5018-receipt-check.patch` now parses
   the new line shape and states in `limits` that the route names the operation and not its kind.
   Until (d) is applied the old `known_gap_...` test in `commerce_receipt_ledger.rs` holds the
   gap; the patch replaces it with a test that a booked receipt is served.
   **The paper-trading boundary is intact, and this adds
   no order path:** the Terraform
   refusal of the three live autonomy values in `variables.tf`, `AutonomyLevel::deployable`
   in `qip-api`, `qip-fastbrain` and `qip-deepbrain`, and `qip-edge`'s `Cell` (no constructor
   taking a ceiling other than paper trading) with `qip-cost-router`'s `Determinism::Required`
   arm are untouched; the ledger's read API holds no order and the node's read constructs no
   `Placer`.

## Lane B133, round 4 addendum (reader round r97)

- `docs/blueprint/lanes/wave1204-B133-R12-OBS-9162-ledgerd-idle-lag-apps.patch`
  (decision 33.333), standalone: the ledger's empty poll records a lag of zero,
  so an idle ledger writes `qip_ledger_lag_checks_total` and
  `scripts/post-deploy/ledger-slo.sh` can report the commit series UNMEASURED
  instead of failing on a ledger it cannot tell from an unscraped one. Before
  this patch the counter moved only when a batch arrived. Now in the tree
  (2026-12-23); no apply step.

- `docs/blueprint/lanes/wave1204-B133-R12-OBS-9146-broker-bake-envoy-protected.patch`
  (R12-OBS-9146, on the workflow sequence right after the broker bake it edits):
  the broker's bake stages the attested vendored Envoy as `payload/envoy`, lists
  it in the manifest and the provenance, and `provision.sh` installs and runs it.
  Without it a dev broker with a managed log exits "envoy is missing from the
  boot image" at every start. The boot image must be baked again after applying it
  (`image-broker.yml`), and `event_fabric_broker.boot_image` replaced by the new
  self-link, which is the owner's act.

- `scripts/post-deploy/manifest-round-trip-via-node.sh` (R12-DATA-8014, round 5):
  names where `manifest-round-trip.sh` runs on a committed configuration. The
  script needs `QIP_GCP_ENDPOINT` to be an address something serves; the only
  committed server of the Google bootstrap is the loopback Envoy `gcp`
  listener on 127.0.0.1:9101, beside the execution node and the ledger VM. The
  wrapper forwards a local port to that listener over an IAP SSH tunnel
  (`-N -L`, no remote command, no token) and runs the script against it. A
  person runs it after the node or the ledger VM exists; nothing in a pipeline
  does. Until a node is applied the check cannot run, which is why the claim is
  a post-deploy check and not deploy-ready.
- `scripts/post-deploy/warehouse-load.sh` (R12-DATA-8127, round 5): an empty
  table is reported UNMEASURED, exit 0, only when `EVALUATIONS=0` (the deep
  brain's `qip_belief_evaluations` gauge) says nothing has resolved, because
  then no row was owed. `REQUIRE_ROWS=1` restores the strict failure. An empty
  table with evaluations above zero, or with no figure given, still fails with
  "no load has landed". The warehouse arm's `QIP_GCP_ENDPOINT` is pinned to the
  deep brain's sidecar listener by `warehouse_isolation`.

## wave1204-B25 round 5: R12-RISK-4115 cycle-driven grading, R12-CAPITAL-9047 funding stage test

R12-RISK-4115: the regime a claim is graded in is now read by a cycle, not
stated. Two cycles (the first approves a thesis and opens its claim, the second
at the claim's horizon has LEARN grade it) leave the confidence governor's
graded set at the regime `market_regime` read off the tape, and an attested
grant for a thesis in any other regime is narrowed by the regime-mismatch
factor. The thesis's own regime is still stated at the construction, because
the second cycle's panel does not approve a second thesis; the claim is
DEPLOY-READY on the same release acts as R12-RISK-4112 (the funding-route,
spent-nonce-journal and operator-presence-wiring patches in order, then the
decision 33.288 key enrolment), since the grant arm is dormant until operator
presence exists.

R12-CAPITAL-9047: the funding figure now has a stage test. A weekday cycle
before the cut-off plans a move; with no floor the plane is told zero unfunded,
with a floor equal to the plan's liquidity the treasury refuses the move and
the plane is told that move's amount. The release acts for the floor are
unchanged and are not written here: the root variable and the tfvars line that
carry `QIP_TREASURY_RESERVE_FLOOR` are a person's.

## wave1204-B25 round 5: R12-RISK-4096 quote gate, R12-EXEC-1169 slice 3

R12-RISK-4096 (decision 33.360): the platform refuses an order on an instrument
whose market snapshot holds no price, journaled under the quote-availability
control; a trade, a quote or a bar close admits it, and an order admitted on a
bar close alone is a finding in the log. The library change and its 114
fixtures are in the tree. One fixture sits in apps source, which no agent edits:
`wave1204-B25-R12-RISK-4096-quote-gate-fixture-qip-api.patch` seeds the observed
close in the qip-api main.rs test that admits the first order into the committed
catalogue. It applies as patch 7, after the six listed under R12-RISK-4112
as patch 8, after the api_boundary patch (order 1 to 8, `git apply --check` clean in that order on a fresh worktree). A deployed qip-api that
holds no price input refuses every order it is asked to place, which is the
posture decision 33.441 already accepts for grants.

R12-EXEC-1169, slice 3 of R12-EXEC-5080: the library halves are another
lane's and are merged (`MarketFactory::route_fills` and the simulated venue
consuming the depth a fill takes); the kernel's call into `route_fills`, from
the one submission path every order passes, is this lane's and is proven in
`breadth.rs` (a buy debits the inventory once, the venue's resting depth equals
the inventory left, a sale debits nothing). It fires in no deployment until a
person does two things the owner has kept off: commit a breadth plan whose
factory section creates a market (dev's `market_factory` stays null), and list
the created product in the catalogue universe, because an order on an
instrument outside the universe is refused as malformed before any fill exists.

## wave1204-B25 round 5, reader r98: 4112 scanner, 4114 catalogue scan, 4116 guards

Patch order is now 1 to 6 as before, then
`wave1204-B25-R12-RISK-4116-api-boundary-reviews-protected.patch` as patch 7,
`git apply --check` clean in that order on a fresh worktree. Patch 4
(`...joint-tail-reserve-roots-apps.patch`) was regenerated: its guard now
judges the call against the **last** binding of `platform` that is not built
from the previous one (the root wraps the served platform as
`Arc::new(Mutex::new(platform))`, which is the same value), and refuses an
attribute directly above the call.

The api_boundary patch (a protected guard suite, so a patch) is the finding
behind r98's "reconcile patch 4 with api_boundary": with patches 1 to 6
applied, `api_boundary` failed three tests, and not only on the setter. The
funding route, `fund_user_as`, `record_operator_nonce_spent`, `declare_treasury`,
`set_joint_tail_reserve_applied`, `apply_treasury_declaration(_from)` and
`attest` were all unreviewed there. Patch 7 reviews each with its reason and
names the typed intent it raises; 10 tests pass on the patched tree, and
dropping any one entry fails its own test.

R12-RISK-4112, R12-RISK-4114: the dormancy of qip-api's grant arm is held by
`qip_acceptance::price_inputs` (catalogue read outside the brains' entries by
marker, `locals` included; every call that observes records into
`platform` in qip-api sources, with the one feed route allowed by file, method
and the `feed.sense(` that precedes it). Adding a price input to a `locals`
map merged into the api entry now fails; before, it passed.

## Lane B135 round 9 (decisions 33.471, 33.472)

- **9182 (33.471, superseded by 33.479 on 2026-12-19: the module now holds one broker to half its journal whatever the count, so the division described next is withdrawn):** the broker module divides the sustained peak by the declared broker count and holds one broker's share to 50% of the journal throughput; a count of zero is refused while the catalogue declares streams; three brokers are not required. tftest: one broker refused at a 100 MB/s peak, the same catalogue admitted at three, empty addresses refused. Terraform was not run by this lane.
- **5014 (33.472):** no start-up template patch is needed. The execution node's template already writes `QIP_FABRIC_URL` whenever `fabric_url` is non-empty, and the root derives it from the broker's Reflex interface plus `execution_nodes_enabled`; both arrive with the node-enable patch, the broker patch, the token patch and the Reflex patch, in that order. `release_step_patches::the_node_is_told_the_brokers_url_once_the_node_and_broker_patches_have_applied` holds it. Once the node runs, the lineage check's exit 3 ("ledger booked no fills") is a failed release check, not an unmeasured one.

## Lane B133, round 6 (reader r100, decision 33.464)

- `docs/blueprint/lanes/wave1204-B133-R12-OBS-3118-metrics-export-protected.patch`
  (R12-OBS-3118, R12-OBS-10057), applied after the Spanner and Monitoring egress
  patches and the two deep-brain manifest patches, last in the B133 chain. Reader
  r100 refuted both rows on one ground: no committed configuration set
  `QIP_METRICS_EXPORT_PROJECT`, so the exporter never started. The patch:
  - declares the root variable `metrics_export_location` (null = off) and sets it
    to the dev region in `environments/dev/terraform.tfvars`;
  - renders `QIP_METRICS_EXPORT_PROJECT`, `_ENDPOINT` (the egress proxy's `gcp`
    listener, loopback) and `_LOCATION` into `qip-api` and `qip-deepbrain` only,
    in the catalogue and in the two dev manifests the gitops suite holds equal to
    it. `qip-fastbrain` takes none of it: ADR 0024 gives it no egress proxy;
  - adds `terraform_data.metrics_export_route`, a precondition that refuses the
    location when the bootstrap the sidecar mounts has no Monitoring route or
    either pushing workload carries no proxy;
  - ends the `manifest_wiring` exceptions for those three variables on those two
    binaries (the interval stays excused: it is left to the exporter's default),
    and adds `tests/metrics-export.tftest.hcl`, planned both ways.
- The grant needs no new line. `modules/cloudrun` gives every workload identity
  `roles/monitoring.metricWriter` unconditionally, and
  `the_metrics_export_patch_starts_the_push_on_the_api_and_deep_brain_behind_a_route_and_a_grant`
  pins that it stays unconditional. Adding a second grant would be the quiet
  widening the module's own comment refuses.
- `scripts/post-deploy/central-metrics-export.sh` reads the pushed series back
  from Cloud Monitoring (`custom.googleapis.com/qip/<series>` on `generic_task`)
  and fails if the exporter's failure counter has points. It is the only evidence
  that a point arrived; nothing in the tree can show that without an apply.
  Two stateful central alert series (`qip_central_outcome_backlog_orders` and
  `qip_belief_brier_score`) are marked not-read-back in the script with the
  event each needs.
- `docs/blueprint/lanes/wave1204-B133-R12-OBS-3118-gate-flip-protected.patch`
  (R12-OBS-3118, R12-OBS-10057) is the gate flip, a distinct release act after
  the read-back. Order: apply the B133 chain including the metrics-export
  patch; `infra.yml up` for dev and let the services serve; run
  `scripts/post-deploy/central-metrics-export.sh`; then apply the gate-flip
  patch (dev sets `workload_metrics_exist = true` and its comment names the
  pushed type and the read-back script) and re-apply dev. Dev is the only
  environment it changes; test, stage and prod stay off.
- `scripts/post-deploy/fabric-quorum.sh` (R12-OBS-9146) follows decision
  33.467: with zero committed acknowledgements it reports UNMEASURED and exits
  0; the release step runs it with `REQUIRE_ACKS=1` after
  `node-enable-newyork-1-protected.patch` and the node's first passes. The
  broker's bake installs the attested Envoy into the boot image
  (`wave1204-B133-R12-OBS-9146-broker-bake-envoy-protected.patch`), so the
  managed-log broker applies only after the re-bake.


## Lane B135 round 11 (decisions 33.473, 33.475, 33.476): the operations stream

- **In the tree:** `qip-desk-ship` now ships the desk's ledger operations on a producer of their own, bound to `desk-operations.local`, whenever the catalogue it was handed declares that stream. It refuses to start unless that catalogue grants `reflex:<chain>` produce there (decision 33.491 retired the `desk-operations-<service>` identities); a catalogue that does not declare the stream leaves the operations on the P1 stream, which is every environment while `desk_operations_stream` is false. `qip-kernel`'s `operations_batch` stamps the P2 schema id the broker registers for that stream, and `qip-events` carries `DESK_OPERATION_RECORDED`, the same topic bound to P2: a topic is opened under one class, so the P1 constant refuses it on a P2 stream. The fragment gives the stream two produce grants (`reflex:desk`, `reflex:desk-deep`) and the ledger's one consume grant.
- **Apps patch, register position 7 of the ledger apps patches:** `wave1204-B135-R12-LEDGER-5018-operations-stream-consumer.patch`, after the six in round 3/4's order (B133 metrics-listener, B27, cli-lineage, ledger-export, fill-events-route, journal-export-walk). It adds `QIP_LEDGER_FABRIC_OPERATIONS_STREAM` and `QIP_LEDGER_FABRIC_OPERATIONS_PARTITIONS` (a pair or nothing; never the outcomes stream), a second worker set opened as P2 with its own status map (`Running::operations_statuses`), a decoder that reads operations under their P2 binding and refuses anything else arriving on that stream, and the chain test `vertical_slice_operations_stream`. The module does not set the two variables yet: reading the stream is a release act that follows `desk_operations_stream`.
- **Finding, unresolved:** the shipper's settings still require a bearer token (`BearerToken::resolve`; the transport has no constructor without one), and `desk_ships_to_fabric` issues none (33.473). A deployed shipper therefore stops at start-up for want of `QIP_FABRIC_TOKEN`. Either the transport and settings admit no token on a mutual-TLS link (the broker already ignores it for a mapped SAN) or a token is issued; this lane has not chosen.

## Lane B135 round 12 (decisions 33.485, 33.487): the node's plan, and the catalogue variable's name

- **33.485:** the shipper's catalogue file variable is `QIP_DESK_SHIP_CATALOGUE_PATH` everywhere (the module accepts a file variable only as `^QIP_[A-Z0-9_]*_PATH$`); an acceptance test reads the module's own rule.
- **33.487, in the tree:** `modules/execution-node` takes `strategy_plan_content` and writes it base64 to `strategy_plan_path` before the node starts (refused without a path); the root reads the committed file a node's `strategy_plan_source` names, `try`-guarded until the protected patch adds the attribute. `qip-edge-node`'s `features` suite runs the committed plan through `run_pass` on the simulated feed under marketable pricing and asserts the fill.
- **33.487, protected patch, applies after `node-enable-newyork-1-protected.patch`:** `wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch` sets dev's node `default_pricing = "marketable"`, `strategy_plan_path = "/etc/qip/strategy-plan.json"` and `strategy_plan_source` to `backend/crates/apps/qip-edge-node/fixtures/slice-strategy-plan.json`, and adds `strategy_plan_source` to the root `execution_nodes` object. Held by `release_step_patches::the_node_plan_patch_gives_the_dev_node_the_committed_plan_and_marketable_pricing`, which also loads the plan through the node's own parser as one strategy.
- **Open:** the plan is the slice fixture (one strategy, one subject, microprice rule, no inline model); the plan with an inline model that 33.191 describes (R12-MODEL-9009) is not committed. The lineage check's "exit 3 only when the node had an input" is not built: it needs a statement of what the check reads to know the node had one.

## Lane B135 round 13 (decisions 33.268, 33.490, 33.491): tokens, identities, the broker's table

- **33.491 (identity):** the shippers present `reflex:desk` (qip-fastbrain) and `reflex:desk-deep` (qip-deepbrain), the identities they already hold on the outcomes stream; the fragment grants those two produce on `desk-operations.local` and the ledger its one consume grant. The `desk-operations-<service>` identities are retired. The shipper checks `reflex:<chain>` on both streams.
- **33.490 (token):** `desk_ships_to_fabric` creates `qip-fabric-token-desk-fastbrain` and `qip-fabric-token-desk-deepbrain`, mounts each as `QIP_FABRIC_TOKEN_FILE` on its service alone (merged at the `module "cloud_run"` call), and a protected patch, `wave1204-B135-R12-LEDGER-5018-shipper-token-hashes-protected.patch` (after the B23 token patch), files OWNER-FILLS placeholders for their hashes in dev's broker `identities` map. The release seeds each secret and replaces each placeholder with the sha256 of the seeded token; the broker module refuses the plan until it does.
- **33.268 (the table), apps patch:** `wave1204-B135-R12-SEC-8100-fabricd-peer-accounts.patch` (qip-fabricd `config.rs` and `lib.rs`, plus the broker template's one setting line; applies on a clean tree and after the B133 mirror-objectives and B133 cicd manifest patches) adds `QIP_EVENT_FABRIC_PEER_ACCOUNTS_PATH`, refuses a deployed mutual-TLS listener without it and a plaintext one with it, reads it with `PeerAccounts::parse` (in the tree) and hands it to the service. In the tree, `modules/event-fabric-broker` takes `peer_accounts` (refused empty, malformed or one identity for two names) and writes `/etc/qip/fabricd-peer-accounts`; the root renders ledger, shippers and execution nodes from the requesters' account ids. **The setting that names the file is in the patch, not the tree:** `infrastructure.rs`'s guard (every setting the template writes is one qip-fabricd reads) refuses a template naming a setting the committed binary does not read, so the setting, the reader and the broker's start-up refusal arrive in one change and an image that has the reader is never started without the file.
- **Known limit:** every execution node is filed under `reflex:cell-local`, the one cell grant the committed catalogue names; a second node needs its own grant in the catalogue first and the module's uniqueness validation says so at plan.

## wave1204-B25 round 5, decision 33.489: the quote gate's call site is a kernel patch

Integration gate g93 failed qip-api's own test
`the_first_order_into_a_catalogued_universe_is_admitted_and_a_sector_past_the_cap_is_still_refused`
("no quote, trade or bar for ..."): the call site in `submit_released` was in
the tree and the fixture that seeds a close in qip-api's `main.rs` was a patch
(apps source is patch-only, decision 33.333). The call site is now out of the
tree. What stays: the predicates (`order_without_quote`, which now needs a
positive close of the last bar and refuses a zero close rather than clamping it;
`order_priced_on_a_bar_only`), the bar finding, `refuse_for_quote`, the 114
fixture seeds and `quote_gate.rs`.

The release step applies, after the six patches listed under R12-RISK-4112 and
the api_boundary reviews (the B25 api chain, ten patches in all):

8. `wave1204-B25-R12-RISK-4096-quote-gate-call-site-kernel.patch`: the call in
   `submit_released`, the refusal tests `tests/quote_gate_refusal.rs`, and the
   removal of the `allow(dead_code)` on `refuse_for_quote`. It must come
   before 9. Applied without 9, qip-api's catalogue-admission test fails: that
   is the state g93 found.
9. `wave1204-B25-R12-RISK-4096-quote-gate-fixture-qip-api.patch`: seeds the
   close in that test.
10. `wave1204-B25-R12-RISK-4096-composition-root-refusal-qip-api.patch`: a
    qip-api test that its platform, assembled with no price input, refuses an
    order on a catalogue instrument under `quote-availability` and counts it.

Applying 8, 9 and 10 to the tree, `cargo test -p qip-api --no-fail-fast` and
`cargo test -p qip-kernel --test quote_gate --test quote_gate_refusal` are
green; with 8 alone the qip-api bin test fails. A deployed qip-api with no
price input refuses every order once 8 lands: the posture decision 33.441
already accepts for grants.


## Lane B135 round 14 (decisions 33.497, 33.498; the chain test)

- **33.497, the lineage check's exit 3.** An empty fill export now exits 3 only when the node raised a signal: the check reads the node's own `/metrics` (over IAP SSH with `--node <name> --zone <zone> --project <project>`, port `--health-port`, default 8080, the execution node's `health_port`; or a captured copy with `--node-metrics <file>`), sums `qip_edge_signals_raised_total` across every kind, and fails the release only above zero. Zero, absent or unreadable is `unmeasured`, exit 0, with `node_input` in the record. A `--node-env` copy is not the input. Mutations fired: always exit 3, last kind only, ssh exit status ignored.
- **33.498:** the slice fixture is the committed paper plan for R12-LEDGER-5014; the inline-model plan swaps in under R12-MODEL-9009.
- **Chain test:** `release_step_patches::the_whole_node_and_broker_patch_chain_applies_in_order_on_the_current_tree` applies node-enable, 5075, broker, token, reflex, node-plan and shipper-hash patches in order on the current tree and names the patch that stops; the plan-content `main.tf` line sits above 5075's anchor and the shipper-token secrets entry above the mesh-token patch's, so neither stales them. The shipper-hash patch is registered after the node-plan patch. Whole binary on the merged tree: 109 passed, 0 failed.
- **Not run by this lane:** Terraform 1.9.8 (no binary here; the earlier download was refused by the sandbox). The execution-node `deployment.tftest.hcl` runs and the broker module's new runs are for the orchestrator to run and quote.

## Lane B135 round 11 (decisions 33.473, 33.475, 33.476): the operations stream

- **In the tree:** `qip-desk-ship` now ships the desk's ledger operations on a producer of their own, bound to `desk-operations.local`, whenever the catalogue it was handed declares that stream. It refuses to start unless that catalogue grants `desk-operations-<service>` (`operations_identity`) produce there; a catalogue that does not declare the stream leaves the operations on the P1 stream, which is every environment while `desk_operations_stream` is false. `qip-kernel`'s `operations_batch` stamps the P2 schema id the broker registers for that stream, and `qip-events` carries `DESK_OPERATION_RECORDED`, the same topic bound to P2: a topic is opened under one class, so the P1 constant refuses it on a P2 stream. The fragment gives the stream two produce grants (fastbrain, deepbrain) and the ledger's one consume grant.
- **Apps patch, register position 7 of the ledger apps patches:** `wave1204-B135-R12-LEDGER-5018-operations-stream-consumer.patch`, after the six in round 3/4's order (B133 metrics-listener, B27, cli-lineage, ledger-export, fill-events-route, journal-export-walk). It adds `QIP_LEDGER_FABRIC_OPERATIONS_STREAM` and `QIP_LEDGER_FABRIC_OPERATIONS_PARTITIONS` (a pair or nothing; never the outcomes stream), a second worker set opened as P2 with its own status map (`Running::operations_statuses`), a decoder that reads operations under their P2 binding and refuses anything else arriving on that stream, and the chain test `vertical_slice_operations_stream`. The module does not set the two variables yet: reading the stream is a release act that follows `desk_operations_stream`.
- **Finding, unresolved:** the shipper's settings still require a bearer token (`BearerToken::resolve`; the transport has no constructor without one), and `desk_ships_to_fabric` issues none (33.473). A deployed shipper therefore stops at start-up for want of `QIP_FABRIC_TOKEN`. Either the transport and settings admit no token on a mutual-TLS link (the broker already ignores it for a mapped SAN) or a token is issued; this lane has not chosen.

## Lane B135 round 12 (decisions 33.485, 33.487): the node's plan, and the catalogue variable's name

- **33.485:** the shipper's catalogue file variable is `QIP_DESK_SHIP_CATALOGUE_PATH` everywhere (the module accepts a file variable only as `^QIP_[A-Z0-9_]*_PATH$`); an acceptance test reads the module's own rule.
- **33.487, in the tree:** `modules/execution-node` takes `strategy_plan_content` and writes it base64 to `strategy_plan_path` before the node starts (refused without a path); the root reads the committed file a node's `strategy_plan_source` names, `try`-guarded until the protected patch adds the attribute. `qip-edge-node`'s `features` suite runs the committed plan through `run_pass` on the simulated feed under marketable pricing and asserts the fill.
- **33.487, protected patch, applies after `node-enable-newyork-1-protected.patch`:** `wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch` sets dev's node `default_pricing = "marketable"`, `strategy_plan_path = "/etc/qip/strategy-plan.json"` and `strategy_plan_source` to `backend/crates/apps/qip-edge-node/fixtures/slice-strategy-plan.json`, and adds `strategy_plan_source` to the root `execution_nodes` object. Held by `release_step_patches::the_node_plan_patch_gives_the_dev_node_the_committed_plan_and_marketable_pricing`, which also loads the plan through the node's own parser as one strategy.
- **Open:** the plan is the slice fixture (one strategy, one subject, microprice rule, no inline model); the plan with an inline model that 33.191 describes (R12-MODEL-9009) is not committed. The lineage check's "exit 3 only when the node had an input" is not built: it needs a statement of what the check reads to know the node had one.


## Lane B135 round 15 (decision 33.467): the commerce-receipt check

- **Ships as a patch, `wave1204-B135-R12-LEDGER-5018-receipt-check.patch`, applied after the sandbox drill's `wave1204-B80-R12-SEC-10157-drill-held-crate.patch`** (both grow the accepted-tooling list to a new length and add an import to the same harness file, so in the tree the B80 patch's context stops applying). `scripts/game-day/ledger-receipt-check.mjs --trial-balance tb.json --postings postings.txt [--location <name>]` reads two answers of the deployed ledger's read API (`/api/v1/ledger/trial-balance` and `/api/v1/ledger/postings?account=inventory:<location>`, fetched under the caller's certificate). **UNMEASURED, exit 0,** while the inventory account holds no debit (no receipt booked yet); **held** with a debit and every unit of the trial balance zero; **failed, exit 1,** when a unit does not close, a posting line cannot be read, or a receipt exists and the trial balance is unreadable or empty. It runs after the operations stream is read by the ledger (round 11's patch) and a dev commerce receipt has been booked on the desk; it does not itself produce one. Spec 5 pass; mutations fired: credits counted as receipts, open units passing, an unreadable trial balance passing, the unmeasured arm removed.

## Lane B135 round 16: the broker's refusal of a bad table

- `wave1204-B135-R12-SEC-8100-fabricd-peer-accounts.patch` now also carries `qip-fabricd/tests/peer_accounts.rs`: a broker told to read the table does not start when the file is missing, malformed (a two-field row) or empty, and the same configuration with a good table starts. Mutation fired: `PeerAccounts::parse(..).ok()` in `start` (a bad table becomes no table). Not claimed: reading the file with `unwrap_or_default` still refuses (the empty text is an empty table), so that mutant is equivalent. B130's `qip-fabricd` service-listener patch still applies after it.

## Lane B135 round 17 (R12-RISK-4116 tests; R12-RISK-4096 door test and placement check)

- **R12-RISK-4116, in the tree:** `qip-kernel/tests/stress.rs` only. The hedged long-short pair is held to the library's worst on the all-long pair of the same gross exposure; the single short is asserted independently of qip-survival (exposure x tape rise x amplification, plus the same-draw unit-loss ratio); a new `run_cycle` test reports and journals `synthetic-1`, `synthetic-2` and `synthetic-joint` for a short and a hedged book. Mutations fired and restored: short-leg sign flip in `qip-survival/src/tail.rs`, `SYNTHETIC_AMPLIFICATION` at `(1.25, 2.0)`, the `generated_world_episodes` call, the `survival_worlds` call.
- **R12-RISK-4096, kernel patch, applied directly after register position 8:** `wave1204-B135-R12-RISK-4096-quote-gate-door-test-kernel.patch`. It adds the unit test `a_to_flat_unwind_on_an_instrument_nothing_has_priced_is_refused_at_the_shared_door` in `platform.rs` (a to-flat unwind of a held, unpriced lot through `submit_released`; the refusal must be the quote gate's) and deletes `a_cycle_over_instruments_nothing_has_priced_releases_no_order` from `quote_gate_refusal.rs`, which passed with the gate deleted. With patch 8 applied: the unit test passes; deleting the call in `submit_released` fails it; moving the call into `submit_order` fails it; `cargo test -p qip-kernel --test quote_gate_refusal` is 7 passed, 0 failed.
- **Static check:** `release_step_patches::quote_gate_placement` replaces the one exact `CALL_SITE` string. It refuses a gate named in `submit_order` or `submit_reasoned` (call, alias, closure, reflow), a gate not called in `submit_released`, and any production mention beyond the definition and `submit_released` (a wrapper method), for `refuse_for_quote` as well. Six displacements are refused and two admissions held; the checker's own mutations (comment stripping off, `refuse_for_quote` left out of the door names) fail the test.

### R12-RISK-4116: ADR 0685 revision (protected patch; accept and number)

`docs/adr/0*.md` is add-only under agent-policy, so the revised ADR 0685 ships as
`wave1204-B135-R12-RISK-4116-adr-0685-revision-protected.patch` and the release
step applies it beside the roots patch (patch 4) and the api_boundary reviews
(patch 7) of the B25 chain: the roots call `set_joint_tail_reserve_applied(true)`
and `api_boundary` names the setter, so the ADR describing them is revised in the
same step. The revised text keeps status Proposed: the owner accepts it and the
orchestrator numbers it in the shared index. It retitles the ADR, records
decisions 33.361 and 33.451, the first-read `JointTailReservePostureEntry` and
`replay_joint_tail_reserve_posture`, drops the "none does", "the setter must be
removed" and "Nothing compiled or tested" lines, and cites the `stress.rs` tests by
name. The `docs/adr/README.md` row is updated directly. Held by
`release_step_patches::the_adr_0685_revision_applies_and_names_the_roots_call_and_the_replay`.

### R12-RISK-4114/4112: the writer scan reads past a test seam

`price_inputs::code_above_the_tests` cut `platform.rs` at the first
`#[cfg(test)]`, and the test-only `desk_ledger_mut` stood among the shipped
methods, so every writer below it was unscanned (reader r113). `desk_ledger_mut`
moves into the test-seam block after every shipped method; the scan blanks
`#[cfg(test)]` items and reads the rest; `shipped_function_after_a_test_item`
refuses the placement; and no `platform/` directory or out-of-line `mod` hides a
file from the scans. Mutations fired: the old cut restored (the planted writer
below a seam is not found); `desk_ledger_mut` re-added above a shipped method
(`no_shipped_function_follows_a_test_item_in_the_platform` names the method
after it). The writer list stays `absorb_records`, `apply_corporate_action`: the
newly read tail held no third writer. The B25 chain applies in order on a fresh
scratch tree (`the_b25_api_patches_chain_in_order…`, ten patches, patches 8 to 10
being the quote-gate three).

### R12-RISK-4096: the paper borrow (decision 33.514)

In the tree (kernel, not a patch): `qip_kernel::paper_borrow` (the typed
platform-generated record, `committed()`, `lendable`), `Platform::declare_paper_borrow`,
the per-cycle refresh at SENSE and its journal entry, and LEARN's exit-cost
finding (`exit_cost`). A platform nothing declares on keeps refusing every short.

Release step, **after the B25 api chain's patch 7** (the api_boundary reviews;
it also applies after all ten): `wave1204-B135-R12-RISK-4096-paper-borrow-roots-apps.patch`
adds `platform.declare_paper_borrow(qip_kernel::paper_borrow::committed()?);` to the
three deployed roots after the joint-tail-reserve call, adds `"declare_paper_borrow"` to
`api_boundary`'s reviewed mutators, and adds `paper_borrow_roots.rs`, the scan that
holds each call to the whole statement at the top level of `fn run()` (13 tests; the
checker's refusals fire on a commented, quoted, aliased, nested, shadowed or
attributed call). With it applied: `cargo check -p qip-api -p qip-fastbrain
-p qip-deepbrain` clean; `paper_borrow_roots` 13 passed; `api_boundary` 10 passed.
Mutations fired: the call commented out in the fast brain; the call nested in an
`if true`; the `api_boundary` review dropped. Held in the chain by
`release_step_patches::the_paper_borrow_roots_patch_declares_the_record_in_every_deployed_root`
(drop the patch from the chain: fails).

The ADR for the record's meaning is the lane draft
`wave1204-B135-adr-paper-borrow-licence-record.md` (number to be claimed). Once the
patch applies, a deployed root can admit a short on paper; the paper boundary is
unchanged (the three layers: Terraform's `autonomy_ceiling` refusal,
`AutonomyLevel::deployable` in the three roots, `qip-edge`'s `Cell` and
`qip-cost-router`'s `Determinism::Required`).

### R12-GOV-6126 (decision 33.522): coordinated drafts in ACT, and the ageing tick

In the tree (not patches): `qip_execution_engine::oms::crossing_drafts`, the pure check
`submit_batch` now calls; ACT runs it over the cycle's prepared legs and refuses a
crossing pair (both legs, gate `coordinated_drafts`) before either reaches an adapter
(`a_cycle_refuses_two_legs_that_cross_before_either_reaches_an_adapter`; mutations: empty
crossing map; same-side counted as crossing); `Platform::age_open_orders` and
`qip_kernel::platform::OPEN_ORDER_AGEING_TICK` (half `DESK_ORDER_TTL`: 30 s).

Release step: `wave1204-B135-R12-GOV-6126-fastbrain-ageing-tick-apps.patch`, any time after
the tree and independent of the roots patch (it applies alone and after it). The
**qip-fastbrain** root's node loop cuts its inter-cycle sleep into slices of at most 30 s and
calls `platform.age_open_orders(..)` after each, so no order outlives its 60 s time to
live by more than one tick whatever `QIP_FASTBRAIN_CYCLE_INTERVAL_MS` is. It carries the
unit test `the_ageing_tick_is_half_the_time_to_live_and_a_long_sleep_is_cut_to_it` and the
scan `order_ageing_tick_root.rs`. Mutations fired: the call deleted; the tick set to the
whole time to live. Held in the chain by
`release_step_patches::the_fast_brain_ageing_tick_patch_cuts_the_sleep_and_ages_the_open_orders`.
The **qip-deepbrain** root holds a desk `Platform` too: `run_with` takes `&mut Platform`,
`step` calls `platform.run_cycle(now)`, it ships desk fills to qip-ledgerd under
`DESK_CHAIN`, and its committed cadence is 300 s, longer than the 60 s order time to
live. The tree holds the same tick there: `qip-deepbrain/src/node.rs` reads
`AGEING_TICK`, cuts its sleep into slices with `sleep_slices`, and calls
`platform.age_open_orders(clock.now())` after each. The unit test
`the_ageing_tick_is_half_the_time_to_live_and_the_deep_brains_sleep_is_cut_to_it` and the root
scan `order_ageing_tick_deepbrain_root.rs` hold it; mutations fired: the call deleted
(the scan fails); the call moved above the wait (the scan fails); the tick set to the
whole time to live (the unit test fails). The patch
`wave1204-B135-R12-GOV-6126-deepbrain-ageing-tick-apps.patch` mirrors the change and
needs no apply step where the tree already holds its added lines; held by
`release_step_patches::the_deep_brain_ageing_tick_is_in_the_tree_and_its_patch_holds_there`.
qip-api's `/cycle` path is request-driven and holds no timer, so the tick is out of
scope there. Items 2 (a venue with a close) and 3 (per-venue schedules) are not built:
no committed venue declares a close and no per-venue figure exists.

### R12-CAPITAL-7204: the Hedge Brain's two data seams (tree, no patch)

`shared_cause.rs` takes `CausalGraphData` (edges and `known_at` as plain data) and names neither
the world model nor the agent runtime; `shared_cause_feed.rs` is the one adapter that reads the
graph's own types. `hedge.rs` takes `StressedBook` (the survival kernel's `StressedWorlds`, the tail
worlds, and the adversarial scenario's `qip_contracts::scenario` shocks), built by
`StressReport::hedge_view`, and names no `StressReport` outside its tests.
`hedge_independence::shared_cause_names_no_alpha_path` replaces the pinned residual. Still kernel
types the Hedge Brain reads: `cycle::ExposureFinding` and `AssetClassRegistry`; the placement is the
orchestrator's ruling on `wave1204-B30-adr-hedge-brain-placement.md`.

### R12-COVERAGE-5104 (decisions 33.345, 33.333): event-contract pricing and the outcome route

In the tree (kernel half): ADR 0658 decision 3 refuses an event-contract order at any
price other than the simulated venue's last print, or the universe record's reference
mark before the first print, and refuses a quote, trade, tick or book on an event
contract from any other venue at absorption. `asset_classes` test
`an_event_contract_is_priced_only_from_the_simulated_print_and_its_settlement_survives_a_restart`
covers it; mutations re-fired: drop the admitted-price check (the off-mark order is
admitted) and drop the foreign-venue refusal (the foreign quote is absorbed).

Release step: a person applies `docs/blueprint/lanes/wave1204-B28-R12-COVERAGE-5104-api-route.patch`
after qip-api is deployed (decision 33.333: qip-api source is person-only). It adds
`POST /api/v1/event-contracts/:contract/outcomes` at the operator role, with the body
`{occurred, outcome_at}` and no other field, and applies cleanly to the current tree;
its route tests pass on the patched tree, and deleting `deny_unknown_fields` fails the
declared_by refusal. Cost ceiling: none; the patch adds no infrastructure and no spend.
Row: R12-COVERAGE-5104.

The committed universe stays equities (ADR 0155 decision 19; the 2026-10-31 ruling), so
no event contract is in `data/datasets/universe.json`: the event-contract arm is
fixture-only, and no committed contract can settle until a catalogue record carries a
printed price and a sensitivity. Operator presence is unattested (ADR 0065), so the
route answers 403 for a well-formed operator body before the kernel is asked; the
kernel's repeat-declaration conflict maps to 409 through the route's status mapping,
pinned on the patched tree by
`a_repeat_outcome_declaration_is_the_kernels_conflict_and_the_route_maps_it_to_409`.

Post-deploy check: `API_URL=<qip-api URL> PROJECT=<project> ENVIRONMENT=dev scripts/post-deploy/event-contract-outcome.sh`
posts to the deployed route and proves the refusals a standing operator reaches: viewer
403, a declared_by body 400, an undated body 400, and a well-formed operator body 403
naming the attested-person requirement. It reports the journaled EventContractSettled
check UNMEASURED until an attested operator and a committed event contract exist (exit 1
under REQUIRE=1), and never prints a token.

### R12-DATA-8127: when the warehouse load can be checked (decision 33.95)

`backend/crates/apps/qip-deepbrain/tests/warehouse_dev_resolution.rs` runs the deep
brain over the committed dev environment lookup with its in-process synthetic
exchange and finds the first resolved claim at 492 h of feed time: the first claim
opens at cycle 2, 12 h in, and its anomaly horizon is 480 h. Dev's 300 s cycle
advances feed time and wall clock together, so the bound is 492 h of wall clock.

`scripts/post-deploy/warehouse-load.sh` takes that bound as `WINDOW_HOURS=492`. With
`DEPLOYED_AT` named as Unix seconds and at least `WINDOW_HOURS` before now,
`REQUIRE_ROWS` defaults to 1, so an empty `resolved_outcomes` fails even with
`EVALUATIONS=0`; before the window, or with `DEPLOYED_AT` unset, `REQUIRE_ROWS`
defaults to 0 and the EVALUATIONS rule stands. An explicit `REQUIRE_ROWS=0` or
`REQUIRE_ROWS=1` overrides the default. `qip-acceptance/tests/warehouse_load_window.rs`
holds the computed figure and both arms on a stubbed `bq`/`gcloud`; mutations fired:
skip `ship()` in `qip-deepbrain/src/node.rs` (the resolution test finds no pending
outcome); break the staging prefix (the warehouse tests fail). Cost ceiling: the
billed dev apply and load of `resolved_outcomes` is the owner's decision 33.95.
Row: R12-DATA-8127.

### R12-MESH-1166 (decisions 33.336 and 33.353): the venue tape, the clock bound and the judged epoch figures

In the tree: `qip-edge-node` reads `QIP_VENUE_TAPE_PATH` and `QIP_LISTING_REGISTER_PATH`
(`listing_register.rs`, `tape.rs`) and refuses a tape with no listing register; the
register is `data/edge/listing-register.json`, whose nine permissions (three actions
by three authorities) each cite a committed SIMULATED / paper record by
`path#sha256=<hex>`, and the tape is
`backend/crates/apps/qip-edge-node/fixtures/dev-venue-tape.jsonl`. A node that boots
from the committed dev lookup seeds the simulated venue and offers a non-empty cell
offer (`qip-edge-node` tests). `scope_inspections.rs::every_reflex_mesh_scope_item_maps_to_a_seam_a_composition_root_reaches_and_a_named_test`
now maps each Reflex-mesh scope item to a caller on the committed deployed
configuration (`REFLEX_MESH_CALLERS`) and holds the startup template's two `QIP_*`
lines and both committed files.

`scripts/post-deploy/clock-bound.py` computes the bound from
`data/clock-bound/dev-peer-mesh-samples.jsonl` (5760 samples, 24 h at 15 s): the p99
of `|offset newyork-1| + |offset chicago-1| + half the round trip`, rounded up to a
whole millisecond, printed as `clock_bound_ms=<n>`. The committed samples give 3 ms. The committed samples are fixture evidence only: the deployed pair's p99 is
measured by the owner after `chicago-1` is up (decisions 33.336 and 33.353);
the bound is not widened from unmeasured samples.

Release step: two protected patches apply on the dev tfvars chain, after
`node-enable-newyork-1-protected.patch`, `wave1204-B82-R12-EXEC-5075-protected.patch`,
`wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch`,
`wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch` and
`wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch`, in this order:
1. `wave1204-B136-R12-MESH-1166-venue-tape-protected.patch`: puts the four tape and
   listing-register fields (paths under `/etc/qip` and the committed sources) on both
   dev nodes and declares them optional in the root `variables.tf`.
2. `wave1204-B136-R12-MESH-1166-clock-bound-protected.patch`: writes
   `clock_bound_ms = 3` into both nodes' `peer_mesh` maps, after the tape patch.

`mesh_1166_venue_and_clock` applies the whole chain and holds the computed bound
equals the value written in both node blocks, the tape patch's fields and files, and
every register reference's SHA-256. `peer-mesh.sh` now judges the epoch figures
rather than printing them: each of `cycles_originated`, `reservations`, `fires`,
`fills` and `unwinds` must be at least 1 on every node, with a named refusal, and
`post_deploy_scripts::the_peer_mesh_post_deploy_check_judges_the_epoch_figures` holds
that. The patches are protected and unapplied (decision 23); the two stable
addresses and the hold release wait on R12-MESH-1073 and ADR 0035.
Rows: R12-MESH-1166.

### R12-MESH-1018, R12-MESH-1072, R12-MESH-1075, R12-MESH-1190: helpers accept a tree that already holds the chain

`qip-acceptance::patch_added_lines_hold` is the landed check: a patch whose added
lines are present in the scratch tree is skipped. It is called by
`release_step_patches::Scratch::applying_in`, `infrastructure.rs::B82Scratch::apply`,
`deploy_provenance.rs`, `identity_separation.rs`, `tenant_foundation.rs` and
`release_step_series.rs`. New tests: `the_whole_suite_helpers_accept_a_tree_that_already_holds_the_chain`
and `the_broker_bake_applies_on_the_workflow_sequence_and_not_in_the_dev_chain`.
On a clean HEAD plus the six-patch chain, `release_step_patches` passes 139 of 139;
the chain-compiled `infrastructure` run passes 203 and fails 2, both the pre-existing
`modules/scout-zone` failures that also fail at HEAD. Closing the gap's 0-failed run
waits on those scout-zone fixes.
Rows: R12-MESH-1018, R12-MESH-1072, R12-MESH-1075, R12-MESH-1190.

## R12-LEDGER-8138 and R12-CAPITAL-1098: obligations and central-treasury reads (batch 2026-12-26)

After the ledger apps chain (positions 1 to 10 listed above) apply, in this
order:

1. `docs/blueprint/lanes/wave1226-R12-LEDGER-8138-obligations-reader-apps.patch`
   (R12-LEDGER-8138): it changes
   `qip-api/src/{ledger_obligations,routes}.rs`, `qip-ledgerd/src/read_api.rs`,
   the qip-api obligations test and the api_boundary/terraform_contract/
   pledge_source guard rows; it also applies after the B27 export patch. With
   it applied the cycle reads
   `/api/v1/ledger/obligations?unit=USD&as_of=...&desk_chain=desk-api` and
   calls `Platform::observe_ledger_reading`; an older ledger body without
   `applied_desk_position` decodes with no position and the kernel refuses it
   once a desk ship is acknowledged.
2. `docs/blueprint/lanes/wave1226-R12-CAPITAL-1098-central-treasury-read-apps.patch`
   (decision 33.393, R12-CAPITAL-1098): qip-api reads the ledger's
   central-treasury balance beside the obligations under the same applied
   desk-chain position and arms `Platform::require_funded_grants` only when
   `QIP_LEDGERD_URL` is set. With qip-ledgerd and qip-api deployed and
   `QIP_LEDGERD_URL` set, the qip-api banner shows `funded grants: required`;
   `POST /cycle` installs the reading; a grant with no reading or above the
   reading is refused as unfunded financing and no envelope is stored.

## R12-RISK-4101: policy sources on qip-api (batch 2026-12-26)

`docs/blueprint/lanes/wave1226-R12-RISK-4101-policy-sources-apps.patch` reads
the policy source declarations and venue credential expiries on qip-api; the
release acts for the build-set file and `QIP_ACCEPTABLE_BUILDS_PATH` /
`QIP_VENUE_CREDENTIALS_PATH` are in the R12-RISK-4101 section above.

## R12-OBS-7115: keyed OpenObserve drains (batch 2026-12-26)

In the tree since 2026-12-26: qip-deepbrain, qip-api and qip-fastbrain read
their OpenObserve drain through `OpenObserveConfig::read_keyed` with their
own region and cell (`QIP_DEEPBRAIN_REGION`/`QIP_DEEPBRAIN_CELL`,
`QIP_API_REGION`/`QIP_API_CELL`, `QIP_FASTBRAIN_REGION`/`QIP_FASTBRAIN_CELL`);
`catalogue.tf` and the four gitops manifests set the API's and fast brain's
pairs (deep brain's are already set), and `docs/ops/runbooks/binaries.md`
documents them. Every export carries `service.name`, `qip.region`, `qip.cell`,
`qip.deployment` and the `qip_entity_signal_series` census. The execution
node's keyed push is the held companion patch
`wave1226-R12-OBS-7115-node-drain-keyed-apps.patch`, registered after the
node metrics-push patch above. Still open: R12-OBS-10089's collector module,
the 33.193 protected patch and a deployed ingestion run.

## R12-REASON-7203: the deep brain's start-up consumer, draft export and post-deploy check (batch 2026-12-26)

In the tree: `qip-deepbrain`'s `reflex_consumer::verify_from_lookup` runs
before `health::bind` in `main.rs` and verifies every `*.json` under
`QIP_DEEPBRAIN_REFLEX_PACKAGES_DIR` against `QIP_TRUST_BUNDLE_PATH` with
`PublishedReflexPackage::load`; an unsigned draft, a re-attributed or altered
package, a key the bundle does not trust, a one-person publication and an
expired package each refuse the process (exit 78), a set path without the
bundle is refused, an unset path loads nothing, and no package is handed to a
cell (ARCH-001). `qip reflex-package export-draft <package-id> --out
data/reflex-packages/<name>.json` reads the held draft from
`REFLEX_PACKAGE_DRAFTS_NAMESPACE` through the configured store and writes the
unsigned reviewed file create-new for a person to commit.
`scripts/post-deploy/reflex-packages.sh` verifies every published package
against the bundle, read-only, UNMEASURED when none is published (REQUIRE=1
fails).

Release acts (unchanged): apply `t5-04-R12-REASON-7203.patch` then
`wave1204-B133-R12-REASON-7203-reflex-path-protected.patch` on the workflow
sequence; apply artefact_signing KMS in dev (33.259); render and commit
`infrastructure/trust/dev.json` and apply the trust-bundle post-apply patch
(33.259, 33.330); then one protected/dev change sets
`QIP_DEEPBRAIN_REFLEX_PACKAGES_DIR` and `QIP_TRUST_BUNDLE_PATH` on dev's deep
brain; a person commits the first exported draft at
`data/reflex-packages/<name>.json` and dispatches `model-pack-publish.yml`
with `kind=reflex-package`; run `PACKAGES_DIR=... TRUST_BUNDLE=...
scripts/post-deploy/reflex-packages.sh` after the deploy. Add the two
`READ_BUT_NOT_SET` entries for qip-deepbrain in the same change.

## The release order repaired after the v13 batches (2026-12-29)

The v13 batches edited files that later patches in
`docs/blueprint/release-patch-order.txt` anchor on, and the order stopped
applying part-way. A release step that halts between two patches leaves a tree
nobody reviewed, so the order was replayed end to end and each stale patch
re-cut at its own position.

- `wave1204-B131-R12-CICD-7116-sast-mesh-anchored.patch`: the deep brain's
  `research_market.rs` had gained imports beside the renamed line. The patch
  also renames the type in `reflex_consumer.rs`, a test file added after the
  patch was cut; without that the released tree still names a type that no
  longer exists.
- `wave1204-B25-R12-RISK-4116-joint-tail-reserve-roots-apps.patch`: the fast
  brain's root now builds its platform through `assemble_lattice`, which takes
  the platform and returns it, so the reserve is applied after that binding.
- `wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch`: the test's
  `Fabric` holds more fields; the spool directory is added after them.
- `wave1204-B80-R12-SEC-10157-drill-held-crate.patch` and
  `wave1204-B135-R12-LEDGER-5018-receipt-check.patch`: the reviewed non-Rust
  list grew by `scripts/post-deploy/clock-bound.py`, so the counts these two
  carry moved by one. Nothing else in them changed.
- `wave1227-R12-TICK-2085-adr-0767-protected.patch` was in the directory and
  in no section of the order. It is listed now, and its index row goes between
  0766 and 0768 instead of at the end of the table, where
  `wave1204-B21-R12-ASSET-1160-protected.patch` appends its own.

Four patches that waited on a re-cut apply at their places again and moved into
the release order: the joint-tail reserve after the operator-presence wiring,
`ledger-lineage` before the ledger export, the journal-export walk after it,
and the paper-borrow roots patch after the `api_boundary` reviews. Apart from
the two moved counts and the two renames in `reflex_consumer.rs`, every re-cut
adds and removes the lines the original did. The replay applies 148 of 148, and
none of the 20 patches still waiting applies.

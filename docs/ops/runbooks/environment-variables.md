# Environment variables the deployed workloads read

Companion to [the binaries runbook](binaries.md), which documents the keys each
binary reads from its own source. This page covers the other direction: every
`QIP_*` variable that `infrastructure/terraform/catalogue.tf` (Cloud Run) or
`infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl`
(the execution node) sets, so that no deployed workload is configured by a
value an operator cannot look up. The acceptance test
`gitops.rs::every_environment_variable_a_workload_reads_is_documented` fails
when either file sets a variable that no page under `docs/ops` names, which is
the guard against configuration that exists only in Terraform.

A variable here is set by Terraform from a reviewed input. None is an
emergency switch: changing one is a Terraform change, planned and shown before
it is applied, and no runbook asks for a hand edit on a running service.

## Cloud Run workloads (`catalogue.tf`)

| Variable | Meaning |
|---|---|
| `QIP_DEPLOYMENT` | The deployment name (`var.environment`). Every composition root reads it so it can refuse a seed-derived signing key or a plaintext link anywhere but `local`. A binary refuses to start without it. |
| `QIP_ARTEFACT_SIGNER` | Set to `kms` when an artefact trust bundle is configured: the API signs grants with a Cloud KMS key rather than a reproducible one. |
| `QIP_TRUST_BUNDLE_PATH` | Path of the committed trust bundle baked into the image; public keys only. |
| `QIP_BUILD_IDENTITY_FILE` | Path of the file holding this build's own identity (`/etc/qip/build-identity`, baked by the image build; ADR 0155 section 14). The node stops if it is set and unreadable; a produced `acceptable_builds` set is compared with it. |
| `QIP_GOOGLE_TLS_ROOTS_PATH` | Path of the Google TLS roots baked into the image, used to verify the KMS endpoint. |
| `QIP_KMS_KEY_VERSIONS_PATH` | Path of the mounted `kms-key-versions.json`, the map from signer to Cloud KMS key version. |
| `QIP_TOKEN_OPERATOR_FILE`, `QIP_TOKEN_ANALYST_FILE`, `QIP_TOKEN_VIEWER_FILE`, `QIP_TOKEN_MONITOR_FILE` | The `_FILE` form of each bearer credential: a path to a Secret Manager mount, resolved by `qip_core::secret`. The credential itself is never an environment value. |
| `QIP_ALPACA_API_KEY_ID_FILE`, `QIP_ALPACA_API_SECRET_KEY_FILE` | The `_FILE` form of the two halves of the Alpaca market-data credential: paths to Secret Manager mounts. Terraform creates the empty containers; a person writes the version out of band (ADR 0040). A mount is not a registration: the source stays refused by the licensing and registration gates until a record is committed. |
| `QIP_LEDGERD_URL` | qip-ledgerd's read API, `https://<the ledger's certificate name>:8090`, which qip-api reads the ledger's obligations and custody-halt outbox from before every cycle (R12-CAPITAL-4086, R12-LEDGER-10185). Set only where `api_reads_ledger` is on (decision 33.342), which no environment sets; with it come `QIP_TLS_MODE=cas`, the three `QIP_CAS_*` settings and `QIP_TLS_TRUST_ROOTS_PATH` (the pool's certificates under their own hash directory), which mean on qip-api what the execution node's rows below say they mean there. Unset, qip-api's banner says `NOT READ` and the survival waterfall reserves nothing the ledger holds. The host is the ledger's service-account-shaped name, resolved by a private zone on the Service VPC, because rustls checks the ledger's certificate against it. |
| `QIP_QUANTUM_PROVIDER` | The quantum provider the compute router attaches. Unset runs the classical router. Dev and test name the simulator; stage and prod leave it unset. A simulator's answer validates a formulation and is never evidence of advantage. |
| `QIP_QUANTUM_INSPIRED` | Whether the quantum-inspired rung of the compute router is enabled. Unset leaves it off. |
| `QIP_DESK_RISK_TOLERANCE` | The desk mandate's risk tolerance (ADR 0405), a decimal fraction from 0 to 1 from `var.desk_risk_tolerance`, set on `qip-api`, `qip-fastbrain` and `qip-deepbrain` only when the environment states one. Every maximum in the operator's limit set is in force at this fraction of its ceiling; every minimum stays where the operator put it. It can only narrow. Unset is a tolerance of one, the limits exactly as written. A value outside the range is refused at plan time and stops the binary at start-up; it is never clamped. dev states `1` (owner decision 33). |
| `QIP_BIGQUERY_PROJECT`, `QIP_BIGQUERY_DATASET` | The deep brain's research-warehouse target (ADR 0240): the project the load jobs are billed to and the dataset `resolved_outcomes` lives in. Set only when `enable_bigquery` and `enable_cloud_storage` are both true (`local.deepbrain_warehouse`), which is no environment today; unset, the warehouse is off and the banner says so. Half a target stops the process. |
| `QIP_BIGQUERY_STAGING_BUCKET` | The bucket the deep brain stages each batch of resolved outcomes in, under `warehouse-staging/`, before loading it: the regional segment bucket, which shares the dataset's region and expires the prefix at seven days. Set with the two above; a requested warehouse without it stops the process, because there is no streaming fallback. |
| `QIP_BIGQUERY_LOCATION` | The research dataset's location (`var.region`). Every load job is sent with it and its state read in it; BigQuery cannot find a regional job without it, so a requested warehouse without it stops the process. |
| `QIP_DEEPBRAIN_BREADTH_PLAN_PATH` | Deep brain only. Path of the mounted committed breadth plan, set only where the tfvars name `deepbrain_breadth_plan_file` (dev: `data/breadth/dev-commerce-paper.json`, commerce-only paper research). Mounted under its own content-hash directory (ADR 0245), so it never moves the universe's path. Unset, no breadth hook runs; a plan that cannot be read, parsed or honoured stops the process with exit 78. |
| `QIP_SCOUT_BUCKET` | The deep brain's reader of the scout bucket (R12-DATA-8014, decision 33.101, ADR 0144 d4): the bucket the scout job writes immutable connector records into, named `qip-scout-<environment>-records-<region>`. Set only in test, where decision 33.101 places the scout job (`local.deepbrain_scout`), together with `QIP_GCP_ENDPOINT` and `QIP_GCP_METADATA_SERVER` from `local.gcp_endpoint` so the reader can reach Cloud Storage; unset, the reader is off and accepted manifests come only from connector arms, which every environment leaves null. A named bucket must be reachable through the same `QIP_GCP_ENDPOINT` and credential as the manifest registry, and a read it cannot make is a side failure on the cycle line. |

## Execution node (`startup.sh.tftpl`)

| Variable | Meaning |
|---|---|
| `QIP_TLS_MODE` | Always `cas` on the node: the peer link's certificate is issued by Certificate Authority Service. No plaintext fallback exists to select. |
| `QIP_CAS_CA_POOL` | The CAS CA pool the node requests its certificate from. |
| `QIP_CAS_CERTIFICATE_TEMPLATE` | The CAS certificate template the request names. |
| `QIP_CAS_LIFETIME_SECS` | Certificate lifetime in seconds; the node renews at two thirds of it and holds the key in memory only. |
| `QIP_TLS_TRUST_ROOTS_PATH` | Path of the PEM file of trust roots the peer link verifies against, written under the node's configuration directory. |
| `QIP_FENCING_LEASE` | Path of the fencing lease file. Unset is a node with no standby, announced at start. A standby with no lease is refused at plan time. |
| `QIP_VENUE_TAPE_PATH` | Path of the committed simulated venue tape the node replays on its venue driver (R12-MESH-1166): set only where the environment names one, dev uses `data/edge/dev-venue-tape.jsonl`. The tape rests a two-sided paper book; unset, no seeded venue session exists. |
| `QIP_LISTING_REGISTER_PATH` | Path of the committed listing register the node applies before it opens a venue session (R12-MESH-1166): dev uses `data/edge/listing-register.json`. A tape without a register the node can load is refused by name. |
| `QIP_MANIFEST_SPANNER_DATABASE` | The database holding the Source Manifest Registry's table (R12-DATA-8014): `positions`, in the ledger instance. Set on qip-deepbrain with the other two registry variables, `QIP_GCP_ENDPOINT` and `QIP_GCP_METADATA_SERVER`, only where the catalogue's `local.manifest_registry` names a target. Unset, the deep brain keeps its manifest in memory. |
| `QIP_MANIFEST_SPANNER_INSTANCE` | The Spanner instance the registry's database lives in (`qip-<env>-global`). Reached through the egress sidecar's `/v1/projects/` route. |
| `QIP_MANIFEST_SPANNER_PROJECT` | The project that holds that instance (`var.project_id`). |
| `QIP_METRICS_EXPORT_ENDPOINT` | Where qip-api and qip-deepbrain reach Cloud Monitoring: the egress proxy's loopback `gcp` listener (`http://127.0.0.1:<port>`, `local.gcp_endpoint`). Required whenever the project is set; the route is `/v3/projects/` in `infrastructure/egress/envoy.yaml`. Set only with `metrics_export_location` (decision 33.464); the plan refuses that variable when the bootstrap has no Monitoring route. qip-fastbrain has no proxy (ADR 0024) and is never given it. |
| `QIP_METRICS_EXPORT_LOCATION` | The `generic_task` location label the pushed series are filed under: the region the process runs in (`var.metrics_export_location`). Set with the project. A wrong value files every series under a place the process is not. |
| `QIP_METRICS_EXPORT_PROJECT` | The project the pushed series are written into (`var.project_id`). The one gate: unset means no exporter and a local registry, which is stage and prod. Set on qip-api and qip-deepbrain in dev only (decision 33.464); `scripts/post-deploy/central-metrics-export.sh` reads the series back. |
| `QIP_NODE_ROLE` | `primary`, `standby` or `unpaired`. Required on every deployed node. |
| `QIP_NODE_NAME` | This process's name in the lease; distinct between a primary and its standby. |
| `QIP_PEER_MESH_LISTEN` | The `ip:port` the peer Reflex Mesh link (ADR 0116) accepts peers on, `0.0.0.0:<listen_port>` from the node entry's `peer_mesh`. Written only when `peer_mesh` is declared; unset, the node announces that it coordinates with no other cell directly and the peer saga runs nowhere. Null in every committed environment (decision 5 of 2026-10-25: a peer's stable address is billed infrastructure). |
| `QIP_PEER_MESH_PEERS` | The peers as `name=ip:port,…`, each name the DNS name the peer's workload certificate carries. The binary refuses this without `QIP_PEER_MESH_LISTEN` and the reverse, a peer named as this node, a hostname, or a public address the module already refused at plan. |
| `QIP_PEER_MESH_CLOCK_BOUND_MS` | The widest clock disagreement, 1 to 1000 ms, at which the node joins an epoch with a peer. Written only when the entry states one; absent is the binary's own 5 ms, tight enough for one metro and refusing a cross-region pair until a wider bound is stated. |
| `QIP_FABRIC_URL` | The event-fabric broker the node produces to, `https://<broker internal address>:9200`, built in `fabric.tf` from the broker's Reflex address and its one port (decisions 33.331, 33.338). Set only when `event_fabric_broker.reflex_access` enables the broker's second interface on the Reflex VPC (decision 33.338), and then it names that interface's address, `https://<host 10 of the broker-access range>:9200`: the node is on Reflex and the broker's Fabric address is unroutable from it. **Set on no node today**: `reflex_access` is null everywhere. Unset, the node says so at start and its spool drains to the tick lake alone. The link is mutual TLS and token-authenticated: neither replaces the other. |
| `QIP_FABRIC_PARTITION` | The broker partition the node's outcomes go to; `0` today. Set beside `QIP_FABRIC_URL` and never without it. |
| `QIP_FABRIC_TOKEN_FILE` | Path of the node's fabric token on the tmpfs, `$RUN_DIR/fabric-token`, written beside `QIP_FABRIC_URL` and never without it. The token itself is fetched at boot whenever a broker is declared, even while the URL is unset, from the node's own `qip-fabric-token-<node>-<env>` secret, which only the node's account may read. The value is never in node.env (`QIP_FABRIC_TOKEN` is never set on a node). The broker holds only the token's sha256, in its identities file. The secret's first version and the hash line are release acts (`docs/blueprint/lanes/wave1210-release-step.md`); until the version exists the fetch fails and the node does not start. |
| `QIP_POLICY_ROLLBACK_PATH` | Path of the operator's policy-rollback request file. Unset is a node with no rollback control. |
| `QIP_EXECUTION_NODE_SHADOW` | A marker, not a control: the binary does not read it. What keeps the node off a venue session is the absence of a venue egress rule and a venue-credential binding, both decided in Terraform. |

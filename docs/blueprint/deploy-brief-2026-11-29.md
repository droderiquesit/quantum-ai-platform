# Dev deployment: decision brief, 2026-11-29

For the owner. Nothing in this brief has been dispatched, applied or billed.
Decision 39 stands: billing is paused and nothing deploys until the owner
confirms the deployment and its monthly cost in a recorded decision. Prod is
never in scope.

This brief comes from a read-only analysis of the repository. One agent
drafted it and a second checked it against the files and found 20
corrections; those are applied here. Costs marked "estimate" use Google
list prices as of the first half of 2026, assumed rather than fetched. The
other costs come from the repository's own billed plan
(`docs/blueprint/lanes/billed-plan-2026-10-19.md`) and owner records.

## Why deploy now

On 2026-11-29 about 25 rows were built and sent to independent readers, and
none closed. In nearly every case the reason was the same. The component
the row needs is not enabled in any committed environment, so nothing a
deployed binary runs reaches the code. Examples:

- the execution node, for the edge rows;
- a data connector, for the ingestion and refetch rows;
- the ledger service;
- the event-fabric broker;
- the discovery cadence.

In the register, 334 rows were triaged as blocked on a deployment, and 70
more were decided DEPLOY_LATER (decision 15). The analysis placed 109 of
them, and the triage file for the rest was lost with the session's scratch
space. "Unlocks" below means the component is the row's first blocker. It
does not mean the row then closes; most rows have further code, ADR or
measurement work.

## Not ready yet: what must be true before any dispatch

These come first, whatever tranche is chosen.

1. **The fast brain must not run out of memory.** Measured on 2026-11-29
   with the committed probe: resident memory grows by about 2.48 MB per
   cycle. A 2 GiB fast brain at the committed 100 ms cadence would be
   killed in under two minutes. The serialised event log is only about 7%
   of that growth, so R12-WORLD-6015's 512 MiB log ceiling alone does not
   fix it. A build session is profiling and bounding each structure now.
2. **The deploy pipeline must push.** `deploy.yml` runs 287 and 288 failed
   every push with a registry `403 Forbidden`, with the cause unverified.
3. **The GitOps image must pass the scanner.** The Argo CD derived digest
   was refused by `vendor.yml` run 32 (CVE-2026-77459). The fix is a bump
   to Argo CD 3.5.4, then an owner dispatch of `vendor.yml`.
4. **CI must be green on a push to main.** SAST was red on 2026-10-24.
5. **The signing-key horizon must be corrected before the keys exist.**
   The records rule that dev tfvars `:301` becomes
   `bundle_not_after = "2027-04-30T00:00:00Z"` before apply
   (R12-SEC-7014, R12-SEC-9137). They also order the KMS apply after
   R12-SEC-10053's patch, which is not written yet and edits `variables.tf`
   and `main.tf`. Both are protected files, so they come to the owner as
   patches.

## Components, ranked

| Component | Rows unlocked | Monthly cost | Protected change | Notes |
|---|---|---|---|---|
| KMS HSM signing (`artefact_signing`) | 6 | $10-11 | dev tfvars `:301` horizon fix, `:302` bundle file, new `infrastructure/trust/dev.json` | HSM key versions cannot be deleted |
| Base services: api, fastbrain, deepbrain on Cloud Run; portal and OpenObserve from GitOps; the GKE control plane | 10 | $475-730 (Cloud Run brains $380-385 from the repo, the rest estimated) | none to enable | Includes the always-on baseline. The brains keep billing after `suspend` |
| CA Service private pool | 3 | $200-250, certificates included | none: `:303` is already set | Needed before the node: the plan refuses the node without it. `down` and `teardown` do not remove it, so it must be removed by hand |
| Execution node newyork-1, shadow mode | 18 | $255-300 (estimate; no repo price) | dev tfvars `boot_image` `:265`, `region_allocation` `:270`, `execution_nodes_enabled` `:305`, bake subnet `:327` | Needs an attested `qip-edge-node` image and an `image.yml` bake. The change window applies |
| Event-fabric broker (qip-fabricd) | 8 | $155-190 (estimate) | dev tfvars `trust_zones["control-fabric"]`, `event_fabric_broker`; `.github/workflows/deploy.yml` matrix entry; a new bake path | No bake exists for it today |
| Cloud Storage buckets | 8 | $0.30-6 | dev tfvars `:377` | The archive bucket's 7-year locked retention is irreversible |
| Ledger service (qip-ledgerd) | 2 | needs Spanner: $2,705-8,140 | dev tfvars `ledgerd`, `trust_zones["ledger"]`, `enable_spanner` | A deployed ledger refuses a local store and defaults to Spanner (ADR 0113, ADR 0720 d2). Decision 5 and the 2026-10-31 STAY_PARTIAL_DEPLOY ruling hold the instance until an ADR states a measured need and a ceiling. ADR 0707, cited here until 2026-11-30, declines Bigtable, Knowledge Catalog and AlloyDB, not Spanner |
| Spanner backup of the ledger database (`spanner_backup_schedule`, R12-LEDGER-8140) | 1 | ceiling **$210/month**; expected $48/month | dev tfvars `spanner_backup_schedule = true`, in the same change as `enable_spanner` (patch `wave1204-B82-R12-LEDGER-8140-protected.patch`) | Priced under owner decision 33.300 for decision 33.173: daily incremental backups of `positions` on nam3, each kept 7 days. List rate $0.000410959 per GiB-hour for dual-region and multi-region configurations, all replicas included (cloud.google.com/spanner/pricing, "Backup storage", read 2026-12-11), which is $0.30 per GiB-month at 730 hours. Assumed, and delegated because no ledger has been measured (decision 33.121 takes the measured load from a deployed qip-ledgerd): a database of at most 100 GiB changing at most 10 GiB a day. Expected: one full plus six incrementals, 100 + 6 x 10 = 160 GiB, $48. Ceiling: seven full-size backups, 7 x 100 = 700 GiB, $210, the bound if no increment is smaller than the database. Not counted in 33.121's Spanner ceiling. The owner approves it inside the deploy decision; a measured database over 100 GiB re-prices it before the flip |
| Asset-change retention: topic `qip-dev-asset-changes` and subscription `qip-dev-asset-changes-security`, 7 days each (R12-GOV-10005) | 1 | ceiling **$4/month**; expected under $0.05/month | the GOV-10005 patch (`wave1204-B82-R12-GOV-10005-protected.patch`): `message_retention_duration = "604800s"` on both | Priced under decision 33.163, which left the storage "to be priced in the deploy brief". List prices (cloud.google.com/pubsub/pricing, read 2026-12-12): storage "$0.27 per GiB-month", charged for "storing all messages published to the topic up to the configured message retention duration"; a subscription's unacknowledged backlog over one day is charged, but "No additional charge is incurred for unacknowledged messages that are already retained by the subscription's topic", and the subscription keeps no acknowledged messages (`retain_acked_messages = false`), so the subscription adds no storage. Throughput: "the first 10 GiB ... is free. After that, the price is $40 per TiB", with "A minimum of 1 KB ... assessed for each request". Assumed, because no feed has run: two feeds (resources, IAM policies) of a dev project. Expected 2,000 messages a day at 4 KiB: 7.81 MiB a day, 7 days retained = 54.7 MiB = 0.053 GiB x $0.27 = $0.014; throughput, published once and delivered once, 2 x 30 x 7.81 MiB = 0.46 GiB, inside the free 10 GiB, $0. Ceiling 100,000 messages a day at 8 KiB: 781 MiB a day, 7 days = 5.34 GiB x $0.27 = $1.44; throughput 2 x 30 x 781 MiB = 45.8 GiB = 0.0447 TiB x $40 = $1.79, counted with no free tier because that tier is the billing account's, shared with every other Pub/Sub use; $1.44 + $1.79 = $3.23, stated as $4. A measured rate over 100,000 a day re-prices it |
| Bigtable, Spanner, Graph, Dataplex, AlloyDB | 17 | $3,655-17,970 and up | dev tfvars `:378`, `:379`, `:381`; new modules | Declined. Each needs its own ADR with a measured need and a ceiling |
| Second region, Vertex AI, symbolic compute, org foundation | 28 | unpriced | new ADRs first | Each needs an ADR before any deploy |
| Workload metrics scrape | 1 | $25-130 (estimate) | dev tfvars `:405`, `:419` | Collector 1.9.2 was refused by Trivy. 1.9.6 is unscanned and has two HIGH advisories open |

## Recommended first tranche

**Baseline plus KMS signing, CA pool and the execution node, in shadow mode.**

- Rows whose first blocker it removes: 37 of the 109 mapped.
- Cost: about **$940-1,290 per month**. That is the baseline and control
  plane at $475-730, KMS at $10-11, the CA pool at $200-250, and the node
  at $255-300 (estimated).
- The cheapest useful step is baseline plus KMS signing: 16 rows for about
  $485-741 per month. Taking it means commenting out `:303`, which is a
  protected patch.

The second tranche adds the event-fabric broker and Cloud Storage, for 16
more rows at about +$155-196 per month, once a broker bake exists. The
ledger service waits until a store for it is decided.

## What stays paper-only

None of the three layers changes:

1. `infrastructure/terraform/variables.tf` refuses `supervised_live`,
   `limited_autonomous_live` and `autonomous_live` at plan. Dev keeps
   `autonomy_ceiling = "paper_trading"` (`:71`).
2. `AutonomyLevel::deployable` stops `qip-api`, `qip-fastbrain` and
   `qip-deepbrain` at start on a live level.
3. `qip-edge`'s `Cell` has no constructor taking a ceiling other than paper
   trading.

The node adds its own fences:

- `shadow_mode = true` is a literal, which removes the venue firewall rules
  and the venue credential binding.
- The egress NAT is off by `create_egress_nat = false` (`:269`).
- `QIP_VENUE_FEED` accepts only `simulated`.
- `Cell::send` refuses a live-class venue.

## What the owner does, in order

The order matters. Each step's plan refuses until the one before it is done.

1. Record a decision lifting decision 39 for dev, naming the tranche and its
   monthly cost. Re-enable billing on the dev project.
2. Clear the readiness list above.
3. Enable the `cloudasset`, `bigquery` and `privilegedaccessmanager` APIs by
   hand, because the infra service account lacks service-usage admin. The
   third is there since owner decision 33.312: dev's
   `pam_entitlements["asset-change-reader"]` (R12-GOV-10005) turns on
   `security.tf`'s PAM enablement, and no committed path enables it.
   Before step 5, run
   `scripts/require-enabled-apis.sh <dev project> cloudasset.googleapis.com bigquery.googleapis.com privilegedaccessmanager.googleapis.com`.
   It refuses with the missing API named, and step 5 waits until it passes.
   Terraform adopts an API that is already on without calling enable
   (provider v6.50.0, `resourceGoogleProjectServiceCreate`), so the hand
   enable and the configuration do not conflict. PAM also needs its
   organisation-level service agent,
   `service-org-<organisation number>@gcp-sa-pam.iam.gserviceaccount.com`,
   to hold `roles/privilegedaccessmanager.serviceAgent` on the project
   (docs.cloud.google.com/iam/docs/pam-permissions-and-setup: "Privileged
   Access Manager uses only the organization-level service agent"). Since
   decision 33.323 `infrastructure/foundation` makes that grant on each
   enabled environment's project (`pam_service_agent`), so it comes with
   the foundation apply the 33.163 release step already requires, and is no
   separate owner act. Unverified until that apply: whether the agent
   exists before PAM is first set up in the organisation. If the binding is
   refused naming a member that does not exist, run "Set up PAM" for the
   dev project in the console once, then apply the foundation again.
   Fill the GitHub App secret slots by hand. `infra.yml seed` does not write
   them, and the paper Alpaca pair is already seeded.
4. Apply the protected patches for the signing horizon and R12-SEC-10053.
5. Dispatch `infra.yml up` for dev, inside the change window (Tue-Thu
   14:00-20:00, Fri 18:00-23:59, Sat 00:00-03:00 UTC), and read the plan
   before apply.
6. Get CI green on main.
7. Dispatch `deploy.yml` for dev, then `infra.yml apps` for dev. api,
   fastbrain and deepbrain must reach Ready.
8. Commit the trust bundle and redeploy, because the bundle is baked into
   every image.
9. Dispatch `image.yml` for dev to bake the node's boot image.
10. Apply the node patch (`boot_image`, `region_allocation`,
    `execution_nodes_enabled`) through `infra.yml up` for dev, in the window.
11. Never dispatch anything for prod. Both workflows refuse it.

To stop paying later: `down` reaches the node. `down` and `teardown` miss
the CA pool, the signing keys, fabricd and ledgerd, so the CA pool must be
removed by hand. HSM keys cannot be deleted.

## Security Command Center Premium, pay-as-you-go (decision 33.300)

R12-SEC-9132's findings path (`wave1204-B83-R12-SEC-9132-protected.patch`)
evaluates only once Security Command Center Premium is active. Premium is
billed on the usage of other services, not on the resources this repository
creates for it (topic, key, notification config and detectors are free).

**Source.** Google's list rates, read 2026-12-11 from
`https://cloud.google.com/security-command-center/pricing` (no "last
updated" date shown), Premium tier, pay-as-you-go. Organisation-level
activation: Compute Engine USD 0.0057 per vCPU-hour; GKE Autopilot USD
0.0057 (the page's unit for Autopilot, read here as per vCPU-hour); Cloud
SQL USD 0.0057 per hour; Cloud Storage Class A USD 0.0016 and Class B USD
0.00016 per 1,000 operations; Artifact Analysis or Artifact Registry
scanning USD 0.20 per scan; BigQuery on-demand USD 0.80 per TiB; and, from
2026-01-01, Cloud Run and AlloyDB USD 0.0057 per vCPU-hour. Project-level
activation is about a quarter dearer (Compute Engine USD 0.0071 per
vCPU-hour, Cloud Storage Class A USD 0.002 per 1,000, BigQuery USD 1.00 per
TiB, Cloud Run USD 0.0071 per vCPU-hour). The fixed-price subscription has a
USD 15,000 annual minimum and is not proposed.

**Assumed dev usage per month**, each figure a ceiling rather than a
forecast: five Cloud Run services at one vCPU each, always on (3,650
vCPU-hours); the GitOps control plane at four vCPU on Autopilot (2,920);
eight vCPU of Compute Engine for the execution node or build pool if either
is switched on (5,840); 250 image scans (about seven images over 30 deploys,
plus re-mirrored vendor images); 5 million Class A and 20 million Class B
storage operations; 1 TiB of BigQuery on-demand analysis.

| Item | Organisation-level | Project-level |
|---|---|---|
| Cloud Run, 3,650 vCPU-h | USD 20.81 | USD 25.92 |
| GKE Autopilot, 2,920 vCPU-h | USD 16.64 | USD 20.73 |
| Compute Engine, 5,840 vCPU-h | USD 33.29 | USD 41.46 |
| Registry scanning, 250 scans | USD 50.00 | USD 50.00 |
| Cloud Storage operations | USD 11.20 | USD 14.00 |
| BigQuery, 1 TiB | USD 0.80 | USD 1.00 |
| **Total** | **USD 132.74** | **USD 153.11** |

**Ceiling: USD 155 per month** for dev, covering either activation. Image
scanning is the largest single line and scales with deploys; a month of
more than 30 deploys exceeds it.

## Network Connectivity Center (decision 33.174, ADR 0711; added 2026-12-19, lane B130)

The hubs and spokes are built behind two empty variables
(`ncc_latency_spokes`, `ncc_star_spokes`) and are declared nowhere. Naming a
spoke is what starts these costs, so each is stated before anyone names one.

Prices, read from Google's Network Connectivity pricing page on 2026-12-19 (the
page shows no last-updated date, and the page's text was read verbatim only in
part; nothing below depends on the unread part):

| Item | Price on the page | Monthly at 730 hours |
|---|---|---|
| Hub | "No charge" | $0 |
| VPC spoke | "$0.10 per hour" | $73.00 per spoke |
| Traffic originating from VPC spokes (Advanced Data Networking) | "$0.02 per Gibibyte (GiB) per month" | $0.02 per GiB; $20.48 per TiB |

The page does not say whether traffic between two VPC spokes through a hub is
charged ADN, though its own worked example charges it; the figures below
assume it is. It states one rate, with no same-region versus inter-region
split, so none is assumed. The waiver of spoke hours is for "up to three VPN
spokes and three Cloud Interconnect spokes", which are hybrid spokes and not
built.

Declared shapes and their ceilings, spoke hours only (data transfer is
priced separately because its volume is unmeasured):

| Shape | Spokes | Monthly spoke hours |
|---|---|---|
| Latency mesh, one Fabric spoke per region (newyork-1 and the second node's region, decision 33.174) | 2 | $146 |
| Star hub: one center (engineering) and two edges (service, data) | 3 | $219 |
| Both | 5 | $365 |

Data transfer at $0.02 per GiB: a hypothetical 1 TiB a month across the star
is $20.48. No measured volume exists, so no ceiling is claimed for it; the
latency mesh carries narrow control-fabric prefixes only (a /24 or narrower
per spoke), which bounds what it can carry to broker and peer traffic. A
ceiling for data transfer waits on a measured month. Decision 33.478 sets the
combined ceiling before any spoke is named: **$386 a month** for both shapes,
which is the five spokes' $365 of spoke hours plus 1 TiB of data transfer
($20.48), rounded up. Naming a subset of spokes is the deploy act and carries
the ceiling with it. A measured month above 1 TiB reopens the figure; it does
not raise it silently.

## Cloud Build private pool and the Docker Hub remote (decision 33.147, 33.469; added 2026-12-19, lane B131)

Prices, read verbatim from Google's pages on 2026-12-19 (neither page shows a
last-updated date):

- Cloud Build, https://cloud.google.com/build/pricing, "Private pools pricing":
  `e2-standard-8 | 8 | 32 | $0.024 / 1 minute`. The pool's machine type is
  `e2-standard-8` (`modules/build-pool/variables.tf`). "Each billing account
  comes with 2,500 free build-minutes per month", footnoted as for
  `e2-standard-2` in the default pool, so none is counted for the private pool.
  A private pool bills per build minute and has no idle charge on that page.
  "Network egress will be charged according to standard rates", and "Networks
  costs on peered network" are priced on the Networking page and not modelled.
- Artifact Registry, https://cloud.google.com/artifact-registry/pricing: storage
  at `$0.000136986 / 1 gibibyte hour, per 1 month / account` above the first
  0.5 GiB-month (free), which is about $0.10 per GiB-month at 730 hours; "The
  same Artifact Registry pricing applies to all repositories that store
  artifacts", and same-location data movement is free.

**Ceiling for the pool: $650 a month; expected about $110.** A deploy builds
five images (`deploy.yml`'s matrix) and then rebuilds each from nothing to
compare image ids, so ten builds; `cloudbuild/build-image.yaml` caps a build at
5,400 s, so 90 minutes. Ten builds of 90 minutes at $0.024 is $21.60 for a
deploy that hit every cap. The figure assumes at most 30 deploys a month, which
is the assumption to change: at that rate the ceiling is $648. A release build
of the workspace is expected to take about 15 minutes, which is $3.60 a deploy
and $108 for 30. The brief has no measured build time; the first pool build's
log gives one.

**The Docker Hub remote: under $1 a month.** The remote caches the base images
the Dockerfile names, a handful of images of a few hundred megabytes each. At
5 GiB held, (5 - 0.5) x $0.10 is $0.45 a month; the ceiling is stated as $1 for
10 GiB. It has no cleanup policy of its own (a remote repository's cache is
refilled by use), so the figure is a bound on what the base images weigh, not
on time. There is no crates.io remote: Artifact Registry has no Cargo remote
(ruling 33.466), so crates are fetched from crates.io's two hosts through the
egress rule and cost nothing here.

## Crate and bundle retention (decision 33.484; added 2026-12-19, lane B131)

`modules/registry`'s crate and deployment-bundle repositories carry an active
cleanup policy: a package whose name starts `released-` is kept for ever, and
any other version is deleted once it is 90 days old. A deploy publishes the
crates and the bundle, and its last step, after the rollout, publishes the same
versions again under `released-<package>`; a run that fails before that step
leaves its versions unmarked and they age out. In the deployment-bundle
repository the delete reaches only the `deployment-bundle` package, so a signed
model pack is never aged out. The mark is a package name and not a tag because
Artifact Registry's cleanup page says formats without tags are treated as
untagged and does not say GENERIC has them
(https://docs.cloud.google.com/artifact-registry/docs/repositories/cleanup-policy);
the same page says "If an artifact matches the criteria in both the delete
policy and the keep policy, the artifact is kept."

**Bound on what is deleted: the versions of runs that never reached the
marking step, 90 days of them.** At 30 deploys a month, if one in three never
completes, that is 10 x 3 months x 40 MB = 1.2 GB, about $0.07 a month at
Artifact Registry's `$0.000136986 / 1 gibibyte hour` (about $0.10 a GiB-month,
first 0.5 GiB-month free; https://cloud.google.com/artifact-registry/pricing,
read 2026-12-19), and nothing once under the free half GiB. **What is kept
grows without bound**: each completed deploy holds a second copy of about
40 MB for ever, 1.2 GB a month at 30 deploys, so the kept set costs about $0.12
a month more each month than the month before it, until a person rules a
retention for released versions. The container images' repository is not
covered and stays in dry-run.

## What would make these figures wrong

- The node, broker and control-plane pod costs are estimates. Prices in
  us-east4 run about 10-13% above us-central1.
- The node may fail at apply, for example if C4 admits only Hyperdisk, or if
  TIER_1 egress is refused or charged separately.
- Free tiers are per billing account. If another project uses them, take the
  high end.
- Nobody knows whether the resources applied on 2026-11-14 still exist with
  billing paused.
- Commitments, Spot pricing, taxes, support and internet egress are not
  modelled.
- The Security Command Center ceiling assumes the usage listed in its
  section. Premium is charged on the organisation's usage in every project
  it covers, so an organisation-level activation also bills for projects
  outside the platform folder.

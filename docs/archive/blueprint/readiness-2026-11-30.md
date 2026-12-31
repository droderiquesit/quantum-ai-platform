# Readiness, 2026-11-30: every open row classified under decision 29

The owner wrote on 2026-11-30:

> I want you to treat all developed items that are ready to deploy as ready
> to deploy. All other items need to be classified we need to get to point
> where all we need is a deployment to start using the system.

Decision 29 (`docs/blueprint/owner-decisions-2026-11-30.md`) turned that
into the DEPLOY-READY status and four classes for every other open row. This
record gives the result. The per-row record, with each row's reason, what it
waits on and the work left, is
`docs/blueprint/lanes/wave1130-classification.json`.

No register status changes here. No row is DEPLOY-READY, so none is marked.

## The result

922 rows are open, meaning not COMPLETE. All 922 are classified; the lane
record and the register agree row for row.

| Class | Rows | What it waits on |
|---|---:|---|
| DEPLOY-READY | 0 | The deployment only. |
| BUILD | 395 | Code or tests in this repository. The work is known and needs no owner decision. |
| OWNER | 280 | An owner answer: an ADR acceptance or amendment, a protected patch outside the deployment package, a figure, or a choice that would ease a control. |
| EXTERNAL | 125 | A vendor, a licence, a credential, a dataset or an outside party. |
| NOT-CLOSABLE | 122 | A ruling or ADR that refuses the row as written. It stays open by decision. |

### No row is DEPLOY-READY, and why

The classifiers proposed 20 rows as DEPLOY-READY. Each went to an
independent skeptic, whose job was to show that a clause the row counted as
"waiting on the deployment" needed code or a decision instead. **All 20 were
refuted**: 15 became BUILD and 5 became OWNER. The two patterns:

- **The verification is a unit or integration check.** No clause of such a row
  can need a running deployment. If its code is done, the row is a candidate
  for COMPLETE now, and if it is not, it is BUILD. Examples: R12-RES-8026,
  R12-QUANT-4050, R12-REASON-3054, R12-OBS-9164.
- **The post-deploy check would fail on the deployed configuration.** The code
  exists, but the deployed composition root does not reach it, or reaches it
  with a reading that cannot move. Examples: R12-RES-7099 (custody reading
  always Fresh), R12-OBS-9159 (three objectives read zero observations on the
  node), R12-TICK-2050 (raw payload kept where rights allow only its hash),
  R12-GCP-8106 (risk envelopes read from an input the deployment does not
  set).

| Row | Class after review |
|---|---|
| R12-ARCH-1001 | OWNER |
| R12-ARCH-9014 | BUILD |
| R12-CICD-7116 | OWNER |
| R12-CICD-7119 | BUILD |
| R12-CICD-8032 | BUILD |
| R12-GCP-7005 | BUILD |
| R12-GCP-8106 | BUILD |
| R12-GOV-10005 | OWNER |
| R12-MODEL-3090 | BUILD |
| R12-OBS-9159 | BUILD |
| R12-OBS-9164 | OWNER |
| R12-QUANT-4044 | OWNER |
| R12-QUANT-4050 | BUILD |
| R12-REASON-3054 | BUILD |
| R12-RES-7099 | BUILD |
| R12-RES-8026 | BUILD |
| R12-RES-9087 | BUILD |
| R12-RISK-5044 | BUILD |
| R12-TICK-2050 | BUILD |
| R12-WORLD-3036 | BUILD |

Each skeptic's full reason is the row's `verify_reason` in the lane record.

### By domain

| Domain | BUILD | OWNER | EXTERNAL | NOT-CLOSABLE | Open |
|---|---:|---:|---:|---:|---:|
| AGENCY | 2 | 1 | 0 | 17 | 20 |
| AMBIENT | 11 | 4 | 1 | 1 | 17 |
| API | 1 | 2 | 4 | 0 | 7 |
| ARCH | 3 | 7 | 4 | 1 | 15 |
| ASSET | 3 | 4 | 2 | 0 | 9 |
| CAPITAL | 10 | 9 | 0 | 8 | 27 |
| CICD | 21 | 10 | 2 | 10 | 43 |
| COMMERCE | 5 | 1 | 0 | 0 | 6 |
| CONTRACT | 9 | 6 | 0 | 0 | 15 |
| COVERAGE | 19 | 7 | 7 | 10 | 43 |
| DATA | 30 | 30 | 8 | 5 | 73 |
| EVENT | 2 | 0 | 8 | 0 | 10 |
| EVID | 4 | 18 | 1 | 0 | 23 |
| EXEC | 3 | 4 | 1 | 3 | 11 |
| EXPAND | 19 | 5 | 5 | 7 | 36 |
| FABRIC | 22 | 29 | 0 | 6 | 57 |
| FINOPS | 8 | 4 | 0 | 0 | 12 |
| GCP | 8 | 12 | 16 | 9 | 45 |
| GOV | 7 | 3 | 0 | 3 | 13 |
| LEDGER | 10 | 13 | 4 | 7 | 34 |
| MESH | 8 | 22 | 0 | 1 | 31 |
| MODEL | 26 | 12 | 6 | 3 | 47 |
| OBS | 16 | 9 | 2 | 2 | 29 |
| QUANT | 7 | 14 | 13 | 16 | 50 |
| REASON | 7 | 3 | 4 | 7 | 21 |
| REFLEX | 15 | 13 | 2 | 2 | 32 |
| RES | 19 | 19 | 2 | 0 | 40 |
| RISK | 13 | 4 | 1 | 0 | 18 |
| SEC | 18 | 6 | 9 | 1 | 34 |
| TICK | 48 | 6 | 16 | 2 | 72 |
| WORLD | 21 | 3 | 7 | 1 | 32 |

BUILD rows by the classifier's size: S 82, M 186, L 103, XL 9, unsized 15.

## What "all we need is a deployment" takes

Two different things are easy to run together here.

**Starting to use the system does not need every row closed.** The deploy
brief (`docs/blueprint/deploy-brief-2026-11-29.md`) names a Tranche 1 that
can run in dev on the code as it is: the baseline services, KMS, the CA and
one execution node in shadow mode. The open rows are capabilities that are
not finished. They do not stop the finished ones from running.

**What stands between today and that deployment** is short. The
deploy-readiness lane's findings are in
`docs/blueprint/lanes/wave1129-deploy-readiness.md`, merged with this record:

| Item | Who | State |
|---|---|---|
| Artifact Registry 403 on `deploy.yml` | Owner | The cause is billing, not IAM. Re-enable billing on the dev project (brief step 1). No IAM change is written, because none is needed. |
| Argo CD CVE-2026-77459 | Owner, then a commit | The vendored base is bumped to v3.5.4. Dispatch `vendor.yml` for dev and commit the derived digest into the dev overlay. |
| Main's CI red on `sast` since CodeQL 2.27.5 | Owner | Apply `sast-unsafe-deserialization-barriers-protected.patch` (two barrier rows on the bounded readers; `.github/**` needs a person's review). |
| Signing-key horizon and the HSM split | Owner | Apply `l6-sec-7014-bundle-date-protected.patch` and `l6-sec-10053-kms-split-protected.patch` at brief step 4. Dev's plan must read `0 to destroy`. |
| Node enable | Owner | Apply `node-enable-newyork-1-protected.patch` at brief step 10 after filling its two placeholders. |
| Monthly cost | Owner | Decision 39: nothing is billed or deployed until the owner confirms the tranche and its cost. Tranche 1 is about $940–1,290 a month; baseline plus KMS alone is about $485–741. |
| Fast-brain cycle cost | Build, done | ADR 0748 measured about 10 ms a cycle at 1,000 cycles and about 90 ms by 6,000, against a 100 ms cadence. A release soak on committed configuration measured 104–116 ms at 5,000–7,250 and still rising. PR #308 removed the two costs that grew with the process's age: each federation member's Brier history re-summed on every arbitration, and a branch-depth walk over every node ever registered. It also removed two large fixed costs. Each change is bit-identical to what it replaced. After it, on a quiet machine of the same class (one 2.1 GHz Xeon thread; the Cloud Run service has 2 vCPU), cycles 3,000 to 7,000 held flat at 60–68 ms. A second change then let the LEARN falsification review read each subject's history once and reuse identical volatility windows, again bit-identical, and cycles 5,000 to 7,000 now hold at 44–48 ms: about half the cadence. The event log's bytes match the original run at every report line. Journaling is now the largest remaining cost. |

Two further facts about use, not about deployment:

- **The default cycle opens no position.** In session the panel's confidence
  stays at or below 0.38 against a 0.5 bar, and off session the
  `missing_variable` critic refutes approvals on zero-volume bars. Both are
  controls working. Whether the critic keeps refusing on zero-volume bars is
  an owner question below; no control is eased under delegation.
- **The register rows remain the roadmap.** BUILD rows go to builders,
  smallest first, each followed by two refuting readers. OWNER rows need the
  answers below. EXTERNAL rows wait on outside parties. NOT-CLOSABLE rows stay
  open by ruling.

## Owner questions

The 280 OWNER rows fall into 23 themes, grouped so that one answer settles
most of a theme. Each theme was checked by an independent skeptic against
the records it cites, and 21 were corrected before landing here.

| # | Theme | Rows | Eases a control? | Recommended answer, in short |
|---:|---|---:|---|---|
| 1 | Ledger store for a deployed qip-ledgerd | 22 | No | Keep ledgerd undeployed until a close load is measured, then one priced ADR |
| 2 | Spanner managed log and replication for the event fabric | 29 | No | Keep it declined until the dev broker measures load; no prod broker change |
| 3 | Bigtable, Spanner Graph, Knowledge Catalog, AlloyDB and BigQuery slots | 23 | No | Keep all declined until dev measures a need; one priced ADR each |
| 4 | A second or third execution region superseding ADR 0035 | 20 | Yes | Decline for now; keep ADR 0035's single region |
| 5 | A second execution node and a fenced standby in the one region | 18 | No | Decline both until newyork-1 is deployed and measured |
| 6 | A committed ArbitragePolicy for the paper arbitrage desk | 9 | Yes | Leave the policy path unset; accept ADR 0681; leave ADR 0150 A6 unamended |
| 7 | Discovery probe cadence and the candidate source catalogue | 14 | Yes | Keep the cadence off; accept only the ADR 0180 d1 retire rule |
| 8 | An information-source egress route and connector arms for the deep brain | 18 | Yes | Decline; later, one priced ADR for the scout route |
| 9 | Vertex AI training, GPU/TPU accelerators and hosted quantum hardware | 16 | Yes | Decline; answer yes on the lockfile admission |
| 10 | Dedicated compute: replay job, solver pool, symbolic compute and the cognitive-service split | 6 | No | Decline all four until each need is measured |
| 11 | Build pool, secondary registry, public edge, runner baseline and extra environments | 12 | Yes | Decline the billed items; keep test and stage off |
| 12 | OTLP collector, OpenObserve ingestion and DLP scanning | 4 | Yes | Decline until cost is measured; keep OBS-020 whole |
| 13 | Letting the paper desk place orders on committed configuration | 6 | Yes | Keep all four controls as they are |
| 14 | Other proposals held under decision 22 because each eases a control | 10 | Yes | Decline each as held |
| 15 | ADR amendments for the owner under decision 18, most of which add a refusal, check or record | 15 | Yes | Accept the narrowing ones and the R12-EVID-2031 draft; hold two |
| 16 | Questions left to the owner under decision 19, and ADR 0534's open operator-authentication source | 7 | Yes | Confirm the narrowing answers; leave the producer and R12-RES-7109 open |
| 17 | Capital, treasury, envelope and retention figures no record states | 10 | Yes | Only sourced, restrictive figures; keep the node off |
| 18 | Simulated-venue markets and venue configuration | 6 | Yes | Accept traced references only; do not narrow R12-EXEC-5075 |
| 19 | Venue sessions beyond the simulator (ADR 0108 and the shadow fence) | 2 | Yes | No to both |
| 20 | Readings: does what is built meet the clause, or is the requirement reworded | 17 | Yes | Keep the requirement text; take tightening options only |
| 21 | Execution-node host tuning under ADR 0082 | 3 | Yes | Decline mlockall and -lssd; measure before CPU affinity |
| 22 | Protected patches and repository actions only a person performs | 8 | Yes | Apply gate-only patches after reading; defer deployment-bound items |
| 23 | Agent fleet identity, merge rights and lane ownership | 5 | Yes | Narrow merge rights; keep agents off the roots; leave the fleet unfunded |

### 1. Ledger store for a deployed qip-ledgerd

Which store does a deployed qip-ledgerd run on? ADR 0113 and ADR 0720 d2
already send the ledger of record to Spanner Enterprise Plus. ADR 0720 was
accepted 2026-11-16 in owner-decisions-2026-11-16.md. Will you accept the
ADR that ADR 0720 d3 and the 2026-10-31 STAY_PARTIAL_DEPLOY ruling under
decision 5 of owner-decisions-2026-10-25.md require? That ADR states a
measured ledger load and your monthly ceiling for the instance, plus ADR
0684's backup retention and cost figure. Then apply the protected dev tfvars
patch (enable_spanner, ledgerd, `trust_zones["ledger"]`) and the ledgerd
image and deploy.yml entry. Or does the ledger service stay undeployed, with
R12-LEDGER-5013 optionally narrowed to the library property? R12-ARCH-8029
also needs the Bigtable answer in the stores theme, and R12-MESH-5066 also
needs the arbitrage whitelist. ADR 0707 is not a Spanner record; the deploy
brief's ledger row cited it in error and is corrected in the same change as
this record.

**Cost or risk:** Spanner for the ledger: $2,705-8,140 a month
(deploy-brief-2026-11-29.md, Ledger service row). ADR 0684's Spanner backup
retention cost is not priced in any record. A yes also adds a ledgerd boot
image and a deploy.yml matrix entry, and needs decision 39 lifted.

**Eases a control:** No.

**Recommended answer:** Keep Spanner declined and the ledger service
undeployed until dev has run and a close load is measured, then decide by
one priced ADR under ADR 0720, and keep the deployed ledger's refusal of a
local store.

**Rows:** `R12-ARCH-7135`, `R12-CAPITAL-1099`, `R12-CONTRACT-7089`,
`R12-COVERAGE-7184`, `R12-DATA-8014`, `R12-DATA-9185`, `R12-GCP-8105`,
`R12-LEDGER-10041`, `R12-LEDGER-10179`, `R12-LEDGER-5011`,
`R12-LEDGER-5018`, `R12-LEDGER-5013`, `R12-LEDGER-10163`, `R12-LEDGER-7009`,
`R12-LEDGER-8007`, `R12-LEDGER-8132`, `R12-LEDGER-8137`, `R12-LEDGER-8140`,
`R12-MESH-5066`, `R12-OBS-9162`, `R12-REFLEX-5047`, `R12-ARCH-8029`

### 2. Spanner managed log and replication for the event fabric

1. Will you fund the event fabric's regional Spanner managed log (ADR 0111
   and its Amendment 1)? The funding record is an ADR that states a measured
   need and a monthly ceiling, reopening decision 5 of
   owner-decisions-2026-10-25.md. A yes lets three brokers form an RF3
   quorum and lets P0/P1 streams be declared managed_majority. This one
   answer settles most rows here.
2. Will you amend ADR 0111 section 2 so P2 replicates above RF1 (Managed
   Kafka named) and P3 reaches RF2/3, each with a monthly ceiling once a
   broker measurement exists (R12-FABRIC-10178, 8093, 8094)?
3. What zone-loss and maintenance headroom figure do you set, and will you
   accept an ADR for per-domain partition counts (R12-FABRIC-9182)?
4. Will you price the broker machines and authorise event_fabric_broker in
   prod terraform.tfvars and qip-fabricd in deploy.yml's image matrix
   (R12-FABRIC-8004, 8096; ADR 0156)?
5. If the log stays unfunded, how is partition under-replication measured: a
   replication factor above 1 amending ADR 0100 section 3, or an amendment
   naming the objective that replaces it (R12-OBS-9160)?
6. Will you accept an ADR for a conditional-write lease store
   (R12-RES-8038)?

Note: R12-FABRIC-8093 and R12-COVERAGE-7192 also need the second-region
answer in theme 4, for the ADR 0119 mirror. So do the mirror-lag half of
R12-OBS-9160 and R12-FABRIC-8004's further regions.

**Cost or risk:** Spanner managed log: $2,705-8,140 a month
(owner-decisions-2026-11-29.md:749; floor $2,705 at
owner-decisions-2026-10-31.md:287). That figure is the ledger instance's
billed-plan item 7 price, and ADR 0111:105 calls regional capacity 'unpriced
here'. The brief estimates one dev broker at $155-190 a month. No record
prices a three-broker set, Managed Kafka for P2 or the lease store.
infra.yml and the deploy gate refuse prod changes regardless.

**Eases a control:** No.

**Recommended answer:** Keep the managed log declined under decision 5 until
the dev broker has run and measured load, then decide by one priced ADR, and
refuse any prod tfvars change for the brokers.

**Rows:** `R12-FABRIC-10027`, `R12-FABRIC-10161`, `R12-FABRIC-10178`,
`R12-FABRIC-7011`, `R12-FABRIC-7035`, `R12-FABRIC-7136`, `R12-FABRIC-8027`,
`R12-FABRIC-8073`, `R12-FABRIC-8075`, `R12-FABRIC-8076`, `R12-FABRIC-8085`,
`R12-FABRIC-8086`, `R12-FABRIC-8091`, `R12-FABRIC-8092`, `R12-FABRIC-8096`,
`R12-FABRIC-9118`, `R12-FABRIC-9182`, `R12-FABRIC-7054`, `R12-FABRIC-8094`,
`R12-FABRIC-8093`, `R12-FABRIC-8004`, `R12-RES-7112`, `R12-RES-8038`,
`R12-RES-8103`, `R12-RES-9168`, `R12-RES-9169`, `R12-OBS-9146`,
`R12-OBS-9160`, `R12-COVERAGE-7192`

### 3. Bigtable, Spanner Graph, Knowledge Catalog, AlloyDB and BigQuery slots

1. Bigtable: will you accept a store ADR (ADR 0101 C4, ADR 0113 section 1)
   with a measured p99 need, rebuildability and a monthly ceiling, plus a
   gRPC client admission under ADR 0109, superseding decision 5 of
   2026-10-25, ADR 0707 and ADR 0708 (R12-DATA-10035 and the rows that cite
   it)?
2. Spanner Graph: will you accept an ADR admitting it on its own instance
   with a measured graph load, a ceiling and a Spanner client under ADR 0109
   (ADR 0714 d1, ADR 0709), or restate phase 8 without it (R12-MODEL-10167,
   R12-CICD-10168, R12-WORLD-8129)?
3. Knowledge Catalog (Dataplex): will you accept an ADR naming lineage the
   event log cannot answer, its scope and a ceiling (R12-DATA-10037, 8128)?
   R12-GCP-8037 also asks for a model registry, and for the Spanner ledger
   answer in theme 1.
4. AlloyDB: will you supersede ADR 0113's AlloyDB clause with a measured
   need, a ceiling for the four-vCPU primary and a Postgres-wire-and-TLS
   client under ADR 0109 (R12-DATA-8130)?
5. BigQuery: which edition, slot counts for research, backtest and BI, and
   monthly ceiling, after dev's warehouse query load is measured
   (R12-FINOPS-9186)?

**Cost or risk:** Bigtable bills about $950-1,300 a month for an empty
two-cluster instance (ADR 0708:28), and $9,830 at the autoscaler ceiling
(billed-plan item 6). No record prices Spanner Graph on its own instance.
owner-decisions-2026-10-31.md:2012-2013 gives $2,705-8,140 only for the
ledger configuration and calls the graph instance unpriced.
owner-decisions-2026-11-29.md:460 applies that ledger figure (billed-plan
item 7) to Spanner Graph. The brief prices Bigtable, Spanner, Graph,
Dataplex and AlloyDB together at $3,655-17,970 a month and up. BigQuery
slots, Knowledge Catalog alone and AlloyDB alone are not priced in any
record. Bigtable (gRPC) and AlloyDB (Postgres wire and TLS) each need a new
client under ADR 0109. Spanner Graph needs one only if the in-tree Spanner
REST client proves insufficient (owner-decisions-2026-11-29.md:459).
BigQuery slots need no new client.

**Eases a control:** No.

**Recommended answer:** Keep every one declined under decision 5, ADR 0707,
ADR 0708, ADR 0709 and ADR 0714 until dev runs and a measured need exists.
Admit none without its own priced ADR. Where a new client is needed
(Bigtable's gRPC stack, AlloyDB's Postgres wire client), also require that
client's ADR 0109 record.

**Rows:** `R12-DATA-8006`, `R12-DATA-8015`, `R12-DATA-8016`,
`R12-DATA-10035`, `R12-DATA-10037`, `R12-DATA-10080`, `R12-DATA-10164`,
`R12-DATA-8122`, `R12-DATA-8126`, `R12-DATA-8128`, `R12-DATA-8130`,
`R12-DATA-9052`, `R12-DATA-9053`, `R12-DATA-9184`, `R12-FABRIC-8080`,
`R12-FINOPS-8041`, `R12-GCP-8037`, `R12-MODEL-10083`, `R12-MODEL-10167`,
`R12-CICD-10168`, `R12-WORLD-8129`, `R12-RES-9174`, `R12-FINOPS-9186`

### 4. A second or third execution region superseding ADR 0035

1. Will you accept a record superseding ADR 0035 (one execution node in
   shadow mode)? It would name a second execution region, or the three
   regions R12-GCP-8035 proposes, chosen from newyork-1's measured venue
   RTT, market-data RTT and residency figures, with a monthly ceiling. To
   unpark the NCC hubs (ADR 0711, l6-ncc-hubs-parked.patch, decision 4 of
   2026-10-25), it must also name the hub's monthly cost. It also unparks
   the ADR 0119 mirror role, edge-cells-deployment and edge-mesh, and the
   ADR 0112 section 4 TCP+TLS versus QUIC measurement. quinn comes in under
   ADR 0109 only if that measurement shows a need. StreamPolicy's C8
   mirroring refusal stays, held under decision 22 (R12-RES-7114, theme 14).
   This one answer settles most rows here.
2. Will you also amend ADR 0118 to add engineering and security planes and
   ADR 0113 section 4 so signing, attestation and private pools sit in the
   engineering project, with an owner-held organisation (R12-GCP-8051,
   R12-GCP-10001)?
3. Or will you narrow R12-RES-9171's control-plane-loss clause to a single
   region?
4. Will you accept an ADR adding a narrowing-only Lane 2 advisory slot
   (liquidity maps, venue execution quality) to PolicyPayload, amending ADR
   0080's slot set (R12-ARCH-1191)?
5. Does OpenObserve under ADR 0028 plus ADR 0121's push meet 'regional
   observability collectors' (R12-GCP-8036)?

**Cost or risk:** Not priced in any record: deploy-brief-2026-11-29.md lists
the second region as unpriced with an ADR first, and decision 4 of
2026-10-25 declined the billed NCC hub. Each region also needs its own
execution node; the brief estimates newyork-1 alone at $255-300 a month.

**Eases a control:** Yes. The qip-acceptance gcp_placement.rs refusal of any
Network Connectivity hub, spoke or VPC peering, which ADR 0711 d4 moves only
inside the second-region record. It is replaced by a control-fabric-only
export rule, and the reflex, fabric and service VPCs stop being wholly
unjoined. If the ADR 0119 mirror is selected by stream policy,
StreamPolicy's C8 mirroring refusal for P0/P1 also lifts. Decision 22 holds
that lift (R12-RES-7114, theme 14), and this answer does not lift it.

**Recommended answer:** Decline for now: keep ADR 0035's single region until
newyork-1 has run in shadow mode and recorded its RTT and residency figures,
as the R12-GCP-8035 ruling orders, and decision 39 has lifted.

**Rows:** `R12-GCP-8035`, `R12-GCP-8036`, `R12-GCP-8051`, `R12-GCP-8053`,
`R12-GCP-8056`, `R12-GCP-8057`, `R12-GCP-8058`, `R12-GCP-10009`,
`R12-FABRIC-7046`, `R12-FABRIC-8083`, `R12-FABRIC-8099`, `R12-MESH-10075`,
`R12-MESH-8003`, `R12-MESH-10166`, `R12-CONTRACT-7092`, `R12-OBS-9148`,
`R12-REFLEX-1196`, `R12-RES-10151`, `R12-RES-9171`, `R12-ARCH-1191`

### 5. A second execution node and a fenced standby in the one region

1. Will you fund a second shadow-mode execution node with a stable internal
   peer address, by a record superseding ADR 0035 that names its monthly
   cost, and set peer_mesh on both dev node entries in protected tfvars
   (decision 5 of 2026-10-25 declines it; R12-MESH-1018 ruling,
   R12-REFLEX-9180)?
2. Will you fund a fenced standby node in a second us-east4 zone
   (standby_enabled, R12-REFLEX-9114's protected patch), after
   R12-REFLEX-8069's GcsLeaseStore and the ADR 0722 d1 sequence (accepted
   2026-11-16), with its monthly cost named (R12-REFLEX-9117, 10024,
   R12-RES-10152)?

**Cost or risk:** Not priced in any record for a second node or a standby;
the brief estimates the one newyork-1 node at $255-300 a month. Neither is
in deploy-brief-2026-11-29.md's package.

**Eases a control:** No.

**Recommended answer:** Decline both until newyork-1 itself is deployed and
measured, since neither is in the deploy brief and decision 39 keeps
deployment paused.

**Rows:** `R12-MESH-1018`, `R12-MESH-5065`, `R12-MESH-5069`,
`R12-MESH-1072`, `R12-MESH-1073`, `R12-MESH-1074`, `R12-MESH-1075`,
`R12-MESH-1166`, `R12-MESH-1190`, `R12-MESH-5052`, `R12-ARCH-1070`,
`R12-COVERAGE-7158`, `R12-RES-7095`, `R12-REFLEX-8063`, `R12-REFLEX-9180`,
`R12-REFLEX-9117`, `R12-RES-10152`, `R12-REFLEX-10024`

### 6. A committed ArbitragePolicy for the paper arbitrage desk

1. Will you commit an ArbitragePolicy (markets, start sizes, venues, borrow
   and funding rates, transfer, logistics and tax/duty figures with the
   jurisdictional source behind them, settlement risk and fill probability,
   or the simulated flag per venue) and apply the protected variables.tf/dev
   tfvars patch that sets QIP_ARBITRAGE_POLICY_PATH
   (owner-decisions-2026-10-31.md R12-MESH-5056 provisional ruling)?
   R12-MESH-10113, 1167 and 5042 also need the second node in the
   second-node theme.
2. Will you accept ADR 0681 (Proposed, lane 40), so a measured funding rate
   can raise the stated borrow and never lower it (R12-MESH-5055)?
3. Will you decide ADR 0689 item 4: a cell-to-wire-thread port admissible
   under ADR 0116 that bounds the saga's LegAuthority::max_size by the
   cell's RegionTable capital (R12-MESH-5062)?
4. If the measured cycle count lands in (22, 24], will you amend ADR 0150 A6
   so the parked conflict-graph QUBO can land (R12-QUANT-4033)?

**Cost or risk:** No billed resource; not priced in any record. The policy
is a committed file plus a protected patch, and every figure in it is the
owner's to source.

**Eases a control:** Yes. QIP_ARBITRAGE_POLICY_PATH unset is the fail-closed
default (qip-api main.rs load_arbitrage_policy): there is no desk, every
cycle whitelist ships empty and each cell's installer declines by name. A
committed policy fills that whitelist, so cells install paper arbitrage
legs. Amending ADR 0150 A6 (R12-QUANT-4033) relaxes A6's refusal, 'No cycle
problem is made QUBO-admissible', so the conflict-graph QUBO family can run
on cycle problems. The paper boundary is unchanged. ADR 0681 and ADR 0689
item 4 only narrow.

**Recommended answer:** Leave QIP_ARBITRAGE_POLICY_PATH unset (no desk)
until you can state every figure from a named source. Accept ADR 0681,
because it only narrows. ADR 0689 is already accepted (2026-11-16). Its item
4 still needs a port design that ADR 0116 admits, and nobody has written
one, so commission that design rather than accept anything now. Leave ADR
0150 A6 unamended until a deployed node's journal records the cycle count,
because decision 15 refuses a count taken from a fixture.

**Rows:** `R12-MESH-5053`, `R12-MESH-5055`, `R12-MESH-5056`,
`R12-MESH-5057`, `R12-MESH-10113`, `R12-MESH-1167`, `R12-MESH-5042`,
`R12-QUANT-4033`, `R12-MESH-5062`

### 7. Discovery probe cadence and the candidate source catalogue

1. Will you turn on the deep brain's discovery cadence
   (deepbrain_discover_every / QIP_DEEPBRAIN_DISCOVER_EVERY) with a
   source_candidates_file of recorded sources only (ADR 0157), in which
   committed environment with approved spend, and sanction the probe egress
   route and the protected catalogue mount (main.tf secret_names, infra.yml
   seed, deepbrain secret volume)? ADR 0180 d2, ADR 0626, ADR 0712 section 6
   and the 2026-10-31 rulings on R12-DATA-1033 and R12-DATA-2023 leave this
   off. This one answer settles most rows here.
2. Will you accept decision 22's held per-subject value design for the
   discovery desk (uncertainty times notional; R12-AMBIENT-3073,
   owner-decisions-2026-11-29.md)?
3. Will you accept an ADR amending ADR 0180 decision 1 so a connector arm
   scoring below a floor is retired from polling and journaled
   (R12-DATA-1106)?
4. Will you give the scout bucket a narrow named exception to
   R12-DATA-8012's scout-token guard, or rename it for what it holds, and
   apply the protected variables.tf switch that instantiates the scout
   module (R12-DATA-8112)?

**Cost or risk:** Not priced in any record. Scout egress is billed, and
decision 38 approved spend for dev only, where blueprint_arch.rs's
dev_declares_no_more_data_sources_than_any_later_environment pins dev to no
data source (owner-decisions-2026-11-29.md, withdrawn proposals).

**Eases a control:** Yes. ADR 0180 d2 keeps the cadence off, and a yes lifts
that hold. Setting deepbrain_discover_every or source_candidates_file in dev
needs one guard narrowed: blueprint_arch.rs
dev_declares_no_more_data_sources_than_any_later_environment
(R12-GCP-10144). Setting them only in test, stage or prod passes that guard,
but no spend is approved there (decision 38). A probe sent from the deep
brain also needs information-source egress for the cognition zone, which
modules/trust-zones/main.tf sanctioned_egress_purposes withholds
(R12-DATA-2018 ruling). R12-DATA-8112 asks for an exception to
R12-DATA-8012's scout-token guard. R12-AMBIENT-3073 was held under decision
22 as easing a control. The ADR 0180 d1 retire rule only narrows.

**Recommended answer:** Keep the cadence off and the catalogue unmounted in
every environment while decision 39 holds, narrow no guard for it, and
accept only the ADR 0180 d1 retire-on-low-score amendment because it
narrows.

**Rows:** `R12-AMBIENT-3073`, `R12-AMBIENT-3106`, `R12-COVERAGE-7151`,
`R12-DATA-1102`, `R12-DATA-1103`, `R12-DATA-1106`, `R12-DATA-2003`,
`R12-DATA-2018`, `R12-DATA-2023`, `R12-DATA-2026`, `R12-DATA-2027`,
`R12-DATA-2028`, `R12-DATA-2029`, `R12-DATA-8112`

### 8. An information-source egress route and connector arms for the deep brain

1. Will you accept an ADR opening an information-source egress route, either
   the cognition trust zone with a Cloud NAT gateway or ADR 0144's scout
   Cloud Run Job, with its monthly cost named, and set deepbrain_connector
   (or market_data_connector) for a named licensed source (ADR 0157) in
   protected tfvars, outside deploy-brief-2026-11-29.md's package
   (wave1031-handoff-2-2026-10-31.json rulings; R12-EXPAND-6027 ruling)?
   This one answer settles most rows here.
2. Instead of egress, will you choose an operator qip-cli admission route
   (R12-EVID-2038) or rule which claim and source document an in-process bar
   history counts as (R12-EVID-2033)?
3. Which licensed catalogued connector and which QIP_DEEPBRAIN_REFETCH_EVERY
   cadence do you set, against decision 36 of 2026-10-31's 'Do not wire
   SourceWatcher on a default path' (R12-AMBIENT-1040)?

**Cost or risk:** No record prices the NAT gateway and reserved address a
new cognition or scout egress zone would add, the zone-policy change, or ADR
0144's scout job. The rows ask for an ADR that names that cost. The only
committed NAT figure is for the execution node: $5 to $6 a month
(billed-plan-2026-10-19.md:68). Dev's existing trust-zones NAT follows
gitops_enabled and is counted in the $400-$490 figure
(dev-redeploy-readiness.md:328). A licensed source may carry a licence fee
that no record states. Opening egress adds an outbound internet path.

**Eases a control:** Yes. A cognition-zone route relaxes
modules/trust-zones/main.tf sanctioned_egress_purposes. That policy gives
information-source egress only to ingestion-discovery and refuses any
other zone at plan, and the 2026-10-31 R12-DATA-1033 ruling keeps it. The
scout route instead adds an external_egress entry where dev has
`external_egress = {}`. Setting deepbrain_connector or
market_data_connector in dev fails blueprint_arch.rs
dev_declares_no_more_data_sources_than_any_later_environment
(R12-AMBIENT-9033 withdrawal). Setting QIP_DEEPBRAIN_REFETCH_EVERY lifts
decision 36's provisional off-by-default for R12-AMBIENT-1040.

**Recommended answer:** Decline until the dev deployment runs and you have
named a source with a committed licence record under ADR 0157. Then decide
by one priced ADR for ADR 0144's scout route, the outward fetch path the
2026-10-31 R12-DATA-1033 ruling names. Keep the cognition zone without
egress, and do not narrow the dev no-data-source guard.

**Rows:** `R12-EVID-10106`, `R12-EVID-10107`, `R12-EVID-1038`,
`R12-EVID-1107`, `R12-EVID-1108`, `R12-EVID-1109`, `R12-EVID-1110`,
`R12-EVID-1111`, `R12-EVID-1112`, `R12-EVID-1154`, `R12-EVID-1200`,
`R12-EVID-2032`, `R12-EVID-2033`, `R12-EVID-2036`, `R12-EVID-2038`,
`R12-EXPAND-6027`, `R12-DATA-7021`, `R12-AMBIENT-1040`

### 9. Vertex AI training, GPU/TPU accelerators and hosted quantum hardware

1. Vertex AI custom training: will you accept an ADR pricing it with a
   monthly ceiling and flip enable_vertex_ai in protected dev tfvars, so a
   composition root calls VertexAiProvider and a Spot-honouring provider
   exists (decision 5 of 2026-10-25; R12-MODEL-9002, 10064, R12-FINOPS-9188,
   10139)?
2. Accelerators: will you accept an ADR amending ADR 0122 d4 that admits a
   GPU/TPU router arm (and a TPU7x slice for the offline lane, with
   JAX/PyTorch only through its pinned lockfile), on a committed
   CPU-inadequacy measurement and a monthly ceiling, against ADR 0706's
   decline and ADR 0158 d5's zero TPU budget (decision 18,
   owner-decisions-2026-11-29.md)? Or admit a second task class under ADR
   0150 (R12-QUANT-9041)?
3. Does the ADR 0122 research lane's hash-pinned lockfile need its own ADR
   0109 admission (R12-MODEL-1082)?
4. Will you admit IBM QPU hardware with an account, credential, egress route
   and per-job budget, so compute_routing.rs::from_lookup admits Hosted
   (owner decision O06, lanes/design-decisions-2026-10-18.json;
   R12-QUANT-4046)?

**Cost or risk:** Not priced in any record: deploy-brief-2026-11-29.md lists
Vertex AI as unpriced with an ADR first; ADR 0158 d5 holds TPU at a zero
budget; no record states an IBM QPU per-job budget. Each also adds a
dependency or a vendor credential.

**Eases a control:** Yes. Gpu and Tpu are declined 'no device' in
qip-optimization-engine router.rs ComputeRouter::compute_decision, and ADR
0122 d4 confines accelerators to Vertex AI custom jobs in the offline
research lane. Hosted is refused by name in qip-kernel
compute_routing.rs::from_lookup. A yes admits those arms. ADR 0006's
classical baseline still runs every time.

**Recommended answer:** Decline the Vertex AI, GPU/TPU and IBM QPU items
under decision 5 of 2026-10-25, ADR 0706 and
compute_routing.rs::from_lookup's refusal of hosted, until a committed
CPU-inadequacy measurement and a monthly ceiling exist. Admit no hosted
quantum vendor. On the lockfile, answer yes: every package in the research
lane's lockfile needs an admission naming its ADR before any code names it
(ADR 0122 'What it costs'; ADR 0706 d3). The simulated provider and the
classical baseline stay the path.

**Rows:** `R12-QUANT-10095`, `R12-QUANT-1013`, `R12-QUANT-10190`,
`R12-QUANT-10066`, `R12-QUANT-10173`, `R12-QUANT-10208`, `R12-QUANT-9041`,
`R12-QUANT-9043`, `R12-QUANT-9044`, `R12-QUANT-4046`, `R12-MODEL-7007`,
`R12-MODEL-9002`, `R12-MODEL-10064`, `R12-MODEL-1082`, `R12-FINOPS-9188`,
`R12-FINOPS-10139`

### 10. Dedicated compute: replay job, solver pool, symbolic compute and the cognitive-service split

1. Will you fund the replay Cloud Run Job behind enable_replay_pool (ships
   false) and approve its protected variables.tf and dev tfvars patch
   (R12-TICK-7020, 9036; owner-decisions-2026-11-29.md)?
2. Will you accept an ADR, after the deploy, that states a measured
   solver/simulation queue depth and a monthly ceiling for a Spot,
   queue-scaled job pool? (R12-QUANT-10067; decision 5 of 2026-10-25,
   applied by decision 10 of 2026-10-31 and restated in decision 36.)
3. Will you accept an ADR funding dedicated symbolic compute, such as a
   Cloud Run service under ADR 0114 D4, with the symbolic stage's measured
   share of the deep brain's cycle and a ceiling (R12-REASON-9005; decision
   15 of 2026-11-29)?
4. Specialist brains (O24): will you accept an ADR naming each cognitive
   service to split out of qip-kernel with min and max instances and a
   ceiling, or rule that the three central binaries meet 'specialist
   brains'; and which centre-to-node path, which ADR 0024 leaves unbuilt,
   carries a deployed cell's reports (R12-ARCH-9012, R12-ARCH-1001)?

**Cost or risk:** Replay job about USD 105 a month
(owner-decisions-2026-11-29.md, R12-TICK-7020). The solver pool, symbolic
compute and split services are not priced in any record; the brief lists
symbolic compute as unpriced.

**Eases a control:** No. No guard, risk limit, paper layer or decision-22
hold refuses these items. Each is held only by decision 5 of 2026-10-25's
billing decline, which is a spending hold and not a control.

**Recommended answer:** Decline all four until dev has run and each need is
measured, then take each as its own priced ADR after decision 39 lifts.

**Rows:** `R12-QUANT-10067`, `R12-REASON-9005`, `R12-ARCH-9012`,
`R12-ARCH-1001`, `R12-TICK-7020`, `R12-TICK-9036`

### 11. Build pool, secondary registry, public edge, runner baseline and extra environments

1. Will you fund the dev Cloud Build private pool
   (cloud_build_private_pool_enabled = true), with its monthly cost stated
   in an ADR? Will you also apply the protected build-pool.tf patch passing
   no_external_ip = true? modules/build-pool/variables.tf says such a pool
   cannot build until Docker Hub and crates.io are served from pull-through
   Artifact Registry remotes inside the project, and that is unpriced too.
   (R12-CICD-10045 and R12-GCP-10012: decision 14 of 2026-10-31.
   R12-CICD-10160 and 8008: decision 10 of 2026-10-31.) R12-CICD-10160 also
   needs phase 1's exit test recorded in
   docs/architecture/phase-register.json.
2. Which region do you name for secondary_region, at what monthly ceiling,
   for the secondary registry (R12-CICD-10046, R12-RES-9177)?
3. Which portal hostname, on a domain you own and delegate to Cloud DNS,
   does the public edge serve, what ceiling does a priced ADR set for the
   load balancer, Cloud Armor and CDN, and will you request the Cloud Armor
   quota (dev's SECURITY_POLICY_RULES limit is 0) (R12-API-9057, 9058)?
4. Which runner class is the committed relative replay and benchmark
   baseline recorded on (R12-CICD-9085; decision 14 of 2026-10-25)?
5. Will you fund a test (integration) environment running fabricd (protected
   test tfvars event_fabric_broker), a monthly up-from-empty and teardown of
   test by a protected infra.yml patch, and a stage deployment with gitops
   and workloads enabled (R12-FABRIC-10145, R12-RES-10158, 10148)?

**Cost or risk:** Not priced in any record for any of these. Decision 38
approved spend for dev only, and deploy-brief-2026-11-29.md covers dev only.

**Eases a control:** Yes. The public edge (R12-API-9057, 9058). A hostname
in dev tfvars fails qip-acceptance
terraform_plan.rs::no_environment_opens_a_public_address and
infrastructure.rs::the_portals_front_door_is_an_iap_edge_and_the_public_edge_is_still_shut.
It reverses decision 37's 'no public edge is built now' and opens a global
address beside the IAP door. The build pool, registry replica, runner class
and test/stage items are billing holds only.

**Recommended answer:** Decline the billed items until dev runs under a
lifted decision 39, name the runner class only when the deployment picks
one, and keep test and stage off.

**Rows:** `R12-CICD-10045`, `R12-CICD-10046`, `R12-CICD-10160`,
`R12-CICD-8008`, `R12-GCP-10012`, `R12-RES-9177`, `R12-CICD-9085`,
`R12-API-9057`, `R12-API-9058`, `R12-FABRIC-10145`, `R12-RES-10158`,
`R12-RES-10148`

### 12. OTLP collector, OpenObserve ingestion and DLP scanning

1. Will you fund the OTLP collector by a priced ADR naming its monthly cost
   and attestation (ADR 0156 BILLED list), and point qip-telemetry-drain at
   it (R12-OBS-10089; decision 14 of 2026-10-31)?
2. Will you amend ADR 0156 decision 5, item 4 (QIP_OPENOBSERVE_URL stays
   unset), so that QIP_OPENOBSERVE_URL points at OpenObserve? That needs
   priced ingestion, ADR 0033's IAP posture and an owner-held credential
   mounted (R12-OBS-7017).
3. The 2026-10-31 ruling kept OBS-020 and admitted no Sensitive Data
   Protection sink (owner-decisions-2026-10-31.md:290). How should
   R12-SEC-10056's logs half be met: by an ADR naming another log-scanning
   route, or by a recorded ruling that the logs half stays unmet? Admitting
   an SDP sink as an exception to OBS-020 would reverse that ruling.
4. What monthly DLP-discovery cost, measured once dev holds a lake bucket or
   dataset, do you accept before sensitive_data_protection = {} is set in
   protected dev tfvars (R12-SEC-9134)?

**Cost or risk:** Not priced in any record; R12-SEC-9134 notes the DLP cost
can only be measured once dev holds data.

**Eases a control:** Yes. R12-SEC-10056's first route needs a named
exception to OBS-020's manifest_wiring guard, which forbids any log sink
outside Cloud Logging. The 2026-10-31 ruling already refused that exception.
R12-OBS-7017 sets QIP_OPENOBSERVE_URL, which ADR 0156 decision 5.4 keeps
unset and manifest_wiring argues unset until a collector is attested.

**Recommended answer:** Decline the billed collector and DLP until dev runs
and their cost is measured, and pick a log-scanning route that keeps
OBS-020's guard whole rather than excepting it.

**Rows:** `R12-OBS-10089`, `R12-OBS-7017`, `R12-SEC-9134`, `R12-SEC-10056`

### 13. Letting the paper desk place orders on committed configuration

1. Should the default cycle be allowed to open a paper position on committed
   configuration? That needs a ruling on the two controls that
   owner-decisions-2026-11-28.md decision 9 (measurement 4) left with the
   owner: the missing_variable critic, which refutes every approved thesis
   on a zero-volume latest bar off session, and REASON confidence below the
   0.5 action bar in session (best 0.38) (R12-DATA-2025, R12-EXPAND-6033,
   R12-MODEL-4025). Decision 27 already settled the tournament's
   open-question bound: it reuses the open question, and no thesis was
   refused at the cap.
2. Will you set strategy_plan_path in protected dev tfvars, which activates
   a paper strategy on the execution node, though decision 37 of 2026-10-31
   keeps it unset (R12-OBS-9152)?
3. Will you allow a local-deployment qip-edge-node to seed its simulated
   venue from a committed tape (TapeDriver) and place simulated paper orders
   in a game day (R12-RES-10154; decision 22 held, with the verifier's
   clock-rebasing objection unresolved)?
4. Will you allow a committed paper rule naming a promoted distillate as its
   expected edge, after PromotionClearance, the synthetic label and the
   two-person release, so its entries pass the cell's edgeless refusal (ADR
   0693), and fund a standby node per region for warm backup
   (R12-WORLD-9023; decision 22 held)?

**Cost or risk:** The first sub-question bills nothing. R12-RES-10154 is a
local game day and bills nothing. R12-OBS-9152 needs execution node
newyork-1. The deploy brief estimates that node at $255-300 a month
('estimate; no repo price', deploy-brief-2026-11-29.md:66), inside tranche
1's $940-1,290. Decision 39 keeps it unbilled until you confirm the cost.
R12-WORLD-9023's standby node per region is not priced in any record.

**Eases a control:** Yes. The first relaxes the missing_variable critic or
the 0.5 REASON action bar. The second lifts decision 37's unset strategy
plan. The third lets a node place the simulated orders that every node
refuses today. The fourth lets entries pass the cell's edgeless refusal (ADR
0693), so a synthetic-trained distillate's entries become placed paper
orders. All stay paper.

**Recommended answer:** Keep all four controls as they are, as decision 9
kept the 0.5 bar and every limit, because a default cycle that abstains is
the fail-closed reading; revisit only on measured evidence after deployment.

**Rows:** `R12-DATA-2025`, `R12-EXPAND-6033`, `R12-MODEL-4025`,
`R12-OBS-9152`, `R12-RES-10154`, `R12-WORLD-9023`

### 14. Other proposals held under decision 22 because each eases a control

1. R12-MODEL-1198: may qip-deepbrain's StrategyFoundry register candidates
   at the desk broker's venue instead of XSIM, so a promoted foundry
   strategy is granted paper capital there under an R12-GOV-6116 paper seed
   record?
2. R12-MODEL-4006: may the regime-selected ensemble card whose own card says
   'not offered for promotion' be offered, after an in-tree served ensemble
   form is built and it passes its producer kind's gates?
3. R12-REASON-3016: may CommoditiesAnalyst's supply-chain read move before
   the curve early return, stating supply_chain_exposure only when a
   Logistics or Weather claim or a supplier link was read?
4. R12-RES-7114, R12-RES-8039: will you lift StreamPolicy's C8 refusal for
   P0/P1 streams with an Async mirror and a committed stale bound of two
   mirror pass intervals, ahead of a second-region record superseding ADR
   0035?
5. R12-RISK-4108: will you let calibrated forecast mass reorder hedge plans
   (committed binding table, at least 11 resolved under
   Calibration::Measured, reordering only plans that protect every world),
   easing the equal-weight control?
6. R12-SEC-8100: may a mutual-TLS qip-fabricd listener, in mtls and cas
   modes, admit a caller on data routes by its mapped certificate SAN
   without a bearer token (ADR 0112)?
7. R12-TICK-2055, R12-TICK-2056: will you admit a lake_market bucket with an
   unlocked 30-day retention shorter than its 90-day Delete, so market-class
   objects leave the seven-year locked archive, under a new ADR?
8. R12-COVERAGE-7173: will you accept an ADR amending ADR 0207 section 2 so
   a cell's self-classified episodes may feed the evidence fabric and belief
   calibration (a proposal the verifier withdrew)?

**Cost or risk:** Not priced in any record. The lake_market split moves
market-class lake objects out of the seven-year locked archive. They go
under an unlocked 30-day retention and a 90-day lifecycle Delete, so they
can be deleted after 30 days and are deleted at 90. A deletion cannot be
undone. R12-RES-8039 also needs a second region, which is not priced in any
record.

**Eases a control:** Yes. Each was held in owner-decisions-2026-11-29.md
decision 22, or withdrawn, as easing a control. The controls are: the
foundry's venue and capital grant; an unpromotable card's promotion; the
R12-REASON-3012 rule against covering a scope by label presence (SupplyChain
would read covered at supply_chain_exposure 0 on the default cycle);
StreamPolicy's C8 refusal; the equal-weight hedge control; bearer-token
authentication on data routes; the seven-year locked retention; and ADR 0207
section 2's 'read by nothing that decides'.

**Recommended answer:** Decline each as held, because decision 22 recorded
that each would ease a control and nothing since has measured a need to.

**Rows:** `R12-MODEL-1198`, `R12-MODEL-4006`, `R12-REASON-3016`,
`R12-RES-7114`, `R12-RES-8039`, `R12-RISK-4108`, `R12-SEC-8100`,
`R12-TICK-2055`, `R12-TICK-2056`, `R12-COVERAGE-7173`

### 15. ADR amendments for the owner under decision 18, most of which add a refusal, check or record

1. Will you accept, in principle, the amendments that
   owner-decisions-2026-11-29.md decision 18 describes? None is yet written
   as an ADR in docs/adr. Each would be written as a Proposed ADR for your
   acceptance before anything is built. They are: ADR 0228 d4 group caps
   (R12-ASSET-4070); ADR 0183 on ADR 0719 d1's shape, refusing venue fills
   on private, real and physical classes (R12-ASSET-1015); ADR 0192 d1's
   partial-coverage incumbent (R12-EXPAND-1014); ADR 0193 d3's signed
   one-bar markout (R12-EXPAND-6066); ADR 0436's MIN_TRIAL_ROUNDS for
   SelfFitted cards and ADR 0648's require_promotable for every card
   (R12-MODEL-4022); ADR 0207 d3 and ADR 0612's two episode seams
   (R12-REFLEX-6012); ADR 0237 (claimed, body to write) amending ADR 0214 so
   REASON forms no thesis while ai_platform_lost holds (R12-RES-10130); ADR
   0146 d6's three conduct-gate inputs (R12-RISK-4103); ADR 0118 d1's
   folder-scoped access policy (R12-SEC-9129); and ADR 0444 d5's
   writer-and-reader rule (R12-WORLD-3034). Separately, two of them ease a
   refusal. Will you accept ADR 0346 d5's Wanting::Model item
   (R12-EXPAND-6067)? It turns a Blocked belief-discrepancy item into a
   runnable research-only fit. Will you accept ADR 0118 d2's 'replay'
   environment (R12-TICK-10146)? It makes var.environment admit 'replay',
   which it refuses today, under stricter preconditions in a protected
   variables.tf patch.
2. Will you accept the draft docs/blueprint/lanes/R12-EVID-2031-adr.md, 'An
   unclaimed record is not admitted by default' (R12-EVID-2031, decision 36
   of 2026-10-31)?
3. For R12-EVID-2030, which ADR option: observed world records carry the
   fabric's belief_weight into Platform::observe and the detectors, or the
   release gate holds a world claim until independent_origins >= 2?
4. Will you accept an ADR amending ADR 0148 decision 6 to compose
   ShadowPortfolioUniverse at each CentralPlane::allocate site and journal
   it as an outcome pack, saying whether 'batch jobs' is met in-process
   given ADR 0114 D4 (R12-CAPITAL-9051)?

**Cost or risk:** No billed resource; not priced in any record. R12-SEC-9129
needs you to re-apply the foundation. R12-TICK-10146 needs a protected
variables.tf patch and a declared-off foundation project. R12-EVID-2030's
hold option withholds every world record today's single-origin connectors
produce, on all three roots.

**Eases a control:** Yes. R12-EXPAND-6067 turns a belief-discrepancy item
that is Blocked today into a runnable research-only model fit. The fit moves
no weight, size or capital. R12-TICK-10146 makes var.environment admit
'replay', which its validation refuses today. It is admitted only with
autonomy_ceiling observation, no node, no venue credential and reader-only
grants. Every other amendment only narrows or records. All stay paper.

**Recommended answer:** Accept the amendments that only narrow or record, so
each can be written as a Proposed ADR for your final acceptance before
anything is built. Accept the R12-EVID-2031 draft. For R12-EVID-2030, choose
the hold-until-two-independent-origins option, which is the fail-closed one,
though it withholds today's single-origin world records. Leave
R12-EXPAND-6067 and R12-TICK-10146 unaccepted until you want the
research-only fit or a replay environment, because each relaxes a refusal
that holds today.

**Rows:** `R12-ASSET-4070`, `R12-ASSET-1015`, `R12-EXPAND-1014`,
`R12-EXPAND-6066`, `R12-EXPAND-6067`, `R12-MODEL-4022`, `R12-REFLEX-6012`,
`R12-RES-10130`, `R12-RISK-4103`, `R12-SEC-9129`, `R12-WORLD-3034`,
`R12-TICK-10146`, `R12-EVID-2030`, `R12-EVID-2031`, `R12-CAPITAL-9051`

### 16. Questions left to the owner under decision 19, and ADR 0534's open operator-authentication source

1. R12-RISK-4097: do you confirm no bridge axis or limit while ADR 0021
   forbids transfers, with a per-cycle bridge ExposureFinding stating that
   bridge exposure is unmeasured by construction?
2. R12-CAPITAL-4091: is the counterfactual hedge arm the equal-weighted
   market factor of ADR 0058 (itself still Proposed), with each name's
   MarketFactor beta as its ratio? It would be counterfactual only, never in
   hedge_policies. And should the venue arm stay absent, since no alternate
   venue and taker cost is stated in the tree?
3. R12-RISK-4101: will you accept a new ADR (not 0247) that records
   platform-credential expiry? It adds a seconds-to-not_after gauge for the
   CAS leaf and the policy key, and a halt on new exposure under source
   credential when either lapses. Venue-credential expiry stays unreachable
   under ADR 0155 section 15. Will you then apply the
   l1-risk-4101-build-set-protected.patch for image.yml, once a lane writes
   it?
4. R12-CAPITAL-10097, R12-CAPITAL-10122: do you confirm ADR 0159 decision
   17's RISK count is MINIMUM_SAMPLE (10) resolved forecasts under
   Calibration::Measured, with nothing influencing below it, and that a
   committed binding table binds a world only where a forecast target and a
   stress shock name the same quantity?
5. R12-AGENCY-7027: will you name ADR 0417's producer, an IAP-authenticated
   desk operator submitting a declared Request, with qip-deepbrain hosting
   engine::run in Shadow after a Proposed ADR? Will you approve the
   protected lane_placement.rs guard edit the warm host needs? R12-RES-7109:
   how should an agency tool reauthorisation's operator be authenticated
   (ADR 0534)? The two ways are a fifth ADR 0110 artefact class with its own
   HSM key, or an authenticated qip-api route that writes the record, which
   needs the agency journal reachable from qip-api. Or should it stay an
   unauthenticated name on the qip-cli path, which no deployment ships?

**Cost or risk:** Not priced in any record. R12-RES-7109's artefact-class
route adds an HSM key; the brief prices the four dev signing keys at $10-11
a month, not a fifth.

**Eases a control:** Yes. R12-AGENCY-7027 needs an edit to the protected
lane_placement.rs placement guard so qip-deepbrain can host engine::run. The
others narrow or record: R12-RISK-4101 adds a halt, R12-RISK-4097 adds a
finding, R12-CAPITAL-10097 holds influence below 10 samples.

**Recommended answer:** Confirm R12-RISK-4097, R12-RISK-4101 (the new
platform-credential ADR, and the patch once written), R12-CAPITAL-10097, and
R12-CAPITAL-4091's market-factor arm with no venue arm. Each of these only
narrows or records. Leave ADR 0417's producer unnamed, so the lane_placement
guard stays unedited. Leave R12-RES-7109's authentication source unchosen,
so no unpriced fifth HSM key and no qip-api route to the agency journal is
added while the qip-cli agency path stays unshipped.

**Rows:** `R12-RISK-4097`, `R12-CAPITAL-4091`, `R12-RISK-4101`,
`R12-CAPITAL-10097`, `R12-CAPITAL-10122`, `R12-AGENCY-7027`, `R12-RES-7109`

### 17. Capital, treasury, envelope and retention figures no record states

1. R12-CAPITAL-1098, R12-COVERAGE-7157: what are the treasury reserve floor,
   leverage ceiling and financing permissions (ADR 0388), and how does the
   grant path read the central treasury balance the ledger holds (ADR 0123)?
2. R12-CAPITAL-4090: what does the funding and collateral optimiser
   minimise, and how is the legal-entity axis modelled when no LegalEntity
   type exists?
3. R12-CONTRACT-7066: does the signed CapitalEnvelope carry owner/mandate,
   collateral class, leverage and the drawdown/liquidity block as
   decode-refused fields, and with what values, or is the row amended to ADR
   0126's envelope-plus-ledger split?
4. R12-CONTRACT-7067: scenario limits (MaxDrawdown per standard scenario)
   and health floors (CALIBRATION_BRIER_BOUND as min_quality_bp 7000; slot
   time_to_live) are already ruled from figures in the tree (2026-10-31
   ruling; decision 21). Is there a causal-driver limit the RiskEnvelope
   must carry, and from what record? No LimitKind arm exists for one.
5. R12-MODEL-4023: what figure in [0,1] is a promoted card's
   ModelPack.calibration, and which record supplies the pack's allowed
   universes?
6. R12-REFLEX-5030: will you write the record the 2026-10-31 ruling requires
   before a Brier-scored belief prior (ADR 0088) may enter sizing as a (0,1]
   narrowing multiplier?
7. R12-LEDGER-5021: may a shipped composition root call Platform::fund_user,
   which api_boundary.rs's section 40.9 guard refuses to any qip-api caller?
8. R12-GCP-7002: will you accept ADR 0045 (Proposed; it proposes
   region_allocation "1000000" for newyork-1) or choose another
   region_allocation? This is one of the values execution_nodes_enabled =
   true is refused without. boot_image and artefact_trust_bundle_file are
   still unset. The CA organisation "Algorik" is already in dev tfvars as
   you gave it.
9. R12-DATA-1039: which legal and policy obligations, with their periods,
   govern retention of the firm's own financial and execution records, and
   which venue licence terms grant tick or order-book retention, so
   QIP_DEEPBRAIN_TICK_LAKE_RETENTION can be set?

**Cost or risk:** Mostly figures and rulings with no billed resource; none
is priced in any record. Exception: R12-GCP-7002's region_allocation leads
to enabling execution node newyork-1, a billed Compute Engine node with a
specific reservation. Its monthly cost is not priced in any record, and
decision 39 holds the deployment. region_allocation is a paper notional and
never real capital (ADR 0003, ADR 0021).

**Eases a control:** Yes. R12-LEDGER-5021 would relax api_boundary.rs's
section 40.9 guard, which refuses any qip-api caller of Platform::fund_user.
R12-CAPITAL-1098/7157: declaring financing permissions or a leverage ceiling
lifts ADR 0388 decision 3's refusal of all financing by an undeclared
treasury. A reserve floor alone only adds a limit. R12-DATA-1039: setting
QIP_DEEPBRAIN_TICK_LAKE_RETENTION lifts the capture refusal for each class
it names. R12-GCP-7002: a region_allocation clears one of the plan-time
refusals that keep execution_nodes_enabled false. The other items add limits
or records.

**Recommended answer:** Give each figure only from a source you hold and in
the restrictive direction. Leave unstated any figure you cannot source,
rather than let an agent invent one. Keep the treasury undeclared (financing
withheld) and QIP_DEEPBRAIN_TICK_LAKE_RETENTION unset until a declaration or
licence terms can be quoted. Keep the section 40.9 guard refusing fund_user.
Keep execution_nodes_enabled = false until decision 39 is lifted and the
node's monthly cost is named.

**Rows:** `R12-CAPITAL-1098`, `R12-COVERAGE-7157`, `R12-CAPITAL-4090`,
`R12-CONTRACT-7066`, `R12-CONTRACT-7067`, `R12-MODEL-4023`,
`R12-REFLEX-5030`, `R12-LEDGER-5021`, `R12-GCP-7002`, `R12-DATA-1039`

### 18. Simulated-venue markets and venue configuration

1. Will you accept the ADR the R12-EXEC-1169 and R12-EXEC-5081 rulings
   require, naming the traceable venue, product and jurisdiction references
   a simulated-venue market's permissions rest on, and approve a
   market_factory section in a committed data/breadth plan mounted in
   deepbrain.yaml (decision 14 of 2026-10-31; decision 15 of 2026-11-29)?
   R12-EXEC-1169 also needs R12-EXEC-5080's inventory code.
2. What per-venue message-to-trade ratio interval and quote-rate limits
   should a committed environment state in QIP_VENUE_QUOTE_LIMITS for the
   simulated venue, or should the ratio half be narrowed to the monitor
   (R12-EXEC-5075)?
3. Which committed figure makes simulated-auction or simulated-direct the
   highest-net venue for some unit on the committed dev plan
   (R12-COMMERCE-5097)? Candidates: a venue fee or days_on_market in
   data/breadth/dev-commerce-paper.json, or a RESALE_FACTORS value in
   qip-kernel commerce_research.rs:78.

**Cost or risk:** No billed resource; not priced in any record.

**Eases a control:** Yes. R12-EXEC-5075's second option narrows the P0
requirement that message-to-trade ratio limits refuse messages before the
gateway down to a monitor. Stating a ratio interval in
QIP_VENUE_QUOTE_LIMITS would tighten instead.

**Recommended answer:** Accept the references ADR only where each reference
traces to a committed record, and land the market_factory mount only in the
deploying change decision 39 holds. State no quote-limit or commerce figure
you cannot source. Do not narrow R12-EXEC-5075's ratio half to a monitor. No
venue should be made to fire by an invented number.

**Rows:** `R12-ARCH-1008`, `R12-CAPITAL-1020`, `R12-EXEC-1169`,
`R12-EXEC-5081`, `R12-COMMERCE-5097`, `R12-EXEC-5075`

### 19. Venue sessions beyond the simulator (ADR 0108 and the shadow fence)

1. R12-EXEC-8068: will you accept ADR 0108 (Proposed 2026-10-06, 'Not
   accepted. Opens nothing.') in writing, opening Stage 1, a
   provider-sandbox venue adapter? As written, ADR 0108 would supersede ADR
   0003 for its Stage 2, supervised live.
2. R12-REFLEX-8002: does 'direct venue sessions' count as met by venue.rs's
   REST_ADAPTER while ADR 0035's newyork-1 runs shadow_mode = true with no
   venue credential, or must a session-bearing node run, which lifts the
   shadow fence?

**Cost or risk:** Not priced in any record. A provider sandbox also needs a
vendor sandbox credential (EXTERNAL). Accepting ADR 0108 starts the staged
path toward a live order.

**Eases a control:** Yes. Accepting ADR 0108 as written supersedes ADR 0003
for Stage 2 (supervised live), the paper boundary; lifting shadow_mode binds
a venue credential and venue firewall rules to the node.

**Recommended answer:** Answer no to both: leave ADR 0108 unaccepted and
shadow_mode = true, because ADR 0003, rule 01 and decision 8 of 2026-10-25
refuse any live-order path, and let R12-REFLEX-8002 stay open rather than
lift the fence.

**Rows:** `R12-EXEC-8068`, `R12-REFLEX-8002`

### 20. Readings: does what is built meet the clause, or is the requirement reworded

1. R12-GOV-10005: does a row reached only through the Terraform root that
   infra.yml applies count as reached from a shipped composition root under
   decision 29 clause 2 of 2026-11-30? Is the asset-change sink made
   readable by a hand-made subscription with topic retention, or by
   admitting a subscription into blueprint_arch's ALLOWED_PUBSUB_RESOURCES?
2. R12-OBS-9164: what targets apply to calibration drift and
   quantum-classical delta (both borrow 0.95 a week), and what feeds the
   delta on committed configuration: a mandate figure, a benchmark lane
   outside the production solve, or a ruling that an unfed objective counts
   as declared?
3. R12-QUANT-4044: does a refusal on every causal-graph insertion path,
   keyed on the producer's prefix, meet the constraint while ADR 0150 A1
   keeps the producer unbuilt, or are ADR 0150 and ADR 0190 amended to admit
   a quantum branch-selection producer?
4. R12-MODEL-3089: does 'thousands' mean the tournament's capacity? That is
   a cap of 4,096 (MAX_FORECASTERS), and a test proves 1,000 forecasters
   scored on one question. Or does it mean the live population on one
   question, which is tens under ADR 0390 d3 and d5 and would need the
   requirement reworded?
5. R12-FABRIC-10102: do ADR 0132 d4's per-pass FeatureDigest or the
   per-event reflex.market_event_applied records satisfy 'tick appended to
   Fabric P1/P2'?
6. R12-FABRIC-10077: does ADR 0128 d2's spine-by-naming reading stand, or
   must a policy/envelope publish land on the P0 control.local stream as a
   second control carrier, under a new ADR?
7. R12-CONTRACT-7068: does the OpportunityToken cross to the centre on
   CellStateDelta at schema 2, or is the clause met by the cell's own
   journal under ADR 0154 d7?
8. R12-CONTRACT-7072: which route carries reflex.feature_digested's
   MarketStatePack to the deep brain's tick desk (ADR 0723 d3a), and do you
   turn the tick desk on (QIP_DEEPBRAIN_TICK_EVERY)?
9. R12-ASSET-4065: must qip-portfolio-engine and qip-lifecycle own the
   position lifecycle transitions under ADR 0127 d2, or does the kernel
   composing them count?
10. R12-ASSET-4069: does ADR 0183's exit-plan rule extend to every
    Platform::submit_order and submit_released path, refusing an opening
    order with no held exit plan?
11. R12-COVERAGE-7170: which ADR 0192 benchmark row names the second
    capability class, and will you reword R12-EXPAND-6062 to the four
    reachable verbs under ADR 0158 d15?
12. R12-QUANT-4039: will you admit an evidence-graph clustering family
    (amend ADR 0150 A2 or fund a wider qubit ceiling) or reword the row?
13. R12-CAPITAL-10174: what is phase 15 (Money Intelligence)'s exit test?
    phase-register.json lists none.
14. R12-LEDGER-1197: will you amend ADR 0130 decision 5 so a cell fill
    produces an inventory update, or rule that the fill's trading-position
    posting meets 'inventory update'?
15. R12-REFLEX-7061: under ADR 0689 item 1, should a cell refuse new orders
    once its payload's valid_for has elapsed, amending ADR 0008's
    narrowing-to-floor and the telemetry.rs test that pins it, or does the
    narrowing satisfy the row?
16. R12-EVID-2034: which chain, inclusion-proof format and anchored header
    source count as a 'chain proof' authenticity input?
17. R12-AMBIENT-10108: will you accept an ADR admitting a ResearchTaskRaised
    (P3Research) topic and typed body (a contract change under ADR 0152)? It
    would also add a qip-deepbrain produce grant on a research stream in
    `infrastructure/event-fabric/streams.*.json`, plus a broker endpoint for
    the deep brain.

**Cost or risk:** Mostly no billed resource; none is priced in any record.
Two items are unpriced: R12-QUANT-4039's wider qubit ceiling, and
R12-CONTRACT-7072's lake route under ADR 0723 d3a. That route is either edge
segments shipped to a shared store or deep-brain capture under a
licence-evaluated dataset, and both touch licensing or infrastructure cost.

**Eases a control:** Yes. Easing: R12-GOV-10005's second option widens
blueprint_arch's ALLOWED_PUBSUB_RESOURCES. R12-AMBIENT-10108 widens the
fabric catalogue's produce grants. R12-QUANT-4039 would relax ADR 0150 A2's
benefit gate or the MAX_QUBITS = 24 limit. R12-QUANT-4044's amendment option
would admit a quantum family that ADR 0150 and 0190 keep parked.
R12-FABRIC-10077's second option adds a second control carrier and grant
beside the spine, against ADR 0128 d1. R12-CONTRACT-7072 would turn on the
tick desk that ADR 0723 d1 keeps off. Tightening: R12-ASSET-4069 and
R12-REFLEX-7061.

**Recommended answer:** Keep the requirement text authoritative (decision 11
of 2026-10-25; decision 29 of 2026-11-30 rewords nothing to pass). Accept a
reading only where an accepted ADR already states it, and take the
tightening option where one is offered. Decline options an accepted record
refuses: R12-OBS-9164's mandate figure (ADR 0150 A3), turning on the tick
desk (ADR 0723 d1, d4), and admitting a quantum family or a wider qubit
ceiling (ADR 0150 A2, ADR 0190). Otherwise let the row stay open.

**Rows:** `R12-GOV-10005`, `R12-OBS-9164`, `R12-QUANT-4044`,
`R12-MODEL-3089`, `R12-FABRIC-10102`, `R12-FABRIC-10077`,
`R12-CONTRACT-7068`, `R12-CONTRACT-7072`, `R12-ASSET-4065`,
`R12-ASSET-4069`, `R12-COVERAGE-7170`, `R12-QUANT-4039`,
`R12-CAPITAL-10174`, `R12-LEDGER-1197`, `R12-REFLEX-7061`, `R12-EVID-2034`,
`R12-AMBIENT-10108`

### 21. Execution-node host tuning under ADR 0082

1. R12-REFLEX-7003, R12-REFLEX-8065: will you amend ADR 0082 decision 1 to
   admit mlockall (O13 is declined), or read the check's 'memory-locked'
   clause as not required if R12-REFLEX-8066's replay shows no page-fault
   tail?
2. R12-REFLEX-8065: will you accept an ADR naming the monthly cost of a
   -lssd local-SSD shape, which ADR 0211 refuses at plan?
3. R12-FABRIC-7058: will you accept an ADR under ADR 0082 decision 3 that
   widens the node unit's CPUAffinity to two isolated cores (decision
   thread, spool writer) and refuses start with fewer, argued from
   R12-REFLEX-8066's replay on dev's first node?

**Cost or risk:** Not priced in any record; the -lssd shape's monthly cost
is what R12-REFLEX-8065 asks for.

**Eases a control:** Yes. ADR 0082 decision 1 keeps unsafe_code = "forbid"
workspace-wide, and mlockall needs an unsafe extern declaration or a
dependency; ADR 0211 refuses every shape outside its admitted family at
plan.

**Recommended answer:** Decline mlockall so unsafe_code stays forbidden
under ADR 0082 decision 1. Keep the memory-locked clause as written, so the
rows stay PARTIAL, as decision 14 of 2026-10-31 ruled. Keep the -lssd shape
refused under ADR 0211 until an ADR names its monthly cost and decision 39
lifts. Decide CPU affinity only after the deployed node's tuned and untuned
replay measures a need, as ADR 0082 says.

**Rows:** `R12-REFLEX-7003`, `R12-REFLEX-8065`, `R12-FABRIC-7058`

### 22. Protected patches and repository actions only a person performs

1. R12-TICK-2084: owner-decisions-2026-11-16.md already accepts ADR 0609, so
   its Status line is stale. Will you apply the protected edit that sets ADR
   0609's Status and its docs/adr/README.md row to Accepted (decision 17,
   owner-decisions-2026-11-29.md)? The tick desk then still needs a dataset
   admitted under ADR 0157.
2. R12-REASON-7203: will you approve the held pull request applying
   docs/blueprint/lanes/t5-04-R12-REASON-7203.patch to
   .github/workflows/model-pack-publish.yml (decision 17; decision 40 of
   2026-10-31)?
3. R12-GOV-9075: will you run git apply
   docs/blueprint/lanes/l5-edge-GOV-9075.patch and then node --test
   scripts/agent-guard.test.mjs, as decisions 3 and 37 of 2026-10-31
   approved?
4. R12-CICD-9101: will you add ci.yml's runtime and core partition check
   contexts to .github/rulesets/main-integrity.json's required_status_checks
   and POST the ruleset as repository admin?
5. R12-CICD-7116: the simulation-gate patch is already applied (ci.yml job
   'simulation gate'; deploy.yml refuses unless it succeeded). Will you give
   the approving review of the rolling pull request's head (2026-10-31
   decision 4)? Once decision 39 lifts, will you let a hosted ci run on main
   and the deploy.yml run that read it be recorded?
6. R12-SEC-10157: will you authorise dispatching agent-sandbox.yml on main
   once decision 39 lifts (a hosted GitHub runner, no GCP resource)?
7. R12-OBS-9165: will you accept ADR 0236 once its body is written and apply
   the protected workflow patch adding recording steps to ci.yml, deploy.yml
   and drift.yml?
8. R12-REFLEX-10085: ADR 0721 is already accepted by
   owner-decisions-2026-11-16.md (its Status line is stale); will you apply
   the grant it needs, execution-node identity read access to
   `qip-deployments-<env>`?

**Cost or risk:** The patches, rulesets and the ADR 0721 read grant create
no billed GCP resource. R12-CICD-7116 closes only on a deploy.yml run, which
is a dev deployment held by decision 39. The brief prices base services at
$475-730 a month (deploy-brief-2026-11-29.md:64). R12-SEC-10157's hosted
runner minutes are not priced in any record. Each other item is a person's
action under a protected path or as repository admin.

**Eases a control:** Yes. R12-REFLEX-10085 adds an IAM read grant on
`qip-deployments-<env>` for the execution-node identity (ADR 0721 decision
2). l8-sast-barrier.patch would narrow the CodeQL scan at
MeshLink::connect_trusted_with. It is not R12-CICD-7116's patch, and no row
here waits on it. The rest add a gate, a check, a role confined to
`docs/proposals/**` or a status.

**Recommended answer:** Read each patch first. Then apply those that only
add a gate, a role or a record: R12-GOV-9075, R12-REASON-7203 and
R12-CICD-9101's ruleset contexts. Apply R12-TICK-2084's edit only to bring
the stale Status line and README row in line with
owner-decisions-2026-11-16.md. Decide R12-OBS-9165 only once ADR 0236's body
and its workflow patch exist; neither is written yet. Give R12-CICD-7116's
approving review. Defer its deploy.yml run, R12-SEC-10157's dispatch and the
ADR 0721 grant until decision 39 lifts. Leave l8-sast-barrier.patch to
decision 1 of 2026-10-25: it narrows a scanner, and no row here waits on it.

**Rows:** `R12-TICK-2084`, `R12-REASON-7203`, `R12-GOV-9075`,
`R12-CICD-9101`, `R12-CICD-7116`, `R12-SEC-10157`, `R12-OBS-9165`,
`R12-REFLEX-10085`

### 23. Agent fleet identity, merge rights and lane ownership

1. R12-CICD-9076, R12-SEC-9077: will you fund the agent fleet at ADR 0102's
   ceiling of at most 25 USD a day (ADR 0102 accepted in
   owner-decisions-2026-11-16.md), accept a later ADR for a per-task
   ephemeral agent identity replacing the shared fleet-worker account (ADR
   0713), and admit a Vertex model id after gate 4 so the per-model request
   quota override can be declared?
2. R12-GOV-9067: will you narrow decision 35 of 2026-10-31 so planner roles,
   chief-orchestrator included, lose merge rights, issue role-scoped agent
   credentials without merge permission, and POST
   .github/rulesets/main-integrity.json and main-review.json?
3. R12-CICD-9083: who owns `backend/crates/apps/*/src`, backend/Cargo.lock,
   `data/**` and `.github/rulesets/**` in the lane manifest, and will any
   role (or the integration lane) be widened over the composition roots
   before trailer_required_after is set (decision 16 of 2026-10-31)?
4. R12-RES-10119: will you accept an ADR (R12-CICD-9115's record, per ADR
   0452 decision 4) admitting an automatic revert to the previous digest
   when the SLO or replay gate refuses, with the evidence fed back to the
   agent loop?

**Cost or risk:** ADR 0102 sets the fleet ceiling at 25 USD a day of
fleet-attributable spend (line 276). It also records a monthly billing
budget of 750 USD (25 x 30) that only alerts (line 331). No record prices
the identity, merge-rights or revert items.

**Eases a control:** Yes. R12-CICD-9083 would widen an agent role over the
composition roots that hold AutonomyLevel::deployable, which the verifier
said weakens agent-guard's role boundary
(owner-decisions-2026-11-29.md:918). R12-RES-10119 would relax ADR 0452
decision 4, which makes rollback a person's action and lets no controller or
agent move traffic on its own. R12-GOV-9067 narrows merge rights.

**Recommended answer:** Narrow merge rights and POST the rulesets
(R12-GOV-9067), keep every agent role off the composition roots
(R12-CICD-9083), and leave the fleet unfunded and the automatic revert
unadmitted while decision 39 pauses billing and deployment.

**Rows:** `R12-CICD-9076`, `R12-SEC-9077`, `R12-GOV-9067`, `R12-CICD-9083`,
`R12-RES-10119`

## What this does not change

- No live order and no real capital. The three paper-trading layers are
  unchanged.
- No test, guard, refusal or limit is weakened, and no requirement is
  reworded.
- Decision 39 stands. Nothing here dispatches, applies or bills anything.

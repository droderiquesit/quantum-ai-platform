# Owner decisions, 2026-12-04

## Decision 30: every PARTIAL row that code can complete is completed before the deployment

The owner wrote, in two messages:

> Complete the 827 partial rows before I deploy.

> Last we spoke there were 827 partial items i need you to complete every
> one you can.

This is the owner's own ruling. It changes the order of work set out in
`docs/blueprint/readiness-2026-11-30.md`, which said a first dev deployment
did not need the open rows closed. The owner now wants them closed first,
wherever that is possible.

### What "every one you can" covers

The register held 827 PARTIAL rows on 2026-12-04. The classification of
2026-11-30 (`docs/blueprint/lanes/wave1130-classification.json`) says what
each waits on:

| Class | PARTIAL rows | Can it be completed by building? |
|---|---:|---|
| BUILD | 378 | Yes. Code or tests are still to be written, and no decision is needed. |
| OWNER | 251 | Not until the owner answers. The 23 grouped questions are in the readiness record. |
| EXTERNAL | 121 | No. Each waits on a vendor, a licence, a credential or an outside party. |
| NOT-CLOSABLE | 77 | No. An existing ruling or ADR refuses the row as written. |

So the build wave takes the 378 BUILD rows. It also takes the 17 MISSING rows
classed BUILD, because they wait on nothing but code either. That is 395 rows.
The plan is `docs/blueprint/lanes/wave1204-plan.json` and the standing brief
for its lanes is `docs/blueprint/lanes/wave1204-README.md`.

The 251 OWNER rows are not built on a guess. Where the readiness record's
recommended answer is the restrictive one and eases nothing, the orchestrator
may take it under the owner's standing delegation and record it here as a
numbered decision, after the build wave's first phase. An answer that would
ease a control, bill anything or name a figure no record states stays with
the owner.

### How a row closes

Unchanged from the earlier waves:

1. A builder completes the row in code, with tests it has mutation-verified,
   and writes down what it built and how it was proven.
2. Two independent readers try to refute the claim, one tracing the code from
   a shipped composition root and one attacking the tests.
3. The register status changes to COMPLETE only when neither reader can
   refute it. A refuted row goes back to its builder once. If it is refuted
   again, it stays PARTIAL with its gap corrected.

A row whose last clause can only be met by a running deployment becomes
DEPLOY-READY under decision 29, not COMPLETE.

### What this does not change

- No live order and no real capital. The three paper-trading layers stay as
  they are.
- No test, guard, refusal or limit is weakened, and no requirement is
  reworded so that it passes.
- No new dependency without an ADR.
- Decision 39 stands. Nothing is deployed or billed until the owner confirms
  the deployment and its monthly cost.
- Agents do not edit protected paths. A row that needs one gets a patch file
  for the owner.

### What the owner should expect

395 rows will not land in one sitting. The pace is set by the account's
usage limits, and in the waves of late November the readers refuted many
first claims, so a row often takes two passes. Progress lands in rounds,
smallest rows first, and each round's result is reported with its counts:
built, upheld, refuted and stopped. No completion date is promised here,
because none has been measured; the first round's counts will give one.

## Decision 31: what the first round showed, the choices taken under delegation, and the rulings left to the owner

Made by the orchestrator on 2026-12-05 under the owner's standing delegation,
after the first four lanes of wave 1204 finished (A07, A09, A13 and A14: 28
rows).
The per-row result is `docs/blueprint/lanes/wave1204-results.json`.

### What the first round showed

| | Rows |
|---|---:|
| Rows built by the four lanes | 28 |
| Claimed COMPLETE or DEPLOY-READY on the first pass | 9 |
| Of those, refuted by the readers | 9 |
| Still claimed COMPLETE after the fix pass, and refuted again on a second read (R12-RISK-1043) | 1 |
| Rows closed | 0 |
| STILL-PARTIAL after both passes | 28 |
| Of those, now classed OWNER | 20 |
| Of those, still BUILD, waiting on more code | 7 |
| Of those, now classed NOT-CLOSABLE (R12-QUANT-4058, unbuilt under ADR 0150 A2 and ADR 0190) | 1 |

These were the rows sized smallest. Each one now has stronger tests, and
every mutation the readers found alive on the first read fails a named test.
R12-RISK-1043 is the one row whose production path the readers upheld, on
both reads; its test is a source scan, which was refuted twice and cannot be
made airtight, so the row needs a structural guarantee in the type (decision
26) and stays BUILD. Of the other 27, 20 stop at something code cannot supply: a ruling, a deployment, funding, a
protected patch or a Proposed ADR. The classification of 2026-11-30 called
them BUILD from a read of the tree; building them showed otherwise, and
`wave1130-classification.json` is corrected for these rows.

**The consequence for decision 30.** If the rest of the BUILD rows behave
like this sample, most of them cannot be completed by building either, and
the rulings below close more rows than any number of build passes. The sample
is small and from three code areas, so this is a warning and not a count.

**The usage limit.** The wave was paused on 2026-12-05 at 12:36 UTC. After
less than one day of the account's week, the tighter weekly allowance stood
at 85 %, and extra usage is disabled for the organisation. Running on would
have left no allowance for the owner's own use until the week resets on
2026-12-11 at 13:00 UTC. Two lanes are part-built on their branches and seven
are not started; nothing is lost.

### Choices taken under delegation

Each adds a refusal, a check or a declaration, and relaxes nothing. They are
in the merged code. Two are marked where a stricter option exists that the
owner may prefer.

- **R12-API-8113** (lane A13): Restrictive, adds a check only: no manifest and no Terraform file may switch off Cloud Run's invoker check (invokerIamDisabled, invoker_iam_disabled, or the run.googleapis.com/invoker-iam-disabled annotation); only an explicit false is admitted. Derives from ADR 0112 Amendment 1 (IAM invocation is the service policy) and the row's check 'calls without client identity are refused'. Nothing in the tree sets the switch, so nothing changes behaviour.
- **R12-API-8113** (lane A13): Restrictive, adds a refusal only (second pass): no google_cloud_run_service or google_cloud_run_v2_service resource may be declared in the Terraform tree. Derives from ADR 0036 (the services are RunService manifests) and from the readers' finding that a Terraform service is read by no ingress check. None exists today.
- **R12-DATA-10206** (lane A13): Restrictive, adds a check only: the plan test also holds ingest to PRIORITY_HIGH and batch to PRIORITY_LOW. Derives from the profile comments in modules/data/main.tf and the 2026-10-31 regrade text (ingest high, serve medium, batch low). The code already sets both.
- **R12-FINOPS-9189** (lane A13): Restrictive, adds a refusal only: 'at once' is counted as the largest set of lanes none of which waits for another, not the widest wave. Every wave is such a set, so everything decision 12's wording refuses is refused; a plan whose lanes in different waves can overlap is refused as well. Derives from decision 12 of owner-decisions-2026-11-29.md (the cap is a concurrency cap) and the 2026-10-31 ruling ('limit how many lanes run at once'). round-3.json's widest set is 5 and is admitted. The ADR draft says how to fall back to the literal wave count.
- **R12-FINOPS-9189** (lane A13): Restrictive, fail closed: a policy with no sandbox.max_concurrent_lanes, or one that is not a whole number of at least 1, admits no manifest. Derives from principle 3 of CLAUDE.md and the same rule in agent-egress.mjs sandboxPolicy.
- **R12-GCP-10060** (lane A13): Restrictive, adds a check only: each machine's forbidden path ends at the public address 1.1.1.1 on TCP 443. No record names a probe address; it is a destination the zone's deny-all egress rule refuses, it opens nothing, and the owner can name another.
- **R12-GCP-10060** (lane A13): networkmanagement.googleapis.com is enabled only where a broker or a ledger machine is declared (modules/services, enable_connectivity_tests). It enables an API the tests cannot be written without and bills nothing by itself; it is off in every committed environment.
- **R12-GCP-10060** (lane A13): Restrictive, adds a refusal only: where a test is declared, the plan refuses any external_egress entry whose range holds the forbidden destination (terraform_data.connectivity_forbidden_destination_is_closed). Derives from the owner's ruling that a test states an intent, and from terraform_plan.rs's rule that a harness proves a refusal and an admission. No committed environment declares such an entry.
- **R12-DATA-2019** (lane A14): The cross-probe signal is: a registered source whose newest record, or whose last-modified time, is dated before what the earlier probing saw is flagged, and the existing lifecycle policy quarantines it. Adds a refusal only. Derives from the 2026-10-31 ruling on R12-DATA-2019 ('Add a cross-probe signal') and the note in manipulation.rs that deferred one.
- **R12-DATA-2019** (lane A14): A date present at the earlier probing and absent now is not flagged: a missing date is no evidence about the date. Flagging it would be stricter; the owner may want it.
- **R12-DATA-2019** (lane A14): One existing test case changed with the rule: the plaintext source in a_candidate_whose_records_are_dated_after_the_probe_is_refused_on_manipulation_risk was dated two minutes ahead to show the old tolerance and is now dated at the probe's instant. The one-second boundary has its own test.
- **R12-DATA-8013** (lane A14): Decoding refuses a manifest whose stated version and fields disagree, and a version-2 record missing its etag or cursor key. Adds refusals only; derives from the 2026-11-29 ruling that version 1 is decode-only.
- **R12-DATA-8013** (lane A14): A connector fetch whose manifest cannot be built is refused whole, before it is referenced. It was counted in a field nothing read and the records were released. Adds a refusal only; a backstop, since the HTTP transport reads a blank etag as none and the registry refuses a manifest with no freshness bound.
- **R12-DATA-8013** (lane A14): A generated manifest's freshness bound and grant expiry are Timestamp::MAX floored to the millisecond. Timestamp::MAX did not survive the log's millisecond wire form, so a generated manifest did not read back equal to itself. The new value encodes to the same bytes.
- **R12-DATA-8013** (lane A14): Second pass: ManifestV2::new refuses an entitlement that is a denial, or a grant naming no dataset. Adds a refusal only. It follows the readers' finding that the construction clause was not held for the entitlement on any path; the alternative they name is an owner ruling that the typed value alone meets the clause.
- **R12-OBS-7127** (lane A14): A wallet delta inside its tolerance counts clean on the new series; a halt, a refused record and a journal error count as a break. The objective reads 'zero unexplained' and the within-tolerance record carries the evaluated tolerance that explains it. Counting it as a break would be stricter and would miss a target of one on every tolerated rounding; the owner may prefer that. Derives from decision 13 of 2026-11-29.
- **R12-OBS-7127** (lane A14): The section 49.1 ledger objective is not fed by the wallet: decision 13 names the counter only, and the ledger's own module says it is fed by cell reports. The test of agreement between the two readings is therefore on cell reports.
- **R12-OBS-7127** (lane A14): A wallet halt now appears among the deep brain's missed objectives each iteration, because the path is measured. More is reported, nothing is eased.
- **R12-RES-9173** (lane A14): The pushed series is queried as custom_googleapis_com:qip_<registry name> with monitored_resource="generic_task". This is Google's documented mapping from a metric type to a PromQL name (first slash to a colon, other disallowed characters to underscores). It has not been read back from a project: nothing is deployed. Derives from ADR 0121 decision 3.
- **R12-DATA-9187** (lane A07): LakeBatching::max_held_bytes = max_bytes x MAX_FEED_INSTRUMENTS (64 MiB as deployed): a derived ceiling on the bytes held over all partitions, needed once the size bound is per partition. It adds a seal and relaxes neither the 1 MiB nor the 60 s bound of owner-decisions-2026-11-23.md. Derived from LAKE_SEAL_MAX_BYTES and feed.rs MAX_FEED_INSTRUMENTS; no new figure.

Stricter options the owner may prefer: for R12-DATA-2019, also flagging a
date that was present at the earlier probing and is absent now; for
R12-OBS-7127, counting a wallet delta inside its tolerance as a break.

Not decided here: lane A13's draft record
`docs/blueprint/lanes/wave1204-A13-adr-agent-sandbox-concurrent-lane-cap.md`
stays unnumbered until the owner applies the patch it describes.

### Rulings left to the owner

None of these is taken under delegation, because each either narrows what a
requirement covers, starts something only the owner starts, or spends money.

| Row | The ruling or step it waits on |
|---|---|
| R12-GCP-8060 | Scope the row to the platform root and record that the fleet root stays on the private VIP under ADR 0102's amendment (the builder's option A: no code changes, and the row becomes DEPLOY-READY), or move the fleet zone to the restricted VIP. |
| R12-CAPITAL-1100 | Does ADR 0127's two-module boundary meet "a crate owns the Settlement Brain"? ADR 0045 is also still Proposed. |
| R12-DATA-8013 | Are non-news synthetic records inside "each ingested source"? Manifest wiring in two other services is code and stays BUILD. |
| R12-OBS-7127 | Mount a wallet statement or serve a mesh, so one process both records and evaluates the counter. |
| R12-DATA-2015, R12-DATA-2019 | The discovery cadence (`deepbrain_discover_every`, ADR 0180 decision 2). |
| R12-ASSET-4067 | A catalogue or ingestion path for private assets, with its decision record, or a ruling that a listed-only universe's confidence is one. |
| R12-API-8113 | Who makes the two live calls after the deployment: a one-off Cloud Run job the owner runs (recommended), or a committed post-sync job. |
| R12-GCP-8106 | Which object is the risk envelope the row counts. The builder recommends an operator-authenticated capital-grant route, which grants capital to cells and is the owner's to start. |
| R12-CICD-9112 | The release-standing URL and credential for the paper Stage, and a provisioned second environment. |
| R12-OBS-1172 | Resume Kargo (ADR 0093) and switch on the execution node. |
| R12-CAPITAL-4087, R12-CONTRACT-7063 | A deployed ledger service and the centre-to-node mesh path. |
| R12-CICD-9108, R12-GCP-10060 | Billing resumed and a dev plan dispatched. |
| R12-DATA-10206 | Bigtable funding. |
| R12-FINOPS-9189, R12-SEC-10053 | Apply the protected patches in `docs/blueprint/lanes/`. |
| R12-RES-7099 | Build the `decide_fabric` custody veto, or record that ADR 0242's "no TransferGate input" supersedes it (the builder recommends the second: no veto exists today). The rest of the row is one code change and stays BUILD. |
| R12-DATA-9187, R12-MODEL-9009, R12-OBS-9159 | The execution node switched on with its storage target, a strategy plan and its feed and pricing values; R12-MODEL-9009 also waits on the signing tranche. |

One thing to check before the dev deployment, raised by lane A13's readers
and not verified: the portal's egress is `PRIVATE_RANGES_ONLY` and
`modules/network` does not hold the VPC's resolution of `run.app`, so whether
the console reaches the internal-only API URL as configured is unproven.

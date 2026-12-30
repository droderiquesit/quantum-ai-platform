# 87 — Cloud Infrastructure

Where the platform runs, on how little, and what would justify more. This
document recommends an answer to `OD-18` and a way to carry out `OD-11`.
Traffic is in [88](88-Network-Architecture.md), security in
[89](89-Security-Architecture.md), recovery in
[92](92-Disaster-Recovery.md), the budget in [93](93-FinOps.md).

## 1. Verdict

- **The infrastructure is careful work at the wrong size.** The development
  environment came up on 13 of 66 attempts, was last healthy on 2026-11-14,
  and serves nothing today, because its cloud project has no billing account
  ([02](02-Existing-Architecture-Audit.md) section 2.1) [V]. Fifty-three
  failures is what thirty-five modules cost one person. Class `REPLACE` for
  what Version A runs on, `KEEP` for the modules, priority `P0`.
- **Run Version A on one small virtual machine, database included, in the
  same cloud but in a new, empty project.** Class `ADD`, `P0`, Phase 1.
- **This review disagrees with one word of `OD-18`: "existing".** That
  project has unreadable state, unlisted contents (`R-45`) and, by its own
  code, an identity with sixteen administrator roles [V]. The same cloud
  keeps keyless identity. Emptiness alone is not the cure: the October
  project was new and empty too (ADR 0118) [V]. The small root is.
- **The low-cost host is a real fallback**, at about six euros a month
  (`R-30`). Its price is a standing credential and a weaker fence.
- **35 dollars a month is a ceiling that stops work.** No graphics
  processors, quantum hardware, cluster or second region.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Thirty-five modules, 32,260 lines | `infrastructure/terraform/` | IMPLEMENTED, TESTED as mocked plans | The platform root uses thirty-one. No root uses `edge-cells-deployment`, `edge-mesh`, `resource-hierarchy` or `scout-zone` [V] |
| A tenant root: folder, projects, budgets | `infrastructure/foundation/` | IMPLEMENTED | Its own comment says a budget alerts and does not stop spending [V] |
| A cluster that runs only controllers | `modules/gitops-control-plane`, ADR 0036 | Applied in development, now unknown | 400 to 490 of an estimated 780 to 960 dollars a month (`docs/ops/runbooks/dev-redeploy-readiness.md`) [V] |
| One workflow that builds, suspends and tears down, and its identity | `.github/workflows/infra.yml`; `modules/cicd/main.tf` | IMPLEMENTED | 3,092 lines, eleven actions. The identity may change any grant in the project [V] |
| Durable storage for what development decided | `infrastructure/gitops/envs/dev/` | None | All three services ran with the storage target `memory` [V]. Closing the project loses no decision record, because there never was one |
| Images, and the memory the cycle needs | `infrastructure/docker/Dockerfile`; `docs/blueprint/owner-decisions-2026-11-28.md` | IMPLEMENTED; measured | Static binary, x86-64 only. 551 MB at cycle 1,000 and 651.5 MB at cycle 15,000 [V] |
| Growth after the last deployment | `git log` on `infrastructure` | — | 50 commits between 2026-12-06 and 2026-12-30, with nothing deployed [V] |

## 3. Design

### 3.1 Version A

```mermaid
flowchart TB
    OWNER["Owner, on a phone"] -->|"passkey sign-in"| DOOR["Identity-aware door of the provider"]
    DOOR --> PORTAL["Portal: scales to zero, holds no data"]
    PORTAL -->|"private address only"| HQ
    subgraph HOST["One virtual machine, no public listener"]
        HQ["qip-hq: API, scheduler, authority, ledger"] --> PG[("PostgreSQL")]
        JOBS["Nightly jobs: paper cycle, extraction, backup"] --> PG
        HQ --> PROXY["Egress proxy: named hosts only"]
        JOBS --> PROXY
    end
    PROXY --> OUT["Models, public registries, mail"]
    JOBS --> RAW[("Object store: raw files, Parquet")]
    JOBS --> BAK[("Backup store: another region, write once")]
    SEC["Secret store"] -->|"files, by workload identity"| HQ
    CODE["Code host: keyless federation"] -->|"signed image, by digest"| HOST
```

| Part | Choice | Ceiling a month [A] |
|---|---|---|
| Machine and disk | 4 GB of memory, x86-64. The nightly cycle needs 0.65 GB [V]; database, process and system are given 2 GB [A] | 20 dollars |
| Outbound address | A translation gateway, so the machine has no public address. The repository's own estimate is 5 to 6 dollars [V] (`docs/blueprint/lanes/billed-plan-2026-10-19.md`) | 6 dollars |
| Files, secrets, logs | Two buckets, the second elsewhere and write once; one key; 30 days of logs | 7 dollars |
| Portal | At most one instance, asleep when unused (`R-44`) | 2 dollars |

The daily paper job runs on the host, not on a workflow runner, which answers
`Q-08`: it fits in memory, a private repository pays for runner minutes
(`R-20`), and a runner would need a way into the database.

### 3.2 Where it runs

| Option | Cost a month | Keyless identity | Fence outside the program | Verdict |
|---|---|---|---|---|
| **1. One machine, new project, same cloud** | Price not read [U] (`Q-350`). Refused above 26 dollars with its address | Yes | Default-deny rules held as code | **Recommended** |
| 2. One low-cost host | About 5.99 euros on ARM, 5.49 on x86, before storage (`R-30`) [V]. Often sold out in autumn 2026. ARM needs a second build target | No: a standing credential for files and secrets | Its own firewall, set and changeable by us | The fallback if option 1 is too dear or cannot be billed |
| 3. The managed runtime, always on | About 105 dollars for two processors and 2 GB [V, the repository's estimate], and a database besides | Yes | Yes | Refused: three times the whole line, and it forgets everything at a restart |
| 4. The November plan | 940 to 1,290 dollars (`R-31`) [V] | Yes | Yes | Refused |
| 5. The owner's own machine | No fee; power unknown | No | A home router | Experiments only. The owner works from a phone |

On option 2 nothing outside the program stops an order-entry adapter from
connecting ([39](39-Paper-Trading.md) section 1). Its precondition is that the
program links no such adapter, proved by a test (`Q-77`).

### 3.3 The lean set

One new root, at most 600 lines and 25 resources [A], beside the old one. The
other modules are built and off, not parked ([register](decision-register.md)).
Each stays open to work. The table says what would switch it on.

| Use | Modules | Class |
|---|---|---|
| Reused, if a plan proves it [E, from their inputs] | `evidence`, `egress-proxy`, `backup`, `iap-run` | `KEEP` |
| Rewritten small in the new root | `network` (five networks today), `secrets`, `registry`, `cicd`, `services`, `observability` | `REPLACE` |
| On in Version B, one at a time | `cloudrun`, `data`, `binaryauthorization`, `image-bake`, `openobserve`, `connectivity-tests`, `identity`, `spki-hex`, `scout-zone` | `DEFER` |
| On in Version C, one at a time | `trust-zones`, `public-edge`, `event-fabric-broker`, `ledgerd`, `gitops-control-plane`, `gitops-gateway`, `connectivity`, `build-pool`, `ai`, `scc`, `dns-zone`, `iap-edge`, `resource-hierarchy` | `DEFER` |
| Off while Door 3 is closed | `execution-node`, `edge-cells-deployment`, `edge-mesh` | `DEFER` |

### 3.4 Each step up, and what justifies it

Thresholds are proposals [A]; versions are entered as [05](05-Target-Architecture.md) says.

| Step | Taken only when | Undone when |
|---|---|---|
| A larger machine | Memory in use stays above 80% for seven days, after a profile | Below 40% for a month |
| Nightly jobs on scale-to-zero compute | The night's work exceeds four hours, or slows a page past two seconds on three nights in a week | It costs more than it frees |
| A managed database; staging | Version B, and a measured restore longer than four hours or a company that depends on the reports. Staging before the first real entry is booked | Version B is left |
| A second region that can serve | Version C, and a signed promise, or a day's outage that costs more than a year of the region | The promise ends |
| Kubernetes | Version C, and at least five services that must scale apart | Fewer than three do |
| Rented graphics processors | One training run with a written target and a classical baseline ([82](82-Model-Evolution.md)) | The same day |
| Quantum hardware | The entry test in [36](36-Quantum-Architecture.md) passes | — |

### 3.5 Closing the abandoned project (`OD-11`)

`OD-11` speaks of one project. The tree names four: the current one, two
predecessors, and a seed that holds the tenant's own state. No record says one
was shut down. In October the last still held nine keys, five buckets and a
state bucket outside any state [V, ADR 0118]. Only the owner closes them.

1. **Silence.** Switch off the schedule of `drift.yml` and the automatic
   trigger of `deploy.yml`. Neither can pass.
2. **Cut the ways in.** Disable the federation provider, then every service
   account. Replace at its vendor any key that ever sat there.
3. **Export only what a person can name**, restoring billing for a day if need be.
4. **Shut it down**, by name. Mark development `unprovisioned`, as the other
   three environments are: both publishing workflows refuse that marker [V].

## 4. Contracts

A dead project kept two workflows failing for about seven weeks, because
nothing owned the fact. One record per environment does: seven days without a
healthy check, or a change of billing state, asks the owner to fund or close.

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.obs.environment-changed.v1` | `svc.obs.slo` | environment, from and to state (planned, up, degraded, unfunded, closing, closed), reason | `svc.ctl.command`, `svc.acct.finops` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/obs/environments` | Every environment, its state, ceiling and review date | L1 | none in; rows out |
| `PUT /v1/obs/environments/{env_id}` | Declare or amend one | L4; L5 to raise a ceiling | purpose, ceiling, review date, approval id |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `obs.environment` | env_id, purpose, provider, region, monthly_ceiling, last_healthy_at, billing_state, review_by, closed_at | `svc.obs.slo` | internal |

## 5. Brief coverage

### 5.1 Evaluate

Verdicts are those of [100](100-Technology-Selection.md) section 11.

| Item | Verdict | In A, B and C |
|---|---|---|
| Google Cloud | KEEP | A: one machine, two buckets, a secret store. B: managed database, staging. C: more regions |
| Azure; AWS; Hybrid cloud | HOLD | No estate, and two estates to secure for no measured gain. Reopened only by an owned company that already runs there |
| Dedicated servers; Local AI infrastructure | ASSESS | The fallback of section 3.2; the owner's machine, for experiments |
| GPU providers | HOLD | None in A. By the hour in B, for one justified run |
| Kubernetes; Argo CD; Crossplane | HOLD | C at the earliest, on the condition in 3.4 |
| Serverless computing | TRIAL | The portal in A, bursty jobs in B |
| Terraform | KEEP | The lean root in A. The other modules are switched on one at a time |
| Docker; GitHub Actions; OpenTelemetry | KEEP | One image per binary; build, sign and plan; the wire format of telemetry ([91](91-Observability-SRE.md)) |
| Prometheus; Grafana; Datadog | HOLD | The telemetry drain and the command center |

### 5.2 The sixteen planes, placed

Zones and holdings are in [102](102-Service-Catalog.md) section 2. In A the
separation is by crate, database role and system user on one machine.

| Plane | Version A | First moved out |
|---|---|---|
| Control plane | `qip-hq` | B, its own process |
| Identity plane; Security plane | `qip-authority` in the process, sign-in at the provider, the guard before every outside byte | Never |
| Data plane | Jobs under their own user; no secret readable | B, a worker pool |
| Research plane | A sandbox with no network ([33](33-Scientific-Discovery.md)) | B |
| AI training plane; Quantum research plane | Not placed: nothing is trained, and the simulator runs in a developer session | B, by the hour, if justified |
| Inference plane | The gateway in the process; models are rented | — |
| Simulation plane | The nightly job | B |
| Financial execution plane | The simulated exchange inside the nightly job | Not designed |
| Acquisition research plane | The process and its jobs | B |
| Portfolio operations plane | Nothing until a company is owned | B |
| Independent risk plane; Accounting plane | Each a library with its own schema and database role; the books only append | — |
| Engineering plane | The code host and agent sessions, off the machine | — |
| Observability plane | A write-only role | B, a store |

"Avoid premature infrastructure complexity." and "Select technologies based
on measurable value.": every step in section 3.4 names a measured limit, a
price with a source, or a signed promise.

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read state, plan, compare | L1 |
| Restart, or rebuild the machine from its image | L3, by runbook |
| Apply a reviewed plan, shown first | L4 |
| Raise the ceiling, open an account, change the federation trust | L5 |
| Delete a project, a bucket or a key | L5, by name, by hand |

The new federation trusts one workflow file on the default branch. The
deploying identity can write images, read its own state and restart one
machine; it cannot change a grant. The old one let anyone who could push a
workflow file reshape the environment, as its own comment says [V].

## 7. Cost and value

The machine has a fixed shape and never scales itself; data and logs are the
only lines that move. Value: 53 failed attempts not repeated, and 905 to 1,255
dollars a month less than the November plan [E, `R-31` less 35]. Stop
condition: two months above 35 dollars sends the design to option 2.

## 8. Validation

Nothing here has been built. The first evidence is a plan, then a rebuild.

- `the_lean_root_creates_no_more_than_twenty_five_resources`
- `no_identity_in_the_lean_root_can_change_a_project_grant`
- `the_host_has_no_public_listener_and_no_public_address`
- `a_release_is_refused_when_its_image_was_not_built_by_the_expected_workflow`
- `an_environment_without_a_healthy_check_for_seven_days_reaches_the_inbox`
- Measures: two rebuilds from nothing in a row, each at the first attempt,
  before Phase 1 closes; the invoice against the ceiling, line by line. The
  mutation that restores a public address must fail a real plan, not only text.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The provider will not bill this owner again | Option 1 is gone | `Q-351` first; option 2 stands ready |
| One machine is one point of failure | A lost day (`F62`) | Rebuild and backups elsewhere ([92](92-Disaster-Recovery.md)) |
| Modules nobody runs rot, or the lean root grows back | The same failure again | Nightly tests; the resource limit is a test |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-350 | What does the smallest x86-64 machine with 4 GB, its disk and its outbound address cost a month in this cloud, on the day of adoption? | The owner, from the provider's price page | `OD-18`, Phase 1 |
| Q-351 | Why is there no billing account: closed by the owner, suspended by the provider, or expired? Can a new project be billed at all? | Owner | `OD-18`, `OD-11` |
| Q-352 | Does the portal stay on the managed runtime, or move onto the host behind a tunnel, once its free allowance is known (`R-44`)? | The Phase 1 session, on a month of invoices | Phase 15 |

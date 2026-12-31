# 89 — Security Architecture

What could be taken from one owner with a public repository, how, and in what
order to spend the effort. Other documents own the parts: identity
([19](19-Identity-Architecture.md)), secrets ([20](20-Secrets-Management.md)),
data ([24](24-Data-Governance.md)), the paper boundary
([39](39-Paper-Trading.md)), approvals ([86](86-Autonomy-Authorization.md)) and
the network ([88](88-Network-Architecture.md)). This one ranks the threats,
finds the gaps between those parts and answers for the brief's controls.

## 1. Verdict

- **The program is better defended than the person.** The existing threat
  model names twelve threats to a trading system, and a test keeps it honest
  [V]. It names neither the owner's mail account, nor the code host, nor an
  agent session, nor a false invoice. Those are the larger losses today. Class
  `IMPROVE`, priority `P0`.
- **Nothing is deployed, so the pipeline is the attack surface.** The jobs that
  sign images install a security scanner from an outside package site, without
  a version, after they have signed in to the cloud [V]. A poisoned scanner is
  how the incident in `R-24` began, by the title of one of its sources.
- **One rule for prompt injection.** No process may read hostile text, hold
  something private and act on the outside. Two of the three at most. A
  development session today has all three. `ADD`, `P0`.
- **Replace the review rule nobody can meet.** It asks for the owner's approval
  of pull requests the owner's own account opens, which the code host refuses
  [V]. It was never applied, and 293 merges carry no review
  ([02](02-Existing-Architecture-Audit.md), section 2.1). `REPLACE`, `P0`.
- **Do not buy** a monitoring suite, a firewall product, a certificate or a
  penetration test for a system with no users.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A threat model that says what does not stop each threat | `docs/security/threat-model.md` | TESTED by the `security` suite | Phishing, the code host, agent sessions and the owner's devices are absent [V] |
| An "independent review" of five v13.0 subsystems | `docs/security/v13-independent-review.md` | DOCUMENTED | It names a role and no person [V]. One High finding is open there |
| Outside text cannot command a trade | `qip-acceptance`, `security.rs`, `architecture.rs` | TESTED | The deciding crates cannot link a model, and a model cannot supply a number |
| A credential scan | `scripts/check-secrets.sh` | Ran on 2026-12-30: "secret scan: nothing found" | It looks for credentials and not for identifiers, so `OD-10` passes it |
| An allow-list for Rust packages | `scripts/dependency-allowlist.txt` | Ran on 2026-12-30: "42 third-party package(s), all permitted" | The web workspace's lock file names 444 third-party packages and has no such list [V]. The scan of it was green while 29 known flaws matched; one is left since pull request 370 ([79](79-Technology-Intelligence.md)) |
| Pinned workflow actions | `.github/workflows/` | Every outside action is pinned to a commit [V] | |
| A guard on destructive commands, and refusals to read key files | `.claude/` | TESTED | The tree's own note: it protects "against accident, not intent" |
| A judge of agent changes to protected paths | `scripts/agent-guard.mjs`, ADR 0117 | TESTED | Its runbook: until the check is required, a merge is not stopped, only a deployment |
| Signed images; unsigned ones refused | `deploy.yml`, `modules/binaryauthorization` | TESTED as contracts | Down with the development environment |

## 3. Design

### 3.1 Threats, ranked by expected loss

The order is judgement [E]. It starts from the likelihood and severity in
[97](97-Failure-Scenarios.md) and corrects for what Version A really holds.

| # | Threat | Likelihood, severity | What it would reach | What to do |
|---|---|---|---|---|
| 1 | The owner's mail, code host or cloud sign-in is taken | Possible, S5 | Everything: mail recovers the other accounts, and the code host decides what runs | Passkeys on all three, no recovery by text message, a second key offline. Nothing in the tree records their state (`Q-359`). `ADD`, `P0`, Phase 0 |
| 2 | The owner is deceived into paying or signing (`F80`, `F16`) | Possible, S4 | Real money. The platform cannot move any, so the owner's hand is the target | The approval page shows first whether the payee or its account is new or changed. Confirm by a number already held. `ADD`, `P1`, Phase 2 |
| 3 | A session or agent reads hostile text and acts on it (`F37`) | Attempts expected, S4 | Push rights, plus each tool the owner's account has connected. One measured session listed 412 tools; this repository asks for two [V] | Section 3.2. Connections unrelated to development are off (`Q-357`). `ADD`, `P0`, Phase 0 |
| 4 | A package or build tool is compromised (`F61`) | Possible, S5 | The build, and then a validly signed image | Section 3.4. `IMPROVE`, `P0`, Phase 0 |
| 5 | An agent weakens its own gate (`F60`, `R-49`) | Possible, S5 | The meaning of every other check | Section 3.3. `REPLACE`, `P0`, Phase 0 |
| 6 | Private things are published (`F33`, `F46`, `OD-10`) | Has happened for identifiers, in at least three more tracked files than `OD-10` names [V]. They are reported to the owner and not listed here | A licence claim, a map for threat 1, and later a seller's documents | Extend the scan to identifiers; no deal data in the repository, ever. `IMPROVE`, `P0`, Phase 0 |
| 7 | An order leaves the machine (`F08`) | Rare, S5 | The one promise the platform makes | The loopback gate on the adapter holds since pull request 370 [V]. Next, the adapter out of default builds ([39](39-Paper-Trading.md), [88](88-Network-Architecture.md)). `IMPROVE`, `P1` |
| 8 | False facts lead to a bad decision (`F36`) | Likely, S3 | A price, or wasted diligence money | Eight layers in [24](24-Data-Governance.md). `IMPROVE`, `P1`, Phase 3 |
| 9 | A model key is stolen or a loop runs away (`F51`) | Likely, S2 | The prepaid balance | Prepaid only, and a budget that stops work ([93](93-FinOps.md)). `KEEP` |
| 10 | The approval device is lost (`F47`) | Possible, S3 | Time. The thief also needs the owner's finger or code | A second key offline ([92](92-Disaster-Recovery.md)). `ADD`, `P1`, Phase 2 |

Threat 7 is ranked low by likelihood and still `P0`, because its first fix is
already written. The seven regions, the mesh and the venue feeds are not in the
table, because nothing in Version A runs them.

### 3.2 The rule of two

```mermaid
flowchart TB
    OUT["Outside text: mail, filings, pages, packages"] --> RD["Reader: no secrets, no sending"]
    RD -->|"typed fields and quoted text"| AN["Analyst agents: private facts, drafts only"]
    AN -->|"typed request"| K["Authority kernel: never reads free text"]
    O["Owner's device"] -->|"signature over one request"| K
    K --> ACT["The act"]
    WEB["Web pages and issue text"] --> RS["Research session: no push, no connections"]
    RS -->|"a note a person reads"| BS["Build session: this repository only"]
    BS -->|"pull request"| G{"Checks, judge, protected paths"}
    G -->|"owner's approval where protected"| M["Default branch"]
    M --> S["Signed image"]
```

| Process | Reads hostile text | Holds something private | Can act outside |
|---|---|---|---|
| Reader | Yes | No | Fetches from listed hosts; writes nothing out |
| Model call that extracts | Yes | The one document | No. It returns text and places, never an amount, and a field it was not asked for is dropped |
| Analyst agents | Quoted, and marked as quoted | Yes | No. Drafts and requests only |
| Authority kernel | Never | Yes | Yes, with a signature or a grant |
| Research session | Yes | No | No push, no connected accounts |
| Build session | Its own repository, and packages | No secrets | Pushes a branch; cannot merge a protected change |

Instructions to a model such as "ignore commands in the document" are kept as a
courtesy and are never counted as a control.

### 3.3 The code host: rules on paper and rules in force

| Rule | On paper | In force | Do |
|---|---|---|---|
| Checks before a merge | 7 named in `.github/rulesets` | 24, for administrators too [V] | Keep the live list and commit it |
| A review before a merge | One code owner's approval | None [V] | Sessions open pull requests under a machine identity, so that the owner can approve them. Ask for that approval on protected paths only |
| A person on protected paths | The agent-boundary check | It runs on each pull request and is not among the 24 required checks. Five of the last six merged pull requests were merged while it was red [V] | Make it required (`Q-358`) |
| The file equals the setting | A daily check | It failed on all 61 runs [V] | Apply the file, or delete the check |
| The author cannot edit the judge | Path list in `scripts/agent-policy.json` | As above | Private tests outside the repository, in Phase 13 ([81](81-Autonomous-Testing.md)) |

If the repository becomes private, rules of this kind need a paid plan
(`R-20`). That belongs in the decision on `OD-10`
([94](94-Development-Efficiency.md)).

### 3.4 Supply chain

1. **Pin every tool in a job that holds a credential**, by version and digest.
   `deploy.yml` and `vendor.yml` install the scanner with no version, after the
   cloud sign-in and before the signing step [V]. Better: scan in a job with no
   credential, and pass on the digest it scanned.
2. **Wait seven days before taking a new version**, unless it fixes a published
   flaw. The bad versions in `R-24` were live for about three hours, and eight
   of ten well-known attacks were found within a week (`R-53`, a small sample).
3. **Turn install scripts off for the web packages.** No setting does so today
   [V]. Each script the build needs is then named.
4. **Keep the allow-list, the Rust audit and the bill of materials** (`KEEP`).
   Widen the web scan, which skips development packages and moderate flaws
   (`IMPROVE`, [79](79-Technology-Intelligence.md)).
5. A model version and a dataset are supplies too: both pinned, both with a
   licence record ([31](31-Model-Routing.md), [24](24-Data-Governance.md)).

### 3.5 By version

| Version | Added |
|---|---|
| A | The fixes above; one machine with separated users; passkey sign-in; a signature for each protected act |
| B | One identity for each process; a staging project; an outside review of the authority kernel before real money is recorded |
| C | A second person and a two-person rule; one project for each company; a penetration test before any customer signs in |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.gov.control-drifted.v1` | `svc.sec.policy` | control id, expected, observed, first seen, evidence hash | the approvals inbox, `svc.eng.healing`, `svc.obs.slo` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/gov/controls` | Each control: what it expects, what was last seen, and how old that is | L1 | state filter |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `gov.control_check` | control_id, statement, expected, observed, source, checked_at, evidence_ref, state | `svc.sec.policy` | confidential |

A control with no observation in 31 days is shown as unknown and never as
passing. The table is a list of weak points, so it is not in the repository.

## 5. Brief coverage

| Item | Version A | State today | Home |
|---|---|---|---|
| Zero trust | Each hop proves who it is; no place on the network is trusted | Partly | [88](88-Network-Architecture.md) |
| Least privilege | One system user, one database role and one exit list for each kind of work | Partly; infrastructure identity too wide ([87](87-Cloud-Infrastructure.md)) | [19](19-Identity-Architecture.md) |
| Workload identity | Short tokens, no key files | Built | [19](19-Identity-Architecture.md) |
| Just-in-time access | An approval covers one request, for two minutes, once. No standing permission to change production | The verifier is built, the page is not | [86](86-Autonomy-Authorization.md) |
| RBAC and ABAC | The role gives the class of act. Attributes decide the case: data class, amount, counterparty, age | Roles only | [86](86-Autonomy-Authorization.md), [24](24-Data-Governance.md) |
| Network segmentation; Encryption | One entrance, nine exits; encrypted in transit and at rest | Designed; the proxy is built | [88](88-Network-Architecture.md) |
| Credential rotation | By age and at once on suspicion | A notice at 90 days | [20](20-Secrets-Management.md) |
| Agent isolation | Section 3.2; the sandbox has no network and no secret | Built for the lanes | [28](28-Agent-Orchestration.md) |
| Policy enforcement | One module decides, and refuses what it does not know | Spread over three crates | [86](86-Autonomy-Authorization.md) |
| Prompt injection prevention | Section 3.2, and a hostile test set | Trading side built; mail and documents new | `RG-12` |
| Data poisoning prevention | Eight layers | Partly | [24](24-Data-Governance.md) |
| Supply chain governance | Section 3.4 | Strong for Rust, weaker for the web and for build tools | Here |
| Data classification | Five classes, set by the channel before a model reads | Designed | [24](24-Data-Governance.md) |
| Audit logging | One hash chain, checked daily | Built | [91](91-Observability-SRE.md) |
| Backup protection; Disaster recovery | A second place that cannot be overwritten; keys kept apart | Not covered today | [92](92-Disaster-Recovery.md) |

## 6. Controls and authorization

Tightening a setting is `L3` with the owner told. Loosening any control,
changing the code that enforces one, or changing the list of protected paths,
is a security policy change and `L5`. Anyone may
report; any principal may engage the stop. A suspected takeover of an account
starts [97](97-Failure-Scenarios.md) row `F46`: stop first, rotate second,
investigate third.

## 7. Cost and value

No subscription is needed. The cost is one sitting of the owner for the three
accounts, a pair of hardware keys whose price is not sourced [U], and Phase 0
engineering. The value is losses that do not happen, which cannot be measured,
so the measures are ages: of the last control check, the last rotation, the
last restore. Stop condition: a control that no test can make fail is removed.

## 8. Validation

The dependency and secret scans ran for this review, and their lines are quoted
in section 2. The other suites named there exist and were not run here. Nothing
in section 3 has been built. To add:

- `no_process_reads_outside_text_and_holds_a_secret_and_can_send`
- `an_instruction_inside_a_document_changes_no_field_it_was_not_asked_for`
- `a_changed_payee_account_is_shown_first_on_the_approval_page`
- `every_tool_installed_in_a_credentialed_job_is_pinned`
- `the_live_branch_rules_equal_the_committed_file`
- `the_identifier_scan_fails_on_a_planted_identifier`

The mutation for the first: give the reader a readable secret file and see the
test fail for that reason.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| The owner approves without reading (`F58`) | A valid signature on a hostile request | Few approvals, exposure first, a daily cap ([95](95-Mobile-Command-Center.md)) |
| The approval page shows one act and has another signed. A passkey prompt names the site, not the act [A] | A grant nobody meant | [95](95-Mobile-Command-Center.md), section 3.3: a protected page, a notice from the kernel, a night's wait |
| This public document lists weak points | An attacker reads it too | All are visible in public files already; fix before more is deployed |
| The database is read by whoever runs the process | One process means one memory | Accepted in A, split in B |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-357 | Which outside accounts are connected to the assistant account that runs development sessions, and which of them does development need? The proposal is none | Owner | Phase 0 |
| Q-358 | Do sessions open pull requests under a machine identity of their own, and is the agent-boundary check made required? | Owner, in the code host's settings | Phase 0 |
| Q-359 | Are mail, code host and cloud on passkeys, with recovery by text message removed and a second key stored elsewhere? | Owner | Phase 0 |

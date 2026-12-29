# v13.0 independent review record

Date: 2026-12-23. Companion to the [v13.0 threat model](v13-threat-model.md)
and the [v13.0 blueprint](../blueprint/source/algorik-master-blueprint-v13.0.md)
§42.5. The reviewer role is an independent security reviewer, separate from
the authors of the v13.0 subsystems. The review covers the five subsystems
required by §42.5: crawler fleet and parsers, model gateway, agentic tool
runner, training corpus and profit-centre accounting.

This record is a review of paper-mode, in-tree work. It does not claim a
deployed environment, a live order path or a human-signed production release.
The paper-trading boundary is unchanged: no subsystem reviewed here submits a
live order, moves real money or calls an external service by default.

## Scope and method

For each subsystem the reviewer read the requirement statements in
`docs/blueprint/requirements/R13-M1.json`, the v13.0 blueprint sections
§34–§43, the v13.0 service crates and their tests, and the runbooks in
`docs/ops/runbooks/`. The reviewer checked that each named threat class
(misuse, prompt injection, poisoning, supply chain and data leakage) has a
control or an open finding, that a failure or gap is tracked to an owner, and
that no control depends on a model or an agent for a deterministic safety
decision.

Finding severities: **High** — could break a boundary or corrupt a ledger
record if unaddressed; **Medium** — weakens a control or hides a failure;
**Low** — documentation or operation gap.

## 1. Crawler fleet and parsers

- **Reviewer:** independent security reviewer (not an author of the ingestion
  crates).
- **Scope:** coverage matrix, crawl frontier and cursors, the per-fetch
  legality decision, pass-through manifests, isolated scout-zone plan,
  provenance and poisoning controls.
- **Threat classes checked:** misuse (refused fetch quarantined, sanctioned
  and dark-web sources excluded), prompt injection (fetched content is data,
  never an instruction, and cannot invoke a tool, change policy or spend
  budget), poisoning (quarantine, reputation decay, corroboration), supply
  chain (no new third-party crate, in-tree proxy, static egress identity) and
  data leakage (raw payload discarded; personal data minimised at extraction).
- **Findings:**

| Id | Severity | Finding | Owner | Status |
|---|---|---|---|---|
| V13-TM-01 | Medium | A source's jurisdiction rule needs a scheduled re-check record; a stale rule is caught only when the re-check date is read | Ingestion owner | Open |
| V13-TM-02 | Medium | No deployed scout zone exists; the plan and a static test hold the boundary, not a deployed run | Cloud platform engineer | Open |

- **Sign-off:** the paper-mode ingestion design and tests address the five
  threat classes. Sign-off is given with findings V13-TM-01 and V13-TM-02
  open and tracked to closure; no deployed crawler fleet is claimed.

## 2. Model gateway

- **Reviewer:** independent security reviewer (not an author of the frontier
  AI crate).
- **Scope:** per-role model registry admission, provider-neutral gateway with
  budgets and failover, usage ledger, determinism-required refusal, grounded
  reasoning and numeric guard.
- **Threat classes checked:** misuse (role, expiry and cap checks before
  dispatch; determinism-required work refuses the gateway), prompt injection
  (untrusted input, cited evidence, numeric guard rejects model-supplied
  numbers), poisoning (evaluation, drift, failover and retirement), supply
  chain (admission requires red-team results, cost, residency and provider
  terms; a finding blocks promotion) and data leakage (no credential in a
  model, sandboxed generated code, usage record limits).
- **Findings:**

| Id | Severity | Finding | Owner | Status |
|---|---|---|---|---|
| V13-TM-03 | Medium | Per-agent spend caps rely on the caller identity supplied by the manifest; a shared identity weakens attribution | Frontier AI owner | Open |

- **Sign-off:** the paper-mode gateway and registry tests address the five
  threat classes. Sign-off is given with finding V13-TM-03 open; no external
  provider is enabled by default and no frontier model is called from the
  order path.

## 3. Agentic tool runner

- **Reviewer:** independent security reviewer (not an author of the agentic
  controls).
- **Scope:** typed allow-listed tools, capability gates, separation of duties,
  research refusal of order and policy changes, prompt-injection fixtures,
  sandbox and output validation.
- **Threat classes checked:** misuse (research cannot order, approve or change
  policy; ungranted tool refused), prompt injection (fixtures cannot expand
  permissions; untrusted content cannot instruct), poisoning (evidence ids and
  contradiction surfaced; no evidence means no authority), supply chain
  (schema validation and audited tool registry) and data leakage (sandbox has
  no secrets; no network unless granted; no credential or external send tool).
- **Findings:**

| Id | Severity | Finding | Owner | Status |
|---|---|---|---|---|
| V13-TM-04 | Medium | The sandbox is local pure logic in this tree; a deployed runtime needs its own image and egress review | Security reviewer | Open |

- **Sign-off:** the paper-mode agentic controls and prompt-injection fixtures
  address the five threat classes. Sign-off is given with finding V13-TM-04
  open.

## 4. Training corpus

- **Reviewer:** independent security reviewer (not an author of the training
  corpus controls).
- **Scope:** training dataset manifest of sources, licences, terms, allowed
  purposes and exclusion or opt-out list; refusal of a forbidden document;
  model pack provenance, signature, attestation and independent evaluation.
- **Threat classes checked:** misuse (refuse a document whose terms forbid
  training), prompt injection (instruction-like content is data, red-team
  fixtures), poisoning (quarantine and exclusion before the corpus; drift
  monitoring after training), supply chain (source hashes and rights in the
  manifest; signed and attested pack) and data leakage (personal data
  minimised at extraction; pack names its corpus and rights).
- **Findings:**

| Id | Severity | Finding | Owner | Status |
|---|---|---|---|---|
| V13-TM-05 | High | Deletion or takedown propagation to already trained weights is not built; only the corpus manifest and model-pack provenance record exist | Model governance owner | Open |

- **Sign-off:** the paper-mode corpus-rights and provenance controls address
  the five threat classes. Sign-off is given with high finding V13-TM-05 open
  and tracked to closure; model packs trained from a source under takedown
  must be withdrawn or rebuilt before promotion.

## 5. Profit-centre accounting

- **Reviewer:** independent security reviewer (not an author of the Money
  Engine crate).
- **Scope:** double-entry ledger postings, profit-centre subledgers, cost-to-
  edge postings, attribution residual, deterministic loss budgets and kill
  rules, the daily report from the ledger, close and jurisdictional tax.
- **Threat classes checked:** misuse (no widening or clearing by a model or
  agent; no hand edit of booked profit, fills or costs), prompt injection (no
  ledger write from a model; numbers are observed or computed), poisoning
  (conduct checks refuse wash, self-trading, spoofing, layering, fake volume
  and fabricated revenue), supply chain (double-entry, zero residual,
  subledger-to-ledger close with zero unexplained difference) and data leakage
  (paper records and identifier-based attribution; no secret or account
  identifier in logs).
- **Findings:**

| Id | Severity | Finding | Owner | Status |
|---|---|---|---|---|
| V13-TM-06 | Medium | A privileged writer to the ledger remains a residual control point; reconciliation and the event log detect a break rather than prevent it | Money Engine owner | Open |

- **Sign-off:** the paper-mode accounting controls and tests address the five
  threat classes. Sign-off is given with finding V13-TM-06 open; a break
  blocks the close and opens an incident.

## Findings tracked to closure

| Id | Subsystem | Severity | Owner | Status | Closure evidence required |
|---|---|---|---|---|---|
| V13-TM-01 | Crawler fleet and parsers | Medium | Ingestion owner | Open | Re-check schedule record and a test that a stale rule is flagged |
| V13-TM-02 | Crawler fleet and parsers | Medium | Cloud platform engineer | Open | A deployed scout zone with a proxy identity and audit stream |
| V13-TM-03 | Model gateway | Medium | Frontier AI owner | Open | Per-agent cap test using a non-shared caller identity |
| V13-TM-04 | Agentic tool runner | Medium | Security reviewer | Open | Sandbox image and egress review recorded |
| V13-TM-05 | Training corpus | High | Model governance owner | Open | Withdraw-or-rebuild path for a pack from a removed source, with a test |
| V13-TM-06 | Profit-centre accounting | Medium | Money Engine owner | Open | Reconciliation and event-log evidence for a prevented or detected hand edit |

A finding moves to Closed only when its owner adds the closure evidence and
the reviewer records the closure here. No finding on this page is closed by
this review.

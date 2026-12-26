# v13.0 threat model

Date: 2026-12-23. Companion to the general [threat model](threat-model.md) and
to the [v13.0 independent review](v13-independent-review.md). This page covers
the five v13.0 subsystems required by §42.5 of the
[v13.0 blueprint](../blueprint/source/algorik-master-blueprint-v13.0.md):
the crawler fleet and parsers, the model gateway, the agentic tool runner,
the training corpus and profit-centre accounting.

The paper-trading boundary applies to every row: the platform never submits a
live order and never moves real money. Fetched content is untrusted
pass-through and never an instruction. A capability is off by default under
its owner switch until a recorded owner decision enables it.

## 1. Crawler fleet and parsers

**Assets.** The evidence graph, source legality records, crawl cursors and
manifests, the isolated scout zone, the model gateway and the world model.

| Threat | Path | Controls | Residual risk |
|---|---|---|---|
| Misuse | An operator or agent points the fleet at a source whose robots, terms or jurisdiction forbid it, or at a sanctioned or dark-web source | Stored legality decision before every fetch; sanctions and dark-web exclusion; honest user agent; no CAPTCHA, anti-bot, paywall or authentication bypass; refused fetch quarantined and logged; per-domain rate limits and crawl budget | A new jurisdiction rule can be missed until its re-check date; the first open finding is below |
| Prompt injection | A fetched page carries text that asks an agent or tool to act | Fetched content is untrusted data in structured fields; a parser only extracts declared fields; content cannot invoke a tool, change a policy or spend budget; agentic tool calls are capability-gated and audited | A parser bug could pass instruction-like text into a summary; summaries never carry decision authority |
| Poisoning | Spam, synthetic content, coordinated inauthentic behaviour or an anomalous feed enters evidence | Corroboration weight for independence and canonical precedence; duplicates collapse; contradictions preserved; poisoning detector quarantines a suspect source with a recorded reason and reputation decay | A patient, low-volume poisoning campaign may take several fetches to cross the detector threshold |
| Supply chain | A dependency, parser or proxy image is replaced or compromised | Allow-listed dependencies; no new third-party crate for v13.0; policy proxy owned in-tree; immutable images and signature checks in the deployment path; no secrets in the scout zone | No deployed scout zone exists yet; the image and proxy path is not exercised in a deployed environment |
| Data leakage | A fetched payload carries personal data, credentials or restricted content into durable storage | Pass-through discards the raw payload; only manifest, hash, locator, retrieval time, licence snapshot, parser lineage, cursor and compact knowledge persist; personal data is classified and minimised or redacted at extraction unless a recorded lawful basis and retention class permit it; takedown and opt-out propagate to derived claims | Derived features built before a takedown may need rebuild; the propagation record is the evidence of closure |

## 2. Model gateway

**Assets.** Provider credentials, spend budgets, model registry records, the
usage ledger and the slow-lane reasoning outputs.

| Threat | Path | Controls | Residual risk |
|---|---|---|---|
| Misuse | A caller uses a model outside its role, past an expiry, or for determinism-required work | Registry admission per role with a pinned version, owner, expiry and rollback path; gateway routes by role, budget, latency and policy; per-agent and per-strategy caps; over-cap refused before dispatch; determinism-required work cannot reach the gateway | Shared agent identities could blur per-agent caps; the usage ledger records the caller role and agent |
| Prompt injection | Retrieved content or tool output tries to redirect the model or a downstream agent | Untrusted content is data; grounded proposals must cite evidence ids; a model-supplied number is rejected by the numeric guard; no frontier model on the order path | Indirect injection through a summarised document remains a model-behaviour risk; red-team fixtures probe it and a finding blocks promotion |
| Poisoning | A compromised or degraded provider returns malformed, biased or repeated output | Failover without changing the caller; champion/challenger and drift monitoring; calibration and hallucination tests; a model below its measured cost or past expiry is retired | Failover can prefer a cheaper provider whose quality drops between evaluations; the evaluation cadence is the control |
| Supply chain | An unvetted model, provider or self-hosted weight is added | No model is called because it is new; admission requires evaluation, red-team results, cost, latency, residency and provider-term review; a red-team finding blocks promotion until fixed | A provider can change a pinned model behind the API; the registry pins version and re-evaluation detects drift |
| Data leakage | Secrets, prompts or personal data leave to a provider or enter logs | No model holds a credential or an external send tool; generated code runs sandboxed with no secrets or network unless granted; usage records keep role, model, tokens and cost, not prompt secrets; data-residency and provider-term review | Provider-side retention is contractual; a provider-term change reopens the admission record |

## 3. Agentic tool runner

**Assets.** Tool permissions, the audit log, capital and policy state, the
agent manifests.

| Threat | Path | Controls | Residual risk |
|---|---|---|---|
| Misuse | A research agent submits an order, approves a thesis, changes a policy or calls a tool it was not granted | Typed, allow-listed tools per manifest; capability-gated access; separation of duties; a research agent cannot order, approve or change policy; every tool use is audited | A misconfigured manifest could grant a tool it should not; the manifest is validated and reviewed |
| Prompt injection | Fetched content or a model proposal instructs the agent to expand permissions or redirect its task | Untrusted fetched content is never an instruction; tool allow-list and manifest are checked on every call; prompt-injection fixtures must fail to expand permissions | A new tool schema added later may not have a fixture until it is reviewed |
| Poisoning | A poisoned memory or evidence record steers an agent plan | Evidence ids and provenance on every proposal; contradictions surfaced; a claim with no supporting evidence has no decision authority; sandboxed generated code has no network | Long-lived agent memory is bounded; a stale claim must be re-grounded at use |
| Supply chain | A tool, sandbox image or schema is substituted | Typed schema validation before use; sandbox denies secrets and network unless granted; audited tool registry; allow-listed dependencies | The runtime sandbox is local pure logic in this tree; a deployed sandbox needs its own image and policy review |
| Data leakage | Generated code or a tool reads secrets or sends data out | Sandbox with no secrets; no network unless the manifest grants it; output schema validation; no agent holds a credential or an external send tool | A granted network tool is an explicit risk; each grant is reviewed and logged |

## 4. Training corpus

**Assets.** Source manifests and rights, training datasets, model packs and
their lineage.

| Threat | Path | Controls | Residual risk |
|---|---|---|---|
| Misuse | A document is used for training when its licence or terms forbid it | Every training dataset is built from a recorded manifest of source documents, licences, terms, allowed purposes and exclusion or opt-out list; training refuses a forbidden document; a model pack carries the provenance record | A licence term can change after ingestion; the licence snapshot and re-check date are the control |
| Prompt injection | Training data contains instructions that survive into behaviour | Instruction-like fetched content is untrusted data; corpus review and red-team fixtures include injection strings; outputs are grounded and numerically guarded | Quality of corpus filtering is a statistical property, not a proof |
| Poisoning | Synthetic or adversarial examples bias the trained model | Source reputation, corroboration and poisoning quarantine before the corpus; exclusion list; independent evaluation and drift monitoring after training | A subtle backdoor can pass evaluation; red-teaming and champion/challenger are the detection path |
| Supply chain | An unlicensed dataset or unreviewed model pack enters training or distribution | Manifest with source hashes and rights; no document from a quarantined source; signed, versioned, attested model pack with independent evaluation; allow-listed tooling | Third-party training stack is not in this tree; the model pack provenance is the boundary |
| Data leakage | Personal data or secrets enter training data | Personal data classified and redacted at extraction; raw personal data never enters evidence, features or the world model without a lawful basis and retention class; pack carries corpus manifest and rights | Deletion propagation to already trained weights is a retained open finding |

## 5. Profit-centre accounting

**Assets.** The general ledger, profit-centre subledgers, cost postings,
attribution, tax records and the daily report.

| Threat | Path | Controls | Residual risk |
|---|---|---|---|
| Misuse | An operator, agent or model widens a loss budget, raises a limit, clears a kill or edits a booked figure | Limits, loss budgets and kill rules are deterministic; no model or agent can change them; paid-in profit and reports are computed from postings by code; hand edits are refused and a break opens an incident | A privileged human with write access to the ledger remains a control point; the event log and reconciliation detect a break |
| Prompt injection | A model proposal tries to book profit or write a ledger posting | Only ledger postings recognise revenue, cost, fee and profit; a model produces no decision number; numeric guard rejects model-supplied numbers; daily report is computed from the ledger | A compromised upstream proposal can still prompt an operator; the posting requires its own record |
| Poisoning | Fake fills, fabricated revenue, wash or self-trading inflate a day's profit | Conduct checks refuse wash, self-trading, spoofing, layering, fake volume and fabricated revenue; profit comes only from reconciled simulated fills and lawful simulated revenue; targets are never booked | Collusion across two simulated venues would still need both books to agree; reconciliation covers the gap |
| Supply chain | A ledger component or price feed substitution changes balances | Double-entry postings; attribution residual must be zero; subledger-to-ledger close with zero unexplained difference; allow-listed dependencies and in-tree ledger | Recovery and restore are tested on the backup artifact; a break during restore is an incident |
| Data leakage | Client, counterparty or personal data appears in a report or log | Paper-only records; cost and attribution records use identifiers, not customer data; no secret or account identifier in logs; licence and residency records keep the basis | No external customer data exists under the paper ceiling; the control prevents a future path |

## Open findings

| Id | Subsystem | Finding | Owner | Status |
|---|---|---|---|---|
| V13-TM-01 | Crawler fleet and parsers | Source jurisdiction rules need a scheduled re-check record per source; a stale rule is currently caught only when the re-check date loads | Ingestion owner | Open |
| V13-TM-02 | Crawler fleet and parsers | No deployed scout zone exists, so the proxy identity and audit stream are checked by the plan and a static test, not by a deployed run | Cloud platform engineer | Open |
| V13-TM-03 | Model gateway | Per-agent spend caps depend on the caller identity the manifest supplies; a shared identity weakens attribution | Frontier AI owner | Open |
| V13-TM-04 | Agentic tool runner | The sandbox is local pure logic in this tree; a deployed runtime needs its own image and egress review | Security reviewer | Open |
| V13-TM-05 | Training corpus | Deletion or takedown propagation to already trained weights is not built; only corpus and pack provenance records exist | Model governance owner | Open |
| V13-TM-06 | Profit-centre accounting | A privileged writer to the ledger remains a residual control point; event-log and reconciliation checks detect but do not prevent it | Money Engine owner | Open |

Every open finding has an owner and stays open until the owner closes it with
evidence in the [independent review record](v13-independent-review.md).

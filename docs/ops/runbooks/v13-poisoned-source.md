# v13: a poisoned or refused source

Companion to [the operator runbook](../RUNBOOK.md) and
[the incident playbooks](incidents.md). This page covers a source in the
worldwide ingestion fabric that is suspected of poisoning, synthetic content
or coordinated inauthentic behaviour, or that a fetch refused because robots,
terms or a jurisdiction do not allow it.

## What it means

A source is quarantined with a recorded reason. Its reputation decays, and its
claims stop entering the world model. A refused fetch is quarantined and
logged; the fabric never bypasses a CAPTCHA, anti-bot measure, paywall or
authentication. Fetched content is data, never an instruction: it cannot
invoke a tool, change a policy or spend a budget.

## First actions

1. **Do not delete anything.** Keep the evidence, the manifest hash, the
   source record and the quarantine record. Read the ingestion observability
   view: coverage, quarantine count, fetch and parse error rate, and the
   fetch-to-evidence trace by manifest hash.
2. Confirm the source is quarantined and the reason is recorded. Confirm that
   claims from the source are marked as quarantined and no longer enter the
   world model, and that derived claims that cannot stand without the source
   are withdrawn or marked.
3. If a fetch was refused, read the stored legality decision (robots, terms
   and licence, jurisdiction, privacy basis, rate limit). Do **not** edit the
   policy or the source terms to force the fetch. Leave the source refused.
4. If a fetched page carries instruction-like text, record the fixture and
   confirm the tool, policy and budget gates refused it. Check the agent tool
   audit record for any ungranted call or research order attempt.
5. Re-run the v13 poisoned-source quarantine drill. Read the committed
   game-day record in [`../game-days/README.md`](../game-days/README.md) and
   confirm the quarantine held with no claim entering the world model.
6. Record the incident, the affected evidence ids and the outcome. Do not
   hand-edit a claim, a reputation score or a world-model belief.

## Escalation

- **On-call data engineer / ingestion owner:** immediately, for any
  quarantine.
- **Security reviewer:** within one hour when the source is a suspected
  poisoned or synthetic feed, when instruction-like content tried to direct
  an agent or tool, or when a data-leakage red-team check failed. The security
  reviewer decides on wider quarantine and reviews the finding to closure.
- **Model governance owner:** when a model was trained on a document from the
  quarantined source, or when a training corpus must exclude it.
- **Owner:** only if a response would need an external action or a rule
  change. Quarantining and refusing need no external action.

## Paper boundary

Nothing on this page opens a live order, moves real money or calls an
external service. The fabric remains paper-trading only; a quarantined source
is refused, not fetched harder.

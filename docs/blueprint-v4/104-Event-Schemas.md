# 104. Event schemas

> [Blueprint v4](README.md). Built today: hash-chained envelopes for trading events. Authority: writers are services only.

## Envelope, existing, reused

| Field | Meaning |
|---|---|
| `id`, `seq`, `prev_hash`, `hash` | Position in the chain |
| `type`, `version` | Schema |
| `occurred_at`, `known_at`, `recorded_at` | Clocks |
| `actor` | Person, service, or role run with the person behind it |
| `entity`, `deal` | Scope; mandatory for the new types |
| `caused_by` | Earlier event |
| `body` | Below. **No confidential text, only ids and hashes** |

## New types

| Type | Body | Written by |
|---|---|---|
| `listing.seen.v1` | source, licence, external id, region, trade, ask, claimed earnings, fingerprint | Desk |
| `listing.screened.v1` | verdict, rule, rule version | Desk |
| `file.received.v1` | hash, class, pages, destroy_by | Intake |
| `file.destroyed.v1` | hash, reason | Intake |
| `claim.recorded.v1` | subject, predicate, value, label, source hash, page, position | Claims store |
| `claim.superseded.v1` | old, new, reason | Claims store |
| `deal.moved.v1` | from, to, approval id | Desk |
| `valuation.computed.v1` | input ids, model version, range, maximum price, flip points | Desk |
| `structure.computed.v1` | case, amounts, cover, stress, rejection rule | Desk |
| `challenge.raised.v1` | target, objection, evidence, state | Challenger |
| `approval.requested.v1`, `approval.decided.v1` | text hash, level, expiry, decision, passkey reference | Approval service |
| `forecast.made.v1`, `forecast.resolved.v1` | question, probability, baseline, date; outcome, score | Forecast log |
| `model.called.v1` | task, tier, tokens, cost, check result; no prompt text | Gateway |
| `account.changed.v1` | account id, stage, expiry | Registry |
| `initiative.changed.v1` | company, stage, predicted, measured | Desk |
| `stop.changed.v1` | on or off, person, reason | API |

## Claim labels

| Label | Meaning | May rise to verified by |
|---|---|---|
| seller-reported | Someone with an interest says so | Match with a record from the source itself |
| independently verified | Matched to a bank, tax, registry or processor record | n/a |
| estimated | Computed from other claims | Verified inputs, and then it is still a computation |
| platform assumption | Chosen by us | Never; it is replaced |

A total takes the weakest label of its parts.

```json
{"type":"claim.recorded.v1","entity":"target_14","deal":"d_14",
 "actor":"reader-run-88 for owner",
 "body":{"subject":"target_14","predicate":"revenue.2025",
  "value":{"amount":"2400000.00","currency":"USD"},"label":"seller-reported",
  "source":"sha256:…","page":7,"position":"row 3","second_reading":"equal"}}
```

## Evolution

Adding an optional field keeps the version. Everything else makes a new one, and readers keep old ones forever, since the log is forever. A test replays a stored sample of each version.

```mermaid
flowchart LR
  S[Service] --> V{Schema valid?<br/>scope present?}
  V -->|no| X[Refused]
  V -->|yes| A[Append, chained]
  A --> R1[Desk view]
  A --> R2[Books]
  A --> R3[Forecast scores]
  A --> R4[Off-site copy]
```

## Failure

An unknown type on reading is kept and counted, never dropped. A break in the chain stops writing ([97](97-Failure-Scenarios.md), row 66). Repeated delivery is harmless: `caused_by` and the fingerprint identify it.

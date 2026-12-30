# 103. API contracts

> [Blueprint v4](README.md). Built today: 67 routes with a generated OpenAPI 3.1 document, without response bodies. Authority: roles per route.

## Rules for all routes

| Topic | Contract |
|---|---|
| Base | `/v1`, JSON, UTF-8, times in UTC |
| Money | `{"amount":"1579697.00","currency":"USD"}`; a string, never a JSON number |
| Figure | Every business figure carries `label`, `as_of`, `source_ids` |
| Identity | Session cookie or token; `entity` claim limits what is seen |
| Repeats | Every write needs `Idempotency-Key`; the same key returns the first answer |
| Lists | `limit` up to 100, `cursor` |
| Errors | `{"code","message","what_to_do","event_id"}`; 400 invalid, 401, 403 not allowed, 404, 409 wrong state, 422 rule refused, 429 budget, 503 risk rules silent |
| Change | New optional fields freely; anything else needs `/v2`. Checked in CI against the portal |

## New routes

| Method and path | Purpose | Role | Notable answers |
|---|---|---|---|
| `POST /v1/files` | Upload to a deal or entity | Owner | 422 if the class is missing |
| `GET /v1/listings` | Search | Reader | |
| `POST /v1/listings/{id}/verdict` | Record agreement or not | Owner | |
| `GET /v1/deals`, `GET /v1/deals/{id}` | Pipeline, one deal | Reader | |
| `POST /v1/deals/{id}/transitions` | Move stage | Owner | 409 for a skipped stage, 403 without approval |
| `POST /v1/deals/{id}/valuations` | Run valuation with inputs | Owner | Returns range and flip points |
| `POST /v1/deals/{id}/structures` | Run financing cases | Owner | 422 with the rejection rule |
| `GET /v1/deals/{id}/claims` | Evidence with labels | Reader | |
| `GET /v1/lenders`, `GET /v1/investors` | Registry, ranked for a deal | Owner | Hides stale entries |
| `GET /v1/approvals`, `POST /v1/approvals/{id}/decision` | Inbox | Owner with fresh passkey | 409 if text hash changed |
| `GET /v1/accounts` | Registry | Owner | Never a secret value |
| `GET /v1/spend` | Cost by tag | Reader | |
| `GET /v1/net-worth` | One page | Owner | Paper money excluded |
| `POST /v1/stop` | Stop switch | Any signed-in person | 200 always when recorded |
| `POST /v1/ask` | Question over claims | Reader | Answer with claim ids; cannot act |

## Example

```json
POST /v1/deals/d_14/structures
{"price":{"amount":"2387200.00","currency":"USD"},"cases":["conventional","seller_note"]}

422
{"code":"cover_below_limit",
 "message":"Base cover is 1.04. The limit is 1.50.",
 "what_to_do":"Lower the price to 1579697 or less, or verify more earnings.",
 "event_id":"ev_0193"}
```

```mermaid
sequenceDiagram
  participant W as Portal
  participant A as API
  participant D as Desk
  participant R as Risk rules
  participant L as Event log
  W->>A: structures, idempotency key
  A->>A: role, entity, same key seen?
  A->>D: price, cases
  D->>R: results
  R-->>D: pass or rule broken
  D->>L: result recorded, also a refusal
  D-->>A: result
  A-->>W: 200 or 422
```

## First repair to the existing surface

Response bodies are missing from the generated document. They are added for the routes the portal uses, and the portal's types are generated from them, so a changed field fails the build and not the phone.

**No route submits an order, a payment, an application or a message to an outsider.** A test lists all routes and refuses such verbs.

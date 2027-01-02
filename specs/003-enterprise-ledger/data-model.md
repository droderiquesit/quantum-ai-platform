# Data model: Enterprise Ledger

Common fields are in `SD-05`. Retention: entries, obligations and the register for the life of the entity plus 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Entry** (`DE-26`) | `entry_id`, `entity_id`, `entry_date`, `lines[] {account, side, minor, currency}`, `source_event`, `rule_version`, `reverses`, `previous_digest` | Balances in each currency. One for each `source_event` and rule |
| **Account** | `account_id`, `entity_id`, `type`, `currency`, `active_from`, `active_to` | No posting outside its active time |
| **Period** | `entity_id`, `month`, `state`, `signed_by` | open → soft-closed → closed |
| **Bucket** | `purpose`, `restricted`, `committed`, `available` | Six purposes. Available is derived, never entered |
| **Reservation** | `reservation_id`, `bucket`, `minor`, `state`, `expires_at` | Check and hold in one step |
| **Statement line** (`DE-29`) | `line_id`, `account_id`, `booked_on`, `minor`, `currency`, `provider_ref`, `file_digest`, `matched_to` | One match at most; `matched_to` may name several entries |
| **Break** | `break_id`, `class`, `opened_on`, `owner`, `resolution` | Six classes. Closed only by a match or a signed adjustment |
| **Obligation** (`DE-45`) | `obligation_id`, `kind`, `counterparty`, `due_on`, `buffer_days`, `minor`, `document_digest`, `state`, `payee_confirmed` | No obligation without a document |
| **Interest** | `holder`, `entity`, `economic_share`, `voting_share`, `from`, `to`, `document_digest` | Shares as exact fractions; never above one in total |
| **Cash projection** | `as_of`, `case`, `weeks[]`, `months[]`, `shortfalls[]` | `case` is normal or stressed; built from confirmed balances only |
| **Place** (`DE-95`) | `place_id`, `entity_id`, `currency`, `registered_at`, `floor`, `target`, `ceiling`, `largest_loss` | floor ≤ target ≤ ceiling ≤ largest loss; usable 24 hours after registration |
| **Supply move** | `from`, `to`, `minor`, `state`, `arrives_by` | One side is the home account; proposed → on its way → arrived or failed; *unknown* after a lost answer, and then never sent again. `ALG-TREASURY` later turns this record into the full movement (`DE-107`) |
| **Money need** (`DE-95`) | `place`, `kind`, `amount_low`, `amount_high`, `needed_at`, `chance`, `cost_if_missing` | Times carry their zone |
| **Way to send** | `from`, `to`, `fee`, `duration`, `latest_hour`, `closed_days[]` | One for each pair of places and currency |

Constrained fields, each cited by the task that enforces it: `Account.active_to`, `Break.class`, `Break.opened_on`, `Break.resolution`, `Bucket.available`, `Entry.lines`, `Entry.previous_digest`, `Entry.reverses`, `Entry.source_event`, `Interest.document_digest`, `Interest.economic_share`, `Interest.voting_share`, `Obligation.buffer_days`, `Obligation.document_digest`, `Obligation.payee_confirmed`, `Obligation.state`, `Period.signed_by`, `Period.state`, `Reservation.expires_at`, `Reservation.state`, `Statement line.file_digest`, `Statement line.matched_to`, `Cash projection.case`, `Cash projection.shortfalls`, `Place.registered_at`, `Place.floor`, `Place.target`, `Place.ceiling`, `Place.largest_loss`, `Supply move.from`, `Supply move.to`, `Supply move.state`, `Money need.needed_at`, `Money need.chance`, `Money need.cost_if_missing`, `Way to send.latest_hour`, `Way to send.closed_days`.

## State changes

**Period**: open accepts entries; soft-closed accepts only signed adjustments; closed accepts nothing. Never back.

**Obligation**: recorded → scheduled → reserved → paid | disputed | waived by the owner. Late is a flag, not a state.

**Break**: open → matched | adjusted. Ageing counts business days.

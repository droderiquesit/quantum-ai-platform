# Data model: Venture Studio

Common fields are in `SD-05`. Retention: ventures, evidence, tranches and decisions 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Venture** (`DE-38`) | `venture_id`, `stage`, `stop_rules`, `rules_digest`, `state`, `lessons` | `rules_digest` is set before the first tranche and never changes for it |
| **Demand evidence** | `kind`, `rank`, `payment_ref`, `customer_ref` | Without `payment_ref` the rank cannot be payment or deposit |
| **Tranche** | `stage`, `purpose`, `payee_classes[]`, `item_cap`, `total_cap`, `expires_at`, `approval` | All required; one envelope |
| **Unit economics** | `period`, `contribution`, `acquisition_cost`, `churn`, `lowest_cash`, `lowest_month` | Computed, never typed |
| **Route comparison** | `routes[6]`, `chosen`, `reason` | Doing nothing is one of the six |
| **Customer record** | `business`, `first_contact`, `consent`, `stopped_at`, `payments[]` | One for each business; `stopped_at` is checked by all |
| **Channel test** | `channel`, `spend`, `caused`, `compared_with`, `ends_at` | No result without a group to compare |

Constrained fields, each cited by the task that enforces it: `Channel test.caused`, `Channel test.compared_with`, `Customer record.consent`, `Customer record.stopped_at`, `Demand evidence.payment_ref`, `Demand evidence.rank`, `Route comparison.reason`, `Route comparison.routes`, `Tranche.expires_at`, `Tranche.item_cap`, `Tranche.payee_classes`, `Tranche.total_cap`, `Unit economics.churn`, `Unit economics.contribution`, `Unit economics.lowest_cash`, `Venture.rules_digest`, `Venture.state`, `Venture.stop_rules`.

## State changes

**Venture**: problem → concept → prototype → demand test → pilot → launch → scaling → handed over; any state → stopped. `stopped` is final; a new attempt is a new venture.

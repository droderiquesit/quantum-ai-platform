# Data model: Company Operations and Exit

Common fields are in `SD-05`. Retention: packs, group reports, initiatives, agreements and reviews 7 years.

| Entity | Key fields | Rules |
|---|---|---|
| **Initiative** (`DE-39`) | `company`, `baseline`, `measure`, `owner`, `class`, `closes_seen`, `stop_rule`, `state` | `verified` needs `closes_seen` of 2, or `contracted` with a contract |
| **Report pack** (`DE-40`) | `company`, `period`, `version`, `statements`, `signer` | Signed; immutable; from a locked month |
| **Group report** | `packs[]`, `eliminations[]`, `differences[]`, `rates{}`, `complete` | `complete` is false when a pack is missing |
| **Service agreement** | `provider`, `receiver`, `price_basis`, `term` | `price_basis` is a fee or hours, never a share of savings |
| **Company review** | `company`, `options[10]`, `redeploy_return`, `chosen` | All ten present, each with value or reason |

Constrained fields, each cited by the task that enforces it: `Company review.options`, `Company review.redeploy_return`, `Group report.complete`, `Group report.differences`, `Group report.rates`, `Initiative.class`, `Initiative.closes_seen`, `Initiative.measure`, `Initiative.stop_rule`, `Report pack.signer`, `Report pack.version`, `Service agreement.price_basis`.

## State changes

**Initiative**: proposed → approved → running → verified | stopped. **Class**: speculative → probable → contracted or verified.

**Pack**: due → published → corrected by a new version.

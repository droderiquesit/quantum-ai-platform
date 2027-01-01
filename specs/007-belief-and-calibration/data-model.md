# Data model: Belief and Calibration

Common fields are in `SD-05`. Retention: claims and effects 7 years, forecasts 10 years, calibration permanently.

| Entity | Key fields | Rules |
|---|---|---|
| **Claim** (`DE-19`) | `claim_id`, `state`, `grade`, `evidence[]`, `depends_on[]`, `confidence_parts{}`, `available_at`, `author`, `class_ok` | Versioned; no circle in `depends_on`. States: draft, active, contested, superseded, retracted |
| **Forecast** (`DE-16`) | `forecast_id`, `distribution`, `resolves_on`, `truth_source`, `baseline`, `cutoff`, `score` | Immutable after cutoff; scored once per outcome; a corrected outcome adds a score beside the first |
| **Calibration record** (`DE-20`) | `domain`, `author`, `bin`, `stated`, `observed`, `count` | Shown with its count |
| **Contradiction** | `claims[2]`, `type`, `discriminator`, `resolution` | Stays open until resolved or carried |
| **Causal estimate** (`DE-24`) | `design`, `assumptions`, `effect`, `interval`, `refutations[]`, `status` | `unknown` when a refutation fails |

Constrained fields, each cited by the task that enforces it: `Calibration record.count`, `Causal estimate.design`, `Causal estimate.interval`, `Causal estimate.refutations`, `Causal estimate.status`, `Claim.available_at`, `Claim.class_ok`, `Claim.confidence_parts`, `Claim.depends_on`, `Claim.evidence`, `Claim.grade`, `Claim.state`, `Contradiction.resolution`, `Contradiction.type`, `Forecast.baseline`, `Forecast.cutoff`, `Forecast.distribution`, `Forecast.resolves_on`, `Forecast.score`, `Forecast.truth_source`.

## State changes

**Claim**: draft → active → contested | superseded | retracted; contested → active | superseded | retracted. Superseded and retracted are final and stay readable.

**Forecast**: issued → due → scored | overdue → unresolvable.

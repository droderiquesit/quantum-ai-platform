# Research: Belief and Calibration

Sources: blueprint chapter 10 and section 19.4; the component audit; the code named below.

### R1. Owner of the record

- **Decision**: A new service, fed by existing parts
- **Rationale**: No existing crate can hold it without a dependency on another service
- **Alternatives**: The evidence library (no store of its own); the reasoning engine (would import four others)

### R2. Dependence

- **Decision**: The existing effective-number method with stored correlations
- **Rationale**: §10.4, item 3; already tested
- **Alternatives**: Counting sources

### R3. Dull alternative

- **Decision**: Fixed when the forecast is issued: last value, base rate or published consensus by type
- **Rationale**: §10.5
- **Alternatives**: Chosen at scoring (can be chosen to flatter)

### R4. Causal estimates

- **Decision**: Extend the in-tree model with placebo and negative-control tests
- **Rationale**: It already refuses confounded designs
- **Alternatives**: DoWhy (new dependency in a second runtime)

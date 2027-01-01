# Research: Opportunities with Many Legs

Sources: blueprint chapter 59, the code named below and the earlier designs in `docs/product/RECONCILIATION.md`.

### R1. Partial states of 20 legs

- **Decision**: Exact for up to 12 legs; above that, grouped by exposure, with a bound proven for each group
- **Rationale**: 2 to the power 20 states for each candidate is too slow
- **Alternatives**: Sampling without a bound

### R2. Dependence of fills

- **Decision**: One shared stress factor by venue and market
- **Rationale**: Explains most joint failures with one number
- **Alternatives**: Treating legs as independent (too hopeful)

### R3. Search

- **Decision**: Bounded depth, then exact check
- **Rationale**: Exists and is tested
- **Alternatives**: Solving the whole graph each time

### R4. Leader

- **Decision**: The region whose leg is hardest to fill
- **Rationale**: It knows first if the plan fails
- **Alternatives**: A central leader (late)

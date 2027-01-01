# Research: Regional and Local Intelligence

Sources: blueprint chapters 53, 55 and 62, the existing edge crates, and the historical comparison in `docs/product/RECONCILIATION.md`.

### R1. Who measures age

- **Decision**: The receiving node, on a clock that only goes forward
- **Rationale**: A wall clock can be set back
- **Alternatives**: Time sent by the centre (`unknown` during a cut)

### R2. Counting silence

- **Decision**: The full loss budget until closure is proven
- **Rationale**: The centre cannot know
- **Alternatives**: Counting the last report

### R3. Beliefs between regions

- **Decision**: Summaries with an end
- **Rationale**: Raw feeds cost much and may not be shared
- **Alternatives**: A single world database (late and fragile)

### R4. Number of brains

- **Decision**: Registered as needed; the catalogue has 46
- **Rationale**: Registration is cheap, programs are not
- **Alternatives**: One program each

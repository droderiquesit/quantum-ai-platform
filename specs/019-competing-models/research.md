# Research: Competing Models and Collective Judgment

Sources: blueprint chapter 54, the code named below, and the earlier designs summarized in `docs/product/RECONCILIATION.md`.

### R1. Sealing

- **Decision**: Store the digest first, the answer after all digests
- **Rationale**: Proves order without trusting a rival
- **Alternatives**: Trusting timestamps of the rival

### R2. Independence

- **Decision**: Correlation of errors on settled questions
- **Rationale**: Copies err together
- **Alternatives**: Declared origin (can be wrong)

### R3. Weight

- **Decision**: Leave-one-out contribution, shrunk toward equal until enough questions settled
- **Rationale**: Simple and explainable
- **Alternatives**: A learned mixer (harder to explain)

### R4. World models

- **Decision**: Same rounds as others
- **Rationale**: One way to score
- **Alternatives**: A separate arbitration rule

# Research: Opportunity and Allocation

Sources: blueprint chapters 7, 24, 28 and 40; the component audit; the code named below. Prices in chapter 40 were not checked again.

### R1. Solver

- **Decision**: Full listing up to twenty candidates; above that the existing exact solver with its bound
- **Rationale**: §28.3 asks for both to agree
- **Alternatives**: An integer-programming library (a dependency for a problem of this size)

### R2. Tail risk

- **Decision**: Add single losses unless a joint simulation exists
- **Rationale**: §28.3: the sum is never smaller
- **Alternatives**: A guessed correlation

### R3. Source of bills

- **Decision**: Import of a provider's export file
- **Rationale**: No account or charge is needed to build and test
- **Alternatives**: A live billing connection (an account change)

### R4. Price of each limit

- **Decision**: Solve again with each setting changed alone
- **Rationale**: §28.5 shows cliffs that a single marginal price hides
- **Alternatives**: Shadow prices only

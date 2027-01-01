# Research: Effect Gateway

Sources: blueprint §45.6, §45.8, §35.5; the component audit; the code named below. No outside research was needed.

### R1. Once-only effects

- **Decision**: Record the intent and consume the warrant in one write, then call with a stable identifier, then record the answer
- **Rationale**: §45.6 order; a crash leaves an intent the reconciler can settle
- **Alternatives**: Call first, then record (a crash hides the effect); exactly-once delivery (no provider offers it)

### R2. Lost answers

- **Decision**: Ask the provider by the request's identifier; never repeat
- **Rationale**: `EF-06`. Providers without such a lookup are not admitted for irreversible effects
- **Alternatives**: Repeat with the same identifier (relies on the provider's memory lasting long enough)

### R3. Where the absence probe looks

- **Decision**: Names resolved, routes, identities, secrets and images of the running environment, plus the rendered configuration in CI
- **Rationale**: `INV-17`. Today's check matches host names by text and runs only on configuration
- **Alternatives**: Configuration checks alone (they cannot see what was changed by hand)

### R4. Messages

- **Decision**: Drafts by default; sending is built against a stand-in
- **Rationale**: ADR 0114 refuses outreach until the owner changes it
- **Alternatives**: Leave messages out (the owner would have to re-plan later)

# Research: Platform Foundation

Sources: blueprint chapters 4, 5, 6, 33, 34, 37, 38 and 43; the component audit of `FN-01` to `FN-11`.

### R1. Workflow engine

- **Decision**: Small, in the workspace, on the shared store
- **Rationale**: Waits of months, tested at each crash point
- **Alternatives**: A managed workflow service (cost, and a second record)

### R2. Broker

- **Decision**: Keep the present one behind its interface
- **Rationale**: A change needs a decision record
- **Alternatives**: Replace it now

### R3. Layout tests

- **Decision**: Read the plan's output and plant mistakes
- **Rationale**: Proves refusal and acceptance
- **Alternatives**: Reading source text

### R4. Live state

- **Decision**: Checked by a person with a read-only account, later
- **Rationale**: No credential is used in this phase
- **Alternatives**: Assume the files are live

### R5. Census

- **Decision**: Import of bills and lists as files
- **Rationale**: No new connection
- **Alternatives**: Read-only connections to each provider

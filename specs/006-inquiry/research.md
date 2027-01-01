# Research: Inquiry

Sources: blueprint chapters 8, 9, 15 and 19; the component audit; the code named below. No model was called for this plan.

### R1. Which gateway

- **Decision**: Keep `qip-frontier-ai`'s gateway and put the existing adapter behind it
- **Rationale**: It already has failover, caps and usage with tests; the adapter has the connection
- **Alternatives**: Extend the adapter (repeats the gateway); a bought gateway (new dependency and trust)

### R2. Second implementation

- **Decision**: A separate module written from the formula's published definition, compared on reference and random cases
- **Rationale**: §19.3
- **Alternatives**: A second library (a dependency); the same code called twice

### R3. Mathematical libraries

- **Decision**: Keep the in-tree Rust functions; nothing from the blueprint's Python list is needed for these tasks
- **Rationale**: Each dependency needs its own decision
- **Alternatives**: SciPy and others in a second runtime

### R4. Where page text is read

- **Decision**: The page reader has no tools, no secrets and a fixed answer form
- **Rationale**: §15.7, rule 2
- **Alternatives**: Filtering suspicious sentences (no model separates content from command reliably)

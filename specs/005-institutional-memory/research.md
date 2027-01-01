# Research: Institutional Memory

Sources: blueprint chapters 13, 14 and 45.4; the component audit; the code named below. The defect was read in the code and in its own test, not reproduced in a deployment.

### R1. Repairing history

- **Decision**: Keep all versions for an instant, ordered by when each became available; move old ones to the event record
- **Rationale**: §13.3; the store now keeps one value for an instant
- **Alternatives**: Replace the store (loses tested refusals); read all history from the event record (too slow for daily use)

### R2. One memory

- **Decision**: Merge into `qip-ai`'s store with a policy for each of fifteen kinds
- **Rationale**: It has the bounded index; the other two have better writing rules, which move in
- **Alternatives**: Three behind one interface (three rules for forgetting)

### R3. Search

- **Decision**: Filter, then words and meaning separately, then fuse by rank, then look for the contrary
- **Rationale**: §14.8; a filter after ranking leaks through counts
- **Alternatives**: Meaning alone (misses names and numbers)

### R4. Erasure from a sealed record

- **Decision**: Encrypt content under a key for each subject, keep the digest, destroy the key
- **Rationale**: The record may not be edited (Constitution V). Needs its own decision (`OD-ERASE`)
- **Alternatives**: Edit the record; never erase

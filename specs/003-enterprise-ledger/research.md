# Research: Enterprise Ledger

Sources: blueprint chapter 27 and §45.5; the component audit; the code named below. No outside research was needed.

### R1. Extend, or buy an accounting product

- **Decision**: Extend the in-tree engine for the owner's own view; companies may keep their statutory product and import its export
- **Rationale**: §27.1 gives the same split
- **Alternatives**: Replace with a product (no purpose buckets, no proof chain); mirror everything (two sources of truth)

### R2. Where the rules are enforced

- **Decision**: In the store port's contract, with a conformance suite; database constraints repeat them where the store offers them
- **Rationale**: The store is undecided. §45.5 proves them on PostgreSQL 16
- **Alternatives**: Only in the database (ties the decision); only in code (an administrator could pass them)

### R3. Matching

- **Decision**: Exact rules first, then a score; a score only suggests
- **Rationale**: `EC-03`; a wrong automatic match hides a break
- **Alternatives**: Automatic match above a score

### R4. Offline copy

- **Decision**: One readable file with at least 30 days of duties, produced weekly and checked by reading it back
- **Rationale**: `BR-18` and the seven-day outage test
- **Alternatives**: Rely on the calendar being up

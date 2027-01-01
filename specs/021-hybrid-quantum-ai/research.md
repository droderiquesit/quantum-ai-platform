# Research: One Laboratory for AI and Quantum Methods

Sources: blueprint chapters 18 and 56 with `REF-023`, `REF-050` to `REF-052`, `REF-150` and `REF-151`, read on or before 2027-01-01; the code named below.

### R1. Exchange with Google's tools

- **Decision**: Files with digests between two programs
- **Rationale**: No link between languages; each side testable alone
- **Alternatives**: Embedding Python

### R2. Strong baseline

- **Decision**: Exact solver up to a size, then the best known heuristic with the same tuning budget
- **Rationale**: §18.5
- **Alternatives**: A default-setting solver

### R3. Equal cost

- **Decision**: Money and time of everything: tuning, encoding, queue, repeats
- **Rationale**: §18.5
- **Alternatives**: Only the time of the circuit

### R4. Two images

- **Decision**: TensorFlow Quantum apart from current Cirq
- **Rationale**: Their pins conflict
- **Alternatives**: Holding everything at the older version

# Research: Research Laboratory

Sources: blueprint chapters 18, 20 and 21, sections 9.5 and 19.2; the component audit; the code named below. No circuit was run for this plan.

### R1. Isolation

- **Decision**: A separate process with an empty environment, read-only inputs and no network namespace on a workstation; the sandbox zone when deployed
- **Rationale**: `CG-09`, chapter 4
- **Alternatives**: Containers now (a cloud resource, `SD-12`)

### R2. Veto or record

- **Decision**: Record severity, and require an answer to each before a large decision
- **Rationale**: `CG-07` forbids voting; removing today's veto alone would weaken a control
- **Alternatives**: Keep the veto (contradicts the blueprint); drop it (weakens)

### R3. Quantum tools

- **Decision**: Keep the in-tree state vector; add a simple noise model
- **Rationale**: Enough for 12 to 20 qubits, and no dependency
- **Alternatives**: Cirq and qsim (second runtime); hardware (unavailable)

### R4. Equal cost

- **Decision**: Price of reaching the target quality, all steps included
- **Rationale**: §18.4
- **Alternatives**: Time of the circuit alone

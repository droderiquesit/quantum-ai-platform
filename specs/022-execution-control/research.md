# Research: Environments and Independent Execution Control

Sources: blueprint chapter 58, the security and change rules of this repository, and the code named below. Public interface documents of five venues were read on 2027-01-01 (`REF-155` to `REF-159`) for behavior to imitate; nothing was connected.

### R1. Independent risk data

- **Decision**: Own prices, own exposure from fills and comparison
- **Rationale**: One wrong number must not pass twice
- **Alternatives**: Reading the strategy's numbers

### R2. Silence of a venue

- **Decision**: Count as filled, ask, never send again
- **Rationale**: The safe error is to overstate risk
- **Alternatives**: A new order number after a pause (can double)

### R3. Activation record

- **Decision**: Not built
- **Rationale**: `OD-LIVE` is open
- **Alternatives**: A switch that is off (a switch can be turned)

### R4. Environment

- **Decision**: A type carried by records and signatures
- **Rationale**: Mixing does not compile or verify
- **Alternatives**: A text in a screen

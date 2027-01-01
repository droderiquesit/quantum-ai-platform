# Research: Financial Operating System

Sources: blueprint chapters 41 and 61, the page list in `docs/product/RECONCILIATION.md`, and the portal's code.

### R1. Windows

- **Decision**: Own small window manager on existing primitives
- **Rationale**: Focus, keyboard and links must be exact
- **Alternatives**: A library (large; weak for keyboard)

### R2. Applications

- **Decision**: Modules with a manifest, loaded on demand
- **Rationale**: One build, shared parts, separate failures
- **Alternatives**: Separate deployments (§61 allows later)

### R3. Workspace storage

- **Decision**: On the server, versioned
- **Rationale**: Follows the person between devices
- **Alternatives**: In the browser only

### R4. Other browsers

- **Decision**: Separate windows only where supported, tabs otherwise
- **Rationale**: Window placement is not available everywhere
- **Alternatives**: Requiring one browser

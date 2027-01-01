# Research: Phone, Tablet and Outside Portals

Sources: blueprint chapters 41 and 61 and the frontend code named below.

### R1. What is shared

- **Decision**: Contracts, offline store, signing, display rules in one Rust core, used by the web page through WebAssembly
- **Rationale**: One set of rules on all devices
- **Alternatives**: Writing them three times

### R2. Toolkits

- **Decision**: Each platform's own, if native is wanted
- **Rationale**: Widgets, keys, accessibility
- **Alternatives**: One cross-platform toolkit (cheaper, weaker there)

### R3. Second route for the brake

- **Decision**: Another address on another network path, then a text message that asks for a stop
- **Rationale**: A weak network often blocks one of them
- **Alternatives**: Repeating the same request

### R4. Outside data

- **Decision**: Copies pushed out
- **Rationale**: A portal has nothing to call
- **Alternatives**: A filtered read of the core

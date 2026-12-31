## Part 3. The map

### 3.1 Shape

```
                    OWNER    hardware key, stop button, weekly letter
                      |
 +--------------------+-----------------------------------------------------+
 | KERNEL (KN)   locks, policy, books gateway, judge, doors, ladder, switch  |
 +----^--------------^---------------^---------------^---------------^------+
      |              |               |               |               |
 PERCEPTION --> COGNITION --> VALUATION AND --> DECISION --> EXECUTION
    (PE)          (CO)        STRATEGY (VS)       (DE)          (EX)
      ^              ^                              |             |
      |              |          RISK (RK) vetoes ---+-------------+
      |              |                                            v
      |              +------- GROWTH (GR) learns <-------- MONEY (MN) books
      |                            |                              ^
      +---- attention              +--> builds, heals             |
                                                                  |
 BUSINESS (BZ)  earns by useful work -----------------------------+
 ----------------------------------------------------------------------------
 PLATFORM (PL)  runtime, fabric, data model, storage, security, release, cost
```

Everything passes through the kernel to become real: a payment, an order, a new
version, an entry in the books.

### 3.2 Planes

| Prefix | Plane | It answers | Layers | Part |
|---|---|---|---|---|
| KN | Kernel and control | What can never change, and who may change what | KN1 to KN7 | 5 |
| PE | Perception | What is out there | PE1 to PE11 | 6 |
| CO | Cognition | What it means and what will happen | CO1 to CO12 | 7 |
| VS | Valuation and strategy | What it is worth and what could be done | VS1 to VS8 | 8 |
| DE | Decision | What to do, and how much | DE1 to DE7 | 9 |
| EX | Execution | Doing it at a venue | EX1 to EX10 | 10 |
| RK | Risk | What could go wrong, and stopping it | RK0 to RK8 | 11 |
| MN | Money | Where every dollar is, and whose | MN1 to MN9 | 12 |
| BZ | Business | Earning by useful work, and buying businesses that do | BZ1 to BZ12 | 13 |
| GR | Growth | How the system gets better at all of the above | GR1 to GR10 | 14 |
| PL | Platform | Where and how it runs | PL1 to PL12 | 15, 16 |

Two planes cut across the others. Risk sits at every speed and in front of every
order. Growth watches every layer's score and changes the layers themselves.

**The eight engines.** v14.0 section 73.2 names eight engines and keeps all of them in
scope. A plane is where a thing is built. An engine is what it is for, so most engines
use several planes.

| Engine | Carried by |
|---|---|
| Global data intelligence | PE1 to PE11, and MN7 for accounts and credentials |
| Artificial intelligence | CO1 to CO12, GR1 to GR7, VS6 |
| Quantum computing | DE4, measured against DE3 |
| Global investment intelligence | VS1 to VS8, DE1 to DE7, EX1 to EX10, and BZ8 for physical goods |
| Business acquisition and private markets | BZ12, with VS1 for values and MN5 for the money |
| Financial management | MN1 to MN9, RK0 to RK8 |
| Autonomous platform evolution | GR6, GR8 to GR10, KN3, KN5 |
| Global platform engineering | PL1 to PL12, KN1, KN2, KN4, KN6, KN7 |

### 3.3 Layers by lane

Each cell lists the layers that do work at that speed. A layer that spans lanes
appears more than once. Part 4 defines the lanes.

@@GRID@@

### 3.4 Every layer

The status word is what a writer found in the tree on 2026-12-29: built and
tested, built but not wired into a binary, partial, or missing. Part 18.1 counts
them.

@@CATALOGUE@@

### 3.5 Three paths through the system

**One opportunity, from the world to the books.**

1. A source is found (PE1) and a licence decision is recorded before it is used
   (PE2, I11).
2. Its content is fetched and normalised (PE3), stamped with two times (PE4),
   scored for quality (PE5), tied to known entities (PE6) and wrapped as an
   `EvidencePacket` with its provenance (PE7).
3. At the same time a venue feed is decoded and the book rebuilt (PE8), the ticks
   are recorded for replay (PE9), and features are computed from both streams
   (PE10).
4. The world models update (CO1). The belief moves, with its uncertainty (CO3). A
   forecast is written down with its predicted range, starting from the market's
   own price (CO4, I17).
5. If the surprise is large, a hypothesis is raised (CO7) and registered in the
   judge's trial ledger before anything is tested (KN3, I16).
6. A value is put on the thing (VS1). Signals are fused into one
   `FusedOpportunity` that states the edge after every cost, its uncertainty
   and its capacity (VS8).
7. The opportunity is sized (DE2), fitted into the portfolio (DE3), funded from a
   grant (DE5) and given a path (DE7). The result is checked for feasibility at
   that size (DE1).
8. The risk gate runs before any order exists (RK0, I2). Exposure, tail and stress
   figures are read as aggregates (RK1 to RK3).
9. The centre signs an envelope: the strategy and model packs, the capital grant
   and the risk envelope. The fabric carries it to the cell (PL3).
10. In the cell, strategies turn the envelope and the live book into intents
    (EX2). Intents are netted (EX3), pass the local limits (RK0), become orders
    (EX4) and go to the venue adapter (EX7). Today that adapter is a simulator.
11. Fills are reconciled between cell, venue and centre (EX8). The ledger books
    them (MN1), each cost is charged to what caused it (MN3), and the result is
    attributed to its strategy and its way to earn (MN4).
12. The decisions that were declined are scored as well (CO6). The self-model and
    the trust weights move (GR1, GR2). Drift is checked (GR3).
13. The daily close states what W did and why (MN4), on the owner's page (PL11).

**The same path in v14.0's names.** Section 74 of v14.0 names seven steps that every
engine shares. This text keeps the names the tree uses.

| v14.0 | Here | Layer |
|---|---|---|
| `MarketEvent` | `MarketEvent` | PE8 |
| `RegionalState` | `MarketStatePack`, with the cell's own state | PE10, EX1 |
| `Opportunity` | `FusedOpportunity` | VS8 |
| `TradeDecision` | A sized proposal that passed DE1 and RK0. No type has this name in the tree | DE2, DE3 |
| `OrderPlan` | A `NetIntent` or the legs of a cycle, on the path DE7 chose. No type has this name in the tree | DE7, EX3, EX6 |
| `ExecutionReport` | Confirmed fills and breaks | EX4, EX8 |
| `LearningRecord` | `Episode` and scored outcomes | CO2, CO6 |

Its rule that a step may be skipped only by refusing holds for every layer here.

**One dollar of income.** A need is found with evidence (BZ1). An offer is priced
(BZ2) and built through the factory (BZ3, GR8, KN3). It reaches people honestly
(BZ4) and is sold (BZ5, behind Doors 1 and 2). The receipt is booked (MN1). Tax on
it moves to the reserve the same day, then refunds, bills and reserves, and only
then growth (MN5, MN8). The customer is served (BZ6). The way to earn keeps its
own book and is cut when its kill rule fires (MN4, BZ11).

**One change, from idea to release.** The self-advancement loop finds the weakest
layer by score (GR10, GR1). The factory writes a specification, the code and its
tests, and proves each test by mutation (GR8). The judge runs its private tests
and counts the trial (KN3). A verdict releases the change on a small share with a
way back (I14). The ability's level moves on the ladder only at that release
(KN5). If it misbehaves, healing rolls it back first and repairs second (GR9).
Every step is in the books (KN2).

### 3.6 Zones

A zone is what a process may touch. PL7 gives the full rules.

| Zone | Touches | Holds | Never has |
|---|---|---|---|
| Reader | The open internet | Nothing of value | Secrets, payment or order rights |
| Builder | Code and test data | Sandboxes | Secrets, money, an open network |
| Money | Brokers, banks, tax authorities | One narrow credential for each account | Free text from outside |
| Kernel | The other three | Books, locks, private tests, the owner's public key | Any code the system wrote and the owner did not sign, and any credential |

Perception runs in the Reader zone. The factory runs in the Builder zone.
Execution and money run in the Money zone. Cognition, valuation, decision and risk
sit between them: they receive typed records from the Reader zone and hand typed
intents to the Money zone. They hold no secret, and they treat no outside text as
an instruction (I4, I15).

### 3.7 Contracts between planes

Planes talk through typed records, never by reaching into each other. PL4 lists
every contract with its producer, its consumer, its lane and whether a type of
that name exists in the tree. Every contract carries a version, two times, and an
idempotency key.

---

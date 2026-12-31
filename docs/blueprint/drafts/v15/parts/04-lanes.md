## Part 4. Time lanes

The system is organised by time budget. A function belongs in the fastest lane
that can still meet its correctness requirements. It does not belong in the
fastest lane that sounds impressive.

### 4.1 Six lanes

| Lane | Name | Time to answer | What runs there | What it may decide | Where it runs |
|---|---|---|---|---|---|
| L0 | Reflex | About 10 microseconds to 10 milliseconds | Feed decode, book update, features, small compiled models, local hard limits, netting, order and quote generation | Refuse, cancel, halt, and place or adjust an order inside its envelope. Never a new kind of risk | The cell: `qip-edge` hosted by `qip-edge-node`. At the centre, the fast path of `qip-fastbrain`, which refuses to start if anything it hosts could call a language model |
| L1 | Coordinated | About 1 millisecond to seconds | Messages between cells, reservations, multi-leg coordination, hedge and unwind | Whether a multi-leg trade proceeds, and how a broken one is unwound | The peer link between cells, `qip-peer-link` |
| L2 | Tactical | Seconds to minutes | The decision cycle, portfolio and risk refresh, capital placement, treasury moves | Which opportunity to take now, and how large | The eight-stage cycle of `qip-kernel`, run by the central binaries |
| L3 | Cognitive | Minutes to days | Discovery, evidence, world models, reasoning, simulation, training, strategy search | Which strategies run, with what budget, and which models are promoted or retired | `qip-deepbrain`, the node that may take minutes and may call a language model, and scheduled jobs |
| L4 | Research | Minutes to days, asynchronous | The quantum bench and other experimental compute | Nothing. It advises, and its advice is checked by ordinary methods | Jobs that nothing waits for |
| L5 | Evolution | Days to weeks | The factory, the judge, the self-advancement loop | What the system itself becomes | The Builder zone and the kernel's judge |

The last column names the nearest part that exists. It does not say that part
already does everything in its row, and nothing is deployed.

### 4.2 Rules of lanes

1. **Slow sets the envelope. Fast acts inside it.** L3 gives L2 a set of strategies
   and budgets. L2 gives L0 a signed envelope. L0 never asks permission during a
   trade.
2. **Fast never waits for slow.** When a slower lane is late or unreachable, the
   faster one keeps working inside its last envelope and tightens as that envelope
   ages (RK8). A cell decides alone.
3. **Nothing in L0 depends on a remote call.** No network round trip, no model
   service, no database, no read of the tick lake sits on the order path.
4. **Surprise travels upward.** A reflex that fires, a forecast that misses, a cost
   that differs from its estimate: each becomes a record the slower lanes learn
   from.
5. **Skill travels downward.** When L3 solves the same problem often enough, GR7
   compiles the answer into a small model or a rule for L0 and L2. That is how the
   system gets faster as it gets smarter.
6. **Risk sits in every lane.** RK0 lives in L0. RK1 to RK3 refresh in L2. RK4 to
   RK6 work in L3. No lane can raise a limit that a faster lane holds.
7. **L4 never blocks.** A result from the research lane is policy for a later
   cycle. It is never a live instruction, and it is used only when it beats the
   ordinary method on the same problem (DE4).
8. **L5 changes versions, not running processes.** A change made by the factory
   takes effect only at a release that passed the judge (KN3). A running process
   never raises its own ceiling.

### 4.3 The envelope

The envelope is the whole signed set that a faster lane acts inside. Its parts
keep their own names.

| Part | Says | Made by | Read by |
|---|---|---|---|
| `StrategyPack` | Which strategies may run, compiled, with their parameters | VS5 | EX1, EX2 |
| `ModelPack` | The small models a cell may evaluate, with their versions | VS5 | EX1, EX2 |
| `CapitalGrant` | How much capital this cell, venue and strategy may use, and until when | DE5 | EX1, EX6, EX10, RK0 |
| `RiskEnvelope` | The limits that apply, and how they tighten as inputs age | DE5, from RK0, RK3, RK4, RK5 and RK8 | EX1, PE8, RK0 |
| `BeliefState` summary | The beliefs sizing depends on, with their confidence | CO3 | EX1 |
| Policy sequence | A number that only rises, so a replay or an older envelope is refused | PL3 | EX1 |

- An envelope is signed. A cell refuses one it cannot verify and keeps the last
  good one.
- An envelope ages. Each part has a freshness limit. As a part goes stale, the
  sizing multiplier falls in steps, and at the last step the cell is flat and
  halted (RK8).
- An envelope only ever narrows what a cell may do. A cell has no way to ask for
  more.

### 4.4 Budgets

Every lane has a time budget and a cost budget, and both are measured.

| Lane | Time budget is measured as | Cost budget is |
|---|---|---|
| L0 | Duration of one pass of the cell, and of each stage inside it | None for each decision. The cell is a fixed cost |
| L1 | Time from offer to report on the peer link | Messages for each trade |
| L2 | Duration of one cycle and of each of its eight stages | Model calls for each cycle, through the cost router (VS6) |
| L3 | Time from question to scored answer | Dollars for each hypothesis tested, charged to the way it serves (MN3) |
| L4 | Not time-bound | A fixed monthly allowance, cut when it produces nothing |
| L5 | Median days from idea to verdict | Dollars for each change that is still live after 30 days |

A stage that overruns its budget is skipped for that cycle and recorded, except a
risk check, a reconciliation or a write to the books. Those are never skipped: the
cycle waits or halts (CO12).

### 4.5 Names in earlier editions

| Here | v12.0 | v14.0 section 71 | v10.1 |
|---|---|---|---|
| L0 Reflex | Lane 0, Reflex Hot | S1 Reflex, S2 Reaction | The execution plane, microseconds |
| L1 Coordinated | Lane 1, Coordinated Fast | Part of S2 | Cross-region mechanisms, set in advance as policy |
| L2 Tactical | Lane 2, Tactical/Warm | S3 Tactics | The optimisation plane, seconds to hours |
| L3 Cognitive | Lane 3, Cognitive Slow | S4 Deliberation, S5 Learning | The cognition, valuation and intelligence planes |
| L4 Research | Lane 4, Quantum/Research | The quantum bench | The quantum half of the optimisation plane |
| L5 Evolution | Not named | S6 Evolution | Not named |

### 4.6 Speed where it pays

Speed costs money. The system measures what a millisecond is worth for each
strategy and buys speed only where that pays. It does not race firms that own the
fastest links. It wins where being well-read and slow is enough (Part 1.3), and it
uses its fast lanes to act cheaply and to stop quickly.

### 4.7 Done when

- Each lane has a measured time to answer, on the owner's page.
- Cutting L3 off for an hour leaves L0 to L2 running inside their envelopes, and
  the sizing multiplier falls as the table in RK8 says.
- A test shows that the order path in L0 makes no remote call.
- At least ten decisions that L3 once made are now made in L0 or L2, at the same
  quality and lower cost.

---

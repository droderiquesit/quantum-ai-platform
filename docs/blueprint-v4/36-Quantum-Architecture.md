# 36. Quantum architecture

> [Blueprint v4](README.md). Built today: QAOA on a statevector simulator to 24 qubits, annealing, classical baselines; vendor client never constructed. Authority: research; no financial path.

## Verdict

**Quantum computing gives this platform no economic benefit today, and none is expected within the plan.** Keep what exists, frozen. Spend nothing. Check once a year.

The evidence is direct. A 2025 benchmark of portfolio problems found that classical solvers reach the best answer in seconds and that this leaves quantum methods "only very limited room" (S10). Our own problems are smaller still: choosing among tens of assets or a few hundred financing structures can be done by trying them all.

## Opportunities examined

| Idea | Size here | Best classical way | Verdict |
|---|---|---|---|
| Portfolio optimization | Tens of assets | Exact solver, under a second | No |
| Business resource allocation | Tens of projects | Enumeration | No |
| Scheduling optimization | One company's routes | Constraint solver | No; recheck with hundreds of vehicles |
| Financial simulation | Thousands of paths | One processor core | No |
| Quantum machine learning | Hundreds of rows | Regression | No |
| Quantum-inspired optimization | As above | Runs on normal machines, so it is judged as classical | Allowed if it wins |
| Quantum annealing | Hundreds of variables | Simulated annealing, in tree | No |
| Hybrid quantum-classical computing | n/a | n/a | Watch |

## Providers

| Option | Status |
|---|---|
| Classical simulators | Keep; in tree |
| GPU-accelerated alternatives | First step if a real optimization is too slow |
| IBM Quantum, Amazon Braket, Azure Quantum, D-Wave | Hold; no account |
| Qiskit, Cirq, PennyLane | Hold; toolkits for work we do not do |

## Entry test

v14.0 §56 sets four conditions before any hardware spending, and they stay. In short: a real decision where better optimisation is worth money, a tuned classical method that is too slow or measurably worse, a win on equal time and total cost, and a repeat by someone else. A comparison against an untuned classical method does not count.

```mermaid
flowchart LR
  P[Real decision] --> C[Tuned classical solver]
  C --> E{Fast and good enough?}
  E -->|yes| S[Stop. Use it]
  E -->|no| G[GPU or better algorithm]
  G --> F{Enough now?}
  F -->|yes| S
  F -->|no| Q[Simulated quantum method]
  Q --> W{Wins at equal cost?}
  W -->|no| N[Record negative result]
  W -->|yes| H[Ask for a small hardware budget]
```

## Boundaries

Research runs in its own process with no route to books, orders or approvals. Its results are advice with the baseline printed beside them. Exclude cryptanalysis and attempts to weaken cryptographic protections: no such work is in scope, now or later. The one practical quantum matter is defensive, namely moving to post-quantum encryption when libraries offer it by default ([89](89-Security-Architecture.md)).

## Clean-up

`qip-quantum-profit` (1,643 lines) has no caller. It is on the removal list in [document 101](101-Architecture-Decisions.md). The name also promises what the evidence denies.

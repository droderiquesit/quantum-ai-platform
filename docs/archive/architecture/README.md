# Architecture

## The shape of the thing

The platform is an organisation, not a program. 31 governed agents with
declared purposes, explicit capability grants, resource budgets, owners and
expiry dates; a reasoning stage that attacks their conclusions before anyone
acts on them; two control functions that can say no; and a learning stage that
scores what actually happened.

Governed is not the same as running. Thirty of the thirty-one are
implemented, and they are the agents `Organisation::dispatch` sends a brief
to. The one that is not is the event-prediction analyst (EVENT-009). Its manifest is on the
roster and is validated with the rest when the organisation is assembled, but
`standard_agents` constructs no agent for it, so it has never produced a
finding. The reverse — an agent constructed with no manifest on the roster —
is refused by `Organisation::new`; the poisoning detector ran that way in
tests until it was rostered. Count the roster with `manifests::roster`. Count
the agents that act with the `vec!` in `qip_investment_agents::chief::standard_agents`,
plus the one in `standard_arbiters`: the Meta Brain (ADR 0466) is not on the
panel but runs after it, in a second dispatch phase, with the panel's findings
in hand — the one agent that sees what its colleagues said, and only once they
have all said it.
What the agents cover, scope by scope, is `OrganisationReport::covered_scopes`.

Everything below follows from that.

## Crate layers

Dependencies point one way, and the compiler enforces it: a library cannot
depend on a service, and a service cannot depend on the runtime.

```
apps        qip-api  qip-fastbrain  qip-deepbrain  qip-edge-node
            qip-cli (operator tool)   qip-web (library, linked by qip-api)
              │
runtime     qip-kernel  ─── the only place that knows how it fits together
              │
agents      qip-investment-agents
              │
services    ingestion → entity-resolution → world-model
            → opportunity-engine → reasoning-engine → simulation-engine
            → optimization-engine → portfolio-engine → risk-engine
            → execution-engine → learning-engine
              │
quant       qip-quant
              │
libs        qip-core  qip-numerics  qip-events  qip-financial  qip-market
            qip-portfolio  qip-risk  qip-ai  qip-agents  qip-quantum
            qip-storage  qip-observability
```

`qip-core` is the substrate: exact decimals, deterministic time, seeded
randomness, typed identifiers, lineage. Nothing above it may read an ambient
clock or an unseeded random number, which is what makes a replay reproduce.

## The eight stages

| Stage | Crate | What it produces |
|---|---|---|
| SENSE | `qip-market-ingestion` | observations with provenance |
| UNDERSTAND | `qip-entity-resolution`, `qip-world-model` | a bitemporal model of the world |
| DISCOVER | `qip-opportunity-engine` | ranked opportunities |
| REASON | `qip-investment-agents`, `qip-reasoning-engine` | reviewed hypotheses |
| SIMULATE | `qip-simulation-engine` | outcome distributions and stress results |
| DECIDE | `qip-optimization-engine`, `qip-portfolio-engine` | a sized proposal |
| ACT | `qip-risk-engine`, `qip-execution-engine` | orders and fills |
| LEARN | `qip-learning-engine` | attribution, calibration, lessons |

## Five structural guarantees

These are properties the type system or the arithmetic enforces, not
conventions anyone has to remember.

### Look-ahead is unrepresentable

A backtest strategy reads market data only through a `PointInTimeView`, which
borrows from the clock and filters every read against the current instant.
There is no method that returns a bar with a close time after the view's
instant. Bars are keyed on *close* time, so a daily bar stamped with today's
date does not exist until the session ends.

The same guarantee appears three more times: bitemporal facts in the world
model, point-in-time features in the feature store, and evidence filtered to a
hypothesis's as-of time before anything is computed.

### A language model cannot produce a number a decision depends on

`FieldKind` has no numeric variant, so a schema cannot ask a model for one.
`NumericGuard::enforce` rejects any numeric leaf in a structured completion.
And an agent's `NumericFact` carries a provenance that is either *observed* or
*computed* — there is no third variant.

### Confidence is arithmetic

`Hypothesis` has no constructor that accepts a confidence. It is computed from
the evidence, and `validate` rejects a hypothesis whose stated confidence has
drifted from what its evidence implies. The only way to a higher number is
better evidence.

### An agent cannot reach a facility it was not granted

Every facility on the shared desk is wrapped in a `Gated<T>` whose inner value
is private and whose accessor takes the run context. Reaching a facility
therefore passes the capability check, charges the budget and writes an audit
entry. An agent that forgets to check its own permissions is still contained.

### Attribution is exact

`Attribution::residual` must be zero and `validate` refuses an attribution
where it is not. There is no "other" bucket, because unexplained P&L is exactly
where whatever nobody understood is hiding.

## Determinism

Every derived random stream comes from one seed. There is no ambient clock and
no unseeded RNG anywhere above `qip-core`. A cycle run twice with the same
inputs produces the same report, which is what makes the audit trail worth
having.

## Quantum

`qip-quantum` has a statevector simulator, QAOA on top of it, and a provider
port. `qip-optimization-engine`'s compute router enforces the rule that
matters: **no quantum result is used without a classical baseline solved on the
same problem, and a tie goes to the classical solver.**

Both paths express the same problem, every candidate is scored against the real
constraints including the ones its own relaxation dropped, and a quantum answer
must beat the baseline by a stated margin. Running QAOA against the simulator
validates the formulation and proves nothing whatever about advantage —
simulating the circuit costs more than solving the problem it encodes.

## Reading order, and where the rest lives

Start at [`../README.md`](../README.md) for the map of all documentation.
This document is the shape of the system. Two companions carry the rest:

1. [`../adr/README.md`](../adr/README.md) — the numbered architecture
   decisions, each with its status. The reasoning is the point, and several
   are settled: reopening one takes a new ADR, not an argument. Count them
   with `ls docs/adr/ | grep -c '^0[0-9][0-9][0-9]-'` rather than trusting a
   number written here.
2. **`../blueprint/README.md` — the blueprint of record.** Master Blueprint
   v14.0 (which carries v13.0, v12.0 and GCP v3.0), its sources, hashes and
   register. v14.0 sets a target; it opens no fence this page describes.
   **Score new work there, and nowhere else.**

This list held seven entries until 2026-09-07. Five of them were separate
status documents — a component scorecard, a superseded diagram manifest, a
superseded reconciliation, a flow-by-flow truth pass, and a living plan that
"aggregates items 2, 5 and 6 and says where they disagree". That last clause is
the whole problem in one sentence: a document whose stated job was reconciling
three other documents that were themselves disagreeing. All five were deleted
and replaced by item 2.

The rules an agent must follow when changing this architecture are in
`.claude/rules/architecture/`; the per-area constraints are in
`.claude/rules/domains/`. `docs/claude/SIX_LEVEL_SYSTEM.md` maps how those fit
together.

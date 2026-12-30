# 39 — Paper Trading

The boundary that keeps every order simulated, and simulated trading as a
stage of research. This document is the home of decision `BP4-D02`. The
ladder that uses the stage is in [37](37-Strategy-Factory.md); what the
owner may do by hand with the research is in
[43](43-Financial-Execution.md); the security view is in
[89](89-Security-Architecture.md).

## 1. Verdict

- **The boundary holds on everything this review ran.** The suites that
  guard it passed on 2026-12-30 (section 8). No design in this set adds a
  venue credential, adapter or path. Class `KEEP`, priority `P0`.
- **The three layers the rules name guard the autonomy ceiling. A fourth
  fact sits beside them and the rules do not name it.** The tree holds an
  order-entry adapter that opens a socket (`qip-brokers`, `rest.rs`, 2,380
  lines) and the regional cell's binary builds it when two settings agree
  [V]. Its own documentation says that nothing in the adapter can tell a
  venue's sandbox host from its production host.
- **No order can reach that adapter from the platform's own loop** [V]. One
  function hands orders to a venue, `run_pass`, and it takes the simulated
  exchange by its type. A node that chose the adapter is refused a price feed
  at start-up, and without a feed its loop never runs. An earlier draft of this
  page said a real order could go out on an unmanaged machine. That was wrong.
  The comparison with the first review found it, and the code settled it
  ([reconciliation](reconciliation.md)).
- **What is left is a session, not an order.** A node set up by hand could
  still sign in to a venue and send nothing after it. Where the repository's
  own Terraform runs the node, even that has no route: outbound traffic is
  denied by default and the venue credential is not bound [V]. Anywhere else
  the adapter accepts one kind of address, the egress proxy on its own machine,
  and refuses any other before the credential is read. Pull request 370 added
  that check [V]. Where the proxy forwards is configuration, and its committed
  file names no venue. A credential with no use is still a risk, so the adapter
  should leave default builds. Class `IMPROVE`, priority `P1` (`Q-77`).
- **The venue credential on that path is read from an environment
  variable** [V], against the repository's own rule that a secret reaches a
  process as a file.
- **Simulated profit is not money.** The simulator is its own counterparty.
  A paper result is a claim about a model of a market, and every figure
  carries its kind (`BP4-D14`).
- **Do not build**: a connection to a broker's practice account in Version
  A. It needs a credential and an outbound path, and shadow evaluation
  proves more for less. Do not exercise the runbooks for enabling live
  trading.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Terraform refuses a live ceiling at plan time | `infrastructure/terraform/variables.tf` | TESTED | `terraform_contract`: 23 passed |
| The composition roots refuse a live ceiling at start-up | `AutonomyLevel::deployable` in `qip-risk-engine`, called by the three service binaries | TESTED | `paper_boundary`: 5 passed, including `every_binary_that_reads_the_configured_ceiling_routes_it_through_the_refusal` |
| The cell cannot be built with a ceiling above paper | `qip-edge` | TESTED | Structural |
| The order manager refuses a live venue below a live level | `qip-execution-engine`, `oms.rs` | TESTED | |
| A live broker interface with no transport | `LiveBroker` in `qip-execution-engine` | IMPLEMENTED | Reports what a deployment is missing; sends nothing |
| A simulated exchange with price-time matching | `qip-brokers`, `exchange.rs`, `matching.rs` | TESTED | Orders rest and match; partial fills, rejects and fees are modelled |
| Fills stamped simulated by the order manager | `qip-execution-engine` | TESTED | From the broker's flag, which is the weakness below |
| Two fill channels built separately | `qip-edge-node`, `gateway.rs` | IMPLEMENTED | Order-entry reports and a drop copy from the clearing ledger, so reconciliation compares independent records |
| An order-entry adapter that opens a socket | `qip-brokers`, `rest.rs` | TESTED | Since pull request 370 it cannot be built for an address off its own machine. Reports the class sandbox; there is no live class to report. A fill is never inferred; an unknown order is held |
| The choice between the two venues | `qip-edge-node`, `venue.rs` | TESTED | Default simulator. The socket adapter needs the adapter setting, the endpoint, a credential, an account, and an acknowledgement equal to the endpoint |
| The loop that places orders takes only the simulator | `qip-edge-node`, `pass.rs`, `scheduler.rs`, `gateway.rs` | TESTED | `run_pass` names the simulated gateway's type; the scheduler gets nothing from the other gateway; start-up refuses a feed beside it. `a_rest_gateway_cannot_reach_the_pass_path_although_it_reports_itself_simulated` holds the last two: 1 passed [V] |
| Committed manifests set none of those | `manifest_wiring` suite, `every_read_but_not_set_entry_is_still_read_and_still_unset` | TESTED | The three order-entry settings are listed as deliberately unset, and the test fails if one is set. Result in section 8 |
| No route from the deployed node to a venue | `infrastructure/terraform/modules/execution-node/main.tf` | IMPLEMENTED | Egress denied by default; the venue rule is created only when shadow mode is off, and the root passes `true` as a literal. Held by the `infrastructure` suite (section 8). ADR 0035 records it as accepted and not applied; what a later development deployment contained is not known (`OD-11`) |
| A second module that takes shadow mode as a setting | `infrastructure/terraform/modules/edge-cells-deployment/` | IMPLEMENTED | Instantiated by no root [V]. If one ever used it, a settings file could open the route the first module keeps shut |
| Eight-stage cycle producing simulated orders | `qip-kernel` | TESTED | The `paper_workflow` suite follows one simulated position from incoming data to a profit a person can read, and shows that a repeated event, a stale price, a replayed order and a restart change nothing [V] |
| Paper results scored against a baseline chosen in advance | — | Absent | `FE-12.1.3` |

## 3. Design

### 3.1 The boundary, as it is and as it should be

```mermaid
flowchart TB
    CFG["A configured autonomy ceiling"] --> TF{"Terraform: live value?"}
    TF -->|"yes"| STOP1["Plan fails"]
    TF -->|"no"| ROOT{"Composition root: live value?"}
    ROOT -->|"yes"| STOP2["Process stops"]
    ROOT -->|"no"| CELL["Cell: no constructor above paper"]
    CELL --> VEN{"Which venue?"}
    VEN -->|"nothing set"| SIM["In-process simulated exchange"]
    VEN -->|"adapter, endpoint, credential and a matching acknowledgement"| GATE{"Is the endpoint the proxy on this machine?"}
    GATE -->|"no"| STOP3["Refused before the credential is read"]
    GATE -->|"yes"| PX{"What does the proxy's file say?"}
    PX -->|"the committed file"| SHUT["No venue is listed, so no route"]
    PX -->|"a file someone changed"| NET{"Which machine?"}
    NET -->|"the Terraform node, in shadow mode"| DENY["No route: egress is denied"]
    NET -->|"any other machine"| SESS["A session may open to whatever the file names"]
    SESS --> STOP4["No order follows: the loop takes only the simulator"]
    HQ["Version A lean process"] -.->|"links no venue adapter"| SIM
```

The last branch ends in a session and not in an order. Reaching even that
takes a person who sets five things by hand, on a machine this repository did
not provision, and who also rewrites the proxy's file. It is a venue credential
in use for nothing, and one edit to the loop could give it a use. Three changes
remove it from the program, where the change holds on every machine:

1. **The lean process links no order-entry adapter.** Version A's root
   depends on the simulated exchange only. A capability test proves that
   the built program contains no adapter that opens a socket (`FE-17.1.3`).
2. **The socket adapter leaves default builds.** It moves behind a build
   feature that no deployable program enables, or into a crate that no
   deployable program links. Either needs an ADR, and neither removes the
   work: it stays tested.
3. **A fill's kind stops depending on the adapter's word.** Real and
   simulated amounts become different types ([44](44-Financial-Accounting.md)),
   and nothing built for Version A can construct a real one from an order.

Until the second change, the rules file should name the venue choice and the
node's network rules beside the three layers it lists, because a guard that
no rule names is a guard someone tidies away. That is the owner's file; this
review flags it and does not edit it.

### 3.2 Paper trading as a stage

Version A runs the existing cycle as a nightly job
([05](05-Target-Architecture.md)). For a strategy at the `Paper` stage:

1. Orders go to the simulated exchange and nowhere else.
2. Fills are reconciled between the two channels every run. A break stops
   new simulated orders for that strategy, because a paper book that does
   not reconcile teaches nothing.
3. The result is scored against the strategy's named baseline, after the
   costs of [38](38-Backtesting.md), on a horizon fixed before the stage
   began (`Q-67` in [107](107-Implementation-Roadmap.md)).
4. Every figure is stored and shown as simulated money. While the price feed
   is the built-in generator, the label also says "generated prices". Every
   figure so far is of that kind: no build subscribes to a licensed feed
   ([14](14-Global-Data-Intelligence.md) section 2).

### 3.3 Shadow evaluation

At the `Shadow` stage no order exists, not even a simulated one. The
strategy's signal is recorded with its time, and later compared with the
quoted prices that followed. This removes the simulator's opinion about
fills from the result and leaves only two questions: was the signal right,
and what would a patient person have paid. The difference between a
strategy's paper result and its shadow result over the same days is the
forward error of the simulator, and it is the measure that corrects the
cost model.

### 3.4 Versions

| Version | Paper trading |
|---|---|
| A | The nightly cycle on the single host; simulated exchange only; shadow signals against licensed daily prices |
| B | The same, with intraday shadow evaluation if a family's record justifies the data |
| C | Nothing further is designed. A real venue path is outside every version here and would need ADR 0108's route, the owner's decision `OD-08` and a new review |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.fin.paper-fill-recorded.v1` | `svc.fin.paper` | order_id, strategy_id, instrument, quantity, price, costs, money_kind | `svc.acct.ledger`, `svc.fin.portfolio` |
| `evt.fin.paper-reconciliation-break.v1` | `svc.fin.paper` | strategy_id, order_id, entry_record, drop_copy_record, difference | `svc.risk.market`, `svc.ctl.command` |
| `evt.fin.shadow-signal-recorded.v1` | `svc.fin.paper` | strategy_id, instrument, direction, size, issued_at, reference_price | `svc.ai.evals` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `GET /v1/fin/paper/accounts/{strategy_id}` | The simulated book of one strategy | L1 | returns positions, cash, equity, each marked simulated |
| `GET /v1/fin/paper/orders` | Simulated orders and fills | L1 | strategy_id, from, to |
| `GET /v1/fin/shadow/signals` | Shadow signals and their later scores | L1 | strategy_id, from, to |
| `GET /v1/fin/paper/boundary` | The boundary's evidence: suites, dates, the venue each program would use | L1 | returns the latest result line of each guarding suite |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `fin.paper_order` | id, strategy_id, instrument, side, quantity, type, limit, placed_at, state | `svc.fin.paper` | internal |
| `fin.paper_fill` | id, order_id, quantity, price, commission, spread_cost, impact_cost, filled_at, channel | `svc.fin.paper` | internal |
| `fin.shadow_signal` | id, strategy_id, instrument, direction, size, issued_at, reference_price, scored_at, outcome | `svc.fin.paper` | internal |

## 5. Brief coverage

The brief gives no separate list for paper trading. Two steps of its
strategy lifecycle are owned here, and one phase.

| The brief's words | Where it is met |
|---|---|
| Paper trading | Section 3.2; stage `Paper` of [37](37-Strategy-Factory.md) |
| Shadow evaluation | Section 3.3; stage `Shadow` |
| Phase 10 — Paper trading | Phase 12 of [107](107-Implementation-Roadmap.md), after the research discipline and the books it depends on |
| Never assume profitability. | A paper result is scored against a baseline fixed in advance and reported as simulated |

The instruction that governs this review is met by construction: nothing
here executes a trade, and no document enables one.

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Place a simulated order | `L2` | Inside the strategy's simulated envelope |
| Record a shadow signal | `L1` | |
| Stop a strategy's simulated orders on a reconciliation break | `L1`, automatic | Tightening needs nobody |
| Change any of the three layers, the venue choice, or the adapter's gating | `L5`, and an ADR | A protected act ([86](86-Autonomy-Authorization.md)) |
| Select the socket adapter in any deployment | Not offered by this design | The owner would have to change deployment configuration by hand, outside the platform |

Limits are checked before an order object exists, by code that consults no
model ([42](42-Financial-Risk.md)). Data class is internal. On failure the
safe state is no orders.

## 7. Cost and value

- **Cost**: the nightly cycle's compute and model spend, metered to the
  strategy ([93](93-FinOps.md)). No venue fee, because no venue.
- **Value**: a strategy that fails here costs a quarter of simulated time
  and no money. A boundary that is structural costs one ADR and removes the
  largest single way this platform could do harm.
- **Stop condition**: a strategy whose paper and shadow results disagree
  persistently in the simulator's favour is demoted, and the cost model is
  corrected before any other strategy is promoted.

## 8. Validation

Run for this review on 2026-12-30, with
`cargo test -p qip-acceptance --test paper_boundary --test security
--test terraform_contract --test compliance_proof --no-fail-fast`:

| Suite | Result line |
|---|---|
| `paper_boundary` | `test result: ok. 5 passed; 0 failed; 0 ignored` |
| `security` | `test result: ok. 29 passed; 0 failed; 0 ignored` |
| `terraform_contract` | `test result: ok. 23 passed; 0 failed; 0 ignored` |
| `compliance_proof` | `test result: ok. 8 passed; 0 failed; 0 ignored` |

Run separately on the same day, with `cargo test -p qip-acceptance --test
manifest_wiring`, the same for `infrastructure`, and `cargo test -p
qip-brokers`, each with `--no-fail-fast`:

| Suite | Result line |
|---|---|
| `manifest_wiring` | `test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 957.23s` |
| `infrastructure` | `test result: ok. 207 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.04s` |
| `qip-brokers`, its own tests | Nine result lines, every one `ok`, 0 failed |

These runs were made on the tree before pull request 370. The suites that came
with it were not run here; the pull request's 24 required checks, which run
them, passed on the merged code [V].

Not run: the suites of `qip-edge-node`, and any Terraform plan. The
`infrastructure` suite reads the Terraform text; it does not prove what a
plan or an applied node would do. What the socket adapter does when aimed at
a real host comes from its source and its own documentation.

New tests:

- `the_lean_process_contains_no_order_entry_adapter_that_opens_a_socket`
- `no_deployable_program_enables_the_socket_adapter_by_default`
- `a_simulated_fill_cannot_be_booked_as_real_money`
- `a_reconciliation_break_stops_new_simulated_orders_for_that_strategy`

Mutation: link the adapter into the lean root, and the first must fail.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| The proxy beside the socket adapter is pointed at a production host, on a machine without the node's network rules (`F08`) | A session with a real venue. No order follows it today, and a later edit to the loop could change that | The type `run_pass` takes; the three changes of section 3.1; until then, the loopback check, a committed proxy file that names no venue, the typed acknowledgement and the manifests held unset |
| Simulator optimism (`F04`) | A pass that would not hold | Shadow evaluation and forward error |
| Simulated and real money confused (`F79`) | A report that misleads the owner | Different types; the kind on every figure |
| The owner trades on a paper result (`F09`) | A real loss | Tickets only from the advisory stage ([43](43-Financial-Execution.md)) |
| A credential in the environment (`F46`) | Readable by every child process and crash dump | Read it as a file, or remove the path |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-77 | Is the socket adapter moved behind a build feature, moved to a crate no deployable program links, or removed? Each needs an ADR | Owner, on an engineering recommendation | Phase 1 |
| Q-78 | Should the rules file name the venue choice and the node's network rules beside its three layers until Q-77 is done? | Owner | Phase 0 |
| Q-79 | Is the venue credential on that path changed to a file read now, or left because the path is to be removed? | Engineering | Phase 2 |

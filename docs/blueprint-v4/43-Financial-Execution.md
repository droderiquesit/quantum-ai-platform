# 43 — Financial Execution

What happens between a decision and money moving in the real world: who does
it, what is written down before and after, and how the platform learns the
truth. Simulated orders are in [39](39-Paper-Trading.md). Authority is in
[86](86-Autonomy-Authorization.md), the books in
[44](44-Financial-Accounting.md), the limits in
[42](42-Financial-Risk.md).

## 1. Verdict

- **In Version A the platform executes nothing in the real world.** The owner
  acts, in the owner's own bank, broker or lawyer's office. Execution here
  means four records around that act: a packet, a challenge, a signed approval
  and a book entry with evidence. Class `ADD`, priority `PX`, Phase 17.
- **This is not a weaker version of automation. It is the design.** Each act
  that matters here is rare, large and final. Typing it takes minutes.
  Undoing it may be impossible.
- **The existing execution engine stays simulated and stops growing.** It
  names eight execution modes and enables none by default, and its live broker
  has no transport [V]. Class `KEEP` for what [39](39-Paper-Trading.md) uses.
- **A ticket is not an order.** The two share no type, no table and no code
  path, so there is no conversion to get wrong.
- **Do not build**: a broker or bank connection, payment initiation,
  electronic signature, a link that opens a pre-filled order form, or a
  reminder that nags the owner to act on a ticket.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| Order manager that refuses a live venue below a live level | `backend/crates/services/qip-execution-engine`, `oms.rs` | TESTED | Used for simulated orders only |
| `LiveBroker`: "a complete interface with no transport" [V] | `qip-execution-engine`, `broker.rs` | TESTED | It reports itself unavailable. `KEEP` as is |
| Eight execution modes behind a gate | `qip-execution-engine`, `modes.rs` | TESTED | None enabled by default. No more are added |
| A fill the ledger can only book if it is simulated | `qip-portfolio`, `ledger.rs`, `PaperFill` | TESTED | "code that wants to book a live fill has no type to book it with" [V] |
| The sandbox order-entry adapter that opens a socket | `backend/crates/services/qip-brokers/src/rest.rs` | TESTED | The finding of [39](39-Paper-Trading.md); unrelated to this design and not used by it |
| A ticket, a packet, a record of what the owner did | — | Absent: no Rust file mentions a trade ticket [V] | Section 3 |

## 3. Design

### 3.1 Four records around one act

```mermaid
%%{init: {"sequence": {"wrap": true, "width": 130, "actorMargin": 30}}}%%
sequenceDiagram
    participant S as "Proposing service"
    participant R as "svc.risk.enterprise"
    participant C as "svc.risk.challenge"
    participant A as "svc.sec.authority"
    participant O as "Owner"
    participant X as "Bank, broker or counsel"
    participant L as "svc.acct.ledger"
    S->>R: Check the use against every limit
    R-->>S: Pass, or the refusing limit
    S->>C: Packet for challenge
    C-->>A: Findings and alternatives
    A->>O: Request in the inbox, worst case first
    O->>A: Signs the exact request, or rejects it
    O->>X: Performs the act outside the platform
    O->>A: Attests what was done, with a document
    A->>L: Real entry, marked unconfirmed
    X-->>O: Statement
    O->>L: Statement supplied
    L-->>L: Entry matched and confirmed, or a break opened
```

There is no arrow from any service to the bank, the broker or the counsel.
That absence is the control, and a test asserts it (section 8).

### 3.2 The decision packet

One page the owner can read on a phone in two minutes, with everything else
one tap behind it. The order is fixed.

| Part | Content |
|---|---|
| 1. The act | One sentence: what the owner would do, where, and by when |
| 2. The worst case | In dollars, including anything guaranteed, before any benefit |
| 3. What cannot be undone | Stated plainly, or "reversible until" with a date |
| 4. The reason | Three points at most, each linked to its evidence and its class |
| 5. The alternatives | The best other use, and doing nothing, on the same measures ([73](73-Opportunity-Cost.md)) |
| 6. The challenge | The strongest finding against it and the author's answer, in the challenger's words |
| 7. The limits | Each limit touched, with the value before and after |
| 8. Professional review | Who has reviewed it and what is still unreviewed (`OD-13`) |
| 9. The way out | What the owner does if it goes wrong, written before approval |
| 10. The steps | The exact steps to perform it, and the document to bring back |

A packet with an empty part cannot be submitted. "Unknown" is a valid entry;
a blank is not.

### 3.3 The advisory ticket

A ticket is the packet for one security trade. It exists only if the owner
has accepted `OD-08`, only for a strategy at the `Advisory` stage
([37](37-Strategy-Factory.md)), and only after real books exist.

| Field | Rule |
|---|---|
| Instrument, side, quantity | Whole units; no short sale, no margin, no derivative in Version A |
| Price limit | A ticket always carries one. A ticket at any price is refused |
| Expiry | The end of the next session. An expired ticket is closed as not done |
| Expected cost | From the one cost model ([38](38-Backtesting.md)), stated in dollars |
| Why, and what would prove it wrong | Links to the hypothesis and its kill condition |
| Record | The strategy's scored history, with its interval and the number of trials |
| Label | `PAPER TRADING` until Door 2 has real books (`Q-17`); after that, `ADVISORY: NOT AN ORDER` |

The ticket is for the owner alone. Giving it to anyone else may be regulated
advice, which is a question for counsel and not for this platform (`F78`).

### 3.4 Afterwards

1. **The outcome is recorded either way.** Done, partly done, done
   differently, or not done. "Not done" needs no reason.
2. **The act is matched to a statement.** Until it is, the entry is
   unconfirmed and the pool it touches shows an open item.
3. **The variance is kept.** Price and quantity obtained against price and
   quantity expected. This is the first real evidence about the simulator's
   optimism (`F04`), and it goes back to [38](38-Backtesting.md).
4. **One approval supports one act.** A second attestation on the same
   approval is refused, and so is a second entry with the same external
   reference. That is the brief's duplicate prevention at both ends.

### 3.5 When it does not go to plan

| Case | What happens |
|---|---|
| The owner acts without a packet | It is the owner's right. A statement line with no request opens an "unplanned" record; new uses of that pool stop until the owner classifies it |
| Attested, and no statement line within ten days [A] | A break. The pool freezes until it is resolved ([42](42-Financial-Risk.md)) |
| A different amount or price | The entry follows the statement, never the packet. The variance is recorded |
| Partly done | The remainder is closed. A new packet is needed for more |
| The approval expired before the act | The act is recorded as unplanned |
| The act was a mistake | The way out from part 9 becomes a new packet at once |

### 3.6 Versions

| Version | Execution |
|---|---|
| A | By the owner's hand. Tickets only after `OD-08`; purchases with counsel |
| B | For an owned company: payment files prepared for a named person to release in the company's own bank tool, under that company's limits ([62](62-Portfolio-Company-Operations.md)) |
| C | Nothing is designed. Any outbound connection that can move money or place an order needs its own ADR, an accepted change to ADR 0003, and an independent review |

## 4. Contracts

The request, decision and attestation are owned by
[86](86-Autonomy-Authorization.md) and the entry by
[44](44-Financial-Accounting.md). Declared here:

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.fin.ticket-drafted.v1` | `svc.fin.advisory` | ticket_id, strategy_id, instrument, side, quantity, price_limit, expires_at, expected_cost, label | `svc.risk.challenge`, `svc.ctl.command` |
| `evt.fin.ticket-closed.v1` | `svc.fin.advisory` | ticket_id, outcome, reason | `svc.fin.strategies`, `svc.ctl.command` |
| `evt.fin.execution-variance.v1` | `svc.fin.advisory` | request_id, expected, obtained, difference, statement_ref | `svc.sim.backtest`, `svc.ai.evals` |
| `evt.fin.unplanned-act-found.v1` | `svc.fin.advisory` | statement_line_ref, amount, pool | `svc.risk.enterprise`, `svc.ctl.command` |

| Path | Purpose | Level | Fields |
|---|---|---|---|
| `POST /v1/fin/packets` | Assemble a packet for a protected act | L2 | request_id, the ten parts; refused if one is blank |
| `GET /v1/fin/packets/{request_id}` | Read a packet with its challenge | L1 | returns the ten parts in order |
| `POST /v1/fin/tickets` | Draft a ticket | L2 | strategy_id, instrument, side, quantity, price_limit |
| `GET /v1/fin/tickets` | Open and closed tickets | L1 | status, strategy_id |
| `POST /v1/fin/tickets/{id}/outcome` | Record what the owner did | L5: the owner | outcome, quantity, price, statement_ref |

| Table | Key columns | Owner | Class |
|---|---|---|---|
| `fin.packet` | request_id, parts, evidence_refs, completed_at | `svc.fin.advisory` | confidential |
| `fin.ticket` | id, strategy_id, instrument, side, quantity, price_limit, expires_at, label, state | `svc.fin.advisory` | confidential |
| `fin.ticket_outcome` | ticket_id, outcome, quantity, price, approval_id, statement_line_ref | `svc.fin.advisory` | confidential |

## 5. Brief coverage

| The brief's words | Where it is met |
|---|---|
| Limited approved deployment | A ticket the owner places by hand; section 3.3 |
| Order reconciliation | Outcome against ticket, section 3.4; simulated orders in [39](39-Paper-Trading.md) |
| Broker reconciliation | The owner's broker statement against outcomes; the statement wins |
| Duplicate transaction prevention | One act per approval; one entry per external reference |
| Restricted financial credentials | None exists. No credential that can move money is stored in Version A, encrypted or otherwise |
| Live financial actions require independent authorization and appropriate controls. | Section 3.1: limit check, challenge, signature and attestation by three different principals |
| No autonomous execution of legally binding agreements. | No arrow leaves the platform; section 3.1 |

## 6. Controls and authorization

| Act | Level | Note |
|---|---|---|
| Draft a packet or a ticket | `L2` | After the limits pass |
| Approve, attest, record an outcome | `L5` | The owner's signature over the exact request |
| Perform the act | The owner | Outside the platform |
| Add an outbound path of any kind | Not available | An ADR, a changed ADR 0003, and an independent review first |

The three layers of the paper boundary are untouched by this design: nothing
here constructs an order, reads a venue credential or raises a posture.

Failure handling: if the authority service is unreachable, no packet can be
approved and the act waits. The owner may still act; it is recorded later as
unplanned.

## 7. Cost and value

- **Cost**: three small tables and one page in the inbox. A packet costs a
  model draft of a few cents [A] and the owner's reading time.
- **Value**: every real act has its reason, its rejected alternatives and its
  worst case on record before the outcome is known. That is what makes a bad
  result a lesson and not an argument.
- **Stop condition**: if packets are approved in seconds on average (`F58`),
  the packet has become decoration. Halve its length or halve their number.

## 8. Validation

- `the_deployed_process_has_no_capability_to_send_pay_or_order`: a scan of
  linked crates and of the routes a proxy would allow (`FE-17.1.3`).
- `a_ticket_cannot_be_converted_into_an_order`: the types share no
  conversion, which the compiler holds and a test documents.
- `a_ticket_from_a_strategy_below_advisory_is_refused`
- `a_ticket_without_a_price_limit_is_refused`
- `a_packet_with_a_blank_part_is_refused_and_unknown_is_accepted`
- `an_approval_supports_exactly_one_attestation`
- `a_statement_line_with_no_request_freezes_new_uses_of_the_pool`
- Mutations: allow a blank part; allow a second attestation; drop the stage
  check.
- Measure: real acts with all four records over all real acts found on
  statements. The target is all of them.

Nothing in this document has been built or run.

## 9. Risks and open questions

| Risk | Consequence | Mitigation |
|---|---|---|
| The owner trades on paper results (`F09`) | A real loss | Tickets only from the `Advisory` stage; the scored record is on the ticket |
| Approval by reflex (`F58`) | A control in name only | Worst case first; few packets; time-to-approve is measured |
| A fraudulent instruction reaches the owner (`F80`) | Money sent to a stranger | Payee and amount are compared with the packet; a change of bank details always means a call to a known number |
| The attestation is forgotten | Books drift from the bank | The monthly statement finds it |
| Pressure to automate "just this one" | The boundary erodes by exception | Section 3.6: an ADR and an independent review, never a flag |

| Q | Question | Who answers | Blocks |
|---|---|---|---|
| Q-87 | Is a ticket useful to the owner at all, or would a monthly allocation note do the same with less temptation? | Owner (`OD-08`) | Phase 17 |
| Q-88 | How long may an attested act wait for a statement before its pool freezes? | Owner | Phase 17 |

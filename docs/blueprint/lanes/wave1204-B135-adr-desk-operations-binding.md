# ADR (unnumbered draft, lane B135): `ledger.operation_recorded` is bound to `desk-operations.local`

Status: Proposed. The orchestrator numbers it. Lanes do not allocate ADR
numbers.

## Context

Decision 33.5 grants a produce right on the research stream only (R12-AMBIENT-
10108). The desk's shipper (`qip-desk-ship`) ships two things through one
producer: the desk's fills (`reflex.outcome_recorded`) and its non-fill ledger
operations (`ledger.operation_recorded`, ADR 0123). Both ride the P1 outcomes
stream `reflex-outcomes.local` under identity `reflex:desk-deep` (and the
fast brain's and the API's). Decision 33.399 gives the desk-operations shipper
a stream of its own behind a flag, and 33.430 binds the operations topic to it.

This lane built the stream and the one grant (`infrastructure/event-fabric/
desk-operations.stream.json`, flag `desk_operations_stream`, default false) and
the refusal that a shipper whose stream its grant does not cover does not
start. It did not move the topic, for the reasons under "What it costs".

## Decision proposed

1. `qip_events::event_fabric::bindings::DESK_OPERATIONS_STREAM` names
   `desk-operations.local`. The binding of `ledger.operation_recorded` is the
   topic's stream, not the P1 stream: the committed catalogue lists the topic
   under the stream it is bound to, and under no other.
2. The shipper opens one producer per stream it ships to. It refuses to start
   when the stream its binding names is one its identity holds no produce
   grant on in the catalogue it was handed (`qip_desk_ship::
   refuse_uncovered_stream`), in both directions: the grant present and absent.
3. With the flag off, which is every environment, the catalogue has no
   `desk-operations.local`; a shipper bound to it therefore refuses to start.
   That is the intended default: nothing ships operations until the owner sets
   the flag and a token is minted.

## What it costs

- **A second stream the ledger must read.** `qip-ledgerd` consumes one stream
  (`QIP_LEDGER_FABRIC_STREAM`, one consumer group over one partition set).
  Booking operations from `desk-operations.local` needs a second consumer
  worker set, a second setting and a second catalogue read. That is an
  `apps/qip-ledgerd/src` patch (decision 33.333), not built here.
- **Two producers in the shipper and three composition roots.** `qip-desk-ship`'s
  constructor takes one producer; the fast brain, `qip-api` and the deep brain
  each build it. Splitting needs a new constructor and a patch to each root.
- **Schema-lock and catalogue tests move.** `event_fabric_catalogue`,
  `event_fabric_schema_lock` and `vertical_slice_ship` name the topic's stream.
- **Fabric spend.** One more stream is inside decision 33.5's USD 190 per month
  ceiling (one partition, 256 KiB quotas); nothing is spent until the owner
  deploys.

## What would make this wrong

- If the ledger's single-stream consumer is a property to keep (one order of
  booking across fills and operations), a second stream splits the order the
  ledger sees, and an operation could be booked before the fill it follows.
  The P1 stream keeps both in one partition order; this ADR gives that up.
- If decision 33.5's grant is read as covering desk traffic after all, the
  separate stream is cost with no control gained.
- If the broker ever renders a per-topic grant, the same separation is a grant
  on a topic and needs no stream.

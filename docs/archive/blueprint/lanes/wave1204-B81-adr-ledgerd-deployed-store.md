# ADR (number to be claimed by the orchestrator): qip-ledgerd is deployed on dev against the decided Spanner store, with one settlement statement shared by the node and the ledger

- **Status**: Proposed, 2026-12-11, wave 1204 lane B81. Drafted here because
  lanes do not allocate ADR numbers (`wave1204-README.md`); the orchestrator
  numbers it and adds the index row in the release step.
- **Derives from**: owner decision 33.169 (store for a deployed qip-ledgerd),
  33.35 (`QIP_LEDGERD_URL`), 33.17 and 33.134 (the deploy matrix entries),
  33.138 (per-stream partition counts).
- **Amends, if accepted**: ADR 0530 decision 6 (proposal C below), ADR 0010's
  `qip-ledgerd` row (from "no" to "yes", with the 33.17 patch), ADR 0720
  decisions 2 and 3 (status, per 33.169).
- **Rows**: R12-LEDGER-5011, R12-LEDGER-5013, R12-LEDGER-5018,
  R12-CAPITAL-4087.

## Context

The 2026-12-11 reader refuted the ready-to-release claim of R12-LEDGER-5011,
5013 and 5018 on the callers lens, and named an ADR for the ledger's deployed
store as missing: ADR 0720 is about the fabric SDK and holds Spanner waiting
on a measurement and a ceiling, and decision 33.169 has since supplied both.

This lane read the committed Terraform against `qip-ledgerd`'s composition
root and found that a deployed ledger, as committed, does not start. That
fact decides what "ready to release" can mean for every ledger row, so it is
recorded first.

### What `modules/ledgerd` writes and what `LedgerConfig::parse` requires

`infrastructure/terraform/modules/ledgerd/startup.sh.tftpl` writes
`/etc/qip/ledgerd.env` with `QIP_LEDGER_ACCOUNT_ID`, `QIP_LEDGER_ARCHIVE_PATH`,
`QIP_LEDGER_LISTEN_ADDR`, `QIP_LEDGER_FABRIC_CONSUMER_GROUP`, `QIP_DEPLOYMENT`
and the CA Service variables. `backend/crates/apps/qip-ledgerd/src/config.rs`
(`LedgerConfig::parse_with`) refuses to start without:

| Variable | Why it is required | Written by the module? |
|---|---|---|
| `QIP_LEDGER_ENVIRONMENT` | chooses the store; `dev`, `staging` or `prod` for a deployment | no |
| `QIP_LEDGER_FABRIC_URL` | the broker, `https://host:port` on a TLS link | no |
| `QIP_LEDGER_FABRIC_STREAM` | the P1 outcomes stream (`reflex-outcomes.local`, `qip_events::event_fabric::bindings::REFLEX_OUTCOMES_STREAM`) | no |
| `QIP_LEDGER_FABRIC_PARTITIONS` | the stream's partition count, 1 to 1024 | no |
| `QIP_LEDGER_SPANNER_PROJECT`, `_INSTANCE`, `_DATABASE` | a deployed environment defaults `QIP_LEDGER_STORE` to `spanner`, and a Spanner store must name its database | no |

So the first boot of the release step's ledger machine would exit naming
`QIP_LEDGER_ENVIRONMENT`. Two further facts sit beside it:

- The root's environment names are `dev`, `test`, `stage` and `prod`
  (`variables.tf`, the `environment` validation). The ledger accepts `dev`,
  `staging` and `prod`. `stage` must be spelled `staging` to it, and `test`
  has no ledger spelling at all.
- The broker the ledger reads is configured without a partition count:
  `modules/event-fabric-broker/startup.sh.tftpl` writes no
  `QIP_EVENT_FABRIC_PARTITIONS`. Decision 33.138 moves partition counts into
  the committed stream catalogue per stream (R12-FABRIC-9182). Until that
  lands, no committed record states the number the ledger must be told, and
  this ADR does not invent one.

### What feeds the ledger on a deployed dev

- Fills reach the ledger only through the P1 outcomes stream, which the
  execution node produces. The node template sets no `QIP_FABRIC_SRV_ZONE`
  or resolver, and dev's `execution_nodes_enabled` is false. The
  centre-to-node path is decision 33.14 and the node itself is 33.15.
- Physical-inventory operations (R12-LEDGER-5018) are journalled and queued
  by `Platform::queue_inventory_moves` and shipped by `qip_desk_ship` from
  `qip-deepbrain` when `QIP_FABRIC_URL` is set. Decision 33.5 reads "No
  produce grant and no QIP_FABRIC endpoint for qip-deepbrain". It was taken
  for the research stream, but its words cover every endpoint, so this ADR
  reads it restrictively: the desk-operations path stays unconfigured until
  the owner rules that 33.5 does not extend to it.

## Decision (proposed)

**A. The store is the one 33.169 decided.** Spanner Enterprise Plus, `nam3`,
leader `us-east4`, one instance shared by the ledger database and the fabric
lease/log database, 1000 processing units as floor and ceiling, PITR seven
days, dev only. ADR 0720 decisions 2 and 3 become Accepted with those
figures. The ceiling is the $2,705/month hard stop of 33.169, re-priced for
`nam3` in the deploy brief.

**B. `modules/ledgerd` writes the whole of what `LedgerConfig::parse`
requires, from committed facts, and a guard holds it there.**

1. `QIP_LEDGER_ENVIRONMENT` from the root environment, mapping `stage` to
   `staging`. The module refuses `test` at plan time rather than inventing a
   spelling the binary does not have.
2. `QIP_LEDGER_STORE=spanner` and the three Spanner names from
   `module.data` (`spanner_instance`, `spanner_database`), with a
   `ledgerd_is_placed` precondition that `enable_spanner` is true.
3. `QIP_LEDGER_FABRIC_URL` from the broker's DNS name and `broker_port`,
   `QIP_LEDGER_FABRIC_STREAM` from the committed binding, and
   `QIP_LEDGER_FABRIC_PARTITIONS` from the stream's own catalogue entry once
   33.138 puts it there.
4. A `qip-acceptance` check, beside `manifest_wiring.rs`'s required-variable
   walk, that reads `modules/ledgerd/startup.sh.tftpl` and fails if any
   variable `qip-ledgerd` refuses to start without is missing. The node and
   the Cloud Run services already have that walk; the ledger machine does not,
   which is how the gap above went unseen.

B.3 waits on 33.138; B.1, B.2 and B.4 do not, and belong with R12-ARCH-7135's
deploy work (lane B109, crates `qip-ledgerd` and `qip-fabricd`) so the
module and the binary change in one lane.

**C. One settlement statement for both binaries (amends ADR 0530
decision 6).** ADR 0530 keeps `QIP_VENUE_SETTLEMENT` and
`QIP_LEDGER_SETTLEMENT_CYCLE_VENUES` unset everywhere, because they must
move together and the node was instant. R12-LEDGER-5011's post-deploy check
is a T+2 fill settling on the deployed ledger, which needs a cycle stated on
both sides. Proposed: one root variable, `venue_settlement` (`instant`,
`T+0`, `T+1`, `T+2`; default `instant`), passed to the execution-node module
(written as `QIP_VENUE_SETTLEMENT`) and, when not `instant`, turned by
`fabric.tf` into the ledger module's cycle-venue list from the same nodes'
`venues` keys. One value then feeds both settings, so the drift ADR 0530 names
cannot be written. Dev states `T+2`. No record states a convention for the
simulated venue. Among the forms the venue accepts, `T+2` holds cash
longest, so it is the restrictive choice and relaxes nothing. The root
variable is in `variables.tf` and the value in dev tfvars (both protected),
and `manifest_wiring.rs`'s `A_SETTLEMENT_CYCLE_MOVES_WITH_THE_LEDGERS_SETTING`
entry goes in the same patch.

**D. The image.** `qip-ledgerd` joins `deploy.yml`'s image matrix, and
`image.yml` bakes a ledger boot image from that attested image as it does
for the node, carrying `qip-ledgerd.service`, which the module's startup
script refuses to run without. ADR 0010's row and `infrastructure.rs`'s
`qip-ledgerd` exclusion entries change in the same patch (33.17 / 33.134,
R12-ARCH-7135).

## Post-deploy checks this makes runnable

- R12-LEDGER-5013: on the ledger machine, `systemctl is-active
  qip-ledgerd` is `active` and the read API's trial balance (served on
  `QIP_LEDGER_LISTEN_ADDR`) closes to zero in every currency; then a replay
  of one committed partition offset is answered as a duplicate, and the
  balances are unchanged.
- R12-LEDGER-5011: after a simulated fill at the T+2 node, the ledger's
  `in_settlement:` balance for that cell holds the cash on the trade date and
  through the first settlement day, and moves to `trading:` on the second.
  Runnable only once C and the node (33.15, 33.14) are applied.
- R12-LEDGER-5018: a dev commerce receipt (`data/breadth/dev-commerce-paper.json`)
  appears as a `PhysicalInventory` operation in the ledger's inventory
  subledger and the trial balance closes. Runnable only once the owner rules
  on 33.5's reach.

## What it costs

- The Spanner instance, at the 33.169 ceiling.
- A second place, `fabric.tf`, that knows which venues settle on a cycle. It
  derives the list and never states it, so it cannot disagree.
- Holding dev's simulated cash two weekdays, which slows how quickly a paper
  sale's proceeds can be redeployed. That cost is accepted as the
  restrictive side.

## What would make this wrong

- If the fabric versioning ADR lets `Filled` carry its venue's terms, C's
  ledger half should go (ADR 0530, "What would make this wrong").
- If 33.138 lands partition counts somewhere other than the stream
  catalogue, B.3 reads from there instead.

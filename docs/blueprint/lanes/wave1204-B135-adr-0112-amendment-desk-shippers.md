# ADR 0112 amendment (unnumbered draft, lane B135): the desk's shippers are workload-TLS producers

Numbered at release. Lanes allocate no ADR numbers (decision 33.333).

## Context

ADR 0112 makes the event fabric's listener mutual TLS on a CA Service workload
certificate and admits callers by certificate name. Until now the only clients
that reached the broker that way were `qip-ledgerd` and the execution nodes.
The desk's own records (fills, and since ADR 0123 ledger operations) were
shipped by `qip-desk-ship` from `qip-fastbrain` and `qip-deepbrain`, and no
manifest gave either a link to the broker (R12-LEDGER-5018).

## Decision proposed (decisions 33.472, 33.473, 33.475, 33.476)

- Exactly the services that run a `DeskShipper` are CA Service requesters, and
  only while `desk_ships_to_fabric` is on and a broker and the pool are
  declared: `qip-fastbrain` (trust zone `intelligence`) and `qip-deepbrain`
  (`cognition`), the two zones `modules/trust-zones` sanctions a `publish` path
  to `control-fabric` from. `qip-api` is not, and keeps its NOT SHIPPED line.
- They reach the broker over workload TLS (`QIP_TLS_MODE=cas`) with the
  transport's explicit timeouts. A missing certificate stops the process at
  start-up (`build` refuses a `cas` link with no CA settings); a plaintext link
  to a non-loopback endpoint is refused outside `local`.
- Each shipping service holds one Secret Manager secret mounted as a file
  (`QIP_FABRIC_TOKEN_FILE`), its hash in the broker's token map, issued by
  `desk_ships_to_fabric` in the same change as the grant (decision 33.490); the
  shipper has no token-less constructor. The broker maps the service's SAN, by
  the committed SAN-to-account table (decision 33.268), to the identity it
  already holds on the outcomes stream, `reflex:desk` for qip-fastbrain and
  `reflex:desk-deep` for qip-deepbrain, which now also holds produce on
  `desk-operations.local` and nothing else new (decision 33.491). The table
  refuses two SANs mapped to one identity, so the identities cannot be shared;
  the earlier `desk-operations-<service>` identities (33.476) are retired
  because the outcomes grant is the evidence readers have read.
- The network hop is the Direct VPC egress the manifests already declare; no
  VPC connector and no Reflex interface is added.
- The stream catalogue the shipper checks its grant against reaches the
  container as a mounted configuration file; the shipper refuses to start
  without it (decision 33.449).

## What it costs

- Two more CA Service requesters, and a broker admitting two more names.
- A shipper that fails to start rather than shipping unverified: a broken
  certificate pool takes the desk's shipping down, never its trading.

## What would make this wrong

- A zone gaining or losing its sanctioned publish path without the shipper list
  moving: `desk_fabric_shipping.rs` fails on that, by name.
- The SAN-to-account table not being wired into `qip-fabricd` (R12-SEC-8100):
  until it is, admission is by `fabric_admitted_peers` alone and the identity
  mapping above is not enforced.

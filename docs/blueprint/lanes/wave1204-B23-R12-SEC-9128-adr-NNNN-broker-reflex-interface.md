# ADR NNNN (draft, number to be assigned): The event-fabric broker takes a second interface on the Reflex VPC

Status: Proposed

Row: R12-SEC-9128. Rulings: decisions 33.331 (token and mutual TLS on the
node-to-broker hop), 33.338 (this design, amending 33.332), 33.287 (an ADR
drafted in a lane carries an NNNN placeholder until the index is claimed).

## Context

ADR 0112's closing link for R12-SEC-9128 is the execution node producing to
`qip-fabricd`. The two machines cannot reach each other today.

- `modules/network` builds three VPCs per environment (GCP-009): Reflex for
  execution nodes, Fabric for the control plane and the event fabric, and
  Service for everything else. There is no peering, no Network Connectivity
  Center hub and no spoke. The module says so, and that absence is the
  partition.
- The execution node is on Reflex (`module.execution_node`,
  `network_id = module.network.reflex_network_id`).
- The broker has one interface, on the `control-fabric` trust zone's subnet
  on Fabric (`fabric.tf`, `modules/event-fabric-broker`).

Decision 33.332 proposed an `execution` trust zone and an
`execution->control-fabric` path on 9200. That would not connect anything.
A trust-zones path is a pair of firewall rules, one on each network, and a
firewall rule does not route between unpeered VPCs. The rule pair would
read as a permitted route to nothing. The zone's subnet would also
duplicate the node's own range on Reflex, which Google refuses at apply and
a plan does not see. Decision 33.338 withdrew that route. Until the hop
exists, every node carries `fabric = null`: its token is provisioned and
fetched, but no `QIP_FABRIC_*` line points it at an unroutable address.

## Decision

The broker takes a second network interface on Reflex. It is off by
default (`event_fabric_broker.reflex_access`, null).

1. **One small subnet that the broker module owns.** It is a /28 or /29 on
   Reflex in the broker's region, holding only the brokers' Reflex
   interfaces. The module refuses at plan a range that overlaps any
   `execution_nodes` `subnet_cidr`. Each broker's Reflex address is
   reserved and is host 10 of the range for the first broker, 11 for the
   next. The root computes the addresses once and builds every node's
   `QIP_FABRIC_URL` from the same map.
2. **One admitted port, in one direction.** A Reflex ingress rule admits
   TCP on the broker port (9200) and nothing else. Its sources are the
   execution nodes' service accounts (`source_service_accounts`). It never
   uses a range, because a range admits whatever else lands in it. It never
   uses a tag, because anyone who can edit an instance can set a tag. Google
   refuses a rule that mixes source service accounts with target tags, so
   the target is the broker's service account. On Reflex, only the broker's
   second interface carries that account.
3. **Nothing outward.** A deny-all egress rule on Reflex for the broker's
   account sits at priority 900, above every allow at 1000. An allow added
   later for that account on Reflex is still denied. Return traffic for the
   admitted connections is unaffected, because the firewall is stateful.
4. **No forwarding.** The instance template sets `can_ip_forward = false`
   explicitly, and the module's harness pins it. A broker with interfaces
   on two VPCs that forwarded would be the peering GCP-009 refuses. With
   forwarding off, Google's network drops a packet that arrives on Reflex
   for a Fabric address before the guest sees it.
5. **The node's half mirrors it.** When a fabric is named, the node gets one
   egress rule to the broker's Reflex address as a /32 on that one port.
   Its `node.env` names the URL, the partition and the token's file, never
   the token's value. The link stays mutual TLS (ADR 0112) with the bearer
   token beside it (decision 33.331). Neither replaces the other.

## What this changes about GCP-009

GCP-009's partition is narrowed by exactly one crossing: TCP 9200, from the
execution nodes' accounts, into the broker's Reflex interface. No Fabric
address becomes reachable from Reflex, no Reflex address becomes reachable
from Fabric, and the broker originates nothing on Reflex. Every other pair
of the three VPCs stays as it was: not joined.

## Alternatives not chosen

- **VPC peering between Reflex and Fabric.** Peering joins the whole of both
  VPCs' routes. A firewall rule would then be the only thing standing
  between every Reflex machine and every Fabric machine, which is the
  posture GCP-009 exists to refuse. Peering is also non-transitive and
  limited per network, so it constrains later topology.
- **A Network Connectivity Center hub with Reflex and Fabric as spokes.**
  This also joins whole VPCs. It is a priced service that decision 33.174
  costs separately for the multi-region topology, and it is not a decision
  for one port.
- **The trust-zone path of decision 33.332.** It routes nothing between
  unpeered VPCs and duplicates the node's subnet, as described in Context.
- **Moving the node onto Fabric.** This undoes the Reflex isolation ADR 0020
  and GCP-009 give the execution path, so that a venue-facing machine
  shares a network with the control plane.

## Consequences

- One more subnet, two reserved addresses per broker, three firewall rules
  and a second interface on the broker. These are not billed beyond the
  broker's existing machine, and there is no NAT and no external address.
- The broker's `qip-fabricd` gains a second protocol listener. Its Fabric
  listener is unchanged; when `reflex_access` is set, the template reads
  the second interface's address from the metadata server, refuses to
  start without it, and writes `QIP_EVENT_FABRIC_LISTEN_REFLEX` on that
  address and the broker port. `qip-fabricd` binds both before it reports
  ready, with one certificate and one peer list, and refuses a wildcard or
  a host name for the second. An earlier draft said the broker listened on
  its interfaces as before; it listened on the Fabric address alone (found
  in round 53). What reaches the Reflex address is decided by the three
  rules above and by the token and certificate at the handshake.
- Packets sourced from the Reflex address leave by the Reflex interface.
  This is source-address policy routing, not routing by the interface a
  request arrived on; for the Reflex listener the two come to the same
  thing, because its replies are sourced from the address it listens on.
  A Compute Engine guest's default route leaves its first interface, the
  Fabric one, and a node's subnet is not the broker-access range, so
  without a rule a reply to a node would leave by Fabric and never
  arrive. Under `reflex_access` the template reads the second interface's
  gateway and MAC from the metadata server, refusing to start without
  either, and installs a policy rule sending everything sourced from the
  Reflex address to a table of its own, whose default route is that
  gateway out of the device with that MAC. It changes the guest's routing
  and not Google's: the broker still forwards nothing, and the table is
  reached only by packets from the Reflex address (found in round 53's
  review of its second pass). The rule's priority, 338, is below the main
  table's rule at 32766; at or above it the main table answers first and
  the replies leave by Fabric again, so the acceptance test and the
  module's terraform test hold it between 1 and 32765 (found in the review
  of the third pass, which set it to 40000 and saw a node's connection
  time out). Both read the priority and the table as numbers written on
  the template's lines and refuse either written as a variable: the
  review of the rework appended `+=00` to the variable they were, moving
  the priority to 33800, and both tests, reading the plain assignment,
  still passed.
- The rule and its table are re-checked between boots, not installed at
  boot alone. A network manager that removes rules and routes it did not
  configure, as systemd-networkd does by default when it restarts or
  reconfigures the link, would take them away while the listener still
  answers and the broker's health stays ready. The template does not
  assume which manager the baked Debian 12 image runs. It writes the
  install as `/etc/qip/reflex-route.sh` over the values it read, runs it
  once before the broker starts, and starts `qip-reflex-route.timer`,
  which runs it every 15 seconds; the script does nothing while the rule
  and the table's default route are both present and installs both when
  either is missing. A removal therefore leaves the replies on Fabric for
  at most about 15 seconds. This was chosen over a readiness check in
  `qip-fabricd`, which would only report the route gone, as the smaller
  change: the template alone, held by render assertions.
- Enabling it in dev is the protected patch
  `wave1204-B23-R12-SEC-9128-broker-reflex-access-protected.patch`, ordered
  after the token patch in `wave1210-release-step.md`. It must be applied
  with the plan shown.
- Paper boundary: unchanged. The node stays shadow-mode and paper-only, the
  broker carries events and never orders, and the three layers (the
  Terraform live-value refusal, `AutonomyLevel::deployable` in the three
  roots, and the Cell and `Determinism::Required` types) are untouched.

## Evidence

- `modules/event-fabric-broker/tests/reflex-access.tftest.hcl`, 10 runs on
  2026-12-12, all plan. Mutations fire: forwarding on, a source range
  added, a port added, deny-egress below the allows, the overlap check
  dropped; and for the reply route, its guard dropped, the gateway read
  from `network-interfaces/0`, the read's `exit 1` dropped, and the
  rule's priority set to 40000. On 2026-12-13, for the rework's review:
  the priority through a variable moved by `+=00`, the table through a
  variable, the boot's run of the route script dropped or moved below the
  restart, the default route moved out of the script, the re-check naming
  another priority or never skipping, the vars without the device, the
  timer's start dropped or moved outside the guard, its service pointed
  elsewhere, and the timer enabled.
- `modules/execution-node/tests/fabric-token.tftest.hcl`. The node's egress
  is the /32 on 9200. A token without a fabric names no fabric.
- `qip-acceptance` `release_step_patches::the_broker_reflex_patch_applies_after_the_token_and_names_a_range_beside_the_nodes`.
- An ad hoc plan of the root with all five release patches applied, run in
  a scratch copy and not committed (the root type that admits
  `reflex_access` is protected), planned the node's URL as
  `https://10.67.16.10:9200`, its egress as `10.67.16.10/32` on 9200, and
  the broker's Reflex address as `10.67.16.10`.

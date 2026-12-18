# ADR draft: the scout zone's own network (R12-SEC-9064)

Status: draft. Lanes do not allocate ADR numbers; the orchestrator numbers this
at the release step (decision 33.287).

## Context

Blueprint GCP v2.1 §12 puts crawler and scout workloads in a dedicated
project/VPC/node pools with their own egress identity, so that only they hold
information-source egress. Today `modules/trust-zones` places the
`ingestion-discovery` zone on the Service VPC beside every other workload zone.
The zone has its own subnet, default-deny rules and an `information-source`-only
egress purpose, but it shares a network, and so a route table and any future
peering, with cognition, ledger and treasury-write.

## Decision proposed

1. The scout zone gets its own VPC, created by `modules/network`, with no
   peering, no VPN and no custom route to Reflex, Fabric or Service. Reaching the
   rest of the platform stays what it is today: Pub/Sub publish
   (`ingestion-discovery->cognition`) over Google APIs, never a network path.
2. `modules/trust-zones` takes `scout_network_id` (built, default null: the zone
   stays on Service). Set, it must differ from the other three networks.
3. The scout VPC has its own Cloud Router and NAT. Until it exists the module's
   NAT precondition refuses a plan that declares egress from the scout network
   and any other, so no zone sits silently outside a NAT.
4. A separate scout *project* waits for the second region (as the classification
   states); this ADR does not create one.
5. `egress.rs` gains checks that no `google_compute_network_peering`,
   `google_compute_vpn_*` or `google_compute_route` names the scout network.

## Consequences

Information-source egress (`ingestion-discovery` only, enforced by the module's
purpose validation) leaves from an address and a network nothing else shares.
Cost: one more VPC, router and reserved NAT address per region.

## What would make this wrong

A workload that must reach the scout zone by IP. None exists; if one appears it
publishes instead.

## Not built by lane B134

Items 1, 3 and 5: the VPC in `modules/network`, its NAT, and the peering checks
(they need the VPC to exist to be non-vacuous). The root passes no scout network
in any environment; wiring it is a root `variables.tf` change, which is protected.

# ADR 0762: The scout zone has a VPC of its own, with no peering, VPN or custom route to the Reflex, Fabric or Service networks

- **Status**: Proposed 2026-12-19, for the owner. Numbered 0762 by the
  orchestrator under decision 33.391 (2026-12-19), in the round that built
  the scout VPC. Drafted by wave 1204 lane B134
  (`docs/blueprint/lanes/wave1204-B134-adr-scout-zone-network.md`).
  Accepted under decision 33 at the release step (decision 33.287).
- **Date**: 2026-12-19
- **Rows**: R12-SEC-9064.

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

## What it costs

**No new spend beyond about USD 1 a month per environment that turns it on.**
The basis, from Google's list prices as remembered and **not re-read this lane,
so re-read before numbering**:

- A VPC network, its firewall rules and a Cloud Router carry no charge.
- The Cloud NAT gateway and the reserved external address for the scout zone
  already exist today, one pair per egress zone (`trust-zones` keys both by
  zone), so moving the zone to its own network adds a router and no billed
  gateway or address.
- One private DNS managed zone (the restricted-VIP `googleapis.com` zone, as the
  Data and Engineering VPCs have) is billed at about USD 0.20 a month, plus
  negligible query charges.
- Cloud Logging for the VPC's deny-ingress log and the NAT log is bounded by the
  same rate as today's, since the same zone's traffic is logged.

Off in every committed environment: the flag `scout_vpc_enabled` defaults to
false, so nothing is billed until an owner's tfvars set it.

## Built by lane B134 (rounds 1 and 2)

1. `modules/network`: the scout VPC, deny-all ingress, private Google APIs zone,
   baseline firewall policy association; all on `scout_vpc_enabled`
   (default false); the scout runs at the end of `three-networks.tftest.hcl`.
2. `modules/trust-zones`: `scout_network_id`, and one Cloud Router per network
   (scout and shared) so the scout's NAT is on its own network; tests in
   `three-networks.tftest.hcl`.
3. `qip-acceptance` `egress.rs`: no peering, tunnel, route or spoke names the
   scout VPC, and the VPC's controls hang on the one default-off flag.
4. Root wiring: the tree hands `module.network.scout_vpc_id` to trust-zones; the
   root variable and the network module's input are the protected patch
   `wave1204-B134-R12-SEC-9064-scout-vpc-protected.patch`, tested by
   `release_step_patches.rs`.

Not built: a separate scout project (waits for the second region) and the
Google API grant for the scout zone's identity, which has no workload to bind.

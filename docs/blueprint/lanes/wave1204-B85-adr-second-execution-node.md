# ADR NNNN — A second dev execution node, held, in us-central1, paired with newyork-1 on the peer mesh

- **Status:** Proposed (lane B85, wave 1204). Owner decision 33.174 accepts
  this record; its number is claimed at the release step (decision 33.287),
  and ADR 0035's status line naming it is in
  `docs/blueprint/lanes/wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch`.
- **Supersedes in part:** ADR 0035 (one execution node, in shadow mode, in
  one region). Everything in ADR 0035 not named here stands.

## Context

ADR 0035 authorised one node, `newyork-1` in us-east4, in shadow mode, and
said what would make it wrong: a second node before the first has taught
anything. The peer Reflex Mesh (ADR 0116) is built and planned
(`modules/execution-node`, variable `peer_mesh`; `tests/peer-mesh.tftest.hcl`)
but no committed configuration sets it, so every MESH row's saga, latency
gauge and peer fill runs on no deployable node. Decision 33.174 funds one
more node to close that, on terms that keep ADR 0035's lesson.

## Decision

1. **One more node, in dev only.** `chicago-1`, us-central1-a (delegated;
   `modules/connectivity/NOT-ORDERED.md` already names it as the us-central1
   cell), `c4-highcpu-8`, subnet `10.68.0.0/20` (next on the execution nodes'
   ladder after `10.67.0.0/20`), the simulated venue only. A US region, so no
   fabric or journal data leaves the United States without ADR 0393 d4's
   residency review. No tranche B (asia-northeast1, europe-west3). Prod and
   every other environment keep `execution_nodes = {}`.
2. **Held until newyork-1 has taught something.** The root gains a per-node
   `held` (default false, so every existing entry means what it meant).
   `execution_nodes_enabled` is one flag for every entry; without `held`, the
   flip that runs `newyork-1` would create `chicago-1` with it. A held entry
   is declared, validated and never planned: no machine, no identity, no
   certificate grant. Releasing it is the owner's one-line edit, after a
   shadow-period finding from `newyork-1` is committed.
3. **Shadow mode, simulated feed, no NAT.** Unchanged and not tfvars values:
   `main.tf` passes `shadow_mode = true` as a literal and the template writes
   `QIP_VENUE_FEED=simulated`. `create_egress_nat = false`.
4. **Allocation.** `region_allocation = "1"`, the most restrictive positive
   value, marked delegated (decision 33.174). `newyork-1`'s stays the owner's
   OWNER-FILLS placeholder.
5. **The peer mesh on both entries.** Each names the other alone, keyed by
   the DNS name its CA Service workload certificate carries
   (`qip-exec-<node>-dev.algorik-qip-dev.iam.gserviceaccount.com`,
   `qip_tls::cas`), at the other's fronting address (`10.67.0.10`,
   `10.68.0.10`, inside each node's own subnet; R12-MESH-1073 builds what
   reserves them), port 7441 both ways. `clock_bound_ms` is left to the
   binary's 5 ms default: no record states a cross-region figure, and the
   default only refuses, so the pair joins no epoch until the owner writes
   the bound measured on the deployed pair.
6. **The star hub and its three spokes.** This record names the star: one
   centre (engineering) and two edges (service, data), three VPC spokes. The
   price is cited and the cost named, as ADR 0710 d2 and ADR 0711 d1–d3
   required: the deploy brief's "Network Connectivity Center" section
   (`docs/blueprint/deploy-brief-2026-11-29.md`, read from Google's pricing page
   on 2026-12-19) gives the hub as no charge and a VPC spoke as $0.10 per hour,
   $73.00 a month at 730 hours, so **$219 a month for the three star spokes**
   ($146 for the two latency spokes, which this record does not name, and $365
   for all five), plus $0.02 per GiB of spoke traffic ($20.48 per TiB). The star
   alone, with 1 TiB a month of traffic, is $239.48, inside decision 33.478's
   $386 ceiling for the five spokes and a TiB; naming only the star carries that
   ceiling with it. This record supersedes ADR 0711 decisions 1 to 3 for the
   star, as 0711's "What would make this wrong" says a second-region record
   must: it names the hub's cost and moves the guard. The guard,
   `gcp_placement.rs`'s
   `no_network_connectivity_hub_or_vpc_peering_is_declared_before_the_second_region`,
   moves only through the 8053 patch
   (`wave1204-B130-R12-GCP-8053-ncc-hubs-spokes-protected.patch`), which replaces
   the test with one that holds the machinery's refusals, and not by an edit
   anywhere else; `l6-ncc-hubs-parked.patch` stays superseded and is not applied
   beside it. Nothing is deployed by this record: the spokes are named in tfvars by
   the 8056 patch and applied by the owner. The latency mesh waits on a second
   region's fabric (decision 33.510). The fronting address and the qip-fabricd mirror are off by
   default and priced in the deploy brief. No standby Cloud Run in the second
   region. No node moves region by tfvars without a new record.

## Cost

Decision 33.174's ceiling: about USD 255–300 a month for the added node
(deploy-brief-2026-11-29 estimate, priced for us-east4; us-central1 is a US
region, so the brief's 10-13% non-US uplift is not added) plus the fronting forwarding rule, spent only once the owner
releases the hold and deploys. Held, it costs nothing.

## What would make this wrong

- A frame between the two nodes cannot be admitted on this configuration.
  Lane B85 found it while writing the patch: `qip-peer-link` uses one
  configured name both as the TLS name it admits (which must be the
  certificate's service-account DNS name) and as the sender every frame is
  checked against (`qip_peer::PeerEndpoint::receive_from`, which compares
  it to the cell id the frame names, `newyork-1`). On a CAS deployment the
  two cannot be equal, so every peer frame would be refused as
  `sender_mismatch`. Releasing the hold before that is fixed buys a node that
  proves nothing about the mesh.
- A shadow-period finding from `newyork-1` that says one node has not yet
  taught enough: the hold stays.

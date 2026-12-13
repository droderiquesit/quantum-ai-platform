# Release step: the peer mesh in dev (replacement section, lane B108)

This file replaces the section `## The peer mesh in dev (decision 33.174, lane B85)`
of `docs/blueprint/lanes/wave1210-release-step.md`, from that heading to the line
before `## Workflow patches, as one checked sequence (decision 33.316)`. Lane
B108 wrote it as a lane file because other lanes edit `wave1210-release-step.md`;
the orchestrator folds it in. Everything between the two fences below is the new
section, verbatim.

Folded into `wave1210-release-step.md` by the orchestrator on 2026-12-13.
The register is the copy to read; this file stays as the lane's record of what
it handed over.

---8<---

## The peer mesh in dev (decision 33.174, lanes B85 and B108)

One patch serves every MESH row that waits on `peer_mesh` in dev:
`docs/blueprint/lanes/wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch`.
It sets `peer_mesh` on both dev node entries and writes the second node,
`chicago-1` (us-central1, shadow, simulated feed, no NAT,
`region_allocation = "1"` delegated), with `held = true`. It adds three things
to the root: a per-node `held` (the variables.tf type, the main.tf filter and
two `execution-node-enable.tftest.hcl` runs), and the `peer_mesh.front_address`
type field. It also writes ADR 0035's superseded-in-part line, naming the draft
`docs/blueprint/lanes/wave1204-B85-adr-second-execution-node.md`. Each node's
peer is keyed by the peer's cell id (`chicago-1`, `newyork-1`). The
execution-node module binds that cell to the certificate name CA Service
issues the peer's node, `qip-exec-<cell>-dev.<project>.iam.gserviceaccount.com`.
Each node states its own `front_address`, `10.67.0.10` for newyork-1 and
`10.68.0.10` for chicago-1, which is the address the other dials.

What the code now does (lane B108, no longer a wait):

- Frames are admitted. `qip-peer-link` binds each authenticated certificate
  name to the one cell it may speak for (`cell=certificate-name@ip:port` in
  `QIP_PEER_MESH_PEERS`), so a peer's own frames pass `sender_is` and a frame
  naming any other cell is still refused.
- A node with a peer mesh under `QIP_TLS_MODE=cas` starts: the mesh is read by
  `qip_peer_link::PeerMesh` and joined to the identity CA Service issues.
- Two nodes that name each other no longer livelock in the TLS handshake:
  the client handshake is driven beside the listener.
- The front address is reserved in each node's subnet and put on its
  machine's nic0 by the node's instance template. It is kept across a
  replacement (`stateful_internal_ip`, RECREATE with no surge, so the node is
  down for the gap). There is no forwarding rule, which `gcp_placement`
  refuses, and no named per-instance configuration, which made a second
  machine. Off unless `front_address` is stated.

Release order. Each step is an owner act, in this order:

1. Apply the dev tfvars chain in the R12-SEC-9128 section above:
   `node-enable-newyork-1-protected.patch`,
   `wave1204-B82-R12-EXEC-5075-protected.patch`,
   `wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch`, in
   that order.
2. Apply the peer-mesh patch after them, with a person's review (decision
   33.337). It does not apply before them. qip-acceptance
   `the_peer_mesh_patch_applies_after_the_dev_chain_and_pairs_the_two_nodes`
   applies the four in this order on every run. It asserts that each node
   names the other alone, by cell id, at an address inside the other's subnet
   that equals the other's `front_address`. It also asserts that the module
   binds each cell to its certificate name.
3. Plan, read and apply dev (`infra.yml up`) with newyork-1 enabled. chicago-1
   is held and is not planned.
4. Release chicago-1's hold (`held = false`) only once newyork-1 has run and a
   shadow-period finding is committed (ADR 0035, decision 33.337). Then run
   the same plan, read and apply.
5. Measure the deployed pair's p99 one-way clock offset and write
   `clock_bound_ms` from it as a protected tfvars patch (decisions 33.336,
   33.353). Until then the binary's 5 ms default refuses a cross-region
   epoch. This is an owner measurement: no node serves its per-peer clock
   samples (`/health` serves `clocks_measured` only, `/metrics` the nearest
   peer's round trip only), so the bound is not read off the binary.
   Method, on both nodes over IAP SSH, every 15 s for 24 h after step 4:
   record `chronyc tracking`'s "System time" offset (the node's own error
   against its Google time source) and `qip_edge_peer_round_trip_ms` from
   `curl -s localhost:8080/metrics`. For each instant, the pair's
   disagreement is bounded by |offset newyork-1| + |offset chicago-1|, and
   the node joins an epoch while that plus half the round trip is within the
   bound. Take the p99 of |offset newyork-1| + |offset chicago-1| + half the
   round trip over the window, round it up to a whole
   millisecond, and keep it within 1..=1000 (the binary refuses anything
   else). Commit the samples beside the patch, so the figure can be checked.
6. Run `scripts/post-deploy/peer-mesh.sh` (PROJECT, ENVIRONMENT=dev,
   NODES="newyork-1:us-east4-a:10.67.0.10 chicago-1:us-central1-a:10.68.0.10").
   It fails on the first of these:
   - a group running other than one machine, or a machine not holding its
     front address;
   - a node with no peer_mesh body, with nothing sent, received or applied,
     or with any refusal;
   - no measured clock, or no positive `qip_edge_peer_round_trip_ms`;
   - plaintext to the peer's TLS port answered with anything but nothing or
     a TLS alert.

What the committed configuration cannot show, and why. The deployed node's
simulated venue holds no book: nothing in production seeds it (no caller of
`SimulatedGateway::seed_touch` or `tape::TapeDriver` outside tests). So the
node publishes no quote and authorises no leg, and no epoch is originated,
reserved or fired, whatever the clock bound. qip-edge-node
`on_the_committed_configuration_two_linked_nodes_exchange_and_measure_but_originate_no_epoch`
is the evidence. The check script prints `cycles_originated`, `reservations`,
`fires`, `declines`, `fills` and `unwinds` without judging them. They become
checks only once a market source seeds the simulated venue and step 5 has
written the bound.

The NCC hub stays unapplied (no cited monthly price, ADR 0710 d2, ADR 0711
d1-d3), so `l6-ncc-hubs-parked.patch` is not in this order and
`gcp_placement.rs` does not move.

--->8---

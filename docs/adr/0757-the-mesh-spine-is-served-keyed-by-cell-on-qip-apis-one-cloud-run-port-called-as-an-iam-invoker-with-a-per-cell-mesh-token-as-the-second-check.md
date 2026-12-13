# ADR 0757: The mesh spine is served keyed by cell on qip-api's one Cloud Run port, called as an IAM invoker, with a per-cell mesh token as the second check

- **Status**: Proposed 2026-12-13, for the owner
- **Date**: 2026-12-13
- **Rows**: R12-FABRIC-10077
- **Decision record it implements**: decision 33.343 in
  `docs/blueprint/owner-decisions-2026-12-10.md`. That decision amends 33.341
  and withdraws the qip-fabricd carrier clause of 33.14 and 33.176. This ADR
  edits no other ADR.

## Context

The 2026-12-12 callers refutation found that the spine's only sender could
not run where it is deployed. `MeshBackbone::open` in qip-api bound one
listener per configured cell, and a Cloud Run service publishes one port
(`infrastructure/gitops/envs/dev/api.yaml`). The cell was carried by the
address only because the mesh client replaces the URL's path with its own
route. Nothing authenticated the caller. Any process that could reach a
cell's port could poll that cell's inbox and acknowledge past grants the cell
never applied, or publish a state delta in another cell's name.

Two defects sat beside it:

- **A restarted centre forgot where its inbox stood.** `MeshInbox::new`
  starts at position 0, and a node's cursor only advances. So the node's old
  cursor discarded the new instance's first frames, halts included.
- **Two cursors shared one inbox.** The node's capital and policy downlinks
  each polled the cell's one inbox with a cursor of their own. A policy poll
  could acknowledge past a grant the capital half had not yet read.

The library half of 33.343 is on this branch, in commits `700227dc0`,
`4ed51fbad` and `b748b7852`:

- keyed lane paths (`qip_transport::mesh::lane_path`);
- the Cloud Run invoker link (`MeshSecurity::CloudRunInvoker`);
- ID tokens from the metadata server (`qip_storage::gcp::MetadataIdentityTokens`);
- the inbox position floor (`MeshInbox::with_floor`);
- release of capital on acknowledgement (`qip_mesh::spine::Release`);
- lane-bound delta acceptance (`delta_belongs_to`);
- one read of the inbox per tick (`qip_edge::mesh::SharedRead`);
- the run.app zone and the mesh-token secrets, both off.

The composition-root half changes `backend/crates/apps/*/src`. No agent edits
that in the tree (33.56, 33.333), so it is three patch files under
`docs/blueprint/lanes/`, named `wave1204-ORCH-R12-FABRIC-10077-*.patch`. The
record beside them, `wave1204-ORCH-R12-FABRIC-10077-patches.md`, says how each
was proven.

## Decision

### 1. One port, every lane keyed by cell

With `QIP_MESH_SERVE=keyed`, qip-api serves every cell named in
`QIP_MESH_CELLS` on its one HTTP server. Each cell's lane lives under
`/v1/mesh/cells/<cell>/`, with three routes: `publish`, `poll` and `health`.

- `QIP_MESH_CELLS` then takes bare cell names. A `cell=host:port` entry is
  refused under keyed serving, and a bare name is refused without it. There is
  no mixed form, so one variable cannot mean two deployments.
- The cell must match the node-id grammar. A path naming a cell that is not
  served answers 404 and reaches no inbox.
- The router takes the prefix ahead of `/api`. The prefix lies outside
  `/api/v1`, so the console gateway cannot name it.
- No per-cell listener is bound. The loopback capital feed stays, so no
  remote caller can publish into a capital inbox: a lane's `publish` route
  reaches its delta inbox only.
- Each inbox is opened with a position floor at the instance's start. A node's
  cursor from a previous instance therefore cannot discard the new instance's
  first frames.
- A capital grant leaves the spool only when the cell's own poll has
  acknowledged it, not when the loopback inbox took it. A grant still in the
  spool that reached a lane incarnation which is gone is sent again to the
  present one.

### 2. The node calls in as a Cloud Run invoker, from its own process

ADR 0112's row for a call into Cloud Run is an ID token from the metadata
server, with the service URL as audience, verified by Cloud Run's front end.
The node does exactly that, from the `qip-edge-node` process:

- TLS 1.3 through `rustls`, pinned to the roots in `QIP_GOOGLE_TLS_ROOTS_PATH`;
- an ID token for the peer's origin, sent in `x-serverless-authorization`;
- the cell's mesh token in `authorization` (decision 3 below).

Cloud Run's front end checks and strips the ID token. qip-api verifies no
Google token, so 33.341's objection to verifying RS256 in qip-api does not
arise.

**Why not through Envoy.** The execution node is given an Envoy egress proxy,
a systemd unit beside it (ADR 0024). Routing the centre through it was
considered and not chosen.

- The proxy's bootstrap is the closed list of third-party hosts the platform
  may reach (`infrastructure/egress/envoy.yaml`). Its plaintext loopback hop
  is admitted because the hop is not a network hop and the proxy enforces that
  list (ADR 0112, ADR 0024). The centre is not a vendor. Adding it would make
  the vendor allow-list the carrier of the control spine.
- The proxy would have to hold both credentials: mint the ID token and attach
  the cell's token. The node reads that token from tmpfs on every request, so
  that a rotated or removed token takes effect on the next request. In a
  sidecar, the read and the request it authorises would be in two processes.
  The rule that a failed read sends nothing would then rest on the sidecar's
  configuration, not on the code that sends the request.
- The node already makes this kind of call itself. It reaches Google
  endpoints directly over `rustls` with pinned roots (`qip-transport`'s CA
  Service client, ADR 0112's third row). The same client with an ID token is
  all the Cloud Run row needs.

### 3. The per-cell mesh token is the second check

IAM admits a node to the service and says nothing about which cell is
asking. Each cell therefore has its own mesh token, in the 33.331 pattern:

- it lives in Secret Manager as `qip-mesh-token-<node_id>-<environment>`;
- only that node's service account may read it (`modules/execution-node`
  refuses any other secret name);
- the execution node's startup script fetches it to tmpfs. That fetch line
  arrives with the release that points a node at the centre, not before;
- the node reads it through `QIP_MESH_TOKEN`'s `_FILE` form. Set directly in
  the environment, it is refused.

qip-api keeps only the token's SHA-256, one `<cell> <sha256>` line per served
cell, in the file named by `QIP_MESH_TOKEN_HASHES_FILE`. A served cell with no
line is refused at start, and so is a line for a cell that is not served. A
lane request is checked before any inbox is read:

- no token, or a token that matches no line, answers 401;
- another cell's token answers 403;
- on `publish`, a delta whose cell is not the lane's cell answers 403.

IAM does not replace the token, for 33.331's reason: these are two
independent checks. The up direction is now authenticated at the hop. It is
still not authenticated end to end.

Authority is unchanged. Each grant, policy payload, halt and hedge is
accepted only by the cell's own `verify_with`. No header and no path stands in
for a signature.

### 4. qip-api runs as exactly one instance while it serves the spine

A cell's lane is an inbox in one process's memory. A second instance would
split one cell's lane across two inboxes, and a node would see half of each.
The release that turns keyed serving on also sets the API's catalogue entry
to a minimum and a maximum of one, with that reason. Cloud Run can still
restart the one instance, and a revision rollout overlaps two. The position
floor and release on acknowledgement are what make that survivable.

### 5. Capital is recoverable, not durable, until a store is ruled

The capital spool sits on qip-api's own `KeyValueStore`, which is whatever
`QIP_STORAGE_TARGET` names. Dev runs `memory`. This ADR does not change the
storage target; its durability belongs to the rows that own it.

What this row owes is that losing an instance is recoverable:

- a grant is released only on acknowledgement. While the spool survives, an
  unacknowledged grant is sent again. When the instance and a `memory` spool
  are lost together, the grant is replanned on the next cycle;
- the cell trades inside the envelope it holds until that envelope expires,
  which is the fail-closed floor (ADR 0008).

ADR 0128 decision 2 treats the spool and the fabric as equivalent in what they
promise. That holds only on a durable target. On `memory` the promises differ,
ADR 0128's own reversal condition is met, and the row stays PARTIAL on
substance there until the owner names a durable mesh store.

### 6. The node-to-API path is not a VPC adjacency

The §46.1 adjacency list (`infrastructure/terraform/modules/trust-zones`,
`core_paths`) has no execution to application-identity entry. This path is
deliberately not added there. The node reaches qip-api through Google's front
end, on the restricted VIP its `google_apis` firewall rule already admits.
That is not a VPC route, and a zone rule for it would route nothing. The list
is not edited.

### 7. 33.341, amended: a custody halt is acknowledged on the cell's word

qip-api acknowledges a custody halt to the ledger only after that lane's
latest delta reports the cell halted, stamped after the halt's `issued_at`.
Until then the ledger keeps offering the halt, qip-api re-sends it each
cycle, and the cell refuses the replay at its barrier. Before this, a halt
counted as carried once the courier took it, and could be lost with an
instance.

### 8. Fail closed

- A plaintext (`http://`) centre is refused at start outside a local
  deployment, naming the deployment.
- An `https://` centre is refused at start without the roots file, or without
  a readable, well-formed token file.
- A failed read of either credential sends no request.
- A node the centre refuses keeps trading inside its envelope (ADR 0008).
- Only a Cloud Run link names its lane. A plaintext link presents no token,
  so a local node keeps the unkeyed routes an addressed centre answers.

## What it costs

- **qip-api becomes a stateful singleton.** Its catalogue contract says
  otherwise, and the release patch rewrites it.
- **Delivery follows `POST /cycle`.** Nothing in qip-api runs on a clock. If
  nobody cycles, policy expires and the cell grows more restrictive. Naming
  who drives the cycle is outside this row.
- **Three Google behaviours are not recorded in the tree:**
  - internal ingress accepting a same-project VM through Private Google
    Access;
  - `*.run.app` being served on the restricted VIP;
  - the run.app chain ending at a pinned GTS root.

  Release proof confirms each one, or this ruling falls.
- **A holder of cell A's token can still deny A's delivery** by acknowledging
  past it. It cannot forge authority.
- **The halt confirmation is coarse.** `CellStateDelta` carries only
  `halted: bool`, so a cell already halted for another reason confirms a
  custody halt early. A field naming the last applied halt would be a frame
  change, and needs its own rows.
- **A local keyed centre is unreachable from a plaintext node.** Local
  development uses addressed serving.

## What would make this wrong

- **Any of the three Google behaviours fails at release proof.** The node
  then has no route to the service, and 33.343 falls with it.
- **A second qip-api instance serves the spine** at the same time as the
  first, beyond a rollout's overlap. Lanes split, and the single-instance
  premise of decision 4 is gone.
- **The owner rules that capital must survive an instance loss without
  replanning.** Then the spool needs a durable target, decision 5 is replaced,
  and ADR 0128's equivalence must be argued again on that target.
- **Cloud Run stops stripping `x-serverless-authorization`, or stops passing
  `authorization` through to the container.** Either change breaks the
  two-header split. The second check would then need another carrier.
- **A consumer other than the cell needs a cell's lane.** The lane is
  point to point by construction, so that consumer's need is the argument
  ADR 0128 names for also producing control frames to a fabric stream, as a
  record.

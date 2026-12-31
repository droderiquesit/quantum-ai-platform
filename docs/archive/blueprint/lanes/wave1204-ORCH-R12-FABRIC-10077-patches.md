# R12-FABRIC-10077: the three composition-root patches (decision 33.343, items 11-13)

**Update 2026-12-18 (lane B130).** Item 14, the protected release patch, is
`wave1204-B130-R12-FABRIC-10077-keyed-spine-release-protected.patch`, applied after
these three patches and after the dev chain; `release_step_patches` applies it and
`a_committed_configuration_arms_the_spine_sender` reads the patched tree. The
token command is `scripts/mesh-token-generate.sh`, the release proof
`scripts/post-deploy/mesh-spine.sh`. The release steps are in
`wave1210-release-step.md` under R12-FABRIC-10077. Terraform was not run on it.

**Status 2026-12-13.** Three patch files, for a person to apply under 33.56
and 33.333, because each changes `backend/crates/apps/*/src` and no agent
edits that in the tree. Each was applied to a scratch worktree made from this
branch and proven there; nothing under `apps/*/src` changed on the branch.
The ADR they implement is ADR 0757 (Proposed, for the owner).

They set nothing in any deployment. `QIP_MESH_SERVE`,
`QIP_MESH_TOKEN_HASHES_FILE` and `QIP_MESH_TOKEN_FILE` stay unset everywhere
until the protected release patch (33.343 item 14: the manifest, catalogue
and startup-script changes), which is not here. Until then qip-api builds no
mesh and the node starts detached, as today. Nothing here creates or eases a
live-order path: the patches change how the mesh spine is addressed and
authenticated, and grants, policy, halts and hedges are still accepted only
by the cell's own `verify_with`.

## The patches, in the order they apply

| Patch | Item | What it changes |
|---|---|---|
| `wave1204-ORCH-R12-FABRIC-10077-keyed-mesh.patch` | 11 | qip-api `mesh.rs`, `web.rs`, `main.rs`, `tests/mesh.rs`; two `READ_BUT_NOT_SET` rows in `manifest_wiring.rs` |
| `wave1204-ORCH-R12-FABRIC-10077-custody-halt-ack.patch` | 12 | qip-api `halt_intake.rs`, `mesh.rs`, `routes.rs` (comment), `tests/mesh.rs` |
| `wave1204-ORCH-R12-FABRIC-10077-node-cloud-run-link.patch` | 13 | qip-edge-node `mesh.rs`, `main.rs`, `tests/mesh.rs`; one `READ_BUT_NOT_SET` row in `manifest_wiring.rs` |

They stack: the second and the third each apply on top of the one before. All
three are needed together for `manifest_wiring` to pass, because the first
adds the `THE_KEYED_SPINE_AWAITS_ITS_RELEASE` reason the third also cites.

- **keyed-mesh.** `QIP_MESH_SERVE=keyed` serves every cell named in
  `QIP_MESH_CELLS` (bare names, node-id grammar) on qip-api's one port under
  `/v1/mesh/cells/<cell>/{publish,poll,health}`, mounted in `Router::handle`
  ahead of `/api`. A mixed list is refused, and so is a bare name without the
  mode. `QIP_MESH_TOKEN_HASHES_FILE` holds one `<cell> <sha256>` line per
  served cell, parsed with the transport's identities grammar, and must name
  exactly the served cells. `MeshBackbone::open_keyed` binds no per-cell
  listener, floors each capital inbox at the open instant
  (`MeshInbox::with_floor`), keeps the loopback capital feed, and releases a
  grant from the spool only on the cell's acknowledgement.
  `MeshBackbone::keyed_handler` returns a `KeyedMesh` over cloned endpoints,
  so a poll never waits on the lock a `POST /cycle` holds. Before any inbox is
  read it checks, in order: the path names a served lane (404), the bearer
  token hashes to that cell's line (401, or 403 for another cell's token),
  and on publish every frame is that cell's delta (`delta_belongs_to`, 403).
- **custody-halt-ack.** `halt_intake::carry` acknowledges a custody halt only
  when `MeshBackbone::reports_halted_since` says that cell's latest drained
  delta reports it halted and is stamped after the halt's `issued_at`. Until
  then the halt is sent on every pass and counted `awaiting_confirmation`.
- **node-cloud-run-link.** `CentreLink::resolve` takes the `Deployment`: an
  `http://` centre is refused outside local, naming the deployment. An
  `https://` centre needs `QIP_GOOGLE_TLS_ROOTS_PATH` and a readable,
  well-formed `QIP_MESH_TOKEN_FILE`, and `QIP_MESH_TOKEN` set directly is
  refused. It builds `MeshSecurity::CloudRunInvoker` with
  `MetadataIdentityTokens` for the peer's origin, on the cell's lane.
  `poll_inbound` reads the inbox once per tick through `SharedRead`.

## Apply (person)

From the repository root, on the branch that carries this file:

```
L=docs/blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077
git apply --check $L-keyed-mesh.patch
git apply $L-keyed-mesh.patch
git apply --check $L-custody-halt-ack.patch
git apply $L-custody-halt-ack.patch
git apply --check $L-node-cloud-run-link.patch
git apply $L-node-cloud-run-link.patch
```

Then run the gates below in `backend/` before committing.

## How they were proven

The scratch worktree, made from this branch's head before this record was
committed (`f8891642b`, which is this record's parent):

```
git worktree add --detach <scratchpad>/scratch-10077p f8891642b
cd <scratchpad>/scratch-10077p
git apply <lanes>/wave1204-ORCH-R12-FABRIC-10077-keyed-mesh.patch
git apply <lanes>/wave1204-ORCH-R12-FABRIC-10077-custody-halt-ack.patch
git apply <lanes>/wave1204-ORCH-R12-FABRIC-10077-node-cloud-run-link.patch
```

All three applied with no rejected hunk. One test was then strengthened in
the scratch copy (the bare-names assertion in
`keyed_serving_refuses_addressed_entries_and_bare_names_without_it`, so that
its first mutation below can fire), and the three files committed here were
regenerated from the stacked trees with `git diff`. Applied in order to
`f8891642b` with `git apply --cached` on a fresh index, the committed files
produce tree `a81274747bb0`, the same tree as the scratch commit every result
below ran on. Toolchain 1.94.1, run in `backend/`.

```
cargo +1.94.1 fmt --all --check                                   exit 0
cargo +1.94.1 clippy -j 4 -p qip-api -p qip-edge-node --all-targets -- -D warnings
                                                                  exit 0, no warning
cargo +1.94.1 test -j 4 -p qip-api -p qip-edge-node --no-fail-fast
                                                                  exit 0, 85 test binaries,
                                                                  737 passed, 0 failed
  qip-api        src/lib.rs     test result: ok. 36 passed; 0 failed; 0 ignored
  qip-api        tests/mesh.rs  test result: ok. 38 passed; 0 failed; 0 ignored
  qip-edge-node  src/lib.rs     test result: ok. 45 passed; 0 failed; 0 ignored
  qip-edge-node  tests/mesh.rs  test result: ok. 13 passed; 0 failed; 0 ignored
cargo +1.94.1 test -j 4 -p qip-acceptance --no-fail-fast          exit 101, 277 test binaries,
                                                                  1962 passed, 2 failed
  manifest_wiring       test result: ok. 28 passed; 0 failed; 0 ignored
  spine_carrier         test result: ok. 3 passed; 0 failed; 0 ignored
  mesh_lane             test result: ok. 4 passed; 0 failed; 0 ignored
  api_boundary          test result: ok. 10 passed; 0 failed; 0 ignored
  paper_boundary        test result: ok. 5 passed; 0 failed; 0 ignored
  architecture          test result: ok. 59 passed; 0 failed; 0 ignored
  release_step_patches  test result: FAILED. 37 passed; 2 failed; 0 ignored
```

**The two acceptance failures are not these patches.** Both are in
`release_step_patches` and both name the same patch:
`wave1204-B79-R12-EXEC-5081-dev-mount-protected.patch applies neither forward
nor in reverse on the tree with the patches before it in the release order`.
That release patch appends a row after 0748 at the end of
`docs/adr/README.md`, with no context after it, so it applies only while the
0748 row is the index's last line. The ADR 0757 claim (`f8891642b`, the
scratch worktree's base) had added its row after 0748. The commit that
carries this record moves the 0757 row above 0725, so the 0748 row is last
again. On that tree, in the branch worktree:

```
cargo +1.94.1 test -j 4 -p qip-acceptance --no-fail-fast --test release_step_patches \
  --test documentation --test blueprint_rules --test architecture_memory_index
  release_step_patches        test result: ok. 39 passed; 0 failed; 0 ignored
  documentation               test result: ok. 28 passed; 0 failed; 0 ignored
  blueprint_rules             test result: ok. 3 passed; 0 failed; 0 ignored
  architecture_memory_index   test result: ok. 9 passed; 0 failed; 0 ignored
```

Not run: the workspace-wide `cargo test --workspace` and `cargo clippy
--workspace`. The patches touch only qip-api, qip-edge-node and one
acceptance suite, and those are the three run above.

## Mutations

Each new test was broken by a change to the implementation, run, seen to
fail for the stated reason, and the file restored byte for byte (`git diff`
empty against the scratch commit holding the applied patches) before the next.

| Test | Mutation | Failed with |
|---|---|---|
| `mesh::tests::keyed_serving_refuses_addressed_entries_and_bare_names_without_it` | `MeshServing::parse` serves bare names as keyed when the mode is unset | "the refusal does not say bare names need the keyed mode", the message naming the hash file instead |
| same | drop the address refusal from `KeyedMeshSettings::parse` | "the refusal does not say why", a grammar refusal of `tokyo-2=127.0.0.1:9102` |
| `mesh::tests::a_keyed_cell_without_its_own_token_hash_is_refused_at_parse` | drop the refusal of a served cell with no hash | "a served cell with no token hash was accepted" |
| `a_keyed_backbone_serves_every_cell_on_the_apis_one_server_and_binds_no_cell_listener` | `assemble` binds the cells listener for a keyed cell at 127.0.0.1:0 | "a keyed backbone bound a listener other than the loopback capital feeds" |
| `a_poll_with_another_cells_token_is_refused_and_acknowledges_nothing` | `KeyedMesh::handle` accepts any served cell's token on any lane | "tokyo-2's token was answered on london-1's lane", 200 |
| `the_lane_token_header_is_the_header_the_nodes_link_sends_the_token_in` | `LANE_TOKEN_HEADER` set to another header | "the centre reads the lane token from" `x-qip-mesh-token`, "and the node sends it in" `Authorization` |
| `a_keyed_publish_cannot_reach_a_capital_inbox` | drop the `delta_belongs_to` check | "a delta naming tokyo-2 was taken on london-1's lane", 200 |
| same | a lane's publish goes to the cell's capital endpoint | "a publish on a lane reached the cell's capital inbox", depths (0, 1) |
| `an_unknown_cell_path_answers_404_and_reaches_no_inbox` | an unserved cell falls back to the first lane | "/v1/mesh/cells/paris-3/poll was answered as a lane", 403 |
| `a_poll_is_answered_while_a_cycle_holds_the_backbone` | the router's lane arm takes the API's mesh lock first | `Error: Invalid("the poll waited on the backbone's lock")` after 5 s |
| `a_custody_halt_is_acknowledged_to_the_ledger_only_after_that_lanes_delta_reports_the_cell_halted` | `carry` acknowledges every halt `halt_cell` sent, as before 33.343 | "the courier taking the halt was taken as the cell having it", (1, 0) |
| same | `reports_halted_since` drops the stamped-after-issue condition | "a neighbour's halt, or this cell's halt from before the issue, confirmed it" |
| same | `reports_halted_since` reads any cell's standing | the same assertion, (1, 0) |
| `a_node_outside_local_refuses_a_plaintext_centre` | drop the `permits_plaintext_links` refusal | "a dev node accepted a plaintext centre" |
| `a_cloud_run_centre_needs_pinned_roots_and_the_cells_token_as_a_file` | drop the token-file read at resolve | "a mesh token file nobody can read was accepted" |
| same | drop the refusal of `QIP_MESH_TOKEN` set directly | "a mesh token in the environment was accepted" |
| `a_node_reaching_a_cloud_run_centre_builds_its_link_on_its_cells_lane` | `mesh_config` gives the Cloud Run link no lane | the transport's refusal "a Cloud Run invoker link presents a per-cell mesh token, and a token is bound to one lane" |
| `a_tick_reads_the_centres_inbox_once_for_capital_and_policy` | `poll_inbound` reads the inbox a second time | "a tick did not make exactly one read and one publish", 3 |
| `a_centre_that_refuses_the_nodes_identity_leaves_the_cell_trading_inside_its_envelope` | the mesh worker stops after a refused read | "the worker stopped handing reads across after the centre refused it: 1 reads" |

Nineteen mutations, each fired, each restored with `git diff` empty. The
existing test `custody_halts_pulled_from_the_ledger_reach_their_one_cell_and_only_the_carried_are_acknowledged`
was changed by the custody patch to expect no acknowledgement on the first
pass and exactly one after the cell's halted delta, and it passes in the run
above.

## Where these differ from the design text

- **Item 13 names `MeshSettings::from_env(deployment)`.** The patch keeps
  `MeshSettings::from_env` as it is and adds `CentreLink::resolve(settings,
  deployment, lookup)`, which `NodeConfig` calls straight after it. The
  refusal is the same and happens at the same point, before anything opens.
  The lookup is a parameter so the tests drive it without touching the
  process environment.
- **Item 13 says `mesh_config` always sets `with_lane(cell)`.** The patch sets
  it only on the Cloud Run link. A plaintext link presents no token, so a
  keyed centre would refuse its lane requests, and an addressed centre serves
  no keyed path. A local node therefore keeps the unkeyed routes. The
  transport refuses to build a Cloud Run link with no lane, so that link
  cannot lose it.
- **Item 11 says `open()` skips the cells listener.** The patch leaves
  `MeshBackbone::open` as the addressed form and adds `open_keyed` and
  `open_serving`, which `main` calls. That way the addressed form, and every
  test that drives it, is unchanged.
- **`manifest_wiring.rs` rows.** The patches add three `READ_BUT_NOT_SET`
  rows: `QIP_MESH_SERVE` and `QIP_MESH_TOKEN_HASHES_FILE` for qip-api, and
  `QIP_MESH_TOKEN` for qip-edge-node. The suite refuses a binary that reads
  a variable no manifest sets and no row explains. These rows are not item
  14: they amend no existing test and set nothing.

## What this does not prove

- No real Cloud Run front end, metadata server or run.app certificate chain
  was reached. The three Google behaviours ADR 0757 names are confirmed only
  by release proof.
- The release patch (item 14) is not in these three files; it is lane B130's
  patch named above, which sets these variables, makes qip-api a singleton and
  mounts the hash file.
- The halt confirmation is coarse. `CellStateDelta` carries only
  `halted: bool`, so a cell already halted for another reason, and reporting
  after the issue, confirms a custody halt early (ADR 0757, "What it costs").

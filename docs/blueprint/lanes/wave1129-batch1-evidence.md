# Wave 1129, batch 1: build evidence

Rows decided on 2026-11-29 (docs/blueprint/owner-decisions-2026-11-29.md,
decisions 11 to 14), built on branch `wave1129-batch1` from `main` at
`93202c2`. Each row below names what was built, its deployed caller, its
tests, each mutation and whether it fired, and what was not run. Register
status is not edited here; the orchestrator regrades after two readers.

Every mutation below was made on a copy-backed file, the named test was run
and its failing line quoted, the file was restored from the copy, `cmp`
reported it identical, and the test was run green again.

## R12-ASSET-4065 (asset brain boundary)

Built: `the_asset_brain_reaches_no_crate_that_performs_execution_mechanics`
in `backend/crates/tests/qip-acceptance/tests/brain_closure.rs`. It walks the
production manifest graph from each of the Asset Brain's crates
(`qip-portfolio-engine`, `qip-lifecycle`, read from the file's own `brains()`
table) and asserts that neither reaches `qip-execution-engine`,
`qip-brokers`, `qip-edge` or `qip-edge-node`. Premises asserted first: each
mechanics crate is a member the walk found, and each root reaches more than
itself. `architecture.rs` is untouched.

Deployed caller: none is needed. The check is a property of the manifests
every composition root links, read by the acceptance suite.

Mutations:
- `qip-execution-engine.workspace = true` added to qip-portfolio-engine's
  `[dependencies]`: fired, "the Asset Brain's qip-portfolio-engine reaches
  execution mechanics {"qip-execution-engine"}".
- `qip-brokers.workspace = true` added to qip-lifecycle's `[dependencies]`:
  fired, "the Asset Brain's qip-lifecycle reaches execution mechanics
  {"qip-brokers", "qip-execution-engine"}".

Test result: `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured;
0 filtered out` (brain_closure, before row 4 added its eleventh test).

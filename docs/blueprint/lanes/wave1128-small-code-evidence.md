# Wave 1128, small code rows — evidence

Branch `wave1128-small-code`, from `main` at `5cfecf9`. Each row records what was
built, the deployed caller, the tests and their mutations, the `test result:` lines
read, and what remains. Register status is not edited here; the orchestrator regrades.

Toolchain `cargo +1.94.1`, with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_TEST_DEBUG=0`.

## R12-QUANT-4044 — a distinct count of quantum-citation refusals

**Built.**
- `CausalGraph` (`qip-world-model/src/causal.rs`) keeps a monotone
  `quantum_citations_refused` count beside its bounded `refused` history. It is
  exposed as `CausalGraph::quantum_citations_refused`. A new
  `CausalGraph::refuse_quantum_citation` records the refusal in both. `add`
  goes through it.
- `WorldModel::claim_causal` (`world.rs`) now refuses a quantum citation
  through the graph, before `validate`. Until now its refusal never reached
  `CausalGraph::refused`.
- The kernel's temporal-precedence pass (`platform.rs`,
  `discover_temporal_precedence`) counts a quantum-citation refusal in
  `TemporalPrecedenceReport::quantum_citations_refused`, which is separate
  from `refused` (malformed edges). The stage detail names it separately.
- `stage_understand` publishes the graph's count every cycle as
  `qip_causal_quantum_citations_refused` (`names::CAUSAL_QUANTUM_CITATIONS_REFUSED`,
  described in the kernel's metric catalogue), zero included.

**Deployed caller.** `stage_understand` runs on every cycle under
`PlatformConfig::default`, and the cycle runs in `qip-api`, `qip-fastbrain` and
`qip-deepbrain`.

**Tests.**
- `qip-kernel/tests/quantum_citation_count.rs::a_causal_claim_citing_a_quantum_result_is_counted_apart_from_a_malformed_one`:
  - premise: the gauge reads 0 after a cycle;
  - a blank-cause claim is refused and does not move the count;
  - a claim citing `SolverResult::evidence_id()` of a `SolverKind::Quantum`
    result is refused;
  - after the next cycle the gauge reads exactly 1.
- `qip-world-model/tests/quantum_causal_refusal.rs::every_quantum_citation_refused_by_any_insertion_path_is_counted_past_the_history_bound`:
  - a blank-ended claim is not counted;
  - 67 quantum citations through `claim_causal` count 67, while `refused`
    stays bounded at 64.

**Mutations**, each restored with `cmp`:
- M1: delete `self.causal.refuse_quantum_citation(&edge)?;` from
  `claim_causal`. Two tests fail:
  - world-model, `quantum_causal_refusal.rs:338`, `left: 0 right: 67`;
  - kernel, `quantum_citation_count.rs:124`, `left: Some(0.0) right: Some(1.0)`.
- M2: delete the increment in `record_refusal`. World-model fails at `:338`,
  `left: 0 right: 67`.
- M3: delete the gauge write in `stage_understand`. Kernel fails at `:101`,
  `left: None right: Some(0.0)`.

**Gates.**
- `cargo fmt --all --check`: clean.
- `cargo clippy -p qip-world-model -p qip-observability -p qip-kernel --all-targets -- -D warnings`:
  `Finished`, no warnings.
- Full suites, `--no-fail-fast`, every binary `test result: ok`:

  | Crate | Passed | Binaries | Failed |
  |---|---|---|---|
  | `qip-world-model` | 333 | 27 | 0 |
  | `qip-observability` | 74 | 10 | 0 |
  | `qip-kernel` | 1436 | 93 | 0 |

- Targeted runs:
  - `quantum_citation_count`: `test result: ok. 1 passed; 0 failed`;
  - `quantum_causal_refusal`: `test result: ok. 7 passed; 0 failed`.

**Remains.**
- No production path cites a quantum result as causal evidence. The temporal
  precedence pass builds its edges from Granger tests, so on committed
  configuration the count reads 0, and the refusal has fired only in tests.
  The kernel-pass branch that routes a refusal into
  `quantum_citations_refused` has no test, for the same reason: no input
  reaches it.
- Closing this needs a quantum branch-selection producer. That is not a code
  gap this row can fill without inventing one.

## R12-DATA-7021 — canaries that find the payload however it is serialised

Owner ruling 2026-10-31, decision 14 (IMPLEMENT): "The journal canary must find the raw
payload however it is serialised, and the entitlement mutation is credited to the storage
tests that already kill it."

**Built** (test-only; strengthens, weakens nothing). In
`qip-acceptance/tests/data_infrastructure_guards.rs`, every `contains(CANARY)` in the two
canary tests becomes `retains(text, CANARY)`. That covers the platform event log, each
journal key, each knowledge-pack and tick-lake blob, the ingestion log and the platform log
of the REST, narrative and alternative-data test.

`retains` decodes and searches:
- the text itself;
- the text with JSON string escapes undone, `\uXXXX` included;
- every run of decimal bytes (serde `Vec<u8>`, `{:?}` of one);
- every hex run, at both nibble alignments and either case;
- every base64 run, standard or URL-safe, at all four alignments.

It handles one level of encoding.

**Tests.**
- New: `the_retention_detector_finds_a_canary_however_a_store_serialised_it`.
  - Each of 16 serialisations is found, and each non-text form is first asserted
    not to hold the canary as text.
  - A URL-safe case runs on a canary whose span encodes to `-` and `_`. The
    premise asserts both appear.
  - A canary-free control, encoded four ways, is not found.
- Strengthened: `a_canary_in_a_fetched_body_is_found_in_no_durable_store_after_a_poll_through_the_platform`
  and `a_canary_in_a_rest_narrative_or_alternative_body_is_found_in_no_durable_store_after_a_poll_through_the_platform`.

**Mutations of production.** Each was run against the old test (`HEAD`) and the new one,
then restored with `cmp`.
- MJ: in `connector/runtime.rs`, after the digest takes its cursor, set
  `self.cursor.position = CursorPosition::Token { token: hex(body) }`. That journals the
  whole served body, hex-encoded, in the checkpoint.
  - Old test: `test result: ok. 1 passed`. The mutation survives.
  - New test: fails at `:615`, `the journal key ingestion-stream/nws-station-observations/journal retained the body`.
- ME: in `connector/digest.rs`, build `locator` as `format!("{locator}{:?}", body)`. That
  puts the body, as a byte list, in the reference the platform journals.
  - Old test: `test result: ok. 2 passed`. The mutation survives.
  - New test: fails at `:606`, `the event log retained the fetched body`.

**Mutations of the detector.** Each was restored with `cmp`, and each fails the new
detector test:

| Mutation | Fails with |
|---|---|
| D1: drop the JSON-unescape view | `missed the canary stored as JSON \u escapes` |
| D2: drop the decimal-byte view | `… as JSON byte array` |
| D3: hex at one alignment | `… as hex after one nibble` |
| D4: base64 at one alignment | `… as base64 glued after one character` |
| D5: drop the URL-safe alphabet | `… as url-safe base64` |

The first draft of the detector test let D4 and D5 survive. The glued-prefix cases and the
wide canary were added to kill them.

**Gates.**
- `cargo fmt --all --check`: clean.
- `cargo clippy -p qip-acceptance --all-targets -- -D warnings`: clean.
- `cargo test -p qip-acceptance --test data_infrastructure_guards`:
  `test result: ok. 10 passed; 0 failed`.
- The whole acceptance crate: see the R12-GCP-8106 section (one run covers the branch).

**Remains.**
- The gap's clause (1): no committed environment enables a connector, so the retention
  rules never meet an external body in a deployment. That needs
  `infrastructure/environments/**`, a protected path, and an owner's decision to enable a
  connector. It is not built here.
- Per the ruling, the entitlement mutation is credited to the storage tests that already
  kill it. Nothing is added for it.

Whole `qip-acceptance` crate after rows 1–2 (`cargo test -p qip-acceptance --no-fail-fast`):
259 binaries, 1782 passed, 0 failed, every binary `test result: ok`. That run ran while a
`frontend/node_modules` from the portal build was present, which the walkers scan. It was
deleted before the rerun below, and the rerun is the one that counts.

## R12-GCP-8106 — the central policy envelope comes from `assemble`

**Built.**
- `qip-deepbrain/src/assembly.rs` gains `central_config(horizons)` (the kernel defaults
  with the deployment's §23.4 horizon policy overlaid) and `Inputs::central_horizons`.
- `assemble` applies `with_central(central_config(..))`, replacing any central plane the
  caller set.
- `main.rs` now only reads and parses `QIP_CENTRAL_HORIZONS_PATH` and hands the policy in.
  Its inline `CentralConfig` build and `.with_central(central)` are gone.
- The pinned seam text `contract_rule.rs` checks is unchanged.

**Deployed caller.** `qip-deepbrain` `main` → `assembly::assemble`.

**Test.** `tests/assembly.rs::the_assembled_node_runs_under_the_central_policy_envelope_main_read`:
- Premise: with no policy the assembled plane holds none, and `arm_horizon_gate` is `None`.
- With a policy, and a caller-set 1 s `envelope_validity`, the assembled plane holds:
  - that policy;
  - the default validity, budgets and drawdown;
  - and its gate arms.

**Mutations**, each restored with `cmp`:
- M1: drop the `with_central` overlay → `assembly.rs:190` `left: None`.
- M2: `central_config` ignores the horizons → same.

`assembly` and `contract_rule`: `test result: ok. 3 passed; 0 failed` each.

**Remains.** The stress half was already proven by
`the_assembled_node_stresses_the_book_it_holds`. The verification method is "plan"
(placement): ADR 0114 Amendment 1 places it on Cloud Run, and no deployment was run.

## R12-OBS-1172 — deployment verification

**Found already built.**
- `GET /release/:plane` in `qip-api` `routes.rs` calls `Platform::release_standing` →
  `release_decision`.
- The OpenAPI document is generated from `ROUTES`.
- Kargo's `infrastructure/gitops/kargo/base/releasetask.yaml` asks it before promotion
  (ADR 0504).
- `tests/release_routes.rs` already refuses a release while the budget is spent:
  `a_spent_budget_refuses_its_own_planes_release_and_no_other_planes`,
  `a_spent_kernel_budget_refuses_the_kernel_release_and_leaves_edge_proceeding`.
- The gap's "make deploy.yml ask it" is served by Kargo's promotion step, not by
  `deploy.yml` (a protected path, not edited).

**Built.** The missing portal mirror: a `release` row in
`frontend/portal/src/lib/api/endpoints.ts`.

**Test.** `release_routes.rs::the_release_route_is_mirrored_in_the_console_table_and_the_openapi_document`:
the delimited row (path, method, role `monitor`) appears exactly once, and the OpenAPI
document has `paths["/api/v1/release/{plane}"].get`.

**Mutations**, each restored with `cmp`; each fails `:202` `endpoints.ts does not mirror
GET /release/:plane at role monitor exactly once`:
- M1: role `viewer`.
- M2: delete the row.

`release_routes`: `test result: ok. 6 passed; 0 failed`.

**Frontend gates.**
- `npm run lint` passed.
- `npm run build` compiled (`✓ Compiled successfully`, `Finished TypeScript`, 78/78 static
  pages), then exited 1 with Next.js's `SecurityFatalError` on a published advisory against
  the pinned Next.js version. That gate fails regardless of this change; clearing it needs a
  dependency upgrade outside this lane. **Build: not passing.**
- Playwright did not run.

## R12-OBS-9162 — mismatch age survives a restart

**Built.**
- `qip-ledgerd` `store.rs`: `Park.parked_at: Option<Timestamp>` (`serde(default)`, so old
  rows read `None`) is stamped by the store's clock on a new park and kept when a park
  deepens.
- `record_mismatch_age` ages a recorded park from `parked_at`. A legacy row is aged from
  first sight, as before.
- The store's clock is the `EngineConfig`'s: a new `EngineConfig::clock` getter in
  `qip-storage`.
- `LedgerStore::with_backend_on` takes a clock. `lib.rs` passes the process clock to the
  Spanner path too.

**Deployed caller.** `qip-ledgerd` `main` → `lib.rs::open_store`, both backends.

**Test.** `tests/store.rs::a_park_inherited_across_a_restart_is_aged_from_when_it_was_parked`.
On a `ManualClock`:
1. A live fill parks `cell-a`. Its row carries `parked_at == start`, and the gauge is under
   1 s.
2. 300 s later an integrity break deepens the park; `parked_at` is unchanged.
3. 600 s after the park a new process opens the ledger. The gauge reads 600 s (±1).

**Mutations**, each restored with `cmp`:

| Mutation | Fails at |
|---|---|
| M1: a new park stamped `None` | `:2130` `the park's row carries the instant it was parked` |
| M2: a recorded park aged from first sight | `:2169` `the inherited park reads 0.000002118s old; it was parked 600s ago` |
| M3: a deepened park restamped | `:2152` `a deepened park keeps the instant it was first parked` |

M3 survived the first version of the test; the deepening step was added for it.

**Remains**, from the row's gap:
- Ingestion is unproven: no deployed ledger, no OTLP drain, `workload_metrics_exist` false.
  That needs a deployment.
- The deep brain's critical-path catalogue is held at eight by a test, which is not changed
  here.

## R12-RISK-4095 — book gamma and vega as exposure findings

**Built.**
- `qip-risk` `market_exposure.rs`: `Exposure::Gamma` (`"gamma"`) and `Exposure::Vega`
  (`"vega"`).
- `qip-kernel` `hedge.rs::market_exposure_findings` takes `RiskState::book_convexity()` and
  records two more rows:
  - gamma: absolute book gamma, the `MaxBookGamma` figure;
  - vega: absolute vega over equity, the `MaxBookVega` figure;
  - both `unbounded`, since no owner stated a bound;
  - both `unmeasured`, naming the instrument, when one lacks Greeks.
- `discover_risk` passes the state's convexity.

**Deployed caller.** `discover_risk` runs every cycle on `PlatformConfig::default`, and
writes `CycleReport::risk_discovery`, which is sealed on the journal entry.

**Tests.**
- `hedge.rs::tests::the_gamma_and_vega_rows_measure_the_books_convexity_and_refuse_an_unpriced_one`:
  - gamma −42 → 42;
  - vega −1500 over 100 000 → 0.015;
  - `Err` → `unmeasured`, naming `OPT-NO-GREEKS`.
- `tests/market_exposure.rs::a_cycle_records_the_books_gamma_and_vega_as_findings_measured_on_a_linear_book`:
  a cycle on a held linear book reports both at `Some(0.0)`, `unbounded`.
- The sealing test's premise count moves from 2 to 4 rows. That is a count of what is
  reported, not a weakened check.

**Mutations**, each restored with `cmp`:

| Mutation | Fails with |
|---|---|
| M1: gamma signed | `assess` refuses `-42`, `left: None` |
| M2: vega not over equity | `left: Some(1500.0)` |
| M3: drop both rows | `no gamma row`, and the cycle test's `the cycle reported no gamma finding` |
| M4: the kernel passes `Err` | `:262` `left: None` |

**Paper boundary intact**, all three layers untouched:
- the `variables.tf` refusal of the three live levels;
- `AutonomyLevel::deployable` in the three central roots;
- the paper-only `Cell` constructor and `Determinism::Required`.

This adds a recorded finding and no limit, and changes no limit set.

**Remains.**
- The committed catalogue holds no option, so on committed configuration both figures are
  0 (measured).
- Basis and gap were already rows.
- Theta, rho, vanna and vomma are still not aggregated.

## R12-RES-7099 — STOPPED

Carrying the custody reading in `PassMarker::readings` adds a field to a body the
`event_fabric_schema_lock` acceptance suite locks against `qip-events/schemas.lock.json`
(ADR 0100 §5). That is a wire-contract change needing its own record. It would also be
vacuous: no committed node arms `with_custody_statements`, and the simulated venue emits no
custody statement (the gap's producer clause). Not built.

## R12-EXPAND-6052 — STOPPED, not started

Journaling `ResearchRound.lanes` needs a new event-log record kind written from the
research loop, with replay semantics. Making the deque accept only a Reflex lane by type is
a restructure of `research.rs`'s compile seam. Neither was attempted in this session.

## R12-ASSET-3018 — STOPPED, not started

Its gap records it blocked on R12-CAPITAL-3020's kernel feed (BookView and RiskView as
Upstreams) and on a desk facility for commitments and capital calls. No `Platform::private_stage`
exists. A Private Markets agent in the production organisation is new agent work beyond
this lane.

## Gates for rows 3, 4, 5 and 7 (tree at `7bda3c1`)

- `cargo fmt --all --check`: clean.
- `cargo clippy -p qip-deepbrain -p qip-api -p qip-ledgerd -p qip-storage -p qip-risk -p qip-kernel --all-targets -- -D warnings`:
  clean.
- `cargo test --no-fail-fast`, every binary `test result: ok`, 0 failed:

  | Crate | Passed | Binaries |
  |---|---|---|
  | `qip-risk` | 208 | 9 |
  | `qip-storage` | 212 | 22 |
  | `qip-ledgerd` | 80 | 10 |
  | `qip-api` | 296 | 23 |
  | `qip-deepbrain` | 497 | 32 |
  | `qip-kernel` | 1438 | 93 |
  | `qip-fastbrain` | 107 | 10 (`tests/tape.rs` included) |
  | `qip-web` | 37 | 4 |
  | `qip-cli` | 120 | 22 |
  | `qip-acceptance` | 1782 | 259 |

  The `qip-acceptance` run is on a tree with no `node_modules`.
- `./scripts/check-secrets.sh` and `./scripts/check-dependencies.sh`: quoted in the commit.

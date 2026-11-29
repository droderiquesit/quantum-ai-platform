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

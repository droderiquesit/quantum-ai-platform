# R12-WORLD-3036, wave 1128: evidence

The code landed in `47028bb`, which was committed unverified while the gates
ran. This note records what was then run on that tree, unchanged, on
2026-11-28. It is a record of one run, not a figure to quote forward.

## Gates

| Gate | Result |
|---|---|
| `cargo +1.94.1 fmt --all --check` | clean |
| `cargo +1.94.1 clippy --workspace --all-targets -- -D warnings` | exit 0, `Finished` |
| `cargo +1.94.1 test -p qip-kernel --no-fail-fast` | 1437 passed, 0 failed |
| `cargo +1.94.1 test -p qip-api --no-fail-fast` | 295 passed, 0 failed |
| `cargo +1.94.1 test -p qip-fastbrain --no-fail-fast` | 107 passed, 0 failed |
| `cargo +1.94.1 test -p qip-deepbrain --no-fail-fast` | 496 passed, 0 failed |
| `cargo +1.94.1 test -p qip-cli --no-fail-fast` | 120 passed, 0 failed |
| `cargo +1.94.1 test -p qip-web --no-fail-fast` | 37 passed, 0 failed |
| `cargo +1.94.1 test -p qip-learning-engine --no-fail-fast` | 97 passed, 0 failed |
| `cargo +1.94.1 test -p qip-acceptance --no-fail-fast` | 1781 passed, 0 failed |
| `./scripts/check-secrets.sh` | nothing found |
| `./scripts/check-dependencies.sh` | 42 third-party package(s), all permitted |

The `test result:` lines read for the named suites:

- `qip-fastbrain` `tests/tape.rs`: `test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 376.45s`
- `qip-kernel` `tests/self_model.rs`: `test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.94s`
- `qip-api` `tests/self_model_routes.rs`: `test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s`
- `qip-learning-engine` `tests/self_model.rs`: `test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`
- `qip-acceptance` `tests/vertical_slice_decide.rs`: `test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.97s`

## Mutations

Each mutation was applied to a copy-backed production file and the named
test was run. The file was then restored from the copy, and `cmp` reported it
identical every time.

| Mutation | Test | Failing line |
|---|---|---|
| `BLIND_SPOT_DISCOUNT` 0.5 to 1.0 | `a_component_graded_in_one_sector_is_blind_in_another_on_the_committed_universe` | `no applied weight after equity-analyst (blind spot: ...)` (the line read `ungraded, full weight`) |
| the per-instrument refusal in `synthesise` disabled | `an_instrument_whose_bars_stopped_is_outside_the_boundary_on_the_committed_universe` | `REASON did not refuse the MRDN thesis` |
| the same | `an_input_whose_bars_stopped_is_a_stale_area_and_reason_forms_no_thesis_on_it` | `a thesis was formed on a stale input` |
| `observe_served_boundary` adds every universe instrument | `an_instrument_whose_bars_stopped_is_outside_the_boundary_on_the_committed_universe` | `the boundary is not exactly the five instruments served fresh bars` |
| prior share inverted to `n / (PSEUDO_COUNTS + n)` | `the_uncertainty_reading_states_the_prior_share_and_the_minimum_sample_of_each_grade` | `assertion left == right failed` |
| the same | `grading_a_thesis_moves_the_uncertainty_reading_and_the_journal_replays_it` | `one resolved thesis against four pseudo-counts is four fifths prior: ... prior_share: 0.2` |
| the same | `the_minimum_sample_the_body_states_is_the_count_at_which_the_engine_starts_reporting` | `"prior_share":"0.2"` against `0.8` |
| `journal_cycle` writes `self_model: None` | `grading_a_thesis_moves_the_uncertainty_reading_and_the_journal_replays_it` | `the journal does not replay the detector's reading` |
| `change_to` names every row | the same | `an unchanged reading was journaled again` |
| `instrument_boundary_of` reads an omitted instrument as inside | `the_instrument_boundary_is_undeclared_until_read_and_outside_for_an_instrument_it_omits` | `assertion left == right failed` |

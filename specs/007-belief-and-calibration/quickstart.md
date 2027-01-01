# Quickstart: proving Belief and Calibration

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-belief -p qip-evidence -p qip-agency` passes.
2. `cargo test -p qip-acceptance --test belief_journeys` runs: a source retracted and every dependent flagged, a year of forecasts scored, a model's invention refused as support, and a placebo that turns an effect into unknown.
Expected: the output prints the time to the last dependent and the calibration table with counts.

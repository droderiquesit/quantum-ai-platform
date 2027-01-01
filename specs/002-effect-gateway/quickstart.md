# Quickstart: proving Effect Gateway

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-effects` passes, including the stop-at-every-step harness.
2. `cargo test -p qip-acceptance --test effect_journeys` runs: a warranted message draft, a refusal for each invalid warrant, a lost answer settled by lookup, a halt between check and consumption.
3. `python3 -m unittest scripts.eng.tests.test_edges` covers a deployment with a warrant and the return to the previous version.
4. Run the absence probe against the synthetic environment with each of the five planted findings. Each must be found, and the clean environment must pass.
Expected: one call at the stand-in provider for each accepted warrant, no call for any refusal.

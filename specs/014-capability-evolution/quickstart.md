# Quickstart: proving Capability Evolution

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-improvement` passes.
2. `cargo test -p qip-acceptance --test evolution_journeys` takes a synthetic candidate through each stage, tries every forbidden shortcut, plants a bad canary and shows the return.
3. `cargo test -p qip-acceptance --test structure_rules` shows each rule pass on the code and fail on its planted violation.
Expected: a lower bound of 1.97 points and $983 a month for the published example.

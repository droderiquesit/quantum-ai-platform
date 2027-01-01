# Quickstart: proving Fast Paths and Compiled Knowledge

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-orderbook -p qip-strategy -p qip-training -p qip-execution-engine` passes.
2. `cargo test -p qip-acceptance --test fast_path_journeys` replays a day with gaps, an out-of-range input, an expired pack and all slow services removed.
Expected: identical books on both replays, and identical decisions with and without the slow services.

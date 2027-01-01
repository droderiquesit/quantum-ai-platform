# Quickstart: proving Investment Research on Paper

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-lifecycle -p qip-simulation-engine -p qip-private-markets` passes.
2. `cargo test -p qip-acceptance --test investment_journeys` runs: a strategy registered, tested, judged "not established" after 200 trials, and followed on paper through a split; a planted leak caught; a fund program rebuilt with its stress.
3. `cargo test -p qip-acceptance --test paper_boundary` passes unchanged.
Expected: every result in the output carries the word "paper".

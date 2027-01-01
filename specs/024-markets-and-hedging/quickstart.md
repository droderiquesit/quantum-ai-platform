# Quickstart: proving Markets, Hedging and Goods

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-prediction -p qip-risk -p qip-financial -p qip-portfolio-engine` passes.
2. `cargo test -p qip-acceptance --test market_journeys` settles 50 contracts, adds one risk from three places and values one lot.
Expected: unclear contracts have no value, the risk appears once, the lot matches the example in §60.6: $720 on $5,600.

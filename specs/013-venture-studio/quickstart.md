# Quickstart: proving Venture Studio

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-venture` passes.
2. `cargo test -p qip-acceptance --test venture_journeys` runs a synthetic venture from problem to pilot, lets every monthly check pass while the cash limit is crossed, and shows the stop and zero spending the next day.
Expected: contribution of $204.18, payback of 7.1 months, and a lowest cash point of $117,691 in month 22.

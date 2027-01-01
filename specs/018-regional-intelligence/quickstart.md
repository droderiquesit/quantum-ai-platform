# Quickstart: proving Regional and Local Intelligence

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-edge -p qip-capital -p qip-peer -p qip-sequencing` passes.
2. `cargo test -p qip-acceptance --test regional_journeys` runs 24 simulated hours without the centre, a return, a lost region and two copies.
Expected: limits step down when written, and the total of reservations never passes the limit.

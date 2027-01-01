# Quickstart: proving Opportunity and Allocation

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-opportunity-engine -p qip-capital -p qip-money-engine -p qip-cost-router` passes.
2. `cargo test -p qip-acceptance --test allocation_journeys` runs: six candidates entered and ranked, the published allocation rebuilt, a missing setting refused, and a month of bills attributed.
Expected: net value $978,500 for the best plan, 36 feasible plans of 64, and the share of cost with an owner.

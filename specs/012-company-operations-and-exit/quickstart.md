# Quickstart: proving Company Operations and Exit

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-companies -p qip-money-engine -p qip-private-markets` passes.
2. `cargo test -p qip-acceptance --test company_journeys` runs: two companies that cannot see each other, a group report with a planted difference and a late pack, a saving that becomes verified in its second month, and a distribution refused.
Expected: the published add-on and sale figures, and one alarm for each attempt to cross the wall.

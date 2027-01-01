# Quickstart: proving Company Acquisition

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-private-markets -p qip-deals -p qip-cli` passes.
2. `cargo test -p qip-acceptance --test acquisition_journeys` runs the synthetic deal from listing to brief: merged listings, a planted contradiction, earnings, three ceilings, stresses, a party with a possible match, and a refused offer.
Expected: accepted earnings of $1,633,000, ceilings of $7,025,009, $6,986,185 and $8,987,307, and no structure at the asking price.

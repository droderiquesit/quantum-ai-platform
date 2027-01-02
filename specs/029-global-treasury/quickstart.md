# Quickstart: proving Capital Manager and Global Treasury

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-capital-fabric -p qip-treasury` passes.
2. `cargo test -p qip-acceptance --test treasury_year` plays the made-up year and `WE-50`.
3. `cargo test -p qip-acceptance --test forms_treasury` checks the contract.
4. `cargo test -p qip-acceptance --test treasury_flow` replays `WE-51`.
5. `npx playwright test tests/treasury-world.spec.ts` opens the page on a desk and a phone.
Expected: $1,080.00, $298.00, $83.00 and $27.50 for the four roads, the turning point on day 16, no late need that was known in time, and no total that changes without a reason.

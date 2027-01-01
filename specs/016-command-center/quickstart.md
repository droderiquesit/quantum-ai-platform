# Quickstart: proving Command Center

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. In `frontend/portal`, `npm run lint` and `npm run build` pass.
2. `npx playwright test tests/home.spec.ts tests/ask.spec.ts tests/brake.spec.ts --trace off` passes at phone size, with text at 200% and offline.
3. `cargo test -p qip-api home requests notices` and `cargo test -p qip-narrator` pass.
Expected: a calm day shows that nothing is needed, and PAPER TRADING is visible in every picture.

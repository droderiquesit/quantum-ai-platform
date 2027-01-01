# Quickstart: proving Financial Operating System

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `npm run lint` and `npm run build` in `frontend/portal` pass.
2. `npx playwright test tests/shell.spec.ts tests/objects.spec.ts tests/states.spec.ts` in `frontend/portal`.
3. `cargo test -p qip-api` passes.
Expected: workspaces return after a restart, twenty objects are reached by keyboard, all eight states are drawn for each moved view, and no page is without an end.

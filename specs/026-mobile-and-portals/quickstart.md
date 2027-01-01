# Quickstart: proving Phone, Tablet and Outside Portals

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `npm run lint` and `npm run build` in `frontend/portal` and `frontend/rooms` pass.
2. `npx playwright test tests/phone.spec.ts` in `frontend/portal` runs five journeys at two phone sizes, in flight mode and with a weak network.
3. `npx playwright test` in `frontend/rooms` tries to reach the core.
Expected: nothing approves offline or from a notice, a stop that is not confirmed says so, and no portal reaches the core. Delivery and keys need real phones and are reported as not run until then.

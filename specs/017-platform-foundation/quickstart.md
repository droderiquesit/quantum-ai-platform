# Quickstart: proving Platform Foundation

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-workflow -p qip-accounts -p qip-events -p qip-observability` passes.
2. `cargo test -p qip-acceptance --test platform_journeys` kills a synthetic purchase workflow at each step, follows one request by its identifier, and silences telemetry.
3. In `infrastructure/terraform`, `terraform fmt -check -recursive` and `terraform validate` pass. No plan is applied.
Expected: the same records after every kill, and one refusal for each planted mistake.

# Quickstart: proving Environments and Independent Execution Control

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-risk-engine -p qip-execution-engine -p qip-brokers -p qip-compliance` passes.
2. `cargo test -p qip-acceptance --test execution_control_journeys` tries all combinations of keys, random failures against a simulated venue, and planted differences.
3. `cargo test -p qip-acceptance --test paper_boundary` passes unchanged.
Expected: no combination is accepted, no order is lost or doubled, and no program knows a real venue.

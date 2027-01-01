# Quickstart: proving Independent Assurance

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-assurance` passes.
2. `cargo test -p qip-acceptance --test assurance_journeys` plants a regression, a forged signature, a changed byte, an open forbidden path, a broken copy and a changed setting, and shows each one found.
3. `cargo run -p qip-assured -- controls --dry-run` prints the register, with untested controls as failed.
Expected: no seeded failure is missed.

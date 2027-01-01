# Quickstart: proving Enterprise Ledger

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-money-engine` and `cargo test -p qip-ledgerd` pass, including 1,000 parallel postings.
2. `cargo test -p qip-acceptance --test ledger_journeys` runs the worked position ($719,500 available, $90,000 experimental), the refused $100,000 request, a statement with six planted errors, a seven-day outage read from the offline copy, and a month that closes only when the last break is resolved.
Expected: no balancing entry anywhere, and every refusal names its reason.

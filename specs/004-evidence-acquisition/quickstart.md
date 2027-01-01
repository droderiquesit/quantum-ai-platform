# Quickstart: proving Evidence Acquisition

Commands for the finished feature. None has been run; the paths do not exist until the tasks are done.

1. `cargo test -p qip-data-finder -p qip-market-ingestion -p qip-ingest-fabric -p qip-web-trust -p qip-streaming` passes.
2. `cargo test -p qip-acceptance --test evidence_journeys` runs, against local stand-ins: an unregistered host refused, a page with instructions held as data, a year of inputs converted twice and compared, a ten-minute gap closed, and a deletion followed to its last copy.
Expected: no connection leaves the machine.

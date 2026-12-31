# Game day: custody goes quiet (R12-RES-7099, ADR 0242)

Paper trading only. This drill withholds the simulated venue's custody
statement and watches sizing narrow. It sends no order and moves no money.

## Lever

Create an empty file named `custody-silence` in the directory that holds the
node's halt flag (`QIP_HALT_FLAG_PATH`). The node's custody poller reads it
every poll interval; a missing mount or a reader that stops publishing also
reads as silenced, because an unknown flag may only narrow sizing.

## Run it (on a node with `QIP_VENUE_FEED=simulated` and the halt flag set)

1. `curl -s localhost:<health port>/metrics | grep 'qip_edge_capability_freshness{.*custody'`
   reads fresh and `qip_edge_sizing_multiplier` reads its baseline.
2. `touch "$(dirname "$QIP_HALT_FLAG_PATH")/custody-silence"`.
3. Watch the same series. Past two pass intervals custody reads stale and the
   custody row narrows sizing to 0.75; past four it reads unavailable and the
   row narrows to 0.5.
4. `rm` the file. The next pass states custody and sizing returns to baseline.

Each pass marker carries `readings.custody_statement` (`stated` or `silent`),
so `qip-edge-node replay` re-drives the same narrowed passes.

## Not proven yet

No execution node is deployed (`execution_nodes = {}` in test, stage, prod;
dev has `execution_nodes_enabled = false`), so this drill has not run on a
deployed node, and nothing scrapes the series yet.

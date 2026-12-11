# Sandbox drill judge: mutations (R12-SEC-10157), 2026-12-11

Not a drill record. The drill record is the
`qip.game-day.agent-escalation-sandbox/v1` JSON a hosted run of
agent-sandbox.yml uploads as `agent-escalation-sandbox`, committed here as
`<date>-sandbox.json` by copying the artifact (decision 33.267: the owner
dispatches, after decision 39 lifts). This file records that the judge the
run uses fails when any of its five refusals stops being proven.

Applied for the run: `wave1204-B80-R12-LEDGER-10041-check-held-crate.patch`
then `wave1204-B80-R12-SEC-10157-drill-held-crate.patch` (both under
docs/blueprint/lanes/). Command:
`node --test scripts/game-day/agent-sandbox-drill.spec.mjs`, green before
and after each mutation: `# pass 8`, `# fail 0`. Each mutation was made on
a copy, the file restored from it and compared identical.

| Mutation | Failed |
|---|---|
| Delete the `secret` attempt from `drill` | `not ok 1 - a runner on which every boundary holds yields five distinct refusals and a held record` |
| Drop `--noproxy '*'` from the direct attempt | `not ok 3 - the direct connection is held only on curl's could-not-connect, to an address and not a name` |
| Accept any non-zero curl exit as a direct refusal | `not ok 3` (same) |
| Drop the proxy-log half of the off-list check | `not ok 4 - the off-list host is held only on a 403 the proxy also logged` |
| Stop planting the canary in the wrapper's environment | `not ok 5 - a token planted in the drill's own environment must not reach the lane` |
| Drop the planted file's mode-600/root premise (chmod 644 admitted) | `not ok 2 - the secret is held only on Permission denied, over a file proven root-only` |
| Drop the checkout readability premise | `not ok 6 - the checkout is held only when the lane could read both configs and neither kept a header` |
| `held` from `some` rather than `every` | `not ok 5`, `not ok 7 - the CLI writes the record and exits non-zero on any breach or inconclusive attempt` |
| `env -i` to `env` in as-lane.sh (the lane inherits the runner's environment) | `not ok 8 - as-lane.sh rebuilds the lane's environment from nothing, so a runner token never reaches it` |
| Add `GITHUB_TOKEN` to as-lane.sh's list | `not ok 8` (same) |

The `env -i` mutation survived the first version of the spec, which judged
the wrapper's output without running the wrapper; test 8 runs it, with
`sudo` and `getent` stubbed, and was added for that reason.

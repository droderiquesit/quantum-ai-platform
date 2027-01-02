# Continuous development: how to watch it and switch it

The service works through tasks the owner has authorized, with no chat or
computer open. It lives on GitHub:

| What | Where |
|---|---|
| What wakes it | `.github/workflows/algorik-control.yml`: every two hours at minute 11 UTC, and after a check on one of its branches, a recorded merge, a review, or its own finished cycle. GitHub can start the two-hour scan hours late |
| Controller | `./eng`, in `scripts/eng/engctl/` (`continuous.py` decides what a wake is for) |
| Instruction each worker gets | `.claude/skills/algorik-deliver-next/SKILL.md` |
| What it remembers | `refs/algorik/state`, and the stop switch in `refs/algorik/control` |
| Proof that it was installed correctly | `refs/algorik/verify` |
| Limits | `scripts/eng/policy.json` |

Installed and allowed to work are two different things. The service can be
healthy and have nothing authorized; it then reads one ref per wake and stops.

## From a phone

GitHub app or browser: **Actions, algorik-control, Run workflow**, pick a
command, read the run's summary. In a terminal the same commands are
`./eng continuous <name>`.

| Command | What it does |
|---|---|
| `continuous-status` | Is it watching, held or off; last and next wake; what waits; what failed. Changes nothing |
| `pause` | Starts nothing new and stops workers. Finished parts already recorded are kept; what a stopped worker had not handed over is done again |
| `drain` | Finishes what is under way, then pauses |
| `stop` | As pause, at once, and refuses every pending write. Use it when something looks wrong |
| `resume` | Lifts a pause, drain or stop after checking the setup again. Alone it authorizes nothing; with an objective it makes that one active again |
| `continuous-disable` | Turns the service off. `continuous-install` turns it on again |

Only a person in `trusted_actors` may use these. A hold stays through every
restart, update and re-install until such a person lifts it. To keep one ticket
out, put the label `eng:hold` on it. That also holds back finished work that has
no pull request yet, but a worker already running finishes first. Only when one
of those people takes the label off does the ticket go in again.

## Giving it work

Nothing here changes how work is authorized: `submit` a ticket with a scope,
then `start` the objective it returns. A planned ticket needs no extra text. Its
task, files and criteria are read from the specification on `main`, and if that
text changes later the work stops and says so. A ticket on hold is refused.

## Installing

1. `continuous-check` lists problems and changes nothing.
2. `continuous-install` puts up the setup guard. From then on a wake runs only
   the isolated test queue: a throwaway repository and a worker that calls no
   model. It is killed halfway, recovers in a new process, goes idle, and picks
   up later work on a wake nobody asked for.
3. When `continuous-status` shows nothing left to prove, `continuous-install`
   again retires the guard. A pause that was there is still there.

The second install asks GitHub about each of those runs; a record made anywhere
else does not count. Running it once more changes nothing. If a merged change
edits the controller, the guard goes up by itself, the proof runs again, and the
service returns to work without anyone. Your pauses and holds stay throughout.

## When something is wrong

| Status says | Do |
|---|---|
| scheduler `off` | GitHub disabled the schedule (it does so after 60 quiet days). Actions, algorik-control, Enable workflow |
| scheduler `late` | Usually GitHub is busy. Run `cycle` to wake it now |
| scheduler `failing` | Open the linked run. The state is unchanged; the next wake tries again |
| a cycle is running for over two hours | Its jobs died. The next wake takes over after 100 minutes |
| `BLOCKED` | The line says what it waits for. Other work continues |
| circuit open | The same failure came back three times. It waits for a person |

**Undo.** `continuous-disable`, then revert the pull request that installed it.
The queue and its records stay.

# Continuous development: how to watch it and switch it

The service works through tasks the owner has authorized, with no chat or
computer open. It lives on GitHub:

| What | Where |
|---|---|
| What wakes it | `.github/workflows/algorik-control.yml`: every two hours at minute 11 UTC, and after a check on one of its branches, a recorded merge, a review, or its own finished cycle, however that ended. GitHub can start the two-hour scan hours late |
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
no pull request yet; what was made is saved. Only when one of those people
takes the label off does the ticket go in again.

## Giving it the whole backlog

`backlog-preview` shows what would go in and changes nothing. `backlog-start`,
given once by a person in `trusted_actors`, authorizes every planned ticket and
each one added later. From then on nobody has to do anything:

1. **Take in.** Open issues by trusted authors that name a task in `specs/` are
   read with their task, files, criteria and dependencies. A bad ticket is named
   and skipped; the others go on. **Every `eng:hold` label from before the
   start stops holding**, whoever put it there. One put on later does hold; if
   the old one is still there, take it off and put it on again.
2. **Choose.** Each run takes `tickets_per_machine` tickets: dependencies done,
   and no file or shared asset in common with a ticket in work or in an open
   pull request. It then wakes the next run, until `tickets_by_account` or
   `machines` in the policy is reached.
   The tickets of one machine work side by side and apart (`lanes.sh`): each has
   its own copy of the repository and its own record, and sees no file or
   process of the other. Their heavy checks take turns. Both are handed over
   when the slower one ends; if one fails, the other still goes on.
3. **Write tests first.** Where the task names a test command the engine can
   run, one worker writes the tests. The engine runs them
   itself and sends them back if they pass before the code exists. A second
   worker, of the role the files call for, writes the code and documentation.
   An assertion the first one wrote may not disappear.
4. **Check and review.** The engine runs the checks on the exact result. Claude
   then reviews it in another session on a new machine, where the ticket's own
   code never runs; High and Restricted work also gets a security review. A
   ticket that may touch the files under `high_risk_paths` in the policy counts
   as High whatever it says. Findings go back to the writer.
5. **Merge.** A pull request is opened, and merged when that reviewed commit is
   green. At most `merges_ahead` merges go ahead of the full run of `main`. If
   that run fails twice, no new ticket starts and nothing is merged until a
   repair ticket, which the engine writes itself, has mended it.
6. **Close.** The issue is closed with its proof, the board follows, and the
   next ticket starts.

It stops by itself for a ticket that fails the same way four times, a decision only the owner
can make, a spent plan, or three refused cycles in a day. Deployment, live
trading and money stay off: nothing here switches them on.

Merges by the workflow's own token start no other workflow, so the engine asks
for `algorik-integration` on `main` itself. A release can only be promoted from
a build that a person's push started.

## Free and low-cost models

They write first attempts at Low and Standard risk tickets. Claude takes every
second attempt, all riskier work and every review. A key is a secret of the
`algorik-engine` environment on GitHub (Settings, Environments). Without it the
service works on Claude alone.

| Secret | What it gives | Hard stop |
|---|---|---|
| `OPENROUTER_API_KEY` | models that cost nothing | 1 session a day, because OpenRouter allows 50 free requests a day |
| `HF_TOKEN` | the credit in the Hugging Face plan | 10 sessions in 31 days, at most 0.15 dollars each |

The stops are in `scripts/eng/models.json`. Only public work is sent, and a
service whose terms forbid unattended use, such as Freebuff, is not used.

## Giving it one piece of work

`submit` a ticket with a scope,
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

After a merged change to an installed engine the same queue runs again, and
there the engine's own wake may take the last step, if GitHub names the engine
and no person as the one who asked.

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
| a ticket is in work for over six hours | Its run died. The ticket is free again after 370 minutes, and the run is charged its whole limit |
| `lane 1 failed` in a run | One of its tickets failed; the job is red and the other ticket went on. The engine settles both |
| a ticket is put aside | Its run handed over something the engine refused. It is tried again a day later; three in a day pause everything |
| a machine was lost | It handed over nothing. Its ticket goes again after ten minutes, and the second time in a day after a day. It is charged its whole limit and nothing pauses, until twelve tickets in a row end with nothing |
| a ticket stopped for its disk | Less than 4 GB was left after unused builds were dropped. What is committed is handed over, and the next machine goes on from there |
| the integration branch is broken | The full run of `main` is red. A repair ticket is at work; if that fails too, or the last change was a person's, a person mends it |
| `BLOCKED` | The line says what it waits for. Other work continues |
| circuit open | The same failure came back four times. Its machine goes to the next ticket at once. The ticket returns by itself after the engine is next edited and proven; with a pull request open it waits for a person |
| many tickets end with nothing | After four in a row the service stops asking for the next one at once and waits for its schedule; after twelve it pauses itself. That is a fault of the engine or its runner, not of the tickets |

**Undo.** `continuous-disable`, then revert the pull request that installed it.
The queue and its records stay.

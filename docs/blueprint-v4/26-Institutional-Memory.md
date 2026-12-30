# 26. Institutional memory

> [Blueprint v4](README.md). Built today: event log, decision records, handoff notes. Authority: append only.

## Kinds of memory and where each lives

| Kind | Content | Home |
|---|---|---|
| Working memory | The current task | The model's context; discarded |
| Episodic memory | What happened, in order | Event log |
| Semantic memory | What is believed | Claims ([25](25-Knowledge-Graph.md)) |
| Procedural memory | How we do things | Skills, runbooks, checklists in the repository |
| Long-term memory | All of the above after a year | Same homes, summarised yearly |
| Financial memory | Money moved | Books |
| Business acquisition memory | Each deal, verdict, price, outcome | Deal record |
| Engineering memory | Why the code is so | Decision records, defects ([77](77-Autonomous-Bug-Repair.md)) |
| Experiment memory | Every trial, also failed | Trial registry |
| Institutional memory | What a newcomer must know | One page, below |

No separate "memory service" is built. A vector store of old chats is not memory, because nobody can say what is in it or remove what is wrong.

## Lessons

A lesson has five lines: what happened, what we expected, the cause with its evidence, the rule that changes, and where that rule is now enforced. **A lesson without a changed check is a diary entry.** Losses, near misses and lucky wins all qualify. The last kind is the one usually skipped.

```mermaid
flowchart LR
  E[Event: win, loss, reject] --> R[Short review]
  R --> L{Would a rule<br/>have helped?}
  L -->|yes| C[Changed check, test or template]
  L -->|no| N[Recorded as chance]
  C --> P[Prediction: how often<br/>it will fire]
  P -->|a year later| D{Fired?}
  D -->|never| X[Remove the rule]
```

The last step matters. Rules pile up in this repository already, and 1.5 million words of memory are close to none.

## Negative results

A refuted idea is stored with the data version, the test and the reason. Before any new trial the registry is searched for similar ones. Repeating a failed idea is allowed when the entry says what is different now.

## The one page

Written for a stranger who must take over: what we own and owe, what is running, what must be paid this month, who to call, where the keys are kept, how to switch everything off. Updated monthly, printed twice. It is the only document here that matters if the owner is not available.

## Forgetting

Confidential material leaves on its date. Superseded procedures move to an archive folder. Raw logs are kept 90 days, events forever.

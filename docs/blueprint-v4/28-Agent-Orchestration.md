# 28. Agent orchestration

> [Blueprint v4](README.md). Built today: in-process runtime with manifests, budgets and one model gate, off by default. Authority: bounded by manifest.

## Default: a fixed path with a model step inside

Most work here is known in advance: receive, extract, compute, challenge, present. Code runs the path. A model fills one box. Free planning by a model is used only for open research.

| Pattern | Use | Limit |
|---|---|---|
| Fixed path | Screening, reading files, memos | One call per box, one retry |
| Research run | Find sources, compare tools | 30 steps, 20 minutes, set dollars |
| Parallel reading | Many documents | 8 workers |
| Coding run | Change with tests | One task, one branch, three attempts |

Reported comparisons of 2026 support this: single agents finished faster at lower cost on many tasks, and step-by-step planning suffered when split among agents (S11).

## Hard limits, held by the runner

1. An agent cannot start an agent. Only the runner starts runs, from a fixed list of roles. **Depth is one.** Recursive delegation is not controlled; it is impossible.
2. Each run has a ceiling for steps, minutes, tokens and dollars. The runner stops it at the ceiling and keeps the partial result.
3. Daily ceilings per role and in total. The gateway refuses the next call, whoever asks.
4. Two identical tool calls in a row end the run.
5. Tools come from the role's manifest. A tool that acts outside creates a proposal, not an act.
6. New roles are added by a reviewed change to the repository.

```mermaid
sequenceDiagram
  participant S as Scheduler or event
  participant R as Runner
  participant G as Model gateway
  participant T as Tool
  participant L as Event log
  S->>R: job, role
  R->>L: run started, limits
  loop until done or limit
    R->>G: prompt, budget left
    G-->>R: answer or refusal
    R->>T: allowed tool only
    T-->>R: result, marked untrusted
  end
  R->>L: result, cost, reason for ending
```

## Untrusted text

A run that reads outside text has no tool that writes outside or reads secrets. A run that may write outside reads only checked claims. The two never share a context. This split does more against injection than any filter.

## Frameworks

| Tool | Verdict |
|---|---|
| In-tree runner | Adopt. Limits are types, and the log is ours |
| LangGraph | Hold. Good for long branching work we do not have |
| AutoGen, CrewAI | Reject. They make the thing we want to avoid easy: agents talking to agents |

## Failure

| Failure | Response |
|---|---|
| Provider down | Second provider if the task's test allows it; else wait |
| Bad output format | One retry with the error, then a person |
| Budget reached | Partial result marked as partial |
| Run hangs | Killed on time; the job may be repeated safely |
| Queue grows | Oldest low-value jobs dropped, count shown |

Suspend one role or all from the phone. Suspension takes effect at the next gateway call.

# 84. Autonomous software life cycle

> [Blueprint v4](README.md). Built today: branches, seven checks, canary for one service, manual rollback. Authority: to branch; merge and release by the owner.

## Cycle

```mermaid
flowchart LR
  DI[DISCOVERY] --> RE[RESEARCH] --> RQ[REQUIREMENTS] --> AR[ARCHITECTURE] --> PL[PLANNING]
  PL --> DE[DEVELOPMENT] --> TE[TESTING] --> IR[INDEPENDENT REVIEW] --> AU[AUTHORIZATION]
  AU --> DP[DEPLOYMENT] --> MO[MONITORING] --> EV[EVALUATION] --> LE[LEARNING] --> DI
```

| Change | Path |
|---|---|
| Words, documents | Development, light check, merge |
| Small code change | Requirement in one line, tests, review |
| New service, authority, money, outside call | Full cycle with a decision record |

Using the full cycle for small changes is the present problem: 17 minutes of checks and long reports for one line.

## Techniques

| Technique | Decision |
|---|---|
| Isolated development workspaces, automated branch creation | In use: cloud sessions, one branch each |
| Automated testing, continuous integration | In use; add tiers |
| AI-supported peer review | In use; reviewer must not be the author's run |
| Canary deployment | One host: new version runs beside the old on copied input for an hour |
| Blue-green deployment | Two folders and a switch give the same effect |
| Rollback | One command, drilled monthly |
| Feature flags | A line in a configuration file; removed within 60 days |

## Tools

| Tool | Verdict |
|---|---|
| GitHub, GitHub Actions | Keep |
| Claude Code | Keep as the main coding tool; it can be replaced, since the rules live in the repository |
| OpenHands, SWE-agent | Assess yearly, as a second supplier |
| Terraform | Keep the code; use when a cloud is used |
| Kubernetes, Argo CD, Kargo | Hold until three hosts and a person to run them |
| OpenTelemetry | Assess in Version B |

## Service levels for Version A

| Indicator | Objective | Error budget |
|---|---|---|
| Portal opens | 99% of checks a month | 7.3 hours |
| New listing screened within 24 hours | 95% | 1 in 20 |
| Books balance daily | 100% | None: stop |
| Stop switch works in the monthly test | 100% | None |

Recovery time objective: 24 hours. Recovery point objective: one hour for events, one day for the rest. When a budget is spent, new features wait and repairs come first. A 99.99% promise would cost more than the platform and help no one.

## Failure

A bad release at night: canary comparison fails, the old version stays. Repository host unavailable: work continues on local copies, and a weekly mirror exists elsewhere.

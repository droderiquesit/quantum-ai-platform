# Audit progress

> [Blueprint v4](README.md). Updated 2026-12-30.

## Done

| Step | State |
|---|---|
| Inventory of code, documents, decisions, register, workflows | Done by reading and counting |
| Outside sources, 21 codes | Read; most are secondary ([112](112-Research-References.md)) |
| Deal and cost calculations | Two scripts, self-tests pass |
| 117 documents, index, register, matrix, handoff | Written |
| Headline findings read again in the code | Done; three corrected |

## Corrections made during the review

| First draft said | The code shows |
|---|---|
| The REST venue setting is an open gap in the paper boundary | The trading loop accepts only the simulated gateway, by type, and a test holds it. What remains is that the node can sign in to a real venue |
| The product has no language model caller | One hosted adapter exists behind one gate, off by default |
| Alerts are defined on metrics that do not exist | Twelve policies exist and are all switched off until metrics have been collected |

Three errors among the few claims checked twice means that others probably remain in the audit's smaller rows. Check a row against the code before acting on it.

## Checks run

| Check | Result |
|---|---|
| `tools/trace.py` | 2,239 lines of the brief, none open, no document faults. It proves mention, not quality |
| `tools/scorecard.py`, `deal_model.py`, `opex.py` | Pass |
| Mermaid parser over every diagram | 118 diagrams, 0 errors |
| `scripts/check-secrets.sh` | "nothing found" |
| Acceptance suites `documentation`, `architecture_memory_index`, `paper_boundary` | 9, 5 and 30 tests passed, 0 failed |
| `qip-edge-node` suite `venue` | 18 passed, 0 failed |

## Not checked

The whole workspace test suite, lint, Terraform and the portal build: no code changed. The official text of the loan rules. Any legal, tax or accounting statement by a professional. Whether diagrams look good on a phone. Scores by anyone but the author.

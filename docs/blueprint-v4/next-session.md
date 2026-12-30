# Next session

> [Blueprint v4](README.md). State only, no private data.

## State

The review and all 117 documents are written on branch `claude/determined-dijkstra-1r9opo`. No pull request is open. No code was changed. Checks run are listed in [audit-progress.md](audit-progress.md).

## Do not redo

The audit counts ([02](02-Existing-Architecture-Audit.md)), the source search ([112](112-Research-References.md)) and the deal and cost calculations (`tools/`). Rerun a tool only after changing its inputs.

## Waiting for the owner

Questions 1, 3 and 8 in [113](113-Open-Questions.md), and proposals P2, P3 and P4 in [the register](decision-register.md).

## Exact next prompt

Send it only if the answer to question 1 is yes. It carries the owner's acceptance of P3 and P4.

```
I accept proposals P3 and P4 in docs/blueprint-v4/101-Architecture-Decisions.md: the
platform may help me find, check and value small companies, and this lives in a new
service crate outside qip-kernel. Paper trading is unchanged. Nothing may contact anyone,
sign, borrow or pay.

1. Claim the next decision record number in docs/adr/README.md in its own commit, then
   write the record for P3 and P4.
2. Create backend/crates/services/qip-dealdesk with two modules only, listing and screen,
   following docs/blueprint-v4/47-Deal-Origination.md: a listing type whose figures carry
   a label (seller-reported, independently verified, estimated, platform assumption), a
   fingerprint, and the seven knock-out rules as versioned data. Each verdict names its
   rule and reason. Decimal money. No model, no network, no environment reads, no new
   dependency, no link to qip-kernel.
3. Rule 5 needs the maximum price at 1.25 cover. Port only that function from
   docs/blueprint-v4/tools/deal_model.py and match its output to the cent.
4. Tests: one passing and one failing case per rule, same input gives same verdict, the
   crate links no kernel or network type. Show each test fails when the rule is broken.

Run fmt, clippy, the crate's tests, the acceptance suites and check-dependencies.sh with
--no-fail-fast. Commit to a feature branch, quote the evidence, open no pull request.
```

## After that

Mail intake (T-list in [108](108-Prioritized-Backlog.md), E3), one host with one restore (T5 to T8), and the small venue hardening (T1 to T4), which needs no decision from the owner on direction.

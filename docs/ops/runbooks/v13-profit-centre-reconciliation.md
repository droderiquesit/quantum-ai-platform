# v13: a profit-centre reconciliation break

Companion to [the operator runbook](../RUNBOOK.md) and
[the incident playbooks](incidents.md). This page covers a profit-centre
subledger that does not reconcile with the general ledger, positions, cash or
cost statements, or a daily report that does not reconcile with the ledger.

## What it means

Profit is recognised only from double-entry ledger postings. Profit-centre
subledgers close on a fixed cadence against the general ledger, positions,
cash and cost statements. Every balance reconciles with zero unexplained
difference. A break blocks the close and opens an incident. The daily profit
report is computed from the ledger by code; nobody edits booked profit, fills
or costs by hand. A break between the report and the ledger blocks the report
and opens an incident.

## First actions

1. **Stop the close and the daily report for the affected centre.** Do not
   publish a number while the difference is not zero. If a report was already
   written, mark it blocked in the incident record; do not edit it by hand.
2. Collect the evidence: the ledger postings, the subledger rows, the
   positions, the cash and cost statements, and the exact difference (one unit
   is enough to block). Identify whether it is a missing posting, a duplicate,
   a mis-attributed posting, an unmetered cost or a non-zero attribution
   residual.
3. Check the attribution by centre, strategy, model, forecast, data source and
   execution path. An attribution whose residual is not zero is refused; find
   the posting that does not match.
4. Check that every cost line was metered: data, compute, model inference,
   venue fee, financing, FX, slippage, hedge and compliance. An unmeasured
   cost is estimated conservatively, never zero.
5. Check jurisdictional tax and duty treatment for any simulated fill or
   invoice in the window. A jurisdiction with no recorded rule is refused and
   never treated as zero.
6. After the cause is fixed, re-run the reconciliation and the close. Attach
   the break record to the incident and confirm the difference is zero before
   the close is published.

## Escalation

- **Ledger / accounting on-call and Money Engine owner:** immediately, for
  any break.
- **Risk or governance owner:** when the break touches a limit, a loss
  budget, a kill-rule record or a reported profit figure.
- **Security reviewer:** when a record was changed outside a posting, when a
  hand edit is suspected, or when fabricated revenue or a fake fill is
  suspected.
- **Owner:** when reported results to the owner are affected, or when a
  correction needs a decision beyond the paper books. The paper-trading
  boundary is unchanged.

## Paper boundary

Nothing on this page opens a live order, moves real money or calls an
external service. Every entry is a paper-ledger posting; a break blocks the
paper close and is reported, never smoothed.

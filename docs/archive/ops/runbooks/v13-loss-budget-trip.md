# v13: a loss-budget or kill-rule trip

Companion to [the operator runbook](../RUNBOOK.md) and
[the incident playbooks](incidents.md). This page covers a profit centre or
strategy that trips a loss budget, drawdown stop, daily loss budget or kill
rule.

## What it means

A strategy or profit centre is stopped deterministically when its paper loss
budget or drawdown limit is breached. No model, agent or profit target can
raise a limit, widen a loss budget or clear a trip. A daily loss-budget trip
stops that centre for the rest of the day. Decay retirement uses the recorded
rolling net-edge floor and window. The stop is a success of the controls, not
a fault in them.

## First actions

1. **Leave the stop in place.** Do not widen the budget, raise a limit or
   clear the trip. Do not edit a config, a script or a record to make the
   centre trade again.
2. Confirm the centre or strategy is stopped and the stop is recorded with
   the breach, the limit that fired and the time. Confirm the ledger postings
   and the daily report reconcile; a break is a separate incident.
3. Read the recent simulated fills, costs and net attribution for the
   affected book. Identify what consumed the budget: a loss, an unmetered
   cost, a stale input or a conduct issue. Keep the evidence.
4. Check whether the breach is a conduct pattern (wash or self-trading,
   spoofing, layering, fake volume, fabricated revenue). If so, escalate to
   the security reviewer and governance owner.
5. Record the root cause, the owner and a next-day experiment or review. Three
   consecutive missed days, or two consecutive flat days with an untested
   lawful path, require an independent strategy review.
6. Reinstating the centre needs a recorded review and, where the rule itself
   changes, an ADR and a recorded owner decision. An operator script never
   clears the trip.

## Escalation

- **Risk owner:** immediately, for any loss-budget, drawdown or kill-rule
  trip.
- **Money Engine owner:** for attribution, close or reconciliation questions
  raised by the breach.
- **Governance / security reviewer:** when a model, agent or script tried to
  widen the budget, raise the limit or clear the trip, or when conduct rules
  failed.
- **Owner:** for any request to change a limit or rule; that goes through the
  recorded decision process and is never an emergency action.

## Paper boundary

Nothing on this page opens a live order, moves real money or calls an
external service. All budgets and stops here are paper-ledger limits, and the
paper-trading boundary is unchanged.

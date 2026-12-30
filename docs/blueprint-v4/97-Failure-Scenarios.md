# 97. Failure scenarios

> [Blueprint v4](README.md). Built today: a few are covered by tests or drills in the trading half. Authority: responses only reduce or stop.

## How to read this

Probability is for one year at Version A, or for a year of owning one small company in part C. It is a judgement. Severity runs 1 to 5. Financial impact: S under $1,000, M to $25,000, L to $250,000, X above that or reaching the personal guarantee. MTD is the maximum tolerable disruption. "Stop" means that the affected part stops and the owner is told.

## A. Money, markets and strategy

| # | Scenario | Probability | Severity, financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | MTD |
|---:|---|---|---|---|---|---|---|---|---|---|
| 1 | Market crash, 40% | Low | 4, by holdings | Deals pause, lenders tighten | Daily prices | Reserve outside markets | Stress page | Owner | Hold, no forced sale | n/a |
| 2 | Strategy failure in paper | High | 1, S | None | Benchmark gap | Gates | Retire | Weekly digest | Next candidate | n/a |
| 3 | False profitability, overfitted test | High | 2, S | Wasted months | Holdout | Trial count | Block | Challenger | Record negative | n/a |
| 4 | A later code change lets orders reach a real venue | Very low | 5, L | Breaks the core promise | Boundary tests; venue statement | Typed loop today; add the host list | Start-up refusal | Owner at once | Revoke key, close position | 0 |
| 5 | Rates rise 3 points | Medium | 3, M | Cover falls | Weekly rates | 1.50 rule, fixed rate | Rerun deals | Owner | Reprice | 30 d |
| 6 | Reconciliation error in books | Medium | 3, M | Reports untrusted | Daily check | Balanced postings | Stop | Owner | Trace, correct by new entry | 2 d |
| 7 | Duplicate payment proposed | Medium | 2, M | Cash out twice | Unique key | Match to invoice | Refuse | Owner | Ask for refund | 1 d |
| 8 | Wire fraud at closing | Low | 5, X | Deal funds lost | Changed bank details flag | Call back on a known number | Block proposal | Bank within the hour | Recall, police, insurer | 0 |
| 9 | Unexpected capital call from a fund | Low | 3, L | Cash short | Commitment table | Commitment limit | Warn | Owner | Sell liquid assets | 10 d |
| 10 | Taxes not set aside | Medium | 4, L | Debt to the state | Monthly close | Same-day set-aside | Warn | Accountant | Payment plan | 30 d |
| 11 | Reserve used for a deal | Medium | 4, L | No cushion | Pool postings | One-day wait | Alert | Owner | Refill first | n/a |
| 12 | Bank fails or freezes the account | Very low | 4, L | No payments | Failed payment | Second bank | Alert | Owner | Use second bank | 2 d |
| 13 | Concentration: company is most of net worth | High after a purchase | 4, X | One event ruins | Net worth page | Written acceptance, insurance | Show | Owner | Pay down debt first | n/a |
| 14 | Limit fails to fire | Low | 5, L | Exposure grows | Monthly planted breach | Tests that fire each limit | Fail closed | Owner | Fix before restart | 0 |

## B. Buying a company

| # | Scenario | Probability | Severity, financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | MTD |
|---:|---|---|---|---|---|---|---|---|---|---|
| 15 | Fraudulent financial statements | Medium | 5, X | Bought a shell | Proof of cash | Bank and tax records from the source | Block price | Accountant, lawyer | Escrow, claim | n/a |
| 16 | Excessive acquisition debt | High if the ask is paid | 5, X | Starved company | Cover test | Five rejection rules | Reject | Owner | Renegotiate early | n/a |
| 17 | Seller hides a leaving customer | Medium | 4, L | Revenue falls at once | Customer calls | Closing condition | Flag if calls refused | Owner | Price adjustment | n/a |
| 18 | Licence does not transfer | Medium | 5, X | Cannot operate | Licence list | Condition | Knock-out | Counsel | Do not close | 0 |
| 19 | Undisclosed lien or tax debt | Medium | 4, L | Assets claimed | Registry search | Payoff at closing | Flag | Counsel | Indemnity | n/a |
| 20 | Lender withdraws late | Medium | 3, M | Costs lost | Weekly status | Second lender, financing condition | Warn | Owner | Extend or walk | 30 d |
| 21 | Loan rules change mid-deal | Medium | 3, M | Structure invalid | Rule check dates | Rerun at each stage | Block | Lender | Restructure | 14 d |
| 22 | Failed acquisition after $30,000 of costs | High | 3, L | Morale, cash | Stage budget | Cheap killers first | Stop at cap | Owner | Three-deal reserve | n/a |
| 23 | Owner overpays from fatigue | Medium | 5, X | As 16 | Locked price | Night in between | Refuse raise without facts | Challenger | None after closing | n/a |
| 24 | Data-room file sent to a barred vendor | Low | 4, L | Breach of agreement | Gateway log | Deal flag | Block | Counsel | Notify, delete | 0 |
| 25 | Misleading listing | High | 1, S | Hours lost | Screen | Labels | Reject | None | n/a | n/a |
| 26 | Guarantee reaches the home | Low | 5, X | Household crisis | Exposure line | Written loss number | Block | Lawyer | Negotiate with lender | n/a |
| 27 | Unregistered securities offer by mistake | Low | 5, L | Legal case | Draft status | Export blocked | Block | Counsel | Rescission advice | 0 |
| 28 | Environmental or lease trap | Medium | 4, L | Cost or eviction | Document list | Inspection, landlord consent | Flag | Counsel | Price or stop | n/a |
| 29 | Seller breaks non-compete | Low | 4, L | Customers follow | Customer loss pattern | Clause, note held back | Alert | Counsel | Injunction, set-off | 30 d |
| 30 | No good company found in 18 months | High | 2, M | Discouragement | Funnel counts | Date to review the search | Show | Owner | Change region or stop | n/a |

## C. Owning a company

| # | Scenario | Probability | Severity, financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | MTD |
|---:|---|---|---|---|---|---|---|---|---|---|
| 31 | Business revenue decline of 20% | Medium | 5, X | Cover 0.69 even at the good price | Weekly orders | Reserve | Freeze plan | Owner, lender | Cut cost, sell more | 13 wk |
| 32 | Customer losses: the largest one leaves | Medium | 5, L | Cover 0.77 | Order gap | Contracts, spread | Alert | Owner | Win back, cut | 13 wk |
| 33 | Loan covenant violation | Low | 5, X | Lender may call the loan | Monthly test | 10% headroom warning | Alert | Lender first | Waiver, equity | 30 d |
| 34 | Failed refinancing | Low | 5, X | Balloon unpaid | Date table | No balloon within 5 years | Warn 18 months before | Owner | Sale, extension | n/a |
| 35 | Integration failure | Medium | 4, L | Customers and staff leave | Complaints, exits | One at a time | Stop initiatives | Owner | Undo change | 30 d |
| 36 | Key employee leaves | High | 4, M | Service gaps | Exit notice | Retention pay, notes | Alert | Owner | Recruit, seller helps | 14 d |
| 37 | Seller leaves early | Medium | 3, M | Knowledge lost | Missed meetings | Payment tied to handover | Alert | Counsel | Set-off | 14 d |
| 38 | Payroll missed | Very low | 5, M | Staff trust gone | Cash forecast | Two weeks of payroll in cash | Alert | Owner in person | Pay same day | 0 |
| 39 | Uninsured accident | Low | 5, X | Claim | Policy list | Broker review before closing | Expiry alert | Insurer | Counsel | 1 d |
| 40 | Cash discrepancy or theft inside | Medium | 4, M | Loss, mistrust | Bank match | Two people for payments | Flag | Owner | Accountant | 7 d |
| 41 | Price increase drives customers off | Medium | 3, M | Revenue dips | Held-back group | Trial first | Stop trial | Owner | Roll back | 30 d |
| 42 | AI service replaces the offer | Medium over 5 years | 4, X | Slow fall | Lost-deal reasons | Diligence question | Yearly review | Owner | Change offer or sell | n/a |
| 43 | Cyber attack on the company | Medium | 4, L | Days without work | Security service | Backup, insurance | Isolate | Insurer | Restore | 3 d |
| 44 | Books of two companies mixed | Low | 4, M | False reports, liability | Entity check | Mandatory key | Refuse | Accountant | Separate entries | 5 d |
| 45 | Owner cannot run it and keep a job | High | 4, L | Neglect | Hours log | Manager in the price | Show | Family | Hire or sell | 30 d |

## D. Data and intelligence

| # | Scenario | Probability | Severity, financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | MTD |
|---:|---|---|---|---|---|---|---|---|---|---|
| 46 | Invalid market data | High | 2, S | Wrong paper results | Range check | Second source | Quarantine | Digest | Replay | 3 d |
| 47 | Data poisoning through listings | Medium | 3, M | False leads | Contradictions | Labels, no tools for readers | Quarantine | Owner | Remove claims | 7 d |
| 48 | Prompt injection in a document | High | 3, M | Odd claims | Pattern, position check | Reader isolated | None needed | Digest | Delete claim | n/a |
| 49 | Model hallucination of a figure | High | 4, L | Wrong price | Two readings, place on page | Refuse without match | Person reads | Owner | Correct | n/a |
| 50 | Stale rule used | Medium | 4, L | Invalid structure | Check date | 90-day limit | Block | Lender | Re-read | 1 d |
| 51 | Synthetic data taken for real | High today | 3, S | False confidence | Label | Real default | Label screens | Owner | Restate | n/a |
| 52 | Entity merged wrongly | Medium | 3, M | Mixed facts | Conflicting claims | Two keys | Hold | Person | Undo merge | 5 d |
| 53 | Source changes format | High | 1, S | Gap | Contract | Samples | Stop, repair task | Digest | Patch | 7 d |
| 54 | Provider forbids our use | Medium | 2, S | Feed lost | Terms check | Licence gate | Stop | Owner | Other source | 30 d |
| 55 | Holdout leaks | Low | 4, M | All results doubtful | Look count | Access split | Freeze | Owner | New data | n/a |
| 56 | Overconfidence, poor calibration | Medium | 3, M | Bad choices | Score table | Abstain rule | Widen ranges | Digest | Recalibrate | n/a |
| 57 | Challenger always agrees | Medium | 3, L | False comfort | Planted faults | Other vendor | Flag | Owner | Rewrite | 30 d |

## E. Platform and suppliers

| # | Scenario | Probability | Severity, financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | MTD |
|---:|---|---|---|---|---|---|---|---|---|---|
| 58 | Model provider outage | High | 2, S | Reading stops | Errors | Second vendor | Switch or queue | Digest | Resume | 3 d |
| 59 | Cloud or host failure | Medium | 3, S | Dark | Outside ping | Backup elsewhere | None | Phone | Restore drill | 7 d |
| 60 | Account suspension by a provider | Medium | 3, S | One function lost | Refused sign-in | One identity, terms kept | Stop | Owner | Appeal, alternative | 14 d |
| 61 | Subscription failure: card expired | High | 2, S | Service ends | Expiry table | 14-day alert | Alert | Owner | Pay | 7 d |
| 62 | Key leaked | Medium | 4, M | Bill or access | Scan, decoy, spend | Files only, caps | Suspend | Phone | Revoke in 15 min | 0 |
| 63 | Agent failure: runaway loop | High | 2, S | Budget gone | Repeat rule | Hard caps | Kill | Digest | Rerun | 1 d |
| 64 | Excessive operating expenses | Medium | 3, M | Runway shrinks | Daily total | Caps before calls | Stop low value | Phone | Cancel | 7 d |
| 65 | Software regression in money code | Medium | 4, L | Wrong verdict | Golden deals | Second program | Roll back | Owner | Recompute deals | 1 d |
| 66 | Event chain broken | Low | 4, M | No proof | Check | Single writer | Stop writes | Phone | Restore to last good | 1 d |
| 67 | Backup unreadable | Medium | 5, M | Loss becomes final | Monthly restore | Drill | Alert | Owner | New copy at once | 1 d |
| 68 | Disk full | Medium | 2, S | Stops | 70% alert | Bounds | Refuse new files | Digest | Clean | 2 d |
| 69 | Poisoned package | Low | 5, L | Secrets stolen | Advisory | Exact versions, wait | None | Phone | Rebuild, rotate | 1 d |
| 70 | Session or phone stolen | Low | 4, M | Reading exposed | New device notice | Passkey for approvals | Lock | Owner | Revoke | 1 d |
| 71 | Coding agent breaks the main branch | Medium | 2, S | Work stops | CI | Branch only, review | Block | Owner | Revert | 2 d |
| 72 | Monitoring silent | Medium | 3, S | Blind | Outside check | Monthly test | Ping alert | Phone | Repair | 1 d |

## F. Governance, law and people

| # | Scenario | Probability | Severity, financial impact | Operational impact | Detection | Prevention | Automated response | Escalation | Recovery | MTD |
|---:|---|---|---|---|---|---|---|---|---|---|
| 73 | Regulatory change | High | 3, M | Function blocked | Rule table | Check dates | Block | Counsel | Adapt | 30 d |
| 74 | Agent weakens a safeguard | Low | 5, L | Trust gone | Protected-path check | No merge right | Block, suspend | Phone | Revert, review | 0 |
| 75 | Owner ill or absent | Medium | 5, X with a company | Nobody can approve | No sign-in | Letter, deputy for payroll | Stop spending on day 14 | Named person | Letter | 14 d |
| 76 | Loss of institutional knowledge | Medium | 3, M | Slow restart | Restart test | One page | None | Owner | Repository | 30 d |
| 77 | Approval by reflex | High | 4, L | Rules hollow | Time to approve | Five a week | Remark | Owner | Fewer levels | n/a |
| 78 | Builder's trap: never used | **High, true today** | 4, M | Years without value | Weekly use | Friday rule, stop dates | Show | Owner | Cut scope | n/a |
| 79 | Complaint about privacy | Low | 3, M | Legal work | Mailbox | Minimal data | None | Counsel | Delete, answer | 30 d |
| 80 | Advice given to others without licence | Low | 4, L | Legal case | Text review | No personal advice | Block | Counsel | Stop product | 0 |
| 81 | Two blueprints in conflict | High, true today | 2, S | Confusion | This audit | One accepted record | None | Owner | Decide | n/a |
| 82 | Twelve months with no revenue | High | 3, M | Runway shrinks | Books | $100 plan | Step down plans | Owner | See below | 12 mo |

## Twelve months without revenue

It survives if nothing renews that is not needed. $660 pays for the $100 plan for a year, $2,424 for the $250 plan. A $6,000 reserve lasts 109 and 29.7 months. The danger is not the bill but the owner's patience and time, so there are dates:

| Month | If nothing has been earned | Action |
|---:|---|---|
| 3 | No ten conversations with buyers held | Stop building, hold them |
| 6 | No one has paid | Change the offer; stay on the $100 plan |
| 9 | Still nobody | Keep the deal desk for own use, freeze the rest |
| 12 | Nothing earned and no deal under letter | Decide: hobby at $55 a month, or stop. Either is respectable |

An owned company that earns nothing for twelve months is a different matter: it does **not** survive on this plan. Its reserve is measured in months ([55](55-Acquisition-Financing.md)), which is why the purchase rules are strict.

```mermaid
flowchart LR
  D[Detected] --> K{Known response?}
  K -->|yes| R[Reduce or stop, logged]
  K -->|no| S[Stop the part]
  R --> E{Severity 4 or 5?}
  S --> E
  E -->|yes| P[Phone now]
  E -->|no| G[Morning digest]
  P & G --> V[Review: new check?]
```

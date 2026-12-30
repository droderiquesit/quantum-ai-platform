# 107. Implementation roadmap

> [Blueprint v4](README.md). Built today: phase 0 is this review. Authority: each phase starts with the owner's yes.

## The order in the brief, challenged

The brief builds foundations for ten phases, reaches companies in phase 11, and earns in phase 23. **That order spends years before the first evidence of value.** The new order asks at every step: who uses this next week?

Three changes matter most:

1. Company discovery and valuation move from phases 11 and 12 to the front.
2. Revenue moves from phase 23 to the second wave.
3. Knowledge graphs, digital twins, advanced intelligence and quantum work wait for a need, and may never come.

```mermaid
flowchart LR
  subgraph W1[Wave 1: use it]
    P0[0] --> P1[1] --> P2[2] --> P4[4] --> P11[11]
  end
  subgraph W2[Wave 2: trust it, sell it]
    P6[6] --> P12[12] --> P13[13]
    P8[8] --> P18[18]
    P12 --> P23[23]
  end
  subgraph W3[Wave 3: be ready]
    P3[3] --> P5[5] --> P19[19]
    P10[10] --> P9[9] --> P16[16] --> P7[7]
  end
  subgraph W4[Wave 4: own a company]
    P20[20] --> P21[21] --> P22[22] --> P17[17]
  end
  subgraph W5[Wave 5: only if earned]
    P15[15] --> P14[14] --> P24[24] --> P25[25] --> P26[26]
  end
  W1 --> W2 --> W3 --> W4 --> W5
```

## Objectives and contents

"Tasks" are agent sessions of one small branch, each with one review by the owner. Counts are planning assumptions without a track record, and the first wave will correct them.

| Order | Phase | Objectives | Technical requirements | Dependencies | Deliverables | Estimated effort |
|---:|---|---|---|---|---|---|
| 1 | Phase 0, architecture validation | One agreed direction | None new | None | Accepted or rejected proposals P1 to P6; venue login hardened | 3 tasks |
| 2 | Phase 1, core platform foundation | Run the existing API and portal on one host | Host, domain, backup | 0 | Working address, restore done once | 6 tasks |
| 3 | Phase 2, identity, security and governance | Only the owner gets in | Passkey, outbound list | 1 | Sign-in, approval with text hash, stop switch tested | 5 tasks |
| 4 | Phase 4, data acquisition and connectors | Real listings arrive | Mailbox, parsers | 1, 2 | Intake of three alert senders; rates and SBA files | 6 tasks |
| 5 | Phase 11, business acquisition discovery | Daily verdicts on real listings | `qip-dealdesk` listing and screen | 4 | Screen, reasons, deal card | 8 tasks |
| 6 | Phase 6, AI gateway and agents | Read documents within a budget | Gateway, two vendors | 1, 2 | Sorter and Reader with test sets | 6 tasks |
| 7 | Phase 12, valuation and due diligence | A verified answer on one company | Claims, valuation, reconciliation | 5, 6 | Memo with traced figures, challenger | 10 tasks |
| 8 | Phase 13, financing and investor intelligence | Lender-ready package | Structures, stress, rule table | 7 | Structure table, lender list, drafts | 6 tasks |
| 9 | Phase 23, additional revenue generation | A stranger pays | Report export, payment page run by a provider | 7, Door 1 | Paid screening report | 5 tasks and many conversations |
| 10 | Phase 8, financial accounting and risk | True books by entity | Ledger change, deal limits | 1 | Monthly close, limits that fire | 8 tasks |
| 11 | Phase 18, mobile executive management | Everything from the phone | Inbox, notifications | 2, 5 | Four tabs, morning digest | 6 tasks |
| 12 | Phase 3, account and credential management | No surprise expiry | Registry | 2 | Registry, decoy key | 3 tasks |
| 13 | Phase 5, knowledge and memory | Find anything about a deal | Search over claims | 7 | Search, similar deals | 4 tasks |
| 14 | Phase 19, independent production readiness | Someone else checks | Outside tester | 1 to 12 | Findings closed | 4 tasks and a paid test |
| 15 | Phase 10, paper trading | Honest record on real prices | Licensed daily prices | 0 | 90 days unchanged | 4 tasks |
| 16 | Phase 9, investment research | At most three candidates | Existing factory | 15 | Verdicts | 1 task a month |
| 17 | Phase 16, continuous learning | Scored forecasts | Forecast log | 5 | Calibration by topic | 4 tasks |
| 18 | Phase 7, scientific research | Answer five own questions | One registry | 17 | Studies of [33](33-Scientific-Discovery.md) | 5 tasks |
| 19 | Phase 20, limited authorized financial operations | Buy a company or not; Door 3 separate | Professionals | 8, 10, 14 | Letter, diligence, closing or a reasoned no | Months of the owner |
| 20 | Phase 21, portfolio company management | Know weekly cash | Read-only exports | 19 | Company card, 13-week forecast | 6 tasks |
| 21 | Phase 22, business transformation | Three measured improvements | Baselines | 20 | Results by initiative | Owner and staff |
| 22 | Phase 17, digital twins | Company forecast that learns | Actuals | 20 | Monthly corrected forecast | 4 tasks |
| 23 | Phase 15, autonomous software engineering | Routine repairs without help | Repair pipeline | 14 | First automatic class | 5 tasks |
| 24 | Phase 14, private equity fund evaluation | Judge an offer | Fund arithmetic | 8 | One-page evaluator | 2 tasks |
| 25 | Phase 24, mergers and business scaling | Second company | Synergy register | 21 | Four-scenario memo | 5 tasks |
| 26 | Phase 25, advanced intelligence and quantum research | Test, not build | Entry tests | 18 | Yearly note | 1 task a year |
| 27 | Phase 26, economically justified expansion | Version B or C parts | Triggers in [100](100-Technology-Selection.md) | Income | Migration | Open |

## Gates

| Phase | Entry criteria | Exit criteria | Acceptance criteria | Stop conditions |
|---|---|---|---|---|
| 0 | This set read | P1 to P6 decided | Written decision; test shows that a non-sandbox host is refused | Owner rejects the direction |
| 1 | 0 | Two weeks running | Restore from cold in under a day | Cost above $55 without cause |
| 2 | 1 | Monthly stop test passed | Stolen session cannot approve | None; required |
| 4 | Terms read for each source | 50 real listings stored | 98% of fields right on 100 checked | Senders forbid it: enter by hand |
| 11 | 50 listings | Owner agrees with 45 of 50 | Same input, same verdict and reasons | No listing passes in 8 weeks: change region or trade |
| 6 | Data classes set | Exam passed on 50 cases | No figure without a place on the page | Errors above 1 in 100 after two rounds |
| 12 | One real data room, agreement allows it | Every figure traced | Accountant finds no material miss | Two dead deals above budget |
| 13 | One company passes 12 | A lender answers | Totals match the lender's sheet | Three lenders refuse for one reason |
| 23 | Ten conversations; Door 1 accepted | Three strangers paid | Books show it, no refund | No payment in 60 days |
| 8 | 1 | Two closes on time | Bank agrees to the cent | None; required |
| 18 | 5 screens in use | Used 4 weeks in a row | Approve in under a minute on a phone | Owner prefers email: use email |
| 3 | 10 accounts | Nothing expires unseen | Decoy key raises the alarm | None |
| 5 | 1,000 claims | Search used weekly | Right document in the top five, 9 of 10 | Not used in 30 days |
| 19 | Core in use 60 days | No serious finding open | Outside report | Serious finding in the design |
| 10 | Path closed, price licence | 90 days | Books equal fills daily | Rule changed: restart |
| 9 | 10 running | Verdict each | All cost lines in the report | Three candidates failed: pause a year |
| 16 | 100 resolved forecasts | Better than baseline in 3 topics | Scores recomputed from the log | None better after 300 |
| 7 | One registry | Five answers | Someone repeats one | No decision used them |
| 20 | Owner's loss number, professionals engaged | Closed or refused | All level 5 approvals present | Any rejection rule |
| 21 | Company owned | Three closes on time | Forecast within 10% | Runway under 8 weeks: rescue plan |
| 22 | 90-day baseline | Two of three gains inside the range | Compared with a group left alone | Customer or staff loss |
| 17 | 6 months of actuals | Error under 15% | Hidden when wrong | Not used |
| 15 | 20 clean repairs | One class automatic for 90 days | Rollback works unaided | One harmful change |
| 14 | An actual offer | One page | Matches a published example | No offer: do not build |
| 24 | Cover 1.75 for a year | Combined books | Failed case solvent | Cover under 1.50 |
| 25 | Measured classical limit | Yearly note | Baseline printed | Default |
| 26 | Trigger met | Old and new agree 30 days | Way back tested | Trigger gone |

## Money, risk, measure, way back

| Phase | Operating expenses a month | Risks | Success metrics | Rollback strategy |
|---|---:|---|---|---|
| 0 | 0 | Endless debate | Decided in a week | Nothing changed |
| 1 | 20 | Old design creeps in | Uptime, restore time | Delete the host |
| 2 | 0 | Lockout | Drill passed | Recovery codes |
| 4 | 5 | Terms, layout changes | Listings a week | Enter by hand |
| 11 | 10 | Rules too tight | Agreement rate | Previous rule version |
| 6 | 35 | Invented figures | Corrections per 100 | Model off, person reads |
| 12 | 50 to 150 | Confidentiality | Traced share | Spreadsheet |
| 13 | 0 | Stale rules | Lender answers | Mark as draft |
| 23 | 20 | Nobody wants it | Payments | Refund, close page |
| 8 | 0 | Migration error | Differences zero | Old ledger kept beside it |
| 18 | 0 | Alert fatigue | Use per week | Old pages |
| 3 | 0 | None large | Expiries missed: 0 | Password manager |
| 5 | 5 | Unused | Searches a week | Remove |
| 19 | Test fee once | Findings late | Open findings | n/a |
| 10 | Price licence | Taken for proof | Days unchanged | Off |
| 9 | 5 | Overfitting | Honest verdicts | Off |
| 16 | 1 | Few outcomes | Calibration | Freeze |
| 7 | 5 | Curiosity | Decisions informed | Off |
| 20 | Deal costs from their own pool | **Ruin** | Reasons on record | Before closing: walk. After: none |
| 21 | 50 to 150 | Mixed records | Forecast error | Company's own tools go on |
| 22 | Company's budget | Staff leave | Gains inside range | Undo one change |
| 17 | 0 | False comfort | Error | Hide |
| 15 | 20 to 100 | Safeguard weakened | Returned defects | Class back to propose |
| 14 | 0 | Unneeded | Used once | Delete |
| 24 | Company's budget | Debt stacks | Cover | Before closing: walk |
| 25 | 0 to 20 | Fashion | Honest note | n/a |
| 26 | By plan | Cost before income | Trigger holds | Version A |

## One developer, one phone

One task at a time, two agents at most. Three merges a week is a good week. Wave 1 is 28 tasks, so roughly **ten weeks of evenings** at that rate, if the assumption holds. Agents write quickly; the owner's reading, the outside world's answers and the two-week use tests set the pace. The ninety-day paper run and a purchase, usually many months, cannot be hurried by software.

If only four weeks were available: phases 0, 1, 4 and 11, with a spreadsheet for the rest. That is the smallest useful product.

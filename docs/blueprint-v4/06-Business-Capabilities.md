# 06 — Business Capabilities

The twenty-three organizations the brief wants the platform to be, and the
fourteen places it must weigh putting capital, mapped to capabilities, to
services and to a time. The mission that orders them is in
[01](01-Platform-Mission.md).

## 1. Verdict

- **Thirteen of the twenty-three belong in Version A: three kept as they
  are and ten built, most of them narrowly. Seven are designs that wait for
  a trigger. Three are deferred or declined in the brief's form.** About a
  third have code behind them today, all of it on the market-research side.
  The platform is nearest to being a quantitative research firm and a
  software engineering organization, and furthest from anything that deals
  with a counterparty.
- **Three of the twenty-three carry legal duties that software cannot
  discharge.** Managing other people's wealth, raising capital and advising
  on securities are regulated. The platform does research and drafting for
  the owner's own decisions, and nothing that would make it an adviser or a
  broker to anyone else (`OD-14`).
- **Capability is not the binding constraint. Evidence is.** Each row below
  names what would show that the capability earns, because a capability map
  without that column is a wish list.
- **Fourteen destinations for capital collapse into eight pools.** Six of the
  fourteen cannot receive real money in Version A at all, and saying so is
  part of the map.

## 2. What exists today

| Capability area | Evidence in the repository | State |
|---|---|---|
| Quantitative and investment research | Strategy, backtest, portfolio and risk crates; 31 agent manifests | IMPLEMENTED, TESTED, simulated only |
| Software engineering | Role agents, hooks, a gate, 1,085 commits in 25 days | Operating |
| Artificial intelligence | A capped gateway, a cost router, one provider | IMPLEMENTED, TESTED |
| Data intelligence | A source catalogue with licence records; ingestion; a world model | IMPLEMENTED, TESTED; no live feed deployed |
| Quantum research | A simulator path with a classical baseline | IMPLEMENTED, TESTED |
| Risk management | Market limits that are proven able to fire | IMPLEMENTED, TESTED |
| Everything that concerns a private company, a lender, an investor or a customer | — | Absent |

## 3. Design

```mermaid
flowchart LR
    subgraph KNOW["Knows"]
        K1["Data intelligence"]
        K2["Research: scientific, quantitative, investment"]
        K3["Artificial intelligence"]
    end
    subgraph BUILD["Builds"]
        B1["Software engineering"]
        B2["Digital products"]
        B3["Autonomous operations"]
    end
    subgraph OWN["Owns and allocates"]
        O1["Acquisition and corporate development"]
        O2["Portfolio operations and transformation"]
        O3["Holding company and funds"]
        O4["Capital and financial management"]
    end
    RISK["Enterprise risk: sees all, can only tighten"]
    KNOW --> BUILD
    KNOW --> OWN
    BUILD --> OWN
    OWN -->|"income"| KNOW
    RISK -.-> OWN
    RISK -.-> BUILD
```

The loop is the design. Knowing produces research and products. Products and
research earn first income. Income funds ownership. Ownership produces
private data that no competitor has, which improves knowing. Each arrow is a
claim to be tested, and the cheapest test of each is in the tables below.

## 4. Contracts

This document owns no events, paths or tables.

## 5. Brief coverage

### 5.1 The twenty-three organizations

`Position` is this review's: BUILD in the named Version, DESIGN now and build
on a trigger, DEFER, or DECLINE in the stated form.

| The brief's organization | What it means here | Position | Services | Evidence that it earns |
|---|---|---|---|---|
| Artificial intelligence company | Uses rented models well; does not train its own | BUILD in A | `svc.ai.gateway`, `svc.ai.evals` | Quality per dollar measured on its own tasks |
| Global intelligence organization | Reads lawful public sources and its own operations | BUILD in A, narrow | `svc.data.catalog`, `svc.data.ingest` | A decision changed by a source, recorded |
| Scientific research organization | Hypotheses with refutation tests, in a sandbox | BUILD in A | `svc.res.lab`, `svc.res.sandbox` | A result that survived an attempt to refute it |
| Quantitative research firm | The existing strategy and backtest stack | KEEP; few strategies run at once | `svc.fin.strategies`, `svc.sim.backtest` | One strategy through the whole proof ladder |
| Investment research organization | Public-market research for the owner's own account | KEEP | `svc.fin.strategies` | A public scored record of forecasts |
| Wealth management platform | The owner's own wealth only | DECLINE for anyone else | `svc.acct.capital` | The one number of [01](01-Platform-Mission.md) |
| Private equity research organization | Screening and analysis of private companies and funds | BUILD in A | `svc.acq.screening`, `svc.ops.funds` | Screens that rejected deals later shown to be poor |
| Investment holding company management platform | Consolidated reporting across owned companies | DESIGN; build at the second company | `svc.ops.holdco` | A consolidation that ties to each company's books |
| Venture capital research organization | Research only | DEFER to C | `svc.ops.funds` | — |
| Mergers and acquisitions organization | Analysis, modelling and document preparation; counsel and the owner transact | DESIGN; build with a live deal | `svc.acq.structuring` | A model that matched the closing statement |
| Corporate development organization | A maintained pipeline with a thesis | BUILD in A | `svc.acq.pipeline` | Time from first sight to a verdict |
| Business acquisition platform | The acquisition research plane | BUILD in A | `svc.acq.sourcing` to `svc.acq.diligence` | Cost per acquisition evaluated; reasons for each rejection |
| Portfolio company operating platform | Reporting, monitoring and planning for an owned company | DESIGN; build after a closing | `svc.ops.company` | Month-end close time; variances explained |
| Business transformation organization | Initiatives with a baseline and a measured result | DESIGN; build after a closing | `svc.ops.transformation` | An initiative's measured effect against its baseline |
| Capital sourcing organization | Research on lenders and investors; drafts for the owner | BUILD research in A; no outreach | `svc.acq.financing`, `svc.acq.relationships` | A lender's terms that matched the model's prediction |
| Financial management organization | Books, cash, tax set-aside, budgets | BUILD in A, real entries by the owner's door | `svc.acct.ledger`, `svc.acct.finops` | Books that reconcile to statements |
| Technology company | Products with customers | DESIGN; one experiment at a time | `svc.ops.ventures` | A paying customer |
| Software engineering organization | The delivery system that exists | KEEP, make cheaper | `svc.eng.factory`, `svc.eng.quality` | Cost per merged change |
| Data intelligence provider | Selling research or data the platform has the right to sell | DESIGN; an income experiment | `svc.ops.ventures` | A paying customer; a licence that permits resale |
| Quantum computing research laboratory | Research behind an entry test, on a simulator | DEFER | `svc.qnt.lab` | A measured benefit over the classical baseline |
| Digital product development company | Small products built by the factory | DESIGN; an income experiment | `svc.eng.factory`, `svc.ops.ventures` | Revenue above the product's cost |
| Autonomous operations center | Scheduled work, repair of approved fault classes, digests | BUILD in A, small | `svc.ctl.scheduler`, `svc.eng.healing` | Missed runs; owner-minutes per week |
| Enterprise risk management organization | One view of risk across every pool | BUILD in A | `svc.risk.enterprise` | A limit that fired before a loss |

Counts, from the Position column: 10 BUILD in Version A, 3 KEEP, 7 DESIGN
(holding company, mergers and acquisitions, portfolio operating platform,
transformation, technology company, data intelligence provider, digital
products), 2 DEFER (venture capital research, quantum laboratory) and 1
DECLINE in the brief's form (wealth management for anyone but the owner).

### 5.2 The fourteen destinations for capital and resources

The platform must continually evaluate whether capital and resources should
be allocated toward each of these. `Pool` is one of the eight in
[72](72-Enterprise-Capital-Allocation.md). `Real money in A` says whether
Version A can put real money there at all.

| Destination | Pool | What the platform can produce as evidence | Real money in A |
|---|---|---|---|
| Public market investments | Long-term investment capital; Short-term investment capital | Simulated record, scored forecasts, costs | No. Simulated; the owner may place trades in person (`OD-08`) |
| Private company acquisitions | Business acquisition capital | Screen, valuation, coverage, diligence findings | By the owner only, after `OD-02` |
| Private equity funds | Long-term investment capital | Manager and terms analysis from documents the owner receives | No. Needs accreditation and counsel |
| Venture capital opportunities | Long-term investment capital | Research only | No |
| Existing portfolio companies | Portfolio development capital | Initiative cases with a baseline | Only once a company is owned |
| New business creation | Experimental capital | A demand test with a spending cap | Small, capped experiments |
| Commercial software development | Research capital | Cost per change; a customer | Yes, as build cost |
| Artificial intelligence development | Research capital | Evaluation results per dollar | Yes, as model cost |
| Technology commercialization | Experimental capital | A licence check and a buyer | Small experiments |
| Real estate | Long-term investment capital | Not designed. Owner-occupied property inside a business purchase is modelled as part of that deal | No |
| Alternative investments | Long-term investment capital | Not designed | No |
| Research and development | Research capital | Hypotheses, experiments, results | Yes, inside the budget |
| Cash preservation | Protected reserves | The bill rate as hurdle; months of reserve | Yes. The default |
| Debt reduction | Protected reserves | The after-tax interest saved, compared as a certain return | Yes, once debt exists |

Cash preservation is the default row, not the last resort. A proposal that
does not beat it after cost, tax and risk is declined, and the decline is
recorded.

## 6. Controls and authorization

| Capability | Highest level alone | What is always the owner's |
|---|---|---|
| Research, analysis, simulation, drafting | L2 | — |
| Internal operations and approved repairs | L3 | A new class of repair |
| Simulated financial operations | L4 | Any change to a limit |
| Anything with a counterparty, a signature, a payment or a filing | L5 | All of it |

Three capabilities are fenced by law as well as by level. The platform does
not give investment advice to others, does not solicit investors and does not
hold itself out as a lender or broker. A design that needs one of these
stops and goes to counsel ([90](90-Compliance-Governance.md)).

## 7. Cost and value

Twenty-three organizations at once would cost more than any budget in
[93](93-FinOps.md). The map's value is permission to leave ten of them as
designs or deferrals. The thirteen in Version A share one database, one
process and one gateway, so their marginal cost is model tokens and the
owner's attention.

## 8. Validation

- Each BUILD row has an evidence column. At each quarterly review the
  evidence is produced or the row moves to DESIGN.
- The counts in section 5.1 are a judgement, restated in
  [99](99-Architecture-Scorecard.md) as scores with reasons.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| A design row is built because an agent session had capacity | Work with no use yet crowds out work with one | The roadmap's entry criteria; its switch stays off |
| A research output is used as advice by someone else | Regulatory exposure | Nothing is published without a licence and counsel check ([71](71-Revenue-Generation.md)) |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-13 | Does the owner want real estate and alternative investments designed at all, or left as declined? | Owner | Phase 22 |
| Q-14 | Which one income experiment runs first: a research product, a service, or a small software product? | Owner, on the ranking in [71](71-Revenue-Generation.md) | Phase 8 |

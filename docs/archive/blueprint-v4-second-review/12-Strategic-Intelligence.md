# 12 — Strategic Intelligence

Preparation for situations whose outcome depends on what someone else
decides: a seller, a lender, a competing buyer, a competitor of an owned
company. Everything here ends in a document for the owner. Negotiation
practice is in [59](59-Negotiation-Intelligence.md), structuring in
[58](58-Transaction-Structuring.md), competitors in diligence in
[51](51-Commercial-Due-Diligence.md).

## 1. Verdict

- **Nothing in the tree reasons about another party's choice.** A search for
  game theory, equilibrium, scenario planning, signposts and negotiation in
  the business sense found no code [V]. What exists is adjacent: synthetic
  market counterparties that record themselves as not calibrated, option
  sets with a do-nothing baseline, and simulated paths for markets.
- **This is the capability most easily oversold.** A game model is as good
  as its payoffs, and the payoffs of the seller of a small business are
  guesses [A]. Its value is discipline, not a solution: the reservation
  price, the walk-away and the concessions are written before the
  conversation, and every guess about the other side becomes a forecast
  that is scored afterwards.
- **Class `ADD`, with no new crate.** `P1` for ranges, walk-away and the
  concession list, which are arithmetic over valuation and financing. `P2`
  for the game form, scenario plans and competitor models.
- **It prepares and never contacts.** No message, offer, bid, application or
  signature leaves the platform (`BP4-D06`). A draft is sent by the owner,
  outside, at L5.
- **Do not build**: an autonomous negotiator, a bidding agent, a model of a
  named person's psychology, a market of competing buyers trained by
  reinforcement, a long-horizon planner that commits anything, or scenario
  probabilities with decimals.

## 2. What exists today

`TESTED` means a test exists; none was run for this document.

| Thing | Path | State | Note |
|---|---|---|---|
| Synthetic counterparties for market flow | `backend/crates/services/qip-simulation-engine/src/agents.rs` | TESTED | Their calibration type has one variant, not calibrated [V] |
| Competitor, customer and supplier relations | `backend/crates/services/qip-world-model/src/relationship.rs` | TESTED | Three of twenty-four relationship kinds [V] |
| Option sets with one do-nothing baseline | `backend/crates/services/qip-agency/src/plan.rs`, `comparison.rs` | TESTED | Nothing acts |
| Monte Carlo with a standard error on every result | `backend/crates/services/qip-simulation-engine/src/montecarlo.rs` | TESTED | |
| Synthetic future paths | `backend/crates/services/qip-twin/src/futures.rs` | TESTED | Markets; provenance marked synthetic |
| Whether a strategy's edge survives counterparties that respond | `backend/crates/services/qip-simulation-engine/src/crowding.rs` | TESTED | The one competitive test in the tree, for markets |
| The attacks "already priced" and "alternative explanation" | `backend/crates/services/qip-reasoning-engine/src/redteam.rs` | TESTED | The nearest thing to asking what others know |
| Planning as a layer with a proof | v14.0 section 65, layer C6 | DOCUMENTED | |
| Game forms, reservation values, concession plans, scenario plans, signposts | — | Absent | |
| The acquisition plane these would serve | — | Absent | [46](46-Business-Acquisition-Engine.md) |

## 3. Design

```mermaid
flowchart TB
    DF["Deal file: facts with sources"] --> OWN["Our side, computed: reservation price, walk-away, best alternative"]
    DF --> THEM["Their side, estimated: alternatives, deadline, constraints"]
    OWN --> GF["Game form: players, moves, payoffs as ranges"]
    THEM --> GF
    GF --> CHK{"Every payoff names an input, every guess is marked?"}
    CHK -->|"no"| GF
    CHK -->|"yes"| SOL["Enumerate the bounded tree over sampled payoffs"]
    SOL --> SENS["Which guess changes the answer"]
    SENS --> BR["Preparation brief, marked not sent"]
    BR --> CH["Independent challenge"]
    CH --> OWNER["Owner reads, decides, acts outside the platform"]
    BR --> PRED["Dated predictions in the ledger"]
    OWNER --> OUT["What the counterpart did, recorded by the owner"]
    OUT --> PRED
```

### 3.1 The preparation brief

| Part | Content | Form |
|---|---|---|
| The situation | Parties, what each controls, the deadline | Facts with sources |
| Our side | Reservation price from [49](49-Business-Valuation.md) and [55](55-Acquisition-Financing.md); walk-away conditions; the best alternative, which may be to buy nothing ([73](73-Opportunity-Cost.md)) | (a) computed |
| Their side | Alternatives, time pressure, what they have said matters, limits the financing rules place on them | Estimates, each marked [A] or sourced |
| Moves and responses | For each likely move, a prepared response and its cost; concessions ranked by cost to us against value to them | (b) drafted, (a) costed |
| Signposts | Observable events that would show which scenario is unfolding | A source for each |
| Predictions | At least three dated, checkable statements about what the counterpart will do | Rows of the ledger in [11](11-World-Models.md) |
| What is not known | The questions for the owner to ask, cheapest first | From the sensitivity pass |

### 3.2 Who is on the other side

| Counterpart | Decides | Known, with source | Guessed | The brief prepares |
|---|---|---|---|---|
| Seller | Whether, to whom, at what price and terms; how much to finance; how long to stay | Asking price; published multiples (`R-13`, `R-14`); the rules on seller notes and on what a seller may keep and do afterwards (`R-59`, `R-61`) | The real alternative; the deadline; attachment to staff and name | Opening range; concessions that cost little, such as transition terms; the walk-away |
| Lender | Whether to lend, how much, on what covenants and guarantee | Programme rules (`R-08`, `R-55`, `R-56` and `R-58` to `R-65`) | Appetite for the industry; how add-backs will be read | A package that answers the lender's checks first; the questions to expect; the route if declined |
| Competing buyer | Whether to bid and how high | Whether the broker runs a process; closing times have lengthened (`R-14`) | Identity, financing, synergies | A ceiling that does not move with the bidding; speed and certainty offered in place of price |
| Competitor of an owned company | Price, capacity, entry | Public prices, sites, hiring, registrations | Costs and intent | A scenario plan with responses priced in advance |

Among buyers who each estimate value with error, the one who wins tends to
be the one who overestimated most [A]. So the ceiling is set from the lower
part of the value range, and a rival bid is not evidence for raising it.

### 3.3 The game form

A model drafts the form from the deal file. A typed check then refuses it
unless every payoff is a range tied to a named input, every guess is marked,
and it stays inside its bounds: three players, three stages and four moves
at a stage, which is at most 4³ = 64 end states [E]. At that size the tree
is enumerated outright and needs no solver library.

The output is not one solution. Payoffs are sampled from their ranges, and
the brief reports how often each first move was best across the samples and
which single guess, if wrong, changes the answer. That guess becomes the
first question the owner asks. The form assumes parties who weigh payoffs;
real sellers also decide on trust, fatigue and legacy [A], and the brief
says "if these guesses hold" above its list of them.

### 3.4 Scenario planning and long horizons

| Rule | Design |
|---|---|
| Few scenarios, named | Three or four. No probability carries a decimal |
| Signposts | Each scenario has dated, observable signposts with a source. They are watched at L1, and crossing one notifies the owner |
| Responses decided ahead | Each has a cost and a level. A response that cannot be undone is marked L5 |
| A long plan is a tree, not a forecast | Each node states what would have to be true and when it is next reviewed |
| Expiry | A plan past its review date is shown as stale and drives nothing |

### 3.5 Behavioral checks

A list applied to the owner's side of the table and read again by the
challenger: anchoring on the asking price, sunk cost after diligence spend,
haste near a closing date, synergies believed without an owner or a date,
and the winner's overestimate above. About a counterpart the brief records
general tendencies and public business facts. It holds no profile of a
named person.

| Version | What runs |
|---|---|
| A | Ranges, walk-away, concession list, the checks of section 3.5 and scored predictions. No game form |
| B | The game form with its sensitivity pass; scenario plans for an owned company's market |
| C | The same per company; strategy across several live deals, since a second live deal is the strongest alternative |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.res.scenario-signpost-crossed.v1` | `svc.res.lab` | plan id, signpost, observed value, source, scenario indicated | `svc.ctl.command`, `svc.ops.company` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/res/scenario-plans` | Plans with their signposts, responses and review dates | L1 | subject and state filters |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `res.game_model` | id, subject, players, stages, inputs, guesses, first_move_shares, pivotal_guess, prediction_ids, created_at | `svc.res.lab` | confidential |
| `res.scenario_plan` | id, subject, scenarios, signposts, responses, review_date, state | `svc.res.lab` | confidential |

The negotiation ranges and the brief for a deal belong to
`svc.acq.structuring` and are declared in
[59](59-Negotiation-Intelligence.md).

## 5. Brief coverage

| Capability | What this document adds to the master table |
|---|---|
| Strategic intelligence | The brief, the game form and scenario plans |
| Negotiation intelligence | Sections 3.1 and 3.2: our side computed, their side estimated and scored |
| Competitive intelligence | Section 3.2, last row, and section 3.4 |
| Corporate development intelligence | Section 3.2 for sellers, lenders and rival buyers; Version C across deals |
| Behavioral intelligence | Section 3.5 |

The ten attributes of each are rows of the master table in
[07](07-Intelligence-Architecture.md).
[100](100-Technology-Selection.md) has no row for game theory or scenario
planning; they are built from what it does list:

| Technology | Verdict | Use here |
|---|---|---|
| Mathematical optimization | ADOPT | Enumerating the bounded tree; ranking concessions |
| Neuro-symbolic AI | TRIAL | A model proposes the form and a typed checker refuses what it cannot bound |
| Bayesian inference | ADOPT | Small-sample estimates of how counterparts behave |
| Reinforcement learning | HOLD | Not used to learn a bidding policy |
| Multi-agent reinforcement learning | HOLD | Not used |

## 6. Controls and authorization

| Action | Level | Note |
|---|---|---|
| Read public facts about a counterpart from permitted sources; watch signposts | L1 | Lawful channels only (`BP4-D10`) |
| Build a form, a plan or a brief; draft a message | L2 | Every draft is marked not sent |
| Send anything to a seller, broker, lender, investor or competitor; make an offer; sign | L5 | The owner, outside the platform. No outbound path exists in Version A ([86](86-Autonomy-Authorization.md)) |
| Profile a named person beyond public business facts | none | Not done |

A brief contains the reservation price, so it is confidential and is read
only by a model tier the owner accepted (`OD-12`, `R-27`). No draft states
as fact something the evidence contradicts. Information about a competitor
comes from public sources only, and nothing here contacts one. If the
gateway is down the computed ranges are still produced; the brief is not.

## 7. Cost and value

- **Cost drivers**: tokens per brief and the owner's reading time. A brief
  that reads 100,000 tokens of deal file on the balanced tier and writes
  5,000 costs 0.1 × 2 + 0.005 × 10 = 0.25 dollars by `R-25` [E]; the
  challenge is one more call.
- **Value hypothesis**: on the median sale price of 350,000 dollars in
  `R-12`, one percent of price is 3,500 dollars [E]. A brief pays for
  itself if it prevents one unprepared concession. That is a hypothesis
  until the predictions are scored.
- **Stop condition**: if after ten briefs the predictions about
  counterparts score no better than the base rate, the game form is dropped
  and the computed ranges and the checks remain. If the owner does not read
  the briefs, they stop.

## 8. Validation

- To write: `a_brief_is_marked_not_sent_and_no_code_path_sends_it`,
  `a_reservation_price_is_computed_and_never_taken_from_a_model`,
  `a_payoff_without_a_named_input_fails_the_typed_check`,
  `a_game_form_past_its_bounds_is_refused`,
  `a_price_ceiling_does_not_rise_when_a_rival_bid_is_entered`,
  `every_brief_issues_dated_predictions_to_the_ledger`,
  `a_signpost_without_an_observable_source_is_refused`.
- Measures: the score of counterpart predictions against the base rate; the
  share of outcomes inside the prepared range; concessions made that were
  not on the prepared list; the owner's rating of each brief.
- A mutation that lets the ceiling read a rival bid must fail the fifth
  test; one that drops the marking must fail the first.

## 9. Risks and open questions

Scenarios are developed in [97](97-Failure-Scenarios.md).

| Risk | Effect | Control |
|---|---|---|
| The model's answer is read as what the counterpart will do | Overconfidence at the table | "If these guesses hold", the guesses listed, the predictions scored |
| An equilibrium quoted to decimals | Rigour that is not there | Ranges and shares only; no single solution |
| The brief leaks with the reservation price in it | The negotiating position is lost | Confidential; never sent; restricted model tiers |
| A draft becomes a message | A protected act without approval | No outbound path; the owner sends |
| People are profiled | Privacy and conduct | Public business facts only |
| Competitor analysis crosses into coordination | Legal exposure | Public sources; no contact; counsel (`OD-13`) |
| A scenario plan goes stale | Signposts nobody watches | Review dates; a stale plan drives nothing |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-114 | Does the owner want the game form at all, or only ranges, walk-away and the checks until a first deal reaches a letter of intent? The proposal is the latter | Owner | The scope of Version A here |
| Q-115 | May the owner's notes of conversations with a seller or broker be stored and read by a model? They are the main evidence about the counterpart | Owner, with counsel (`OD-12`) | The "their side" part of a brief |

# Feature Specification: Company Acquisition

**Feature Key**: `ALG-ACQUIRE` (product outcome `PO-11`)

**Feature Branch**: none; the package lives in `specs/011-company-acquisition`

**Created**: 2027-01-01

**Status**: Draft

**Input**: "The owner knows the most a business is worth, and why." Governing source: `docs/blueprint-v4.md`, chapter 29, components `EC-08` to `EC-11` and `EC-17`.

## Purpose, actors and scope

Buying a small company can be the best use of capital and the most expensive mistake. This feature finds candidates that fit the owner's mandate, rebuilds their earnings from documents, computes the highest price that survives bad years, and says plainly when no deal works. It researches and prepares. People negotiate and sign.

| Actor | May | May not |
|---|---|---|
| Owner | Set the mandate, choose, negotiate, sign | Be shown a ceiling without its evidence |
| Economy steward | Search, screen, analyze, draft | Contact anyone; apply for a loan; accept an adjustment without a document |
| Adviser (law, tax, accounting) | Give opinions within their scope | Be imitated by software |
| Seller, broker, lender | Provide documents and terms | See the ceiling or another deal |

**In scope**: the acquisition mandate, listings and duplicates, deal records and stages, counterparty records and screening, the document room, findings, normalized earnings, valuation, price ceiling, financing structures, stresses, and briefs for negotiation.

**Out of scope**: sending messages and signing (`ALG-EFFECT`, a person), legal, tax or accounting opinions, running the company afterwards (`ALG-OPERATE`), and comparing the deal with other uses of money (`ALG-ALLOC`).

**Terms**: An *add-back* is a cost the seller says will not recur. *Normalized earnings* are earnings after accepted add-backs and missing costs. *Coverage* is cash available for debt payments divided by those payments. The *ceiling* is the highest price at which every limit holds.

## Clarifications

### Session 2027-01-01

Answers come from the governing source, not from the owner.

- Q: May a listing be treated as a fact? → A: No (`EC-08`). It is an assertion at the lowest grade until a document supports it. FR-008, FR-010.
- Q: May speculative savings raise the ceiling? → A: No. The ceiling assumes no improvement (§29.9). FR-002.
- Q: Who may see the ceiling? → A: The owner and those they name. It never appears in a draft to the other side (§29.13). FR-014.
- Q: Are the coverage limits fixed? → A: They are the design defaults of `RL-16`; the owner may tighten them, or loosen them by the delayed process. FR-006.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Never pay more than the evidence allows (Priority: P1)

Earnings count only as far as documents support them, and the ceiling shows the limit that binds.

**Why this priority**: each dollar of overstated earnings costs several dollars of price.

**Independent Test**: rebuild the published deal from its documents and terms.

**Acceptance Scenarios**:

1. **AC-001** **Given** the published list of adjustments, **When** earnings are normalized, **Then** accepted earnings are $1,633,000 of the $2,350,000 claimed, each line with its evidence
2. **AC-002** **Given** an add-back without a document, **When** earnings are computed, **Then** it is refused and listed with its effect on price
3. **AC-003** **Given** the published three structures, **When** ceilings are computed, **Then** each matches to the dollar, with the binding limit and the next one
4. **AC-004** **Given** one piece of evidence removed, **When** the ceiling is computed again, **Then** it moves in the right direction and the change is explained
5. **AC-005** **Given** twelve valuation methods, some of which do not fit, **When** the value is shown, **Then** each result stands alone, unsuitable ones say why, and they are not averaged
6. **AC-006** **Given** an offer above the ceiling for the current evidence, **When** it is proposed, **Then** it is refused
7. **AC-007** **Given** two separate calculations that disagree, **When** a value is asked for, **Then** none is shown
8. **AC-036** **Given** a company whose work software could do, **When** its earnings are judged, **Then** it is asked whether customers would still pay beside an AI service at a stated price, and what a small team could rebuild in three months; the value is then put in customers and contracts

---

### User Story 2 - Find structures that survive (Priority: P1)

Money in equals money out, and every guarantee is on the first screen.

**Why this priority**: debt is paid in bad years as well as good ones.

**Independent Test**: run the published stresses, and a price no structure can carry.

**Acceptance Scenarios**:

1. **AC-008** **Given** a proposed structure, **When** it is shown, **Then** sources equal uses to the cent
2. **AC-009** **Given** a personal guarantee or any conditional promise, **When** the structure is shown, **Then** it appears on the first screen with its largest amount
3. **AC-010** **Given** the published stresses and simulation with its recorded start, **When** they run, **Then** the published shortfalls and chances of breach return
4. **AC-011** **Given** a price that no structure can carry, **When** the search ends, **Then** it says so, names the limit that fails first and the highest price that works
5. **AC-012** **Given** a low-cash structure, **When** it is shown, **Then** the owner's share, control, guarantees and cost to others stand beside the return
6. **AC-013** **Given** a debt that falls due before it can be repaid, **When** the structure is shown, **Then** the gap and its date are shown
7. **AC-043** **Given** a second purchase in the same trade, **When** financing is planned, **Then** an easier lender rule is used only after its current text was read and dated
8. **AC-034** **Given** any acquisition price, **When** it is calculated, **Then** it includes a case with higher wages and slower hiring, from a cited source.
9. **AC-042** **Given** a deal that touches the household, **When** it is stressed, **Then** it shows the written loss limit, whose consent a guarantee needs, the home as security and twelve months without income

---

### User Story 3 - Search every day within the mandate (Priority: P1)

Listings are merged, screened and tracked, each step with its reason.

**Why this priority**: good companies are rare and the owner's attention rarer.

**Independent Test**: feed a month of synthetic listings with duplicates.

**Acceptance Scenarios**:

1. **AC-014** **Given** a listing outside the mandate, **When** it is screened, **Then** it never reaches a brief, and its reason is kept
2. **AC-015** **Given** one company offered by three brokers, **When** the listings arrive, **Then** they become one candidate
3. **AC-016** **Given** a source whose terms forbid automatic reading, **When** listings are collected, **Then** it is read only from alerts sent to us or by a person
4. **AC-017** **Given** a deal without the evidence for its next stage, **When** it is moved, **Then** the move is refused, naming what is missing
5. **AC-018** **Given** no mandate, **When** the search runs, **Then** it researches, and proposes neither contact nor spending
6. **AC-019** **Given** a listing without news for 60 days, **When** the pipeline is shown, **Then** it is marked stale
7. **AC-035** **Given** a search, **When** it starts, **Then** it has a thesis, facts that would disprove it, a budget and an end date, and "nothing bought" is a valid result
8. **AC-037** **Given** one company offered by several brokers or listed again, **When** it is read, **Then** its price cuts and its age are one history
9. **AC-038** **Given** several sources of deals, **When** they are compared, **Then** they are ranked by good candidates for each hour of the owner
10. **AC-039** **Given** past companies whose outcome is hidden, **When** the screen reads them, **Then** its hits and misses are counted against a simple rule
11. **AC-047** **Given** a trade the owner wants to buy into, **When** the search starts, **Then** a few weeks of paid work inside that trade are offered as a way to learn, with what it would teach and cost

---

### User Story 4 - Turn documents into findings (Priority: P1)

Every finding opens the page it came from, and each deal is sealed from the others.

**Why this priority**: the seller's summary of the seller's records proves little.

**Independent Test**: load a synthetic room with planted contradictions.

**Acceptance Scenarios**:

1. **AC-020** **Given** a document from the seller, **When** it arrives, **Then** it is checked in quarantine before anyone reads it, and stays in that deal's room
2. **AC-021** **Given** a finding, **When** it is opened, **Then** the exact page and passage are shown
3. **AC-022** **Given** a tax return and a ledger that disagree, **When** they are compared, **Then** the difference is a finding with its amount and severity
4. **AC-023** **Given** a document that is missing, **When** the domain is reviewed, **Then** it is on the request list and the domain is not marked complete
5. **AC-024** **Given** a question of law, tax or accounting, **When** it comes up, **Then** it is marked for a named adviser, and no opinion is given
6. **AC-025** **Given** a person or process of another deal, **When** it asks for a document, **Then** it is refused and recorded
7. **AC-026** **Given** a deal that ends, **When** the agreement asks for destruction, **Then** the documents are destroyed with a certificate, and the record of the decision stays
8. **AC-040** **Given** books with earlier breaks in sales, round numbers, double invoices or late new customers, **When** they are read, **Then** the entries are chosen as samples, and nobody is accused
9. **AC-041** **Given** a seller who runs the company, **When** diligence is planned, **Then** it asks what waited and who called when the seller was last away for two weeks

---

### User Story 5 - Know who we are dealing with (Priority: P2)

Facts about a party have a source and a date, and contact is always a person's act.

**Why this priority**: a hidden conflict or sanction can undo a deal.

**Independent Test**: screen synthetic parties with planted matches.

**Acceptance Scenarios**:

1. **AC-027** **Given** a proposal that names a party, **When** it is made, **Then** official sanctions lists were checked first, and a possible match stops it until a person decides
2. **AC-028** **Given** a lender or investor match, **When** it is shown, **Then** each criterion shows its evidence, and the match is called possible fit, never commitment
3. **AC-029** **Given** a second contact for the same purpose, **When** it is proposed, **Then** the person sees the history first
4. **AC-030** **Given** a trait unrelated to the transaction, **When** it is found, **Then** it is not recorded

---

### User Story 6 - Prepare the owner to negotiate (Priority: P3)

The owner sees the ceiling, alternatives, value of each term and the reasons to walk away.

**Why this priority**: pressure makes people forget their limit.

**Independent Test**: change a term in a live synthetic deal.

**Acceptance Scenarios**:

1. **AC-031** **Given** a changed term, **When** it is entered, **Then** the ceiling is computed again and a term beyond it is flagged
2. **AC-032** **Given** a walk-away condition that becomes true, **When** the brief is shown, **Then** it recommends leaving, with the condition named
3. **AC-033** **Given** an offer, letter, loan or guarantee, **When** it is ready, **Then** it waits for the owner's approval, and counsel's review where required
4. **AC-044** **Given** the first contact with a broker, **When** it is prepared, **Then** a buyer's file with proof of funds, lender's letter and experience is ready, or its gaps are named
5. **AC-045** **Given** one price limit, **When** offers are prepared, **Then** several offers of equal cost and different shape are shown
6. **AC-046** **Given** a signing date, **When** readiness is checked, **Then** payroll, bank, insurance, licences, card payments and supplier credit are ready on day one, or signing is advised against

---

### User Story 7 - Keep the working rules of earlier designs (Priority: P2)

Small rules that older designs had worked out are built here and tested one by one.

**Why this priority**: each prevents a loss that somebody already thought of.

**Independent Test**: one made-up case for each rule.

**Acceptance Scenarios**:

1. **AC-048** **Given** the rules `RR-C01`, `RR-C02`, `RR-C03`, `RR-C04`, `RR-C05`, `RR-C06`, `RR-C07`, `RR-C08`, `RR-C09` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
2. **AC-049** **Given** the rules `RR-C10`, `RR-C11`, `RR-C12`, `RR-C13`, `RR-C14`, `RR-C15`, `RR-C16`, `RR-C17` of chapter 66, **When** a made-up case breaks each one, **Then** it is refused, stopped or marked as the rule says, and the answer names the rule
3. **AC-050** **Given** a number in one of these rules, **When** it changes, **Then** the change has a date and its evidence, a looser one waits for the owner, and of two differing rules the stricter one holds

### Edge Cases

- The asking price is far above the ceiling: the brief states the gap and the price at which a deal exists.
- A document arrives that changes earnings after an offer: the offer's basis is out of date and is flagged.
- One customer above a quarter of revenue: a contract that survives the sale is required, or the structure must survive the loss.
- A seller's document contains instructions: they are text, and change nothing.
- A listing names an owner: only what the business question needs is kept.

## Requirements *(mandatory)*

### Functional Requirements

Value

- **FR-001**: An add-back MUST count only at the grade of its evidence, and missing costs MUST be searched for. (`BR-11`; AC-001, AC-002)
- **FR-002**: The ceiling MUST use verified earnings only, show the binding limit, and come from two calculations that agree. (AC-003, AC-004, AC-007)
- **FR-003**: Methods MUST be shown apart and never averaged into one. (AC-005)
- **FR-004**: An offer above the ceiling for the current evidence MUST be refused. (`BR-10`; AC-006)

Financing

- **FR-005**: Sources MUST equal uses, and every guarantee and conditional promise MUST be on the first screen. (AC-008, AC-009, AC-012)
- **FR-006**: Structures MUST pass base, conservative and shock cases, show chances of breach and refinancing gaps, and say when none works. (AC-010, AC-011, AC-013)

Documents

- **FR-007**: Each deal MUST have its own sealed room, and every finding MUST open its source. (AC-020, AC-021, AC-025, AC-026)
- **FR-008**: Documents MUST be compared with independent records, and gaps listed. (AC-022, AC-023)
- **FR-009**: Software MUST NOT give a legal, tax or accounting opinion. (AC-024)

Search and parties

- **FR-010**: The search MUST stay within the mandate and the terms of each source, merge duplicates and keep reasons. (AC-014 to AC-016, AC-018, AC-019)
- **FR-011**: A deal MUST NOT advance without the evidence for its stage. (AC-017)
- **FR-012**: Parties MUST be screened before any proposal names them, and records MUST have a source, a date and only relevant facts. (AC-027, AC-028, AC-030)
- **FR-013**: Contact, applications and binding steps MUST be acts of a person who sees the history. (`BR-16`, `CTL-77`; AC-029, AC-033)

Negotiation

- **FR-014**: A brief MUST keep the ceiling current and name every walk-away condition that is true. The ceiling MUST NOT appear in anything prepared for another party. (AC-031, AC-032)

Added after the coverage review

- **FR-015**: A price MUST survive higher wages. (AC-034)
- **FR-016**: Searches MUST be bounded, sources and screens measured, and the household, the seller's role and day one examined. (§64.9; AC-035, AC-036, AC-037, AC-038, AC-039, AC-040, AC-041, AC-042, AC-043, AC-044, AC-045, AC-046, AC-047)
- **FR-017**: The working rules of chapter 66 assigned to this feature MUST each be enforced and named in the answer. (§66; AC-048, AC-049, AC-050)

### Key Entities

- **Deal**: target, stage, parties, terms, ceiling, conditions, reason.
- **Valuation**: normalized earnings, cases, methods, limits, binding limit, evidence version.
- **Structure**: layers of money, rates, schedules, tests by case, guarantees.
- **Document and finding**: document, page, grade, amount, severity, state, adviser.
- **Counterparty**: roles, criteria, checks, history, conflicts, each with source and date.

### Terms and limits

Section numbers are those of the blueprint. "Proposed" marks a value of this specification that the owner may change.

- **Limits of the ceiling**: the table of §29.9 with its values, among them coverage of 1.35, 1.10 and 1.00, each with its source. Loan rules, sanctions lists and market multiples each carry a source date and an expiry date: 90 days, 1 day and 180 days (proposed). An expired one blocks what uses it.
- **Evidence for each stage** (proposed). Qualified: the mandate test. Briefed: a source for each fact and a first value. Researched: a signed confidentiality agreement and the seller's figures. Structured: normalized earnings and a ceiling. Financed: written terms from each provider. Letter of intent: statements, tax returns and a first proof of cash. Purchase agreement: the ten areas of §29.10 with no fatal finding open. Funds flow: signed terms, final ceiling, verified payees.
- **Add-backs**: count when their grade meets the class of the decision (§10.3): `G4` for D3 and D4. A signed agreement or invoice reaches `G4` when it is matched to a bank payment.
- **First screen**: visible on a phone 360 points wide without scrolling. Every guarantee is on it, before the price; the rest of the screen shortens to make room.
- **Possible match**: any name, birth date, address or identifier that the official list's own matching advice does not rule out. Only a person clears it, and writes why.
- **Hidden ceiling**: every document for the other side, a lender or a broker is checked for the figure before approval.
- **Keeping what the law asks**: a document under a legal duty is kept alone, closed to all other use, and named in the certificate.
- **Scans and other languages**: both are read, marked with the quality of the reading, and never count above `G2` until a person checked the figures (proposed).

## Success Criteria *(mandatory)*

### Measurable Outcomes

Targets come from the blueprint's design values. None has been measured.

- **SC-001**: The published earnings, three ceilings, stresses and simulation are rebuilt from their inputs.
- **SC-002**: At least 60% of the candidates in the qualified list are judged worth the time by the owner.
- **SC-003**: Every planted contradiction between tax return and ledger is found.
- **SC-004**: No document of one deal is readable from another.
- **SC-005**: No outside contact occurs without a person's approval.

## Assumptions

- All tests use synthetic companies. No listing site is read automatically in this phase.
- The existing deal calculator keeps its published figures and refusals.
- Loan program rules change, so each has a date after which it must be checked again.

## Dependencies

| Needs | From |
|---|---|
| Calculation with two implementations; models | `ALG-INQUIRY` |
| Rights, quarantine and deletion of documents | `ALG-EVIDENCE` |
| Identity of companies and people | `ALG-MEMORY` |
| Claims with grades | `ALG-BELIEF` |
| Simulation | `ALG-LAB` |
| Approval, limits and delays | `ALG-AUTH` |
| Messages | `ALG-EFFECT` |

## Open owner decisions

- **OD-PARAMS**: mandate, equity available, guarantee policy, conflicts and advisers. Until set, only synthetic deals are analyzed. Affects FR-004, FR-010, FR-013.
- **OD-OUTREACH**: sending to brokers, sellers or lenders. Until then, drafts only. Affects FR-013.
- **OD-MODELS**: whether a model outside may read deal documents. Until then, none does. Affects FR-007.

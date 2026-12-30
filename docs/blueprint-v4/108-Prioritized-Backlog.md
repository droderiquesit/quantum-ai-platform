# 108. Prioritized backlog

> [Blueprint v4](README.md). Built today: nothing started. Authority: owner picks.

## Epics

| Epic | Phase | Value | Risk cut | Rank |
|---|---|---|---|---:|
| E1 Second barrier on the venue login | 0 | None | Medium, and cheap | 6 |
| E2 One host, one restore | 1 | Enables | High | 1 |
| E3 Real listings in | 4 | High | Low | 2 |
| E4 Screen and card | 11 | High | Medium | 3 |
| E5 Sign-in and approvals | 2 | Enables | High | 4 |
| E6 Read documents safely | 6, 12 | High | Medium | 5 |
| E7 Value and finance | 12, 13 | High | High | 7 |
| E8 First paying customer | 23 | High | Low | 8 |
| E9 Books by entity | 8 | Enables | High | 9 |
| E10 Subtract | 0 onward | Medium | Medium | Always one open |

## Features and user stories, waves 1 and 2

| Feature | User story | Done when |
|---|---|---|
| F1.1 Host check for venue adapter | As owner I want a real venue address to be refused under paper, so that a typing error cannot even sign in | A production-like address stops the process; a listed sandbox passes; the test fails if the check is removed |
| F2.1 Deploy script | As owner I want one command to bring up a new host | Fresh host to working page, twice |
| F2.2 Backup and restore | As owner I want to lose the host and lose at most an hour | Restore drill recorded |
| F3.1 Mail intake | As owner I forward alerts and see listings | Three senders, 98% of fields right |
| F3.2 Duplicate listings | As owner I see one card for one company | 20 known pairs joined, none wrongly |
| F4.1 Rules with reasons | As owner I read why it was rejected | Each of seven rules has a passing and a failing case |
| F4.2 Deal card | As owner I decide in 30 seconds on a phone | Labels visible, ages visible |
| F4.3 Agree or not | As owner I correct the machine | Agreement rate on the page |
| F5.1 Passkey approval | As owner I approve exactly what I read | Changed text is refused |
| F6.1 Two readings | As owner I trust a figure because it was found twice | Disagreements go to me; planted gap gives "missing", not a number |
| F6.2 Confidentiality flag | As owner I cannot send a barred file by accident | Default blocks |
| F7.1 Valuation and flip points | As owner I see the most I should pay | Equals `deal_model.py` to the cent on ten golden deals |
| F7.2 Structures and stress | As owner I see six ways to finance and why each fails | Five rejection rules each fire in a test |
| F7.3 Lender list | As owner I call five suitable lenders | Reasons and dates shown |
| F8.1 Report for a stranger | As a buyer I send a listing and receive a checked page | Ten buyers asked before it is built |
| F9.1 Entity on postings | As owner I see each company's books alone | A posting without an entity does not compile or is refused |

## Engineering tasks, first two epics

| Task | Files | Size |
|---|---|---|
| T1 Add allowed sandbox hosts as a compiled list; refuse others when the ceiling is paper | `qip-edge-node/src/venue.rs` | Half a day |
| T2 Tests: production host refused, sandbox admitted, address tricks (user part, port, suffix) refused; mutation check | Same crate, `tests/` | Half a day |
| T3 Review by the security role, and a note in the edge documents | `docs/security` | Small |
| T4 Remove or wire the inert `venue_adapter_type` variable | `infrastructure/terraform` | Small |
| T5 Single-host compose file from existing images, outbound list | new `infrastructure/single-host/` | One day |
| T6 Hourly encrypted copy of log and files to a second provider | same | Half a day |
| T7 Restore script that replays and compares | `scripts/` | One day |
| T8 Refuse to start with an in-memory event log outside tests | deep brain `main.rs` | Half a day |

"Size" is a guess at agent work plus review.

## Engineering tasks for the deal desk

T9 crate with listing type and fingerprint. T10 seven rules as data. T11 stage machine that refuses skipped stages. T12 valuation. T13 structures and stress. T14 golden deals. T15 routes. T16 card. T17 agreement page. Each is one branch.

```mermaid
flowchart LR
  T1 --> T2 --> T3
  T5 --> T6 --> T7
  T9 --> T10 --> T15 --> T16 --> T17
  T9 --> T11 --> T15
  T12 --> T13 --> T14
```

## Not in the backlog, on purpose

New agents, new regions, new strategies, graph store, twins, quantum, a mobile store app, automatic sign-ups, automatic outreach.

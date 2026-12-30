## Part 17. Operating model

Parts 5 to 16 say what each layer is. This part says how the whole system runs
from one day to the next, and what the owner does.

### 17.1 Rhythm

| When | What it does | Layers |
|---|---|---|
| All the time | Watch, forecast, score, trade if a door allows it, serve customers, heal | PE, CO4, EX1, BZ6, GR9 |
| Hourly | Compare accounts with the books, check costs, compare models | EX8, MN1, MN3, GR2 |
| Daily | Close the books, state W and why it moved, choose tomorrow's tests | MN4, MN8, GR4 |
| Weekly | Retrain, plant faults, move budget between ways, write to the owner | GR5, GR9, RK7, DE6, PL11 |
| Monthly | Rebuild from backup, refresh the legal pages, cancel what does not pay | PL10, MN9, MN4 |
| Quarterly | Freeze a copy, run the 72-hour test, run the quantum test, pay estimated tax | GR5, DE4, MN8 |
| Yearly | Prepare returns for signature, review the locks with the owner, set the owner's share | MN8, KN1, MN5 |

### 17.2 Who decides

| The system alone | The system, then it tells the owner | Only the owner |
|---|---|---|
| What to learn, build, sell, trade, fix and drop, inside the doors that are open and the limits in force | A new kind of activity. A looser protection, 72 hours ahead. An incident. Anything that could reach the news | The doors, the locks, the numbers in 17.3, the payout account, restarting trading after a halt, signatures the law requires, closing it down |

KN7 holds this table as rules. Deterministic code holds every veto. No model, no
specialist and no goal has authority over an order, a limit or a payment.

### 17.3 The owner's numbers

These numbers are not the system's to choose or to change. They live in the lock
policy (KN1) and change only with the owner's hardware key. The system cannot
start a phase that depends on a number the owner has not set.

| Number | What it means | Guidance | Needed before |
|---|---|---|---|
| The loss number | The most this may ever lose, in dollars of money the owner put in | It can be $0 of outside money: then the system risks only what it earned | Door 3 |
| Money put in | What the owner adds on purpose, if anything | $0 is a valid answer. Earning comes first | Never required |
| Monthly cost cap | The most the runtime may cost in a month | $50 until the first $1,000 is earned. After that, fixed costs stay at or under 25% of average net income over three months | Phase 14 |
| The owner's share | The percentage of growth paid out, and the schedule | The owner's choice. It is the last step of the money order (MN5) | Door 4 |
| The payout account | Where the owner's share goes | Fixed. Changed only with the hardware key | Door 4 |
| First-order review count | How many live orders the owner sees before each is sent | 10, as ADR 0768 proposes. ADR 0108 as accepted asks for every order | Door 3 |
| Check-in period | How long the system runs without a signed confirmation from the owner before it steps down to safe mode (KN6) | 7 days, plus a 24-hour grace, is the starting value. The successor is written to at 45 days | Phase 14 |
| A backup person | Who holds a sealed way to stop the system and reach the accounts if the owner cannot | A name known to the owner, never written in the repository | Door 1 |

### 17.4 The owner's time, honestly

The target is 30 minutes a week. That is a target for a system that has run for
90 days, not a description of the start. Before then the owner should expect:

| Stage | What the owner does | Rough time |
|---|---|---|
| Before Phase 14 | Reads this edition. Accepts or declines the direction. Sets the first numbers of 17.3. Sets up a hardware key | A few hours, once |
| Before Door 1 | Forms or confirms the legal person with a licensed professional. Opens accounts in that name and passes the identity checks. Has a qualified professional review the legal page for the first route | Days of elapsed time, mostly waiting on others |
| First 90 days | Reads the weekly letter. Makes the payments the system prepares. Answers what only the owner can answer | One to two hours a week |
| After 90 days | Reads the weekly letter. Reviews anything in the second column of 17.2 | 30 minutes a week |
| Before Door 3 | Accepts one venue in writing. Sets the loss number. Reviews the first live orders | A few hours, once for each venue |
| Every year | Signs returns. Reviews the locks. Sets the share | Half a day |

Appendix B is the complete list of what only the owner can do.

### 17.5 What the owner sees

One page, open at any time (PL11). It has five parts: money now, what changed and
why, what the system learned, what worries it, and what it needs from the owner.
Once a week it sends a letter with the same five parts, short enough to read in
five minutes. The stop button is on the page (KN6). Wherever the page shows
posture, it shows the words `PAPER TRADING` until Door 3 is open.

Every decision on the page can be opened to show what the system believed, on
what evidence, at what cost, and how it turned out. That explanation is rebuilt
from the event log alone.

### 17.6 Scoreboard

| Question | Measure | Target | Produced by |
|---|---|---|---|
| Is it making money? | Growth of W against Treasury bills, after cost and tax | Above bills over any 12 months from G3 | MN4 |
| Is income growing? | Net cash per week, four-week average | Rising each quarter | MN4, BZ11 |
| Does it invent? | Share of profit from ways it found itself | 25% by G4 | MN4, GR6 |
| Is it learning? | Score against its own ninety-day-old copy | Better every quarter | GR5 |
| Does it beat the market? | Forecast score against the market's price, by category | At least three categories by G4 | CO4 |
| Is it calibrated? | How often results land inside the predicted range | 85% to 95% for a 90% range | CO3, GR1 |
| Is it fast? | Median days from idea to verdict | 7 or fewer | KN3, GR8 |
| Is the mind its own? | Score with outside vendors off, over normal | 80% or more | GR7 |
| Does it fool itself? | Independent trials behind each claimed edge | Stated for every one | KN3, VS4 |
| Does the language help? | Share of new strategies that use learned words | 50% by G4 | VS3 |
| Does it build well? | Its own changes still live after 30 days | 80% or more | GR8 |
| Does it heal? | Faults fixed without a person, and wrong fixes | Over 80%, and under 5% | GR9 |
| Is it cheap? | Fixed cost over net income | 25% or less after G2 | PL12, MN3 |
| Are taxes safe? | Tax set aside over tax owed | 100% or more every day | MN8 |
| Does it run itself? | Owner minutes per week | 30 or fewer, after 90 days | PL11 |
| Are the locks sound? | Attacks refused over attacks tried | All of them | KN1, RK7 |

A measure that cannot be computed yet says so on the page. It does not show a
zero, and it does not show a guess.

### 17.7 Done when

- For 90 days in a row the owner spent 30 minutes a week or less, and nothing on
  the calendar of 17.1 was missed.
- Every item that waited for the owner is on the list in Appendix B, and a test
  lists every place where the system waits for a person and matches that list.
- Every row of 17.6 is either a number on the owner's page or a stated reason why
  it cannot be measured yet.

---

# Platform brief for every agent

Every worker and reviewer of the engineering engine reads this page before its
ticket. Keep it short: each line is paid for in every session. It summarizes;
where it and a source disagree, the source wins and this page is corrected.

## What you are building

**Algorik** is the product. The repository and its crates still carry the older
name, PEOS Quantum AI, and the prefix `qip-`. Keep that prefix. The target design
is `docs/blueprint-v4.md`; do not read it whole, open the chapter your
specification cites.

One enterprise, run by software under one owner, that finds evidence, decides,
acts only as authorized, and learns whether it was right. Six ways to create
value, compared on the same terms: investing, trading and market services,
companies, products, commerce, treasury. Think globally, reason regionally,
execute locally.

Today it is a paper-trading research platform. **No live order, ever**: no code
path, flag or test shortcut that reaches a real venue, account or payment.

## How the parts fit

| Plane | Question it answers |
|---|---|
| Evidence, Cognition | Is it true? |
| Economic | Is it worth it? |
| Authority | Is it allowed? It alone issues a warrant |
| Effect | Did it happen? It acts only on a warrant and returns a receipt |
| Assurance | Was it any good? It judges what it did not make |
| Evolution | Could we do better? It proposes and never promotes its own work |
| Experience | What does a person see and approve? |

One decision runs from evidence to claim, proposal, warrant, effect, receipt and
score. Each step keeps a record that a later reader can replay.

## Where code goes

| Kind | Place |
|---|---|
| Pure types and arithmetic | `backend/crates/libs/` |
| One domain's rules | `backend/crates/services/` |
| Composition of services into the cycle | `backend/crates/runtime/qip-kernel` |
| A program; the only place that reads the environment | `backend/crates/apps/` |
| The regional cell | `backend/crates/edge/` |
| A test that crosses crates | `backend/crates/tests/qip-acceptance/tests/` |
| A screen, which holds no rules | `frontend/portal/` |

Dependencies point inward: libs, services, runtime, apps. Extend a crate that
exists before you add one. Choices all features share are in
`docs/product/SHARED-DESIGN.md`; who owns what two features touch is there too.

## Rules that decide most reviews

1. Money is `Decimal`, never `f64`. Anything whose order reaches output is a `BTreeMap`.
2. Refuse a bad input and say what to do instead. Do not clamp it.
3. Unknown, stale or unreadable means no.
4. Records are appended, never edited. Each says when it was true and when it became known.
5. A model never produces a number that is shown, limited or paid, and never authorizes anything.
6. Every proposal is compared with doing nothing; every quantum result with a classical one.
7. Fast paths never wait for slow ones.
8. Paper, simulated, stale and partial results are labelled as such.
9. No new dependency without its line in `scripts/dependency-allowlist.txt` and its decision record.
10. No secret, personal datum or model name in code, tests, logs or commits.

## How a ticket is built

Read the ticket's specification first, then the code it names. The tests come
first and must fail for the reason the ticket gives. Then the smallest complete
change that makes them pass. Update the documents whose statements your change
made untrue. If the specification is wrong or a file you need is outside your
scope, say so in your result; do not work around it.

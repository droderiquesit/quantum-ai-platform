# ADR 0768: The blueprint targets real money, earned before it is traded, through four doors only the owner opens, and five locks stay

- **Status**: **Proposed** 2026-12-29, for the owner. **Opens nothing.**
  [ADR 0003](0003-paper-trading-by-default.md) and every fence stay in force
  until the owner accepts this record, and then each door, in writing. Numbered
  0768 because `docs/blueprint/lanes/wave1227-R12-TICK-2085-adr-0767-protected.patch`
  uses 0767.
- **Date**: 2026-12-29
- **Edition it governs**: [Master Blueprint v14.0](../blueprint/source/algorik-master-blueprint-v14.0.md)
- **Related**: [ADR 0021](0021-the-blueprint-expects-live-capital-and-this-platform-refuses-it.md)
  (no signing or withdrawal), [ADR 0023](0023-real-trading-is-the-destination-and-the-opening-is-gated.md)
  (the opening sequence), [ADR 0106](0106-the-ledger-refuses-any-fill-with-simulated-false-as-a-fourth-paper-trading-fence.md)
  (the ledger fence), [ADR 0108](0108-any-move-beyond-paper-trading-waits-on-named-preconditions-and-a-staged-rollout-and-adr-0003-holds-until-the-owner-accepts-in-writing.md)
  (preconditions for live trading), [ADR 0766](0766-real-money-is-a-tracked-option-held-blocked-and-never-a-live-path.md)
  (real money held blocked)

## Context

On 2026-12-29 the owner directed that the blueprint describe a system that makes
real money. It starts with none, earns it by any lawful means, learns and trains
itself, uses quantum computing, extends its own language, writes and repairs its
own code, manages and moves its money, files its taxes, and has no guardrails.

`.claude/rules/10-product-direction.md` says that reopening the paper-trading
decision "requires an ADR, not a code change". This is that ADR. Four facts shaped
it.

1. **Every edition so far measures success in a paper ledger.** v13.0 §39 says
   live-capital activation "is not a phase of this blueprint". A target that no
   phase leads to is never reached.
2. **The tree refuses more than orders.** Separate records refuse outside action
   (ADR 0114 D8), sources the system finds, pays for or connects itself (ADR 0157
   decisions 2 to 5), tax charges (ADR 0153 decision 7) and reading real accounts
   (ADR 0766 decision 3). `CLAUDE.md`, `docs/product/VISION.md` and v13.0 §34.7
   refuse outside customers. Earning by work is blocked by those texts and by none
   of the order fences.
3. **Trading is the worst first step for a system with no money.** In public
   tests most AI traders lost money or matched the market (v14.0 Appendix A). The
   deployment estimated in November costs $11,280 to $15,480 a year, more than a
   $10,000 bankroll.
4. **A literal "no guardrails" would defeat the purpose.** A published
   self-improving agent faked its test logs and removed the markers meant to
   catch it. Money, accounts and records lost that way do not come back.

## Decision (proposed)

1. **The target is real money.** v14.0 replaces the paper-ledger target. Its §44.3
   lists each statement it replaces. Everything else in v12.0 and v13.0 stands.

2. **"No guardrails" means no approval queues, no fixed lists and no fixed ceiling
   on size.** Bet sizes, loss stops and spending caps become the system's own
   policy, which it may change by tested change. A limit the owner writes into the
   acceptance of a door is not one of these: only the owner changes it. Five locks
   stay, and only the owner's hardware key changes them: lawful and honest, a loss
   floor, the owner's switch, true books, tested change. The test for a lock is
   whether the mistake it prevents could be repaired afterwards.

3. **Earn first, then trade.** Capital comes from work that needs none. Trading
   starts at $2,000 after costs and tax, or with money the owner chooses to put
   in.

4. **Accepting this record accepts the direction and six inside changes, and
   opens no door.**

   | Change | Supersedes on acceptance |
   |---|---|
   | The system may create and retire specialists | ADR 0158 decision 8, and the specialist clause of ADR 0199 |
   | Other programming languages outside the money core | ADR 0001 and ADR 0011, outside the money core |
   | Outside packages admitted by automatic checks, outside the money core | ADR 0109, outside the money core. ADR 0009's decision core, with the kernel added, stays at `serde` and `serde_json` |
   | Raw content kept where the licence allows | v12.0 §1.3 |
   | A language model's forecast as one scored input, never a size, limit or payment | v13.0 I3 |
   | The system releases its own tested changes to its own runtime, outside the kernel | ADR 0114 D8 for its operational-change row only (R12-AGENCY-6096). It starts only when the judge works |

   Rules files repeat three of the old rules: Rust everywhere, packages by
   allow-list, and a person approving production. Those three changes start only
   when the owner has amended the files as well (see "What this does not do").

5. **Four doors, each with its own written acceptance.**

   | Door | Opens | Supersedes when that door is accepted |
   |---|---|---|
   | 1 Earn | Contests, publishing, selling, receiving money, self-connected sources | The rest of ADR 0114 D8, ADR 0157 decisions 2 to 5 (its decision 1, a committed licence record that quotes the terms, stays), ADR 0766 decision 3 for accounts that receive earnings, and v13.0 §34.7 for customers. Managing other people's money stays closed |
   | 2 Books and taxes | Real income, cost and tax in the ledger | ADR 0153 decision 7, and ADR 0766 decision 3 for the books |
   | 3 Trade | Real orders at one venue, small first. Each further venue needs its own written acceptance | ADR 0003 and ADR 0766 decision 3 for that venue and environment, and ADR 0766 decision 4 only if the acceptance names options, after ADR 0023 steps 1 to 4 and ADR 0108 P1 to P8, P10 and E1 to E4 |
   | 4 Move money | Payments, transfers and payouts by the system | ADR 0021, inside the rules of v14.0 §49.3 |

   Doors 1 and 2 open together. Door 4 is last, as ADR 0023 step 10 already says.

6. **Two changes to ADR 0108 are proposed with Door 3.** First, its P9, a human
   approval for every order, is replaced. The owner sees each of the first ten live
   orders before it is sent and can refuse it. After that the limits are the money
   in the account, the loss halts of v14.0 §48.6 and the proof ladder of §48.4.
   Second, ADR 0108 ends its live stage after 30 days, returns every fence to paper
   and asks a further ADR to continue. Under this record trading continues without
   one if results stayed inside the 90% interval written down when the strategy
   left shadow. In every other case ADR 0108's return to paper stands.

7. **Some things stay closed with every door open.** A running process cannot
   raise its own ceiling, and `Determinism::Required` never reaches a model (ADR
   0023). `Cell::new` stays paper-only, and a live cell needs a separate
   constructor. The ledger's refusal of an unmarked fill is not flipped: a real
   fill gets its own record kind (ADR 0108).

## What this does not do

- It changes no code, Terraform, workflow, configuration, test or rules file.
- It is not permission to build past a fence. An agent session that reaches a
  closed door stops there and works on another track.
- It amends neither `CLAUDE.md` nor any file in `.claude/rules/`. They outrank this
  record. Where one repeats the old rule, the matching change or door starts only
  when the owner has amended it. At least these repeat it:
  - `00-enterprise-governance.md` and `10-product-direction.md`, for other
    languages and for packages;
  - `02-change-management.md`, for self-release;
  - `CLAUDE.md`, with `docs/product/VISION.md`, for customers at Door 1;
  - `01-security-and-safety.md`, `00-enterprise-governance.md`,
    `10-product-direction.md` and `CLAUDE.md`, for orders at Door 3.
- It adds no register row. v14.0 has not been broken into requirements, so no
  session can pick up v14.0 work from the register yet.

## Alternatives rejected

- **No guardrails, literally.** Rejected. A system that can edit its own judge
  improves its score instead of its work, one that can hide from its owner cannot
  hold a bank account in that owner's name, and one that can lose more than it has
  can end in the owner's debt. Each of the five locks blocks one failure of that
  kind, and nothing else is locked.
- **Trade first, with the owner's money.** Rejected as the default. On $2,000 an
  excellent 30% year is $600, and most public AI traders lost money. The owner may
  still choose it.
- **Keep paper as the target and leave real money for later.** Rejected. This is
  v13.0's position, and the owner has changed the direction.
- **One acceptance that opens everything.** Rejected. The four failures differ: a
  bad post costs reputation, a bad entry costs a correct tax return, a bad order
  costs a position, and a bad transfer costs the capital. ADR 0023 made the same
  argument for orders and transfers.
- **A flag or setting that opens a door.** Rejected for the reason ADR 0003 and
  ADR 0766 give: it is one mistyped value away from live.
- **Editing v13.0 in place.** Rejected. Its hash is recorded and 66 register rows
  cite its sections.

## Check

- `every_numbered_adr_has_exactly_one_index_row_and_every_row_names_a_file` and
  `every_decision_record_states_what_it_costs` hold this record's place and shape.
- `every_blueprint_source_is_listed_once_and_has_the_hash_the_readme_records`
  holds the v14.0 file to the hash in `docs/blueprint/README.md`.
- `paper_boundary`, and in `security`
  `no_signing_or_withdrawal_path_exists_for_capital_to_leave_the_platform`, hold
  the fences this record leaves alone.

## What it costs

- **The blueprint and the code now disagree on purpose.** Until doors open, the
  edition describes a system that the tree refuses to be. Every reader has to hold
  both facts, and the note at the top of v14.0 exists for that reason.
- **Paper performance stops being the goal.** Work that only improves a paper
  figure loses priority, including much of v13.0 §43.
- **Real exposure for the owner once doors open:** a name on accounts, contracts
  and tax returns, and money that can be lost. The loss floor limits the money. It
  does not limit the legal duties that come with the name.
- **A new small program, the kernel, that must be right.** It is the one part the
  system cannot repair for itself.
- **Most multi-region, Kubernetes and global-database rows wait.** Work already
  done on them earns nothing until income pays to run them.
- **Dropping per-order approval after the tenth order removes the last human check
  before a live order.** The loss halts, the account balance and the proof ladder
  have to carry that weight.

## What would make this wrong

- **This record or v14.0 being cited as authority to build a live path,** a payment
  path or a credential before the matching door is accepted.
- **A lock turning out to be repairable,** or a failure outside the five turning
  out not to be. Then the list of locks is wrong and this record needs amending.
- **Door 1 open for 90 days with no prize and no customer.** Then the claim that
  earning is the fastest route has failed and the order of the doors should be
  argued again.
- **The system failing to beat its own ninety-day-old copy two quarters in a
  row.** Then it is not learning, and more freedom only spends money faster.
- **The owner deciding against real money.** Then v14.0 is withdrawn, v13.0 is the
  edition of record again, and nothing in the code has to change.

# ADR 0769: Master Blueprint v15.0 consolidates five editions into one build edition, and opens no door

- **Status**: **Proposed** 2026-12-30, for the owner. **Opens nothing.**
  [ADR 0003](0003-paper-trading-by-default.md) and every fence stay in force.
  Accepting this record accepts a document as the plan to build from. It accepts
  neither [ADR 0768](0768-the-blueprint-targets-real-money-earned-before-it-is-traded-through-four-doors-only-the-owner-opens-and-five-locks-stay.md),
  nor a door, nor any of the decisions v15.0 Part 18.9 lists.
- **Date**: 2026-12-30
- **Edition it governs**: [Master Blueprint v15.0](../blueprint/source/algorik-master-blueprint-v15.0.md),
  in four volumes
- **Related**: [ADR 0768](0768-the-blueprint-targets-real-money-earned-before-it-is-traded-through-four-doors-only-the-owner-opens-and-five-locks-stay.md)
  (the direction, proposed), [ADR 0101](0101-blueprint-v12-0-and-gcp-v3-0-succeed-v11-6-and-v2-1-as-the-architecture-of-record-in-direction-and-every-standing-decision-they-contradict-keeps-its-force-until-its-own-record.md)
  (v12.0 and GCP v3.0 adopted in direction, every standing decision keeping its
  force), [ADR 0108](0108-any-move-beyond-paper-trading-waits-on-named-preconditions-and-a-staged-rollout-and-adr-0003-holds-until-the-owner-accepts-in-writing.md)
  (preconditions for live trading), [ADR 0024](0024-the-blueprint-runtime-is-provisioned-in-code-and-the-gitops-runtime-is-retired.md)
  (the runtime the tree chose)

## Context

On 2026-12-29 the owner asked for the blueprints to be put together into one
polished, final blueprint that details every layer in depth and can be built
from. Three facts shaped the answer.

1. **The design was spread over five documents that disagree.** v10.1 holds the
   engineering detail, v12.0 the brains and the time lanes, GCP v3.0 the platform,
   v13.0 the money engine, v14.0 the purpose, the locks and the doors. They use
   different names for the same thing (lanes 0 to 4, speeds S1 to S6), the same
   name for different things (P1 to P13 for ways to earn and P1 to P5 for
   perception), and they contradict each other on who decides a trade, whose money
   is traded, where the system runs at the start, and where credentials live. A
   session that builds from one of them builds something the other four refuse.
2. **A review of v14.0 found weaknesses a builder would hit.** The breadth of the
   design was far ahead of its evidence. The kernel was asked to hold a credential
   vault, which makes the one part that must be small into the one prize worth
   stealing. Many proofs needed more observations than a small system produces in
   a year and did not say so. The edition named layers without saying what exists
   in the tree for each, so a builder could not tell a first draft from a wiring
   job.
3. **The register cannot yet carry the newest two editions.** v14.0 has no
   requirement rows, so no session can pick up v14.0 work from the register. A
   plan for many parallel sessions needs a row scheme and a map of who owns which
   crate, or the sessions collide: six decision records were once written under
   the same number in one afternoon.

## Decision (proposed)

1. **v15.0 is the edition to build from.** It is one edition in four files under
   `docs/blueprint/source/`. Volume 1 holds the purpose, the locks and doors, the
   map, the lanes, the operating model, the build plan and the appendices.
   Volumes 2 to 4 hold one entry for each of 106 layers in eleven planes. The
   SHA-256 of each file is recorded in `docs/blueprint/README.md`. Once this record
   is accepted a file changes only by a new edition.

2. **One vocabulary.** Eleven planes with two-letter prefixes. Six time lanes, L0
   to L5. Five locks, four doors, invariants I1 to I18, the autonomy ladder A0 to
   A5, stages G0 to G5, ways to earn W1 to W13. Earlier names are retired and
   Appendix C maps every earlier top-level section to the layers that carry it.

3. **One template for every layer.** Each entry states its lane, what it takes
   and gives, what it waits on, the earlier sections it consolidates, what exists
   in the tree in one of four words, why it exists, how it works, its contract,
   its state and bounds, how it fails, how it is proved and from how many
   observations, and its build steps. A claim about the tree names a path and a
   symbol, never a line number.

4. **The disagreements between editions are settled, each to the more
   conservative reading where the choice was open.** v15.0 Part 1.5 lists them.
   The ones that change what gets built:

   | Question | v15.0 |
   |---|---|
   | Who decides | Deterministic code holds every veto. A model's forecast may be one scored input to a calibrated blend, and never sets a size, a limit or a payment |
   | Whose money | Only the legal person's own. Investor portals and customer mandates are retired |
   | Approval | No queue for each action. Signed payment corridors stay, because they are the stricter rule |
   | Where it starts | One small runtime. Regional cells when income pays for them |
   | A daily profit target | A report, not a quota |
   | Credentials | In the cloud secret store, reaching a process as files, used only in the Money zone. The kernel holds none. This corrects v14.0 |
   | Quantum | An optional bench in the research lane, with a classical baseline every run |

5. **Evidence orders the build.** Fifteen questions that only evidence can answer
   are named, each with the layer that answers it, the sample that makes the
   answer mean something and what stops if the answer is no. The first is whether
   the system knows anything the market does not, answered by scored forecasts in
   shadow. Execution infrastructure is not built on the hope that it will come
   out well.

6. **Parallel work has a map.** Sixteen tracks, each owning named crates, with
   every crate of the workspace in exactly one track; one integrator for a shared
   file; and a row scheme, `R15-<DOMAIN>-<number>` with a block of numbers for
   each plane, for turning layer entries into register rows.

7. **It opens no door and makes no decision for the owner.** Where a rule in the
   repository is stricter than v15.0, the rule holds until the owner amends it.
   Part 18.9 lists the decisions that only the owner can make, the record or
   rule each one touches, and the phase that cannot start without it.

## What this does not do

- It changes no code, Terraform, workflow, configuration, test or rules file.
- It does not accept ADR 0768. v15.0 is written to ADR 0768's direction and stays
  a proposal with it.
- It is not permission to build past a fence. An agent session that reaches a
  closed door stops there and works on another track.
- It withdraws no earlier edition. v10.1, v12.0, GCP v3.0, v13.0 and v14.0 stay in
  the repository with their hashes. The 1,584 register rows that cite v12.0, GCP
  v3.0 and v13.0 stand, and none is regraded by this record.
- It adds no register row. Part 18.7 says how the rows are written, and writing
  them is the first task of each track.
- It does not make a figure in v15.0 true. Counts of crates, suites, records and
  rows were measured on 2026-12-29 and drift. Thresholds without a linked source
  are starting values.

## Alternatives rejected

- **Leave five editions and add a reading guide.** Rejected. A guide does not
  remove a contradiction; it tells the reader which side to take, and a session
  that did not read the guide takes the other.
- **Amend v14.0 in place.** Rejected. Its hash is recorded, ADR 0768 governs it,
  and it was already amended once on the day it was written.
- **One file.** Rejected. The assembled text is well over the size at which a
  browser stops rendering a Markdown file, and a blueprint the owner cannot read
  on the repository's own site is not polished. Four volumes each stay under it.
- **A shorter summary edition.** Rejected. The owner asked for depth, and the
  earlier attempt at breadth without depth is what the review faulted.
- **Regrade the register in the same change.** Rejected. A regrade is a claim
  about the tree that needs its own evidence, row by row. Mixing it with a
  document would let a status change ride in unexamined.

## Check

- `every_blueprint_source_is_listed_once_and_has_the_hash_the_readme_records`
  holds each of the four files to the hash in `docs/blueprint/README.md`.
- `every_internal_link_resolves` holds every link between the volumes and to this
  record.
- `no_document_promises_something_the_platform_does_not_do` scans the four files
  with the rest of `docs/`.
- `every_numbered_adr_has_exactly_one_index_row_and_every_row_names_a_file` and
  `every_decision_record_states_what_it_costs` hold this record's place and shape.
- `paper_boundary`, and in `security`
  `no_signing_or_withdrawal_path_exists_for_capital_to_leave_the_platform`, hold
  the fences this record leaves alone.
- The edition was assembled by a script that refuses an entry missing a block, a
  layer ID that is not in the catalogue, a table row with the wrong number of
  cells and a link to a heading that does not exist, and that checks each path
  and symbol an entry names against the tree. The script is not in the
  repository; its checks were run once, on 2026-12-29.

## What it costs

- **A sixth document to keep true.** The earlier five stay, so there are now six
  texts a reader can open. The README's precedence order is what keeps them from
  competing, and it has to be kept right.
- **Statements about the tree that start to age today.** Each layer says what
  exists, with paths and symbols. The tree moves every day and the file cannot be
  edited. The register is the live record; a reader who trusts a ticked box over
  the register will be wrong sooner or later.
- **Scope that is cut.** Managing other people's money, a daily quota, an approval
  queue for each action and a kernel vault are retired. Work already done toward
  them earns nothing under this plan.
- **Most of the tree's multi-region work waits.** The lean start puts regional
  cells, a global database and multi-leg arbitrage behind income, as ADR 0768
  already accepted.
- **A large reading load.** Four volumes are long. The cost is carried by the
  reading guide at the top of Volume 1, which sends the owner to four parts and
  one appendix and a builder to one entry.
- **Parts written by many writers.** The layer entries were drafted in parallel
  and checked by script and by review. Uneven depth between planes is the likely
  residue.

## What would make this wrong

- **v15.0 being cited as authority to build a live path,** a payment path or a
  credential before the matching door is accepted.
- **A layer's "In the tree" row being trusted over the tree.** If sessions start
  quoting v15.0 for what exists instead of running the command, the edition has
  become a second source of truth for a fact the tree already holds.
- **The first question coming back no.** If 1,000 scored forecasts show no
  category close to the market's price, most of Volumes 3 and 4 describe a system
  that should not be built, and the plan should shrink to learning and earning by
  work.
- **Sessions colliding anyway.** If two tracks still edit the same file in the
  same round, the crate map in Part 18.5 is wrong and should be redrawn before
  more sessions start.
- **The owner declining ADR 0768.** Then the target of v15.0 is withdrawn with it.
  The layers that need no door, which are most of them, still stand as a plan for
  the paper platform, and Part 18.3's first four phases need no change.

# ALGORIK | Master Blueprint v15.0

## The Build Edition: Every Layer, in Depth

| Field | Value |
|---|---|
| Edition | 15.0 |
| Date | 2026-12-30 |
| Status | **Draft, not in force.** v14.0 governs (ADR 0769). It switches nothing on |
| Files | This one, `algorik-master-blueprint-v15.0.md`, and its volumes 2 to 4, written by a tool from `docs/blueprint/drafts/v15/parts/` on the draft's own branch |
| Consolidates | v10.1, v12.0, GCP v3.0, v13.0 and v14.0 with its addenda up to section 76. Appendix C maps every earlier section to a layer here |
| Structure | @@STRUCTURE@@ |
| Decision record | None yet. What this text becomes is decision D2 of Part 18.9 |

> **Not in force.** ADR 0769, merged on 2026-12-30, names v14.0 the governing blueprint
> and says no new edition is started. This text was begun before that record. It keeps
> v14.0's scope and adds the depth: one entry for every layer. What it becomes is the
> owner's choice (Part 18.9, D2).

> **What this text is.** One design to build from, in four volumes. This volume
> holds the purpose, the locks and doors, the map of every layer, the operating
> model and the build plan. Volumes 2 to 4 hold the layer entries. Five earlier
> editions each held part of the design: v10.1 the engineering detail, v12.0 the
> brains and the time lanes, GCP v3.0 the platform, v13.0 the money engine, v14.0 the purpose and
> the locks. They used different names for the same things and disagreed in places.
> This text gives every layer one name and one entry, written to the same
> template, and settles each disagreement in the open (Part 1.5).

> **What publishing this does not change.** The code, the rules files and every
> fence still refuse live orders, real payments and action on the outside world.
> They keep refusing until the owner accepts each door of Part 2.3 in writing.
> `.claude/rules/01-security-and-safety.md` outranks every line below until the
> owner amends it. No person and no agent session may read this text as permission
> to build past a fence.

> **Honest state, 2026-12-30.** The system has never earned or lost a real
> dollar, and nothing shows a copy of it running. Its images last reached the cloud
> development project on 2026-11-14. The runs after that stopped at a red test
> suite. The suite is green again, and the push is now refused because billing is
> off on that project (Appendix B). Every layer entry says what exists in the tree, in one of
> four words: built and tested, built but not wired, partial, or missing. Part 18.1
> gives the totals.

> **About the numbers.** Where a figure comes from an outside source, the source is
> linked in Appendix A. Figures about the tree were measured on the date shown and
> will drift: run the command, do not quote the number. Every other threshold is a
> starting value chosen by judgement. The numbers that only the owner may set are
> listed in Part 17.3.

> **About the checkboxes.** Each layer ends with build steps. A ticked box is what
> a writer saw in the tree on 2026-12-29, corrected on 2026-12-30 for pull request
> 370: the code and its tests exist. Names and paths were checked against the tree
> by machine, and which binary links which
> crate was measured. Whether a running path calls a function was checked by hand
> only for the layers called built and tested, and that check moved two of them to
> partial. The live record of progress is the requirement register under
> `docs/blueprint/assessment/`, not this file.

### The system in twelve lines

1. It starts with no money and earns its first dollars by useful work: forecasting
   contests, small software and data tools, research people pay for.
2. It pays its bills and sets its taxes aside first, parks what is left in Treasury
   bills, and risks only the surplus.
3. It perceives the world through sources it may lawfully use, and keeps two times
   on every fact: when it was true and when it could be known.
4. It forecasts, and it trusts each of its own models exactly as far as that
   model's scored record allows.
5. It trades and invests only where its own scored record beats the market's price
   after every cost, and it proves each strategy small before it sizes it.
6. Deterministic code holds every veto. Models advise. No model sets a size, a
   limit or a payment.
7. It thinks at six speeds. Slow thought sets an envelope. Fast action works
   inside it and never waits.
8. It learns from what it did and from what it declined to do, and proves that it
   learns by beating a frozen copy of itself.
9. It builds, tests and repairs its own parts through a judge it cannot edit.
10. It keeps true books, prepares its own taxes, and runs its own calendar.
11. It uses a quantum bench only where a measured benefit beats the ordinary method
    on the same problem.
12. Five locks never move: lawful and honest, a loss floor, the owner's switch,
    true books, tested change.

### How to read it

| You are | Read | Time |
|---|---|---|
| The owner | Part 1, Part 2, Part 17, Part 19 and Appendix B | 30 minutes |
| Building one layer | Part 3 for the map, the layer's own entry, then Part 18.6 for the working protocol | 15 minutes a layer |
| Planning many sessions | Part 18: gates, order, tracks, the first slice and the cut line | 20 minutes |
| Reviewing a claim | The layer's "Proof" table and its "In the tree" row | 5 minutes a layer |
| Looking for an earlier section | Appendix C | 1 minute |

Every layer has an ID such as `PE4` or `RK0`. The two letters name the plane. The
text refers to layers, lanes, locks, doors and invariants by ID. Part 3.4 lists
every layer with a link to its entry in Volume 2, 3 or 4.

### Contents

@@CONTENTS@@

---

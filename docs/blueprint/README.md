# The blueprint of record

Master Blueprint **v14.0** (2026-12-29, owner-directed), Master Blueprint
**v13.0** (2026-12-23, owner-directed additive edition), Master Blueprint
**v12.0** and GCP Full Platform Blueprint **v3.0**, held here so that every
requirement can be traced to a page or section someone else can open. Adoption
is the subject of ADR 0101 and ADR 0107, and of the proposed
[ADR 0768](../adr/0768-the-blueprint-targets-real-money-earned-before-it-is-traded-through-four-doors-only-the-owner-opens-and-five-locks-stay.md)
for v14.0.

**v14.0 changes the target from a paper ledger to real money.** It describes a
system that starts with nothing, earns before it trades, learns, builds and
repairs itself, and runs its own money and taxes. It adds §44–§64. Three things
are true of it at once:

- It is a target. ADR 0768 is proposed and none of its four doors is open. The
  code, the rules files and every fence still refuse live orders, real payments
  and action on the outside world.
- It is not permission. A session that reaches a closed door stops there.
- It is not in the register yet. No requirement row cites v14.0, so no session can
  pick up v14.0 work from the register until those rows are written.

v13.0 is written in-repo as Markdown and carries v12.0 §1–§33 and GCP v3.0 by
reference. It deletes no section and adds §34 Money Engine, §35 Worldwide Data
Ingestion, §36 Quantum for Profit, §37 Frontier AI, §38 Binding Invariants,
§39 Build Order, §40 Completeness Targets, §41 Final Definition, §42 Release
Readiness and Operational Assurance and §43 Daily Profit Mandate. §42 and §43
are addenda placed after §41 so that earlier numbering and citations stay
stable. §43 states the platform's single purpose: make lawful net-positive
paper profit every day and find a way when the obvious one is not there. The
gaps it closes are analysed in [`v13-analysis.md`](v13-analysis.md). It designs the
full money-making system and keeps the paper-trading boundary: every row that
needs live orders, real money movement or external action is flagged
`LIVE_CAPITAL` or `EXTERNAL_ACTION` and scored `BLOCKED`.

v12.0 deletes no section of v11.6: it carries v11.6's text word for word and
adds §9.6–9.14, §11.1–11.5, §13.1–13.3, §14.1–14.3, §22.1, §24.9 and §31.1
(`v12-delta-master.md`). The v11.6 and GCP v2.1 sources were removed on
2026-10-11 for that reason, together with the requirement catalogue and
assessment decomposed from them. They are in git history at `f65c2c48`.

## Sources

| File | What it is | Pages | SHA-256 |
|---|---|---|---|
| `source/algorik-master-blueprint-v12.0.pdf` | Master Blueprint v12.0, "Financial Superintelligence" — supplied 2026-10-04 | 51 | `4350e26e8973945ae310bfd95e4f9c7a7a7193e33b5eb9b57a56ea713fe366a2` |
| `source/algorik-gcp-platform-blueprint-v3.0.pdf` | GCP Full Platform Blueprint v3.0 — companion to v12.0 | 30 | `8b877fa83446000b5ab560cd27303ad4980b0e133a81ee9295244daf6ac349c8` |
| `source/algorik-full-platform-architecture-v3.0.html` | Interactive architecture diagram v3.0 | — | `66c0f025b6328984f7ca665037ec4ebd453c35bd62b42f57b1a5082bcfba2942` |
| `source/algorik-master-blueprint-v12.0.txt` | `pdftotext -layout` of the v12.0 PDF, with `=== page N ===` markers | 51 | `a2ff5d8a6cb63039fc543e8b6d740e41cbc9b4b87eb62548f087396d53cc9ee7` |
| `source/algorik-gcp-platform-blueprint-v3.0.txt` | The same for the GCP v3.0 PDF | 30 | `e9e39b673e6be4e3ed605bcd92c2c4e41dcfa9f3b0b58c50752e817aea4f238e` |
| `source/algorik-master-blueprint-v13.0.md` | Master Blueprint v13.0, "Financial Money Engine, Worldwide Data Ingestion, Quantum and Frontier AI" — owner-directed additive edition written in-repo, 2026-12-23, with §42 and §43 addenda | — | `d7aaab26caeb71082a8fb060cbb69417ef9877b21f503ff78df1171613a61d1e` |
| `source/algorik-master-blueprint-v14.0.md` | Master Blueprint v14.0, "A Self-Running, Self-Building System That Makes Real Money" — owner-directed edition written in-repo, 2026-12-29; a target that opens nothing (ADR 0768, proposed), with the §65 to §72 addendum on layered intelligence, risk, autonomy, running a business, accounts, speed and sources of edge, and the §73 to §76 addendum on full scope, activation, the decision path and where progress lives | — | `c10b7b89eaaf2e1a027ef15a71d5d6d5c76ff3254ef1117d0d8154958a9273a0` |

The `.txt` files exist so that requirements can be cited by page and found
with `grep`. They are derived from the PDFs mechanically. If a `.txt` and its
PDF ever disagree, the PDF is the source. The v13.0 and v14.0 sources are
Markdown and are cited by section. `qip-acceptance`'s
`every_blueprint_source_is_listed_once_and_has_the_hash_the_readme_records`
holds this table to the bytes on disk, in both directions.

`docs/architecture/algorik-blueprint-v10.1-source.md` is kept deliberately.
v12.0 §2 is written as corrections to v10.1, and the tables some code is
specified against — §22.1 retention classes, §30.2 path assignments — exist
only there; the conformance tests in `qip-data-finder` and
`qip-acceptance/tests/path_router.rs` read them.

## Precedence

1. **v14.0 is the governing blueprint** for scope and architecture
   ([ADR 0769](../adr/0769-v14-governs-scope-and-architecture-the-full-vision-is-kept-and-building-is-separated-from-switching-on.md), 2026-12-30). Two parts of
   it wait: what its §44.3 replaces takes effect when the owner accepts ADR 0768,
   and what a door in its §59 opens takes effect only when the owner accepts that
   door. On those two parts the next line governs.
2. v13.0 governs **what** the system does where it adds or restates (it
   carries v12.0 and GCP v3.0 forward); v12.0 governs the sections v13.0 does
   not touch.
3. GCP v3.0 governs **where and how** it runs on Google Cloud. Where it is more
   specific about a v12.0 requirement, the specific statement is the
   requirement.
4. The diagram is an index to the other two and adds edges (who talks to whom,
   synchronously or not) that the PDFs describe only in prose.
5. The rules files and the paper-trading layers outrank all of them. A
   blueprint requirement that needs live capital or external action is scored
   `BLOCKED`, not built (ADR 0099, "The paper-trading boundary").

## What lives here

- `source/` — the seven files above. A new edition is added together with its row:
  the README table and the files on disk must match exactly.
- [`components/`](components/README.md) — what is built, what is missing, the
  delivery phases 0 to 18 and the backlog. **Start here to pick up work.**
- [`v12-delta-master.md`](v12-delta-master.md) and
  [`v12-delta-gcp.md`](v12-delta-gcp.md) — what v12.0 and v3.0 add to the
  editions before them, page by page. The starting point for the v12.0
  decomposition.
- [`reviews/`](reviews/README.md) — the two reviews of ADR 0101 and the
  measurement notes kept with them.
- [`v13-analysis.md`](v13-analysis.md) — the v12.0 gap analysis behind the
  v13.0 edition and the current-state facts behind its assessment.
- [`v12-completion-plan.md`](v12-completion-plan.md) — the waves of work that take the
  R12 register to COMPLETE, read from the register.

## Dated records and working files

These are evidence and history. When one disagrees with the register or the
code, the register and the code win. Do not edit a dated record to match new
work; add a new one.

- [Owner decisions](owner-decisions-2026-10-11.md), one file per decision day:
  [2026-10-11](owner-decisions-2026-10-11.md),
  [2026-10-24](owner-decisions-2026-10-24.md),
  [2026-10-25](owner-decisions-2026-10-25.md),
  [2026-10-31](owner-decisions-2026-10-31.md),
  [2026-11-16](owner-decisions-2026-11-16.md),
  [2026-11-23](owner-decisions-2026-11-23.md),
  [2026-11-28](owner-decisions-2026-11-28.md),
  [2026-11-29](owner-decisions-2026-11-29.md),
  [2026-11-30](owner-decisions-2026-11-30.md),
  [2026-12-04](owner-decisions-2026-12-04.md),
  [2026-12-06](owner-decisions-2026-12-06.md),
  [2026-12-10](owner-decisions-2026-12-10.md),
  [2026-12-30](owner-decisions-2026-12-30.md).
- Working records: [`plan-2026-11-28.md`](plan-2026-11-28.md),
  [`readiness-2026-11-30.md`](readiness-2026-11-30.md),
  [`deploy-brief-2026-11-29.md`](deploy-brief-2026-11-29.md) and
  [`branch-disposition-2026-11-16.md`](branch-disposition-2026-11-16.md).
- [`lanes/README.md`](lanes/README.md) — lane briefs, patches and results from
  the wave work. Large and kept for test references; read the README first.
- [`reviews/README.md`](reviews/README.md) — ADR 0101 reviews and measurement
  records.

## The register

`requirements/R12-*.json` (1,518 requirements decomposed from v12.0 and GCP
v3.0 on 2026-10-11, ten slices M1–M7 and G1–G3), `requirements/R13-M1.json`
(66 requirements decomposed from v13.0 §34–§43 on 2026-12-23, slice M1 of the
v13.0 register) and the matching `assessment/*.json` rows (one row each, scored
from code, tests and Terraform), rendered by `qip blueprint render` to
[`requirements.md`](requirements.md),
[`traceability-matrix.md`](traceability-matrix.md) and
[`v12-completeness-targets.md`](v12-completeness-targets.md). Edit the JSON and
re-render; never edit a view. The v11.6 catalogue and assessment it replaced
are in history at `f65c2c48`.

## Requirement IDs

`R12-<DOMAIN>-<N>` for the v12.0/GCP v3.0 register, `R13-<DOMAIN>-<N>` for the
v13.0 register. The `R12-` and `R13-` prefixes keep every id clear of the
retired `DOMAIN-NNN` ids that commits and ADRs still cite. N comes from a block
per slice (M1 1001–1999 … M7 7001–7999, G1 8001–8999, G2 9001–9999, G3
10001–10999; v13.0 slice M1 uses 11001–11999), in source order within the
slice, and is **never reused**. A requirement found to be wrong is marked
`withdrawn` with a reason rather than deleted.

A v13.0 requirement cites document code `M13`; `qip blueprint render` prints
that as `v13.0 §<section>` because the edition has sections, not pages.

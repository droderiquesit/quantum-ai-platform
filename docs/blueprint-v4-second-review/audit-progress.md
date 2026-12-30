# Audit progress

What this review read, what it measured and with which command, what it did not
reach, what it got wrong and corrected, and which checks ran. The findings are
in [02](02-Existing-Architecture-Audit.md) and [03](03-Gap-Analysis.md). This
page is the evidence behind them.

## Where the review stands

| Item | State on 2026-12-30 |
|---|---|
| Numbered documents 00 to 116 | All 117 written |
| Requirements taken from the brief | 393, each with a row in [requirements-matrix.md](requirements-matrix.md). 389 are addressed. Four are done up to a limit that the row states |
| Decisions put to the owner | 21. Two answered, 19 open ([decision register](decision-register.md)) |
| Open questions | 286, each with a name and what it blocks ([113](113-Open-Questions.md)) |
| Product code, infrastructure and pipeline | Unchanged by this review. It wrote this folder and one row in [`docs/README.md`](../README.md) |
| Read by a person | Not yet. That is `Q-91` |

## What was read

| Area | How far | Where the result is |
|---|---|---|
| The brief, all 52 sections | In full, and parsed by `tools/bp4.py` | [`source/`](source/review-brief-2026-12-30.txt) |
| Rules files, `CLAUDE.md`, vision, product direction | In full | [03](03-Gap-Analysis.md) section 3 |
| Blueprint v14.0 | In full | [02](02-Existing-Architecture-Audit.md), [03](03-Gap-Analysis.md) |
| Blueprints v13.0 and v12.0, and the cloud blueprint v3.0 | In full, the last thing read. Before that only their structure had been. The interactive diagram only as text, because a script draws it | [02](02-Existing-Architecture-Audit.md) section 4.4 |
| Decision records | Status of all 337 by script. The set cites 67 of them. At least 31 were opened by the main session, and others by its helpers. The rest are known by title and status only | [101](101-Architecture-Decisions.md) |
| The requirement register | All 1,584 rows by script, about 60 by eye | [111](111-Requirements-Traceability.md) |
| Rust source | Every crate's manifest and links by script. The files a document names were opened. Most of the 1.4 million lines were counted and not read | [102](102-Service-Catalog.md), [106](106-Repository-Structure.md) |
| Acceptance suites | All 332 classified by script. 256 tests in the crates checked by hand | [109](109-Testing-Strategy.md), [81](81-Autonomous-Testing.md) |
| Terraform and workflows | Module list, entry points, identity and network files. Not every resource | [87](87-Cloud-Infrastructure.md), [88](88-Network-Architecture.md) |
| Portal | Routes, the halt control, the package files. Not every page | [95](95-Mobile-Command-Center.md) |
| Runbooks | The stop, recovery, limit breach and reconciliation ones | [92](92-Disaster-Recovery.md), [97](97-Failure-Scenarios.md) |
| The code host's history | Pull requests, runs, branches and rules through its interface | [02](02-Existing-Architecture-Audit.md) section 2.1 |
| Outside research | 65 entries: 56 facts with a source, three of them from the repository itself, and nine that say what could not be found. The lending agency's rulebook, 147,160 words, was searched whole, and the paragraphs cited were read to the end | [112](112-Research-References.md) |

Two files at the root of the repository were never opened or copied from,
because they carry personal identifiers (`OD-10`). They were seen only as the
names a search returned.

## What was measured, and how to measure it again

`O/R` stands for the owner and name of the repository. Every command only
reads.

| Figure | Command |
|---|---|
| Everything about the tree in [02](02-Existing-Architecture-Audit.md) section 2 | `python3 docs/blueprint-v4-second-review/tools/measure.py b7a4db5c` |
| Commits in the visible history | `git rev-list --count --since=2026-12-06 main`, in a shallow clone |
| Merged pull requests: 293 before number 370 | `gh api "repos/O/R/pulls?state=closed&per_page=100&page=N"`, counting rows where `merged_at` is set |
| None with a recorded review | `gh api repos/O/R/pulls/N/reviews`, for each |
| 24 required checks | `gh api repos/O/R/branches/main/protection/required_status_checks` |
| The gate on `main` in December: 4 of 55, and 5 of 56 with the merge of 370 | `gh api "repos/O/R/actions/workflows/ci.yml/runs?branch=main&event=push&created=2026-12-01..2026-12-31&per_page=100"` |
| Before the merge of 370, the rules check: 0 of 61. The drift check: 0 of 60. Publishing: 65 of 420 | The same path with `rules.yml`, `drift.yml` and `deploy.yml`, once plain and once with `status=success`, reading `total_count` |
| Development bring-up: 13 of 66 | The runs of `infra.yml` and the job each one ran |
| Known flaws in the web packages | Names and versions in the two lock files sent to the package registry's public advisory service. After pull request 370: `npm audit --package-lock-only` in each folder |
| Job-minutes and session tokens | Read from `docs/claude/CLOUD_SESSIONS.md`, not measured again |
| The deal tables | `python3 docs/blueprint-v4-second-review/tools/bp4.py deal`, from `tools/deal-inputs.json` |
| The same deals in the platform's own screen | 27 deals through `qip-private-markets` with a throwaway program. They agree to the cent ([55](55-Acquisition-Financing.md) section 8) |

## Which checks ran

<!-- gates:begin -->
All of these ran on the final text, on 2026-12-30, and the lines are their own
words.

```text
PASS  files      122/122 required files exist
PASS  substance  117 numbered documents have substance
PASS  links      5613 internal links resolve
PASS  phrases    124 files free of the 6 refused phrases
PASS  mermaid    131 mermaid diagrams pass the structural lint
PASS  names      83 qip-* names are existing crates or catalogued services (4 proposed)
PASS  privacy    no address, phone number or billing identifier in the set
PASS  scorecard  33 dimensions, means recomputed from the table
PASS  answers    40 of 40 closing questions answered, each with a state and a measure
PASS  failures   88 failure scenarios, ten attributes each, summary equals the rows
PASS  finops     FinOps scenario tables equal the arithmetic of finops-inputs.json
PASS  summary    26 points under the brief's headings, 25 and 25 items, 87 figures traced to a linked document
PASS  dealmodel  financing, valuation, hurdle, venture and exit tables equal the arithmetic of their inputs
PASS  crates     79 crates on disk, each classified and shown in its class
PASS  roadmap    27 phases: every phase of the brief placed, 13 attributes each, no dependency cycle, order valid
PASS  backlog    44 epics, 107 features, 110 stories, 211 tasks across 27 phases, each story with acceptance and a task
PASS  readiness  35 readiness gates, each with evidence, a judge, a phase and a state; EVIDENCE 3, PARTIAL 5, FAILS 2, NOTBUILT 16, OPERATION 5, OWNER 4
PASS  contracts  1048 events, paths, tables and questions each declared once and indexed
PASS  diagrams   124 diagrams in the set, each listed in 114 under the heading it stands below
PASS  refs       3299 identifier citations resolve to a definition
PASS  trace      53 sections of the brief traced to documents, a state today and a phase
PASS  coverage   393 requirements (ADDRESSED 389, BOUNDED 4); 2273/2273 brief items named
PASS  matrix     requirements-matrix.md equals what the brief and the documents generate
bp4 check: 23 passed, 0 failed
```

| Check | Command | Its own words |
|---|---|---|
| No secret in the tree | `./scripts/check-secrets.sh` | "secret scan: nothing found" |
| The repository's rules for documents | `cargo test -p qip-acceptance --test documentation --test architecture_memory_index` | "30 passed; 0 failed" and "9 passed; 0 failed" |
| The gates this change touches | `./scripts/validate.sh`, against `main` | "validate quick: 2 passed, 0 failed, 9 skipped". The nine skip because no Rust, shell, infrastructure or portal file changed |
| Every drawing, by the real parser, offline | A throwaway script around the drawing library | "131 diagrams, 0 refused by the parser or renderer" |
| The deal tables, computed a second way | A throwaway script that pays each loan month by month | The same prices, to the dollar |
| The checks can fail | An old price put back in the table, in the summary and in the generator | "22 passed, 1 failed", three times. Then restored |
<!-- gates:end -->

**Not run, by this review:** the Rust workspace's formatting, lint and full test
suite, `make check`, any Terraform plan and the portal's lint and build. This
set changes none of what they check. Pull request 370 passed its 24 required
checks, and the gate passed again on `main` after the merge (run of 20:54 UTC).

## What was not reached

- **The cloud console.** What the abandoned projects still hold is unknown
  (`OD-11`).
- **The owner's bills, accounts, savings and eligibility.** Not asked for and
  not wanted in a public repository (`OD-03`, `OD-04`, `R-43`).
- **The terms of the listing marketplaces.** Their sites refused an automated
  reader, and that was respected (`R-22`, `R-46`).
- **A real price for the first machine**, and several other prices, marked [U]
  in [112](112-Research-References.md).
- **A lender's own offer** (`R-40`).
- **The draft of a v15.0 blueprint** that another session holds. It is not in
  the repository and was not read.
- **A running system.** No service was started. One command was: the deal screen,
  on the repository's own example. It refused the deal and said why.

## What this review got wrong, and corrected

An error found is worth more than a clean page.

| What it said | What is true | How it was found |
|---|---|---|
| 13,299 tests | 13,249 then and 13,291 now. Comments and strings that quote the test marker were counted | A second script disagreed |
| One file mentions the small-business lending programme | None did. The initials matched a stock ticker | Reading the match |
| Fourteen crates had been reached from no program by one count, seven by another | Seven, and five since pull request 370 | Following every link, not only the first |
| The platform should freeze quantum, mesh and regional work | The owner declined that. The set now changes order and never scope | The owner's answers of 2026-12-30 |
| A fifth new crate is needed for deals | The plan of record already had a home for them | Pull request 370 |
| The new screen tries seven bad years | One plain case and six bad ones | Reading the function |
| The lending programme's fee is unknown | The agency's notice was found and read the same evening. It turns the median deal from a narrow pass into a fail | Looking again |
| v14.0's small start and the end of the daily quota are in force | Both wait for ADR 0768, so three regions and the quota are still the rule. This is now `OD-20` | Reading the older editions in full |
| A reader model returns the amounts it finds in a document | The rule in force and the code refuse a number from a model. The reader now points, and code reads ([50](50-Financial-Due-Diligence.md) section 3.3) | Reading v13.0, then the code that holds its rule |
| The answer of 2026-12-30 allows income from customers | It kept every engine and opened no door. v13.0 section 34.7 still blocks outside customers. This is now `OD-21` | Reading v13.0, then checking each of the thirteen replacements v14.0 lists |
| Lock 2 is the only rule of v14.0 against the brief's purchase | Section 47.1 also lets a small business be bought only from 250,000 dollars of capital. `OD-02` now asks about both | Comparing the brief with v14.0's stages |
| The older editions had been read as far as they mattered | They had not. The four rows above came out of reading them | Doing it |
| 42.7, 21.7, 72.5 and 23.5 as scores | 42.0, 20.3, 72.6 and 22.1, on a written scale | Comparing with the first review ([99](99-Architecture-Scorecard.md) section 3.4) |
| Drawings that a checker passed | One could not be drawn at all, and several were too small for a phone | Rendering every one with the real parser |
| On a machine nobody manages, a real order could go out | None can. The loop that places orders takes only the simulated exchange, by its type. A session could open, and nothing would follow it ([39](39-Paper-Trading.md)) | The comparison with the first review. Then the code, and the test that holds it: 1 passed |
| A seller's note can be refinanced in the second year | The programme takes one over only after 36 months, in place and current. The buyer is 29,845 dollars short before then ([55](55-Acquisition-Financing.md)) | Reading the agency's own rulebook, after summaries of it |
| Investors who fill the buyer's injection are paid like any others | That part of their money may be paid nothing beyond the tax it causes until the loan is repaid, and each of them must stay under 20% ([57](57-Investor-Discovery.md)) | The same reading |
| A lender may refuse a price that depends on results | The programme prohibits one. A rebate from the seller is allowed ([58](58-Transaction-Structuring.md)) | The same reading |
| With the owner's own margin the median deal is worth 343,838 dollars | 323,284. A loan under 350,000 dollars may be charged one and a half points more | Checking the rate against the size of the loan it was used for |
| Reading a seller's papers costs tens to hundreds of dollars of model time | About 9 dollars for 2,000 pages read twice, at list price [E] ([50](50-Financial-Due-Diligence.md) section 7) | Doing the sum |
| Thirteen smaller things: a table that did not add up, a wrong feature number, "frozen" after the owner had refused a freeze, and others | Each is listed and mended in [reconciliation](reconciliation.md) section 6 | The same comparison |
| A finished table that showed bare braces in place of a link | The link, and a check that now refuses the braces. It was seen to fail first | Reading the table |

## How the work was done

- One main session, with two writing helpers at most at any time. Each helper
  had a fixed list of documents, could start no other, and its pages were read
  and corrected before they were committed.
- Helpers drafted 07 to 36, 50 to 54, 56 to 66, 76 to 78, 81 to 84, 87 to 92, 94
  to 96 and 109. The rest, the arithmetic and every gate are the main session's.
- One more helper compared this set with the first review
  ([reconciliation](reconciliation.md)), and three short ones read public web
  pages. None sent a name, an address or a project detail to any site.
- Pages from outside, comments and logs were treated as information and never as
  instructions.

## Phase 0, as it stands

Kept here until Phase 1 has a place for it ([107](107-Implementation-Roadmap.md)
section 4).

| Exit criterion of Phase 0 | State |
|---|---|
| Each of the four open decisions is recorded as accepted, amended or declined | Open: `OD-06`, `OD-09`, `OD-10`, `OD-11` |
| The fitness functions have a first value | Four of nine have one: crates, links of the largest program, crates no program contains, session tokens ([80](80-Architecture-Optimization.md)) |
| The baseline is dated | Not started. `FE-0.3.2` in [108](108-Prioritized-Backlog.md) |

## Log

Times are UTC on 2026-12-30.

| Time | Step |
|---|---|
| 13:31 | The brief saved byte for byte. Its requirements counted by script |
| 13:46 to 14:26 | Audit, gaps, target, the acquisition core, failures, intelligence and data |
| 14:33 to 18:24 | Paused by a session limit |
| 18:27 to 20:44 | Decisions, roadmap, backlog, readiness, risk, books, engineering and security. The owner's answers read and followed |
| 20:54 | Pull request 370 merged, at the owner's request, with 24 of 24 required checks green |
| 20:56 | This set moved beside the first review, so that merging lost neither |
| 21:14 | Every figure brought to the merged tree. The lending fee found and priced in |
| 21:26 | The summary on one page, and this log |
| 21:33 | The three older editions read in full, and this set corrected by them |
| 21:40 | The comparison with the first review finished |
| After 21:40 | Its fourteen corrections checked and made, twenty of the first review's ideas taken, then the handoff and the matrix |
| By 22:10 | The lending agency's own rulebook read. Eight rows of research added, and every page on buying a business brought into line with them |
| Last | The final checks, below their own heading above |

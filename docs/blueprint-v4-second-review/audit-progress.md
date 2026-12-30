# Audit progress

What this review read, what it measured and with which command, what it did not
reach, what it got wrong and corrected, and which checks ran. The findings are
in [02](02-Existing-Architecture-Audit.md) and [03](03-Gap-Analysis.md). This
page is the evidence behind them.

## Where the review stands

| Item | State on 2026-12-30 |
|---|---|
| Numbered documents 00 to 116 | All 117 written |
| Requirements taken from the brief | 393, each with a row in [requirements-matrix.md](requirements-matrix.md) |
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
| Outside research | 57 entries: 48 facts with a source, three of them from the repository itself, and nine that say what could not be found | [112](112-Research-References.md) |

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
| After 21:40 | Its fourteen corrections checked and made, twenty of the first review's ideas taken, then the handoff, the matrix and the final checks |

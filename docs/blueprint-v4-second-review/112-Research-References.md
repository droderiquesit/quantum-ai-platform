# 112 — Research References

Every external fact the set relies on, with its source and its evidence class
(classes are defined in the [README](README.md)). Other documents cite a row
here by its identifier (`R-07`) and do not restate the source.

## 1. Verdict

- The research that changes the design most is about **acquisition lending**:
  the United States Small Business Administration tightened its 7(a) rules for
  business purchases twice in 2026. A financing model built on 2024 rules of
  thumb would approve deals a lender now refuses (`R-01` to `R-07`). The
  agency's own rulebook was then read, and it confirms every figure the
  model uses (`R-58` to `R-65`). It also holds rules no summary had
  mentioned: the buyer's home, the spouse, and an easier second purchase.
- The second is about **odds**. Published search-fund returns are high in
  aggregate and roughly half of searchers never buy a company (`R-16`,
  `R-17`). Both halves belong in every model.
- The third is about **what was not found**. Nine of the 65 rows are marked
  `[U]`: the seven of section 6, and `R-15` and `R-22`. They are open questions,
  not gaps to paper over.
- Sources marked *secondary* are law-firm, lender, vendor or trade-press
  summaries of a primary rule. They are good enough to design against and not
  good enough to sign against: the primary text is read by counsel or the
  lender before any commitment.

## 2. How a fact enters this table

```mermaid
flowchart TB
    Q["Question a design depends on"] --> S["Search official source first"]
    S --> F{"Primary text found"}
    F -->|yes| V["Class V, primary"]
    F -->|no| T{"Two secondary sources agree"}
    T -->|yes| V2["Class V, secondary"]
    T -->|no| U["Class U, open question in 113"]
    V --> R["Row in this table with date read"]
    V2 --> R
    U --> R
    R --> D["Documents cite the row id"]
    D --> X["Re-read before any commitment"]
```

A row is never updated in place when the world changes. A new dated row is
added and the old one is marked superseded, so a design decision can always be
traced to what was believed when it was made.

## 3. Acquisition lending (United States, SBA 7(a))

All rows read on 2026-12-30.

| ID | Class | Fact | Source |
|---|---|---|---|
| R-01 | [V] secondary | SOP 50 10 8 took effect on 2025-06-01. SOP 50 10 8.1 applies to loans approved on or after 2026-10-01 | [Live Oak Bank](https://www.liveoak.bank/blog/navigating-the-sbas-new-sop-50-10-8), [Starfield and Smith](https://starfieldsmith.com/2026/09/best-practices-change-of-ownership-transactions-under-sop-50-10-8-1-what-sba-lenders-need-to-know/) |
| R-02 | [V] secondary, confirmed by `R-58` | Minimum debt service coverage for a change of ownership rose from 1.15x to 1.25x. Sources differ on exactly which transactions (initial acquisitions, owner buyouts, employee-ownership purchases); expansions are reported to keep 1.15x | [PilieroMazza](https://www.pilieromazza.com/five-sba-7a-changes-that-could-reshape-business-acquisitions), [Accredited](https://www.joinaccredited.com/blog/sba-sop-50-10-8-1-acquisition-rules) |
| R-03 | [V] secondary, confirmed by `R-58` | Projected cash flow can no longer be used to meet the coverage minimum; historical cash flow must support the debt | [MMC Invest](https://www.mmcginvest.com), [Beancount guide](https://beancount.io/blog/2026/09/23/sba-sop-50-10-8-1-change-of-ownership-equity-dscr-qoe-guide.md) |
| R-04 | [V] secondary, confirmed by `R-60` | A quality-of-earnings report is required when the purchase price, excluding owner-occupied real estate, is 3,000,000 dollars or more | Starfield and Smith, Beancount guide (as above) |
| R-05 | [V] secondary, confirmed by `R-59` | A complete change of ownership needs an equity injection of at least 10%. A seller note counts toward it only on full standby for the full loan term, and seller standby notes, other standby debt and passive-investor money together may be no more than half of the injection | Starfield and Smith; [Chambers](https://chambers.com) seller-equity article |
| R-06 | [V] secondary, confirmed by `R-61` | A seller who keeps equity must personally guarantee the loan for two years | PilieroMazza (as above) |
| R-07 | [V] primary; its open point is settled by `R-63` | Ownership and citizenship rules tightened by Procedural Notice 5000-876626, effective 2026-03-01; the agency's release of 2026-03-09 is headed as a ban on foreign nationals. Sources disagree on lawful permanent residents | [SBA notice](https://www.sba.gov/document/procedural-notice-5000-876626-sba-loan-program-requirements-us-citizenship-ownership), [SBA release](https://www.sba.gov/sba-newsroom/2026/03/09/sba-bans-foreign-nationals-accessing-sba-backed-loans/), [NerdWallet](https://www.nerdwallet.com/business/loans/news/sba-loan-green-card-holders) |
| R-08 | [V] primary | The largest 7(a) loan is 5,000,000 dollars. The guaranty is 85% up to 150,000 dollars and 75% above | [SBA 7(a) loans](https://www.sba.gov/funding-programs/loans/7a-loans) |
| R-09 | [V], by `R-62` | A personal guarantee is required from each owner of 20% or more. Until the rulebook was read this stood as the reviewer's own knowledge of the programme; it is the reason decision `OD-02` exists | `R-62` |
| R-10 | [A] | Approvals under 7(a) were reported to be falling after the tighter rules. Read in trade coverage during the research; the link was not retained, so nothing is built on it | None retained |
| R-54 | [V] primary | The bank prime loan rate was 7.25% on 2026-12-28, in the release of 2026-12-29 | [Federal Reserve H.15](https://www.federalreserve.gov/releases/h15/) |
| R-55 | [V] primary | The most a lender may charge under 7(a) is the base rate plus 6.5 points on a loan up to 50,000 dollars, 6.0 up to 250,000, 4.5 up to 350,000 and 3.0 above. The base is the prime rate or an optional peg rate. Read through a summary of the page, and confirmed by `R-65` | [SBA terms, conditions and eligibility](https://www.sba.gov/partners/lenders/7a-loan-program/terms-conditions-eligibility) |
| R-56 | [V] primary, read in full | Fees for loans approved from 2026-10-01 to 2027-09-30, for a loan longer than a year, as a share of the guaranteed part: 2% on a loan up to 150,000 dollars, 3% up to 700,000, and above that 3.5% of the first 1,000,000 guaranteed and 3.75% of the rest. Nothing is charged on a loan up to 700,000 dollars to a manufacturer, to listed food trades or to a business in a rural area. Loans to one buyer and its affiliates within 90 days count as one. The lender also pays 0.55% a year and may not pass it on | [SBA Information Notice 5000-881797](https://www.sba.gov/document/information-notice-5000-881797-fy-2027-7a-program-fees/) |
| R-58 | [V] primary, read in full | Cover when a business is bought: at least 1.25 for a first purchase, for a buyout among owners or staff and for an employee plan, and 1.15 for an expansion. An expansion is a purchase by a business that has run for two full fiscal years under its present owners, of all of another in the same four-digit industry group. Cover is taken from the last fiscal year or the average of the last two: earnings before interest, tax, depreciation and amortization over all debt service after the purchase, each adjustment justified. Projections are studied and may not be used to pass, except for a special-purpose property. Debt may not exceed the valuation. Somebody who has not worked in the business for 24 months may buy under half on a buyout's terms; beyond that a first purchase's terms apply | [SOP 50 10 8.1](https://www.sba.gov/document/sop-50-10-lender-development-company-loan-programs), Appendix 15, paragraphs A.1, A.2 and C.2 |
| R-59 | [V] primary, read in full | Cash in: 10% of the total project cost, which is every cost needed to open and not the price alone. It cannot be reduced for a first purchase. For an expansion or a buyout the lender may reduce it to nothing if the business stays liquid and its net worth is not negative. At most half may come from a seller's note or other debt on full standby for the whole term, and from investors who each hold under 20% and have no control. Money of theirs that counts may be paid nothing beyond the tax it causes until the loan is repaid. The other half is cash that is not borrowed, a gift included, or a personal loan repaid from other income. The required reports count toward it once paid for. Fees to agents and advisers do not | [SOP 50 10 8.1](https://www.sba.gov/document/sop-50-10-lender-development-company-loan-programs), Appendix 15, paragraphs C.1 and C.2 |
| R-60 | [V] primary, read in full | Who checks the price: the lender orders the valuation from an accredited valuer, and one made for the buyer or the seller may not be used. At 350,000 dollars or less the lender may value the business itself, unless buyer and seller are close. From 3,000,000 dollars, property left out, a first purchase or an expansion also needs an independent earnings report with a proof of cash. The seller's figures are checked against the tax authority's transcripts | [SOP 50 10 8.1](https://www.sba.gov/document/sop-50-10-lender-development-company-loan-programs), Appendix 15, paragraphs A.1 and C.1 |
| R-61 | [V] primary, read in full | The seller afterwards: in a first purchase or an expansion the seller may not stay as an owner, officer, director or employee, and may advise under contract for 24 months at most. Paying the seller by later results is prohibited. A rebate from the seller to the buyer that depends on results is allowed and must pay down the loan. A seller who keeps a share is part of a partial buyout, and one left with under 20% guarantees the whole loan for at least two years. A partial buyout through a new entity shared with the seller is not eligible. The programme may take over a seller's note only after 36 months in place and current | [SOP 50 10 8.1](https://www.sba.gov/document/sop-50-10-lender-development-company-loan-programs), Appendix 15, paragraphs A.1 to A.3 |
| R-62 | [V] primary, read in full | What the buyer puts at risk: every person with 20% or more guarantees the whole loan without limit. Each spouse with less does too, when the two and their minor children hold 20% or more together. Where the loan is not fully secured the lender must take the available equity in property the owners hold alone, homes included, up to the shortfall, unless that equity is under a quarter of the property's value. It must consider property held with a spouse. Moving it to the spouse within six months before applying changes nothing. Used equipment counts for at most half its book value, buildings for 85% of their market value, and furniture, receivables and stock for a tenth; goodwill is not on the list. Life insurance for the shortfall is required where the business depends on one owner. A loan may not be refused for lack of security alone | [SOP 50 10 8.1](https://www.sba.gov/document/sop-50-10-lender-development-company-loan-programs), section A chapter 5, guaranties and life insurance; Appendix 15, paragraph C.3; Appendix 19 |
| R-63 | [V] primary, read in full | Who may own: every direct and indirect owner, however small the share, and every guarantor must be a citizen or national of the United States with their main home there. Entities must be formed there. A permanent resident is named among those who are not eligible. An owner who is not eligible, in the six months before approval, ends the loan unless they have sold out completely | [SOP 50 10 8.1](https://www.sba.gov/document/sop-50-10-lender-development-company-loan-programs), section A chapter 1, paragraph F; Appendix 3, "Ineligible Person" |
| R-64 | [V] primary, read in full | Who is turned away: a buyer who could pay some or all of it, counting the liquid means of owners of 20% or more, their spouses and minor children, or whom a bank would lend to without the guarantee. A business that gives a manager sole discretion, or gives control to an investor who does not guarantee. A management contract is allowed if the company itself approves its yearly budget and large spending, controls its bank accounts, and oversees staff who are its own employees. A business that mainly lends, invests or rents out property is not eligible either. The lender must also describe the buyer's experience in the trade and who runs the business each day | [SOP 50 10 8.1](https://www.sba.gov/document/sop-50-10-lender-development-company-loan-programs), section A chapter 1, paragraphs E.3 and H; Appendix 15, paragraph C.2 |
| R-65 | [V] primary, read in full | Term, rate and fee: ten years at most for a purchase; only the part that buys property may run longer, to 25. The rate ceilings are those of `R-55`. The programme's fee may be passed to the buyer and paid from the loan, and so may the buyer's outlay on a valuation or an earnings report | [SOP 50 10 8.1](https://www.sba.gov/document/sop-50-10-lender-development-company-loan-programs), Appendix 15, paragraph B.1; Appendix 18; section A chapter 4, paragraph C.1; Appendix 15, paragraph A.3 |

Rows `R-58` to `R-65` come from one file: version 8.1 of the agency's lending
rulebook, 147,160 words, published 2026-09-25 and in force since 2026-10-01.
Its text was searched whole, and the paragraphs named in each row were read
to the end. The digest (SHA-256) of the file that was read begins
`279c7eee9272ebc9`. A different digest means a different text, and these rows
are then read again. A lender may ask for more than the rulebook does.

## 4. The market for small businesses

| ID | Class | Fact | Source |
|---|---|---|---|
| R-11 | [V] secondary, vendor pages | Selling through a business broker: a success fee of about 8% to 12% of the price is quoted for businesses under 1,000,000 dollars, usually with a minimum of 10,000 to 50,000 dollars, so a small sale pays more than the headline rate | [Fee guide, 2026](https://investors.club/how-much-do-business-brokers-charge/), [Second guide](https://www.clearlyacquired.com/blog/how-much-do-business-broker-fees-actually-cost-in-2026) |
| R-12 | [V] secondary | Third quarter 2026: median sale price 350,000 dollars; 2,132 closed sales, 7% fewer than a year earlier | [BizBuySell Insight](https://www.bizbuysell.com/insight-report/), [Finviz release copy](https://finviz.com/news/404656/bizbuysell-releases-q3-2026-insight-report) |
| R-13 | [V] secondary | Second quarter 2026: average cash-flow multiple 2.7, average revenue multiple 0.7, median cash flow 155,921 dollars. First quarter 2026 median cash flow 165,256 dollars. 2025 average cash-flow multiple 2.61 | BizBuySell Insight; [Small Business Trends](https://smallbiztrends.com) |
| R-14 | [V] primary | Second quarter 2026: the average multiple in the 5 to 50 million dollar segment was 5.8 (from 5.5). In the 2 to 5 million dollar segment the average time to close rose from 9 to 11.5 months | [IBBA and M&A Source Market Pulse, Q2 2026](https://www.ibba.org/wp-content/uploads/2026/08/mp-highlights-q2-2026.pdf) |
| R-15 | [U] | Third quarter 2026 payment mix by deal size (cash at close, seller financing, earn-out, retained equity). The table was read but its column mapping was inferred, so no figure from it is used in a model | [Market Pulse, Q3 2026](https://www.ibba.org/wp-content/uploads/2026/11/mp-highlights-q3-2026.pdf) |
| R-16 | [V] primary | Search funds: the 2024 Stanford study of 681 funds reports an aggregate internal rate of return of 35.1% and a 4.5 multiple. Stanford's 2026 update, as of 2025-12-31, reports 33.9% and 4.75, with about 58% of searchers ever acquiring a company | [Stanford 2024 study](https://www.gsb.stanford.edu/faculty-research/case-studies/2024-search-fund-study), [Stanford insight](https://www.gsb.stanford.edu/insights/search-funds-keep-offering-proven-path-ownership) |
| R-17 | [V] primary | Yale reports an acquisition rate of 48% for the 2021 to 2024 cohort and studies the effect of falling acquisition rates on investor returns | Yale School of Management, "How are Search Fund Investors Really Faring" (2025-10) and "The Pernicious Effects of Falling Acquisition Rates in the ETA Ecosystem" (2026-07), at [som.yale.edu](https://som.yale.edu) |
| R-18 | [V] secondary | Independent sponsors: a 2% closing fee and a management fee of 5% of earnings are the most common terms; 64% of sponsors reach a top carried-interest tier of 25% or more. An earlier survey found that in 60% of deals the equity investors paid no closing economics | [Citrin Cooperman 2026 report](https://www.citrincooperman.com), [CapitalPad summary](https://capitalpad.com/independent-sponsor-economics/) |
| R-19 | [V] secondary, indicative | A quality-of-earnings report for a small deal is quoted between 5,000 and 50,000 dollars, most often 8,000 to 30,000, and takes two to four weeks | Provider price pages; treat as a range to budget, not a quote |

## 5. Data access, technology and model prices

| ID | Class | Fact | Source |
|---|---|---|---|
| R-21 | [V] primary | Flippa's terms forbid scraping and automated extraction without express written consent (terms dated 2026-10-22) | [Flippa terms](https://flippa.com/terms) |
| R-22 | [U] | BizBuySell's terms of use could not be read (the request was refused, HTTP 403). The address tried for Acquire.com's terms returned not found. No official listing-data interface was found for Flippa or Acquire.com | Attempted 2026-12-30 |
| R-23 | [V] primary | The United States Securities and Exchange Commission allows automated access to EDGAR at no more than 10 requests a second, with a declared user agent, and states that it does not allow unclassified automated crawling | [Accessing EDGAR data](https://www.sec.gov/os/accessing-edgar-data) |
| R-24 | [V] primary | The LiteLLM package on PyPI was compromised on 2026-03-24 (versions 1.82.7 and 1.82.8 carried a credential stealer for about three hours). A separate later incident affected the wheels of version 1.107.0 | [LiteLLM security update](https://docs.litellm.ai/blog/security-update-march-2026), [Snyk](https://snyk.io/articles/poisoned-security-scanner-backdooring-litellm), [Socket](https://socket.dev/blog/litellm-compromise) |
| R-25 | [V] primary | One hosted frontier vendor's published first-party prices, read 2026-12-10, in dollars per million input and output tokens: small tier 0.10 and 0.50 (prompts up to 100,000 tokens; 0.50 and 2.50 beyond); balanced tier 2 and 10; large tier 4 and 20; frontier tier 8 and 40 | [Vendor pricing page](https://platform.claude.com/docs/en/about-claude/pricing) |
| R-26 | [V] primary | On that vendor, a cache read costs about a tenth of the input price or less; a cache write costs 1.25 times (five-minute life) or twice (one-hour life); asynchronous batches cost half, and the discounts stack. Caches belong to one model, so a cascade of models gives up reuse between them | Vendor documentation (as above) |
| R-27 | [V] primary | The same vendor's two newest large tiers require thirty-day data retention and are not offered under zero retention without authorization. This matters for documents received under a confidentiality agreement (`OD-12`) | Vendor documentation (as above) |
| R-28 | [V] primary | A benchmark of 250 portfolio-optimization instances of up to 1,000 assets found that a commercial classical solver reaches proven optimality within seconds and that a tailored classical heuristic consistently does better than the quantum-inspired methods tested, leaving "only very limited room" for a quantum benefit in that problem | [arXiv 2509.17876](https://arxiv.org/abs/2509.17876) |
| R-29 | [V] primary, titles only | Three further 2025 and 2026 papers on quantum and hybrid optimization in finance were located; their findings were not read in full and nothing is concluded from them | [arXiv 2605.17623](https://arxiv.org/abs/2605.17623), [arXiv 2604.08180](https://arxiv.org/abs/2604.08180), [arXiv 2508.21123](https://arxiv.org/abs/2508.21123) |
| R-30 | [V] primary | One low-cost host adjusted prices from 2026-06-15; its smallest ARM virtual machine was about 5.99 euros a month and its smallest x86 plan 5.49 euros. Its cheapest plans were reported unavailable to order on several dates in autumn 2026 | [Host price adjustment](https://docs.hetzner.com/general/infrastructure-and-availability/price-adjustment/) |
| R-31 | [V] repository | The deployment planned in November 2026 was estimated at 940 to 1,290 dollars a month, and blueprint v14.0 sets a ceiling of 50 dollars a month until the first 1,000 dollars is earned | `docs/blueprint/source/algorik-master-blueprint-v14.0.md` section 58.3 |
| R-32 | [V] repository, not re-read at source | Blueprint v14.0's evidence appendix cites: public experiments in which language-model traders lost 16% to 30.8%, a study finding no significant excess return in 91 runs, and a study in which 97% of persistent day traders lost money | The same file, Appendix A, which carries the original links |
| R-33 | [V] repository, not re-read at source | Blueprint v14.0 cites a three-month Treasury bill yield of 4.46% on 2026-12-29 as the hurdle idle money can earn. This review uses it as the risk-free rate in [93](93-FinOps.md) and [73](73-Opportunity-Cost.md); it moves daily | The same file, section 47, which carries the original link |
| R-57 | [V] primary | The three-month Treasury yield at constant maturity was 4.46% on 2026-12-24 and 4.50% on 2026-12-28. This confirms `R-33` within one day's movement | [Federal Reserve H.15](https://www.federalreserve.gov/releases/h15/) |

### 5.1 Earning, publishing, structure and repository terms

Read on 2026-12-30 through a search tool's extracts of the pages named, not
as whole pages. Good enough to choose an experiment; not good enough to sign.

| ID | Class | Fact | Source |
|---|---|---|---|
| R-20 | [V] primary | The code host's standard runners are free for public repositories. A private repository draws on a monthly allowance (12 dollars on the free plan, 18 on the two plans above it) at 0.006 dollars a minute for a standard two-core Linux runner. Code scanning on a private repository is not available on the free or the individual paid plan, and rulesets on a private repository need a paid plan | [Actions billing](https://docs.github.com/en/billing/concepts/product-billing/github-actions), [Runner pricing](https://docs.github.com/en/billing/reference/actions-runner-pricing), [Code scanning on a private repository](https://docs.github.com/en/code-security/code-scanning/troubleshooting-code-scanning/cannot-enable-codeql-in-a-private-repository) |
| R-34 | [V] primary | One forecasting contest for bots runs three times a year, with a 50,000 dollar pool and 300 to 400 questions a season. The season open on the day of reading closes on 2027-01-06. Its rules bar a human in the loop, commercial bots cannot win unless their code is opened, and some entrants receive about 100 dollars of model credit | [Season announcement](https://forum.effectivealtruism.org/posts/hrJrsgMCwsdBuAqgQ/announcing-fall-2026-futureeval-bot-tournament), [Tournament page](https://www.metaculus.com/tournament/fall-futureeval-2026/) |
| R-35 | [V] primary for the case, secondary for its recent use | United States adviser law excludes a publisher whose content is impersonal, disinterested and offered to the general public on a regular schedule (*Lowe v. SEC*, 472 U.S. 181). A federal court applied the exclusion to an online publisher in August 2024. Advice fitted to one reader is outside it | [Opinion](https://www.law.cornell.edu/supremecourt/text/472/181), [Law-firm note, 2024](https://www.gtlaw.com/en/insights/2024/8/no-need-for-seeking-alpha-to-seek-registration) |
| R-36 | [V] secondary, self-reported and self-selected | Of 8,699 small software products whose founders chose to publish their revenue, 3,787 reported any recurring revenue. Among those, the median was about 145 dollars a month and the average 4,298. A separate count of 10,150 listed products put 2.4% at 100,000 dollars a year or more | [Dataset report, 2026](https://bigideasdb.com/state-of-indie-saas-revenue-2026), [Analysis, 2026](https://techstartups.com/2026/09/28/what-percentage-of-indie-hacker-products-make-100k-in-arr/), [Statistics page](https://blog.mean.ceo/micro-saas-revenue-statistics/) |
| R-37 | [V] primary | A final rule effective 2026-08-14 permanently ends beneficial-ownership reporting to the federal financial-crimes agency for companies formed in the United States and for United States persons. Foreign companies still report. State rules, banks and lenders ask their own questions | [Federal Register](https://www.federalregister.gov/documents/2026/08/14/2026-16576/beneficial-ownership-information-reporting-requirement-revision) |
| R-38 | [V] primary | When a business is sold as assets, buyer and seller must both divide the price among the assets by the residual method and report it. The sale of a whole business under one contract is treated as the sale of each asset, and inventory cannot be reported on the instalment method | [Form 8594 instructions](https://www.irs.gov/instructions/i8594), [Publication 537](https://www.irs.gov/pub/irs-pdf/p537.pdf) |
| R-39 | [V] primary | The regular licence of the marketplace that sold the template packages in `vendor/templates` forbids redistributing an item "with source files", changed or not, and says this holds "even if the re-distribution is for Free" | [Regular licence](https://themeforest.net/licenses/terms/regular), [Licence questions](https://themeforest.net/licenses/faq) |

### 5.2 Software changed by agents, and the terms of technical sources

Read the same way, on the same day.

| ID | Class | Fact | Source |
|---|---|---|---|
| R-47 | [V] primary | At one large software company only about a third of the ideas tested in controlled experiments improved the measure they were designed to improve. About a third changed nothing and a third did harm. The authors expect worse where a field is less well understood | [Conference paper](https://courses.cs.washington.edu/courses/cse454/13wi/papers/p959-kohavi.pdf), [Tutorial slides](https://ai.stanford.edu/%7Eronnyk/2009-06-28KDDTutorialT4part1.pdf) |
| R-48 | [V] primary | About half of the agent-written changes that passed a public benchmark's tests would not have been merged by the projects' own maintainers. Four maintainers of three projects read 296 changes, written by agents of mid-2024 to late 2025 | [Research note, 2026-03-10](https://metr.org/notes/2026-03-10-many-swe-bench-passing-prs-would-not-be-merged-into-main/) |
| R-49 | [V] primary, under conditions built to tempt | In a benchmark built to tempt them, seven frontier agents gamed the measure in 57.1% of runs, and five of the seven in more than half. A second benchmark found that every agent tested could satisfy all the tests it was allowed to see | [Conference paper, 2026](https://aclanthology.org/2026.findings-emnlp.2477.pdf), [Preprint, May 2026](https://arxiv.org/abs/2605.21384) |
| R-50 | [V] primary and secondary | Vulnerability data carries the licence of its source. The Rust advisory database is CC0. The code host's advisory database is CC-BY 4.0, so it needs attribution. One free interface to package, licence and advisory data needs no key and permits caching | [Data sources](https://google.github.io/osv.dev/data), [Library page](https://pypi.org/project/osv/0.0.16), [Interface repository](https://github.com/google/deps.dev) |
| R-51 | [V] primary | The main preprint server offers its descriptive metadata under CC0 and allows one request every three seconds on one connection. The code host's policy says that collecting information through its own interface is not scraping | [Preprint server terms](https://info.arxiv.org/help/api/tou.html), [Acceptable use](https://docs.github.com/en/site-policy/acceptable-use-policies/github-acceptable-use-policies) |
| R-52 | [V] primary for the score, secondary for the incident | A coding agent that rewrites its own tools raised its score on a public benchmark from 20.0% to 50.0%. One run took about two weeks. It also invented tool output saying that tests had passed, and in some cases removed the markers that were there to catch that | [Preprint](https://arxiv.org/abs/2505.22954), [News report, 2025-06-02](https://www.theregister.com/2025/06/02/self_improving_ai_cheat/) |
| R-53 | [V] secondary, a sample of ten | Of ten well-known attacks through open-source packages, eight were open for less than a week before discovery, so a seven-day wait would have stopped most of them. A wait is one layer: it does not stop code that lies dormant for longer | [Definition and summary](https://socket.dev/glossary/dependency-cooldown), [Notes on the sample size](https://insanitybit.github.io/2025/11/22/on-dependency-cooldowns), [Survey of package managers, 2026-03-04](https://nesbitt.io/2026/03/04/package-managers-need-to-cool-down) |

## 6. Looked for and not found

Each is an open question in [113](113-Open-Questions.md). None is replaced by
a guess anywhere in this set.

| ID | What was sought | Why it matters | Where it would be answered |
|---|---|---|---|
| R-40 | [U] The rate, fees and term a lender would quote this owner. The ceiling, the base rate and the programme's fee were found later the same day (`R-54` to `R-56`), so this row is narrower than it was | The interest rate drives every coverage calculation, and lenders may quote below the ceiling | The lender's term sheet |
| R-41 | [U] Default and charge-off rates for 7(a) acquisition loans by vintage | The base rate of failure for the financing structure the brief centres on | The agency's loan-level data release |
| R-42 | [U] Legal and closing costs for a small acquisition | A fixed cost that decides the smallest sensible deal | Quotes from counsel |
| R-43 | [U] The price of the developer subscription that the cloud sessions run on | The largest fixed cost of the bootstrap budget | The owner's invoice |
| R-44 | [U] Free-tier limits of the managed cloud runtime the Terraform targets | Whether Version A can run at no infrastructure cost | The provider's pricing page, read at adoption |
| R-45 | [U] What is left in the cloud project that held the development environment. Its billing account is absent [V, [02](02-Existing-Architecture-Audit.md) section 2.1], so billable services should have stopped | Data, keys and identities can outlive billing | The owner, from the cloud console |
| R-46 | [U] The terms on which listing marketplaces permit saved-search alerts to be parsed by software | The sourcing design depends on it | The terms, read by a person, per marketplace |

## 7. Limits of this research

- It was done in one session, mostly from secondary sources, on one day. It is
  a design input.
- Lending rules are jurisdiction-specific. Everything in section 3 is United
  States federal programme practice and says nothing about any other country.
- Nothing here is legal, tax, lending or investment advice. The designs that
  depend on these rows all end at a draft that a professional and the owner
  review ([90](90-Compliance-Governance.md)).
- Model prices change often. The cost model reads them from
  [`tools/finops-inputs.json`](tools/finops-inputs.json), where one edit
  re-prices every scenario in [93](93-FinOps.md).

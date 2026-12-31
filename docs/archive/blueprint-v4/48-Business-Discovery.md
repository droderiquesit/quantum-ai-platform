# 48. Business discovery

> [Blueprint v4](README.md). Built today: nothing. Authority: read permitted sources only.

## The access problem, stated first

The brief names twenty sources. Most of the marketplaces do not permit automated collection. BizBuySell's terms, as quoted by a search engine on 2026-12-30, bar the use of "any robot, spider or other automatic device or manual process, to monitor or copy any portion of the Product". The page itself refused an automated read, which makes the same point ([document 112](112-Research-References.md), S4). The owner should read the live terms. Third-party scraper vendors sell the data anyway and put the legal risk on the user. This blueprint does not use them. Lock 1 and invariant I11 of v14.0 settle it.

That costs less than it seems. These marketplaces send matching listings to registered buyers by email. The owner registers, saves a search, and forwards the alerts to a mailbox the platform reads.

## Source plan

| Source | How it is reached | Start |
|---|---|---|
| BizBuySell, BizQuest, BusinessesForSale, DealStream | Owner's saved-search email alerts, read from the owner's own mailbox. No crawling | Now |
| Acquire.com, Flippa, Empire Flippers, FE International, Website Closers, Quiet Light | Buyer account and email alerts; an API or feed only if their terms offer one | Now |
| Axial | Membership and qualification needed | After the first letter of intent |
| Business broker websites | Read terms per site; most small brokers offer email lists | Now, one by one |
| Investment bank opportunities | Relationship, not data. The owner is added to buyer lists | Later |
| Public company disclosures, corporate divestitures | SEC EDGAR, free, limit of 10 requests a second and a declared user agent | Now |
| Bankruptcy sale announcements | Court records and trustee notices; the federal court system charges per page | Watch only |
| Government auctions | Official auction sites, mostly assets and not companies | Low value |
| Franchise marketplaces | Franchise disclosure documents filed in some states are public and unusually detailed | Research |
| Commercial real estate marketplaces | Only when property comes with a business | Defer |
| Authorized private market databases | Paid, thousands of dollars a year | After revenue exists |
| Authorized business listing feeds | Ask each marketplace for a licence | One letter each, sent by the owner |

Additional legitimate sources the brief does not name: state business registries, professional licence rolls, SBA loan data (public, shows which industries repay), local business journals, retiring-owner programmes at small business development centres, accountants and lawyers who serve owners, and suppliers. The last three are people. They tend to know first.

## Finding what is not listed

Off-market opportunities come from lawful public information: owner age inferred from years since registration, no online hiring, a site unchanged for years, a licence due to lapse, a parent company describing a unit as non-core. A model combines these into an estimate of how likely a sale is.

Two rules apply. **A guess is never shown as a listing.** The record type for a speculative acquisition candidate is different from the type for a confirmed business for sale, so no report can mix them. And the platform keeps company facts. It does not build profiles of private individuals: owner age is a band, used once and not stored with a name.

```mermaid
sequenceDiagram
  participant M as Owner mailbox
  participant R as Reader zone
  participant D as Deal desk
  participant O as Owner
  M->>R: listing alert
  R->>R: treat text as data, extract fields
  R->>D: Listing with source, licence, date, quote
  D->>D: match against known listings
  D->>D: screen
  D-->>O: weekly shortlist, with reasons for each rejection
```

## Matching

The same company appears on several sites with different names and prices. Matching uses region, industry, revenue band, year founded and text similarity, and needs two strong signals. A price that drops across copies is itself useful: it is recorded as a price history.

## Failure handling

| Fault | Response |
|---|---|
| Alert format changes | Extraction confidence drops, message goes to a review queue, nothing is guessed |
| Listing contains instructions to the reader | Stored as text. The reader has no tools to act ([document 89](89-Security-Architecture.md)) |
| Source ends access | Source is marked closed, coverage loss shown on the owner's page |

## Done when

Four weeks of alerts were read with field accuracy above 98% on a hand-checked sample of 100 listings, and no source is in use without a recorded licence decision.

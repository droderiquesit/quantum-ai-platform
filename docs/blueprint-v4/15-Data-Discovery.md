# 15. Data discovery

> [Blueprint v4](README.md). Built today: off by default; assesses a committed list only. Authority: proposes sources; owner approves cost and terms.

## The eighteen steps, grouped

| Stage | Steps from the brief | Done by | Output |
|---|---|---|---|
| Ask | Define the information requirement; determine its potential value | Rule plus owner | One-line need, value estimate |
| Look inside | Search existing internal datasets | Code | Found, or not found |
| Look outside | Discover external data sources; identify free alternatives; identify commercial alternatives | One model worker with web search | At most five candidates |
| Judge | Assess source reliability; evaluate permitted usage; evaluate licensing; evaluate cost; evaluate predictive usefulness; assess information uniqueness | Rules on a filled form; the model fills, a person reads terms | Accept, refuse, ask |
| Build | Select an appropriate acquisition method; develop an authorized connector; validate incoming data; establish an ongoing information stream | [Document 21](21-Custom-Data-Feeds.md) | Connector on trial |
| Keep or drop | Measure ongoing contribution; retire low-value sources | Code | Monthly table |

```mermaid
stateDiagram-v2
  [*] --> Needed
  Needed --> Found: internal data answers it
  Needed --> Searching
  Searching --> Judged
  Judged --> Refused: licence, cost or trust
  Judged --> Trial: owner approves
  Trial --> Active: changed a decision
  Trial --> Retired: 60 days without use
  Active --> Retired: 90 days without use
  Refused --> [*]
```

## Finding what we do not know exists

Three cheap habits beat any clever search:

1. **Post-mortems.** For every surprise, ask which public record would have shown it. That record becomes a candidate.
2. **Ask people.** Brokers, lenders and owners are asked one fixed question: "What do you look at that others miss?"
3. **Random reading.** One hour a month on sources outside the current list, chosen at random. Its results are logged like any other test.

## Methods, in order of preference

Official APIs, then authorized webhooks, public datasets and government data portals, RSS, licensed market feeds and commercial services, authorized email reports, public document extraction, streaming data, and last permitted web crawling, permitted website extraction and permitted browser automation. The last three need the terms read by a person and stored with a date.

If no interface exists, the question becomes whether an equivalent fact is available legitimately elsewhere, or whether the provider would sell or send it. Asking by email often works.

## Rules

Access restrictions, rate limits, privacy and licences bind every method. A site that refuses robots is not read by a robot, whatever a model suggests. The platform never signs in as someone else, solves a human check or hides what it is.

## Failure

The usual failure is hoarding. Cap: ten active sources in Version A. The eleventh must replace one.

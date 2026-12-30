## Part 6. Perception (PE)

This plane answers one question: what is out there. It finds lawful sources, reads them, and
turns what it reads into records that each carry two times, a source, a licence and a weight.
Every plane above reasons from those records and from nothing else, so an error made here is
copied into every forecast, valuation and size. Without the plane the system sees prices only.
With a careless one it is worse off: a backtest reads a number before it was published, ten
copies of one press release count as ten witnesses, and a research-only licence ends up behind
an order. PE1 to PE7 handle world data, PE8 and PE9 handle market data, and PE10 and PE11 turn
both into features and decide what to watch. All of it runs in the Reader zone: fetched text is
data and never an instruction (I4), and what reads the outside world cannot pay or act (I15).

### 6.1 Layers

| ID | Layer | It does | Lane | In the tree |
|---|---|---|---|---|
| PE1 | Source discovery and scouting | Finds candidate sources from the system's own gaps and errors, ranks them by value of information against cost, and retires the ones that stop earning | L3 | partial |
| PE2 | Lawful acquisition and licence decisions | Decides before every use whether a source may be read, for which uses, and what raw content may be kept | L3 to decide; L2 re-asks at each poll | partial |
| PE3 | Fetch, parse and normalise | Drives every connector through one runtime: timeout, rate limit, schema check, fingerprint, dedup, envelope | L2 for polled sources; L3 for crawls and bulk extracts | partial |
| PE4 | Two-time records and the point-in-time store | Stamps every record with when it was true and when it became knowable, and answers reads as of both | L2 to stamp and read; L3 for replay and training | partial |
| PE5 | Data quality and poisoning defence | Validates, scores, corroborates and quarantines records and sources before anything believes them | L2 for each record; L3 for each source | partial |
| PE6 | Entity resolution and ontology | Maps every name and identifier to one stable entity, and keeps merges and splits reversible | L3 to resolve; L2 reads the resolved identifier | partial |
| PE7 | Evidence, provenance and truth | Turns each claim into an `EvidencePacket`, weighs it by arithmetic, keeps contradictions, and holds the lineage from a decision back to its evidence | L2 for each claim; L3 for the graph | partial |
| PE8 | Market feeds, sequencing and order-book reconstruction | Decodes venue feeds with source sequence numbers and three times, detects gaps, and rebuilds each book deterministically | L0 in the cell; L2 at the centre | partial |
| PE9 | Tick lake and deterministic replay | Keeps market events in partitions with entitlements and checksums, and replays them exactly from a `ReplayManifest` | L3 to replay; written beside L0 and L2, never on the order path | partial |
| PE10 | Features and learned representations | Turns records into point-in-time numbers a model can use: spreads, depth, flows, text and time-series embeddings | L0 for cell features; L2 and L3 for the rest | partial |
| PE11 | Attention and active acquisition | Chooses what to watch more closely and what to stop paying for, by value of information against cost | L2 to wake; L3 to budget | partial |

### 6.2 How they connect

```
GR4 gaps, CO4 errors, VS4 strategies in use     lawful sources     venues
      |                                               ^               |
      v                                               | egress proxy  v
PE11 attention --> PE1 scout --> PE2 licence --> PE3 fetch         PE8 feeds, books --> EX1
      ^ cost per fact  ^ retire      | refusals     | envelope        |
      +------ MN3 -----+             v              v                 v
                                 KN2 books     PE5 quality --> RK4  PE9 tick lake --> CO9, GR5
                                                    |                 |
                                 PE6 entities <-----+                 |
                                     |                                |
                                     v                                v
                                 PE7 evidence --> PE4 two-time store --> PE10 features
                                     |                 |                  |
                                     v                 v                  v
                                 CO1, CO3          CO2, GR5          CO4, VS1, EX2
Rule: every arrow out of PE carries data. No arrow out of PE carries an instruction (I15).
```

### 6.3 What the register says

| Domain | Rows | Complete or deploy-ready | Partial | Missing | Blocked | Wired into a binary | Proven end to end |
|---|---|---|---|---|---|---|---|
| R12-DATA | 95 | 25 | 62 | 8 | 0 | 48 | 1 |
| R12-EVENT | 11 | 1 | 10 | 0 | 0 | 5 | 0 |
| R12-EVID | 25 | 2 | 23 | 0 | 0 | 11 | 0 |
| R12-TICK | 97 | 28 | 66 | 3 | 0 | 57 | 1 |
| R13-DATA | 8 | 8 | 0 | 0 | 0 | 0 | 0 |
| R13-EVID | 1 | 1 | 0 | 0 | 0 | 0 | 0 |

Measured 2026-12-29. Of 237 rows, 65 are complete or deploy-ready, 161 are partial and 11 are
missing; 121 are wired into a binary and only 2 are proven end to end. The plane is mostly
built as logic and mostly unproven as a running path. The nine R13 rows (the worldwide fetch
fleet, corroboration by independence, personal-data redaction) are complete as code and wired
into no binary, and 23 of the 25 evidence rows are partial.

### 6.4 Done when

- A replay of any decision from the event log finds no record that was read before its
  knowable instant. One planted future-dated record makes the check fail.
- Every source in the catalogue has a licence decision older than its first fetch and younger
  than its re-check date, and a source licensed for research only is in no catalogue a
  decision can read.
- No deployed process reaches an outside host except through a listener of the egress proxy,
  and a process handed an `https` address refuses it without opening a socket.
- At least ten sources were found, tested and connected by PE1 itself, and at least one was
  retired for adding nothing.
- Any belief that moved a decision can be walked back to the claims, documents and sources it
  rests on, and the walk fails loudly when one of them is gone.
- Planted bad records are caught at 99% or better, and no fetched text has ever reached a tool
  call, a policy value or a payment.

### PE1 · Source discovery and scouting

| | |
|---|---|
| Lane | L3. A scouting pass runs on a cadence and never holds up a fetch or a decision |
| Takes | `GapSignal` from GR4; forecast errors by entity from CO4; entities each strategy uses from VS4; probe evidence and health from PE3; the legality verdict from PE2; profit by evidence source from MN4 |
| Gives | A `RegistrationDecision` with its reasoning to PE2 and PE3; every lifecycle transition to KN2; one `SourceValue` for each source and month to MN3 and PE11 |
| Waits on | The owner's price of information, 0 US dollars today. Door 1 for a source that needs an account and Door 4 for one that costs money: until then PE1 ranks it and drafts the request for the owner |
| Sources | v10.1 §7, §43; v12.0 §6; v13.0 §35; v14.0 §51 |
| In the tree | partial. `backend/crates/services/qip-data-finder/src` (`DataFinder::assess`, `source_alpha::net_score`, `lifecycle::policy`), run from `backend/crates/apps/qip-deepbrain/src/discovery.rs` on a cadence that defaults to off. `CrawlFrontier` and `CrawlGovernor` in `backend/crates/services/qip-ingest-fabric/src` are linked by nothing. No crawl stage and no leave-one-out round exist |
| Register | R12-DATA, R13-DATA |

**Why it exists.** A fixed source list goes stale: sources die, change shape or copy each other,
and the questions the system gets wrong move. Without this layer a paid feed that adds nothing
is never noticed and a gap stays a gap. The tree names the opposite trap: a scout that retires
every source it cannot reach turns one outage into an empty catalogue.

**How it works.**
1. Rank targets: an entity whose forecast error is a set multiple of its baseline (CO4), then
   one a strategy uses that no source covers (VS4), then a bare knowledge gap (GR4).
2. Make queries by entity, geography, domain and language. Candidates come from a committed
   catalogue and from seeds, sitemaps and links in categories PE2 allows, queued by value.
3. Ask PE2 first, then probe a permitted candidate once through PE3. Score `s = 0.30 reliability
   + 0.20 freshness + 0.20 uniqueness + 0.15 history + 0.15 cost`: Hot at 0.75, Warm at 0.50,
   Cold at 0.25, else Rejected. A copy of a held source enters at Cold unless it scores higher.
4. After 8 paired observations, price a month: `v = max(0, g x max(c, 0) x P x d - cost)` US
   dollars, with `g = 1 - R^2` of its signal on every held signal, `c` its correlation with
   the outcome, `d = h / (h + delay)` and `P` the price of information.
5. Each quarter, replay frozen forecasts with each source left out (GR5). Retire on a score
   below 0.25, on silence for 30 days, or on no loss in two rounds. A source the scout could
   not reach moves nowhere; a refusal quarantines until the owner lifts it.
6. Report cost per useful fact: dollars spent over facts that passed PE5 and reached a decision
   or a training run. A crawl step runs only while its marginal value exceeds its cost (I10).

**Contract.**
```rust
// exists: qip_data_finder::source_alpha
pub fn net_score(a: &SourceAlpha, e: &SourceEconomics, price_per_ic: Decimal) -> Result<Decimal>;
// new: one row for each source and month, journaled through KN2
pub struct SourceValue { pub source_id: String, pub spent: Decimal, pub useful_facts: u64,
    pub left_out_loss: f64, pub net_monthly: Decimal }
```
- Legality is the first input to routing. No score outvotes a refusal (I11).
- `lifecycle::policy` returns `None` for `Reassessment::Unreached`: an outage retires nothing.
- Candidates are assessed in sorted order, so two runs on the same inputs write the same bytes.

**State and bounds.** At most 4,096 observed sources with 256 health observations each, and 256
scores for each source. The catalogue and every transition live in the event log.

**When it fails.**

| Failure | What the layer does | Who learns |
|---|---|---|
| The scout cannot reach anything | No source moves. The pass reports what it could not reach | PL8 |
| A source answers well with a changed schema | Drift is checked before health: the source is quarantined, and a partial replacement is returned beside its gap, never as a replacement | PE3, RK4 |
| The price of information is 0 | No source is promoted on a priced gain; step 3 alone ranks | The owner |

**Proof.**

| Test | Passes when | Measurable from |
|---|---|---|
| An outage retires nothing | Every probe fails and the catalogue is unchanged; mapping `Unreached` to `Retired` fails the test | Now |
| A copy earns nothing | A source that is a linear mix of held ones scores `g = 0` and a net value of 0 US dollars | Now |
| The scout pays for itself | PE1 found, tested and connected ten sources and retired one; cost per useful fact fell from one quarter to the next | 2 quarters and 10 connected sources |

**Build steps.**
- [x] Assess, score, route and register with reasoning, run from the deep brain
- [x] Incremental gain, realised contribution and the net score, with the price set to 0
- [x] Promote, throttle, quarantine and retire, journaled as `SourceLifecycleChanged`
- [ ] Link `CrawlFrontier` and `CrawlGovernor` into the scouting pass behind PE2
- [ ] The leave-one-out round on a frozen replay, and `SourceValue` charged through MN3


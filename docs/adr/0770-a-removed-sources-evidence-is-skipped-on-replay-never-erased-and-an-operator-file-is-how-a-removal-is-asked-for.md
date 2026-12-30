# ADR 0770: a removed source's evidence is skipped on replay, never erased, and an operator's file is how a removal is asked for

- **Status**: **Proposed 2026-12-30, for the owner**
- **Date**: 2026-12-30
- **Related**: [ADR 0152](0152-evidence-and-memory-journals-admitted-claims-and-source-specs-get-their-own-topics-links-are-derived-by-replay-and-an-episode-is-a-resolved-outcome.md),
  [ADR 0748](0748-on-memory-storage-the-fast-brains-log-is-bounded-at-a-quarter-of-its-container-and-replays-from-a-checkpoint-not-from-genesis.md),
  requirement R13-GOV-11051

## Context

A publisher may ask for content to come out, ask not to be used, or correct
what they said. Nothing in the running platform could act on that. A source
could be stopped from being read again, and everything already read from it went
on being believed and came back from the log at each restart. The tested
takedown code in `qip-web-trust` works on a graph no program fills.

The event log is hash-chained and sealed on purpose, so a removal cannot be an
edit to it.

## Decision

1. **A removal is a record of its own**, on its own topic, `evidence.removed`.
   Reading the log back skips every earlier claim the record covers. The
   original records stay where they are and the chain still verifies.
2. **The evidence fabric is derived again** from the claims that are left, and
   not edited in place. The source had already supported other claims and opened
   contests, and that influence has to go with it. A live removal and a restart
   run the same derivation.
3. **A takedown and an opt-out also bar the source.** It is refused before a
   request is sent. A correction lets the source speak again and keeps the
   removed claims out by name.
4. **An operator's committed file asks for it**, `QIP_SOURCE_REMOVALS_PATH`,
   carried out at start-up by all three central roots, each of which holds its
   own log. The file is append-only: on memory storage the log releases its
   oldest records (ADR 0748), and the file is what puts a released removal back.
5. **The record is permanent**, so a request names an operator and a reason and
   never the person who asked.

## What it costs

- A removal and every start read the whole retained log once more, to work out
  which claims a removal covers.
- A removal waits for a reviewed release and a restart of all three roots.
- The bytes stay in the log. Anyone who can read it can still read them.
- A belief that rested on the source and on another is kept on the other alone,
  so it may be held on thinner evidence than when it was formed.

## What this does not settle

- Erasing the original bytes. If the law requires it for some request, the
  platform cannot do it, and a decision of the owner's is needed first.
- Figures already computed from many sources keep the removed source's share
  until they are next computed, and news headlines are not filed by feed.
- Lifting a takedown or an opt-out. There is no way to, on purpose, until
  somebody needs one.
- The research lake and the knowledge-pack store, which this does not reach.

## Alternatives refused

- **Linking `qip-web-trust`'s takedown.** It would be a second graph beside the
  live one, and a removal from it would remove nothing the platform reads.
- **Reusing `evidence.admitted`.** A second body on one topic is a decode
  failure for every reader of it.
- **An HTTP route.** It would reach one process of three, and a restart on
  memory storage would forget it.

## What would make this wrong

A request that arrives often enough that waiting for a release is too slow, or
one that requires erasure.

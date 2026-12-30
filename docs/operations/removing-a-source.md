# Removing a source

Use this when a publisher asks for content to come out, asks not to be used, or
when something a source said turns out to be wrong.

## Choose the kind

| Kind | Earlier claims | Later claims |
|---|---|---|
| `takedown` | removed | refused |
| `opt_out` | removed | refused |
| `correction` | removed | admitted, except the ones already removed |

## Do it

1. Find the source identifier. It is the `source_id` in the connector's
   manifest, and the match is exact.
2. Add an entry to the environment's file under `data/source-removals/`:

   ```json
   [
     {
       "id": "removal-0001",
       "kind": "takedown",
       "source_id": "example-feed",
       "reason": "The publisher withdrew permission.",
       "operator": "research-desk",
       "received_at": "2026-12-30T00:00:00Z"
     }
   ]
   ```

   Do not name the person who asked. The file is committed, and the event log
   keeps the entry permanently.
3. Set `source_removals_file` in that environment's `terraform.tfvars`.
4. After the reviewed release, read the `source removals:` line each of
   `qip-api`, `qip-fastbrain` and `qip-deepbrain` prints at start-up.

Never edit or delete an entry. An id whose content changed stops the process. A
changed instruction is a new entry with its own id.

## What it does

The evidence is worked out again without the source, so the support it lent
other claims goes too. Facts it stated are retracted, open claims that cite it
are withdrawn, and its dataset stops being offered. A takedown or an opt-out
also stops the platform from contacting the source. A restart does not undo any
of this.

## What it does not do

- The event log is sealed. The original records stay in it and are skipped when
  it is read. If a request needs the bytes erased, stop and take legal advice:
  the platform has no way to do that.
- A figure already computed from many sources keeps this one's share until it
  is next computed.
- A news headline in the search index is filed by kind of publisher, not by
  feed, so this does not find it.
- Knowledge packs and the research lake are not searched. If either is switched
  on in the environment, look there by hand.
- There is no way to undo a takedown or an opt-out.

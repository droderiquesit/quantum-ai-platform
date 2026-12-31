# v13: loss of crawler egress or the scout zone

Companion to [the operator runbook](../RUNBOOK.md) and
[the incident playbooks](incidents.md). This page covers a lost egress proxy,
a stopped scout zone, or any sign that the crawler fleet might reach a network
it must not reach.

## What it means

The worldwide crawler fleet runs in its own scout zone. The zone has no
peering, VPN or custom route to the reflex fabric or the service networks.
Fetches leave only through the policy proxy with a static identity, and every
fetch leaves an audit record. Losing the proxy or the zone stops ingestion; it
must never be repaired by adding a route or peering to the reflex or service
networks.

## First actions

1. **Stop the fleet.** Do not add a route, peering, VPN or firewall opening
   to restore egress. Confirm the switch `v13_crawler_fleet` is off or set it
   off through the reviewed path; an agent may prepare the change but not
   flip the switch.
2. Read the plan and the zone state for the scout zone: confirm there is no
   peering, VPN tunnel or route to the reflex or service networks. If one is
   present, stop and escalate as a boundary breach.
3. Check the policy proxy, its static egress identity and its audit stream.
   Count fetches that were in flight. Durable manifests, hashes and crawl
   cursors remain; a restart resumes from the cursor without refetching
   completed items.
4. Confirm the legality decision still runs before every fetch. While the
   proxy is down, fetches are refused, not bypassed.
5. Record the incident: start time, affected sources, cursor position, data
   loss (expected none for durable manifests) and recovery time. Re-run the
   v13 scout-zone loss drill and read the committed record in
   [`../game-days/README.md`](../game-days/README.md).
6. Restore egress only through the reviewed infrastructure path, with the
   proxy and static identity in place. If that path cannot be used, leave the
   fleet stopped.

## Escalation

- **Cloud platform engineer / on-call SRE:** immediately, for any loss of
  egress or scout zone.
- **Security reviewer:** immediately when a route, peering or VPN to the
  reflex or service networks is found or suspected. Treat it as a boundary
  breach and preserve the audit log.
- **Owner:** for any infrastructure change outside the reviewed path; no
  agent applies infrastructure.
- **Ingestion owner:** when a source passed its freshness target because the
  outage lasted longer than its class allows; keep those observations marked
  stale, never fresh.

## Paper boundary

Nothing on this page opens a live order, moves real money or calls an
external service. The reflex and trading fabrics stay isolated from the
scout zone at all times.

# ADR (draft, number assigned at release): add `libc` for the node's host clock error bound

- **Status**: Proposed, raised for R12-TICK-2052 under the owner decision of
  2026-11-29 (`docs/blueprint/owner-decisions-2026-11-29.md`, line 180). This
  draft does not claim an ADR number (decision 33.287).
- **Amends**: ADR 0009's edge-tier allowlist for the direct dependency named
  below, the `libc` line of `scripts/dependency-allowlist.txt` (presently
  citing ADR 0113 only for jobserver/getrandom bindings), and, if a direct
  `libc` call is admitted, ADR 0082's workspace-wide `unsafe_code = "forbid"`
  rule for one narrow wrapper.
- **Rows**: R12-TICK-2052.

## Context

The venue half-width is already built and wired: `LakeSink::with_metrics`
publishes `qip_edge_clock_uncertainty{cell,region,venue,feed}` in seconds from
each normalized tick's disciplined uncertainty, and
`tests/lake_clock.rs::the_clock_uncertainty_gauge_equals_the_latest_lake_lines_bound`
asserts it equals the latest lake line's `uncertainty_ns`. Its recorded
mutation (publishing `0.0`) fails the test.

Owner decision 2026-11-29 asks for the node's **host clock error bound** beside
that venue half-width, with no new dependency, or as an ADR_AMEND naming the
crate. That quantity is a different one from the venue offset: the simulated
venue stamps with the host clock, so the venue offset is zero by construction,
while the host clock's own error against its NTP reference is not.

No dependency-free source exists in the tree. Linux exposes the host clock's
estimated and maximum error (`maxerror`, `esterror`, microseconds) only through
`adjtimex(2)` / `clock_adjtime(2)`; there is no procfs, sysfs or `std` API for
it. The tree has no safe wrapper and `unsafe_code = "forbid"` is workspace-wide,
so even a direct `libc::adjtimex` call needs an unsafe block. `libc` is in
`Cargo.lock` only transitively (jobserver/getrandom) and is not a direct
dependency of `qip-edge-node`; adding it or a safe wrapper such as `nix` or
`rustix` would be a new dependency. Spawning `chronyc` would add an external
binary dependency and reports the realised offset, not the kernel's error
bound.

## Amendment

Admit `libc` as a direct dependency of `qip-edge-node` for one wrapper that
reads the host clock's own error bound from `adjtimex(CLOCK_REALTIME)` and
returns the larger of `maxerror` and `esterror` as a duration, refusing when
the syscall fails rather than returning zero. Because ADR 0082 forbids unsafe
code with no exception, this amendment also admits one narrow `unsafe` block
inside that wrapper (or the owner may instead admit a safe wrapper crate and
name it at acceptance).

The node then publishes the bound beside `qip_edge_clock_uncertainty` as a
gauge (for example `qip_edge_host_clock_error_seconds{cell,region}`),
registered in the deployment catalogue and wired through the same scraped
registry. A failed read leaves the gauge absent or at its last value, never at
zero. The mutation-verified test must fail if the gauge is published as a
constant or zero, or if the read-before-publish path is bypassed.

## What remains after acceptance

PTP/GPS stays unjustified: no committed strategy needs cross-venue ordering
tighter than the published bound. The game day on a deployed `newyork-1` node
checks the published bound against `chronyc tracking`'s "System time" offset
(decision 19) and waits on the deployment, not on this code.

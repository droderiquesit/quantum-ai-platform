#!/usr/bin/env python3
"""Compute the peer mesh clock bound from committed samples (R12-MESH-1166,
owner decisions 33.336 and 33.353).

The release step (wave1210-release-step.md, "The peer mesh in dev", step 5)
records, on both nodes over IAP SSH every 15 s for 24 h after chicago-1's
hold is released:

  * `chronyc tracking`'s "System time" offset (the node's own error against
    its Google time source), in milliseconds, and
  * `qip_edge_peer_round_trip_ms` from the node's own /metrics, in
    milliseconds.

For each instant the pair's clock disagreement is bounded by
|offset newyork-1| + |offset chicago-1|, and a node joins an epoch while
that plus half the measured round trip is within the bound. This script
prints the p99 of that sum over the sample set, rounded up to a whole
millisecond and held within 1..=1000 (the binary refuses anything else), in
the `clock_bound_ms=<n>` form the protected tfvars patch carries.

Input: one or more JSONL files (default:
data/clock-bound/dev-peer-mesh-samples.jsonl), each line an object:

  {"at": "<RFC3339>", "newyork_1_offset_ms": <number>,
   "chicago_1_offset_ms": <number>, "rtt_ms": <number>}

Multiple files are concatenated in order (for example one file per node's
recording, paired by instant). A malformed line, a non-finite or negative
round trip, an empty set, no line or an unreadable file is refused with exit
status 2, never defaulted to a bound.
"""

from __future__ import annotations

import json
import math
import sys
from pathlib import Path

DEFAULT_SAMPLES = (
    Path(__file__).resolve().parents[2]
    / "data"
    / "clock-bound"
    / "dev-peer-mesh-samples.jsonl"
)
REQUIRED = ("newyork_1_offset_ms", "chicago_1_offset_ms", "rtt_ms")
MIN_BOUND_MS = 1
MAX_BOUND_MS = 1000


def parse_line(line: str, where: str) -> float:
    try:
        row = json.loads(line)
    except json.JSONDecodeError as error:
        raise ValueError(f"{where}: not JSON: {error}") from error
    if not isinstance(row, dict):
        raise ValueError(f"{where}: a sample is a JSON object")
    values = []
    for key in REQUIRED:
        if key not in row:
            raise ValueError(f"{where}: missing {key}")
        value = row[key]
        if isinstance(value, bool) or not isinstance(value, (int, float)):
            raise ValueError(f"{where}: {key} is not a number: {value!r}")
        value = float(value)
        if not math.isfinite(value):
            raise ValueError(f"{where}: {key} is not finite: {value!r}")
        values.append(value)
    offset_newyork, offset_chicago, rtt = values
    if rtt < 0:
        raise ValueError(f"{where}: rtt_ms is negative: {rtt!r}")
    return abs(offset_newyork) + abs(offset_chicago) + rtt / 2.0


def read_samples(paths: list[Path]) -> list[float]:
    values: list[float] = []
    for path in paths:
        try:
            text = path.read_text(encoding="utf-8")
        except OSError as error:
            raise ValueError(f"{path}: cannot be read: {error}") from error
        for number, line in enumerate(text.splitlines(), start=1):
            if not line.strip():
                continue
            values.append(parse_line(line, f"{path}:{number}"))
    if not values:
        raise ValueError("the sample set holds no line")
    return values


def p99(values: list[float]) -> float:
    """Nearest-rank p99: the smallest value with at least 99% at or below it."""
    ordered = sorted(values)
    rank = max(1, math.ceil(0.99 * len(ordered)))
    return ordered[rank - 1]


def clock_bound_ms(samples: list[float]) -> tuple[float, int]:
    value = p99(samples)
    bound = math.ceil(value)
    if bound < MIN_BOUND_MS:
        bound = MIN_BOUND_MS
    if bound > MAX_BOUND_MS:
        raise ValueError(
            f"the p99 bound {value:.3f} ms rounds to {bound} ms, above the "
            f"{MAX_BOUND_MS} ms ceiling the binary refuses; the pair's clocks "
            "disagree too far for a mesh epoch and the samples are refused, "
            "not clamped"
        )
    return value, bound


def main(argv: list[str]) -> int:
    paths = [Path(arg) for arg in argv[1:]] or [DEFAULT_SAMPLES]
    try:
        samples = read_samples(paths)
        value, bound = clock_bound_ms(samples)
    except ValueError as error:
        print(f"clock-bound: {error}", file=sys.stderr)
        return 2
    print(
        f"samples={len(samples)} p99_ms={value:.3f} clock_bound_ms={bound}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))

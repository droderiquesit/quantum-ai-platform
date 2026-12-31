#!/usr/bin/env bash
# Is a crate there, and does a binary or the kernel link it?
# usage: wired.sh qip-prediction [qip-world-model ...]    (run from the repository root)
set -u
for c in "$@"; do
  d=""
  for p in backend/crates/*/"$c"; do if [ -d "$p" ]; then d=$p; break; fi; done
  if [ -z "$d" ]; then echo "$c: NOT FOUND"; continue; fi
  src=$(find "$d/src" -name '*.rs' 2>/dev/null | wc -l)
  tests=$(find "$d/tests" -name '*.rs' 2>/dev/null | wc -l)
  users=$(grep -l "^$c\b\|^$c = \|\"$c\"" backend/crates/apps/*/Cargo.toml backend/crates/runtime/*/Cargo.toml 2>/dev/null | sed 's#backend/crates/##; s#/Cargo.toml##' | tr '\n' ' ')
  echo "$c: $d  src files=$src  test files=$tests  linked by: ${users:-NOTHING (built, not wired)}"
done

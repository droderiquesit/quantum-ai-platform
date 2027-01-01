# Quickstart: checking Authority and Halt

Nothing here exists yet. These are the checks the finished feature must pass on a workstation with synthetic data. No cloud, credential or real person is involved.

Prerequisites: the repository toolchain. `cd backend`.

| # | Run | Expect |
|---|---|---|
| 1 | `cargo test -p qip-warrant` | Digest vectors match; every altered, forged or expired warrant is refused |
| 2 | `cargo test -p qip-authority` | 24 limits with three cases each; no random sequence exceeds a limit; every halt transition |
| 3 | `cargo test -p qip-authorityd` | Both store implementations pass the same tests, including parallel callers |
| 4 | `cargo test -p qip-acceptance --test authority_journeys` | The journeys `AC-006`, `AC-010`, `AC-017`, `AC-020`, `AC-024`, `AC-036` |
| 5 | `cd ../frontend/approvals && npm run lint && npm run build && npx playwright test --trace off` | The console shows records only, works at 200% text, and cannot approve in bulk |

By hand, on a workstation: start `qip-authorityd` with the local store, submit the two $400,000 proposals of `AC-006`, and read the refusal. Engage `H2`, then try to release it with a software identity and read that refusal.

The performance figures in `NFR-04` and `NFR-05` need a deployed environment, and are not checked here.

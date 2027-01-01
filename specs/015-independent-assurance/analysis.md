# Analysis record

Result of `/speckit-analyze`, recorded 2027-01-01 for the exact files below. A change to any of them makes this record out of date. It compares documents; it does not certify code.

| File | SHA-256 (first 16) |
|---|---|
| `spec.md` | `76cdc7efc3e6b2e8` |
| `plan.md` | `bdb98830f834e7ad` |
| `tasks.md` | `9af3c2c654e71da0` |
| `data-model.md` | `59f9d9f97e40f159` |

**Result**: 21 of 21 requirements and 32 of 32 criteria have tasks. 9 tasks, none unmapped. No constitution conflict.

Checked with care: the program has no operation that repairs, releases or spends; probes run against the written layout and a local stand-in only; a probe that could not run does not count as blocked. The size of regression to be found is set for each hidden set when it is designed, so AC-005 refers to that design and not to one number.

Open, not blocking: `OD-PARAMS` (outside reviewer), `OD-STORE`, `OD-CONSTITUTION`.

Second run, after an independent reader compared all packages with the blueprint's examples, failure register, controls, questions and data catalog: the gaps found were added as new criteria and tasks. Identifiers of earlier criteria did not change.

Third run, after two more independent readers answered the questions of the checklist: terms without a definition are now defined under "Terms and limits", and statements that disagreed with each other or with the cited section were corrected. The boxes of the checklist stay open; ticking them is the owner's decision.

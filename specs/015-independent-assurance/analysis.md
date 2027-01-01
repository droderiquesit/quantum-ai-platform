# Analysis record

Result of `/speckit-analyze`, recorded 2027-01-01 for the exact files below. A change to any of them makes this record out of date. It compares documents; it does not certify code.

| File | SHA-256 (first 16) |
|---|---|
| `spec.md` | `d170ad12e52dd0b4` |
| `plan.md` | `bdb98830f834e7ad` |
| `tasks.md` | `6cab7bf843d6a4e8` |
| `data-model.md` | `59f9d9f97e40f159` |

**Result**: 27 of 27 requirements and 114 of 114 criteria have tasks. 42 tasks, none unmapped. No constitution conflict.

Checked with care: the program has no operation that repairs, releases or spends; probes run against the written layout and a local stand-in only; a probe that could not run does not count as blocked. The size of regression to be found is set for each hidden set when it is designed, so AC-005 refers to that design and not to one number.

Open, not blocking: `OD-PARAMS` (outside reviewer), `OD-STORE`, `OD-CONSTITUTION`.

Second run, after an independent reader compared all packages with the blueprint's examples, failure register, controls, questions and data catalog: the gaps found were added as new criteria and tasks. Identifiers of earlier criteria did not change.

Third run, after two more independent readers answered the questions of the checklist: terms without a definition are now defined under "Terms and limits", and statements that disagreed with each other or with the cited section were corrected. The boxes of the checklist stay open; ticking them is the owner's decision.

Run after the blueprint gained Part X: wording that the new part made outdated was corrected, and ownership against features 018 to 027 was stated. Identifiers did not change.

# Analysis record

Result of `/speckit-analyze`, recorded 2027-01-01 for the exact files below. A change to any of them makes this record out of date. It compares documents; it does not certify code.

| File | SHA-256 (first 16) |
|---|---|
| `spec.md` | `171ebff2c8e1ff9e` |
| `plan.md` | `c8e779686243fba0` |
| `tasks.md` | `d55469fcc01ec099` |
| `data-model.md` | `839f64c694185951` |

**Result**: 13 of 13 requirements and 24 of 24 criteria have tasks. 8 tasks, none unmapped. No constitution conflict.

Checked with care: the program has no operation that repairs, releases or spends; probes run against the written layout and a local stand-in only; a probe that could not run does not count as blocked. The size of regression to be found is set for each hidden set when it is designed, so AC-005 refers to that design and not to one number.

Open, not blocking: `OD-PARAMS` (outside reviewer), `OD-STORE`, `OD-CONSTITUTION`.

# Owner decisions, 2026-12-06

## Decision 32: three rulings that let rows of wave 1204's first round move

The orchestrator put three questions to the owner on 2026-12-05, each one a
ruling that decision 31 had left to the owner. The owner answered on
2026-12-06:

> Yes for the 3

This is the owner's own ruling on each. The three questions, as they were
asked, and what a yes means:

### 1. R12-GCP-8060 is scoped to the platform network

**Asked:** scope the row to the platform network, and record that the agent
fleet's network stays on Google's private address range under ADR 0102?

**Yes means:** R12-GCP-8060's check, "DNS resolves googleapis to the
restricted VIP", is read over the platform root (`infrastructure/terraform`).
The fleet root (`infrastructure/fleet`) resolves `*.googleapis.com` to
`private.googleapis.com`, 199.36.153.8/30, and stays there: ADR 0102's
amendment and `infrastructure/fleet/tests/fleet.tftest.hcl` hold it to that
range, and this ruling does not change either. No code changes.

**What follows:** the builder restates its DEPLOY-READY claim on that scope.
The claim still goes to an independent reader before the register changes, as
decision 29 requires, and the row becomes COMPLETE only when the recorded
check passes after the dev deployment.

### 2. ADR 0242 replaces the custody veto R12-RES-7099 asked for

**Asked:** treat ADR 0242 ("no custody input to the transfer gate") as
replacing the custody veto this row asks for?

**Yes means:** the `decide_fabric` custody veto is not built. ADR 0242 is the
later record and it governs: the transfer gate takes no custody input. No veto
exists today, so nothing that runs is relaxed.

**What follows:** the rest of the row is one code change, and it is built. It
includes the confirmed defect lane A07 found: the node makes its custody
statement unconditionally on every pass, so the custody narrowing cannot fire
on a running node.

### 3. Synthetic records other than news are an ingested source (R12-DATA-8013)

**Asked:** do synthetic records other than news count as an "ingested source"
that needs a manifest? The question said that a no closes the row sooner and a
yes means more code first.

**Yes means:** they count. Every synthetic record the SENSE stage ingests gets
a version-2 manifest, not only news. This is the stricter of the two readings:
it adds manifests and removes nothing.

**What follows:** more code before the row can close: manifests for non-news
synthetic records, the manifest wiring in `qip-fastbrain` and `qip-api`, and a
persisted manifest. If the owner meant the other answer for this one question,
saying so reverses only this item; the stricter reading costs time and
weakens nothing.

### What this does not change

- No live order and no real capital. The three paper-trading layers stay as
  they are.
- No test, guard, refusal or limit is weakened.
- Decision 39 stands. Nothing is deployed or billed.
- A row still closes only when two independent readers fail to refute it.

### When the work runs

Not this week. The account's weekly usage allowance was nearly spent on
2026-12-05 (decision 31), and it resets on 2026-12-11 at 13:00 UTC. These
three rows, and R12-RISK-1043's structural fix, are the first lane after the
reset.

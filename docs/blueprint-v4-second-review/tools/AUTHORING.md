# Writing or changing a document in this set

For anyone, person or agent, who adds to `docs/blueprint-v4-second-review/`. The
[README](../README.md) defines the vocabulary; this page is the procedure.

## Before writing

1. Read the canon, in this order: [README](../README.md),
   [decision register](../decision-register.md),
   [100 technology verdicts](../100-Technology-Selection.md),
   [102 service catalogue](../102-Service-Catalog.md),
   [112 research references](../112-Research-References.md).
2. See what the brief asks of the document:
   `python3 docs/blueprint-v4-second-review/tools/bp4.py items --doc NN` lists every
   requirement and list item mapped to document `NN`, each marked found or
   `MISSING`. `bp4.py brief N` prints section `N` of the brief in full.
3. Look at the repository before describing it. Name the crate, file or test.
   Never write that something does not exist without a search that shows it,
   and never write that a test passes.

## The shape

```
# NN — Title
(one or two sentences: what this document owns, and links to the neighbours that own the rest)

## 1. Verdict
## 2. What exists today
## 3. Design
## 4. Contracts
## 5. Brief coverage
## 6. Controls and authorization
## 7. Cost and value
## 8. Validation
## 9. Risks and open questions
```

| Section | What goes in it |
|---|---|
| 1. Verdict | Three to six bullets a reader could act on. The honest finding first. A class for the component (`KEEP`, `IMPROVE`, `REPLACE`, `REMOVE`, `ADD`, `CONSOLIDATE`, `DEFER`, `RESEARCH`) and a priority (`P0` to `P3`, `PX`). Say what should **not** be built |
| 2. What exists today | A table: thing, path, state (`DOCUMENTED`, `IMPLEMENTED`, `TESTED`), note. Nothing is verified in production: nothing is deployed |
| 3. Design | The target, by Version A, B and C. At least one Mermaid diagram. Services by their `svc.…` identifier from document 102 only |
| 4. Contracts | The events, paths and tables this capability **owns**, in the three row formats below. A document that owns none says so in one line |
| 5. Brief coverage | One table per list the brief gives for this subject. The first column is the brief's item **in the brief's exact words**; the rest is the decision. For an "evaluate" list, quote the verdict from document 100 unchanged |
| 6. Controls and authorization | The autonomy level of each action (`L1` to `L5`), what is protected, the financial controls, data classification, what happens on failure |
| 7. Cost and value | Cost drivers and the unit of cost; the value hypothesis; the stop condition. No invented price |
| 8. Validation | How anyone would know it works: tests named as full sentences, measures with thresholds, what a mutation would break |
| 9. Risks and open questions | A risk table, then a question table in the row format below |

Target 120 to 220 lines. Tables beat prose for anything enumerable. No filler,
no restating another document: link to it.

## Row formats that are harvested

Documents 103, 104, 105 and 113 are indexes built from these rows by
`bp4.py contracts`. The first cell must match exactly, backticks included.

```
| `evt.acq.listing-received.v1` | emitting service | payload fields | consumers |
| `GET /v1/acq/listings` | purpose | level, e.g. L1 | request and response fields |
| `acq.listing` | key columns | owning service | classification |
| Q-123 | the question | who answers it | what it blocks |
```

- Event names are `evt.<area>.<name>.v<n>`; paths start with `/v1/`; table
  names are `schema.table` with a schema from document 102 (`ctl`, `id`,
  `gov`, `data`, `know`, `res`, `ai`, `sim`, `fin`, `risk`, `acct`, `acq`,
  `ops`, `eng`, `obs`).
- A contract is declared in **one** document. Citing it elsewhere is plain
  text in backticks, not a table row whose first cell is the name.
- Question identifiers come from the range given to the author. Decisions for
  the owner already listed as `OD-…` are cited, not repeated.

## Rules the checker and the repository enforce

- **Evidence classes.** Every figure and every claim about the outside world
  carries `[V]`, `[E]`, `[A]` or `[U]`. `[V]` means a row in document 112
  (cite it as `R-07`) or a repository command whose output was read. An
  estimate shows its arithmetic or its basis. When in doubt it is `[A]` or
  `[U]`.
- **No fabricated prices, rates, returns or revenue.** If document 112 does
  not carry the number, it is `[U]` and a question.
- **No vendor model names or identifiers.** Write "small tier", "balanced
  tier", "large tier", "frontier tier".
- **No personal or account data.** The repository is public. Do not copy
  anything from `HERMES_MISSION.md` or `DECISIONS.md`.
- **Names.** A `qip-…` name must be an existing crate or one of the five
  proposed in document 102. Do not invent a sixth. `svc.…`, `OD-…`,
  `BP4-D…`, `R-…` and `F…` identifiers must already be defined.
- **Links.** A Markdown link whose target is neither an `http` address nor a
  `#` anchor must resolve from the file's own folder. Link only to files in
  the README index, with their exact names. A closing square bracket followed
  at once by an opening round bracket is read as a link wherever it appears,
  so that pair of characters must not occur anywhere else, including in code
  and diagrams.
- **Refused phrases.** The repository's documentation gate refuses a short
  list of boastful phrases; it is the `FORBIDDEN` list at the top of
  `bp4.py`. Write "production readiness" as two plain words when the subject
  needs naming.
- **No placeholder markers** and no empty sections.
- **Mermaid.** Start with `flowchart`, `sequenceDiagram`, `stateDiagram-v2`,
  `erDiagram`, `classDiagram`, `gantt`, `timeline`, `mindmap`,
  `quadrantChart` or `pie`. In a flowchart, quote every node label and every
  edge label: `A["Text (detail)"]` and `-->|"text"|`. No semicolons. Do not
  use `end` as a node name. Give a subgraph a one-word identifier and a
  quoted title.
- **The boundary.** No design adds a live-order path, a venue credential, or
  an action that contacts a person, applies for credit, signs or pays. Such a
  step is a draft that the owner sends, at `L5`.

## Before finishing

```
python3 docs/blueprint-v4-second-review/tools/bp4.py items --doc NN
python3 docs/blueprint-v4-second-review/tools/bp4.py check --only substance mermaid names phrases privacy
```

No `MISSING` item should remain for a requirement whose mapped documents are
all written. If an item cannot be matched because its wording has to differ,
do not edit `coverage-map.json` to hide it: report it. Do not run `cargo`,
commit or push from an authoring task.

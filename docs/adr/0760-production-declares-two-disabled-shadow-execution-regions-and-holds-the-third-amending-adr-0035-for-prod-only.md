# ADR 0760: Production declares two disabled shadow execution regions and holds the third, amending ADR 0035 for prod only

- **Status**: Proposed 2026-12-18, for the owner. Drafted by wave 1204
  lane B132 and numbered by the orchestrator under decision 33.370
  (2026-12-18). Proposed for acceptance under decision 33.153
  (2026-12-10) and 33.174. **Amends ADR 0035; does not supersede it.** ADR
  0035 keeps governing every applied environment: one shadow node, in dev,
  in us-east4. The index row and ADR 0035's status line are the protected
  patch `wave1204-B132-R12-GCP-8035-prod-regions-protected.patch`; this lane
  does not allocate the number (re-read `docs/adr/README.md` and claim it in
  its own commit first, per `00-boundaries.md`).
- **Date**: 2026-12-18
- **Related**: ADR 0035 (one node), ADR 0024 (one execution node per
  region), ADR 0008 (a cell decides alone), the second-node record in
  `wave1204-B85-adr-second-execution-node.md` (dev only), and R12-GCP-8035
  ("production must start with three execution regions, selected by venue
  RTT, market-data RTT, legal residency, machine series, Interconnect options
  and counterparty proximity").

## Context

R12-GCP-8035's check is "a prod plan declares execution nodes in three
regions with recorded selection rationale". ADR 0035 authorised one node in
dev and named a non-empty `execution_nodes` in prod as what would make it
wrong; `infrastructure.rs`'s `adr_0035_authorises_one_shadow_node_in_dev_and_none_anywhere_else`
enforces that, so prod could not declare anything without a record.

## Decision

1. `infrastructure/environments/prod/terraform.tfvars` declares exactly two
   nodes and enables none: `newyork-1` (us-east4, Americas) and `london-1`
   (europe-west2, Europe). **`tokyo-1` (asia-northeast1, APAC) is held, not
   declared**: the data-residency guard (R12-GOV-10004) refuses a region
   outside the United States and European Union in any tfvars, an execution
   node's journal is data-bearing, and decision 33.174 itself says no fabric
   or journal data leaves the United States without the residency review ADR
   0393 decision 4 requires. Decisions 33.153 and 33.174/33.287 therefore
   disagree about APAC and no ruling reconciles them; the restrictive reading
   is built. **Proposed ruling for the orchestrator:** a prod execution node
   whose entry is disabled, shadow and simulated, with no image and no
   allocation, holds no data and may be declared outside the US/EU set, but
   only after a residency review ADR names that region and the guard's
   exception is written in the same change, scoped to `execution_nodes` keys.
   Until then APAC is a held slot. Each declared node is
   c4-highcpu-8, shadow (`main.tf` passes `shadow_mode = true` as a literal),
   `QIP_VENUE_FEED=simulated`, `boot_image = null`, `region_allocation =
   null`, `create_egress_nat = false`, and `execution_nodes_enabled = false`
   is stated beside them.
2. **The regions are delegated choices** (decision 33), recorded as such, and
   are re-chosen from the dev node's measured venue RTT, market-data RTT and
   residency before any node outside us-east4 is enabled. Selection inputs
   not yet measured (Interconnect options, counterparty proximity) are
   recorded as unmeasured here; none is claimed.
3. The venue each node names is the documentation range `192.0.2.0/24`, the
   simulated venue dev already uses. No real venue range is recorded, because
   none exists and a node in simulation needs none.
4. **Ceiling $900/month if ever applied** (3 x $300 for all three regions, the deploy brief's upper
   bound; two declared regions are $600 of it). Prod is refused by `infra.yml` and `deploy.yml`, so nothing is
   applied by this record and nothing is spent.
5. The ADR 0035 guard is narrowed, not removed: prod may declare exactly
   these two names in exactly these regions with image and allocation null,
   and any other prod entry, any other environment's non-dev entry, and a
   second dev node still fail it.

## Check

- `infrastructure/terraform/tests/three-execution-regions.tftest.hcl` (four
  planned runs, two regions): the declaration plans and creates no node; enabling it is
  refused with images unset and with allocations unset, each isolated; two
  regions sharing a subnet range are refused.
- `qip-acceptance` `infrastructure::adr_0035_authorises_one_shadow_node_in_dev_and_none_anywhere_else`,
  moved in the same patch, holds the exact two.
- Reading a prod plan: prod has no project (`project_id = "unprovisioned"`)
  and both workflows refuse it, so the committed read is the harness above,
  which plans this same declaration under mocked providers with no credential.
  A real `terraform plan` against prod is a person's act after the owner
  provisions the project.

## What it costs

Nothing while prod stays unprovisioned. Both workflows refuse prod, and
every declared node is disabled. If the declaration is ever applied,
decision 4's ceiling is USD 600 a month for the two declared regions, and
USD 900 with the held third. The held APAC slot also costs a residency
review ADR before it can be declared (decision 33.367).

## What would make this wrong

The measured RTT or residency review picks a different region (then the entry
changes by a new record, as ADR 0035's "no node may move region by tfvars");
or a node is enabled without its image, allocation and the owner's flip (the
root refuses it, and that is the property the harness holds).

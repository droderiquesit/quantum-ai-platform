# Owner decisions, 2026-12-10

## Decision 33: every decision but the deployment is delegated, and "ready to release" is the finish line

The owner wrote on 2026-12-10, after the orchestrator reported that the open
OWNER rows wait on 285 distinct decisions:

> Make the best decisions for me. The only decision I need to hold on is to
> deploy. Those waiting for a deploy to close that you keep open I want to
> categorize as ready to release. This way your working until all are ready
> to release. These make every possible decision there is that closes the
> most. I dont want to ever have to make another decision.

### What this decides

1. **The owner keeps one decision: whether and when to deploy.** Every other
   question that the register, a lane or a reader would have put to the owner
   is decided by the orchestrator under this delegation and recorded here,
   numbered 33.1 onward, with the record each choice rests on.
2. **"Ready to release" is decision 29's DEPLOY-READY.** A row is ready to
   release when its code is built and tested, two independent readers have
   upheld that, and the only step left is the deployment and the check
   recorded for after it. The register keeps the `DEPLOY-READY` token, which
   `qip-cli blueprint` and its tests already render; this decision names it
   for the owner, it does not add a status.
3. **Work continues until every row is COMPLETE or ready to release**, or is
   shown, with the reason recorded, to be impossible within the limits below.

### What the delegation does not lift

A delegation of decisions is not a licence to relax what protects capital or
the record. The orchestrator decides within these limits, and a choice that
would cross one is refused, not taken:

- **Paper trading stays absolute.** No decision creates, enables or eases a
  live-order path, a live venue session or a live venue credential, or
  weakens any of the three paper-trading layers. A row that needs one stays
  NOT-CLOSABLE on that basis.
- **No control is eased.** No test, guard, refusal, limit, retention bound or
  security setting is weakened. Where a figure is needed and no record states
  one, the most restrictive defensible value is taken and marked delegated.
- **Money is spent only by the deployment.** A choice that costs money is
  accepted as a design that is off by default, with a stated monthly ceiling,
  and is listed in the deploy brief. The owner's deploy decision is where any
  spending starts.
- **Protected files are still changed only by a person.** A choice that needs
  one is written as a protected patch and folded into the release step, so it
  does not hold a row back from ready to release. Accepting an ADR is recorded
  here; its status line goes in that patch.
- **Nothing is deployed, applied, dispatched or billed** by the orchestrator.

### How the decisions were taken

One agent per batch decided each question against the limits above, citing
the records; an independent reviewer then tried to refute every choice that
touched risk, capital, execution, security, governance, money, a figure or a
protected file, and revised to the restrictive option when unsure. The
choices and the classes they move rows to are recorded as decisions 33.1
onward below; rows a decision moves toward release still go
through the builder and reader lanes before the register changes.

## Decisions 33.1 to 33.285: the delegated decisions

Taken on 2026-12-10 under decision 33 and within its limits. The full record is
`docs/blueprint/lanes/wave1210-decisions.json`: each choice with its rationale,
the original choice where the reviewer revised it, the figures set, the protected
patch it needs and the rows it moves, plus the 251 per-row rulings for rows that
waited on no owner question (the EXTERNAL and NOT-CLOSABLE rows re-examined).

### What they move

| From | To | Rows |
|---|---|---|
| EXTERNAL | BUILD | 37 |
| EXTERNAL | NOT-CLOSABLE | 4 |
| EXTERNAL | release candidate | 2 |
| NOT-CLOSABLE | BUILD | 6 |
| OWNER | BUILD | 234 |
| OWNER | complete candidate | 3 |
| OWNER | EXTERNAL | 10 |
| OWNER | NOT-CLOSABLE | 32 |
| OWNER | release candidate | 75 |

The classification now reads BUILD 668, DEPLOY-READY 2, EXTERNAL 95, NOT-CLOSABLE 153;
no row waits on the owner. A release candidate (77 rows) or complete candidate
(3) is recorded as BUILD with a `candidate` field: it reaches DEPLOY-READY or
COMPLETE only when a builder lane has done the work and a reader lane has upheld it.
Where batches disagreed about a row, the class furthest from done was taken.

### How the limits held

- 96 of 285 choices were revised by the reviewer, every one toward the
  restrictive option; 156 were upheld and 33 touched nothing that needed review.
- Every choice that would ease a control or approach the paper boundary was
  declined, and the rows that needed it are NOT-CLOSABLE on that basis.
- 88 choices bear cost. Each is a design that is off by default,
  with the monthly ceiling stated in its entry; none spends anything before the
  owner deploys. Where a ceiling says "to be priced in the deploy brief", the
  deploy brief must price it before the deployment it belongs to.
- 189 choices need a protected file changed. Each is a patch folded
  into the release step and applied by a person; none holds a row back.

### Corrections the orchestrator made to the review

Decision 33 moved 41 rows to NOT-CLOSABLE, twelve by a deciding agent and the
rest by the reviewer. Thirty-six rest on easing a control or on the paper
boundary, and stand. Five rested on a fact that a narrower ruling
settles, and are corrected:

- `R12-ARCH-7135` to BUILD: Spanner is decided as an off-by-default design at the cited USD 2,705-2,800 monthly ceiling, so the ledgerd deploy matrix is release work, not an open question; the reviewer revised only the batch's uncited USD 100 price.
- `R12-CAPITAL-4087` to BUILD: Follows the Spanner design decision; QIP_LEDGERD_URL and the manifest_wiring edit go in the release patch and are applied with the deployment, so no guard says a ledger exists before one does.
- `R12-QUANT-4050` to BUILD: The owner reserved maximum_holdings; decision 33 delegates it. Unset means no cap, so setting the derived rule's value tightens risk and eases nothing. The value is never looser than the derived rule.
- `R12-COMMERCE-5097` to EXTERNAL: Needs a sourced commerce figure; a value tuned so a venue fires is refused (readiness section 18).
- `R12-CAPITAL-4091` to EXTERNAL: Needs a sourced alternate venue and taker cost; none is on record and none is invented.

The USD 100 per month Spanner ceiling in 33.17 and 33.35 is superseded by
the cited USD 2,705-2,800 monthly ceiling; USD 100 was an uncited assumption the
reviewer refused.

### The choices

- **33.1** Accept ADR 0725. Accept ADR 0725 as written, decision 6 (AmbientScope::InterventionPlanning with its coverage reader) included. Protected patch at release. Review: upheld. Rows: R12-AGENCY-3028.
- **33.2** Name ADR 0417's producer. Leave ADR 0417's producer unnamed. No operator route and no warm engine::run host in qip-deepbrain. R12-AGENCY-7027's simulation clause stays unmet. Protected patch at release. Review: revised by the reviewer. Rows: R12-AGENCY-7027.
- **33.3** Apply lane_placement.rs guard patch. Write no lane_placement.rs admission. The guard stays as it is. Protected patch at release. Review: revised by the reviewer. Rows: R12-AGENCY-7027.
- **33.4** Accept ADR admitting ResearchTaskRaised topic. Do not accept. R12-AMBIENT-10108 stays open: closing it needs a new qip-deepbrain produce grant, which readiness section 20 lists as easing. Protected patch at release. Review: revised by the reviewer. Rows: R12-AMBIENT-10108.
- **33.5** Apply patch granting deepbrain produce on research stream. No produce grant and no QIP_FABRIC endpoint for qip-deepbrain. Ceiling: USD 190 per month (fabricd estimate in deploy-brief-2026-11-29.md, upper end), off by default, spent only on the owner's deploy. Protected patch at release. Review: revised by the reviewer. Rows: R12-AMBIENT-10108.
- **33.6** Name licensed connector for SourceWatcher. Name the platform's own committed simulated source as the connector. SourceWatcher is wired only to catalogued sources that have a committed licence record; the platform's own simulated depth needs no vendor licence under ADR 0157. No third-party vendor is named. Review: no review needed. Rows: R12-AMBIENT-1040.
- **33.7** Set QIP_DEEPBRAIN_REFETCH_EVERY. Leave QIP_DEEPBRAIN_REFETCH_EVERY unset (0 disables the pass). Protected patch at release. Review: revised by the reviewer. Rows: R12-AMBIENT-1040.
- **33.8** Accept held per-subject value design. Keep the discovery cadence off and deepbrain_discover_every unset in every environment, prod included. R12-AMBIENT-3073 stays held. Protected patch at release. Review: revised by the reviewer. Rows: R12-AMBIENT-3073.
- **33.9** Name public edge hostname. Name none and open no public edge. The no-public-edge ruling (decision 14, restated as 37) stands. Dev keeps the IAP-on-Cloud-Run door of ADR 0094. R12-API-9057 and R12-API-9058 stay EXTERNAL until the owner owns a domain delegated to Cloud DNS. Review: upheld. Rows: R12-API-9057 and R12-API-9058.
- **33.10** Accept priced ADR for LB, Cloud Armor, CDN. Do not accept an edge ADR now. Write nothing beyond a Proposed draft. R12-API-9057 and 9058 stay EXTERNAL until the owner names a domain and a monthly ceiling. Ceiling: ceiling to be priced in the deploy brief; off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-API-9057 and R12-API-9058.
- **33.11** Obtain Cloud Armor quota grant. Fold the request for the SECURITY_POLICY_RULES quota increase into the release step. The owner's own project files it in the console. Google decides. Review: no review needed. Rows: R12-API-9057 and R12-API-9058.
- **33.12** Choose invoker-check route. Option 1: after brief step 7 a one-off Cloud Run job on the qip-dev-service network runs as a service account with no grant on the API, makes the two calls (no Authorization header, and an ungranted identity token), prints the two status codes, and is deleted. Nothing standing. The exact command is written into the deploy brief and pinned by a text test. Ceiling: ceiling to be priced in the deploy brief; one-off, billed per second, deleted after the run. Review: upheld. Rows: R12-API-8113.
- **33.13** Accept ADR splitting cognitive services out of qip-kernel. Accept an ADR that records the three central brains (qip-api, qip-fastbrain, qip-deepbrain over qip-kernel) as the specialist-brain decomposition and names no further service to split. No new service, instance count or cost. A split reopens only through a later ADR with a measured need. Protected patch at release. Review: upheld. Rows: R12-ARCH-1001, R12-ARCH-9012.
- **33.14** Choose centre-to-node path. The §46.1 control fabric via the in-tree qip-fabricd, a Compute Engine broker (second tranche), carries cell reports to Platform::ingest_cell_report. Not a per-cell-port mesh. Off until the owner deploys the broker. Ceiling: USD 190 per month (fabricd estimate, deploy-brief-2026-11-29.md), off by default. Protected patch at release. Review: upheld. Rows: R12-ARCH-1001, R12-CONTRACT-7063.
- **33.15** Choose committed strategy and pricing for execution node. Keep strategy_plan_path empty. The node holds no strategy and places nothing, as decision 37 of 2026-10-31 keeps it. Ceiling: USD 300 per month (execution node newyork-1 estimate, deploy-brief-2026-11-29.md), off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-ARCH-9014, R12-OBS-9159.
- **33.16** Accept ADR adding Lane 2 advisory slot to PolicyPayload. Accept only the narrowing-only Lane 2 advisory slot amending ADR 0080. Do not supersede ADR 0035, and declare no second node or us-central1 entry. Ceiling: USD 300 per month for the second node (same estimate as the first, deploy-brief-2026-11-29.md), off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-ARCH-1191.
- **33.17** Apply qip-ledgerd deploy matrix and dev tfvars patch. Keep Spanner declined and qip-ledgerd undeployed. Write no enable_spanner or ledgerd patch until dev has run and a close load is measured. Then write one priced ADR under ADR 0720, carrying the brief's Spanner figure. Ceiling: USD 100 per month (100 processing units regional at assumed list price about USD 0.09/hour plus storage; not fetched, to be re-priced in the deploy brief; the deploy stops if the plan prices higher), off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-ARCH-7135.
- **33.18** Declaration for SituationalRecognition pause. Declare that a StrategyClass::SituationalRecognition strategy is paused whenever episodic memory is unavailable (the episodic_lost arm in qip-contracts degradation.rs), and that no SituationalRecognition strategy is committed on the node. The committed strategy class is PriceOnly. Review: no review needed. Rows: R12-ARCH-9014.
- **33.19** Accept ADR amending ADR 0183 (non-listed asset classes). Accept the amending ADR on the shape of ADR 0719 decision 1: PrivateMarket, RealAsset and PhysicalProduct enter by their adapter's route behind the full pre-trade LimitSet, and venue fills on those classes are refused. ADR 0719 decision 2 is not accepted: the five-day liquidity floor is not relaxed for them. Protected patch at release. Review: upheld. Rows: R12-ASSET-1015.
- **33.20** Accept ADR 0756. Accept ADR 0756 as drafted, including the two floors on the floor: at least one lot when one remains, never more than asked, and fund units or event contracts below a lot left as the fractional rule made them. Protected patch at release. Review: upheld. Rows: R12-ASSET-1160.
- **33.21** Apply patch wave1204-B21-R12-ASSET-1160. Apply the patch in the release step. The index is protected, and a numbered ADR without an index row fails the documentation suite. Protected patch at release. Review: upheld. Rows: R12-ASSET-1160.
- **33.22** Decide whether fill rule is journaled. Yes. Journal the FillRule a run used as an additive versioned field. A record without the field replays under Fractional, so every journal sealed earlier replays as before. No sealed record is rewritten. Review: upheld. Rows: R12-ASSET-1160.
- **33.23** Rule Asset Brain crates own position lifecycle (ADR 0127 d2). Rule that the kernel composing qip-portfolio-engine and qip-lifecycle counts as the Asset Brain owning the lifecycle, because ADR 0127 d2 defines the brains as crate boundaries proven by closure tests plus loops the kernel composes. No new dependency edge from the brain crates to qip-portfolio is authorised. The closure test the_asset_brain_reaches_no_crate_that_performs_execution_mechanics already pins the clause. Review: no review needed. Rows: R12-ASSET-4065.
- **33.24** Rule listed-only valuation confidence is one. Both. Rule that a listed-only universe's valuation confidence is one and the counterfactual sizing multiplier is the figure the requirement means for it. Also extend the catalogue format so a private asset (mark, review date, lockup, vintage, commitment, residual, administrator report date) can reach the universe through catalogue::load, under ADR 0719 decision 1 accepted above. Review: no review needed. Rows: R12-ASSET-4067.
- **33.25** Rule ADR 0183 exit-plan covers every submit path. Yes. Platform::submit_order and submit_released refuse any opening order that has no held exit plan, including hedge legs, the quote loop and operator orders. construct_from is not the only admission the ADR governs. Protected patch at release. Review: upheld. Rows: R12-ASSET-4069.
- **33.26** Accept amendment to ADR 0228 decision 4. Accept it: allocator plan lines, reconciled horizon pools and region ceilings are the records for strategy, horizon and region caps; class stays absent; group rows bound gross weight. Protected patch at release. Review: upheld. Rows: R12-ASSET-4070.
- **33.27** Confirm ADR 0159 d17 RISK count is MINIMUM_SAMPLE. Confirm: the RISK count is MINIMUM_SAMPLE, ten resolved forecasts under Calibration::Measured. Review: upheld. Rows: R12-CAPITAL-10097, R12-CAPITAL-10122.
- **33.28** Confirm world-to-forecast binding table. Confirm: a committed binding table binds a world only where a forecast target and a stress shock name the same quantity. The builder commits every binding that rule yields from committed records and invents none. If enumeration yields none, rows CAPITAL-10097, 10122 and 10174 become NOT-CLOSABLE on that evidence. Review: upheld. Rows: R12-CAPITAL-10097, R12-CAPITAL-10122.
- **33.29** Declare treasury figures (ADR 0388). Keep Treasury::undeclared: no configured reserve floor, no leverage decisions, no financing permissions. Any later floor must be built from the survival waterfall, never configured (ADR 0159 A.2), by an ADR reconciling ADR 0388 with ADR 0159. Review: revised by the reviewer. Rows: R12-CAPITAL-1098, R12-COVERAGE-7157.
- **33.30** Accept ADR 0045. Accept ADR 0045: region_allocation = "1000000" for newyork-1. certificate_authority.organization is already "Algorik" in the dev tfvars (line 303), so no new value is supplied. Mutation-verify affinity.tftest.hcl's a_c3_shape_is_refused, a_c3d_shape_is_refused and an_n2_shape_is_refused. Protected patch at release. Review: upheld. Rows: R12-CAPITAL-1100, R12-GCP-7002.
- **33.31** ForecastState-dispersion conversion. Dispersion d (finite, zero or more) converts to a multiplier 1/(1+d) applied only as a narrowing: the result is the minimum of the existing narrowed grant and the converted grant. A negative or non-finite d is refused, not clamped. Review: upheld. Rows: R12-CAPITAL-10122.
- **33.32** Define phase 15 exit test. Phase 15 (Money Intelligence) exit tests: the qip-kernel tests/central.rs test wider_forecast_disagreement_reduces_the_emitted_grant, the new test that a tail reaches RiskEnvelope and HedgePlan through a committed same-quantity binding, and the treasury floor-fires test on committed configuration. Each with a recorded mutation. Review: no review needed. Rows: R12-CAPITAL-10174.
- **33.33** Rule how grant path reads central treasury balance. The grant path reads the balance from a qip-ledgerd reading under ADR 0123, accepted only once the applied desk-chain position reaches the last acknowledged ship (the LEDGER-8138 lag rule). An unread or lagging ledger counts as zero financing: the existing 'ledger obligations: NOT READ' refusal path. Review: upheld. Rows: R12-CAPITAL-1098.
- **33.34** Rule ADR 0127 two-module boundary meets Settlement Brain. Rule yes: ADR 0127's closure-test boundary (two modules in two crates with a shared type, pinned by brain_closure.rs) meets 'a crate owns the Settlement Brain'. The builder replaces the text-match check on 'enum SettlementConvention' with a typed one and mutates it, and builds items 2-5 (convention config, admission record, venue-name alignment, mesh peer). Review: no review needed. Rows: R12-CAPITAL-1100.
- **33.35** Set QIP_LEDGERD_URL in dev tfvars. Leave QIP_LEDGERD_URL unset and the manifest_wiring NO_LEDGERD_IS_DEPLOYED list unchanged while qip-ledgerd has no decided store. Ceiling: within the ledgerd line, USD 100 per month (decision 16). Protected patch at release. Review: revised by the reviewer. Rows: R12-CAPITAL-4087.
- **33.36** Accept ADR fixing funding/collateral optimiser objective. Accept an ADR: the optimiser chooses among plans that already pass every constraint (reserve floor, leverage ceiling, financing permission, entity and jurisdiction), minimising total carry cost; ties break by a deterministic BTreeMap order; if no plan is feasible it refuses as plan_funding does today. The legal-entity axis is a validated newtype LegalEntityId paired with jurisdiction, matching the Treasury's entity and jurisdiction strings; no hierarchy and no cross-entity netting. Protected patch at release. Review: upheld. Rows: R12-CAPITAL-4090.
- **33.37** Confirm counterfactual hedge arm. Confirm: the hedge arm is ADR 0058's equal-weighted market factor, with each name's MarketFactor beta as its ratio. Review: no review needed. Rows: R12-CAPITAL-4091.
- **33.38** Name alternate venue and taker cost for venue arm. The venue arm stays absent with its recorded reason. The row stays PARTIAL on venue. Review: revised by the reviewer. Rows: R12-CAPITAL-4091.
- **33.39** Accept ADR amending ADR 0148 decision 6. Accept composing ShadowPortfolioUniverse at each allocate site and journaling it, bounded. Do not read the 'batch jobs' clause as met in-process; that clause stays unmet. Protected patch at release. Review: revised by the reviewer. Rows: R12-CAPITAL-9051.
- **33.40** Fund Cloud Build private pool. Keep the pool off. no_external_ip = true only in the same patch that adds priced pull-through Artifact Registry remotes for Docker Hub and crates.io. The ADR states one numeric monthly ceiling covering the pool and remotes before any flip. Ceiling: ceiling to be priced in the deploy brief; per-minute billing, nothing standing, off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-CICD-10045, R12-CICD-10160, R12-CICD-8008, R12-CICD-9097, R12-GCP-10012.
- **33.41** Deploy base services to dev. Held for the owner: this is the deployment itself. Design and sequencing stay as brief steps 1-7. Related ruling on R12-GCP-7005: an 11-hour headroom does not meet readiness item 1; the memory growth must be shown bounded in a soak before dispatch. Ceiling: USD 730 per month for base services; USD 1290 for the first tranche (deploy-brief-2026-11-29.md); off until the owner dispatches. Review: upheld. Rows: R12-CICD-10088, R12-CICD-10117, R12-CICD-7119, R12-GCP-7005.
- **33.42** Set secondary_region and fund it. secondary_region = us-central1 (delegated), funded as the replica only, with its monthly ceiling stated in an accepted ADR. It is null until the release step and changes only dev tfvars. Ceiling: USD 10 per month (about 20 GB at assumed list price plus key; to be re-priced in the deploy brief). Protected patch at release. Review: upheld. Rows: R12-CICD-10046, R12-RES-9177.
- **33.43** Resume Kargo/Argo CD control plane (ADR 0093 suspension). Resume it as part of the base tranche, only when ADR 0093's own condition holds: the Argo CD release passes the scan gate (the bump to 3.5.4 and an owner-dispatched vendor.yml). No scanner exception. Ceiling: within the base services line, USD 730 per month (deploy-brief-2026-11-29.md). Review: upheld. Rows: R12-CICD-10118, R12-OBS-1172.
- **33.44** Fund agent fleet at ADR 0102 ceiling. Accept ADR 0102 unchanged and leave the fleet off. Ceiling: USD 25 per day and the USD 750 monthly budget ADR 0102 records (25 x 30), not 775. Ceiling: USD 775 per month (USD 25 per day, ADR 0102), off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-CICD-9076, R12-SEC-9077.
- **33.45** POST rulesets as repository admin. Yes, as a release action by the repository admin: POST .github/rulesets/main-integrity.json and main-review.json. Narrow 2026-10-31 decision 35 so planner roles (chief-orchestrator included) lose merge rights, and issue role-scoped credentials without merge permission. Protected patch at release. Review: upheld. Rows: R12-CICD-9101, R12-GOV-9067.
- **33.46** Set releaseStandingURL and credential for paper Stage. At release, set releaseStandingURL to the deployed qip-api address read from infra.yml urls, and create the qip-release-standing Secret in the owner's own Secret Manager with a fresh random token. No value is committed. Protected patch at release. Review: upheld. Rows: R12-CICD-9111, R12-CICD-9112.
- **33.47** Accept ADR stating secondary registry monthly ceiling. Accept an ADR stating the secondary registry replica's ceiling as USD 10 per month. Ceiling: USD 10 per month. Protected patch at release. Review: upheld. Rows: R12-CICD-10046.
- **33.48** Apply patch l9-CICD-10117. Apply it in the release step. Protected patch at release. Review: upheld. Rows: R12-CICD-10117.
- **33.49** Record phase 1 exit test. Phase 1 exit test: a deploy.yml run that builds every image in the private pool, signs and attests each digest, and Kargo promotes that digest to test, with the run URLs recorded. Review: no review needed. Rows: R12-CICD-10160.
- **33.50** Apply patch l8-sast-barrier. Do not apply the barrier row. A scanner narrowing eases a control. Fix the finding at its source instead: remove the flow of MeshLink into the log sink, proven by the SAST gate reading no finding at or above 7. Review: upheld. Rows: R12-CICD-7116.
- **33.51** Give approving review of rolling PR head. No agent approving review. The required review stays a person's, and the owner's review and merge of the rolling PR head is the first step of the release. Review: upheld. Rows: R12-CICD-7116.
- **33.52** Apply patch wave1204-B12-R12-CICD-9066. Apply it in the release step. Protected patch at release. Review: upheld. Rows: R12-CICD-9066.
- **33.53** Apply WIF provider terraform. Apply the WIF provider change through infra.yml for dev in the release step, after reading the plan and before the deploy dispatch. Protected patch at release. Review: upheld. Rows: R12-CICD-9066.
- **33.54** Accept ADR for per-task ephemeral identity. Accept the task-scoped identity half of ADR 0713: each agent task gets a short-lived identity by impersonation, replacing the shared fleet-worker account. No standing keys. Protected patch at release. Review: upheld. Rows: R12-CICD-9076.
- **33.55** Apply agent-sandbox.yml spend step patch. Apply it in the release step. Protected patch at release. Review: upheld. Rows: R12-CICD-9082.
- **33.56** Rule lane-manifest ownership. backend/crates/apps/*/src, backend/Cargo.lock and .github/rulesets/** are owned by no agent role; they change only by a person. data/** is owned by the lane whose row produces the figure, named in the round manifest, never by a wildcard role. Set trailer_required_after in the same protected change that points the policy at the running round's manifest. Protected patch at release. Review: upheld. Rows: R12-CICD-9083.
- **33.57** Accept widening integration lane over composition roots. Rejected. No role or integration lane is widened over the composition roots. Review: upheld. Rows: R12-CICD-9083.
- **33.58** Name runner class for replay baseline. GitHub-hosted ubuntu-24.04, pinned (not the floating ubuntu-latest). Figures are relative, recorded from a hosted run, with a delta test. Review: upheld. Rows: R12-CICD-9085.
- **33.59** Apply deploy.yml _REPRODUCIBLE=tree patch. Apply it in the release step, together with the modules/build-pool apply of the pool decision. Protected patch at release. Review: upheld. Rows: R12-CICD-9097.
- **33.60** Apply patch wave1204-A01-R12-CICD-9098. Apply it in the release step. The acceptance assertion for --locked is added in the same patch. Protected patch at release. Review: upheld. Rows: R12-CICD-9098.
- **33.61** Add test-job contexts to main-integrity.json. Yes. Add the ci.yml test job's runtime and core partition contexts to required_status_checks. The ruleset is POSTed in the release step. Protected patch at release. Review: upheld. Rows: R12-CICD-9101.
- **33.62** Accept ADR for plan-only identity. Accept it: qip-plan-<env> is a read-only identity used by plan.yml with a state-read grant. Claim the ADR number in the index first, in its own commit. Protected patch at release. Review: upheld. Rows: R12-CICD-9103.
- **33.63** Apply plan.yml patch. Apply it in the release step. Protected patch at release. Review: upheld. Rows: R12-CICD-9103.
- **33.64** Apply plan-only identity and state-read grant. Apply modules/cicd's identity and the bootstrap-script state-read grant through the owner's infra.yml for dev in the release step, after reading the plan. Protected patch at release. Review: upheld. Rows: R12-CICD-9103.
- **33.65** Resume billing and redeploy dev. Held for the owner: resuming billing and the dev redeploy are the deployment decision. Not taken. Ceiling: USD 1290 per month first tranche (deploy-brief-2026-11-29.md), spent only on the owner's deploy. Review: upheld. Rows: R12-CICD-9108.
- **33.66** Apply deploy.yml SBOM/provenance patch. Write the protected patch and its acceptance test now. Hold it out of the release sequence until the single gcloud artifacts sbom load probe against a dev digest has shown the registry accepts this repository's CycloneDX file. The attach step fails the deploy on a failed attach and reads back the SBOM, the Trivy result and a provenance statement. Protected patch at release. Review: upheld. Rows: R12-CICD-9108.
- **33.67** Accept ADR 0713 or Config Connector substitution. Accept ADR 0713 as written: d2 declines Config Sync and Argo Rollouts, and the requirement is not restated so that Config Connector satisfies it. R12-CICD-8117 stays PARTIAL. Protected patch at release. Review: revised by the reviewer. Rows: R12-CICD-9111.
- **33.68** Provide Kargo GitHub App secret. No new decision: the GitHub App secret slots are brief step 3, filled by hand by the owner during the release. No value enters the repository. Review: upheld. Rows: R12-CICD-9111.
- **33.69** Provision second environment for refusal step. Negative control in dev as proposed. It must run in a job with no deploy identity (no WIF token, no push or deploy permission), so the nonce image cannot be deployed even if the refusal step fails. The acceptance test pins that separation and that the refusal fired. Ceiling: ceiling to be priced in the deploy brief; build minutes only. Protected patch at release. Review: revised by the reviewer. Rows: R12-CICD-9112.
- **33.70** Choose committed figure so auction or direct venue wins. Commit no figure chosen to make a venue win. R12-COMMERCE-5097 stays open until a days_on_market, fee or factor can be quoted from a source. Review: revised by the reviewer. Rows: R12-COMMERCE-5097.
- **33.71** State CapitalEnvelope owner, mandate, collateral. Required, decode-refused fields on the signed CapitalEnvelope: owner, mandate and collateral class. The issuer states DESK_USER, DESK_MANDATE and CollateralClass::Cash, the constants capital_grant_of already uses. A schema bump with an ADR 0126 amendment. Protected patch at release. Review: upheld. Rows: R12-CONTRACT-7066.
- **33.72** Waive R12-CONTRACT-7066. Not waived. The row is built to the stricter route chosen above. Review: upheld. Rows: R12-CONTRACT-7066.
- **33.73** State RiskEnvelope limits and health floors. Use the ruled figures: scenario limits are MaxDrawdown per standard scenario from the limit set; the model-health floor is CALIBRATION_BRIER_BOUND as min_quality_bp 7000; data health is each slot's PolicyItem::time_to_live. Declare no causal-driver limit, because no record states one. That clause stays open, and each limit has a test showing it fires. Review: revised by the reviewer. Rows: R12-CONTRACT-7067.
- **33.74** Rule OpportunityToken crosses between brains. Yes, it crosses: tokens and tokens_omitted on CellStateDelta at schema 2, bounded in count, the edge a positive Decimal in basis points. ADR 0154 d7's epoch for the peer frame is unchanged, since the delta is the mesh delta. Protected patch at release. Review: upheld. Rows: R12-CONTRACT-7068.
- **33.75** Name route for MarketStatePack to tick desk. The route is the event-fabric topic reflex.feature_digested read by qip-deepbrain through the broker of the control-fabric decision. The tick desk stays off in every committed environment (QIP_DEEPBRAIN_TICK_EVERY unset) per ADR 0723, and the fusion consumer (removes a flagged input's weight only) is built and tested in process. Review: no review needed. Rows: R12-CONTRACT-7072.
- **33.76** Name ADR 0192 benchmark row for second capability class. The second capability class is Strategy. Its ADR 0192 benchmark row is BenchmarkRef(Strategy): incumbent is the crowned champion of R12-EXPAND-6035's strategy campaign, benchmark is its out-of-sample score. A test refuses a strategy verdict without it. Protected patch at release. Review: upheld. Rows: R12-COVERAGE-7170.
- **33.77** Reword R12-EXPAND-6062. Accept the reword to the four reachable verbs (Sense, Reason, Simulate, Operate) under ADR 0158 d15, as the 2026-10-31 restatement and decision 13 already state. The registry is journaled and replayed through promote. Review: no review needed. Rows: R12-COVERAGE-7170.
- **33.78** Accept ADR amending ADR 0207 s2. Rejected. A cell's self-classified episodes do not feed the evidence fabric or belief calibration. Review: upheld. Rows: R12-COVERAGE-7173.
- **33.79** Enable discovery cadence deepbrain_discover_every. Test environment only, cadence 288 (one pass a day at the 300 s default), but source_candidates_file must name a catalogue holding only the ADR 0157-recorded entry frankfurter-ecb-reference-rates on route http://127.0.0.1:9105. The committed data/datasets/source-candidates.json is not that file. BUILD first: (a) trim it, or add a separate recorded-only catalogue, plus a test refusing any entry without a committed licence record; (b) the bucket-backed SourceProbe, so that no deep-brain NetworkProbe leaves the process. Until both land, the test tfvars line stays a release patch that is not applied. Value-design correction accepted as stated. Ceiling: to be priced in the deploy brief, off by default. Ceiling: ceiling to be priced in the deploy brief; off by default (null in every committed tfvars until the release patch); test baseline $475-730/month per deploy-brief-2026-11-29.md base-services row applies only if the owner deploys test. Protected patch at release. Review: revised by the reviewer. Rows: R12-AMBIENT-3073, R12-AMBIENT-3106, R12-AMBIENT-9033, R12-COVERAGE-7151, R12-DATA-1102, R12-DATA-1103, R12-DATA-1106, R12-DATA-2003, R12-DATA-2015, R12-DATA-2018, R12-DATA-2019, R12-DATA-2023, R12-DATA-2026, R12-DATA-2027, R12-DATA-2028, R12-DATA-2029, R12-EVID-1154.
- **33.80** Accept and fund Bigtable ADR. Draft the Bigtable store ADR with the $9,830/month ceiling (billed-plan item 6), rebuildability, the client and enable_bigtable false everywhere. Accept it only once a committed pre-deploy measurement shows journal reads missing a warm service's latency need by a margin Bigtable would fix: the evidence ADR 0707 d1 and its 'What would make this wrong' name. That measurement is BUILD work (a bench against the journal). A post-deploy p99 check does not replace it. Until it exists Bigtable stays declined and the rows are not release candidates. Ceiling: $9,830/month (billed-plan-2026-10-19.md item 6, autoscaler ceiling); expected $950-1,300/month at the floor (ADR 0708:28); off by default, spent only on the owner's deploy. Protected patch at release. Review: revised by the reviewer. Rows: R12-ARCH-8029, R12-DATA-10035, R12-DATA-10080, R12-DATA-10164, R12-DATA-10206, R12-DATA-8006, R12-DATA-8016, R12-DATA-8122, R12-DATA-8126, R12-DATA-9053, R12-DATA-9184, R12-FABRIC-8080, R12-MODEL-10083, R12-RES-9174.
- **33.81** Mount candidate source catalogue. Test environment only, as one protected patch at release (main.tf secret_names, infra.yml seed, deepbrain.yaml volume). The mounted catalogue must contain only entries with a committed ADR 0157 licence record: today just frankfurter-ecb-reference-rates on route 9105. BUILD first: rename the entry's id, remove the 7 'undetermined' example.com entries (or move them to a file that is never mounted), and add a test refusing any mounted entry that has no licence record or whose route is not that source's envoy listener. Protected patch at release. Review: revised by the reviewer. Rows: R12-COVERAGE-7151, R12-DATA-1102, R12-DATA-1103, R12-DATA-2003, R12-DATA-2018, R12-DATA-2026, R12-DATA-2027, R12-DATA-2028, R12-DATA-2029.
- **33.82** Accept gRPC client ADR. Draft the tonic/prost admission ADR as stated: rustls over ring, minimum features, exact pins, full closure including tokio and its transitive crates. Accept it only together with an accepted Bigtable store ADR, so no crate is admitted without a caller. Admission must meet ADR 0109 conditions 3-8 (cargo vet audit recorded in-tree, cargo deny, vendored sources, SBOM, unsafe/C named) before any allow-list line lands. Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-10035, R12-DATA-10080, R12-DATA-10206, R12-DATA-8016, R12-DATA-8122, R12-DATA-8126, R12-DATA-9053, R12-FABRIC-8080.
- **33.83** Accept Spanner Graph / graph store ADR. Do not accept the Spanner Graph instance for release yet. BUILD first: the promoted-only write gate on GraphStore::add_edge with a promotion status on the mesh Edge, and its mutation-verified test ('admit a scratchpad write' must fail it), per ADR 0709 d3; then a production caller of the in-memory GraphStore. Measure graph load from that caller. Accept the graph ADR on that measurement, with a separate-instance ceiling at the floor: 1000 PU, about $2,731/month (billed-plan item 7, floor plus storage). Raise it only by a reviewed change after the post-deploy measurement. Off by default; verify nam-eur-asea at plan. Ceiling: $8,140/month (billed-plan-2026-10-19.md item 7, as applied by owner-decisions-2026-11-29.md:460); off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-CICD-10168, R12-DATA-8006, R12-DATA-8015, R12-DATA-9052, R12-MODEL-10083, R12-MODEL-10167, R12-WORLD-8129.
- **33.84** Accept Knowledge Catalog ADR. Draft the narrow Knowledge Catalog ADR (lineage and evidence-contract metadata only, REST, off by default, ceiling to be priced in the deploy brief). Accept it only once a measured need is recorded: a concrete decision whose data-product lineage the hash-chained event log cannot answer, shown in a committed reproduction (the evidence ADR 0707 names). Until then no emitter is written (ADR 0709 d1, ADR 0151 d1). Ceiling: ceiling to be priced in the deploy brief; off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-10037, R12-DATA-10164, R12-DATA-8006, R12-DATA-8128, R12-GCP-8037.
- **33.85** Sanction probe egress route for discovery. Sanction the ADR 0144 scout route and no other. A scout Cloud Run job under its own identity (objectCreator on one bucket and logWriter only) runs the catalogue probes through the egress proxy over routes naming only the catalogue's hosts and writes each observation as an immutable record. The deep brain's DiscoveryDesk reads those records through a bucket-backed SourceProbe, re-validates them and journals the verdicts. The cognition zone gets no egress and no Cloud NAT; modules/trust-zones sanctioned_egress_purposes is unchanged. Ceiling: ceiling to be priced in the deploy brief (one Cloud Run job, a scheduler trigger and one bucket; no NAT); off by default. Protected patch at release. Review: upheld. Rows: R12-DATA-1102, R12-DATA-1103, R12-DATA-2023.
- **33.86** Admit a Spanner client under ADR 0109. Admit no third-party Spanner crate. The in-tree REST client in backend/crates/libs/qip-storage/src/gcp/spanner.rs is the client for the ledger and for Spanner Graph; the graph ADR records that GQL is sent through the same ExecuteSql call. Protected patch at release. Review: upheld. Rows: R12-DATA-8015, R12-DATA-9052.
- **33.87** Flip enable_bigtable. Do not flip it in the committed tfvars now. The flip is prepared as a release patch (dev tfvars line 379 to true) and applied as part of the owner's deploy, after the Bigtable ADR, the client and the adapter exist; the release step runs a terraform plan with enable_bigtable = true and reads it before any apply. Ceiling: $9,830/month (billed-plan-2026-10-19.md item 6) at the autoscaler ceiling; expected $950-1,300. Protected patch at release. Review: upheld. Rows: R12-DATA-10206.
- **33.88** State legal retention obligations for financial records. Adopt as delegated policy the 7-year locked archive floor (modules/data archive_retention_days >= 2555, is_locked = true): no financial or execution record class is deleted earlier, no automation deletes one, and the event log is never edited. Do not state that no statute or regulator attaches a period. Which legal obligations apply is a determination only counsel or a regulator can give, so that half of R12-DATA-1039 stays EXTERNAL and the policy names it as unverified. Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-1039.
- **33.89** State venue licence terms for tick retention. No venue licence on record grants tick or order-book byte retention, so QIP_DEEPBRAIN_TICK_LAKE_RETENTION stays unset for every licensed venue and the deep brain keeps refusing a raw-retention right. Connector captures stay hash-only. Raw frames are retained only for the simulated depth dataset, which ADR 0181 permits. Protected patch at release. Review: upheld. Rows: R12-DATA-1039.
- **33.90** Accept ADR amending ADR 0180 d1. Accept. A new ADR amends ADR 0180 d1 so a connector arm whose reliability score stays below the existing lifecycle floor is retired from polling and the retirement journaled. It reuses the floor and the scorer that qip-data-finder lifecycle.rs BelowFloor already uses, so no new figure. It needs a full window below the floor, and re-enabling needs a reviewed change, never an automatic return. Protected patch at release. Review: upheld. Rows: R12-DATA-1106.
- **33.91** Answer decision 14 ruling on Cloud Storage. Cloud Storage turns on with its first writer. Release patch sets enable_cloud_storage = true and the matching storage_target in dev tfvars, in the change that lands the first writer (the node's lake sink and the resolved_outcomes load). The retention-lock caveat is stated: the archive bucket's 7-year lock is irreversible, which only tightens. The model-artifact bucket keeps its unlocked hold and colder class with age, with no rule that deletes an artifact a model card names. A test asserts versioning, class and age. Ceiling: $6/month (deploy-brief-2026-11-29.md Cloud Storage buckets row); off by default. Protected patch at release. Review: upheld. Rows: R12-DATA-7013.
- **33.92** Accept Vertex store ADR. Draft the narrow Vertex AI Model Registry ADR (metadata only; training, endpoints and accelerators stay declined; off by default; VertexAiProvider refusals kept). Hold acceptance until a measured need is recorded after the dev deploy, as ADR 0708 d1 orders. Ceiling: ceiling to be priced in the deploy brief; off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-8006.
- **33.93** Rule on scout bucket exception. No exception to the R12-DATA-8012 scout-token guard. Name the bucket for what it holds, immutable decoded records and their manifests (for example source-records), give it its own storage class and Holds variant, and add a test that it holds no body field. The scout identity and job keep the name scout. Protected patch at release. Review: upheld. Rows: R12-DATA-8112.
- **33.94** Apply b52-14-scout-terraform patch. Yes, as part of the release step. Move scout/ to infrastructure/terraform/modules/scout/, repoint scout_identity.rs module_path, add the variables.tf switch enable_scout (default false), instantiate the module behind it, and run terraform fmt -check and validate before the plan is read. The switch is true only in test. Ceiling: ceiling to be priced in the deploy brief; off by default. Protected patch at release. Review: upheld. Rows: R12-DATA-8112.
- **33.95** Approve billed dev apply and load of resolved_outcomes. Not approved here: this is the deploy, which stays the owner's. R12-DATA-8127 is classed RELEASE_CANDIDATE. The release step is the dev apply with enable_bigquery and the Cloud Storage switch, then one load of resolved_outcomes from Cloud Storage, with the plan read first. Ceiling: ceiling to be priced in the deploy brief. Protected patch at release. Review: upheld. Rows: R12-DATA-8127.
- **33.96** Accept ADR superseding ADR 0113 AlloyDB clause. Draft the narrow AlloyDB ADR: non-financial workflow metadata only, no ledger tables, Spanner stays the ledger, off by default, no read pool. Accept it only once a committed measurement shows workflow-state journal scans failing a stated query need, as ADR 0707 d3 asks. Size the primary as the smallest machine the provider offers, verified at plan, not a fixed 4 vCPU. Ceiling to be priced in the deploy brief. Ceiling: ceiling to be priced in the deploy brief; off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-8130.
- **33.97** Admit Postgres-wire-and-TLS client. Draft the tokio-postgres / postgres-protocol / postgres-types admission ADR as stated (rustls over ring, in-tree MakeTlsConnect adapter tested against rustls behaviour, exact pins, closure including tokio). Accept it only together with an accepted AlloyDB ADR, and only after ADR 0109 conditions 3-8 are met (cargo vet audit in-tree, cargo deny, vendoring, SBOM, unsafe named). Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-8130.
- **33.98** State Spanner autoscaling floor. Ledger Spanner off by default, with spanner_min_processing_units = 1000 and spanner_max_processing_units = 1000 (the module validation allows max = min). Ceiling about $2,731/month: the $2,705 floor plus up to $26 storage, billed-plan item 7. Raise max to 3000 (ceiling $8,140) only by a reviewed change after the post-deploy measured ledger load that ADR 0720 d3 names. Verify the nam-eur-asea config string at plan before any apply. Ceiling: $8,140/month (billed-plan-2026-10-19.md item 7); off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-9185.
- **33.99** Enable execution node with bucket storage target. Yes, inside the deploy brief's first tranche. The node newyork-1 runs in shadow mode with QIP_STORAGE_TARGET set to the bucket target in startup.sh.tftpl (a non-protected module file, built by the BUILD lane) and the Cloud Storage switch from the Cloud Storage decision. Release patch carries boot_image, region_allocation and execution_nodes_enabled as the brief lists them. Ceiling: $306/month ($255-300 node estimate plus $6 Cloud Storage, deploy-brief-2026-11-29.md); off by default. Protected patch at release. Review: upheld. Rows: R12-DATA-9187.
- **33.100** Read compaction clause against ADR 0181. Read the clause by ADR 0181 d3: compaction is met by sizing segments at the seal on the drain thread so small objects are not created on the write path, and Compactor::compact keeps no lake caller. The requirement text stays unchanged. The only small objects possible come from the 60 s age seal, bounded as owner-decisions-2026-11-23.md fixed (1 MiB, 60 s). A test asserts no sealed segment is merged or rewritten. Protected patch at release. Review: upheld. Rows: R12-DATA-9187.
- **33.101** Enable connector arm deepbrain_connector. Keep deepbrain_connector and market_data_connector null in every environment, test included. Configure frankfurter-ecb-reference-rates in the scout job's own catalogue (ADR 0144 d1, d3) behind enable_scout = true in test. The deep brain consumes it only by reading and re-validating the scout bucket's immutable records (ADR 0144 d4). BUILD the deep brain's bucket reader for connector records before the test release patch. The NWS source and any other source wait for their own ADR 0157 licence record. Ceiling: ceiling to be priced in the deploy brief (scout job, scheduler, bucket; no NAT); off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-7021, R12-EVID-10106, R12-EVID-10107, R12-EVID-1038, R12-EVID-1107, R12-EVID-1108, R12-EVID-1109, R12-EVID-1110, R12-EVID-1111, R12-EVID-1112, R12-EVID-1154, R12-EVID-2032, R12-EVID-2033, R12-EVID-2036, R12-EVID-2038, R12-EXPAND-6011, R12-EXPAND-6027, R12-EXPAND-6029.
- **33.102** Accept ADR opening cognition-zone egress with NAT cost. Keep the cognition zone with no egress. Accept one priced ADR for ADR 0144's scout Cloud Run job only, built as ADR 0144 states. The scout gets its own identity and its own scout bucket; it writes there with ifGenerationMatch=0, and the deep brain only reads that bucket (ADR 0144 d2, d4). The scout does not write to a shared evidence bucket. Its egress uses its own route set, naming only api.weather.gov (exact host, no wildcard). That host is not added to the shared infrastructure/egress/envoy.yaml (ADR 0144 d3; see the NWS listener verdict). The scout NAT gets its own zone and reserved address under modules/trust-zones, so sanctioned_egress_purposes is not relaxed. The source must hold a committed ADR 0157 licence record; nws-station-observations has one in qip-data-finder admission.rs. Off by default, and spending starts only at the owner's deploy. Ceiling: NAT at USD 10/month (billed-plan-2026-10-19.md section 5 gives $5-6). Job vCPU-seconds, the Cloud Scheduler trigger and the scout bucket are uncited, so their ceiling is to be priced in the deploy brief. All of these together form one stated hard stop. The protected tfvars and variables.tf patch is as proposed, plus the egress guard-suite entry for the scout route set. Ceiling: USD 10/month (one NAT gateway plus one static IP plus at most 20 GiB data; $5-6 per billed-plan-2026-10-19.md:236, margin added). Off by default, spent only when the owner deploys.. Protected patch at release. Review: revised by the reviewer. Rows: R12-DATA-7021, R12-EVID-10106, R12-EVID-10107, R12-EVID-1038, R12-EVID-1107, R12-EVID-1108, R12-EVID-1109, R12-EVID-1110, R12-EVID-1111, R12-EVID-1112, R12-EVID-1154, R12-EVID-1200, R12-EVID-2032, R12-EVID-2033, R12-EXPAND-6027.
- **33.103** Accept ADR in lanes/R12-EVID-2031-adr.md. Accept it as written: only the named market-data bar arms are observations that may reach Platform::observe with claim None; every other arm must mint an EvidenceRecord and carry its claim id. Also carry the claim id through EvidenceIntake::release into the world model. Protected patch at release. Review: upheld. Rows: R12-EVID-1200, R12-EVID-2031.
- **33.104** Admit second licensed source on shared subject. Admit Environment and Climate Change Canada only after a committed ADR 0157 licence record is written. That record must quote the Open Government Licence - Canada terms it was read from, with URL, the date read and the attribution clause, and the entry must go through qip-data-finder admission like the NWS entry. A runtime posture evaluation alone is not enough. Its exact host goes only into the scout's own route set, never into the shared envoy.yaml. USD 0 fee. If no licence record can be committed, the fallback is an operator-attested claim whose origin is the publisher of its attached source document. That claim counts toward independent_origins only when that publisher is independent of NWS. An operator's attestation alone is never an origin. Protected patch at release. Review: revised by the reviewer. Rows: R12-EVID-1109.
- **33.105** Add NWS listener to envoy.yaml. Do not add api.weather.gov to the shared infrastructure/egress/envoy.yaml. Give the scout job its own bootstrap or route set. It names only api.weather.gov (exact host, loopback bind, no wildcard) and is rendered only for the scout job. Pin it with an acceptance assertion that the shared bootstrap does not name the host and the scout bootstrap names only it. The change to the egress guard suite (qip-acceptance egress.rs ALLOWED_UPSTREAMS, or a new scout assertion) is a protected patch applied in the release step. Protected patch at release. Review: revised by the reviewer. Rows: R12-EVID-1111.
- **33.106** Choose ADR option for single-source world records. Choose the hold gate: the release gate holds a world claim until independent_origins >= 2. Do not carry belief_weight into Platform::observe as the remedy. Protected patch at release. Review: upheld. Rows: R12-EVID-2030.
- **33.107** Decide what in-process bar history counts as. An in-process bar history is an observation, not an extracted claim (consistent with the 2031 ADR). Its source document is the hash-chained journal record of the bar batch the feed arm ingested. A NOW belief binds to those journal record hashes, and trace_belief walks to them. No evidence claim is invented for it. Review: no review needed. Rows: R12-EVID-2033.
- **33.108** Name chain and proof format for chain-proof authenticity. Bitcoin, with the proof as txid + Merkle branch + index, verified offline with the in-tree double SHA-256 against published vectors. A proof verifies only against a block header present in the committed checkpoint list. No header supplied with a proof or fetched at runtime extends that list. Each committed header is entered at least 6 blocks deep when committed. Its nBits is checked against the consensus retarget computed from the committed chain, never against the header's own declared target. A proof for a block outside the list is refused by name until a reviewed commit adds the header. The new AuthenticitySignal arm credits only 'included by block time' and nothing more. No source is admitted by this decision. Protected patch at release. Review: revised by the reviewer. Rows: R12-EVID-2034.
- **33.109** Admit on-chain source. Decline. No on-chain data source is admitted now. R12-TICK-1175 stays EXTERNAL. Review: no review needed. Rows: R12-EVID-2034.
- **33.110** Choose operator qip-cli admission route. Build the authenticated operator route: qip-cli to qip-api to Platform::admit_world_records, with the same refusals, provenance checks and journaling, and the operator identity recorded. Every submission must carry a source document whose digest is journaled. The claim's origin is the publisher of that document, tagged operator-attested. It adds an independent origin only when no claim from that same publisher is already in the contest. An operator attestation alone never counts as an origin, so one operator cannot satisfy independent_origins >= 2 for a single-source record. Rate bound (delegated, restrictive): 1 claim per operator per minute, with the fabric's existing capacity bound and eviction rule unchanged. Protected patch at release. Review: revised by the reviewer. Rows: R12-EVID-2038.
- **33.111** Accept ADR for simulated-venue market references (market_factory). Accept the ADR only in the form readiness-2026-11-30.md section 18 recommends. Each simulated-venue permission cites a committed record that itself states that permission: a simulated venue rulebook entry, a simulated product approval, and a jurisdiction record. Each is marked SIMULATED / paper and cited by path and content hash. A venue id in a list, an instrument in a plan, or a cell's region is not on its own a rulebook entry, an approval or a legal opinion, and must not be used as one. CreationPermissions::record keeps refusing anything untraced. The listing register and the deepbrain.yaml mount are wired only in the deploying change (ADR 0220 d3), in the release patch. R12-EXEC-1169 also still needs R12-EXEC-5080's inventory code before it can be ready to release. Protected patch at release. Review: revised by the reviewer. Rows: R12-ARCH-1008, R12-CAPITAL-1020, R12-EXEC-1169, R12-EXEC-5081.
- **33.112** Approve market_factory section in breadth plan. Approve at most 1 market, 1 simulated venue and 1 product from already-listed instruments, paper only. The section lands with the deploying change in the release patch. It is not written into data/breadth/dev-commerce-paper.json, which dev already mounts with market_factory null, ahead of that change. Until then it may exist only in a plan file nothing mounts, with tests that load it explicitly. Review: revised by the reviewer. Rows: R12-EXEC-1169, R12-EXEC-5081.
- **33.113** State per-venue quote limits. For the simulated venue: burst 2048, refill 1024/s, withdrawal reserve 256, narrowed reserve 1024, messages per trade 32, window 256. Ratio interval: the longest interval, starting at 60,000 ms, under which the committed simulated pass test (qip-edge-node tests/pass.rs) still trades. Measure it, record it as delegated, and never go below 1,000 ms. Check the whole set against RateLimits::new plus refusing_at_ratio and VenueQuoteLimits::read before recording it. If a combination is refused, tighten the counts. Never shorten the ratio interval to make a combination valid. The tfvars lines go in the release patch; the template line and its tftest are lane work. Protected patch at release. Review: revised by the reviewer. Rows: R12-EXEC-5075.
- **33.114** Narrow ratio half of requirement to monitor. Decline. The ratio half is not narrowed: it refuses, as the requirement states. Review: upheld. Rows: R12-EXEC-5075.
- **33.115** Accept ADR 0108. Decline. ADR 0108 stays unaccepted and ADR 0003 holds. Only the ADR 0108 P2 pre-work may be built, as pure paper-side code. Review: upheld. Rows: R12-EXEC-8068.
- **33.116** Provide vendor sandbox credential for ADR 0108. Decline. No vendor credential is requested or stored. Review: upheld. Rows: R12-EXEC-8068.
- **33.117** Rule on decision 9 measurements (critic and REASON confidence). Leave the missing_variable critic, the 0.5 REASON bar, MAX_OPEN_QUESTIONS 1024 and every other control unchanged. A realism fix may give the default synthetic world's bars traded volume, since that is data, not a control. Measure the default cycle at signal_strength 0 first, as bound (e) says. Only if 0 does not act, find the smallest drift that acts within 20,000 cycles and record it with the run. A non-default research profile may be added, but only with new tests of its own. Existing multi-cycle tests stay on their current profile and are not moved or weakened. A row closes only if the default cycle meets bound (e). Acting on a non-default profile is recorded as evidence and does not close the clause. Review: revised by the reviewer. Rows: R12-DATA-2025, R12-EXPAND-6033, R12-MODEL-4025.
- **33.118** Accept ADR amending ADR 0192 d1. Accept. A partly covered candidate's incumbent is the highest-composite registered source covering any of its instruments, and the whole candidate stays Cold unless it beats it. d2 is read as Hot/Warm routing equals admission. Protected patch at release. Review: upheld. Rows: R12-EXPAND-1014.
- **33.119** Accept ADR amending ADR 0193 d3. Accept. Adverse selection is measured as each scored fill's one-bar markout signed by side, with one Execution gap per venue at ADVERSARY_MIN_SAMPLE markouts and ADVERSARY_ADVERSE_FRACTION adverse beyond max(ADVERSARY_MATERIAL_BPS, the measured median absolute one-bar return). The detector is diagnostic and read by nothing that decides. Protected patch at release. Review: upheld. Rows: R12-EXPAND-6066.
- **33.120** Accept ADR amending ADR 0346 decision 5. Decline. ADR 0346 d5 stays as written, and the belief-discrepancy item stays Blocked with no runnable Wanting::Model item. R12-EXPAND-6067 stays open, basis: accepting it relaxes a refusal that holds today. Protected patch at release. Review: revised by the reviewer. Rows: R12-EXPAND-6067.
- **33.121** Accept and fund Spanner (ledger store / managed log) ADR. Accept the Spanner ADR as a design only, on ADR 0113 and ADR 0393 (nam3, Enterprise Plus), with enable_spanner false and autoscaling pinned min = max = 1000 PU. The ceiling is to be priced in the deploy brief at the nam3 Enterprise Plus rate. USD 2,800/month is a provisional cap the flip may not exceed. If the nam3 price for 1000 PU plus storage is higher, the flip does not happen. The measured ledger load comes from a deployed qip-ledgerd (ADR 0720 d3) and is a precondition of the apply. An in-tree measurement does not replace it. The rows keep ADR 0720 d4's closing evidence. Riders: (4) the Graph database goes in the same instance on the in-tree REST client; accepted. (5) Boot images are built from the signed image; accepted. (6) The second region is design only and off; accepted. Bigtable, Knowledge Catalog, the model registry and gRPC stay declined. Deferred, not accepted under this decision: (1) a billed daily backup schedule, so ADR 0684's 7-day version history with no billed schedule stands until the backup is priced with its own ceiling; (2) P2 ManagedMajority at RF3, because no record in the tree defines it; (3) the broker count and utilisation figures and the broker VMs, until priced with a ceiling; (7) the ADR 0722 d1 order, which stays Proposed. Ceiling: USD 2,800/month hard ceiling (1 node = $2,705 at the cited rate plus storage, per billed-plan-2026-10-19.md section 7; confirm the nam3 rate in the deploy brief). Backup storage and the brokers' VMs are priced in the deploy brief and are not counted in this ceiling. Off by default, spent only when the owner deploys.. Protected patch at release. Review: revised by the reviewer. Rows: R12-ARCH-8029, R12-COVERAGE-7192, R12-DATA-8014, R12-DATA-9052, R12-DATA-9185, R12-FABRIC-10027, R12-FABRIC-10161, R12-FABRIC-10178, R12-FABRIC-7011, R12-FABRIC-7035, R12-FABRIC-7054, R12-FABRIC-7136, R12-FABRIC-8027, R12-FABRIC-8073, R12-FABRIC-8075, R12-FABRIC-8076, R12-FABRIC-8080, R12-FABRIC-8085, R12-FABRIC-8086, R12-FABRIC-8091, R12-FABRIC-8092, R12-FABRIC-8096, R12-FABRIC-9118, R12-FABRIC-9182, R12-GCP-8037, R12-LEDGER-10041, R12-LEDGER-10163, R12-LEDGER-10179, R12-LEDGER-7009, R12-LEDGER-8007, R12-LEDGER-8132, R12-LEDGER-8137, R12-LEDGER-8140, R12-OBS-9146, R12-REFLEX-10024, R12-RES-10152, R12-RES-7112, R12-RES-8038, R12-RES-8103, R12-RES-9168, R12-RES-9169.
- **33.122** Accept ADR moving P2 above RF1. Accept the ADR amending ADR 0111 s2 as written (P2 may carry RF3 with managed_majority on the one managed log, default RF1, opt-in only through the committed catalogue, StreamPolicy still refuses RF>1 with no managed log), plus one condition: no P2 stream opts in until a post-deploy measurement shows the shared 1000-PU instance still carries the ledger's close peak with the fabric log on it. R12-FABRIC-8093 is not moved by this decision: its throttled-mirror half still needs ADR 0119's mirror at a second region, which no record here supplies. Ceiling: $0 incremental; rides the one nam3 Spanner instance capped at $2,705/month (decision 47). Protected patch at release. Review: revised by the reviewer. Rows: R12-FABRIC-10178, R12-FABRIC-8093.
- **33.123** Record monthly price for fabric broker machines. Record a ceiling of $190 per broker per month for the module's default shape, c4-standard-4 (modules/event-fabric-broker/variables.tf:57-60), and leave machine_type at that default in every tfvars patch. Any other shape is re-priced in the deploy brief before use. Counts: dev 3 = $570, test 1, prod 3 = $570 (plan only; see the prod decision). The ceiling binds through the deploy brief and the owner's deploy decision. Do not claim that a plan over the figure is refused, because no code refuses one. The brief marks the $155-190 as an assumed estimate, so confirm it against fetched list prices in the deploy brief. Ceiling: $190 per broker per month; prod set $950. Review: revised by the reviewer. Rows: R12-FABRIC-8004, R12-FABRIC-8096.
- **33.124** Set event_fabric_broker in prod tfvars. Protected patch to infrastructure/environments/prod/terraform.tfvars declares one broker (one address, one zone, managed_log null, trust_zones["control-fabric"]), with no enable_spanner and no Spanner settings. Do not add a europe-west2 entry to modules/data spanner_placements, and do not resize the three-broker lease guard. Prod stays plan-only, and both workflows keep refusing it. This meets R12-FABRIC-8004's check: a production plan containing broker instances. R12-FABRIC-8096 (three brokers in prod) stays open. It waits on a europe-west2 Spanner placement that carries the residency review ADR 0393 requires. Five brokers wait on a throughput measurement and a lease record, as the row states. Ceiling: $3,655/month prod if ever applied (5 brokers $950 + Spanner floor $2,705); not applicable while prod stays refused. Protected patch at release. Review: revised by the reviewer. Rows: R12-FABRIC-8004, R12-FABRIC-8096.
- **33.125** State fabric SRV resolver address. Keep all four figures, set together by startup.sh.tftpl: resolver 169.254.169.254, zone = event_fabric_broker.dns_domain, timeout 1000 ms, attempts 3 (timeout and attempts delegated). Add one code change in infrastructure/terraform/fabric.tf: the fabric private zone's private_visibility_config also names module.network.reflex_network_id. This exposes names only and changes no firewall rule or route. The protected patch carries ADR 0613's status line (Proposed to Accepted) and the four names in qip-acceptance manifest_wiring.rs's allowlist (around :1530-1545), because that is a guard suite. Protected patch at release. Review: revised by the reviewer. Rows: R12-FABRIC-10016.
- **33.126** Rule ADR 0128 decision 2. The spine-by-naming reading stands. The qip-mesh spine is the only control carrier; no second control carrier on the Fabric P0 control.local stream is admitted. Review: upheld. Rows: R12-FABRIC-10077.
- **33.127** Superseding ruling on tick appended to Fabric. ADR 0132 decision 4 governs: a tick reaches P1/P2 Fabric only inside the bounded per-pass FeatureDigest. SpoolWriter::pass's per-event reflex.market_event_applied records stay local reflex-spool records and never append to the Fabric. Review: no review needed. Rows: R12-FABRIC-10102.
- **33.128** Fund test environment running fabricd. Accept the test environment running one fabricd broker (RF1, managed_log null) and its consumers as a design that is off by default. autonomy_ceiling stays paper_trading. The owner's seed step creates the project at release. Ceiling: to be priced in the deploy brief for europe-west2. $920/month is a provisional dev-region figure, not a test price. Ceiling: $920/month (baseline $730 upper bound + one broker $190). Protected patch at release. Review: revised by the reviewer. Rows: R12-FABRIC-10145.
- **33.129** Set event_fabric_broker in test tfvars. Protected patch: one broker (one address) in a trust_zones["control-fabric"] zone, managed_log null, enable_spanner false, machine_type left at the module default c4-standard-4. Ceiling: to be priced in the deploy brief for europe-west2. $190 is the dev-region estimate only. Ceiling: $190/month. Protected patch at release. Review: revised by the reviewer. Rows: R12-FABRIC-10145.
- **33.130** Decide egress proxy for fabric broker. Give the broker a loopback Envoy egress unit rendered by modules/egress-proxy as a systemd unit. It uses its own bootstrap, not the shared one. That bootstrap admits only storage.googleapis.com, and spanner.googleapis.com only where managed_log is set. Each host is declared in that instance's allowed_upstreams, and the module's venue/broker/exchange refusal stays. QIP_GCP_ENDPOINT is the loopback address. QIP_GCP_METADATA_SERVER is the credential source. dev enable_cloud_storage=true goes in the dev tfvars patch, but the deploy brief lists it as its own line marked irreversible: the archive bucket's 7-year locked retention cannot be undone (billed-plan finding 3). Its ceiling is $6/month. A deploy.yml job builds fabricd (protected patch). Ceiling: $6/month (archive buckets, brief). Protected patch at release. Review: revised by the reviewer. Rows: R12-FABRIC-10156.
- **33.131** Approve baked broker image. Yes: a broker boot image is baked by a new infrastructure/images/fabricd path mirroring images/execution-node, signed and attested like the node image. Ceiling: ceiling to be priced in the deploy brief (image storage only). Protected patch at release. Review: upheld. Rows: R12-FABRIC-7011.
- **33.132** Set event_fabric_broker in dev tfvars. Yes, protected patch: three brokers with three addresses in three zones, managed_log pointing at a second database 'fabric' on the one nam3 instance (code adds the database; no second instance). Ceiling: $570/month brokers (3 x $190) on top of the shared $2,705 instance. Protected patch at release. Review: upheld. Rows: R12-FABRIC-7011.
- **33.133** Accept ADR widening CPUAffinity. Accept the ADR under ADR 0082 decision 3 as one opt-in setting. Only when QIP_SPOOL_WRITER_CPU is set does the unit's CPUAffinity widen to two isolated cores, the decision thread pin to the first and the writer to the second, and start refuse with fewer than two isolated cores. Unset, the unit keeps CPUAffinity=${first_isolated_cpu} unchanged. The setting is turned on by default only after the post-deploy tuned/untuned replay (R12-REFLEX-8066) shows the gain, and that replay is recorded. Protected patch at release. Review: revised by the reviewer. Rows: R12-FABRIC-7058.
- **33.134** Authorise qip-fabricd in deploy.yml matrix. Yes: protected patch adds qip-fabricd and qip-ledgerd to deploy.yml's build/sign/attest matrix and the bake inputs. Prod stays refused. Protected patch at release. Review: upheld. Rows: R12-FABRIC-8004.
- **33.135** Accept ADR amending ADR 0111 s2 for P3 RF2/3. Accept: P3 admits RF2 or RF3 only through managed_majority on the one managed log, per stream by committed-catalogue opt-in. Default stays RF1 (replayable from archive). Mechanism, need and ceiling are named in the ADR; the ceiling is the single instance's $2,705. Ceiling: $0 incremental on the $2,705 instance. Protected patch at release. Review: upheld. Rows: R12-FABRIC-8094.
- **33.136** Apply patch l6-ncc-hubs-parked. Do not apply l6-ncc-hubs-parked.patch as written. Write a new patch with the latency hub only, no star/services hub, and spokes whose include_export_ranges are only the control-fabric subnets, exported to another region's fabric spoke (ADR 0156 6c). Write a separate protected patch to gcp_placement.rs's no_network_connectivity_hub_or_vpc_peering_is_declared_before_the_second_region. It narrows the guard to admit only that hub, and only once a committed environment declares a second region. Ceiling to be priced in the deploy brief, hub off by default (no spokes, no hub). Ceiling: ceiling to be priced in the deploy brief. Protected patch at release. Review: revised by the reviewer. Rows: R12-FABRIC-8099.
- **33.137** Set zone-loss and maintenance headroom figure. Headroom figure (delegated): any single broker carries the region's full sustained peak (CPU and ingest) at or below 50% utilisation. So the leader's zone loss during maintenance of a second broker still leaves one broker under capacity. This case is inside the design, not excluded. Review: revised by the reviewer. Rows: R12-FABRIC-9182.
- **33.138** Accept ADR for per-domain partition counts. Accept: partitions are declared per stream in the committed catalogue and rendered by startup.sh.tftpl with the instance list; the global QIP_EVENT_FABRIC_PARTITIONS value becomes only the default for a stream that does not declare one. Review: upheld. Rows: R12-FABRIC-9182.
- **33.139** Accept and fund BigQuery. BigQuery: accept as written. Standard edition, autoscaling reservations baseline 0 and max 50 slots each for research, backtest and BI, off by default, hard cap $4,380/month (150 x $0.04 x 730), confirmed in the deploy brief. Bigtable (design only, off by default): a single cluster with the autoscaler's max pinned to its floor of 1 node. Ceiling about $650/month, from the billed plan's $474.50 node plus at most $170 storage for one cluster. Client crates are admitted only by an ADR under ADR 0109 that lists the whole transitive closure of tonic and prost, every line naming that ADR, with TLS through already-admitted crates. Spanner Graph: its database on the shared instance stays off by default and is enabled only after a post-deploy measurement shows the 1000-PU instance still carries the ledger's close peak. Ceiling: BigQuery $4,380/month hard cap; Bigtable $1,300/month if enabled; Spanner Graph $0 incremental. Protected patch at release. Review: revised by the reviewer. Rows: R12-FINOPS-9186, R12-MODEL-10083.
- **33.140** Rule whether ledgerd falls under GCP-015. Yes: the ledger machine gets one zonal specific reservation consumed by name through an affinity, exactly as each broker does, and the scan covers the ledger machine. Ceiling: ceiling to be priced in the deploy brief (one e2-standard-2 reservation). Review: upheld. Rows: R12-FINOPS-10028.
- **33.141** Set event_fabric_broker in protected tfvars. Yes, the dev patch of decision 10 serves this row; a real dev plan with event_fabric_broker set is read at the release step. Ceiling: $570/month (decision 10). Protected patch at release. Review: upheld. Rows: R12-FINOPS-10028.
- **33.142** Supply benchmark sizing figure for execution node group. Size: target_size 1, smallest permitted shape c4-highcpu-8 (ADR 0211), no autoscaler of any kind. A sizing record states this and states that the benchmark is a post-deploy measurement, not an input. Review: upheld. Rows: R12-FINOPS-10137.
- **33.143** Apply patch wave1204-B12-R12-FINOPS-8040. Yes: apply docs/blueprint/lanes/wave1204-B12-R12-FINOPS-8040-protected.patch (image.yml NVME guest-os feature) in the release step, rebake, then prove Hyperdisk boot and the backup schedule on the real node. Protected patch at release. Review: upheld. Rows: R12-FINOPS-8040.
- **33.144** Enable Spanner or Bigtable via measured-need ADR. Spanner through decision 47's ADR, Bigtable not enabled, as chosen. But R12-FABRIC-8041's data-store clause is not claimed met by a floor=ceiling autoscaling_config (1000/1000), because that autoscaler cannot scale. The row stays open on that clause until an ADR funds a bounded range from a measured close load, and that range is then planned. Ceiling: $2,705/month (shared with decision 47). Protected patch at release. Review: revised by the reviewer. Rows: R12-FINOPS-8041.
- **33.145** Apply patch wave1204-A13-R12-FINOPS-9189. Yes: the owner applies the patch to scripts/agent-policy.json and scripts/agent-lanes.mjs in the release step; the orchestrator claims the ADR number in the shared index first; then node --test scripts/agent-lanes.test.mjs and CI validate. Protected patch at release. Review: upheld. Rows: R12-FINOPS-9189.
- **33.146** Apply HA VPN fallback root wiring patch. Do not apply the patch as written. Rewrite the root wiring so the pre-shared key never enters Terraform state. Use either the write-only shared_secret_wo, which needs Terraform >= 1.11 against the 1.9.8 pin and so a separate version decision, or tunnels created outside Terraform from Secret Manager. infrastructure::no_secret_value_appears_in_the_terraform stays as it is. Wiring stays default-null and off. The provider and colo circuit stays EXTERNAL. Ceiling: ceiling to be priced in the deploy brief. Protected patch at release. Review: revised by the reviewer. Rows: R12-GCP-10011.
- **33.147** Apply protected patch build-pool.tf (no_external_ip = true). Yes: accept the private build pool as a design off by default and apply the patch passing no_external_ip=true so builders egress through Cloud NAT. Pool stays unused until the owner enables it. Ceiling: ceiling to be priced in the deploy brief. Protected patch at release. Review: upheld. Rows: R12-GCP-10012.
- **33.148** Apply protected dev tfvars patch declaring fabric broker or ledgerd. Yes: one dev tfvars patch declares both event_fabric_broker (decision 10) and ledgerd with trust_zones["ledger"] (decision 47). Ceiling: $3,275/month dev (brokers $570 + Spanner $2,705), plus the ledger machine. Protected patch at release. Review: upheld. Rows: R12-GCP-10060.
- **33.149** Dispatch infra.yml plan for dev. The plan is a release step: the owner's deploy dispatches infra.yml plan for dev after billing resumes, and the plan output is recorded in the row. Nothing is dispatched by the orchestrator. Review: no review needed. Rows: R12-GCP-10060.
- **33.150** Choose design for naming connectivity-test sources. Sources are identified by a reserved internal probe IP address plus its network, not by instance name: one google_compute_address per path in the node subnet and the API's egress subnet. Review: no review needed. Rows: R12-GCP-10060.
- **33.151** Supply certificate_authority.organization. Accept ADR 0045: region_allocation = "1000000" for newyork-1. certificate_authority.organization = "Algorik" (delegated; taken from the project naming, algorik-qip-dev, and the algorik.ai zone). Protected patch at release. Review: upheld. Rows: R12-GCP-7002.
- **33.152** Rule 11 h fast-brain headroom meets readiness item 1. No. Eleven hours of headroom before a kill is a leak, not a bound. Item 1 is met only by a soak run showing resident memory plateaus. Review: upheld. Rows: R12-GCP-7005.
- **33.153** Apply prod tfvars patch declaring execution regions. Accept an ADR that amends ADR 0035 and does not supersede it. Prod (plan-only, refused by both workflows) declares three shadow, simulated nodes with execution_nodes_enabled=false: us-east4 newyork-1, europe-west2 london-1 and asia-northeast1 tokyo-1, marked as a delegated choice. ADR 0035 continues to govern every applied environment (one node, shadow). The regions are re-chosen from the dev node's measured venue RTT, market-data RTT and residency before any node outside us-east4 is enabled. The deploy brief notes $900/month if ever applied. Ceiling: $900/month if ever applied (3 x $300, deploy brief upper bound). Protected patch at release. Review: revised by the reviewer. Rows: R12-GCP-8035.
- **33.154** Rule OpenObserve plus ADR 0121 meets collector clause. Yes, per region: the regional collector is the Ops Agent Prometheus receiver on each node, pushing through ADR 0121's push to the one OpenObserve, and an acceptance test requires each declared execution region to render it. Review: no review needed. Rows: R12-GCP-8036.
- **33.155** Accept ADR amending ADR 0118 (engineering and security planes). Accept: the folder holds an engineering project and a security project beside the per-environment projects; signing/attestation, KMS signing keys and private pools sit in them. Protected patch at release. Review: upheld. Rows: R12-GCP-8051.
- **33.156** Amend ADR 0113 section 4. Amend: signing/attestation and private pools may sit in the engineering project; the environment projects keep their own ledger and data. Protected patch at release. Review: upheld. Rows: R12-GCP-8051.
- **33.157** Provide owner-held organisation. The owner's own Google Cloud organisation, created from a free Cloud Identity on the owned domain algorik.ai, is a release step before the seed apply. Nothing else is needed. Review: no review needed. Rows: R12-GCP-8051.
- **33.158** Choose which object is the risk envelope. Option 2: the capital envelope from CentralPlane::issue, produced through a new operator-authenticated grant route in qip-api (paper only, dual approval already enforced by issue), built as its own row with security review. qip-api min_instances is raised to 1 so the envelope half is warm. Ceiling: $130/month (one Cloud Run service floor; deploy brief $380-385 for three brains). Protected patch at release. Review: upheld. Rows: R12-GCP-8106.
- **33.159** Rule non-portal outbound clients in breaker clause scope. Yes, in scope: huggingface, bigquery and market-ingestion transport clients get a per-upstream circuit breaker with a timeout. The mTLS substitute (ADR 0112 Amendment 1) stays as the register has it. Review: no review needed. Rows: R12-GCP-8119.
- **33.160** Run drift.yml against applied dev. A post-deploy check: after the dev apply the owner's release dispatches drift.yml for dev and records no drift. Review: no review needed. Rows: R12-GCP-9086.
- **33.161** Apply infra.yml destroy-window patch. Yes: apply the patch to .github/workflows/infra.yml in the release step. Protected patch at release. Review: upheld. Rows: R12-GCP-9120.
- **33.162** Rule infra.yml Terraform-root rows count under decision 29. Yes: a row reached only through the Terraform root that infra.yml applies counts as reached from a shipped root, with the plan and post-apply check recorded. Review: no review needed. Rows: R12-GOV-10005.
- **33.163** Choose how asset_changes sink becomes readable. Declare the subscription with figures, all delegated: topic message retention 7 days, subscription message_retention_duration 7 days, retain_acked_messages false, no expiry. Grant roles/pubsub.subscriber on that one subscription only, to one named security-reader principal, with no topic-level or project-level grant. The protected patch admits exactly that subscription and that IAM member into blueprint_arch's ALLOWED_PUBSUB_RESOURCES. Ceiling (Pub/Sub retention storage) to be priced in the deploy brief. No hand-created subscription. Protected patch at release. Review: revised by the reviewer. Rows: R12-GOV-10005.
- **33.164** Approve extracting eligibility register. Yes: new workspace crate qip-eligibility with no qip-ai in its closure; qip-compliance and qip-edge-node depend on it; QIP_ELIGIBILITY_PATH set by the execution-node template and the Dockerfile. Review: upheld. Rows: R12-GOV-6118.
- **33.165** Rule non-price anchor for arbitrage opening leg. Refuse opening legs found from price alone, as ruled, and invent no anchor. Of the 17 tests, those whose property is the opening leg's admission are re-pointed to assert the ruled refusal by its delimited reason. Tests whose property lies downstream (later legs, balancing, settlement) keep their original assertions, driven by a fixture whose opening leg carries an anchor that does exist. A downstream property that cannot be reached is reported by name as lost coverage, not silently re-pointed. Each changed test is mutation-verified and none is deleted or ignored. Review: revised by the reviewer. Rows: R12-GOV-6127.
- **33.166** Narrow decision 35 so planner roles lose merge rights. Yes: planner roles, chief-orchestrator included, lose merge rights. Merging belongs to a separate integrator role that merges only after required checks and an independent reviewer approval. Protected patch at release. Review: upheld. Rows: R12-GOV-9067.
- **33.167** Issue role-scoped agent credentials without merge. Yes: the owner creates role-scoped GitHub App credentials with no merge permission for planner roles, plus one integrator credential, as release steps. Review: upheld. Rows: R12-GOV-9067.
- **33.168** Apply patch l5-edge-GOV-9075. Yes: apply docs/blueprint/lanes/l5-edge-GOV-9075.patch in the release step, then node --test scripts/agent-guard.test.mjs; two readers regrade. Protected patch at release. Review: upheld. Rows: R12-GOV-9075.
- **33.169** Decide store for deployed qip-ledgerd. Spanner Enterprise Plus, nam3, leader us-east4, one instance shared by the ledger database and the fabric lease/log database. Accept ADR 0720 decisions 2 and 3 with floor = ceiling = 1000 processing units, the module's validated minimum. The hard stop is the 1000-PU cap. The dollar figure ($2,705/month at the billed plan's first-listed multi-region Enterprise Plus rate) is re-priced for nam3 in the deploy brief before deploy. Spanner is listed in the brief as its own tranche, the ledger component, and is not folded silently into the base dev tranche. PITR stays 7 days. Dev only: test, stage and prod stay false. Any further database on the instance (Graph, P2/P3 RF>1) waits on a measured close-peak headroom check. Ceiling: $2,705/month hard stop. Protected patch at release. Review: revised by the reviewer. Rows: R12-ARCH-7135, R12-CAPITAL-1099, R12-CAPITAL-4087, R12-CONTRACT-7089, R12-COVERAGE-7184, R12-GCP-8105, R12-LEDGER-10179, R12-LEDGER-5011, R12-LEDGER-5013, R12-LEDGER-5018, R12-MESH-5066, R12-OBS-9162, R12-REFLEX-5047.
- **33.170** Apply enable_spanner tfvars patch. Yes: dev only, in the release patch set of decision 47; the plan with enable_spanner=true is read before any apply. Ceiling: $2,705/month. Protected patch at release. Review: upheld. Rows: R12-LEDGER-10041, R12-LEDGER-10163, R12-LEDGER-7009, R12-LEDGER-8007, R12-LEDGER-8132, R12-LEDGER-8137, R12-LEDGER-8140.
- **33.171** Amend ADR 0130 decision 5. Amend ADR 0130 decision 5 to admit a cell fill as a second source of inventory update, with three conditions. It posts only through ADR 0123's operation path, the same single writer seam plane_apply uses, with no second writer of the inventory subledger. It is idempotent, keyed on the fill's id, so a redelivered fill posts once. It applies only to instruments that carry inventory; a fill on any other instrument posts none. All three are proven by mutation-verified tests. Protected patch at release. Review: revised by the reviewer. Rows: R12-LEDGER-1197.
- **33.172** Rule composition root may fund user mandate. No. No shipped composition root calls Platform::fund_user; api_boundary.rs section 40.9 guard stays. Review: upheld. Rows: R12-LEDGER-5021.
- **33.173** Approve Spanner backup retention and cost. Declare a google_spanner_backup_schedule behind a variable, off by default. Use daily incremental backups (incremental_backup_spec; the instance is Enterprise Plus) of the positions database, retained 7 days, alongside the existing 7-day PITR. The ceiling is priced in the deploy brief. The ADR 0684 amendment goes in the protected patch. Ceiling: ceiling to be priced in the deploy brief. Protected patch at release. Review: revised by the reviewer. Rows: R12-LEDGER-8140.
- **33.174** Supersede ADR 0035: second region and execution node. Accept a new ADR (number claimed first in docs/adr/README.md after 0748, index re-read just before claiming) that supersedes ADR 0035 in part for ONE additional shadow-mode, paper-only, QIP_VENUE_FEED=simulated node in dev, placed in a US region (us-central1, delegated) so no fabric or journal data leaves the United States without the residency review ADR 0393 d4 requires. The second node's tfvars entry is written but stays disabled until newyork-1 has run and a shadow-period finding is committed (ADR 0035 'What would make this wrong': no second node before the first has taught anything). No tranche B (asia-northeast1). No standby Cloud Run set in the second region. No node may move region by tfvars without a new record. The NCC hub and spokes land in this ADR only with a named monthly cost from a cited price, as ADR 0710 d2 and ADR 0711 d1-d3 require. If no cited price exists, the hub stays unapplied and the three NCC rows stay waiting; 'to be priced in the deploy brief' does not satisfy either ADR. Every spoke carries an include or exclude range, and a validation refuses a filterless spoke (ADR 0711 d5). The fronting address and the qip-fabricd mirror are off by default, and each is priced. The gcp_placement.rs guard moves only in the release patch. Prod stays {}. shadow_mode stays true and create_egress_nat stays false. execution_nodes_enabled stays false until the owner deploys. region_allocation is set at the most restrictive positive value, and that value is marked delegated. Ceiling: Per added node about USD 255-300 (deploy-brief-2026-11-29 estimate, us-east4; non-US uplift 10-13% per same brief) plus fronting forwarding rule; mirror broker USD 155-190 (brief estimate); standby Cloud Run near zero at min-instances 0; NCC hub and inter-region data transfer: ceiling to be priced in the deploy brief. Tranche A (one extra node, mirror, fronting) is roughly USD 410-490 per month on those estimates; tranche B adds one node. All off by default, spent only when the owner deploys.. Protected patch at release. Review: revised by the reviewer. Rows: R12-ARCH-1070, R12-ARCH-1191, R12-CONTRACT-7092, R12-COVERAGE-7158, R12-COVERAGE-7192, R12-FABRIC-10027, R12-FABRIC-7046, R12-FABRIC-8083, R12-FABRIC-8093, R12-FABRIC-8099, R12-GCP-10009, R12-GCP-8035, R12-GCP-8036, R12-GCP-8051, R12-GCP-8053, R12-GCP-8056, R12-GCP-8057, R12-GCP-8058, R12-MESH-10075, R12-MESH-10113, R12-MESH-10166, R12-MESH-1018, R12-MESH-1072, R12-MESH-1073, R12-MESH-1074, R12-MESH-1075, R12-MESH-1166, R12-MESH-1167, R12-MESH-1190, R12-MESH-5042, R12-MESH-5052, R12-MESH-5065, R12-MESH-5069, R12-MESH-8003, R12-OBS-9148, R12-OBS-9160, R12-REFLEX-1196, R12-REFLEX-8063, R12-REFLEX-9180, R12-RES-10151, R12-RES-7095, R12-RES-7114, R12-RES-8039, R12-RES-9171.
- **33.175** Supply committed ArbitragePolicy. Commit one dev ArbitragePolicy as data under data/: simulated-only venues already listed in the paper seed, one triangle from the committed universe, and one minimum lot per non-funding instrument. Mount it the way universe.json is mounted. Set each cost figure no lower than what a record supports. taker_cost is not below the simulated exchange's own declared fee for that venue (qip-brokers exchange.rs declared fee_bps). tax_duty, logistics and settlement_risk fractions follow the 2026-10-31 provisional ruling on R12-MESH-5056: the most restrictive value, the highest in the cell's validated range [0,1), until measured costs are stated. fill_probability is no higher than 0.50. borrow_rate_annual is 0.10. Mark every figure delegated. Rows whose evidence needs a cycle that clears costs keep waiting on stated measured costs. They are not moved to ready to release on this policy. Protected patch at release. Review: revised by the reviewer. Rows: R12-MESH-10113, R12-MESH-1167, R12-MESH-5042, R12-MESH-5053, R12-MESH-5055, R12-MESH-5056, R12-MESH-5057, R12-MESH-5066.
- **33.176** Ship ArbitragePolicy path to edge node. Set QIP_ARBITRAGE_POLICY_PATH on qip-api (the centre), not on the node. The node gets the whitelist only as the centre's signed PolicyPayload slot, so the centre keeps sole authority over what may be priced and may only lower a stated fill probability. The centre-to-node carriage is the control fabric (qip-fabricd) in the deploy tranche that adds the broker; no node-local policy reader is added. Protected patch at release. Review: upheld. Rows: R12-MESH-10113, R12-MESH-1167, R12-MESH-5042, R12-MESH-5053, R12-MESH-5055, R12-MESH-5057, R12-QUANT-4033.
- **33.177** Admit quinn under ADR 0109. Do not admit quinn now. ADR 0112 section 4 and its later decision 3 stand: quinn is admitted by its own ADR 0109 allow-list record only after a committed cross-region TCP+TLS against QUIC measurement on two deployed regional nodes shows a cost (an epoch past EPOCH_TTL, or peer state past EDGE_FRESHNESS, lost under TCP+TLS and not under QUIC). Rows R12-MESH-8003, R12-MESH-10075, R12-FABRIC-7046 and R12-FABRIC-8083 keep their mTLS halves as built and stay waiting on that post-deploy measurement. They are not ready to release. Protected patch at release. Review: revised by the reviewer. Rows: R12-MESH-10075, R12-MESH-8003.
- **33.178** Accept ADR 0689. Accept ADR 0689 in part: item 1 (R12-REFLEX-7061) and item 4 (R12-MESH-5062) only; items 2 and 3 stay Proposed. Item 1: a cell refuses new exposure at exactly valid_for with no grace, keeps withdrawals and fill confirmation; the telemetry.rs test is rewritten to assert the stricter behaviour (orphaned cell at t=500 on a t=100, valid_for 300 payload refuses new exposure) and the narrowing-to-floor test keeps asserting narrowing inside the window. Item 4: a bounded, wait-free read port from the cell to the wire thread publishing the RegionTable remaining capital snapshot; LegAuthority::max_size is min(grant, snapshot); a stale or absent snapshot reads as zero (fail closed); the decision loop never waits on it (ADR 0116, ReflexPort rule, MESH-013 guard untouched). Protected patch at release. Review: upheld. Rows: R12-MESH-5062, R12-REFLEX-7061.
- **33.179** Accept ADR 0681. Accept ADR 0681 as written: the cell charges the higher of the stated and the measured rate, refuses a measured rate of 1 or more, and leaves the stated figure on a negative rate. When wiring with_measured_borrow into the desk refresh, charge each conversion the highest measured rate among its legs' instruments, and do not pick the quote-side holding alone. The path-wide 5% carry stays a separate stated constant. It is NOT written into the committed policy as borrow_rate_annual. The policy's stated borrow_rate_annual stays at 0.10 (decision 2). ADR 0681 status line goes in the release patch. Protected patch at release. Review: revised by the reviewer. Rows: R12-MESH-5055.
- **33.180** Name jurisdictional source for tax and duty estimate. Do not cite the paper-eligibility register as a tax or duty source. It records operating eligibility and states nothing about tax or duty. The tax/duty half of R12-MESH-5056 stays unmet until a jurisdictional source is supplied, which only an outside data provider can give. Meanwhile the committed policy states tax_duty_fraction at the 2026-10-31 provisional ruling's most restrictive value, the highest in the validated range. The requirement text is not reworded. Review: revised by the reviewer. Rows: R12-MESH-5056.
- **33.181** Fund Vertex AI training. Do not fund Vertex AI training now. ADR 0716 decision 3 stands: a funding ADR needs a measured need and a monthly ceiling. 'Spot placement and quota refusal have no production caller' is a coverage gap, and ADR 0716 lists it as the accepted cost of not funding. Record the measurement that would justify funding: deep-brain fit wall time or CPU saturation on the deployed dev deep brain, which ADR 0122 decision 4 also requires before accelerators. Keep enable_vertex_ai = false and QIP_DEEPBRAIN_TRAINER on LocalTrainer. R12-FINOPS-9188 and R12-MODEL-10064 stay waiting on that post-deploy measurement. Any later funding ADR names a hard cap enforced by QueueQuotas and job limits, and a budget alert alone does not count. Ceiling: USD 300 per month (delegated: at most USD 10 per day), inside ADR 0102's USD 25/day = USD 750/month outer ceiling; enforced by a budget alert and QueueQuotas; off by default. Protected patch at release. Review: revised by the reviewer. Rows: R12-FINOPS-10139, R12-FINOPS-9188, R12-MODEL-10064, R12-MODEL-1082, R12-MODEL-9002.
- **33.182** Apply model-pack upload step patch. Fold the existing protected patch docs/blueprint/lanes/wave1204-B20-R12-MODEL-10084-protected.patch into the release step, applied by a person. It adds the upload step to .github/workflows/model-pack-publish.yml (after the two-person sign and verify) and the model_pack_upload.rs acceptance suite. Apply it after the l6-sec-9068 credential-workflow patch it was written against, and re-run model_pack_upload and the registry module tests after applying. Do not touch .github/workflows/deploy.yml for this row. The row also stays dependent on R12-CICD-10046 (PARTIAL, deployment evidence). Protected patch at release. Review: revised by the reviewer. Rows: R12-MODEL-10084.
- **33.183** Rule ADR 0122 lockfile needs own ADR 0109 admission. Yes. The research lane's hash-pinned lockfile needs its own ADR 0109 admission: each package is a committed allow-list line naming the admitting ADR, exact version and hash, with the transitive closure, kept in a lane-local allow-list checked by an equivalent of check-dependencies.sh. The ADR admits only the packages the first lane model needs. Output stays a signed model pack only (ADR 0122, 0131, 0721). Vertex custom jobs run it only if the Vertex ADR above is deployed. Protected patch at release. Review: upheld. Rows: R12-MODEL-1082.
- **33.184** Register StrategyFoundry candidates at desk broker venue. StrategyFoundry registers its candidates at the venue the deep brain's composed desk broker fills at, read from the broker and not from the XSIM literal. A promoted foundry strategy is granted capital there only through the existing grant path, and only if data/datasets/paper-eligibility.json ALREADY lists that venue by name under the paper jurisdiction. If it does not, the promotion is refused (fail closed). The orchestrator adds no seed record. Extending the register stays the ADR 0155 section 24 owner-approval act it is. A live-class venue is never accepted. Cell-report deltas stay waiting on a deployed node. Protected patch at release. Review: revised by the reviewer. Rows: R12-MODEL-1198.
- **33.185** Rule meaning of 'thousands' in R12-MODEL-3089. Record the reading as decision 33.x: 'thousands' is met by the tournament's proven capacity to admit and score thousands of independent forecasters on one question (MAX_FORECASTERS 4096, a_thousand_forecasters_forecast_one_question_and_each_is_scored). The live population on a question is the cards that answer it and is never padded (ADR 0390 d3 and d5, ADR 0149 d12). Leave the requirement text in requirements.md unchanged. Close the row only on its stated inspection check, 'Registry holds many independent forecasters for one question', evidenced by that capacity test, with the reading cited. Review: revised by the reviewer. Rows: R12-MODEL-3089.
- **33.186** Offer regime-selected ensemble card for promotion. Yes, in the proposed order. First build an in-tree served ensemble form (member artifacts plus shares, no hot form). Until it exists the card stays unpromoted and keeps saying so. Then offer it through the gates its producer kind faces: the skill bar, decision 7's tolerance, the verifier society and, once the ADR amending ADR 0436 below is built, the simulation trial. Only once promoted is it an ADR 0390 entrant, with interval and regime journaled. Review: upheld. Rows: R12-MODEL-4006.
- **33.187** Accept ADR amending ADR 0436 / extending ADR 0648. Accept the new ADR: SelfFitted cards also require MIN_TRIAL_ROUNDS simulation rounds, each citing a twin-priced candidate-shadow record, and ADR 0648's require_promotable extends to every card. Protected patch at release. Review: upheld. Rows: R12-MODEL-4022.
- **33.188** Rule ModelPack.calibration figure. ModelPack.calibration = min(1 - alpha, realised coverage of the card's conformal interval on rows NOT used to calibrate it, that is rows after the calibration tail or the card's recorded shadow/trial rows). If no such out-of-calibration rows exist, the pack draft is refused: not defaulted, not clamped, and not computed from the calibration rows. A card with no conformal interval gets no pack draft. Review: revised by the reviewer. Rows: R12-MODEL-4023.
- **33.189** Rule which record supplies ModelPack allowed universes. The card's own instrument set, which ADR 0390 d3 already fixes (a card answers only its own instrument's question), is carried into ModelPromotion as a new additive field at promotion time and read from there; a promotion with an empty set is refused. The field is additive so no existing digest moves (ADR 0149). Review: upheld. Rows: R12-MODEL-4023.
- **33.190** Dispatch model-pack-publish with second approver. Yes, as a release step. The workflow is dispatched by a person with the ADR 0110 second approver after the signing tranche (artefact_signing) is applied. The orchestrator never dispatches it. Protected patch at release. Review: upheld. Rows: R12-MODEL-9009.
- **33.191** Provide strategy plan with inline model. Commit one paper-only strategy plan carrying one inline model that the published pack names. The plan is single-instrument, minimum size, simulated venue only (shadow mode). Add the negative test: the same model with one coefficient altered is refused at Cell::deploy with 'does not name it'. This is the same plan file as the edge-declaring strategy (R12-RISK-5044). Protected patch at release. Review: upheld. Rows: R12-MODEL-9009.
- **33.192** Deploy execution node newyork-1. Accept the design: one execution node, shadow mode, c4-highcpu-8, in the first tranche. Off by default (execution_nodes_enabled = false stays until the owner dispatches). The deployment itself is the owner's held decision. Ceiling: $300/month (upper end of deploy-brief-2026-11-29 estimate). Protected patch at release. Review: upheld. Rows: R12-ARCH-9014, R12-COVERAGE-7149, R12-FINOPS-8040, R12-OBS-1172, R12-OBS-9155.
- **33.193** Accept and fund OTLP collector. OpenObserve is the OTLP collector design, off by default. QIP_OPENOBSERVE_URL stays unset until all four conditions hold. 1: the OpenObserve image is attested by vendor.yml at a pinned digest. 2: the egress bootstrap (infrastructure/egress/envoy.yaml) has a listener for it. 3: the ADR 0033 IAP door is built. 4: the authorization credential file is mounted. The ceiling is a hard $130/month cap, marked delegated. It is not a cited OpenObserve price and is to be priced in the deploy brief. Ceiling: $130/month (upper bound of the brief's workload-metrics row, an estimate; to be priced exactly in the deploy brief). Protected patch at release. Review: revised by the reviewer. Rows: R12-OBS-10089, R12-OBS-7115.
- **33.194** Deploy qip-api and a reporting cell. Accept as part of the base tranche plus the node: qip-api on Cloud Run with QIP_MESH_CELLS naming newyork-1, and the node reporting to it. Kargo is resumed (ADR 0093) as a release step. The deployment is the owner's held decision. Ceiling: $730/month base services plus $300/month node (deploy-brief-2026-11-29), not additional to those decisions. Protected patch at release. Review: upheld. Rows: R12-OBS-1172.
- **33.195** Accept ADR amending ADR 0156 decision 4 (QIP_OPENOBSERVE_URL). Accept an amendment that keeps the URL unset by default. A non-empty URL is admitted only when all of these hold: the collector image is attested, an egress listener exists, the ADR 0033 IAP door is built, and the credential file is mounted. The composition root refuses the URL if any one is missing. The manifest_wiring change goes in the protected patch. It keeps the unset assertion for every environment whose tfvars do not declare all four. Protected patch at release. Review: revised by the reviewer. Rows: R12-OBS-7017.
- **33.196** Accept priced OpenObserve ingestion. Accept at the same ceiling as the collector decision. Ingestion is bounded by the existing retention bound; no new ingestion vendor. Ceiling: $130/month shared with the OTLP collector decision (not additive). Protected patch at release. Review: upheld. Rows: R12-OBS-7017.
- **33.197** Approve ADR 0033 IAP posture. Approve. OpenObserve sits behind IAP before QIP_OPENOBSERVE_URL is set. The owner-held authorization credential is generated in the owner's own project at deploy time in Secret Manager and mounted as a file via the CSI driver, never as an environment variable. Ceiling: ceiling to be priced in the deploy brief (one HTTPS load balancer plus IAP; no price is cited in the tree). Protected patch at release. Review: upheld. Rows: R12-OBS-7017.
- **33.198** Choose wallet statement or mesh for objective. Serve the mesh. qip-api gets QIP_MESH_CELLS and evaluates the reconciliation objective where the counter is recorded. The wallet statement path stays unmounted. Protected patch at release. Review: upheld. Rows: R12-OBS-7127.
- **33.199** Rule first decisions_proposed for R12-OBS-7127. Adopt as written: a wallet delta inside its tolerance counts clean and carries the evaluated tolerance; a halt, a refused record and a journal error count as a break. The tolerance is the existing one and is not changed. Review: no review needed. Rows: R12-OBS-7127.
- **33.200** Rule second decisions_proposed for R12-OBS-7127. Adopt as written: the section 49.1 ledger objective is fed by cell reports, not the wallet, and the agreement test runs on cell reports. A wallet halt appearing among the deep brain's missed objectives is accepted. Review: no review needed. Rows: R12-OBS-7127.
- **33.201** Accept ADR 0683. Accept. ADR 0683 records that the runbook-set digest check is the Binary Authorization attested image's signature. Protected patch at release. Review: upheld. Rows: R12-OBS-9074.
- **33.202** Deploy attested image. Folded into the release step. The attested image comes from the owner's deploy.yml run. The orchestrator deploys nothing. Review: no review needed. Rows: R12-OBS-9074.
- **33.203** Set strategy_plan_path in dev tfvars. Yes, in the node patch, pointing at the committed paper strategy plan. Shadow mode stays a literal. Decision 37 of 2026-10-31 said it moves with the node's funding, and the funding is the release step. Protected patch at release. Review: upheld. Rows: R12-OBS-9152.
- **33.204** Deploy qip-api and set dev Stage releaseStandingURL. Accept as a release step. The deployed qip-api address is written into the dev Kargo Stage releaseStandingURL after deploy. No address is invented. Ceiling: inside the base tranche, $730/month (deploy-brief-2026-11-29). Protected patch at release. Review: upheld. Rows: R12-OBS-9156.
- **33.205** Name source and owner of qip-release-standing Secret. Source: a Secret Manager secret created at deploy time in the owner's project by the deploy identity. Owner: the deploy service account (Workload Identity Federation). Delivery: a mounted file, never an environment variable. Review: upheld. Rows: R12-OBS-9156.
- **33.206** Provide centre link for capital grant and region allocation. The centre link is qip-api's mesh (QIP_MESH_CELLS) delivering the paper grant. region_allocation = "1000000" as ADR 0045 sets, accepted. No larger figure. Protected patch at release. Review: upheld. Rows: R12-OBS-9159.
- **33.207** Choose licensed market source for simulated venue. No licensed source. Use the platform's own simulated depth, generated in-tree, so the simulated venue publishes counted depth messages. No external tape and no vendor. Review: no review needed. Rows: R12-OBS-9159.
- **33.208** Rule partition under-replication measurement. The objective reads truly unmeasured on committed configuration and says so. This decision funds no managed log and no followers. A catch-up-gap reading replaces the unmeasured arm only after a managed log is accepted by its own ADR with a measured need, at a ceiling not below Spanner's $8,140/month upper bound. The objective text and RF amendments are not weakened. Ceiling: $2,705/month managed-log floor, shared with the Spanner log decision and not additive (ADR 0720 line 76; deploy-brief-2026-11-29). Review: revised by the reviewer. Rows: R12-OBS-9160.
- **33.209** Set targets for calibration-drift and quantum-classical-delta. Calibration drift: 0.99 of weekly checks within tolerance (stricter than the borrowed 0.95). Quantum-classical delta: every harvested quantum result must carry its classical baseline (ratio 1.00) and the delta is reported, not required to be positive. Both are delegated figures. Review: upheld. Rows: R12-OBS-9164.
- **33.210** Rule source of quantum/classical delta. Option two: a benchmark lane that records the delta outside the production solve, on a fixed committed instance set, against the simulated provider. The decision core is not changed. Until it runs, the objective reads its true unmeasured value, which a test asserts. Review: no review needed. Rows: R12-OBS-9164.
- **33.211** Accept ADR 0236. Accept. Delivery objectives are recorded by the workflow step that produces each fact. The body is written as Proposed, then accepted by recording this decision. Protected patch at release. Review: upheld. Rows: R12-OBS-9165.
- **33.212** Apply workflow recording-steps patch. Approved only once the patch is written to docs/blueprint/lanes and an independent reader confirms it adds recording steps only: no gate, condition, permission or secret changes in ci.yml, deploy.yml or drift.yml. Until then the rows that depend on it stay in BUILD. Protected patch at release. Review: revised by the reviewer. Rows: R12-OBS-9165.
- **33.213** Admit GPU/TPU router arm and fund Vertex accelerator. Declined for now. No router arm is added and no ADR amends ADR 0122 d4 or supersedes ADR 0706. After the paper deploy, the row reopens only through an ADR that cites a measured accelerator consumer and a monthly ceiling. Ceiling: ceiling to be priced in the deploy brief; runtime budget literal stays 0 until then. Protected patch at release. Review: revised by the reviewer. Rows: R12-MODEL-7007, R12-QUANT-10066, R12-QUANT-10095, R12-QUANT-1013, R12-QUANT-10173, R12-QUANT-10190, R12-QUANT-10208, R12-QUANT-9041, R12-QUANT-9043, R12-QUANT-9044.
- **33.214** Admit TPU dependency record. No dependency is admitted. JAX is admitted only by the ADR that cites a measured accelerator consumer, which is the reopening condition above. Protected patch at release. Review: revised by the reviewer. Rows: R12-QUANT-10066, R12-QUANT-10173.
- **33.215** Accept ADR for Spot queue-scaled job pool. Accept as a design with the pool scaled to zero by default (max instances literal 0). It scales only after a recorded measured solver/simulation queue depth. Spot only, interruptible jobs only. Ceiling: ceiling to be priced in the deploy brief; max instances 0 until the measurement is recorded. Protected patch at release. Review: upheld. Rows: R12-QUANT-10067.
- **33.216** Accept ADR amending ADR 0150 A6. A6 is not amended now. The restrictive ArbitragePolicy (one simulated-venue pair, existing 25 bp margin, smallest notional) may ship in the node patch. After the node deploys, a builder records the ADR 0704 d3 figure from the node's journal. Only if that figure lies in (22, 24] does an ADR amend A6 and the parked QUBO land. The row is not ready to release. Protected patch at release. Review: revised by the reviewer. Rows: R12-QUANT-4033.
- **33.217** Admit evidence-graph clustering family. Admit a classical CandidateGrouping family with its classical baseline. The quantum arm stays refused, because the 4,096-claim provenance graph is above MAX_QUBITS 24 and A2 never admits it. No wider qubit ceiling is bought. Protected patch at release. Review: upheld. Rows: R12-QUANT-4039.
- **33.218** Rule refusing quantum citations meets R12-QUANT-4044. Yes. A refusal on every insertion path, keyed on the producer's contract prefix (SolverResult::evidence_id), meets the constraint while ADR 0150 A1 keeps the producer unbuilt. The three small code gaps are built and mutation-verified. Review: no review needed. Rows: R12-QUANT-4044.
- **33.219** Admit IBM QPU hardware (O06). Off-by-default design as stated: no hosted admission until a credential file is mounted, $0 paid usage, egress via the proxy only. The row is classed EXTERNAL because the IBM account, API credential and terms come from an outside party. Ceiling: $0/month (free-tier usage only; any paid plan needs a new record, and no price is cited in the tree). Protected patch at release. Review: revised by the reviewer. Rows: R12-QUANT-4046.
- **33.220** Rule on Mandate.maximum_holdings. Mandate.maximum_holdings stays None on the default mandate. No cardinality cap is set to make a QUBO formulation reachable. The row stays open until the owner sets the risk setting or rewords the requirement. Review: revised by the reviewer. Rows: R12-QUANT-4050.
- **33.221** Rule whether 24 stressed worlds count as states. No. The stage evaluates every world and selects among none, so 24 worlds are not states selected among. The scenario family stays declined (n = 0 on the shipped cycle). Review: no review needed. Rows: R12-QUANT-4060.
- **33.222** Admit second task class under ADR 0150. Accept. The second task class is the discrete (cardinality-constrained) portfolio selection that the maximum_holdings decision makes the cycle generate. It is not a new quantum family. RoutingLearning is keyed on (Substrate, TaskClass, size). Review: no review needed. Rows: R12-QUANT-9041.
- **33.223** Accept ComputeRouter Tpu dependency-direction amendment. Accept. The router defines an accelerator port in its own crate. The implementation that does I/O lives in the composition root. No service depends on a runtime or app crate. Review: no review needed. Rows: R12-QUANT-9044.
- **33.224** Admit JAX/PyTorch stack. Neither JAX nor PyTorch is admitted now. Each is admitted only by the ADR that cites a measured accelerator consumer after the paper deploy. Protected patch at release. Review: revised by the reviewer. Rows: R12-QUANT-9044.
- **33.225** Apply model-pack-publish.yml patch (t5-04, decision 17). Yes, folded into the release step: docs/blueprint/lanes/t5-04-R12-REASON-7203.patch. A person applies it and runs node --test scripts/agent-guard.test.mjs. Protected patch at release. Review: upheld. Rows: R12-REASON-10099, R12-REASON-7203, R12-SEC-9068.
- **33.226** CommoditiesAnalyst supply-chain read before curve return. Do not move the read in a way that marks SupplyChain covered by label presence. supply_chain_exposure is stated only when a Logistics or Weather claim or a supplier link was actually read. Otherwise the arm is named in missing_inputs and SupplyChain stays uncovered. A default-cycle test asserts uncovered. Review: upheld. Rows: R12-REASON-3016.
- **33.227** Accept ADR funding dedicated symbolic compute. Accept as a design that is off by default: one small Cloud Run service under ADR 0114 D4, scale to zero, enabled only if a recorded measurement shows the symbolic stage takes at least 50 percent of the deep brain's cycle wall time over seven days. Ceiling: $130/month (one Cloud Run service, derived from the brief's $380-385 for three brains). Review: upheld. Rows: R12-REASON-9005.
- **33.228** Accept ADR for cross-zone lease store. No new ADR is needed. ADR 0137 (Accepted 2026-10-18) already decides the lease store: a Cloud Storage object written under a generation precondition. Rows proceed on it. Ceiling: $6/month (upper end of the brief's Cloud Storage buckets row). Review: upheld. Rows: R12-REFLEX-10024, R12-RES-8038.
- **33.229** Admit mlockall under ADR 0082. Do not admit mlockall. unsafe stays forbidden. The 'memory-locked' clause is met by the owner's alternative reading: the node has no swap device, and a major-page-fault gauge is measured. If a page-fault tail shows in the replay, a new ADR is required. Review: upheld. Rows: R12-REFLEX-7003, R12-REFLEX-8065.
- **33.230** Accept ADR 0722 d1 sequence. Accept. Order: deploy the node, fund the managed log by its own accepted ADR, lease store under ADR 0137, then set standby_enabled. Each step is the owner's deploy. Protected patch at release. Review: upheld. Rows: R12-REFLEX-10024.
- **33.231** Cost and approve C4 fabric broker. Approve as a design: one C4 fabric broker in the first region, off by default. Ceiling: $190/month (upper end of the brief's estimate). Protected patch at release. Review: upheld. Rows: R12-REFLEX-10024.
- **33.232** Accept ADR 0721. Accept, narrowed: the execution-node identity gets read-only object access on the model-pack prefix of qip-deployments-<env> only, not the whole bucket. A bad signature is refused before any state change. Protected patch at release. Review: upheld. Rows: R12-REFLEX-10085.
- **33.233** Record belief prior as narrowing multiplier. Recorded. A belief prior may enter sizing only as a multiplier in (0, 1], which can only narrow. It applies only once ADR 0088's belief is built and Brier-scored. Until then the slot stays freshness-only. Review: upheld. Rows: R12-REFLEX-5030.
- **33.234** Accept ADR amending ADR 0207 d3. Accept. The amendment adds recording sites for Microstructure and missed-fill episodes (requoter drift and withdraw_expired). Episodes stay a bounded view read by nothing that decides. Protected patch at release. Review: upheld. Rows: R12-REFLEX-6012.
- **33.235** Rule REST adapter on shadow-mode node counts as direct venue sessions. No. A shadow-mode node holds no venue session and no credential, and a session-bearing node would lift the shadow fence. The clause stays unmet. Review: upheld. Rows: R12-REFLEX-8002.
- **33.236** Accept ADR naming cost of -lssd local-SSD shape. The ADR is written as Proposed: the -lssd variant only for node scratch, and every other shape still refused at plan. It is accepted only once it names the monthly cost from a cited price. Until then ADR 0211's refusal is unchanged. Ceiling: ceiling to be priced in the deploy brief. Protected patch at release. Review: revised by the reviewer. Rows: R12-REFLEX-8065.
- **33.237** Declare second node in protected tfvars. Accept, as a design: a record superseding ADR 0035 funds a second shadow-mode node in another zone, declared in protected dev tfvars in the release patch. Shadow mode stays a literal. Ceiling: $300/month (deploy-brief-2026-11-29 node estimate). Protected patch at release. Review: upheld. Rows: R12-REFLEX-9180.
- **33.238** Fund fenced standby execution node. Accept as a design: one fenced standby node in a second us-east4 zone, same shape as the primary, standby_enabled false by default. The owner enables it by deploy. Ceiling: $300/month per standby (node estimate, deploy-brief-2026-11-29). Protected patch at release. Review: upheld. Rows: R12-REFLEX-10024, R12-REFLEX-9117, R12-RES-10152, R12-RES-8038, R12-RES-9168, R12-WORLD-9023.
- **33.239** Lift StreamPolicy C8 refusal for P0/P1 mirror. No. The C8 refusal stays as it is. The policy refusal in qip-events policy.rs is not lifted for P0 or P1 streams. Review: upheld. Rows: R12-RES-7114, R12-RES-8039.
- **33.240** Accept ADR for automatic revert on refused gate. Accept, with these limits. On a refused SLO or replay gate, the release reverts only to the previous promoted digest, and only if that digest still passes the current Binary Authorization policy and the current vulnerability scan gate at revert time. If it fails either, the release halts, journals the refusal and pages; nothing is redeployed. Never in prod. Protected patch at release. Review: revised by the reviewer. Rows: R12-RES-10119.
- **33.241** Accept ADR 0237. Accept. While ai_platform_lost holds, REASON convenes no panel, forms no thesis and journals the hold. The body is written as Proposed first. Protected patch at release. Review: upheld. Rows: R12-RES-10130.
- **33.242** Enable gitops and workloads in stage tfvars. Accept as a protected patch folded into the release step. It is off until the owner dispatches a stage deployment. Prod is never in scope. Ceiling: $730/month (deploy-brief-2026-11-29 base services upper bound). Protected patch at release. Review: upheld. Rows: R12-RES-10148.
- **33.243** Fund a stage deployment. Accept the design at the dev baseline ceiling. Spent only when the owner dispatches. Ceiling: $730/month. Protected patch at release. Review: upheld. Rows: R12-RES-10148.
- **33.244** Deploy both regions and dispatch quarterly drill. Accept the design, off by default, with an ADR 0035 supersession record naming the second region. The ceiling is $8,630/month: node $300 + broker $190 + Spanner upper bound $8,140. The managed log is funded only by its own ADR with a measured need. The quarterly drill is dispatched by a person each time; no schedule is added to .github. Ceiling: $3,195/month for the second region. Protected patch at release. Review: revised by the reviewer. Rows: R12-RES-10151.
- **33.245** Allow TapeDriver-seeded simulated venue on local edge-node. No. TapeDriver is not wired to a local edge-node. Game-day drills run on the deployed node with the committed edge-declaring strategy, so a node places simulated orders only by the existing rule. Review: upheld. Rows: R12-RES-10154.
- **33.246** Apply infra.yml monthly test rebuild patch. No schedule is written now. The R12-RES-10158 closure needs a provisioned test project, a priced per-run and monthly cost, and an owner record allowing teardown to run unattended, in that order. Only then does a lane write the schedule patch. Until then the rebuild is a person's dispatch by name. Protected patch at release. Review: revised by the reviewer. Rows: R12-RES-10158.
- **33.247** Fund monthly test-environment rebuild. Ceiling to be priced in the deploy brief, with the up-from-empty residues included. The rebuild runs only as a person-dispatched act until the R12-RES-10158 conditions are met. Ceiling: $25/month. Protected patch at release. Review: revised by the reviewer. Rows: R12-RES-10158.
- **33.248** Accept documented reasons as meeting game-day clause. Only for the venue adapter, where ADR 0003 and docs/ops/game-days/README.md say the adapter is the simulated gateway with no external session to lose. No for qip-api, qip-fastbrain and qip-deepbrain, which need real scenarios and measured RTO and RPO. Review: upheld. Rows: R12-RES-10186.
- **33.249** Choose authenticated-operator source for reauthorisation. A qip-api route that reaches the agency journal so the existing OperatorIdentity authenticates the reauthorising operator. No fifth ADR 0110 artefact class and no new HSM key. Review: upheld. Rows: R12-RES-7109.
- **33.250** Decide storage/serving for deep brain incident records. Store in the existing hash-chained journal and operations outbox. Serve read-only from the deep brain health server behind Cloud Run IAM. No new store. Review: no review needed. Rows: R12-RES-9087.
- **33.251** Accept priced ADR for three brokers per region. Accept as a Proposed design, off by default. The ceiling per region is $8,520/month: the Spanner upper bound $8,140 plus two extra brokers at $190. It is accepted only by an ADR stating the measured need decision 5 requires. A second broker is allowed only beside the managed log. Ceiling: $3,085/month per region ($2,705 managed log plus two extra brokers at $190). Protected patch at release. Review: revised by the reviewer. Rows: R12-RES-9169.
- **33.252** Confirm bridge narrowing. Confirmed. There is no bridge axis or limit while ADR 0021 forbids transfers. A per-cycle bridge ExposureFinding says the exposure is unmeasured by construction. Review: upheld. Rows: R12-RISK-4097.
- **33.253** Accept ADR recording platform-credential expiry. Accept a new ADR (not 0247) recording a seconds-to-not_after gauge and a halt under source credential, completing ADR 0155 sections 14 and 15. Protected patch at release. Review: upheld. Rows: R12-RISK-4101.
- **33.254** Apply patch l1-risk-4101 image.yml. Approved only after l1-risk-4101-build-set-protected.patch is written and an independent reader confirms it only adds the build-set identity output to image.yml and changes no gate, permission or signing step. Until then the row stays in BUILD. Protected patch at release. Review: revised by the reviewer. Rows: R12-RISK-4101.
- **33.255** Accept ADR amending ADR 0146 decision 6. Accept. Three ConductGate checks are added: recorded confidence for overclaiming, a release-fingerprint comparison for channel compromise, and an externality finding. Each can only refuse. Protected patch at release. Review: upheld. Rows: R12-RISK-4103.
- **33.256** Forecast-weighted hedge worlds ruling. Refused. hedge.rs keeps equal-weight worlds. No forecast reorders hedge plans. Review: upheld. Rows: R12-RISK-4108.
- **33.257** Provide per-instrument daily volume figure. Derive it from the committed simulated venue's own depth, using the smallest figure of the instrument set. No vendor figure is used. It is marked delegated and written into the plan's instrument costs. A low volume gives a high impact cost, which is the restrictive direction. Review: upheld. Rows: R12-RISK-5044.
- **33.258** Commit a strategy that declares an edge. Yes, a paper-only strategy plan with synthetic labels and one instrument. It carries two rules: one whose declared edge clears cost plus the 25 bp margin, and one that does not and is refused under net_edge. The net_edge gate is unchanged. Review: upheld. Rows: R12-RISK-5044.
- **33.259** Apply artefact_signing KMS in dev. Yes. The dev KMS signing apply (artefact_signing) is part of the release step, after the kms-split and bundle-date patches land. After apply: commit the rendered artefact trust bundle, uncomment artefact_trust_bundle_file in protected dev tfvars, run the real-key check under kms, regrade. Nothing is applied by the agent. Ceiling: USD 15/month (the four HSM signing keys at USD 10-11 per owner-decisions-2026-11-29.md :410, plus one attestor HSM key version; the extra headroom is delegated). Protected patch at release. Review: upheld. Rows: R12-MODEL-9009, R12-REASON-10099, R12-REASON-7203, R12-SEC-7014, R12-SEC-9109, R12-SEC-9127, R12-SEC-9137.
- **33.260** Apply patch l6-sec-10053-kms-split. Yes, as ruled in decision 14 (not the row-notes patch): signing_key_protection_level HSM; cmek_protection_level SOFTWARE in dev and test only; new HSM attestor key beside the retained dev SOFTWARE attestor key; tftest refuses any SOFTWARE signing key outside dev. Applied in the release step. Ceiling: Within the USD 15/month HSM ceiling set under decision 1. Protected patch at release. Review: upheld. Rows: R12-SEC-10053, R12-SEC-9109, R12-SEC-9127, R12-SEC-9137.
- **33.261** Fund HSM keys. Accept the HSM signing keys as a design with a stated ceiling. The keys exist only when the owner deploys. Cheapest meeting the clause: one HSM key version per signer (four keys) plus one attestor key; no extra versions or rotations beyond the committed schedule. Ceiling: USD 15/month. Protected patch at release. Review: upheld. Rows: R12-SEC-10053, R12-SEC-7014, R12-SEC-9137.
- **33.262** Fund DLP discovery. SDP discovery stays off at release, and the sensitive_data_protection = {} hunk is NOT in the release patch. The records set an order: first the dev deploy holds a lake bucket; then a builder names the monthly discovery cost by measurement; then the owner sets the protected tfvars; then one discovery run is committed. Keep the inspect template unchanged (minimum likelihood POSSIBLE). Once the cost is named, the tfvars hunk becomes a post-deploy step with that named monthly ceiling. Ceiling: ceiling to be priced in the deploy brief. Protected patch at release. Review: revised by the reviewer. Rows: R12-SEC-10056, R12-SEC-9134.
- **33.263** Apply patch l6-sec-7014-bundle-date. Yes. dev tfvars bundle_not_after becomes 2027-04-30T00:00:00Z before the keys are created. Applied first in the release step. Protected patch at release. Review: upheld. Rows: R12-SEC-9109, R12-SEC-9137.
- **33.264** Apply patch wave1204-B12-R12-SEC-10002. Yes. iap-run, gitops-gateway and openobserve access lists become group-only at the root (variables.tf gitops_iap_members). Applied in the release step. dev gitops_iap_members is empty so no tfvars hunk is needed. Protected patch at release. Review: upheld. Rows: R12-SEC-10002.
- **33.265** Deploy dev stack for IAM usage measurement. No separate deploy is decided. The measurement rides the owner's single dev deploy: after it, IAM Recommender or audit-log findings are exported per account and unused roles removed. The infra identity stays admin-wide by design. The deploy itself stays the owner's decision. Review: upheld. Rows: R12-SEC-10050.
- **33.266** Rule how logs half is met given OBS-020. The logs half of R12-SEC-10056 stays unmet under the 2026-10-31 ruling, so the row stays PARTIAL with the logs half NOT-CLOSABLE. No write-side filter is built that drops log records. An ADR may propose another route that keeps OBS-020, makes no second copy and drops no record, for example scan-and-flag in place with a counted alarm and nothing removed. That ADR stays Proposed and is not counted as meeting the requirement until it is accepted on its own merits. Protected patch at release. Review: revised by the reviewer. Rows: R12-SEC-10056.
- **33.267** Authorise dispatching agent-sandbox.yml on main. Yes, as a named step of the release (after decision 39 lifts): the owner dispatches agent-sandbox.yml on main on a hosted runner, and the five-refusal record is committed under docs/ops/game-days/agent-escalation/. The agent dispatches nothing. If the drill step is not already on main, l6-sec-10157-protected.patch lands first. Protected patch at release. Review: upheld. Rows: R12-SEC-10157.
- **33.268** Admit fabricd mTLS caller by certificate SAN. Yes, as proposed and in its most restrictive form: a committed SAN-to-account table is wired into qip-fabricd on every mutual-TLS listener (mtls and cas); start-up is refused without the table; an unmapped SAN is refused; a bearer that names another identity is refused, not ignored; plaintext local links keep bearer-only. A bearer alone never authorises on a mutual-TLS link. Review: upheld. Rows: R12-SEC-8100.
- **33.269** Admit Vertex model id and turn fleet billing on. Accept ADR 0102 (its status line goes in a release patch). Fleet billing stays off by default and is spent only on the owner's dispatch, under ADR 0102's own ceiling of USD 25/day, first run at the lowest rung. No model id is invented or admitted now: a model id enters only by a reviewed commit after ADR 0102 gate 4 observes it. Build the quota override as a variable-keyed declaration, tested with a stand-in id, so the admission commit is one line. Ceiling: USD 750/month (ADR 0102's USD 25/day x 30), off by default. Protected patch at release. Review: upheld. Rows: R12-SEC-9077.
- **33.270** Decide separate gateway identity for aiplatform.user. Yes to a separate gateway service account holding aiplatform.user, with the worker keeping no model-call right and the gateway still refusing unlisted provider-model pairs and custom base URLs. The gateway Cloud Run service is declared behind the fleet's own enable flag, default false everywhere, with min instances 0. Its spend counts inside ADR 0102's USD 5/day non-model reserve (ADR 0102 :276-:290), so the stated ceiling is USD 5/day (USD 150/month) and nothing extra. A new ADR records it after its number is claimed in the shared index. Ceiling: ceiling to be priced in the deploy brief (scale-to-zero Cloud Run, no minimum instances). Review: revised by the reviewer. Rows: R12-SEC-9078.
- **33.271** Apply SEC-9122 patch. Yes, applied in the release step after the SEC-10002 patch, with root gitops_iap_members group-only and infra.yml's grant member_pattern and messages group-only (wave1204-B10-SEC-9122-protected.patch). PAM keeps user:. Add a protected guard-suite patch that tightens infrastructure.rs's grant-step pin to the group-only shape alone. Today it picks the shape conditionally (infrastructure.rs ~:13125-13129) and still accepts ^(user|group): if the workflow regresses. Protected patch at release. Review: revised by the reviewer. Rows: R12-SEC-9122.
- **33.272** Accept record amending ADR 0118 decision 1. Accept as ruled: the foundation creates one access policy scoped to the platform folder; the perimeter stays enforced (never dry-run); ingress identities are exactly qip-infra-<env> and qip-ci-<env>. A builder writes the record and the foundation code and tests. The owner applies the foundation re-apply only after the trust bundle is rendered; a protected dev tfvars hunk then carries the policy number into vpc_service_controls. Protected patch at release. Review: upheld. Rows: R12-SEC-9129.
- **33.273** Enable enable_cloud_storage. Yes. A dev tfvars hunk sets enable_cloud_storage = true and storage_target to the bucket target in the release step, in the same change as the first writer. Only market-class partitions use the lake_market bucket (decision 17); internal-class and every other namespace stay on the locked archive. The fabricd archive gets an egress proxy sidecar beside the broker on the ADR 0024 pattern (the one egress-proxy module, allow-list storage.googleapis.com only) with QIP_GCP_ENDPOINT and metadata-server lines, a null-refusing archive bucket render with a writer grant. Tests assert versioning, storage class and age. Ceiling: ceiling to be priced in the deploy brief (storage billed on bytes held; the 30-day Coldline and 90-day Delete rules bound it). Protected patch at release. Review: upheld. Rows: R12-DATA-7013, R12-FABRIC-10156, R12-TICK-2042, R12-TICK-2055.
- **33.274** Turn on tick desk. Dev only, on ADR 0723 3a's simulated-dataset route, with three preconditions. (1) Before the desk is switched on, build the feature-after-anchor refusal that ADR 0723 decision 3 requires. It goes at the seam where MicroExamples are built from unsorted lake input, with a mutation-verified test. (2) The dev tfvars hunk ships the two variables, but the ADR superseding ADR 0151 is written and accepted only after the dev deploy shows the default desk reading non-empty segments, per ADR 0723 decision 4. So the 0151 status change is a post-deploy step, not part of the release patch. (3) Output stays labelled synthetic, and QIP_DEEPBRAIN_TICK_EVERY=1000 may only be lowered with a recorded reason. Ceiling: ceiling to be priced in the deploy brief (deep brain compute already in the dev deploy; no licence). Protected patch at release. Review: revised by the reviewer. Rows: R12-CONTRACT-7072, R12-TICK-2069, R12-TICK-2083.
- **33.275** Accept ADR for lake_market bucket split. Accept in the skeptic's form: lake_market gets an unlocked 30-day retention shorter than its 90-day Delete, so segments stay write-once until day 30; qip-storage routes by RecordClass; internal-class and all other namespaces stay on the locked seven-year archive; a guard fails any Delete age shorter than its bucket's retention, locked or not (so the lawful 7d/30d and 30d/90d buckets pass). Protected patch at release. Review: upheld. Rows: R12-TICK-2055, R12-TICK-2056.
- **33.276** Fund replay Cloud Run Job. Accept as a design: one Cloud Run Job module behind enable_replay_pool (default false everywhere), its own service account, archive and warehouse inputs only (ADR 0709 d2). Spend begins only when the owner deploys with the flag on. Ceiling: USD 105/month. Protected patch at release. Review: upheld. Rows: R12-TICK-7020, R12-TICK-9036.
- **33.277** Accept ADR amending ADR 0118 decision 2. Accept: 'replay' is a fifth environment, declared and off, admitted only with autonomy_ceiling observation, no execution node, no venue credential and reader-only grants on curated data. The existing autonomy validations stay byte-identical, and a test proves all three live ceilings are still refused with environment replay. Protected patch at release. Review: upheld. Rows: R12-TICK-10146.
- **33.278** Apply variables.tf patch for replay preconditions. Yes. A builder writes the protected variables.tf patch adding the replay environment value and its preconditions (observation ceiling, no execution node, no venue credential, reader-only grants), leaving the existing autonomy validations byte-identical and proven by the terraform_contract and paper_boundary suites plus a real plan that refuses a bad value and admits a good one. Applied in the release step. Protected patch at release. Review: upheld. Rows: R12-TICK-10146.
- **33.279** Choose raw-replay consumer design. The consumer is the existing offline replay path: qip simulate / ReplaySession (with --shard) reads a segment's raw slot through Lake::list_market_history's pinned manifest and Lake::read_raw, checks the pinned raw_sha256, and re-materialises the frame. Read-only, no new service, no network listener. Review: no review needed. Rows: R12-TICK-2042.
- **33.280** Choose tick retention config. Render QIP_TICK_RETENTION with only the simulated-depth dataset as canonical|raw (ADR 0181 d1). Leave the built-in default unchanged, so a dataset not named is absent and not kept at all (drain.rs default_retention: 'Every licensed dataset is absent until an operator names what its terms allow'). Do not invent a second dataset id. The canonical-only partition clause of R12-TICK-2050 closes only when a committed producer of a raw-denied dataset runs through LakeSink on the node. Until then that clause stays BUILD and the row is not RELEASE_CANDIDATE on it. Connectors stay hash-only (ADR 0416). Protected patch at release. Review: revised by the reviewer. Rows: R12-TICK-2050.
- **33.281** Provide licensed tick data. Not procured. A vendor contract and licence are an outside party's, and ADR 0157 admits a source only as a committed licence record quoting its terms. The desk runs on the platform's own simulated-depth dataset (decision 16), admitted by a committed licence record stating it is platform-generated with no third-party terms, and outputs stay labelled synthetic. No vendor is chosen and nothing is billed. Review: no review needed. Rows: R12-TICK-2083.
- **33.282** Accept ADR 0609. Accept, describing the consumers as built. PROPOSED_CAPACITY 32 stays derived as half the family budget of 64; a builder measures the most candidates one round routes on a recorded episode for 16. Status line and README row to Accepted on the date the owner applies the patch. Protected patch at release. Review: upheld. Rows: R12-TICK-2084.
- **33.283** Apply patch for enable_replay_pool. Yes. A builder writes the protected variables.tf and dev tfvars patch declaring enable_replay_pool (default false in variables.tf), with its tftest and a real plan. The dev tfvars hunk setting it true is applied in the release step, so spend begins only at the owner's deploy. Ceiling: USD 105/month. Protected patch at release. Review: upheld. Rows: R12-TICK-7020.
- **33.284** Accept amendment of ADR 0444 decision 5. Accept: strategy templates, data adapters, playbooks and remediation patterns are stored only once a production writer and a named refuse-or-caveat reader exist on committed configuration. Remediation patterns are read by operations.rs's runbook gate; adapter-version refusal lands only with a committed writer, else that kind stays unbuilt. Protected patch at release. Review: upheld. Rows: R12-WORLD-3034.
- **33.285** Committed paper rule naming promoted distillate as expected edge. Decline. No committed rule names a distillate as its expected edge, and ADR 0693's edgeless refusal and the 25 bp margin stay exactly as they are. ADR 0195 d3/Consequences calls shipping such a rule a desk decision and makes the forecast refuse-only. No standby execution node is designed: ADR 0195 d5 declines warm backup as a second node, and ADR 0024 provides one node per region. A standby needs its own ADR and a priced ceiling. The warm-backup clause stays open. Ceiling: ceiling to be priced in the deploy brief (standby node, default off). Protected patch at release. Review: revised by the reviewer. Rows: R12-WORLD-9023.

### Decisions taken after the batch run

- **33.286** R12-RISK-4095, a fresh book's tail figures. Lane B22 parked a
  patch that files volatility, value at risk and expected shortfall as
  unevaluated when a book has fewer than two returns, so the shipped
  conservative limit set refuses its orders. Fifty-six `qip-kernel` tests
  failed with it, because they place orders on a book's first cycle. The
  lane offered three answers. *Refuse until measured* is chosen, because it
  is the fail-closed option and principle 2 says refuse rather than guess.
  *Seed volatility from a stated value* is declined: no record states the
  figure, and decision 33 does not invent one. *Exempt tail-risk limits
  during a warm-up* is declined because it eases a control. The kernel
  tests that place first-cycle orders are given a measured warm-up history
  in their fixtures. That changes a premise, not an assertion: no
  expectation is loosened, and each changed test still asserts what it did.
  A test whose subject is the first cycle keeps its fresh book and asserts
  the refusal instead. Review: none needed; this tightens a limit that could
  not fire before. Rows: R12-RISK-4095.
- **33.287** Numbering the ADR drafts lanes write. Lanes may not claim a
  number, and `docs/adr/README.md` is a protected file, so a draft is
  numbered at the release step. Each draft takes the next number after the
  highest number on `main` when the release patch is applied, in the order
  the drafts were written. Each draft follows an owner ruling or a decision
  33 choice, and is accepted under decision 33. Its `Status` line and its
  index row go in the release patch, so a numbered draft does not hold its
  row back from ready to release. The drafts on record today are
  `wave1204-A13-adr-agent-sandbox-concurrent-lane-cap.md`,
  `wave1204-B20-adr-approved-models.md`,
  `wave1204-B20-adr-branch-push-plan.md` and
  `wave1204-B22-adr-us-eu-resource-locations.md`. Rows: R12-GOV-10004 and
  each draft's own rows.
- **33.288** Operator key enrolment (ADR 0120 decision 1), raised by lane B24.
  `qip-api` now verifies an operator's WebAuthn assertion before a capital
  grant, a redemption notice or a co-signed grant is accepted. No committed
  configuration enrols a key, so in every environment each attested route
  refuses, which is the restrictive posture. Enrolling a key means a person
  commits the public half of a key that only their own authenticator holds,
  through a reviewed change. Nobody else can do that for them, and this
  orchestrator must not invent a key. Enrolment is therefore a release-step
  act, like applying a protected patch. A row whose only remaining clause is
  enrolment is a release candidate: it reaches DEPLOY-READY once a reader
  lane upholds the code and tests, and closes when the person enrols at
  release. R12-CAPITAL-4079 and R12-CAPITAL-4088 qualify. R12-GOV-6125 does
  not, because the challenge nonce is not yet recorded in the event log, so
  it stays BUILD. The release-step list gains the four variables
  `QIP_OPERATOR_KEYS_DIR`, `QIP_OPERATOR_CHALLENGE_KEY`, `QIP_WEBAUTHN_RP_ID`
  and `QIP_WEBAUTHN_ORIGIN`, set together. A partial set stops the process.
  Review: none needed; this decides when an existing refusal lifts and
  eases nothing. Rows: R12-CAPITAL-4079, R12-CAPITAL-4088, R12-GOV-6125.
- **33.288, corrected 2026-12-11.** A reader pass (callers lens) refuted
  the sentence above saying that R12-CAPITAL-4079 and R12-CAPITAL-4088
  qualify. Enrolment is not their only remaining clause. No Terraform or
  Cloud Run wiring sets the four variables, nothing bakes the enrolment
  directory into the attested image, and the challenge nonce is not
  recorded in the event log. That last point is the same reason this
  decision kept R12-GOV-6125 at BUILD. Both rows stay BUILD as release
  candidates. Their waits_on now names a builder for the wiring patch and
  the nonce, then a reader, then enrolment at release. The rule itself
  stands: enrolment is a release-step act.
- **33.289** A breadth plan with a market factory, installed on a fresh
  book at boot, is refused (R12-RISK-4095, found integrating lane B22). The
  factory rests its seed ladders against the desk's limits. Under 33.286 a
  book with fewer than two equity returns cannot be measured, so the ladder
  is refused and `install_breadth` stops the process with "the market
  factory refused the plan". The process never runs the cycles that would
  measure the book, so such a plan can never start. No committed
  configuration reaches this, because dev's
  `data/breadth/dev-commerce-paper.json` sets `"market_factory": null`.
  Decided: the refusal stands, and nothing seeds or exempts the book. Making
  the factory defer its seeding until the book is measured, rather than
  stopping the process, is build work on R12-RISK-4095. A test must show a
  factory plan installed on a fresh book seeds nothing, records why, and
  seeds at the first cycle where its limits can be read. Until then,
  committing a factory plan is refused at boot, which is the restrictive
  posture. Review: none needed; this eases nothing. Rows: R12-RISK-4095.
- **33.290** OpenObserve's access principals (R12-SEC-10002, proposed by
  lane B79). The list may hold `group:` and `serviceAccount:` members, and
  it refuses `user:`, `domain:`, `principal:` and `principalSet:`. The row
  is about human access. A human reaches OpenObserve only through a group,
  so no single person holds a login that nobody else can audit or revoke.
  A service account is a workload, not a person, and it cannot become a
  shared human login here because the organisation policy refuses
  service-account key creation. The group-only alternative is more
  restrictive on paper, but it would cut workload ingestion the moment
  OpenObserve is enabled, so the platform would trade blind. This amends
  33.264 for OpenObserve only: 33.264 named it among the lists that become
  group-only, and a reader pass on lane B79 (2026-12-11) found the module
  and the lane's proposal disagreeing with that text. Every other list
  33.264 names stays group-only. Review: none needed; human access is
  still group-only. Rows: R12-SEC-10002.
- **33.291** The Recommender API in every environment (R12-SEC-10050,
  proposed by lane B79). `recommender.googleapis.com` is enabled through
  each environment's services module. Without it, the post-deploy IAM-usage
  export fails with SERVICE_DISABLED, and findings accrue only while the
  API is on. The API is free and adds a read surface only. Enabling it is
  part of the terraform apply at release; nothing is enabled before the
  owner deploys. Review: none needed. Rows: R12-SEC-10050.
- **33.292** Decision 33.225 also covers
  `l6-sec-9068-credential-workflows-protected.patch`, applied after the
  t5-04 patch it already names (R12-SEC-9068, proposed by lane B79).
  33.225 listed the row but named only one patch, so a release reading it
  literally would apply half the change. Review: as 33.225. Rows:
  R12-SEC-9068.
- **33.293** The `main` ruleset keeps its admin bypass in pull-request mode
  (R12-GOV-9067, proposed by lane B79). The bypass is the owner's path: the
  owner cannot approve their own pull requests (2026-10-31 decision 35), and
  with no second person an empty bypass list would leave every
  owner-authored pull request unmergeable. Agents do not merge through this
  bypass; 33.167 removes their merge by credential. The bypass stays in
  pull-request mode, so it never allows a direct push to `main`. Review:
  none needed; this keeps the ruleset as it is. Rows: R12-GOV-9067.
- **33.294** Lane B79 restated 33.169 for R12-CAPITAL-1099: when the patch
  is written, Spanner's floor and ceiling are both 1000 processing units,
  in dev only, with seven days of point-in-time recovery, and
  `enable_spanner = false` in test, stage and prod. Nothing new is decided
  here. It is recorded so that the patch's author does not read the lane's
  proposal as an open question. Rows: R12-CAPITAL-1099.
- **33.295** The release acts for R12-GOV-10004, which a reader pass on
  2026-12-11 found missing from the release-step list. In order: number and
  accept the ADR draft `wave1204-B22-adr-us-eu-resource-locations.md`
  (33.287); apply `wave1204-B22-R12-GOV-10004-protected.patch`; the owner
  runs `scripts/bootstrap-foundation.sh` to apply the folder policies; then
  `infra.yml up` moves the workloads log bucket out of `global`. Cost
  ceiling: no new spend. Organisation policies are free, and the log bucket
  holds the same logs in a new location. On dev, `project_key_policies_enabled`
  is false, so the patch's dev narrowing hunk would be read by nothing. The
  hunk is dropped from the patch rather than left as configuration that
  looks like enforcement and is not. Dev is held to US and EU locations by
  the folder policy it inherits, and dev's post-deploy check reads that
  folder policy. Review: none needed; this eases nothing. Rows:
  R12-GOV-10004.
- **33.296** The VPC Service Controls perimeter's first enable, and how
  33.272 reads beside the R12-SEC-10055 ruling (wave1210-decisions.json).
  A reader pass on lane B81 (2026-12-11) found the two disagreeing: 33.272
  says the perimeter "stays enforced (never dry-run)", and the R12-SEC-10055
  ruling turns it on in dry run first, then enforces after seven days of
  logs with no unexpected violation. Decided: both hold, in sequence. Today
  no environment has a perimeter at all, so a dry run on first enable is no
  weaker than the present. Enforcing blind could stop the promotion and
  deploy identities that the perimeter must admit, and we would learn that
  at the first deploy instead of from logs. So the first enable in an
  environment runs in dry run for seven days, and a second protected hunk
  then sets `enforced = true`. 33.272's "never dry-run" governs from then
  on. Once an environment's perimeter is enforced, no change may return it
  to dry run, and no environment's final state is dry run. Both hunks are
  release-step acts (apply of committed configuration). Artifact Registry
  joins `restricted_services` only in the same change that carries its
  promotion rule, so restricting the registry never stops promotion.
  R12-SEC-10055 depends on R12-SEC-9129 (the foundation access policy and
  the dev tfvars hunk of 33.272) and waits on that row's builder. Review:
  none needed; this eases nothing that exists today. Rows: R12-SEC-10055,
  R12-SEC-9129.
- **33.297** Who authors the first model pack, and when (R12-MODEL-10084).
  A reader pass on lane B79's third pass (2026-12-11, callers lens) found
  that `data/model-packs/` holds no pack, so the 33.190 dispatch has no
  input and the post-deploy download-and-compare has nothing to check.
  Decided: no agent authors a model pack. The first pack is written by the
  person who holds the ADR 0110 model-pack author role. It is committed
  under `data/model-packs/` through a reviewed pull request, as a
  release-step act after the artefact_signing tranche and the 33.259
  trust-bundle hunk, and before the 33.190 dispatch. Until that pack
  exists, the publish workflow keeps refusing, which is the restrictive
  state. The row's builder still owes three things. First, an acceptance
  test that every pack committed under `data/model-packs/` parses under
  `qip model-pack` (premise: it fails on a malformed pack). Second, the
  exact download-and-compare commands in the 33.190 release-step line,
  with the digest taken from the run's own sha256. Third, the upload-step
  checks the reader named. Review: none needed; this eases nothing,
  because no pack is published until a person writes one. Rows:
  R12-MODEL-10084.
- **33.298** The perimeter's ingress identities, and the route that lets
  `qip-infra-<env>` edit it (R12-SEC-9129, R12-SEC-10055). Lane B83 raised
  three proposals and a reader pass on 2026-12-11 found a fourth gap.
  Decided together. First, ingress stays exactly `qip-ci-<env>` and
  `qip-infra-<env>`, as 33.272 says, and `qip-plan-<env>` is not admitted
  and gets no policyReader. The reader confirmed `qip-plan-<env>` has no
  workflow caller today, so nothing that runs is refused. If one is added
  later, its plans against an enforced environment are refused, and the
  remedy is an ADR amending 33.272, not a wider ingress. Second, the dev
  hunk keeps the `ACCESS_POLICY_NUMBER` placeholder, which the
  `^[0-9]+$` validation refuses, so a release that forgets to substitute
  the foundation's `access_policy_number` output plans nothing. Third,
  "once enforced, never back to dry run" (33.296) is a release review rule,
  because Terraform cannot see the previous apply: a hunk that sets
  `enforced = false` where committed tfvars once said `true` is refused at
  review. Fourth, `perimeter_editors_ready` reaches the foundation by a
  committed route: a protected patch sets it true in
  `infrastructure/foundation/terraform.tfvars`, applied by a foundation
  re-apply after `qip-infra-<env>` exists and before the 9129 patch, with
  an acceptance test pinning the patch. The release-step file lists, in
  order: foundation editors patch and re-apply, 9129 patch, 10055 patch,
  `infra.yml up dev`, then the enforce hunk after seven days of dry run.
  Review: none needed; nothing is eased. Rows: R12-SEC-9129, R12-SEC-10055.
- **33.299** Who reads the asset-change subscription (R12-GOV-10005). 33.163
  grants subscriber to one named security-reader principal, and no record
  names one. Decided: the principal is a Google group, consistent with
  33.264's group-only rule, and naming it is a release-step act, because
  the group lives in the owner's identity directory and is created there
  at deploy. The protected patch's dev hunk carries
  `asset_change_reader = "group:QIP_SECURITY_READERS"`, and the variable's
  validation admits only `^group:[^@\s]+@[^@\s]+\.[a-z]{2,}$`, so the
  placeholder is refused and a release that forgets to substitute plans
  nothing. The builder owes a plan run proving the grant arm is reached
  with a well-formed group (count 1), a run proving the placeholder is
  refused, a guard refusing any project-level or topic-level subscriber
  grant, and a rebase of the patch onto the integration branch. Review:
  none needed; nothing is eased. Rows: R12-GOV-10005.
- **33.300** Ceilings "to be priced in the deploy brief" (R12-LEDGER-8140
  under 33.173, R12-SEC-9132 under the 2026-12-10 SCC ruling). A reader
  pass refuted both rows because no figure exists. Decided: the row's
  builder prices the ceiling in `docs/blueprint/deploy-brief-2026-11-29.md`
  and in the release-step line, stating the list rate, its source, the
  assumed volume and the monthly figure. The owner approves that figure as
  part of the deploy decision they hold, so no separate decision is
  needed. A row with a stated figure is ready to release. Review: none
  needed; nothing is spent before the deploy. Rows: R12-LEDGER-8140,
  R12-SEC-9132.
- **33.301** The SCC service agent's organisation number (R12-SEC-9132).
  The patch hard-codes `service-org-ORG_NUMBER`, which validation refuses.
  Decided: the number is the foundation's `org_id`, which
  `bootstrap-foundation.sh` already takes. The foundation exports it as an
  output, and the release step substitutes it, as it does the access
  policy number. The post-deploy check uses only
  `gcloud scc findings list`. No subscription is created out of band,
  which keeps the 33.163 rule of no hand-created subscription. Activating
  SCC Premium at the organisation stays a release-step act on the owner's
  own account. Review: none needed; nothing is eased. Rows: R12-SEC-9132.
- **33.302** Is the first model pack a release-step act (R12-MODEL-10084)?
  A reader pass on lane B79's fourth pass (2026-12-11, callers lens) read
  33.297's "the first pack is written by the ADR 0110 model-pack author" as
  an owner act other than deploying, and so as build work. Decided: it is a
  release-step act. A model pack is release content. Writing it, signing
  it and publishing it are one act of releasing a model, and they happen
  only as part of a deployment the owner decides. So the row is ready to
  release once everything an agent can build is built and read: the
  upload checks, the committed-pack parse test, and the 33.190
  download-and-compare commands. Until a pack exists,
  `committed_model_packs.rs` holds the parser to fixtures and asserts
  nothing about the count, and the publish workflow keeps refusing, which
  is the restrictive state. The release step adds the count assertion in
  the same reviewed pull request that commits the first pack. Review: none
  needed; nothing is eased. Rows: R12-MODEL-10084.
- **33.303** How a person reads the asset-change subscription without a
  standing grant (R12-GOV-10005, revising 33.163 and 33.299). Lane B82
  built 33.299's group grant and found that R12-SEC-10003's guard
  `no_terraform_source_grants_a_human_or_public_principal_a_standing_role`
  refuses it. The lane proposed an exact-key admission. That would ease a
  guard, so it is not taken. Decided: a person reaches the subscription
  only through a `pam_entitlements` entry, the one route SEC-10003 allows.
  The entry is `asset-change-reader`, with role `roles/pubsub.subscriber`,
  requester `group:QIP_SECURITY_READERS`, approver
  `group:QIP_SECURITY_APPROVERS` and `max_request_duration` "3600s".
  Both groups are named at the release step, and both placeholders are
  refused by the entitlement's principal validation until they are. The
  `asset_change_reader` variable and the
  `google_pubsub_subscription_iam_member` it fed are dropped from the
  patch. A PAM grant is project-wide, so it stays equal in effect to the
  one subscription only because blueprint_arch's
  `ALLOWED_PUBSUB_RESOURCES` admits exactly one subscription. The builder
  adds a test asserting that, so a second subscription fails a named test
  rather than silently widening the reader. The guard refusing any other
  subscriber grant stays. Review: none needed; SEC-10003's guard is
  unchanged, and the grant becomes approved, justified and time-bound.
  Rows: R12-GOV-10005.
- **33.304** Where the asset-change reader and approver groups come from
  (R12-GOV-10005, completing 33.303). A reader pass on lane B82's third
  pass (2026-12-11, callers lens) found that the two group addresses are
  an input only the owner can name, so the committed dev configuration
  does not plan after the patch. Decided: the foundation creates both
  groups. It declares `google_cloud_identity_group` resources
  `qip-security-readers` and `qip-security-approvers` under the
  organisation's directory customer, read from `data "google_organization"`,
  with each address formed on the organisation's primary domain. It
  exports the two addresses as outputs. The release step substitutes
  them into the dev entitlement, a mechanical copy from a recorded
  foundation output, as it does for the 33.298 access policy number.
  Putting people into the two groups is part of standing the environment
  up, and happens at the owner's deploy. The post-deploy check confirms:
  the entitlement exists, naming exactly those two groups as requester
  and approver; `gcloud asset feeds list` shows the feed; and a pull by
  the infrastructure identity receives an asset-change message. A
  person's approved request is an operational use of the entitlement,
  not a deploy check, because a one-person organisation cannot both
  request and approve. The builder owes four things. First, the
  foundation resources and outputs, with a foundation tftest and a
  mutation. Second, a root plan run that loads the committed dev tfvars
  with the two outputs substituted and asserts the entitlement plans.
  Third, the substitution step in the release-step file. Fourth, the
  rewritten post-deploy check. Review: none needed; nothing is eased.
  The groups start empty, and an empty group reaches nothing. Rows:
  R12-GOV-10005.
- **33.305** The release order of the 5075 quote-limit patch and the
  33.15 node patch (R12-EXEC-5075). A reader pass on lane B82's third
  pass (2026-12-11, callers lens) found that both patches carry context from the
  same stretch of dev's tfvars. Applying
  `node-enable-newyork-1-protected.patch` first makes
  `wave1204-B82-R12-EXEC-5075-protected.patch` fail at
  `terraform.tfvars:270`. Applying 5075 first makes the node patch fail
  at `:262`. Decided: 5075 is applied first, because it is a committed,
  tested patch and the node patch is an owner-fill template. The owner
  then fills `boot_image`, `region_allocation` and
  `execution_nodes_enabled` by hand, guided by the template. The
  33.113 and 33.15 lines in the release-step file state this order.
  A test applies 5075 to the committed dev tfvars and proves the node
  fields it leaves behind are still the ones the template names. The
  owner then never has to discover the clash at deploy time. Review:
  none needed; no value changes, only the order. Rows: R12-EXEC-5075,
  R12-ARCH-9014.
- **33.306** How the hedge choice is routed, and what replaces the
  classical plan (R12-RISK-9049). A reader pass on lane B23's first pass
  (2026-12-11, callers lens) found three gaps. `hedge::route_hedge_choice`
  builds a throwaway `ComputeRouter::classical` per call, so the
  platform router's standings and benchmark record never see the hedge
  family. ADR 0134 decision 2's later-cycle replacement rule is not built.
  `HEDGE_REPLACEMENT_MARGIN` exists only in a lane record.

  Decided: the hedge choice goes through the platform's own router,
  passed in from `run_hedge_brain`, so arm choice, verification and the
  benchmark record sit in one place, as ADR 0134 decision 1 requires.
  The replacement rule is built as ADR 0134 decision 2 states it, and
  ADR 0134 is not amended to classical-only. The platform router
  carries the simulated quantum arm on the committed configuration, so
  a late non-classical candidate is reachable rather than hypothetical.
  Under the rule, such a candidate is re-verified against the next
  cycle's worlds. It replaces the classical plan only if it beats that
  plan by the margin. The margin stays the lane's 0.01, recorded here
  as a decision rather than left as a lane figure. The builder states
  its unit in the ADR 0134 slice note. A boundary test pins it: just
  under the margin does not replace, and just over does. The classical
  baseline is still computed every cycle (ADR 0006), and it is the plan
  acted on until a candidate clears the rule.

  The builder owes four things:
  - the router input;
  - a `run_cycle`-level test decoding `HedgePlanned` with `routed` verified;
  - the replacement rule and its boundary test;
  - mutation tests on the router-error arm, the protected-empty guard and
    the refused arm.

  Review: none needed; nothing is eased. Rows: R12-RISK-9049.
- **33.307** Which link closes the CA pool row, and how its leaf is
  evidenced (R12-SEC-9128). A reader pass on lane B23's first pass
  (2026-12-11, callers lens) upheld the plan-time assertions on the pool.
  It found three gaps:
  - no committed configuration deploys a consumer with
    `QIP_TLS_MODE=cas`;
  - no runnable check produces the issued-leaf evidence;
  - the release-step file has no line for the row.
  It also read decision 33.151 as leaving the organisation string open.
  It does not: 33.151 supplied `certificate_authority.organization =
  "Algorik"` under delegation, so the committed string is final for dev.

  Decided: the closing link rides on machines the release step already
  stands up, and adds none. Decision 39 named the fabricd broker or an
  execution node. The builder names the two ends from the hop table
  (ADR 0112), preferring the 33.15 dev node so no further machine is
  priced. If a protected tfvars change is needed to make that end write
  `QIP_TLS_MODE=cas`, it is a patch under `docs/blueprint/lanes/`, with
  its `git apply --check` quoted. The release-step file gains a
  SEC-9128 line that orders the pool apply (ceiling USD 250/month under
  SEC-10054), the consumer deploy, and the evidence run. It names each
  machine's monthly cost, or cites the 33.15 line where the cost is
  already named.

  The evidence check is committed and runnable: it fetches the leaf the
  workload presented, and asserts the issuer is the pool root, the
  lifetime is the template's, and both serverAuth and clientAuth are
  present. It writes an evidence file, and an acceptance test holds the
  script's assertions to the template. The check must not be named
  `scripts/check-*.sh`, because that pattern is a protected path; a
  `qip-cli` subcommand or a differently named script both serve.

  Review: none needed; nothing is eased. Rows: R12-SEC-9128.
- **33.308** Where a strategy's declared alpha family comes from
  (R12-GOV-6116). A reader pass on lane B23's first pass (2026-12-11,
  callers lens) found that the promotion register is armed but judges
  nothing. `EvolutionConfig.alpha_family` is `None` on every deployed
  configuration, so every foundry candidate reaches
  `StrategyFactory::promote` undeclared and is refused.

  Decided: the family is declared by the sweep, in committed code
  beside the sweep's definition, and not by a deployment setting. The
  family is a property of what a sweep generates, and the register line
  that judges a candidate is chosen by its family. An environment value
  would let a deploy setting choose its own judge, so no `QIP_*`
  variable and no tfvars entry carry it. The deep brain sets
  `EvolutionConfig.alpha_family` from the declared family of the sweep
  it runs. A sweep that declares none still has every promotion refused,
  which is the fail-closed default.

  The builder owes two things:
  - a deep-brain test on the deployed composition: a sweep with a
    declared family promotes one candidate through the seeded paper
    register, and an undeclared one is refused;
  - a mutation dropping the `with_alpha_family` call.

  Promotion stays a paper-register act and moves no autonomy level. The
  ADR draft is numbered at release (33.287). Review: none needed; the
  refusal of an undeclared family is kept. Rows: R12-GOV-6116.
- **33.309** How the credential workflows' guard and upload jobs are
  checked (R12-SEC-9068, R12-MODEL-10084). Lane B79's checkers have been
  refuted at three passes running. Each pass closed the shapes the last
  reader named, and the next reader found another: environment values at
  workflow or job level, `defaults:`, members at a deeper indent, a
  widened dash, and a `GITHUB_ENV` write in an earlier step. A line
  scanner over YAML cannot be made default-deny by adding refusals, and
  no YAML parser is on the dependency allow-list.

  Decided: the checkers stop enumerating bad shapes and pin good ones.
  The guard step's job and the upload job are each held byte-exact to a
  canonical text committed beside the checker, normalised only for
  trailing whitespace. That covers every step, every key and every
  indent, so a `GITHUB_ENV` write in a sibling step changes the text and
  is refused. The workflow's top-level keys are held to an allow-list:
  `name`, `on`, `permissions`, `concurrency` and `jobs`. Any `env:` or
  `defaults:` key, in any form, at any level, is refused.

  Amended the same day on lane B79's question. Three workflows already
  carry a workflow-level `env:` that every job reads: deploy.yml,
  image.yml and vendor.yml. drift.yml's guarded plan job carries one
  `env:`, and two jobs in deploy.yml carry `defaults:`. Refusing all of
  these would mean rewriting several hundred lines of deploying
  workflows into step-level env, which adds risk and no protection.

  So `env` joins the top-level allow-list. A workflow-level `env:` is
  admitted only byte-exact to that workflow's own canonical header,
  committed beside the checker, so any added, removed or changed key
  fails, NODE_OPTIONS and BASH_ENV included. A workflow-level
  `defaults:` is still refused in any form. Inside the guard job and the
  upload job nothing is admitted beyond their canonical text; drift's
  `ENVIRONMENT: dev` is pinned inside that text. Other jobs' `env:` and
  `defaults:` are left alone, because a job-level setting or a
  `GITHUB_ENV` write reaches only its own job.

  Changing a pinned job or header is still possible, but only by
  changing its canonical text in the same reviewed diff, which is the
  point.

  The builder owes:
  - both checkers, Rust and node twin, rewritten to the pin;
  - the existing fixtures kept, each still refused;
  - one fixture and one mutation per pin: an added and a removed key in
    each workflow header, a workflow-level `defaults:`, and a single
    changed byte in each pinned job;
  - the 9068 and 10084 patches regenerated, with the t5-04, 9068, 10084
    chain re-checked.

  Review: none needed; this tightens the guard. Rows: R12-SEC-9068,
  R12-MODEL-10084.
- **33.310** How a `global` location is found (R12-GOV-10004). The
  location scan has been refuted at three passes running for shapes it
  did not parse: continuation lines, list forms, quoted keys, capitals,
  and a line-based tfvars scan. On the merged integration head it also
  fails outright. B83's `google_cloud_quotas_quota_preference.model_requests`
  in `infrastructure/fleet/main.tf` carries `region = "global"` as a
  quota dimension, and the inventory does not name it.

  Decided: the scan stops parsing attribute shapes. It inventories every
  string literal whose value is `global`, in any letter case, in every
  `.tf`, `.tfvars` and `.tf.json` file, whatever key, list or layout
  surrounds it. Each occurrence must be named, with the reason the
  EU-only project policy does not refuse it.

  The quota preference is named. Its `region = "global"` is a Cloud
  Quotas dimension, not a resource location, so the resource-locations
  constraint does not apply to it. The builder confirms that against
  the constraint's list of supported resources and quotes the source in
  the reason.

  Interpolated or computed locations stay refused unless they are on
  the reviewed list, as today.

  The builder owes:
  - the scan rewritten to the literal inventory;
  - fixtures for every shape a reader named, each found;
  - a mutation dropping the case fold and one dropping the tfvars arm;
  - a pass on the merged integration head.

  Review: none needed; this tightens the guard. Rows: R12-GOV-10004.
- **33.311** What the `global` literal inventory must also see, and what
  it deliberately skips (R12-GOV-10004, completing 33.310). A reader
  pass on lane B79's seventh pass (2026-12-11) upheld the inventory
  through the callers lens and refuted it through the tests lens. The
  `\u` escape refusal has no fixture, so deleting it leaves every test
  green. Heredoc bodies and composed spellings are not seen. `.tftest.hcl`
  files are not walked.

  Decided:
  - Heredoc body lines are inventoried: a line whose trimmed, case-folded
    text is `global` is found.
  - A string literal that, with every `${...}` removed, case-folds to
    `global` is found.
  - A string literal that case-folds to a prefix or suffix of `global`
    of three or more characters is refused anywhere. That covers `glo`,
    `glob`, `globa`, `bal`, `obal` and `lobal`. Such a literal has no use
    in this tree except composing the word, and refusing it beats
    tracing `join`, `format` and concatenation.
  - The escape refusal gets a fixture and a mutation.
  - `.tftest.hcl` files are skipped on purpose, with the reason stated
    in the test. A test file deploys nothing, and several of them must
    write `global` to prove it is refused. A fixture pins the skip, so
    that it reads as a decision and not an omission.
  - Owner attribution and the `.terraform` skip each get a mutation.

  Review: none needed; this tightens the guard. Rows: R12-GOV-10004.
- **33.312** How the first Privileged Access Manager entitlement reaches
  dev (R12-GOV-10005, completing 33.163 and 33.304). A reader pass on lane
  B82's fifth pass (2026-12-11, tree 42b9ee49c) refuted the row through
  the callers lens. The GOV-10005 patch makes dev the first environment
  to declare `pam_entitlements`. That sets `local.pam_on` in
  `security.tf`, which enables `privilegedaccessmanager.googleapis.com`
  and creates the entitlement. No committed path enables that API. The
  infra service account deliberately lacks service-usage admin
  (`modules/cicd/main.tf`). It also holds no permission to create an
  entitlement. So `infra.yml up` for dev would be refused at both steps,
  the same way infra run 127 was refused on the asset feeds.

  Decided:
  - The API is enabled by hand at the release step, beside `cloudasset`
    and `bigquery` in the deploy brief's step 3, and named on the 33.163
    release-step line. A pre-apply check lists the enabled services and
    refuses to proceed without it. Service-usage admin stays absent from
    the infra identity. The builder confirms that the root's
    `google_project_service` for PAM behaves on an already-enabled API
    the way the existing hand-enabled APIs do, and quotes how.
  - The infra identity gets a narrow custom role in `modules/cicd`, beside
    the BigQuery and Cloud Asset one. It holds
    `privilegedaccessmanager.entitlements.{create,get,list,update,delete}`
    and only the further permissions the provider's create and read
    demonstrably need, each named with the call that needs it. Never
    `roles/privilegedaccessmanager.admin`.
  - The infra identity, and every service account, can never be an
    eligible requester or approver of any entitlement. Today's principal
    validation admits only groups. A committed guard pins that, so that
    creating entitlements can never become self-grant. Escalation is the
    risk this permission carries, and the guard is the price of taking it.
  - A cicd tftest asserts the role's exact permission set. One mutation
    drops `entitlements.create`, one adds a wildcard, and each fails the
    test.
  - An acceptance test (or a patch-applied one, as for 5075): when any
    environment declares `pam_entitlements`, the cicd role carries
    `entitlements.create` and the API is on the hand-enable list.
    Mutations remove each.
  - Post-deploy check (1) says what the operator sees if the API or the
    role is missing, and what to do.
  - Hardening, taken: the subscriber-door test also refuses
    `roles/pubsub.editor` and `roles/pubsub.admin` to any principal
    outside the cicd infra role, with a mutation for each.
  - Who applies `modules/cicd` and when is written into the release step,
    because the infra identity cannot grant itself a role.

  Review: a security-engineer read of the custom role and the self-grant
  guard before the next reader pass, because this widens a deploy
  identity. Rows: R12-GOV-10005.
- **33.313** What R12-CAPITAL-4086 still owes before it can be ready to
  release. A reader pass on lane B23's second pass (2026-12-11, tree
  9141d7d9a) refuted the row through the callers lens.

  The gate fix holds: a 9.8M order beside a 500k exploration hold on a
  10M book is refused, and admitted once the hold lapses. Two gaps
  remain.
  - One adjacent mutation survived. It sets the `held` survival figure
    to zero. No test proves that a proposal's own reservation lowers
    what the survival gate releases.
  - The row's ledger clause has no patch file. The clause is that
    qip-api reads obligations from a deployed qip-ledgerd. It rests on
    33.35 (`QIP_LEDGERD_URL` in dev tfvars and the manifest_wiring
    `NO_LEDGERD_IS_DEPLOYED` edit). That decision names only
    R12-CAPITAL-4087, and no protected patch for it exists.

  The ledger is not deployable yet. R12-LEDGER-10041, R12-ARCH-7135 and
  R12-FABRIC-9182 are all still BUILD.

  Decided:
  - Lane B23 adds a qip-kernel test showing that a hold backing a
    proposal, taken through `ReservationLedger::reserve`, lowers the
    survival ceiling by exactly the hold. It also shows a gate order into
    that headroom is refused. The `held: Decimal::ZERO` mutation must
    fail the test.
  - Lane B23 writes the 33.35 protected patch now, as a file under
    `docs/blueprint/lanes/`. It covers the dev tfvars line and the
    manifest_wiring exception removal. It is proven to apply after the
    33.17 ledgerd patch. The 33.35 line in the release-step file names
    both R12-CAPITAL-4086 and R12-CAPITAL-4087. The patch is applied
    only at the release step, once qip-ledgerd has its decided store
    (33.169), as 33.35 already says.
  - R12-CAPITAL-4086 stays BUILD, with `waits_on` naming R12-LEDGER-10041,
    R12-ARCH-7135 and R12-FABRIC-9182. It goes back to the readers once
    its own two items land. It becomes ready to release when those three
    rows do. A row whose release act cannot run until other rows are
    built is not ready to release. This is the same rule that held
    R12-SEC-10055 until R12-SEC-9129 was built.

  Review: none needed; this adds a test and a release-step patch, and
  relaxes nothing. Rows: R12-CAPITAL-4086, R12-CAPITAL-4087.
- **33.314** What the hold test for R12-CAPITAL-4086 asserts (amending
  33.313's first item). Lane B23 built
  `a_proposal_hold_alone_lowers_what_survival_releases_by_exactly_the_hold`
  (27fc3e70a), and the `held: Decimal::ZERO` mutation now fails it. The
  lane showed that 33.313 asked for the wrong assertion. A proposal's own
  ceiling must stand behind its own hold, or that proposal's order would
  be vetoed by its own reservation, which is the failure
  `LedgerFigures::standing` documents.

  Decided:
  - For the proposal that holds the reservation, the test asserts that
    free cash falls by exactly the hold and that the ceiling for that
    proposal is unchanged. This is what the lane built, and it stands.
  - The over-commit property 33.313 was after is asserted for a different
    proposal. A second proposal, sized into the headroom the first hold
    consumed, is refused naming the survival limit. It is admitted once
    the first hold is released. The `held: Decimal::ZERO` mutation must
    fail this test too. If the design makes a second proposal's refusal
    impossible to reach, the lane shows why in the test's doc comment,
    and the reader judges it.

  Review: none needed; this states the property precisely and relaxes
  nothing. Rows: R12-CAPITAL-4086.
- **33.315** How qip-api reaches a deployed qip-ledgerd (R12-CAPITAL-4086,
  R12-CAPITAL-4087; amends how 33.35 is applied). Lane B23 found that the
  33.35 patch cannot be written as decided:
  - qip-api's `LedgerObligationsReader` accepts only a plaintext
    `http://` URL.
  - A deployed qip-ledgerd serves its read API only over mutual TLS with
    a CA Service client certificate (`QIP_TLS_MODE=cas`).
  - qip-api is not among `cas_requesters` in `security.tf`, which names
    fabricd, ledgerd and the edge nodes.
  So setting `QIP_LEDGERD_URL` would have qip-api refused on every cycle.

  Decided:
  - No second, plaintext ledgerd listener. Plaintext stays refused off
    loopback. A plaintext path beside an mTLS one would make the mTLS
    one decorative.
  - qip-api becomes a CA Service requester. It reads qip-ledgerd over
    mutual TLS using the in-tree client the other requesters already use
    (`qip-tls`'s workload TLS), with an explicit timeout.
    - `LedgerObligationsReader` accepts an `https://` URL with a
      client-certificate source.
    - It refuses an `http://` URL whose host is not loopback.
    - A missing or unreadable certificate stops the process at start-up,
      instead of the reader falling back to plaintext.
  - `security.tf` gains a `qip-api` entry in `cas_requesters` and
    `cas_requester_emails`, conditional on `var.ledgerd`, like the
    others. The SAN check names it.
  - The hop is recorded as an amendment to ADR 0112, drafted beside the
    lane record and numbered at release (33.287).
  - The 33.35 protected patch sets `QIP_LEDGERD_URL` to the `https://`
    address and the certificate paths, and removes the manifest_wiring
    exception. It is applied only once qip-ledgerd has its decided store
    (33.169).
  - Tests: refusal of a non-loopback `http://`; refusal of a missing
    certificate; a round trip over the in-tree TLS test fixture; and a
    root tftest showing qip-api among the requesters exactly when ledgerd
    is declared. Each test is mutation-verified.

  Review: a security-engineer read before the next reader pass, because
  this adds a workload identity to the certificate authority. Rows:
  R12-CAPITAL-4086, R12-CAPITAL-4087.
- **33.316** Guard-job pins and the release patches that edit pinned jobs
  (R12-SEC-9068, R12-MODEL-10084, R12-GOV-10004; affects the release
  patches of R12-CICD-9066, R12-SEC-9122, R12-FINOPS-8040, R12-SEC-10053
  and R12-GCP-9120). A reader pass on lane B79's eighth pass (2026-12-11,
  tree b7019c73d) found a defect in the release chain. Lane B79's
  33.309 (b') work pins each refused workflow's guard job byte-exact to
  `scripts/agent-guard-pins/<workflow>.txt`. Five release patches already
  judged ready to release edit a pinned job, and none updates its pin:
  - `wave1204-B12-R12-CICD-9066-protected.patch`, deploy.yml gate;
  - `wave1204-B10-SEC-9122-protected.patch`, infra.yml terraform;
  - `wave1204-B12-R12-FINOPS-8040-protected.patch`, image.yml bake;
  - `l6-sec-10053-kms-split-protected.patch`, vendor.yml mirror;
  - `wave1204-B11-R12-GCP-9120-protected.patch`, infra.yml terraform.
  Applied at release, each would turn
  `every_refused_workflow_holds_its_guard_job_to_its_pin`, and the node
  twin, red. Only the 9068 and 10084 patches were tested with the pins.
  So the readers refuted SEC-9068 and MODEL-10084 through the callers
  lens, and GOV-10004 through the tests lens for this and for stale
  mutation records.

  Decided:
  - The pins stay. A pin that a release patch can silently overtake is
    the gap 33.309 closed.
  - Every release patch that edits a pinned guard job carries the
    matching pin hunk in the same patch. Lane B79 owns the pins, so it
    regenerates the five patches above. It also regenerates any further
    patch the new test below finds.
  - A committed test in `release_step_patches.rs`, with a node twin,
    applies every pending release patch in the order
    `wave1210-release-step.md` states, on a scratch copy. After each
    patch that touches `.github/workflows/`, it runs the pinned-job and
    header checks. Mutation: drop one pin hunk, and the test fails.
  - `wave1210-release-step.md` states the workflow-touching patches as
    one checked sequence.
  - A regenerated patch whose only change is its pin hunk and that hunk's
    context keeps its row's class. The new test is its evidence. Any
    other change sends that row back to the readers.
  - For GOV-10004, lane B79 re-runs the row's mutations against the
    current `release_step_patches.rs` and records their current lines.
    It adds three mutations, each with a restore proof:
    - a dev value with the gate off;
    - `denied_values` in the policy;
    - a region outside the narrowed group.
  - SEC-9068, MODEL-10084 and GOV-10004 go back to the readers once
    these land.

  Review: none needed; this tightens the release chain and relaxes
  nothing. Rows: R12-SEC-9068, R12-MODEL-10084, R12-GOV-10004.
- **33.317** A cold-start deep brain defers the Market Factory instead of
  exiting (R12-EXEC-5081, under 33.286). Lane B82 built the deferral the
  lane had only proposed (27f4fb3, 7cd9dc2). Before this change, a deep
  brain started with an unmeasured book exited 78, so a fresh deployment
  could never reach its first measured cycle.

  Decided: the deferral is accepted on the terms the lane built.
  - It fires on one condition only: the book is unmeasured. Every check
    that does not depend on the book still refuses at start-up: event
    access, the create, list and seed permissions, each pricing rule, and
    the listing venue.
  - When the first measured book arrives, the factory section is offered
    under the register as re-read at that moment. A permission withdrawn
    during the wait is never seeded under.
  - A refusal at that point is final for the process and is reported
    once.

  One condition is added, because a deferred factory that nothing can see
  is the kind of state an operator mistakes for health. The deep brain's
  health body names the factory's state as one of `deferred`, `installed`
  or `refused`, read from the platform. A test drives each state and
  asserts the body. A mutation that reports `installed` while the factory
  is deferred must fail that test.

  Readiness is unchanged. The process is ready while deferred, because it
  serves every other section. The health body is where the deferral is
  read.

  Review: none needed. The deferral keeps every check that does not
  depend on the book, and the condition adds visibility. Rows:
  R12-EXEC-5081.
- **33.318** Seeding the deployed deep brain's simulated venues (R12-GOV-6116,
  under ADR 0155 section 24, completing 33.308). Lane B23 armed the
  promotion register from the committed paper-eligibility seed.

  The seed records XLON, XNYS and XPAR. The deployed deep brain arms more
  than that. Its synthetic universe arms XNYS, XCME and OTC, and its
  foundry registers at XSIM. So every deployed promotion is refused. The
  lane left this for an owner grant under section 24.

  Section 24 already says what the seed holds: one record per simulated
  venue, in the single jurisdiction `"paper"`, each with a stated expiry.
  A venue the platform only simulates is therefore not a grant beyond the
  ADR. It is a record the ADR requires and the seed lacks.

  Decided:
  - The seed gains a record for every venue that a deployed binary arms
    and serves only from a simulated source. Each record uses the
    jurisdiction `"paper"` and nothing else. Each has an expiry of
    2027-06-30, which the committing record states.
  - The lane proves, venue by venue, that the deployed configuration
    serves the venue only from a simulated source (`SyntheticMarket`, the
    foundry, or the simulated feed) and never from a vendor connector or
    a venue gateway. A venue it cannot prove simulated stays unseeded and
    keeps refusing.
  - A test asserts that every venue each deployed binary arms is in the
    seed, and that every seed venue is served only by a simulated source
    in that binary's configuration.
  - The existing test that every seed record's jurisdictions are exactly
    `{"paper"}` stays, and still fails the build on a real jurisdiction.
  - A mutation removes one armed venue's record and must fail the test.
    A second mutation points that venue at a non-simulated source, and
    must fail it too.
  - This records no real-venue or real-jurisdiction eligibility. It
    changes none of the three paper-trading layers.

  Review: none needed; it applies section 24 as written. Rows: R12-GOV-6116.
- **33.319** The plan-only workflow is refused to agents (R12-CICD-9103
  and R12-SEC-9068, under 33.316). Lane B79 applied the workflow patches
  as one sequence. After CICD-9103, `plan.yml` requests an OIDC token.
  SEC-9068's patch adds a node test that every workflow requesting one is
  in `dispatch_refused_for_agents`, and `plan.yml` is not. So the full
  sequence fails, and the two rows disagree.

  Decided: `plan.yml` joins `dispatch_refused_for_agents`. The precedent
  is `drift.yml`, which also plans under a read-only identity and is
  already refused. The rule SEC-9068 states has no exemption: a workflow
  that reaches a cloud credential is one an agent may not start. An
  exemption would need a reason stronger than convenience, and none was
  offered.
  - `plan.yml` gains the guard step at the top, before anything
    authenticates, like every other refused workflow. Its job and header
    pins go under `scripts/agent-guard-pins/` (33.309, as amended).
  - Whichever of the two patches lane B79 finds cleaner carries the
    policy line, the guard step and the pins. Both patches must still
    apply in the sequence order. The sequence test and its node twin pass
    on the whole list, node test 31 included.
  - A mutation drops `plan.yml` from the refused list, and node test 31
    must fail on it.

  One question goes to a security-engineer read before CICD-9103 can be
  ready to release. `plan.yml` runs on `push` to any branch, from the
  pushed branch's own copy of the file. So the guard step protects only a
  branch whose `plan.yml` an agent has not edited. The read answers two
  things:
  - whether a branch an agent pushed, carrying an edited `plan.yml`, can
    mint the plan identity's credential;
  - what that identity can read, Terraform state included, since state
    can hold secret values.
  If the read finds that an agent's push can mint a credential that reads
  anything secret, the plan identity is narrowed until it cannot. That
  answer comes back as its own decision.

  Review: security read, as above. Rows: R12-CICD-9103, R12-SEC-9068.
- **33.320** The lane-trailer instant and the round manifest are written
  at apply, not now (R12-CICD-9083, under 33.56). After
  `l6-cicd-9083-lane-manifest` applies, `trailer_required_after` holds
  the placeholder, and node test 46 refuses it until it is filled. That
  is the patch working as designed. Its value is the instant of the
  commit that applies it, which does not exist yet.

  There is a second problem the placeholder hides. The patch points the
  policy at `round-wave1031.json`, which names the 39 lanes of the
  2026-10-31 round. 33.56 sets the instant in the same change that points
  the policy at the running round's manifest. Applied today, the gate
  would refuse every commit from a lane of the round actually running,
  because none of them is in that manifest.

  Decided:
  - The person applying the patch writes the apply commit's instant,
    ISO 8601 UTC, in that same commit. The release step says so, next to
    the patch's place in the sequence.
  - The sequence test and its node twin substitute a fixed past instant
    for the placeholder after applying the patch. First they assert the
    placeholder is present, so a patch filled early fails rather than
    passing unseen.
  - The patch is regenerated so that the manifest is the round running
    at apply. A committed generator writes it from the lane records, with
    a test that every lane with a commit since the previous round's
    manifest is in it. The 2026-10-31 manifest stays only as a test
    fixture. Until that is done, CICD-9083 stays BUILD.

  Review: none needed. The gate turns on as 33.56 requires, and against
  lanes that exist. Rows: R12-CICD-9083.
- **33.321** Every workload identity is bound to a workflow file read
  from the default branch, not to a workflow's `name:` (R12-SEC-9068,
  R12-CICD-9103, R12-CICD-9066; amends 33.319). The security read that
  33.319 commissioned answered a wider question than it was asked. Its
  finding was checked against the tree before this was written.
  - `modules/cicd/main.tf` binds `qip-ci` and `qip-infra` to
    `attribute.workflow/<name>`. That is the `name:` line of whichever
    file ran.
  - The provider admits any `refs/heads/` ref of this repository. Its
    actor term cannot tell an agent from the owner, because agents push
    as the owner's user.
  - So a branch push carrying a new file with `name: infra` and
    `id-token: write` runs from that branch and mints `qip-infra-<env>`.
    That identity holds `secretmanager.admin` and `projectIamAdmin`. No
    guard step runs, because the pushed copy need not contain one.
  - The plan identity, which CICD-9103 adds, is bound to the whole
    repository, and reads the state bucket.
  - CICD-9066's patch pins `deploy.yml` to the default branch, but only
    when the token's file is `deploy.yml`. A different file carrying
    `name: deploy` passes it.

  This is a defect in the credential boundary, not in the paper-trading
  boundary. Nothing read shows a path from these identities to a live
  order. It is still the control that keeps an agent from the cloud
  projects, and it does not hold.

  Decided:
  - The provider maps `job_workflow_ref`. Every impersonation member in
    `modules/cicd`, for the ci, infra and plan identities alike, is
    admitted only for a token whose `job_workflow_ref` names that
    identity's workflow file, by path, at
    `refs/heads/<default_branch>`. The `name:` claim decides nothing.
    The lane chooses the mechanics: a member keyed on a mapped
    attribute, or a provider condition naming the allowed files, or
    both. Either way, the property holds for every identity, not for
    `deploy.yml` alone.
  - `plan.yml` stops running on `push`. It is dispatched from the
    default branch with the branch to plan as an input. Its guard step,
    from 33.319, runs first and refuses an agent-authored head. Only
    then does it authenticate. The 9103 patch is regenerated to match.
    A real plan of an agent's branch is given up on purpose, because
    planning a configuration runs code that configuration controls,
    under the credential.
  - An acceptance test reads `modules/cicd` and fails if any
    `workloadIdentityUser` member is keyed on `attribute.workflow`, on
    `attribute.repository`, or on a ref other than the default branch.
    A `terraform test` in the module asserts the same on the rendered
    members. Three mutations, each with a restore proof:
    - restoring one `attribute.workflow` member;
    - widening a pin to `refs/heads/*`;
    - binding the plan identity to the repository again.
  - A security-engineer read of the built change, by a reader that did
    not write it.
  - The change lives in `modules/cicd`, which is not protected, so a
    lane builds it in-tree. It takes effect only when `modules/cicd` is
    applied. That apply is a deployment, and the release step lists it
    first among the identity changes.

  Until that apply, the exposure stands in every project where
  `modules/cicd` has been applied. The release step says so in its
  first line.

  Review: security read, as above. Rows: R12-SEC-9068, R12-CICD-9103,
  R12-CICD-9066.
- **33.322** The PAM groups' membership becomes a post-deploy check
  (R12-GOV-10005, under 33.312). Lane B82's security read upheld the
  build with one finding it could not fix in Terraform. A service
  account is refused as a direct eligible principal. But a group is
  only as safe as its members, and nothing in the repository manages
  who belongs to `qip-security-readers` and `qip-security-approvers`.
  Leaving that as an operating rule leaves the self-grant guard one
  group membership away from moot, with nothing that would notice.

  Decided:
  - A committed post-deploy script lists both groups' members.
  - It exits 1 and names the member when:
    - any member is a `*.gserviceaccount.com` address, checked
      case-folded;
    - any member is a nested group it cannot expand.
  - The script is stub-tested both ways. A mutation that drops the
    case fold must fail a test.
  - The release step lists it as GOV-10005's fourth post-deploy check,
    beside the other three that the readers asked to have copied in.

  Review: none needed. It turns an operating rule into a check.
  Rows: R12-GOV-10005.
- **33.323** The PAM service agent's grant is made in
  `infrastructure/foundation`, with an organisation-level member
  (R12-GOV-10005, under 33.312). Lane B82 read Google's PAM setup page
  (read 2026-12-12). It says PAM "uses only the organization-level
  service agent" and "doesn't create or use folder-level or
  project-level service agents". The role is granted "for your
  organization, folder, or project".

  Decided:
  - The grant is project-scoped, and its member is the
    organisation-level PAM service agent.
  - `infrastructure/foundation` makes it as `pam_service_agent`, in
    organisation mode, for each enabled project. Only that root holds
    the organisation number, and the owner applies it first.
  - Foundation tftest runs prove it. A project-level member form fails
    them, and so does granting the admin role.

  What stays unverified until that apply: whether the agent exists
  before PAM is first set up in the organisation. The documentation
  does not settle it. So the release step names one console act, "Set
  up PAM" for the organisation, to take only if the binding is refused
  for that reason.

  Review: none needed. It follows the vendor's documented model, and
  the harness refuses the two wrong forms. Rows: R12-GOV-10005.
- **33.324** On committed configuration, no router arm answers the hedge
  job non-classically. That is accepted as correct, not treated as a gap
  (R12-RISK-9049). Lane B23 probed cardinality-1 jobs with 2, 3 and 5
  options, with the inspired rung enabled. The router chose exact
  enumeration every time. The inspired rung declined, because the job
  is under the exact-enumeration limit. QAOA needs more than 22 assets
  and a registered foundry family.

  Exact enumeration is optimal for a job under that limit. Forcing a
  non-classical answer would run a quantum method where no measured
  benefit over the classical baseline can exist. ADR 0006 and the
  product direction refuse that ("We used a quantum computer" is not
  a result). Reformulating the job or lowering router thresholds to
  make an arm answer would change `qip-optimization-engine`'s policy
  against ADR 0150.

  Decided:
  - The router's committed policy stays as it is.
  - The later-cycle path is proven through `Platform::with_hedge_router`.
    It can attach a router but cannot change the plan acted on. A
    `run_cycle` test there shows cycle 1 storing a candidate and cycle
    2 judging and journalling it. Lane B23 built that at 9679d69.
  - The reader build work "make a non-classical hedge answer reachable
    on committed config" is withdrawn by this decision.
  - The ADR 0134 slice note is a protected-path patch. Applying it is
    a release-step act.

  Review: none needed. It keeps the committed policy and the classical
  baseline as they are. Rows: R12-RISK-9049.
- **33.325** A replayed or tape-fed engine's Risk Brain card carries the
  provenance its stream declares. A replay is never promoted to market
  data (R12-RISK-4094). Today, replay- and tape-fed engines
  (`EvolutionEngine::new`) register no card. Their adapter declares no
  provenance, and stamping one would be a guess.

  The tree already answers what a replay is. `StreamProvenance` in
  `qip-market-ingestion` says replayed bytes are the recording
  author's word, not a vendor's, and ADR 0057 resolves a `Replayed`
  stream to its own door.

  Decided:
  - The card's provenance is derived from what the engine's stream
    declares:
    - a live, catalogue-admitted stream is market;
    - the synthetic arm is synthetic;
    - a `Replayed` stream is a distinct replayed class, never market
      and never synthetic.
  - An engine whose stream declares no provenance cannot be
    constructed. It is refused, not given a default. Principle 4 says
    a type holds this better than a runtime check.
  - Tests: one per arm. Mutations:
    - map `Replayed` to market, and a test fails;
    - give the engine a default provenance, and the test that an
      undeclared stream is refused fails.

  Review: none needed. It applies ADR 0057's existing rule to the card.
  Rows: R12-RISK-4094.
- **33.326** Concentration is not weakened to make promotion reachable
  on the deployed configuration (R12-GOV-6116). The readers on
  6251891b9 refuted lane B23's COMPLETE claim. The eligibility seed
  exists and the alpha family is declared. But `StrategyFactory::promote`
  runs only when concentration is sufficient, which needs at least two
  independent vendor sources. The deployed deep brain's only source is
  the synthetic exchange, counted as generated. So every sweep is held
  back, and on committed configuration promote never consults the
  register.

  The readers offered two ways out. Neither is taken:
  - Admitting the synthetic or replayed source as an independent
    source would weaken a control that exists so a strategy backed by
    one source is never promoted.
  - Committing a second vendor source needs a vendor licence and an
    egress path. That is outside the repository, so it cannot be made
    true by a change here.

  Decided:
  - The row's acceptance is its own statement: each of the five
    subject kinds has an eligibility record, and an absent record
    refuses.
  - The positive promotion case is proven through the deployed
    assembly (`reference::node_assembly` or the equivalent root), with
    a second independent admitted source injected by the test only.
    The test asserts that promote consulted the seeded register and
    admitted the candidate, and that removing a seed record refuses
    it. The committed configuration is not changed.
  - Mutations:
    - drop `.with_alpha_family`;
    - force concentration sufficient unconditionally, and the
      committed-config test that every sweep is held back fails;
    - remove the XSIM seed record;
    - move an expiry into the past.
  - On the deployed configuration, promotion waits on a vendor
    connector, which is external. That wait is not a gap in
    eligibility, and the row does not wait on it.
  - The ADR draft is numbered at release (33.287).

  Review: none needed. It keeps the concentration control at full
  strength and proves the eligibility path without it. Rows:
  R12-GOV-6116.
- **33.327** The plan.yml exposure that 33.319 left open is answered by
  33.321 (R12-SEC-9068, R12-CICD-9103). The 33.319 security read found
  that plan.yml, run on push from a branch's own copy, could mint the
  plan identity's credential. Under 33.321, plan.yml is
  `workflow_dispatch` from the default branch alone, and every member
  is keyed on the workflow file at `refs/heads/main`.

  An independent security read on 6251891b9 returned CLOSED-ON-APPLY.
  It left one residual: plan.yml checks out the dispatched branch and
  runs Terraform under the plan identity, which reads state. A
  person-authored head, or an earlier person-authored commit, still
  runs with state read. That residual is stated in the release step
  and the ADR draft. It is not hidden.

  Decided:
  - The reader build work "land the 33.319 security read as its own
    decision before 9068 is deploy-ready" is met by this entry.
  - The release step lists the `modules/cicd` apply first among the
    identity changes, in dev, test and stage. Until that apply, the
    exposure stands.

  Review: the 2026-12-12 security read, as above. Rows: R12-SEC-9068,
  R12-CICD-9103.
- **33.328** At apply, the running round's lane manifest and the lane
  trailer's start instant come from one committed command, not from
  hand edits (R12-CICD-9083, refining 33.320). The readers on
  6251891b9 refuted the row:
  - after the patch, `scripts/lanes/round-wave1204.json` does not
    exist;
  - `trailer_required_after` stays the placeholder;
  - so the release step asked the owner to produce both by hand;
  - decision 33.56's release-step line still names
    `l9-CICD-9083.patch`, which no longer applies.

  Decided:
  - `scripts/lanes/generate-round.mjs`, shipped in the 9083 patch,
    gets an apply mode that writes both outputs in one run:
    - the manifest for the round running at apply;
    - `trailer_required_after` set to the instant of the run.
  - The release step's act is that one command, followed by the
    validate and completeness tests.
  - A test runs the command on a Scratch tree and asserts three
    things: the manifest validates under `agent-lanes.mjs`, it names
    every merged lane, and the instant is a past ISO instant.
  - Mutations, each of which must fail `agent-guard.test.mjs`'s "the
    committed policy turns the lane trailer on":
    - a future instant;
    - null;
    - the placeholder left in place.
  - 33.56's line in `wave1210-decisions.json`, and the rendered release
    step, name `l6-cicd-9083-lane-manifest.patch`.

  Review: none needed. A scripted act replaces a hand edit, and
  nothing is eased. Rows: R12-CICD-9083.

  Also recorded here: the MODEL-10084 readers' first build item, to
  author and commit a first pack, is withdrawn by 33.297. A person
  writes that pack as a release-step act. Their trust-bundle item is
  the 33.259 post-apply hunk, rendered after the artefact_signing
  apply, which is also a release act. The item still owed is a test
  that the 33.190 download command matches the upload step's
  repository, package and version strings.
- **33.329** The credential-workflows patch's OIDC reader fails closed on
  any `permissions` syntax it does not parse, rather than listing YAML
  forms one at a time (R12-SEC-9068). Three reader passes have each
  found a form `requestsOidcToken` missed:
  - a flow map without spaces;
  - an anchored `write-all`, an alias, and a multi-line flow map;
  - on 2026-12-12, a merge key (`<<: *x`), a quoted `"permissions":`
    key, and a `!!str` tag.

  A list of known evasions can always be extended by a reader, so each
  pass reopens the row without making the guard any stronger.

  Decided:
  - The reader accepts exactly two shapes of a `permissions` value:
    - a plain block map of unquoted scalar keys and values;
    - a plain single-line flow map.
  - Anything else under a `permissions` key, at any level, counts as
    requesting an OIDC token, so the workflow is refused to agents.
    That covers anchors, aliases, merge keys, tags, quoted keys,
    multi-line flow, and any value that is not a scalar or one of
    those maps.
  - Any key that is not a plain `permissions` but quotes it counts the
    same way.
  - Tests: one fixture for each class named above, plus a fixture of
    syntax the reader has never seen, which must be refused.
  - Mutation: make the reader admit unparsed syntax, and the
    never-seen fixture fails.
  - A workflow that legitimately needs one of these forms is rewritten
    into a plain map. That costs nothing, because no committed workflow
    uses one.

  Review: none needed. It turns a deny-list into a fail-closed reader,
  which can only refuse more. Rows: R12-SEC-9068.
- **33.330** What the readers may ask of R12-MODEL-10084 and R12-CICD-9083
  after 33.297 and 33.328.

  MODEL-10084:
  - The first model pack stays a release-step act by a person (33.297).
    It is not build work.
  - The readers asked for a premise test that at least one pack is
    committed. That test is rejected. It would fail on today's correct
    state, where no pack exists and the publish workflow refuses. A
    test that fails on the restrictive state guards nothing.
  - The trust bundle is rendered after the artefact_signing apply
    (33.259). The release step's 33.259 and 33.190 lines must name the
    exact render command and the file it writes.
  - The lane records each mutation it ran.

  CICD-9083:
  - The manifest and the instant are produced at apply by the one
    command 33.328 names.
  - The readers asked for a committed manifest with a concrete instant
    instead. That request is withdrawn, because it would reverse
    33.328.
  - Their other items stand:
    - a cargo test that applies the 9083 patch on a Scratch copy and
      runs both node suites there, asserting `# fail 0`;
    - a node test that fails when a path group has no lane owner;
    - mutations of `applyRound`'s shallow-clone refusal, of its
      refuse-and-write-nothing path, and of per-commit pull-request
      judging;
    - an apply-mode test that does not depend on a moving previous
      manifest.

  Review: none needed. It keeps 33.297 and 33.328 as decided. Rows:
  R12-MODEL-10084, R12-CICD-9083.
- **33.331** The execution node authenticates to the event-fabric broker
  with mutual TLS and its producer token both. mTLS does not replace the
  token (R12-SEC-9128). Lane B23 found the gap. A node with
  `QIP_FABRIC_URL` set and no `QIP_FABRIC_TOKEN` refuses to start,
  because `outbox::FabricSettings::read` requires one bearer token per
  producer, and no template provisions one.

  B23 offered letting mTLS admission replace the token on this hop.
  That is refused. It removes one of two independent checks to save a
  secret, and a code change outside the lane would carry the weakening.

  Decided:
  - Each cell's producer token is a Secret Manager secret,
    `qip-fabric-token-<cell>`.
    - Only the node's service account may read it. The grant is
      `secretAccessor` on that one secret.
    - The startup script fetches it to tmpfs and sets
      `QIP_FABRIC_TOKEN_FILE`, which `qip_core::secret` already reads.
      It is never an environment value (ADR 0024).
  - The broker keeps only the token's SHA-256, in its existing
    identities file (`<identity> <sha256 of its token>`). So the broker
    holds no secret for this hop.
  - Generating the token and adding it as the secret's first version
    is a release-step act. So is writing its hash line into the
    broker's identities file. The release step names both commands.
  - Tests:
    - the node template fetches the secret to tmpfs and exports only
      the `_FILE` name;
    - the grant names only the node's account;
    - the broker's identities file format is unchanged.
  - Mutations:
    - export the token value instead of the file;
    - grant the broker's account too;
    - drop the fetch.
  - These are protected-path changes, so they ship as patches under
    `docs/blueprint/lanes/`.

  Review: none needed. It adds a secret and a narrow grant, and keeps
  both checks. Rows: R12-SEC-9128.
- **33.332** The node-to-broker network path is declared through the
  trust-zone model, not as an ad hoc firewall rule (R12-SEC-9128).
  `modules/trust-zones` already sanctions execution to control-fabric
  for publishing. Dev declares no `execution` zone, and the node sits
  on its own Reflex-network subnet.

  Decided:
  - Dev's `trust_zones` gain an `execution` zone. Its CIDR is the
    node's Reflex subnet, read from the same value the network module
    builds that subnet from, not typed twice. The permitted path then
    comes from the module's sanction.
  - `fabric.tf` gains no rule of its own. The trust-zone module stays
    the one source of which zone may reach which, as ADR 0010 sets
    out.
  - Test: after the release patches, the `execution` zone's CIDR
    equals the node subnet's CIDR, and the broker's ingress admits
    that zone on the broker port only.
  - Mutations:
    - change the CIDR;
    - widen the port;
    - drop the path.

  Review: none needed. It uses the sanction the module already
  carries. Rows: R12-SEC-9128.
- **33.333** The lane manifest's path groups that no role may edit stay that
  way (R12-CICD-9083). They are `apps/*/src`, `Cargo.lock`, `data/**` and
  `.github/rulesets/**`. Lane B83's path-group test reads these four as
  refused to every agent: every changed file has exactly one lane owner or
  is named not declarable, and these four have no owner.

  Giving any of them a lane owner so the test reads "covered" would let an
  agent role edit a composition root, the lockfile, the data domain or the
  merge rules. That eases a control, so it is refused. A change to one of
  these paths is made by a person, as the manifest's release step says.

  Review: none needed. It keeps the restrictive reading. Rows:
  R12-CICD-9083.

- **33.334** Decision 33.124 stands as written: prod declares one event
  fabric broker (R12-FABRIC-8004, R12-FABRIC-8096). Lane B85 recorded
  33.124 as five brokers in three zones and proposed three in its place.
  33.124 says one broker: one address, one zone, managed_log null, no
  Spanner settings. Its five-broker figure is the priced ceiling, not the
  set to declare.
  - The prod tfvars patch that 33.124 describes is lane work. It is the
    patch R12-FABRIC-8004 waits on, with the deploy.yml qip-fabricd and
    qip-ledgerd matrix entries of 33.134.
  - The row's check, a production plan containing broker instances, is
    run by a person with the prod tfvars at release. infra.yml and the
    deploy gate keep refusing prod; no plan-only path for prod is added.
  - Three prod brokers stay with R12-FABRIC-8096. That row waits on the
    europe-west2 residency review ADR 0393 requires.

  Review: none needed. It reads the record as written and adds nothing.
  Rows: R12-FABRIC-8004, R12-FABRIC-8096.

- **33.335** Dev's event fabric gets three brokers in three zones, with the
  managed log on its own database in the one nam3 instance (R12-FABRIC-7136,
  R12-FABRIC-8076, R12-FABRIC-8092). This prices item (3) that 33.121
  deferred, for dev only.
  - Addresses 10.0.36.10, .11 and .12, in us-east4-a, -b and -c, are
    written as the 33.121 tfvars hunk after lane B23's broker patch (33.14).
  - The managed log is a separate google_spanner_database carrying
    infrastructure/event-fabric/spanner.ddl. It rides the instance
    modules/data creates (33.121, 33.122), so it adds no processing units.
  - The broker's service account gets roles/spanner.databaseUser on that
    database only. The broker reaches Spanner through an egress proxy
    beside it, rendered from the infrastructure/egress bootstrap the
    execution node already runs, not through open egress. The broker
    template installs no proxy today, so adding one is lane work.
  - Ceiling: USD 570 per month for the three broker VMs, at the
    deploy-brief estimate of USD 155-190 per broker that 33.174 cites.
    The database is inside 33.121's ceiling. Everything stays off by
    default and is spent only when the owner deploys.

  The Terraform for the database, the grant and the egress is lane work.
  The tfvars hunk is a protected patch at release. A post-deploy check
  stops the leader and shows the quorum elect another.

  Review: none needed. It is reversible, off by default and capped.
  Rows: R12-FABRIC-7136, R12-FABRIC-8076, R12-FABRIC-8092.

- **33.336** The peer mesh's clock bound keeps the binary's refusing default
  until it is measured on the deployed pair (R12-MESH-1018, R12-MESH-1074
  and the other MESH rows of 33.174). clock_bound_ms stays null, so the
  5 ms default holds and only refuses.
  - The release step measures the deployed pair's p99 one-way clock offset
    over the shadow period.
  - It then writes clock_bound_ms as that figure rounded up to the next
    millisecond, as a protected tfvars patch.
  - Nothing widens the bound before a measurement exists. A bound set from
    a guess would admit frames the cell cannot order.

  Review: none needed. It keeps the restrictive default.

- **33.337** The second dev node is written but held, by a per-node flag
  (R12-MESH-1018 and the rows of 33.174). Root execution_nodes gains
  `held = optional(bool, false)`, because execution_nodes_enabled is one
  flag and node-enable would otherwise create the second node too.
  - chicago-1 is written held: us-central1-a, subnet 10.68.0.0/20,
    fronting addresses 10.67.0.10 and 10.68.0.10, port 7441,
    region_allocation "1" (the most restrictive positive value, marked
    delegated), and the same owner-filled boot image placeholder as
    newyork-1.
  - The flag only removes machines from a plan.

  Lane B85's peer-mesh patch writes this, ordered after node-enable,
  R12-EXEC-5075 and R12-SEC-9128. The peer-name defect B85 found, that a
  CAS certificate name is also used as the frame's sender tag, is lane
  B108's build work. No MESH row is ready to release until it is fixed.

  Review: none needed. It follows 33.174 and only narrows a plan.

- **33.338** The execution node reaches the event-fabric broker through a
  second broker interface on the Reflex network, off by default. Until that
  path is built, no node is wired to the broker. This amends 33.332 and
  withdraws its execution trust zone (R12-SEC-9128).

  Lane B23 found 33.332 could not hold. Its findings were checked against
  the tree:
  - The node is on the qip-<env>-reflex network and the broker's one
    interface is on qip-<env>-fabric. modules/network joins them with no
    peering, hub or spoke.
  - A trust-zones path writes firewall rules on each network. It cannot
    route between unpeered networks, so it would read as a permitted route
    to nothing: the control-that-reads-as-protection failure.
  - The zone's own subnet would duplicate the node's on the same network,
    which GCP refuses at apply.

  The ruling:
  - Now: nodes carry fabric = null, so no QIP_FABRIC_* line is written.
    Module support, the per-cell token secret, the tmpfs fetch and the
    broker's identities file (33.331) stay.
  - The design: the broker gets a second interface on a dedicated
    broker-access subnet on Reflex, in its own region, owned by
    modules/event-fabric-broker. It must not overlap any node subnet.
  - The broker keeps can_ip_forward = false, so it cannot carry traffic
    between the two networks.
  - Reflex admits tcp 9200 to that interface from the execution nodes'
    service accounts and nothing else. The interface sends nothing but
    return traffic. A test pins each of these.
  - QIP_FABRIC_URL is written only when the path is enabled.
  - Peering and a Network Connectivity Center spoke were not chosen. Both
    join whole networks, and 33.174 prices the hub separately.

  An ADR draft records what this changes about the network partition: one
  port, one direction, no forwarding. The enabling tfvars is a protected
  patch at release.

  Review: none needed. The interim state is the restrictive one. The design
  admits one port from named identities and is off by default.
  Rows: R12-SEC-9128.

- **33.339** qip-api reaches qip-ledgerd's read API over mutual TLS. qip-api
  originates the TLS itself through rustls (qip-tls). qip-ledgerd keeps its
  one mutual-TLS listener and admits qip-api's identity as a read-only
  requester. This settles the open question lane B23 recorded on
  R12-CAPITAL-4086.

  The two options B23 named, and a third, were weighed against ADR 0112:
  - **A second, read-only listener on qip-ledgerd** reachable over Cloud
    Run's VPC path. Refused. It relaxes the ledger's listener to admit a
    caller, which is the direction principle 3 forbids.
  - **qip-api's egress sidecar originates the mutual TLS.** Not chosen. The
    workload key would sit in a second process and its configuration, and
    the sidecar exists to carry plaintext HTTP/1.1 to outside hosts, not to
    hold the platform's workload identity.
  - **qip-api originates it through rustls.** Chosen. This is the mechanism
    ADR 0112 already gives Compute Engine processes, extended to this one
    Cloud Run to Compute Engine hop:
    - a short-lived CA Service certificate for qip-api's service account;
    - the key generated in memory;
    - the SAN constrained to that identity;
    - no plaintext fallback.

  Until the hop is applied, QIP_LEDGERD_URL stays unset, which is the
  restrictive state 33.35 already holds. qip-api's banner keeps saying the
  balance is NOT READ.

  The ADR draft adds the hop to ADR 0112's table. The dev tfvars line is
  33.35's protected patch, ordered after 33.17's ledgerd patch.

  Review: none needed. Nothing is relaxed. The interim state is the one
  already committed.
  Rows: R12-CAPITAL-4086, and through it R12-LEDGER-10041, R12-ARCH-7135
  and R12-FABRIC-9182.

- **33.340** For R12-CAPITAL-4085, an agent that abstains on every cycle for
  want of an input field does not count as a competing capital plan.

  The round-52 callers reader found the society's plumbing, recording and
  settle-by-minimum are real. But on the committed configuration eight or
  nine of the ten agents abstain on every cycle:
  - Treasury, liquidity, funding, leverage, collateral, venue-allocation and
    tax-aware are hard-coded to abstain, with no input field to read.
  - Region needs a mesh no committed environment configures.

  The ruling:
  - Each agent reads the figure the tree already holds for it, and abstains
    by name only when that figure is absent.
  - No figure is invented (decision 28).
  - Region gets either a no-mesh source for its cell ceilings or an ADR
    draft saying it abstains on a no-mesh deployment, pinned by a test.
  - The requirement's wording is not changed to make constant abstention
    pass.

  Lane B28 builds it before its other rows.

  Review: none needed. This holds the requirement to its own words.
  Rows: R12-CAPITAL-4085.

- **33.341** For R12-LEDGER-10185, the custody halt travels by pull, not
  push. Before every cycle qip-api reads qip-ledgerd's custody-halt outbox
  over the 33.339 link, sends each halt through `MeshBackbone::halt_cell`,
  and acknowledges a halt only when the mesh answered that it was carried.
  This settles the blocker lane B23 raised on its pushed intake.

  The push intake cannot be deployed. qip-api runs on Cloud Run, whose front
  end terminates TLS and exposes one container port. No client certificate
  reaches the container, and a second listener is unreachable from the VPC.
  So qip-ledgerd cannot reach an intake on qip-api over mutual TLS.

  Three options were weighed:
  - **Pull over the 33.339 link.** Chosen. It adds no inbound path to Cloud
    Run, no second listener and no new identity. `halt_cell` and the checks
    in `halt_intake::accept` carry over unchanged.
  - **Push authenticated by a Google-signed ID token.** Not chosen. qip-api
    would need RS256 verification against Google's keys, a crypto path that
    needs its own ADR under ADR 0109. The Cloud Run invoker list alone would
    also admit the console.
  - **Defer the carrier until qip-api runs off Cloud Run.** Not chosen. It
    leaves a ledger halt with no carrier at all.

  Pull has two costs, and both are stated here rather than hidden:
  - A halt waits up to one cycle before it is sent. This is the accepted
    price of keeping the ledger's listener closed to callers.
  - 33.339 admitted qip-api as a read-only requester. This amends it to
    admit exactly one write as well: an acknowledgement of a halt key that
    the mesh answered as carried. It is the only write qip-api may make.

  The acknowledgement is bounded so that it cannot erase evidence:
  - It is appended to the ledger's own record and deletes nothing. There is
    no DELETE route.
  - It names one halt key. An acknowledgement for a key the outbox does not
    hold is refused, and a repeated one changes nothing.
  - The ledger keeps offering every halt that has no acknowledgement.
  - The ledger publishes the age of its oldest unacknowledged halt, so a
    halt that is not being carried shows as a number rather than a silence.

  A failed outbox read is handled exactly as a failed balance read on the
  same link. It is never skipped silently, and nothing is acknowledged on a
  cycle that could not read the outbox.

  Lane B23 converts its committed intake. It removes the inbound listener
  and QIP_HALT_INTAKE_ADDRESS and QIP_HALT_INTAKE_ADMITTED_PEERS, so no
  surface ships that can never be deployed. It keeps `halt_cell`, the
  validation and their tests. The mutual-TLS intake test goes with the
  listener it tested, and a test of the pull path's validation replaces it,
  mutation-verified.

  The qip-ledgerd half is two routes on the existing read API: the outbox
  (GET) and the acknowledgement (POST by key). Both admit only qip-api's SAN.
  B23 writes it as a patch for lane B28, which owns the crate.

  Until the 33.339 hop is applied, QIP_LEDGERD_URL stays unset and no halt
  is carried. That is the state already committed.

  Review: none needed. No listener is opened. The one write admitted cannot
  delete or rewrite, and the delay is stated.
  Rows: R12-LEDGER-10185.

- **33.342** For R12-CAPITAL-4086, the switch that lets qip-api read the
  ledger is built now behind an off-by-default ledger-reads flag. Only the
  flip is left for release. This settles the shape lane B23 asked about for
  33.35's patch.

  The flip cannot be a single tfvars line:
  - qip-api's Cloud Run environment is the committed GitOps manifest,
    `infrastructure/gitops/envs/dev/api.yaml`, kept in parity with
    catalogue.tf.
  - The flip needs QIP_LEDGERD_URL, QIP_TLS_MODE=cas, the three QIP_CAS_*
    values and QIP_TLS_TRUST_ROOTS_PATH, which CasSettings requires.
  - The trust-roots mount is named by a content hash of pool certificates.
    Those certificates exist only after SEC-10054's apply.
  - A private DNS answer for the ledger's SAN host is needed, and dev's
    permitted_paths needs the application identity reading the ledger on
    8090.

  The ruling:
  - Lane B23 builds the catalogue, GitOps and DNS wiring in-tree now. Every
    piece is gated on the flag, and with the flag off nothing renders.
    Tests pin both states.
  - The flip is a protected patch, written now:
    - the dev manifest values;
    - dev's permitted_paths;
    - the manifest_wiring change.
  - A manifest committed to main is a deployment once Argo CD syncs it, so
    the manifest flip stays a release act even though the file is not on
    the protected list.
  - Any value that exists only after an earlier apply, such as the
    trust-roots content hash, is filled at release by a committed command.
    The release step names that command and orders it after SEC-10054. A
    test proves three things: the patch applies, the hash is its only
    unfilled field, and the command fills the field from the applied
    certificates rather than from a value typed in.
  - B23 writes its release-step text as a separate file beside its record.
    The orchestrator folds it into wave1210-release-step.md, which another
    change is editing.

  Under decision 33 the row is a ready-to-release candidate once the wiring
  and patch are built and both readers uphold them.

  Review: none needed. Nothing is enabled. The flag is off, and the flip is
  the release act it already was.
  Rows: R12-CAPITAL-4086, and through it R12-LEDGER-10041, R12-ARCH-7135
  and R12-FABRIC-9182.

- **33.343** For R12-FABRIC-10077, the mesh spine is served on qip-api's one
  Cloud Run port, keyed by cell in the path, and the node calls it over TLS
  as an IAM invoker with an ID token from its own metadata server. A
  per-cell mesh token binds each lane to its cell. This answers the
  2026-12-12 callers refutation (round 57): the only spine sender,
  `MeshBackbone::open`, binds one listener per configured cell, and a Cloud
  Run service publishes one port. The address carried the cell only because
  the mesh client replaces the URL path; nothing authenticated the caller.
  33.126 stands, and nothing touches control.local.

  Three designs were weighed by an independent judge panel:
  - Keyed spine on qip-api's port, invoked over IAM. Chosen. ADR 0112's row
    for a call into Cloud Run is exactly this, and it needs no peering, no
    new firewall rule and no second port: the node's google_apis rule
    already admits tcp 443 to the restricted VIP, and the node already calls
    a Google endpoint over TLS with pinned roots.
  - A spine relay inside qip-fabricd. Not chosen: no environment declares a
    broker, it needs a broker interface on the Service VPC, and it makes a
    cell's capital renewal depend on a broker host, which ADR 0128 refuses.
    Its literal form, spine frames on a broker stream, is a second control
    carrier that 33.126 forbids.
  - qip-api dials each node over mutual TLS. Not chosen: it puts the
    execution node on the Service VPC beside the public-edge zone and needs
    a load balancer and a reply route the boot image does not have.

  The ruling:
  - The node polls and publishes on `/v1/mesh/cells/<cell>/`. The cell must
    match the node-id grammar; an unknown cell answers 404 and reaches no
    inbox. The prefix lies outside `/api/v1`, so the console gateway cannot
    name it.
  - The ID token rides `x-serverless-authorization`; Cloud Run's front end
    checks and strips it, so qip-api verifies no Google token and 33.341's
    RS256 objection does not arise.
  - Each cell's mesh token lives in Secret Manager as
    `qip-mesh-token-<cell>`, readable only by that node's account, fetched
    to tmpfs as 33.331 does. qip-api keeps only its SHA-256 and refuses a
    request whose token does not match the path's cell before any inbox is
    read. IAM does not replace it, for 33.331's reason: two checks.
  - A delta is accepted only if its cell equals its lane's cell. That
    authenticates the up direction at the hop, not end to end.
  - Authority is unchanged. Grants, policy payloads, halts and hedges are
    still accepted only by the cell's own `verify_with`.
  - Fail closed: a plaintext peer is refused outside local; a failed token
    read sends no request; a cell that cannot reach the centre keeps trading
    inside its envelope (ADR 0008).
  - In keyed mode the centre binds no per-cell listener. The loopback
    capital feed stays, so no remote caller can publish into a capital
    inbox. qip-api runs as exactly one instance while it serves the spine.
  - Two defects that exist today are fixed first, each test run against
    today's code to record the failure: a restarted centre's inbox starts at
    position 0 so an old cursor discards the new instance's first frames
    (the inbox gets a position floor), and the capital and policy downlinks
    keep separate cursors on one inbox (the node reads once per tick and
    feeds both).
  - A capital grant leaves the spool only once the lane acknowledged it,
    and unreleased grants are republished to a new inbox instance.
  - 33.341 is amended: the ledger's acknowledgement of a custody halt waits
    until that lane's delta reports the cell halted after the halt's issue.

  Decided for the owner under decision 33, so nothing waits on a question:
  - Capital durability. The spool sits on qip-api's own `KeyValueStore`,
    which is whatever `QIP_STORAGE_TARGET` names; dev runs `memory` today
    for every qip-api fact, not only this one. This ruling does not change
    the storage target, and the target's durability belongs to the rows
    that own it. What this row owes is that an instance loss is
    recoverable: release on acknowledgement plus republish, with the cell's
    envelope expiry as the fail-closed floor. The ADR records that ADR
    0128's equivalence holds only on a durable target.
  - The node-to-API path is absent from the §46.1 adjacency list. It crosses
    Google's front end, not a VPC route, so a zone rule would route nothing.
    It is recorded in the new ADR as not a VPC adjacency, and the list is
    not edited.
  - `ControlConsumer` keeps no production caller and is pinned there by the
    new `spine_carrier` suite.
  - Cadence (nothing drives POST /cycle on a clock) and per-delta signatures
    are outside this row and are not built under it.
  - The node's `central_plane` egress rule, which names ranges a Reflex node
    cannot route to, is narrowed in a separate change.

  Build and release:
  - Libraries (qip-transport, qip-storage, qip-mesh, qip-edge), two new
    acceptance suites, and the off-by-default run.app zone and mesh-token
    secrets are built now.
  - The changes under `apps/*/src` (qip-api mesh, web, main, halt_intake;
    qip-edge-node mesh, main) are patch files a person applies, under 33.56
    and 33.333, each proven to apply and pass in a scratch copy.
  - A new ADR claims its number in the index first, in its own commit.
  - Release acts: apply the patches; generate each cell's mesh token and
    hash by committed command; the protected manifest and catalogue patch
    (QIP_MESH_SERVE=keyed, min = max = 1, node invokers, hash-file mount);
    the dev plan shown with `execution_nodes_enabled` false and then true;
    artefact signing applied and the trust bundle committed before
    2027-01-31; and release proof of the private run.app answer, 200 with
    and 403 without an ID token, another cell's token refused, the run.app
    chain ending at a pinned GTS root, a grant, policy and halt verified at
    the cell within one cycle plus one second, and one qip-api instance.
  - The requirement's literal clause, a Fabric P0 stream, stays read by the
    spine under 33.126; the wording is not changed. Under decision 33 the
    row is a ready-to-release candidate once the build lands and both
    readers uphold it.

  Review: needed and recorded. It amends 33.341, withdraws the qip-fabricd
  carrier clause of 33.14 and 33.176, and rests on three Google behaviours
  the tree does not record (internal ingress from a same-project VM through
  Private Google Access, `*.run.app` on the restricted VIP, and the run.app
  chain); release proof confirms each or this ruling falls. Nothing is
  enabled meanwhile, and `execution_nodes_enabled` stays false.
  Rows: R12-FABRIC-10077.

- **33.344** For R12-CAPITAL-4085, the tax-aware capital agent reads the
  paper book's lots under a declared holding-period test, and no tax rate.
  The round-60 callers reader refuted the rework because `TaxAware` abstains
  on every cycle on every committed configuration, which 33.340 says is not
  a competing plan, and ADR 0229's acceptance of that abstention predates
  33.340.
  - The kernel's default desk declares its lot selection with a
    `HoldingPeriodTest` for its jurisdiction, from a cited statute and not
    from an estimate: for the United States, 26 U.S.C. § 1222, where a gain
    is long-term when the asset was held for more than one year. The
    boundary must match the statute's "more than", and a test pins the day
    either side of it. Decision 28 is kept: a holding period is a statute
    fact, not a rate, and no rate is introduced.
  - `TaxAware` submits a line on every cycle where that declaration exists.
    With no short-term unrealised gain in the book, its line is the
    unconstrained one, which is a plan and not an abstention. With
    short-term gains, its line narrows so that capital is not raised by
    realising them before they turn long-term.
  - It abstains by name only where the desk declares no holding-period
    test, and the default configuration declares one, so the default cycle
    never abstains.
  - The central test asserts each of the ten agents' outcomes, Survival and
    TaxAware included, with a mutation per arm.
  - ADR 0229's acceptance of tax-aware abstention is superseded for the
    default desk by this decision. The ADR is not edited; a new ADR draft
    may record it.

  Review: none needed. It replaces an abstention with a sourced input and
  eases no control. Rows: R12-CAPITAL-4085.

- **33.345** For R12-COVERAGE-5104, an event contract is priced only from a
  print on the simulated exchange (ADR 0658 decision 3), and an operator
  declares its outcome through one authenticated qip-api route. Lane B28
  reported that the kernel has no source for an event-contract print and
  that no record names the route or the identity it admits.
  - **The print source is the simulated broker's own fills.**
    `Platform::observe` refuses, and records as a problem, a Quote, Tick,
    Trade or Book on an event contract from any venue other than the
    simulated broker's. A print from elsewhere is a price the platform
    cannot attribute to the exchange decision 3 names.
  - **Order pricing is bound to that print.** `order_for` refuses an
    event-contract order whose price differs from the last price the
    simulated venue printed for that contract, which is its last fill.
    Before the first print, the only admitted price is the universe
    record's synthetic reference mark.
  - The existing `asset_classes` event tests order at arbitrary prices.
    They change their inputs to order at the mark or the last print. Each
    keeps every assertion it makes today, and a new test pins each refusal
    with a mutation.
  - **The route is `POST /api/v1/event-contracts/:contract/outcomes`**, at
    `required_role: Role::Operator`. It takes `occurred` and `outcome_at`
    in the body and nothing else. The declarer is the authenticated
    operator's subject, carried as `OperatorIdentity::verified` exactly as
    the other mutating operator routes carry it (the eligibility, inflow
    and registration-approval routes), and is never read from the body. The
    route calls `Platform::declare_event_outcome`. It is entered in the
    route table and its routes document, so discovery and the OpenAPI
    generator read it.
  - `declared_outcomes` is rebuilt from the journal at restart, so a
    restart cannot pay one outcome twice.
  - The qip-api half changes `apps/qip-api/src`. Under 33.333 the lane
    writes it as a patch file and proves it on a scratch tree, with the
    route test and its mutation run there.

  Review: none needed. Every clause narrows what is admitted, and no
  control is eased. Rows: R12-COVERAGE-5104.

- **33.346** For R12-LEDGER-5006, the payable is unsettled purchase cash,
  and the committed universe is not changed for a private asset. Lane B28
  reported that the work's committed catalogue `PrivateAsset` record
  conflicts with ADR 0155 decision 19 ("the committed universe stays
  equities"), and that no record defines a pending payable.
  - **ADR 0155 decision 19 stands.** No `PrivateAsset` record enters the
    committed universe or catalogue. The requirement's acceptance is an
    integration test: the state is readable from ledger events after the
    producing event is applied, and dropping the posting fails the balance
    check. A `PrivateAsset` fixture meets it for the unfunded-commitment
    half, through the kernel's commitment producer and a qip-ledgerd
    read-back, with that mutation.
  - **A pending payable is the cash a filled purchase owes until it
    settles.** The kernel records it as a ledger obligation at the fill,
    dated by the instrument's settlement convention, and releases it at
    settlement. It is not a venue fee, which the simulated venue charges at
    the fill, and not tax, which decision 28 keeps out of the platform.
  - This payable has input on the committed configuration, since every
    equity purchase creates one, so the ledger's obligation path runs on
    the deployed universe and not only on a fixture. A test asserts the
    obligation is readable from the ledger after the fill, and gone after
    settlement, with a mutation per side.
  - Under decision 33 the row is a ready-to-release candidate once both
    halves are built and both readers uphold them.

  Review: none needed. It keeps an ADR decision rather than easing it, and
  adds a recorded obligation. Rows: R12-LEDGER-5006.

- **33.347** For R12-DATA-8120, the slice lane B28 proposed is the one to
  build: a cursor on the knowledge delta, absorbed claims written to the
  in-memory `KnowledgeGraph`, and a mutation-verified integration test
  that drives a fixture source through connector, scout record, parse and
  delta. The test asserts the manifest, hash and cursor, and asserts that
  no payload survives. Secure egress and a transient scout worker are a
  deployment of the scout stage, which R12-DATA-8112 owns. The row claims
  STILL-PARTIAL on 8112 and moves with it.

  Review: none needed. Rows: R12-DATA-8120.

- **33.348** For R12-MESH-1073, a node's stable peer address is a reserved
  internal address held on its machine's `nic0`, not a forwarding rule.
  The work said to reserve an address and put an internal forwarding rule
  in front of the node. qip-acceptance `gcp_placement` refuses that shape
  in three tests: no machine group behind a load balancer, no forwarding
  rule on the execution node, and every backend service states
  `enable_cdn = false`. Lane B108 kept the guard and built the form B21's
  10112 slice proposed.
  - `front_address` is reserved INTERNAL in the node's subnet. A
    per-instance config with `auto_delete = NEVER` binds it to the
    machine's `nic0`, and the group pins it with `stateful_internal_ip`.
    The peer dials the same address across a replacement.
  - A fronted node is replaced by RECREATE with no surge, so it is down
    for the length of a replacement. Under ADR 0008 a cell that cannot
    reach its peer keeps working inside its envelope. This costs
    availability on the peer link only, never a control.
  - The setting is off by default. The dev addresses are in lane B85's
    protected peer-mesh patch.
  - One first-apply check is a release act: the reserved address lands
    on the machine's `networkIP`.

  Review: none needed. It keeps a placement guard rather than easing it,
  and opens no new path. Rows: R12-MESH-1073.

- **33.349** R12-COVERAGE-5101 is a COMPLETE candidate, not a DEPLOY-READY
  one. It does not need a decision-path consumer.
  - Reader r67 upheld the row on callers and refuted it on tests. Its
    build work offered a choice: wire the carry into an opportunity the
    panel sees, or say the arm is fixture-only and change the claim.
  - Decision 14 asks for a carry read from the term structure, not a sized
    order. ADR 0155 decision 19 and 33.346 keep the committed universe at
    equities. So the commodity arm runs on a test fixture until a
    commodity instrument is admitted.
  - No deploy act reaches it, which makes it a COMPLETE candidate.
  - The row text must say plainly that the arm is fixture-only.
  - The remaining tests-lens items stay build work: a consumer-level
    mutation that removes Commodity from `admits_family(Carry)`, and
    citations refreshed against the tree.

  Review: none needed. It narrows a claim and opens no path. Rows:
  R12-COVERAGE-5101.

- **33.350** 33.348 is amended for R12-MESH-1073. The reserved address
  goes on `nic0` through the node's instance template `network_ip`, not
  through a per-instance config.
  - Lane B108 found the per-instance config made a second machine beside
    the group's own.
  - Sizing the group to zero instead fails `gcp_placement`. That guard
    sizes the specific reservation to the group's target, and a template
    that requires the reservation cannot start a machine at zero.
  - So the group stays sized to `node_count`, and `stateful_internal_ip`
    with RECREATE keeps the address across a replacement. Nothing but the
    group creates a machine.
  - `node_count = 0` with a front holds the address and starts nothing.
    Two nodes with a front are refused.
  - The first-apply release act now reads the template's address on the
    machine's `networkIP`.

  Review: none needed. Every guard is kept. Rows: R12-MESH-1073.

- **33.351** R12-CAPITAL-4086's step 6 checks only what dev can produce.
  Reader r68 found that qip-api pulls custody halts in
  `halt_intake::carry`, which runs only when a mesh is configured. Dev's
  `api.yaml` sets no `QIP_MESH_CELLS`, so the two `qip_api_custody_halts_*`
  series would never be recorded there.
  - Step 6 reads the start-up banner and the first cycle's
    `ledger obligations` problem state. It does not read the two series
    on a dev without a mesh.
  - The qip-api series patch stays. Its check moves to the first release
    that sets `QIP_MESH_CELLS` for dev's qip-api, where the carry has
    cells to deliver to.
  - `release_step_series` must refuse a series that a release step reads
    when its recording site sits behind a setting dev's manifest does
    not set. A recording site that exists but cannot be reached is the
    same failure as one that does not exist.
  - The lane adds a qip-api route test that drives `/cycle` with a ledger
    reader and a mesh and asserts both series on `/metrics`.

  Review: none needed. It narrows a check to what can run. Rows:
  R12-CAPITAL-4086.

- **33.352** The spend ceiling for R12-SEC-10013's crawler egress probe is
  $5 a month in dev.
  - Each run of `scripts/probe-crawler-egress.sh` creates two Connectivity
    Tests for each qip-egress service. Today that is api and deepbrain, so
    four tests a run.
  - Google's list price, read 2026-12-13, is $0.15 per test run after a
    small monthly free allowance. So a run costs at most $0.60.
  - The ceiling admits about eight runs a month. The probe runs once per
    release in dev, never in prod. The script refuses prod.
  - Re-read the price before raising the ceiling.
  - The section folds into `wave1210-release-step.md` with its precondition,
    the Network Management API, which is enabled only where a broker or
    ledger is declared.

  Review: none needed. The spend is bounded and dev-only. Rows:
  R12-SEC-10013.

- **33.353** Decision 33.336's p99 one-way clock offset between the two dev
  nodes is measured either by a committed command or by a named owner
  method. The release does not carry it as an unmeasured promise.
  - Reader round 69 found that release step 5 of the peer-mesh section
    asks for the p99 offset, and nothing in the tree computes it. The node
    serves only the nearest round trip.
  - If `/health` or `/metrics` serves the per-peer clock samples, lane
    B108 adds a documented command, or a step in
    `scripts/post-deploy/peer-mesh.sh`, that prints the p99 offset from
    them.
  - If the node does not serve the samples, the release-step section
    states that the offset is an owner measurement and names its method.
    The owner then writes `clock_bound_ms` from that figure, as 33.336
    already says.
  - Either form is enough for the MESH rows' readers. Neither form
    relaxes the 5 ms default, which refuses a cross-region epoch until
    the bound is written.

  Review: none needed. It closes a gap in a release step without changing
  a bound. Rows: R12-MESH-1018, R12-MESH-1190.

- **33.354** The ADR 0035 guard in qip-acceptance `infrastructure.rs`
  (`adr_0035_authorises_one_shadow_node_in_dev_and_none_anywhere_else`)
  moves in a protected release-step patch. That patch applies with the
  peer-mesh dev patch (33.174). It does not move in the tree ahead of the
  superseding ADR.
  - Reader round 71 found that the peer-mesh dev patch declares
    `chicago-1` in `us-central1` as a second dev node. The guard still
    holds dev to at most one node, in `us-east4`, and no patch moves it.
    Applying the release step as written would turn the gate red.
  - Moving the guard in the tree now would admit a second dev node before
    the owner's deploy accepts the ADR that authorises it. That is a guard
    relaxed ahead of its decision, so it is refused.
  - The patch lets dev hold exactly `newyork-1` in `us-east4` and
    `chicago-1` in `us-central1` with `held = true`. Test, stage and prod
    stay empty.
  - `release_step_patches` runs the moved guard's checks against the
    chain-patched tfvars, so the guard and the dev node map cannot drift
    apart again. Both directions are mutation-verified: a third dev node
    fails, and `chicago-1` without `held` fails.
  - The whole qip-acceptance suite runs on the chain-patched scratch tree
    before the rows go back to a reader.

  Review: none needed. It keeps the guard where its decision is. Rows:
  R12-MESH-1018, R12-MESH-1072, R12-MESH-1075, R12-MESH-1190.

- **33.355** Lane B23's change to the deep brain's composition root moves
  as a patch file. It does not enter the tree.
  - The change adds `Operations::journalled_against_reviewed` to
    `apps/qip-deepbrain/src/operations.rs`. It also adds a test in
    `apps/qip-deepbrain/tests/runbook_set.rs`. The test proves the
    journalled node refuses to build against a digest the shipped runbook
    set does not hold.
  - 33.333 makes `apps/*/src` editable by no agent. The lane committed the
    change there anyway (`710634bbe`). The integration merge held both
    files at the integration head.
  - The change is kept, not dropped, in
    `docs/blueprint/lanes/wave1204-B23-R12-OBS-9074-deepbrain-journalled-build.patch`.
    `git apply --check` passes on the merged tree.
  - R12-OBS-9074 is ready to release only with that patch applied at the
    release step. Its readers judge the row against the patched tree.
  - Lane B23 is told that `apps/*/src` changes go to a patch file from
    the start.

  Review: none needed. It keeps the 33.333 boundary and loses no work.
  Row: R12-OBS-9074.

- **33.356** The change-window judgement does not judge teardown's pre-plan
  acts. The exemption holds only while none of those acts changes a core
  resource in the cloud.
  - `infra.yml`'s teardown deletes the Cloud Run services and the GKE
    cluster, then takes the undeletable resources out of state. Only after
    that can it render the destroy plan. The change window judges a
    rendered plan, and a destroy plan is refused while those resources are
    in state, so the order cannot be reversed. Lane B23 pinned it with
    `teardowns_pre_plan_acts_precede_its_destroy_plan_and_window_judgement`.
  - R12-GCP-9120's window covers core resources:
    `core_resource_types` in `infrastructure/change-windows.json`. Neither
    `google_cloud_run_v2_service` nor `google_container_cluster` is one.
  - `state rm` changes Terraform's record and leaves the resource standing,
    even when the resource is a core type declared `prevent_destroy`.
  - Every core resource the teardown destroys is in the destroy plan, and
    the window judges that plan before the apply.
  - The exemption lapses as soon as a pre-plan act could delete a core
    type. Lane B23 adds a test that refuses such an act:
    `teardowns_pre_plan_acts_delete_no_core_resource_type`, mutation-verified.
  - Teardown stays a human dispatch, and `infra.yml` still refuses prod.

  Review: none needed. It narrows a claim to what the window can judge and
  pins the boundary with a test. Row: R12-GCP-9120.

- **33.357** Dev runs three fabric brokers. This settles 33.121's deferred
  item 3 for dev's count only.
  - 33.123 already priced the brokers: USD 190 a month each at the module's
    default shape, so dev's three cost USD 570. 33.121 had deferred the count
    "until priced with a ceiling", and 33.123 is that price.
  - Lane B28's `wave1204-B28-R12-FABRIC-8076-quorum-protected.patch` declares
    three brokers in dev's broker block. That is the count a quorum
    acknowledgement needs to survive one broker's loss, and it is the count
    33.123 lists for dev.
  - Utilisation figures stay deferred under 33.121. They come from the
    deployed brokers, and `scripts/post-deploy/fabric-quorum.sh` reads them.
  - Nothing is spent until the owner deploys. The patch's comment says how
    to strike back to one broker.
  - `managed_log.spanner_database` stays OWNER-FILLS. The managed log's
    database, its grant and the broker's Spanner egress stay with
    R12-FABRIC-7136.

  Review: none needed. It applies a price the owner already recorded. Rows:
  R12-FABRIC-8076.

- **33.358** Lane B81's draft ADR for qip-ledgerd's deployed store is
  numbered ADR 0758, Proposed, for the owner. The draft was
  `docs/blueprint/lanes/wave1204-B81-adr-ledgerd-deployed-store.md`.
  - Lanes do not allocate ADR numbers. The register's highest index row
    was 0757, so the next number is 0758.
  - Its status stays Proposed. Accepting it, which amends ADR 0530 decision
    6, ADR 0010's qip-ledgerd row and ADR 0720 decisions 2 and 3, is the
    owner's act at the release step.

  Review: none needed. It numbers a draft and changes no decision. Rows:
  R12-LEDGER-5011, R12-LEDGER-5013, R12-LEDGER-5018, R12-CAPITAL-4087.

- **33.359** A capital-fabric transfer is booked only on a statement, and
  funding a mandate takes the capital-class attested key. Both rulings are
  lane B25's proposals, adopted as the more restrictive reading.
  - A transfer is booked as `OperationKind::Transfer` only when a venue or
    custodian statement line says the movement happened. ADR 0153 decision
    3 states the same rule for margin.
  - A gate-admitted `TransferIntent` is an approval, not a movement. It is
    never booked. Booking a simulated transfer from an admitted intent
    would put an unobserved movement in the ledger, so that reading is
    rejected.
  - Until a venue states a transfer, no producer is written.
    R12-LEDGER-5010's transfer half stays partial on that stated reason.
  - `Platform::fund_user_as` is the only funding entry point a deployed
    process reaches. It requires the capital-class attested key, so one
    operator's bearer token never funds a mandate. Making funding an
    operational-class act would be a change to the class in
    `attested_intent`'s funding arm, and needs a new decision.
  - The funding route reaches `qip-api` only through
    `wave1204-B25-R12-LEDGER-5010-operator-funding-route-qip-api.patch`,
    which a person applies at the release step (33.333).

  Review: none needed. Both rulings narrow what may be booked or who may
  fund. Rows: R12-LEDGER-5010, R12-RISK-4112, R12-RISK-4114, R12-RISK-4115.

- **33.360** The quote gate admits a quote, a trade or a bar close as an
  observed price. It records a finding whenever it admits on anything but a
  quote. This rules on lane B27's first proposal for R12-RISK-4096.
  - A bar close says a trade happened inside the bar. It does not say a
    quote stands now. So it is not proof of quote availability, and the
    gate does not treat it as one.
  - A quote-only gate would refuse every order on the bar-fed instruments
    production carries. The row's check accepts "a deterministic limit or
    a recorded finding", so the gate keeps both halves:
    - it refuses when the snapshot holds no observed price at all;
    - it records a finding, naming the instrument and the kind of
      evidence, whenever it admits on a trade or a bar.
  - The 134 kernel tests B27's gate refused are fixtures whose snapshot
    holds no observed price. A lane seeds those fixtures with an observed
    price. It changes no assertion, and it records any test whose premise
    the seeding changes.
  - The gate applies only after that lane's tests pass on the seeded
    fixtures. B27's diff,
    `wave1204-B27-R12-RISK-4096-quote-gate.wip.diff`, is the starting
    point.

  Review: none needed. It refuses what was admitted and records what was
  silent. Rows: R12-RISK-4096.

- **33.361** Synthetic tail worlds must lie outside the library on the books
  the test builds, and the composition roots apply the joint-tail reserve.
  This adopts both of lane B27's proposals for R12-RISK-4116, as the
  tightening readings.
  - B27 measured synthetic-1 and synthetic-2 on two books: 0.089 and
    0.075 of equity on the first, 0.175 and 0.188 on the second. The
    library's worst scenario on the same books is 0.121 and 0.241, so
    neither synthetic world is "outside the library's bounds".
  - The lower bound of `SYNTHETIC_AMPLIFICATION` in `qip-survival`'s
    `tail.rs` (now 1.25) rises to the least value at which every
    synthetic world loses more than the library's worst scenario on both
    books. The lane states that value and the measurement in the test.
    The upper bound stays at least the lower.
  - `Platform::set_joint_tail_reserve_applied(true)` is called by every
    composition root that builds a `Platform`, through a patch under
    33.333.
  - Both changes withhold more capital and ease nothing. Redefining
    "outside the library" as the joint world alone would narrow the row
    to fit the code, and is rejected.

  Review: none needed. Both raise the reserve. Rows: R12-RISK-4116.

- **33.362** Signed ledger exports go to their own retention-locked bucket,
  which the ledger owns. They do not go under a prefix of the evidence
  bucket. This rules on lane B27's proposal for R12-LEDGER-8141.
  - Only `qip-ledgerd`'s service account may write to the bucket, as an
    object creator: no delete and no overwrite. That keeps the ledger's
    grant off the evidence bucket, the narrower of the two IAM readings.
  - The retention lock matches the evidence bucket's seven years, so an
    export is kept as long as the evidence that cites it.
  - The bucket is declared in Terraform with the export job's wiring.
    Nothing is created or billed until the owner deploys.

  Review: none needed. It narrows a grant. Rows: R12-LEDGER-8141.

- **33.363** A cell's funding and collateral claims are its pro-rata share
  of the treasury's shortfalls, by named gross. This adopts lane B29's
  first proposal for R12-CAPITAL-9047, as the tightening reading.
  - Funding claim: the cell's share, by named gross, of the unfunded
    requirement in `Treasury::fund_plan`.
  - Collateral claim: the cell's share, by named gross, of the shortfall
    `DomainCoverage::is_call` reports.
  - Reserve floor: shared pro rata by named gross and truncated to a cent.
    B29 built this part.
  - Leaving both claims unclaimed, the status quo, lets every cell spend
    capital the treasury has not funded. A pro-rata claim withholds it.
  - `declare_treasury` gets a composition-root caller through a 33.333
    patch. Until it has one, the floor is undeclared on every deployed
    path, and the row stays partial.

  Review: none needed. It withholds capital. Rows: R12-CAPITAL-9047.

- **33.364** `l1-ledger-5014-chain-opened-wip.patch` is superseded and is not
  applied. Neither `Filled` nor `SourceEvent` gains a `chain_opened` field.
  This adopts lane B29's second proposal for R12-LEDGER-5014.
  - `ChainOpened` already carries `order_id` and the signals.
  - `ledger_lineage::walk_back` and `walk_forward` join on order id,
    journal sequence and digest, including the `Settled` hop.
  - ADR 0429's version move is not needed for this row.
  - A deployed caller for the walk is a `qip-cli` patch under 33.333.

  Review: none needed. It drops an unneeded schema change. Rows:
  R12-LEDGER-5014.

- **33.365** Book ownership follows ADR 0136 as written. This adopts lane
  B29's third proposal for R12-EXEC-1067.
  - A book belongs to the cell of the region that hosts its venue. A tie
    goes to the lowest cell id in sorted order.
  - Ownership moves only by handover, and the old owner's narrower set is
    published first, so the two holdings gap and never overlap.
  - A cell that loses a book on a fresh slot withdraws its resting orders.
    The withdrawal is journaled under the `book_ownership` gate and closes
    each order as a mass cancel, so it reads like a halt's.
  - A fresh slot that omits a book refuses every order for that book,
    reducing ones included.
  - A stale or unproduced slot allows reduce-only orders, which is ADR
    0136's rule.
  - `qip-api`'s `pending_policy` producing the slot, and the node arming
    the switch, are 33.333 patches.

  Review: none needed. It applies an accepted ADR. Rows: R12-EXEC-1067.

- **33.366** The edge node builds its instrument class map from
  `data/datasets/universe.json` at assembly, through a loader the node owns.
  This adopts lane B29's fourth proposal for R12-GOV-6120.
  - An instrument absent from the dataset stays refused under the
    `envelope_product` gate. It fails closed.
  - The loader and the arming change `apps/qip-edge-node/src`, so they are
    a 33.333 patch.

  Review: none needed. An unknown instrument is refused. Rows:
  R12-GOV-6120.

- **33.367** The APAC prod execution node stays held until a residency review
  names its region. This narrows 33.153 and adopts lane B132's first
  proposal for R12-GCP-8035.
  - 33.153 declared three shadow, simulated prod nodes: newyork-1, london-1
    and tokyo-1 in asia-northeast1. The R12-GOV-10004 residency guard
    refuses asia-northeast1. ADR 0393 decision 4 requires a residency
    review before fabric or journal data leaves the US and EU set. 33.174
    had already left tranche B, asia-northeast1, out of dev.
  - Prod's tfvars patch declares newyork-1 and london-1 only.
  - A node outside the US and EU set may be declared only after a
    residency review ADR names the region. Any guard exception is scoped
    to the `execution_nodes` keys that ADR names, and to nothing else.
  - That review is a legal and regulatory judgement about where data may
    sit. It is not written here, and no exception is granted. The row's
    third region waits on it.

  Review: none needed. It refuses a region the guard refuses. Rows:
  R12-GCP-8035.

- **33.368** Prod plans are read through mocked-provider tests until a prod
  project exists. This adopts lane B132's second proposal.
  - `prod-execution-regions.tftest.hcl` plans prod's execution nodes with
    mocked providers and asserts the regions and their recorded rationale.
  - A real `terraform plan` against prod needs a provisioned prod project.
    That is outside this repository, and both workflows refuse prod. That
    half of the check stays external.

  Review: none needed. Rows: R12-GCP-8035.

- **33.369** `qip-ledgerd`'s `/metrics` stays behind mTLS. A post-deploy
  reader gets its own client certificate and no plaintext door. This
  rejects lane B132's fourth proposal, a loopback-only plaintext metrics
  port, as the less restrictive reading.
  - A plaintext port, even on loopback, is a second way in that skips the
    certificate check every other reader passes.
  - The post-deploy driver reads `/metrics` with a client certificate. It
    is issued from the ledger's CA and mounted as a file from Secret
    Manager, like every other credential.
  - Until that certificate and its mount are built, the ledger leg of
    R12-COVERAGE-7184's ambient storm has no reader, and the row stays
    partial.

  Review: none needed. It keeps a control and refuses an easing. Rows:
  R12-COVERAGE-7184.

- **33.370** Lane B132's two ADR drafts are numbered 0759 and 0760. Both
  are Proposed, for the owner. The orchestrator re-read `docs/adr/README.md`
  and `origin/main` before claiming the numbers; the highest in either was
  0758.
  - ADR 0759 is
    `wave1204-B132-adr-specialist-brain-decomposition.md`: the three central
    brains over `qip-kernel` are the specialist-brain decomposition, and no
    further service is split. Rows: R12-ARCH-9012, R12-ARCH-1001.
  - ADR 0760 is `wave1204-B132-adr-prod-execution-regions.md`: production
    declares two disabled shadow execution regions and holds the third,
    amending ADR 0035 for prod only. Under 33.367 the third region waits on
    a residency review. Rows: R12-GCP-8035.
  - The lane drafts stay unchanged beside the new files, so each new ADR is
    an added file. ADR 0035's own status line is not edited here. That edit
    is the protected patch
    `wave1204-B132-R12-GCP-8035-prod-regions-protected.patch`, applied at
    release.

  Review: none needed. Numbering an ADR records a proposal. It accepts
  nothing and relaxes no control.


- **33.371** The partition contexts that main requires are runtime, nodes
  and core. This adopts lane B131's first proposal. It widens 33.61, which
  named runtime and core.
  - The branch-rules test reads the whole test matrix. A partition left out
    of main-integrity.json would be a test job whose failure merges anyway.
  - Requiring one more check tightens the gate and relaxes nothing.

  Review: none needed. Rows: R12-CICD-9101.

- **33.372** A person creates the `qip-build-provenance` Artifact Analysis
  note once, by hand. The pipeline never creates it. This adopts lane
  B131's second proposal.
  - The CI identity gets the right to attach occurrences to that note and
    no right to create notes.
  - A pipeline that could create its own provenance note could also create
    a second one that a reader mistakes for the first.

  Review: none needed. It withholds a right rather than granting one.
  Rows: R12-CICD-10088.

- **33.373** Lane B131's ADR draft
  `wave1204-B131-adr-secondary-registry-ceiling.md` is numbered ADR 0761,
  Proposed, for the owner. This adopts B131's third proposal as the ADR's
  text.
  - A breach of the USD 10 monthly ceiling on dev's secondary registry
    replica turns the replica off. A reviewed diff sets its line to null.
  - The repository and its key are kept, so turning the replica back on
    is a diff, not a rebuild.
  - The orchestrator re-read `docs/adr/README.md` and `origin/main` before
    claiming 0761.

  Review: none needed. Numbering records a proposal and accepts nothing.
  Rows: R12-CICD-10046.


- **33.374** The operator challenge journals the **spent** nonce, not the
  issued one. This adopts lane B25's departure.
  - Replay is a question about a challenge already spent. The challenge's
    MAC already proves it was issued, so journalling issuance adds a record
    and no protection.
  - A restarted API rebuilds its spent set from the log. The same assertion
    is refused after a restart: `an_assertion_that_acted_is_refused_when_replayed_after_a_restart`
    shows 200 once, then 403 "already used".

  Review: none needed. Rows: R12-GOV-6125, R12-RISK-4112, R12-RISK-4114,
  R12-RISK-4115.

- **33.375** `QIP_OPERATOR_CHALLENGE_KEY` stays in `manifest_wiring.rs`'s
  READ_BUT_NOT_SET list while `operator_presence_enabled` is off in every
  environment. This adopts lane B25's second departure.
  - The scan cannot see a mount behind a conditional. The rendered
    manifests carry none while the switch is off, so the entry states the
    truth.
  - The change that flips `operator_presence_enabled` for any environment
    removes the entry in the same diff. After the flip, the scan must find
    the mount, or the flip fails its own test.

  Review: none needed. It names the condition under which an exception
  ends. Rows: R12-GOV-6125, R12-RISK-4112, R12-RISK-4114, R12-RISK-4115.

- **33.376** Decision 33.121 defers the backup schedule, so ADR 0684
  stands as written. No draft supersedes ADR 0035 or ADR 0684. This adopts
  lane B133's first proposal.
  - A superseding ADR would decide a schedule that 33.121 deliberately left
    open.

  Review: none needed. It writes nothing and accepts nothing.

- **33.377** A source manifest that the platform cannot persist stops
  ingestion of that source. A manifest revision is counted and is not
  fatal. The manifest registry shares the ledger's Spanner instance. This
  adopts lane B133's second proposal.
  - A source whose licensing record cannot be written would be read with
    no record of the terms it was read under. Stopping is the fail-closed
    answer.
  - A second Spanner instance would add a bill and a backup schedule for
    one small table.

  Review: none needed. It tightens the ingestion gate. Rows: R12-DATA-8014.

- **33.378** The ledger's metrics are served on a loopback-only plaintext
  `/metrics` listener and scraped by the Ops Agent on the same machine.
  This adopts lane B133's third proposal.
  - It is the execution node's pattern. Nothing off the machine can reach
    the listener.

  Review: none needed. Rows: R12-OBS-9162.

- **33.379** The release-standing check authenticates with the existing
  Monitor bearer credential. No new credential scheme is added. This
  adopts lane B133's fourth proposal.
  - A second scheme for one read-only check would be a second secret to
    rotate and audit.

  Review: none needed. Rows: R12-OBS-9156.

- **33.380** Until a decision satisfies `arch_001`, `qip-deepbrain`
  verifies reflex packages at start-up and hands none to a cell. This
  adopts lane B133's fifth proposal.
  - Verification without delivery proves the publish path. It gives a cell
    nothing that the independence guard has not admitted.

  Review: none needed. It withholds delivery. Rows: R12-REASON-7203.

- **33.381** The AIOps ingestion check's STRICT mode stays off. This
  adopts lane B133's sixth proposal.
  - `qip-edge-node` emits no model-health series. STRICT mode would fail
    on a series that nothing is meant to send.
  - STRICT mode is turned on in the change that adds the edge-node feed.

  Review: none needed. Rows: R12-OBS-7115.

- **33.382** The `storage_target` hunk belongs to R12-FABRIC-10156, not
  R12-DATA-8127. This adopts lane B133's seventh proposal.
  - It moves one hunk between two rows. No grade changes on its account.

  Review: none needed. Rows: R12-DATA-8127, R12-FABRIC-10156.

- **33.383** `qip-api` runs as a single instance (minimum and maximum one)
  only in an environment whose execution nodes are enabled. This adopts
  lane B130's proposal.
  - The keyed mesh spine serves every cell from one `qip-api` process. A
    second instance would split the cells' sessions between processes.
  - No environment enables execution nodes today, so no service scales
    differently on this decision's account.
  - A singleton in all four environments would be a cost decision for the
    owner. It is not taken here.

  Review: none needed. It changes nothing that is deployed.
  Rows: R12-FABRIC-10077.

- **33.384** Decision 33.372 stands. The CI identity creates no
  Artifact Analysis note, including the SBOM's. This settles the choice
  reader round 77 put to the owner on R12-CICD-10088.
  - A person creates each note the provenance step attaches to once, by
    hand. That covers `qip-build-provenance` and any note an SBOM
    occurrence needs.
  - The CI account gets note-scoped attach rights on those notes, plus
    the occurrence rights the attach and verify scripts use. Every right
    is named in Terraform and pinned by a test.
  - If `gcloud artifacts sbom load` needs a right to create notes, the
    step does not use it. The SBOM goes up as an occurrence on the
    person-created note, through a call whose permissions are documented.
  - Image, note and occurrences live in the build project. The step reads
    the build project, not the target project.

  Review: none needed. It withholds a right and names every grant.
  Rows: R12-CICD-10088.

- **33.385** A capital grant never takes an unmeasured distribution as
  calm. This settles the choice reader round 77 put to the owner on
  R12-RISK-4114.
  - Where the process that issues a grant holds no distribution reading,
    it narrows the grant at `OOD_FLOOR` and records that the shift was
    unmeasured. It does not issue the calm figure.
  - The reading reaches `qip-api` by one of the two routes the reader
    named. Either a committed price input feeds qip-api's own cycle, or
    the brains' reading travels over a link that already exists. The lane
    picks the one that adds less surface, and adds no new link.
  - A test fails if qip-api's committed configuration would issue a
    grant from an empty price history at the calm figure.

  Review: none needed. It is the fail-closed reading of an existing
  control. Rows: R12-RISK-4114.

- **33.386** The release-standing check reaches `qip-api` as a Kargo
  verification Job, not a bare HTTP step. This settles the identity path
  that reader round 78 left open on R12-OBS-9156.
  - The Job runs under a Kubernetes service account bound by Workload
    Identity to a Google service account. That account holds
    `run.invoker` on `qip-api` and nothing else.
  - The Job sends the identity token as `X-Serverless-Authorization`
    beside the existing bearer token. Ingress stays internal. No
    `allUsers` invoker is granted, and a test refuses one.
  - The bearer token is the existing Monitor credential (33.379). A
    committed ExternalSecret, or a runbook step a test pins, carries it
    into the Kargo Secret.

  Review: none needed. It adds one invoker grant, scoped to one service.
  Rows: R12-OBS-9156.

- **33.387** The ledger's SLO check reads the Cloud Monitoring series
  the Ops Agent writes (`prometheus.googleapis.com/qip_ledger_*`). It does
  not read OpenObserve. This settles the collection path that reader round
  78 left open on R12-OBS-9162, and it follows 33.378.
  - The ledger sets no `QIP_OPENOBSERVE_URL` in any environment. A check
    that queries OpenObserve would fail every series on committed
    configuration.

  Review: none needed. Rows: R12-OBS-9162.

- **33.388** R12-RISK-3022's ground (a) stays open until a committed
  environment configures a cell. Lane B134 closed the field-taint scan's
  three evasions, but the mesh halt is still reached only through
  `qip-api`'s mesh. A clean scan alone does not make the row COMPLETE.

  Review: none needed. Rows: R12-RISK-3022.

- **33.389** Agents push under a dedicated GitHub machine identity whose
  login matches the actor pattern ADR 0718 refuses. Creating that
  identity and running the hosted refusal once are owner release acts.
  A push made under a person's own login stays undetectable by that
  check, and is reported rather than closed.

  Review: none needed. Rows: R12-SEC-10201.

- **33.390** The folder egress floor turns on when the owner applies the
  foundation root. Before then, any venue, peer or vendor range is
  recorded in both `external_egress` and
  `hierarchical_firewall_egress_allowed_cidrs`; a range in only one list
  is refused.

  Review: none needed. Rows: R12-SEC-9131.

- **33.391** The scout zone gets a VPC of its own, as lane B134's draft
  `docs/blueprint/lanes/wave1204-B134-adr-scout-zone-network.md`
  proposes: no peering, no VPN and no custom route to Reflex, Fabric or
  Service. The orchestrator numbers the ADR in the round that builds the
  scout VPC, router, NAT and root wiring.

  Review: none needed. Rows: R12-SEC-9064.

- **33.392** An unfunded capital grant is refused before the central
  plane issues it, not after. Today the refusal follows
  `issue_narrowed`, and the plane has no per-grant revoke, so the
  envelope stays in force without any ledger funding behind it. The
  plane gets a funding pre-flight that runs before issue. A refused
  pre-flight issues no envelope. No revoke path is added: a revoke would
  be a second way to change an envelope already in force.

  Review: none needed. It moves an existing refusal ahead of the act it
  guards. Rows: R12-CAPITAL-1098.

- **33.393** `require_funded_grants` is armed from `qip-api` only
  together with the ledger balance read, as one release-step patch
  under `docs/blueprint/lanes/`. Arming the refusal without the read
  would refuse every grant, and the read without the refusal would
  record a balance that nothing obeys.

  Review: none needed. Rows: R12-CAPITAL-1098.

- **33.394** The ledger's fabric consumer takes its partition count
  from the committed stream catalogue: `reflex-outcomes.local`'s
  declared count, which 33.138 makes per-stream. The ledgerd template
  renders `QIP_LEDGER_FABRIC_PARTITIONS` from the same catalogue entry
  the broker renders. It does not take a separate figure, because a
  consumer whose count differs from the broker's reads the wrong
  partition for every key. This waits on R12-FABRIC-9182, which
  renders per-stream counts.

  Review: none needed. It applies 33.138 to the consumer side.
  Rows: R12-LEDGER-8007.

- **33.395** Until R12-FABRIC-9182 renders per-stream partition counts,
  the broker and the ledger each use one partition for
  `reflex-outcomes.local`. Lane B135 set the ledger's count to 1. The
  broker's `QIP_EVENT_FABRIC_PARTITIONS` is still unwritten, and 9182
  writes 1 there. Once 9182 lands, 33.394 replaces both constants with
  the catalogue entry. One partition is the only count where the two
  sides cannot disagree. A ledger that reads fewer partitions than the
  broker writes never books the rest.

  Review: none needed. Rows: R12-LEDGER-5011, R12-LEDGER-10041,
  R12-FABRIC-9182.

- **33.396** The ledger machine runs its own one-host Envoy bootstrap,
  `infrastructure/egress/envoy-ledgerd.yaml`, whose only upstream is
  `spanner.googleapis.com`. Spanner is not added as a route in the shared
  `envoy.yaml`. This follows the shape of 33.130: a machine's egress is
  the one host it needs. The draft ADR
  `docs/blueprint/lanes/wave1204-B135-adr-ledger-spanner-route-and-fabric-settings.md`
  is numbered by the orchestrator once it carries a `## What it costs`
  section.

  Review: none needed. Rows: R12-LEDGER-10041, R12-LEDGER-10163.

- **33.397** The ledger holds its own broker token secret,
  `qip-fabric-token-ledgerd`. The only grant added is
  `secretAccessor` on that one secret.

  Review: none needed. Rows: R12-LEDGER-10041.

- **33.398** With no broker declared, the ledger's fabric URL names a
  host under `.invalid` (RFC 6761). The ledger starts, cannot connect,
  and reports not-ready, rather than using a guessed address. Declaring
  the broker is a release-step act (33.141, 33.148).

  Review: none needed. Rows: R12-LEDGER-5011, R12-LEDGER-5018.

- **33.399** Decision 33.5 covers the research stream only: its row is
  R12-AMBIENT-10108, and it refuses `qip-deepbrain` a produce grant and a
  `QIP_FABRIC` endpoint. It does not bar the desk-operations shipper
  that R12-LEDGER-5018 needs to reach the global journal. That shipper
  gets its own produce grant on its own stream, through a release-step
  patch, off by default. It falls inside the fabric ceiling 33.5 already
  states. Lane B135 read 33.5 restrictively. That was the right call
  while it was unruled, and this decision replaces that reading.

  Review: none needed. Rows: R12-LEDGER-5018.

- **33.400** `image-ledger.yml` is its own bake workflow, like
  `image-broker.yml`. Its patch is last on the workflow-sequence list
  because its `scripts/agent-policy.json` hunk edits the same line as
  B23's broker-bake patch. The orchestrator applied all twenty
  workflow-sequence patches in order on the merged tree (576ccd913) and
  each applied.

  Review: none needed. Rows: R12-LEDGER-10179.

- **33.401** A book-found arbitrage cycle is anchored by a signal the
  desk journals for it, `signal:{sequence}`, and each opening leg cites
  that signal. Until now such a cycle carried only `grant:` and `book:`
  grounds, so no non-price anchor existed and B21's patch failed 56
  `qip-edge` tests in 10 targets. The downstream tests drive from a
  fixture that journals the signal. This replaces the "17 tests" in
  33.165. B21's patch stays unapplied until the build lane that adds the
  signal lands.

  Review: none needed. Rows: R12-GOV-6127.

- **33.402** The conduct gate's evaluation now runs nine checks. The test
  that asserted seven asserts nine and names the original seven, so a
  dropped check still fails it by name.

  Review: none needed. Rows: R12-RISK-4103.

- **33.403** The model gateway's audit names the request, not the
  caller. Cloud Run's invoker check is what authenticates, and the
  service does not read the token. That holds only while the invoker
  list is the fleet worker alone. Adding a second invoker requires the
  service to read and record the caller's identity in the same change.

  Review: none needed. Rows: R12-SEC-9078.

- **33.404** The execution node's build identity file is the literal
  path `/etc/qip/build-identity`, not a module variable. One path the
  image and the startup script both name cannot drift between them.

  Review: none needed. Rows: R12-RISK-4101.

- **33.405** The overclaiming bound is the operator's recorded
  confidence, never the requester's own figure. A request with no
  recorded confidence is reported as unchecked, not passed (the 33.255
  reading).

  Review: none needed. Rows: R12-RISK-4103.

- **33.406** The overclaiming and externality checks get production
  inputs on the ambient door. They do not stay operator-supplied only.
  Reader round 83 found both pass as "unchecked" on every committed
  configuration. A control with no input cannot fire, which is the
  `MaxExpectedShortfall` failure the risk rules name.
  - Overclaiming reads the recorded confidence of the opportunity the
    draft cites. That is the operator record of 33.405, never the
    requester's figure.
  - Externality reads its findings from a committed manifest that
    `IntakeConfig` loads.
  - With either input absent, the composition root logs that the check
    is unchecked at start-up.

  Review: none needed. Rows: R12-RISK-4103.

- **33.407** A promotion run attaches no provenance and no SBOM. The
  attach step runs only when `TARGET_ENVIRONMENT` equals
  `BUILD_ENVIRONMENT`. A promotion pushes no bytes, and the target's CI
  account holds no rights in the build project. The occurrences on the
  build run's digest are the record for every environment that digest
  later reaches.

  Review: none needed. Rows: R12-CICD-10088.

- **33.408** The SBOM file is kept as the build run's GitHub artifact
  for 90 days. Its sha256 is recorded in the SBOM occurrence on the
  digest, and that occurrence is the durable record. Keeping the file
  itself longer would need a build-project bucket with its own IAM, and
  that is a separate decision. No row needs it now.

  Review: none needed. Rows: R12-CICD-10088.

- **33.409** A person creates the two Artifact Analysis notes,
  `qip-build-provenance` (kind BUILD) and `qip-build-sbom` (kind
  SBOM_REFERENCE), in the build project. This is a named release-step
  act under 33.384, and its order is fixed:
  1. A person creates the two notes.
  2. The provenance-notes flag patch is applied.
  3. `infra.yml up` runs.
  4. The deploy runs.

  An infra apply before the notes exist binds the note IAM to nothing
  and fails. A committed runbook gives the exact calls that create the
  notes, and a test pins the runbook to the names and kinds `attach.sh`
  reads. The flag patch is registered in `wave1210-release-step.md`
  under this decision. Reader round 84 found neither the act nor the
  patch listed. Until both are, the row is not ready to release.

  Review: none needed. Rows: R12-CICD-10088.

- **33.410** ADR 0757 is accepted. The owner delegated every decision but
  the deploy (decision 33), and 33.343 already chose this design over two
  others after an independent judge panel; the ADR records that choice and
  nothing beyond it. Acceptance is a protected patch at the release step,
  `wave1204-B130-R12-FABRIC-10077-adr-0757-accept-protected.patch`, the same
  mechanism as ADR 0759 under 33.13. Both acceptance patches carry one line of
  index context, so they apply in either order.

  The release proof's downlink is not claimed in dev. `mesh-spine.sh watch`
  fails on the uplink and reports the downlink SKIPPED unless a grant or
  policy frame was verified, because dev runs no policy publisher. The
  downlink is proven where a publisher runs, and its absence in dev does not
  hold the row. Engaging a halt is mutating and stays with the custody-halt
  drill, as 33.343 said.

  Review: none needed. Rows: R12-FABRIC-10077.

- **33.411** The Greeks findings and the `MaxBookGamma` and `MaxBookVega`
  limits stay summed over gross notionals. Lane B134 drove a long and a short
  option through `run_cycle` and found a short leg adds to the figure rather
  than netting against it. The old detail text and one qip-risk test said
  "net of its short leg", which held only for a caller passing signed
  notionals, and the kernel passes none. Netting would let a hedged book carry
  more gamma and vega before the limit fires, which eases a control, and the
  requirement asks only that each exposure is measured and either limited or
  recorded. Gross is never below net, so a limit on it fires at least as
  often. The wording is corrected in `hedge.rs` and pinned in
  `qip-kernel/tests/market_exposure.rs`. Reopening this needs a measured book
  the desk must hold that gross refuses.

  Review: none needed. Rows: R12-RISK-4095.

- **33.412** The two USD ceilings lane B134 states stand: USD 5 a month for
  hierarchical firewall-policy logging (R12-SEC-9131) and about USD 1 a month
  for the scout VPC, router and NAT (R12-SEC-9064). Both prices were written
  from memory, not read from a price page. Re-reading the published price is
  a release act: the person who applies the foundation, and the person who
  applies the scout patch, reads the current price first and stops if the
  stated use would exceed the ceiling. Nothing is billed before that read.

  Review: none needed. Rows: R12-SEC-9131, R12-SEC-9064.

- **33.413** R12-OBS-9156's identity objects (decision 33.386) are written in
  Terraform beside the console's service account: the Google service account
  with `run.invoker` on `qip-api` and nothing else, and its Workload Identity
  binding. `gitops.rs` refuses any non-RunService IAM object under `envs/` and
  any non-Kargo kind under `kargo/`. Its Kargo allowance is widened by exactly
  two kinds, `ServiceAccount` and `AnalysisTemplate`, in namespace `qip` only.
  A test refuses a third kind and any other namespace, so the widening is as
  narrow as the decision. This is a change to a test's allowance, not a guard
  suite (the guard suites are `architecture.rs`, `paper_boundary.rs`,
  `lane_placement.rs` and `arch_001_independent_reflex.rs`), and it eases
  nothing beyond those two kinds.

  Review: none needed. Rows: R12-OBS-9156.

- **33.414** The source-manifest registry follows lane B133's draft
  `wave1204-B133-adr-source-manifest-registry-on-spanner.md`, which is
  numbered at the release step under 33.287:
  - the registry is a table in the one instance 33.169 names;
  - a manifest the registry cannot take is not queued, and ingestion stops on
    it;
  - a revision is counted and journaled, not refused;
  - the registry is off unless all three `QIP_MANIFEST_SPANNER_*` values are
    set, and a subset is refused at start.

  Round-1 decisions for lane B133 stand, and 33.387 is taken as written: no
  OpenObserve patch.

  Review: none needed. Rows: R12-DATA-8014.

- **33.415** Two records for the round that built the scout VPC.
  - Lane B134's draft is numbered ADR 0762 under 33.391. Its index row is
    proposed, and acceptance follows 33.287 at the release step.
  - R12-OBS-9162's boot image is baked by lane B135's `image-ledger.yml`
    (`wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch`), after B28's
    `wave1204-B28-ledgerd-deploy-image-protected.patch`. Lane B133 reported
    that B28's patch no longer applies to `deploy.yml`, which is true on a bare
    tree only. On a clean archive with the 21 workflow-sequence patches and its
    predecessors applied (node-enable, EXEC-5075, B80's ledgerd patch), it
    applies, and `release_step_patches` already names those predecessors. No
    `image.yml` entry is needed.

  Review: none needed. Rows: R12-SEC-9064, R12-OBS-9162.
- **33.416** The node image bakes its build identity in the same change that
  makes the node require it.
  - Lane B83's round 1 for R12-RISK-4101 made the execution node's start-up
    script require `/etc/qip/build-identity`, and it stops the boot when the
    file is missing. `infrastructure/images/execution-node/provision.sh`
    writes no such file. A node baked from this tree would stop at boot. This
    is the fail-closed reading, but no bake can satisfy it. That makes the
    node half of the release unreachable rather than safe.
  - The bake writes the file, readable by everyone and writable by no one. It
    holds the SHA-256 of the `qip-edge-node` binary the bake installs, in the
    same form `MANIFEST.sha256` records it. ADR 0155 section 14 names that
    digest as the node's identity: the digest of the binary its unit starts.
    The bake checks the written value against the payload manifest's line
    for that binary and stops on a mismatch.
  - Lane B83 reported that the start-up script now writes the variable before
    any producer states `acceptable_builds`. That departs from ADR 0155
    section 14's rollout order (consumer, producer, then the writer). The
    departure is accepted. The ADR's own text says an unproduced item changes
    nothing, and the node narrows only. The ADR is not amended.
  - Lane B83 round 3 builds the bake step and its test.
    `image.yml`'s build-set output stays the protected patch under 33.254.

  Review: none needed. Rows: R12-RISK-4101.
- **33.417** The ambient door's two checks take computed inputs. An empty
  manifest does not count as one.
  - Reader round r89 refuted R12-RISK-4103 on callers. The committed
    `ambient-intake.manifest.json` holds no recorded confidence and no
    externality finding, so on every committed configuration the
    overclaiming check reports unchecked and the externality check never
    finds anything. A check that cannot fire on the shipped configuration is
    the `MaxExpectedShortfall` failure the risk rules name.
  - The recorded confidence is derived from a figure the platform already
    records for the signal a draft cites. Externality findings come from a
    source in the tree that computes them. The lane names both sources by
    symbol. If the tree has no computing source for findings, the lane says
    so, and the externality clause stays open rather than being filled from
    a hand-written list.
  - The committed manifest stays only as an operator override that narrows:
    it can lower a recorded confidence or add a finding, and never relax
    one. A test proves the committed configuration alone withholds an
    overclaiming draft.
  - Lane B83 round 4 builds this. It also builds the behavioural test reader
    round r89 asked for R12-SEC-9078, which runs
    `scripts/post-deploy/model-gateway.sh` against a fake `gcloud`.

  Review: none needed. Rows: R12-RISK-4103, R12-SEC-9078.
- **33.418** R12-CICD-10088's occurrence shapes come from Google's published
  schema. No lane calls a cloud API to record one. The notes are created by
  a committed act, not typed by a person.
  - Reader round r90 refuted R12-CICD-10088 because `verify-attached.sh`
    asserts field paths nobody has seen in a real response. If the paths are
    wrong, every dev deploy fails after `infra.yml up`. A live call from a
    lane would be a cloud action and a bill, which this register does not
    take.
  - The recorded fixtures are built from Container Analysis v1's public
    discovery document
    (`https://containeranalysis.googleapis.com/$discovery/rest?version=v1`).
    That document is the machine-readable schema the REST API answers to,
    and it needs no credential. The fixtures follow its `Occurrence`,
    `BuildOccurrence`, `SBOMReferenceOccurrence` and `Envelope` schemas. The
    fixture records the URL, the read date and the document's `revision`. A
    test fails when `attach.sh` or `verify-attached.sh` names a field the
    recorded schema does not hold. A first real dev deploy remains the proof
    the shapes are right, and the row says so.
  - If `hashicorp/google ~> 6.12` can declare both notes with their kinds,
    Terraform owns them, and they are created by the same `infra.yml up`
    the release step already runs. Otherwise a committed script creates
    them from committed note files. A test runs that script with a fake
    `curl`, and the release step lists it as an act in place of a hand-typed
    REST call.
  - A test proves the CI account's roles in
    `modules/binaryauthorization/main.tf` cover every REST call the two
    scripts make, each named.

  Review: none needed. Rows: R12-CICD-10088.
- **33.419** R12-SEC-9064's assertion on the patched dev tfvars lives in
  `release_step_patches.rs`, not `egress.rs`. The harness that applies a
  release patch on a scratch copy is private to that suite. A copy of it in
  `egress.rs` would be a second harness to keep in step.

  Review: none needed. Rows: R12-SEC-9064.
- **33.420** R12-SEC-9064 closes on plan-test evidence. Dev does not have to
  declare an ingestion-discovery zone for it.
  - The row's property is structural: a scout zone, once declared, lands in
    a VPC of its own with no peering, VPN or custom route to the reflex,
    fabric or service networks (ADR 0762). The plan test declares a discovery
    zone and proves where its subnet lands. The dev tfvars patch turns the
    scout VPC on.
  - Dev has no scout workload. Declaring a zone in dev with nothing in it
    would be a fixture written into an environment file so that a check has
    something to read. The first scout workload declares its own zone in the
    change that adds it.

  Review: none needed. Rows: R12-SEC-9064.
- **33.421** R12-RISK-4095's basis hair row sits an absolute 0.01 under the
  figure, not a relative 1e-6 of it. With the relative row alone, a mutation
  that moved the bound by 0.05 survived, because 0.05 was inside the row's
  slack. The absolute row catches that shift at any notional. The 1e8
  notional the reader asked for is kept.

  Review: none needed. Rows: R12-RISK-4095.
- **33.422** The Greeks findings and the `MaxBookGamma` and `MaxBookVega`
  limits stay gross. They do not net a short leg against a long one.
  - Netting would ease a control: a hedged book would read lower than its
    legs. Nothing in the tree records that the hedge holds, so a netted
    figure would rest on an assumption. No ADR argues for it.
  - The reader's request that the limits equal the absolute signed sum is
    therefore not built. The test pins gross, and its premise shows gross
    differs from netted. Reopening this needs an ADR, not a code change.

  Review: none needed. It keeps the stricter reading. Rows: R12-RISK-4095.
- **33.423** `qip-cli` stays advisory-only for the joint tail reserve. It
  builds throwaway platforms for storage, replay and demonstration. A replay
  has to reproduce what the platform that wrote the log did, so the CLI must
  not apply a reserve that writer may not have applied. It stays on
  `LOCAL_TOOLS`. The three deployed roots apply the reserve (patch 4 of
  lane B25).

  Review: none needed. Rows: R12-RISK-4116.
- **33.424** The capital society's forecast spread, for a grant, is the
  widest spread over the propositions about instruments the grant's cell
  may trade. It is not the widest spread over every proposition.
  - This relaxes a control, and it is said out loud here. Under the current
    reading, a disagreement about an instrument the cell cannot trade
    withholds the grant. On the stock `Platform::new`, six cycles show
    spread 1.0 every cycle, so no grant ever issues and the gate cannot be
    seen to open. A gate that always fires proves nothing about the case it
    exists for, and it charges the grant for a disagreement it does not carry
    (ADR 0007).
  - The scoped reading still fails closed. An instrument the cell may trade
    with no proposition about it counts as unmeasured, and an unmeasured
    distribution is never taken as calm (33.385), so the grant is withheld.
    A cell with no tradable instruments has no grant to issue.
  - The test must show both directions on the kernel rig: a disagreement on
    an instrument the cell trades withholds; a disagreement only on another
    cell's instrument does not.

  Review: an independent reader of the R12-RISK-4112 build checks the
  withheld case first. Rows: R12-RISK-4112.
- **33.425** R12-RISK-4103's externality input has no computing source in the
  tree. Until a producer computes it, the ambient door reads externality at
  its restrictive value and never opens on externality grounds. This follows
  33.417.
  - The input is not a manifest value or an operator statement. An operator
    statement may narrow the door, never widen it.
  - The row closes when a test shows the door held shut with no externality
    producer, and an operator's narrowing statement taking effect. A
    producer, when one is built, is its own row.

  Review: none needed. It keeps the door shut. Rows: R12-RISK-4103.
- **33.426** The centre's venue-to-region map for R12-EXEC-1067 is a committed
  declaration. It is read at `qip-api`'s composition root by the same path
  that reads the region membership. It is not inferred from the cells.
  - Decision 33.365 assigns a book to the cell of the region that hosts its
    venue. The centre holds no such map: `CellConfig::venue_regions` is a
    cell's own view, and `RegionMembership` files cells under regions, not
    venues. A map built from what cells report would let a cell move a book
    to itself by what it says.
  - A venue missing from the map gets no cell, and its books stay with the
    centre. It is refused, never defaulted to a region. A venue declared
    under two regions stops the process at start-up. A declared region with
    no cell is refused the same way.
  - The source change to `qip-api` goes through a patch file (33.333). The
    declaration's values are a release act, recorded in the release-step
    register.

  Review: none needed. It assigns nothing that is undeclared. Rows:
  R12-EXEC-1067.
- **33.427** `qip-ledgerd export-lineage-events` reads the local archive
  directory only. A ledger on Spanner is read through its read API, never by
  the export opening Spanner itself. The read API is the one reader of a
  deployed ledger that the trust zones already grant. A second path would
  need its own grant and its own audit.

  Review: none needed. Rows: R12-LEDGER-5014.
- **33.428** The desk-operations stream is class `p2_market_journal`.
  `fabric.tf` takes exactly one P1 stream with `one()`, and that stream is
  the reflex spine. If desk operations ever needs P1 delivery, that change
  is an ADR, because it changes what the one P1 stream means.

  Review: none needed. Rows: R12-LEDGER-5018.
- **33.429** Until `qip-fabricd` renders a partition count per stream, the
  broker's one global count is the P1 stream's declared count. Every stream
  must declare that same number, and `fabric_partitions` holds that. A
  stream declaring a different count is refused rather than silently
  re-partitioned. Per-stream rendering (33.138's full form) is a
  `qip-fabricd` patch and stays on R12-FABRIC-9182.

  Review: none needed. Rows: R12-FABRIC-9182.
- **33.430** `ledger.operation_recorded` moves from `reflex-outcomes.local`
  to `desk-operations.local`, so the shipper can use the stream and grant
  33.428 gives it.
  - The binding change in `qip-events` and the matching change to
    `qip-desk-ship`'s producer are argued in an ADR draft. The lane writes
    the draft; the orchestrator numbers it at the release step (33.287).
  - Nothing moves until the stream's flag is on in an environment. The
    shipper refuses to start if its binding names a stream its grant does
    not cover.

  Review: none needed. Rows: R12-LEDGER-5018.
- **33.431** Every module a release patch declares must be shipped by that
  patch or already be in the tree.
  - `wave1204-B27-R12-LEDGER-8141-export-job.patch` adds `pub mod export;` to
    `qip-ledgerd`'s `lib.rs` and ships no `export.rs`. The chain the register
    names for R12-LEDGER-5014 therefore does not compile. A lane tested
    without that patch and claimed the row ready.
  - The module is rebuilt from R12-LEDGER-8141's recorded design and put
    into B27's patch. The chained tree must compile and pass before
    R12-LEDGER-5014 is claimed again.
  - `release_step_patches.rs` gains a check over every patch under
    `docs/blueprint/lanes/`: each added `mod name;` line must be matched by
    the module's file in the same patch or in the tree. It is mutation-verified
    against this exact defect.

  Review: none needed. It tightens a check. Rows: R12-LEDGER-8141,
  R12-LEDGER-5014.
- **33.432** Lane B83's deep-brain patch for R12-RISK-4103 is applied at
  the release step even though no externality producer exists yet.
  - With the patch applied, `AmbientAgency::over_with` opens the ambient door
    held shut: every draft is withheld until an `ExternalitySource` computes
    externality. The production door therefore writes no draft.
  - That is the restrictive side, and it is the side decision 33.425 chose:
    externality reads restrictive until computed, and an operator may only
    narrow. Holding the patch back would leave the deployed door open on an
    input nobody computes, which is a guarantee weakened for convenience.
  - Building a producer is new work on its own row. It is not a condition of
    R12-RISK-4103.

  Review: none needed. It keeps a default restrictive. Rows: R12-RISK-4103.
- **33.433** A desk order that has not filled is cancelled through
  `OrderManager::cancel` once 60 seconds have passed since it was accepted.
  - No committed figure existed. The edge cell's `RestAtMid` takes its time
    to live from its caller and no environment sets one.
  - 60 seconds is a named constant that cites this decision. A shorter time
    is the restrictive side: a stale resting order is exposure nobody is
    watching. Configuration may shorten it and may not lengthen it. A longer
    figure needs a measured fill-time distribution and an ADR.

  Review: none needed. Rows: R12-GOV-6126.
- **33.434** The ambient door does not author an externality disclosure. When a
  producer computes externality for the subject of the door's own draft, the
  door withholds that draft.
  - The door builds its own `CommunicationDraft`, and that draft carries only
    the `internal_draft` disclosure. So a draft whose subject has a computed
    finding never leaves the door. Reader round r92 asked for a test that
    such a draft is released once it discloses the finding. The door has no
    path for that, and this decision keeps it so.
  - The release path for a disclosed finding belongs to `ConductGate`, and it
    is proven there. The door's behaviour is pinned the other way: a finding
    for another subject still drafts, and a finding for the draft's own
    subject withholds it.
  - Letting the door write an externality disclosure would make the door
    describe a risk to a third party in its own words, with nobody
    reviewing them. That is new behaviour. It goes on its own row with an
    ADR, not into R12-RISK-4103.

  Review: none needed. It keeps the restrictive default. Rows: R12-RISK-4103.
- **33.435** The execution node's static brain-endpoint scan has a fixed bound.
  Past that bound, the running half is the check.
  - Reader rounds r88, r92 and r93 each found a new way to spell a brain
    endpoint that the scan missed: an attribute-led line, a `concat!` or
    line-continuation split, then `format!`, `+` on owned strings and
    `\x`/`\u` escapes. A scan that decodes Rust string building case by
    case only ever catches the case the last reader named.
  - The scan therefore refuses whole shapes in `qip-edge-node/src` instead
    of decoding them:
    (a) a brain token anywhere in the joined-literal view (already built);
    (b) any `std::env::var`, `var_os` or `vars` read whose name is not a
        string literal on a committed list of names the node may read;
    (c) `format!`, `concat!` or `stringify!` with a string-literal argument
        that starts `QIP_`, in any letter case;
    (d) a `\x` or `\u` escape inside any string literal.
    Each shape is a named refusal with its own test and mutation.
  - What the bound leaves out is a node that builds an endpoint at runtime
    from pieces no literal reveals. That is caught where it would matter: the
    running half (`node-independence.mjs --node`, 33.192) observes what the
    deployed node reports and connects to. Readers grade the static half
    against (a)-(d), not against every way Rust can build a string.

  Review: none needed. It tightens a check and states its limit.
  Rows: R12-COVERAGE-7149.
- **33.436** Rule (b) of 33.435 now checks names where they are written, not
  where they are read.
  - As 33.435 worded it, rule (b) fails on today's node, and the node is not
    at fault. The node reads most variable names through constants declared
    in other modules (`halt.rs`, `trust.rs`, `standby.rs`) or in
    `qip-peer-link` (`wire.rs`). Its injected-reader seam
    `|name| std::env::var(name).ok()` takes the name as a parameter. Making
    every read site a literal would mean refactoring protected
    `apps/*/src`, and it would gain nothing.
  - Rule (b) now reads: every string literal that starts `QIP_` (any letter
    case) in `qip-edge-node/src` or `qip-peer-link/src` must be on the
    committed list of names the node may read.
    - The list has no dead entries: each name appears as such a literal.
    - No entry carries a brain token.
    - A non-literal read is allowed, because any name it can carry was
      written as a literal somewhere this rule checks.
    - Rule (c) refuses names assembled by macro, and the joined-literal view
      catches `+` on literal pieces.
  - Rules (a), (c) and (d) are unchanged, and so is the running-half
    boundary.

  Review: none needed. It amends a check this wave added and does not loosen
  what it refuses. Rows: R12-COVERAGE-7149.
- **33.437** The ambient door takes a producer after it opens, once.
  - PR #355's runtime job failed nine `qip-deepbrain` ambient tests on their
    own premise ("a draft was written", left 0). Decision 33.425 holds the
    door shut until an externality producer is attached. The deep brain
    builds its door through `AmbientAgency::over_with`, which has no way to
    hand one over. The constructor that does is in the release patch, under
    `apps/qip-deepbrain/src`, which 33.333 leaves to a person. Main cannot
    stay red until the release step.
  - `AmbientIntake::attach_externality` (through `ActionGuard` and
    `ConductGate`) hands a producer to a door already open. That is what
    `open_with_externality` already does at opening, so it adds no
    capability. A second producer is refused rather than swapped in: a swap
    could release a draft the first producer withholds, and the door narrows
    and never widens.
  - The deep brain's tests attach a "none found" producer through
    `intake_mut()`, as the release patch's tests do through its constructor.
    A new test proves the deployed default: with no producer, the run writes
    nothing and every offered draft is withheld on externality grounds.
  - `apps/qip-deepbrain/tests` is not one of 33.333's four groups. Only
    `apps/*/src` is, so the tests change here and the source does not.
  - Lane B83 re-cuts its deep brain patch onto this tree. The patch's test
    hunks no longer apply to the changed test file.

  Review: none needed. The door stays shut on every deployed path. Rows:
  R12-RISK-4103.
- **33.438** Lane B135's ledger stream ruling is accepted.
  `ledger.operation_recorded` stays on `reflex-outcomes.local` until the
  ledger reads two streams. The desk-operations grant and
  `refuse_uncovered_stream` ship now. Moving the record before the ledger
  can read its new stream would leave it read by nobody.

  Review: none needed. Rows: R12-LEDGER-5014, R12-LEDGER-5018.
- **33.439** "Tradable" in 33.424 counts every listed instrument, priced or
  not.
  - Lane B25 asked whether an instrument listed at the strategy's venue but
    with no price history is tradable. Counting it is the restrictive
    reading. A listed instrument with no proposition then withholds the
    cell's grant, instead of going unmeasured because nobody priced it.
  - Remove the price-history filter in the federation stage. Seed the five
    kernel fixtures that then withhold with a price tape or a proposition.
    Do not change what they assert.
  - In production the universe is taped. A listed instrument with no price
    is a configuration fault, and withholding names it.

  Review: none needed. It keeps the restrictive reading (principle 3). Rows:
  R12-RISK-4112.
- **33.440** Lane B83's three rulings on the desk conduct work.
  - (a) The default message allowance is the record's ceiling, 100000 per
    second, until the kernel calls `with_desk_rate_limits` with each venue's
    schedule. Before this there was no allowance at all, so the ceiling
    tightens. A 500-per-second default would have refused acceptance suites
    that send 20000 orders at one frozen instant, through an order manager
    whose limits the kernel does not yet set. The per-venue call is
    remaining work on R12-GOV-6126.
  - (b) Expiry is inclusive at the deadline: an order unfilled at exactly
    `t + 60 s` is cancelled. The one existing test that worked a sale at
    exactly `t + 60 s` tests working a sale down, not the deadline. Moving
    its offset to 30 s with its assertions unchanged does not weaken it.
  - (c) `OrderManager::submit_batch` is the coordinated-draft check. A caller
    that submits one draft at a time keeps only the self-trade gate for the
    second draft. The kernel calling `submit_batch` is remaining work.

  Review: none needed. Each keeps or tightens a control. Rows:
  R12-GOV-6126.
- **33.441** Until a price input reaches qip-api, every grant it issues is
  narrowed to `OOD_FLOOR`, with the distribution shift marked unmeasured.
  That is the accepted deployed posture of R12-RISK-4114.
  - Reader r96 refuted the row because neither route of 33.385 is built: no
    tape or connector variable is set for qip-api, and the brain's reading is
    not carried to it. It offered three remedies: build a route, carry the
    reading over, or have the owner accept the floor in writing.
  - This decision accepts the floor in writing. A narrowing is not a
    withholding, and a grant sized as if the shift were unknown is the
    restrictive reading (principle 3). Building a route adds a vendor input
    or a link and belongs to its own row.
  - The posture still has to be held by tests that can fail. The reader's
    other build work stands:
    - the posture test scans every file under `infrastructure/` and
      `.github/` for the three input names assigned to qip-api, not only
      the catalogue slice;
    - a behaviour test in qip-survival proves that `decide_for_grant` with
      the distribution unmeasured returns `OOD_FLOOR` and the unmeasured
      detail;
    - the adjacent mutation is recorded.

  Review: none needed. It accepts the narrower of two postures. Rows:
  R12-RISK-4114.
- **33.442** The signed ledger export loop stays unarmed on every committed
  configuration until a person provisions its bucket and signing key.
  R12-LEDGER-5014's claim does not rest on it.
  - Reader r96 found `QIP_LEDGER_EXPORT_BUCKET` set nowhere, so lane B27's
    loop receives no input. Arming it needs a bucket, a key in Secret
    Manager and their cost. Those are release acts for R12-LEDGER-8141, not
    lane work.
  - What LEDGER-5014 still needs is the reader's other build work. The
    deployed ledger is on Spanner (33.427), so lineage must be read through
    its read API, not from a local archive. It also needs a runnable
    post-deploy lineage check, the tamper test before `export_once`'s
    verify, and the `--forward` exit-code test.

  Review: none needed. It keeps a loop off rather than arming it on a
  guess. Rows: R12-LEDGER-5014, R12-LEDGER-8141.

- **33.443** A lane whose container disk fills is replaced, never cleaned around the guard. (2026-12-19)

  Lane B131's container filled its disk during round 5 with scratch cargo
  target directories outside the repository checkout. The destructive-command
  guard refused the lane's `rm -rf` of them ("recursive delete rooted outside
  the repository"), and the lane stopped rather than route around it, which is
  what `.claude/rules/01-security-and-safety.md` requires.

  Ruling: such a lane stands down and a fresh lane session in a new container
  continues from its last pushed head (here B131b, from `4f27655d6` on
  `wave1204-B131`), rebuilding the unpushed work from the lane's report. Every
  lane brief from now on sets `CARGO_TARGET_DIR` to the repository's own
  `backend/target`, patch-stack scratch worktrees included, so that the cleanup
  the guard names (`rm -rf backend/target/debug`, run from the repository root)
  is available. The directories left in the old container are named in the
  owner's status and are not deleted by any agent.

  Why restrictive: the guard is a human decision point. Replacing the container
  costs the unpushed work of one round; routing around the guard would cost the
  guarantee the guard exists to keep.

- **33.444** R12-RISK-4112's grant arm is dormant on qip-api until an input and presence exist. (2026-12-19)

  Reader round r97 refuted R12-RISK-4112's COMPLETE claim on the callers lens:
  the sizing half and decision 33.439 are built and run in the default cycle,
  but the grant half is reachable on no committed configuration, because
  `Principal::presence` answers `Unattested` until the three operator-presence
  patches are applied and qip-api's cycle has no committed price input.

  Ruling, on the same terms as 33.441 for R12-RISK-4114: that dormancy is an
  accepted posture, not a defect to build around. The row's ceiling is
  DEPLOY-READY, not COMPLETE. The presence patches (funding route, spent-nonce
  journal, operator-presence wiring, in that order) and the key enrolment of
  33.288 are release acts. Before the row is re-claimed, lane B25 builds a
  cycle-driven split-panel grant test, an acceptance test that names the
  posture and fails the day a price input is committed without the row being
  revisited, and the two adjacent mutations the reader listed.

  Why restrictive: a dormant grant arm withholds capital, it does not release
  it; recording the posture keeps the row honest without inventing an input
  nobody has chosen.

- **33.445** The policy payload's seventeenth item, `venue_credentials`, is accepted. (2026-12-19)

  Lane B83 (round `round_2026_12_19g`, head `1f72a0ac`) added a policy slot,
  `venue_credentials`, carrying a `CredentialSchedule` (lead and `not_after`
  per venue), so `PolicyItem` has seventeen items where it had sixteen. A cell
  charts `qip_edge_credential_seconds_to_not_after{venue}` for the venues it
  trades and halts (`qip_edge_halted{source=credential}`, refusal gate
  `credential_expiry`) when a traded venue is inside its lead.

  Ruling: accepted. The slot only narrows: a rollback can neither release nor
  impose the halt. On paper no credential exists and nothing produces a
  schedule, so the slot is unproduced everywhere, the gauge is absent rather
  than zero, and the halt never fires, which squares with ADR 0155 section 15.
  The centre's producer of the schedule (clause 2 of R12-RISK-4101) is
  qip-kernel work and is not part of this acceptance.

  Why restrictive: a halt that can only narrow, and that is silent until a
  producer exists, adds a control without adding a path to trade.

- **33.446** 33.254's independent reader of the image build-set patch is satisfied. (2026-12-19)

  Decision 33.254 approved applying the R12-RISK-4101 image.yml change only
  after the build-set protected patch was written and an independent reader
  confirmed that it adds the build-set identity output and changes no gate,
  permission or signing step. Lane B83 wrote
  `wave1204-B83-R12-RISK-4101-build-set-protected.patch` (head `1f72a0ac`).

  Two independent readers (workflow `wf_d3fa8080-d6a`, a security lens and a
  diff-accounting lens, neither the author) each returned CONFIRMED. The patch
  applies (`git apply --cached --check` on a temporary index); it is 34 added
  lines and 0 removed across `.github/workflows/image.yml` and
  `scripts/agent-guard-pins/image.yml.txt`; it hashes the extracted
  `qip-edge-node`, refuses a payload whose `MANIFEST.sha256` does not carry
  that digest, and exposes the digest as the step output `build_identity` and
  as a run-summary row; and no added line is an `if:`, `needs:`,
  `environment:`, `permissions:`, identity, secret, signing or attestation
  line. One reader rebuilt the pinned `bake` job with the patch applied in a
  scratch copy and found it byte-equal to the patched pin file, which is the
  check `pinned_job_findings` enforces.

  Ruling: 33.254's reader condition is met; the patch is a release act on the
  workflow sequence. Two things the readers named stay open and are not
  waived: the new `exit 1` is a fail-closed path a person should know is
  there, and any future gate that consumes `build_identity` needs its own
  review. Neither reader ran `scripts/agent-guard.test.mjs`; the orchestrator
  ran it on the integration tree at `7be6316f5`, where the patch is
  twenty-fourth in the release step's workflow sequence and the test
  `every workflow patch in the release sequence keeps the pins true` applies
  the whole sequence before checking the pins: `# tests 44`, `# pass 44`,
  `# fail 0`. Applying the patch to the tree first makes that test fail with
  "does not apply after the patches before it", because it then applies the
  patch a second time; run it on an unpatched tree.

- **33.447** The landing bucket's first writer is fabricd's runtime identity, on that bucket alone. (2026-12-19)

  R12-GCP-8036 needs a first writer for the segments landing bucket, and lane
  B130 (round 8, `093ba298`) stopped there because no decision named an IAM
  grant for it.

  Ruling: the first writer is fabricd's runtime service account, granted
  `roles/storage.objectCreator` on that one bucket, created only where
  `enable_cloud_storage` is true. It gets no list, no delete, no bucket or
  project administration, and nothing at project level. Decision 33.154
  already rules the collector half: each node's Ops Agent Prometheus receiver
  pushes through ADR 0121's push to the one OpenObserve, so that exporter is
  built beside the Cloud Monitoring one.

  The same message records that decision 33.139 governs the Bigtable module:
  its autoscaler's max is pinned to its floor of one node, and the module's
  max of ten is a defect to correct even while Bigtable is off.

  Why restrictive: a writer that can create objects and nothing else is the
  smallest grant that lets a segment land; anything wider would be a grant the
  row does not need.

- **33.448** The ledger module stops writing a book name the binary never reads. (2026-12-19)

  B135's `ledger_arms` suite found that `modules/ledgerd` writes
  `QIP_LEDGER_ACCOUNT_ID` into the node's environment file and validates it at
  plan time, and that no `qip-ledgerd` source reads it. The book name a posting
  carries comes from elsewhere. A validated setting that changes nothing is a
  second claim about which book the ledger keeps, and it is the one nobody
  checks; an operator who changes it will believe the ledger moved books.

  Ruling: the module stops writing the line and drops the `account_id`
  variable, and the root stops passing it if it does. Reading it in the binary
  is not chosen, because no requirement asks the ledger to key on a configured
  book name, and adding a reader to make a stray setting meaningful is the
  wrong direction. `ledger_arms`' `WRITTEN_BUT_UNREAD` entry is removed in the
  same change, so the suite then holds the module to writing only what the
  binary reads. Lane B135, round 5.

- **33.449** A desk shipper that can reach the fabric refuses to start without its catalogue. (2026-12-19)

  R12-LEDGER-5018's `DeskShipper::shipping_covered` refuses a shipper whose
  `reflex:<chain>` identity holds no produce grant on its stream, but only when
  `QIP_DESK_SHIP_CATALOGUE` is set; unset, it checks nothing, and no manifest
  sets it. B135 proposed making it required wherever `QIP_FABRIC_URL` is set.

  Accepted, as the fail-closed default (CLAUDE.md principle 3): when
  `QIP_FABRIC_URL` is set and the catalogue variable is unset or empty,
  `qip_desk_ship::build` refuses with a message naming the variable, and every
  manifest that sets the fabric URL mounts the catalogue. A shipper with no
  fabric URL ships nowhere and needs no catalogue. The manifest half goes
  through a patch file where the path is protected (decision 33.333). Until both
  halves land, R12-LEDGER-5018's ceiling is DEPLOY-READY: the check exists and
  is tested, and no deployed shipper is held by it. Lane B135, round 5.

- **33.450** 33.444's cycle-driven split-panel test is replaced by the lone-dissenter pin. (2026-12-19)

  Decision 33.444 asked for a cycle-driven test that a split panel narrows the
  attested grant. Lane B25 found the stock panel cannot produce one: across
  about thirty runs over `vertical_slice_decide`'s records one analyst dissents,
  below the disagreement schedule's one-third threshold, so no Disagreement
  contraction reaches `sizing_budget`. Changing the panel is `qip-agency`'s
  work and would be changing the system to suit a test. Reader r98 named the
  substitution and asked for it in writing.

  Ruling: 33.444 is amended. The cycle-driven half is
  `a_cycle_that_approves_a_thesis_over_a_lone_dissenter_issues_the_grant_with_no_disagreement_contraction`
  (qip-api `tests/mesh.rs`), which holds its premise and fails the day the
  stock panel splits past a third, naming what the next agent must assert. The
  narrowing itself is carried at the route by
  `a_split_panel_narrows_the_grant_the_attested_route_issues`. Nothing else in
  33.444 changes, and reader r98's other build work on R12-RISK-4112 — a scanner
  that sees every `observe*` call and price inputs reached through `locals` —
  stands.

- **33.451** The deployed roots may set the joint tail reserve, and the platform journals that it did. (2026-12-19)

  R12-RISK-4116's patch 4 has the three deployed roots call
  `platform.set_joint_tail_reserve_applied(true)`. Reader r98 found that
  `api_boundary`'s mutator allow-list does not name it, so the patched tree
  fails that suite, and that nothing journals the posture, so a replay cannot
  tell whether the joint world was in the reserve.

  Ruling: the roots keep the setter. It only tightens — it adds the joint world
  to the tail worlds a reserve is sized against — and an operator identity on
  a start-up act that can only make the book safer adds ceremony and no
  control. Two conditions. First, `api_boundary` names the setter as allowed,
  with a comment citing this decision; where the suite is protected the entry
  goes through the release-step patch chain beside patch 4. Second, the
  platform journals the applied posture the first time a cycle reads it, and a
  kernel test proves a replay of that journal reproduces the reserve. Lane B25.

- **33.452** A forbidden path is claimed only from the source the egress rules govern. (2026-12-19)

  R12-GCP-10060's connectivity probe asserts `api-to-internet` UNREACHABLE from
  a probe source the zone's egress rules do not govern. Reader r98 refuted the
  row on that ground: the test would pass whatever the API's own egress allows.

  Ruling: a forbidden-path test counts as evidence only when its source is
  what the rules govern — the Cloud Run revision itself or its Direct VPC
  egress, or a tagged instance standing in for a tagged workload. If provider
  `~> 6.12` cannot source a test from the revision, the module states that the
  api probe is advisory and the row drops `api-to-internet` as a forbidden-path
  claim; it does not keep a figure no one can read. Either way a committed
  post-deploy script reads each test's result and fails on a mismatch, and a
  qip-acceptance test holds every `expect` label to a reader. The patch header
  cites this decision rather than 33.148. Lane B130.

- **33.453** R12-LEDGER-5014's post-deploy check needs a fill producer, and says so. (2026-12-19)

  Reader r98 found that the ledger-lineage check, run on the node-less dev
  configuration, walks a ledger that nothing books fills into, so it can pass
  on an empty ledger.

  Ruling: option (a). The row's release acts include the execution-node enable
  patch and a node deploy, and the claim no longer says the check proves
  lineage on a node-less configuration; the release step's round 4 text and
  the check's header drop that wording. The check gives "the ledger booked no
  fills: no producer on this configuration" its own record and exit code,
  distinct from a malformed event. Given `--journal`, it runs the full walk
  through `qip ledger-lineage` and takes its exit code. A test proves that a
  route answering operations rather than fill events fails the check. Lane
  B135.

- **33.454** R12-CICD-9098's locked-cargo scan reaches the lane manifests from the test side. (2026-12-19)

  Reader r97 refuted R12-CICD-9098. Its `--locked` scan reads only `ci.yml`.
  Lane manifests under `scripts/lanes/` carry cargo acceptance commands that
  run unlocked, and a resolving `cargo test` in a lane is exactly the drift the
  row exists to stop. The reader offered two scopes: widen the acceptance test
  to scan the manifests, or make `scripts/agent-lanes.mjs` refuse or rewrite an
  unlocked command.

  Ruling: the test side. `pipeline_scripts.rs` scans the `acceptance` arrays of
  `scripts/lanes/*.json` and `scripts/lanes/fixtures/*.json` and the 9083
  patch's manifests, and the manifests gain `--locked` through
  `wave1204-B131-R12-CICD-9098-locked-everywhere.patch`, because
  `scripts/lanes/**` is protected. `agent-lanes.mjs` is not changed. It is
  itself protected, and a runner that silently rewrites a command is the
  clamping principle 2 forbids; a test that refuses the manifest says what is
  wrong and where. Lane B131b, round 6.

- **33.455** Bigtable keeps two clusters, each pinned to one node. (2026-12-19)

  Decision 33.139 says Bigtable is "a single cluster with the autoscaler's max
  pinned to its floor of 1 node", and in the same entry sets a $1,300/month
  ceiling if enabled, which is two clusters at its own $650 figure. The module
  declares two clusters in different zones, and R12-DATA-8126, R12-DATA-9184
  and an existing test require that. Lane B130 pinned both clusters'
  `max_nodes` to 1 and asked for a ruling on the count.

  Ruling: two clusters, one per zone, each with min and max at 1 node. That is
  what the requirement rows ask for and what the ceiling already prices. The
  words "a single cluster" in 33.139 are superseded. Its ceiling, design-only
  posture and off-by-default switch stand. No further module change is
  needed; B130's round 9 pin is the implementation.

- **33.456** Node metrics reach OpenObserve by an in-process push, not a second collector image. (2026-12-19)

  Decision 33.154 named "ADR 0121's push to the one OpenObserve" as the
  regional collector for R12-GCP-8036. ADR 0121 pushes the central binaries'
  registries to Cloud Monitoring and leaves the OpenObserve drain pointed at
  nothing. Lane B130 reports that the Ops Agent's metrics pipelines export to
  Google only (it did not re-read the documentation this round), so a second
  exporter is not a configuration line. Two routes remain: an in-process push
  from `qip-edge-node`, or a second collector image.

  Ruling: the in-process push. A second image is a new supply-chain admission,
  and the last third-party collector image this platform tried, the managed
  Prometheus sidecar, is still refused by the Trivy gate. The push follows ADR
  0121's rules:
  - its own thread, never `Cell::work`'s;
  - an explicit timeout, through the egress proxy;
  - a bounded buffer that drops the oldest snapshot and counts each drop;
  - a failed push counted, never retried inline.
  It is off while the OpenObserve endpoint is unset. A credential, once there
  is one, arrives as a Secret Manager file. The `qip-edge-node` change goes in
  an apps patch (decision 33.333). The lane drafts, unnumbered, an amendment to
  ADR 0121 that adds the node and the OpenObserve target. Setting the endpoint
  is a release act. Lane B130.

- **33.457** Orders that must stand on a DECIDE thesis go through their own typed door. (2026-12-19)

  R12-GOV-6127 wants an order to resolve to the hypothesis it acts on. Lane B83
  tried the check inside `Platform::submit_order`. 243 tests in 33 targets
  failed, because hand-built orders name no thesis, and `qip-api`'s operator
  `submit_order` path would have been refused as well. B83 reverted the change.

  Ruling: B83's proposal, made structural (principle 4). The ACT stage submits
  through a separate door that takes a type only a DECIDE thesis can construct,
  and hypothesis resolution is checked there. `Platform::submit_order` stays
  for operator and hand-built orders, which are attributed to the operator
  identity that placed them, not to a thesis. A test proves that the ACT stage
  cannot reach the untyped door. Lane B83 builds it in `qip-kernel`. Lane B25
  holds its own `qip-kernel` edits, the 33.451 posture journal, until B83's
  door is merged, so two lanes never edit the kernel at once.

- **33.458** The node reads ledger lag by scraping the ledger, and a stale reading halts. (2026-12-19)

  R12-RES-10127's cell halts when ledger lag passes `LEDGER_LAG_CEILING_RECORDS`.
  The node-side reader exists as an apps patch but is not wired. Lane B83 left
  open how the node gets the ledger's exposition and what a stale reading
  means.

  Ruling:
  - **Transport.** The node scrapes the ledger's own metrics listener over
    `qip-transport`, plaintext HTTP/1.1 with an explicit timeout. It does this
    on its own thread, never on the pass. The listener's address is read in
    `main.rs` like every other setting. A sidecar file is not chosen, because
    it would be a second writer of a fact the ledger already publishes.
  - **Staleness.** A reading older than three scrape intervals, or a scrape
    that fails, is treated as over the ceiling. The halt carries a reason that
    tells stale apart from over (principle 3).
  - **Why this fits ADR 0008.** The cell keeps deciding alone, within an
    envelope that includes a ledger able to record what it does.

  The interval and the horizon are named constants whose comments say why.
  The wiring goes in the existing apps patch. Both of B83's apps patches are
  release acts. Lane B83.

- **33.459** Renaming an identifier is not a fix at source for R12-CICD-7116. (2026-12-19)

  Lane B131b's patch for R12-CICD-7116 renames three mesh constructors so the
  SAST rule's name pattern no longer matches them. Reader r99 refuted the claim
  on three grounds. Decision 33.50 asks for the flow of `MeshLink` into the log
  sink to be removed and proven by the SAST gate. `.github/codeql/qip-models/README.md`
  says a rename to dodge a scanner is refused here. And
  `scripts/sast-baseline.json` still allows the mesh findings, so a green
  `sast / Analyze (rust)` run proves nothing about this change.

  Ruling: a rename is not the fix. The patch breaks the flow itself, so that
  nothing derived from `MeshLink`'s secret material reaches a log or format
  sink. It lowers the baseline entries it expects to clear
  (`qip-edge/src/mesh.rs`, `qip-api/tests/mesh.rs`, `qip-mesh/src/spine.rs`) in
  the same protected patch, so the ratchet fails if a finding remains. The row's
  own acceptance — deploy's gate job needs the simulation job, and removing the
  dependency fails a test — is mapped to a named test. The hosted SAST run on
  main stays the post-deploy check, and it now means something because the
  baseline moved. Lane B131b.

- **33.460** R12-CICD-10045's scope and ceiling. (2026-12-19)

  Reader r99 found R12-CICD-10045's private build pool incomplete. Two of its
  findings need a ruling rather than code. The pool ADR draft leaves its
  monthly ceiling as `OWNER-FILLS`. The row says "builds and tests", while only
  image builds move to the pool.

  Ruling on the ceiling: the draft cites decision 33.147. The pool's ceiling is
  priced in the deploy brief from a cited price before the pool is enabled. The
  pool stays off by default, so accepting the ADR spends nothing.

  Ruling on scope: the row covers every build or test step that produces an
  artifact that ships, or that holds the deploy identity. Those run in the
  pool, and a runner build of them is refused. Pull-request CI tests on hosted
  runners ship nothing and hold no deploy identity, so they stay outside the
  row. This is the delegated reading of "builds and tests", recorded so a
  reader grades against it. The reader's other build work stands:
  - the two remote repositories, created by Terraform;
  - the build reading through those remotes, with a test that refuses a direct
    `docker.io` or `index.crates.io` pull;
  - a refusal of the runner path once the pool is required.
  Lane B131b.

- **33.461** The mirror-lag ceiling for R12-OBS-9160 is 1000 records. (2026-12-19)
  Lane B133's round 4 replaced the two `Unbuilt` objectives with an
  under-replication objective and a mirror-lag objective. The mirror-lag
  objective needs a ceiling, and no stream has committed its own bound. The
  delegated figure is 1000 records, the consumer-lag figure ADR 0119 §2
  already uses, so the two lag objectives read against the same number. A
  stream that commits its own bound replaces this figure for that stream, and
  the objective then reads the stream's figure, not this one. The row stays
  STILL-PARTIAL: nothing in `qip-fabricd` starts the mirror, the second region
  is not authorised, and `StreamPolicy` refuses mirroring (decision 33.174
  holds that tranche).

- **33.462** The node's metrics push leaves the OBS-025 guard as it is. (2026-12-19)
  Lane B130's round 11 implements decision 33.456 by running the shared
  `qip-telemetry-drain` in `qip-edge-node`. Its patch narrows the OBS-025 test
  in `architecture.rs` so that `openobserve` may appear in three node files.
  The shared drain also drains the tracer, and OBS-025 exists to keep any
  trace export off the Reflex path. Narrowing a guard to admit a design is the
  wrong direction. The design should meet the guard.

  Ruling: the narrowing patch is not applied. The node's push calls a
  metrics-only entry point that takes the registry and no tracer, so it
  cannot export a trace by construction. The entry point lives in
  `qip-telemetry-drain`. The node names neither the full drain nor any
  string OBS-025 bans. A qip-acceptance test holds the node to that entry
  point and fails if a node file reaches the tracer-draining one. The
  OBS-025 test is unchanged.

  On 33.456's "bounded buffer": the drain keeps no queue. Each pass reads the
  registry afresh, and a failed pass is counted and backed off, so nothing
  grows, and that meets the bound. A queue that spans a collector outage is
  not wanted. The OpenObserve listener in the egress bootstrap is part of the
  same row and is built beside the push. Lane B130. Row: R12-GCP-8036.

- **33.463** R12-GCP-10060 keeps its forbidden paths, ordered in its release chain. (2026-12-19)
  Reader r100 refuted the row. After the 10060 patch alone, dev declares no
  broker and no ledger machine, so it has no governed forbidden path, and
  the row's text asks for both intended and forbidden paths. The row keeps
  the claim rather than narrowing its text. The changes:
  - The release step orders the event-fabric-broker dev patch (SEC-9128,
    after its bake) and the ledgerd patch (LEDGER-10041, after its bake)
    before the 10060 patch.
  - A release_step_patches test applies them in that order.
  - `connectivity-probes.sh` fails unless at least one governed
    `expect=unreachable` test was read and returned UNREACHABLE, wherever a
    broker or ledger instance exists.
  - A plan-time test records that the 10060 patch alone plans no governed
    forbidden path.
  Lane B130.

- **33.464** The Cloud Monitoring push is wired on dev's committed configuration. (2026-12-19)
  Reader r100 refuted R12-OBS-3118 and R12-OBS-10057 on one ground: no
  committed configuration sets `QIP_METRICS_EXPORT_PROJECT`, so the exporter
  never starts and no read-back can run. The fix:
  - A protected patch sets the project, endpoint and location for `qip-api`
    and `qip-deepbrain` on dev, with the `roles/monitoring.metricWriter`
    grant those services need.
  - The same patch ends the matching `manifest_wiring` allow-list entries.
  - A test refuses the variable without the egress route.
  `qip-fastbrain` has no egress proxy (ADR 0024) and stays out of the row's
  evidence. The read-back is a named Monitoring query, written as a
  post-deploy script, against the committed dev configuration. Lane B133,
  after its round 5.

- **33.465** R12-CICD-7116's baseline is lowered from a CodeQL run, never blind. (2026-12-19)
  Decision 33.459 asks lane B131b to break the flow and to lower
  `scripts/sast-baseline.json` for three files. A baseline lowered without a
  CodeQL run either proves nothing or turns main's SAST job red at release.
  The lane removed every name the rule reads as a source across the
  workspace, and it cannot see which flows that clears.

  Ruling: the `sast / Analyze (rust)` run on the integration pull request is
  the measurement. Once that run reports, the lane lowers each baseline entry
  to the count the run found, in a follow-up commit, and quotes the run. The
  row stays STILL-PARTIAL until then. The baseline is never lowered beyond
  what a run shows. Lane B131b.

- **33.466** The private build pool fetches crates through a named-host rule, not a registry mirror. (2026-12-19)
  Decision 33.460 asks for Artifact Registry remote repositories in front of
  the pool's pulls. Google's remote-repository overview lists the formats a
  remote repository supports: Docker, Go, Maven, npm, Python, and Apt/Yum in
  preview. It does not mention Cargo or crates.io, checked 2026-12-19. A
  crates.io mirror in Artifact Registry is therefore not available, and no
  module is written for a type that cannot be shown to exist.

  Ruling:
  - Image pulls go through one remote repository on the DOCKER-HUB preset,
    created by Terraform. A test refuses a direct `docker.io` pull in the
    build.
  - Crate fetches reach only `index.crates.io` and `static.crates.io`
    through a firewall policy rule naming those two hosts, and nothing else
    leaves the pool.
  - `cargo fetch --locked` holds every crate to its `Cargo.lock` checksum,
    so integrity does not rest on the path.
  - A test refuses any other crate source in the build.
  - The Dockerfile's base image moves to the remote repository only in a
    patch that a build run proves keeps the image id agreeing, which is a
    release act.
  The row is DEPLOY-READY once these are built and tested. Lane B131b. Row:
  R12-CICD-10045.
- **33.467** A post-deploy check that needs the execution node runs after
  the node-enable act, and it still says UNMEASURED rather than pass when it
  has nothing to read. (2026-12-19)
  Reader r101 refuted R12-OBS-9146 and R12-OBS-9162 because their checks,
  `fabric-quorum.sh` and `ledger-slo.sh`, read figures only an execution node
  produces, and committed dev config holds `execution_nodes_enabled = false`.
  The node is enabled by a release-step act already ordered
  (`node-enable-newyork-1-protected.patch`, decisions 33.15 and 33.305), so the
  check has an input after that act. What it lacks is an honest answer before
  it. The ruling:
  - Each such script reports UNMEASURED and exits 0 when its source has
    produced nothing (zero acks, zero lag readings), as `ledger-slo.sh` already
    does. A `REQUIRE_*=1` switch turns that state into a failure.
  - The release step runs the check with the switch set, and only after the
    node-enable step, so a node that never produced is a failed release
    check, not a quiet pass.
  - `post_deploy_scripts.rs` proves both: the zero case exits 0 with UNMEASURED
    and exits non-zero with the switch set.
  A reader item that asks for an `apps/*/src` patch to be applied into the
  tree stays a patch (33.333). It is met by a chain test that applies the
  patch to a scratch copy, in release-step order, and runs the patch's own
  tests there. Rows: R12-OBS-9146, R12-OBS-9162.
- **33.468** The envoy listener to the metrics collector names its host by a
  token the egress-proxy module fills from the collector's own output, never
  from a committed hostname. (2026-12-19)
  The node's metrics drain (33.456, 33.462) reaches OpenObserve through an
  Envoy listener. The collector is a Cloud Run service whose run.app host
  carries the project number, so `infrastructure/egress/envoy.yaml`, one
  static file for every environment, cannot spell it. The module's gate
  requires the hosts the bootstrap dials to equal the declared allowlist. The
  ruling:
  - `envoy.yaml` carries one placeholder token for the collector cluster's
    address. The listener and cluster sit between two marker comments.
  - `modules/egress-proxy` is the one place that renders. It substitutes the
    token from a new variable, and when the variable is null it strips the
    marked section. The rendered text is what is uploaded, what the node
    unit runs, and what `dialled` is computed from. There is still one file
    and one rendering.
  - Root `main.tf` feeds the variable from `module.openobserve`'s `uri`
    output with the scheme trimmed. No tfvars file names the host, so no
    project number is committed.
  - The gate compares the rendered dials with the allowlist plus the
    collector host when it is set. A token left unsubstituted fails the
    plan. A variable value that is not a `.run.app` host is refused by a
    validation.
  - Tests: an admission run with the variable set, and one with it null
    (no listener rendered), plus a refusal run on a non-run.app value. The
    module test mutates the substitution and the strip.
  Lane B130 owns `modules/egress-proxy` and `infrastructure/egress/` for this
  change. Rows: R12-GCP-8036, R12-OBS-025.
- **33.469** The build pool's private egress is part of R12-CICD-10045, and
  is switched on by a reviewed patch with a check that can read its result.
  (2026-12-19)
  Reader r102 refuted R12-CICD-10045 on two counts.
  - The refuse-runner step fires when the build step was skipped, so once
    the pool flip lands, every promotion to test or stage and every dev
    rerun of an already-built commit would fail. That is a defect, and it
    is fixed before anything else in the row.
  - Release step 8.7 called switching private egress on "a later reviewed
    patch", and no such patch exists.
  Decision 33.466 put the private egress inside this row, and it stays
  there; narrowing the row to drop it would leave the pool's crates path
  unproven. The ruling:
  - The lane writes the protected dev tfvars patch that sets the
    private-egress switch, ordered after the pool flip in the release
    sequence.
  - The lane writes a post-deploy script that reads the first pool build's
    log for a crates index fetch through the allow rule. It reports
    UNMEASURED with exit 0 before any pool build exists, and a REQUIRE
    switch turns that into a failure (the shape 33.467 set).
  - The pool's monthly ceiling, and the Docker Hub remote's storage, are
    stated in the deploy brief from a cited published price, and the ADR
    draft cites that line, so release step 8.1 is "number and accept" only
    (33.287).
  Lane B131b. Row: R12-CICD-10045.
- **33.470** A ledger scrape that answers without a lag series halts the cell
  as a failed scrape, and the node learns the ledger's address from the
  deploying change. (2026-12-19)
  Lane B83 proposed holding a scrape that succeeds but carries no lag series
  as ScrapeFailed, not as a ledger keeping up. Accepted, and stricter than
  33.458's text on purpose: the ledger records the series only once it has
  measured a lag, so a node cannot tell an idle ledger from one that has not
  looked. Reading silence as zero lag would let the cell re-base capital on
  a ledger nobody has checked.
  The poller reads `QIP_LEDGER_METRICS_URL`, and nothing sets it, because no
  ledger and node are deployed together. The ruling:
  - The lane writes the address patch: the execution node's startup
    template sets the variable from the ledgerd module's metrics listener
    address, as a patch ordered after the ledgerd deploy patch and the
    node-enable patch.
  - Its manifest_wiring entry lives in the same patch, because the
    committed binary does not read the variable until the apps patch lands.
  - The post-deploy check reads `qip_edge_halted{source="ledger_lag"}` on
    the node's metrics port. It reports UNMEASURED before the cell's first
    pass and fails under REQUIRE=1 when the gauge reads halted (33.467).
  Lane B83. Row: R12-RES-10127.
- **33.471** The broker headroom check of 33.137 is per broker, and it does
  not require three brokers. (2026-12-19)
  Lane B135 built the check: the root sums the catalogue's peaks into
  `sustained_peak_bytes_per_second`, and the broker module refuses a sum
  above half a journal's throughput. The lane asked whether 33.137 also
  requires three brokers. It does not. 33.137's figure is a single broker's
  headroom, and the broker count is a cost and availability question that
  R12-FABRIC-8004's ruling owns. The ruling:
  - The module divides the sustained peak by the declared broker count, and
    refuses when one broker's share exceeds half its journal throughput.
  - It refuses a broker count of zero while the catalogue declares any
    stream.
  - A tftest proves the check refuses at one broker and admits the same
    catalogue at three, so the division is seen working and not only
    written.
  Lane B135. Row: R12-FABRIC-9182.
- **33.472** Ledger fills reach the broker from the execution node, and desk
  operations reach it from Cloud Run over the trust zones' sanctioned
  publish paths. (2026-12-19)
  Lane B135 found that both committed producers exist. The node's
  `FabricSink` produces fills, and `qip-desk-ship`'s `DeskShipper` produces
  desk operations. Neither reaches a broker on committed configuration: no
  manifest sets `QIP_FABRIC_URL`, and no path from Cloud Run to the broker
  exists. The trust-zones module already sanctions
  `cognition->control-fabric` and `intelligence->control-fabric` as
  `publish`; what is missing is the network hop. The ruling:
  - R12-LEDGER-5014 uses the node. The execution node's startup template
    sets `QIP_FABRIC_URL` to the broker's internal address when a node and a
    broker both exist, as a patch ordered after the node-enable patch and
    the broker patch.
  - `ledger-lineage-check.mjs` exits 0 only after the node's first
    simulated fill is booked. Its `no-fills-booked` exit 3 is a failed
    release check once the node runs, and is not a pass.
  - R12-LEDGER-5018 uses Cloud Run. `modules/cloudrun` gains an optional
    Direct VPC egress block, off by default, for private ranges only, so
    public egress still goes through the Envoy sidecar. A tftest refuses
    `ALL_TRAFFIC`.
  - The manifest patch (reader r101's item) sets `QIP_FABRIC_URL` and
    `QIP_DESK_SHIP_CATALOGUE` only on a service whose trust zone holds a
    sanctioned publish path to `control-fabric`. An acceptance test refuses
    the URL on any other service.
  Lane B135. Rows: R12-LEDGER-5014, R12-LEDGER-5018.
- **33.473** How a Cloud Run desk shipper authenticates to the broker, and
  which shipper carries desk operations. (2026-12-19)
  Lane B135 asked two questions that 33.472 left open.

  First, the broker serves only mutual TLS (ADR 0112), and no Cloud Run
  identity holds a client certificate for it. The ruling applies 33.315's
  pattern, which made qip-api a CA Service requester to reach ledgerd:
  - Each service that runs a `DeskShipper`, and only those, becomes a CA
    Service requester (`cas_requesters` and `cas_requester_emails` in
    `security.tf`), conditional on a broker being declared.
  - It reaches the broker over `qip-tls`'s workload TLS with an explicit
    timeout. A missing or unreadable certificate stops the process at
    start-up. A non-loopback plaintext URL is refused.
  - The committed SAN-to-account table (33.268) maps its SAN to an account
    whose only grant is produce on the desk-operations stream.
  - The network hop is 33.472's private-range Direct VPC egress, on a
    service whose zone holds a sanctioned publish path to `control-fabric`.
    No bearer token is issued: 33.268 refuses a bearer alone on a
    mutual-TLS link.
  - Tests: a root tftest showing exactly the shipping services among the
    requesters when a broker is declared and none otherwise; refusal of a
    missing certificate; refusal of a plaintext non-loopback URL. Each is
    mutation-verified.
  - The hop is drafted as a further amendment to ADR 0112, numbered at
    release (33.287), and a security-engineer reads it before the reader
    pass, because it adds workload identities to the certificate
    authority.

  Second, the shipper at `qip-desk-ship/src/lib.rs:266` ships fill
  `OutcomeRecord`s on the P1 reflex-outcomes stream, and the ledger books
  them from there. Moving it would drop the fills' class and stop the
  ledger booking them. So the fill shipper stays where it is. A second
  shipper carries `ledger.operation_recorded` on the P2 desk-operations
  stream, with its own envelope, and qip-ledgerd gains a second-stream
  consumer for it (an apps patch, 33.333). The lane's draft ADR already
  assumes this. The commerce-receipt post-deploy check follows once both
  halves exist, and reports UNMEASURED before the first receipt (33.467).
  Lane B135. Row: R12-LEDGER-5018.
- **33.474** The node reads the ledger's lag over the ledger's mutual-TLS
  read API, not over its loopback listener. (2026-12-19)
  Lane B83 found 33.470's address cannot be honoured as written. The
  ledger's plaintext metrics listener is loopback-only by refusal (33.378:
  it exists for the Ops Agent on the same machine). A node on another
  machine pointed at it would read ScrapeFailed and halt on every pass.
  The ledger's mutual-TLS read API already serves `/metrics`
  (`qip-ledgerd` read_api.rs). The ruling takes lane B83's option (b):
  - The node's `LedgerLagPoller` moves to `qip-tls`'s workload TLS client,
    with the node's existing CA Service certificate and an explicit
    timeout. It scrapes the read API's `/metrics`.
  - `QIP_LEDGER_METRICS_URL` names that `https://` address. The poller
    refuses an `http://` URL whose host is not loopback, and stops the
    node at start-up when its certificate is missing.
  - The ledger's admitted-peers / SAN table (33.268) admits the node's SAN
    for reads, and the 33.470 address patch writes the read API's internal
    address.
  - Option (a), a second plaintext listener off loopback, is refused. It
    would undo the refusal 33.378 kept, and a plaintext door beside an mTLS
    one makes the mTLS one decorative (33.315).
  Tests: refusal of a plaintext non-loopback URL, refusal of a missing
  certificate, and a round trip over the in-tree TLS fixture. Each is
  mutation-verified. The post-deploy script `ledger-lag-halt.sh` is
  unchanged. Lane B83. Row: R12-RES-10127.
- **33.475** Desk-operation shipping from Cloud Run: correct 33.472's network clause; fast and deep brain only; catalogue by config file; CAS identity. (2026-12-19)
  33.472 said to add a Direct VPC egress block in `modules/cloudrun` and refuse
  `ALL_TRAFFIC`. That clause was wrong and is withdrawn. `modules/cloudrun`
  declares no service: the services are Config Connector `RunService`
  manifests in `infrastructure/gitops/envs/dev/*.yaml` (ADR 0036), and the
  module carries only identity, grants and published files. The fast-brain and
  deep-brain manifests already route egress through Direct VPC with
  `egress: ALL_TRAFFIC` into their zone subnet. No egress change is made: not
  `PRIVATE_RANGES_ONLY`, which would send public-range traffic around the VPC
  and its egress controls. The broker sits in a private range and is reached
  under the existing setting. (1) Shippers. Only the fast brain (intelligence
  zone) and the deep brain (cognition zone) ship desk operations, because
  `modules/trust-zones` sanctions `publish` to `control-fabric` from those two
  zones only. The API (application zone) has no such path; opening one widens
  the trust-zone model, and that is refused here. Its desk keeps its existing
  unset-by-design entry and its startup line `desk outcomes: NOT SHIPPED
  (QIP_FABRIC_URL unset)`. (2) Catalogue. The catalogue file reaches each
  container by the existing config-file mechanism: an entry in the
  `module "cloud_run"` `config_files` map in `catalogue.tf`, published to the
  service's config-file secret and mounted at its hash-named directory under
  `/etc/qip` by the manifest's `config-files` volume, with
  `QIP_DESK_SHIP_CATALOGUE` naming that path. No `gcs` volume (the CRD prunes
  it, per the 2026-10-13 amendment). (3) Identity. No token and no
  `QIP_FABRIC_TOKEN` value: the shipper authenticates with its CA Service
  workload certificate per 33.473, and the broker maps the certificate's SAN to
  a produce grant on the desk-operations stream only (33.268). Lane B135.
  Row: R12-LEDGER-5018.
- **33.476** Desk-operations shipping (5018) is split, and the fabric's peer-accounts wiring is its prerequisite. (2026-12-19)
  B135 found that 33.268's SAN-to-account table reaches no deployable
  process: `qip-streaming` has `PeerAccounts` and `Service::with_peer_accounts`,
  but no app calls them and nothing renders a table, so 33.473's "add an entry"
  had nothing to add to. B135 also found that `PeerAccounts::new` refuses two
  SANs mapped to one identity. Ruling: (a) pin the shipper's two start-up
  refusals (plaintext to a non-loopback fabric; a missing certificate) with
  mutation-verified tests; (b) two identities, `desk-operations-fastbrain` and
  `desk-operations-deepbrain`, each granted produce on the desk-operations
  stream and nothing else, as two grants in the fragment with catalogue tests;
  (c) the second shipper for `ledger.operation_recorded` and the `qip-ledgerd`
  second-stream consumer as apps patches with a chain test; (d) the CA Service
  requesters in `security.tf` for the fast and deep brain only, only when a
  broker is declared, and admitted to `fabric_admitted_peers`; the
  orchestrator runs and mutation-verifies its root tftest. Then (e)
  R12-SEC-8100: a `qip-fabricd` apps patch that loads the committed table and
  refuses to start without it, per 33.268, and the module that renders the
  committed rows. B135 owns all five. Rows: R12-LEDGER-5018, R12-SEC-8100.
- **33.477** Held-control release order (7113) is accepted on existing coverage; no ordering journal line is added. (2026-12-19)
  B83 found both named tests in `qip-edge-node/tests/decision_loop.rs`, and
  inverting the freeze (`if !frozen` to `if frozen`) fails both. An
  arrival-order test cannot fail with this inbox: every poll re-serves every
  unacknowledged frame, so each held inbound already carries the earlier
  policies, and a last-in-first-out release journals the same `PolicyApplied`
  sequence as first-in-first-out. A test that cannot fail guards nothing, so
  none is added, and a scheduler journal line added only to make one possible
  is not built. Lane B83. Row: R12-RES-7113.
- **33.478** The combined Network Connectivity Center ceiling is $386 a month. (2026-12-19)
  The deploy brief's NCC section left the owner to name the combined ceiling
  before the first spoke is named. Under decision 33 the only decision held
  for the owner is whether and when to deploy, so the figure is set here
  from the brief's own cited prices: $365 a month of spoke hours for the five
  declared spokes (two latency-mesh, three star) at $0.10 per spoke-hour, plus
  1 TiB a month of data transfer at $0.02 per GiB ($20.48), rounded up to
  $386. Deploying a subset of spokes is the deploy act and needs no further
  ceiling. A measured month above 1 TiB of transfer reopens the figure in a
  new decision; nothing raises it silently. Lane B130. Rows: R12-GCP-8056,
  R12-GCP-8057, R12-GCP-8058.
- **33.479** Broker headroom is one survivor's again: 33.471's division by the broker count is withdrawn. (2026-12-19)
  Reader r103's tests lens refuted R12-FABRIC-9182 on the requirement's
  zone-loss clause, and it was right. 33.137 sized the case where a zone is
  lost while a second broker is under maintenance: with at most three
  brokers, one per zone, one broker then carries the whole peak, so 33.137
  held any single broker to 50% of its journal. 33.471 divided the peak by
  the declared broker count, which admitted a peak three brokers share and a
  lone survivor cannot carry. That division is withdrawn. The module compares
  the region's peak with half of one journal's throughput, whatever the
  broker count. It still refuses zero brokers and a zero peak. Adding brokers
  buys availability and leaders, not throughput headroom; journal
  throughput buys that. Three brokers are still not required. The reader's
  second point, partitions by domain, is not taken: the catalogue's
  per-stream counts reach the fabric through `Service::apply_catalogue`, and
  `event_fabric_partitions.rs` tests them. Built by the orchestrator. Row:
  R12-FABRIC-9182.
- **33.480** Reviewer independence (9072) is judged from the agent definitions by role, never from a model trailer on a commit. (2026-12-19)
  Lane B131b's patch `l6-cicd-9072-role-model-trailers-protected.patch`
  required an `Agent-Model` trailer on every agent commit and named a model
  identifier in a code comment. The working agreement forbids a model
  identifier in a commit message or a code comment, so both are refused, and
  a gate built on them would make every compliant commit a violation. The
  ruling: (1) every agent commit at or after the cut-over carries an
  `Agent-Role` trailer, and the guard refuses one without it; (2) the guard
  reads each role's `model:` from its committed definition under
  `.claude/agents/` and refuses a change whose reviewing role resolves to the
  same model as any coding role in that change; (3) the coders keep the
  model their definitions pin, and `code-reviewer` is pinned to the same
  model `security-engineer` already uses, not to an older, smaller model:
  independence is from the coder, and a weaker reviewer is not what the
  requirement asks for; (4) no model identifier appears in any test name,
  comment, fixture message or commit message the patch adds; fixtures use
  role names and the placeholder `model-a`/`model-b` only inside the
  definitions the test writes to a scratch tree. The patch still applies
  after `l6-cicd-9083`. Lane B131b. Row: R12-CICD-9072.
- **33.481** The node's metrics push authenticates twice, in two headers, over a path the committed ingress admits. (2026-12-19)
  Reader r104 refuted R12-GCP-8036: no committed configuration gives the
  node's push a credential, and OpenObserve's internal-load-balancer ingress
  with no invoker answers nobody. The ruling: (1) the execution node's
  service account is named as the one invoker of the OpenObserve service,
  `roles/run.invoker` on that service only; (2) the push carries the
  Google identity token in `X-Serverless-Authorization`, which Cloud Run
  checks and does not pass on, and keeps `Authorization` for OpenObserve's
  own credential; the token comes from the node's metadata server, over
  the plaintext client, with an explicit timeout; (3) OpenObserve's
  credential is a dedicated ingest-only user, created by a committed
  post-deploy script that stores it in Secret Manager, and the node's
  startup fetches it into tmpfs and names it in
  `QIP_OPENOBSERVE_AUTHORIZATION_FILE` (ADR 0024's file pattern); (4) the
  lane cites the Cloud Run ingress documentation that a request from the
  node's VPC subnet with Private Google Access counts as internal under
  `INGRESS_TRAFFIC_INTERNAL_LOAD_BALANCER`, and if it does not, says so and
  stops; (5) `node-metrics-arrive.sh` runs on the node over IAP SSH with the
  same two headers, and its stub answers in OpenObserve's real response
  shape, including 401 and 403 cases; (6) an acceptance test asserts every
  variable the node's push reads has a writer in the node template. The
  root user is never used for ingest. Lane B130. Row: R12-GCP-8036.
- **33.482** NCC spokes are named by region and the root derives each network; the dev tfvars patch names them. (2026-12-19)
  Reader r104 refuted R12-GCP-8056, 8057 and 8058 because no committed
  configuration names a spoke, the root does not test the star include
  width, and the mesh has one VPC. The ruling: (1) a protected dev tfvars
  patch names the star spokes (center `engineering`; edges `service`,
  `data`) with include ranges taken from the committed subnets, and the
  latency spokes for `newyork-1` and the second node's region; (2) latency
  spokes are keyed by region, and the root derives each spoke's network
  from the committed per-region project naming (ADR 0113 splits projects at
  the second region; ADR 0118 names them), so no value is hand-written at
  deploy; the module refuses two spokes on one network; (3) root runs in
  `tests/ncc.tftest.hcl` refuse a wide star include (`0.0.0.0/0`, a /8)
  through the root and plan the dev set with its filters; (4)
  `scripts/post-deploy/ncc-hubs.sh` lists the hubs and spokes and asserts
  the star topology with a center and an edge, UNMEASURED before apply and
  a failure under `REQUIRE_NCC=1`; (5) the release-step item states the cost
  of the subset it names against 33.478's ceiling. Lane B130. Rows:
  R12-GCP-8056, R12-GCP-8057, R12-GCP-8058.
- **33.483** A machine's baked image name is written by the release step, the way an image digest is; the 10060 chain is re-cut to apply in order. (2026-12-19)
  Reader r104 refuted R12-GCP-10060: the broker and ledger patch chain fails
  at `wave1204-B28-ledgerd-deploy-image-protected.patch`, and two patches
  carry a hand-written boot image placeholder. The ruling: (1) re-cut the
  B28 patch so the documented chain applies end to end, and add a
  `release_step_patches` test that applies the whole chain with
  `git apply --check` in the stated order; (2) a bake prints the image it
  made, and a committed release-step script writes that name into the
  tfvars line, as the deploy writes image digests for R12-CICD-8030; this is
  a release-step act, not an owner act, and no image family stands in for
  it, because a family is a moving tag; (3) the row says the forbidden-path
  read needs the broker and ledger machines, so
  `connectivity-probes.sh REQUIRE_FORBIDDEN=1` is a post-deploy check once
  they exist; (4) a stub-gcloud case where a machine exists and its governed
  test reads UNREACHABLE passes, with the labels and name prefix the
  `connectivity-tests` module actually emits. Lane B130. Row: R12-GCP-10060.
- **33.484** Published packages and bundles are kept for every deployed commit and deleted for the rest after 90 days. (2026-12-19)
  Lane B131b's R12-CICD-9107 publishes each commit's crates and OCI bundle
  by digest, and the registry's cleanup policies are dry-run, so the
  repository only grows. Bounded retention is a standing product decision,
  and a store that only grows is not bounded however cheap a month of it
  is. The ruling: an active cleanup policy keeps every version a deployed
  release names (the deploy record is the list), and deletes any other
  version older than 90 days. A release stays reproducible from the log
  because its own artifacts are never in the deleted set. The policy is
  planned and tested like the module's other policies, and the deploy brief
  states the bound. Lane B131b. Row: R12-CICD-9107.
- **33.485** The desk shipper's catalogue variable is renamed
  `QIP_DESK_SHIP_CATALOGUE_PATH`. (2026-12-19)
  The root plan harness for `desk_ships_to_fabric` found that turning the
  switch on fails plan in `modules/cloudrun`, once per brain: its
  `config_files` validation requires every file-pointer variable to match
  `^QIP_[A-Z0-9_]*_PATH$`, and decision 33.475 named the catalogue
  `QIP_DESK_SHIP_CATALOGUE`. The module rule stays. It is the restrictive
  one, it keeps a configuration file from being read as a `_FILE` secret,
  and every other mounted file already follows it. So the switch was never
  plannable on in any environment, and the rename is the fix. Lane B135
  renames `qip_desk_ship::CATALOGUE_VARIABLE`, the crate's tests,
  `desk_ship_catalogue.rs`, `desk_fabric_shipping.rs`,
  `desk-fabric-shipping.tf` and the 5018 stream patch together, before any
  other 5018 work. The orchestrator then adds the root harness
  `tests/desk-fabric-shipping.tftest.hcl`, whose switch-on run must pass,
  and runs its two remaining mutations. Decision 33.475's other clauses
  stand. Rows: R12-LEDGER-5018.
- **33.486** ADR 0763 (a refused canary is reverted to stable, with an
  incident record) is accepted under decision 33. (2026-12-19)
  Reader r105 asked for a ruling, because the ADR is Proposed. It follows
  ADR 0452 decision 4 and ADR 0121 and adds no dependency. As decision
  33.287 sets out for drafts, its `Status` line changes to Accepted in the
  release patch, so being Proposed does not hold R12-CICD-9115 back. The
  row still needs r105's build work, which lane B131b takes:
  - a runnable check of the `failure()`/`status()` chain in
    `promotiontask.yaml` (an acceptance test that evaluates those exact
    expressions over every step-status combination);
  - a committed fault-injection input for dev, so the post-deploy check
    does not wait on an accidental bad canary;
  - mutations on the `push` status guard and the Argo CD application
    guard.
  Rows: R12-CICD-9115.
- **33.487** The dev node is given the committed paper plan and
  `marketable` pricing. (2026-12-19)
  Reader r105 refuted R12-LEDGER-5014's post-deploy check. The node patch
  leaves `strategy_plan_path` and `default_pricing` empty, so the node
  deploys no strategy, places nothing, and its lineage check has nothing to
  read. Decisions 33.191 and 33.203 already rule the plan: one paper-only,
  single-instrument, minimum-size plan for the simulated venue, in shadow
  mode, set in the node patch. This decision adds the pricing. It is
  `marketable`, because a resting order may never fill and the check needs
  one fill. The venue is simulated only, and no live-class venue can be
  named (the cell refuses one at `Cell::send`). The work goes in a
  protected patch that applies after `node-enable-newyork-1`. It needs a
  test that the patched dev node has both values and that the plan file
  loads. It needs a node test that runs the committed plan through
  `run_pass` with the simulated feed and asserts a fill. The exit-3 path of
  the lineage check must be reachable only when the node had an input.
  Rows: R12-LEDGER-5014, R12-OBS-9152.
- **33.488** Lane B130's flagged choices for the NCC spokes and the
  node's collector push are accepted. Those rows are post-deploy
  checks. (2026-12-19)
  - `10.1.36.0/24` is the us-central1 control-fabric subnet. It follows
    us-east4's control-fabric zone, which lane B23's broker patch puts at
    `10.0.36.0/24`, with the second octet as the region's index. Nothing
    committed or patched uses any `10.1.` range (the template's
    `image_bake_subnet_cidr` example is commented out).
  - Recorded while checking that range: us-east4's `10.0.36.0/24` holds
    dev's GKE control-plane range `10.0.36.0/28`
    (`gitops_master_ipv4_cidr_block`). The two are on different VPCs. The
    zone is on the fabric network, and the control plane peers into the
    service network. Nothing peers or NCC-connects those two networks, so
    the overlap does not stop an apply. It is still an address-plan
    collision. Any change that connects the service and fabric networks
    must first renumber one of them, and no spoke may export
    `10.0.36.0/28`.
  - The second region's project is named `<project>-<region>`. This
    follows ADR 0113's one execution project per region. The draft that
    numbers the second-region ADR at release (decision 33.287) must
    state the rule. Until it does, this decision is where it is
    written.
  - The data and engineering VPCs hold no subnet, so their star spokes
    exclude `0.0.0.0/0`. Whether Google accepts that is observed at
    apply. `scripts/post-deploy/ncc-hubs.sh` with `REQUIRE_NCC=1` is
    the check, and a refusal there is a fix to the spokes patch, not a
    reason to widen a filter.
  - R12-GCP-8036 item 4. Google's ingress page says traffic from a VPC
    in the same project is internal. Its private-networking page says a
    Private Google Access subnet reaches the default run.app URL. Joined,
    they mean the node's push reaches an internal-only collector. That
    joined reading is accepted as the basis. The first push to the
    deployed collector is the observation, and
    `node-metrics-arrive.sh` run on the node is the check. Whether
    OpenObserve's `user` role is ingest-only is checked by
    `openobserve-ingest-user.sh` at run time. That script stores the
    credential only if the collector refuses it a read.
  - R12-GCP-10060's forbidden-path read needs the broker and ledger
    machines, so the row is a post-deploy check by nature.
  None of these widens a grant, a filter or the paper-trading boundary.
  Rows: R12-GCP-8056, R12-GCP-8057, R12-GCP-8058, R12-GCP-8036,
  R12-GCP-10060.
- **33.489** R12-RISK-4096's quote gate stays out of the tree until its
  qip-api fixture can land with it. (2026-12-19)
  Integration gate g93 (a28d3c231) found the gate in
  `Platform::submit_released` refusing an order in the qip-api
  composition-root test
  `the_first_order_into_a_catalogued_universe_is_admitted_and_a_sector_past_the_cap_is_still_refused`.
  The order had no quote, trade or bar. Refusing it is correct under
  decision 33.360. The test's fixture is patch 8,
  `wave1204-B25-R12-RISK-4096-quote-gate-fixture-qip-api.patch`, and under
  decision 33.333 only a person applies a change to `apps/*/src`. A tree
  holding the gate without that fixture therefore fails its own test
  suite, and no pull request to main can go green.

  The gate's call site in `submit_released` moves into a kernel patch.
  That patch is chained immediately before patch 8, and the two are
  applied together at release. A tree that holds only one of them fails.

  Everything that does not change behaviour stays in the tree: the
  predicates `order_without_quote` and `order_priced_on_a_bar_only`, the
  114 fixture seeds, and quote_gate.rs. quote_gate.rs moves with the call
  site if it cannot pass without it.

  The chain test applies both patches in order to a scratch tree. It runs
  qip-kernel's quote_gate and qip-api's tests there, and both must be
  green. It must also fail when only the kernel patch is applied.

  Lane B25 makes the change with a revert-style commit, never a history
  rewrite. Decision 33.360's gate is unchanged; only where it lives until
  release moves. The row stays a deploy-ready candidate whose release act
  is "apply the kernel gate patch, then patch 8". Rows: R12-RISK-4096.

- **33.490** Lane B135's desk shippers are issued a fabric token. They do
  not get a token-less link.
  - Decision 33.331 keeps mutual TLS and a token on every fabric client.
    A shipper is a fabric client, so the same rule holds for it.
  - Each shipping service gets its own Secret Manager secret, mounted as a
    file and read through the `_FILE` indirection. Its hash goes into the
    broker's token map beside the others. It is never an environment value.
  - `desk_ships_to_fabric` issues the secret and the mount in the same
    change that grants the stream, so a deployed shipper cannot start
    without its token.
  - The transport keeps a single constructor. A token-less path would be a
    second way onto the broker, and no row needs one.

  Review: none needed; this applies 33.331. Rows: R12-LEDGER-5018.

- **33.491** A shipper's certificate name maps to the reflex identity it
  already ships fills under (`reflex:desk`, `reflex:desk-deep`). That
  identity is also granted produce on `desk-operations`. The
  `desk-operations-<service>` identities of 33.476 are retired.
  - The peer table maps one certificate name to one identity, and each
    shipper needs to produce on both streams. One identity must hold both
    grants.
  - The reflex identity is the one to keep. Its own-key grant on the P1
    outcomes stream is older, and readers have read it. The desk-operations
    identity was built today and nobody has read it yet. Changing the newer
    piece costs less evidence than changing the older one.
  - The added grant is produce on one P2 stream. Nothing on P1 widens.
  - The peer table gains rows for ledgerd, the edge nodes and the shippers,
    rendered from their account ids. No row is typed by hand.

  Review: none needed. Rows: R12-LEDGER-5018.

- **33.492** Central clients reach the broker through a third broker
  interface, on the service network. This is lane B130's option (b) for
  `QIP_FABRIC_URL` in `qip-api` and `qip-deepbrain`.
  - It is the pattern of 33.338, which gave nodes a Reflex interface. It
    needs no NCC link, so 33.488's renumbering precondition does not apply.
  - The interface goes in a broker subnet of the service network. The lane
    picks a range that overlaps nothing in the committed address plan and
    records it.
  - A firewall rule admits only the api and deep-brain egress ranges, and
    only on the broker port. Mutual TLS and a token apply, as 33.331 says.
  - The plan refuses a broker machine type with too few vCPUs for three
    interfaces.
  - Option (a) is not taken. It needs a renumbering and a paid link.
    Option (c) is not taken either: it records the gap without closing it.

  Review: none needed. Rows: R12-FABRIC-1027.

- **33.493** R12-FABRIC-8092 closes without changing `storage_target`.
  - 33.382 already moved the `storage_target` hunk to R12-FABRIC-10156.
    8092's bucket target is the broker archive that lane B130 built.
  - The managed `cloud_storage` port refuses construction
    (`StorageSettings::preflight`). Building that port stays with
    R12-FABRIC-10156. It is not a new row.

  Review: none needed. Rows: R12-FABRIC-8092, R12-FABRIC-10156.

- **33.494** The post-deploy check that retries one batch and finds one
  archived object runs on the execution node, over IAP SSH, as the node's
  own identity. It uses the fabric client `qip-edge-node` already has.
  - No operator identity is admitted to the broker by name. Every admitted
    peer is one more name that can produce, so the check adds none.
  - The check mode is new code in `backend/crates/apps`. Under 33.333 it
    arrives as an apps patch, with its chain test.

  Review: none needed. Rows: R12-FABRIC-8092.

- **33.495** Decision 16's two preconditions for R12-CICD-9072 are named
  here. They are the two lane B131b found in the build:
  1. The owner applies the `.claude/agents` hunk, nine files that agents may
     not edit.
  2. The workflow that runs `agent-guard.mjs change` also checks out
     `.claude/agents` and passes `--agents`.

  Until both land, a change that carries both a coder and a reviewer role is
  refused with "no agent definitions were given".
  - The workflow edit goes into 9072's protected patch, with a test that
    refuses a workflow lacking the checkout or the flag.
  - `lane_manifest.trailer_required_after` takes the instant of the apply
    commit, as 33.320 says. The generated round manifest is committed at
    `lane_manifest.path` in the same release act.
  - Neither of these is a build item. Both are release acts.

  Review: none needed. Rows: R12-CICD-9072.

- **33.496** Weekly usage passed 70% at 20:48Z (76%). Under the hourly rule,
  at most three build lanes run.
  - B135, B131b and B130 keep running, because each holds rows with rulings
    just given.
  - B25, B83 and B133 finish their current item, push, report, and stand
    down. Their queues stay in their lane files for the next slot.

  Review: none needed. Rows: none.

- **33.497** The lineage check that 33.487 describes exits 3 only when the
  node has raised at least one signal. It reads the node's own `/metrics`
  over IAP SSH and sums `qip_edge_signals_raised_total` across its kinds.
  - A node that raised no signal had nothing to trade on. Nothing it placed
    has lineage to trace, so a missing lineage there is not a defect. The
    check reports UNMEASURED and exits 0.
  - A node that raised a signal and left no lineage is the failure the check
    exists for. That case exits 3.
  - Copying the node's environment is not the input. It shows the
    configuration, not that a plan met a market.
  - An unreadable `/metrics` is also UNMEASURED, never exit 3. A check that
    fails on its own blindness reads as a finding about the node.

  Review: none needed. Rows: R12-LEDGER-5014.

- **33.498** The committed paper plan for R12-LEDGER-5014 is the slice
  fixture `backend/crates/apps/qip-edge-node/fixtures/slice-strategy-plan.json`.
  It has one strategy, the microprice rule and no inline model.
  - The plan 33.191 describes, with an inline model, belongs to
    R12-MODEL-9009 and is not written yet. When that row lands it, the
    node-plan patch changes one path.
  - 5014 asks for a committed plan that fills on the simulated venue under
    marketable pricing. The fixture does that, and
    `the_committed_plan_under_marketable_pricing_fills_on_the_simulated_feed`
    proves it from disk.

  Review: none needed. Rows: R12-LEDGER-5014, R12-MODEL-9009.

- **33.499** The R12-FABRIC-8092 archive probe writes one record to
  `telemetry.local` (P4, derived state). The producer id is `<cell>-probe`
  and the payload is marked as a probe. This is lane B130's option 1.
  - The first three streams feed the system of record, the point-in-time
    journal and `reflex.fabric_gap`. A probe there would be a false fact in
    the record. P4 holds derived state, which can be rebuilt.
  - If P4 segments are not archived, the probe cannot find an object there.
    The lane then drafts a dedicated probe stream with a short seal age, and
    its topic, as an ADR draft. The orchestrator numbers the ADR. The lane
    does not write the probe to P2.
  - The check polls up to a bound it states, for the segment to seal. After
    the bound it reports UNMEASURED. It never hangs.

  Review: none needed. Rows: R12-FABRIC-8092.

- **33.500** The NCC spokes patch is split in two, after reader r106.
  - The star patch carries the engineering centre, the service edge and the
    data edge. Each of those networks exists, so it is releasable now and
    checked alone. `ncc-hubs.sh` accepts a star-only deployment under
    `REQUIRE_NCC=1`.
  - The latency patch carries the region spokes. It is ordered after a held
    second-region fabric patch, which creates `<project>-us-central1`, its
    `qip-dev-fabric` network and the `10.1.36.0/24` control-fabric subnet
    (33.488).
  - The root plan refuses a latency spoke whose region declares no fabric
    subnet. A spoke that points at a missing network then fails at plan,
    not at apply.
  - A guard test refuses any spoke that exports `10.0.36.0/28`, the dev GKE
    master range, as 33.488 requires.
  - The B23 broker dev patch, which creates the control-fabric zone, is
    listed before the spokes in release-step item 5.
  - Creating the second-region project is a release act for the owner. The
    patch that does it is build work.

  Review: none needed. Rows: R12-GCP-8056, R12-GCP-8057, R12-GCP-8058.

- **33.501** SRV discovery for a Reflex node resolves to an address the node
  can reach. The resolver line names its port. Both points come from reader
  r106.
  - The template writes `QIP_FABRIC_SRV_RESOLVER=169.254.169.254:53`.
    `FabricDiscovery::read` stays strict and does not default a port.
    Refusing a guess is the rule. The fault was the rendered value, not the
    parser.
  - A Rust test feeds the four rendered values into `FabricDiscovery::read`
    and requires success. Dropping the port must fail it.
  - The broker's records for the zone a Reflex node resolves carry the
    broker's Reflex addresses. That zone is visible only on the Reflex
    network. The fabric-network zone keeps the fabric addresses.
  - A Terraform test holds that the A record the node's zone returns equals
    the address in `local.fabric_url`.
  - A post-deploy check reads the node's `qip_fabric_address_source` gauge
    and requires `source=srv`. It reports UNMEASURED before a node runs.

  Review: none needed. Rows: R12-FABRIC-10016.

- **33.502** Lane B25 keeps running for reader r107's build work. The lane
  cap of 33.496 rises from three to four while that work lasts.
  - On 2026-12-13 the owner said to run until the limit itself stops work.
    The three-lane cap is the orchestrator's own pacing rule, not the
    owner's, so it gives way when a lane holds the rows nearest to
    ready-to-release.
  - B25 holds four rows that readers have now read twice: R12-RISK-4116,
    R12-EXEC-1169, R12-RISK-4112 and R12-RISK-4114. Each refutation names
    one small, concrete item.
  - B83 and B133 still stand down after their current item. B25 stands down
    once r107's items report.

  Review: none needed. Rows: none.

- **33.503** ADR 0764 is lane B130's probe-stream draft, accepted under
  decision 33. (2026-12-20)
  - Decision 33.499 put FABRIC-8092's archive probe on `telemetry.local`,
    if P4 is archived. It is not: the stream is `derived_state`,
    `archive_required` is false, its ack profile is `none`, and nothing may
    produce to it. A probe there would find nothing for a reason unrelated
    to the broker.
  - The draft declares `probe.local` (P3, episodic, archived, seal 1000 ms,
    one topic, one record a minute). Only the cell's own identity may
    produce to it.
  - It adds no dependency, no billed resource and no order path, and keeps
    ADR 0100 and ADR 0112. Its Status line changes to Accepted in the
    release patch, as 33.287 sets out for drafts.
  - The number was claimed in the index in its own commit (b62d798ff), after
    re-reading the branch and `origin/main`. The highest was 0763.

  Review: none needed. Rows: R12-FABRIC-8092.

- **33.504** Lane B131b's commit refused by the command guard is held for the
  owner. (2026-12-20)
  - The guard refuses any command holding both `gcloud ` and ` delete `. The
    lane's commit message described the registry's delete cleanup policy, so
    a commit-and-push of CICD-9107's cleanup work was refused as "a cloud
    resource deletion". No resource is deleted by that command.
  - The rule says a guard refusal is a person's to decide and is not routed
    around, so the message is not reworded and the commit is not re-sent
    another way. The lane stashes the work (`9107-cleanup-held-for-owner`),
    discarding nothing, and continues with CICD-10045 and CICD-9072.
  - The owner is asked in the status. This is the one decision taken out of
    decision 33's delegation, because the rule names a person.

  Review: the owner. Rows: R12-CICD-9107.

- **33.505** R12-RISK-4116's synthetic-world test covers a short book and a
  hedged book. Their absence is not written down as a scope limit.
  (2026-12-20)
  - Reader r107 asked for both. Lane B25 stated a two-long-book scope
    instead, because the fixture declares no borrow.
  - The row says risk stresses "the book", and a short book is where a tail
    world bites differently. So the fixture declares a borrow, and the test
    measures all four books.

  Review: none needed. Rows: R12-RISK-4116.

- **33.506** R12-EXEC-1169 is fed a committed tape with a planted NWSC
  claim. (2026-12-20)
  - Lane B25 found that the deep brain's own loop on the committed plan
    seeds the market factory and places no order, because no feed it reads
    carries an NWSC claim. Today an operator order is the only thing that
    debits the factory's inventory, which the row does not accept.
  - The tape is committed outside `data/**` and the apps' `src`. It is read
    through `QIP_DEEPBRAIN_TAPE_PATH`, which dev's deep-brain manifest sets.
  - A test in which a cycle-originated order debits the inventory replaces
    the operator leg. The post-deploy health-body check goes in a scripts
    patch.

  Review: none needed. Rows: R12-EXEC-1169.

- **33.507** Lane B25 keeps running under 33.502's cap of four, for reader
  r110's RISK-4096 tests and the rest of r107's items. (2026-12-20)
  - Weekly usage stood at 81% at 00:50Z.
  - The owner's instruction of 2026-12-13 is to run until the limit stops
    work. These are the rows readers have read twice.

  Review: none needed. Rows: R12-RISK-4096, R12-RISK-4112, R12-RISK-4116,
  R12-EXEC-1169.

- **33.508** R12-EXEC-1169's tape is deferred. Lane B25 builds reader
  r111's RISK-4114 work, then stands down. (2026-12-20)
  - Lane B25 measured the tape of 33.506 as a multi-hour build with an
    uncertain outcome. The test-only demonstration tape needs about 600
    periods. Nothing guarantees that a planted NWSC claim yields a cycle
    order through the panel and the gates.
  - Weekly usage stood at 85% at 01:54Z. Above 70% the cap is three lanes,
    and B25's stand-down brings the count back to three.
  - Reader r111 refuted RISK-4114's code-path lens. `apply_corporate_action`
    writes the price history outside any `observe*` name, and no scan reads
    it. That work is small, and it is the lane's own row.

  Review: none needed. Rows: R12-EXEC-1169, R12-RISK-4114.

- **33.509** The 8092 probe writes to a new topic, `probe.recorded`, as
  ADR 0764 says. (2026-12-20)
  - Lane B130 found that a deployed broker refuses every produce on a
    stream that names no topic (ADR 0215).
  - Reusing an existing P3 research topic would file a probe record under
    a research schema, which the ADR set out to avoid. A probe record that
    a consumer of that topic reads as research is a wrong fact in the log.
  - The cost is a new `Topic` variant and its lock rows, all in libraries,
    with no apps patch except the node's check mode.

  Review: none needed. Rows: R12-FABRIC-8092.

- **33.510** The second-region fabric patch that 33.500 holds the latency
  spokes behind is deferred. (2026-12-20)
  - It needs a second network instance in another project, so a provider
    alias in the foundation root. Only the owner's foundation apply creates
    it.
  - It closes no row before a deployment. Lane B130's time goes first to
    rows that can reach DEPLOY-READY. Revisit it after the 8092 probe and
    the clients' half of 1027.

  Review: none needed. Rows: R12-GCP-8057.

- **33.511** R12-FABRIC-9182's daemon boundary is proved by a held apps
  patch. (2026-12-20)
  - Reader r111 upheld the code paths and refuted the tests.
    `qip-fabricd` and `qip-ledgerd` both refuse
    `partitions > MAXIMUM_PARTITIONS`, but neither daemon's tests parse
    1024. A `>` to `>=` mutation survives in both.
  - The acceptance test compares the three constants, not the comparisons.
  - The apps' `src` changes only through a patch (33.333). Lane B130 builds
    the patch with a test that parses 1024 and 1 in each daemon, fires the
    mutation in a throwaway worktree, and adds a check that the patch
    applies.

  Review: none needed. Rows: R12-FABRIC-9182.

- **33.512** The broker's service-interface clients are the two services
  that ship, `qip-fastbrain` and `qip-deepbrain`. This corrects 33.492, which
  named `qip-api` and `qip-deepbrain`. (2026-12-20)
  - Lane B130 found that `modules/trust-zones` gives a `publish` path to
    `control-fabric` from `intelligence` and `cognition` only.
    `application-identity`, where `qip-api` runs, has none.
  - `desk-fabric-shipping.tf` names the shippers as the fast brain and the
    deep brain. `qip-api` keeps its NOT SHIPPED start-up line.
  - With 33.492's list, the firewall would have refused the fast brain's
    subnet and admitted the API's, which has no path and no shipper.
  - The client ranges are derived from the shipper set, so the firewall
    and the shippers cannot name different services. A shipper's
    `QIP_FABRIC_URL` is the broker's service address when the service
    interface is declared.
  - Giving `qip-api` a path would need a trust-zone change. That is not
    taken, because no row needs the API to publish.

  Review: none needed. Rows: R12-FABRIC-1027.

- **33.513** Lane B135 takes reader r112's RISK-4116 and RISK-4096 work
  while lane B131b stays in `qip-kernel`. (2026-12-20)
  - Lanes that run together do not share a library or app crate, because
    two lanes editing one crate collide on merge.
  - B131b edits only its own `body_schema_lock` test files in `qip-kernel`,
    never the crate's source. B135 works in `tests/stress.rs`,
    `qip-survival` and the kernel source the borrow input needs. No file is
    shared, so the reason for the rule does not apply.
  - B135's own rows have nothing left but release-step acts, and the RISK
    rows are tier 1. Leaving them for a free slot would idle a lane.

  Review: none needed. Rows: R12-RISK-4116, R12-RISK-4096.

- **33.514** RISK-4096's borrow half reads the simulated broker's own borrow
  availability. It is declared platform-generated in a committed licence
  record under ADR 0157. (2026-12-20)
  - Reader r112 found that `Platform::observe_borrow` has no production
    caller, so the row's measurement arm receives nothing, and every short
    is refused for want of an input rather than on a reading.
  - The platform only paper-trades, and the simulated broker is its only
    execution target. The borrow a paper short can get is the simulated
    broker's, so that is the honest reading.
  - A licensed vendor source stays an owner decision for any later
    real-money posture. It is not taken here, and nothing here creates a
    live path.
  - `margin::estimate_exit` gets a production caller, or its time-to-exit
    finding is journalled from the kernel. Either way the row's arm is fed.

  Review: none needed. Rows: R12-RISK-4096.

- **33.515** R12-LEDGER-5018's consumer wiring moves from lane B135 to
  lane B130. (2026-12-20)
  - Reader r113 refuted the row's callers. The `ledgerd` module never
    writes the operations-stream pair, so a deployed ledger never reads
    desk-operations, and the receipt check stays UNMEASURED on every
    committed configuration.
  - The work is broker, ledger module and patch-chain wiring, which is
    B130's ground. B130's queue was empty. B135 holds three RISK rows.
  - No two lanes share a crate. B130 works in Terraform, the ledger apps
    patch and the receipt-check patch. B135 works in `qip-kernel` and
    `qip-survival`.

  Review: none needed. Rows: R12-LEDGER-5018.

- **33.516** Reader r114's refuted rows, and which lane builds each.
  (2026-12-20)
  Reader r114 (tree `a0057bdc9`) upheld FABRIC-10016, FABRIC-9182,
  FABRIC-8092 and CICD-9072 in both lenses. It refuted GCP-8056, GCP-8036,
  FABRIC-1027, LEDGER-5014 and RISK-4116 in the callers lens, and SEC-8100
  in the tests lens.

  Decided:
  - LEDGER-5014 moves from B135 to B131b. GCP-8036 moves from B130 to
    B131b. Each is one script and its test, and B131b's own queue is a
    long tail of journal-only bodies (CICD-10203) that can wait. B135
    and B130 were told to stay off those files.
  - B135 takes RISK-4116 and SEC-8100's tests, after the RISK-4114/4112
    fix already in flight, and before RISK-4096.
  - RISK-4116's ADR 0685 revision is a protected patch under
    `docs/blueprint/lanes/`, with an accept-and-number step in the
    release step. `scripts/agent-policy.json` makes `docs/adr/0*.md`
    add-only, so an existing ADR is never edited in place by a lane.
  - B130 takes FABRIC-1027, then GCP-8056, after LEDGER-5018.
  - GCP-8056's second-region ADR draft names the NCC star spokes and
    their monthly cost from the deploy brief's cited price, inside
    33.478's ceiling. The placement guard moves only through the 8053
    patch.

  Review: none needed. Rows: R12-GCP-8056, R12-GCP-8036, R12-FABRIC-1027,
  R12-LEDGER-5014, R12-RISK-4116, R12-SEC-8100.
- **33.517** Who runs the commerce receipt fetch, and what it counts as a
  receipt. (2026-12-20)
  Lane B130 built the receipt fetcher for R12-LEDGER-5018 and left three
  points open.

  First, which identity fetches. The ledger admits peers by SAN (33.268).
  Today it admits qip-api (33.315) and, for reads, the execution node
  (33.474).

  Decided:
  - The fetch runs on the execution node over IAP SSH, as the lineage
    check does (33.497, R12-LEDGER-5014). It uses the node's own CA
    Service workload certificate, which 33.474 already admits for reads.
  - No new identity is created. No certificate or key leaves the node.
    No key is downloaded to an operator's machine.
  - The fetcher sends the read as the ssh command and parses the body it
    gets back. A node that cannot be reached exits 1, never UNMEASURED.
  - The release step names `--node`, `--zone`, `--project` and the
    node's certificate paths, taken from the execution-node template.
  - A test pins those paths to the template, so the two cannot drift.

  Second, what counts as a receipt. The check counted every debit into
  inventory, so a returned move would also count.
  - If a posting carries its operation kind, only receipt-kind debits
    count. A return must not satisfy the check, and a test must prove it.
  - If postings do not carry a kind, the check's record states that
    limit. The row's remaining text names it, and it is not claimed.

  Third, `QIP_LEDGER_EXPORT_KEY`. B27's direct form, which the binary
  refuses, was in neither list of `ledger_arms.rs` on the landed chain.
  B130 added it to `UNARMED_AFTER_PATCHES`, with its reason, inside the
  ledger operations pair patch. That patch applies last in the chain, so
  the applied tree is green. That is accepted.

  Lane B130. Review: none needed. Rows: R12-LEDGER-5018.

- **33.518** Reader r115's refuted rows: the build pool's egress and the
  lineage check's fill-events fetch. (2026-12-20)
  Reader r115 (tree `47f372f38`) upheld GCP-8036 in both lenses. In the
  callers lens it refuted CICD-10045 and LEDGER-5014.

  Decided:
  - CICD-10045. The build pool's egress allow list must equal what a pool
    build actually reaches. Three hosts are not enough:
    - The step image's registry host must be allowed, and so must every
      FROM host.
    - Google APIs (Logging, Storage) are reached through a Private Google
      Access range rule, never a wildcard host.
    - The metadata server must be reachable.
    The set is cited to the Cloud Build private-pool and Private Google
    Access documentation. A test derives the image hosts from
    `infrastructure/cloudbuild/build-image.yaml` and the Dockerfile, so
    the allow list cannot drift from the build. Lane B131b.
  - LEDGER-5014. Its fill-events fetch joins 33.517's node-side read:
    - One read runs on the execution node over IAP SSH with the node's
      workload certificate.
    - It serves both the commerce receipt fetch (R12-LEDGER-5018) and the
      fill-events fetch the lineage check reads.
    - The operator-side `curl --cert client.pem` instruction is removed
      from the check's header and from the release step. 33.517 forbids a
      key on an operator's machine.
    Lane B130, which builds the read once rather than twice. B131b stays
    off `ledger-lineage-check.mjs` from now on.
  - GCP-8056 moves from B130 to B131b, so that B130's queue is the node
    read and FABRIC-1027 only.

  Review: none needed. Rows: R12-CICD-10045, R12-LEDGER-5014,
  R12-GCP-8056.

- **33.519** How the execution node reads the ledger, now that two premises
  of 33.517 have proved false. (2026-12-20)
  Lane B130 found the following while building 33.517's node-side read:
  - The node's workload key lives only in memory (ADR 0112,
    `QIP_TLS_MODE=cas`). Its startup template writes no certificate and
    no key file. The only TLS file on disk is the trust roots.
  - The ledger admits qip-api alone. `ledger_admitted_peers` in
    `infrastructure/terraform/fabric.tf` filters `cas_san_of` on `api`.
    33.474's admission of the node for reads was decided but never built.
  So "curl with the node's certificate paths" cannot work. There are no
  such paths.

  The orchestrator found a third fact. The ledger read API is not
  read-only for the peers it admits. `qip-ledgerd`'s `read_api.rs` lets
  any admitted peer POST `/api/v1/ledger/custody-halts/ack`. Admitting
  the execution nodes into the one list would let every node
  acknowledge a custody halt.

  Decided:
  - The node reads the ledger through a `qip-edge-node` subcommand,
    `ledger-read`. It is an apps patch, ordered after the archive probe's
    (33.494).
    - It uses the node's in-process workload certificate.
    - It issues GET only, to a constant whitelist of three read-only
      routes: trial-balance, postings by account, fill-events.
    - It has an explicit timeout and a server name.
    - It runs over IAP SSH under systemd-run, as the probe does.
    No key leaves the node and no new identity is made. The commerce
    receipt fetch (R12-LEDGER-5018) and the lineage check's fill-events
    fetch (R12-LEDGER-5014) both use it. The operator `curl --cert`
    instructions are removed.
  - The ledger's admission is split in two:
    - Readers: the node SANs and qip-api's, admitted for GET and HEAD.
    - Acknowledgers: qip-api's SAN alone, admitted for the custody-halt
      acknowledgement.
    A ledgerd apps patch adds the second list. Start-up refuses an
    acknowledger the reader list does not hold.
    The root passes only the api SAN as an acknowledger. Plan tests prove
    a node SAN can never be one.
  - Tests:
    - A node SAN gets 403 on the acknowledgement and 200 on a GET.
    - Mutation: merge the two lists. A node's acknowledgement then
      succeeds, and the test must fail.
    - The subcommand refuses any other path or method before it opens a
      socket. It constructs no Placer.
  - The pin test becomes the unit's `QIP_TLS_TRUST_ROOTS_PATH` equal to
    the file the template writes. 33.517's certificate-path pin is
    withdrawn.

  The paper-trading boundary is untouched. This is a read path with no
  order path, and none of the three layers changes: Terraform's
  autonomy refusal, the composition roots' refusal, and `qip-edge`'s
  paper-only `Cell`.

  Lane B130. Review: none needed. Rows: R12-LEDGER-5018, R12-LEDGER-5014.

- **33.520** Where FABRIC-1027's post-deploy check reads its evidence.
  (2026-12-20)
  Reader r116 (tree `bd8222437`) refuted R12-FABRIC-1027 in the callers
  lens.
  - `scripts/post-deploy/fabric-service-clients.sh` curled each brain's
    run.app URL from the operator's shell.
  - Both brains are internal-only ingress in dev, and no principal holds
    `run.invoker` on either.
  - So the check would fail even when shipping worked.

  Decided:
  - No invoker grant on either brain, and no wider ingress, is added to
    make a check runnable. A grant made for that reason is the kind
    `.claude/rules/domains/infrastructure.md` forbids.
  - The check reads the broker's own metrics on the broker machine over
    IAP SSH, as the lineage check reads the node's. The evidence is
    produce accepted under the two desk accounts in the committed
    SAN-to-account table (33.268).
  - If the broker has no per-account produce series, one is added at the
    seam where the produce is accepted. Its label is bounded by the
    committed account table, never a runtime string.
  - The check reports:
    - "broker unreachable" with exit 1;
    - "no desk produce yet" as UNMEASURED with exit 0.
  - A test pins the port the check reads to the broker module's template.
  - Release-step item 9a says what the check reads and where it runs from.

  Lane B130, after 33.519. Review: none needed. Rows: R12-FABRIC-1027.

- **33.521** The build pool fetches npm packages from the public registry
  by name. (2026-12-20)
  Reader r117 (tree `c82cf9a9f`) refuted R12-CICD-10045 in the callers
  lens.
  - The portal and landing Dockerfiles run `npm ci`.
  - `frontend/package-lock.json` resolves its packages from
    registry.npmjs.org, and `deploy.yml` builds the portal through the
    pool.
  - 33.518's reviewed egress set held no npm host. So the first deploy
    after private egress is switched on would fail at `npm ci`.

  Decided:
  - The pool allows registry.npmjs.org by name on 443. A reason comment
    cites the lockfile.
  - An Artifact Registry npm remote would need a build-time credential.
    It stays a later decision, not part of this row.
  - A guard test reads every `resolved` host in each lockfile a pooled
    Dockerfile copies, and every fetch command in those Dockerfiles. It
    fails on any host the egress set does not allow.
  - A post-deploy check reads the portal build's log for npm fetches.

  Lane B131b. Review: none needed. Rows: R12-CICD-10045.

- **33.522** R12-GOV-6126 closes on two built items and two argued
  ones. (2026-12-20)
  Lane B135 (head `e9c617493`) built item 4 in the kernel:
  `Platform::age_open_orders` ages the desk's open orders between
  cycles. It asked whether to touch `qip-execution-engine` for items 1
  and 3.
  - Item 1, built. The crossing check comes out of `submit_batch` as a
    pure `OrderManager` function in `qip-execution-engine`. `submit_batch`
    and the ACT stage both call it, so one check has two callers. ACT runs
    it as a pre-pass over the cycle's legs before `submit_reasoned`, and
    refuses a crossing leg before any adapter. A `run_cycle` test proves
    it, with a mutation.
  - Item 3, not built. The desk-wide message allowance already refuses
    quote stuffing before any adapter, on every venue. A per-venue
    schedule could only narrow it. No committed per-venue figure exists,
    and inventing one would be a guess. A venue schedule waits until a
    venue publishes one.
  - Item 2, not built. No venue in the committed configuration declares a
    close, so marking the close cannot arise on any deployed path. The
    check exists and is tested for the day a venue with a close is added.
  - Item 4's deployed caller is an apps patch under
    `docs/blueprint/lanes/`. The root that holds the desk's `Platform`
    calls `age_open_orders` on a timer. Its interval is at most half the
    shortest order time to live, and the patch states it.
  - Order for the lane: reader r117's refutations first (RISK-4114 and
    RISK-4112's scan, SEC-8100's edge-node branch, RISK-4096's tests),
    then items 1 and 4.
  - R12-EXEC-5080: slice 3 is built (`Platform::route_created_product_fills`
    called from `submit_released`). The row stays BUILD. The factory turned
    on in a committed breadth plan waits on R12-EXEC-1169, deferred under
    33.508.
  - Paper boundary untouched.

  Lane B135. Review: none needed. Rows: R12-GOV-6126, R12-EXEC-5080.

- **33.523** The node's ledger read gets a network path, and the pool
  reaches the Alpine mirror. (2026-12-20)
  Reader r118 (tree `06deab198`) refuted all three claims in the callers
  lens. Each finding was checked against the tree before this decision.
  - R12-LEDGER-5018 and R12-LEDGER-5014. No execution-node firewall rule
    reaches the ledger's port 8090. `modules/execution-node/main.tf`
    declares `deny_egress` and allows only Google APIs, the central plane
    on 443 and 8080, venues, the broker and the peer mesh. The trust-zone
    matrix grants `execution->ledger` only `append`. So the node's
    `ledger-read` would time out on a deployed node.
  - R12-CICD-10045. `portal.Dockerfile` runs `apk add` in its final stage.
    That stage fetches from the Alpine mirror, which the pool's egress set
    does not hold. The package-host guard scans only npm and cargo, so it
    passed while the portal build would fail.

  Decided:
  - The network path arrives with the admission, not before it. The
    execution-node module gains a ledger-read egress rule: tcp on the
    ledger's port, to one /32 address, count zero when no address is
    given. The module's own plan test admits a good address and refuses a
    range wider than /32. The root wiring of the address, and
    `execution->ledger` gaining `read` in the trust-zone matrix, go into
    the read-peers protected patch beside the admission split (release
    step item 14).
  - One acceptance test applies the ledger patch chain in release-step
    order on a clean tree, with `git apply --check` at each step. It
    replaces the name-presence proof of item 14's order.
  - R12-LEDGER-5018 claims that a debit exists, and its receipt check
    reports UNMEASURED until one does. The lane adds an in-process test
    that the operations event a desk shipper emits is booked as a debit,
    if that code path exists in the tree. If it does not, the lane names
    the missing producer and the row stays BUILD.
  - The pool allows `dl-cdn.alpinelinux.org` by name on 443 only. A
    pooled Dockerfile's apk repositories must be https. The guard reads
    every `apk add`, `apk upgrade` and `apk update` RUN, and every
    `--repository` or `-X` URL. It also fails closed on any other fetch
    command it does not recognise in a pooled Dockerfile, such as `curl`,
    `wget`, `apt-get`, `pip` or `go`, rather than passing it unread. The
    post-deploy check also fails on an apk fetch error in the build log.

  Lanes B130 (ledger) and B131b (pool). Review: none needed. Rows:
  R12-LEDGER-5018, R12-LEDGER-5014, R12-CICD-10045.

- **33.524** Reader r119 and r120 findings: what each lane builds next.
  (2026-12-20)
  Reader r119 (tree `842428d9c`) upheld R12-SEC-8100, R12-RISK-4115 and
  R12-RISK-4096 in both lenses. It refuted R12-RISK-4114 and
  R12-RISK-4112 again. Reader r120 (tree `b4d511450`) refuted
  R12-CICD-10045, R12-GOV-6126 and R12-FABRIC-1027. Each finding was
  checked against the tree.
  - RISK-4114 and RISK-4112. The price-history writer scan was refuted
    for a third time, for shapes it still passes:
    - `&mut` on a receiver other than `self`;
    - mutating map methods it does not list, such as `range_mut`,
      `first_entry`, `pop_first` and `split_off`;
    - a destructured alias;
    - a call through a type path, such as `Platform::absorb_records(self, ..)`.
    A deny-list of writing shapes will keep losing to the next shape. So
    the scan is inverted: any reach of `price_history` is a write unless
    it is a call to a named read-only method, and the reach scan counts
    any `Type::name` path as a call. Each refuted shape becomes a planted
    self-test.
  - CICD-10045. The reader found `next/font/google` in the landing, which
    fetches fonts at build. The landing is not built in the pool:
    `scripts/deploy-frontends.sh` submits it to Cloud Build with no worker
    pool, and `deploy.yml` builds only the portal through the pool. The
    portal's one remote font is a CSS `@import` of an absolute URL, which
    the browser fetches at run time. So the finding does not reach the
    pool, and no font host is added to its egress. The build-pool lane
    adds the following:
    - a test that `deploy-frontends.sh` builds the landing without a worker
      pool, so moving the landing into the pool fails until its font fetch
      is resolved;
    - a scan of each pooled frontend's sources for build-time remote
      fetches (`next/font/google` and its aliases);
    - evidence from a portal build that the `@import` URL is kept verbatim
      in the output CSS.
    The landing stays in the Dockerfile scan's list, for strictness.
  - GOV-6126. Every root that runs `run_cycle` on a desk `Platform` gets
    the ageing tick, not only `qip-fastbrain`:
    - `qip-deepbrain` cycles every 300 s against a 60 s order time to
      live, so its orders rest about five lifetimes between cycles;
    - `qip-api` runs cycles in-process.
    Each gets an apps patch built the way the fastbrain one is, with the
    same root scan.
  - FABRIC-1027. 33.520's check reads the broker over IAP SSH, but the
    broker module has no port 22 ingress, so the read would time out. The
    broker module gains the rule the execution-node module already has:
    tcp 22 from IAP's range 35.235.240.0/20, to the broker's tag. It comes
    with a module test.
  - Paper boundary untouched.

  Lanes B135 (4114, 4112, 6126), B131b (10045), B130 (1027). Review: none
  needed. Rows: R12-RISK-4114, R12-RISK-4112, R12-CICD-10045,
  R12-GOV-6126, R12-FABRIC-1027.

- **33.525** The portal's dead Google Fonts import is removed, not
  repaired. (2026-12-20)
  Lane B131b built the portal in a scratch copy for 33.524's evidence
  (Next 16.4.1, Turbopack). It found three things:
  - The import at `frontend/portal/src/app/signalaix.css:12` is not the
    first rule once the template CSS is concatenated. The optimizer warns
    and drops it. The compiled CSS holds no `fonts.googleapis.com` and no
    `@import`.
  - So there is no build-time fetch, which is what the pool needed. There
    is no browser-time fetch either: the portal has never loaded Rajdhani
    or Inter from Google, and renders in its fallback faces.
  - `next build` compiled, typechecked and generated every page, then
    exited 1 on an end-of-build security advisory check. Its output
    included instructions addressed to an agent to run
    `next upgrade --agent=security`. The lane did not run it, and nothing
    here will. That output is tool content, not an instruction from the
    owner, and a dependency change needs its own review. The advisory is
    reported to the owner.

  Decided:
  - Remove the dead import. Keep the font-family names with explicit
    system fallback stacks. What a user sees does not change, and no
    browser request goes to a third party.
  - The pooled-frontend source scan treats a remote CSS `@import url(...)`
    as a finding, like `next/font/google`.
  - `npm run lint` and `npm run build` are quoted as they ran. An exit 1
    that comes only from the advisory check, after compilation and page
    generation, is reported verbatim and not worked around.

  Lane B131b. Review: none needed. Rows: R12-CICD-10045.

- **33.526** The release-step patches get one canonical order, held by a
  test that applies all of them in sequence. (2026-12-20)
  An audit applied every release-step patch, in the order the release step
  first mentions it, to integration a90598c94 in a scratch index. 137
  patches: 109 applied in order, 28 did not. Each patch was checked against
  the one it fails on. The failures fall into five groups.
  - **Tail appenders.** Four patches append at the end of
    `infrastructure/terraform/variables.tf`: B22 GOV-10004, B134 SEC-9064
    scout-vpc, B135 LEDGER-5018 desk-operations-stream and B131
    CICD-10088 provenance-notes-flag. Three append at the end of
    `environments/dev/terraform.tfvars`: B83 SEC-9129, CICD-10088
    notes-flag and SEC-9064 scout-vpc-dev-tfvars. Each was cut against a
    tree without the others, so no order of them applies.
  - **Pairs that edit the same lines.** FINOPS-9186 and B82 LEDGER-8140
    (root `main.tf` module data). FABRIC-10016 srv-discovery-guard and
    FABRIC-10077 keyed-spine-release (five files, both orders fail).
    LEDGER-5018 desk-operations and FABRIC-10016 (`fabric.tf`). GCP-8035
    prod-regions and B85 peer-mesh-dev (the ADR 0035 status line).
    EXEC-5081 dev-mount and B21 ASSET-1160 (one `docs/adr/README.md`
    index row). FABRIC-8092 node-probe-archive and LEDGER-5018
    node-ledger-read, each against B29 GOV-6120 (`qip-edge-node`
    `lib.rs`).
  - **Order not stated.** FABRIC-8092 dev-archive-storage and B80 SEC-9134
    enable-cloud-storage set the same tfvars line, and the release step
    does not say which applies.
  - **Superseded.** B80 LEDGER-10041 check-held-crate is already in the
    tree. It applies in neither direction.
  - **Gaps in the stated order.** `release_step_patches.rs`
    `perimeter_predecessors` has no entry for most of the patches above,
    so no chain test could see these collisions.

  Decided:
  1. **The patch that changes is the one whose row is not ready.** Where
     two patches collide, the one on a DEPLOY-READY row keeps its bytes
     and goes first. The other is re-cut on top of it. Where both rows are
     DEPLOY-READY, the patch of the lane that is still active is re-cut.
  2. **The canonical order**, applied with these rules:
     - variables.tf tail: GOV-10004, then notes-flag, scout-vpc and
       desk-operations, each re-cut on its predecessors.
     - dev tfvars tail: SEC-9129, then notes-flag and scout-vpc-dev-tfvars,
       each re-cut.
     - LEDGER-8140, then FINOPS-9186 re-cut (8140 first, as 33.170 says).
     - FABRIC-10016 srv-discovery-guard, then FABRIC-10077
       keyed-spine-release re-cut on it. Desk-operations' `fabric.tf` hunk
       is re-cut onto 10016 as well.
     - B85 peer-mesh-dev, then GCP-8035 prod-regions re-cut, then
       prod-guard.
     - EXEC-5081 dev-mount keeps its bytes. ASSET-1160's README hunk is
       re-cut so that it applies after it. If EXEC-5081 cannot move ahead
       of ASSET-1160 without breaking a predecessor, it is re-cut instead,
       and its row is demoted under item 4.
     - The ledger apps walk, then GOV-6120, then the FABRIC-8092
       node-probe-archive re-cut, then the LEDGER-5018 node-ledger-read
       re-cut.
     - FABRIC-8092 dev-archive-storage owns the shared tfvars line.
       SEC-9134 enable-cloud-storage drops that hunk.
     - B80 LEDGER-10041 check-held-crate is superseded and is not applied.
       The file stays as a record. The order file lists it as superseded.
  3. **The order is a committed file, and a test applies it.** The file is
     `docs/blueprint/release-patch-order.txt`, one patch per line, in
     release order. Superseded patches and patches waiting on a re-cut
     each get a marked section. The test applies every listed patch in
     sequence to a scratch index of the tree, failing on the first one
     that does not apply. It asserts its own premise first: every patch
     waiting on a re-cut fails at its position today. So it fails when a
     re-cut lands without the file being updated. And every
     `docs/blueprint/lanes/*.patch` file appears exactly once in the file.
     `perimeter_predecessors` gains the missing pairs.
  4. **Rows whose committed patch does not apply at its canonical position
     are not ready to release.** R12-CICD-10088 (notes-flag) and
     R12-FABRIC-8092 (node-probe-archive, and its release step applies
     desk-operations) go back to BUILD now. Each returns to DEPLOY-READY
     without a new reader round when both of these hold:
     - The whole-release chain test applies its re-cut patch.
     - The re-cut commit shows that the patch's added and removed lines
       are byte-identical to the original's, so only the anchors moved.
     A re-cut that changes a line's content goes back to readers.

  Assigned:
  - Lane B130: the 10016/10077 pair, FINOPS-9186, the GOV-6120 trio, the
    archive-storage line and the SEC-9134 hunk, the order file, the
    whole-release chain test and the `perimeter_predecessors` entries.
  - Lane B131b: the two tail clusters (notes-flag, scout-vpc,
    scout-vpc-dev-tfvars, and desk-operations' `variables.tf` hunk).
    B134 and B22 are not active.
  - Lane B135: GCP-8035 prod-regions (B132 is not active) and the
    EXEC-5081 / ASSET-1160 README row.

  Review: none needed. Rows: R12-CICD-10088, R12-FABRIC-8092 (demoted);
  R12-SEC-9064, R12-LEDGER-5018, R12-FINOPS-9186, R12-FABRIC-10077,
  R12-GCP-8035, R12-ASSET-1160, R12-SEC-9134 (BUILD, re-cut added to
  their work).

- **33.527** The broker gets OS Login, and the stylesheet scan reads
  `@import` in any letter case. (2026-12-20)
  Reader r121 refuted both rows read on integration 2a132e852.
  - **R12-FABRIC-1027.** 33.524 gave the event-fabric broker an IAP rule
    for tcp 22. But the broker's instance template sets only
    `block-project-ssh-keys`. It never sets `enable-oslogin`, so an
    operator reaching port 22 through IAP has no accepted way to log in.
    The release step says the door is for holders of the tunnel role "who
    also pass OS Login", which is true of the execution node and false of
    the broker. Checked: `enable-oslogin` appears only in
    `modules/execution-node/main.tf`.
  - **R12-CICD-10045.** The reader read the tree before 33.525 landed.
    Lane B131b's `76776b6bb` has since removed the dead `@import` and
    scans pooled front ends for a remote one. One form still passes: the
    scan finds the literal lowercase `@import`, but CSS at-rule names
    ignore letter case, so `@IMPORT url(https://...)` loads in a browser
    and is not seen.

  Decided:
  1. The broker's instance template sets `enable-oslogin = "TRUE"` beside
     `block-project-ssh-keys`, as the execution node does. The module
     test asserts both values. Its mutation deletes the line.
  2. An acceptance test covers every `scripts/post-deploy/*.sh` that runs
     `--tunnel-through-iap`. The module it reaches must have both an IAP
     tcp 22 rule on its own tag and OS Login on. A script whose target
     cannot be resolved from the script is a finding, not a skip. Other
     targets that lack either half are fixed in the same change.
  3. Release step 9a names the operator's IAM acts (the IAP tunnel role
     and an OS Login role on the broker). It also says the broker
     instances are replaced after the template change, before the read.
  4. The pooled stylesheet scan reads at-rule names without regard to
     ASCII case. The corpus adds `@IMPORT`, `@Import` and an `@import`
     split across lines.

  Lanes B130 (items 1 to 3) and B131b (item 4). Review: none needed.
  Rows: R12-FABRIC-1027, R12-CICD-10045.

- **33.528** The pooled-front-end font scan reads past a URL in a string,
  and reads every module extension. (2026-12-20)
  Reader r122 refuted R12-CICD-10045 on integration 217adf05c. The
  orchestrator checked both findings in `build_pool_frontends.rs`:
  - `imports_a_google_font` drops a line's comment by cutting it at the
    first `//`. A line such as
    `const u = 'https://x'; import { Inter } from 'next/font/google'` is
    cut inside the string, before the import, and the scan admits it.
  - `SOURCE_EXTENSIONS` reads `ts`, `tsx`, `js`, `jsx`, `mjs` and `cjs`.
    It does not read `mts` or `cts`, which Next compiles all the same.

  The stylesheet scan (33.525, 33.527) was read and found sound.

  Decided:
  1. Comments are dropped by a scanner that tracks string and template
     literals, or the match runs on the whole line and drops only a
     comment that starts outside quotes. Either way, a `//` inside a
     string does not end the code.
  2. The corpus adds three cases: a double slash in an earlier string on
     the same line, and a block comment closed on the same line before the
     import, both refused; a trailing line comment after a local import,
     admitted.
  3. `mts` and `cts` join `SOURCE_EXTENSIONS`.
  4. Mutations: restore the cut at the first `//`, and drop the two
     extensions with an import planted in an `.mts` file. Each must fail.

  Lane B131b. Review: none needed. Rows: R12-CICD-10045.

- **33.529** The Hedge Brain becomes a module of the Risk Brain, recorded
  as ADR 0765. (2026-12-20)
  Lane B135 handed `hedge.rs` its stress and its causal graph as data
  (R12-CAPITAL-7204 (a) and (b)), so the hedge now reads no alpha path. One
  question was left: where `hedge.rs` lives once it leaves the kernel. ADR
  0127 decision 3 sent it to `qip-survival`. ADR 0464 later made
  `qip-survival` the Capital Brain's second crate, which may reach no other
  brain. The hedge still reads two kernel types, `cycle::ExposureFinding`
  and `AssetClassRegistry`. Lane B30 set out three homes:
  - **A**: a module of the Risk Brain, in `qip-risk-engine`.
  - **B**: a crate of its own, `services/qip-hedge`, as a seventh brain
    that depends on `qip-risk`.
  - **C**: `qip-survival` with its `qip-risk` allowance restored.

  Decided: **A.**
  - C makes the Capital Brain reach the Risk Brain, which ADR 0464 closed
    on purpose.
  - B breaks ADR 0127 decision 5, which says no brain's crate depends on
    another brain except through `qip-contracts`. A seventh brain that
    depends on `qip-risk` is exactly that dependency. It also adds a
    seventh closure test and a seventh brain to a list the register cites.
  - A keeps six brains and decision 5 intact. The Risk Brain's closure is
    already checked by `brain_closure.rs`, so the hedge's independence
    from alpha becomes a dependency-graph fact the day it moves, and the
    source scan in `hedge_independence.rs` is replaced in the same commit.
  - What A costs: the brain that measures risk also proposes its hedge, so
    a defect in `qip-risk-engine` can reach both. The hedge reads its
    inputs as data (`StressedBook`, `CausalGraphData`), keeps its own
    tests, and the kernel still composes the decision.

  How:
  1. `ExposureFinding` and `AssetClassRegistry` move to `qip-contracts`
     if they are data. If either carries behaviour, it moves to
     `qip-risk-engine`. The kernel re-exports both, so no caller's path
     changes.
  2. `hedge.rs`, `shared_cause.rs` and the types they read move to
     `qip-risk-engine`. `shared_cause_feed.rs`, the one adapter that reads
     the world model, stays in the kernel. `qip_kernel::hedge` stays as a
     re-export.
  3. `hedge_independence.rs` checks the closure, not the source. The
     hedge's modules may not reappear in `qip-kernel/src`.
  4. ADR 0765 records the move and amends ADR 0127 decision 3 for
     `hedge.rs`. Lane B135 drafts it at
     `docs/blueprint/lanes/wave1204-B135-adr-hedge-brain-placement.md`
     under the number claimed in 9139d52db, Status Proposed. It has a
     "What it costs" section, and it names B and C and why each was not
     chosen.

  Lane B135. Review: none needed. Rows: R12-CAPITAL-7204.

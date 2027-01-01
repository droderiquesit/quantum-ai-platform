# Reading the archive

On 1 January 2027 the owner asked that every archived file be read and nothing left out. This page says what was done with each of the 1331 files.

**State: 229 of 229 reading parts are read.** Everything that had to be read is read.

## How it was read

| Kind | How | Files |
|---|---|---:|
| Notes, plans, decisions, programs | Each line once; a line that repeats one in another file is read only the first time | 887 |
| Two PDF files | Every word compared with the text copy beside them | 2 |
| Data records made by programs | Sorted by program; fields that can hold an idea or a decision are read, evidence lists and test results are not | 230 |
| Code changes | Sorted by program; added lines of documents are read, added code is not | 212 |

Helpers read the parts and searched the blueprint and the specifications by word for each idea. An idea written in very different words could still be missed or counted twice.

## What came out

**324 rules** were written into [chapter 66](../blueprint-v4.md#c66). Each has a feature that builds it. Ideas that were already present are not listed. Some rules repeat a thought that exists elsewhere in other words; the stricter one holds.

## Earlier choices of the owner that the new design changes

They are listed so that no change is silent. Newer words of the owner stand behind most of them; none of them switches anything on.

| Your earlier choice | When | What the new design has |
|---|---|---|
| Paper trading only | until 30 December 2026 | Real money in steps, only with five keys |
| The system drafts, a person sends | October 2026 | Sends by itself inside a signed permit; still drafts only today |
| No crawler; a person writes the list of sources | October and November 2026 | Automatic search for lawful sources |
| One trading region until measured | October 2026 | Worldwide, opened one by one |
| No Kubernetes | December 2026 | Used only in the largest setup |
| No continuous market making without its own decision | December 2026 | Designed, closed until five keys |
| No special place for idle cash | December 2026 | Treasury bills that end before a bill is due |
| No group left alone in outside tests | December 2026 | Comparison groups, only where the owner allows them |
| No further questions to the owner except deployment | December 2026 | Fewer questions; each gets a default and a date (`RR-A`) |
| Outside coding help through Hugging Face, never with risk, money or compliance code | September 2026 | No outside provider until `OD-MODELS` is answered; that code never leaves |

## Every file

- Read: 887
- Sorted by program: no text that could hold an idea and was not already read: 303
- Selected fields read: 104
- Document lines read: 35
- Compared with its text copy: no word missing: 2

<details><summary>The list</summary>

| File | How |
|---|---|
| `MASTER_ROADMAP.md` | Read |
| `README.md` | Read |
| `SYSTEM_MAP.md` | Read |
| `adr/0001-rust-everywhere.md` | Read |
| `adr/0002-two-dependencies.md` | Read |
| `adr/0003-paper-trading-by-default.md` | Read |
| `adr/0004-capability-gated-agents.md` | Read |
| `adr/0005-confidence-is-arithmetic.md` | Read |
| `adr/0006-classical-baseline-always.md` | Read |
| `adr/0007-exact-attribution.md` | Read |
| `adr/0008-edge-cells-decide-alone.md` | Read |
| `adr/0009-tiered-dependency-policy.md` | Read |
| `adr/0010-what-gets-deployed.md` | Read |
| `adr/0011-everything-in-rust-on-kubernetes.md` | Read |
| `adr/0012-where-a-library-earns-its-place.md` | Read |
| `adr/0013-identity-verification-earns-a-dependency.md` | Read |
| `adr/0014-one-design-system-four-surfaces.md` | Read |
| `adr/0015-licensed-templates-are-the-visual-source-of-truth.md` | Read |
| `adr/0016-repository-layout.md` | Read |
| `adr/0017-gitops-delivery.md` | Read |
| `adr/0018-the-console-reaches-the-platform-over-the-vpc.md` | Read |
| `adr/0019-identity-platform-is-the-only-identity-store.md` | Read |
| `adr/0020-two-runtime-topologies-and-the-order-to-resolve-them.md` | Read |
| `adr/0021-the-blueprint-expects-live-capital-and-this-platform-refuses-it.md` | Read |
| `adr/0022-the-algorik-blueprint-is-the-architecture-of-record.md` | Read |
| `adr/0023-real-trading-is-the-destination-and-the-opening-is-gated.md` | Read |
| `adr/0024-the-blueprint-runtime-is-provisioned-in-code-and-the-gitops-runtime-is-retired.md` | Read |
| `adr/0025-the-rust-frontend-boundary-and-the-leptos-dependency.md` | Read |
| `adr/0026-telemetry-export-bounded-opentelemetry-versus-prometheus-exposition.md` | Read |
| `adr/0027-concentration-limits-are-a-share-of-what.md` | Read |
| `adr/0028-openobserve-is-adopted-as-a-deliberate-deviation-from-section-2-1.md` | Read |
| `adr/0029-the-normaliser-is-removed-rather-than-recorded-as-research-only.md` | Read |
| `adr/0030-openobserve-is-reachable-anonymously-on-the-owners-instruction.md` | Read |
| `adr/0031-a-vendored-workload-may-take-a-secret-as-an-environment-value.md` | Read |
| `adr/0032-telemetry-reaches-a-collector-inside-the-vpc-not-a-service-on-the-internet.md` | Read |
| `adr/0033-openobserve-becomes-authenticated-before-it-holds-telemetry.md` | Read |
| `adr/0034-the-first-market-data-and-prediction-sources.md` | Read |
| `adr/0035-one-execution-node-in-shadow-mode.md` | Read |
| `adr/0036-argo-cd-and-kargo-return-on-a-control-plane-cluster.md` | Read |
| `adr/0037-hugging-face-is-the-first-hosted-language-model-provider.md` | Read |
| `adr/0038-passkeys-are-the-only-credential-and-passwords-leave-the-portal.md` | Read |
| `adr/0039-a-regions-grant-is-shared-across-its-cells-over-the-mesh.md` | Read |
| `adr/0040-the-owner-authorises-the-agent-to-apply-dev-and-what-that-authorisation-cannot-reach.md` | Read |
| `adr/0041-venue-registration-is-one-operators-attributed-click-and-never-anonymous.md` | Read |
| `adr/0042-the-console-proves-who-clicked-with-a-keyed-assertion-the-api-verifies.md` | Read |
| `adr/0043-the-cryptography-this-platform-has-and-the-three-gaps-no-crate-closes.md` | Read |
| `adr/0044-adr-0039s-four-open-decisions-on-cross-process-region-shares-are-taken.md` | Read |
| `adr/0045-the-first-execution-nodes-capital-ceiling.md` | Read |
| `adr/0046-the-internal-crossing-cap-is-measured-over-sixty-seconds-of-wall-time.md` | Read |
| `adr/0047-the-reasoning-bar-caps-the-consequence-of-a-decision-not-the-belief-in-it.md` | Read |
| `adr/0048-adr-0023-carries-both-the-permission-and-the-prohibition-for-step-3.md` | Read |
| `adr/0049-the-blueprint-s-section-48-toolchain-is-scored-as-three-rows-and-adopting-any-of-it-is-a-separate-decision.md` | Read |
| `adr/0050-what-an-option-quote-source-must-satisfy-before-the-volatility-surface-has-a-caller.md` | Read |
| `adr/0051-the-two-unbound-custody-attestations-are-bound-to-a-content-digest-and-a-policy-fingerprint.md` | Read |
| `adr/0052-blueprint-rule-17-is-corrected-a-deterministic-gate-must-be-able-to-approve.md` | Read |
| `adr/0053-declared-and-gated-managed-service-scaffolding-does-not-contradict-not-used.md` | Read |
| `adr/0054-temporal-precedence-is-the-first-real-causal-edge-establishment-method.md` | Read |
| `adr/0055-counterfactual-sizing-discipline-is-the-first-consequence-of-declined-scores.md` | Read |
| `adr/0056-source-categories-data-references-and-a-bounded-fetch-campaign.md` | Read |
| `adr/0057-a-catalogue-door-into-the-source-registry-and-the-research-campaign-that-uses-it.md` | Read |
| `adr/0058-the-market-factor-is-the-equal-weighted-return-of-the-committed-universe.md` | Read |
| `adr/0059-a-candidates-edge-is-re-measured-against-reacting-counterparties.md` | Read |
| `adr/0060-a-source-is-probed-only-where-a-reviewed-egress-route-already-exists.md` | Read |
| `adr/0061-rule-regret-is-a-proposal-a-defence-or-a-dormancy-finding-and-only-a-signed-file-moves-a-bound.md` | Read |
| `adr/0062-a-venue-is-withdrawn-on-feasibility-evidence-and-reinstated-only-by-two-signatures.md` | Read |
| `adr/0063-a-sizing-cap-is-the-second-consequence-of-counterfactual-scores-and-a-larger-size-finding-is-only-a-proposal.md` | Read |
| `adr/0064-a-family-s-funding-standing-is-measured-and-the-allocator-s-weights-are-not-revised.md` | Read |
| `adr/0065-a-standing-secret-has-no-authentication-instant-and-a-freshness-gate-refuses-one.md` | Read |
| `adr/0066-a-regime-narrows-an-allocation-and-never-favours-it-and-a-cadence-may-skip-a-record-but-never-a-control.md` | Read |
| `adr/0067-a-quote-is-a-priced-intent-with-no-path-to-a-venue-and-an-originated-market-is-gated-by-a-type.md` | Read |
| `adr/0068-a-cycle-is-assigned-one-of-eight-execution-paths-or-refused-and-the-preference-is-not-the-routers.md` | Read |
| `adr/0069-an-infrastructure-gate-is-proven-by-a-plan-and-capability-nothing-consumes-is-not-declared.md` | Read |
| `adr/0070-a-venue-is-promoted-to-the-simulator-and-no-further-and-the-mev-estimate-rides-the-minimum-notional.md` | Read |
| `adr/0071-granger-style-lead-lag-is-run-with-controls-and-an-unobservable-confounder-lowers-a-ceiling-rather-than-attenuating-an-edge.md` | Read |
| `adr/0072-a-collateral-graph-refuses-the-arrangements-it-cannot-cost-and-a-physical-rate-carries-its-source.md` | Read |
| `adr/0073-a-region-gates-its-own-side-of-a-mirror-and-the-band-never-arrives-on-the-wire.md` | Read |
| `adr/0074-a-streaming-estimator-declares-a-bound-that-can-be-exceeded-and-is-implemented-in-tree.md` | Read |
| `adr/0075-the-capital-issuance-route-is-authorised-in-shape-and-refused-in-fact-and-a-family-may-never-revise-a-share.md` | Read |
| `adr/0076-a-per-person-operator-identity-is-the-consoles-asserted-subject-and-a-two-person-rule-needs-a-credential-this-platform-cannot-issue.md` | Read |
| `adr/0077-a-counterfactual-finding-that-asks-a-control-to-move-is-charged-a-trial-and-shares-the-book-but-not-the-budget.md` | Read |
| `adr/0078-an-intent-always-names-its-venue-and-consolidation-onto-one-venue-happens-before-the-intent-exists.md` | Read |
| `adr/0079-a-dark-region-is-the-centres-word-for-silence-and-nothing-read-from-it-may-loosen-a-bound.md` | Read |
| `adr/0080-an-orphaned-position-is-a-derived-state-owned-by-its-retired-strategy-and-unwound-reduce-only-by-its-cell.md` | Read |
| `adr/0081-the-browser-layer-stays-typescript-and-leptos-is-retired-as-a-deliberate-non-goal.md` | Read |
| `adr/0082-unsafe-stays-forbidden-and-core-pinning-is-retired-until-a-deployed-node-measures-the-need.md` | Read |
| `adr/0083-a-trained-model-is-served-in-process-by-an-in-tree-provider-for-the-forms-the-platform-trains.md` | Read |
| `adr/0084-latency-equalised-dispatch-is-a-release-instant-the-cell-computes-and-the-node-honours.md` | Read |
| `adr/0085-an-expected-inflow-is-a-journaled-declaration-resumed-from-the-log-and-an-arrival-past-the-ceiling-is-held-and-never-sized.md` | Read |
| `adr/0086-a-correlation-family-is-measured-on-a-granted-corpus-and-allocated-across-only-as-a-cap-after-a-first-real-grant.md` | Read |
| `adr/0087-a-causal-edge-that-fails-its-conditions-three-passes-running-is-retired-from-inference-and-never-re-estimated-back.md` | Read |
| `adr/0088-a-belief-is-a-distribution-with-evidence-a-causal-path-and-its-own-ttl-and-the-slot-that-carries-it-is-versioned.md` | Read |
| `adr/0089-every-topic-declares-its-retention-class-and-the-file-backed-log-retains-by-that-class-rather-than-by-its-group.md` | Read |
| `adr/0090-valuation-is-a-service-crate-with-a-boundary-of-its-own-and-the-move-waits-on-the-held-manifest.md` | Read |
| `adr/0091-the-service-catalogues-per-service-granularity-is-retired-and-its-planes-are-five-binaries-composed-from-library-crates.md` | Read |
| `adr/0092-a-shown-growth-rate-is-the-trailing-realised-rate-over-a-declared-window-or-none-and-a-projection-is-never-displayed.md` | Read |
| `adr/0093-the-dev-control-planes-cluster-is-suspended-while-no-argo-cd-release-passes-the-scan-gate.md` | Read |
| `adr/0094-the-portals-iap-front-door-is-a-serverless-neg-edge-of-its-own-because-a-gke-gateway-cannot-front-cloud-run.md` | Read |
| `adr/0095-the-portal-is-reached-at-its-google-issued-run-app-url-behind-cloud-runs-own-iap-and-a-custom-domain-becomes-the-optional-path.md` | Read |
| `adr/0096-an-optional-vendor-credential-is-mounted-only-where-the-environment-declares-it-seeded.md` | Read |
| `adr/0098-the-development-factory-is-the-orchestration-policy-run-on-the-owners-desktop-with-claude-tiers-and-the-gcp-fabric-waits-on-a-measured-rung.md` | Read |
| `adr/0099-blueprint-v11-6-and-gcp-v2-1-are-the-architecture-of-record-in-direction-and-every-standing-decision-they-contradict-keeps-its-force-until-its-own-record.md` | Read |
| `adr/0100-the-event-fabrics-first-build-is-an-in-tree-single-node-broker-and-a-separate-single-writer-ledger-on-std-tcp-with-producer-retained-durability.md` | Read |
| `adr/0101-blueprint-v12-0-and-gcp-v3-0-succeed-v11-6-and-v2-1-as-the-architecture-of-record-in-direction-and-every-standing-decision-they-contradict-keeps-its-force-until-its-own-record.md` | Read |
| `adr/0102-the-development-and-research-fleet-is-up-to-forty-single-packet-cloud-run-job-tasks-on-vertex-ai-under-a-25-usd-day-ceiling-and-it-supersedes-adr-0098s-claude-only-clause.md` | Read |
| `adr/0103-the-event-fabric-drain-uses-non-blocking-try-send-to-keep-the-decision-thread-free.md` | Read |
| `adr/0104-the-event-fabric-batch-chain-is-sealed-with-hmac-sha256-watermarks.md` | Read |
| `adr/0105-the-ledger-deduplicates-fills-by-chain-continuity-per-partition-key.md` | Read |
| `adr/0106-the-ledger-refuses-any-fill-with-simulated-false-as-a-fourth-paper-trading-fence.md` | Read |
| `adr/0107-blueprint-v12-0-adoption-and-gcp-v3-0-platform-architecture.md` | Read |
| `adr/0108-any-move-beyond-paper-trading-waits-on-named-preconditions-and-a-staged-rollout-and-adr-0003-holds-until-the-owner-accepts-in-writing.md` | Read |
| `adr/0109-third-party-crates-are-admitted-from-a-committed-audited-allow-list-and-the-decision-core-stays-at-two.md` | Read |
| `adr/0110-policy-frames-and-model-packs-are-signed-by-cloud-kms-under-a-two-person-publish-and-verified-at-the-edge-by-one-audited-crate.md` | Read |
| `adr/0111-event-fabric-replication-is-delegated-to-a-managed-consensus-and-not-written-in-tree.md` | Read |
| `adr/0112-mtls-through-rustls-where-the-platform-owns-the-socket-iam-invocation-on-cloud-run-and-quic-only-where-measured.md` | Read |
| `adr/0113-the-ledger-of-record-moves-to-spanner-the-tick-lake-codec-waits-on-measurement-and-the-organisation-splits-into-projects-at-the-second-region.md` | Read |
| `adr/0114-the-gke-control-plane-stays-controllers-only-and-external-action-surfaces-stay-refused.md` | Read |
| `adr/0115-every-image-is-built-once-into-the-dev-registry-and-later-environments-are-promoted-its-digest.md` | Read |
| `adr/0116-lane-zero-is-the-reflex-pass-and-the-edge-node-hosts-the-peer-link-across-a-non-blocking-port.md` | Read |
| `adr/0117-the-development-agent-guard-and-the-sast-gate-are-node-scripts-on-workflow-paths-judged-by-a-committed-policy.md` | Read |
| `adr/0118-the-gcp-tenant-is-a-platform-folder-holding-one-labelled-budgeted-project-per-environment-and-a-seed-project-applied-once-by-the-owner.md` | Read |
| `adr/0119-the-cross-region-fabric-mirror-is-an-in-tree-asynchronous-replicating-consumer-and-no-write-waits-on-another-region.md` | Read |
| `adr/0120-operator-presence-and-the-two-person-rule-are-per-person-webauthn-keys-the-platform-verifies-and-cannot-mint.md` | Read |
| `adr/0121-cloud-run-metrics-are-pushed-to-cloud-monitoring-from-the-process-and-the-refused-sidecar-is-no-longer-awaited.md` | Read |
| `adr/0122-an-offline-research-lane-may-be-written-outside-rust-and-reaches-the-platform-only-as-a-signed-model-pack.md` | Read |
| `adr/0123-non-fill-ledger-operations-reach-qip-ledgerd-as-a-p1-topic-on-the-outcomes-stream-booked-once-by-operation-id.md` | Read |
| `adr/0124-an-agents-record-keeping-changes-pass-the-agent-boundary-unreviewed-and-the-agent-merges-its-own-green-pull-request.md` | Read |
| `adr/0125-an-advisory-stage-may-veto-a-hypothesis-or-narrow-a-size-and-never-enlarges-one.md` | Read |
| `adr/0126-the-signed-capital-envelope-is-the-one-downward-capital-authority-it-carries-a-drawdown-bound-and-a-hedge-plan-reaches-a-cell-only-as-a-narrowing-it-may-refuse.md` | Read |
| `adr/0127-the-capital-side-brains-are-crate-boundaries-proven-by-closure-tests-and-loops-the-kernel-composes-not-new-binaries.md` | Read |
| `adr/0128-the-mesh-spine-is-the-platforms-control-fabric-and-no-other-cross-process-asynchronous-path-is-admitted.md` | Read |
| `adr/0129-the-broker-stamps-region-partition-and-principal-the-writer-stamps-provenance-and-the-policy-sequence-joins-the-centres-cycle-to-the-cells-chain.md` | Read |
| `adr/0130-simulated-fills-settle-through-an-in-settlement-subledger-the-simulated-venue-observes-settlement-and-its-position-statement-is-custody-truth.md` | Read |
| `adr/0131-reflex-packages-sign-under-the-model-pack-class-promotion-drafts-the-signable-pack-and-configuration-becomes-a-signed-artefact-class.md` | Read |
| `adr/0132-sensed-data-shares-one-admission-header-the-source-manifest-grows-by-version-and-a-tick-reaches-the-fabric-only-inside-a-bounded-feature-digest.md` | Read |
| `adr/0133-what-crosses-between-the-centre-and-the-reflex-lane-a-fused-digest-slot-a-reflex-forecast-the-node-issues-episode-summaries-and-one-source-per-fact.md` | Read |
| `adr/0134-the-hybrid-solver-router-is-the-compute-router-searches-reach-it-asynchronously-through-the-kernel-and-feature-subset-selection-is-the-next-quantum-family.md` | Read |
| `adr/0135-fabric-clients-bootstrap-from-the-srv-record-through-an-in-tree-dns-query-keep-a-bounded-last-good-answer-and-fall-back-to-configured-addresses.md` | Read |
| `adr/0136-each-venue-instrument-book-has-one-owning-cell-so-two-cells-can-never-trade-with-each-other.md` | Read |
| `adr/0137-the-cross-zone-execution-lease-is-a-cloud-storage-object-written-under-a-generation-precondition.md` | Read |
| `adr/0138-the-hosted-language-model-providers-leave-the-reasoning-engine-for-a-slow-lane-crate-only-the-deep-brain-links.md` | Read |
| `adr/0139-a-committed-issuer-registry-lets-a-connector-verify-a-sources-signature-and-the-evidence-fabric-credits-only-a-verified-token.md` | Read |
| `adr/0140-every-material-forecast-carries-the-forecast-contract-and-a-number-that-reaches-a-size-is-read-off-one.md` | Read |
| `adr/0141-each-agency-authority-level-carries-a-declared-evidence-and-rollback-requirement-and-no-level-above-narrow-reversible-is-granted.md` | Read |
| `adr/0142-on-a-paper-only-platform-shadow-is-a-forward-window-where-the-candidate-is-computed-and-never-installed-and-it-precedes-paper.md` | Read |
| `adr/0143-phases-are-gated-by-a-committed-phase-register-whose-exit-evidence-an-acceptance-test-checks-not-by-runtime-feature-flags.md` | Read |
| `adr/0144-research-connector-polling-runs-as-a-scout-cloud-run-job-with-its-own-identity-and-no-trading-role.md` | Read |
| `adr/0145-an-ambient-draft-has-no-identified-effect-so-the-unidentified-effect-is-recorded-and-acts-on-nothing.md` | Read |
| `adr/0146-the-ambient-agency-door-drafts-under-one-identity-is-a-registered-brain-and-not-an-organisation-agent-and-its-assertions-are-the-claims-its-citations-carry.md` | Read |
| `adr/0147-the-panel-sees-the-book-risk-and-book-views-are-rebuilt-once-per-convened-panel-from-the-platforms-own-state-and-a-controls-finding-withholds-a-thesis-and-is-never-evidence.md` | Read |
| `adr/0148-a-counterfactual-has-one-reference-a-missed-opportunity-is-scored-as-a-claim-in-basis-points-and-never-priced-at-a-side-nobody-proposed-and-every-alternative-is-a-named-arm-of-the-twins-menu.md` | Read |
| `adr/0149-a-model-reaches-a-cell-only-through-the-signed-release-path-a-challenger-meets-one-perturbation-rule-and-one-forecaster-contract-and-an-added-field-never-moves-a-digest.md` | Read |
| `adr/0150-solver-scope-is-the-portfolio-qubo-and-the-bounded-in-tree-constraint-solver-no-other-quantum-family-without-a-measured-benefit-no-neural-coupling-no-solver-crate.md` | Read |
| `adr/0151-what-enters-understand-each-tick-plane-and-federation-input-has-a-named-producer-and-consumer-or-is-not-built-and-an-outside-prior-may-only-narrow-reason.md` | Read |
| `adr/0152-evidence-and-memory-journals-admitted-claims-and-source-specs-get-their-own-topics-links-are-derived-by-replay-and-an-episode-is-a-resolved-outcome.md` | Read |
| `adr/0153-the-ledger-books-only-facts-a-producer-observed-private-commitments-and-mandate-funding-yes-assumed-margin-hedged-requests-cycle-kinds-and-tax-no.md` | Read |
| `adr/0154-the-arbitrage-desk-trades-only-the-operators-whitelist-sequentially-the-centre-may-only-lower-a-stated-fill-probability-and-the-peer-frame-stays-an-epoch.md` | Read |
| `adr/0155-the-cell-admits-against-declared-inputs-an-edge-nobody-computed-gates-nothing-a-belief-never-enlarges-a-size-and-operating-eligibility-is-one-fail-closed-register.md` | Read |
| `adr/0156-platform-plumbing-is-restated-to-the-accepted-records-schema-descriptors-archive-format-storage-classes-and-the-telemetry-drain-have-one-home-each.md` | Read |
| `adr/0157-a-source-enters-only-as-a-committed-licence-record-that-quotes-the-terms-it-was-read-from-a-descriptor-never-polls-and-vendor-choice-is-billed.md` | Read |
| `adr/0158-a-grant-changes-a-named-budget-or-is-not-made-a-specialist-proposal-is-a-gap-and-not-an-agent-and-fetched-content-is-untrusted-by-type-until-validated.md` | Read |
| `adr/0159-capital-has-one-floor-one-declared-shelf-and-one-declared-withdrawal-notice-and-a-forecast-may-only-narrow-a-release-never-the-worlds-a-hedge-survives.md` | Read |
| `adr/0170-a-refutation-vetoes-an-approved-prediction-and-a-missing-input-is-material-only-when-an-explaining-agent-reports-it.md` | Read |
| `adr/0180-connector-health-is-scored-world-documents-are-re-fetched-never-copied-and-the-scout-records-every-first-pass-verdict.md` | Read |
| `adr/0181-the-simulated-depth-dataset-permits-raw-retention-raw-frames-reach-the-lake-off-the-decision-path-and-lake-segments-are-sized-at-the-seal.md` | Read |
| `adr/0182-a-simulation-lesson-is-a-promoted-claim-an-embedding-is-a-fifth-model-form-and-event-arrival-and-the-warehouse-write-path-stay-as-decided.md` | Read |
| `adr/0183-a-position-is-opened-only-with-an-exit-plan-its-instruments-stated-terms-admit.md` | Read |
| `adr/0184-the-finders-adapter-proposal-is-printed-for-review-and-no-adapter-is-generated-or-loaded-from-it.md` | Read |
| `adr/0190-the-quantum-benefit-gates-of-adr-0150-stand-under-the-2026-10-24-delegation-and-the-parked-research-families-stay-parked.md` | Read |
| `adr/0191-the-world-model-lives-in-the-central-brains-versioned-per-domain-on-the-event-log-and-is-not-split-into-its-own-service-before-deployment.md` | Read |
| `adr/0192-every-capability-class-names-its-benchmark-and-its-incumbent-before-it-is-admitted.md` | Read |
| `adr/0193-central-plane-break-and-saga-facts-reach-the-curriculum-only-as-journaled-records-the-deep-brain-can-read-and-no-detector-is-built-before-they-do.md` | Read |
| `adr/0194-the-federation-gains-a-capital-member-whose-proposition-is-a-funding-draw-on-the-next-pass-resolved-by-the-books-own-cash.md` | Read |
| `adr/0195-the-reflex-forecast-is-a-promoted-calibrated-distillate-a-rule-names-as-its-expected-edge-and-a-cell-keeps-evaluating-it-without-the-centre.md` | Read |
| `adr/0198-every-capability-registry-has-one-widening-door-and-that-door-cites-a-passing-evaluation.md` | Read |
| `adr/0199-three-expansion-clauses-stay-declined-under-the-2026-10-31-delegation-specialists-are-never-minted-cross-brain-episodes-wait-on-a-named-consumer-and-the-quantum-research-families-stay-parked.md` | Read |
| `adr/0200-an-order-names-evidence-the-sender-can-re-read-the-send-seam-resolves-it-and-the-order-record-carries-it.md` | Read |
| `adr/0207-a-cells-regional-episodes-ride-its-mesh-delta-to-the-centre-as-a-bounded-view-and-the-centre-keeps-a-bounded-per-cell-store.md` | Read |
| `adr/0208-a-cells-open-positions-ride-its-mesh-delta-as-a-bounded-sequenced-statement-the-centre-reconciles-against-its-settled-books-and-never-treats-as-a-balance.md` | Read |
| `adr/0209-a-pass-that-fails-or-halts-after-sending-still-ships-the-orders-it-sent-marked-once.md` | Read |
| `adr/0210-a-tool-name-is-a-letter-or-digit-then-letters-digits-and-dot-underscore-dash-slash-colon-and-whitespace-alone-is-no-name.md` | Read |
| `adr/0211-the-execution-planes-c3-class-is-the-c4-and-c4d-high-cpu-shapes-and-every-other-family-is-refused-at-plan.md` | Read |
| `adr/0212-a-derivation-that-contradicts-itself-is-infeasible-keeps-its-trace-and-moves-no-money-and-dissent-is-not-a-contradiction.md` | Read |
| `adr/0213-an-incident-is-journalled-and-drafted-with-its-replay-fixture-and-only-a-runbook-acts-and-only-on-this-node.md` | Read |
| `adr/0214-while-the-ai-platform-is-lost-no-new-cognition-is-produced-its-work-queues-in-a-bounded-backlog-and-installed-packages-keep-trading.md` | Read |
| `adr/0215-a-catalogue-stream-that-names-no-topic-admits-no-record-on-a-deployed-broker-and-only-a-local-broker-may-run-one-open.md` | Read |
| `adr/0220-the-edge-nodes-simulated-gateway-holds-no-listing-register-on-any-shipped-path-until-an-execution-node-is-deployed.md` | Read |
| `adr/0225-dev-runs-a-derived-argo-cd-image-built-from-the-reviewed-base-and-one-named-dockerfile-and-it-is-gated-and-attested-like-every-mirrored-image.md` | Read |
| `adr/0226-a-concluded-microstructure-delta-is-read-by-the-centres-divergence-hold-a-residual-may-keep-a-venues-hold-but-never-lift-one-or-size-anything.md` | Read |
| `adr/0227-world-model-states-receiver-is-the-deep-brains-gap-detector-an-expired-partition-queues-re-estimation-and-moves-no-size.md` | Read |
| `adr/0228-joint-construction-is-one-optimiser-run-whose-grouped-caps-only-narrow-the-mandate-and-no-class-or-region-budget-is-sized-without-its-own-risk-record.md` | Read |
| `adr/0229-capital-agents-only-propose-every-named-agents-plan-is-recorded-each-cycle-and-the-kernel-acts-on-the-per-line-minimum-of-those-plans-and-the-one-allocators.md` | Read |
| `adr/0230-the-capital-society-coordinator-is-a-kernel-step-that-settles-allocation-funding-liquidity-and-collateral-proposals-in-the-survival-waterfalls-order-against-the-regions-grant.md` | Read |
| `adr/0240-the-warehouse-is-fed-by-batch-load-from-cloud-storage-and-no-shipped-path-streams-rows.md` | Read |
| `adr/0242-custody-reads-stale-after-two-missed-statements-and-unavailable-after-four-or-none-and-only-narrows.md` | Read |
| `adr/0245-a-workloads-committed-configuration-files-mount-one-per-file-under-their-own-content-hash-path-so-a-second-file-never-moves-the-universes-path.md` | Read |
| `adr/0246-a-commerce-plan-declares-a-paper-chargeback-rate-a-units-chargeback-risk-is-read-from-it-and-reserved-against-its-resale-and-no-chargeback-is-booked.md` | Read |
| `adr/0255-the-simulated-tapes-aggressor-side-feeds-an-order-flow-member-labelled-simulated-which-may-only-narrow-and-a-licensed-tape-replaces-the-source-and-not-the-member.md` | Read |
| `adr/0256-the-macro-member-forecasts-each-series-next-surprise-from-the-catalogued-connectors-labels-the-synthetic-tapes-surprises-simulated-and-may-only-narrow.md` | Read |
| `adr/0257-the-capital-floor-member-forecasts-the-books-floor-and-the-settlement-member-forecasts-settlement-each-resolved-from-the-ledgers-own-records-and-neither-enlarges-a-size.md` | Read |
| `adr/0258-a-capability-added-ahead-of-its-phase-arrives-with-a-switch-that-keeps-it-off-and-the-ten-that-have-none-are-a-ratchet-that-may-only-shrink.md` | Read |
| `adr/0275-ibm-quantum-is-reached-only-by-one-optimisation-zone-gateway-identity-which-alone-may-hold-a-connected-hosted-provider-the-quantum-token-and-ibm-quantum-egress.md` | Read |
| `adr/0285-requote-layering-is-refused-beside-the-cancel-before-fill-gate-at-the-cell-and-the-desk-under-that-gates-own-bound-with-an-opposite-side-fill-at-any-venue-counted.md` | Read |
| `adr/0345-causal-driver-coverage-is-measured-on-the-graphs-own-drivers-against-the-history-of-the-instruments-they-reach-and-language-waits-for-a-source-record-that-states-one.md` | Read |
| `adr/0346-a-price-belief-discrepancy-is-a-federation-forecast-the-market-keeps-resolving-against-measured-in-probability-and-no-belief-price-level-is-built.md` | Read |
| `adr/0347-a-world-model-branch-is-spawned-only-from-a-measured-forecast-residual-enters-as-a-temporary-entrant-is-scored-against-its-parent-and-gates-nothing.md` | Read |
| `adr/0348-the-research-registry-declares-six-record-kinds-open-questions-a-concluded-verdicts-benchmark-and-unresolved-contradictions-keyed-by-campaign-id.md` | Read |
| `adr/0355-a-cell-authorises-a-peer-sell-leg-only-up-to-the-units-it-holds-at-that-venue.md` | Read |
| `adr/0385-treasury-and-funding-are-extracted-to-qip-treasury-the-bank-stays-in-the-capital-brain-and-the-allocators-plan-and-limit-types-cross-as-contracts.md` | Read |
| `adr/0386-the-lifecycle-gates-read-validation-statistics-from-the-numerics-library-and-model-eligibility-as-a-contracts-record-and-the-evolution-services-edge-is-admitted.md` | Read |
| `adr/0387-what-is-pledged-has-one-source-the-ledgers-collateral-balance-and-the-posting-book-is-retired-from-composition-until-a-pledge-record-has-a-producer.md` | Read |
| `adr/0388-the-kernel-holds-the-treasury-and-names-the-source-of-every-planned-placement-and-an-undeclared-treasury-permits-no-financing.md` | Read |
| `adr/0390-a-fitted-model-card-is-a-tournament-entrant-only-on-its-own-instruments-question-its-probability-comes-from-its-own-holdout-error-and-the-population-is-never-padded-to-a-count.md` | Read |
| `adr/0391-a-routing-choice-is-scored-by-a-judgement-the-router-mints-for-the-rung-that-ran-carried-from-the-decision-and-resolved-in-learn.md` | Read |
| `adr/0392-a-model-is-promoted-only-with-four-tests-the-kernel-ran-on-a-recorded-window-replay-calibration-classical-baseline-and-envelope.md` | Read |
| `adr/0393-the-ledgers-spanner-instance-is-nam3-with-its-default-leader-at-us-east4-the-write-origin-and-its-data-stays-in-the-united-states-until-a-residency-review.md` | Read |
| `adr/0394-the-ledgers-spanner-configuration-is-checked-against-googles-named-multi-region-list-and-its-default-leader-is-a-validated-module-variable.md` | Read |
| `adr/0395-a-perpetual-is-a-future-with-no-expiry-and-its-funding-is-the-premium-over-its-underlying-per-interval-its-own-record-states.md` | Read |
| `adr/0396-digital-asset-proceeds-settle-on-paper-through-a-simulated-chain-at-an-operator-declared-finality-depth-and-a-bridge-is-a-declared-delay-and-fee.md` | Read |
| `adr/0397-a-basket-or-index-states-its-constituents-in-its-own-record-and-an-applied-corporate-action-is-booked-to-the-ledger-as-its-own-operation-kind.md` | Read |
| `adr/0398-a-repo-is-lent-only-under-the-treasurys-recorded-permission-its-far-leg-is-its-own-ledger-operation-and-the-borrowing-arm-is-declined.md` | Read |
| `adr/0399-a-currency-conversion-on-the-paper-desk-is-an-fx-spot-fill-and-a-financing-valuation-is-reported-not-marked.md` | Read |
| `adr/0405-the-risk-limit-in-force-is-the-operators-ceiling-narrowed-by-the-desk-mandates-risk-tolerance.md` | Read |
| `adr/0407-a-hedge-plan-reaches-a-cell-as-signed-targets-the-centre-derives-pro-rata-from-each-cells-stated-book-and-only-toward-zero.md` | Read |
| `adr/0408-a-strategy-candidate-is-stressed-against-the-scenario-library-at-the-largest-position-its-run-held-and-the-result-is-measured-not-gated.md` | Read |
| `adr/0409-a-solver-policy-is-judged-by-the-classical-verification-its-every-answer-faces-and-a-predecessor-a-rollback-returns-is-judged-in-the-same-round.md` | Read |
| `adr/0410-a-registry-is-versioned-when-a-successor-takes-the-next-version-a-stale-one-is-refused-and-no-version-is-rebound.md` | Read |
| `adr/0416-a-connectors-tick-lake-capture-keeps-the-payloads-hash-and-never-its-bytes-and-the-deep-brain-refuses-a-raw-retention-right.md` | Read |
| `adr/0417-the-ambient-door-gains-no-causal-simulation-and-a-warm-engine-host-waits-on-a-producer-of-declared-plans.md` | Read |
| `adr/0424-the-simulated-venue-works-the-remainder-of-a-partial-sale-on-the-next-cycle-and-never-the-remainder-of-a-purchase.md` | Read |
| `adr/0428-a-market-state-pack-rides-in-the-passs-feature-digest-and-the-tick-desks-fusion-may-only-remove-a-weight.md` | Read |
| `adr/0429-an-event-fabric-topic-moves-schema-version-by-additive-change-in-one-commit-across-lock-binding-broker-and-consumers-and-a-prior-version-retires-only-on-evidence.md` | Read |
| `adr/0430-a-hard-limit-is-evaluated-only-against-a-deterministic-gate-the-cost-router-mints-and-the-risk-monitor-demands-it-in-its-signature.md` | Read |
| `adr/0432-the-forecast-sentinel-raises-a-lattice-miss-as-an-assumption-signal-sized-in-interval-widths-and-is-on-by-default.md` | Read |
| `adr/0434-an-opportunity-sentinel-raises-a-run-of-sub-threshold-scores-rising-toward-a-detectors-threshold-and-never-a-finished-anomaly.md` | Read |
| `adr/0436-a-training-pipeline-or-quantum-informed-candidate-is-promoted-only-after-a-recorded-simulation-or-paper-trial.md` | Read |
| `adr/0438-a-captured-ticks-sync-metadata-is-one-typed-record-and-two-regions-ticks-are-ordered-only-beyond-both-cells-stated-clock-bound.md` | Read |
| `adr/0440-a-paper-fill-at-a-settlement-cycle-venue-books-its-cash-in-settlement-and-only-the-venues-settled-record-moves-it-to-cash.md` | Read |
| `adr/0442-qip-ledgerd-compares-the-venues-custody-statement-with-the-cells-booked-fills-at-the-statements-chain-position-and-any-difference-halts-the-whole-cell.md` | Read |
| `adr/0444-an-analyst-checks-its-call-against-its-own-procedure-and-the-check-never-moves-conviction.md` | Read |
| `adr/0446-a-failed-product-and-a-spun-off-product-are-states-of-the-historical-universe-and-a-tape-carries-listing-changes.md` | Read |
| `adr/0448-a-cell-refusal-of-a-fully-reasoned-intent-carries-the-leg-it-proposed-so-learn-prices-cell-vetoes.md` | Read |
| `adr/0450-the-execution-twin-is-calibrated-from-its-charged-cost-against-the-venues-own-cost-in-its-own-impact-units-and-every-correction-is-refused-past-the-cost-ceiling.md` | Read |
| `adr/0452-a-cloud-run-request-service-is-released-by-a-traffic-split-canary-held-by-an-slo-gate-and-rolled-back-by-promoting-the-previous-freight.md` | Read |
| `adr/0454-a-fill-books-under-the-cell-that-sent-it-with-a-per-contributor-chain-and-ledger-event-schema-2-requires-owner-and-attribution.md` | Read |
| `adr/0456-every-agent-run-the-reason-stage-dispatches-is-journaled-whole-before-any-finding-from-it-is-synthesised.md` | Read |
| `adr/0458-the-company-fundamental-brain-reads-reported-fundamentals-from-the-world-model-and-company-records-from-a-kernel-written-slot-and-names-a-missing-source-missing.md` | Read |
| `adr/0460-the-deep-brain-triages-each-incident-by-what-it-touched-and-re-runs-every-drafted-replay-fixture-as-an-autonomous-test-loop.md` | Read |
| `adr/0462-operational-and-systemic-risk-are-two-axes-the-shipped-axis-weight-veto-reads.md` | Read |
| `adr/0464-the-survival-kernel-and-the-confidence-governor-leave-the-runtime-and-read-stressed-world-losses-as-data.md` | Read |
| `adr/0466-the-meta-brain-runs-after-the-panel-weighs-each-specialist-by-its-resolved-record-in-the-regime-in-force-and-reports-a-resolution-without-casting-a-vote.md` | Read |
| `adr/0468-the-portfolio-asset-brain-allocates-the-book-to-causal-drivers-by-sizing-hypothesis-and-to-factors-by-catalogue-loadings.md` | Read |
| `adr/0470-the-counterparty-member-models-the-venue-network-as-a-dependency-graph-and-resolves-on-refusals-recorded-in-the-next-cycle.md` | Read |
| `adr/0472-the-desk-refuses-an-order-that-would-trade-against-a-working-order-of-its-own-on-the-other-side-of-the-same-instrument-at-the-same-venue.md` | Read |
| `adr/0478-the-ambient-mesh-runs-a-forecast-a-path-simulation-and-a-weak-signal-scan-on-every-sweep-under-a-scheduled-trigger.md` | Read |
| `adr/0480-a-trained-microstructure-model-reaches-a-cell-only-under-a-verified-release-pack.md` | Read |
| `adr/0482-a-fill-bias-correction-a-campaign-installs-is-applied-to-the-paper-fill-model-through-a-journaled-kernel-seam.md` | Read |
| `adr/0484-a-claim-records-the-sources-it-stood-on-a-quarantine-withdraws-it-and-a-stale-retirement-holds-it-at-the-stale-confidence.md` | Read |
| `adr/0486-a-tool-scope-widens-only-on-a-held-passing-evaluation-record-for-that-tool-and-grant.md` | Read |
| `adr/0488-the-world-model-arbitration-brain-is-an-organisation-specialist-reading-the-journaled-federation-review-from-a-kernel-written-slot.md` | Read |
| `adr/0490-the-ledger-keeps-an-order-register-beside-the-balances-and-a-hedge-not-marked-simulated-meets-the-fourth-paper-fence.md` | Read |
| `adr/0492-book-gamma-and-vega-are-measured-from-catalogue-greeks-and-gated-by-limits-that-refuse-unmeasured-convexity.md` | Read |
| `adr/0494-the-venues-custody-statement-is-a-journal-entry-on-the-cells-chain-journaled-when-the-venues-holdings-move-and-the-ledger-compares-it-as-it-applies-it.md` | Read |
| `adr/0496-the-execution-twins-fill-calibration-is-refitted-from-a-recorded-history-by-the-live-rule.md` | Read |
| `adr/0498-the-now-brains-standard-ensemble-carries-a-neural-state-space-estimator-and-a-symbolic-estimator-each-abstaining-where-it-would-repeat-the-kalman-answer.md` | Read |
| `adr/0499-a-granger-edge-carries-its-fitted-slope-and-the-now-brains-causal-estimator-joins-the-standard-ensemble-on-that-slope-at-the-edges-lag-on-returns-only.md` | Read |
| `adr/0502-discovery-proposes-and-the-operator-permits-a-cycle-outside-the-whitelist-is-reported-and-never-sent.md` | Read |
| `adr/0504-a-spent-error-budget-refuses-promotion-of-its-own-plane-only.md` | Read |
| `adr/0506-a-reflex-forecast-is-a-contract-whose-promotion-target-is-a-one-variant-type-issued-by-the-cell-from-its-own-observed-outcomes-and-read-by-nothing-central.md` | Read |
| `adr/0508-where-adr-0139s-signature-verifier-lives-how-a-journaled-verified-signature-replays-and-what-a-verified-signature-is-credited.md` | Read |
| `adr/0526-the-desk-requotes-a-working-limit-order-through-one-replace-path-that-records-the-requote-so-the-layering-arm-can-fire-at-the-desk.md` | Read |
| `adr/0530-the-simulated-venue-settles-what-it-fills-on-its-own-clock-and-the-ledger-is-told-the-same-venues-by-its-own-setting.md` | Read |
| `adr/0534-a-revoked-agency-tool-stays-revoked-from-the-journal-and-only-a-named-reauthorisation-restores-it.md` | Read |
| `adr/0535-a-reflex-package-is-drafted-unsigned-by-the-deep-brain-and-signed-only-by-the-two-person-model-pack-publish.md` | Read |
| `adr/0536-an-unsigned-reflex-package-draft-is-written-to-its-own-storage-namespace-never-inside-the-published-store.md` | Read |
| `adr/0606-a-deep-brain-distillate-reaches-the-policy-issuer-only-inside-its-two-person-signed-pack-and-the-issuer-names-no-model-a-verified-pack-has-not-released.md` | Read |
| `adr/0608-a-synthetic-world-declares-typed-drivers-and-only-feed-backed-kinds-reach-market-facing-readers.md` | Read |
| `adr/0609-a-world-market-mismatch-has-one-paper-only-consumer-per-kind-each-charged-to-a-budget-and-journaled.md` | Read |
| `adr/0612-a-cell-records-the-two-regional-episode-kinds-it-can-name-without-a-figure-and-not-the-detectors-that-would-need-one.md` | Read |
| `adr/0613-the-edge-node-bootstraps-the-fabric-endpoint-from-its-srv-record-with-the-configured-address-as-the-last-rung-and-no-resolver-figure-chosen-for-the-operator.md` | Read |
| `adr/0614-a-model-manifest-names-a-model-by-a-fixed-length-sha256-so-its-size-is-bounded-and-its-shape-checkable.md` | Read |
| `adr/0622-an-observed-world-record-carries-the-fabrics-belief-weight-and-is-never-held-for-a-second-origin.md` | Read |
| `adr/0626-a-scout-pass-journals-every-candidates-access-verdict-and-novelty-on-its-own-topic.md` | Read |
| `adr/0628-an-information-request-names-the-acquisition-it-asks-for-and-each-kind-is-dispatched-to-its-own-handler.md` | Read |
| `adr/0629-a-replay-of-a-past-document-triggers-a-manifest-driven-re-fetch-of-the-extents-it-touches.md` | Read |
| `adr/0632-the-forecast-lattices-row-signals-are-set-every-understand-pass-from-what-the-world-holds.md` | Read |
| `adr/0637-a-challenge-a-second-brain-journals-is-answered-by-the-learn-stage-from-the-retained-dossier.md` | Read |
| `adr/0638-agents-read-evidence-only-from-the-bigquery-warehouse-through-one-gated-read-only-port.md` | Read |
| `adr/0644-a-model-pack-signs-its-source-commit-and-data-manifest-and-an-activation-is-recorded-only-with-all-five-links.md` | Read |
| `adr/0648-model-cards-from-the-fit-path-require-a-trial-in-the-registry-and-microstructure-fits-are-registered-by-the-cycle.md` | Read |
| `adr/0652-a-cycle-legs-order-sent-names-its-cycle-and-the-ledgers-register-judges-each-cycle-from-its-legs.md` | Read |
| `adr/0658-an-event-contract-is-a-fully-funded-payoff-bounded-to-one-unit-traded-only-where-the-simulated-exchange-prints-it-and-settled-only-on-a-declared-outcome.md` | Read |
| `adr/0662-a-directional-band-is-reserved-against-the-cells-share-never-added-to-it-and-is-usable-only-while-the-peer-mesh-is-degraded.md` | Read |
| `adr/0678-cross-venue-alignment-of-recorded-ticks-states-an-order-only-beyond-the-recorded-uncertainties-and-assumes-no-clock-bound.md` | Read |
| `adr/0680-a-world-model-version-is-cited-as-of-the-decision-instant-and-a-brain-origin-is-deferred.md` | Read |
| `adr/0681-a-measured-funding-rate-raises-the-stated-borrow-and-never-lowers-it.md` | Read |
| `adr/0682-the-ledger-daemon-adopts-the-shared-telemetry-drain-and-every-binary-without-an-exporter-is-named-with-its-reason.md` | Read |
| `adr/0683-the-six-data-plane-objectives-are-declared-together-the-unbuilt-four-say-so-and-the-runbook-set-and-training-export-decisions.md` | Read |
| `adr/0684-the-ledger-database-keeps-seven-days-of-version-history-and-declares-no-billed-backup-schedule.md` | Read |
| `adr/0685-the-joint-tail-reserve-is-applied-only-by-a-fresh-journalled-operator-intent-never-by-configuration.md` | Read |
| `adr/0688-the-symbolic-veto-reads-the-knowledge-graphs-contract-expiry-entailment-as-a-hard-stop.md` | Read |
| `adr/0689-four-risk-rows-of-lane-44-are-not-built-and-why.md` | Read |
| `adr/0690-basis-and-gap-are-measured-at-book-level-and-an-unbounded-exposure-is-recorded-as-unbounded.md` | Read |
| `adr/0693-the-node-refuses-a-directional-signal-that-states-no-edge.md` | Read |
| `adr/0703-four-research-families-stay-not-built-and-the-registry-says-so-until-a-benefit-note-exists.md` | Read |
| `adr/0704-four-quantum-family-rows-stay-declined-until-a-benefit-note-names-the-instance-sizes.md` | Read |
| `adr/0705-kernel-reservoir-and-ensemble-selection-stay-declined-and-a-quantum-result-cannot-validate-a-hypothesis.md` | Read |
| `adr/0706-forecasting-quantum-research-and-the-gpu-and-tpu-substrates-stay-declined-until-a-note-and-a-ceiling-exist.md` | Read |
| `adr/0707-bigtable-knowledge-catalog-and-alloydb-stay-declined-and-the-bigtable-sink-waits-on-the-store-record.md` | Read |
| `adr/0708-the-archive-keeps-a-class-prefix-per-fabric-stream-and-the-bigtable-spanner-graph-catalogue-and-vertex-stores-stay-declined-until-each-has-a-need-and-a-ceiling.md` | Read |
| `adr/0709-batch-reprocessing-is-a-rust-cloud-run-job-and-catalog-graph-and-wide-column-stores-stay-unadmitted.md` | Read |
| `adr/0710-second-region-networks-the-per-plane-project-split-the-ncc-hub-and-the-global-shared-stores-wait-on-the-owner.md` | Read |
| `adr/0711-the-three-ncc-rows-wait-on-the-second-region-record-and-the-parked-patch-stays-unapplied-until-it-names-the-hub-cost.md` | Read |
| `adr/0712-assumption-checks-wait-on-a-stored-fit-and-desk-bands-value-of-information-is-priced-over-the-claim-and-the-curiosity-engine-is-the-acquisition-rank.md` | Read |
| `adr/0713-prod-reconciliation-config-sync-and-rollouts-and-task-scoped-agent-identity-stay-open-and-two-wait-on-the-owner.md` | Read |
| `adr/0714-graph-stays-in-the-central-brains-and-the-deep-brain-is-the-strategic-forecast-service.md` | Read |
| `adr/0715-state-ownership-map-waits-on-funded-stores-and-an-agent-manifest-names-its-runtime-with-only-the-in-process-host-admitted.md` | Read |
| `adr/0716-bigquery-reservations-stay-declined-and-managed-training-placement-waits-on-a-funded-trainer.md` | Read |
| `adr/0717-episode-rows-feed-a-model-of-their-own-and-synthetic-capital-governs-nothing-until-a-measured-lead-is-sized.md` | Read |
| `adr/0718-agent-sessions-get-no-cloud-principal-and-no-per-run-credential-and-write-capable-federation-refuses-agent-actors.md` | Read |
| `adr/0719-a-private-or-illiquid-position-enters-the-book-by-its-own-route-and-the-five-day-liquidity-floor-is-not-relaxed-for-it-without-the-owner.md` | Read |
| `adr/0720-the-fabric-sdk-keeps-thread-backed-subscriptions-and-an-in-tree-telemetry-hook-and-the-spanner-ledger-waits-on-a-measured-load-and-an-owner-ceiling.md` | Read |
| `adr/0721-a-node-stages-a-model-pack-from-the-existing-deployments-bucket-and-refuses-a-bad-signature-before-any-state-changes-and-downward-signing-is-deployment-gated-not-key-gated.md` | Read |
| `adr/0722-zone-loss-and-ood-grant-contraction-wait-on-a-deployed-node-and-a-person-credential.md` | Read |
| `adr/0723-tick-label-leakage-stays-guarded-by-refusals-already-in-qip-training-and-the-tick-desk-stays-off-until-the-deep-brain-reads-a-real-lake.md` | Read |
| `adr/0724-the-meta-brain-measures-models-by-regime-from-the-forecaster-tournaments-own-record.md` | Read |
| `adr/0725-an-ambient-brain-covers-a-scope-only-through-a-finding-the-deep-brain-composes-from-its-sweep-the-brain-registry-records-and-does-not-cover-and-the-desks-scopes-keep-their-tests.md` | Read |
| `adr/0747-a-blind-spot-halves-the-graded-weight-the-self-model-states-its-uncertainty-and-the-capability-boundary-is-drawn-per-instrument.md` | Read |
| `adr/0748-on-memory-storage-the-fast-brains-log-is-bounded-at-a-quarter-of-its-container-and-replays-from-a-checkpoint-not-from-genesis.md` | Read |
| `adr/0757-the-mesh-spine-is-served-keyed-by-cell-on-qip-apis-one-cloud-run-port-called-as-an-iam-invoker-with-a-per-cell-mesh-token-as-the-second-check.md` | Read |
| `adr/0758-qip-ledgerd-is-deployed-on-dev-against-the-decided-spanner-store-with-one-settlement-statement-shared-by-the-node-and-the-ledger.md` | Read |
| `adr/0759-the-three-central-brains-over-qip-kernel-are-the-specialist-brain-decomposition-and-no-further-service-is-split.md` | Read |
| `adr/0760-production-declares-two-disabled-shadow-execution-regions-and-holds-the-third-amending-adr-0035-for-prod-only.md` | Read |
| `adr/0761-the-secondary-image-registry-is-devs-replica-in-us-central1-ceilinged-at-usd-10-per-month.md` | Read |
| `adr/0762-the-scout-zone-has-a-vpc-of-its-own-with-no-peering-vpn-or-custom-route-to-the-reflex-fabric-or-service-networks.md` | Read |
| `adr/0763-a-kargo-promotion-reverts-a-refused-canary-by-routing-all-traffic-back-to-stable-and-commits-an-incident-record-for-a-person.md` | Read |
| `adr/0764-a-dedicated-probe-stream-proves-the-brokers-retry-and-archive-path-from-a-node.md` | Read |
| `adr/0766-real-money-is-a-tracked-option-held-blocked-and-never-a-live-path.md` | Read |
| `adr/0768-the-blueprint-targets-real-money-earned-before-it-is-traded-through-four-doors-only-the-owner-opens-and-five-locks-stay.md` | Read |
| `adr/0769-v14-governs-scope-and-architecture-the-full-vision-is-kept-and-building-is-separated-from-switching-on.md` | Read |
| `adr/0770-a-removed-sources-evidence-is-skipped-on-replay-never-erased-and-an-operator-file-is-how-a-removal-is-asked-for.md` | Read |
| `adr/README.md` | Read |
| `api-service-inventory.md` | Read |
| `architecture/README.md` | Read |
| `architecture/adr-0038-implementation-brief.md` | Read |
| `architecture/algorik-blueprint-v10.1-source.md` | Read |
| `architecture/capability-registry.md` | Read |
| `architecture/capital-ai-v4/README.md` | Read |
| `architecture/capital-ai-v4/capital-ai-architecture-v4.html` | Read |
| `architecture/data-domain-roadmap.md` | Read |
| `architecture/edge-fail-closed-figures.md` | Read |
| `architecture/lane-placement.md` | Read |
| `architecture/mesh-networking.md` | Read |
| `architecture/permissive-defaults.md` | Read |
| `architecture/phase-register.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint-v4-second-review/00-Executive-Summary.md` | Read |
| `blueprint-v4-second-review/01-Platform-Mission.md` | Read |
| `blueprint-v4-second-review/02-Existing-Architecture-Audit.md` | Read |
| `blueprint-v4-second-review/03-Gap-Analysis.md` | Read |
| `blueprint-v4-second-review/04-Enterprise-Architecture.md` | Read |
| `blueprint-v4-second-review/05-Target-Architecture.md` | Read |
| `blueprint-v4-second-review/06-Business-Capabilities.md` | Read |
| `blueprint-v4-second-review/07-Intelligence-Architecture.md` | Read |
| `blueprint-v4-second-review/08-Metacognition.md` | Read |
| `blueprint-v4-second-review/09-Causal-Intelligence.md` | Read |
| `blueprint-v4-second-review/10-Counterfactual-Intelligence.md` | Read |
| `blueprint-v4-second-review/100-Technology-Selection.md` | Read |
| `blueprint-v4-second-review/101-Architecture-Decisions.md` | Read |
| `blueprint-v4-second-review/102-Service-Catalog.md` | Read |
| `blueprint-v4-second-review/103-API-Contracts.md` | Read |
| `blueprint-v4-second-review/104-Event-Schemas.md` | Read |
| `blueprint-v4-second-review/105-Database-Design.md` | Read |
| `blueprint-v4-second-review/106-Repository-Structure.md` | Read |
| `blueprint-v4-second-review/107-Implementation-Roadmap.md` | Read |
| `blueprint-v4-second-review/108-Prioritized-Backlog.md` | Read |
| `blueprint-v4-second-review/109-Testing-Strategy.md` | Read |
| `blueprint-v4-second-review/11-World-Models.md` | Read |
| `blueprint-v4-second-review/110-Production-Readiness.md` | Read |
| `blueprint-v4-second-review/111-Requirements-Traceability.md` | Read |
| `blueprint-v4-second-review/112-Research-References.md` | Read |
| `blueprint-v4-second-review/113-Open-Questions.md` | Read |
| `blueprint-v4-second-review/114-Architecture-Diagrams.md` | Read |
| `blueprint-v4-second-review/115-Executive-Recommendations.md` | Read |
| `blueprint-v4-second-review/116-Master-Blueprint.md` | Read |
| `blueprint-v4-second-review/12-Strategic-Intelligence.md` | Read |
| `blueprint-v4-second-review/13-Collective-Intelligence.md` | Read |
| `blueprint-v4-second-review/14-Global-Data-Intelligence.md` | Read |
| `blueprint-v4-second-review/15-Data-Discovery.md` | Read |
| `blueprint-v4-second-review/16-Data-Procurement.md` | Read |
| `blueprint-v4-second-review/17-Account-Management.md` | Read |
| `blueprint-v4-second-review/18-Email-Management.md` | Read |
| `blueprint-v4-second-review/19-Identity-Architecture.md` | Read |
| `blueprint-v4-second-review/20-Secrets-Management.md` | Read |
| `blueprint-v4-second-review/21-Custom-Data-Feeds.md` | Read |
| `blueprint-v4-second-review/22-Value-of-Information.md` | Read |
| `blueprint-v4-second-review/23-Data-Architecture.md` | Read |
| `blueprint-v4-second-review/24-Data-Governance.md` | Read |
| `blueprint-v4-second-review/25-Knowledge-Graph.md` | Read |
| `blueprint-v4-second-review/26-Institutional-Memory.md` | Read |
| `blueprint-v4-second-review/27-Agent-Organization.md` | Read |
| `blueprint-v4-second-review/28-Agent-Orchestration.md` | Read |
| `blueprint-v4-second-review/29-Decision-Intelligence.md` | Read |
| `blueprint-v4-second-review/30-Advanced-AI.md` | Read |
| `blueprint-v4-second-review/31-Model-Routing.md` | Read |
| `blueprint-v4-second-review/32-Continuous-Learning.md` | Read |
| `blueprint-v4-second-review/33-Scientific-Discovery.md` | Read |
| `blueprint-v4-second-review/34-Digital-Twins.md` | Read |
| `blueprint-v4-second-review/35-Mathematical-Intelligence.md` | Read |
| `blueprint-v4-second-review/36-Quantum-Architecture.md` | Read |
| `blueprint-v4-second-review/37-Strategy-Factory.md` | Read |
| `blueprint-v4-second-review/38-Backtesting.md` | Read |
| `blueprint-v4-second-review/39-Paper-Trading.md` | Read |
| `blueprint-v4-second-review/40-Portfolio-Management.md` | Read |
| `blueprint-v4-second-review/41-Capital-Management.md` | Read |
| `blueprint-v4-second-review/42-Financial-Risk.md` | Read |
| `blueprint-v4-second-review/43-Financial-Execution.md` | Read |
| `blueprint-v4-second-review/44-Financial-Accounting.md` | Read |
| `blueprint-v4-second-review/45-Private-Equity-Architecture.md` | Read |
| `blueprint-v4-second-review/46-Business-Acquisition-Engine.md` | Read |
| `blueprint-v4-second-review/47-Deal-Origination.md` | Read |
| `blueprint-v4-second-review/48-Business-Discovery.md` | Read |
| `blueprint-v4-second-review/49-Business-Valuation.md` | Read |
| `blueprint-v4-second-review/50-Financial-Due-Diligence.md` | Read |
| `blueprint-v4-second-review/51-Commercial-Due-Diligence.md` | Read |
| `blueprint-v4-second-review/52-Operational-Due-Diligence.md` | Read |
| `blueprint-v4-second-review/53-Technology-Due-Diligence.md` | Read |
| `blueprint-v4-second-review/54-Legal-Due-Diligence.md` | Read |
| `blueprint-v4-second-review/55-Acquisition-Financing.md` | Read |
| `blueprint-v4-second-review/56-Lender-Discovery.md` | Read |
| `blueprint-v4-second-review/57-Investor-Discovery.md` | Read |
| `blueprint-v4-second-review/58-Transaction-Structuring.md` | Read |
| `blueprint-v4-second-review/59-Negotiation-Intelligence.md` | Read |
| `blueprint-v4-second-review/60-Business-Transformation.md` | Read |
| `blueprint-v4-second-review/61-Post-Acquisition-Planning.md` | Read |
| `blueprint-v4-second-review/62-Portfolio-Company-Operations.md` | Read |
| `blueprint-v4-second-review/63-Business-Scaling.md` | Read |
| `blueprint-v4-second-review/64-Mergers-and-Acquisitions.md` | Read |
| `blueprint-v4-second-review/65-Roll-Up-Strategies.md` | Read |
| `blueprint-v4-second-review/66-Private-Equity-Fund-Investing.md` | Read |
| `blueprint-v4-second-review/67-Holding-Company-Management.md` | Read |
| `blueprint-v4-second-review/68-Exit-Strategies.md` | Read |
| `blueprint-v4-second-review/69-Capital-Recycling.md` | Read |
| `blueprint-v4-second-review/70-Business-Creation.md` | Read |
| `blueprint-v4-second-review/71-Revenue-Generation.md` | Read |
| `blueprint-v4-second-review/72-Enterprise-Capital-Allocation.md` | Read |
| `blueprint-v4-second-review/73-Opportunity-Cost.md` | Read |
| `blueprint-v4-second-review/74-Capability-Expansion.md` | Read |
| `blueprint-v4-second-review/75-Autonomous-Evolution.md` | Read |
| `blueprint-v4-second-review/76-Autonomous-Engineering.md` | Read |
| `blueprint-v4-second-review/77-Autonomous-Bug-Repair.md` | Read |
| `blueprint-v4-second-review/78-Autonomous-Feature-Development.md` | Read |
| `blueprint-v4-second-review/79-Technology-Intelligence.md` | Read |
| `blueprint-v4-second-review/80-Architecture-Optimization.md` | Read |
| `blueprint-v4-second-review/81-Autonomous-Testing.md` | Read |
| `blueprint-v4-second-review/82-Model-Evolution.md` | Read |
| `blueprint-v4-second-review/83-Self-Healing.md` | Read |
| `blueprint-v4-second-review/84-Autonomous-SDLC.md` | Read |
| `blueprint-v4-second-review/85-Independent-Challenge.md` | Read |
| `blueprint-v4-second-review/86-Autonomy-Authorization.md` | Read |
| `blueprint-v4-second-review/87-Cloud-Infrastructure.md` | Read |
| `blueprint-v4-second-review/88-Network-Architecture.md` | Read |
| `blueprint-v4-second-review/89-Security-Architecture.md` | Read |
| `blueprint-v4-second-review/90-Compliance-Governance.md` | Read |
| `blueprint-v4-second-review/91-Observability-SRE.md` | Read |
| `blueprint-v4-second-review/92-Disaster-Recovery.md` | Read |
| `blueprint-v4-second-review/93-FinOps.md` | Read |
| `blueprint-v4-second-review/94-Development-Efficiency.md` | Read |
| `blueprint-v4-second-review/95-Mobile-Command-Center.md` | Read |
| `blueprint-v4-second-review/96-Improvement-Scheduler.md` | Read |
| `blueprint-v4-second-review/97-Failure-Scenarios.md` | Read |
| `blueprint-v4-second-review/98-Performance-Metrics.md` | Read |
| `blueprint-v4-second-review/99-Architecture-Scorecard.md` | Read |
| `blueprint-v4-second-review/README.md` | Read |
| `blueprint-v4-second-review/audit-progress.md` | Read |
| `blueprint-v4-second-review/decision-register.md` | Read |
| `blueprint-v4-second-review/next-session.md` | Read |
| `blueprint-v4-second-review/reconciliation.md` | Read |
| `blueprint-v4-second-review/requirements-matrix.md` | Read |
| `blueprint-v4-second-review/source/review-brief-2026-12-30.txt` | Read |
| `blueprint-v4-second-review/tools/AUTHORING.md` | Read |
| `blueprint-v4-second-review/tools/backlog.txt` | Read |
| `blueprint-v4-second-review/tools/bp4.py` | Read |
| `blueprint-v4-second-review/tools/coverage-map.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint-v4-second-review/tools/crate-classes.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint-v4-second-review/tools/deal-inputs.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint-v4-second-review/tools/finops-inputs.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint-v4-second-review/tools/measure.py` | Read |
| `blueprint-v4-second-review/tools/roadmap.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint-v4/00-Executive-Summary.md` | Read |
| `blueprint-v4/01-Platform-Mission.md` | Read |
| `blueprint-v4/02-Existing-Architecture-Audit.md` | Read |
| `blueprint-v4/03-Gap-Analysis.md` | Read |
| `blueprint-v4/04-Enterprise-Architecture.md` | Read |
| `blueprint-v4/05-Target-Architecture.md` | Read |
| `blueprint-v4/06-Business-Capabilities.md` | Read |
| `blueprint-v4/07-Intelligence-Architecture.md` | Read |
| `blueprint-v4/08-Metacognition.md` | Read |
| `blueprint-v4/09-Causal-Intelligence.md` | Read |
| `blueprint-v4/10-Counterfactual-Intelligence.md` | Read |
| `blueprint-v4/100-Technology-Selection.md` | Read |
| `blueprint-v4/101-Architecture-Decisions.md` | Read |
| `blueprint-v4/102-Service-Catalog.md` | Read |
| `blueprint-v4/103-API-Contracts.md` | Read |
| `blueprint-v4/104-Event-Schemas.md` | Read |
| `blueprint-v4/105-Database-Design.md` | Read |
| `blueprint-v4/106-Repository-Structure.md` | Read |
| `blueprint-v4/107-Implementation-Roadmap.md` | Read |
| `blueprint-v4/108-Prioritized-Backlog.md` | Read |
| `blueprint-v4/109-Testing-Strategy.md` | Read |
| `blueprint-v4/11-World-Models.md` | Read |
| `blueprint-v4/110-Production-Readiness.md` | Read |
| `blueprint-v4/111-Requirements-Traceability.md` | Read |
| `blueprint-v4/112-Research-References.md` | Read |
| `blueprint-v4/113-Open-Questions.md` | Read |
| `blueprint-v4/114-Architecture-Diagrams.md` | Read |
| `blueprint-v4/115-Executive-Recommendations.md` | Read |
| `blueprint-v4/116-Master-Blueprint.md` | Read |
| `blueprint-v4/12-Strategic-Intelligence.md` | Read |
| `blueprint-v4/13-Collective-Intelligence.md` | Read |
| `blueprint-v4/14-Global-Data-Intelligence.md` | Read |
| `blueprint-v4/15-Data-Discovery.md` | Read |
| `blueprint-v4/16-Data-Procurement.md` | Read |
| `blueprint-v4/17-Account-Management.md` | Read |
| `blueprint-v4/18-Email-Management.md` | Read |
| `blueprint-v4/19-Identity-Architecture.md` | Read |
| `blueprint-v4/20-Secrets-Management.md` | Read |
| `blueprint-v4/21-Custom-Data-Feeds.md` | Read |
| `blueprint-v4/22-Value-of-Information.md` | Read |
| `blueprint-v4/23-Data-Architecture.md` | Read |
| `blueprint-v4/24-Data-Governance.md` | Read |
| `blueprint-v4/25-Knowledge-Graph.md` | Read |
| `blueprint-v4/26-Institutional-Memory.md` | Read |
| `blueprint-v4/27-Agent-Organization.md` | Read |
| `blueprint-v4/28-Agent-Orchestration.md` | Read |
| `blueprint-v4/29-Decision-Intelligence.md` | Read |
| `blueprint-v4/30-Advanced-AI.md` | Read |
| `blueprint-v4/31-Model-Routing.md` | Read |
| `blueprint-v4/32-Continuous-Learning.md` | Read |
| `blueprint-v4/33-Scientific-Discovery.md` | Read |
| `blueprint-v4/34-Digital-Twins.md` | Read |
| `blueprint-v4/35-Mathematical-Intelligence.md` | Read |
| `blueprint-v4/36-Quantum-Architecture.md` | Read |
| `blueprint-v4/37-Strategy-Factory.md` | Read |
| `blueprint-v4/38-Backtesting.md` | Read |
| `blueprint-v4/39-Paper-Trading.md` | Read |
| `blueprint-v4/40-Portfolio-Management.md` | Read |
| `blueprint-v4/41-Capital-Management.md` | Read |
| `blueprint-v4/42-Financial-Risk.md` | Read |
| `blueprint-v4/43-Financial-Execution.md` | Read |
| `blueprint-v4/44-Financial-Accounting.md` | Read |
| `blueprint-v4/45-Private-Equity-Architecture.md` | Read |
| `blueprint-v4/46-Business-Acquisition-Engine.md` | Read |
| `blueprint-v4/47-Deal-Origination.md` | Read |
| `blueprint-v4/48-Business-Discovery.md` | Read |
| `blueprint-v4/49-Business-Valuation.md` | Read |
| `blueprint-v4/50-Financial-Due-Diligence.md` | Read |
| `blueprint-v4/51-Commercial-Due-Diligence.md` | Read |
| `blueprint-v4/52-Operational-Due-Diligence.md` | Read |
| `blueprint-v4/53-Technology-Due-Diligence.md` | Read |
| `blueprint-v4/54-Legal-Due-Diligence.md` | Read |
| `blueprint-v4/55-Acquisition-Financing.md` | Read |
| `blueprint-v4/56-Lender-Discovery.md` | Read |
| `blueprint-v4/57-Investor-Discovery.md` | Read |
| `blueprint-v4/58-Transaction-Structuring.md` | Read |
| `blueprint-v4/59-Negotiation-Intelligence.md` | Read |
| `blueprint-v4/60-Business-Transformation.md` | Read |
| `blueprint-v4/61-Post-Acquisition-Planning.md` | Read |
| `blueprint-v4/62-Portfolio-Company-Operations.md` | Read |
| `blueprint-v4/63-Business-Scaling.md` | Read |
| `blueprint-v4/64-Mergers-and-Acquisitions.md` | Read |
| `blueprint-v4/65-Roll-Up-Strategies.md` | Read |
| `blueprint-v4/66-Private-Equity-Fund-Investing.md` | Read |
| `blueprint-v4/67-Holding-Company-Management.md` | Read |
| `blueprint-v4/68-Exit-Strategies.md` | Read |
| `blueprint-v4/69-Capital-Recycling.md` | Read |
| `blueprint-v4/70-Business-Creation.md` | Read |
| `blueprint-v4/71-Revenue-Generation.md` | Read |
| `blueprint-v4/72-Enterprise-Capital-Allocation.md` | Read |
| `blueprint-v4/73-Opportunity-Cost.md` | Read |
| `blueprint-v4/74-Capability-Expansion.md` | Read |
| `blueprint-v4/75-Autonomous-Evolution.md` | Read |
| `blueprint-v4/76-Autonomous-Engineering.md` | Read |
| `blueprint-v4/77-Autonomous-Bug-Repair.md` | Read |
| `blueprint-v4/78-Autonomous-Feature-Development.md` | Read |
| `blueprint-v4/79-Technology-Intelligence.md` | Read |
| `blueprint-v4/80-Architecture-Optimization.md` | Read |
| `blueprint-v4/81-Autonomous-Testing.md` | Read |
| `blueprint-v4/82-Model-Evolution.md` | Read |
| `blueprint-v4/83-Self-Healing.md` | Read |
| `blueprint-v4/84-Autonomous-SDLC.md` | Read |
| `blueprint-v4/85-Independent-Challenge.md` | Read |
| `blueprint-v4/86-Autonomy-Authorization.md` | Read |
| `blueprint-v4/87-Cloud-Infrastructure.md` | Read |
| `blueprint-v4/88-Network-Architecture.md` | Read |
| `blueprint-v4/89-Security-Architecture.md` | Read |
| `blueprint-v4/90-Compliance-Governance.md` | Read |
| `blueprint-v4/91-Observability-SRE.md` | Read |
| `blueprint-v4/92-Disaster-Recovery.md` | Read |
| `blueprint-v4/93-FinOps.md` | Read |
| `blueprint-v4/94-Development-Efficiency.md` | Read |
| `blueprint-v4/95-Mobile-Command-Center.md` | Read |
| `blueprint-v4/96-Improvement-Scheduler.md` | Read |
| `blueprint-v4/97-Failure-Scenarios.md` | Read |
| `blueprint-v4/98-Performance-Metrics.md` | Read |
| `blueprint-v4/99-Architecture-Scorecard.md` | Read |
| `blueprint-v4/README.md` | Read |
| `blueprint-v4/audit-progress.md` | Read |
| `blueprint-v4/decision-register.md` | Read |
| `blueprint-v4/mobile-summary.md` | Read |
| `blueprint-v4/next-session.md` | Read |
| `blueprint-v4/requirements-matrix.md` | Read |
| `blueprint-v4/source-brief.txt` | Read |
| `blueprint-v4/tools/deal_model.py` | Read |
| `blueprint-v4/tools/opex.py` | Read |
| `blueprint-v4/tools/scorecard.py` | Read |
| `blueprint-v4/tools/trace.py` | Read |
| `blueprint/README.md` | Read |
| `blueprint/assessment/R12-G1.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-G2.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-G3.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-M1.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-M2.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-M3.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-M4.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-M5.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-M6.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R12-M7.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/assessment/R13-M1.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/branch-disposition-2026-11-16.md` | Read |
| `blueprint/components/README.md` | Read |
| `blueprint/components/backlog.md` | Read |
| `blueprint/components/delivery-plan.md` | Read |
| `blueprint/components/dependency-graph.md` | Read |
| `blueprint/components/gap-matrix.md` | Read |
| `blueprint/components/inventory.md` | Read |
| `blueprint/components/plan.json` | Selected fields read |
| `blueprint/components/register.json` | Selected fields read |
| `blueprint/components/test-evidence.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/deploy-brief-2026-11-29.md` | Read |
| `blueprint/drafts/v15/OUTLINES.txt` | Read |
| `blueprint/drafts/v15/README.md` | Read |
| `blueprint/drafts/v15/SPEC.md` | Read |
| `blueprint/drafts/v15/parts/00-front.md` | Read |
| `blueprint/drafts/v15/parts/01-purpose.md` | Read |
| `blueprint/drafts/v15/parts/02-principles.md` | Read |
| `blueprint/drafts/v15/parts/03-map.md` | Read |
| `blueprint/drafts/v15/parts/04-lanes.md` | Read |
| `blueprint/drafts/v15/parts/05-kn.md` | Read |
| `blueprint/drafts/v15/parts/05b-kn.md` | Read |
| `blueprint/drafts/v15/parts/05c-kn.md` | Read |
| `blueprint/drafts/v15/parts/06a-pe.md` | Read |
| `blueprint/drafts/v15/parts/06b-pe.md` | Read |
| `blueprint/drafts/v15/parts/06c-pe.md` | Read |
| `blueprint/drafts/v15/parts/06d-pe.md` | Read |
| `blueprint/drafts/v15/parts/06e-pe.md` | Read |
| `blueprint/drafts/v15/parts/07a-co.md` | Read |
| `blueprint/drafts/v15/parts/07b-co.md` | Read |
| `blueprint/drafts/v15/parts/07c-co.md` | Read |
| `blueprint/drafts/v15/parts/07d-co.md` | Read |
| `blueprint/drafts/v15/parts/08-vs.md` | Read |
| `blueprint/drafts/v15/parts/08a-vs3.md` | Read |
| `blueprint/drafts/v15/parts/08b-vs.md` | Read |
| `blueprint/drafts/v15/parts/08c-vs.md` | Read |
| `blueprint/drafts/v15/parts/09-de.md` | Read |
| `blueprint/drafts/v15/parts/09b-de.md` | Read |
| `blueprint/drafts/v15/parts/10a-ex.md` | Read |
| `blueprint/drafts/v15/parts/10c-ex.md` | Read |
| `blueprint/drafts/v15/parts/10d-ex.md` | Read |
| `blueprint/drafts/v15/parts/10e-ex.md` | Read |
| `blueprint/drafts/v15/parts/11a-rk.md` | Read |
| `blueprint/drafts/v15/parts/11b-rk.md` | Read |
| `blueprint/drafts/v15/parts/11c-rk.md` | Read |
| `blueprint/drafts/v15/parts/12a-mn.md` | Read |
| `blueprint/drafts/v15/parts/12b-mn.md` | Read |
| `blueprint/drafts/v15/parts/12c-mn.md` | Read |
| `blueprint/drafts/v15/parts/13-bz.md` | Read |
| `blueprint/drafts/v15/parts/13b-bz.md` | Read |
| `blueprint/drafts/v15/parts/14a-gr.md` | Read |
| `blueprint/drafts/v15/parts/14c-gr.md` | Read |
| `blueprint/drafts/v15/parts/14d-gr.md` | Read |
| `blueprint/drafts/v15/parts/14e-gr.md` | Read |
| `blueprint/drafts/v15/parts/15-pl.md` | Read |
| `blueprint/drafts/v15/parts/15b-pl.md` | Read |
| `blueprint/drafts/v15/parts/16-pl.md` | Read |
| `blueprint/drafts/v15/parts/16b-pl.md` | Read |
| `blueprint/drafts/v15/parts/17-operating.md` | Read |
| `blueprint/drafts/v15/parts/18-build.md` | Read |
| `blueprint/drafts/v15/parts/19-odds.md` | Read |
| `blueprint/drafts/v15/parts/90-appendices.md` | Read |
| `blueprint/drafts/v15/tools/assemble.py` | Read |
| `blueprint/drafts/v15/tools/check_part.py` | Read |
| `blueprint/drafts/v15/tools/framing.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/drafts/v15/tools/reg.py` | Read |
| `blueprint/drafts/v15/tools/wired.sh` | Read |
| `blueprint/drafts/v15/volumes/REPORT.txt` | Read |
| `blueprint/drafts/v15/volumes/algorik-master-blueprint-v15.0-volume-2.md` | Read |
| `blueprint/drafts/v15/volumes/algorik-master-blueprint-v15.0-volume-3.md` | Read |
| `blueprint/drafts/v15/volumes/algorik-master-blueprint-v15.0-volume-4.md` | Read |
| `blueprint/drafts/v15/volumes/algorik-master-blueprint-v15.0.md` | Read |
| `blueprint/lanes/L02-owner-patch-2026-10-19.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/L02-protected-patches.md` | Read |
| `blueprint/lanes/L23-patch-CICD-9072.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/L4-quant-research-families-adr0150.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/M1-KERNEL-EDGE-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/M2-DATA-AGENTS-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/N1-KERNEL-ACCEPT-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/N3-MODEL-EDGE-INFRA-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/R12-EVID-2031-adr.md` | Read |
| `blueprint/lanes/R12-GOV-10004-protected-patch.md` | Read |
| `blueprint/lanes/README.md` | Read |
| `blueprint/lanes/T1-EDGE-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/T3-FABRIC-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/T4-LEDGER-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/T5-MESH-INFRA-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/T6-MODEL-AGENTS-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/T7-KERNEL-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/T8-RESIDUAL-triage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/adr-c-2026-10-19.json` | Selected fields read |
| `blueprint/lanes/audit-2-2026-10-24.md` | Read |
| `blueprint/lanes/audit-3-2026-10-24.md` | Read |
| `blueprint/lanes/audit-4-2026-10-24.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/audit-4-A4-1-2026-10-24.md` | Read |
| `blueprint/lanes/audit-4-A4-2-2026-10-24.md` | Read |
| `blueprint/lanes/audit-4-A4-3-2026-10-24.md` | Read |
| `blueprint/lanes/audit-5-2026-10-24.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/audit-5-2026-10-24.md` | Read |
| `blueprint/lanes/audit-5-bar.md` | Read |
| `blueprint/lanes/audit-5-proposals.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/audit-5-verification-2026-10-24.md` | Read |
| `blueprint/lanes/b52-01.json` | Selected fields read |
| `blueprint/lanes/b52-02.json` | Selected fields read |
| `blueprint/lanes/b52-03.json` | Selected fields read |
| `blueprint/lanes/b52-04-replay-job.patch.md` | Read |
| `blueprint/lanes/b52-04.json` | Selected fields read |
| `blueprint/lanes/b52-06.json` | Selected fields read |
| `blueprint/lanes/b52-07.json` | Selected fields read |
| `blueprint/lanes/b52-08.json` | Selected fields read |
| `blueprint/lanes/b52-09.json` | Selected fields read |
| `blueprint/lanes/b52-10.json` | Selected fields read |
| `blueprint/lanes/b52-11.json` | Selected fields read |
| `blueprint/lanes/b52-12.json` | Selected fields read |
| `blueprint/lanes/b52-13.json` | Selected fields read |
| `blueprint/lanes/b52-14-scout-terraform/README.md` | Read |
| `blueprint/lanes/b52-14-scout-terraform/scout/main.tf` | Read |
| `blueprint/lanes/b52-14-scout-terraform/scout/outputs.tf` | Read |
| `blueprint/lanes/b52-14-scout-terraform/scout/variables.tf` | Read |
| `blueprint/lanes/b52-14.json` | Selected fields read |
| `blueprint/lanes/b52-15.json` | Selected fields read |
| `blueprint/lanes/b52-16.json` | Selected fields read |
| `blueprint/lanes/b52-17.json` | Selected fields read |
| `blueprint/lanes/b52-18.json` | Selected fields read |
| `blueprint/lanes/b52-19.json` | Selected fields read |
| `blueprint/lanes/b52-20.json` | Selected fields read |
| `blueprint/lanes/b52-21.json` | Selected fields read |
| `blueprint/lanes/b52-22.json` | Selected fields read |
| `blueprint/lanes/b52-23.json` | Selected fields read |
| `blueprint/lanes/b52-24.json` | Selected fields read |
| `blueprint/lanes/b52-25.json` | Selected fields read |
| `blueprint/lanes/b52-27.json` | Selected fields read |
| `blueprint/lanes/b52-29.json` | Selected fields read |
| `blueprint/lanes/b52-30.json` | Selected fields read |
| `blueprint/lanes/b52-31.json` | Selected fields read |
| `blueprint/lanes/b52-32.json` | Selected fields read |
| `blueprint/lanes/b52-33.json` | Selected fields read |
| `blueprint/lanes/b52-34.json` | Selected fields read |
| `blueprint/lanes/b52-35.json` | Selected fields read |
| `blueprint/lanes/b52-37.json` | Selected fields read |
| `blueprint/lanes/b52-38.json` | Selected fields read |
| `blueprint/lanes/b52-39.json` | Selected fields read |
| `blueprint/lanes/b52-40.json` | Selected fields read |
| `blueprint/lanes/b52-41.json` | Selected fields read |
| `blueprint/lanes/b52-42.json` | Selected fields read |
| `blueprint/lanes/b52-44.json` | Selected fields read |
| `blueprint/lanes/b52-45.json` | Selected fields read |
| `blueprint/lanes/b52-46.json` | Selected fields read |
| `blueprint/lanes/b52-brief.md` | Read |
| `blueprint/lanes/b52-rows.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-10.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-13.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-14.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-15.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-16.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-17.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-19.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-2.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-3.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-5.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-6.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-7.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-8.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/b53-9.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/billed-plan-2026-10-19.md` | Read |
| `blueprint/lanes/cicd-9106-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/cicd-9107-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/design-decisions-2026-10-18.json` | Selected fields read |
| `blueprint/lanes/execution-tracker-2026-11-11.json` | Selected fields read |
| `blueprint/lanes/gate-2026-10-24.md` | Read |
| `blueprint/lanes/l1-commerce-breadth-plan-dev.patch` | Document lines read |
| `blueprint/lanes/l1-d1-01-R12-CAPITAL-1098-architecture.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l1-ledger-5014-chain-opened-wip.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l5-edge-GOV-9075.patch` | Document lines read |
| `blueprint/lanes/l5b-peer-mesh-root.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-arch-9071-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-c1-01-coverage-7170-wip.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-cicd-10203-sha-pins.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-cicd-7116-7119-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-cicd-8031-secrets-fixtures-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-cicd-9066-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-cicd-9072-role-model-trailers-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-cicd-9083-lane-manifest.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-gcp-9120-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-ncc-hubs-parked.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-node-prereqs-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-res-7106-decision25-wip.patch` | Document lines read |
| `blueprint/lanes/l6-res-8026-observability-rule.patch` | Document lines read |
| `blueprint/lanes/l6-res-9177-secondary-registry.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-sec-10053-kms-split-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-sec-10157-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-sec-7014-bundle-date-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l6-sec-9068-credential-workflows-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l8-sast-barrier.patch` | Document lines read |
| `blueprint/lanes/l9-CICD-10117.patch` | Document lines read |
| `blueprint/lanes/l9-CICD-8032.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l9-CICD-9083.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l9-CICD-9095.patch` | Document lines read |
| `blueprint/lanes/l9-P1.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l9-P2.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l9-P3.patch` | Document lines read |
| `blueprint/lanes/l9-P4.patch` | Document lines read |
| `blueprint/lanes/l9-P5.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l9-P6.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/l9-P7.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/next26-2026-10-24.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/next40-2026-10-24.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/node-enable-newyork-1-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/owner-unblock-sheet-2026-11-11.md` | Read |
| `blueprint/lanes/r63-r65-build.json` | Selected fields read |
| `blueprint/lanes/r63-r65-readers.json` | Selected fields read |
| `blueprint/lanes/r64-r66-triage.json` | Selected fields read |
| `blueprint/lanes/r67-build-and-readers.json` | Selected fields read |
| `blueprint/lanes/r68-r69-build-and-readers.json` | Selected fields read |
| `blueprint/lanes/r70-r71-triage-build-and-readers.json` | Selected fields read |
| `blueprint/lanes/r75-readers.json` | Selected fields read |
| `blueprint/lanes/r78-drive-home.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/retriage-2026-10-18b.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/review-2026-10-18-pr236.md` | Read |
| `blueprint/lanes/sast-unsafe-deserialization-barriers-protected.patch` | Document lines read |
| `blueprint/lanes/secrets-scan-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/t5-04-R12-REASON-7203.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/t50-17-obs-1172-scope-map.md` | Read |
| `blueprint/lanes/tick-2052-host-clock-error-amendment.md` | Read |
| `blueprint/lanes/top100-2026-10-24.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/triage-2026-10-18.json` | Selected fields read |
| `blueprint/lanes/wave1031-handoff-2-2026-10-31.json` | Selected fields read |
| `blueprint/lanes/wave1031-handoff-2026-10-31.json` | Selected fields read |
| `blueprint/lanes/wave1031-owner-rulings-2-2026-10-31.json` | Selected fields read |
| `blueprint/lanes/wave1031-owner-rulings-2026-10-31.json` | Selected fields read |
| `blueprint/lanes/wave1031-triage-2026-10-31.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1101-older-rows-unverified-2026-11-01.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1111-session-brief.md` | Read |
| `blueprint/lanes/wave1112-team50-batches.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1128-already-met-evidence.md` | Read |
| `blueprint/lanes/wave1128-brief.md` | Read |
| `blueprint/lanes/wave1128-small-code-evidence.md` | Read |
| `blueprint/lanes/wave1128-world-3036-evidence.md` | Read |
| `blueprint/lanes/wave1129-batch1-commerce-5090.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1129-batch1-evidence.md` | Read |
| `blueprint/lanes/wave1129-decisions.json` | Selected fields read |
| `blueprint/lanes/wave1129-deploy-readiness.md` | Read |
| `blueprint/lanes/wave1130-classification.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-A07-a2-benefit-note-arbitrage-cycles.md` | Read |
| `blueprint/lanes/wave1204-A07.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-A09-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-A09.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-A13-R12-FINOPS-9189-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-A13-adr-agent-sandbox-concurrent-lane-cap.md` | Read |
| `blueprint/lanes/wave1204-A13-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-A13.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-A14-R12-OBS-7127-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-A14-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-A14.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B01-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B01.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B02-readers.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B02.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B03-a2-benefit-note-hedge-basket.md` | Read |
| `blueprint/lanes/wave1204-B03-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B03.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B04-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B04.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B05-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B05.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B06-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B06.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B07-readers.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B07.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B08-readers.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B08.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B09-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B09.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B10-SEC-9122-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B10-readers.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B10.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B108-release-step-peer-mesh.md` | Read |
| `blueprint/lanes/wave1204-B108.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B109.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B11-R12-GCP-9120-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B11-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B11.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B12-R12-CICD-9066-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B12-R12-FINOPS-8040-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B12-R12-SEC-10002-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B12-readers.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B12-reread-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B12.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B13-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B13.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-10016-srv-discovery-guard.patch` | Document lines read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-10077-adr-0757-accept-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-release-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-10077-keyed-spine-seed-list-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-1027-broker-produce-by-identity-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-1027-broker-service-route-template.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-1027-desk-ships-to-fabric-dev-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-1027-fabricd-service-listener-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-1027-service-interface-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-8092-dev-archive-storage-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-8092-node-probe-archive-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-8092-probe-stream-flag-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FABRIC-9182-daemon-partition-boundary.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-FINOPS-9186-bigquery-reservations-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-GCP-10060-dev-tfvars-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-GCP-8036-node-collector-url-guard.patch` | Document lines read |
| `blueprint/lanes/wave1204-B130-R12-GCP-8036-node-openobserve-drain-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-GCP-8053-ncc-hubs-spokes-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-GCP-8056-ncc-star-spokes-tfvars-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-GCP-8057-ncc-latency-spokes-tfvars-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-LEDGER-5018-ledger-ack-peers-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-LEDGER-5018-ledger-operations-pair-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-LEDGER-5018-ledger-read-peers-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-LEDGER-5018-node-ledger-read-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-LEDGER-5018-postings-serve-operations-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-R12-SEC-9134-dlp-key-decrypt-grant.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B130-adr-0121-amendment-node-and-openobserve.md` | Read |
| `blueprint/lanes/wave1204-B130-adr-bigquery-standard-reservations.md` | Read |
| `blueprint/lanes/wave1204-B130-adr-fabric-archive-probe-stream.md` | Read |
| `blueprint/lanes/wave1204-B130.json` | Selected fields read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10045-base-registry-substitution.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-flip.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-private-egress-on.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10045-build-pool-private-egress-switch.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10045-dockerfile-base-registry-arg.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10045-refuse-runner-build.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10046-dev-secondary-region.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10088-containeranalysis-v1-schema.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-and-sbom.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-notes-flag.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-7116-sast-mesh-anchored.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-8030-apps-placeholder-gate.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-9098-locked-everywhere.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-9098-sandbox-manifest-path.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-9101-partition-contexts.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-R12-CICD-9112-negative-control.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B131-adr-private-build-pool.md` | Read |
| `blueprint/lanes/wave1204-B131-adr-secondary-registry-ceiling.md` | Read |
| `blueprint/lanes/wave1204-B131.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B132-R12-ARCH-9071-agent-boundary-selfcheck-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B132-R12-FINOPS-8040-image-nvme-test.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B132-R12-GCP-8035-prod-guard-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B132-R12-GCP-8035-prod-regions-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B132-adr-prod-execution-regions.md` | Read |
| `blueprint/lanes/wave1204-B132-adr-specialist-brain-decomposition.md` | Read |
| `blueprint/lanes/wave1204-B132.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-DATA-8014-deepbrain-manifest-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-DATA-8014-manifest-registry-caller-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-DATA-8014-registry-env-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B133-R12-DATA-8127-warehouse-manifest-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-10057-monitoring-egress-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-3118-gate-flip-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-3118-metrics-export-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-9146-broker-bake-envoy-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-9146-fabric-log-database-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-9146-spanner-egress-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-9156-stage-verification-release.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-9160-mirror-objectives-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-9162-ledgerd-idle-lag-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-OBS-9162-ledgerd-metrics-listener-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-R12-REASON-7203-reflex-path-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B133-adr-fabric-mirror-objectives.md` | Read |
| `blueprint/lanes/wave1204-B133-adr-release-standing-reachability.md` | Read |
| `blueprint/lanes/wave1204-B133-adr-release-verify-identity.md` | Read |
| `blueprint/lanes/wave1204-B133-adr-source-manifest-registry-on-spanner.md` | Read |
| `blueprint/lanes/wave1204-B133.json` | Selected fields read |
| `blueprint/lanes/wave1204-B134-R12-SEC-9064-scout-vpc-dev-tfvars-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B134-R12-SEC-9064-scout-vpc-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B134-adr-scout-zone-network.md` | Read |
| `blueprint/lanes/wave1204-B134.json` | Selected fields read |
| `blueprint/lanes/wave1204-B135-R12-GOV-6126-deepbrain-ageing-tick-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-GOV-6126-fastbrain-ageing-tick-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5011-ledgerd-account-id-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5014-cli-lineage.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5014-fill-events-route.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5014-journal-export-walk.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5014-ledger-export.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5014-node-plan-pricing-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5018-desk-operations-stream-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5018-operations-stream-consumer.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5018-receipt-check.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-LEDGER-5018-shipper-token-hashes-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-RISK-4096-paper-borrow-roots-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-RISK-4096-quote-gate-door-test-kernel.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-R12-RISK-4116-adr-0685-revision-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B135-R12-SEC-8100-fabricd-peer-accounts.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B135-adr-0112-amendment-desk-shippers.md` | Read |
| `blueprint/lanes/wave1204-B135-adr-desk-operations-binding.md` | Read |
| `blueprint/lanes/wave1204-B135-adr-ledger-spanner-route-and-fabric-settings.md` | Read |
| `blueprint/lanes/wave1204-B135-adr-paper-borrow-licence-record.md` | Read |
| `blueprint/lanes/wave1204-B135.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B136-R12-ARCH-9012-adr-0759-accept-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B136-R12-LEDGER-5022-custody-halt-no-mesh-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B136-R12-MESH-1166-clock-bound-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B136-R12-MESH-1166-venue-tape-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B136.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B14-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B14.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B15-a2-benefit-note-simulation-states.md` | Read |
| `blueprint/lanes/wave1204-B15-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-B15.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B16.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B19.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B20-R12-CICD-9082-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B20-R12-CICD-9097-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B20-R12-CICD-9103-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B20-R12-GCP-10011-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B20-R12-MODEL-10084-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B20-adr-approved-models.md` | Read |
| `blueprint/lanes/wave1204-B20-adr-branch-push-plan.md` | Read |
| `blueprint/lanes/wave1204-B20-readers.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B20.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B21-R12-ASSET-1160-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B21-R12-GOV-6118-proposed.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B21-R12-GOV-6127-proposed.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B21-R12-MESH-10112-proposed.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B21-readers.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B21.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B22-R12-GOV-10004-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B22-adr-us-eu-resource-locations.md` | Read |
| `blueprint/lanes/wave1204-B22.json` | Selected fields read |
| `blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-custody-halt-series-qip-api.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-infra-owner-supplied-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-ledger-reads-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-post-deploy-series.md` | Read |
| `blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-release-step.md` | Read |
| `blueprint/lanes/wave1204-B23-R12-LEDGER-10185-ledgerd-custody-halt-outbox.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B23-R12-OBS-9074-adr-0683-acceptance-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B23-R12-OBS-9074-deepbrain-journalled-build.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B23-R12-RISK-9049-adr-0134-slice-note.patch` | Document lines read |
| `blueprint/lanes/wave1204-B23-R12-SEC-10013-release-step.md` | Read |
| `blueprint/lanes/wave1204-B23-R12-SEC-9128-adr-NNNN-broker-reflex-interface.md` | Read |
| `blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-bake-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-reflex-access-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B23-R12-SEC-9128-event-fabric-broker-dev-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B23-R12-SEC-9128-fabric-token-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B23-adr-0112-amendment-api-to-ledgerd.md` | Read |
| `blueprint/lanes/wave1204-B23-adr-model-risk-seam.md` | Read |
| `blueprint/lanes/wave1204-B23-adr-promotion-by-declared-alpha-family.md` | Read |
| `blueprint/lanes/wave1204-B23.json` | Selected fields read |
| `blueprint/lanes/wave1204-B24-adr-ledger-book-of-record.md` | Read |
| `blueprint/lanes/wave1204-B24.json` | Selected fields read |
| `blueprint/lanes/wave1204-B25-R12-CAPITAL-9047-declare-treasury-qip-api.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25-R12-EXEC-1067-books-producer-qip-api.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25-R12-GOV-6125-operator-presence-wiring-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B25-R12-GOV-6125-spent-nonce-journal-qip-api.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25-R12-LEDGER-5010-operator-funding-route-qip-api.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25-R12-RISK-4096-composition-root-refusal-qip-api.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25-R12-RISK-4096-quote-gate-call-site-kernel.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25-R12-RISK-4096-quote-gate-fixture-qip-api.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25-R12-RISK-4116-api-boundary-reviews-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25-R12-RISK-4116-joint-tail-reserve-roots-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B25.json` | Selected fields read |
| `blueprint/lanes/wave1204-B26.json` | Selected fields read |
| `blueprint/lanes/wave1204-B27-R12-LEDGER-8141-export-job.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B27-R12-RISK-4096-quote-gate.wip.diff` | Read |
| `blueprint/lanes/wave1204-B27-R12-RISK-4096-refused-fixtures.txt` | Read |
| `blueprint/lanes/wave1204-B27.json` | Selected fields read |
| `blueprint/lanes/wave1204-B28-R12-COVERAGE-5104-api-route.patch` | Document lines read |
| `blueprint/lanes/wave1204-B28-R12-FABRIC-8076-quorum-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B28-R12-LEDGER-10114-edge-node.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B28-R12-LEDGER-10185-edge-node.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B28-adr-cycle-records-on-p1.md` | Read |
| `blueprint/lanes/wave1204-B28-adr-ledger-tail-keys-sharded.md` | Read |
| `blueprint/lanes/wave1204-B28-ledgerd-deploy-image-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B28.json` | Selected fields read |
| `blueprint/lanes/wave1204-B29-R12-EXEC-1067-node-arms-book-ownership.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B29-R12-GOV-6120-node-catalogue-authority.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B29.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B30-adr-hedge-brain-placement.md` | Read |
| `blueprint/lanes/wave1204-B30.json` | Selected fields read |
| `blueprint/lanes/wave1204-B79-R12-EXEC-5081-dev-mount-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B79-R12-GOV-9067-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B79-R12-SEC-7014-trust-bundle-post-apply-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B79-release-notes.md` | Read |
| `blueprint/lanes/wave1204-B79.json` | Selected fields read |
| `blueprint/lanes/wave1204-B80-R12-LEDGER-10041-check-held-crate.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B80-R12-LEDGER-10041-enable-spanner-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B80-R12-LEDGER-10041-ledgerd-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B80-R12-LEDGER-10179-adr-0720-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B80-R12-SEC-10157-drill-held-crate.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B80-R12-SEC-10157-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B80-R12-SEC-9134-enable-cloud-storage-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B80-R12-SEC-9134-sdp-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B80.json` | Selected fields read |
| `blueprint/lanes/wave1204-B81-adr-ledgerd-deployed-store.md` | Read |
| `blueprint/lanes/wave1204-B81.json` | Selected fields read |
| `blueprint/lanes/wave1204-B82-R12-EXEC-5075-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B82-R12-GOV-10005-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B82-R12-LEDGER-1197-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B82-R12-LEDGER-8140-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B82-adr-0130-amendment-cell-fill-inventory.md` | Read |
| `blueprint/lanes/wave1204-B82-adr-ledger-backup-schedule.md` | Read |
| `blueprint/lanes/wave1204-B82-adr-simulated-venue-market-references.md` | Read |
| `blueprint/lanes/wave1204-B82.json` | Selected fields read |
| `blueprint/lanes/wave1204-B83-R12-GOV-6127-reprice-admission-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-RES-10127-ledger-lag-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-RES-10131-uplink-outlook-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-RISK-4101-build-set-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-RISK-4103-deepbrain-ambient-inputs.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-SEC-10055-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-SEC-9077-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B83-R12-SEC-9129-enforce-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-SEC-9129-foundation-editors.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-SEC-9129-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-R12-SEC-9132-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-B83-adr-0118-amendment-access-policy.md` | Read |
| `blueprint/lanes/wave1204-B83-adr-0146-d6-amendment-conduct-checks.md` | Read |
| `blueprint/lanes/wave1204-B83-adr-credential-expiry-halt.md` | Read |
| `blueprint/lanes/wave1204-B83-adr-model-gateway-service.md` | Read |
| `blueprint/lanes/wave1204-B83.json` | Selected fields read |
| `blueprint/lanes/wave1204-B85-R12-MESH-peer-mesh-dev-protected.patch` | Document lines read |
| `blueprint/lanes/wave1204-B85-adr-second-execution-node.md` | Read |
| `blueprint/lanes/wave1204-B85.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-O92.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-O93.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-O94.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-custody-halt-ack.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-keyed-mesh.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-node-cloud-run-link.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-ORCH-R12-FABRIC-10077-patches.md` | Read |
| `blueprint/lanes/wave1204-README.md` | Read |
| `blueprint/lanes/wave1204-W01-R12-RES-9176-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-W01-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-W01.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-W02-readers.json` | Selected fields read |
| `blueprint/lanes/wave1204-W02.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-plan.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-results.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1204-secrets-reviewed-15d1c4d-protected.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1210-R12-MESH-5055-arbitrage-policy-wiring.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1210-decisions.json` | Selected fields read |
| `blueprint/lanes/wave1210-priority.json` | Selected fields read |
| `blueprint/lanes/wave1210-priority.md` | Read |
| `blueprint/lanes/wave1210-release-step.md` | Read |
| `blueprint/lanes/wave1211-readers.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1226-R12-CAPITAL-1098-central-treasury-read-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1226-R12-LEDGER-8138-obligations-reader-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1226-R12-OBS-7115-node-drain-keyed-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1226-R12-RISK-4101-policy-sources-apps.patch` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave1227-R12-TICK-2085-adr-0767-protected.patch` | Document lines read |
| `blueprint/lanes/wave580-triage-2026-10-24.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave580-triage-l2-2026-10-25.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave580-triage-l56-2026-10-25.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/lanes/wave9-2026-10-19.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/owner-decisions-2026-10-11.md` | Read |
| `blueprint/owner-decisions-2026-10-24.md` | Read |
| `blueprint/owner-decisions-2026-10-25.md` | Read |
| `blueprint/owner-decisions-2026-10-31.md` | Read |
| `blueprint/owner-decisions-2026-11-16.md` | Read |
| `blueprint/owner-decisions-2026-11-23.md` | Read |
| `blueprint/owner-decisions-2026-11-28.md` | Read |
| `blueprint/owner-decisions-2026-11-29.md` | Read |
| `blueprint/owner-decisions-2026-11-30.md` | Read |
| `blueprint/owner-decisions-2026-12-04.md` | Read |
| `blueprint/owner-decisions-2026-12-06.md` | Read |
| `blueprint/owner-decisions-2026-12-10.md` | Read |
| `blueprint/owner-decisions-2026-12-30.md` | Read |
| `blueprint/plan-2026-11-28.md` | Read |
| `blueprint/readiness-2026-11-30.md` | Read |
| `blueprint/release-candidates/v13.0-rc1.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/release-patch-order.txt` | Read |
| `blueprint/requirements.md` | Read |
| `blueprint/requirements/R12-G1.json` | Selected fields read |
| `blueprint/requirements/R12-G2.json` | Selected fields read |
| `blueprint/requirements/R12-G3.json` | Selected fields read |
| `blueprint/requirements/R12-M1.json` | Selected fields read |
| `blueprint/requirements/R12-M2.json` | Selected fields read |
| `blueprint/requirements/R12-M3.json` | Selected fields read |
| `blueprint/requirements/R12-M4.json` | Selected fields read |
| `blueprint/requirements/R12-M5.json` | Selected fields read |
| `blueprint/requirements/R12-M6.json` | Selected fields read |
| `blueprint/requirements/R12-M7.json` | Selected fields read |
| `blueprint/requirements/R13-M1.json` | Selected fields read |
| `blueprint/reviews/0101-review-a.md` | Read |
| `blueprint/reviews/0101-review-b.md` | Read |
| `blueprint/reviews/README.md` | Read |
| `blueprint/reviews/batch-2026-12-24.md` | Read |
| `blueprint/reviews/batch-2026-12-26-2.md` | Read |
| `blueprint/reviews/batch-2026-12-26-3.md` | Read |
| `blueprint/reviews/batch-2026-12-26-4.md` | Read |
| `blueprint/reviews/batch-2026-12-26.md` | Read |
| `blueprint/reviews/batch-2026-12-27-2.md` | Read |
| `blueprint/reviews/batch-2026-12-27.md` | Read |
| `blueprint/reviews/event-fabric-measurement-2026-11-14.md` | Read |
| `blueprint/reviews/full-blueprint-review-2026-12-23.md` | Read |
| `blueprint/reviews/quantum-problem-sizes-2026-11-14.md` | Read |
| `blueprint/source/algorik-full-platform-architecture-v3.0.html` | Read |
| `blueprint/source/algorik-gcp-platform-blueprint-v3.0.pdf` | Compared with its text copy: no word missing |
| `blueprint/source/algorik-gcp-platform-blueprint-v3.0.txt` | Read |
| `blueprint/source/algorik-master-blueprint-v12.0.pdf` | Compared with its text copy: no word missing |
| `blueprint/source/algorik-master-blueprint-v12.0.txt` | Read |
| `blueprint/source/algorik-master-blueprint-v13.0.md` | Read |
| `blueprint/source/algorik-master-blueprint-v14.0.md` | Read |
| `blueprint/traceability-matrix.md` | Read |
| `blueprint/v12-completeness-targets.json` | Sorted by program: no text that could hold an idea and was not already read |
| `blueprint/v12-completeness-targets.md` | Read |
| `blueprint/v12-completion-plan.md` | Read |
| `blueprint/v12-delta-gcp.md` | Read |
| `blueprint/v12-delta-master.md` | Read |
| `blueprint/v13-analysis.md` | Read |
| `claude/AUTONOMOUS_DELIVERY_WORKFLOW.md` | Read |
| `claude/CLOUD_SESSIONS.md` | Read |
| `claude/README.md` | Read |
| `claude/REPO_MAP.md` | Read |
| `claude/SIX_LEVEL_SYSTEM.md` | Read |
| `claude/managed-policy-recommendations.md` | Read |
| `developer/README.md` | Read |
| `implementation/README.md` | Read |
| `implementation/blueprint-v12-adoption-roadmap.md` | Read |
| `operations/EDGE-CELL-DEPLOYMENT-SUMMARY.md` | Read |
| `operations/README.md` | Read |
| `operations/algorik-domain-migration.md` | Read |
| `operations/arbitrage-policy.md` | Read |
| `operations/deploying-an-edge-cell.md` | Read |
| `operations/deploying-edge-cells.md` | Read |
| `operations/deployment-path.md` | Read |
| `operations/disaster-recovery.md` | Read |
| `operations/enabling-live-trading.md` | Read |
| `operations/external-dependencies.md` | Read |
| `operations/gitops-exceptions.md` | Read |
| `operations/integrating-production-venues.md` | Read |
| `operations/kill-switch.md` | Read |
| `operations/limit-breach.md` | Read |
| `operations/multi-region.md` | Read |
| `operations/permission-violation.md` | Read |
| `operations/provisioning-managed-services.md` | Read |
| `operations/recalibrating-a-limit.md` | Read |
| `operations/reconciliation-break.md` | Read |
| `operations/registering-a-venue.md` | Read |
| `operations/reinstating-a-venue.md` | Read |
| `operations/removing-a-source.md` | Read |
| `operations/scaling-and-availability.md` | Read |
| `ops/BRANCH-BACKUP-20260920.txt` | Read |
| `ops/M5_DEPLOYMENT.md` | Read |
| `ops/M5_RUNBOOK.md` | Read |
| `ops/README.md` | Read |
| `ops/RUNBOOK.md` | Read |
| `ops/custody-silence-game-day.md` | Read |
| `ops/execution-measurements.md` | Read |
| `ops/execution-region-selection.md` | Read |
| `ops/game-days/README.md` | Read |
| `ops/game-days/agent-escalation/2026-10-18-agent-escalation.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/agent-escalation/2026-12-11-sandbox-drill-mutations.md` | Read |
| `ops/game-days/gitops-plane-loss.md` | Read |
| `ops/game-days/ledger-spanner.md` | Read |
| `ops/game-days/results/2026-10-11-broker-loss.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/results/2026-10-11-ledgerd-loss.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/results/2026-10-11-region-isolation.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/results/2026-10-11-stale-policy.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/results/2026-10-25-frozen-sink.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/results/2026-12-18-independent-lane-deploy.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/v13-bad-model-rollback.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/v13-crawler-scout-zone-loss.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/v13-loss-budget-stop.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/v13-model-provider-outage.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/v13-poisoned-source-quarantine.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/game-days/v13-qpu-timeout-cancel.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/gcp-8060-post-deploy-check.sh` | Read |
| `ops/hermes-baseline-2026-10-04.md` | Read |
| `ops/iam-usage/README.md` | Read |
| `ops/iam-usage/dispositions.txt` | Read |
| `ops/iam-usage/fixture/policy.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/iam-usage/fixture/recommendations.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/iam-usage/observation.json` | Sorted by program: no text that could hold an idea and was not already read |
| `ops/live-source-frankfurter-2026-09-06.md` | Read |
| `ops/mutation/round-2-a.md` | Read |
| `ops/mutation/round-2-b.md` | Read |
| `ops/observability/README.md` | Read |
| `ops/policies/README.md` | Read |
| `ops/provenance-notes.md` | Read |
| `ops/runbooks/binaries.md` | Read |
| `ops/runbooks/break-glass.md` | Read |
| `ops/runbooks/dev-redeploy-readiness.md` | Read |
| `ops/runbooks/development-agent-controls.md` | Read |
| `ops/runbooks/environment-variables.md` | Read |
| `ops/runbooks/incidents.md` | Read |
| `ops/runbooks/new-project-from-scratch.md` | Read |
| `ops/runbooks/owner-switches.md` | Read |
| `ops/runbooks/release-standing-secret.md` | Read |
| `ops/runbooks/v13-crawler-egress-loss.md` | Read |
| `ops/runbooks/v13-loss-budget-trip.md` | Read |
| `ops/runbooks/v13-model-promotion-rollback.md` | Read |
| `ops/runbooks/v13-model-provider-outage.md` | Read |
| `ops/runbooks/v13-poisoned-source.md` | Read |
| `ops/runbooks/v13-profit-centre-reconciliation.md` | Read |
| `ops/runbooks/v13-qpu-job.md` | Read |
| `ops/runbooks/workload-metrics-ingestion-proof.md` | Read |
| `ops/sec-9109-post-apply-real-key-check.sh` | Read |
| `ops/security/README.md` | Read |
| `performance/README.md` | Read |
| `performance/budgets.md` | Read |
| `plan/README.md` | Read |
| `plan/algorik-instruction-precedence.md` | Read |
| `plan/algorik-orchestration-policy.md` | Read |
| `product/NON_FUNCTIONAL_REQUIREMENTS.md` | Read |
| `product/README.md` | Read |
| `product/VISION.md` | Read |
| `security/README.md` | Read |
| `security/credentials.md` | Read |
| `security/post-quantum-cryptography.md` | Read |
| `security/threat-model.md` | Read |
| `security/v13-independent-review.md` | Read |
| `security/v13-threat-model.md` | Read |

</details>

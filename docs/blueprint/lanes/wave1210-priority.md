# Wave 1210: every open BUILD row, in the order it will be built

Owner, 2026-12-10: "I need this work fully complete can you prioritize each item tell me how much you can get done." This file is that order. `wave1210-priority.json` beside it is the machine-readable copy, and the lanes launch from it.

## How the order was set

Tiers follow the mandatory concerns in `.claude/rules/10-product-direction.md`: capital protection, risk controls and the paper-trading boundary first; then auditability and replay; then observability and delivery; then data and intelligence. Within a tier, rows that already carry recorded work go first, because they are nearest to closing; then smaller rows; then rows grouped by crate, so lanes running together edit different crates.

Effort is in points: S=1, M=2, L=4, XL=8. A lane holds at most 16 points, which is what lane B21 ran in one sitting. From 2026-12-04 to 2026-12-10 the wave attempted about 280 points against one weekly usage allowance.

## Tiers

| Tier | Concern | Rows | Lanes | Points |
|---|---|---|---|---|
| 1 | Capital protection, risk and the paper boundary (RISK, CAPITAL, EXEC, LEDGER, SEC, GOV) | 95 | 15 | 215 |
| 2 | Auditability, replay and the regional cell (FABRIC, EVENT, EVID, CONTRACT, RES, MESH, REFLEX) | 186 | 30 | 460 |
| 3 | Observability, delivery and coverage (OBS, CICD, COVERAGE, FINOPS, ARCH) | 112 | 19 | 270 |
| 4 | Data, models and intelligence (TICK, DATA, MODEL, WORLD, EXPAND, AMBIENT, REASON, QUANT, AGENCY, ASSET, COMMERCE) | 275 | 44 | 636 |

## What this order does not cover

Owner decision 33 (2026-12-10) answered every question the OWNER rows waited on and moved 357 more rows to BUILD; they are in lanes B79 onward, tiered the same way, and lanes holding a release or complete candidate run first in their tier because those rows are nearest to ready to release. Rows with no recorded size are sized M, and rows naming no crate are grouped as `docs-or-infra` until the lane reads them. No row waits on the owner now. What no build lane can close: 95 EXTERNAL rows (an outside party, a sourced figure or a running deployment) and 153 NOT-CLOSABLE rows (paper trading, an eased control, or the owner's own standing refusals). The 2 DEPLOY-READY rows wait only on the deployment. A BUILD row whose last clause turns out to need one of those is recorded STILL-PARTIAL with that clause named and moves to the matching class, as the wave1204 closure rule already does.

## Lanes

| Lane | Tier | Points | Crates | Rows |
|---|---|---|---|---|
| B79 | 1 | 15 | docs-or-infra, infra, qip-acceptance, qip-transport | R12-SEC-10053, R12-SEC-10002, R12-SEC-10050, R12-SEC-7014, R12-SEC-9068, R12-SEC-9122, R12-SEC-9127, R12-SEC-9137, R12-SEC-9109, R12-CAPITAL-1020, R12-CAPITAL-1099, R12-GOV-9067 |
| B80 | 1 | 16 | docs-or-infra | R12-GOV-9075, R12-LEDGER-10041, R12-LEDGER-10163, R12-LEDGER-10179, R12-LEDGER-8132, R12-LEDGER-8137, R12-SEC-10157, R12-SEC-9134 |
| B81 | 1 | 15 | docs-or-infra, qip-api, qip-contracts, qip-ledgerd | R12-LEDGER-5011, R12-LEDGER-5013, R12-LEDGER-5018, R12-SEC-10055, R12-CAPITAL-4087, R12-CAPITAL-1100, R12-CAPITAL-10097, R12-CAPITAL-10122, R12-CAPITAL-10174 |
| B22 | 1 | 14 | qip-acceptance, qip-risk | R12-SEC-10013, R12-GOV-10004, R12-RISK-3022, R12-SEC-10201, R12-SEC-9131, R12-SEC-9064, R12-RISK-4095 |
| B23 | 1 | 15 | qip-ai, qip-api, qip-risk, qip-tls | R12-RISK-9049, R12-SEC-9128, R12-RISK-4094, R12-RISK-4099, R12-CAPITAL-4086, R12-GOV-6116 |
| B24 | 1 | 16 | qip-api | R12-GOV-6125, R12-LEDGER-8139, R12-CAPITAL-4079, R12-CAPITAL-4088, R12-LEDGER-5004 |
| B25 | 1 | 16 | qip-api | R12-LEDGER-5010, R12-RISK-4112, R12-RISK-4114, R12-RISK-4115 |
| B26 | 1 | 16 | qip-brokers, qip-events, qip-execution-engine, qip-fabricd, qip-investment-agents | R12-EXEC-5071, R12-CAPITAL-5067, R12-EXEC-5080, R12-GOV-6126, R12-SEC-10031, R12-SEC-10054, R12-CAPITAL-3020 |
| B27 | 1 | 14 | qip-kernel, qip-ledgerd | R12-RISK-4096, R12-RISK-4116, R12-RISK-4121, R12-LEDGER-5006, R12-LEDGER-5022, R12-LEDGER-8138, R12-LEDGER-8141 |
| B28 | 1 | 14 | qip-capital, qip-ledgerd, qip-market-ingestion | R12-LEDGER-10114, R12-LEDGER-10185, R12-SEC-9065, R12-CAPITAL-4085 |
| B29 | 1 | 16 | qip-capital, qip-contracts, qip-edge, qip-edge-node | R12-CAPITAL-9047, R12-LEDGER-5014, R12-EXEC-1067, R12-GOV-6120 |
| B30 | 1 | 4 | qip-survival | R12-CAPITAL-7204 |
| B82 | 1 | 16 | docs-or-infra | R12-CAPITAL-1098, R12-EXEC-1169, R12-EXEC-5075, R12-EXEC-5081, R12-GOV-10005, R12-LEDGER-1197, R12-LEDGER-8007, R12-LEDGER-8140 |
| B83 | 1 | 16 | docs-or-infra, infra, qip-edge | R12-RISK-4097, R12-RISK-4101, R12-RISK-4103, R12-SEC-9077, R12-SEC-9129, R12-SEC-9132, R12-SEC-9078, R12-GOV-6127 |
| B84 | 1 | 12 | docs-or-infra, qip-edge-node, qip-fabricd, qip-ledgerd | R12-GOV-6118, R12-RISK-5044, R12-SEC-8100, R12-LEDGER-7009, R12-CAPITAL-4090 |
| B85 | 2 | 16 | docs-or-infra | R12-FABRIC-10077, R12-FABRIC-7136, R12-FABRIC-8004, R12-FABRIC-8076, R12-FABRIC-8092, R12-MESH-1018, R12-MESH-1072, R12-MESH-1074 |
| B86 | 2 | 16 | docs-or-infra | R12-MESH-1075, R12-MESH-1166, R12-MESH-1190, R12-MESH-5052, R12-MESH-5065, R12-MESH-5069, R12-REFLEX-1196, R12-REFLEX-5047 |
| B87 | 2 | 16 | docs-or-infra | R12-REFLEX-9117, R12-REFLEX-9180, R12-RES-10148, R12-RES-10152, R12-RES-7095, R12-RES-9168, R12-FABRIC-10145 |
| B88 | 2 | 16 | docs-or-infra, qip-contracts, qip-edge-node, qip-streaming | R12-FABRIC-7035, R12-FABRIC-7054, R12-FABRIC-8099, R12-CONTRACT-7063, R12-FABRIC-10016, R12-FABRIC-10156, R12-CONTRACT-7066, R12-CONTRACT-7068 |
| B31 | 2 | 16 | qip-acceptance, qip-cli, qip-edge-node, qip-observability | R12-REFLEX-8064, R12-RES-9176, R12-REFLEX-1186, R12-FABRIC-8109, R12-FABRIC-7042, R12-FABRIC-8102, R12-RES-9173, R12-CONTRACT-7073 |
| B32 | 2 | 16 | qip-edge-node | R12-MESH-1010, R12-RES-8026, R12-MESH-7143, R12-REFLEX-1007, R12-REFLEX-10205, R12-REFLEX-7137, R12-REFLEX-8066, R12-REFLEX-9114 |
| B33 | 2 | 14 | qip-edge-node | R12-RES-7113, R12-REFLEX-1188, R12-REFLEX-5041, R12-REFLEX-8069 |
| B34 | 2 | 16 | qip-edge-node, qip-fastbrain, qip-peer, qip-streaming | R12-RES-9166, R12-RES-9167, R12-CONTRACT-6110, R12-MESH-10112, R12-FABRIC-7038 |
| B35 | 2 | 14 | qip-api, qip-streaming | R12-FABRIC-10177, R12-FABRIC-8098, R12-CONTRACT-7074, R12-CONTRACT-7062, R12-MESH-1071 |
| B36 | 2 | 16 | qip-api, qip-contracts, qip-deepbrain | R12-RES-7104, R12-FABRIC-7060, R12-RES-7107, R12-MESH-5059, R12-CONTRACT-6113, R12-EVID-8108 |
| B37 | 2 | 16 | qip-deepbrain, qip-edge, qip-events | R12-CONTRACT-7064, R12-EVENT-1170, R12-REFLEX-5040, R12-RES-10127, R12-FABRIC-1027 |
| B38 | 2 | 16 | qip-fabricd | R12-EVID-7010, R12-FABRIC-10062, R12-FABRIC-7034, R12-FABRIC-7045, R12-FABRIC-7057, R12-FABRIC-7142, R12-FABRIC-8089, R12-FABRIC-8101 |
| B39 | 2 | 16 | qip-fabricd | R12-REFLEX-5031, R12-REFLEX-8067, R12-RES-10125, R12-RES-10153, R12-FABRIC-7211, R12-FABRIC-8078 |
| B40 | 2 | 16 | qip-fabricd, qip-kernel | R12-REFLEX-10162, R12-RES-10131, R12-MESH-5068, R12-RES-10155, R12-CONTRACT-7070 |
| B41 | 2 | 16 | qip-kernel, qip-ledgerd, qip-orderbook, qip-reasoning-engine, qip-storage | R12-RES-7097, R12-RES-7106, R12-CONTRACT-7069, R12-REFLEX-5038, R12-EVID-2035, R12-FABRIC-7040 |
| B42 | 2 | 14 | qip-arbitrage, qip-feature-dag, qip-storage, qip-world-model | R12-RES-9170, R12-EVID-3081, R12-MESH-10110, R12-MESH-7141 |
| B43 | 2 | 8 | qip-investment-agents, qip-mesh | R12-EVENT-3015, R12-FABRIC-8022 |
| B89 | 2 | 16 | docs-or-infra | R12-CONTRACT-7072, R12-CONTRACT-7089, R12-EVENT-5083, R12-EVENT-5084, R12-EVENT-5085, R12-EVENT-5086, R12-EVENT-5087, R12-EVENT-5088 |
| B90 | 2 | 16 | docs-or-infra | R12-EVENT-5089, R12-EVID-10106, R12-EVID-10107, R12-EVID-1038, R12-EVID-1107, R12-EVID-1108, R12-EVID-1109, R12-EVID-1111 |
| B91 | 2 | 16 | docs-or-infra | R12-EVID-1112, R12-EVID-1154, R12-EVID-1200, R12-EVID-2030, R12-EVID-2031, R12-EVID-2032, R12-EVID-2033, R12-EVID-2034 |
| B92 | 2 | 16 | docs-or-infra | R12-EVID-2036, R12-EVID-2037, R12-FABRIC-10027, R12-FABRIC-10102, R12-FABRIC-7058, R12-FABRIC-8027, R12-FABRIC-8075, R12-FABRIC-8085 |
| B93 | 2 | 16 | docs-or-infra | R12-FABRIC-8086, R12-FABRIC-8091, R12-FABRIC-8094, R12-MESH-10075, R12-MESH-10166, R12-MESH-1073, R12-MESH-1167, R12-MESH-5055 |
| B94 | 2 | 16 | docs-or-infra | R12-MESH-5057, R12-MESH-5062, R12-MESH-8003, R12-REFLEX-10024, R12-REFLEX-6012, R12-REFLEX-7003, R12-REFLEX-7061, R12-REFLEX-8063 |
| B95 | 2 | 16 | docs-or-infra | R12-REFLEX-8065, R12-RES-10119, R12-RES-10130, R12-RES-10151, R12-RES-10154, R12-RES-10158, R12-RES-7112, R12-RES-8038 |
| B96 | 2 | 16 | docs-or-infra, qip-api | R12-RES-8103, R12-RES-9169, R12-RES-9171, R12-RES-9174, R12-RES-9177, R12-CONTRACT-7067, R12-MESH-10113, R12-MESH-5042 |
| B97 | 2 | 16 | qip-api, qip-cli, qip-deepbrain, qip-fabricd | R12-MESH-5053, R12-REFLEX-5030, R12-RES-7109, R12-EVID-2038, R12-EVID-1110, R12-RES-9087, R12-CONTRACT-7092, R12-FABRIC-8073 |
| B98 | 2 | 14 | docs-or-infra, qip-transport | R12-FABRIC-8083, R12-FABRIC-7011, R12-FABRIC-7046, R12-FABRIC-8093 |
| B99 | 2 | 12 | docs-or-infra, infra | R12-FABRIC-8096, R12-REFLEX-10085, R12-RES-10186 |
| B100 | 2 | 16 | docs-or-infra | R12-FABRIC-10161, R12-FABRIC-10178 |
| B101 | 2 | 16 | docs-or-infra, qip-fabricd | R12-FABRIC-9182, R12-FABRIC-9118 |
| B102 | 3 | 11 | docs-or-infra, infra, qip-acceptance, qip-deepbrain | R12-CICD-10046, R12-FINOPS-9189, R12-CICD-10088, R12-CICD-10117, R12-CICD-10118, R12-CICD-9066, R12-CICD-9098, R12-COVERAGE-7149, R12-FINOPS-8040, R12-OBS-7115, R12-OBS-9074 |
| B103 | 3 | 15 | docs-or-infra, infra, qip-release-standing | R12-OBS-9156, R12-ARCH-9012, R12-ARCH-9071, R12-CICD-9083, R12-CICD-9095, R12-CICD-9101, R12-COVERAGE-7184, R12-CICD-9082 |
| B104 | 3 | 14 | infra, qip-acceptance, qip-fabricd, qip-ledgerd | R12-CICD-9103, R12-CICD-7119, R12-OBS-9146, R12-OBS-9162, R12-CICD-9108, R12-CICD-9112, R12-FINOPS-10028, R12-FINOPS-10135, R12-FINOPS-10137, R12-OBS-9155 |
| B44 | 3 | 15 | qip-acceptance | R12-CICD-8030, R12-ARCH-10061, R12-CICD-10203, R12-CICD-8031, R12-CICD-9072, R12-CICD-9107, R12-COVERAGE-7168, R12-FINOPS-10138 |
| B45 | 3 | 14 | qip-acceptance | R12-OBS-7018, R12-COVERAGE-7162, R12-COVERAGE-7164, R12-COVERAGE-7174 |
| B46 | 3 | 16 | qip-acceptance | R12-ARCH-7139, R12-COVERAGE-7152 |
| B47 | 3 | 16 | qip-acceptance | R12-COVERAGE-7153, R12-COVERAGE-7182 |
| B48 | 3 | 15 | qip-agency, qip-api, qip-cli, qip-edge-node, qip-fastbrain | R12-CICD-8032, R12-FINOPS-10141, R12-COVERAGE-7193, R12-COVERAGE-7194, R12-OBS-9141, R12-OBS-7123, R12-COVERAGE-7186, R12-CICD-9116 |
| B49 | 3 | 16 | qip-api, qip-fabricd, qip-kernel | R12-CICD-10150, R12-COVERAGE-7150, R12-OBS-8082, R12-OBS-9163, R12-CICD-9115, R12-COVERAGE-5101 |
| B50 | 3 | 16 | qip-kernel, qip-observability | R12-COVERAGE-5106, R12-COVERAGE-5104, R12-COVERAGE-7178, R12-OBS-9161 |
| B51 | 3 | 16 | infra, qip-edge, qip-telemetry-drain, qip-web | R12-OBS-10059, R12-OBS-9143, R12-FINOPS-10134, R12-COVERAGE-7160, R12-OBS-9140 |
| B52 | 3 | 16 | qip-reasoning-engine, qip-twin | R12-COVERAGE-7181, R12-COVERAGE-7179 |
| B105 | 3 | 16 | docs-or-infra, qip-api, qip-observability | R12-OBS-1172, R12-OBS-7127, R12-ARCH-1008, R12-ARCH-1070, R12-ARCH-1191, R12-ARCH-1192, R12-ARCH-8029, R12-CICD-7116, R12-CICD-8008 |
| B106 | 3 | 16 | docs-or-infra | R12-COVERAGE-7151, R12-COVERAGE-7155, R12-COVERAGE-7156, R12-COVERAGE-7157, R12-COVERAGE-7158, R12-COVERAGE-7161, R12-COVERAGE-7169, R12-COVERAGE-7170 |
| B107 | 3 | 16 | docs-or-infra | R12-COVERAGE-7172, R12-COVERAGE-7176, R12-COVERAGE-7192, R12-FINOPS-10139, R12-FINOPS-8041, R12-FINOPS-9186, R12-FINOPS-9188, R12-OBS-10057 |
| B108 | 3 | 16 | docs-or-infra, infra | R12-OBS-3118, R12-OBS-7017, R12-OBS-9152, R12-OBS-9154, R12-OBS-9160, R12-OBS-9164, R12-OBS-9165, R12-CICD-9097 |
| B109 | 3 | 8 | qip-acceptance, qip-fabricd, qip-kernel, qip-ledgerd | R12-CICD-9085, R12-OBS-9148, R12-ARCH-1001, R12-ARCH-7135 |
| B110 | 3 | 14 | docs-or-infra, qip-telemetry-drain | R12-OBS-10089, R12-CICD-10045, R12-CICD-10116, R12-CICD-10160 |
| B111 | 3 | 4 | docs-or-infra | R12-CICD-9076 |
| B112 | 4 | 12 | docs-or-infra, qip-acceptance, qip-cli, qip-deepbrain | R12-REASON-7203, R12-GCP-9086, R12-GCP-9120, R12-DATA-8127, R12-ASSET-4065, R12-DATA-8014, R12-GCP-8035, R12-MODEL-3089 |
| B113 | 4 | 9 | docs-or-infra, infra, qip-acceptance, qip-deployments | R12-MODEL-10084, R12-AMBIENT-3106, R12-DATA-9184, R12-API-8113, R12-DATA-10206, R12-GCP-10060, R12-DATA-7013, R12-GCP-8119 |
| B53 | 4 | 16 | qip-acceptance, unknown | R12-QUANT-4056, R12-TICK-1124, R12-TICK-1125, R12-AMBIENT-7202, R12-QUANT-9042, R12-TICK-1121, R12-TICK-1175, R12-TICK-1176, R12-WORLD-7023 |
| B54 | 4 | 16 | qip-acceptance, qip-api, qip-contracts | R12-WORLD-1016, R12-WORLD-1156, R12-MODEL-4024, R12-MODEL-4020, R12-TICK-2053, R12-WORLD-3082 |
| B55 | 4 | 16 | qip-contracts | R12-DATA-8017, R12-EXPAND-6025, R12-MODEL-7008, R12-WORLD-7197, R12-MODEL-4011, R12-TICK-2080 |
| B56 | 4 | 13 | qip-contracts, qip-edge | R12-AMBIENT-7146, R12-EXPAND-6038, R12-MODEL-7210 |
| B57 | 4 | 16 | qip-edge, qip-kernel | R12-TICK-2062, R12-REASON-3003, R12-TICK-1177, R12-MODEL-3090, R12-COMMERCE-5094, R12-EXPAND-6044, R12-MODEL-10123, R12-MODEL-6002 |
| B58 | 4 | 16 | qip-kernel | R12-MODEL-6004, R12-MODEL-7198, R12-QUANT-4029, R12-REASON-3055, R12-REASON-9032, R12-TICK-1022, R12-TICK-1127, R12-TICK-2077 |
| B59 | 4 | 14 | qip-kernel | R12-WORLD-3043, R12-WORLD-3044, R12-WORLD-3048, R12-AMBIENT-3068, R12-AMBIENT-3110 |
| B60 | 4 | 16 | qip-kernel | R12-DATA-8120, R12-EXPAND-6054, R12-MODEL-4012, R12-TICK-2047 |
| B61 | 4 | 16 | qip-market-ingestion, qip-mesh | R12-DATA-8013, R12-TICK-2074, R12-DATA-1036, R12-TICK-2041, R12-DATA-8123 |
| B62 | 4 | 16 | infra, qip-fastbrain | R12-DATA-8125, R12-DATA-8131, R12-TICK-3096, R12-TICK-7199, R12-WORLD-9025, R12-WORLD-9035, R12-WORLD-3036 |
| B63 | 4 | 14 | qip-agency, qip-fastbrain, qip-reasoning-engine | R12-WORLD-6015, R12-WORLD-1181, R12-REASON-3054, R12-MODEL-4010, R12-EXPAND-6071 |
| B64 | 4 | 16 | qip-agency, qip-capital-fabric, qip-cli | R12-MODEL-4013, R12-WORLD-10187, R12-MODEL-10104, R12-MODEL-1083, R12-REASON-3063, R12-TICK-2070, R12-TICK-8110 |
| B65 | 4 | 16 | qip-data-finder, qip-deepbrain | R12-DATA-2024, R12-DATA-6006, R12-DATA-1037, R12-AGENCY-1025, R12-AMBIENT-3069, R12-AMBIENT-7200, R12-COMMERCE-5090 |
| B66 | 4 | 16 | qip-deepbrain | R12-COMMERCE-5096, R12-DATA-10036, R12-DATA-3008, R12-DATA-9054, R12-EXPAND-6026, R12-EXPAND-6049, R12-EXPAND-6052, R12-EXPAND-6055 |
| B67 | 4 | 16 | qip-deepbrain | R12-EXPAND-6061, R12-EXPAND-6062, R12-MODEL-10096, R12-MODEL-6074, R12-MODEL-7022, R12-TICK-1049, R12-TICK-2081, R12-WORLD-3088 |
| B68 | 4 | 16 | qip-deepbrain | R12-AMBIENT-3104, R12-COMMERCE-1171, R12-DATA-1033, R12-DATA-1105 |
| B69 | 4 | 16 | qip-deepbrain | R12-DATA-2012, R12-DATA-2022, R12-DATA-3105, R12-EXPAND-6034 |
| B70 | 4 | 16 | qip-deepbrain | R12-EXPAND-6035, R12-MODEL-4015, R12-MODEL-4021, R12-WORLD-10091 |
| B71 | 4 | 14 | qip-edge-node | R12-MODEL-10180, R12-REASON-3115, R12-TICK-10184, R12-TICK-1122, R12-TICK-2052, R12-TICK-2063, R12-TICK-9006 |
| B72 | 4 | 16 | qip-edge-node, qip-expansion | R12-TICK-2044, R12-WORLD-3084, R12-AMBIENT-9034, R12-EXPAND-6023, R12-EXPAND-6050 |
| B73 | 4 | 16 | qip-fabricd, qip-financial | R12-DATA-10033, R12-DATA-10079, R12-TICK-7019, R12-DATA-8124, R12-ASSET-3018, R12-DATA-8018, R12-TICK-2090 |
| B74 | 4 | 16 | qip-learning-engine, qip-numerics, qip-orderbook, qip-storage, qip-training | R12-TICK-9038, R12-MODEL-6022, R12-TICK-2076, R12-DATA-8019, R12-TICK-2057, R12-DATA-1041, R12-MODEL-4005 |
| B75 | 4 | 16 | qip-training, qip-twin | R12-TICK-1009, R12-TICK-1126, R12-TICK-2064, R12-TICK-2086, R12-TICK-10121, R12-TICK-2073 |
| B76 | 4 | 16 | qip-twin | R12-TICK-3099, R12-TICK-3100, R12-MODEL-4008, R12-TICK-10172, R12-TICK-3097 |
| B77 | 4 | 16 | qip-world-model | R12-EXPAND-6043, R12-WORLD-3086, R12-AMBIENT-3066, R12-WORLD-10090, R12-WORLD-3046 |
| B78 | 4 | 12 | qip-agents, qip-ai, qip-world-model | R12-WORLD-3085, R12-AMBIENT-9001, R12-EXPAND-6070 |
| B114 | 4 | 8 | qip-api, qip-data-finder, qip-deepbrain, qip-edge | R12-ASSET-4067, R12-DATA-2015, R12-DATA-2019, R12-AGENCY-3028, R12-AMBIENT-9033, R12-EXPAND-6029, R12-REASON-10099, R12-MODEL-9009 |
| B115 | 4 | 4 | qip-edge-node, qip-expansion, qip-kernel, qip-ledgerd | R12-DATA-9187, R12-EXPAND-6011, R12-TICK-2083, R12-DATA-9185 |
| B116 | 4 | 16 | docs-or-infra, qip-storage, qip-training | R12-TICK-2042, R12-TICK-2069, R12-ASSET-1015, R12-ASSET-3017, R12-ASSET-4069, R12-ASSET-4070, R12-DATA-10035, R12-DATA-10037, R12-DATA-10080 |
| B117 | 4 | 16 | docs-or-infra | R12-DATA-10164, R12-DATA-1102, R12-DATA-1103, R12-DATA-1106, R12-DATA-1153, R12-DATA-2003, R12-DATA-2005, R12-DATA-2006 |
| B118 | 4 | 16 | docs-or-infra | R12-DATA-2007, R12-DATA-2009, R12-DATA-2010, R12-DATA-2018, R12-DATA-2021, R12-DATA-2023, R12-DATA-2026, R12-DATA-2027 |
| B119 | 4 | 16 | docs-or-infra | R12-DATA-2028, R12-DATA-2029, R12-DATA-7021, R12-DATA-8006, R12-DATA-8015, R12-DATA-8122, R12-DATA-8126, R12-DATA-8128 |
| B120 | 4 | 16 | docs-or-infra | R12-EXPAND-1119, R12-EXPAND-1174, R12-EXPAND-6027, R12-EXPAND-6031, R12-EXPAND-6033, R12-EXPAND-6036, R12-EXPAND-6040, R12-EXPAND-6065 |
| B121 | 4 | 16 | docs-or-infra | R12-EXPAND-6069, R12-GCP-10009, R12-GCP-10012, R12-GCP-7002, R12-GCP-8036, R12-GCP-8053, R12-GCP-8056, R12-GCP-8057 |
| B122 | 4 | 16 | docs-or-infra | R12-GCP-8058, R12-MODEL-10064, R12-MODEL-10167, R12-MODEL-1082, R12-MODEL-1198, R12-MODEL-4006, R12-MODEL-4022, R12-MODEL-4023 |
| B123 | 4 | 16 | docs-or-infra | R12-MODEL-4025, R12-MODEL-9002, R12-QUANT-10067, R12-QUANT-4033, R12-QUANT-4039, R12-QUANT-4044, R12-REASON-1024, R12-TICK-10146 |
| B124 | 4 | 16 | docs-or-infra, infra, qip-api | R12-TICK-2056, R12-TICK-2084, R12-TICK-7020, R12-WORLD-3034, R12-WORLD-8129, R12-GCP-10011, R12-GCP-7005, R12-GCP-8106 |
| B125 | 4 | 10 | qip-chain, qip-data-finder, qip-deepbrain, qip-edge-node | R12-DATA-2008, R12-EXPAND-1014, R12-DATA-2025, R12-EXPAND-6039, R12-TICK-2050 |
| B126 | 4 | 8 | qip-execution-engine, qip-expansion, qip-feature-dag, qip-kernel | R12-ASSET-1160, R12-EXPAND-6066, R12-DATA-8016, R12-QUANT-4050 |
| B127 | 4 | 10 | qip-language-providers, qip-ledgerd, qip-storage, qip-training | R12-MODEL-1085, R12-GCP-8105, R12-DATA-8112, R12-TICK-2055, R12-MODEL-10083 |
| B128 | 4 | 16 | docs-or-infra | R12-AMBIENT-9029, R12-DATA-8130, R12-DATA-9053, R12-REASON-3053 |
| B129 | 4 | 12 | docs-or-infra, qip-mesh | R12-REASON-9005, R12-TICK-9036, R12-DATA-9052 |

## Every row

| Rank | Row | Tier | Size | Crate | Lane | Earlier attempts |
|---|---|---|---|---|---|---|
| 1 | R12-SEC-10013 | 1 | S | qip-acceptance | B22 | B06, B08 |
| 2 | R12-RISK-4095 | 1 | S | qip-risk | B22 | B10, B15 |
| 3 | R12-SEC-9128 | 1 | S | qip-tls | B23 | B13 |
| 4 | R12-GOV-10004 | 1 | M | qip-acceptance | B22 | - |
| 5 | R12-RISK-3022 | 1 | M | qip-acceptance | B22 | - |
| 6 | R12-SEC-10201 | 1 | M | qip-acceptance | B22 | - |
| 7 | R12-SEC-9131 | 1 | M | qip-acceptance | B22 | - |
| 8 | R12-RISK-4094 | 1 | M | qip-ai | B23 | - |
| 9 | R12-CAPITAL-4086 | 1 | M | qip-api | B23 | - |
| 10 | R12-GOV-6116 | 1 | M | qip-api | B23 | - |
| 11 | R12-GOV-6125 | 1 | M | qip-api | B24 | - |
| 12 | R12-LEDGER-8139 | 1 | M | qip-api | B24 | - |
| 13 | R12-EXEC-5071 | 1 | M | qip-brokers | B26 | - |
| 14 | R12-CAPITAL-5067 | 1 | M | qip-events | B26 | - |
| 15 | R12-EXEC-5080 | 1 | M | qip-execution-engine | B26 | - |
| 16 | R12-SEC-10031 | 1 | M | qip-fabricd | B26 | - |
| 17 | R12-SEC-10054 | 1 | M | qip-fabricd | B26 | - |
| 18 | R12-CAPITAL-3020 | 1 | M | qip-investment-agents | B26 | - |
| 19 | R12-RISK-4096 | 1 | M | qip-kernel | B27 | - |
| 20 | R12-RISK-4116 | 1 | M | qip-kernel | B27 | - |
| 21 | R12-RISK-4121 | 1 | M | qip-kernel | B27 | - |
| 22 | R12-LEDGER-5006 | 1 | M | qip-ledgerd | B27 | - |
| 23 | R12-LEDGER-5022 | 1 | M | qip-ledgerd | B27 | - |
| 24 | R12-LEDGER-8138 | 1 | M | qip-ledgerd | B27 | - |
| 25 | R12-LEDGER-8141 | 1 | M | qip-ledgerd | B27 | - |
| 26 | R12-SEC-9065 | 1 | M | qip-market-ingestion | B28 | - |
| 27 | R12-SEC-9064 | 1 | L | qip-acceptance | B22 | - |
| 28 | R12-RISK-4099 | 1 | L | qip-ai | B23 | - |
| 29 | R12-CAPITAL-4079 | 1 | L | qip-api | B24 | - |
| 30 | R12-CAPITAL-4088 | 1 | L | qip-api | B24 | - |
| 31 | R12-LEDGER-5004 | 1 | L | qip-api | B24 | - |
| 32 | R12-LEDGER-5010 | 1 | L | qip-api | B25 | - |
| 33 | R12-RISK-4112 | 1 | L | qip-api | B25 | - |
| 34 | R12-RISK-4114 | 1 | L | qip-api | B25 | - |
| 35 | R12-RISK-4115 | 1 | L | qip-api | B25 | - |
| 36 | R12-CAPITAL-4085 | 1 | L | qip-capital | B28 | - |
| 37 | R12-CAPITAL-9047 | 1 | L | qip-capital | B29 | - |
| 38 | R12-LEDGER-5014 | 1 | L | qip-contracts | B29 | - |
| 39 | R12-EXEC-1067 | 1 | L | qip-edge | B29 | - |
| 40 | R12-GOV-6120 | 1 | L | qip-edge-node | B29 | - |
| 41 | R12-GOV-6126 | 1 | L | qip-execution-engine | B26 | - |
| 42 | R12-LEDGER-10114 | 1 | L | qip-ledgerd | B28 | - |
| 43 | R12-LEDGER-10185 | 1 | L | qip-ledgerd | B28 | - |
| 44 | R12-RISK-9049 | 1 | L | qip-risk | B23 | - |
| 45 | R12-CAPITAL-7204 | 1 | L | qip-survival | B30 | - |
| 46 | R12-REFLEX-8064 | 2 | S | qip-acceptance | B31 | B06, B08 |
| 47 | R12-RES-9176 | 2 | S | qip-acceptance | B31 | B06, W01 |
| 48 | R12-FABRIC-7042 | 2 | S | qip-cli | B31 | B09, B19 |
| 49 | R12-RES-9173 | 2 | S | qip-observability | B31 | A14 |
| 50 | R12-CONTRACT-7073 | 2 | M | qip-edge-node | B31 | B21 |
| 51 | R12-MESH-1010 | 2 | M | qip-edge-node | B32 | B21 |
| 52 | R12-RES-8026 | 2 | M | qip-edge-node | B32 | B09 |
| 53 | R12-CONTRACT-6110 | 2 | M | qip-fastbrain | B34 | B14 |
| 54 | R12-MESH-10112 | 2 | M | qip-peer | B34 | B21 |
| 55 | R12-FABRIC-7038 | 2 | L | qip-streaming | B34 | B19 |
| 56 | R12-REFLEX-1186 | 2 | M | qip-acceptance | B31 | - |
| 57 | R12-CONTRACT-7074 | 2 | M | qip-api | B35 | - |
| 58 | R12-FABRIC-7060 | 2 | M | qip-contracts | B36 | - |
| 59 | R12-RES-7107 | 2 | M | qip-contracts | B36 | - |
| 60 | R12-CONTRACT-6113 | 2 | M | qip-deepbrain | B36 | - |
| 61 | R12-EVID-8108 | 2 | M | qip-deepbrain | B36 | - |
| 62 | R12-RES-10127 | 2 | M | qip-edge | B37 | - |
| 63 | R12-MESH-7143 | 2 | M | qip-edge-node | B32 | - |
| 64 | R12-REFLEX-1007 | 2 | M | qip-edge-node | B32 | - |
| 65 | R12-REFLEX-10205 | 2 | M | qip-edge-node | B32 | - |
| 66 | R12-REFLEX-7137 | 2 | M | qip-edge-node | B32 | - |
| 67 | R12-REFLEX-8066 | 2 | M | qip-edge-node | B32 | - |
| 68 | R12-REFLEX-9114 | 2 | M | qip-edge-node | B32 | - |
| 69 | R12-RES-7113 | 2 | M | qip-edge-node | B33 | - |
| 70 | R12-FABRIC-1027 | 2 | M | qip-events | B37 | - |
| 71 | R12-EVID-7010 | 2 | M | qip-fabricd | B38 | - |
| 72 | R12-FABRIC-10062 | 2 | M | qip-fabricd | B38 | - |
| 73 | R12-FABRIC-7034 | 2 | M | qip-fabricd | B38 | - |
| 74 | R12-FABRIC-7045 | 2 | M | qip-fabricd | B38 | - |
| 75 | R12-FABRIC-7057 | 2 | M | qip-fabricd | B38 | - |
| 76 | R12-FABRIC-7142 | 2 | M | qip-fabricd | B38 | - |
| 77 | R12-FABRIC-8089 | 2 | M | qip-fabricd | B38 | - |
| 78 | R12-FABRIC-8101 | 2 | M | qip-fabricd | B38 | - |
| 79 | R12-REFLEX-5031 | 2 | M | qip-fabricd | B39 | - |
| 80 | R12-REFLEX-8067 | 2 | M | qip-fabricd | B39 | - |
| 81 | R12-RES-10125 | 2 | M | qip-fabricd | B39 | - |
| 82 | R12-RES-10153 | 2 | M | qip-fabricd | B39 | - |
| 83 | R12-MESH-5068 | 2 | M | qip-kernel | B40 | - |
| 84 | R12-RES-10155 | 2 | M | qip-kernel | B40 | - |
| 85 | R12-CONTRACT-7069 | 2 | M | qip-ledgerd | B41 | - |
| 86 | R12-REFLEX-5038 | 2 | M | qip-orderbook | B41 | - |
| 87 | R12-EVID-2035 | 2 | M | qip-reasoning-engine | B41 | - |
| 88 | R12-FABRIC-7040 | 2 | M | qip-storage | B41 | - |
| 89 | R12-FABRIC-10177 | 2 | M | qip-streaming | B35 | - |
| 90 | R12-FABRIC-8098 | 2 | M | qip-streaming | B35 | - |
| 91 | R12-EVID-3081 | 2 | M | qip-world-model | B42 | - |
| 92 | R12-FABRIC-8109 | 2 | L | qip-acceptance | B31 | - |
| 93 | R12-CONTRACT-7062 | 2 | L | qip-api | B35 | - |
| 94 | R12-MESH-1071 | 2 | L | qip-api | B35 | - |
| 95 | R12-RES-7104 | 2 | L | qip-api | B36 | - |
| 96 | R12-MESH-10110 | 2 | L | qip-arbitrage | B42 | - |
| 97 | R12-FABRIC-8102 | 2 | L | qip-cli | B31 | - |
| 98 | R12-MESH-5059 | 2 | L | qip-contracts | B36 | - |
| 99 | R12-CONTRACT-7064 | 2 | L | qip-deepbrain | B37 | - |
| 100 | R12-EVENT-1170 | 2 | L | qip-deepbrain | B37 | - |
| 101 | R12-REFLEX-5040 | 2 | L | qip-deepbrain | B37 | - |
| 102 | R12-REFLEX-1188 | 2 | L | qip-edge-node | B33 | - |
| 103 | R12-REFLEX-5041 | 2 | L | qip-edge-node | B33 | - |
| 104 | R12-REFLEX-8069 | 2 | L | qip-edge-node | B33 | - |
| 105 | R12-RES-9166 | 2 | L | qip-edge-node | B34 | - |
| 106 | R12-RES-9167 | 2 | L | qip-edge-node | B34 | - |
| 107 | R12-FABRIC-7211 | 2 | L | qip-fabricd | B39 | - |
| 108 | R12-FABRIC-8078 | 2 | L | qip-fabricd | B39 | - |
| 109 | R12-REFLEX-10162 | 2 | L | qip-fabricd | B40 | - |
| 110 | R12-RES-10131 | 2 | L | qip-fabricd | B40 | - |
| 111 | R12-MESH-7141 | 2 | L | qip-feature-dag | B42 | - |
| 112 | R12-EVENT-3015 | 2 | L | qip-investment-agents | B43 | - |
| 113 | R12-CONTRACT-7070 | 2 | L | qip-kernel | B40 | - |
| 114 | R12-RES-7097 | 2 | L | qip-kernel | B41 | - |
| 115 | R12-RES-7106 | 2 | L | qip-kernel | B41 | - |
| 116 | R12-FABRIC-8022 | 2 | L | qip-mesh | B43 | - |
| 117 | R12-RES-9170 | 2 | L | qip-storage | B42 | - |
| 118 | R12-CICD-8030 | 3 | S | qip-acceptance | B44 | B06, B08, B12 |
| 119 | R12-CICD-8032 | 3 | M | qip-cli | B48 | B09, B16 |
| 120 | R12-COVERAGE-7193 | 3 | M | qip-edge-node | B48 | B21 |
| 121 | R12-COVERAGE-7194 | 3 | M | qip-edge-node | B48 | B21 |
| 122 | R12-OBS-7123 | 3 | S | qip-fastbrain | B48 | - |
| 123 | R12-ARCH-10061 | 3 | M | qip-acceptance | B44 | - |
| 124 | R12-CICD-10203 | 3 | M | qip-acceptance | B44 | - |
| 125 | R12-CICD-8031 | 3 | M | qip-acceptance | B44 | - |
| 126 | R12-CICD-9072 | 3 | M | qip-acceptance | B44 | - |
| 127 | R12-CICD-9107 | 3 | M | qip-acceptance | B44 | - |
| 128 | R12-COVERAGE-7168 | 3 | M | qip-acceptance | B44 | - |
| 129 | R12-FINOPS-10138 | 3 | M | qip-acceptance | B44 | - |
| 130 | R12-OBS-7018 | 3 | M | qip-acceptance | B45 | - |
| 131 | R12-COVERAGE-7186 | 3 | M | qip-agency | B48 | - |
| 132 | R12-CICD-9116 | 3 | M | qip-api | B48 | - |
| 133 | R12-FINOPS-10141 | 3 | M | qip-cli | B48 | - |
| 134 | R12-OBS-9141 | 3 | M | qip-edge-node | B48 | - |
| 135 | R12-OBS-8082 | 3 | M | qip-fabricd | B49 | - |
| 136 | R12-OBS-9163 | 3 | M | qip-fabricd | B49 | - |
| 137 | R12-CICD-9115 | 3 | M | qip-kernel | B49 | - |
| 138 | R12-COVERAGE-5101 | 3 | M | qip-kernel | B49 | - |
| 139 | R12-COVERAGE-5106 | 3 | M | qip-kernel | B50 | - |
| 140 | R12-OBS-9161 | 3 | M | qip-observability | B50 | - |
| 141 | R12-OBS-10059 | 3 | M | qip-telemetry-drain | B51 | - |
| 142 | R12-OBS-9143 | 3 | M | qip-telemetry-drain | B51 | - |
| 143 | R12-FINOPS-10134 | 3 | L | infra | B51 | - |
| 144 | R12-COVERAGE-7162 | 3 | L | qip-acceptance | B45 | - |
| 145 | R12-COVERAGE-7164 | 3 | L | qip-acceptance | B45 | - |
| 146 | R12-COVERAGE-7174 | 3 | L | qip-acceptance | B45 | - |
| 147 | R12-CICD-10150 | 3 | L | qip-api | B49 | - |
| 148 | R12-COVERAGE-7150 | 3 | L | qip-api | B49 | - |
| 149 | R12-COVERAGE-7160 | 3 | L | qip-edge | B51 | - |
| 150 | R12-COVERAGE-5104 | 3 | L | qip-kernel | B50 | - |
| 151 | R12-OBS-9140 | 3 | L | qip-web | B51 | - |
| 152 | R12-ARCH-7139 | 3 | XL | qip-acceptance | B46 | - |
| 153 | R12-COVERAGE-7152 | 3 | XL | qip-acceptance | B46 | - |
| 154 | R12-COVERAGE-7153 | 3 | XL | qip-acceptance | B47 | - |
| 155 | R12-COVERAGE-7182 | 3 | XL | qip-acceptance | B47 | - |
| 156 | R12-COVERAGE-7178 | 3 | XL | qip-kernel | B50 | - |
| 157 | R12-COVERAGE-7181 | 3 | XL | qip-reasoning-engine | B52 | - |
| 158 | R12-COVERAGE-7179 | 3 | XL | qip-twin | B52 | - |
| 159 | R12-QUANT-4056 | 4 | S | ? | B53 | B03, B14 |
| 160 | R12-TICK-1125 | 4 | S | qip-acceptance | B53 | B05, W02 |
| 161 | R12-MODEL-4024 | 4 | S | qip-api | B54 | A09 |
| 162 | R12-WORLD-3082 | 4 | S | qip-contracts | B54 | A14 |
| 163 | R12-EXPAND-6038 | 4 | S | qip-edge | B56 | A07 |
| 164 | R12-REASON-3003 | 4 | S | qip-kernel | B57 | B03, B14 |
| 165 | R12-TICK-1177 | 4 | S | qip-kernel | B57 | B03, B14 |
| 166 | R12-DATA-8013 | 4 | S | qip-market-ingestion | B61 | A14, B01 |
| 167 | R12-DATA-8123 | 4 | S | qip-mesh | B61 | B09, B13 |
| 168 | R12-DATA-8125 | 4 | M | infra | B62 | B20 |
| 169 | R12-TICK-3096 | 4 | M | qip-fastbrain | B62 | B14 |
| 170 | R12-TICK-7199 | 4 | M | qip-fastbrain | B62 | B14 |
| 171 | R12-WORLD-9025 | 4 | M | qip-fastbrain | B62 | B14 |
| 172 | R12-WORLD-9035 | 4 | M | qip-fastbrain | B62 | B14 |
| 173 | R12-MODEL-3090 | 4 | M | qip-kernel | B57 | B10, B15 |
| 174 | R12-REASON-3054 | 4 | M | qip-reasoning-engine | B63 | B10 |
| 175 | R12-TICK-1124 | 4 | M | ? | B53 | - |
| 176 | R12-AMBIENT-7202 | 4 | M | qip-acceptance | B53 | - |
| 177 | R12-QUANT-9042 | 4 | M | qip-acceptance | B53 | - |
| 178 | R12-TICK-1121 | 4 | M | qip-acceptance | B53 | - |
| 179 | R12-TICK-1175 | 4 | M | qip-acceptance | B53 | - |
| 180 | R12-TICK-1176 | 4 | M | qip-acceptance | B53 | - |
| 181 | R12-WORLD-7023 | 4 | M | qip-acceptance | B53 | - |
| 182 | R12-EXPAND-6071 | 4 | M | qip-agency | B63 | - |
| 183 | R12-MODEL-4020 | 4 | M | qip-api | B54 | - |
| 184 | R12-WORLD-10187 | 4 | M | qip-capital-fabric | B64 | - |
| 185 | R12-MODEL-10104 | 4 | M | qip-cli | B64 | - |
| 186 | R12-MODEL-1083 | 4 | M | qip-cli | B64 | - |
| 187 | R12-REASON-3063 | 4 | M | qip-cli | B64 | - |
| 188 | R12-TICK-2070 | 4 | M | qip-cli | B64 | - |
| 189 | R12-TICK-8110 | 4 | M | qip-cli | B64 | - |
| 190 | R12-DATA-8017 | 4 | M | qip-contracts | B55 | - |
| 191 | R12-EXPAND-6025 | 4 | M | qip-contracts | B55 | - |
| 192 | R12-MODEL-7008 | 4 | M | qip-contracts | B55 | - |
| 193 | R12-WORLD-7197 | 4 | M | qip-contracts | B55 | - |
| 194 | R12-DATA-2024 | 4 | M | qip-data-finder | B65 | - |
| 195 | R12-DATA-6006 | 4 | M | qip-data-finder | B65 | - |
| 196 | R12-AGENCY-1025 | 4 | M | qip-deepbrain | B65 | - |
| 197 | R12-AMBIENT-3069 | 4 | M | qip-deepbrain | B65 | - |
| 198 | R12-AMBIENT-7200 | 4 | M | qip-deepbrain | B65 | - |
| 199 | R12-COMMERCE-5090 | 4 | M | qip-deepbrain | B65 | - |
| 200 | R12-COMMERCE-5096 | 4 | M | qip-deepbrain | B66 | - |
| 201 | R12-DATA-10036 | 4 | M | qip-deepbrain | B66 | - |
| 202 | R12-DATA-3008 | 4 | M | qip-deepbrain | B66 | - |
| 203 | R12-DATA-9054 | 4 | M | qip-deepbrain | B66 | - |
| 204 | R12-EXPAND-6026 | 4 | M | qip-deepbrain | B66 | - |
| 205 | R12-EXPAND-6049 | 4 | M | qip-deepbrain | B66 | - |
| 206 | R12-EXPAND-6052 | 4 | M | qip-deepbrain | B66 | - |
| 207 | R12-EXPAND-6055 | 4 | M | qip-deepbrain | B66 | - |
| 208 | R12-EXPAND-6061 | 4 | M | qip-deepbrain | B67 | - |
| 209 | R12-EXPAND-6062 | 4 | M | qip-deepbrain | B67 | - |
| 210 | R12-MODEL-10096 | 4 | M | qip-deepbrain | B67 | - |
| 211 | R12-MODEL-6074 | 4 | M | qip-deepbrain | B67 | - |
| 212 | R12-MODEL-7022 | 4 | M | qip-deepbrain | B67 | - |
| 213 | R12-TICK-1049 | 4 | M | qip-deepbrain | B67 | - |
| 214 | R12-TICK-2081 | 4 | M | qip-deepbrain | B67 | - |
| 215 | R12-WORLD-3088 | 4 | M | qip-deepbrain | B67 | - |
| 216 | R12-MODEL-10180 | 4 | M | qip-edge-node | B71 | - |
| 217 | R12-REASON-3115 | 4 | M | qip-edge-node | B71 | - |
| 218 | R12-TICK-10184 | 4 | M | qip-edge-node | B71 | - |
| 219 | R12-TICK-1122 | 4 | M | qip-edge-node | B71 | - |
| 220 | R12-TICK-2052 | 4 | M | qip-edge-node | B71 | - |
| 221 | R12-TICK-2063 | 4 | M | qip-edge-node | B71 | - |
| 222 | R12-TICK-9006 | 4 | M | qip-edge-node | B71 | - |
| 223 | R12-AMBIENT-9034 | 4 | M | qip-expansion | B72 | - |
| 224 | R12-EXPAND-6023 | 4 | M | qip-expansion | B72 | - |
| 225 | R12-DATA-10033 | 4 | M | qip-fabricd | B73 | - |
| 226 | R12-DATA-10079 | 4 | M | qip-fabricd | B73 | - |
| 227 | R12-TICK-7019 | 4 | M | qip-fabricd | B73 | - |
| 228 | R12-WORLD-3036 | 4 | M | qip-fastbrain | B62 | - |
| 229 | R12-WORLD-6015 | 4 | M | qip-fastbrain | B63 | - |
| 230 | R12-ASSET-3018 | 4 | M | qip-financial | B73 | - |
| 231 | R12-DATA-8018 | 4 | M | qip-financial | B73 | - |
| 232 | R12-TICK-2090 | 4 | M | qip-financial | B73 | - |
| 233 | R12-COMMERCE-5094 | 4 | M | qip-kernel | B57 | - |
| 234 | R12-EXPAND-6044 | 4 | M | qip-kernel | B57 | - |
| 235 | R12-MODEL-10123 | 4 | M | qip-kernel | B57 | - |
| 236 | R12-MODEL-6002 | 4 | M | qip-kernel | B57 | - |
| 237 | R12-MODEL-6004 | 4 | M | qip-kernel | B58 | - |
| 238 | R12-MODEL-7198 | 4 | M | qip-kernel | B58 | - |
| 239 | R12-QUANT-4029 | 4 | M | qip-kernel | B58 | - |
| 240 | R12-REASON-3055 | 4 | M | qip-kernel | B58 | - |
| 241 | R12-REASON-9032 | 4 | M | qip-kernel | B58 | - |
| 242 | R12-TICK-1022 | 4 | M | qip-kernel | B58 | - |
| 243 | R12-TICK-1127 | 4 | M | qip-kernel | B58 | - |
| 244 | R12-TICK-2077 | 4 | M | qip-kernel | B58 | - |
| 245 | R12-WORLD-3043 | 4 | M | qip-kernel | B59 | - |
| 246 | R12-WORLD-3044 | 4 | M | qip-kernel | B59 | - |
| 247 | R12-WORLD-3048 | 4 | M | qip-kernel | B59 | - |
| 248 | R12-TICK-9038 | 4 | M | qip-learning-engine | B74 | - |
| 249 | R12-TICK-2074 | 4 | M | qip-market-ingestion | B61 | - |
| 250 | R12-MODEL-6022 | 4 | M | qip-numerics | B74 | - |
| 251 | R12-TICK-2076 | 4 | M | qip-orderbook | B74 | - |
| 252 | R12-DATA-8019 | 4 | M | qip-storage | B74 | - |
| 253 | R12-TICK-2057 | 4 | M | qip-storage | B74 | - |
| 254 | R12-MODEL-4005 | 4 | M | qip-training | B74 | - |
| 255 | R12-TICK-1009 | 4 | M | qip-training | B75 | - |
| 256 | R12-TICK-1126 | 4 | M | qip-training | B75 | - |
| 257 | R12-TICK-10121 | 4 | M | qip-twin | B75 | - |
| 258 | R12-TICK-2073 | 4 | M | qip-twin | B75 | - |
| 259 | R12-TICK-3099 | 4 | M | qip-twin | B76 | - |
| 260 | R12-TICK-3100 | 4 | M | qip-twin | B76 | - |
| 261 | R12-EXPAND-6043 | 4 | M | qip-world-model | B77 | - |
| 262 | R12-WORLD-3086 | 4 | M | qip-world-model | B77 | - |
| 263 | R12-DATA-8131 | 4 | L | infra | B62 | - |
| 264 | R12-WORLD-1016 | 4 | L | qip-acceptance | B54 | - |
| 265 | R12-WORLD-1156 | 4 | L | qip-acceptance | B54 | - |
| 266 | R12-MODEL-4013 | 4 | L | qip-agency | B64 | - |
| 267 | R12-AMBIENT-9001 | 4 | L | qip-agents | B78 | - |
| 268 | R12-EXPAND-6070 | 4 | L | qip-ai | B78 | - |
| 269 | R12-TICK-2053 | 4 | L | qip-api | B54 | - |
| 270 | R12-MODEL-4011 | 4 | L | qip-contracts | B55 | - |
| 271 | R12-TICK-2080 | 4 | L | qip-contracts | B55 | - |
| 272 | R12-DATA-1037 | 4 | L | qip-data-finder | B65 | - |
| 273 | R12-AMBIENT-3104 | 4 | L | qip-deepbrain | B68 | - |
| 274 | R12-COMMERCE-1171 | 4 | L | qip-deepbrain | B68 | - |
| 275 | R12-DATA-1033 | 4 | L | qip-deepbrain | B68 | - |
| 276 | R12-DATA-1105 | 4 | L | qip-deepbrain | B68 | - |
| 277 | R12-DATA-2012 | 4 | L | qip-deepbrain | B69 | - |
| 278 | R12-DATA-2022 | 4 | L | qip-deepbrain | B69 | - |
| 279 | R12-DATA-3105 | 4 | L | qip-deepbrain | B69 | - |
| 280 | R12-EXPAND-6034 | 4 | L | qip-deepbrain | B69 | - |
| 281 | R12-EXPAND-6035 | 4 | L | qip-deepbrain | B70 | - |
| 282 | R12-MODEL-4015 | 4 | L | qip-deepbrain | B70 | - |
| 283 | R12-MODEL-4021 | 4 | L | qip-deepbrain | B70 | - |
| 284 | R12-WORLD-10091 | 4 | L | qip-deepbrain | B70 | - |
| 285 | R12-MODEL-7210 | 4 | L | qip-edge | B56 | - |
| 286 | R12-TICK-2062 | 4 | L | qip-edge | B57 | - |
| 287 | R12-TICK-2044 | 4 | L | qip-edge-node | B72 | - |
| 288 | R12-WORLD-3084 | 4 | L | qip-edge-node | B72 | - |
| 289 | R12-EXPAND-6050 | 4 | L | qip-expansion | B72 | - |
| 290 | R12-DATA-8124 | 4 | L | qip-fabricd | B73 | - |
| 291 | R12-WORLD-1181 | 4 | L | qip-fastbrain | B63 | - |
| 292 | R12-AMBIENT-3068 | 4 | L | qip-kernel | B59 | - |
| 293 | R12-AMBIENT-3110 | 4 | L | qip-kernel | B59 | - |
| 294 | R12-DATA-8120 | 4 | L | qip-kernel | B60 | - |
| 295 | R12-EXPAND-6054 | 4 | L | qip-kernel | B60 | - |
| 296 | R12-MODEL-4012 | 4 | L | qip-kernel | B60 | - |
| 297 | R12-TICK-2047 | 4 | L | qip-kernel | B60 | - |
| 298 | R12-DATA-1036 | 4 | L | qip-market-ingestion | B61 | - |
| 299 | R12-MODEL-4010 | 4 | L | qip-reasoning-engine | B63 | - |
| 300 | R12-DATA-1041 | 4 | L | qip-storage | B74 | - |
| 301 | R12-TICK-2064 | 4 | L | qip-training | B75 | - |
| 302 | R12-TICK-2086 | 4 | L | qip-training | B75 | - |
| 303 | R12-MODEL-4008 | 4 | L | qip-twin | B76 | - |
| 304 | R12-TICK-10172 | 4 | L | qip-twin | B76 | - |
| 305 | R12-TICK-3097 | 4 | L | qip-twin | B76 | - |
| 306 | R12-AMBIENT-3066 | 4 | L | qip-world-model | B77 | - |
| 307 | R12-WORLD-10090 | 4 | L | qip-world-model | B77 | - |
| 308 | R12-WORLD-3046 | 4 | L | qip-world-model | B77 | - |
| 309 | R12-WORLD-3085 | 4 | L | qip-world-model | B78 | - |
| 310 | R12-AMBIENT-7146 | 4 | XL | qip-contracts | B56 | - |
| 311 | R12-TICK-2041 | 4 | XL | qip-market-ingestion | B61 | - |
| 312 | R12-SEC-10053 | 1 | S | infra | B79 | candidate: release |
| 313 | R12-SEC-10002 | 1 | S | qip-acceptance | B79 | candidate: release |
| 314 | R12-SEC-10050 | 1 | S | qip-acceptance | B79 | candidate: release |
| 315 | R12-SEC-7014 | 1 | S | qip-acceptance | B79 | candidate: release |
| 316 | R12-SEC-9068 | 1 | S | qip-acceptance | B79 | candidate: release |
| 317 | R12-SEC-9122 | 1 | S | qip-acceptance | B79 | candidate: release |
| 318 | R12-SEC-9127 | 1 | S | qip-acceptance | B79 | candidate: release |
| 319 | R12-SEC-9137 | 1 | S | qip-acceptance | B79 | candidate: release |
| 320 | R12-SEC-9109 | 1 | S | qip-transport | B79 | candidate: release |
| 321 | R12-CAPITAL-1020 | 1 | M | docs-or-infra | B79 | candidate: release |
| 322 | R12-CAPITAL-1099 | 1 | M | docs-or-infra | B79 | candidate: release |
| 323 | R12-GOV-9067 | 1 | M | docs-or-infra | B79 | candidate: release |
| 324 | R12-GOV-9075 | 1 | M | docs-or-infra | B80 | candidate: release |
| 325 | R12-LEDGER-10041 | 1 | M | docs-or-infra | B80 | candidate: release |
| 326 | R12-LEDGER-10163 | 1 | M | docs-or-infra | B80 | candidate: release |
| 327 | R12-LEDGER-10179 | 1 | M | docs-or-infra | B80 | candidate: release |
| 328 | R12-LEDGER-8132 | 1 | M | docs-or-infra | B80 | candidate: release |
| 329 | R12-LEDGER-8137 | 1 | M | docs-or-infra | B80 | candidate: release |
| 330 | R12-SEC-10157 | 1 | M | docs-or-infra | B80 | candidate: release |
| 331 | R12-SEC-9134 | 1 | M | docs-or-infra | B80 | candidate: release |
| 332 | R12-LEDGER-5011 | 1 | M | qip-ledgerd | B81 | candidate: release |
| 333 | R12-LEDGER-5013 | 1 | M | qip-ledgerd | B81 | candidate: release |
| 334 | R12-LEDGER-5018 | 1 | M | qip-ledgerd | B81 | candidate: release |
| 335 | R12-SEC-10055 | 1 | S | docs-or-infra | B81 | decision 33 |
| 336 | R12-CAPITAL-4087 | 1 | S | qip-api | B81 | decision 33 |
| 337 | R12-CAPITAL-1100 | 1 | S | qip-contracts | B81 | decision 33 |
| 338 | R12-CAPITAL-10097 | 1 | M | docs-or-infra | B81 | decision 33 |
| 339 | R12-CAPITAL-10122 | 1 | M | docs-or-infra | B81 | decision 33 |
| 340 | R12-CAPITAL-10174 | 1 | M | docs-or-infra | B81 | decision 33 |
| 341 | R12-CAPITAL-1098 | 1 | M | docs-or-infra | B82 | decision 33 |
| 342 | R12-EXEC-1169 | 1 | M | docs-or-infra | B82 | decision 33 |
| 343 | R12-EXEC-5075 | 1 | M | docs-or-infra | B82 | decision 33 |
| 344 | R12-EXEC-5081 | 1 | M | docs-or-infra | B82 | decision 33 |
| 345 | R12-GOV-10005 | 1 | M | docs-or-infra | B82 | decision 33 |
| 346 | R12-LEDGER-1197 | 1 | M | docs-or-infra | B82 | decision 33 |
| 347 | R12-LEDGER-8007 | 1 | M | docs-or-infra | B82 | decision 33 |
| 348 | R12-LEDGER-8140 | 1 | M | docs-or-infra | B82 | decision 33 |
| 349 | R12-RISK-4097 | 1 | M | docs-or-infra | B83 | decision 33 |
| 350 | R12-RISK-4101 | 1 | M | docs-or-infra | B83 | decision 33 |
| 351 | R12-RISK-4103 | 1 | M | docs-or-infra | B83 | decision 33 |
| 352 | R12-SEC-9077 | 1 | M | docs-or-infra | B83 | decision 33 |
| 353 | R12-SEC-9129 | 1 | M | docs-or-infra | B83 | decision 33 |
| 354 | R12-SEC-9132 | 1 | M | docs-or-infra | B83 | decision 33 |
| 355 | R12-SEC-9078 | 1 | M | infra | B83 | decision 33 |
| 356 | R12-GOV-6127 | 1 | M | qip-edge | B83 | decision 33 |
| 357 | R12-GOV-6118 | 1 | M | qip-edge-node | B84 | decision 33 |
| 358 | R12-RISK-5044 | 1 | M | qip-edge-node | B84 | decision 33 |
| 359 | R12-SEC-8100 | 1 | M | qip-fabricd | B84 | decision 33 |
| 360 | R12-LEDGER-7009 | 1 | M | qip-ledgerd | B84 | decision 33 |
| 361 | R12-CAPITAL-4090 | 1 | L | docs-or-infra | B84 | decision 33 |
| 362 | R12-FABRIC-10077 | 2 | M | docs-or-infra | B85 | candidate: complete |
| 363 | R12-FABRIC-7136 | 2 | M | docs-or-infra | B85 | candidate: release |
| 364 | R12-FABRIC-8004 | 2 | M | docs-or-infra | B85 | candidate: release |
| 365 | R12-FABRIC-8076 | 2 | M | docs-or-infra | B85 | candidate: release |
| 366 | R12-FABRIC-8092 | 2 | M | docs-or-infra | B85 | candidate: release |
| 367 | R12-MESH-1018 | 2 | M | docs-or-infra | B85 | candidate: release |
| 368 | R12-MESH-1072 | 2 | M | docs-or-infra | B85 | candidate: release |
| 369 | R12-MESH-1074 | 2 | M | docs-or-infra | B85 | candidate: release |
| 370 | R12-MESH-1075 | 2 | M | docs-or-infra | B86 | candidate: release |
| 371 | R12-MESH-1166 | 2 | M | docs-or-infra | B86 | candidate: release |
| 372 | R12-MESH-1190 | 2 | M | docs-or-infra | B86 | candidate: release |
| 373 | R12-MESH-5052 | 2 | M | docs-or-infra | B86 | candidate: release |
| 374 | R12-MESH-5065 | 2 | M | docs-or-infra | B86 | candidate: release |
| 375 | R12-MESH-5069 | 2 | M | docs-or-infra | B86 | candidate: release |
| 376 | R12-REFLEX-1196 | 2 | M | docs-or-infra | B86 | candidate: release |
| 377 | R12-REFLEX-5047 | 2 | M | docs-or-infra | B86 | candidate: release |
| 378 | R12-REFLEX-9117 | 2 | M | docs-or-infra | B87 | candidate: release |
| 379 | R12-REFLEX-9180 | 2 | M | docs-or-infra | B87 | candidate: release |
| 380 | R12-RES-10148 | 2 | M | docs-or-infra | B87 | candidate: release |
| 381 | R12-RES-10152 | 2 | M | docs-or-infra | B87 | candidate: release |
| 382 | R12-RES-7095 | 2 | M | docs-or-infra | B87 | candidate: release |
| 383 | R12-RES-9168 | 2 | M | docs-or-infra | B87 | candidate: release |
| 384 | R12-FABRIC-10145 | 2 | L | docs-or-infra | B87 | candidate: release |
| 385 | R12-FABRIC-7035 | 2 | L | docs-or-infra | B88 | candidate: release |
| 386 | R12-FABRIC-7054 | 2 | L | docs-or-infra | B88 | candidate: release |
| 387 | R12-FABRIC-8099 | 2 | S | docs-or-infra | B88 | decision 33 |
| 388 | R12-CONTRACT-7063 | 2 | S | qip-contracts | B88 | decision 33 |
| 389 | R12-FABRIC-10016 | 2 | S | qip-edge-node | B88 | decision 33 |
| 390 | R12-FABRIC-10156 | 2 | S | qip-streaming | B88 | decision 33 |
| 391 | R12-CONTRACT-7066 | 2 | M | docs-or-infra | B88 | decision 33 |
| 392 | R12-CONTRACT-7068 | 2 | M | docs-or-infra | B88 | decision 33 |
| 393 | R12-CONTRACT-7072 | 2 | M | docs-or-infra | B89 | decision 33 |
| 394 | R12-CONTRACT-7089 | 2 | M | docs-or-infra | B89 | decision 33 |
| 395 | R12-EVENT-5083 | 2 | M | docs-or-infra | B89 | decision 33 |
| 396 | R12-EVENT-5084 | 2 | M | docs-or-infra | B89 | decision 33 |
| 397 | R12-EVENT-5085 | 2 | M | docs-or-infra | B89 | decision 33 |
| 398 | R12-EVENT-5086 | 2 | M | docs-or-infra | B89 | decision 33 |
| 399 | R12-EVENT-5087 | 2 | M | docs-or-infra | B89 | decision 33 |
| 400 | R12-EVENT-5088 | 2 | M | docs-or-infra | B89 | decision 33 |
| 401 | R12-EVENT-5089 | 2 | M | docs-or-infra | B90 | decision 33 |
| 402 | R12-EVID-10106 | 2 | M | docs-or-infra | B90 | decision 33 |
| 403 | R12-EVID-10107 | 2 | M | docs-or-infra | B90 | decision 33 |
| 404 | R12-EVID-1038 | 2 | M | docs-or-infra | B90 | decision 33 |
| 405 | R12-EVID-1107 | 2 | M | docs-or-infra | B90 | decision 33 |
| 406 | R12-EVID-1108 | 2 | M | docs-or-infra | B90 | decision 33 |
| 407 | R12-EVID-1109 | 2 | M | docs-or-infra | B90 | decision 33 |
| 408 | R12-EVID-1111 | 2 | M | docs-or-infra | B90 | decision 33 |
| 409 | R12-EVID-1112 | 2 | M | docs-or-infra | B91 | decision 33 |
| 410 | R12-EVID-1154 | 2 | M | docs-or-infra | B91 | decision 33 |
| 411 | R12-EVID-1200 | 2 | M | docs-or-infra | B91 | decision 33 |
| 412 | R12-EVID-2030 | 2 | M | docs-or-infra | B91 | decision 33 |
| 413 | R12-EVID-2031 | 2 | M | docs-or-infra | B91 | decision 33 |
| 414 | R12-EVID-2032 | 2 | M | docs-or-infra | B91 | decision 33 |
| 415 | R12-EVID-2033 | 2 | M | docs-or-infra | B91 | decision 33 |
| 416 | R12-EVID-2034 | 2 | M | docs-or-infra | B91 | decision 33 |
| 417 | R12-EVID-2036 | 2 | M | docs-or-infra | B92 | decision 33 |
| 418 | R12-EVID-2037 | 2 | M | docs-or-infra | B92 | decision 33 |
| 419 | R12-FABRIC-10027 | 2 | M | docs-or-infra | B92 | decision 33 |
| 420 | R12-FABRIC-10102 | 2 | M | docs-or-infra | B92 | decision 33 |
| 421 | R12-FABRIC-7058 | 2 | M | docs-or-infra | B92 | decision 33 |
| 422 | R12-FABRIC-8027 | 2 | M | docs-or-infra | B92 | decision 33 |
| 423 | R12-FABRIC-8075 | 2 | M | docs-or-infra | B92 | decision 33 |
| 424 | R12-FABRIC-8085 | 2 | M | docs-or-infra | B92 | decision 33 |
| 425 | R12-FABRIC-8086 | 2 | M | docs-or-infra | B93 | decision 33 |
| 426 | R12-FABRIC-8091 | 2 | M | docs-or-infra | B93 | decision 33 |
| 427 | R12-FABRIC-8094 | 2 | M | docs-or-infra | B93 | decision 33 |
| 428 | R12-MESH-10075 | 2 | M | docs-or-infra | B93 | decision 33 |
| 429 | R12-MESH-10166 | 2 | M | docs-or-infra | B93 | decision 33 |
| 430 | R12-MESH-1073 | 2 | M | docs-or-infra | B93 | decision 33 |
| 431 | R12-MESH-1167 | 2 | M | docs-or-infra | B93 | decision 33 |
| 432 | R12-MESH-5055 | 2 | M | docs-or-infra | B93 | decision 33 |
| 433 | R12-MESH-5057 | 2 | M | docs-or-infra | B94 | decision 33 |
| 434 | R12-MESH-5062 | 2 | M | docs-or-infra | B94 | decision 33 |
| 435 | R12-MESH-8003 | 2 | M | docs-or-infra | B94 | decision 33 |
| 436 | R12-REFLEX-10024 | 2 | M | docs-or-infra | B94 | decision 33 |
| 437 | R12-REFLEX-6012 | 2 | M | docs-or-infra | B94 | decision 33 |
| 438 | R12-REFLEX-7003 | 2 | M | docs-or-infra | B94 | decision 33 |
| 439 | R12-REFLEX-7061 | 2 | M | docs-or-infra | B94 | decision 33 |
| 440 | R12-REFLEX-8063 | 2 | M | docs-or-infra | B94 | decision 33 |
| 441 | R12-REFLEX-8065 | 2 | M | docs-or-infra | B95 | decision 33 |
| 442 | R12-RES-10119 | 2 | M | docs-or-infra | B95 | decision 33 |
| 443 | R12-RES-10130 | 2 | M | docs-or-infra | B95 | decision 33 |
| 444 | R12-RES-10151 | 2 | M | docs-or-infra | B95 | decision 33 |
| 445 | R12-RES-10154 | 2 | M | docs-or-infra | B95 | decision 33 |
| 446 | R12-RES-10158 | 2 | M | docs-or-infra | B95 | decision 33 |
| 447 | R12-RES-7112 | 2 | M | docs-or-infra | B95 | decision 33 |
| 448 | R12-RES-8038 | 2 | M | docs-or-infra | B95 | decision 33 |
| 449 | R12-RES-8103 | 2 | M | docs-or-infra | B96 | decision 33 |
| 450 | R12-RES-9169 | 2 | M | docs-or-infra | B96 | decision 33 |
| 451 | R12-RES-9171 | 2 | M | docs-or-infra | B96 | decision 33 |
| 452 | R12-RES-9174 | 2 | M | docs-or-infra | B96 | decision 33 |
| 453 | R12-RES-9177 | 2 | M | docs-or-infra | B96 | decision 33 |
| 454 | R12-CONTRACT-7067 | 2 | M | qip-api | B96 | decision 33 |
| 455 | R12-MESH-10113 | 2 | M | qip-api | B96 | decision 33 |
| 456 | R12-MESH-5042 | 2 | M | qip-api | B96 | decision 33 |
| 457 | R12-MESH-5053 | 2 | M | qip-api | B97 | decision 33 |
| 458 | R12-REFLEX-5030 | 2 | M | qip-api | B97 | decision 33 |
| 459 | R12-RES-7109 | 2 | M | qip-api | B97 | decision 33 |
| 460 | R12-EVID-2038 | 2 | M | qip-cli | B97 | decision 33 |
| 461 | R12-EVID-1110 | 2 | M | qip-deepbrain | B97 | decision 33 |
| 462 | R12-RES-9087 | 2 | M | qip-deepbrain | B97 | decision 33 |
| 463 | R12-CONTRACT-7092 | 2 | M | qip-fabricd | B97 | decision 33 |
| 464 | R12-FABRIC-8073 | 2 | M | qip-fabricd | B97 | decision 33 |
| 465 | R12-FABRIC-8083 | 2 | M | qip-transport | B98 | decision 33 |
| 466 | R12-FABRIC-7011 | 2 | L | docs-or-infra | B98 | decision 33 |
| 467 | R12-FABRIC-7046 | 2 | L | docs-or-infra | B98 | decision 33 |
| 468 | R12-FABRIC-8093 | 2 | L | docs-or-infra | B98 | decision 33 |
| 469 | R12-FABRIC-8096 | 2 | L | docs-or-infra | B99 | decision 33 |
| 470 | R12-REFLEX-10085 | 2 | L | docs-or-infra | B99 | decision 33 |
| 471 | R12-RES-10186 | 2 | L | infra | B99 | decision 33 |
| 472 | R12-FABRIC-10161 | 2 | XL | docs-or-infra | B100 | decision 33 |
| 473 | R12-FABRIC-10178 | 2 | XL | docs-or-infra | B100 | decision 33 |
| 474 | R12-FABRIC-9182 | 2 | XL | docs-or-infra | B101 | decision 33 |
| 475 | R12-FABRIC-9118 | 2 | XL | qip-fabricd | B101 | decision 33 |
| 476 | R12-CICD-10046 | 3 | S | docs-or-infra | B102 | candidate: release |
| 477 | R12-FINOPS-9189 | 3 | S | infra | B102 | candidate: release |
| 478 | R12-CICD-10088 | 3 | S | qip-acceptance | B102 | candidate: release |
| 479 | R12-CICD-10117 | 3 | S | qip-acceptance | B102 | candidate: release |
| 480 | R12-CICD-10118 | 3 | S | qip-acceptance | B102 | candidate: release |
| 481 | R12-CICD-9066 | 3 | S | qip-acceptance | B102 | candidate: release |
| 482 | R12-CICD-9098 | 3 | S | qip-acceptance | B102 | candidate: release |
| 483 | R12-COVERAGE-7149 | 3 | S | qip-acceptance | B102 | candidate: release |
| 484 | R12-FINOPS-8040 | 3 | S | qip-acceptance | B102 | candidate: release |
| 485 | R12-OBS-7115 | 3 | S | qip-deepbrain | B102 | candidate: release |
| 486 | R12-OBS-9074 | 3 | S | qip-deepbrain | B102 | candidate: release |
| 487 | R12-OBS-9156 | 3 | S | qip-release-standing | B103 | candidate: release |
| 488 | R12-ARCH-9012 | 3 | M | docs-or-infra | B103 | candidate: release |
| 489 | R12-ARCH-9071 | 3 | M | docs-or-infra | B103 | candidate: release |
| 490 | R12-CICD-9083 | 3 | M | docs-or-infra | B103 | candidate: release |
| 491 | R12-CICD-9095 | 3 | M | docs-or-infra | B103 | candidate: release |
| 492 | R12-CICD-9101 | 3 | M | docs-or-infra | B103 | candidate: release |
| 493 | R12-COVERAGE-7184 | 3 | M | docs-or-infra | B103 | candidate: release |
| 494 | R12-CICD-9082 | 3 | M | infra | B103 | candidate: release |
| 495 | R12-CICD-9103 | 3 | M | infra | B104 | candidate: release |
| 496 | R12-CICD-7119 | 3 | M | qip-acceptance | B104 | candidate: release |
| 497 | R12-OBS-9146 | 3 | M | qip-fabricd | B104 | candidate: release |
| 498 | R12-OBS-9162 | 3 | M | qip-ledgerd | B104 | candidate: release |
| 499 | R12-CICD-9108 | 3 | S | infra | B104 | decision 33 |
| 500 | R12-CICD-9112 | 3 | S | infra | B104 | decision 33 |
| 501 | R12-FINOPS-10028 | 3 | S | qip-acceptance | B104 | decision 33 |
| 502 | R12-FINOPS-10135 | 3 | S | qip-acceptance | B104 | decision 33 |
| 503 | R12-FINOPS-10137 | 3 | S | qip-acceptance | B104 | decision 33 |
| 504 | R12-OBS-9155 | 3 | S | qip-acceptance | B104 | decision 33 |
| 505 | R12-OBS-1172 | 3 | S | qip-api | B105 | decision 33 |
| 506 | R12-OBS-7127 | 3 | S | qip-observability | B105 | decision 33 |
| 507 | R12-ARCH-1008 | 3 | M | docs-or-infra | B105 | decision 33 |
| 508 | R12-ARCH-1070 | 3 | M | docs-or-infra | B105 | decision 33 |
| 509 | R12-ARCH-1191 | 3 | M | docs-or-infra | B105 | decision 33 |
| 510 | R12-ARCH-1192 | 3 | M | docs-or-infra | B105 | decision 33 |
| 511 | R12-ARCH-8029 | 3 | M | docs-or-infra | B105 | decision 33 |
| 512 | R12-CICD-7116 | 3 | M | docs-or-infra | B105 | decision 33 |
| 513 | R12-CICD-8008 | 3 | M | docs-or-infra | B105 | decision 33 |
| 514 | R12-COVERAGE-7151 | 3 | M | docs-or-infra | B106 | decision 33 |
| 515 | R12-COVERAGE-7155 | 3 | M | docs-or-infra | B106 | decision 33 |
| 516 | R12-COVERAGE-7156 | 3 | M | docs-or-infra | B106 | decision 33 |
| 517 | R12-COVERAGE-7157 | 3 | M | docs-or-infra | B106 | decision 33 |
| 518 | R12-COVERAGE-7158 | 3 | M | docs-or-infra | B106 | decision 33 |
| 519 | R12-COVERAGE-7161 | 3 | M | docs-or-infra | B106 | decision 33 |
| 520 | R12-COVERAGE-7169 | 3 | M | docs-or-infra | B106 | decision 33 |
| 521 | R12-COVERAGE-7170 | 3 | M | docs-or-infra | B106 | decision 33 |
| 522 | R12-COVERAGE-7172 | 3 | M | docs-or-infra | B107 | decision 33 |
| 523 | R12-COVERAGE-7176 | 3 | M | docs-or-infra | B107 | decision 33 |
| 524 | R12-COVERAGE-7192 | 3 | M | docs-or-infra | B107 | decision 33 |
| 525 | R12-FINOPS-10139 | 3 | M | docs-or-infra | B107 | decision 33 |
| 526 | R12-FINOPS-8041 | 3 | M | docs-or-infra | B107 | decision 33 |
| 527 | R12-FINOPS-9186 | 3 | M | docs-or-infra | B107 | decision 33 |
| 528 | R12-FINOPS-9188 | 3 | M | docs-or-infra | B107 | decision 33 |
| 529 | R12-OBS-10057 | 3 | M | docs-or-infra | B107 | decision 33 |
| 530 | R12-OBS-3118 | 3 | M | docs-or-infra | B108 | decision 33 |
| 531 | R12-OBS-7017 | 3 | M | docs-or-infra | B108 | decision 33 |
| 532 | R12-OBS-9152 | 3 | M | docs-or-infra | B108 | decision 33 |
| 533 | R12-OBS-9154 | 3 | M | docs-or-infra | B108 | decision 33 |
| 534 | R12-OBS-9160 | 3 | M | docs-or-infra | B108 | decision 33 |
| 535 | R12-OBS-9164 | 3 | M | docs-or-infra | B108 | decision 33 |
| 536 | R12-OBS-9165 | 3 | M | docs-or-infra | B108 | decision 33 |
| 537 | R12-CICD-9097 | 3 | M | infra | B108 | decision 33 |
| 538 | R12-CICD-9085 | 3 | M | qip-acceptance | B109 | decision 33 |
| 539 | R12-OBS-9148 | 3 | M | qip-fabricd | B109 | decision 33 |
| 540 | R12-ARCH-1001 | 3 | M | qip-kernel | B109 | decision 33 |
| 541 | R12-ARCH-7135 | 3 | M | qip-ledgerd | B109 | decision 33 |
| 542 | R12-OBS-10089 | 3 | M | qip-telemetry-drain | B110 | decision 33 |
| 543 | R12-CICD-10045 | 3 | L | docs-or-infra | B110 | decision 33 |
| 544 | R12-CICD-10116 | 3 | L | docs-or-infra | B110 | decision 33 |
| 545 | R12-CICD-10160 | 3 | L | docs-or-infra | B110 | decision 33 |
| 546 | R12-CICD-9076 | 3 | L | docs-or-infra | B111 | decision 33 |
| 547 | R12-REASON-7203 | 4 | S | docs-or-infra | B112 | candidate: release |
| 548 | R12-GCP-9086 | 4 | S | qip-acceptance | B112 | candidate: release |
| 549 | R12-GCP-9120 | 4 | S | qip-cli | B112 | candidate: release |
| 550 | R12-DATA-8127 | 4 | S | qip-deepbrain | B112 | candidate: release |
| 551 | R12-ASSET-4065 | 4 | M | docs-or-infra | B112 | candidate: complete |
| 552 | R12-DATA-8014 | 4 | M | docs-or-infra | B112 | candidate: release |
| 553 | R12-GCP-8035 | 4 | M | docs-or-infra | B112 | candidate: release |
| 554 | R12-MODEL-3089 | 4 | M | docs-or-infra | B112 | candidate: complete |
| 555 | R12-MODEL-10084 | 4 | M | qip-deployments | B113 | candidate: release |
| 556 | R12-AMBIENT-3106 | 4 | S | docs-or-infra | B113 | decision 33 |
| 557 | R12-DATA-9184 | 4 | S | docs-or-infra | B113 | decision 33 |
| 558 | R12-API-8113 | 4 | S | infra | B113 | decision 33 |
| 559 | R12-DATA-10206 | 4 | S | infra | B113 | decision 33 |
| 560 | R12-GCP-10060 | 4 | S | infra | B113 | decision 33 |
| 561 | R12-DATA-7013 | 4 | S | qip-acceptance | B113 | decision 33 |
| 562 | R12-GCP-8119 | 4 | S | qip-acceptance | B113 | decision 33 |
| 563 | R12-ASSET-4067 | 4 | S | qip-api | B114 | decision 33 |
| 564 | R12-DATA-2015 | 4 | S | qip-data-finder | B114 | decision 33 |
| 565 | R12-DATA-2019 | 4 | S | qip-data-finder | B114 | decision 33 |
| 566 | R12-AGENCY-3028 | 4 | S | qip-deepbrain | B114 | decision 33 |
| 567 | R12-AMBIENT-9033 | 4 | S | qip-deepbrain | B114 | decision 33 |
| 568 | R12-EXPAND-6029 | 4 | S | qip-deepbrain | B114 | decision 33 |
| 569 | R12-REASON-10099 | 4 | S | qip-deepbrain | B114 | decision 33 |
| 570 | R12-MODEL-9009 | 4 | S | qip-edge | B114 | decision 33 |
| 571 | R12-DATA-9187 | 4 | S | qip-edge-node | B115 | decision 33 |
| 572 | R12-EXPAND-6011 | 4 | S | qip-expansion | B115 | decision 33 |
| 573 | R12-TICK-2083 | 4 | S | qip-kernel | B115 | decision 33 |
| 574 | R12-DATA-9185 | 4 | S | qip-ledgerd | B115 | decision 33 |
| 575 | R12-TICK-2042 | 4 | S | qip-storage | B116 | decision 33 |
| 576 | R12-TICK-2069 | 4 | S | qip-training | B116 | decision 33 |
| 577 | R12-ASSET-1015 | 4 | M | docs-or-infra | B116 | decision 33 |
| 578 | R12-ASSET-3017 | 4 | M | docs-or-infra | B116 | decision 33 |
| 579 | R12-ASSET-4069 | 4 | M | docs-or-infra | B116 | decision 33 |
| 580 | R12-ASSET-4070 | 4 | M | docs-or-infra | B116 | decision 33 |
| 581 | R12-DATA-10035 | 4 | M | docs-or-infra | B116 | decision 33 |
| 582 | R12-DATA-10037 | 4 | M | docs-or-infra | B116 | decision 33 |
| 583 | R12-DATA-10080 | 4 | M | docs-or-infra | B116 | decision 33 |
| 584 | R12-DATA-10164 | 4 | M | docs-or-infra | B117 | decision 33 |
| 585 | R12-DATA-1102 | 4 | M | docs-or-infra | B117 | decision 33 |
| 586 | R12-DATA-1103 | 4 | M | docs-or-infra | B117 | decision 33 |
| 587 | R12-DATA-1106 | 4 | M | docs-or-infra | B117 | decision 33 |
| 588 | R12-DATA-1153 | 4 | M | docs-or-infra | B117 | decision 33 |
| 589 | R12-DATA-2003 | 4 | M | docs-or-infra | B117 | decision 33 |
| 590 | R12-DATA-2005 | 4 | M | docs-or-infra | B117 | decision 33 |
| 591 | R12-DATA-2006 | 4 | M | docs-or-infra | B117 | decision 33 |
| 592 | R12-DATA-2007 | 4 | M | docs-or-infra | B118 | decision 33 |
| 593 | R12-DATA-2009 | 4 | M | docs-or-infra | B118 | decision 33 |
| 594 | R12-DATA-2010 | 4 | M | docs-or-infra | B118 | decision 33 |
| 595 | R12-DATA-2018 | 4 | M | docs-or-infra | B118 | decision 33 |
| 596 | R12-DATA-2021 | 4 | M | docs-or-infra | B118 | decision 33 |
| 597 | R12-DATA-2023 | 4 | M | docs-or-infra | B118 | decision 33 |
| 598 | R12-DATA-2026 | 4 | M | docs-or-infra | B118 | decision 33 |
| 599 | R12-DATA-2027 | 4 | M | docs-or-infra | B118 | decision 33 |
| 600 | R12-DATA-2028 | 4 | M | docs-or-infra | B119 | decision 33 |
| 601 | R12-DATA-2029 | 4 | M | docs-or-infra | B119 | decision 33 |
| 602 | R12-DATA-7021 | 4 | M | docs-or-infra | B119 | decision 33 |
| 603 | R12-DATA-8006 | 4 | M | docs-or-infra | B119 | decision 33 |
| 604 | R12-DATA-8015 | 4 | M | docs-or-infra | B119 | decision 33 |
| 605 | R12-DATA-8122 | 4 | M | docs-or-infra | B119 | decision 33 |
| 606 | R12-DATA-8126 | 4 | M | docs-or-infra | B119 | decision 33 |
| 607 | R12-DATA-8128 | 4 | M | docs-or-infra | B119 | decision 33 |
| 608 | R12-EXPAND-1119 | 4 | M | docs-or-infra | B120 | decision 33 |
| 609 | R12-EXPAND-1174 | 4 | M | docs-or-infra | B120 | decision 33 |
| 610 | R12-EXPAND-6027 | 4 | M | docs-or-infra | B120 | decision 33 |
| 611 | R12-EXPAND-6031 | 4 | M | docs-or-infra | B120 | decision 33 |
| 612 | R12-EXPAND-6033 | 4 | M | docs-or-infra | B120 | decision 33 |
| 613 | R12-EXPAND-6036 | 4 | M | docs-or-infra | B120 | decision 33 |
| 614 | R12-EXPAND-6040 | 4 | M | docs-or-infra | B120 | decision 33 |
| 615 | R12-EXPAND-6065 | 4 | M | docs-or-infra | B120 | decision 33 |
| 616 | R12-EXPAND-6069 | 4 | M | docs-or-infra | B121 | decision 33 |
| 617 | R12-GCP-10009 | 4 | M | docs-or-infra | B121 | decision 33 |
| 618 | R12-GCP-10012 | 4 | M | docs-or-infra | B121 | decision 33 |
| 619 | R12-GCP-7002 | 4 | M | docs-or-infra | B121 | decision 33 |
| 620 | R12-GCP-8036 | 4 | M | docs-or-infra | B121 | decision 33 |
| 621 | R12-GCP-8053 | 4 | M | docs-or-infra | B121 | decision 33 |
| 622 | R12-GCP-8056 | 4 | M | docs-or-infra | B121 | decision 33 |
| 623 | R12-GCP-8057 | 4 | M | docs-or-infra | B121 | decision 33 |
| 624 | R12-GCP-8058 | 4 | M | docs-or-infra | B122 | decision 33 |
| 625 | R12-MODEL-10064 | 4 | M | docs-or-infra | B122 | decision 33 |
| 626 | R12-MODEL-10167 | 4 | M | docs-or-infra | B122 | decision 33 |
| 627 | R12-MODEL-1082 | 4 | M | docs-or-infra | B122 | decision 33 |
| 628 | R12-MODEL-1198 | 4 | M | docs-or-infra | B122 | decision 33 |
| 629 | R12-MODEL-4006 | 4 | M | docs-or-infra | B122 | decision 33 |
| 630 | R12-MODEL-4022 | 4 | M | docs-or-infra | B122 | decision 33 |
| 631 | R12-MODEL-4023 | 4 | M | docs-or-infra | B122 | decision 33 |
| 632 | R12-MODEL-4025 | 4 | M | docs-or-infra | B123 | decision 33 |
| 633 | R12-MODEL-9002 | 4 | M | docs-or-infra | B123 | decision 33 |
| 634 | R12-QUANT-10067 | 4 | M | docs-or-infra | B123 | decision 33 |
| 635 | R12-QUANT-4033 | 4 | M | docs-or-infra | B123 | decision 33 |
| 636 | R12-QUANT-4039 | 4 | M | docs-or-infra | B123 | decision 33 |
| 637 | R12-QUANT-4044 | 4 | M | docs-or-infra | B123 | decision 33 |
| 638 | R12-REASON-1024 | 4 | M | docs-or-infra | B123 | decision 33 |
| 639 | R12-TICK-10146 | 4 | M | docs-or-infra | B123 | decision 33 |
| 640 | R12-TICK-2056 | 4 | M | docs-or-infra | B124 | decision 33 |
| 641 | R12-TICK-2084 | 4 | M | docs-or-infra | B124 | decision 33 |
| 642 | R12-TICK-7020 | 4 | M | docs-or-infra | B124 | decision 33 |
| 643 | R12-WORLD-3034 | 4 | M | docs-or-infra | B124 | decision 33 |
| 644 | R12-WORLD-8129 | 4 | M | docs-or-infra | B124 | decision 33 |
| 645 | R12-GCP-10011 | 4 | M | infra | B124 | decision 33 |
| 646 | R12-GCP-7005 | 4 | M | qip-api | B124 | decision 33 |
| 647 | R12-GCP-8106 | 4 | M | qip-api | B124 | decision 33 |
| 648 | R12-DATA-2008 | 4 | M | qip-chain | B125 | decision 33 |
| 649 | R12-EXPAND-1014 | 4 | M | qip-data-finder | B125 | decision 33 |
| 650 | R12-DATA-2025 | 4 | M | qip-deepbrain | B125 | decision 33 |
| 651 | R12-EXPAND-6039 | 4 | M | qip-deepbrain | B125 | decision 33 |
| 652 | R12-TICK-2050 | 4 | M | qip-edge-node | B125 | decision 33 |
| 653 | R12-ASSET-1160 | 4 | M | qip-execution-engine | B126 | decision 33 |
| 654 | R12-EXPAND-6066 | 4 | M | qip-expansion | B126 | decision 33 |
| 655 | R12-DATA-8016 | 4 | M | qip-feature-dag | B126 | decision 33 |
| 656 | R12-QUANT-4050 | 4 | M | qip-kernel | B126 | decision 33 |
| 657 | R12-MODEL-1085 | 4 | M | qip-language-providers | B127 | decision 33 |
| 658 | R12-GCP-8105 | 4 | M | qip-ledgerd | B127 | decision 33 |
| 659 | R12-DATA-8112 | 4 | M | qip-storage | B127 | decision 33 |
| 660 | R12-TICK-2055 | 4 | M | qip-storage | B127 | decision 33 |
| 661 | R12-MODEL-10083 | 4 | M | qip-training | B127 | decision 33 |
| 662 | R12-AMBIENT-9029 | 4 | L | docs-or-infra | B128 | decision 33 |
| 663 | R12-DATA-8130 | 4 | L | docs-or-infra | B128 | decision 33 |
| 664 | R12-DATA-9053 | 4 | L | docs-or-infra | B128 | decision 33 |
| 665 | R12-REASON-3053 | 4 | L | docs-or-infra | B128 | decision 33 |
| 666 | R12-REASON-9005 | 4 | L | docs-or-infra | B129 | decision 33 |
| 667 | R12-TICK-9036 | 4 | L | docs-or-infra | B129 | decision 33 |
| 668 | R12-DATA-9052 | 4 | L | qip-mesh | B129 | decision 33 |

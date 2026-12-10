# Wave 1210: every open BUILD row, in the order it will be built

Owner, 2026-12-10: "I need this work fully complete can you prioritize each item tell me how much you can get done." This file is that order. `wave1210-priority.json` beside it is the machine-readable copy, and the lanes launch from it.

## How the order was set

Tiers follow the mandatory concerns in `.claude/rules/10-product-direction.md`: capital protection, risk controls and the paper-trading boundary first; then auditability and replay; then observability and delivery; then data and intelligence. Within a tier, rows that already carry recorded work go first, because they are nearest to closing; then smaller rows; then rows grouped by crate, so lanes running together edit different crates.

Effort is in points: S=1, M=2, L=4, XL=8. A lane holds at most 16 points, which is what lane B21 ran in one sitting. From 2026-12-04 to 2026-12-10 the wave attempted about 280 points against one weekly usage allowance.

## Tiers

| Tier | Concern | Rows | Lanes | Points |
|---|---|---|---|---|
| 1 | Capital protection, risk and the paper boundary (RISK, CAPITAL, EXEC, LEDGER, SEC, GOV) | 45 | 9 | 125 |
| 2 | Auditability, replay and the regional cell (FABRIC, EVENT, EVID, CONTRACT, RES, MESH, REFLEX) | 72 | 13 | 194 |
| 3 | Observability, delivery and coverage (OBS, CICD, COVERAGE, FINOPS, ARCH) | 41 | 9 | 140 |
| 4 | Data, models and intelligence (TICK, DATA, MODEL, WORLD, EXPAND, AMBIENT, REASON, QUANT, AGENCY, ASSET, COMMERCE) | 153 | 26 | 403 |

## What this order does not cover

The register also holds 354 OWNER rows (each waits on a ruling, a funded resource or a protected-file patch only the owner can give), 128 EXTERNAL rows (an outside party or a running deployment), 123 NOT-CLOSABLE rows (refused by the owner's own standing decisions) and 2 DEPLOY-READY rows. No build lane can close those. A BUILD row whose last clause turns out to need one of them is recorded STILL-PARTIAL with that clause named and moves to the matching class, as the wave1204 closure rule already does.

## Lanes

| Lane | Tier | Points | Crates | Rows |
|---|---|---|---|---|
| B22 | 1 | 14 | qip-acceptance, qip-risk | R12-SEC-10013, R12-GOV-10004, R12-RISK-3022, R12-SEC-10201, R12-SEC-9131, R12-SEC-9064, R12-RISK-4095 |
| B23 | 1 | 15 | qip-ai, qip-api, qip-risk, qip-tls | R12-RISK-9049, R12-SEC-9128, R12-RISK-4094, R12-RISK-4099, R12-CAPITAL-4086, R12-GOV-6116 |
| B24 | 1 | 16 | qip-api | R12-GOV-6125, R12-LEDGER-8139, R12-CAPITAL-4079, R12-CAPITAL-4088, R12-LEDGER-5004 |
| B25 | 1 | 16 | qip-api | R12-LEDGER-5010, R12-RISK-4112, R12-RISK-4114, R12-RISK-4115 |
| B26 | 1 | 16 | qip-brokers, qip-events, qip-execution-engine, qip-fabricd, qip-investment-agents | R12-EXEC-5071, R12-CAPITAL-5067, R12-EXEC-5080, R12-GOV-6126, R12-SEC-10031, R12-SEC-10054, R12-CAPITAL-3020 |
| B27 | 1 | 14 | qip-kernel, qip-ledgerd | R12-RISK-4096, R12-RISK-4116, R12-RISK-4121, R12-LEDGER-5006, R12-LEDGER-5022, R12-LEDGER-8138, R12-LEDGER-8141 |
| B28 | 1 | 14 | qip-capital, qip-ledgerd, qip-market-ingestion | R12-LEDGER-10114, R12-LEDGER-10185, R12-SEC-9065, R12-CAPITAL-4085 |
| B29 | 1 | 16 | qip-capital, qip-contracts, qip-edge, qip-edge-node | R12-CAPITAL-9047, R12-LEDGER-5014, R12-EXEC-1067, R12-GOV-6120 |
| B30 | 1 | 4 | qip-survival | R12-CAPITAL-7204 |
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
| B44 | 3 | 15 | qip-acceptance | R12-CICD-8030, R12-ARCH-10061, R12-CICD-10203, R12-CICD-8031, R12-CICD-9072, R12-CICD-9107, R12-COVERAGE-7168, R12-FINOPS-10138 |
| B45 | 3 | 14 | qip-acceptance | R12-OBS-7018, R12-COVERAGE-7162, R12-COVERAGE-7164, R12-COVERAGE-7174 |
| B46 | 3 | 16 | qip-acceptance | R12-ARCH-7139, R12-COVERAGE-7152 |
| B47 | 3 | 16 | qip-acceptance | R12-COVERAGE-7153, R12-COVERAGE-7182 |
| B48 | 3 | 15 | qip-agency, qip-api, qip-cli, qip-edge-node, qip-fastbrain | R12-CICD-8032, R12-FINOPS-10141, R12-COVERAGE-7193, R12-COVERAGE-7194, R12-OBS-9141, R12-OBS-7123, R12-COVERAGE-7186, R12-CICD-9116 |
| B49 | 3 | 16 | qip-api, qip-fabricd, qip-kernel | R12-CICD-10150, R12-COVERAGE-7150, R12-OBS-8082, R12-OBS-9163, R12-CICD-9115, R12-COVERAGE-5101 |
| B50 | 3 | 16 | qip-kernel, qip-observability | R12-COVERAGE-5106, R12-COVERAGE-5104, R12-COVERAGE-7178, R12-OBS-9161 |
| B51 | 3 | 16 | infra, qip-edge, qip-telemetry-drain, qip-web | R12-OBS-10059, R12-OBS-9143, R12-FINOPS-10134, R12-COVERAGE-7160, R12-OBS-9140 |
| B52 | 3 | 16 | qip-reasoning-engine, qip-twin | R12-COVERAGE-7181, R12-COVERAGE-7179 |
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

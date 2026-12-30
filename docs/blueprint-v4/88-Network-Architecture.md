# 88 — Network Architecture

Who may open a connection to whom, and what stops everyone else. The machine
is chosen in [87](87-Cloud-Infrastructure.md). Who the caller is belongs to
[19](19-Identity-Architecture.md), what the content may do to
[24](24-Data-Governance.md) and [89](89-Security-Architecture.md).

## 1. Verdict

- **One way in, nine ways out, and everything else refused.** That is the
  whole network of Version A. Class `CONSOLIDATE`, priority `P0`, Phase 1.
- **Keep the egress proxy exactly as it is designed.** The caller cannot name
  a host. It picks a local port, and the port has one meaning, written in one
  reviewed file [V]. That is stronger than a filter over names. `KEEP`.
- **An exit opens when its capability is switched on, and not before.** The list
  names seven hosts and Version A needs three. Two of the other four accept any
  path [V]. `IMPROVE`, `P1`.
- **On `main`, the gate that forces callers through the proxy misses the one
  adapter that can place an order.** Five source files call
  `require_loopback_egress`; that adapter does not [V]. Pull request 370 adds
  the call, before the credential is read [V: read there, not run here]. Merge
  it. Moving the adapter (`Q-77`) is still wanted. `IMPROVE`, `P0`.
- **On one machine, keyless identity belongs to the machine and not to the
  process.** Any program that can reach the metadata address can ask for the
  machine's token. The host firewall must close that address to every user but
  one. `ADD`, `P0`.
- **Do not run** a mesh, a private interconnect, a public load balancer or
  thirteen zones for one machine.

## 2. What exists today

| Thing | Path | State | Note |
|---|---|---|---|
| A reverse proxy whose port decides the destination | `infrastructure/egress/envoy.yaml` | TESTED as configuration | Seven named hosts: file storage, a warehouse, a regional model platform, two hosts of a quantum vendor, one public currency feed and one model vendor. No venue [V] |
| A refusal of host names that contain "venue", "broker" or "exchange", and of wildcards | `modules/egress-proxy/variables.tf` | TESTED as a plan | A word match. A broker whose name has none of the three words would pass it. The closed list in the `egress` suite is the control that binds [V] |
| A gate that admits only `http://127.0.0.1:<port>` | `qip-transport`, `http.rs` | TESTED | Used by the connector feed, the telemetry client and three service binaries [V] |
| Thirteen zones, denied by default in both directions | `modules/trust-zones` | TESTED as mocked plans | Four hold a workload. Its own page says nine hold nothing, and that a zone with nothing in it constrains nothing [V] |
| Five networks, and a sixth behind a flag | `modules/network` | TESTED as mocked plans | |
| A node with no venue rule in shadow mode | `modules/execution-node/main.tf` | IMPLEMENTED | "Not a disabled route, not a route behind a flag" [V] |
| A front door with no address, certificate or load balancer | `modules/iap-run`, ADR 0095 | Applied in development, now down | |
| The portal checks the door's signed statement again | `frontend/portal/src/lib/server/iap.ts` | IMPLEMENTED | It ignores the unsigned convenience headers [V] |
| A development sandbox that can reach five package registries and nothing else | `scripts/agent-egress.mjs`, ADR 0117 | TESTED | Only for lanes sent to `agent-sandbox.yml`. Ordinary sessions use their vendor's network policy |

## 3. Design

### 3.1 The flows of Version A

```mermaid
flowchart TB
    PHONE["Owner's device"] -->|"the one entrance"| DOOR["Identity-aware door"]
    DOOR --> PORTAL["Portal"]
    PORTAL -->|"private address, one port, encrypted"| API
    subgraph HOST["The machine: no public address, no public listener"]
        API["qip-hq"] -->|"local socket"| DB[("PostgreSQL")]
        JOBS["Jobs"] -->|"local socket, own role"| DB
        READER["Reader: parses outside bytes"] -->|"files"| JOBS
        BOX["Sandbox: no network"] -->|"files"| JOBS
        API --> PX["Egress proxy: the only user that may dial out"]
        JOBS --> PX
        READER --> PX
        FETCH["Secret fetcher: the only user that may reach the metadata address"]
    end
    PX -->|"six named hosts"| WORLD["Outside"]
    PX -->|"files, backups"| CLOUD["Provider network"]
    FETCH -->|"secrets, short-lived tokens"| CLOUD
```

### 3.2 The entrance

One. The owner signs in at the provider's door with a passkey. The portal
verifies the door's signed statement and calls the API on a private address.
The API verifies the portal, and an approval verifies the owner's signature
([86](86-Autonomy-Authorization.md)). No step trusts the one before it because
of where it sits. The in-tree server can already serve that hop encrypted
(`bind_tls` in `qip-transport`) [V].

Mail and feeds are polled. Nothing is pushed to the machine, so no vendor, bank
or broker ever needs an address for it.

### 3.3 The exits

| Exit | Who uses it | What it may send | Today |
|---|---|---|---|
| One model vendor | The gateway | Prompts, up to the class its tier may read (`OD-12`); one path, POST | On the list |
| Public filings | Reader | A query, with a declared agent, at most ten a second (`R-23`); GET | New |
| Public currency rates | Reader | A query; one path, GET | On the list |
| Mailbox | Reader | Nothing; read-only scope ([18](18-Email-Management.md)) | New |
| Notices to the owner | One sender | A subject without content ([95](95-Mobile-Command-Center.md)) | New |
| Heartbeat | One timer | That the machine is alive ([91](91-Observability-SRE.md)) | New |
| Files and backups | Jobs | Raw files; encrypted backups ([92](92-Disaster-Recovery.md)) | On the list |
| Secrets and tokens | Secret fetcher | Nothing | Provider network, no proxy |
| Images | The deployer | Nothing | Provider network, no proxy |

The fetcher hands the backup job a short-lived token as a file, so no other
program needs the metadata address. Leaving the list: the warehouse, the
regional model platform and both quantum hosts. Never on it in Version A: a
venue, a broker, a bank, a lender, a marketplace page, a blockchain node.

**Adding an exit** is a change to one committed file, at `L4`. It names the
capability, the host, the method, the path, the data class that may leave, a
daily byte cap, the licence record of the source, and a date on which it is
removed unless renewed. There is no interface that adds one at run time.

### 3.4 What stops an order from leaving

The type system and the ceiling come first ([39](39-Paper-Trading.md)). These
are the barriers behind them, and where each one holds.

| Barrier | One machine in the cloud | The low-cost host | Today |
|---|---|---|---|
| 1. The program contains no order-entry adapter | Yes | Yes | No. The cell's binary contains it (`Q-77`) |
| 2. Every outbound address must be the local proxy | Yes | Yes | Not for this adapter on `main`; written in pull request 370 |
| 3. The proxy has no listener for a venue | Yes | Yes | Holds [V] |
| 4. The host firewall lets only the proxy's user out | Yes | Yes, if nobody edits it | Not built |
| 5. The provider's network denies by default | Yes | No | Holds for the Terraform node only [V] |

Barriers 1 and 2 travel with the program, so they hold wherever `OD-18` puts
it. That is why they come first. Barrier 5 is worth having and must never be
the only one.

### 3.5 Segmentation, by zone and by version

| Zone ([102](102-Service-Catalog.md)) | May open in Version A | May never reach |
|---|---|---|
| Reader | The proxy's ports for public sources and mail | Money and authority schemas, secret files, the metadata address |
| Builder | Jobs: the database by their own role, and the model port. Sandbox: nothing | Secrets; the outside, except through the proxy |
| Money, simulated | Nothing: the exchange is in the same process | Any socket |
| Kernel | The database; the notice and heartbeat ports | Text from outside |

| Version | Shape |
|---|---|
| A | One network, one machine, separation by system user, database role and local socket |
| B | Three processes with an identity each; the database on a private address; staging in a project of its own |
| C | One project for each owned company's connections, which reads outward and only appends inward. No path between two companies. The zone model that is built and off is switched on here, if five services exist to put in it |

## 4. Contracts

| Event | Emitted by | Payload | Consumers |
|---|---|---|---|
| `evt.gov.egress-refused.v1` | `svc.sec.policy` | system user, run id, destination or port asked for, count in the window | `svc.eng.healing`, `svc.obs.slo` |

| Method and path | Purpose | Level | Payload |
|---|---|---|---|
| `GET /v1/gov/egress-rules` | The exits in force, their owners, volumes and end dates | L1 | none in; rows and bytes used out |

| Table | Key columns | Owner | Classification |
|---|---|---|---|
| `gov.egress_rule` | capability, host, method, path_prefix, max_data_class, daily_byte_cap, licence_ref, review_by, file_hash | `svc.sec.policy` | internal |

The table is loaded from the committed file at start-up, for reading only. A
hash that differs from the file the proxy runs stops the process.

## 5. Brief coverage

Section 40 of the brief is shared. This document answers these items; the rest
of its list is in [89](89-Security-Architecture.md) section 5.

| Item | Where |
|---|---|
| Zero trust | Section 3.2: each hop verifies the last |
| Network segmentation | Section 3.5 |
| Encryption | In transit: at the door, on the private hop and from the proxy outward. Plain text exists on the loopback address of one machine only |
| Agent isolation | An agent's tools have the network of the process that runs them. Agent-written code runs in the sandbox, which has none |

## 6. Controls and authorization

| Act | Level |
|---|---|
| Read the list and its volumes | L1 |
| Block an exit, or lower a cap | L3 |
| Add or widen an exit | L4, with a data class and an end date |
| Add an entrance | L5 |
| Add a venue, broker or bank host | Refused. It is part of Door 3 or Door 4, which are closed |

Failure is closed. If the proxy stops, nothing leaves: work waits, the
heartbeat stops with it, and that is how the owner finds out. A refused
connection is an event, because a program that tries to leave by another way
is either broken or compromised.

## 7. Cost and value

The proxy is one small process. The address translation is the 6 dollar line
in [87](87-Cloud-Infrastructure.md). Reading the list takes a minute because
it has nine rows, and that is the real saving over thirteen zones. Value: a
poisoned document or a compromised package that wants to send data out finds
no address to send it to. Stop condition: an exit unused for 90 days is
removed.

## 8. Validation

Nothing in section 3 has been built. The proxy and its suite exist and this
review read them; it did not run the suite. `the_proxy_offers_no_route_to_a_venue_and_cannot_carry_an_order`
and `every_listener_binds_loopback_and_only_the_destination_listeners_are_exposed`
are in `qip-acceptance` today [V]. Pull request 370 brings
`an_adapter_cannot_be_built_for_an_address_off_the_loopback_proxy`. To add:

- `only_the_proxy_user_can_open_an_outbound_connection`
- `only_the_secret_fetcher_can_reach_the_metadata_address`
- `the_sandbox_cannot_resolve_a_name`
- `the_egress_table_equals_the_file_the_proxy_runs`
- `every_exit_names_a_data_class_and_an_end_date`
- On the machine, monthly: each system user tries an address outside the list,
  a name look-up and the metadata address. The expected answer is nine
  successes for the right users and a refusal for every other pair.

A mutation that lets the sandbox user out must fail the monthly probe and not
only a text check.

## 9. Risks and open questions

| Risk | Effect | Control |
|---|---|---|
| An allowed host carries data out: a prompt, a file name, a query | A leak through a door we opened | The data class and byte cap per exit; `F33`, `F37` and `F46` in [97](97-Failure-Scenarios.md) |
| The proxy sees every request in clear text | A compromise of it is a compromise of all nine exits | No identity, no secret of its own, no shell, no header in its log [V] |
| A vendor changes its host name | An exit fails | It fails loudly; the fix is a reviewed line |
| Name look-ups carry data out | A slow leak nobody logs | Only the proxy may resolve, and only listed names |

| ID | Question | Who answers | Blocks |
|---|---|---|---|
| Q-354 | Can the provider's firewall match host names at this price, or only address ranges? With ranges, "port 443 anywhere" is all it can say, and the proxy is the only control by name | The Phase 1 session, from the provider's documentation | Barrier 5 |
| Q-355 | When does the loopback gate on the order-entry adapter reach `main`? It is written and tested in pull request 370 and need not wait for `Q-77` | Owner | Phase 0 |
| Q-356 | On the low-cost host there is no private network between portal and machine. Does the machine dial out to a tunnel, and whose? | The owner, only if option 2 is chosen | `OD-18` |

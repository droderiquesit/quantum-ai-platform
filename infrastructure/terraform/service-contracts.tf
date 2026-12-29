# The service contract for every cloud service the Cloud Run catalogue cannot
# hold (R12-ARCH-10061): the portal and OpenObserve, whose deployed shape is a
# RunService manifest under `infrastructure/gitops/envs/<env>/`; the VM and
# cluster workloads declared by Terraform modules (execution nodes, the event
# fabric broker, ledgerd, the GitOps control plane, the Vertex AI module); and
# every managed store `modules/data` can create. Each entry carries the same
# four contract fields as a `cloud_run_catalogue` entry: who owns its state,
# how it scales, what it does when a dependency is gone, and what it connects
# to upstream and downstream. `infrastructure.rs` parses this map and refuses
# any entry that leaves one blank. The long-form record is
# `infrastructure/workload-register.json`; this map is the root's own copy so
# no service sits outside the four-field check.
#
# In a file of its own and not in `catalogue.tf`: that file is what Cloud Run
# runs, and `workload_identity.rs` refuses it the execution node's name so the
# order path can never be listed there. A description of the node beside the
# catalogue would have cost that check its meaning.
locals {
  outside_catalogue_service_contracts = {
    portal = {
      state_owner   = "none durable: browser sessions are sealed cookies any instance verifies (ADR 0019), and while no Identity Platform key is wired the fallback account store is per-instance memory; the service holds no trading or risk state"
      scaling       = "none: exactly one instance (min 0, max 1) while the on-disk account fallback is per instance; raising the ceiling needs Identity Platform wired"
      degraded_mode = "a cold or lost instance loses its in-memory account store while sealed sessions survive; with qip-api unreachable the console renders nothing and submits nothing because it has no order control"
      connections   = "upstream: an operator's browser over HTTPS behind Cloud Run IAP, which is the only invoker; downstream: qip-api over HTTPS REST and server-sent events with the viewer bearer token over the console subnet's private egress"
    }
    openobserve = {
      state_owner   = "none durable: OpenObserve's own local-mode store on the instance disk (ZO_LOCAL_MODE=true, ZO_LOCAL_MODE_STORAGE=disk, ADR 0028 decision 4); the manifest mounts no volume and each instance keeps its own store"
      scaling       = "none: exactly one instance (min 0, max 1) while the store is local on disk; a second instance would be a second store"
      degraded_mode = "a cold start or lost instance loses every dashboard and local store; no catalogue entry or manifest sets QIP_OPENOBSERVE_URL, so nothing exports to it and its loss removes a dashboard and no decision"
      connections   = "upstream: an operator through the authenticated management-zone service once its front door exists (ADR 0033), and the platform's OTLP drains once a collector is deployed (R12-OBS-10089); downstream: none (no sanctioned path enters the management zone, ADR 0028 decision 5)"
    }
    execution_nodes = {
      state_owner   = "each node itself: books, features and risk state live in the qip-edge-node process and rebuild from the feed on restart, its hash-chained journal is on the boot disk at /var/lib/qip/journal, and the disk is labelled qip_journal=true so the regional snapshot schedule covers it"
      scaling       = "fixed per cell: zero or one machine per entry in execution_nodes (empty in every committed environment), in a zonal managed instance group whose update policy surges one, waits for health and retires the old machine; not autoscaled by load"
      degraded_mode = "with the centre unreachable the node keeps deciding inside its last signed envelope and narrows size as policy slots age; a lost node is replaced from the group and its journal restored from the snapshot; an unreadable halt flag halts it"
      connections   = "upstream: the centre's signed policy payloads, capital envelopes and halts over the in-tree mesh, the operator's halt flag file, and the simulated venue in process; downstream: the event fabric over mutual TLS when configured, the egress proxy on loopback, and object creation on the evidence bucket when named"
    }
    event_fabric_broker = {
      state_owner   = "qip-fabricd, sole writer of every partition's batch chain (ADR 0100 section 2), journalling to its own persistent disk attached as qip-journal at /var/lib/qip/journal; the managed log lives in the fabric_log Spanner database when that switch is on"
      scaling       = "disabled by default (event_fabric_broker is null in every environment); when set, one machine from the module template on one stable address, not an instance group, because RF1 admits no second writer or surge replacement"
      degraded_mode = "a lost broker is that region's fabric gone until the machine returns with its journal disk because RF1 has no replica to fail over to; producers keep every record in their spool until the broker reports it archived"
      connections   = "upstream: event-fabric producers and consumers through the SRV record and the HTTP/1.1 client inside the VPC on port 9200; downstream: the journal block device and, when enabled, its own fabric_log database on the shared Spanner instance"
    }
    ledgerd = {
      state_owner   = "qip-ledgerd, sole writer of the ledger chain of double-entry postings for fills (ADR 0100 section 2), in its archive under /var/lib/qip/ledger on its own persistent disk; the postings are derived from the fabric P1 stream and a lost archive is rebuilt by replay, while Spanner positions is the store of record when enabled"
      scaling       = "disabled by default (ledgerd is null in every environment); when set, exactly one google_compute_instance and deliberately not an instance group, because a group's surge would run a second writer of the ledger chain"
      degraded_mode = "a stopped ledger stops posting and nothing else: producers and the broker retain P1 outcomes, the ledger resumes from its consumer group position, and a fill whose simulated flag is not true parks that cell rather than posting"
      connections   = "upstream: the event-fabric broker as consumer group qip-ledgerd reading P1 outcomes, and ledger readers on its stable internal listen port 8090; downstream: the archive disk, and its positions database on Spanner through its own egress route"
    }
    gitops_control_plane = {
      state_owner   = "this repository: desired state is infrastructure/gitops/envs/<env>/ and the cluster holds no platform state; its etcd holds the GitHub App private keys as Kubernetes Secrets encrypted with a key in the environment's own ring"
      scaling       = "managed autopilot: one GKE Autopilot cluster per environment that sets gitops_enabled, running three controllers and no qip image, with no node pool to size"
      degraded_mode = "with the cluster stopped or unreachable nothing reconciles: no revision is created and none is changed; no trading binary runs on it and none calls it"
      connections   = "upstream: this Git repository read by Argo CD and Kargo over HTTPS as GitHub Apps, and workflows through the fleet's Connect gateway; downstream: Google Cloud APIs as Config Connector's service account, which creates every Cloud Run revision"
    }
    vertex_ai = {
      state_owner   = "none in use: the module declares a Vertex AI metadata store and a serving endpoint only where enable_vertex_ai is true, and it is false in every environment"
      scaling       = "disabled behind a flag no environment sets; nothing is provisioned"
      degraded_mode = "absent by default: training runs in process in qip_training::local and needs none of it, so its absence degrades nothing"
      connections   = "upstream: none (qip-training's Vertex port has no client, no credential and no egress path); downstream: none"
    }
    spanner = {
      state_owner   = "qip-ledgerd is the sole writer of the positions database and qip-fabricd the sole writer of the fabric_log database, each on the one Enterprise Plus instance qip-env-global; the ledger archive is rebuilt by replay from the fabric P1 stream"
      scaling       = "managed autoscaling between spanner_min_processing_units and spanner_max_processing_units (whole nodes, floor at least 1000), targeting 65 percent high-priority CPU and 90 percent storage; nam3 placement with the leader in us-east4; disabled while enable_spanner is false in every committed environment"
      degraded_mode = "a regional loss in nam3 fails the leader over to the other read-write region while data stays in the United States; seven-day version retention and scheduled backups allow point-in-time recovery; with enable_spanner false qip-fabricd runs without the managed log and qip-ledgerd refuses to start"
      connections   = "upstream: qip-ledgerd commits postings through its own egress route and qip-fabricd leases and commits batches over the VPC; downstream: none (no public address), and only those two identities hold roles on their own databases"
    }
    bigquery = {
      state_owner   = "the research warehouse dataset qip-env_research and its resolved_outcomes table, Terraform-owned schema under the warehouse KMS key, kept with no default expiry because research aggregates are source of truth"
      scaling       = "BigQuery serverless capacity with no provisioned slots; the dataset is created only while enable_bigquery is true, which no committed environment sets"
      degraded_mode = "disabled by default: the deep brain stages a batch in the regional segment bucket and offers it again when the warehouse cannot take it, never silently dropping a grade; a requested but incomplete warehouse configuration is a refusal at start"
      connections   = "upstream: qip-deepbrain stages resolved outcomes through Cloud Storage and loads them with a BigQuery job; downstream: research reads and the qip_mesh BigQuery adapter read the resolved_outcomes table"
    }
    cloud_storage = {
      state_owner   = "the Google Cloud Storage buckets modules/data and the root declare (event archive, model artifacts, regional segments, simulation, ledger exports), under per-bucket CMEK keys; versioning and locked retention keep the event archive immutable"
      scaling       = "managed object storage with no capacity to size; lifecycle rules move market history to colder classes and delete transient ticks past their window while internal history and metadata are kept"
      degraded_mode = "with enable_cloud_storage false every workload runs on its in-memory or local store and no object is written; an object read or write failure fails the operation closed and is reported on the cycle line rather than silently skipped"
      connections   = "upstream: qip-deepbrain, qip-api, qip-fabricd, qip-edge-node and the ledger export job write their own prefixes under objectCreator grants; downstream: the same workloads and the research warehouse staging read their prefixes under objectViewer grants"
    }
    alloydb = {
      state_owner   = "the qip-env-records operational-records cluster and its primary instance, encrypted under the records KMS key, with continuous backup and 14-day point-in-time recovery"
      scaling       = "one primary instance with 4 vCPUs and no autoscaler or read replicas; created only while enable_alloydb is true, which no committed environment sets"
      degraded_mode = "disabled by default and no storage adapter opens it; with the flag off the platform runs on its memory, local or engine store and nothing depends on the cluster"
      connections   = "upstream: workloads reach it over private services access only, with no public IP; downstream: none, and no workload identity is granted a role on it because no adapter is wired"
    }
    bigtable = {
      state_owner   = "the qip-env-timeseries instance with one SSD cluster per zone (primary in the environment region's zone a, secondary in zone b) for tick and order-book history, replicated between clusters; app profiles pin the ingest writer to the primary and lag-tolerant reads to multi-cluster routing"
      scaling       = "one node per cluster (min_nodes and max_nodes both one, CPU target 60), pinned by decision 33.139; created only while enable_bigtable is true, which no committed environment sets"
      degraded_mode = "a zonal outage leaves the surviving cluster readable for multi-cluster profiles while ingest pinned to the primary stops until it returns; with the flag off the platform runs on its memory, local or engine store and nothing depends on the instance"
      connections   = "upstream: the fabric sink writer and replay read through the ingest profile on the primary; downstream: research and dashboards read through the serve profile, bulk training scans through the batch profile on the secondary"
    }
    memorystore = {
      state_owner   = "nothing durable: the qip-env-cache Redis instance is Standard HA with persistence disabled by design so a cache that survived a restart can never be mistaken for a source of record"
      scaling       = "one 4 GB Standard HA instance, no sharding or autoscaler; created only while enable_memorystore is true, which no committed environment sets"
      degraded_mode = "a restart or loss discards every cached value and the platform recomputes it from its stores; with the flag off the platform runs on its memory, local or engine store and nothing depends on the cache"
      connections   = "upstream: a workload reaches it only over private services access with authentication, and transit encryption is off unless the flag turns it on because the in-tree plaintext RESP client cannot reach the proxied form; downstream: none"
    }
  }
}

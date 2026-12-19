# The GitOps control plane (ADR 0036): one GKE Autopilot cluster per
# environment that runs three controllers and no trading binary.
#
# ADR 0024 retired the GKE runtime because the platform's binaries do not
# need a scheduler: every warm binary is a Cloud Run service and the
# execution node is a bare machine. ADR 0036 brings back a cluster for one
# reason only — Argo CD, Kargo and Config Connector are Kubernetes
# controllers and have nowhere else to run — and it is shaped so that the
# reason cannot quietly widen:
#
#   * private nodes and a private endpoint, reachable from the management
#     trust zone's range and nowhere else. There is no public address to
#     harden because there is none at all; a workflow reaches the API server
#     through the fleet's Connect gateway, which is a Google API call and not
#     a route into the VPC.
#   * Autopilot, so there is no node pool for a person to schedule a
#     `qip-*` image onto by hand, and every Pod is admitted by the same
#     Binary Authorization policy the Cloud Run services are — the project
#     policy, one rule, no exemptions. A controller image runs here only
#     after `vendor.yml` mirrored and attested it.
#   * Config Connector installed by the bootstrap, as a vendored operator
#     manifest under infrastructure/gitops/bootstrap/config-connector-operator,
#     rather than by a Helm or Kubernetes provider — so the provider set
#     stays `google`/`google-beta` and `scripts/check-terraform-providers.sh`
#     has nothing new to refuse. ADR 0036 wrote "installed as the GKE
#     addon"; the API refused that on the first apply of this module
#     (infra.yml runs 34 and 35, 2026-09-05: `addons {"config-connector"}
#     are not supported for Autopilot clusters`), and Autopilot is the
#     property that keeps a `qip-*` image off the cluster, so the addon is
#     what gave way. This header used to repeat the ADR's sentence; it was
#     false for as long as this module existed.
#   * etcd encrypted with a key in the environment's own ring, because the
#     cluster holds the two GitHub App private keys as Kubernetes Secrets
#     (decision 3), and a Secret at rest in an etcd Google encrypts with a
#     key Google holds is a secret one identity short of being ours.
#
# Nothing in this module ever runs a `qip-*` image, and the acceptance suite
# refuses a Pod spec that names one. The three identities below are the whole
# of what the cluster may do to Google Cloud, and each holds the narrowest
# grant that performs its one job.

terraform {
  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 6.12"
    }
  }
}

locals {
  prefix = "qip-${var.environment}"
  name   = "${local.prefix}-control-plane"

  # The four addresses of the restricted VIP, the same ones
  # `modules/network`'s `googleapis.com` zone answers with. Repeated here
  # rather than exported from that module because two private zones with
  # different names carry them, and a zone's records belong beside the zone.
  restricted_vip = ["199.36.153.4", "199.36.153.5", "199.36.153.6", "199.36.153.7"]

  # The two private registry zones, as a DNS suffix keyed by the name its zone
  # takes. A local rather than a literal inline on the zone resource, because
  # the two record sets below have to iterate the same keys and the only
  # source of keys that survives every command `infra.yml` runs is the
  # configuration itself. See the record sets for what that cost.
  registry_zones = {
    "pkg-dev" = "pkg.dev."
    "gcr-io"  = "gcr.io."
  }

  # The Kubernetes service accounts that act as each Google identity, as
  # Workload Identity members. Each is `namespace/name` of a controller the
  # bootstrap installs; a binding for a KSA that does not exist grants
  # nothing, so an unlisted controller cannot borrow an identity.
  workload_identity_members = {
    kcc = ["cnrm-system/cnrm-controller-manager"]
    # The repo-server is what clones with the App credential; the proving
    # hook (decision 7) reads the serving revision back as the reconciler.
    # The hook's service account lives in `qip-run` beside the RunService
    # manifests it proves — infrastructure/gitops/envs/<env>/kustomization.yaml
    # sets that namespace on everything in the directory — and a binding
    # written for the wrong namespace grants nothing, silently.
    argocd = ["argocd/argocd-repo-server", "qip-run/qip-prove-serving"]
    # The controller runs the Warehouse's discovery against the registry and
    # the promotion's git push.
    kargo = ["kargo/kargo-controller"]
  }

  wi_bindings = merge([
    for identity, members in local.workload_identity_members : {
      for member in members : "${identity}:${member}" => {
        identity = identity
        member   = "serviceAccount:${var.project_id}.svc.id.goog[${member}]"
      }
    }
  ]...)
}

# --- the etcd key -------------------------------------------------------------

# Symmetric, in the platform's ring, rotated. The GKE service agent encrypts
# and decrypts with it; nothing else is granted on it.
resource "google_kms_crypto_key" "etcd" {
  name     = "${local.name}-etcd"
  key_ring = var.key_ring_id
  purpose  = "ENCRYPT_DECRYPT"

  # Ninety days, like the secrets key. Every version stays valid for what it
  # encrypted, so a rotation is a new version and never an outage.
  rotation_period = "7776000s"

  # Destroying the key makes every Secret in etcd unreadable at once, and the
  # failure appears on the next control-plane restart rather than now.
  lifecycle {
    prevent_destroy = true
  }

  labels = var.labels
}

# The GKE service agent, by project number. Without this the cluster create
# fails after the network peering exists, naming a key the agent cannot use.
resource "google_kms_crypto_key_iam_member" "gke_uses_etcd_key" {
  crypto_key_id = google_kms_crypto_key.etcd.id
  role          = "roles/cloudkms.cryptoKeyEncrypterDecrypter"
  member        = "serviceAccount:service-${var.project_number}@container-engine-robot.iam.gserviceaccount.com"
}

# --- the cluster --------------------------------------------------------------

resource "google_container_cluster" "control_plane" {
  # The key grant before the cluster that needs it: Terraform infers no
  # dependency from a key *name* in `database_encryption`. The fleet grant
  # for the same reason: the `fleet` block below registers a membership as
  # the caller, and Terraform infers nothing from that either. Both are
  # consumed by the one create call, so both must exist before it — and
  # IAM propagation being what it is, a binding created seconds before the
  # call can still be refused; a second `up` then finds it held.
  #
  # And the node's route to its own control plane, for the same reason with
  # the opposite cost: Terraform infers nothing from a firewall rule, the
  # create call waits up to forty minutes for a node that cannot register
  # without it, and a create that fails leaves the cluster tainted behind
  # `deletion_protection` — which is a person's decision to clear, not a
  # second `up`. infra.yml run 37 is what that looks like; the rule below
  # says why.
  depends_on = [
    google_kms_crypto_key_iam_member.gke_uses_etcd_key,
    google_project_iam_member.infra_registers_fleet,
    google_compute_firewall.nodes_reach_control_plane,
  ]

  project  = var.project_id
  name     = local.name
  location = var.region

  # Autopilot: no node pool to schedule onto by hand, and every Pod admitted
  # by the project's Binary Authorization policy.
  enable_autopilot = true

  network    = var.network_id
  subnetwork = var.management_subnet_id

  # VPC-native, with the Pod and Service ranges chosen by GKE inside the
  # management subnet as GKE-managed secondary ranges. Named ranges would be
  # two more CIDRs in the tfvars for a cluster nothing routes to by Pod
  # address; the primary range is the one every firewall rule names, and
  # egress to the internet is masqueraded to it by the node.
  ip_allocation_policy {}

  # A cluster deleted by a plan nobody read takes every controller and both
  # App keys with it. Removing one is a deliberate two-step by a person.
  #
  # And "two-step" means two applies, not two commits, which one commit on
  # 2026-09-13 got wrong for about an hour. The provider enforces this flag
  # from the value **in state** at delete time ("will only succeed if this
  # field is false in the Terraform state"), so writing `false` here does
  # nothing to a cluster whose state still says `true` — and a tainted
  # cluster (run 37's, whose create failed after thirty-eight minutes
  # waiting for a node that could not reach its endpoint) is only ever
  # planned as a replace, never as the in-place update that would carry
  # `false` into state first. Flip this and dispatch `up`, and the plan
  # reads cleanly and the apply refuses the destroy half of the replace with
  # the flag's own error. The same fact runs the other way: restoring `true`
  # in a file protects nothing until an apply writes it back into state.
  #
  # So the literal stays `true`, and a tainted cluster is cleared by a
  # person with state access — `terraform state rm` of this address and a
  # `gcloud container clusters delete` of the cluster it named, after which
  # the next `up` is a plain create and this flag is never consulted. ADR
  # 0040 decision 11 records that, and why this is not a module input: an
  # input is a switch a later tfvars can throw with nobody deciding
  # anything, which is exactly what
  # `a_cloud_run_service_cannot_be_deleted_by_a_plan_nobody_read` refuses in
  # `modules/cloudrun`.
  #
  # It was flipped to `false` on 2026-09-20 for one apply and is restored
  # here. The round trip is worth a note, because the two-apply rule above
  # was exercised for real: run 53's `up` carried `false` into state as an
  # in-place update (`~ deletion_protection = true -> false`, `0 added, 1
  # changed, 0 destroyed`), and run 55's targeted destroy then took the
  # cluster, which it could not have done from the file alone.
  #
  # The cluster is being rebuilt, and this literal is restored *before* that
  # rebuild rather than after it, which is the ordering that matters: a
  # cluster created while this reads `false` is unprotected from its first
  # minute, and nothing would say so.
  deletion_protection = true

  # Private in both directions. The endpoint has no public address at all,
  # rather than one behind an allowlist, and the only range that may reach
  # the private one is the management zone's — which is where an operator's
  # bastion would be, and where nothing is today.
  private_cluster_config {
    enable_private_nodes    = true
    enable_private_endpoint = true
    master_ipv4_cidr_block  = var.master_ipv4_cidr_block

    master_global_access_config {
      enabled = false
    }
  }

  master_authorized_networks_config {
    gcp_public_cidrs_access_enabled = false

    cidr_blocks {
      cidr_block   = var.management_subnet_cidr
      display_name = "management trust zone"
    }
  }

  # Workload Identity, so a controller's Kubernetes service account acts as
  # exactly one Google identity below and holds no key of its own.
  workload_identity_config {
    workload_pool = "${var.project_id}.svc.id.goog"
  }

  release_channel {
    channel = "REGULAR"
  }

  # The Gateway API, which is what puts a load balancer in front of Argo CD
  # and Kargo without any of this module knowing their hostnames.
  #
  # `CHANNEL_STANDARD` installs the `gateway.networking.k8s.io` CRDs and the
  # GKE controller that reconciles a `Gateway` into a Google load balancer.
  # Without it a `Gateway` object is a document the API server does not
  # recognise, and `kubectl apply` fails on a missing kind rather than on
  # anything a reader would connect to load balancing.
  #
  # Enabling the API creates no load balancer and opens no path: a Gateway
  # has to be applied, and the one this platform applies terminates behind
  # Identity-Aware Proxy. What this line does is make that possible at all.
  gateway_api_config {
    channel = "CHANNEL_STANDARD"
  }

  # The same project policy every Cloud Run revision is evaluated against
  # (modules/binaryauthorization): deny by default, admit what the attestor
  # signed. `PROJECT_SINGLETON_POLICY_ENFORCE` is the only value that
  # evaluates a policy at all; `DISABLED` is the implicit-allow ADR 0024's
  # GKE runtime discovered it had.
  binary_authorization {
    evaluation_mode = "PROJECT_SINGLETON_POLICY_ENFORCE"
  }

  # No `addons_config` for Config Connector. There was one — `enabled = true`
  # under `config_connector_config` — and the API refused the whole create
  # with it: `addons {"config-connector"} are not supported for Autopilot
  # clusters` (infra.yml runs 34 and 35, 2026-09-05). The operator is a
  # vendored manifest the bootstrap applies (infrastructure/gitops/bootstrap/
  # config-connector-operator), then the one `ConfigConnector` object naming
  # the identity, and every `RunService` under infrastructure/gitops/envs/ is
  # reconciled by it. Nothing about the provider set changed: the operator
  # is `kubectl apply` of reviewed bytes, like the three controllers beside
  # it, and not a `kubernetes` or `helm` provider.

  # etcd under the platform's key. See the header.
  database_encryption {
    state    = "ENCRYPTED"
    key_name = google_kms_crypto_key.etcd.id
  }

  # Registered to the project's fleet, which is what the Connect gateway
  # routes through. A private endpoint is unreachable from a GitHub runner
  # by construction; the gateway is the one path in that is an
  # authenticated Google API call rather than a route into the VPC.
  fleet {
    project = var.project_id
  }

  # Every node carries the management zone's tag, so the zone's default deny,
  # its Google-APIs rule and its one egress allowlist are the rules that bind
  # the controllers' traffic — plus the two rules under "what a node needs"
  # below, which the zone cannot write because it does not know the
  # endpoint's range. A node without the tag is a node outside every zone.
  node_pool_auto_config {
    network_tags {
      tags = [var.management_network_tag]
    }
  }

  cluster_autoscaling {
    auto_provisioning_defaults {
      service_account = google_service_account.nodes.email
    }
  }

  resource_labels = var.labels

  lifecycle {
    precondition {
      condition     = var.master_ipv4_cidr_block != null
      error_message = "gitops_enabled is true and no master_ipv4_cidr_block was given. The control plane's endpoint needs a /28 of its own that overlaps no subnet; set gitops_master_ipv4_cidr_block in the environment's tfvars."
    }
  }
}

# --- what a node needs that the zone's deny refuses ---------------------------
#
# The management zone's `deny_egress` (modules/trust-zones, priority 65000,
# `0.0.0.0/0`, every protocol) binds every node through the tag above, and
# the zone opens exactly two things: TCP 443 to the restricted VIP and TCP 443
# to GitHub's ranges. A GKE node needs a third, and the zone cannot name it
# because the endpoint's /28 is this module's input and not the zone's: the
# kubelet registers with, and every credential on the node is issued by, the
# API server at the second address of `master_ipv4_cidr_block`, which is
# outside the VPC — a peered range Google holds — so the packet leaves the
# node, meets the zone's deny, and is dropped with nothing on the node to
# say so except a timeout.
#
# That is infra.yml run 37 (2026-09-05, `dev` `up` on 3848a89): the create
# waited thirty-eight minutes and failed with `All cluster resources were
# brought up, but: only 0 nodes out of 1 have registered`. The node's serial
# log said the same thing three ways — `failed to get node info: node ...
# not found`; `unable to lock file, error: context deadline exceeded`; and
# `Post https://10.0.36.2/api/v1/namespaces/default/events: getting
# credentials: exec: executable /home/kubernetes/bin/gke-exec-auth-plugin
# failed with exit code 1 ... Client.Timeout exceeded while awaiting
# headers`. Every address in the log is `10.0.36.2`, the endpoint; nothing
# the node reaches over the restricted VIP or the metadata server failed
# (the metadata server is not subject to VPC firewall rules at all, and the
# Google-APIs rule already admits the VIP). The return path needs nothing
# here: GKE writes its own `gke-<cluster>-<hash>-master` INGRESS rule at
# priority 1000 admitting the endpoint's range to the nodes on 443 and 10250,
# and the zone's `deny_ingress` sits at 65000 beneath it.
#
# One rule, to the /28 and nothing wider, on the three ports the node dials:
# 443 is the API server (registration, leases, events, and the certificate
# `gke-exec-auth-plugin` fetches); 10250 is the kubelet port the control
# plane's documentation lists for the node's own outbound calls; 8132 is
# Konnectivity, the tunnel a private cluster's control plane reaches its
# nodes back through — admission webhooks, `logs`, `exec` — and without
# which the bootstrap's cert-manager webhook is unreachable from the API
# server even once the node has registered. 443 is the port run 37's log
# proves; the other two are what GKE documents for a cluster whose egress is
# restricted, added here rather than found by the next forty-minute wait.
# Priority 1000 like every allow the zone writes, below its 65000 deny.
resource "google_compute_firewall" "nodes_reach_control_plane" {
  project = var.project_id
  name    = "${local.name}-nodes-to-endpoint"
  network = var.network_id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
    ports    = ["443", "10250", "8132"]
  }

  destination_ranges = [var.master_ipv4_cidr_block]
  target_tags        = [var.management_network_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }

  lifecycle {
    precondition {
      condition     = var.master_ipv4_cidr_block != null
      error_message = "gitops_enabled is true and no master_ipv4_cidr_block was given. The nodes' route to their control plane has no destination without it; set gitops_master_ipv4_cidr_block in the environment's tfvars."
    }
  }
}

# The cluster's own traffic between its nodes. Not observed by run 37 — a
# single node registering needs none of it — and named here because the
# mechanism is certain and the next failure would cost another forty
# minutes and another cluster: Autopilot's Pods hold VPC-native addresses
# from a secondary range GKE chose (`ip_allocation_policy {}` above), so a
# Pod on one node reaching a Pod on another leaves the first node's
# interface and meets the zone's deny like any other packet. kube-dns,
# Konnectivity's agents, metrics and every controller the bootstrap
# installs across more than one node are that traffic. The destinations are
# the zone's own subnet and the range the cluster reports for its Pods —
# both this cluster's, neither a boundary crossing, which is why
# `modules/trust-zones` refuses a path from a zone to itself ("traffic
# inside a zone needs no declaration") and why this is not one. The Pod
# range is known only after the cluster exists, so this rule follows the
# cluster rather than preceding it; registration does not need it.
resource "google_compute_firewall" "nodes_reach_each_other" {
  project = var.project_id
  name    = "${local.name}-nodes-intra-cluster"
  network = var.network_id

  direction = "EGRESS"
  priority  = 1000

  allow {
    protocol = "tcp"
  }

  allow {
    protocol = "udp"
  }

  allow {
    protocol = "icmp"
  }

  destination_ranges = [
    var.management_subnet_cidr,
    google_container_cluster.control_plane.cluster_ipv4_cidr,
  ]
  target_tags = [var.management_network_tag]

  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# --- the registries, without a route to the internet -------------------------
#
# A Cloud Run service pulls through Google's own path; a GKE node pulls like
# a VM, by name, and `*.pkg.dev` and `gke.gcr.io` are not under the
# `googleapis.com` zone `modules/network` sends to the restricted VIP. With
# only that zone, every image pull from a private node resolved a public
# address, the management zone's egress deny dropped it, and the cluster
# read as a scheduler that could not start a Pod. These two zones send both
# registry names to the same four addresses, on the same rule the zone
# already has for Google APIs.
resource "google_dns_managed_zone" "registry" {
  for_each = local.registry_zones

  project     = var.project_id
  name        = "${local.prefix}-${each.key}"
  dns_name    = each.value
  description = "Sends ${each.value} to the restricted VIP so the control plane pulls its controller images over Private Google Access."
  visibility  = "private"

  private_visibility_config {
    networks {
      network_url = var.network_id
    }
  }

  labels = var.labels
}

# The records, iterating the same static keys as the zones and reading the
# zone's own attributes for the values.
#
# Both read `for_each = google_dns_managed_zone.registry` until 2026-09-20.
# A resource collection is a map, so it looks like the map Terraform asks for
# here — and it is one *while a plan is being made*, because the plan knows
# the zones' keys. It is not one during `terraform import`, which evaluates
# the whole configuration with no plan behind it: a resource that is not yet
# in state then has no attributes at all, the collection is unknown, keys
# included, and any `for_each` reading it is refused.
#
# That is not a hypothetical command. `infra.yml`'s `up` begins by reclaiming
# what the teardown could not delete — plan, ask which creates would collide
# with objects still in the project, then `terraform import` each one that is
# really there — and run 35519136534 saved a plan reading `Plan: 185 to add`
# and then failed on its first import, here and in five other places, before
# an apply could start. Iterating `local.registry_zones` fixes the keys in the
# configuration, where every command can read them.
#
# The zone reference stays in the arguments, which is what keeps the
# dependency edge that makes a record set wait for its zone. `each.value`
# would serve for `name`; the zone's own attribute is read instead so that a
# record can never name a zone this configuration did not create.
resource "google_dns_record_set" "registry_apex" {
  for_each = local.registry_zones

  project      = var.project_id
  managed_zone = google_dns_managed_zone.registry[each.key].name
  name         = google_dns_managed_zone.registry[each.key].dns_name
  type         = "A"
  ttl          = 300
  rrdatas      = local.restricted_vip
}

resource "google_dns_record_set" "registry_wildcard" {
  for_each = local.registry_zones

  project      = var.project_id
  managed_zone = google_dns_managed_zone.registry[each.key].name
  name         = "*.${google_dns_managed_zone.registry[each.key].dns_name}"
  type         = "A"
  ttl          = 300
  rrdatas      = local.restricted_vip
}

# --- the node identity -------------------------------------------------------
#
# Autopilot manages the node pool directly, so there is no node pool block to
# configure a service account. Instead, `cluster_autoscaling` names the one the
# auto-provisioned nodes will use. The GKE metadata server withholds the node's
# own credential from every Pod, so pods reach GCP through Workload Identity
# alone — the identity above — and the nodes' own identity is limited to
# logging, monitoring and the image pulls the kubelet makes on every Pod's
# behalf (`nodes_read_registry`, below). Without a configured account nodes default to the
# project's unnarrowed Compute Engine service account (roles/editor by default
# in a project with no organization policy).

resource "google_service_account" "nodes" {
  project      = var.project_id
  account_id   = "${local.prefix}-control-plane-nodes"
  display_name = "qip Control Plane Nodes (${var.environment})"
  description  = "Node-wide identity for the GKE Autopilot control plane cluster. Limited to logging, monitoring and pulling from this environment's registry; Pod workloads use Workload Identity instead."
}

resource "google_project_iam_member" "nodes_log_writer" {
  project = var.project_id
  role    = "roles/logging.logWriter"
  member  = "serviceAccount:${google_service_account.nodes.email}"
}

resource "google_project_iam_member" "nodes_metric_writer" {
  project = var.project_id
  role    = "roles/monitoring.metricWriter"
  member  = "serviceAccount:${google_service_account.nodes.email}"
}

# --- the three identities -----------------------------------------------------

resource "google_service_account" "kcc" {
  project      = var.project_id
  account_id   = "${local.prefix}-kcc"
  display_name = "qip Config Connector (${var.environment})"
  description  = "Applies the RunService manifests under infrastructure/gitops/envs/ to Cloud Run. Acts through Workload Identity; it has no key."
}

resource "google_service_account" "argocd" {
  project      = var.project_id
  account_id   = "${local.prefix}-argocd"
  display_name = "qip Argo CD (${var.environment})"
  description  = "Reads the repository with the read-only GitHub App and reads the serving revision back to prove a sync. Acts through Workload Identity; it has no key."
}

resource "google_service_account" "kargo" {
  project      = var.project_id
  account_id   = "${local.prefix}-kargo"
  display_name = "qip Kargo (${var.environment})"
  description  = "Discovers attested digests in the registry and commits promotions with the write-scoped GitHub App. Acts through Workload Identity; it has no key."
}

locals {
  identities = {
    kcc    = google_service_account.kcc
    argocd = google_service_account.argocd
    kargo  = google_service_account.kargo
  }
}

# Which Kubernetes service accounts may act as each identity. One binding
# per controller KSA, and nothing project-wide: the `[namespace/name]`
# member is the whole of what may impersonate.
resource "google_service_account_iam_member" "workload_identity" {
  for_each = local.wi_bindings

  service_account_id = local.identities[each.value.identity].name
  role               = "roles/iam.workloadIdentityUser"
  member             = each.value.member

  # The `<project>.svc.id.goog` pool these members name exists only once a
  # cluster with Workload Identity does. In a project that never had one the
  # binding is refused with "Identity Pool does not exist" — the first apply
  # into algorik-qip-dev (2026-10-11) — so it waits for the cluster.
  depends_on = [google_container_cluster.control_plane]
}

# The release-standing Job's identity (decision 33.413): the Kubernetes service
# account `qip/qip-release-verify` the Kargo overlay creates may act as the
# Google account the root declares in `release-verify.tf`. One member, one role,
# the same shape as the controller bindings above, and it waits for the cluster
# for the same reason: the pool does not exist before it.
resource "google_service_account_iam_member" "release_verify_workload_identity" {
  count = var.release_verify_service_account_id == null ? 0 : 1

  service_account_id = var.release_verify_service_account_id
  role               = "roles/iam.workloadIdentityUser"
  member             = "serviceAccount:${var.project_id}.svc.id.goog[qip/qip-release-verify]"

  depends_on = [google_container_cluster.control_plane]
}

# Config Connector: create and update Cloud Run services and their invoker
# bindings. `run.admin` rather than `run.developer` because the invoker
# bindings — the console on the API, `allUsers` on OpenObserve (ADR 0030) —
# left `modules/cloudrun` with the service and are now `IAMPolicyMember`
# manifests it applies, and `developer` cannot set a service's IAM policy.
# `iam.serviceAccountUser` on each workload's own account is granted by
# `modules/cloudrun` per workload, never project-wide.
resource "google_project_iam_member" "kcc_runs" {
  project = var.project_id
  role    = "roles/run.admin"
  member  = "serviceAccount:${google_service_account.kcc.email}"
}

# Read a secret's metadata — that it exists, its versions — and never a
# payload. A `RunService` names secrets by id, and the reconciler resolves
# the reference before it asks Cloud Run to mount it; the value is read by
# the workload's own identity at container start, as it always was.
resource "google_project_iam_member" "kcc_sees_secrets" {
  project = var.project_id
  role    = "roles/secretmanager.viewer"
  member  = "serviceAccount:${google_service_account.kcc.email}"
}

# Argo CD's proving hook (ADR 0036 decision 7) reads the serving revision
# through the Cloud Run API and compares its digest to the manifest's. Read
# only: the reconciler proves what it applied and changes nothing itself.
resource "google_project_iam_member" "argocd_reads_run" {
  project = var.project_id
  role    = "roles/run.viewer"
  member  = "serviceAccount:${google_service_account.argocd.email}"
}

# Argo CD's SLO gate (envs/<env>/slo-gate.yaml, ADR 0452) reads a qip-api
# canary revision's own pushed series from Cloud Monitoring before the sync
# that put it on traffic may succeed. Read only: it writes no series, edits no
# policy and moves no traffic; rollback stays a person's promotion.
resource "google_project_iam_member" "argocd_reads_metrics" {
  project = var.project_id
  role    = "roles/monitoring.viewer"
  member  = "serviceAccount:${google_service_account.argocd.email}"
}

# Each controller reads exactly the App credential that is its own, and no
# other secret in the project. Scoped to the secret, like every accessor
# grant in `modules/cloudrun`.
resource "google_secret_manager_secret_iam_member" "argocd_reads_its_app" {
  project   = var.project_id
  secret_id = var.argocd_app_secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${google_service_account.argocd.email}"
}

resource "google_secret_manager_secret_iam_member" "kargo_reads_its_app" {
  project   = var.project_id
  secret_id = var.kargo_app_secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${google_service_account.kargo.email}"
}

# Kargo's Warehouse lists the tags and reads the manifests of the images the
# pipeline attested, in this environment's one repository. Repository-scoped
# rather than the project role, so the identity that decides what is
# promoted cannot read a registry it was not pointed at.
resource "google_artifact_registry_repository_iam_member" "kargo_reads_registry" {
  project    = var.project_id
  location   = var.region
  repository = var.registry_repository_name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:${google_service_account.kargo.email}"
}

# Config Connector is the principal that *asks Cloud Run to create a service*,
# and Cloud Run resolves the image as its caller before it will accept the
# request. So the reconciler needs to read the repository it is deploying out
# of, exactly as the deploying principal does on a `gcloud run deploy`.
#
# This was missing, and the way it failed is the reason the comment is this
# long. `infra.yml` run 77 (`apps`, dev) reported, on a sync that ran at
# 09:49:22Z against 419ddbf:
#
#   RunService/qip-dev-{api,deepbrain,fastbrain}  UpdateFailed: Error
#   creating Service: googleapi: Error 403: Permission
#   'artifactregistry.repositories.downloadArtifacts' denied on resource
#   '.../repositories/qip-dev' (or it may not exist).
#
# Every principal a reader would think of already held the role: the Cloud
# Run service agent (`modules/registry`'s `cloud_run_agent`, which is what
# *pulls* the image at container start) and each workload's own account
# (`pull`). The identity making the *call* held `roles/run.admin` and
# `roles/secretmanager.viewer` and nothing on any registry — so the denial
# named the one principal nobody had thought of as needing to read an image,
# because it never runs one.
#
# Two runs were spent reading that message as something else. The message is
# the same whether the artifact is absent or the caller may not see it —
# Artifact Registry says "(or it may not exist)" precisely because it will
# not disclose which — so it was first read as digests the teardown had
# stranded. Re-pinning them to bytes `deploy.yml` had just pushed did not
# move it, which is what proved the cause was access and not absence.
#
# Repository-scoped and read-only, following `kargo_reads_registry` above and
# `.claude/rules/domains/infrastructure.md`: one role, on this one
# repository, to the one principal the refusal names. Not the project role,
# and not a wider role that would also let the reconciler write what it
# deploys.
resource "google_artifact_registry_repository_iam_member" "kcc_reads_registry" {
  project    = var.project_id
  location   = var.region
  repository = var.registry_repository_name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:${google_service_account.kcc.email}"
}

# The kubelet pulls every controller image as the *node's* identity, not as
# the Pod's: Workload Identity reaches the Pod's own calls to Google, and
# image pulls happen before any of the Pod's code runs. So the node account
# needs to read the repository the vendored controller images are mirrored
# into, and the comment above it saying "limited to logging and monitoring"
# was true of every call except the one that starts a container.
#
# Observed, not inferred. `infra.yml` run 110 (`up`, dev, 2026-10-12, the
# first bootstrap into algorik-qip-dev) left every Argo CD Pod at
# ImagePullBackOff on a digest `vendor.yml` run 31 had just pushed and
# attested:
#
#   failed to fetch oauth token: unexpected status from GET request to
#   https://us-east4-docker.pkg.dev/v2/token?scope=repository%3A
#   algorik-qip-dev%2Fqip-dev%2Fvendor%2Fargocd-patched%3Apull...: 403 Forbidden
#
# A 403 on the token endpoint is access, not absence — a missing digest
# answers 404 from the manifest endpoint after a token is issued. The node
# account held logWriter and metricWriter and nothing on any registry.
#
# Repository-scoped and read-only, the same shape as the two grants above:
# one role, on this one repository, to the one principal the refusal names.
resource "google_artifact_registry_repository_iam_member" "nodes_read_registry" {
  project    = var.project_id
  location   = var.region
  repository = var.registry_repository_name
  role       = "roles/artifactregistry.reader"
  member     = "serviceAccount:${google_service_account.nodes.email}"
}

# --- what the bootstrap may do ------------------------------------------------
#
# `infra.yml`'s bootstrap step applies the vendored controller manifests
# through the Connect gateway as the infrastructure account. That is two
# things: reaching the API server, and being authorised inside it. The first
# is `gkehub.gatewayEditor`, the predefined role that carries
# `gkehub.gateway.*` and nothing about clusters. The second is a custom role
# holding the `container.*` permissions `kubectl apply` of these manifests
# exercises and no more — deliberately not `roles/container.admin`, which the
# acceptance suite refuses in the workflow's self-grant loop because it adds
# every object in the cluster to an account that needs a fixed list of them.
#
# The list is what the vendored manifests contain: namespaces, CRDs, RBAC,
# service accounts, config maps, the two App-key secrets, deployments, a
# stateful set, services, network policies, webhooks, a cron job, and the
# custom resources of the three controllers (`thirdPartyObjects`). A kind
# added to a bootstrap manifest without its verbs here fails the apply
# naming the permission, which is the correct place to find out.
resource "google_project_iam_custom_role" "bootstrap" {
  project     = var.project_id
  role_id     = "qipGitopsBootstrap_${var.environment}"
  title       = "qip GitOps bootstrap (${var.environment})"
  description = "Apply the vendored controller manifests to the control-plane cluster. No delete, no pod exec, nothing outside the kinds the bootstrap carries."

  permissions = [
    "container.clusters.get",
    "container.clusters.getCredentials",
    "container.namespaces.create",
    "container.namespaces.get",
    "container.namespaces.list",
    "container.namespaces.update",
    "container.customResourceDefinitions.create",
    "container.customResourceDefinitions.get",
    "container.customResourceDefinitions.list",
    "container.customResourceDefinitions.update",
    "container.clusterRoles.create",
    "container.clusterRoles.get",
    "container.clusterRoles.list",
    "container.clusterRoles.update",
    "container.clusterRoles.bind",
    "container.clusterRoles.escalate",
    "container.clusterRoleBindings.create",
    "container.clusterRoleBindings.get",
    "container.clusterRoleBindings.list",
    "container.clusterRoleBindings.update",
    "container.roles.create",
    "container.roles.get",
    "container.roles.list",
    "container.roles.update",
    "container.roles.bind",
    "container.roles.escalate",
    "container.roleBindings.create",
    "container.roleBindings.get",
    "container.roleBindings.list",
    "container.roleBindings.update",
    "container.serviceAccounts.create",
    "container.serviceAccounts.get",
    "container.serviceAccounts.list",
    "container.serviceAccounts.update",
    "container.configMaps.create",
    "container.configMaps.get",
    "container.configMaps.list",
    "container.configMaps.update",
    "container.secrets.create",
    "container.secrets.get",
    "container.secrets.list",
    "container.secrets.update",
    "container.deployments.create",
    "container.deployments.get",
    "container.deployments.list",
    "container.deployments.update",
    "container.statefulSets.create",
    "container.statefulSets.get",
    "container.statefulSets.list",
    "container.statefulSets.update",
    "container.services.create",
    "container.services.get",
    "container.services.list",
    "container.services.update",
    "container.networkPolicies.create",
    "container.networkPolicies.get",
    "container.networkPolicies.list",
    "container.networkPolicies.update",
    "container.cronJobs.create",
    "container.cronJobs.get",
    "container.cronJobs.list",
    "container.cronJobs.update",
    "container.jobs.create",
    "container.jobs.get",
    "container.jobs.list",
    "container.jobs.update",
    "container.mutatingWebhookConfigurations.create",
    "container.mutatingWebhookConfigurations.get",
    "container.mutatingWebhookConfigurations.list",
    "container.mutatingWebhookConfigurations.update",
    "container.validatingWebhookConfigurations.create",
    "container.validatingWebhookConfigurations.get",
    "container.validatingWebhookConfigurations.list",
    "container.validatingWebhookConfigurations.update",
    "container.thirdPartyObjects.create",
    "container.thirdPartyObjects.get",
    "container.thirdPartyObjects.list",
    "container.thirdPartyObjects.update",
    "container.pods.get",
    "container.pods.list",
    # Read a pod's output, and nothing else about it. `pods.get` and
    # `pods.list` return a pod's *status* — that a container is not ready,
    # and, for one that never started, the `waiting` reason. They return
    # nothing at all about a container that started, ran and exited
    # non-zero, which is the shape of every check that fails on its own
    # terms rather than on a missing object.
    #
    # Run 83 is why this is here, and it failed twice over: the diagnostic
    # reached the failed proving-hook pod and then could not read it —
    # `pods "qip-prove-serving-r48tx" is forbidden: User "qip-infra-dev@..."
    # cannot get resource "pods/log"`. So the deployment's last gate could
    # report that it had refused and not why, across three runs.
    #
    # Still no exec and still no delete: `getLogs` reads what a container
    # already wrote and cannot start a process, change an object, or reach
    # a pod that is running normally in any way it could not before. It is
    # the narrowest permission that makes a refusal explicable, which is
    # this repository's whole argument about evidence.
    "container.pods.getLogs",
  ]
}

resource "google_project_iam_member" "infra_bootstraps" {
  project = var.project_id
  role    = google_project_iam_custom_role.bootstrap.id
  member  = "serviceAccount:${var.infra_service_account}"
}

resource "google_project_iam_member" "infra_reaches_gateway" {
  for_each = toset([
    "roles/gkehub.gatewayEditor",
    "roles/gkehub.viewer",
  ])

  project = var.project_id
  role    = each.value
  member  = "serviceAccount:${var.infra_service_account}"
}

# --- registering the cluster with the fleet ------------------------------------
#
# The cluster's `fleet` block registers a membership at create time, as the
# caller — the infrastructure account — and neither role above carries the
# permission that needs. infra.yml run 34 (2026-09-05, the first apply of
# this module) created 82 of its 83 resources and refused the cluster with
#
#   generic::permission_denied: Permission 'gkehub.memberships.create'
#   denied on 'projects/algorik-dev/locations/us-east4/memberships/
#   qip-dev-control-plane'
#
# and run 35, planning only the cluster, refused it the same way. The
# predefined roles that carry the permission are `gkehub.editor` and
# `gkehub.admin`, which also carry every feature, scope and binding in the
# fleet API; this custom role carries the one permission the create needs,
# the read that refreshes it, and the delete that the cluster's own removal
# — a deliberate two-step by a person, `deletion_protection` above — issues
# when GKE unregisters it. Nothing about fleet features, scopes or other
# clusters' memberships. Same discipline as the bootstrap role above and the
# workflow's self-grant loop: the one missing permission, named for the run
# that found it.
resource "google_project_iam_custom_role" "fleet_registrar" {
  project     = var.project_id
  role_id     = "qipGitopsFleetRegistrar_${var.environment}"
  title       = "qip GitOps fleet registrar (${var.environment})"
  description = "Register the control-plane cluster with the project's fleet and unregister it. No features, no scopes, nothing about another membership."

  permissions = [
    "gkehub.memberships.create",
    "gkehub.memberships.get",
    "gkehub.memberships.delete",
  ]
}

resource "google_project_iam_member" "infra_registers_fleet" {
  project = var.project_id
  role    = google_project_iam_custom_role.fleet_registrar.id
  member  = "serviceAccount:${var.infra_service_account}"
}

# The development and research fleet (ADR 0102), first slice: one Cloud Run
# Job, the one identity it runs as, and the one bucket it reads packets from
# and writes outputs to.
#
# This is a root of its own, with its own state, on purpose. ADR 0098 asked for
# the fleet's resources to sit where `terraform plan` on the platform's root
# cannot propose to change them and the reverse. The project boundary ADR 0098
# wanted is gone (the owner chose the dev project), so the fence is what the
# worker identity is *not* able to do, and that is checkable by listing its
# bindings: `output.worker_roles` is that list and `tests/fleet.tftest.hcl`
# fails if it grows.
#
# The Job's egress is the VPC below, which reaches Google APIs and nothing
# else (ADR 0102 amendment of 2026-10-11).
#
# Nothing here touches the trading platform. No Secret Manager, KMS, Artifact
# Registry write, Cloud Run, Binary Authorization or git right is granted to the
# worker, so a worker cannot start a worker, read the venue credential, or push.

terraform {
  required_version = ">= 1.9.0"

  # State lives in the fleet's own bucket (`<project>-fleet-tfstate`), passed
  # at init with `-backend-config`. Not the platform's state bucket: an
  # identity that plans the fleet then needs no access to the platform's
  # state, and a plan here cannot see the platform's resources at all.
  backend "gcs" {
    prefix = "fleet"
  }

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 6.12"
    }
  }
}

provider "google" {
  project = var.project_id
  region  = var.region
}

locals {
  labels = {
    env         = var.environment
    service     = "fleet"
    owner       = var.owner
    cost-center = var.cost_center
  }

  # The whole of the worker's project-level authority. Vertex AI, and read-only
  # telemetry (ADR 0102 amendment of 2026-10-11, item 3), and nothing else.
  # `roles/monitoring.viewer` is held whatever `worker_may_call_models` says: it
  # reads and cannot spend, so the harder stop has nothing in it to remove.
  # Object access to the bucket is bound on the bucket below, never on the
  # project, so it cannot reach another bucket.
  worker_project_roles = concat(
    ["roles/monitoring.viewer"],
    var.worker_may_call_models && !var.gateway_enabled ? ["roles/aiplatform.user"] : [],
  )

  # R12-SEC-9078 (33.270): with the gateway enabled the one `aiplatform.user`
  # binding is the gateway's. The same harder stop removes it.
  gateway_project_roles = var.gateway_enabled && var.worker_may_call_models ? ["roles/aiplatform.user"] : []

  # The worker's bucket authority, narrowed by object prefix (ADR 0102
  # amendment, item 3). It reads its packets and the kill switch, and it
  # writes only under `output/` and `ledger/`. It holds no right on `HALT`
  # beyond reading it and none on `packets/` beyond reading, so a worker that
  # was talked into deleting the switch or rewriting a sibling's packet has no
  # permission to. The ledger prefix also carries the list right, because the
  # day's total is a listing of it; the list request names its prefix in an
  # attribute and not in a resource name, which is why the writes condition
  # has a third clause.
  bucket_objects = "projects/_/buckets/${var.project_id}-fleet/objects/"
  worker_reads_condition = join(" || ", [
    "resource.name.startsWith(\"${local.bucket_objects}packets/\")",
    "resource.name == \"${local.bucket_objects}HALT\"",
  ])
  worker_writes_condition = join(" || ", [
    "resource.name.startsWith(\"${local.bucket_objects}output/\")",
    "resource.name.startsWith(\"${local.bucket_objects}ledger/\")",
    "api.getAttribute(\"storage.googleapis.com/objectListPrefix\", \"\").startsWith(\"ledger/\")",
  ])

  # The only addresses the worker's subnet may reach (ADR 0102 amendment, item
  # 2): `private.googleapis.com`, which Private Google Access serves, and
  # nothing on the internet.
  google_apis_range     = "199.36.153.8/30"
  google_apis_addresses = ["199.36.153.8", "199.36.153.9", "199.36.153.10", "199.36.153.11"]

  # Vertex AI, Cloud Run, the bucket, the identity, the network and its DNS
  # zone. Enabling is a human act by default (`enable_apis = false`); see
  # README.md.
  apis = ["aiplatform.googleapis.com", "run.googleapis.com", "storage.googleapis.com", "iam.googleapis.com", "artifactregistry.googleapis.com", "compute.googleapis.com", "dns.googleapis.com", "monitoring.googleapis.com", "networkmanagement.googleapis.com"]
}

resource "google_project_service" "api" {
  for_each = var.enable_apis ? toset(concat(local.apis, length(var.admitted_models) > 0 ? ["cloudquotas.googleapis.com"] : [])) : toset([])

  service            = each.value
  disable_on_destroy = false
}

resource "google_service_account" "worker" {
  account_id   = "fleet-worker"
  display_name = "Fleet worker (ADR 0102): Vertex AI and one bucket, nothing else"
}

# Absent on purpose: google_service_account_key. The credential is the metadata
# server's short-lived token (01-security-and-safety.md).

resource "google_project_iam_member" "worker" {
  for_each = toset(local.worker_project_roles)

  project = var.project_id
  role    = each.value
  member  = "serviceAccount:${google_service_account.worker.email}"
}

# The model gateway (R12-SEC-9078, decision 33.270). Everything below exists
# only under `gateway_enabled`, default false, so a plan that does not ask for
# it creates and changes nothing. The failure prevented: a gateway that is a
# library any holder of `aiplatform.user` can skip. Here the worker does not
# hold the right, so a model call that does not pass the service fails at
# Google for want of a grant.
resource "google_service_account" "gateway" {
  count = var.gateway_enabled ? 1 : 0

  account_id   = "fleet-gateway"
  display_name = "Fleet model gateway (R12-SEC-9078): the only identity that calls Vertex AI"
}

resource "google_project_iam_member" "gateway" {
  for_each = var.gateway_enabled ? toset(local.gateway_project_roles) : toset([])

  project = var.project_id
  role    = each.value
  member  = "serviceAccount:${google_service_account.gateway[0].email}"
}

# Scale to zero, a small ceiling, internal ingress only (the worker reaches it
# over the fleet VPC), and the project's Binary Authorization policy like the
# Job. The upstream project is the service's own and is never taken from a
# request.
resource "google_cloud_run_v2_service" "gateway" {
  count = var.gateway_enabled && var.gateway_image != null ? 1 : 0

  name                = "fleet-gateway"
  location            = var.region
  labels              = local.labels
  ingress             = "INGRESS_TRAFFIC_INTERNAL_ONLY"
  deletion_protection = false

  binary_authorization {
    use_default = true
  }

  template {
    service_account = google_service_account.gateway[0].email
    labels          = local.labels

    scaling {
      min_instance_count = 0
      max_instance_count = var.parallelism
    }

    # Every byte the gateway sends goes through the fleet VPC, whose deny rule
    # leaves it Google's APIs (`aiplatform.googleapis.com` resolves to the
    # private range here) and nothing on the internet, so a gateway talked
    # into dialling elsewhere has no route.
    vpc_access {
      egress = "ALL_TRAFFIC"
      network_interfaces {
        network    = google_compute_network.fleet.name
        subnetwork = google_compute_subnetwork.fleet.name
      }
    }

    containers {
      image = var.gateway_image

      resources {
        limits = {
          cpu    = "1"
          memory = "256Mi"
        }
      }

      env {
        name  = "ALGORIK_WORKER_VERTEX_PROJECT"
        value = var.project_id
      }
    }
  }

  depends_on = [google_project_service.api]
}

# The worker may invoke this one service and nothing else in Cloud Run.
resource "google_cloud_run_v2_service_iam_member" "worker_invokes_gateway" {
  count = var.gateway_enabled && var.gateway_image != null ? 1 : 0

  project  = var.project_id
  location = var.region
  name     = google_cloud_run_v2_service.gateway[0].name
  role     = "roles/run.invoker"
  # Built from the account id rather than read from the resource, so a plan
  # knows it and a test can say whose binding this is (the account id is the
  # one `google_service_account.worker` is created with).
  member = "serviceAccount:${google_service_account.worker.account_id}@${var.project_id}.iam.gserviceaccount.com"
}

resource "google_storage_bucket" "fleet" {
  name                        = "${var.project_id}-fleet"
  location                    = var.region
  uniform_bucket_level_access = true
  public_access_prevention    = "enforced"
  force_destroy               = false
  labels                      = local.labels

  # Bounded retention. HALT is deliberately outside every prefix named here,
  # because a kill switch an age rule can delete is a switch that quietly
  # un-halts the fleet a month later.
  lifecycle_rule {
    condition {
      age            = var.retention_days
      matches_prefix = ["packets/", "output/", "ledger/"]
    }
    action {
      type = "Delete"
    }
  }
}

resource "google_storage_bucket_iam_member" "worker_reads" {
  bucket = google_storage_bucket.fleet.name
  role   = "roles/storage.objectViewer"
  member = "serviceAccount:${google_service_account.worker.email}"

  condition {
    title       = "packets-and-halt-read-only"
    description = "Read the packets and the kill switch; nothing else in the bucket."
    expression  = local.worker_reads_condition
  }
}

resource "google_storage_bucket_iam_member" "worker_writes" {
  bucket = google_storage_bucket.fleet.name
  role   = "roles/storage.objectUser"
  member = "serviceAccount:${google_service_account.worker.email}"

  condition {
    title       = "output-and-ledger-only"
    description = "Write under output/ and ledger/ (and list ledger/ for the day's total); no right on packets/ or HALT."
    expression  = local.worker_writes_condition
  }
}

# Egress restricted to Google APIs (ADR 0102 amendment, item 2). The Job's
# traffic all goes through this VPC, whose subnet has Private Google Access, and
# whose firewall admits TCP 443 to `private.googleapis.com` and denies every
# other destination. A prompt-injected worker therefore has no route to an
# attacker's host; what it can reach is Google's own APIs under its own
# identity, which the bindings above bound.
#
# The default rules of a new network allow all egress, so the deny is a rule of
# its own at a lower priority than the one allow. No custom route is declared:
# the network's default route reaches the Private Google Access range, and the
# acceptance suite refuses a custom route here. `googleapis.com` resolves to
# the private range, 199.36.153.8/30 (`private.googleapis.com`), from a
# private zone on this network only. That is not the restricted VIP the
# platform root's zones answer with (199.36.153.4/30): this root follows ADR
# 0102's amendment, and until 2026-12-05 this comment said "restricted range"
# while the records below said otherwise.
resource "google_compute_network" "fleet" {
  name                    = "fleet"
  auto_create_subnetworks = false

  depends_on = [google_project_service.api]
}

resource "google_compute_subnetwork" "fleet" {
  name                     = "fleet-${var.region}"
  region                   = var.region
  network                  = google_compute_network.fleet.id
  ip_cidr_range            = "10.77.0.0/24"
  private_ip_google_access = true
}

resource "google_compute_firewall" "allow_google_apis_egress" {
  name      = "fleet-allow-google-apis-egress"
  network   = google_compute_network.fleet.name
  direction = "EGRESS"
  priority  = 1000

  destination_ranges = [local.google_apis_range]

  allow {
    protocol = "tcp"
    ports    = ["443"]
  }

  # Audited, so an allowed call is a record and not an inference from the
  # absence of a denial (R12-SEC-10013).
  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

resource "google_compute_firewall" "deny_all_egress" {
  name      = "fleet-deny-all-egress"
  network   = google_compute_network.fleet.name
  direction = "EGRESS"
  priority  = 65000

  destination_ranges = ["0.0.0.0/0"]

  deny {
    protocol = "all"
  }

  # The denied attempts are the interesting half of the audit: a job that
  # tried to leave and was stopped is a finding only if it was written down
  # (R12-SEC-10013).
  log_config {
    metadata = "INCLUDE_ALL_METADATA"
  }
}

# The runnable probe of the two rules above (R12-SEC-10013). A firewall rule is
# a claim about a path; a Network Intelligence Center connectivity test is
# Google's own analysis of whether a packet from the fleet subnet gets through,
# and it is the only check that notices a rule somebody added in the console.
# One test is the path the worker needs (Google APIs on 443, expected
# reachable) and one is a direct route (a public address on 443, expected
# unreachable). Both rules above carry no target tag, so they govern every
# address in the network, and a test sourced from a bare address in the
# subnet analyses exactly the rules that govern the Job.
#
# After apply, the probe is read with
#   gcloud network-management connectivity-tests describe fleet-egress-to-internet \
#     --project=<project> --format='value(reachabilityDetails.result)'
# which must print UNREACHABLE, and the same for fleet-egress-to-google-apis,
# which must print REACHABLE. The two results disagreeing with the `expect`
# label each test carries is the finding.
locals {
  # A public address that is no Google range and no venue: what "the
  # internet" means to a path that must not exist. The same address the
  # platform root's forbidden tests probe.
  egress_probe_forbidden_destination = "1.1.1.1"
  egress_probe_source                = cidrhost(google_compute_subnetwork.fleet.ip_cidr_range, 10)

  egress_probes = {
    "fleet-egress-to-google-apis" = { destination = local.google_apis_addresses[0], expect = "reachable" }
    "fleet-egress-to-internet"    = { destination = local.egress_probe_forbidden_destination, expect = "unreachable" }
  }
}

resource "google_network_management_connectivity_test" "egress_probe" {
  for_each = local.egress_probes

  name     = each.key
  protocol = "TCP"

  source {
    ip_address = local.egress_probe_source
    network    = google_compute_network.fleet.id
  }

  destination {
    ip_address = each.value.destination
    port       = 443
  }

  labels = merge(local.labels, { "expect" = each.value.expect })

  depends_on = [google_project_service.api]
}

resource "google_dns_managed_zone" "google_apis" {
  name       = "fleet-googleapis"
  dns_name   = "googleapis.com."
  visibility = "private"
  labels     = local.labels

  private_visibility_config {
    networks {
      network_url = google_compute_network.fleet.id
    }
  }

  depends_on = [google_project_service.api]
}

resource "google_dns_record_set" "private_googleapis" {
  managed_zone = google_dns_managed_zone.google_apis.name
  name         = "private.googleapis.com."
  type         = "A"
  ttl          = 300
  rrdatas      = local.google_apis_addresses
}

resource "google_dns_record_set" "wildcard_googleapis" {
  managed_zone = google_dns_managed_zone.google_apis.name
  name         = "*.googleapis.com."
  type         = "CNAME"
  ttl          = 300
  rrdatas      = ["private.googleapis.com."]
}

# The gateway's address from inside the fleet VPC (R12-SEC-9078). A service
# with internal-only ingress is reached from a VPC through Private Google
# Access, and `*.run.app` has to resolve to the same private range as
# `googleapis.com` does here; without this the worker could not reach the one
# service it is allowed to, and the egress deny rule would be doing the right
# thing for the wrong reason. Present only with the gateway, and no firewall
# change is needed: the destination is the range the allow rule already names.
resource "google_dns_managed_zone" "run_app" {
  count = var.gateway_enabled ? 1 : 0

  name       = "fleet-runapp"
  dns_name   = "run.app."
  visibility = "private"
  labels     = local.labels

  private_visibility_config {
    networks {
      network_url = google_compute_network.fleet.id
    }
  }

  depends_on = [google_project_service.api]
}

resource "google_dns_record_set" "wildcard_run_app" {
  count = var.gateway_enabled ? 1 : 0

  managed_zone = google_dns_managed_zone.run_app[0].name
  name         = "*.run.app."
  type         = "CNAME"
  ttl          = 300
  rrdatas      = ["private.googleapis.com."]
}

# The one repository the worker image is pushed to. The worker identity holds
# no role on it: Cloud Run's own service agent pulls the image, so a worker
# can neither push an image nor read another one.
resource "google_artifact_registry_repository" "fleet" {
  repository_id = "fleet"
  location      = var.region
  format        = "DOCKER"
  description   = "The fleet worker image (ADR 0102). Pushed by a person or CI, never by a worker."
  labels        = local.labels

  # Immutable, as modules/registry's `images` repository is (R12-CICD-10203).
  # The Job runs an image pinned by digest (variables.tf refuses a tag), but a
  # tag in this repository could still be moved onto new bytes, and "the
  # worker image a person pushed" would then name whatever was pushed last.
  docker_config {
    immutable_tags = true
  }

  depends_on = [google_project_service.api]
}

# Created only once an image exists. The first apply has to create the
# repository before anything can be pushed to it, and a Job naming an image
# that is not there fails at create with a message about the image, not about
# the order.
resource "google_cloud_run_v2_job" "fleet" {
  count = var.image == null ? 0 : 1

  name                = "fleet"
  location            = var.region
  labels              = local.labels
  deletion_protection = false

  # The project's Binary Authorization policy (R12-SEC-9110). Cloud Run
  # enforces it only on a job or service that asks for it, so without this
  # block the worker image ran unattested in a project whose default rule
  # requires an attestation. Fail closed: the worker image now needs an
  # attestation from the project's build attestor (or an exact-repository
  # entry in exempt_image_patterns) before this Job will run it.
  binary_authorization {
    use_default = true
  }

  template {
    # One packet per task. The dispatcher sets the task count per run; the
    # parallelism is the ladder's current rung and is capped at 40 by variable.
    parallelism = var.parallelism
    task_count  = 1
    labels      = local.labels

    template {
      service_account = google_service_account.worker.email
      # The platform default retries a task blindly, and retrying a wrong
      # answer buys a differently wrong answer at full price (ADR 0102 §2).
      max_retries = 0
      timeout     = "${var.task_timeout_seconds}s"

      vpc_access {
        egress = "ALL_TRAFFIC"
        network_interfaces {
          network    = google_compute_network.fleet.name
          subnetwork = google_compute_subnetwork.fleet.name
        }
      }

      containers {
        image = var.image

        resources {
          limits = {
            cpu    = "1"
            memory = "512Mi"
          }
        }

        env {
          name  = "FLEET_BUCKET"
          value = google_storage_bucket.fleet.name
        }
        env {
          name  = "FLEET_DAILY_USD_CEILING"
          value = tostring(var.daily_usd_ceiling)
        }
        env {
          name  = "FLEET_SLOT_USD_CAP"
          value = tostring(var.per_slot_usd_cap)
        }
        dynamic "env" {
          for_each = var.gateway_enabled && var.gateway_image != null ? [1] : []
          content {
            name  = "FLEET_MODEL_GATEWAY_URL"
            value = google_cloud_run_v2_service.gateway[0].uri
          }
        }
      }
    }
  }

  lifecycle {
    # The dispatcher sets these per run.
    ignore_changes = [client, client_version]
  }

  depends_on = [google_project_service.api]
}

# The per-model request quota (R12-SEC-9077, decision 33.269).
#
# The dispatcher holds the fleet to ADR 0102's spend ceilings, but a ceiling
# the caller enforces on itself is the caller's word. This one Google holds:
# each admitted model may be called `parallelism` times a minute from this
# project, so at the first rung (8) the ninth call in a minute is refused by
# the API whatever the worker or the dispatcher believes. Keyed by the
# variable, so admitting a model is one line in `admitted_models` and the
# override arrives with it; no model is admitted by default.
#
# The quota id is the Generative AI per-base-model request rate. Confirm it at
# release with `gcloud beta quotas info describe
# GenerateContentRequestsPerMinutePerProjectPerBaseModel
# --service=aiplatform.googleapis.com --project=<project>`; a wrong id is
# refused by the API at apply, not silently ignored.
resource "google_cloud_quotas_quota_preference" "model_requests" {
  for_each = var.admitted_models

  parent        = "projects/${var.project_id}"
  name          = "fleet-requests-${replace(each.key, ".", "-")}"
  service       = "aiplatform.googleapis.com"
  quota_id      = "GenerateContentRequestsPerMinutePerProjectPerBaseModel"
  justification = "ADR 0102: the fleet's request ceiling per admitted model is its current rung's parallelism per minute."
  dimensions = {
    region     = "global"
    base_model = each.key
  }

  quota_config {
    preferred_value = tostring(var.parallelism)
  }

  depends_on = [google_project_service.api]
}

# The security services of blueprint §15's control table (W4.6): Privileged
# Access Manager, Certificate Authority Service, VPC Service Controls and
# Sensitive Data Protection (R12 SEC-9123, 9128, 9129, 9134).
#
# Each is behind its own variable and off in every environment, and each
# refuses at plan the configuration that would make it weaker than it reads:
# an entitlement nobody approves, a CA that issues long-lived or CA-capable
# certificates, a perimeter that protects nothing, a discovery scan that
# inspects for nothing. Off is honest — the control does not exist and the
# assessment says so. On and hollow is the state this file refuses.
#
# Enabling an API here is per control and only when it is on, for the
# reason `modules/services` gives: a plan against an environment that has
# not opted in creates nothing.

locals {
  pam_on = length(var.pam_entitlements) > 0
  cas_on = var.certificate_authority != null
  vpc_on = var.vpc_service_controls != null

  # Artifact Registry inside the perimeter (R12-SEC-10055). The build
  # registry is read across projects by each later environment's CI account
  # and Cloud Run service agent (R12 CICD-9112), named in
  # `registry_promotion_readers`; restricting the service without a rule for
  # them stops every promotion, and a rule naming anyone else is a door. So
  # the rule is derived, never listed: exactly those identities, exactly
  # this project, exactly the read permissions a scan, an attestation check
  # and a pull need, and nothing that writes.
  # Decision 33.272: the only identities admitted through the perimeter.
  perimeter_ingress_identities = [
    "serviceAccount:qip-ci-${var.environment}@${var.project_id}.iam.gserviceaccount.com",
    "serviceAccount:qip-infra-${var.environment}@${var.project_id}.iam.gserviceaccount.com",
  ]

  registry_in_perimeter         = local.vpc_on && contains(try(tolist(var.vpc_service_controls.restricted_services), []), "artifactregistry.googleapis.com")
  registry_promotion_identities = local.registry_in_perimeter ? sort(tolist(var.registry_promotion_readers)) : []
  registry_promotion_permissions = [
    "artifactregistry.repositories.downloadArtifacts",
    "artifactregistry.repositories.get",
    "artifactregistry.tags.list",
    "artifactregistry.versions.get",
  ]
  sdp_on = var.sensitive_data_protection != null

  security_apis = merge(
    local.pam_on ? { "privilegedaccessmanager.googleapis.com" = true } : {},
    local.cas_on ? { "privateca.googleapis.com" = true } : {},
    local.vpc_on ? { "accesscontextmanager.googleapis.com" = true } : {},
    local.sdp_on ? { "dlp.googleapis.com" = true } : {},
  )

  project_resource = "//cloudresourcemanager.googleapis.com/projects/${var.project_id}"

  # ADR 0112 §2's lifetime, in the duration form CA Service writes.
  cas_maximum_lifetime = local.cas_on ? "${var.certificate_authority.max_certificate_lifetime_hours * 3600}s" : null

  # The SAN every workload certificate carries: its service account's email
  # with `@` read as `.` — a DNS name `webpki` can match and `PeerNames`
  # admits, and one a reader maps back to the account by eye.
  cas_san_shape = "subject_alt_names.size() == 1 && subject_alt_names.all(san, san.type == DNS && san.value.endsWith('.iam.gserviceaccount.com'))"

  # The identities that may request one, keyed by a name known at plan so the
  # grant's `for_each` never waits on an email — and written from account ids,
  # which are configuration, so the plan shows each grant's member and SAN
  # exactly. `cas_requester_emails` is what Google returned, and the grant's
  # precondition holds the two together at apply.
  cas_requesters = merge(
    var.event_fabric_broker == null ? {} : { fabricd = "${google_service_account.fabricd[0].account_id}@${var.project_id}.iam.gserviceaccount.com" },
    var.ledgerd == null ? {} : { ledgerd = "${module.ledgerd[0].service_account_id}@${var.project_id}.iam.gserviceaccount.com" },
    # qip-api reads the ledger's obligations over the ledger's mutual-TLS
    # read API (decision 33.315, R12-CAPITAL-4086), so it is a requester
    # exactly when a ledger is declared to read from, bound like every other
    # to the template and its own SAN.
    var.ledgerd == null ? {} : { api = "${module.cloud_run["api"].service_account_id}@${var.project_id}.iam.gserviceaccount.com" },
    # The services that run a DeskShipper reach the broker over workload TLS
    # (decisions 33.473, 33.475), so each is a requester exactly when
    # `desk_ships_to_fabric` is on, which needs a broker. No other service is.
    { for name in local.desk_shippers : name => "${module.cloud_run[name].service_account_id}@${var.project_id}.iam.gserviceaccount.com" },
    { for id, node in module.execution_node : "edge-node-${id}" => "${node.service_account_id}@${var.project_id}.iam.gserviceaccount.com" },
  )
  cas_requester_emails = merge(
    var.event_fabric_broker == null ? {} : { fabricd = google_service_account.fabricd[0].email },
    var.ledgerd == null ? {} : { ledgerd = module.ledgerd[0].service_account_email },
    var.ledgerd == null ? {} : { api = module.cloud_run["api"].service_account_email },
    { for name in local.desk_shippers : name => module.cloud_run[name].service_account_email },
    { for id, node in module.execution_node : "edge-node-${id}" => node.service_account_email },
  )
  cas_san_of = { for key, email in local.cas_requesters : key => replace(email, "@", ".") }

  # What each Compute Engine binary is told when CA Service is on: the pool
  # and template by full resource name (project id, not number — the IAM
  # condition above matches that form), the lifetime it asks for, and the
  # pool's CA certificates it verifies peers against. Empty strings when off,
  # which every module reads as "no CA Service in this environment".
  cas_runtime = {
    # Written from configuration so a plan shows them; the same shape as the
    # resources' ids, which Google assigns as exactly this.
    ca_pool       = local.cas_on ? "projects/${var.project_id}/locations/${var.certificate_authority.location}/caPools/${google_privateca_ca_pool.internal[0].name}" : ""
    template      = local.cas_on ? "projects/${var.project_id}/locations/${var.certificate_authority.location}/certificateTemplates/${google_privateca_certificate_template.workload[0].name}" : ""
    lifetime_secs = local.cas_on ? var.certificate_authority.max_certificate_lifetime_hours * 3600 : 0
    trust_roots   = local.cas_on ? join("", google_privateca_certificate_authority.internal[0].pem_ca_certificates) : ""
  }
}

resource "google_project_service" "security" {
  for_each = local.security_apis

  project = var.project_id
  service = each.key

  # Disabling an API deletes what lives under it — the CA's keys, the
  # perimeter's enforcement, the entitlements' audit trail. A person
  # decides that with a plan in front of them, not a flag flip.
  disable_on_destroy = false

  depends_on = [module.services]
}

# --- Privileged Access Manager (SEC-9123) ------------------------------------
#
# Sensitive operations by time-bounded elevation with approval, instead of a
# standing grant. Each entitlement names the roles it grants, who may ask,
# who must approve, and for how long at most. The variable refuses an
# entitlement with no approver, a duration over eight hours, a basic role,
# and a requester who is also an approver of the same entitlement — each of
# which turns "elevation with approval" back into a standing grant with
# extra steps. Since 2026-10-24 (R12-GCP-8114) it also refuses:
# - a service-account requester or approver: entitlements are for people;
# - any Secret Manager role, since a project-scope one reads the venue
#   credential;
# - impersonation and IAM-admin roles;
# - custom roles, whose permissions a plan cannot read.
# `tests/pam.tftest.hcl` plans each refusal and the admitting case.
resource "google_privileged_access_manager_entitlement" "this" {
  for_each = var.pam_entitlements

  entitlement_id       = "qip-${var.environment}-${each.key}"
  location             = "global"
  parent               = "projects/${var.project_id}"
  max_request_duration = each.value.max_request_duration

  requester_justification_config {
    unstructured {}
  }

  eligible_users {
    principals = sort(tolist(each.value.requesters))
  }

  privileged_access {
    gcp_iam_access {
      resource      = local.project_resource
      resource_type = "cloudresourcemanager.googleapis.com/Project"

      dynamic "role_bindings" {
        for_each = sort(tolist(each.value.roles))
        content {
          role = role_bindings.value
        }
      }
    }
  }

  approval_workflow {
    manual_approvals {
      require_approver_justification = true
      steps {
        approvals_needed = 1
        approvers {
          principals = sort(tolist(each.value.approvers))
        }
      }
    }
  }

  depends_on = [google_project_service.security]
}

# --- Certificate Authority Service (SEC-9128, ADR 0112 §2) ------------------
#
# A private CA for the identities that own their sockets — the fabric broker,
# the ledger, the execution node — whose links are mutual TLS (ADR 0112
# decision 1). The pool's issuance policy is the outer control: leaf
# certificates only (never a CA), client and server auth only, EC P-256 or
# RSA 3072+, for at most `max_certificate_lifetime_hours` (24 or fewer:
# hours, not months). The CA's key is HSM-backed.
#
# The transport side is built: since ADR 0112 `qip-tls` (formerly
# `qip-transport::tls`) speaks TLS 1.3 through rustls, its server *requires* a
# client certificate (there is no optional-client-auth path), its client
# presents one, and a link is mutual TLS by default everywhere but a `local`
# deployment — plaintext outside `local` stops the process. This comment said
# until 2026-10-11 that the transport could not do mTLS, which had stopped
# being true.
# The inner control is the workload template and the conditioned grants
# below it: a workload may request a certificate only through the template,
# and only for the one SAN that names its own service account — which is what
# "a node can only obtain a certificate naming itself" (ADR 0112 §2) is, here.
# The three binaries are told the pool and the template in their startup
# configuration (QIP_TLS_MODE=cas, QIP_CAS_CA_POOL, …) when this is on.
resource "google_privateca_ca_pool" "internal" {
  count = local.cas_on ? 1 : 0

  project  = var.project_id
  name     = "qip-${var.environment}-internal"
  location = var.certificate_authority.location
  tier     = "ENTERPRISE"

  publishing_options {
    publish_ca_cert = true
    publish_crl     = true
  }

  issuance_policy {
    maximum_lifetime = local.cas_maximum_lifetime

    allowed_key_types {
      elliptic_curve {
        signature_algorithm = "ECDSA_P256"
      }
    }
    allowed_key_types {
      rsa {
        min_modulus_size = 3072
      }
    }

    baseline_values {
      ca_options {
        is_ca = false
      }
      key_usage {
        base_key_usage {
          digital_signature = true
          key_encipherment  = true
        }
        extended_key_usage {
          server_auth = true
          client_auth = true
        }
      }
    }
  }

  labels = local.labels

  depends_on = [google_project_service.security]
}

resource "google_privateca_certificate_authority" "internal" {
  count = local.cas_on ? 1 : 0

  project                  = var.project_id
  pool                     = google_privateca_ca_pool.internal[0].name
  certificate_authority_id = "qip-${var.environment}-root"
  location                 = var.certificate_authority.location
  type                     = "SELF_SIGNED"

  # Ten years for the root; the leaves it signs live hours (ADR 0112 §2).
  lifetime = "315360000s"

  # Deleting a CA that still has live certificates is refused, and a
  # deleted CA keeps its thirty-day grace period: a mistaken destroy is
  # recoverable. Not `deletion_protection`, which would make the gate
  # unable to close at plan — the shape infrastructure/CLAUDE.md records.
  deletion_protection                    = false
  skip_grace_period                      = false
  ignore_active_certificates_on_deletion = false

  key_spec {
    algorithm = "EC_P256_SHA256"
  }

  config {
    subject_config {
      subject {
        organization = var.certificate_authority.organization
        common_name  = "qip ${var.environment} internal root"
      }
    }
    x509_config {
      ca_options {
        is_ca                  = true
        max_issuer_path_length = 0
      }
      key_usage {
        base_key_usage {
          cert_sign = true
          crl_sign  = true
        }
        extended_key_usage {}
      }
    }
  }

  labels = local.labels
}

# The one template a workload certificate is issued through.
#
# `allow_subject_passthrough = false`: the subject is not an identity here and
# a requester may not choose one. `allow_subject_alt_names_passthrough = true`
# is not the loosening it reads as: with it false CA Service discards every
# requested SAN, and a certificate with no SAN carries no identity for a peer
# to check (`qip_transport::tls::PeerNames` matches DNS SANs). So the SAN
# passes through and two things bound it — this expression, which admits
# exactly one DNS SAN shaped as a service account's (the account's email
# with `@` read as `.`, injective because an account id cannot contain a
# dot), and the conditioned grant below, which admits only the requester's
# own. The template's CEL cannot see the caller; the grant's condition can
# see the request, and is per caller — so the pair is what binds a SAN to an
# identity.
resource "google_privateca_certificate_template" "workload" {
  count = local.cas_on ? 1 : 0

  project          = var.project_id
  name             = "qip-${var.environment}-workload"
  location         = var.certificate_authority.location
  description      = "mTLS workload certificates for qip Compute Engine binaries: one DNS SAN naming the requester's own service account (ADR 0112 §2)."
  maximum_lifetime = local.cas_maximum_lifetime

  identity_constraints {
    allow_subject_passthrough           = false
    allow_subject_alt_names_passthrough = true

    cel_expression {
      title       = "one SAN shaped as a service account"
      description = "Exactly one DNS SAN, a service account email with '@' as '.'. Each requester's IAM condition narrows it to its own."
      expression  = local.cas_san_shape
    }
  }

  predefined_values {
    ca_options {
      is_ca = false
    }
    key_usage {
      base_key_usage {
        digital_signature = true
        key_encipherment  = true
      }
      extended_key_usage {
        server_auth = true
        client_auth = true
      }
    }
  }

  labels = local.labels

  depends_on = [google_project_service.security]
}

# Who may request a leaf: exactly the three binaries' identities, each only
# through the template and only for its own SAN. Derived, never listed —
# `certificate_authority.requesters` is refused — so the set follows the
# machines this environment declares and nothing else can be in it. The
# template is written `<project id>/-/<id>` because that is the form CA
# Service evaluates, and a requester must therefore name the template by
# project id, never number (QIP_CAS_CERTIFICATE_TEMPLATE below is that form).
resource "google_privateca_ca_pool_iam_member" "requesters" {
  for_each = local.cas_on ? local.cas_requesters : {}

  project = var.project_id
  ca_pool = google_privateca_ca_pool.internal[0].id
  role    = "roles/privateca.certificateRequester"
  member  = "serviceAccount:${each.value}"

  condition {
    title       = "own-san-via-workload-template"
    description = "Only through the workload template, and only for the SAN naming this service account."
    expression  = "api.getAttribute('privateca.googleapis.com/template', '') == '${var.project_id}/-/${google_privateca_certificate_template.workload[0].name}' && api.getAttribute('privateca.googleapis.com/subject_alt_names', []).hasOnly(['dns:${local.cas_san_of[each.key]}'])"
  }

  lifecycle {
    precondition {
      condition     = each.value == local.cas_requester_emails[each.key]
      error_message = "The planned email for ${each.key} is not the email of the account Google created; the grant and its SAN would name an identity nothing runs as."
    }
  }
}

# --- VPC Service Controls (SEC-9129) -----------------------------------------
#
# A perimeter around this project's data, ledger and AI services, so a
# credential that leaks cannot copy them out to a project outside it.
#
# Organisation-scoped, which this configuration otherwise is not: the
# access policy lives on the organisation and is not created here (the
# repository creates no organisation resource, and `modules/scc` records
# why). The perimeter is this repository's; the policy it sits in is named
# by number. Enforced by default — a perimeter in dry run blocks nothing —
# with dry run available for the first apply, deliberately, as a field.
#
# Artifact Registry is not in the default list, on purpose: the build
# registry is read across projects by every later environment
# (R12 CICD-9112), and restricting it without a rule for those readers would
# stop every promotion. The rule now exists beside it (R12-SEC-10055,
# `local.registry_in_perimeter`): an environment that lists
# `artifactregistry.googleapis.com` gets one ingress policy, in the enforced
# status and in the dry-run spec alike, naming `registry_promotion_readers`
# and nobody else, for this project and the registry's read permissions
# only. Seen from a later environment's perimeter the same crossing is its
# CI identity's egress into this project; that half needs a variable naming
# the build project, which no environment has yet. Adding the service to the
# default list is still a decision of its own (`variables.tf`).
resource "google_access_context_manager_service_perimeter" "data" {
  count = local.vpc_on ? 1 : 0

  parent         = "accessPolicies/${var.vpc_service_controls.access_policy}"
  name           = "accessPolicies/${var.vpc_service_controls.access_policy}/servicePerimeters/qip_${replace(var.environment, "-", "_")}_data"
  title          = "qip ${var.environment} data, ledger and AI"
  perimeter_type = "PERIMETER_TYPE_REGULAR"

  use_explicit_dry_run_spec = !var.vpc_service_controls.enforced

  dynamic "status" {
    for_each = var.vpc_service_controls.enforced ? [1] : []
    content {
      resources           = ["projects/${local.project_number}"]
      restricted_services = sort(tolist(var.vpc_service_controls.restricted_services))

      dynamic "ingress_policies" {
        for_each = length(var.vpc_service_controls.ingress_identities) > 0 ? [1] : []
        content {
          ingress_from {
            identities = sort(tolist(var.vpc_service_controls.ingress_identities))
            sources {
              access_level = "*"
            }
          }
          ingress_to {
            resources = ["*"]
            operations {
              service_name = "*"
            }
          }
        }
      }

      dynamic "ingress_policies" {
        for_each = length(local.registry_promotion_identities) > 0 ? [1] : []
        content {
          ingress_from {
            identities = local.registry_promotion_identities
            sources {
              access_level = "*"
            }
          }
          ingress_to {
            resources = ["projects/${local.project_number}"]
            operations {
              service_name = "artifactregistry.googleapis.com"
              dynamic "method_selectors" {
                for_each = local.registry_promotion_permissions
                content {
                  permission = method_selectors.value
                }
              }
            }
          }
        }
      }
    }
  }

  dynamic "spec" {
    for_each = var.vpc_service_controls.enforced ? [] : [1]
    content {
      resources           = ["projects/${local.project_number}"]
      restricted_services = sort(tolist(var.vpc_service_controls.restricted_services))

      # The same ingress the enforced status carries. A dry run is reviewed
      # for violations before it is enforced (R12-SEC-10055); without these
      # the pipeline's own calls would be logged as violations enforcement
      # allows, and the review would be reading noise.
      dynamic "ingress_policies" {
        for_each = length(var.vpc_service_controls.ingress_identities) > 0 ? [1] : []
        content {
          ingress_from {
            identities = sort(tolist(var.vpc_service_controls.ingress_identities))
            sources {
              access_level = "*"
            }
          }
          ingress_to {
            resources = ["*"]
            operations {
              service_name = "*"
            }
          }
        }
      }

      dynamic "ingress_policies" {
        for_each = length(local.registry_promotion_identities) > 0 ? [1] : []
        content {
          ingress_from {
            identities = local.registry_promotion_identities
            sources {
              access_level = "*"
            }
          }
          ingress_to {
            resources = ["projects/${local.project_number}"]
            operations {
              service_name = "artifactregistry.googleapis.com"
              dynamic "method_selectors" {
                for_each = local.registry_promotion_permissions
                content {
                  permission = method_selectors.value
                }
              }
            }
          }
        }
      }
    }
  }

  lifecycle {
    # Decision 33.272: the perimeter's ingress identities are exactly
    # `qip-infra-<env>` (which applies this root) and `qip-ci-<env>` (which
    # builds, pushes and deploys), both in this project. A third identity is
    # a door nobody ruled on; a missing one stops the apply or the deploy at
    # the perimeter. The variable's own validation admits any service
    # account; this refuses every set but the one.
    precondition {
      condition     = toset(var.vpc_service_controls.ingress_identities) == toset(local.perimeter_ingress_identities)
      error_message = "vpc_service_controls.ingress_identities must be exactly ${jsonencode(local.perimeter_ingress_identities)} (decision 33.272): the platform root's applier and the pipeline, in this project, and nobody else."
    }
  }

  depends_on = [google_project_service.security]
}

# --- Sensitive Data Protection (SEC-9134) ------------------------------------
#
# Discovery over the lake and analytics: the lake bucket and the analytics
# dataset, named below, are profiled monthly for the info types below, and
# nothing else is; a de-identification template is published for the
# pipelines that must redact before analytics reads. The inspect template's
# minimum likelihood is POSSIBLE — a scanner tuned to report only certainty
# reports nothing a reviewer did not already know.
resource "google_data_loss_prevention_inspect_template" "pii" {
  count = local.sdp_on ? 1 : 0

  parent       = "projects/${var.project_id}/locations/${var.region}"
  template_id  = "qip-${var.environment}-pii"
  display_name = "qip ${var.environment} PII and financial identifiers"
  description  = "What discovery looks for in the lake and analytics (SEC-9134)."

  inspect_config {
    min_likelihood = "POSSIBLE"

    dynamic "info_types" {
      for_each = sort(tolist(var.sensitive_data_protection.info_types))
      content {
        name = info_types.value
      }
    }
  }

  depends_on = [google_project_service.security]
}

resource "google_data_loss_prevention_deidentify_template" "redact" {
  count = local.sdp_on ? 1 : 0

  parent       = "projects/${var.project_id}/locations/${var.region}"
  template_id  = "qip-${var.environment}-redact"
  display_name = "qip ${var.environment} redaction"
  description  = "Replaces every finding with its info-type name before analytics reads it (SEC-9134)."

  deidentify_config {
    info_type_transformations {
      transformations {
        primitive_transformation {
          replace_with_info_type_config = true
        }
      }
    }
  }

  depends_on = [google_project_service.security]
}

# Scoped, not catch-all (R12-SEC-9134, decision 33.262). Until 2026-12-11 the
# two targets were `other_tables {}` and `others {}`: every table and every
# bucket in the project, re-profiled as often as they change. That is a bill
# with no bound — discovery is priced per byte profiled — and decision 33.262
# funds one discovery run over the lake with a monthly ceiling, not a
# standing scan of everything this project ever holds. So the profiled set is
# named: the lake (the archive bucket, whose `lake/` prefixes are the tick
# lake) and the analytics dataset (the research warehouse), each refreshed
# monthly. The catch-alls stay, last, as `disabled {}`: a resource matching no
# named target is explicitly not profiled, rather than profiled by whatever
# the service's default happens to be.
#
# The scope comes from `module.data`, so it exists only where the store does;
# `sensitive_data_protection` set while either is off is refused below rather
# than planned as a scan of nothing that reads as a clean lake.
locals {
  sdp_lake_bucket       = module.data.archive_bucket
  sdp_analytics_dataset = module.data.bigquery_dataset_id
  sdp_refresh           = "UPDATE_FREQUENCY_MONTHLY"
}

resource "google_data_loss_prevention_discovery_config" "lake" {
  count = local.sdp_on ? 1 : 0

  parent   = "projects/${var.project_id}/locations/${var.region}"
  location = var.region
  status   = "RUNNING"

  inspect_templates = [google_data_loss_prevention_inspect_template.pii[0].id]

  # The analytics dataset, every table in it, monthly.
  targets {
    big_query_target {
      filter {
        tables {
          include_regexes {
            patterns {
              project_id_regex = "^${var.project_id}$"
              dataset_id_regex = "^${coalesce(local.sdp_analytics_dataset, "unset")}$"
              table_id_regex   = ".*"
            }
          }
        }
      }
      cadence {
        schema_modified_cadence {
          types     = ["SCHEMA_NEW_COLUMNS"]
          frequency = local.sdp_refresh
        }
        table_modified_cadence {
          types     = ["TABLE_MODIFIED_TIMESTAMP"]
          frequency = local.sdp_refresh
        }
        inspect_template_modified_cadence {
          frequency = local.sdp_refresh
        }
      }
    }
  }

  # Every other table: explicitly not profiled.
  targets {
    big_query_target {
      filter {
        other_tables {}
      }
      disabled {}
    }
  }

  # The lake bucket, monthly.
  targets {
    cloud_storage_target {
      filter {
        cloud_storage_resource_reference {
          project_id  = var.project_id
          bucket_name = coalesce(local.sdp_lake_bucket, "unset")
        }
      }
      generation_cadence {
        refresh_frequency = local.sdp_refresh
        inspect_template_modified_cadence {
          frequency = local.sdp_refresh
        }
      }
    }
  }

  # Every other bucket: explicitly not profiled.
  targets {
    cloud_storage_target {
      filter {
        others {}
      }
      disabled {}
    }
  }

  lifecycle {
    precondition {
      condition     = local.sdp_lake_bucket != null && local.sdp_analytics_dataset != null
      error_message = "sensitive_data_protection is set and the lake or the analytics dataset does not exist here (enable_cloud_storage and enable_bigquery must both be true). Discovery is scoped to those two by name; with either missing it would profile nothing and read as a clean lake. Apply the enable_cloud_storage hunk first (decision 33.262), then this one."
    }
  }

  depends_on = [google_project_service.security]
}

# The consequence of restricting Artifact Registry while no promotion reader
# is named (R12-SEC-10055, decision 33.296), stated by the plan rather than
# left for a reader to infer: no later environment can read this registry
# across the perimeter until `registry_promotion_readers` names its CI account
# and Cloud Run service agent. Dev restricts the registry with the list empty,
# because no later environment exists; the day one is enabled, this output is
# the line that says what must change first. Null wherever the registry is
# not restricted or readers are named.
output "registry_promotion_gap" {
  description = "Set when Artifact Registry is inside the perimeter and no promotion reader is named: what a later environment needs before it can read the registry."
  value       = local.registry_in_perimeter && length(local.registry_promotion_identities) == 0 ? "artifactregistry.googleapis.com is restricted and registry_promotion_readers is empty: no later environment can read this registry across the perimeter until its CI account and Cloud Run service agent are named there" : null
}

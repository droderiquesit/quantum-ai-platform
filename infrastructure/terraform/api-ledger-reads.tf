# qip-api reads qip-ledgerd (R12-CAPITAL-4086, decisions 33.339 and 33.342).
#
# qip-api reads the ledger's obligations before every cycle, and since 33.341
# its custody-halt outbox, over mutual TLS: qip-api originates it with a
# short-lived CA Service certificate for its own account, key in memory, and
# the ledger's one listener admits qip-api's name alone. Everything that link
# needs on qip-api's side is here, behind one switch that is off everywhere:
#
#   * the environment the reader is built from: the ledger's URL, named by
#     the host its certificate carries, and the CA Service settings;
#   * the pool's CA certificates as a configuration file, mounted under the
#     directory its own hash names (ADR 0245), at QIP_TLS_TRUST_ROOTS_PATH;
#   * a private DNS answer for that host, because rustls checks the ledger's
#     certificate against the URL's host and the ledger's only SAN is its
#     service-account-shaped name, which nothing else resolves.
#
# Off, none of it renders: qip-api's banner says NOT READ, and the survival
# waterfall reserves nothing the ledger holds, which is the honest state of
# a deployment with no ledger to read. The flip is a protected patch applied
# at release (docs/blueprint/lanes/wave1204-B23-R12-CAPITAL-4086-*), because
# a manifest on main is a deployment once Argo CD syncs it.

variable "api_reads_ledger" {
  description = <<-EOT
    Whether qip-api reads qip-ledgerd over the 33.339 mutual-TLS link. Off by
    default and in every environment. On requires a declared ledger and the
    CA Service pool, both refused at plan when absent.
  EOT
  type        = bool
  default     = false

  validation {
    condition     = !var.api_reads_ledger || (var.ledgerd != null && var.certificate_authority != null)
    error_message = "api_reads_ledger is true with no ledger or no CA Service pool declared; qip-api would be pointed at a listener that does not exist, or would hold no certificate to present. Declare ledgerd and certificate_authority, or leave api_reads_ledger false."
  }
}

locals {
  # The ledger's certificate name, as the template issues it: its service
  # account email with the `@` turned into a dot, the shape security.tf's
  # cas_san_of gives every requester. Built from the ledger module's account
  # id rather than read from cas_san_of, which depends on qip-api's own
  # account and so on the catalogue this feeds.
  ledger_san_host = var.api_reads_ledger ? "${module.ledgerd[0].service_account_id}.${var.project_id}.iam.gserviceaccount.com" : ""

  # The environment qip-api's reader is built from when the switch is on.
  api_ledger_env = var.api_reads_ledger ? {
    QIP_LEDGERD_URL              = "https://${local.ledger_san_host}:${split(":", module.ledgerd[0].read_api)[1]}"
    QIP_TLS_MODE                 = "cas"
    QIP_CAS_CA_POOL              = local.cas_runtime.ca_pool
    QIP_CAS_CERTIFICATE_TEMPLATE = local.cas_runtime.template
    QIP_CAS_LIFETIME_SECS        = tostring(local.cas_runtime.lifetime_secs)
  } : {}

  # The pool's CA certificates, as qip-api's one Terraform-derived
  # configuration file. Not in `optional_config_files`, whose arms are each
  # a committed file a tfvars names: these bytes exist only once the pool is
  # applied (SEC-10054), so the manifest's hash directory is filled at
  # release by scripts/ledger-trust-roots-dir.sh from the applied bytes.
  api_ledger_config_files = var.api_reads_ledger ? {
    ledger-trust-roots = {
      content           = local.cas_runtime.trust_roots
      file_name         = "tls-trust-roots.pem"
      content_type      = "application/x-pem-file"
      env_file_variable = "QIP_TLS_TRUST_ROOTS_PATH"
    }
  } : {}
}

# rustls verifies the ledger's certificate against the URL's host, and that
# host is a service-account-shaped name. A private zone for exactly that one
# name, visible only on the Service VPC qip-api egresses through, so the
# answer shadows nothing else under iam.gserviceaccount.com.
resource "google_dns_managed_zone" "ledger_san" {
  count = var.api_reads_ledger ? 1 : 0

  project     = var.project_id
  name        = "qip-${var.environment}-ledger-san"
  dns_name    = "${local.ledger_san_host}."
  description = "The ledger's certificate name, resolved for qip-api alone (decision 33.342)."
  visibility  = "private"

  private_visibility_config {
    networks {
      network_url = module.network.service_network_id
    }
  }

  labels = local.labels

  depends_on = [module.services]
}

resource "google_dns_record_set" "ledger_san" {
  count = var.api_reads_ledger ? 1 : 0

  project      = var.project_id
  managed_zone = google_dns_managed_zone.ledger_san[0].name
  name         = "${local.ledger_san_host}."
  type         = "A"
  ttl          = 300
  rrdatas      = [var.ledgerd.internal_address]
}

output "ledger_trust_roots_pem" {
  description = "The CA Service pool's certificates qip-api verifies the ledger against, the bytes the release seeds into qip-ledger-trust-roots and hashes for the manifest's directory; null while api_reads_ledger is off."
  value       = var.api_reads_ledger ? local.cas_runtime.trust_roots : null
}

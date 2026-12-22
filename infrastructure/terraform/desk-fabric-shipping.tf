# The desk's fills and operations shipped to the event fabric by the two
# central services that run a `DeskShipper` (R12-LEDGER-5018, decisions 33.472,
# 33.473, 33.475, 33.476), behind one switch that is off everywhere.
#
# Who ships: qip-fastbrain (trust zone `intelligence`) and qip-deepbrain
# (`cognition`) and no other service, because `modules/trust-zones` sanctions a
# `publish` path to `control-fabric` from those two zones only. qip-api keeps
# its NOT SHIPPED start-up line.
#
# How: the pattern decision 33.315 gave qip-api to reach the ledger. Each
# shipping service is a CA Service requester (security.tf), reaches the broker
# over workload TLS, and is admitted by its certificate and by its producer
# token, a mounted file beside the certificate (decision 33.490, 33.331). The
# network hop is the Direct VPC egress the manifests already
# declare; nothing here changes it. The stream catalogue the shipper checks its
# produce grant against reaches the container as a configuration file, mounted
# by the manifest's config-files secret volume, named by
# QIP_DESK_SHIP_CATALOGUE_PATH; the shipper refuses to start without it
# (decision 33.449).
#
# Off, none of it renders, no service is a requester, and the shippers print
# NOT SHIPPED, which is the honest state of a deployment with no broker.

variable "desk_ships_to_fabric" {
  description = <<-EOT
    Whether qip-fastbrain and qip-deepbrain ship the desk's records to the
    event-fabric broker over workload TLS. Off by default and in every
    environment. On requires a declared broker and the CA Service pool, both
    refused at plan when absent.
  EOT
  type        = bool
  default     = false

  validation {
    condition     = !var.desk_ships_to_fabric || (var.event_fabric_broker != null && var.certificate_authority != null)
    error_message = "desk_ships_to_fabric is true with no event_fabric_broker or no CA Service pool declared; the desk shippers would be pointed at a broker that does not exist, or would hold no certificate to present. Declare both, or leave desk_ships_to_fabric false."
  }
}

locals {
  # Each shipping service's own broker token (decision 33.490): one Secret
  # Manager secret per service, mounted as a file the shipper reads through the
  # `_FILE` indirection, its sha256 in the broker's token map under the
  # identity the service already holds (`reflex:desk`, `reflex:desk-deep`).
  # Seeded at release, never a value in a committed file.
  desk_ship_token_secret_names = { for name in local.desk_shippers : name => "qip-fabric-token-desk-${name}" }

  # The mount, per service, in the shape `modules/cloudrun` takes.
  desk_ship_secret_mounts = {
    for name in local.desk_shippers : name => {
      fabric-token = {
        secret_id         = module.secrets.secret_ids[local.desk_ship_token_secret_names[name]]
        file_name         = "fabric-token"
        env_file_variable = "QIP_FABRIC_TOKEN_FILE"
      }
    }
  }

  # The grant identity each shipping service presents (decision 33.491): the one
  # it already holds on the outcomes stream, now also produce on the operations
  # stream. `qip-fastbrain`'s chain is `desk` and `qip-deepbrain`'s is
  # `desk-deep`; an acceptance test holds these to the binaries' constants.
  desk_ship_identity = {
    fastbrain = "reflex:desk"
    deepbrain = "reflex:desk-deep"
  }

  # The services that run a DeskShipper, and only those. Written once: the
  # requester set (security.tf), the broker's admitted peers (fabric.tf) and
  # the catalogue's environment below all read it, so the three cannot name
  # different services.
  desk_shipper_services = ["fastbrain", "deepbrain"]
  desk_shippers         = var.desk_ships_to_fabric ? local.desk_shipper_services : []

  # Where a shipper reaches the broker. Cloud Run cannot route to the broker's
  # Fabric address, so once the broker has a service-network interface (decision
  # 33.492, corrected by 33.512) the shippers are told that interface's address,
  # the first broker's, which the broker module reserves; without it, the Fabric
  # address the ledger's consumer uses.
  desk_ship_fabric_url = (
    local.fabric_service == null
    ? local.ledger_fabric_url
    : "https://${local.fabric_service_addresses[var.event_fabric_broker.internal_address]}:${local.fabric_broker_port}"
  )

  # What a shipping service is told. The broker's address is the one the
  # ledger's own consumer is given (`ledger_fabric_url`), so the two cannot
  # disagree about where the broker is. QIP_DESK_SHIP_CATALOGUE_PATH is not written
  # here: the config file below names it through its `env_file_variable`.
  desk_ship_env = var.desk_ships_to_fabric ? {
    QIP_FABRIC_URL               = local.desk_ship_fabric_url
    QIP_TLS_MODE                 = "cas"
    QIP_CAS_CA_POOL              = local.cas_runtime.ca_pool
    QIP_CAS_CERTIFICATE_TEMPLATE = local.cas_runtime.template
    QIP_CAS_LIFETIME_SECS        = tostring(local.cas_runtime.lifetime_secs)
  } : {}

  # The committed catalogue the broker is handed, as the shipper's one fabric
  # configuration file (the desk-operations patch swaps it for the merged one
  # the broker is handed when that flag is on), plus the
  # pool's CA certificates it verifies the broker against. Both are bytes the
  # reviewed commit holds or the applied pool yields; the hash directory the
  # manifest names is filled at release.
  desk_ship_config_files = var.desk_ships_to_fabric ? {
    desk-ship-catalogue = {
      content           = file("${path.module}/../event-fabric/streams.local.json")
      file_name         = "desk-ship-streams.json"
      content_type      = "application/json"
      env_file_variable = "QIP_DESK_SHIP_CATALOGUE_PATH"
    }
    fabric-trust-roots = {
      content           = local.cas_runtime.trust_roots
      file_name         = "tls-trust-roots.pem"
      content_type      = "application/x-pem-file"
      env_file_variable = "QIP_TLS_TRUST_ROOTS_PATH"
    }
  } : {}
}

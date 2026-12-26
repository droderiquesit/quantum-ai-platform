# The platform's infrastructure.
#
# Every default here is the restrictive one. A runtime with no external
# addresses, no route to the internet except what a trust zone names, secrets
# that reach a process only as files, and an admission policy that refuses an
# image nobody signed is harder to stand up than one without — and the
# difficulty is the point, because the alternative is a platform that trades
# real money on a network anyone can reach.
#
# The shape is the blueprint's (ADR 0022, ADR 0024): every warm binary on
# Cloud Run, scaling to zero, its identity from `catalogue.tf` and its
# `RunService` manifest under `infrastructure/gitops/envs/`; one dedicated
# Compute Engine machine per region for the execution node, from
# `execution_nodes`; thirteen trust zones with default deny between them, from
# `trust_zones`. The one Kubernetes cluster here (ADR 0036, behind
# `gitops_enabled`) runs the three controllers that reconcile those manifests
# and no trading binary.
#
# Nothing in this configuration enables live trading. The autonomy ceiling is
# an application setting, deliberately not an infrastructure one, so that
# changing it is a decision someone makes rather than a side effect of a
# deployment — and `variables.tf` refuses the three live rungs at plan time.

terraform {
  required_version = ">= 1.9.0"

  required_providers {
    google = {
      source  = "hashicorp/google"
      version = "~> 6.12"
    }
    # One resource needs it: the Vertex AI metadata store, which records the
    # lineage of a managed training run and has no GA equivalent. Declared
    # rather than reached for implicitly, because `terraform validate` accepts
    # a module using an undeclared provider and only `plan` refuses it — so an
    # undeclared provider is a configuration that passes CI and fails on the
    # day somebody applies it.
    google-beta = {
      source  = "hashicorp/google-beta"
      version = "~> 6.12"
    }
  }

  # State holds secret material references and the full topology. It lives in
  # a bucket with versioning and customer-managed encryption, never on a
  # workstation.
  backend "gcs" {
    prefix = "qip/state"
  }
}

provider "google" {
  project = var.project_id
  region  = var.region
}

provider "google-beta" {
  project = var.project_id
  region  = var.region
}

# The project's numeric id, asked for rather than typed in.
#
# Two IAM bindings name Google's own service agents, which are identified by
# number and not by id. Requiring the operator to supply it made the number a
# second source of truth that can disagree with `project_id` — and when it
# does, the bindings are granted to service agents in whatever project that
# number belongs to, which applies cleanly and grants nothing.
#
# `var.project_number` overrides this for the case the lookup cannot run; see
# the variable.
data "google_project" "this" {
  count      = var.project_number == null ? 1 : 0
  project_id = var.project_id
}

locals {
  # `tonumber` because the data source reports the number as a string and
  # every consumer of it declares a `number`.
  project_number = var.project_number != null ? var.project_number : tonumber(one(data.google_project.this[*].number))

  # Whether this environment's ceiling could reach a real venue at all.
  #
  # The one definition. Three places answered this question in three
  # spellings — the resource label below, the `live_capable` output, and the
  # `venue_credential_readable` predicate each execution node is given — and two
  # of the three were the same sentence read backwards. The ladder has six
  # rungs; `variables.tf` refuses the three live ones at plan time, so the only
  # values that reach here are `observation`, `advisory` and `paper_trading`,
  # and `!= "paper_trading"` is true for exactly the two rungs *below* the
  # paper one. An operator hardening an environment to `observation` — the move
  # `variables.tf`'s own error message invites — was labelled live-capable and
  # got a `live_capable = true` output. The safest rung produced the loudest
  # alarm, and the console renders that alarm as "investigate before trusting
  # anything else on screen".
  #
  # Naming the live rungs states the property instead of its complement, and it
  # is false for every configuration that can pass validation. Having one
  # expression rather than three is the other half of the fix: the inversion
  # spread because a reader who corrected one spelling had no way to know about
  # the other two.
  ceiling_reaches_a_venue = contains(["supervised_live", "limited_autonomous_live", "autonomous_live"], var.autonomy_ceiling)

  # Every resource carries these, so an unlabelled resource is visibly an
  # unmanaged one.
  labels = {
    platform    = "qip"
    environment = var.environment
    managed_by  = "terraform"
    # Who answers for it and where it runs (R12-FINOPS-10134): the two keys a
    # cost query most often groups by and no other label carried.
    owner  = var.owner
    region = var.region
    # Whether this environment is permitted to reach a real venue. Labelled so
    # a query can answer "which of our deployments can trade" without reading
    # application configuration.
    #
    # A label value is a string, and it stays one — a query filtering on
    # `live_capable=false` is the consumer, not a Terraform expression. But it
    # is `tostring` of the local rather than a ternary over two string
    # literals, because a ternary is exactly the shape the inversion hid in
    # once: swapping its arms is a one-character edit that reads as correct.
    live_capable = tostring(local.ceiling_reaches_a_venue)
  }

  # Restricted Google APIs range. The one range through which a workload reaches
  # Google APIs (restricted.googleapis.com) without leaving the VPC and without a
  # route to anywhere else. `modules/network`'s private zone resolves every
  # `*.googleapis.com` to it. This is 199.36.153.4/30, not the private range
  # (199.36.153.8/30).
  private_google_apis = "199.36.153.4/30"

  # Where the central plane is, from a node's point of view: the ranges of
  # the trust zones the catalogue's workloads attach through, and the private
  # Google API endpoint. Derived from the catalogue and the declared zones
  # rather than typed, so a zone that moves moves the nodes' rule with it.
  central_plane_ranges = concat(
    [
      for zone in distinct([for workload in local.cloud_run_catalogue : workload.trust_zone]) :
      var.trust_zones[zone].subnet_cidr
      if contains(keys(var.trust_zones), zone)
    ],
    [local.private_google_apis],
  )

  # GitHub, from the management zone, on 443 — the one thing outside the VPC
  # the control plane's reconcilers reach (ADR 0036): Argo CD clones this
  # repository and Kargo commits a promotion to it. The four blocks are the
  # `web`, `api` and `git` ranges GitHub publishes at api.github.com/meta;
  # the Azure-hosted single addresses in that list change too often to pin
  # and are not needed for git over HTTPS.
  #
  # Split into /24s here rather than declared as /20s in the tfvars, because
  # `modules/trust-zones` refuses an allowlist entry wider than a /24 and
  # that refusal is worth keeping: a /20 typed by hand is the range that
  # turns out to contain something else, and a /24 generated from a
  # published /20 is the same coverage with the source named on every rule.
  # Forty rules is the honest count of what "GitHub" is as addresses.
  github_ranges = {
    "140.82.112.0/20"  = 4
    "143.55.64.0/20"   = 4
    "185.199.108.0/22" = 2
    "192.30.252.0/22"  = 2
  }
  github_egress = var.gitops_enabled ? merge([
    for block, newbits in local.github_ranges : {
      for index in range(pow(2, newbits)) :
      "gh-${replace(split("/", cidrsubnet(block, newbits, index))[0], ".", "-")}" => {
        zone    = "management"
        cidr    = cidrsubnet(block, newbits, index)
        port    = 443
        purpose = "source-control"
        note    = "GitHub, from the ${block} block api.github.com/meta publishes for web, api and git; Argo CD reads and Kargo writes this repository over HTTPS (ADR 0036)."
      }
    }
  ]...) : {}

  # One mesh token per provisioned node (decision 33.343). qip-api serves
  # every cell's lane on its one Cloud Run port and holds only each token's
  # sha256, so a lane's poll or publish carrying another cell's token is
  # refused before any inbox is read. IAM admits the node to Cloud Run; it
  # does not say which cell the caller is, which is why the token is a second
  # check rather than a replacement for the first. Created by
  # `modules/secrets` like the fabric token, so it carries the platform's
  # key, rotation and topic, and keyed by node so the node's module receives
  # its own secret and nobody else's. Its first version is written at
  # release, by a person, and never by Terraform.
  #
  # Gated on `execution_nodes_enabled` alone, the flag the node module and
  # the run.app zone follow: the token exists exactly where a node does.
  mesh_token_secret_names = !var.execution_nodes_enabled ? {} : {
    for node_id, _ in var.execution_nodes : node_id => "qip-mesh-token-${node_id}"
  }
}

# The APIs everything else assumes.
#
# First, and everything below takes an explicit dependency on it. Without that
# ordering Terraform is free to create a subnet before the API that creates
# subnets is on, and the first apply into a fresh project stops partway with a
# `SERVICE_DISABLED` error — after the network exists, which is the state
# somebody then has to reason about.
#
# Not behind a flag, for the same reason as Binary Authorization below: the off
# position of that switch is the gap. An already-enabled API is adopted without
# a call, so this costs an existing project nothing.
#
# The conditional half mirrors the flags further down this file rather than
# reading them, so an API is enabled exactly when the resource that needs it is
# created. modules/services/BOOTSTRAP.md has the two things that must be true
# before even this can run.
module "services" {
  source = "./modules/services"

  project_id = var.project_id

  enable_bigquery                = var.enable_bigquery
  enable_alloydb                 = var.enable_alloydb
  enable_bigtable                = var.enable_bigtable
  enable_memorystore             = var.enable_memorystore
  enable_spanner                 = var.enable_spanner
  enable_vertex_ai               = var.enable_vertex_ai
  enable_security_command_center = var.enable_security_command_center
  enable_gitops                  = var.gitops_enabled

  # build-pool.tf. Off everywhere until the owner turns the pool on.
  enable_cloud_build_private_pool = var.cloud_build_private_pool_enabled

  # On in every environment (R12-SEC-10013, reader r72). The planned
  # connectivity tests below exist only where a broker or a ledger machine
  # does, but the crawler probe (scripts/probe-crawler-egress.sh) tests
  # from the Cloud Run revisions the catalogue deploys in every
  # environment, and it needs this API wherever it runs. Gating the API on
  # the two machines left dev, which declares neither, with a release step
  # telling a person to enable it by hand: a step outside any committed
  # configuration. Enabling the API bills nothing; each test run is billed
  # under decision 33.352's ceiling.
  enable_connectivity_tests = true

  # False. Disabling an API on destroy does not revoke access, it deletes the
  # resources under it — including ones this configuration never created. See
  # the variable.
  disable_services_on_destroy = var.disable_services_on_destroy
}

module "network" {
  source = "./modules/network"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  region      = var.region
  environment = var.environment
  labels      = local.labels

  # The console's route to the platform (ADR 0018). Null in an environment
  # that has not opted in, which creates neither the subnet nor the console's
  # identity.
  console_egress_cidr = var.console_egress_cidr

  # Decision 33.343: an execution node reaches qip-api's mesh spine at the
  # API's run.app URL through the restricted VIP, which needs the Reflex
  # network to resolve run.app there. Gated on the same flag that provisions
  # a node, so an environment with no node changes no resolver.
  run_app_private_zone = var.execution_nodes_enabled
}

module "secrets" {
  source = "./modules/secrets"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id     = var.project_id
  project_number = local.project_number
  region         = var.region
  environment    = var.environment
  labels         = local.labels

  # One protection level for every key in the configuration; this module owns
  # the ring the other three keys hang off.
  kms_protection_level = var.kms_protection_level

  # Which secrets exist. Their values are never in Terraform: the resource is
  # created empty and the value is written out of band, so a state file that
  # leaks does not leak credentials.
  secret_names = [
    # Four bearer tokens, one per role `qip_api::auth::Role` defines. There
    # was a fifth, qip-token-approver, and it held a credential for a role no
    # route in `qip-api` required — a secret created, granted, seeded and
    # rotated in every environment, whose holder could do exactly what the
    # analyst token could do. The role was removed rather than given a route,
    # because the only approval the API exposes already requires the operator
    # role. Recreating the container here without a role to match reintroduces
    # a credential that authorises nothing.
    "qip-token-operator",
    "qip-token-analyst",
    "qip-token-viewer",
    "qip-token-monitor",
    # The key the console signs its own session cookies with (ADR 0019,
    # ADR 0094). Not a platform credential: it authenticates nobody anywhere
    # but the portal, and it is here because the portal is deployed from a
    # manifest now, and a manifest cannot run the `gcloud secrets create` the
    # old shell deploy did. A container in every environment for the reason
    # the venue credential is in every environment — a uniform deployment —
    # and empty until an operator writes one `openssl rand` version into it,
    # out of band, the way every value in this list arrives.
    "qip-session-secret",
    # The venue credential. Present in every environment so the deployment is
    # uniform; readable only where the autonomy ceiling permits live trading.
    "qip-venue-credential",
    "qip-quantum-token",
    # The key a node verifies a capital envelope's signature against.
    # Held as a secret for its integrity rather than its confidentiality:
    # somebody who can replace it can mint envelopes, which is the one way a
    # cell's bound can be widened without the central plane agreeing.
    "qip-capital-envelope-key",
    # The market-data vendor's API key, read by
    # `qip_market_ingestion::rest::RestMarketDataAdapter`. It travels in a
    # request header and never in a URL, so it must not be assembled into one
    # here either: the adapter reads it from the environment at start-up and
    # redacts it from every Debug rendering.
    "qip-market-data-key",
    # The two halves of the Alpaca market-data credential, named by the shipped
    # connector manifest as `QIP_ALPACA_API_SECRET_KEY` and its companion
    # `QIP_ALPACA_API_KEY_ID`, and mounted as files on the API and the fast
    # brain by `catalogue.tf`. Created empty in every environment for the same
    # reason the venue credential is — a uniform deployment — and empty is the
    # state they are in today: nobody has registered with Alpaca, the source's
    # terms are unread, and both admission gates refuse it.
    #
    # They exist so that `GET /registrations` can print a command a person can
    # actually run. That route renders `gcloud secrets versions add
    # qip-alpaca-api-secret-key --data-file=-`, and a runbook step naming a
    # container that does not exist is a step that fails at the moment somebody
    # finally follows it — after they have read the terms and created the key,
    # which is the worst moment to discover the infrastructure was never
    # declared. Terraform creates the container; the value is written out of
    # band by the person who registered, from stdin, and appears in no file,
    # no plan and no state.
    "qip-alpaca-api-key-id",
    "qip-alpaca-api-secret-key",
    # OpenObserve's own root login (ADR 0028), not a cloud credential: the
    # email and password `catalogue.tf` projects into the OpenObserve
    # workload's environment under ADR 0031, because that image carries no
    # shell and no `_FILE` indirection, so a mount could never have reached
    # the process. A first version is seeded by `infra.yml` when the secret
    # has none, which is what makes an `up` that creates this service able to
    # start it. Created in every environment for the same reason the venue
    # credential is — a uniform deployment — even though the workload that
    # mounts it exists only once `vendored_openobserve_image_digest` names a
    # digest.
    "qip-openobserve-root-email",
    "qip-openobserve-root-password",
    # The two GitHub App installations of ADR 0036 decision 3 — the read-only
    # one Argo CD clones with and the write-scoped one Kargo commits with —
    # each as one JSON payload holding the App id, the installation id and
    # the private key. Created empty here, seeded out of band by a person who
    # holds the App, and readable only by the one controller identity
    # `modules/gitops-control-plane` grants; `infra.yml`'s bootstrap projects
    # the payload into the controller's namespace as a Kubernetes Secret and
    # never logs it. The private key is the one long-lived third-party
    # credential this platform holds, and the ADR names its rotation as
    # somebody's schedule rather than assuming one. Created in every
    # environment for the same reason the venue credential is.
    "qip-github-app-argocd",
    "qip-github-app-kargo",
    # Argo CD's local admin password, as a bcrypt hash.
    #
    # The base ships `admin.enabled: "false"` and deletes Dex, which together
    # leave Argo CD with no identity at all to authenticate as — an operator
    # who passes IAP arrives at a login page with no account. So a credential
    # exists, and it is the *second* gate rather than the only one: IAP
    # decides who may reach the service, this decides who may act on it.
    # Either alone would be a single point of failure in front of a
    # controller that can reconcile arbitrary manifests into the cluster.
    #
    # Created empty, like every other secret here. `infra.yml`'s bootstrap
    # projects it into `argocd-secret` and refuses to enable the account when
    # the secret holds no version, so an unseeded environment gets a control
    # plane nobody can log into rather than one with a blank password.
    "qip-argocd-admin-password",
    # Two committed files, and no credential in either. What these two slots
    # hold is public by construction — every byte in them was reviewed in a
    # diff — so the container's secrecy is incidental, and what it buys is a
    # versioned, audited record of which bytes each revision was given.
    #
    # They are secret containers at all because a Secret Manager volume is
    # the one file-carrying volume Config Connector's `RunService` can mount.
    # Its CRD (v1.156.0, byte-identical at upstream master) admits
    # `cloudSqlInstance`, `emptyDir` and `secret` as volume kinds and no
    # `gcs`: the API server pruned the GCS volumes the manifests under
    # `gitops/envs/<env>/` declared, the mounts never existed, and
    # `infra.yml` runs 116 and 117 show the API and the deep brain dying on
    # `Invalid path: /etc/envoy/envoy-760e37df4041e228.yaml` and the fast
    # brain on `QIP_UNIVERSE_PATH … cannot be read`. A bucket object is a
    # file a revision cannot reach; a secret version is one it can.
    #
    # Written by `infra.yml`'s seed step, from the checkout, as a new version
    # whenever the file's sha256 differs from the latest enabled version's —
    # never by Terraform, because a version in a plan is a value in state,
    # and never by an operator, because the reviewed commit is the only
    # author these bytes may have. The bucket objects `modules/cloudrun` and
    # `modules/egress-proxy` publish stay: they are Terraform's record and
    # the source of the hash each mount path is named by. The module's
    # 90-day rotation schedule applies to these two as to every container,
    # so a rotation notice will name them; the answer to it is the next
    # commit that changes the file, which the seed step writes, and not an
    # operator rotating anything.
    #
    # The instrument universe, `data/datasets/universe.json`, read by the
    # three central roots at start-up from `QIP_UNIVERSE_PATH`.
    "qip-universe-catalogue",
    # The Envoy bootstrap, `infrastructure/egress/envoy.yaml`, the egress
    # sidecar's `-c` beside the API and the deep brain. The fast brain
    # carries no sidecar and is granted no read on it; see the grant below.
    "qip-egress-bootstrap",
  ]

  # The committed files beside those two that exist only where an
  # environment's tfvars name one, created by the same resource with the same
  # key, CMEK and rotation as every slot above. Held off `secret_names` only
  # because that list is a literal the acceptance walks read line by line; a
  # null variable here creates no container at all, so an environment that
  # mounts no breadth plan holds no empty slot for one and receives no
  # rotation notice about it.
  #
  # The deep brain's breadth plan, `var.deepbrain_breadth_plan_file`, read
  # from `QIP_DEEPBRAIN_BREADTH_PLAN_PATH` (ADR 0245: one secret and one
  # volume per committed file, so it never moves the universe's path).
  # Seeded by infra.yml's committed list, which writes it only where the
  # tfvars name the same file.
  #
  # Each provisioned execution node's fabric token (decision 33.331), when a
  # broker is declared: `local.fabric_token_secret_names` in `fabric.tf`.
  #
  # Each provisioned execution node's mesh token (decision 33.343):
  # `local.mesh_token_secret_names` at the top of this file.
  optional_secret_names = concat(
    var.deepbrain_breadth_plan_file == null ? [] : ["qip-deepbrain-breadth-plan"],
    # Each desk shipper's own broker token (decision 33.490), while
    # desk_ships_to_fabric is on.
    values(local.desk_ship_token_secret_names),
    # qip-api's copy of the pool's CA certificates (decision 33.342), seeded
    # at release from the applied pool; only while api_reads_ledger.
    var.api_reads_ledger ? ["qip-ledger-trust-roots"] : [],
    values(local.fabric_token_secret_names),
    # The ledger's export signing key (R12-LEDGER-8141, decision 33.362),
    # while a ledger is declared; its first version is written at release.
    var.ledgerd == null ? [] : ["qip-ledger-export-key"],
    # The ledger's own broker token (R12-LEDGER-5013), while a ledger is declared.
    local.ledger_fabric_token_secret_name == null ? [] : [local.ledger_fabric_token_secret_name],
    values(local.mesh_token_secret_names),
  )

  # The venue credential is granted nowhere in this module. Its one reader is
  # the execution node's own account, bound in `modules/execution-node` behind
  # the same ceiling predicate and the node's shadow mode (module
  # "execution_node" below; R12-GCP-8114, ADR 0108 E3). The fast brain's Cloud
  # Run identity was named here as a second reader until 2026-10-24.

  # The console's identity and its one grant, created only where the console
  # has a route to the platform at all (ADR 0018).
  console_enabled = var.console_egress_cidr != null
}

# The read each central workload needs on the committed files above: the two
# every environment holds, and the breadth plan where the tfvars name one.
#
# At the root rather than in `modules/cloudrun`, deliberately. That module's
# `mounted` grant is keyed on `secret_mounts`, and every entry there is a
# parity contract: its `env_file_variable` must appear, as a `_FILE` value,
# in every `RunService` under `gitops/envs/<env>/`. The universe already
# reaches the binaries as `QIP_UNIVERSE_PATH` from `config_files`, and the
# bootstrap reaches the sidecar as its `-c` argument, so adding either to
# `secret_mounts` would demand a second variable in every manifest that no
# process reads — a mount declared to satisfy a grant rather than a grant
# that follows a mount. The grant is made here instead, on the identity the
# catalogue created, for the container `module.secrets` created, and the
# manifest is what pairs the two.
#
# An explicit map rather than a product of workloads and secrets, because the
# shape is not a product: the fast brain carries no egress sidecar
# (`catalogue.tf` holds `egress_proxy = false` on it as a precondition), and a
# read on the bootstrap for an identity that mounts none would be a standing
# grant on a file it has no way to use. `secretAccessor` and nothing wider —
# the reader never writes a version; `infra.yml`'s seed step does, as the
# infrastructure identity.
#
# Each entry names the container by its resource id, not by a `secret = "…"`
# attribute resolved below: `scripts/check-secrets.sh` reads a quoted value
# assigned to a key called `secret` as a credential, and a scanner exception
# for a shape that is harmless here would be an exception a real key could
# wear next time.
resource "google_secret_manager_secret_iam_member" "committed_file" {
  for_each = merge({
    "api-universe" = {
      workload  = "api"
      secret_id = module.secrets.secret_ids["qip-universe-catalogue"]
    }
    "api-egress-bootstrap" = {
      workload  = "api"
      secret_id = module.secrets.secret_ids["qip-egress-bootstrap"]
    }
    "deepbrain-universe" = {
      workload  = "deepbrain"
      secret_id = module.secrets.secret_ids["qip-universe-catalogue"]
    }
    "deepbrain-egress-bootstrap" = {
      workload  = "deepbrain"
      secret_id = module.secrets.secret_ids["qip-egress-bootstrap"]
    }
    "fastbrain-universe" = {
      workload  = "fastbrain"
      secret_id = module.secrets.secret_ids["qip-universe-catalogue"]
    }
    }, !var.api_reads_ledger ? {} : {
    # qip-api's copy of the pool's CA certificates (decision 33.342): the
    # one reader is the one workload that mounts it.
    "api-ledger-trust-roots" = {
      workload  = "api"
      secret_id = module.secrets.secret_ids["qip-ledger-trust-roots"]
    }
    }, var.deepbrain_breadth_plan_file == null ? {} : {
    # The deep brain's breadth plan, only where the tfvars name one: the
    # container exists under the same condition (`optional_secret_names`
    # above), so the index below is never evaluated against a slot that was
    # not created, and the one reader is the one workload that mounts it.
    "deepbrain-breadth-plan" = {
      workload  = "deepbrain"
      secret_id = module.secrets.secret_ids["qip-deepbrain-breadth-plan"]
    }
  })

  project   = var.project_id
  secret_id = each.value.secret_id
  role      = "roles/secretmanager.secretAccessor"
  member    = "serviceAccount:${module.cloud_run[each.value.workload].service_account_email}"
}

# The egress proxy: the one committed bootstrap, published for every rendering.
#
# Before this existed nothing on the platform could reach a vendor: the client
# refuses `https` by name and the proxy the chart described never ran. See
# modules/egress-proxy/README.md for why it is a sidecar and a systemd unit
# rather than a service of its own, and for the plan-time gate that refuses a
# widened allowlist.
module "egress_proxy" {
  source = "./modules/egress-proxy"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  region      = var.region
  environment = var.environment
  labels      = local.labels

  image_prefix      = module.registry.image_prefix
  allowed_upstreams = var.egress_allowed_upstreams

  # The metrics collector's own host, from its own output, so no tfvars file
  # names a host carrying the project number (decision 33.468). Null while
  # there is no collector, which renders the bootstrap without the listener.
  collector_host = length(module.openobserve) == 0 ? null : trimprefix(module.openobserve[0].uri, "https://")
}

# The trust zones (blueprint §46.1): a subnet, a tag and a default deny in
# both directions per zone; a path only where the tfvars name one and this
# module sanctions the pair; external egress only for the purposes a zone may
# hold, so IBM is reachable from `optimisation` and nowhere else. Every Cloud
# Run workload in the catalogue attaches to its zone's subnet and carries its
# tag. modules/trust-zones/NOT-ENFORCED-HERE.md is what a network still
# cannot hold.
module "trust_zones" {
  source = "./modules/trust-zones"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  region      = var.region

  # Three separate networks per environment (GCP-009): Reflex for execution
  # nodes, Fabric for control-plane and event-fabric, Service for all others.
  reflex_network_id  = module.network.reflex_network_id
  fabric_network_id  = module.network.fabric_network_id
  service_network_id = module.network.service_network_id
  # The scout zone's own network (R12-SEC-9064, decision 33.391): null until
  # `scout_vpc_enabled` creates it, which keeps ingestion-discovery on Service.
  scout_network_id = module.network.scout_vpc_id

  zones           = var.trust_zones
  permitted_paths = var.permitted_paths
  # The tfvars' allowlist, plus GitHub from the management zone when the
  # control plane exists. Merged here so the forty generated rules are a
  # consequence of `gitops_enabled` and not forty lines somebody maintains.
  external_egress = merge(var.external_egress, local.github_egress)
  public_ingress  = var.public_ingress

  # The identities in each zone are the catalogue's workloads placed there,
  # computed in catalogue.tf.
  zone_identities = local.zone_identities

  # The ledger the zone grants are made against, wired from the module that
  # creates it rather than from a name typed twice.
  #
  # `modules/trust-zones` grants `spanner.databaseReader` to every zone with a
  # declared `read` path to the ledger and `spanner.databaseUser` to every zone
  # with an `append` path. Both grants key on the pair — an instance and a
  # database — and until `modules/data` published the instance beside the
  # database this root could name only half of it, so the input had no value it
  # could ever be given and neither `ledger_read` nor `ledger_append` could be
  # created from here in any environment. That is the ledger half of the
  # missing-infrastructure register's gap 5, and it is the half that has a
  # resource to point at.
  #
  # Null when Spanner is off, which it is in all four environments today, so
  # this creates nothing and changes no plan. That is the variable's own
  # argument and not a workaround for it: "a deployment whose ledger has not
  # been provisioned gets no bindings rather than bindings against a database
  # that does not exist". The conditional is on `var.enable_spanner` — the same
  # switch `module.data` creates the instance under — rather than on the
  # outputs being null, because two switches for one fact disagree eventually.
  ledger_database = var.enable_spanner ? {
    instance = module.data.spanner_instance
    database = module.data.spanner_database
  } : null

  # The ledger's own writer (ADR 0113), granted on that database alone. Keyed
  # on `var.ledgerd` so the key is known at plan; the email is the account
  # `modules/ledgerd` creates in the same apply.
  #
  # And, where Spanner is on, the deep brain (R12-DATA-8014): its Source
  # Manifest Registry is the `source_manifest_kv` table of this same database
  # (`QIP_MANIFEST_SPANNER_*`, `local.manifest_registry`), and a process that
  # holds no role on it can only refuse the registry at start. One binding,
  # `roles/spanner.databaseUser` on this database and nothing at the instance or
  # project; it is a database-wide role, so that the deep brain writes only its
  # own table is the application's property, and the ledger's isolation check
  # (scripts/game-day/ledger-spanner-check.mjs) admits this one member by name
  # and any other by refusal. Not guarded here: the binding is made only where
  # `local.ledger_database` is non-null, which is `var.enable_spanner`, the
  # switch the database itself is created under, so a second guard would be a
  # second switch for one fact.
  ledger_writers = merge(
    var.ledgerd == null ? {} : { ledgerd = module.ledgerd[0].service_account_email },
    { deepbrain = module.cloud_run["deepbrain"].service_account_email },
  )

  # No control-fabric topic is passed, because the module no longer takes
  # one. The control fabric is the Rust Fabric (ADR 0100; §1.1 keeps Pub/Sub
  # out of internal messaging), so the two topic bindings the module once
  # declared — and this root could only ever pass null to — are gone rather
  # than kept inert. `qip-acceptance`'s `blueprint_arch` suite refuses the
  # variable coming back.
}

module "observability" {
  source = "./modules/observability"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  # The workload log bucket sits in the region the environment runs in
  # (R12-GOV-10004): inside the United States and European Union set, never
  # `global`.
  log_bucket_location = var.region
  labels              = local.labels

  # Whether the workload alerts can exist yet — see the variable, and
  # modules/observability/NOT-SCRAPED.md for what scrapes what.
  workload_metrics_exist = var.workload_metrics_exist

  # Alerting thresholds. The kill-switch alert has no threshold: any trip is
  # worth waking someone for.
  notification_channels = var.notification_channels

  billing_budget_enabled     = var.billing_budget_enabled
  billing_account_id         = var.billing_account_id
  billing_budget_monthly_usd = var.billing_budget_monthly_usd
}

module "cicd" {
  source = "./modules/cicd"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment

  # Which repository may impersonate the pipeline account. No default: see the
  # variable.
  github_repository = var.github_repository

  # The branch every impersonation member is pinned to (decision 33.321,
  # and R12-CICD-9066 for deploy.yml). Passed here and not defaulted in the
  # module, because the module takes no defaults.
  default_branch = "main"
}

module "registry" {
  source = "./modules/registry"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  region      = var.region
  environment = var.environment
  labels      = local.labels

  ci_service_account = module.cicd.service_account_email
  project_number     = local.project_number

  # The signed model pack is uploaded to the deployment-bundle repository by
  # the publisher alone, where artefact signing is on (R12-MODEL-10084).
  pack_publisher_service_account = local.artefact_signing_on ? "qip-${var.environment}-pack-publisher@${var.project_id}.iam.gserviceaccount.com" : null

  # The later environments' CI accounts and Cloud Run agents, read-only on
  # this registry, because they are promoted the digest built here and never
  # build their own (R12 CICD-9112). Empty in every environment until one
  # after dev is provisioned.
  promotion_readers = var.registry_promotion_readers

  # The replica in another region, null everywhere today (R12-RES-9177;
  # owner decision 5 of 2026-10-25). deploy.yml reads the same tfvars line
  # and copies each signed digest here only when one is named.
  secondary_region = var.secondary_region

  # The ring every keyed store's key lives in; the two GENERIC repositories
  # are encrypted with a key the module creates there (SEC-046).
  key_ring_id          = module.secrets.key_ring_id
  kms_protection_level = var.kms_protection_level

  # The workloads are listed so a component can read the
  # digest of the image it is running, which is what makes a provenance claim
  # checkable from inside the process. OpenObserve is not: it is a vendored
  # binary this platform does not build, and nothing inside it ever calls
  # this platform's registry API to check its own provenance — the same
  # reason it carries no `deployer_service_account` in catalogue.tf.
  pull_service_accounts = { for name, workload in module.cloud_run : name => workload.service_account_email }
}

module "evidence" {
  source = "./modules/evidence"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  region      = var.region
  environment = var.environment
  labels      = local.labels

  # The evidence key lives in the platform's existing key ring rather than in a
  # second one nobody rotates.
  key_ring_id = module.secrets.key_ring_id

  # One protection level for every key in the configuration.
  kms_protection_level = var.kms_protection_level

  # The deep brain produces the evidence for a decision; the API serves it to
  # whoever is asking. Deliberately two identities: the component that writes
  # the record and the component that shows it should not be the same one.
  #
  # Keyed by component rather than passed as a list of emails: these accounts
  # do not exist yet, and `terraform import` — which `infra.yml` runs against
  # this configuration before every `up` — evaluates it with no plan behind
  # it, so an instance key made of one is a key it cannot enumerate. The
  # component name is the key instead, which is also the more readable thing
  # to find in a diff.
  #
  # Neither map may grow to include a role that can delete. See the module.
  writer_service_accounts = { deepbrain = module.cloud_run["deepbrain"].service_account_email }
  reader_service_accounts = { api = module.cloud_run["api"].service_account_email }
}

module "data" {
  source = "./modules/data"

  # Nothing here can be created before its API is on. See module "services".
  #
  # And nothing here is read before the applying account may read it. The
  # module asks BigQuery which account encrypts the warehouse, a call that
  # needs a permission modules/cicd grants. Read at plan while that role is
  # about to change, it is refused for what the plan was about to add (infra
  # run 127); with this edge the read waits for the apply in exactly that
  # case, and happens at plan as before in every other.
  depends_on = [module.services, module.cicd.warehouse_and_feeds_grant]

  project_id  = var.project_id
  region      = var.region
  environment = var.environment
  labels      = local.labels

  key_ring_id     = module.secrets.key_ring_id
  network_id      = module.network.network_id
  bucket_location = var.bucket_location

  # Every managed store is off unless a deployment says otherwise, because
  # this build implements three storage targets and refuses six. See the
  # module documentation: a provisioned database no adapter can open is a
  # bill, an attack surface, and a diagram that reads as a capability.
  enable_bigquery      = var.enable_bigquery
  enable_cloud_storage = var.enable_cloud_storage
  enable_alloydb       = var.enable_alloydb
  enable_bigtable      = var.enable_bigtable
  enable_memorystore   = var.enable_memorystore
  enable_spanner       = var.enable_spanner

  # The deep brain researches and the API reads; neither writes tick history.
  # Narrower than "every workload", because a component that can write the
  # archive can obscure what it did.
  writer_service_accounts = [
    module.cloud_run["deepbrain"].service_account_email,
  ]
  reader_service_accounts = [
    module.cloud_run["api"].service_account_email,
    module.cloud_run["deepbrain"].service_account_email,
  ]

  # The broker writes the locked archive itself and reads each segment back
  # (R12-FABRIC-1027, R12-FABRIC-8092); it holds no warehouse role.
  archive_replicators = var.event_fabric_broker == null ? [] : [google_service_account.fabricd[0].email]
}

module "ai" {
  source = "./modules/ai"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  providers = {
    google      = google
    google-beta = google-beta
  }

  project_id  = var.project_id
  region      = var.region
  environment = var.environment
  labels      = local.labels

  key_ring_id = module.secrets.key_ring_id
  network_id  = module.network.network_id

  enable_vertex_ai = var.enable_vertex_ai

  # Training is the deep brain's work. The fast path may not call a model at
  # all — `qip-fastbrain` refuses to start if any agent it hosts holds
  # `call_language_model` — so giving it a training identity would contradict
  # a guarantee the binary enforces at start-up.
  training_service_account = module.cloud_run["deepbrain"].service_account_email
}

# The execution nodes (blueprint §41.4).
#
# One module, instantiated once per entry in `execution_nodes`. The
# architecture calls for one dedicated machine per region; every environment
# ships with none, because a node must be configured for at least one venue
# and no venue's published ranges are recorded anywhere here. Adding one is
# an entry in a variable rather than a directory, and the plan that carries
# it is the evidence ADR 0020's step 3 asks for.
module "execution_node" {
  # Declared is not provisioned: `execution_nodes_enabled` (its own file)
  # is false everywhere, so a node committed to a tfvars creates nothing
  # until the owner flips it, and its validations refuse the flip while the
  # node's image or allocation is still null.
  source   = "./modules/execution-node"
  for_each = var.execution_nodes_enabled ? var.execution_nodes : {}

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  labels      = local.labels

  node_id = each.key
  region  = each.value.region

  # The broker this node produces to, when one is declared (decision 33.331).
  fabric = local.fabric_url == null ? null : { url = local.fabric_url }
  fabric_token_secret_id = (
    contains(keys(local.fabric_token_secret_names), each.key)
    ? module.secrets.secret_ids[local.fabric_token_secret_names[each.key]]
    : null
  )
  # The node's own mesh token (decision 33.343). Indexed rather than looked
  # up with a fallback: this module and the token are gated on the same
  # flag, so a node without its token is a plan error rather than a node that
  # boots unable to authenticate its lane.
  mesh_token_secret_id = module.secrets.secret_ids[local.mesh_token_secret_names[each.key]]
  zone                 = each.value.zone

  # Execution nodes attach to the Reflex network (GCP-009).
  network_id  = module.network.reflex_network_id
  subnet_cidr = each.value.subnet_cidr

  machine_type = each.value.machine_type
  boot_image   = each.value.boot_image

  # R12-FINOPS-8040: the journal disk is covered from creation. A schedule is
  # regional, so a node in another region gets null rather than a policy the
  # API would refuse at apply; its own regional schedule is the next slice.
  journal_snapshot_policy = each.value.region == var.region ? module.backup.snapshot_schedule_id : null

  create_egress_nat = each.value.create_egress_nat

  # Observed before it takes anything. ADR 0020 step 3. Not a tfvars value:
  # letting a node out of shadow mode is an edit here that a reviewer sees.
  shadow_mode = true

  venues               = each.value.venues
  central_plane_ranges = local.central_plane_ranges

  # Per node, because a plan and its pricing are a property of what a cell is
  # asked to run rather than of the environment. Both default to empty, which
  # is the node's own "deploy nothing" and is what every environment gets
  # until one names otherwise.
  default_pricing    = each.value.default_pricing
  strategy_plan_path = each.value.strategy_plan_path
  # The plan's bytes, from a committed file the node's `strategy_plan_source`
  # names (a path in this repository), written to `strategy_plan_path` at boot.
  # `try` because the attribute arrives with a protected patch to variables.tf;
  # until then it is absent and no file is written.
  strategy_plan_content = try(each.value.strategy_plan_source, "") == "" ? "" : file("${path.module}/../../${each.value.strategy_plan_source}")
  # R12-MESH-1166: the committed venue tape and listing register, from the
  # files the node's `venue_tape_source` and `listing_register_source` name
  # (a path in this repository), written to the paths its environment names
  # at boot. `try` because the attributes arrive with a protected patch to
  # variables.tf; until then they are absent and no file is written.
  venue_tape_path          = try(each.value.venue_tape_path, "")
  venue_tape_content       = try(each.value.venue_tape_source, "") == "" ? "" : file("${path.module}/../../${each.value.venue_tape_source}")
  listing_register_path    = try(each.value.listing_register_path, "")
  listing_register_content = try(each.value.listing_register_source, "") == "" ? "" : file("${path.module}/../../${each.value.listing_register_source}")

  # §31.1, per node for the same reason: which of a cell's venues are abroad is
  # a property of where that cell sits, not of the environment. Empty is every
  # venue at home, which is what every node has run as.
  cross_region_mirror_path = each.value.cross_region_mirror_path
  # ADR 0116: null for every declared node until a peer has a stable address
  # (modules/execution-node/README.md, "The peer mesh is declared here and is
  # null everywhere").
  peer_mesh = each.value.peer_mesh

  # Per node and never defaulted; see the variable's own description.
  region_allocation = each.value.region_allocation

  # The same bootstrap every Cloud Run sidecar mounts, and the loopback
  # addresses it answers on.
  egress_bootstrap = module.egress_proxy.bootstrap
  egress_endpoints = module.egress_proxy.endpoints

  # ADR 0110 and 0112: the node verifies against the baked trust bundle and
  # speaks mutual TLS on a CA Service workload certificate. It holds no shared
  # key. `execution-nodes-enabled.tf` refuses enabling a node until the
  # environment has the bundle, the pinned roots and the CA, so nothing below
  # reaches the module as a null.
  trust_bundle_path     = local.trust_bundle_image_path
  google_tls_roots_path = local.google_roots_image_path
  workload_certificates = {
    ca_pool              = local.cas_runtime.ca_pool
    certificate_template = local.cas_runtime.template
    lifetime_secs        = local.cas_runtime.lifetime_secs
    trust_roots_pem      = local.cas_runtime.trust_roots
  }

  venue_credential_secret_id = module.secrets.secret_ids["qip-venue-credential"]

  # The root's own predicate, passed through unchanged. The module then
  # requires shadow mode to be off as well. A membership test over the three
  # live rungs and never `!= "paper_trading"`, which is true for exactly the
  # two rungs below paper trading and once granted the credential by lowering
  # the ceiling.
  venue_credential_readable = local.ceiling_reaches_a_venue

  evidence_bucket = module.evidence.bucket_name
}

# What the node's boot image is baked on (`.github/workflows/image.yml`).
#
# The module above names an image in `boot_image` and refuses anything that is
# not a full self-link. Nothing in this repository produced such an image until
# the bake existed — `modules/execution-node/README.md` recorded that under "No
# image bake exists" and it is why every environment's `execution_nodes` is
# still `{}`. This creates the three things the bake needs in the project: the
# staging bucket, the builder's identity, and a subnet with no route to the
# internet.
#
# Created only where an environment names a range, exactly as the console's
# subnet is. A default range would be a subnet nobody decided to create, in
# four environments, three of which will never bake anything.
#
# The image itself is deliberately not a resource here. Terraform would own its
# lifecycle, and `infra.yml`'s targeted `down` — or any destroy — could then
# delete the image a node's instance template still names, which is a group
# that cannot heal and a machine that cannot be replaced.
module "image_bake" {
  source = "./modules/image-bake"
  count  = var.image_bake_subnet_cidr == null ? 0 : 1

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  region      = var.region
  environment = var.environment
  labels      = local.labels

  network_id  = module.network.network_id
  subnet_cidr = var.image_bake_subnet_cidr
}

# Only an image this pipeline signed may run.
#
# Every Cloud Run service in the catalogue evaluates the project's default
# policy on every revision. Until this module existed there was no policy for
# it to evaluate, so Google evaluated the implicit one — whose default rule is
# `ALWAYS_ALLOW` — and refused nothing while reading, in the configuration and
# in the console, as though it did.
#
# Not optional and deliberately not behind a flag: with evaluation already on,
# the only alternative to a deny-by-default policy is the implicit policy that
# admits everything, so an off switch here would be a switch whose off position
# is the gap. `exempt_image_patterns` is likewise not surfaced as a root
# variable — an exemption is an image that runs unsigned, and it should be a
# deliberate edit to the module rather than a line in a tfvars file. The one
# third-party image, the egress proxy, is mirrored and attested by vendor.yml
# rather than exempted.
module "binary_authorization" {
  source = "./modules/binaryauthorization"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  labels      = local.labels

  # The signing key lives in the platform's existing key ring, like the
  # evidence and data keys, rather than in a second ring nobody rotates.
  key_ring_id = module.secrets.key_ring_id

  # One protection level for every key in the configuration. This is the
  # asymmetric key ADR 0069's reversal condition for Cloud HSM names.
  kms_protection_level = var.kms_protection_level

  # The pipeline signs. That is the honest shape of this control and its main
  # limitation: whoever can run a step in that pipeline can sign an image.
  # modules/binaryauthorization/OUT-OF-BAND.md says what a stronger
  # arrangement would be and why this repository cannot hold it.
  ci_service_account = module.cicd.service_account_email
}

# Network Intelligence Center Connectivity Tests, for the machines that exist
# (R12-GCP-10060; owner ruling 2026-10-31).
#
# A firewall rule is a claim about a path. A connectivity test is Google's
# own analysis of whether a packet gets through, and it is the only check
# here that would notice a rule somebody added in the console. The ruling
# is that tests are declared for paths that exist, from module outputs, with
# no root variable: so the map below is built from the machines the fabric
# and the ledger modules create, and is empty in every environment that
# declares neither, which today is all of them.
#
# Each machine gets the two paths its trust zone's firewall states:
#
#   intended   the machine to Google's APIs on 443, at the first address of
#              the range the zone's Google-API egress rule admits. For the
#              broker that is its archive in Cloud Storage; for the ledger
#              it is Spanner.
#   forbidden  the machine to a public address on 443, which the zone's
#              deny-all egress rule refuses and no route serves.
#
# The module refuses a suite with no forbidden path, so a machine can never
# be given only the test that proves it works.
#
# Two paths the ruling names are not here, and neither is forgotten. An
# execution node is a managed instance group whose machine's name Terraform
# does not know at plan, and the node's firewall rules apply by tag, so a
# test from a bare address in its subnet would analyse a path no rule
# governs. The API is a Cloud Run service the manifests own, so its revision
# is not a module output. Both wait on a source this configuration can name.
locals {
  # A public address that belongs to no venue, no partner and no Google
  # range: what "the internet" means to a path that must not exist.
  connectivity_forbidden_destination = "1.1.1.1"
  connectivity_google_apis_address   = cidrhost(module.trust_zones.google_apis_range, 0)

  connectivity_sources = merge(
    # Spread over the module's zero or one instances, and never `try`: `try`
    # answers unknown for a map whose values are not yet known, and a
    # machine's self-link is not known until it is created, so the keys
    # would be unknown at the first plan and `for_each` would refuse them.
    {
      for address, instance in merge([for broker in module.event_fabric_broker : broker.broker_instances]...) :
      "broker-${replace(address, ".", "-")}" => instance
    },
    { for instance in module.ledgerd[*].instance_self_link : "ledger" => instance },
  )

  # Decisions 33.150 and 33.452: the node and API paths are sourced by a
  # reserved probe address and its network (connectivity-probes.tf), and they
  # are ADVISORY and REACHABLE-ONLY. A bare address in a subnet is not what the
  # zone's firewall rules govern (they apply by network tag, and a Cloud Run
  # revision is not a tagged instance), so an UNREACHABLE answer from one would
  # be true whatever the rules said. Until a source the rules do govern exists,
  # a tagged instance or a revision on Direct VPC egress, which the provider can
  # name only by a revision uri nobody can commit, the probes assert what must
  # work and claim nothing about what must not. The forbidden paths are the
  # machines' own, below.
  connectivity_probe_tests = {
    for name, source in local.connectivity_probe_sources : "${name}-to-google-apis" => {
      source_ip      = google_compute_address.connectivity_probe[name].address
      source_network = source.network
      destination_ip = local.connectivity_google_apis_address
      protocol       = "TCP"
      port           = 443
      expect         = "reachable"
      evidence       = "advisory"
    }
  }

  connectivity_tests = merge(
    local.connectivity_probe_tests,
    {
      for name, instance in local.connectivity_sources : "${name}-to-google-apis" => {
        source_instance = instance
        destination_ip  = local.connectivity_google_apis_address
        protocol        = "TCP"
        port            = 443
        expect          = "reachable"
      }
    },
    {
      for name, instance in local.connectivity_sources : "${name}-to-internet" => {
        source_instance = instance
        destination_ip  = local.connectivity_forbidden_destination
        protocol        = "TCP"
        port            = 443
        expect          = "unreachable"
      }
    },
  )
}

# The forbidden destination means "the internet nobody may reach" only while
# no zone is allowed to reach it. An egress entry whose range holds that
# address would leave every forbidden test probing a destination the
# platform itself opened: the test for the zone that holds the entry would
# report a breach that is a decision, and a reader would learn to ignore the
# one result that matters. Refused at plan, wherever a test is declared.
resource "terraform_data" "connectivity_forbidden_destination_is_closed" {
  count = var.event_fabric_broker != null || var.ledgerd != null ? 1 : 0
  input = local.connectivity_forbidden_destination

  lifecycle {
    precondition {
      condition = alltrue([
        for entry in values(merge(var.external_egress, local.github_egress)) :
        cidrhost("${local.connectivity_forbidden_destination}/${split("/", entry.cidr)[1]}", 0) != cidrhost(entry.cidr, 0)
      ])
      error_message = "An external_egress entry admits a range holding ${local.connectivity_forbidden_destination}, the address every forbidden connectivity test probes (R12-GCP-10060). A forbidden test must end somewhere no zone may reach. Change local.connectivity_forbidden_destination in main.tf to a public address outside every declared egress range, in the same change as the entry."
    }
  }
}

module "connectivity_tests" {
  source = "./modules/connectivity-tests"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  labels      = local.labels

  tests = local.connectivity_tests
}

# Private links and direct peering.
#
# Off in every environment unless a deployment says otherwise, and the reason
# is stronger than the one for a managed database: an interconnect attachment
# is a resource waiting for a partner circuit that nobody has ordered. It
# cannot be made to work from here — a partner, a cross-connect, a pairing key
# handed over and a VLAN attachment on their side are all out of band, and
# modules/connectivity/NOT-ORDERED.md lists them in the order they happen.
module "connectivity" {
  source = "./modules/connectivity"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  labels      = local.labels

  network_id = module.network.network_id

  enable_partner_interconnect = var.enable_partner_interconnect
  partner_interconnects       = var.partner_interconnects
  cloud_router_asn            = var.cloud_router_asn

  enable_private_service_connect  = var.enable_private_service_connect
  private_service_connect_address = var.private_service_connect_address
  private_service_connect_target  = var.private_service_connect_target
}

# Backups for the state that cannot be rebuilt: the execution node's journal.
#
# A disk snapshot schedule, attached to every disk the node's template labels
# `qip_journal=true`. Terraform cannot make the attachment — the disk is
# created by the instance group after any apply — so
# `journal_snapshot_attachment_command` is that step and the runbook carries
# it. Not behind a flag, for the same reason as Binary Authorization: a switch
# whose off position is the gap the runbook already documents would leave that
# gap in place and add a line to the configuration implying otherwise.
module "backup" {
  source = "./modules/backup"

  project_id  = var.project_id
  environment = var.environment
  region      = var.region
  labels      = local.labels

  # In the platform's existing key ring, like the evidence and model keys.
  key_ring_id = module.secrets.key_ring_id

  # One protection level for every key in the configuration.
  kms_protection_level = var.kms_protection_level

  snapshot_start_time  = var.snapshot_start_time
  snapshot_retain_days = var.snapshot_retain_days

  depends_on = [module.services]
}

# Security Command Center, the project-scoped part of it.
#
# Off by default, and the reason is unusual enough to be worth stating here as
# well as in the variable: the resources are free and useful, and they only
# ever evaluate if SCC is activated at the **organisation** this project
# belongs to. This configuration is project-scoped by design — one project per
# environment, so a blast radius stops at a project boundary — and has no
# organisation id to check that with.
#
# modules/scc/ORGANISATION-SCOPED.md draws the line item by item, including why
# there is no notification config or BigQuery export here.
module "scc" {
  source = "./modules/scc"

  project_id = var.project_id

  enable_security_command_center = var.enable_security_command_center
  muted_findings                 = var.scc_muted_findings

  # The findings topic's own key (SEC-046), used only once
  # finding_notifications is set (R12-SEC-9132).
  key_ring_id          = module.secrets.key_ring_id
  project_number       = tostring(local.project_number)
  kms_protection_level = var.kms_protection_level

  depends_on = [module.services]
}

# The GitOps control plane (ADR 0036): one Autopilot cluster in the
# management zone running Config Connector, Argo CD and Kargo, and the three
# identities they act as. Behind `gitops_enabled`, which is true in `dev`
# alone today; the module itself is what holds the cluster private, Binary
# Authorization on, etcd under the ring's key, and each identity to its one
# job. What runs on it is under infrastructure/gitops/, applied by
# infra.yml's bootstrap step after `up`.
#
# The two preconditions are the root's to check: the cluster lives in the
# management zone's subnet, so that zone must be declared, and the endpoint
# needs a /28 of its own. Both are refused by name rather than by a lookup
# trace.
resource "terraform_data" "gitops_is_placed" {
  count = var.gitops_enabled ? 1 : 0
  input = "gitops-control-plane"

  lifecycle {
    precondition {
      condition     = contains(keys(var.trust_zones), "management")
      error_message = "gitops_enabled is true but trust_zones does not declare \"management\"; the control-plane cluster has no subnet, no tag and no authorised network without it. Declare the zone's range in the tfvars alongside gitops_master_ipv4_cidr_block."
    }

    precondition {
      condition     = var.gitops_master_ipv4_cidr_block != null
      error_message = "gitops_enabled is true and gitops_master_ipv4_cidr_block is null. The control plane's private endpoint needs a /28 that overlaps no subnet; set it in the environment's tfvars."
    }
  }
}

# The public front door to that control plane, and IAP in front of it.
#
# Gated on the same flag as the cluster, plus its own: a Gateway with no
# cluster behind it reconciles nothing, and an environment that wants a
# private control plane and no front door is a posture this platform should
# be able to hold. `gitops_gateway_enabled = false` leaves the cluster
# reachable exactly as ADR 0036 built it — through the Connect gateway and
# nowhere else.
# The plan refuses a GitOps front door that has no name to answer on.
#
# Argo CD and Kargo are in the cluster, so neither has a Google-issued
# hostname the way a Cloud Run service does, and a Google-managed certificate
# needs a domain somebody owns and delegates. An environment that turns the
# gateway on and names no host would reserve an address and order a
# certificate for `""` — which the module's own regex rejects, with a message
# about DNS syntax that tells the reader nothing about the decision they got
# wrong. This says the decision instead, and names the path that needs no
# hostname at all.
#
# A precondition rather than a validation, because the fact it reads is a
# relationship between three variables and a validation that reads a second
# variable is skipped silently.
resource "terraform_data" "gitops_gateway_has_hostnames" {
  count = var.gitops_gateway_enabled ? 1 : 0
  input = var.environment

  lifecycle {
    precondition {
      condition     = var.gitops_argocd_hostname != "" && var.gitops_kargo_hostname != ""
      error_message = "gitops_gateway_enabled is true and gitops_argocd_hostname or gitops_kargo_hostname is empty. A GKE Gateway has no Google-issued hostname — Google publishes none for one — so this door cannot be opened without a domain you own and delegate. Either name both hosts, or leave gitops_gateway_enabled false and reach Argo CD and Kargo through the fleet's Connect gateway and a port-forward, which publishes nothing and is how infra.yml already reaches this cluster. infrastructure/gitops/README.md has the commands."
    }
  }
}

module "gitops_gateway" {
  source = "./modules/gitops-gateway"
  count  = var.gitops_enabled && var.gitops_gateway_enabled ? 1 : 0

  depends_on = [module.services]

  project_id     = var.project_id
  project_number = local.project_number
  environment    = var.environment

  argocd_hostname = var.gitops_argocd_hostname
  kargo_hostname  = var.gitops_kargo_hostname

  iap_members = var.gitops_iap_members
}

module "gitops_control_plane" {
  source = "./modules/gitops-control-plane"
  count  = var.gitops_enabled ? 1 : 0

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services, terraform_data.gitops_is_placed]

  project_id     = var.project_id
  project_number = local.project_number
  region         = var.region
  environment    = var.environment
  labels         = local.labels

  network_id           = module.network.network_id
  management_subnet_id = lookup(module.trust_zones.zone_subnets, "management", null)
  # The whole-internet fallback is refused by the module's own validation, so
  # an environment that enables the control plane without the zone fails on
  # `gitops_is_placed` above and, if that were ever removed, here.
  management_subnet_cidr = contains(keys(var.trust_zones), "management") ? var.trust_zones["management"].subnet_cidr : "0.0.0.0/0"
  management_network_tag = lookup(module.trust_zones.zone_network_tags, "management", "qip-${var.environment}-tz-undeclared")
  master_ipv4_cidr_block = var.gitops_master_ipv4_cidr_block

  key_ring_id = module.secrets.key_ring_id

  # The release-standing Job's account (release-verify.tf); the binding to its
  # Kubernetes service account is made in the module, which names the pool.
  release_verify_service_account_id = google_service_account.release_verify.name

  # The bootstrap applies as the account infra.yml already authenticates as.
  infra_service_account = module.cicd.infra_service_account

  registry_repository_name = module.registry.repository_name

  argocd_app_secret_id = module.secrets.secret_ids["qip-github-app-argocd"]
  kargo_app_secret_id  = module.secrets.secret_ids["qip-github-app-kargo"]
}

# The Cloud Run services leave Terraform's management without being
# destroyed (ADR 0036 decision 5). Each `RunService` manifest under
# infrastructure/gitops/envs/<env>/ names the same service by name, so Config
# Connector acquires what these blocks release. `destroy = false` is the
# whole of what makes this a release and not a teardown: an apply that
# forgot it would plan four deletions that `deletion_protection` refuses,
# and one that had the protection lowered first would delete the platform.
#
# Written against the module's *unkeyed* address, because Terraform refuses
# an instance key in a `removed` block ("Module instance keys not allowed")
# and refuses a `removed` block whose target is still declared, even at
# `count = 0` ("Removed resource still exists") — which is why the resource
# is gone from `modules/cloudrun` rather than gated there. They may be
# deleted once every environment that ever held a service has applied them;
# until then they are a no-op for an environment whose state holds none.
removed {
  from = module.cloud_run.google_cloud_run_v2_service.workload

  lifecycle {
    destroy = false
  }
}

removed {
  from = module.cloud_run.google_cloud_run_v2_service_iam_member.invokers

  lifecycle {
    destroy = false
  }
}

removed {
  from = module.openobserve.google_cloud_run_v2_service.workload

  lifecycle {
    destroy = false
  }
}

removed {
  from = module.openobserve.google_cloud_run_v2_service_iam_member.invokers

  lifecycle {
    destroy = false
  }
}

module "identity" {
  source = "./modules/identity"

  # Customer identity, per environment. Off everywhere until an environment's
  # tfvars opts in — a plan for an environment that has not decided to run
  # customer sign-in must not create a customer directory as a side effect.
  enabled            = var.enable_identity_platform
  project_id         = var.project_id
  authorized_domains = var.identity_authorized_domains
  mfa_state          = var.identity_mfa_state
}

# The public edge (blueprint §40.5, §40.14, §45.1): Cloud Armor, the global
# HTTPS load balancer, Cloud CDN for the static shell.
#
# Instantiated unconditionally and creating nothing, because `public_edge`
# defaults to no hostnames and no environment declares one. That is the shape
# `execution_nodes` already has: the configuration exists, is planned, and is
# empty until somebody decides otherwise — rather than being absent, which is
# the state that produces a module written under time pressure on the day a
# customer surface is first deployed.
#
# The module is where §40.5's load-bearing sentence is enforced: customer
# traffic and trading traffic never share a load balancer. A backend naming
# any zone but `public-edge` or `application-identity` is refused at plan time
# by a precondition inside the module, not narrowed by a review comment here.
module "public_edge" {
  source = "./modules/public-edge"

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  region      = var.region
  labels      = local.labels

  hostnames                      = var.public_edge.hostnames
  application_backend            = var.public_edge.application_backend
  rate_limit_requests_per_minute = var.public_edge.rate_limit_requests_per_minute
  permitted_regions              = var.public_edge.permitted_regions
}

# The portal's front door: one Cloud Run service, behind Identity-Aware Proxy
# (ADR 0094).
#
# Separate from `module.public_edge` above, and from `module.gitops_gateway`,
# because neither can do this and the reasons are facts rather than taste. A
# GKE Gateway routes to in-cluster Services — an `HTTPRoute`'s `backendRef` is
# a `Service` and a `GCPBackendPolicy`'s `targetRef` is a `Service` — so the
# The console's *custom-domain* door, and since ADR 0095 that is all it is.
#
# It is created only where an environment names a hostname, and no environment
# names one today — the portal is reached at its Google-issued `run.app` URL
# behind Cloud Run's own IAP (`module.portal_iap_run`, below), which needs no
# domain, no registrar and no DNS delegation. Everything from here down is the
# path back to a vanity name, kept rather than deleted because the day somebody
# wants `portal.algorik.ai` this is what they turn on, and the argument below
# about why a GKE Gateway cannot front Cloud Run is still true.
#
# **Do not turn both on.** Google refuses it: "You cannot configure IAP on both
# the load balancer and the Cloud Run service." The two `count` expressions are
# exact negations of one another for that reason.
#
# GitOps front door cannot reach a Cloud Run service at all. The public edge
# can, through a serverless network endpoint group, but it is the *anonymous*
# customer edge: a CDN bucket as its default backend and `hostnames = []` in
# all four environments on purpose. `modules/iap-edge` is the serverless-NEG
# twin of the GitOps door, and it creates nothing where no hostname is set.
#
# `count` on the hostname, so an environment that names none has no address,
# no certificate and no listener — the same shape `execution_nodes` uses for
# "no node configured yet" and `public_edge` uses for "no customer surface". A
# front door created because a module was instantiated is a public address
# nobody decided to open.
#
# The access list is deliberately not passed in. `modules/gitops-gateway`
# grants `roles/iap.httpsResourceAccessor` at the project level because the
# backend service its Gateway creates has no Terraform address; project-level
# IAM is inherited, so that one grant is already the access list for this door
# too, and a second list here could only widen it. ADR 0094 decision 3 argues
# it at length. One list, named in the tfvars, for both doors.
module "portal_edge" {
  source = "./modules/iap-edge"
  count  = var.gitops_portal_hostname != "" ? 1 : 0

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  region      = var.region
  labels      = local.labels

  hostname = var.gitops_portal_hostname

  # The service the manifest under gitops/envs/<env>/ creates, by the name
  # Config Connector gives it. Derived from the environment rather than
  # restated, so the door and the service cannot come to name two things.
  service_name = "qip-${var.environment}-portal"

  # The zone the portal belongs to, and the one the module checks against
  # §46.1's client-reachable pair. Written here rather than looked up because
  # the portal is not a `local.cloud_run_catalogue` entry — see the portal
  # section of catalogue.tf for why — so there is no entry to read it from.
  trust_zone = "application-identity"
}

# The plan refuses a portal front door in an environment whose console does
# not exist.
#
# The portal runs as `modules/secrets`' console identity (ADR 0018, ADR 0094
# decision 4), and that account exists only where `console_enabled` is true —
# which the root derives from `console_egress_cidr` being set. Without it the
# door would be an address, a certificate and a backend in front of a service
# with no identity to run as, no subnet to egress through and no grant on the
# session secret, and the first sign of it would be a `RunService` Config
# Connector cannot reconcile. A precondition rather than a validation, because
# the fact it reads is a relationship between two variables and a validation
# that reads a second variable is skipped silently.
resource "terraform_data" "portal_edge_has_a_console" {
  count = var.gitops_portal_hostname != "" ? 1 : 0
  input = var.gitops_portal_hostname

  lifecycle {
    precondition {
      condition     = var.console_egress_cidr != null
      error_message = "gitops_portal_hostname is set and console_egress_cidr is not, so this environment creates no console identity, no console subnet and no session-secret grant — and the portal would have nothing to run as. Set console_egress_cidr, or leave the portal hostname empty and keep the door closed."
    }
  }
}

# --- The console's other door: IAP on the service, no load balancer at all ----
#
# ADR 0095, which narrows ADR 0094 rather than replacing it.
#
# **Cloud Run enforces IAP on the service, across every ingress path,
# including the Google-issued `run.app` URL.** Google's page says it in one
# sentence — "By enabling IAP on Cloud Run directly, you can secure traffic
# with a single click from all ingress paths, including default run.app URLs
# and load balancers" (cloud.google.com/run/docs/securing/
# identity-aware-proxy-cloud-run, read 2026-09-21). So a console door needs no
# address, no certificate, no Cloud Armor policy, no zone, no registrar and no
# delegated nameserver, and an environment that owns no domain still gets a
# front door a browser can reach and IAP guards.
#
# **The two doors are alternatives and never layers.** The same page: "You
# cannot configure IAP on both the load balancer and the Cloud Run service."
# That is why this `count` is the exact negation of `module.portal_edge`'s and
# not a flag of its own — a flag could be set to a combination Google refuses,
# and the failure would arrive at apply as an IAP error naming neither door.
#
# The load-balancer door is kept for the day a vanity hostname is wanted, and
# is switched off in dev for a second, harder reason than preference: `infra.yml`
# run 71 failed applying `module.portal_edge`'s Cloud Armor policy with
# `Quota 'SECURITY_POLICY_RULES' exceeded. Limit: 0.0 globally`. Zero, not
# exceeded-by-one — the project has no Cloud Armor allowance at all, raising
# it is a quota request that may not be granted, and a backend service is the
# only thing Cloud Armor can attach to. With this door the policy, the backend,
# the load balancer, the address and the certificate all go away together, and
# the rest of the environment applies.
module "portal_iap_run" {
  source = "./modules/iap-run"
  count  = var.gitops_portal_hostname == "" && var.console_egress_cidr != null ? 1 : 0

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id     = var.project_id
  project_number = local.project_number
  environment    = var.environment
  region         = var.region

  # The service the manifest under gitops/envs/<env>/ creates, by the name
  # Config Connector gives it. Derived from the environment rather than
  # restated, so the door and the service cannot come to name two things —
  # the same derivation `module.portal_edge` makes, for the same reason.
  service_name = "qip-${var.environment}-portal"

  # The zone the portal belongs to, and the one the module checks against
  # §46.1's client-reachable pair.
  trust_zone = "application-identity"

  # Empty, and it stays empty. An IAM member is an account identifier and this
  # repository carries none; the door comes up admitting nobody and an
  # operator is granted out of band. Unlike ADR 0094's project-level list,
  # this one is per service, so an empty list here really is empty: nothing is
  # inherited from the project onto a Cloud Run IAP resource.
  iap_members = []
}

# --- The domain, so that a front door resolves without anybody typing ---------
#
# Three doors were applied before this module existed and none of them resolved.
# `module.gitops_gateway` reserves one global address for `argocd` and `kargo`;
# `module.portal_edge` reserves another for `portal`; and each one's `address`
# output ends with a sentence saying a person has to create the A record at the
# registrar, because `algorik.ai` answers from `dns1.registrar-servers.com`. The
# Google-managed certificates stay in PROVISIONING until the names resolve, so
# the state of all three was: applied, reserved, certificated, serving nothing.
#
# The map below is the whole argument for the module. Every address is read out
# of the module that reserved it, so the record and the reservation are one fact
# rather than two — a pasted literal agrees on the day it is written and
# disagrees the first time an address is released, and the disagreement is
# silent, because the name keeps resolving to whatever Google handed the next
# tenant. `the_dns_records_take_their_addresses_from_the_modules_that_reserved_them`
# in the infrastructure suite refuses a literal here.
#
# `count` on the domain, and the domain empty everywhere but dev, because a
# domain has one authoritative zone and no plan can see another environment's
# state. See `variable "dns_zone_domain"` for the half of that guard a plan
# cannot hold.
module "dns_zone" {
  source = "./modules/dns-zone"
  count  = var.dns_zone_domain != "" ? 1 : 0

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id  = var.project_id
  environment = var.environment
  labels      = local.labels

  domain = var.dns_zone_domain

  # Whichever front doors exist. A door that is switched off contributes no
  # record rather than a record pointing at nothing: a name that resolves to an
  # address no forwarding rule answers on is a connection that hangs, which
  # reads to whoever typed it as a network problem rather than as a door that
  # was never opened.
  a_records = merge(
    length(module.gitops_gateway) == 0 ? {} : {
      (var.gitops_argocd_hostname) = {
        address     = module.gitops_gateway[0].address
        ttl_seconds = var.dns_record_ttl_seconds
      }
      (var.gitops_kargo_hostname) = {
        address     = module.gitops_gateway[0].address
        ttl_seconds = var.dns_record_ttl_seconds
      }
    },
    length(module.portal_edge) == 0 ? {} : {
      (var.gitops_portal_hostname) = {
        address     = module.portal_edge[0].address
        ttl_seconds = var.dns_record_ttl_seconds
      }
    },
  )
}

# Autonomous agent identity — a distinct service account with no roles on
# capital or custody resources. Agents use this identity to prove they hold
# no authority over capital envelopes or custodial resources, enforcing the
# separation between agent operations and financial controls (GOV-026).
resource "google_service_account" "agent_identity" {
  account_id   = "qip-agent-identity"
  display_name = "Autonomous Agent Identity"
  project      = var.project_id

  depends_on = [module.services]
}

output "agent_identity_email" {
  description = "Agent service account email for workload federation"
  value       = google_service_account.agent_identity.email
}

# Workload Identity Federation only (GOV-028), made structural: the project
# refuses to mint or accept a long-lived service-account key at all, so a key
# cannot appear by a console click or a gcloud command that no review saw.
# Restored after 2d3217e reverted an earlier form that put `rules` outside
# `spec {}` and so failed `terraform validate`; this one validates.
resource "google_org_policy_policy" "disable_service_account_key_creation" {
  count  = var.project_key_policies_enabled ? 1 : 0
  parent = "projects/${var.project_id}"
  name   = "projects/${var.project_id}/policies/iam.disableServiceAccountKeyCreation"

  spec {
    rules {
      enforce = "TRUE"
    }
  }

  depends_on = [module.services]
}

# Uploading an externally generated key is the same long-lived credential by
# another door.
resource "google_org_policy_policy" "disable_service_account_key_upload" {
  count  = var.project_key_policies_enabled ? 1 : 0
  parent = "projects/${var.project_id}"
  name   = "projects/${var.project_id}/policies/iam.disableServiceAccountKeyUpload"

  spec {
    rules {
      enforce = "TRUE"
    }
  }

  depends_on = [module.services]
}

# No virtual machine in the project may hold an external address (R12
# GOV-10004). Every VM template here omits `access_config` on purpose — the
# execution node, fabricd and ledgerd each say so beside the omission — and
# this turns the convention into a refusal: a machine created by hand, or a
# template edited to add the block, is refused at creation rather than found
# on the next review. `deny_all` on the list constraint, because the only
# allowed set is the empty one. Under the same switch as the key policies,
# and for the same reason: ADR 0118's platform folder enforces this
# constraint on every project in it (`infrastructure/foundation`), and a
# project-level copy there would need an organisation-wide right to restate
# a refusal already in force; a project outside the folder keeps its own.
resource "google_org_policy_policy" "deny_vm_external_ip" {
  count  = var.project_key_policies_enabled ? 1 : 0
  parent = "projects/${var.project_id}"
  name   = "projects/${var.project_id}/policies/compute.vmExternalIpAccess"

  spec {
    rules {
      deny_all = "TRUE"
    }
  }

  depends_on = [module.services]
}

# Every virtual machine is a Shielded VM (R12 GOV-10004, SEC-070). The three
# templates each declare secure boot, a vTPM and integrity monitoring, and
# `every_virtual_machine_the_repository_defines_is_shielded_with_secure_boot_vtpm_and_integrity_monitoring`
# in the acceptance suite reads them; this is the half a text test cannot hold — a
# machine created outside Terraform from an image that cannot be shielded is
# refused at creation. Boolean, so `enforce` as the two key policies write it.
resource "google_org_policy_policy" "require_shielded_vm" {
  count  = var.project_key_policies_enabled ? 1 : 0
  parent = "projects/${var.project_id}"
  name   = "projects/${var.project_id}/policies/compute.requireShieldedVm"

  spec {
    rules {
      enforce = "TRUE"
    }
  }

  depends_on = [module.services]
}

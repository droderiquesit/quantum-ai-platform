# Inputs.
#
# Every variable that could make the deployment less safe has a restrictive
# default and a validation rule. A variable whose default is dangerous is a
# variable someone will forget to set.

variable "project_id" {
  description = "The Google Cloud project."
  type        = string

  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{4,28}[a-z0-9]$", var.project_id))
    error_message = "The project id must be a valid Google Cloud project identifier."
  }

  # An environment whose tfvars still say `unprovisioned` has no project, and
  # this is where that stops — at plan time, with a message naming the act
  # that is missing. The alternative is what this replaced: a plausible-looking
  # id pointing at a deleted project, which fails much later with an
  # authentication error about an audience nobody can explain. The marker is a
  # valid project-id *shape*, so the check above admits it and only this one
  # refuses it; that is deliberate, because the shape check should keep saying
  # what it says and this should say what it says.
  validation {
    condition     = var.project_id != "unprovisioned"
    error_message = "This environment is not provisioned: its tfvars still carry the `unprovisioned` marker. Create a project for it — its own, never one another environment already uses — record the id and number in infrastructure/environments/<env>/terraform.tfvars, and give it a state bucket."
  }
}

variable "region" {
  description = "The region everything is deployed to."
  type        = string
  default     = "europe-west2"
}

variable "bucket_location" {
  description = <<-EOT
    Dual-region, multi-region or replicated location for research and archive
    buckets in Cloud Storage. Per DATA-067, buckets must use replicated or
    dual-region storage to protect against single-region outages.

    Examples: 'US' (dual-region US), 'EU' (dual-region EU), 'NAM4' (dual-region).
    Must match residency policy for the data class.
  EOT
  type        = string
  default     = "EU"

  validation {
    condition = (
      can(regex("^[A-Z0-9]+$", var.bucket_location)) &&
      length(var.bucket_location) > 0
    )
    error_message = "bucket_location must be a valid GCS dual/multi-region location (e.g., 'US', 'EU', 'NAM4')."
  }
}

variable "environment" {
  description = "Which environment this is: dev, test, stage or prod."
  type        = string

  validation {
    # Four, and short. The platform's environments are DEV/TEST/STAGE/PROD, and
    # `test` had no permitted value at all — an environment named in the
    # architecture that no configuration could express.
    #
    # Short on purpose. These names are interpolated into Google resource ids
    # with hard length limits, and `production` was already one character over
    # for an edge cell: `qip-edge-frankfurt-1-production` is 31 characters
    # against a service account's limit of 30. That combination passed variable
    # validation and failed at apply, so the platform as configured could not
    # deploy a cell to production. See the length validation in
    # `modules/edge-cell`, which now catches the class rather than this case.
    condition     = contains(["dev", "test", "stage", "prod"], var.environment)
    error_message = "The environment must be dev, test, stage or prod."
  }
}

variable "owner" {
  description = <<-EOT
    Who answers for this environment, carried on every resource as the
    `owner` label (R12-FINOPS-10134) so a bill or an orphan can be traced to
    a team without asking around. A team or function name, never a personal
    identifier: a label is readable by anything that can list the resource.

    No default, on purpose. A default would label every environment whose
    tfvars forgot the line as owned by whoever wrote the default, which is
    the guess the label exists to remove.
  EOT
  type        = string

  validation {
    # Google label values: lowercase letters, digits, `_` and `-`, at most 63
    # characters, and here also non-empty and starting with a letter so the
    # value reads as a name.
    condition     = can(regex("^[a-z][a-z0-9_-]{0,62}$", var.owner))
    error_message = "The owner must be a lowercase label value: a letter, then letters, digits, '_' or '-', at most 63 characters."
  }
}

variable "autonomy_ceiling" {
  description = <<-EOT
    The highest autonomy level this environment's platform may reach.

    Paper trading by default, and deliberately an input rather than something
    derived from the environment name: an environment called "production" that
    trades on paper is a perfectly reasonable thing to want, and inferring the
    ceiling would take that choice away.

    Setting this above paper_trading does not enable live trading. It permits
    two authenticated operators to enable it, which is a separate act.

    None of the four environments may set it above paper_trading, and the
    validation below refuses one that tries. See that validation for why the
    refusal is here rather than only in the application.
  EOT
  type        = string
  default     = "paper_trading"

  validation {
    condition = contains([
      "observation",
      "advisory",
      "paper_trading",
      "supervised_live",
      "limited_autonomous_live",
      "autonomous_live",
    ], var.autonomy_ceiling)
    error_message = "The autonomy ceiling must be one of the six declared levels."
  }

  # The three live levels are declared above because the platform's domain
  # model has six rungs and a value that is merely misspelt should fail
  # differently from one that is spelt correctly and forbidden. This second
  # validation is the forbidding one.
  #
  # It exists as its own gate rather than by shortening the list above so that
  # the error an operator reads names the reason. "Must be one of the six
  # declared levels" sent to somebody who typed `autonomous_live` — a level
  # that is one of the six — would be a message that contradicts itself, and
  # they would spend the next ten minutes checking their spelling.
  #
  # This is the earliest of the layers that refuse a live configuration, not
  # the only one: it stops a bad value at `terraform plan`, before it reaches
  # the QIP_AUTONOMY_CEILING every catalogue workload reads. It does not stop
  # a service updated by hand, which is why the composition roots refuse the
  # same values at start-up. Neither layer is redundant — this one catches the
  # reviewed, committed mistake, and that one catches the unreviewed live edit.
  validation {
    condition = !contains([
      "supervised_live",
      "limited_autonomous_live",
      "autonomous_live",
    ], var.autonomy_ceiling)
    error_message = <<-EOT
      This platform is paper-trading only, and the autonomy ceiling names a
      level at which orders reach a real venue. No environment may be applied
      with it. Lower the ceiling to paper_trading, advisory or observation.
    EOT
  }
}

# --- The runtime (ADR 0022, ADR 0024, ADR 0036) ---------------------------------
#
# Every warm binary is a Cloud Run service — its identity and grants from
# `catalogue.tf`, its `RunService` manifest under
# `infrastructure/gitops/envs/<env>/` — and the execution node is a Compute
# Engine machine from `execution_nodes`; both attach to the trust zones
# declared below. The one cluster in this configuration runs controllers and
# no trading binary; it is the module behind `gitops_enabled`, and ADR 0036
# is the record that brought it back after ADR 0024 retired the last one.
#
# There is no `image_digests` variable any more. The digest a service runs at
# is in its manifest, written by Kargo's promotion commit and reconciled by
# Argo CD; `environments/<env>/images.tfvars` left with it.

variable "gitops_enabled" {
  description = <<-EOT
    Whether this environment has a GitOps control plane (ADR 0036): a GKE
    Autopilot cluster in the management trust zone running Config Connector,
    Argo CD and Kargo, and the three identities they act as.

    False by default, and false is the closed state: no cluster, no
    controller identity, no bootstrap. Nothing about the trading runtime
    reads this — Cloud Run services and execution nodes are what they are
    either way — but with it false nothing reconciles a `RunService`
    manifest into the environment, so the services in it are whatever they
    were before the release. Turning it on needs the `management` zone
    declared in `trust_zones` and a `gitops_master_ipv4_cidr_block`; the plan
    refuses either missing by name.
  EOT
  type        = bool
  default     = false
}

variable "gitops_master_ipv4_cidr_block" {
  description = <<-EOT
    The /28 the control-plane cluster's private endpoint is allocated from,
    or null where `gitops_enabled` is false.

    No default, because an address range chosen as a convenience is the one
    that collides: it must overlap neither a trust zone, the console's
    subnet nor an execution node's block (environments/README.md has the
    ladder). Null is admitted so an environment without a control plane
    need not invent one; the module's precondition refuses null the moment
    a cluster is asked for.
  EOT
  type        = string
  default     = null

  validation {
    condition     = var.gitops_master_ipv4_cidr_block == null || can(regex("/28$", coalesce(var.gitops_master_ipv4_cidr_block, "0.0.0.0/0")))
    error_message = "GKE allocates the private endpoint from exactly a /28; any other size is refused at apply, after the network peering exists."
  }
}

variable "trust_zones" {
  description = <<-EOT
    The trust zones this environment declares, keyed by the thirteen names of
    blueprint §46.1, each with the region its subnet lives in and its own
    range. `modules/trust-zones` refuses a name outside the thirteen and a
    range shared by two zones.

    Every zone the catalogue places a workload in must be declared here, or
    the plan refuses with the zone named: a workload with no zone has no
    subnet, no tag and no rule. Ranges belong in the tfvars, not in a default
    — an address range chosen as a convenience is the one that collides.
  EOT

  type = map(object({
    region      = string
    subnet_cidr = string
  }))

  default = {}
}

variable "permitted_paths" {
  description = <<-EOT
    The zone-to-zone paths that exist, keyed by a short name. Empty means no
    zone may reach any other, which is the fail-closed reading. A pair and a
    mode must both be sanctioned by `modules/trust-zones` or the plan refuses
    them; see that module's variable for the fields.
  EOT

  type = map(object({
    from  = string
    to    = string
    mode  = string
    ports = list(number)
    note  = string
  }))

  default = {}
}

variable "external_egress" {
  description = <<-EOT
    Every destination outside the VPC any zone may reach, one entry per
    destination. Empty is a platform that reaches nothing external, which is
    the correct state for connectivity nobody has confirmed. `ibm-quantum`
    may be declared only for `optimisation`; `modules/trust-zones` refuses
    every other spelling at plan time.
  EOT

  type = map(object({
    zone    = string
    cidr    = string
    port    = number
    purpose = string
    note    = string
  }))

  default = {}
}

variable "public_ingress" {
  description = "Where a client may arrive: Google's load-balancer ranges to one zone on one port, refused for every zone but the public edge and application-and-identity. Empty by default."

  type = map(object({
    zone = string
    port = number
    note = string
  }))

  default = {}
}

variable "execution_nodes" {
  description = <<-EOT
    The execution nodes this environment runs, keyed by node id — which is
    the cell id the binary is configured with.

    Blueprint §41.4 calls for one dedicated C3 per region. This is a map so
    that the next one is an entry rather than a directory, and it is empty by
    default and in every environment: a node must be configured for at least
    one venue, `qip-edge-node` refuses an empty `QIP_VENUES`, and no venue's
    published address ranges are recorded anywhere in this repository. The
    first entry is a venue decision and the plan that carries it is the
    evidence ADR 0020's step 3 asks for.

    Every field is deliberate:

      * `region` and `zone` are chosen for distance to the venues.
      * `subnet_cidr` must overlap neither another node's nor any trust
        zone's. Overlapping ranges route to whichever subnet was created
        first, silently.
      * `machine_type` is one of the C4/C4D high-CPU shapes R12-REFLEX-8002 permits;
        the module refuses anything else.
      * `boot_image` is one image by self-link, never a family. The image is
        the other half of the node — modules/execution-node/README.md.
      * `venues` is not guessed. It comes from the venue's own connectivity
        documentation, and in shadow mode the node still cannot reach them.
      * `create_egress_nat` is true only for a node whose venue is on the
        public internet. Nothing else translates a node's subnetwork —
        modules/network has no NAT and the zones' gateway lists zone
        subnetworks only — so false leaves the node no route out, which is
        what the simulated venue wants.
  EOT

  type = map(object({
    region       = string
    zone         = string
    subnet_cidr  = string
    machine_type = string
    # Optional so that an entry can be committed before its image exists
    # (W4.3): null is "not baked yet", and `execution_nodes_enabled` refuses
    # to plan a node while it is null. When set it must name an image
    # `.github/workflows/image.yml` baked for this entry's own
    # `machine_type` — see the validation below.
    boot_image = optional(string)
    venues = map(object({
      cidr = string
      port = number
    }))
    create_egress_nat = optional(bool, false)
    # The capital this node may reserve across its strategies, as a positive
    # decimal string. Required per entry and never defaulted: `qip-edge-node`
    # refuses to start without QIP_REGION_ALLOCATION, and a value that
    # appeared from nowhere would be the one number in a cell's envelope no
    # reviewer had read. Optional only in the type: null is "nobody has
    # chosen it yet", and `execution_nodes_enabled` refuses to plan a node
    # while it is null. It is never defaulted to a number.
    region_allocation = optional(string)
    # How the node prices the intents of every strategy it deploys, and where
    # it reads the compiled plan from. Empty is "deploy nothing", which is
    # what the node does with them unset; they are written into `node.env`
    # regardless so the choice is visible here rather than nowhere. The
    # module validates both.
    default_pricing    = optional(string, "")
    strategy_plan_path = optional(string, "")
    # Which of this node's venues are abroad, and under what discipline this
    # region mirrors each instrument (§31.1). Empty is every venue at home,
    # which is what every node has run as and what a node naming no file runs
    # as. It can never widen what the node trades: `venues` above is the only
    # list that decides that, and the binary refuses a declaration naming a
    # venue outside it rather than adding one.
    cross_region_mirror_path = optional(string, "")
    # ADR 0116: the peer Reflex Mesh this node joins, or null for a node that
    # coordinates with no other cell directly — which is every node, because
    # a peer needs a stable address and whatever fronts a managed instance
    # group's machine with one is billed infrastructure declined by decision
    # 5 of 2026-10-25. The module validates every field against what
    # `qip-edge-node` would refuse at start (modules/execution-node, variable
    # `peer_mesh`), and renders the three QIP_PEER_MESH_* lines only when this
    # is set. Null here cannot be mistaken for an empty mesh: the module
    # refuses a map naming no peer.
    peer_mesh = optional(object({
      listen_port    = number
      clock_bound_ms = optional(number)
      peers = map(object({
        address = string
        port    = number
      }))
    }))
  }))

  default = {}

  validation {
    condition     = length(distinct([for node in values(var.execution_nodes) : node.subnet_cidr])) == length(var.execution_nodes)
    error_message = "Two execution nodes share a subnet range. Overlapping ranges route to whichever subnet was created first."
  }

  # The image is baked for one machine shape: `image.yml` writes the
  # isolated-core range for `machine_type` into the kernel command line and
  # names the image `qip-execution-node-<machine_type>-<commit12>-r<run>`. A
  # node booting an image baked for another shape boots, finds `isolcpus`
  # disagreeing with its own core count, and declines to trade — after the
  # subnet, the identity and four IAM bindings already exist. This moves that
  # refusal to plan time. It also refuses any image the bake did not name,
  # because nothing else in this repository produces an image carrying the
  # binary the startup script checks for.
  validation {
    condition = alltrue([
      for node in values(var.execution_nodes) :
      node.boot_image == null ? true : can(regex(
        "^(https://www\\.googleapis\\.com/compute/v1/)?projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/global/images/qip-execution-node-${node.machine_type}-[0-9a-f]{12}-r[0-9]+$",
        node.boot_image
      ))
    ])
    error_message = "An execution node's boot_image must be an image .github/workflows/image.yml baked for that node's own machine_type: projects/<project>/global/images/qip-execution-node-<machine_type>-<commit12>-r<run>. An image baked for another shape carries another isolated-core range, and the node declines to trade on it."
  }
}

variable "egress_allowed_upstreams" {
  description = <<-EOT
    The hosts the egress proxy may dial, checked at plan time against the
    hosts `infrastructure/egress/envoy.yaml` actually dials. The two must be
    the same set, so widening the proxy is an edit to the bootstrap and an
    edit here, reviewed together. The default is the seven hosts the adapters
    name and the bootstrap declares; an environment that needs fewer narrows
    the bootstrap, not this list.

    Five of the seven are Google's or IBM's — infrastructure this platform
    runs on. `api.frankfurter.dev` is the first that is neither: a market-data
    vendor, reached on one path by one connector whose licensing posture is
    evaluated in `qip-data-finder`'s catalogue before the feed opens. It is
    listed here rather than folded in silently because it is the entry that
    changes what this list *is* — no longer only the platform's own
    dependencies — and the acceptance suite fails if this set and the
    bootstrap disagree in either direction.

    `router.huggingface.co` is the first that is a model vendor (ADR 0037):
    Hugging Face Inference Providers' router, reached on one path and one
    method — `POST /v1/chat/completions` — by `HuggingFaceModel` in
    `qip-reasoning-engine`, which only the deep brain constructs. What
    crosses it is the REASON stage's evidence blocks for the instruments
    under review, never a credential in the URL and never anything from
    risk, execution, capital or the edge; what comes back is narrative that
    `NumericGuard` refuses to read a number from. It is listed while nothing
    sets the three `QIP_LANGUAGE_MODEL_*` variables or mounts `QIP_HF_TOKEN`
    on any environment, so the route exists and is dark; the terms of the
    providers a chosen model resolves to are read before any environment
    turns it on, and `HuggingFaceModel::UPSTREAM_HOST`, this entry and the
    bootstrap's cluster are held to one value by the acceptance suite.
  EOT

  type = list(string)
  default = [
    "storage.googleapis.com",
    "bigquery.googleapis.com",
    "europe-west2-aiplatform.googleapis.com",
    "quantum.cloud.ibm.com",
    "api.quantum.ibm.com",
    "api.frankfurter.dev",
    "router.huggingface.co",
  ]
}

# --- The workloads' shared, non-secret settings ---------------------------------
#
# What the `qip-config` ConfigMap carried on GKE. Values only; every credential
# reaches a workload as a mounted file through `secret_mounts` in catalogue.tf.

variable "storage_target" {
  description = <<-EOT
    Which store every central workload uses, read as `QIP_STORAGE_TARGET`.

    `memory` is a statement rather than a placeholder: a Cloud Run instance
    keeps nothing across a restart and has no volume to keep it on. The three
    implemented targets are memory, file and engine; the six managed ones are
    ports that refuse construction, so naming one here stops a service
    starting rather than upgrading its durability — at
    `StorageSettings::preflight`, before it serves anything, which is the
    intended direction.
  EOT
  type        = string
  default     = "memory"

  validation {
    condition     = contains(["memory", "file", "engine", "cloud_storage", "big_query"], var.storage_target)
    error_message = "The storage target must be one of: memory, file, engine, cloud_storage, big_query. Unimplemented targets (memorystore, alloy_db, spanner, bigtable) are refused. A managed store here is a service that refuses to start."
  }
}

variable "cycle_interval_seconds" {
  description = "How often the deep brain runs a cycle, read as `QIP_CYCLE_INTERVAL_SECONDS`. A string because it is an environment value."
  type        = string
  default     = "300"

  validation {
    condition     = can(regex("^[1-9][0-9]*$", var.cycle_interval_seconds))
    error_message = "The cycle interval is a whole number of seconds."
  }
}

variable "market_data_connector" {
  description = <<-EOT
    The live market-data connector the fast brain selects, or null for the
    synthetic exchange every environment runs today.

    Both keys or neither, which the object type makes structural:
    `connector_feed` refuses half a configuration by name rather than falling
    back, because the fallback is the synthetic exchange wearing a configured
    look. `base_url` is the egress proxy's `http://127.0.0.1:<port>` address
    and never the vendor's — `qip_transport::http` refuses `https` by name —
    and that proxy reaches only the hosts its bootstrap names, so selecting a
    source means adding its listener there in the same change. It also means
    a licensing decision recorded before the source is used
    (.claude/rules/domains/data-and-streaming.md); this variable does not
    stand in for one.
  EOT

  type = object({
    source   = string
    base_url = string
  })

  default = null

  validation {
    condition     = var.market_data_connector == null ? true : startswith(var.market_data_connector.base_url, "http://127.0.0.1:")
    error_message = "The connector's base URL is the egress proxy on loopback, http://127.0.0.1:<port>. `qip_transport::http` refuses https by name, and an address off the instance is a route that does not exist."
  }
}

variable "deepbrain_connector" {
  description = <<-EOT
    The catalogued connector sources the deep brain polls beside its own
    stream, or null for none — every environment today.

    The deep brain is the one brain that can reach a vendor: it carries the
    egress sidecar and the fast brain deliberately does not (ADR 0008, ADR
    0024), so the pair `market_data_connector` sets on the fast brain
    configures a fetch that cannot happen while this pair configures one that
    can. `sources` is a list because rule 31 (§56.3) asks for two independent
    vendors behind a subject before promotion past validation, and a process
    fed one connector can never hold two; each entry is a manifest's
    `source_id`, rendered comma-separated as `QIP_CONNECTOR_SOURCE`, and the
    node refuses a source the licensing catalogue has not admitted before it
    builds a transport. `base_url` is the egress proxy's
    `http://127.0.0.1:<port>` address and never the vendor's —
    `qip_transport::http` refuses `https` by name — and that proxy reaches
    only the hosts its bootstrap names, so selecting a source means its
    listener exists in `infrastructure/egress/envoy.yaml` in the same change
    (today only the ECB rates' does). Both keys or neither, which the object
    type makes structural. A replay of a connector's data is not a vendor and
    never was, whatever its header says (ADR 0057, amended); this is the only
    way a deep brain's reference ledger holds a vendor's standing.
  EOT

  type = object({
    sources  = list(string)
    base_url = string
  })

  default = null

  validation {
    condition     = var.deepbrain_connector == null ? true : startswith(var.deepbrain_connector.base_url, "http://127.0.0.1:")
    error_message = "The deep brain's connector base URL is the egress proxy on loopback, http://127.0.0.1:<port>. `qip_transport::http` refuses https by name, and an address off the instance is a route that does not exist."
  }

  validation {
    condition     = var.deepbrain_connector == null ? true : length(var.deepbrain_connector.sources) > 0 && alltrue([for source in var.deepbrain_connector.sources : can(regex("^[a-z0-9]+(-[a-z0-9]+)*$", source))])
    error_message = "The deep brain's connector sources are one or more manifest ids, each lower-case letters, digits and single hyphens (e.g. frankfurter-ecb-reference-rates); an empty list names nothing to fetch and a value with a comma or a space would be rendered into QIP_CONNECTOR_SOURCE as two sources."
  }
}

variable "venue_registrations_file" {
  description = <<-EOT
    A committed JSON file of `RegistrationRecord`s the API mounts and reads as
    `QIP_VENUE_REGISTRATIONS_PATH`, or null for a deployment where nobody has
    registered with a venue.

    A path in this repository, read with `file()` at plan time exactly as the
    instrument universe is, so the records a revision carries are the records
    a reviewer read and the plan names them by hash. Null renders no
    configuration file and therefore no variable at all, and an unset variable
    is what makes the API's shipped registry hold nobody: every source whose
    requirement is an account stays refused, which is the honest state of a
    deployment where nobody registered.

    Setting this does not register anybody. `docs/operations/registering-a-venue.md`
    is the order: a named person reads the venue's terms, registers under
    their own identity, writes the credential into its Secret Manager slot
    with `gcloud secrets versions add`, and only then commits the record —
    whose `secret` field names the deployment variable the credential is read
    under and never the value. `RegistrationRecord`'s only constructor refuses
    a blank operator and its deserialiser goes through that constructor, so a
    file this names cannot say "registered" and name nobody: the API refuses
    to start on it, naming the field.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.venue_registrations_file == null ? true : (can(regex("^data/[A-Za-z0-9._/-]+\\.json$", var.venue_registrations_file)) && !strcontains(var.venue_registrations_file, ".."))
    error_message = "The venue registrations file is a repository-relative path under data/ ending in .json — the data domain of ADR 0016, read with file() from the commit. An absolute path, a parent-directory hop or a path elsewhere in the tree would let a plan mount bytes no reviewer of this repository read. A `..` segment is refused outright rather than left to the character class above, which admits both `.` and `/` and so admits it too."
  }
}

variable "wallet_statement_file" {
  description = <<-EOT
    A committed JSON wallet statement the API mounts and reads as
    `QIP_WALLET_STATEMENT_PATH`, or null where no custodian has reported.

    Same convention as the universe and the registrations above: a path in
    this repository, read with `file()`, null renders no variable and the API
    then says in its banner that there is no feed and answers `/wallet` with
    `assembled: false` — the truthful answer for a process nothing has
    reported to.

    What a person setting this must know, because the platform will not soften
    it: a statement is a dated document from a counterparty, the kernel holds
    one fresh for a day, and the API refuses to start on a statement it
    considers stale or dated in the future. So a committed statement is a
    same-day act — commit the day's file, apply, and expect the refusal the
    day after — and no environment leaves it set. Every environment trades on
    the in-process simulated venue (ADR 0003), which issues no statement, so
    every tfvars leaves this null for a reason recorded there rather than
    because nobody thought about it.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.wallet_statement_file == null ? true : (can(regex("^data/[A-Za-z0-9._/-]+\\.json$", var.wallet_statement_file)) && !strcontains(var.wallet_statement_file, ".."))
    error_message = "The wallet statement file is a repository-relative path under data/ ending in .json — the data domain of ADR 0016, read with file() from the commit. An absolute path, a parent-directory hop or a path elsewhere in the tree would let a plan mount bytes no reviewer of this repository read. A `..` segment is refused outright rather than left to the character class above, which admits both `.` and `/` and so admits it too."
  }
}

variable "capital_fabric_file" {
  description = <<-EOT
    A committed JSON capital-fabric declaration the API mounts and reads as
    `QIP_CAPITAL_FABRIC_PATH`, or null where the desk has declared no
    destination, corridor or transfer intent.

    Same convention as the universe, the registrations and the statement
    above: a path in this repository, read with `file()`. Null renders no
    variable, and the API then says in its banner that nothing is declared and
    answers `/transfer-gate` with `last_assessment: null` — the truthful
    answer for a platform to which no corridor has been proposed, and the
    answer every deployment gave before the declaration existed because no
    production caller could put one there at all.

    What a person setting this must know, because the platform will not soften
    it. The file is a **ledger of acts, appended to**: every command in it
    becomes a record on the hash-chained event log the first time the API
    applies it, and from then on the API refuses to start, and refuses the
    cycle, if a command that has already been journalled is edited or removed.
    Correcting a mistake means appending the act that corrects it — a revoke,
    a suspend — exactly as it would with a counterparty. A sealed record is
    not edited, and a declaration is the operator's copy of that history.

    It is also the one place a transfer *intent* is stated. The gate that
    assesses it can only veto: ADR 0021 permits the deterministic gate and
    refuses the engine behind it, an admitted verdict carries no way to
    execute, and no code in this workspace consumes one. Setting this cannot
    move money, and no value of it can.

    Every environment leaves this null today, for the reason recorded in each
    tfvars: the desk holds no external destination, and a declaration naming
    one would put an act on the chain that nobody had performed.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.capital_fabric_file == null ? true : (can(regex("^data/[A-Za-z0-9._/-]+\\.json$", var.capital_fabric_file)) && !strcontains(var.capital_fabric_file, ".."))
    error_message = "The capital fabric file is a repository-relative path under data/ ending in .json — the data domain of ADR 0016, read with file() from the commit. An absolute path, a parent-directory hop or a path elsewhere in the tree would let a plan mount bytes no reviewer of this repository read. A `..` segment is refused outright rather than left to the character class above, which admits both `.` and `/` and so admits it too."
  }
}

variable "central_horizons_file" {
  description = <<-EOT
    A committed JSON §23.4 horizon policy the deep brain mounts and reads as
    `QIP_CENTRAL_HORIZONS_PATH`, or null where the desk has stated no view on
    how the whole-book risk budget divides across the four blueprint horizons
    or which horizon each strategy sits at.

    Same convention as the universe, the registrations, the statement and the
    capital fabric above: a path in this repository, read with `file()`. Null
    renders no variable, and `CentralPlane::arm_horizons` — the gate this
    document is the only production input to — stays unarmed for want of a
    stated policy, exactly the state every deployment has been in since
    `PlatformConfig::with_central` gained a caller with nothing to overlay.

    What a person setting this must know: the policy is overlaid onto
    `CentralConfig::default()` rather than replacing it, so a file need only
    state what this desk actually claims, and a claim naming a strategy the
    desk has not promoted to a capital-holding rung is refused separately
    (§23.4). Present but malformed — not valid JSON, or valid JSON that does
    not hold a `HorizonPolicy` — stops the process at start-up rather than
    arming the gate on a policy nobody actually stated, the same posture
    `wallet_statement_file` and `capital_fabric_file` already take.

    Every environment leaves this null today: no strategy here has been given
    a stated horizon, and a policy naming one would arm a gate against a claim
    nobody made.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.central_horizons_file == null ? true : (can(regex("^data/[A-Za-z0-9._/-]+\\.json$", var.central_horizons_file)) && !strcontains(var.central_horizons_file, ".."))
    error_message = "The central horizons file is a repository-relative path under data/ ending in .json — the data domain of ADR 0016, read with file() from the commit. An absolute path, a parent-directory hop or a path elsewhere in the tree would let a plan mount bytes no reviewer of this repository read. A `..` segment is refused outright rather than left to the character class above, which admits both `.` and `/` and so admits it too."
  }
}

variable "risk_limits_file" {
  description = <<-EOT
    A committed JSON `LimitSet` every central root mounts and reads as
    `QIP_RISK_LIMITS_PATH`, or null where the desk runs the shipped
    `LimitSet::conservative_default` — every environment today.

    Same convention as the universe and the files above: a path in this
    repository, read with `file()`, so the bytes a revision mounts are the
    bytes in the reviewed commit and `modules/cloudrun` names the object by
    their hash. It reaches all three central roots — api, fastbrain and
    deepbrain — because each assembles its own `Platform` on its own limit
    set, and a bound moved on one brain and not the other would be two desks
    with one name.

    What a person setting this must know (ADR 0061,
    docs/operations/recalibrating-a-limit.md): this is the **only** path by
    which a bound reaches a running process. A recalibration is proposed by
    the LEARN stage from counterfactual regret, signed by two operators
    through the API, and what the second signature produces is a file — the
    running set with exactly one bound replaced — committed under
    `data/risk-limits/` and named here. Nothing installs a set after boot.
    The file is validated at start-up against the shipped set: it may move a
    bound, and it may never remove a control — a file that drops a limit the
    shipped set carries stops the process rather than running one control
    short. Present but malformed — not valid JSON, a bound that is not a
    positive number, a duplicated name — stops the process too, the posture
    every optional file here takes.

    Every environment leaves this null: no recalibration has been signed, so
    there is no artefact to mount, and the shipped set is the one every
    process has ever run under.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.risk_limits_file == null ? true : (can(regex("^data/[A-Za-z0-9._/-]+\\.json$", var.risk_limits_file)) && !strcontains(var.risk_limits_file, ".."))
    error_message = "The risk limits file is a repository-relative path under data/ ending in .json — the data domain of ADR 0016, read with file() from the commit. An absolute path, a parent-directory hop or a path elsewhere in the tree would let a plan mount bytes no reviewer of this repository read. A `..` segment is refused outright rather than left to the character class above, which admits both `.` and `/` and so admits it too."
  }
}

variable "source_removals_file" {
  description = <<-EOT
    A committed JSON list of takedowns, corrections and opt-outs every central
    root mounts, reads as `QIP_SOURCE_REMOVALS_PATH` and carries out before it
    polls or serves anything, or null where nobody has asked for one.

    It reaches api, fastbrain and deepbrain because each holds its own
    `Platform` and its own event log. A file that is malformed stops the
    process: a node that started without carrying out a takedown would go on
    using the content in silence.

    Add requests and never edit or drop one. Each is written to the sealed log
    under its id, so an id whose content changed refuses the start. Do not name
    the person who asked: the file is committed and the log is permanent.
    docs/operations/removing-a-source.md is the procedure.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.source_removals_file == null ? true : (can(regex("^data/[A-Za-z0-9._/-]+\\.json$", var.source_removals_file)) && !strcontains(var.source_removals_file, ".."))
    error_message = "The source removals file is a repository-relative path under data/ ending in .json, read with file() from the reviewed commit. A `..` segment is refused outright, because the character class admits both `.` and `/` and so admits it too."
  }
}

variable "source_candidates_file" {
  description = <<-EOT
    A committed JSON catalogue of source-discovery candidates (blueprint
    §7.4-§7.6.2) the deep brain mounts and reads as
    `QIP_DEEPBRAIN_SOURCE_CANDIDATES_PATH`, or null where no candidate has
    been named.

    Same convention as the universe and the files above: a path in this
    repository, read with `file()`, deserialised as a list of
    `qip_data_finder::catalogue::CandidateEntry` — each a candidate beside
    the loopback base URL of the reviewed egress route it is probed through.
    Null renders no variable and `DiscoveryDesk` runs its pass, on whatever
    cadence `deepbrain_discover_every` names, against an empty list — the
    same outcome as today, before this caller existed at all. Present but
    malformed — including an entry naming no route, an `https` route, or a
    discovery instant after the load — stops the process rather than running
    discovery against half the candidates the desk believed it stated.

    **Setting this is the second step, not the first.** Every entry names the
    egress route its source is reached through, and under ADR 0060 a source is
    probed only where a reviewed route already exists — an Envoy cluster and a
    listener in `egress/envoy.yaml`, because the proxy is a reverse proxy and
    a process cannot name a destination in a request that has no field for one.
    Mounting a catalogue whose routes this environment's proxy does not serve
    gives the node a list it can load and cannot reach.

    What a person setting this must know: this is a list of hosts worth
    asking about, not a registration and not a source the catalogue admits.
    Nothing in this workspace discovers a candidate on its own — the CRAWL
    stage blueprint §7.4 also asks for stays unbuilt, and cannot be built
    behind a reverse proxy — so setting this cannot widen what the platform
    may reach. The routes are the boundary; this file selects among them and
    adds none.

    Every environment leaves this null today: the committed catalogue at
    `data/datasets/source-candidates.json` names one source on a route the
    bootstrap does serve, and nothing has yet been observed making that call
    from a deployed process, so mounting it would put a claim in the banner
    no run has earned.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.source_candidates_file == null ? true : (can(regex("^data/[A-Za-z0-9._/-]+\\.json$", var.source_candidates_file)) && !strcontains(var.source_candidates_file, ".."))
    error_message = "The source-candidates file is a repository-relative path under data/ ending in .json — the data domain of ADR 0016, read with file() from the commit. An absolute path, a parent-directory hop or a path elsewhere in the tree would let a plan mount bytes no reviewer of this repository read. A `..` segment is refused outright rather than left to the character class above, which admits both `.` and `/` and so admits it too."
  }
}

variable "deepbrain_breadth_plan_file" {
  description = <<-EOT
    A committed breadth plan (`qip_kernel::breadth::BreadthPlan`) the deep
    brain mounts and reads as `QIP_DEEPBRAIN_BREADTH_PLAN_PATH`, or null for
    a deployment that runs no Market Factory, event market or commerce
    research at all.

    Same convention as the venue registrations above: a path in this
    repository, read with `file()` at plan time, so the plan a revision
    carries is the plan a reviewer read and the plan names it by hash. Null
    renders no configuration file and therefore no variable, and an unset
    variable is the deep brain's documented fail-closed default: no breadth
    hook runs. Set, the file is mounted under its own content-hash directory
    (ADR 0245), so it never moves the universe's path, and a plan the
    platform refuses stops the process with exit 78 rather than running less
    than it says.

    Narrower than the other optional files: only a file directly under
    `data/breadth/`, because that is the one directory whose files are
    breadth plans, and a plan's sections commit the platform to paper
    markets, positions and purchases. A path with no `/` after the directory
    also cannot hop out of it, which is why no separate `..` check is
    needed. Mounting a plan also needs its own secret container
    (`qip-deepbrain-breadth-plan`, created in `main.tf` only when this is
    set), the seed step's committed list in `infra.yml`, and the
    environment's `deepbrain.yaml` naming the per-file path.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.deepbrain_breadth_plan_file == null ? true : can(regex("^data/breadth/[a-z0-9][a-z0-9._-]*\\.json$", var.deepbrain_breadth_plan_file))
    error_message = "The deep brain's breadth plan is a repository-relative path directly under data/breadth/ ending in .json, its file name starting with a lower-case letter or digit — read with file() from the commit, and used as the mounted file's name, which modules/cloudrun requires to match ^[a-z0-9][a-z0-9._-]*$. An absolute path, a subdirectory, a parent-directory hop or a file elsewhere in the tree would let a plan mount bytes that are not a reviewed breadth plan."
  }
}

variable "deepbrain_discover_every" {
  description = <<-EOT
    How many deep-brain research cycles run between source-discovery passes,
    read as `QIP_DEEPBRAIN_DISCOVER_EVERY`, or null to leave the desk's own
    default of zero — no discovery pass at all — in force.

    A string because it is an environment value, the same reason
    `cycle_interval_seconds` is one; `DiscoveryConfig::from_lookup` parses it
    as a cycle count and stops the process on anything else, naming the value
    it was given, rather than silently disabling the pass. Zero is a caller
    stating "never" rather than "unset" and is accepted here for the same
    reason: an operator who means it should be able to say so as a reviewed
    value rather than by deleting the line.

    Null today in every environment, and every environment also leaves
    `source_candidates_file` null, so a cadence with nothing to assess would
    run a pass that finds nothing to decide about — turning this on without a
    candidate list is a knob with no effect, and turning on both together is
    the reviewed pair.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.deepbrain_discover_every == null ? true : can(regex("^[0-9]+$", var.deepbrain_discover_every))
    error_message = "The discovery cadence is a whole, non-negative number of cycles; zero disables the pass explicitly rather than by omission."
  }
}

variable "deepbrain_quantum_provider" {
  description = <<-EOT
    The quantum provider the deep brain attaches to its compute router, read
    as `QIP_QUANTUM_PROVIDER`, or null to leave the binary's own default of
    off — the classical router every deployment ran before — in force.

    "simulated" attaches the in-tree statevector simulator behind the
    asynchronous gateway, so the dispatch gate, the gateway and the classical
    verification of a returned candidate run in the deployed process. A
    classical baseline is solved first on every problem regardless (ADR 0006)
    and a simulated answer is never evidence of advantage. "hosted" is not
    accepted here because no composition root wires the IBM Quantum adapter;
    the binary refuses it by name too. Set in dev and test, null in stage and
    prod.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.deepbrain_quantum_provider == null ? true : can(regex("^(off|simulated)$", var.deepbrain_quantum_provider))
    error_message = "The deep brain's quantum provider is off or simulated; the hosted adapter is not wired into any composition root."
  }
}

variable "deepbrain_quantum_inspired" {
  description = <<-EOT
    Whether the deep brain's compute router runs the quantum-inspired rung
    (path-integral annealing through the solver registry), read as
    `QIP_QUANTUM_INSPIRED`, or null for the binary's default of off. A
    classical algorithm on the same CPU, verified classically and adopted
    only by the router's margin rule. Set in dev and test, null in stage and
    prod.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.deepbrain_quantum_inspired == null ? true : can(regex("^(off|on)$", var.deepbrain_quantum_inspired))
    error_message = "The quantum-inspired rung is on or off."
  }
}

variable "region_dark_after" {
  description = <<-EOT
    How many seconds every cell of a region may be silent before the centre
    derives the region dark (ADR 0079), read by the API as
    `QIP_REGION_DARK_AFTER`, or null to leave the derivation off.

    A string because it is an environment value, the same reason
    `cycle_interval_seconds` is one; `qip-api` parses it as whole seconds and
    stops the process on anything else, naming the variable, rather than
    running healthy with the control silently disarmed. Zero and a negative
    are refused here and at the process — a region silent for no time at all
    is every region between two reports. The process also refuses a window
    above the kernel's envelope ceiling (`MAXIMUM_ENVELOPE_VALIDITY` in
    `qip-capital`), which this validation does not restate: a copy of that
    bound here would be a second claim about one fact, and the two would
    drift.

    Null today in every environment, and deliberately so. No default,
    because there is no measurement in this tree to pick a window from (the
    ADR says so under "What it costs"). And null rather than a guess,
    because the API on Cloud Run serves no mesh (`QIP_MESH_CELLS` is unset —
    `manifest_wiring.rs` records why), so a window stated here today would
    arm a derivation over a centre that can hear no cell, and
    `/api/v1/regions` would render the window as though somebody were
    looking. Set it beside the mesh, when the fabric exists, and read the
    `region.dark` and `region.lit` journal topics to learn whether the
    number was right.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.region_dark_after == null ? true : can(regex("^[1-9][0-9]*$", var.region_dark_after))
    error_message = "The dark-region window is a whole, positive number of seconds. Zero and a negative are refused because a region silent for no time at all is every region between two reports; a fraction is refused because the API reads whole seconds; and unset (null) is the derivation off, said so on the API's banner."
  }
}

variable "notification_channels" {
  description = "Where alerts are sent. An alert with nowhere to go is not an alert."
  type        = list(string)
  default     = []
}

variable "github_repository" {
  description = <<-EOT
    The GitHub repository permitted to deploy, as `owner/name`.

    No default. A default here would be a repository somebody else could be
    running, and the consequence of getting it wrong is that their pipeline can
    push images and apply manifests in this project.
  EOT

  type = string

  validation {
    condition     = can(regex("^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$", var.github_repository))
    error_message = "The repository is owner/name, with no scheme and no trailing path."
  }
}

variable "project_number" {
  description = <<-EOT
    The project's numeric id, or null to look it up.

    Distinct from `project_id` and not inferable by reading it: Google's own
    service agents are named by number, so the IAM grants that let Secret
    Manager publish a rotation notice and GKE Backup write to its bucket need
    this. Terraform can ask Cloud Resource Manager for it, which is what
    happens when this is null, and that is the normal case — a number typed in
    by hand is a number that can disagree with `project_id`, and the failure
    then is an IAM binding granted to a service agent in someone else's
    project.

    Set it explicitly only where the lookup cannot run: Cloud Resource Manager
    disabled, or an identity without `resourcemanager.projects.get`. Read it
    from `gcloud projects describe <project_id> --format='value(projectNumber)'`.
  EOT
  type        = number
  default     = null

  # 0 is the value a tfvars carries while its project does not exist yet, or
  # before `scripts/bootstrap-foundation.sh` has recorded the number Google
  # assigned (ADR 0118). Planned through, it names `service-0@…` as every
  # service agent and `…-0.<region>.run.app` as every service URL: grants to
  # principals that do not exist, failing one by one partway through an apply.
  # Refused here instead, naming the act that is missing. Null — look it up —
  # is still admitted.
  validation {
    condition     = var.project_number == null || try(var.project_number > 0 && floor(var.project_number) == var.project_number, false)
    error_message = "project_number is 0 or not a whole positive number: the project's number has not been recorded. Run scripts/bootstrap-foundation.sh (or read it with `gcloud projects describe <project_id> --format='value(projectNumber)'`) and record it in infrastructure/environments/<env>/terraform.tfvars — or set it null to have it looked up."
  }
}

# --- Managed data services --------------------------------------------------
#
# All default false. `qip_storage::provider::StorageTarget::is_implemented`
# returns true for three targets — memory, local files, and the in-tree engine
# — and the six below are ports that refuse construction while naming what
# they still need.
#
# The flag means "an adapter exists and I have wired it", not "I would like
# this service". Turning one on beforehand produces a healthy, empty, billable
# instance and an architecture diagram that overstates the platform. The
# `data` module's `enabled_without_an_adapter` output reports exactly that
# mismatch at plan time.

variable "enable_bigquery" {
  description = "Research warehouse. Requires an adapter for StorageTarget::BigQuery."
  type        = bool
  default     = false
}

variable "enable_cloud_storage" {
  description = "Event-log archive and model artifacts. Requires an adapter for StorageTarget::CloudStorage."
  type        = bool
  default     = false
}

variable "enable_alloydb" {
  description = "Transactional records. Requires an adapter and a Postgres driver this build does not have."
  type        = bool
  default     = false
}

variable "enable_bigtable" {
  description = "Tick and order-book history. Requires an adapter for StorageTarget::Bigtable."
  type        = bool
  default     = false
}

variable "enable_memorystore" {
  description = "Hot cache. Requires an adapter for StorageTarget::Memorystore."
  type        = bool
  default     = false
}

variable "enable_spanner" {
  description = "Cross-region transactions. The last to enable, not the first — AlloyDB is cheaper everywhere a transaction stays in one region."
  type        = bool
  default     = false
}

variable "enable_vertex_ai" {
  description = "Managed training. The Vertex port in qip-training has no client, no credential and no egress path, so enabling this provisions somewhere to train without making this build able to submit a job."
  type        = bool
  default     = false
}

# --- Key protection level ---------------------------------------------------
#
# Blueprint §45.1 lists Cloud HSM beside Secret Manager and KMS. Google Cloud
# has no separate HSM resource: Cloud HSM *is* a KMS key whose version
# template declares `protection_level = "HSM"`. Declaring that row therefore
# means giving this configuration's keys a protection level somebody may
# choose, not adding a resource. A search for `google_cloud_hsm` will never
# match anything, in this tree or any other, because the provider has no such
# resource type — it is a question that cannot return yes, and §45.1's own
# evidence command asked it for a while.
#
# ADR 0069 declined to declare Cloud HSM on the grounds that "no custody key
# material, no signing key and no asymmetric key of any kind exists anywhere".
# That premise is not true, and was not true on the day it was written:
# `modules/binaryauthorization` has held an `ASYMMETRIC_SIGN` key since
# 2026-09-02, twelve days earlier, and ADR 0043 names it in terms — "the
# platform already meets an asymmetric-signature obligation, today". ADR 0069
# set its own reversal condition as "any asymmetric key material", to be
# checked by a grep for a caller rather than by a judgement about phase:
# `grep -rn 'purpose *= *"ASYMMETRIC_SIGN"' infrastructure/terraform
# --include=*.tf` prints that key. This is that condition firing, not the
# decision being reopened.
#
# Note the shape of that command, because the obvious version of it is broken
# in a way this repository has been bitten by before. A bare
# `grep -rln ASYMMETRIC_SIGN` over the same tree prints *two* files: the module
# and this one, because this paragraph names the string. A recount command
# that matches its own citation is a measurement instrument that reads itself,
# and it inflates by one the moment somebody quotes it. Matching the `purpose`
# assignment rather than the bare token keeps prose out of the count.
#
# `SOFTWARE` by default, and that default is the conservative one in the sense
# that matters here: it is the level all four keys already declared as
# literals, so a plan taken after this variable existed is identical to one
# taken before it. Nothing changes shape or cost until somebody sets it. An
# HSM key version bills at roughly ten times a software one, and three of the
# four keys rotate every ninety days, so each new version is a standing charge
# rather than a one-off.
#
# One value for the whole configuration, threaded to every key, because a
# posture that is HSM for the attestor and software for the evidence key reads
# to anybody asking as "the platform uses Cloud HSM" while being false of the
# key they meant. Making the mixed posture unrepresentable is worth more than
# a rule in a document saying not to build one.
#
# What this variable does not do, and it is the sharp edge: raising it on an
# environment that has already been applied does not upgrade a key.
# `version_template` is immutable on a crypto key, so Terraform plans to
# *replace* it, and all four carry `prevent_destroy = true` — the apply stops
# rather than proceeding. That is the safe failure and it is still a wedged
# apply, and the unsafe version of it would make every object under the
# evidence key unreadable while leaving the objects in place. Choose the level
# before an environment's first apply. **Terraform cannot gate this**: a
# variable validation is handed the value and never the prior state, so this
# paragraph is documentation, and the harness at
# `terraform/tests/kms-protection.tftest.hcl` does not claim to prove it.
# Saying so here is the alternative to a check that would read as protection
# and could never fire.

variable "venue_adapter_type" {
  description = <<-EOT
    The venue adapter this environment declares: "simulated", the in-process
    matching engine (CICD-083, ADR 0003), and nothing else.

    The execution node's startup template already pins QIP_VENUE_FEED to the
    simulated feed and the binary refuses any other value; this variable makes
    that explicit in tfvars. It admits no other value on purpose: the platform
    is paper trading in every environment, and a variable that accepted a real
    venue's name would be a fourth place a live path could be spelled.
  EOT

  type    = string
  default = "simulated"

  validation {
    condition     = var.venue_adapter_type == "simulated"
    error_message = "The venue adapter type is \"simulated\" in every environment (ADR 0003): the platform is paper trading only and has no real-venue adapter."
  }
}

variable "kms_protection_level" {
  description = "Protection level for every KMS key in this configuration: SOFTWARE or HSM. One value for all four keys, so a mixed posture cannot be expressed."
  type        = string
  default     = "SOFTWARE"

  validation {
    # Cloud KMS also accepts EXTERNAL and EXTERNAL_VPC, and both are refused
    # here rather than passed through. Each needs a `google_kms_ekm_connection`
    # and a key management partner outside Google, and this configuration
    # declares neither. An environment setting one would fail deep inside the
    # provider, naming a key URI nobody configured rather than the connection
    # nobody made. A value this configuration cannot honour is refused at the
    # point where the reason is still legible.
    condition     = contains(["SOFTWARE", "HSM"], var.kms_protection_level)
    error_message = "kms_protection_level must be exactly \"SOFTWARE\" or \"HSM\". Cloud KMS is case-sensitive, so \"hsm\" is not \"HSM\". EXTERNAL and EXTERNAL_VPC are refused deliberately: each needs a google_kms_ekm_connection this configuration does not declare."
  }
}

# --- Private connectivity ---------------------------------------------------
#
# Both default false, for a reason one step beyond the managed data services
# above. A database enabled early is a bill and an attack surface. An
# interconnect attachment enabled early is those, plus a private path that
# appears in the project and in every diagram and does not exist: a VLAN
# attachment carries nothing until a partner has provisioned a circuit against
# its pairing key, and Terraform cannot order a cross-connect.
#
# See modules/connectivity/NOT-ORDERED.md for the four things a deployment
# must arrange first, and environments/prod/terraform.tfvars for why three cells
# need them.

variable "enable_partner_interconnect" {
  description = "Cloud Router and VLAN attachments for Partner Interconnect. Requires a partner, a circuit and a pairing key handed over — none of which Terraform can create."
  type        = bool
  default     = false
}

variable "partner_interconnects" {
  description = <<-EOT
    The VLAN attachments to create, keyed by a short name.

    Empty by default. Two entries per site, in different edge availability
    domains, or the redundant pair is one circuit twice — a single metro
    maintenance window takes both.
  EOT

  type = map(object({
    region                   = string
    edge_availability_domain = string
    admin_enabled            = optional(bool, false)
    description              = optional(string, "")
  }))

  default = {}
}

variable "project_key_policies_enabled" {
  description = <<-EOT
    Whether this root sets iam.disableServiceAccountKeyCreation and
    iam.disableServiceAccountKeyUpload on the project itself.

    False only where a parent already enforces both: under ADR 0118 the
    platform folder `infrastructure/foundation` creates sets the same two
    constraints, every project in it inherits them, and the project-level
    copies would need the deploying identity to hold Organization Policy
    Administrator — an organisation-wide right — to restate a refusal that
    is already in force. That is what stopped the first apply into
    algorik-qip-dev (2026-10-11): `orgpolicy.policies.create` denied to
    claude-builder. True everywhere else, so a project outside the folder
    keeps its own copy.
  EOT
  type        = bool
  default     = true
}

variable "cloud_router_asn" {
  description = "The VPC side's BGP ASN. Private, and not the one the colocated equipment uses: two ends claiming one ASN never establish a session."
  type        = number
  default     = 64514
}

variable "enable_private_service_connect" {
  description = "An internal endpoint answering for Google APIs, so the far end of an interconnect reaches them without a route to the internet. Needs DNS on the far end, which is not a resource here."
  type        = bool
  default     = false
}

variable "private_service_connect_address" {
  description = "The endpoint's internal address. No default: it must overlap neither this VPC's subnets nor the far end's ranges, and only the deployment knows both."
  type        = string
  default     = ""
}

variable "private_service_connect_target" {
  description = "Which bundle the endpoint reaches: vpc-sc (restricted, the set a VPC Service Controls perimeter can protect) or all-apis."
  type        = string
  default     = "vpc-sc"
}

# --- API enablement ---------------------------------------------------------

variable "disable_services_on_destroy" {
  description = <<-EOT
    Whether `terraform destroy` turns the project's Google APIs back off.

    **False**, and the asymmetry here is total rather than a judgement.

    Disabling a Google API is not a permissions change. Disabling
    `compute.googleapis.com` deletes every Compute resource in the project —
    instances, disks, networks, firewall rules — whether or not this
    configuration created them. The plan gives no hint: it shows one API being
    disabled, not the resources that go with it. In a project holding anything
    besides this platform, a destroy aimed here becomes somebody else's outage.

    Leaving an API enabled after a destroy costs nothing. Google does not bill
    for an enabled API with nothing under it, and the next apply adopts it.

    Set it true only where the project exists for one change and is deleted
    whole afterwards, so the destroy is the project going away and there is
    nothing else in it to damage.
  EOT
  type        = bool
  default     = false
}

# --- Security Command Center ------------------------------------------------

variable "enable_security_command_center" {
  description = <<-EOT
    Whether to create this project's Security Command Center resources: two
    custom Security Health Analytics detectors, and any mute configurations
    declared below.

    **Off**, and not because the resources cost anything — they are free, and
    the detectors are ones this platform would genuinely benefit from. They
    watch for a cluster whose Binary Authorization enforcement has been turned
    off and one whose control plane has been made public: two properties the
    acceptance suite refuses in the repository and nothing watches in the
    project, where they are each a single field in a console.

    It is off because everything here only evaluates if Security Command Center
    is **activated at the organisation this project belongs to**, at Premium or
    Enterprise. That is not a project-level act, this configuration has no
    organisation id by design, and nothing here can check it. Turning it on
    inside an organisation that has not activated SCC creates two detectors that
    are accepted, stored, never run, and read in the console as a project being
    watched.

    That failure is worse than the gap it replaces. An absent control is visibly
    absent; a control that never fires looks like a clean result.

    modules/scc/ORGANISATION-SCOPED.md lists what must be true first and what
    stays out of reach afterwards — including why there is deliberately no
    notification config or BigQuery export here.
  EOT
  type        = bool
  default     = false
}

variable "scc_muted_findings" {
  description = <<-EOT
    Security Command Center findings this deployment has decided not to act on,
    keyed by mute config id.

    Empty, and it should stay small. Each entry stops a class of finding being
    shown to anybody, so the `description` is the load-bearing field: it is the
    only record of who decided and why, and what a reviewer reads when the muted
    thing turns out to have mattered. The module refuses an entry whose
    description is shorter than twenty characters.

    They live here rather than in a console because a mute clicked in a console
    has no author, no date and no argument attached, and a year later is
    indistinguishable from a finding nobody ever saw.
  EOT

  type = map(object({
    filter      = string
    description = string
    type        = optional(string, "DYNAMIC")
  }))

  default = {}
}

# --- Backups ----------------------------------------------------------------
#
# There is no `enable_backup` here, deliberately.
# `docs/operations/disaster-recovery.md` recorded the absence of a snapshot
# schedule on the edge cell journals as a gap the platform has; a flag whose
# default is off would leave that gap exactly where it was and add a line to the
# configuration implying otherwise. `backup_paused` is the honest form of "not
# right now": it keeps the plan, the key and the retention and suspends the
# schedule.

variable "snapshot_start_time" {
  description = <<-EOT
    When the disk-level journal snapshot schedule runs, as `HH:MM` in UTC.

    Offset from `backup_schedule`: two snapshot mechanisms reading the same
    disks in the same minute is avoidable I/O on a volume a cell is actively
    journalling to, and neither is urgent enough to contend for it.
  EOT
  type        = string
  default     = "05:00"
}

variable "snapshot_retain_days" {
  description = <<-EOT
    How long a journal disk snapshot is kept. Ninety days, longer than the GKE
    backup plan's retention and deliberately so.

    These are the copies that keep covering a journal after its claim has been
    deleted — a cell taken out of service, whose disk is `Released` and whose
    decision record somebody may still be asked about. That question is a
    compliance one rather than an operational one, so the window is months
    rather than weeks. Snapshots are incremental, so this costs far less than
    the number suggests for a volume that appends.
  EOT
  type        = number
  default     = 90
}

variable "billing_budget_enabled" {
  description = "Create the monthly spend budget (observability module). False by default; needs billing_account_id, passed outside committed tfvars. A budget alerts; it does not cap spend."
  type        = bool
  default     = false
}

variable "billing_account_id" {
  description = "Billing account for the budget. Required only when billing_budget_enabled."
  type        = string
  default     = null
}

variable "billing_budget_monthly_usd" {
  description = "Monthly budget in whole USD; 750 is 25 USD/day."
  type        = number
  default     = 750
}

variable "workload_metrics_exist" {
  description = <<-EOT
    Whether this project has ever ingested the platform's own Prometheus
    metrics. False until something is proven to have scraped a process; every
    workload alert policy in `modules/observability` exists only when it is
    true, because Cloud Monitoring refuses a policy naming a metric it has
    never seen. Flip it in the tfvars once there is evidence of an ingested
    descriptor — not once a deployment merely exists — and re-apply.

    This paragraph said "the four workload alert policies" for long enough
    that a reader could believe four was the number. It is not, and the count
    moves as policies are added, so recount rather than trusting a number
    written here:

      grep -c '^resource "google_monitoring_alert_policy"' modules/observability/main.tf
      grep -c 'count *=.*workload_metrics_exist'           modules/observability/main.tf

    Both answered 9 on 2026-09-06. The second must equal the first: a policy
    that escaped the gate is one that will fail the apply, and an operator
    reading a stale count in this file is how the two drifted apart before.
  EOT
  type        = bool
  default     = false
}

variable "metrics_collector_image_digest" {
  description = <<-EOT
    The digest of the managed-Prometheus collector the catalogue's scraped
    workloads run as a sidecar, as `sha256:<64 hex>`, or null for none.

    Google's `cloud-run-gmp-sidecar` is the Cloud Run form of the
    `PodMonitoring` that left with the cluster (ADR 0024). Binary
    Authorization admits only what the platform's attestor signed, so the
    image is adopted the way the Envoy proxy was: a reviewed line in
    `infrastructure/egress/vendored-images.txt`, mirrored and attested by
    `vendor.yml`, and its digest recorded here. `catalogue.tf` composes the
    value with the registry prefix, so the upstream repository cannot be
    named and an unmirrored image cannot reach a plan.

    Null by default, and null is the closed state: no sidecar on any
    workload, and every service's `metrics_collected` output is false.
    Setting this declares a collector; it does not make
    `workload_metrics_exist` true, which stays a separate fact flipped on
    evidence a descriptor was ingested. modules/observability/NOT-SCRAPED.md
    is the record of which of the two holds.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.metrics_collector_image_digest == null || can(regex("^sha256:[a-f0-9]{64}$", var.metrics_collector_image_digest))
    error_message = "The metrics collector digest is `sha256:<64 hex>` or null. A tag is a name someone can move after the attestation was signed."
  }
}

variable "vendored_openobserve_image_digest" {
  description = <<-EOT
    The digest of OpenObserve — the platform's metrics, logs and traces
    backend (ADR 0028) — as `sha256:<64 hex>`, or null to deploy nothing.

    The same adoption shape `metrics_collector_image_digest` uses, for the
    same reason: Binary Authorization admits only what the platform's own
    attestor signed, so a third-party image is adopted by mirroring it —
    a reviewed line in `infrastructure/egress/vendored-images.txt`, copied
    and attested by `vendor.yml` — rather than by exempting its upstream
    repository from the policy. `catalogue.tf` composes the value with the
    registry prefix and passes it to `modules/cloudrun` as
    `vendored_image_digest` on the one workload whose `source` is
    `"vendored"`, so the upstream repository cannot be named here and an
    unmirrored image cannot reach a plan.

    Null by default and null is the closed state: no OpenObserve identity or
    grant in any environment until an operator has reviewed the mirrored
    digest for that environment and named it here. The service itself is
    the `RunService` manifest at infrastructure/gitops/envs/<env>/openobserve.yaml
    (ADR 0036), which must name this same digest; the parity test refuses
    the two disagreeing, and a manifest applied where this is null names an
    identity that does not exist.
  EOT

  type    = string
  default = null

  validation {
    condition     = var.vendored_openobserve_image_digest == null || can(regex("^sha256:[a-f0-9]{64}$", var.vendored_openobserve_image_digest))
    error_message = "The OpenObserve digest is `sha256:<64 hex>` or null. A tag is a name someone can move after the attestation was signed."
  }
}

variable "enable_identity_platform" {
  description = "Run Google Cloud Identity Platform for customer sign-in in this environment. Customer identity only — the admin surface uses IAP and workforce identity, a separate trust model on purpose."
  type        = bool
  default     = false
}

variable "identity_authorized_domains" {
  description = "Domains customer authentication may redirect back to. Populated with real deployment outputs (Cloud Run hostnames) and, at migration, the algorik.ai domains. Never a wildcard."
  type        = list(string)
  default     = ["localhost"]
}

variable "identity_mfa_state" {
  description = "Customer MFA posture. MANDATORY only (W4.6): OFF and ENABLED (optional) are refused at plan, here and in modules/identity. Applying it where the posture was ENABLED locks out every account not yet enrolled."
  type        = string
  default     = "MANDATORY"
  nullable    = false

  validation {
    condition     = var.identity_mfa_state == "MANDATORY"
    error_message = "identity_mfa_state must be MANDATORY. Optional MFA leaves an account protected by a password alone; lowering it is an edit to modules/identity, reviewed, not a tfvars value."
  }
}

variable "console_egress_cidr" {
  description = "CIDR of the subnet Cloud Run attaches the console to for direct VPC egress. Null means the console has no route to the platform and says so on every page, which is the state this variable exists to end."
  type        = string
  default     = null
}

variable "image_bake_subnet_cidr" {
  description = <<-EOT
    CIDR of the subnet the throwaway machine `.github/workflows/image.yml`
    bakes the execution node's boot image on. Null means this environment
    bakes no image, and `modules/image-bake` creates nothing at all — no
    bucket, no identity, no subnet.

    Null everywhere by default and on purpose. Three of the four environments
    will never bake an image: ADR 0035 authorises one node, in dev. A default
    range would create a subnet, a bucket and a service account in all four
    because a variable had a value, which is the shape `console_egress_cidr`
    already refuses.

    Setting it is what unblocks the boot image ADR 0035 needs and ADR 0024
    records as remaining work. The bake's own preflight refuses with this
    variable's name and the file to edit rather than failing on a bucket that
    is not there.
  EOT

  type    = string
  default = null
}

# --- The public edge (blueprint §40.5, §40.14) --------------------------------

variable "public_edge" {
  description = <<-EOT
    The customer-facing edge: Cloud Armor, the global HTTPS load balancer and
    Cloud CDN, and the hostnames they answer on.

    No hostnames by default, and no hostnames means `modules/public-edge`
    creates nothing at all — no address, no certificate, no forwarding rule,
    no policy and no bucket. Every environment leaves it that way, because no
    customer surface is deployed anywhere: an edge created because a variable
    had a default is a public address on the internet that nobody decided to
    open, and it would be reachable before anything was behind it.

    An object rather than four loose variables so that the decision is one
    thing a reviewer reads in one place. Its default is the off state rather
    than `null`, deliberately: a null here would make every reference to it a
    guarded dereference, and this repository has already shipped one guard
    that Terraform evaluated through anyway — see the note on
    `console_egress_cidr` in `modules/network/variables.tf`.

      * `hostnames` is the switch and the certificate's domain list. Google
        will not issue until each name resolves to the address the module
        allocates, so a name here is a commitment to a DNS record.
      * `application_backend` names the one Cloud Run service the edge may
        proxy to and the trust zone the catalogue places it in. The module
        refuses, at plan time, any zone but the two §46.1 marks
        client-reachable. Omit it for an edge that serves only the static
        shell.
      * `rate_limit_requests_per_minute` is §40.14's rate limit, per client
        address.
      * `permitted_regions` is §40.14's geographic policy, as ISO 3166-1
        alpha-2 codes. Empty means geography is not a control here, which is
        an honester state than an allowlist somebody guessed.
  EOT

  type = object({
    hostnames = optional(list(string), [])
    application_backend = optional(object({
      service_name = string
      trust_zone   = string
    }))
    rate_limit_requests_per_minute = optional(number, 600)
    permitted_regions              = optional(list(string), [])
  })

  default = {}

  validation {
    # The one rule this root holds rather than the module: an edge with a
    # backend and no hostnames is a backend service, a network endpoint group
    # and a security policy that no listener reaches. The module would create
    # none of them and the declaration would read, in the tfvars, as an API
    # that had been published.
    condition     = var.public_edge.application_backend == null || length(var.public_edge.hostnames) > 0
    error_message = "public_edge names an application backend and no hostnames. Nothing would be created and the tfvars would read as though the API were published. Declare the hostnames the edge answers on, or remove the backend."
  }
}

# --- the GitOps control plane's front door ------------------------------------

variable "gitops_gateway_enabled" {
  type        = bool
  description = <<-EOT
    Whether the GitOps control plane gets a public front door: a global
    external Application Load Balancer, a Google-managed certificate, and
    Identity-Aware Proxy deciding who may pass.

    False by default, and the default is the argument. ADR 0036 built this
    cluster with a private endpoint and no public address; turning this on is
    a deliberate widening of that, environment by environment, and an
    environment that never sets it keeps exactly the posture the ADR
    described. Nothing about enabling it opens the API server — the nodes and
    the endpoint stay private, and what becomes reachable is two controller
    UIs, behind an identity check Google performs before the request enters
    the VPC.
  EOT
  default     = false
}

variable "gitops_argocd_hostname" {
  type        = string
  description = <<-EOT
    The public name Argo CD answers on, or the empty string — which is what
    every environment carries and is a posture rather than a gap.

    **Empty means the Connect gateway, not "unreachable".** Argo CD and Kargo
    run in the cluster, so neither has a Google-issued hostname the way a
    Cloud Run service does, and a Google-managed certificate needs a domain
    somebody owns and delegates. There is no third option that Google
    provides: a GKE Gateway is reachable at an IP address, and Google issues
    no DNS name for one. So the documented way to reach these two is the way
    the cluster was already designed to be reached — `gcloud container fleet
    memberships get-credentials` through the fleet's Connect gateway, then
    `kubectl port-forward`, which is what `infra.yml` itself uses because the
    endpoint is private. `infrastructure/gitops/README.md` has the commands.

    That path publishes nothing at all, which for a controller that can
    reconcile arbitrary manifests into the cluster is the better answer and
    not merely the cheaper one.

    Only read when `gitops_gateway_enabled`, and the root refuses the
    combination of that flag with an empty name rather than letting the module
    fail on a hostname regex that says nothing about what went wrong.
  EOT
  default     = ""

  validation {
    # The empty string is admitted as the closed state and nothing else is.
    # The same expression `modules/gitops-gateway` validates with, here as
    # well as there because this is the value a person types into a tfvars: a
    # name with a scheme, a port or a path reaches a certificate's SAN list
    # and an OAuth redirect, and Google's refusal arrives at apply, after the
    # address has been reserved.
    condition     = var.gitops_argocd_hostname == "" || can(regex("^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$", var.gitops_argocd_hostname))
    error_message = "gitops_argocd_hostname must be a dotted lowercase DNS name with no scheme, port or path — argocd.algorik.ai — or the empty string, which means Argo CD is reached through the Connect gateway and no front door is published."
  }
}

variable "gitops_kargo_hostname" {
  type        = string
  description = "The public name Kargo answers on, or the empty string. Same contract as gitops_argocd_hostname, including what empty means: the Connect gateway and a port-forward, which is how a private cluster's controller is reached and how `infra.yml` already reaches this one."
  default     = ""

  validation {
    condition     = var.gitops_kargo_hostname == "" || can(regex("^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$", var.gitops_kargo_hostname))
    error_message = "gitops_kargo_hostname must be a dotted lowercase DNS name with no scheme, port or path — kargo.algorik.ai — or the empty string, which means Kargo is reached through the Connect gateway and no front door is published."
  }
}

variable "gitops_portal_hostname" {
  type        = string
  description = <<-EOT
    A **custom** name for the portal, or the empty string — and since ADR 0095
    the empty string is the ordinary case rather than the closed one.

    **Empty does not mean no console door. It means the console's door is the
    one Google issued.** Cloud Run enforces IAP on the service across every
    ingress path, including its own `run.app` URL, so an empty value here
    selects `module.portal_iap_run`: the portal is reachable at
    `https://qip-<env>-portal-<project-number>-<region>.run.app` behind IAP,
    on a Google-managed certificate, with no address reserved, no certificate
    ordered, no Cloud Armor policy, no zone and nothing for anybody to type
    into a registrar. `terraform output console_front_door` prints the URL.

    Setting it selects `module.portal_edge` instead — a global load balancer,
    a reserved address, a managed certificate and an A record somebody creates
    by hand. **Never both**, and that is Google's rule rather than this
    repository's: "You cannot configure IAP on both the load balancer and the
    Cloud Run service." The two modules' `count` expressions are exact
    negations for that reason.

    Two further facts before setting it. The managed certificate stays in
    PROVISIONING until the name resolves, so the door serves nothing until the
    DNS exists. And `infra.yml` run 71 failed applying that door's Cloud Armor
    policy with `Quota 'SECURITY_POLICY_RULES' exceeded. Limit: 0.0 globally`
    — the project has no Cloud Armor allowance at all, and raising it is a
    quota request that may not be granted.

    Who may pass IAP is **not** set here either way. On the `run.app` door it
    is `modules/iap-run`'s per-service list, empty in every environment and
    granted out of band; on the load-balancer door it is the project-level
    grant `gitops_iap_members` describes, which ADR 0094 decision 3 argues had
    to be project-level because a Gateway's backend service has no Terraform
    address.
  EOT
  default     = ""

  validation {
    # The same expression `modules/iap-edge` and `modules/gitops-gateway`
    # validate a hostname with, and here as well as there because this is the
    # value a person types into a tfvars: a name with a scheme, a port or a
    # path reaches a certificate's SAN list, and Google's refusal arrives at
    # apply, after the address has been reserved. The empty string is admitted
    # as the closed state and nothing else is.
    condition     = var.gitops_portal_hostname == "" || can(regex("^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$", var.gitops_portal_hostname))
    error_message = "gitops_portal_hostname must be a dotted lowercase DNS name with no scheme, port or path — portal.algorik.ai — or the empty string, which is not 'no front door' but the Google-issued run.app URL behind Cloud Run's own IAP (ADR 0095)."
  }
}

variable "gitops_iap_members" {
  type        = list(string)
  description = <<-EOT
    Exactly who may pass IAP and reach Argo CD or Kargo, as IAM members.

    The module refuses `allUsers` and `allAuthenticatedUsers`. This is the
    entire access list for a controller that can reconcile arbitrary
    manifests into the cluster, so it is written out per environment and
    never defaulted to something convenient.
  EOT
  default     = []

  # Workforce access is a Cloud Identity user or group, and nothing else
  # (R12-SEC-10002). `domain:` admits every account a domain will ever mint,
  # `serviceAccount:` is a workload rather than a person, and a bare address
  # is a member IAM would read as whatever it guessed. The prefix is checked
  # rather than the account because the account is a managed identity this
  # repository never carries.
  validation {
    condition = alltrue([
      for member in var.gitops_iap_members :
      can(regex("^(user|group):[^@:[:space:]]+@[^@:[:space:]]+$", member))
    ])
    error_message = "gitops_iap_members admits only Cloud Identity principals written user:<address> or group:<address>; a domain:, serviceAccount:, allUsers or bare address is refused at the root, before the module is reached."
  }
}

# --- The domain ---------------------------------------------------------------

variable "dns_zone_domain" {
  type        = string
  description = <<-EOT
    The domain this environment is authoritative for, without a trailing dot —
    `algorik.ai` — or the empty string, which means this environment creates no
    zone at all.

    **Exactly one environment may set this, and today that is dev.** A domain
    has one authoritative zone; two environments creating one each would both
    apply cleanly and then serve two different sets of records from two
    different sets of nameservers, with only whichever set the registrar names
    being the one anybody sees. The other would be a state file full of records
    nobody resolves.

    No plan can catch that, because each environment has its own state and none
    can see another's. So the guard is the empty default plus the `count` on
    `module.dns_zone`, which makes a silent second zone impossible to create by
    accident, and `a_single_environment_owns_the_dns_zone_for_the_domain` in
    the infrastructure acceptance suite, which reads all four tfvars and fails
    on a second declaration. A second zone has to be committed to exist, and
    that is where it is caught.

    Setting this creates the zone. It does **not** change what the domain
    resolves to: the registrar still names its own nameservers until somebody
    replaces them with `terraform output dns_zone`'s four. That is the one
    manual step in this domain's life and it is taken once.
  EOT
  default     = ""

  validation {
    # The same family of expression the three hostname variables use, and for
    # a sharper reason: this value is concatenated with a trailing dot to make
    # the zone's `dns_name`, and it is the suffix every record is checked
    # against. A trailing dot supplied here produces `algorik.ai..`, which
    # Cloud DNS accepts as a zone name and which nothing on the internet will
    # ever be delegated to — an apply that reports success and cannot work.
    condition     = var.dns_zone_domain == "" || can(regex("^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$", var.dns_zone_domain))
    error_message = "dns_zone_domain must be a dotted lowercase DNS name with no scheme, port, path, wildcard or trailing dot — algorik.ai — or the empty string for an environment that owns no domain. The trailing dot is added by the module."
  }
}

variable "dns_record_ttl_seconds" {
  type        = number
  description = <<-EOT
    How long a resolver may cache an A record in this zone, in seconds.

    **Five minutes, and it is a choice rather than a carried-over default.**
    A TTL is a promise about how long a mistake lasts. These names have never
    resolved, so the first thing that happens to each of them is somebody
    getting it wrong; five minutes means a correction is visible over a coffee
    rather than the next day. It also bounds the wait on the only feedback
    there is — a Google-managed certificate leaves PROVISIONING once the name
    resolves to the load balancer, and a stale record cached for a day is a
    certificate that does not issue for a day, with no way to tell whether the
    fix took.

    What a low TTL costs is query volume, and the volume here is three
    operator-facing names. That is not a reason.

    Raise it once the addresses have been stable for a while and the names
    matter to something other than three people typing them.
  EOT
  default     = 300

  validation {
    # The module refuses the same window, and this refuses it at the value a
    # person actually types. Under a minute most resolvers floor it and the
    # number stops describing what happens; over a day a wrong record is wrong
    # for a day.
    condition     = var.dns_record_ttl_seconds >= 60 && var.dns_record_ttl_seconds <= 86400
    error_message = "dns_record_ttl_seconds must be between 60 and 86400. Under a minute most resolvers floor it, so the number describes nothing; over a day a wrong record — and a certificate waiting on it — stays wrong for a day."
  }
}

variable "event_fabric_broker" {
  description = <<-EOT
    The event-fabric broker, `qip-fabricd` (ADR 0100), or null for none.

    Null in every environment: no boot image carrying the broker has been
    baked, and the module refuses anything but a self-link to one image.
    When set, `fabric.tf` creates the broker's identity, a private DNS zone
    on the Fabric network for its SRV record (FABRIC-087), and one machine
    on `internal_address` in the `control-fabric` trust zone with its own
    journal disk. One address: the first build is RF1 (ADR 0100 §3).
  EOT

  type = object({
    zone             = string
    boot_image       = string
    internal_address = string
    dns_domain       = string
    machine_type     = optional(string, "c4-standard-4")
    # FABRIC-008/084: the zone of each address in additional_addresses, in
    # order; the first broker takes `zone`. The module refuses two brokers in
    # one zone, so three addresses need three distinct zones.
    additional_zones     = optional(list(string), [])
    journal_disk_size_gb = optional(number, 100)
    # The journal disk's provisioned performance (FABRIC-8097). The
    # defaults are Hyperdisk Balanced's floor, which the module also
    # defaults to, so an environment that names neither gets the disk it
    # got before these existed; the module refuses values outside the range.
    journal_provisioned_iops             = optional(number, 3000)
    journal_provisioned_throughput_mibps = optional(number, 140)
    # ADR 0111: up to two more instances in the region, which the module
    # admits only beside `managed_log` — the Spanner lease that makes three
    # machines one leader and its followers rather than three writers.
    additional_addresses = optional(list(string), [])
    managed_log = optional(object({
      spanner_database = string
      lease_ttl_ms     = optional(number, 10000)
    }))
  })
  default = null

  validation {
    condition     = var.event_fabric_broker == null || can(regex("^[a-z0-9-]+(\\.[a-z0-9-]+)*\\.internal$", var.event_fabric_broker.dns_domain))
    error_message = "event_fabric_broker.dns_domain is a private name ending in `.internal`, such as fabric.qip-dev.internal. A public domain here would publish an internal address."
  }
}

variable "ledgerd" {
  description = <<-EOT
    The ledger writer, `qip-ledgerd` (ADR 0100 §2), or null for none.

    Null in every environment: no boot image carrying the ledger has been
    baked. When set, `modules/ledgerd` creates its identity, its archive
    disk, a stable internal address and one machine in the `ledger` trust
    zone. `account_id` is an internal book name, never a venue or bank
    account number; the module refuses anything else.
  EOT

  type = object({
    zone                  = string
    boot_image            = string
    internal_address      = string
    account_id            = string
    machine_type          = optional(string, "e2-standard-2")
    archive_disk_size_gb  = optional(number, 50)
    fabric_consumer_group = optional(string, "qip-ledgerd")
  })
  default = null
}

# --- §15's security services (W4.6), every one off by default ----------------

variable "pam_entitlements" {
  description = <<-EOT
    Privileged Access Manager entitlements (SEC-9123), keyed by a short name.
    Each grants `roles` on this project for at most `max_request_duration`,
    to one of `requesters`, after one of `approvers` approves with a
    justification. Empty everywhere: no entitlement, no standing grant
    either — the operator roles this platform has are the pipeline's.

    An entitlement is a person's, approved by a person, for a predefined
    role that cannot reach a secret or act as another identity: no
    `serviceAccount:` on either side, no `roles/secretmanager.*`, no
    impersonation or IAM-administration role, no custom role (R12-GCP-8114 —
    the venue credential is readable by the execution node and nothing else).
  EOT

  type = map(object({
    roles                = set(string)
    requesters           = set(string)
    approvers            = set(string)
    max_request_duration = optional(string, "3600s")
  }))
  default  = {}
  nullable = false

  validation {
    condition     = alltrue([for name, _ in var.pam_entitlements : can(regex("^[a-z][a-z0-9-]{0,40}$", name))])
    error_message = "An entitlement's key is lowercase letters, digits and '-', at most 41 characters (it becomes part of the entitlement id)."
  }

  validation {
    condition     = alltrue([for e in values(var.pam_entitlements) : length(e.approvers) > 0 && length(e.requesters) > 0 && length(e.roles) > 0])
    error_message = "Every entitlement names at least one role, one requester and one approver. An entitlement nobody approves is a standing grant that takes an extra click."
  }

  validation {
    condition     = alltrue([for e in values(var.pam_entitlements) : length(setintersection(e.requesters, e.approvers)) == 0])
    error_message = "A principal may not both request and approve one entitlement; that is self-approval."
  }

  validation {
    condition = alltrue([
      for e in values(var.pam_entitlements) :
      can(regex("^[0-9]+s$", e.max_request_duration)) && try(tonumber(trimsuffix(e.max_request_duration, "s")) <= 28800, false) && try(tonumber(trimsuffix(e.max_request_duration, "s")) >= 300, false)
    ])
    error_message = "max_request_duration is whole seconds such as \"3600s\", between 300s and 28800s (eight hours). Longer is a standing grant by another name."
  }

  validation {
    condition     = alltrue([for e in values(var.pam_entitlements) : length(setintersection(e.roles, ["roles/owner", "roles/editor", "roles/viewer"])) == 0])
    error_message = "A basic role (owner, editor, viewer) is refused: an elevation names the one role the task needs."
  }

  # People only, on both sides (R12-GCP-8114). This admitted `serviceAccount:`
  # until 2026-10-24, so a Cloud Run workload's own account could be made a
  # requester of any non-basic role — `roles/secretmanager.secretAccessor` at
  # project scope among them, which reads the venue credential — behind one
  # approval click, and no grant scanner saw it because an entitlement is not
  # a binding until somebody asks. An approver that is an account is an
  # approval a process gives. The allow-list is the refusal: `serviceAccount:`,
  # `domain:`, `principal://`, `principalSet://`, `deleted:` and the two
  # public members all fail it, so there is no second rule to keep in step.
  validation {
    condition = alltrue(flatten([
      for e in values(var.pam_entitlements) : [
        for p in setunion(e.requesters, e.approvers) :
        can(regex("^(user|group):[^,\\s]+@[^,\\s]+$", p))
      ]
    ]))
    error_message = "Requesters and approvers are people, written user: or group:. A serviceAccount: is refused on either side: a workload that needs a role is granted that role in its own module, where the identity and workload-identity suites read it, never handed an elevation a person approves on its behalf. allUsers, allAuthenticatedUsers, domain: and principal sets are refused too."
  }

  # Predefined roles only. A custom role (`projects/<p>/roles/<id>` or
  # `organizations/<o>/roles/<id>`) carries whatever permissions were last
  # written into it, which no rule here can read at plan — one holding
  # `secretmanager.versions.access` under a harmless name would pass every
  # check below.
  validation {
    condition = alltrue(flatten([
      for e in values(var.pam_entitlements) : [
        for r in e.roles : can(regex("^roles/[A-Za-z0-9._]+$", r))
      ]
    ]))
    error_message = "An entitlement grants predefined roles only, written roles/<service>.<role>. A custom role's permissions cannot be judged at plan: name the predefined role the task needs, or grant the custom role in the module that defines it, where its permission list is reviewed."
  }

  # No Secret Manager role, by service prefix rather than by name: every
  # predefined role whose id begins `roles/secretmanager.` is refused, so one
  # Google adds later is refused too. The venue credential is read by the
  # execution node's own account, granted on that one secret (ADR 0024);
  # a project-scope Secret Manager role reads it, and every other secret.
  validation {
    condition = alltrue(flatten([
      for e in values(var.pam_entitlements) : [
        for r in e.roles : !startswith(lower(r), "roles/secretmanager.")
      ]
    ]))
    error_message = "A roles/secretmanager.* role is refused: at project scope it reads the venue credential and every other secret. A person needing one secret's value is granted on that secret in modules/secrets, reviewed; seeding a secret is infra.yml's step, not an elevation."
  }

  # Acting as another identity, or rewriting who holds what. Each of these is
  # every other role one call later — mint a token or a key as the execution
  # node, rebind the project, rewrite a custom role an account already holds,
  # repoint the pool the pipeline federates through, or open an entitlement
  # outside this file where none of these rules runs. Exact ids, compared
  # case-folded: `roles/iam.serviceAccountViewer` and
  # `roles/iam.workloadIdentityPoolViewer` share prefixes with two of them and
  # are admitted, which the harness proves.
  validation {
    condition = alltrue(flatten([
      for e in values(var.pam_entitlements) : [
        for r in e.roles : !contains([for refused in [
          "roles/iam.serviceAccountTokenCreator",
          "roles/iam.serviceAccountOpenIdTokenCreator",
          "roles/iam.serviceAccountUser",
          "roles/iam.serviceAccountAdmin",
          "roles/iam.serviceAccountKeyAdmin",
          "roles/iam.workloadIdentityUser",
          "roles/iam.workloadIdentityPoolAdmin",
          "roles/iam.securityAdmin",
          "roles/iam.roleAdmin",
          "roles/resourcemanager.projectIamAdmin",
          "roles/privilegedaccessmanager.admin",
        ] : lower(refused)], lower(r))
      ]
    ]))
    error_message = "An impersonation or IAM-administration role is refused (serviceAccountTokenCreator, serviceAccountOpenIdTokenCreator, serviceAccountUser, serviceAccountAdmin, serviceAccountKeyAdmin, workloadIdentityUser, workloadIdentityPoolAdmin, iam.securityAdmin, iam.roleAdmin, resourcemanager.projectIamAdmin, privilegedaccessmanager.admin): each reaches the venue credential by acting as the account that may read it. Name the service role the task needs; a change to who holds what is a reviewed change to the module that grants it."
  }
}

variable "certificate_authority" {
  description = <<-EOT
    A private Certificate Authority Service pool and root (SEC-9128, ADR 0112
    §2), or null for none. The pool issues leaf certificates only, for client
    and server auth, for `max_certificate_lifetime_hours` at most — hours, not
    months, and never more than 24. Who may request one is not an input: it is
    derived in security.tf from the identities of the three Compute Engine
    binaries that own their sockets (qip-fabricd, qip-ledgerd, qip-edge-node),
    each bound to the workload template and to a SAN naming itself. Null
    everywhere.
  EOT

  type = object({
    location                       = string
    organization                   = string
    max_certificate_lifetime_hours = optional(number, 24)
    # Retired: requesters are derived, never listed. Kept only so that a
    # tfvars still naming one is refused by name below rather than having the
    # field silently dropped by type conversion — which would read, in a
    # review, as a grant that exists.
    requesters = optional(set(string))
  })
  default = null

  validation {
    condition     = var.certificate_authority == null || can(regex("^[a-z]+-[a-z]+[0-9]+$", var.certificate_authority.location))
    error_message = "certificate_authority.location is a region such as us-east4."
  }

  validation {
    condition     = var.certificate_authority == null || try(length(var.certificate_authority.requesters) == 0, true)
    error_message = "certificate_authority.requesters is no longer an input. The requesters are exactly the service accounts of qip-fabricd, qip-ledgerd and each execution node, derived in security.tf and each conditioned on the workload template and its own SAN (ADR 0112 §2); a listed requester is an unconditioned grant that could request any name."
  }

  # ADR 0112 §2: "a short-lived certificate (hours, not months)". A stolen
  # workload key dies with its certificate, so the bound is the exposure.
  validation {
    condition = var.certificate_authority == null || try(
      var.certificate_authority.max_certificate_lifetime_hours >= 1
      && var.certificate_authority.max_certificate_lifetime_hours <= 24
      && floor(var.certificate_authority.max_certificate_lifetime_hours) == var.certificate_authority.max_certificate_lifetime_hours,
    false)
    error_message = "certificate_authority.max_certificate_lifetime_hours is a whole number of hours from 1 to 24. ADR 0112 §2 issues workload certificates for hours, not months: a key stolen from memory is usable for as long as its certificate lives."
  }
}

variable "vpc_service_controls" {
  description = <<-EOT
    A VPC Service Controls perimeter around this project (SEC-9129), or null
    for none. `access_policy` is the organisation's access policy number —
    organisation-scoped, so not created here. Enforced unless `enforced` is
    false (dry run). `ingress_identities` are the service accounts allowed
    in from outside (the pipeline's), by identity and nothing broader.
    Null everywhere: the configuration has no organisation.
  EOT

  type = object({
    access_policy = string
    enforced      = optional(bool, true)
    restricted_services = optional(set(string), [
      "aiplatform.googleapis.com",
      "bigquery.googleapis.com",
      "bigtable.googleapis.com",
      "secretmanager.googleapis.com",
      "spanner.googleapis.com",
      "storage.googleapis.com",
    ])
    ingress_identities = optional(set(string), [])
  })
  default = null

  validation {
    condition     = var.vpc_service_controls == null || can(regex("^[0-9]+$", var.vpc_service_controls.access_policy))
    error_message = "vpc_service_controls.access_policy is the access policy's number."
  }

  validation {
    condition     = var.vpc_service_controls == null || length(try(var.vpc_service_controls.restricted_services, [])) > 0
    error_message = "A perimeter that restricts no service protects nothing and reads as protection. Name the services, or leave vpc_service_controls null."
  }

  validation {
    condition = var.vpc_service_controls == null || alltrue([
      for identity in try(var.vpc_service_controls.ingress_identities, []) :
      can(regex("^serviceAccount:[a-z0-9-]+@[a-z0-9.-]+\\.iam\\.gserviceaccount\\.com$", identity))
    ])
    error_message = "Perimeter ingress is granted to service accounts by identity only. A user, group, domain or `*` would make the perimeter a door."
  }
}

variable "sensitive_data_protection" {
  description = <<-EOT
    Sensitive Data Protection discovery over BigQuery and Cloud Storage
    (SEC-9134), with an inspect template for `info_types` and a redaction
    template, or null for none. Null everywhere.
  EOT

  type = object({
    info_types = optional(set(string), [
      "CREDIT_CARD_NUMBER",
      "EMAIL_ADDRESS",
      "IBAN_CODE",
      "PERSON_NAME",
      "PHONE_NUMBER",
      "STREET_ADDRESS",
      "SWIFT_CODE",
    ])
  })
  default = null

  validation {
    condition     = var.sensitive_data_protection == null || length(try(var.sensitive_data_protection.info_types, [])) > 0
    error_message = "A discovery scan that looks for no info type finds nothing and reads as a clean lake. Name the info types, or leave sensitive_data_protection null."
  }
}

variable "registry_promotion_readers" {
  description = <<-EOT
    Service accounts in later environments that read this environment's image
    registry, as IAM members (`serviceAccount:…`). Meaningful only in the
    build environment (`dev`), whose registry every platform image is built
    into once and promoted from (R12 CICD-9112): each later environment's CI
    account scans and attests the digest here, and its Cloud Run service
    agent pulls it. `modules/registry` grants `artifactregistry.reader` and
    nothing that writes, and refuses anything but a service account.

    Empty everywhere today: no environment after dev is provisioned, and IAM
    refuses a grant to an account that does not exist.
  EOT
  type        = set(string)
  default     = []
  nullable    = false
}

# R12-RES-9177: the release artifact must survive the loss of the registry's
# region. On that loss the nodes keep the images they already pulled and a
# rollout pauses; what is gone is the one place the signed, attested digest
# lives, and with it every rollback. A value here declares a second DOCKER
# repository in another region (`modules/registry/secondary.tf`) that the
# build run copies each signed digest into and then reads back.
#
# It is a replica and nothing more. The primary stays the repository images
# are built into, signed in and promoted from; Binary Authorization attests a
# digest, and a copy that preserves the digest carries no new trust decision.
# It is storage in another region, not a second execution region, so ADR
# 0035's one execution region is untouched; it bills, so owner decision 5 of
# 2026-10-25 holds it and it is null in every environment until a region is
# named with the deploy.
#
# The same two refusals as the module's, made here so the plan names the
# root variable an operator set rather than a module input they never saw.
variable "secondary_region" {
  description = "The region of the secondary image repository each signed release digest is copied to, or null for none. Must differ from `region`."
  type        = string
  default     = null

  validation {
    condition     = var.secondary_region == null || can(regex("^[a-z]+-[a-z]+[0-9]$", var.secondary_region))
    error_message = "secondary_region is a Google Cloud region name such as us-west1, or null."
  }

  validation {
    # A "secondary" in the primary's own region shares its failure domain:
    # the region loss it exists for takes both. Refused rather than accepted
    # as a copy that protects against nothing.
    condition     = var.secondary_region != var.region
    error_message = "secondary_region equals region; a secondary repository in the primary's region is lost with it. Name another region, or leave it null."
  }
}

variable "desk_risk_tolerance" {
  description = <<-EOT
    The desk mandate's risk tolerance, a decimal fraction from 0 to 1, as a
    string (ADR 0405). Every maximum in the operator's limit set is in force
    at this fraction of its ceiling; every minimum stays where the operator
    put it. It can only narrow.

    Null by default, which sets no QIP_DESK_RISK_TOLERANCE on any workload:
    the binaries then run at a tolerance of one, the operator's limits exactly
    as written. The figure is a person's to give; none is committed here.
  EOT
  type        = string
  default     = null

  validation {
    # Refused at plan time as well as at start-up. The binary stops on a value
    # outside the range, so an environment applied with one would be a
    # platform that does not start; the plan is the cheaper place to learn it.
    condition = var.desk_risk_tolerance == null ? true : (
      can(tonumber(var.desk_risk_tolerance)) &&
      try(tonumber(var.desk_risk_tolerance) >= 0, false) &&
      try(tonumber(var.desk_risk_tolerance) <= 1, false)
    )
    error_message = "desk_risk_tolerance must be a decimal fraction from 0 to 1 written as a string, such as \"0.5\" (divide a percentage by 100), or null to run the operator's limits exactly as written."
  }
}

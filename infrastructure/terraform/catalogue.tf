# The Cloud Run catalogue: every warm binary the platform deploys, and where.
#
# One entry per workload, and one place. The Helm chart used to spread each
# workload across a Deployment, a Service, a ConfigMap, a SecretProviderClass
# and two NetworkPolicies, and every seam between those files was a place the
# two sides drifted — the acceptance suite's `manifest_wiring.rs` records
# three cases that shipped. Here a workload is one map entry: the binary it
# runs, the plane and trust zone it belongs to, whose traffic it carries, the
# variables it reads, and the secrets it mounts as files.
#
# Since ADR 0036 the entry is the source of truth for two artefacts rather
# than one. `modules/cloudrun` creates the workload's identity, its grants
# and the buckets its files are published to; the Cloud Run service itself
# is a Config Connector `RunService` manifest under
# `infrastructure/gitops/envs/<env>/`, reconciled by Argo CD on the
# control-plane cluster, and every value below that the module no longer
# consumes — the ingress posture, the invokers, the instance floor and
# ceiling, the CPU and memory, the health path, whether the proxy rides
# beside it — is what the acceptance suite's parity test holds the manifest
# to. An entry is edited here; a manifest that disagrees with it fails the
# build.
#
# Three binaries today, as ADR 0010 records. Roughly seventy is the blueprint's
# count for the finished catalogue; an entry is added here when the binary
# exists, and the acceptance suite refuses an entry naming one that does not.
#
# What is deliberately not here:
#
#   * `qip-edge-node`. It is the execution node, runs bare under systemd on a
#     C3, and is `modules/execution-node`. `modules/cloudrun` refuses the
#     `execution` plane by name for that reason.
#   * `QIP_MESH_CELLS` on the API. The in-tree mesh binds one listener per
#     cell on its own port, and a Cloud Run service exposes exactly one port.
#     Unset, `qip-api` builds no mesh and `/api/v1/mesh` answers
#     `available: false` — which is the honest state, because no execution
#     node exists to speak it. The blueprint's control fabric is Pub/Sub
#     (§46.1); wiring the centre-to-node path on this runtime is that work,
#     recorded in ADR 0024, and not a port that cannot be published.
#   * A job. The chart carried no CronJob or Job, so there is none to move.
#     The day there is, it is a `RunJob` manifest beside the services and an
#     identity from the same module.

# ADR 0405: QIP_DESK_RISK_TOLERANCE reaches the three roots that assemble a
# platform (qip-api, qip-fastbrain, qip-deepbrain) only when the environment
# states a tolerance. Null sets nothing, and an unset variable is a tolerance
# of one in the binary: the operator's limit set in force exactly as written.
# A value here can only narrow; the binary refuses anything outside [0, 1].
locals {
  desk_risk_tolerance_env = var.desk_risk_tolerance == null ? {} : {
    QIP_DESK_RISK_TOLERANCE = var.desk_risk_tolerance
  }
}

# Decision 33.342 (R12-CAPITAL-4086): qip-api's link to qip-ledgerd, only
# when `api_reads_ledger` (api-ledger-reads.tf) is on, which no environment
# sets: the ledger's URL, named by the host its certificate carries, the CA
# Service settings its certificate comes from, and the pool's certificates
# as a file. Off, nothing renders and qip-api's banner says NOT READ.
locals {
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

locals {
  # The listener every workload with a proxy reaches Google APIs through.
  # Read from the proxy module so the port is written once, in the bootstrap.
  gcp_endpoint = module.egress_proxy.endpoints["gcp"]

  # The deep brain's research-warehouse target (ADR 0240), or null. Only when
  # both storage switches are on: a load needs the dataset and the staging
  # bucket. The names are computed as `modules/data` computes them, because
  # reading its outputs would be a cycle (that module grants this workload's
  # service account on the dataset). Nothing probes them at start-up, so a
  # drift would fail the first upload or load rather than the start;
  # `infrastructure.rs` holds the two spellings equal.
  deepbrain_warehouse = var.enable_bigquery && var.enable_cloud_storage ? {
    project        = var.project_id
    dataset        = replace("qip-${var.environment}_research", "-", "_")
    staging_bucket = "qip-${var.environment}-segments-${var.region}"
    location       = var.region
  } : null

  # The deep brain's scout bucket (R12-DATA-8014, decision 33.101): the scout
  # job polls research connectors and writes immutable records there, and the
  # deep brain only reads that bucket (ADR 0144 d4). Decision 33.101 places the
  # job in test alone; the bucket name is the scout module's formula
  # (`docs/blueprint/lanes/b52-14-scout-terraform/scout/main.tf`, local.name).
  # The `enable_scout` switch lands with the scout module patch (33.94); until
  # then the environment that runs the job is the one this names.
  deepbrain_scout = var.environment == "test" ? {
    bucket = "qip-scout-${var.environment}-records-${var.region}"
  } : null

  # The instrument universe the three central roots assemble the desk from,
  # read at start-up from `QIP_UNIVERSE_PATH`. Configuration, not a secret,
  # and committed: it is read here with `file()` so the bytes a revision
  # mounts are the bytes in the reviewed commit, and `modules/cloudrun` names
  # the object by their hash, so the answer to "which universe did that
  # revision trade" is in the plan. Read once, here, and handed to every
  # entry that reads it; the roots' default for the variable is the path the
  # module writes, `/etc/qip/universe.json`, so a root run outside this
  # catalogue reads the same file at the same place.
  universe_catalogue = file("${path.module}/../../data/datasets/universe.json")

  # The committed files an environment may mount *beside* the universe, keyed
  # by the workload that reads them, and the one rule that governs them: a file
  # exists here only where a root variable names a path in this repository, and
  # a null variable renders no entry at all — so the process sees no variable
  # and takes the absent behaviour it documents, rather than opening a file
  # somebody left empty to make a mount work.
  #
  # Read with `file()` like the universe, for the same reason: the bytes a
  # revision mounts are the bytes in the reviewed commit, and `modules/cloudrun`
  # names the object by their hash, so a plan says which document a revision
  # was given.
  #
  # Declared out here rather than inside the entry because the entry's
  # `config_files` block is a parity contract: every `env_file_variable` in it
  # is one every `RunService` under `gitops/envs/<env>/` must carry, and these
  # are carried by none of them while every tfvars leaves their variables null.
  # The entry merges this map in, so what the module receives is still one map;
  # what a rendered manifest omits is exactly what that environment did not ask
  # for.
  #
  # This said "both variables" while there were two, and the capital-fabric
  # declaration made it three on 2026-09-08. The count is deliberately not
  # written down again: `grep -c env_file_variable` over this local answers it,
  # and a number in a comment is a number that goes stale without ever becoming
  # false enough for anybody to notice. What holds the contract is the
  # acceptance suite's parity test, not this paragraph.
  optional_config_files = {
    api = merge(
      # The venue registrations the API's registry ships with (ADR 0034,
      # ADR 0040). Unset, the shipped table records nobody and every source
      # that needs an account stays refused — the honest state of a deployment
      # where nobody has registered. Setting it is the last step of
      # docs/operations/registering-a-venue.md and not a substitute for the
      # steps before it.
      var.venue_registrations_file == null ? {} : {
        venue-registrations = {
          content           = file("${path.module}/../../${var.venue_registrations_file}")
          file_name         = "venue-registrations.json"
          content_type      = "application/json"
          env_file_variable = "QIP_VENUE_REGISTRATIONS_PATH"
        }
      },
      # The custodian's wallet statement the LEARN stage reconciles against.
      # Unset, the API's banner says there is no feed and /wallet answers
      # `assembled: false`. Set, it is a dated document: the kernel holds a
      # statement fresh for one day and the root refuses a stale one at
      # start-up, so committing one is a same-day act by a person who has a
      # custodian to quote. Every environment trades on the in-process
      # simulated venue (ADR 0003), which issues no statement, so every
      # environment leaves this null and says so in its tfvars.
      var.wallet_statement_file == null ? {} : {
        wallet-statement = {
          content           = file("${path.module}/../../${var.wallet_statement_file}")
          file_name         = "wallet-statement.json"
          content_type      = "application/json"
          env_file_variable = "QIP_WALLET_STATEMENT_PATH"
        }
      },
      # The desk's capital-fabric declaration: the destinations, corridors and
      # transfer intents §37 and §38 are about, and the only production route
      # by which any of them reaches the chain. Unset, the API's banner says
      # nothing is declared and /transfer-gate answers `last_assessment: null`
      # — which was every deployment's answer before this mount existed, not
      # because the desk had declared nothing but because no caller could
      # declare anything.
      #
      # Set, it is an append-only ledger of acts, and the API refuses to start
      # if a command already on the chain has been edited or removed: a sealed
      # record is not rewritten, and the correction is another act. It cannot
      # move money whatever it says — ADR 0021 permits the gate and refuses
      # the engine, and an admitted verdict carries no way to execute.
      #
      # Every environment leaves this null: the desk holds no external
      # destination, and declaring one would journal an act nobody performed.
      var.capital_fabric_file == null ? {} : {
        capital-fabric = {
          content           = file("${path.module}/../../${var.capital_fabric_file}")
          file_name         = "capital-fabric.json"
          content_type      = "application/json"
          env_file_variable = "QIP_CAPITAL_FABRIC_PATH"
        }
      },
      # The desk's limit set (ADR 0061), or nothing — on every central root,
      # because each assembles its own Platform on its own set and a bound
      # moved on one brain and not the other would be two desks with one
      # name. Unset, the root runs the shipped `conservative_default`, which
      # is every deployment's state and the only set any process has ever
      # run under. Set, it is the artefact two operators signed for: the
      # running set with one bound replaced, validated at boot against the
      # shipped set — a file may move a bound and never remove a control —
      # and the only path by which a bound reaches a running process.
      var.risk_limits_file == null ? {} : {
        risk-limits = {
          content           = file("${path.module}/../../${var.risk_limits_file}")
          file_name         = "risk-limits.json"
          content_type      = "application/json"
          env_file_variable = "QIP_RISK_LIMITS_PATH"
        }
      },
      # ADR 0110: which KMS key version the API signs each class under —
      # `{"policy", "halt", "envelope"}`, each a full cryptoKeyVersions
      # resource name, read off the same data sources the trust bundle is
      # rendered from, so the versions signed under and the versions the
      # cells trust are one fact. Configuration, not a credential: a resource
      # name grants nothing, and the signer binding is the API's own identity.
      var.artefact_trust_bundle_file == null ? {} : {
        kms-key-versions = {
          content           = jsonencode(local.artefact_api_key_versions)
          file_name         = "kms-key-versions.json"
          content_type      = "application/json"
          env_file_variable = "QIP_KMS_KEY_VERSIONS_PATH"
        }
      },
    )
    # The fast brain's one optional file. It had no entry here until ADR
    # 0061, because nothing optional reached it; the limit set does, for the
    # reason the arm gives.
    fastbrain = merge(
      # The desk's limit set (ADR 0061), or nothing — on every central root,
      # because each assembles its own Platform on its own set and a bound
      # moved on one brain and not the other would be two desks with one
      # name. Unset, the root runs the shipped `conservative_default`, which
      # is every deployment's state and the only set any process has ever
      # run under. Set, it is the artefact two operators signed for: the
      # running set with one bound replaced, validated at boot against the
      # shipped set — a file may move a bound and never remove a control —
      # and the only path by which a bound reaches a running process.
      var.risk_limits_file == null ? {} : {
        risk-limits = {
          content           = file("${path.module}/../../${var.risk_limits_file}")
          file_name         = "risk-limits.json"
          content_type      = "application/json"
          env_file_variable = "QIP_RISK_LIMITS_PATH"
        }
      },
    )
    # The deep brain's optional files, following the API's above rather than
    # a convention of their own: a root variable names a path in
    # this repository or renders nothing, read with file() so the bytes a
    # revision mounts are the bytes in the reviewed commit.
    deepbrain = merge(
      # The §23.4 horizon policy `load_central_horizons` reads. Unset,
      # `CentralPlane::arm_horizons` stays unarmed for want of a stated
      # policy — this desk's state since the loader gained a production
      # caller, and its state before that for want of a caller at all.
      var.central_horizons_file == null ? {} : {
        central-horizons = {
          content           = file("${path.module}/../../${var.central_horizons_file}")
          file_name         = "central-horizons.json"
          content_type      = "application/json"
          env_file_variable = "QIP_CENTRAL_HORIZONS_PATH"
        }
      },
      # The source-discovery candidate catalogue `load_source_candidates`
      # reads: each candidate beside the reviewed egress route it is probed
      # through (ADR 0060), which is why this is a per-environment choice
      # rather than a constant — a catalogue whose routes this environment's
      # proxy does not serve is a list the node can load and not reach.
      # Unset, `DiscoveryDesk` runs whatever cadence `deepbrain_discover_every`
      # names against an empty list, which is what every deployment ran
      # before this caller existed and what it still runs today.
      var.source_candidates_file == null ? {} : {
        source-candidates = {
          content           = file("${path.module}/../../${var.source_candidates_file}")
          file_name         = "source-candidates.json"
          content_type      = "application/json"
          env_file_variable = "QIP_DEEPBRAIN_SOURCE_CANDIDATES_PATH"
        }
      },
      # The breadth plan `qip_deepbrain::breadth` reads (R12-COMMERCE-5091):
      # the Market Factory, event markets and commerce research the node
      # installs before its first cycle. Unset, no breadth hook runs — the
      # node's fail-closed default, because each section commits the platform
      # to paper markets, positions or purchases. The file keeps its own name,
      # so the path a manifest carries says which plan it is; ADR 0245 gives
      # it its own hash directory, so mounting it never moves the universe's.
      # Its secret container and grant are in main.tf, behind the same
      # variable.
      var.deepbrain_breadth_plan_file == null ? {} : {
        deepbrain-breadth-plan = {
          content           = file("${path.module}/../../${var.deepbrain_breadth_plan_file}")
          file_name         = basename(var.deepbrain_breadth_plan_file)
          content_type      = "application/json"
          env_file_variable = "QIP_DEEPBRAIN_BREADTH_PLAN_PATH"
        }
      },
      # The desk's limit set (ADR 0061), or nothing — on every central root,
      # because each assembles its own Platform on its own set and a bound
      # moved on one brain and not the other would be two desks with one
      # name. Unset, the root runs the shipped `conservative_default`, which
      # is every deployment's state and the only set any process has ever
      # run under. Set, it is the artefact two operators signed for: the
      # running set with one bound replaced, validated at boot against the
      # shipped set — a file may move a bound and never remove a control —
      # and the only path by which a bound reaches a running process.
      var.risk_limits_file == null ? {} : {
        risk-limits = {
          content           = file("${path.module}/../../${var.risk_limits_file}")
          file_name         = "risk-limits.json"
          content_type      = "application/json"
          env_file_variable = "QIP_RISK_LIMITS_PATH"
        }
      },
    )
  }

  cloud_run_catalogue = {
    # The API and the operator interface. Customer traffic, reached only by
    # the console's identity, in the application-and-identity zone (§46.1):
    # it may read the ledger and raise intents, and may never reach a node, a
    # venue, a QPU or a key.
    api = {
      binary        = "qip-api"
      plane         = "experience-and-identity"
      trust_zone    = "application-identity"
      traffic_class = "customer"
      # The three contract fields every service owes (R12-ARCH-10061): who
      # owns its state, how it scales, and what it does when it is degraded.
      # `infrastructure.rs` refuses an entry that leaves one blank.
      state_owner   = "none durable: per-process rate-limit counters and the cell registry; the ledger and the event log belong to the brains"
      scaling       = "horizontal, 0 to 4 instances, request-driven; a second instance degrades per-process counters and never corrupts a record"
      degraded_mode = "reads stay stateless; a cold or lost instance costs a start and no record"
      connections   = "upstream: the portal, as the console service account and the only invoker; downstream: the egress proxy sidecar on loopback, and the cell mesh once QIP_MESH_CELLS is set"
      health_path   = "/api/v1"
      cpu           = "2"
      memory        = "1Gi"
      concurrency   = 80
      # Scales, because it is the one workload that can: it cycles only when
      # asked (`POST /cycle`) and serves stateless reads the rest of the time.
      # What a second instance costs it — per-process rate-limit counters,
      # the cell registry — is written down in
      # docs/operations/scaling-and-availability.md and is a degradation, not
      # a corruption.
      #
      # Three and not four since 2026-11-14. Cloud Run charges a region's CPU
      # quota for every instance a service may scale to, whether or not one is
      # running, and dev's five services asked for 28 vCPU at their ceilings:
      # the first four came up at 20 and the telemetry store was refused with
      # "Quota exceeded for total allowable CPU per project per region" (infra
      # runs 135 and 136). At three the five ask for 19. The quota's own figure
      # was not read, only bracketed between 20 and 27 by those two runs.
      min_instances           = 0
      max_instances           = 3
      always_on_justification = ""
      # What a cold start costs the caller, and why that is acceptable: the
      # counterpart of `always_on_justification` for a floor of zero. A reviewer
      # reads it in the diff; `infrastructure.rs` refuses an empty one. No
      # latency figure is stated because none has been measured.
      cold_start_tolerance = "The first request after idle waits while the process starts and opens its stores; every route it serves is a read or a POST /cycle the caller issues and awaits, and nothing that must happen on a clock lives here (the brains run the cycle on their own), so a cold start costs a caller latency and the platform no record."
      # No collector. The API serves `/metrics` behind `Role::Monitor`, so a
      # sidecar with no token would be answered 401 every thirty seconds
      # and chart nothing; its cycle and orders are recorded by the brains'
      # registries, which are the ones scraped.
      metrics_collector = false
      # The release-standing check's own account (decision 33.413,
      # release-verify.tf): the one other caller of the API's release routes,
      # beside `invokers` below and mirrored with it in
      # gitops/envs/<env>/invokers.yaml. A separate attribute, not a member of
      # that list, so the list stays one expression a patch can replace whole.
      release_verify_invoker = "serviceAccount:${google_service_account.release_verify.email}"
      # The audit chain's Cloud Storage adapter needs the proxy. Nothing in
      # `qip-api` reads `QIP_GCP_ENDPOINT` yet — `qip_storage::gcp` does, and
      # the composition root that constructs it is the change that sets the
      # variable. The proxy is attached now so that change is one line.
      egress_proxy = true
      invokers = compact([
        module.secrets.console_service_account_email == null ? "" : "serviceAccount:${module.secrets.console_service_account_email}",
      ])
      env = merge(
        # ADR 0405: the desk mandate's risk tolerance, when the environment
        # states one. Absent, the binary runs the operator's limits exactly.
        local.desk_risk_tolerance_env,
        {
          QIP_API_ADDRESS = "0.0.0.0:8080"
          # R12-OBS-7115: the region and cell of the drain's deployment key, the
          # same shared keys every binary stamps on its exported signals so the
          # collector joins this process to the others (ADR 0156 5.6).
          QIP_API_REGION     = var.region
          QIP_API_CELL       = "central"
          QIP_STORAGE_TARGET = var.storage_target
          # ADR 0110 decision 5: the deployment, named, so the binary can
          # refuse the seed-derived signing key everywhere but a developer's
          # machine. The binary refuses to start without it.
          QIP_DEPLOYMENT = var.environment
          # The autonomy ceiling, from the one root variable whose validation
          # refuses the three live rungs at plan time. Every workload takes it
          # from here and never from a literal, so lowering or raising it is a
          # change to one reviewed value that appears in a diff.
          QIP_AUTONOMY_CEILING = var.autonomy_ceiling
        },
        # ADR 0079's dark-region window, on the one workload that owns it:
        # the API runs `pending_policy` and ingests every cell report, so it
        # is the process that can hear a region fall silent. Unset, the
        # derivation is off and `/api/v1/regions` says so with a null window
        # — the state every environment is in, because none serves a mesh.
        # A reviewed non-null value is an operator's window, never a default
        # this catalogue chooses for them; the API refuses zero, a fraction
        # and anything above the envelope ceiling at start-up, by name.
        var.region_dark_after == null ? {} : {
          QIP_REGION_DARK_AFTER = var.region_dark_after
        },
        # ADR 0110: the API signs policy payloads, halts and envelopes under
        # their own Cloud KMS keys, proven at start-up against the trust
        # bundle the cells hold — both files baked into the image from
        # `infrastructure/trust/` (Dockerfile), never fetched. Only once an
        # environment names a committed bundle, because `kms` with no bundle
        # stops the process; until then the API's stated interim posture is
        # the shared key, refused outside `local` from
        # `qip_transport::trust::SHARED_KEY_REMOVED_AFTER`. The key-version map
        # is the `kms-key-versions` file in local.optional_config_files.
        var.artefact_trust_bundle_file == null ? {} : {
          QIP_ARTEFACT_SIGNER       = "kms"
          QIP_TRUST_BUNDLE_PATH     = local.trust_bundle_image_path
          QIP_GOOGLE_TLS_ROOTS_PATH = local.google_roots_image_path
        },
        # Decision 33.342: the ledger reader's link, only while
        # api_reads_ledger (api-ledger-reads.tf). Empty everywhere today.
        local.api_ledger_env,
      )
      # The universe every root reads, and whatever optional files the tfvars
      # named for this workload. A comprehension rather than a bare `merge`
      # so the block still opens with `config_files = {`: three acceptance
      # walks read the universe's mount out of the lines under that opening,
      # and a `merge(` on this line would make each of them read nothing and
      # stop checking rather than fail.
      config_files = {
        for name, document in merge(
          {
            universe = {
              content           = local.universe_catalogue
              file_name         = "universe.json"
              content_type      = "application/json"
              env_file_variable = "QIP_UNIVERSE_PATH"
            }
          },
          local.optional_config_files.api,
          # Decision 33.342: the pool's roots, only while api_reads_ledger.
          local.api_ledger_config_files,
        ) : name => document
      }
      secret_mounts = {
        token-operator = {
          secret_id         = module.secrets.secret_ids["qip-token-operator"]
          file_name         = "token-operator"
          env_file_variable = "QIP_TOKEN_OPERATOR_FILE"
        }
        # There is no token-approver mount. The approver role authorised no
        # route in `qip-api`, so this mounted a credential that granted its
        # holder exactly what the analyst token granted, in all four
        # environments; the binary now refuses to start if either spelling of
        # QIP_TOKEN_APPROVER reaches it, so putting the mount back would stop
        # the revision rather than quietly restore a dead control.
        token-analyst = {
          secret_id         = module.secrets.secret_ids["qip-token-analyst"]
          file_name         = "token-analyst"
          env_file_variable = "QIP_TOKEN_ANALYST_FILE"
        }
        token-viewer = {
          secret_id         = module.secrets.secret_ids["qip-token-viewer"]
          file_name         = "token-viewer"
          env_file_variable = "QIP_TOKEN_VIEWER_FILE"
        }
        token-monitor = {
          secret_id         = module.secrets.secret_ids["qip-token-monitor"]
          file_name         = "token-monitor"
          env_file_variable = "QIP_TOKEN_MONITOR_FILE"
        }
        # The key this process signs capital envelopes with. Every node
        # verifies grants against it, so the centre signing with anything
        # else produces grants no node accepts.
        capital-envelope-key = {
          secret_id         = module.secrets.secret_ids["qip-capital-envelope-key"]
          file_name         = "capital-envelope-key"
          env_file_variable = "QIP_CAPITAL_ENVELOPE_KEY_FILE"
        }
        # The two halves of the Alpaca market-data credential, as files. The
        # shipped manifest names `QIP_ALPACA_API_SECRET_KEY` and its companion
        # `QIP_ALPACA_API_KEY_ID`, `qip_core::secret` resolves the `_FILE`
        # variant of each, and `GET /registrations` prints the one command that
        # fills the slot — `gcloud secrets versions add qip-alpaca-api-secret-key
        # --data-file=-`. That command has to name a container that exists, and
        # the process has to be able to read what a person puts in it; those are
        # the two halves, and `main.tf` holds the first.
        #
        # No value is created here, ever: Terraform creates the container and a
        # person writes the version out of band (ADR 0040,
        # docs/operations/registering-a-venue.md). Two consequences, said out
        # loud rather than discovered. A mount is not a registration — the
        # source stays refused by the licensing gate and by the registration
        # gate until the terms are read and a record is committed. And a Cloud
        # Run revision cannot start on a secret with no enabled version, so the
        # slot must be filled before the manifest beside this reconciles; that
        # is the same order the runbook already gives (fill the slot, then
        # deploy), and it is why the slots exist rather than appearing on the
        # day somebody registers.
        alpaca-api-key-id = {
          secret_id         = module.secrets.secret_ids["qip-alpaca-api-key-id"]
          file_name         = "alpaca-api-key-id"
          env_file_variable = "QIP_ALPACA_API_KEY_ID_FILE"
        }
        alpaca-api-secret-key = {
          secret_id         = module.secrets.secret_ids["qip-alpaca-api-secret-key"]
          file_name         = "alpaca-api-secret-key"
          env_file_variable = "QIP_ALPACA_API_SECRET_KEY_FILE"
        }
      }
    }

    # The fast path: market data, microstructure, real-time risk, execution
    # against the simulator. Trading traffic, reachable from inside the VPC
    # only. It holds no venue credential and can be given none: until
    # 2026-10-24 `modules/secrets` bound the credential to this identity
    # behind the ceiling predicate, and that grant was removed because no
    # Cloud Run workload may read it (R12-GCP-8114, ADR 0108 E3). Its one
    # reader is the execution node.
    #
    # No egress proxy, deliberately. ADR 0008, consequence 3: nothing on the
    # hot path consults a model. The fast brain links `qip-ai` transitively
    # through `qip-kernel` and `qip-agents`, so what stops it calling one is
    # its start-up roster check and the fact that it can reach nothing that
    # serves one. Port 9102 on the proxy is exactly such a thing.
    fastbrain = {
      binary        = "qip-fastbrain"
      plane         = "capital-and-risk"
      trust_zone    = "intelligence"
      traffic_class = "trading"
      state_owner   = "the hash-chained decision log, with this binary as its only writer"
      scaling       = "none: exactly one instance, because a second one is a forked chain"
      degraded_mode = "a lost instance stops the cycle until it is replaced; regional cells keep deciding inside their envelopes (ADR 0008)"
      connections   = "upstream: none, only the Cloud Run health probe; downstream: none, the synthetic exchange runs in-process and no egress proxy is attached (ADR 0008)"
      health_path   = "/health"
      cpu           = "2"
      memory        = "2Gi"
      # Holds per-process state: one instance's cycle is its own.
      concurrency  = 1
      egress_proxy = false
      invokers     = []
      # Exactly one instance, always. This binary opens the event log and
      # runs the cycle on its own clock (`QIP_FASTBRAIN_CYCLE_INTERVAL_MS`);
      # two instances would each run the cycle and each append to the same
      # hash-chained log, and a fork in the chain is the corruption the chain
      # exists to detect, not one it tolerates. The ceiling of one makes that
      # structural. The floor of one is the other half: nothing calls this
      # service — no scheduler, no invoker, and `POST /cycle` is the API's
      # own route — so an instance Cloud Run retired for want of a request
      # would never be started again and the cycle would simply stop. A
      # floor also keeps the CPU allocated between requests, which a loop
      # that never receives one needs.
      min_instances           = 1
      max_instances           = 1
      always_on_justification = "Runs the cycle on its own clock over one hash-chained log; nothing requests it, so a retired instance is a stopped cycle and a second one is a forked chain."
      cold_start_tolerance    = ""
      # Scraped, once a collector digest is pinned: the kill-switch gauge,
      # the limit breaches and the order counters every central alert
      # policy queries are recorded here.
      metrics_collector = true
      env = merge(
        # ADR 0405: the desk mandate's risk tolerance, when the environment
        # states one. Absent, the binary runs the operator's limits exactly.
        local.desk_risk_tolerance_env,
        {
          QIP_FASTBRAIN_HEALTH_ADDRESS = "0.0.0.0:8080"
          # R12-OBS-7115: the region and cell of the drain's deployment key,
          # shared keys on every exported signal (ADR 0156 5.6).
          QIP_FASTBRAIN_REGION = var.region
          QIP_FASTBRAIN_CELL   = "central"
          QIP_STORAGE_TARGET   = var.storage_target
          QIP_AUTONOMY_CEILING = var.autonomy_ceiling
          # ADR 0110 decision 5: the deployment, named, so the binary can
          # refuse the seed-derived signing key everywhere but a developer's
          # machine. The binary refuses to start without it.
          QIP_DEPLOYMENT = var.environment
        },
        # The live market-data connector, or nothing. Both keys or neither:
        # `connector_feed` refuses half a configuration by name rather than
        # falling back, and the root variable's type makes half impossible.
        # Absent, the node runs the synthetic exchange, which is what every
        # environment does today — nothing starts fetching a vendor because
        # this catalogue was applied.
        var.market_data_connector == null ? {} : {
          QIP_CONNECTOR_SOURCE   = var.market_data_connector.source
          QIP_CONNECTOR_BASE_URL = var.market_data_connector.base_url
        },
        # Decision 33.475: the desk shipper's fabric link, only while
        # desk_ships_to_fabric (desk-fabric-shipping.tf). Empty everywhere today.
        local.desk_ship_env,
      )
      # The universe every root reads, and whatever optional files the tfvars
      # named for this workload — the same comprehension the API's entry
      # uses, and for the same reason: the block still opens with
      # `config_files = {`, and the acceptance walks read the universe's
      # mount out of the lines under that opening.
      config_files = {
        for name, document in merge(
          {
            universe = {
              content           = local.universe_catalogue
              file_name         = "universe.json"
              content_type      = "application/json"
              env_file_variable = "QIP_UNIVERSE_PATH"
            }
          },
          local.optional_config_files.fastbrain,
          # Decision 33.475: the shipper's catalogue and the pool's roots, only
          # while desk_ships_to_fabric.
          local.desk_ship_config_files,
        ) : name => document
      }
      secret_mounts = {
        # The capital-envelope key, as a file. Absent, this process runs on
        # the seed-derived default — reproducible, mintable by anyone who
        # knows the seed, and refused outright once the ceiling permits live
        # trading.
        capital-envelope-key = {
          secret_id         = module.secrets.secret_ids["qip-capital-envelope-key"]
          file_name         = "capital-envelope-key"
          env_file_variable = "QIP_CAPITAL_ENVELOPE_KEY_FILE"
        }
        # No venue credential here, and the omission is the decision rather
        # than an oversight. This is the workload `var.market_data_connector`
        # names, so mounting the Alpaca key looks right until you read the
        # line above: `egress_proxy = false`, deliberately, because port 9102
        # on this sidecar is a route to a language model API and nothing on
        # the hot path may consult one (ADR 0008, and the `precondition` on
        # `local.cloud_run_catalogue.fastbrain` that refuses the proxy by
        # name). Without the proxy this process has no outbound HTTPS path at
        # all, so a credential mounted here is one it could never spend — a
        # secret readable in a container that cannot reach the vendor it
        # authenticates to, which widens the blast radius and buys nothing.
        # `the_fast_brain_cannot_reach_anything_that_could_serve_a_language_model`
        # in the infrastructure suite pins this to the envelope key alone; it
        # caught exactly this mount being added, so the guard is not
        # hypothetical. Reaching a live vendor from the fast brain is a
        # topology question — which workload runs the connector, and what it
        # is allowed to dial — and it is answered in an ADR before it is
        # answered in a secret mount.
      }
    }

    # The research workload: world model, discovery, reasoning, simulation,
    # learning. Cognition zone. It is the one workload that may call a
    # language model (ADR 0008), hosts the training port that reaches Vertex,
    # and holds the analytical and evidence stores — so it carries the proxy.
    # Its zone may hold no external-egress entry at all, so the IBM listeners
    # its sidecar declares reach nothing; `modules/trust-zones/NOT-ENFORCED-HERE.md`.
    deepbrain = {
      binary        = "qip-deepbrain"
      plane         = "cognition"
      trust_zone    = "cognition"
      traffic_class = "platform"
      state_owner   = "the intelligence loop's hash-chained log, with this binary as its only writer"
      scaling       = "none: exactly one instance, because a second one is a forked chain"
      degraded_mode = "a lost instance stops research and the intelligence loop; the fast brain and the cells continue"
      connections   = "upstream: none, only the Cloud Run health probe; downstream: the egress proxy sidecar on loopback, for a connector or model provider where a root variable names one"
      health_path   = "/health"
      cpu           = "4"
      memory        = "8Gi"
      concurrency   = 1
      egress_proxy  = true
      invokers      = []
      # One instance, for the fast brain's reason: this binary opens the
      # event log and runs its loop on `QIP_CYCLE_INTERVAL_SECONDS` with
      # nothing to wake it, so a second instance is a second writer of the
      # same evidence and a zero floor is a research loop that ran until the
      # first idle retirement and never again.
      min_instances           = 1
      max_instances           = 1
      always_on_justification = "Runs the intelligence loop on its own clock over one hash-chained log; nothing requests it, so a retired instance is a stopped loop and a second one is a forked chain."
      cold_start_tolerance    = ""
      # Scraped, once a collector digest is pinned, for the same series the
      # fast brain records from its own cycle.
      metrics_collector = true
      env = merge(
        # ADR 0405: the desk mandate's risk tolerance, when the environment
        # states one. Absent, the binary runs the operator's limits exactly.
        local.desk_risk_tolerance_env,
        {
          QIP_DEEPBRAIN_HEALTH_ADDRESS = "0.0.0.0:8080"
          QIP_STORAGE_TARGET           = var.storage_target
          QIP_AUTONOMY_CEILING         = var.autonomy_ceiling
          QIP_CYCLE_INTERVAL_SECONDS   = var.cycle_interval_seconds
          # ADR 0110 decision 5: the deployment, named, so the binary can
          # refuse the seed-derived signing key everywhere but a developer's
          # machine. The binary refuses to start without it.
          QIP_DEPLOYMENT = var.environment
          # ADR 0156 5.6: the deployment entity key's region and cell. The
          # deep brain is the one central singleton, so its cell is named
          # "central"; the binary refuses one of the two without the other.
          QIP_DEEPBRAIN_REGION = var.region
          QIP_DEEPBRAIN_CELL   = "central"
        },
        # The source-discovery cadence `DiscoveryConfig::from_lookup` reads.
        # Unset, the desk runs its own default of zero — no pass at all,
        # the state every deployment is in today. A reviewed non-null value
        # here is an operator's explicit cadence, never a default this
        # catalogue chooses for them.
        var.deepbrain_discover_every == null ? {} : {
          QIP_DEEPBRAIN_DISCOVER_EVERY = var.deepbrain_discover_every
        },
        # The compute router's arms (`qip_kernel::compute_routing`). Unset,
        # the binary runs the classical router; dev and test name the
        # simulator so the asynchronous quantum path runs in a deployed
        # process, and stage and prod leave both null.
        var.deepbrain_quantum_provider == null ? {} : {
          QIP_QUANTUM_PROVIDER = var.deepbrain_quantum_provider
        },
        var.deepbrain_quantum_inspired == null ? {} : {
          QIP_QUANTUM_INSPIRED = var.deepbrain_quantum_inspired
        },
        # The catalogued connectors this node polls beside its own stream, or
        # nothing. Both keys or neither: `DeepBrainConfig` refuses half a
        # configuration by name, and the root variable's type makes half
        # impossible. This is the workload that can reach a vendor — it
        # carries the proxy the fast brain deliberately does not — so unlike
        # `market_data_connector` above, a value here configures a fetch that
        # can happen. Absent, the node polls no vendor and its reference
        # ledger holds no vendor's standing, which is what every environment
        # does today.
        var.deepbrain_connector == null ? {} : {
          QIP_CONNECTOR_SOURCE   = join(",", var.deepbrain_connector.sources)
          QIP_CONNECTOR_BASE_URL = var.deepbrain_connector.base_url
        },
        # The research warehouse (ADR 0240): resolved outcomes staged in the
        # regional segment bucket and batch-loaded into the research dataset,
        # only where `local.deepbrain_warehouse` names a target (both storage
        # switches on, which is no environment today).
        local.deepbrain_warehouse == null ? {} : {
          QIP_BIGQUERY_PROJECT        = local.deepbrain_warehouse.project
          QIP_BIGQUERY_DATASET        = local.deepbrain_warehouse.dataset
          QIP_BIGQUERY_STAGING_BUCKET = local.deepbrain_warehouse.staging_bucket
          QIP_BIGQUERY_LOCATION       = local.deepbrain_warehouse.location
          QIP_GCP_ENDPOINT            = local.gcp_endpoint
          QIP_GCP_METADATA_SERVER     = "1"
        },
        # The scout bucket's immutable connector records (R12-DATA-8014,
        # decision 33.101, ADR 0144 d4): read and re-validated by the deep
        # brain, whose service account holds objectViewer on it alone.
        local.deepbrain_scout == null ? {} : {
          QIP_SCOUT_BUCKET        = local.deepbrain_scout.bucket
          QIP_GCP_ENDPOINT        = local.gcp_endpoint
          QIP_GCP_METADATA_SERVER = "1"
        },
        # Decision 33.475: the desk shipper's fabric link, only while
        # desk_ships_to_fabric (desk-fabric-shipping.tf). Empty everywhere today.
        local.desk_ship_env,
      )
      # The universe every root reads, and whatever optional files the
      # tfvars named for this workload — the §23.4 horizon policy and the
      # source-discovery candidate list. A comprehension for the same reason
      # the API's is one: the block still opens with `config_files = {`, and
      # `catalogue_optional_config_files` in the acceptance suite reads the
      # mount out of the lines under that opening.
      config_files = {
        for name, document in merge(
          {
            universe = {
              content           = local.universe_catalogue
              file_name         = "universe.json"
              content_type      = "application/json"
              env_file_variable = "QIP_UNIVERSE_PATH"
            }
          },
          local.optional_config_files.deepbrain,
          # Decision 33.475: the shipper's catalogue and the pool's roots, only
          # while desk_ships_to_fabric.
          local.desk_ship_config_files,
        ) : name => document
      }
      secret_mounts = {
        capital-envelope-key = {
          secret_id         = module.secrets.secret_ids["qip-capital-envelope-key"]
          file_name         = "capital-envelope-key"
          env_file_variable = "QIP_CAPITAL_ENVELOPE_KEY_FILE"
        }
      }
    }
  }

  # Each zone's identities, for the ledger and fabric grants in
  # modules/trust-zones: the accounts of the workloads placed there.
  #
  # The management zone is merged in rather than folded into the
  # comprehension, because none of its identities is a member of
  # `cloud_run_catalogue`: OpenObserve is instantiated on its own below (see
  # the module for why), and the control plane's three controllers — Config
  # Connector, Argo CD and Kargo — are `modules/gitops-control-plane`'s, whose
  # nodes sit on the management subnet and carry the management tag (the
  # module takes both from `module.trust_zones`) and so are in the zone in
  # every sense the firewall can see. Until 2026-09-19 only OpenObserve was
  # listed here, so the root's `trust_zones.identities` output named one of
  # the four accounts the zone actually held, and a `permitted_paths` entry
  # from `management` would have granted the ledger or the fabric to the
  # dashboard and not to the deployer. No environment declares such a path
  # today, so nothing yet reads this entry — but an identity a zone's own
  # module cannot see is an identity a future path grant would silently
  # miss, and §46.1's management zone is "Deploy" before it is anything
  # else.
  #
  # `concat` rather than `sort`, and the order is load-bearing: the module
  # keys each grant on the zone and the *position*, so the list must be
  # stable across plans, and `sort` over a list whose members are unknown
  # until the accounts exist yields a wholly unknown list — its length
  # included — which no plan-time check downstream can read. A `count`
  # module's instances iterate in index order and the three controller
  # outputs are named, so this order is fixed by the configuration alone.
  placed_identities = merge(
    {
      for zone in distinct([for workload in local.cloud_run_catalogue : workload.trust_zone]) :
      zone => sort([for name, workload in module.cloud_run : workload.service_account_email if workload.trust_zone == zone])
    },
    {
      "management" = concat(
        [for workload in module.openobserve : workload.service_account_email],
        var.gitops_enabled ? [
          module.gitops_control_plane[0].kcc_service_account_email,
          module.gitops_control_plane[0].argocd_service_account_email,
          module.gitops_control_plane[0].kargo_service_account_email,
        ] : []
      )
    }
  )

  # What the module is handed: the placements above, narrowed to the zones
  # this environment declared. The narrowing drops nothing from a plan that
  # succeeds — `identities_are_placed` below refuses the plan whenever the
  # unfiltered map places anyone in a zone the tfvars did not declare, and
  # it reads `placed_identities`, not this. Two maps rather than one because
  # `modules/trust-zones` refuses the same mistake in its own validation, and
  # a `terraform test` run can expect a failure only from a root object: had
  # the root passed the unfiltered map through, the module's refusal would
  # have been an error no harness could name, and the root's own precondition
  # would have been provable only by a run that always failed for a second
  # reason. So the root refuses first, with the message that names the
  # missing decision, and the module's validation stands for any caller that
  # is not this root.
  zone_identities = {
    for zone, emails in local.placed_identities : zone => emails if contains(keys(var.trust_zones), zone)
  }
}

# The plan refuses to place an identity in a zone this environment never
# declared, whichever module placed it.
#
# `catalogue_is_placed` below, `openobserve_is_placed` beside it and
# `gitops_is_placed` in main.tf each guard one source and say what to
# declare; this is the guard that does not need to know the source. It
# exists because `zone_identities` above is narrowed to declared zones
# before it reaches the module, and a narrowing with no refusal behind it
# would be a placement silently dropped the day a fourth source is merged in
# without a guard of its own — an identity in a zone's subnet, under its
# tag, and in no zone's grant list.
resource "terraform_data" "identities_are_placed" {
  input = sort(keys(local.placed_identities))

  lifecycle {
    precondition {
      condition = alltrue([
        for zone, emails in local.placed_identities : contains(keys(var.trust_zones), zone) || length(emails) == 0
      ])
      error_message = "An identity is placed in a trust zone this environment does not declare in `trust_zones`: ${join(", ", [for zone, emails in local.placed_identities : zone if length(emails) > 0 && !contains(keys(var.trust_zones), zone)])}. It would sit in no zone's grant list and under no zone's rule while its workload ran. Declare the zone's range in the tfvars — `management` for the control plane and OpenObserve — or turn the workload off."
    }
  }
}

# The plan refuses a catalogue that is not fully placed.
#
# Preconditions on a `terraform_data` rather than in the module, because the
# facts they check are the root's: whether the zone a workload names is one
# this environment declared a subnet for. A lookup that simply failed would
# report an invalid index; these report the decision that is missing. The
# precondition that once refused a workload with no attested digest left
# with `image_digests`: the digest is in the manifest now, and a manifest
# naming one the attestor never signed is refused at admission and reads as
# a `Degraded` Application rather than a failed plan (ADR 0036 decision 8).
resource "terraform_data" "catalogue_is_placed" {
  input = sort(keys(local.cloud_run_catalogue))

  lifecycle {
    precondition {
      condition = alltrue([
        for workload in values(local.cloud_run_catalogue) : contains(keys(var.trust_zones), workload.trust_zone)
      ])
      error_message = "A catalogue workload names a trust zone this environment does not declare in `trust_zones`: ${join(", ", distinct([for workload in values(local.cloud_run_catalogue) : workload.trust_zone if !contains(keys(var.trust_zones), workload.trust_zone)]))}. A workload with no zone has no subnet, no tag and no rule; declare the zone's range in the tfvars."
    }

    # The fast path carries no proxy. Said here as well as in the catalogue
    # entry, because the entry is a value somebody edits and this is a plan
    # that stops.
    precondition {
      condition     = !local.cloud_run_catalogue.fastbrain.egress_proxy
      error_message = "The fast brain has been given the egress proxy. Port 9102 on it is a route to a language model API, and nothing on the hot path may consult a model (ADR 0008)."
    }
  }
}

# The workload's identity, grants and published files — everything the
# manifest cannot carry. What it used to pass and no longer does is the
# service: the posture, the invokers, the image, the resources, the instance
# bounds and the probes are the manifest's, held to this catalogue by the
# parity test (ADR 0036 decision 4).
module "cloud_run" {
  source   = "./modules/cloudrun"
  for_each = local.cloud_run_catalogue

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id     = var.project_id
  project_number = local.project_number
  region         = var.region
  environment    = var.environment
  labels         = local.labels

  name          = each.key
  plane         = each.value.plane
  trust_zone    = each.value.trust_zone
  traffic_class = each.value.traffic_class

  # The zone's tag, which the manifest puts on the interface and every rule
  # in modules/trust-zones targets. Recorded here so the root's output and
  # the parity test read it from one place.
  network_tags = compact([lookup(module.trust_zones.zone_network_tags, each.value.trust_zone, "")])

  container_port = 8080

  env = each.value.env
  # The catalogue's own mounts, and the desk shipper's broker token for the two
  # services that ship (decision 33.490, desk-fabric-shipping.tf): merged here,
  # not in the catalogue entries, so the entries' own `secret_mounts` blocks
  # stay the literal lists the acceptance walks read.
  secret_mounts = merge(each.value.secret_mounts, lookup(local.desk_ship_secret_mounts, each.key, {}))
  config_files  = each.value.config_files

  egress_sidecar = each.value.egress_proxy ? module.egress_proxy.sidecar : null

  # The managed-Prometheus collector, for the workloads that ask for one and
  # only once the root names a digest. Composed here from the registry
  # prefix and the bare digest, so the only image a plan can carry is the
  # mirrored, attested copy; null — the state of every environment today —
  # is no scrape document and `metrics_collected = false`.
  collector_image_digest = each.value.metrics_collector && var.metrics_collector_image_digest != null ? "${module.registry.image_prefix}/vendor/cloud-run-gmp-sidecar@${var.metrics_collector_image_digest}" : null

  # Config Connector creates every revision now (ADR 0036 decision 5) and
  # must act as the service's own identity to do it. Null where there is no
  # control plane, which is a service nothing can move — the honest state of
  # an environment that has not turned the reconciler on.
  deployer_present         = var.gitops_enabled
  deployer_service_account = var.gitops_enabled ? module.gitops_control_plane[0].kcc_service_account_email : null
}

# The plan refuses to name a digest for a zone this environment never
# declared. `catalogue_is_placed` above catches the same shape for the built
# catalogue; this is that check's other half, gated on the one condition that
# makes OpenObserve exist at all rather than on an unconditional map lookup,
# because the zone genuinely need not be declared while the digest is null.
resource "terraform_data" "openobserve_is_placed" {
  count = var.vendored_openobserve_image_digest != null ? 1 : 0
  input = "openobserve"

  lifecycle {
    precondition {
      condition     = contains(keys(var.trust_zones), "management")
      error_message = "vendored_openobserve_image_digest is set but trust_zones does not declare \"management\"; OpenObserve has no subnet and no tag without it. Declare the zone's range in the tfvars alongside the digest."
    }
  }
}

# --- OpenObserve (ADR 0028) --------------------------------------------------
#
# The platform's metrics, logs and traces backend, adopted as a deliberate,
# named exception to blueprint §2.1 (ADR 0028 decision 1) — not part of
# `local.cloud_run_catalogue` above, and deliberately so: every entry there is
# a binary `deploy.yml` builds, signs and attests, its digest named in
# `infrastructure/gitops/envs/<env>/kustomization.yaml` (this said "read from
# `var.image_digests`" until 2026-10-24; that variable was removed, see
# variables.tf), and `catalogue_workloads()` in the acceptance suite
# asserts the map holds exactly those three. OpenObserve has no such
# pipeline — its digest is mirrored and attested by `vendor.yml` from the
# reviewed line in `infrastructure/egress/vendored-images.txt` — so this is
# the one instantiation in the tree that exercises `modules/cloudrun`'s
# `source = "vendored"` path (ADR 0028 decision 3) directly, rather than
# folding a second image lifecycle into a `for_each` built for one.
#
# `count`, not `for_each`, because there is exactly one of these and its
# existence is a single yes/no: null in `vendored_openobserve_image_digest`
# is the closed state described there, and no identity is created at all —
# the same shape `execution_nodes` uses for "no node configured yet".
#
# The service itself is `infrastructure/gitops/envs/<env>/openobserve.yaml`
# (ADR 0036 decision 4), and the three facts ADR 0028, 0033 and 0031 record
# about it live there and in the parity test rather than as module inputs:
#
#   * authenticated, with no anonymous invoker (ADR 0033, which amended ADR
#     0030's anonymous posture on the condition ADR 0030 set for itself). The
#     decision is `module.openobserve_access` below; the manifest carries the
#     ingress it derives and `invokers.yaml` the members it names, and the
#     acceptance suite refuses either anonymous principal in any manifest
#     under envs/. No Identity-Aware Proxy fronts the service yet, so it
#     answers nobody: ADR 0033 prefers that to answering anybody, and the
#     front door is open work, not a gap this block papers over.
#   * the image is the mirrored, attested copy at the digest the root names
#     below, `<registry>/vendor/openobserve@<digest>`; a manifest naming the
#     upstream repository, a tag, or a digest vendored-images.txt never
#     reviewed fails the test.
#   * 5080 and /healthz are OpenObserve's own defaults, confirmed against its
#     published quick-start; two CPUs, 2Gi, twenty concurrent requests, and a
#     floor of zero because a warm instance holding ephemeral storage is a
#     warm instance whose dashboards vanish anyway.
module "openobserve" {
  source = "./modules/cloudrun"
  count  = var.vendored_openobserve_image_digest != null ? 1 : 0

  # Nothing here can be created before its API is on. See module "services".
  depends_on = [module.services]

  project_id     = var.project_id
  project_number = local.project_number
  region         = var.region
  environment    = var.environment
  labels         = local.labels

  name = "openobserve"

  # `data-and-observability` is the one plane this workload could name; there
  # is no matching entry in blueprint §46.1's thirteen trust zones, so the
  # zone is named explicitly. `management` is the zone built for exactly this
  # shape of workload: reached by an operator with a binding, not by another
  # workload's traffic (ADR 0028 decision 5 — no path from any zone into this
  # one is sanctioned today, and none is added here).
  plane         = "data-and-observability"
  trust_zone    = "management"
  traffic_class = "platform"

  network_tags = compact([lookup(module.trust_zones.zone_network_tags, "management", "")])

  container_port = 5080

  # Ephemeral storage, on purpose and by instruction (ADR 0028 decision 4).
  # OpenObserve's only durable backend is S3-compatible (`ZO_S3_*`, confirmed
  # against its own published environment-variable reference), which this
  # platform cannot reach without a GCS HMAC access/secret key pair — the
  # class of static, long-lived credential
  # `.claude/rules/01-security-and-safety.md` forbids outright. Both
  # variables here are already OpenObserve's own defaults; they are written
  # explicitly, the way the metrics collector's scrape interval is, so the
  # choice is a line in this diff and not a fact left to the image. A cold
  # start loses every dashboard this deployment ever held — named here, not
  # hidden, per the ADR's own "what it costs".
  env = {
    ZO_LOCAL_MODE         = "true"
    ZO_LOCAL_MODE_STORAGE = "disk"
  }

  # The initial admin login (OpenObserve's own, never a cloud credential), as
  # environment values, which ADR 0031 permits for a vendored workload and
  # refuses for every built one.
  #
  # This was a `secret_mounts` block until that record. The mount satisfied
  # `.claude/rules/01-security-and-safety.md` and did nothing: the image
  # carries no shell, so no entrypoint can read a file and exec, and no symbol
  # in the binary offers `_FILE` indirection for the credential -- both
  # checked against `openobserve@sha256:88fb692a...` rather than assumed. The
  # file was projected at 0400, the `_FILE` variable held its path, and the
  # process opened neither. Keeping it beside a working env var would have
  # been a second control that reads as protection and is not.
  #
  # What is still true: the value is in no committed file, no plan and no
  # state -- Terraform carries the secret's name and Cloud Run resolves the
  # version at container start. What is not: it is in the container's
  # environment, and ADR 0031 names the crash dump that leaves open. What
  # this module holds of it is the accessor grant; the `secretKeyRef` is the
  # manifest's, and the parity test refuses one on any manifest whose image
  # `deploy.yml` builds.
  secret_env = {
    ZO_ROOT_USER_EMAIL = {
      secret_id = module.secrets.secret_ids["qip-openobserve-root-email"]
    }
    ZO_ROOT_USER_PASSWORD = {
      secret_id = module.secrets.secret_ids["qip-openobserve-root-password"]
    }
  }

  # Config Connector creates this service's revisions too, from the manifest
  # beside the three built workloads'. Null where there is no control plane.
  deployer_present         = var.gitops_enabled
  deployer_service_account = var.gitops_enabled ? module.gitops_control_plane[0].kcc_service_account_email : null
}

# Who may reach OpenObserve, decided once (ADR 0033).
#
# The module creates nothing and writes no binding; it derives the RunService
# ingress and the `roles/run.invoker` members the manifests under
# `gitops/envs/<env>/` must carry, and refuses the anonymous posture for prod.
# It sat in the tree with no caller from 2026-09-05, which meant that refusal
# was evaluated by no plan and the manifest went on granting the anonymous
# principal with nothing in Terraform saying otherwise.
#
# Deliberately **not** gated on `vendored_openobserve_image_digest` the way
# the identity above is: it holds no resource, so instantiating it everywhere
# costs nothing, and a `count` would skip exactly the environments — prod
# among them — whose plans the refusal exists for.
#
# `access_posture` is left at the module's default, `authenticated`, and
# `access_principals` at its default of nobody. Naming an operator is a grant,
# made here and mirrored in `invokers.yaml`; `infrastructure.rs` holds the two
# to the same member set, and holds this block to passing no posture at all,
# because a caller that writes one has taken back the decision this module
# exists to make. Named `openobserve_access` because `egress.rs` and
# `terraform_contract.rs` find the identity block above by its exact name,
# and a second block under it would hand them the wrong one.
module "openobserve_access" {
  source = "./modules/openobserve"

  environment = var.environment
}

# --- The portal (ADR 0018, ADR 0036, ADR 0094) -------------------------------
#
# The console's Cloud Run service is `infrastructure/gitops/envs/<env>/portal.yaml`
# and its front door is `module.portal_edge` in main.tf. What is here is the
# third piece: the grants the identity it runs as needs in order to be
# deployed from a manifest and to run once it is.
#
# **It is not a `local.cloud_run_catalogue` entry, and it is not a second
# `modules/cloudrun` instantiation either.** Two separate reasons, both
# load-bearing:
#
#   * Every entry in the catalogue above is a Rust binary under
#     `backend/crates/apps/`, carrying an autonomy ceiling, the instrument
#     universe and internal-only ingress; three acceptance walks assert the
#     map holds exactly ADR 0010's three. The portal is a Next.js image from
#     `infrastructure/docker/portal.Dockerfile`, it reads no ceiling and no
#     universe, and it is the one surface that answers a browser. Making the
#     catalogue admit it would weaken every check that reads the catalogue.
#   * `modules/cloudrun` creates an account per workload, which is exactly
#     right for a new workload and wrong for this one: the portal's account
#     already exists. `modules/secrets` created `qip-<env>-console` under ADR
#     0018 — its display name is "The portal, reading the platform as viewer"
#     — and it already holds accessor on `qip-token-viewer`, the
#     `console_profile_claims` custom role, and `roles/run.invoker` on
#     `qip-<env>-api` through `gitops/envs/<env>/invokers.yaml`. A second
#     identity would need every one of those made again, **including a second
#     invoker on the API**, which is widening who may call the platform in
#     order to make a module fit.
#
# So: one workload, one identity, and the identity that exists. What follows
# is the difference between that account as ADR 0018 left it and that account
# running a service Config Connector creates.

# Who may create the portal's revisions as the console's identity.
#
# Cloud Run refuses to create a revision unless the caller may act as the
# service's account. `modules/cloudrun` makes exactly this grant for each of
# its own workloads; the console's account is not one of its workloads, so
# without this the reconciler holds `serviceAccountUser` on three accounts and
# not on the portal's, and the `RunService` sits `Degraded` naming a
# permission rather than a mistake.
#
# On the one account, never project-wide: a project-wide `serviceAccountUser`
# is the right to act as every identity in the project, the infra account
# included.
resource "google_service_account_iam_member" "portal_deployer" {
  count = var.console_egress_cidr != null && var.gitops_enabled ? 1 : 0

  service_account_id = module.secrets.console_service_account_id
  role               = "roles/iam.serviceAccountUser"
  member             = "serviceAccount:${module.gitops_control_plane[0].kcc_service_account_email}"
}

# The minimum the portal needs beyond its own secrets, and no more.
#
# The same two roles `modules/cloudrun` gives every workload it creates, for
# the same reason: a workload that cannot write a log line or a metric is a
# workload nobody can operate, and a console that signs a user in and then
# fails silently is the worst possible version of that. Granted where the
# console exists rather than where the front door does, because the identity
# runs the service whether it is reached through IAP or not.
#
# Nothing wider. There is no `additional_roles` here for the same reason
# `modules/cloudrun` takes none: a list of extra roles is where a wide grant
# arrives quietly. The portal reads the platform as `viewer` and writes a
# custom claim, and both of those are ADR 0018's grants in modules/secrets.
resource "google_project_iam_member" "portal_logging" {
  count = var.console_egress_cidr != null ? 1 : 0

  project = var.project_id
  role    = "roles/logging.logWriter"
  member  = "serviceAccount:${module.secrets.console_service_account_email}"
}

resource "google_project_iam_member" "portal_telemetry" {
  count = var.console_egress_cidr != null ? 1 : 0

  project = var.project_id
  role    = "roles/monitoring.metricWriter"
  member  = "serviceAccount:${module.secrets.console_service_account_email}"
}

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
# `infrastructure/workload-register.json`; this map is the catalogue's own
# copy so no service sits outside the four-field check.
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

# The hash of the universe every central workload was given, so a person can
# say which committed catalogue a plan carries without reading the file out
# of a bucket. Beside the catalogue rather than in outputs.tf because the
# local it hashes is declared here, and a hash a file away from the bytes it
# names is a pair that drifts.
output "universe_catalogue_sha256" {
  description = "sha256 of the committed instrument universe mounted at /etc/qip/universe.json on the api, fastbrain and deepbrain workloads."
  value       = sha256(local.universe_catalogue)
}

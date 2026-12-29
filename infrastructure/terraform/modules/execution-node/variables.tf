variable "project_id" {
  description = <<-EOT
    The project every resource here is created in, and the first argument the
    startup script hands `qip-fetch-secret`.
  EOT

  type = string

  validation {
    # It reaches a root shell: `qip-fetch-secret "${project_id}" …` in the
    # startup script. The double quotes there are the *shell's*, and a
    # double-quoted word still expands `$(…)` and a backtick, so quoting is not
    # the defence — the shape of the value is. Google's own project-id rule is
    # 6 to 30 characters, starting with a letter and not ending in a hyphen,
    # which contains no metacharacter at all.
    condition     = can(regex("^[a-z][a-z0-9-]{4,28}[a-z0-9]$", var.project_id))
    error_message = "A project id is 6-30 characters, lower case, starts with a letter, ends with a letter or digit, and contains only letters, digits and hyphens. It is passed to a command running as root in the node's startup script, so a value carrying a shell metacharacter is a command, not an identifier."
  }
}

variable "environment" {
  description = <<-EOT
    The Terraform environment this node runs in, written to the node as
    QIP_DEPLOYMENT. The binary refuses a shared signing key after its removal
    date and any plaintext fabric link everywhere but a developer's machine,
    and it learns which side of that line it is on from this value (ADR 0110
    decision 5, ADR 0112). Substituted into the startup script, so it is held
    to the four names here: a newline or a shell expansion in it would write a
    line into node.env that nobody reviewed.
  EOT
  type        = string

  validation {
    condition     = contains(["dev", "test", "stage", "prod"], var.environment)
    error_message = "environment must be exactly one of dev, test, stage or prod; it is written into the node's environment file as QIP_DEPLOYMENT."
  }
}

variable "node_id" {
  description = <<-EOT
    The node's identifier, and the cell id the binary is configured with.

    An execution node stands in for exactly one cell: it reads `QIP_CELL_ID`
    and refuses a capital envelope addressed elsewhere, so a node whose id does
    not match the cell it is shadowing verifies nothing and rejects every grant
    it is sent. The two names are the same name.
  EOT

  type = string

  # Anchored at both ends, and that is load-bearing beyond naming. The id is
  # interpolated four times into text that becomes root-owned configuration:
  # `QIP_CELL_ID=` in the node.env heredoc, `cell:` in the Ops Agent's YAML,
  # `Description=` in the systemd unit, and the resource names in `locals`.
  # Terraform's `regex` is RE2 with the multi-line flag off, so `$` matches end
  # of text and not end of line — which is what makes this refuse a value
  # carrying a newline rather than merely one whose first line looks right.
  validation {
    condition     = can(regex("^[a-z][a-z0-9-]{1,26}[a-z0-9]$", var.node_id))
    error_message = "A node id is lower case, starts with a letter and contains only letters, digits and hyphens."
  }
}

variable "region" {
  description = <<-EOT
    The region the node runs in. Chosen for its distance to the venues, not for
    convenience.
  EOT

  type = string

  validation {
    # This is interpolated twice into text that becomes root-owned
    # configuration on the node: `QIP_CELL_REGION=${region}` inside the
    # unquoted heredoc that writes node.env, and `region: ${region}` inside the
    # Ops Agent's YAML label block. `templatefile` escapes nothing, so a
    # newline here appends a line to a systemd EnvironmentFile that no reviewer
    # read — verified against the committed template on 2026-09-06 by rendering
    # it with region = "us-east4\nQIP_AUTONOMY_CEILING=autonomous_live", which
    # produced exactly that key in node.env. The composition roots would still
    # refuse the value, but a boundary that relies on the last layer because
    # the first three were bypassed is a boundary with one layer.
    #
    # A GCP region is `<geography>-<direction><digit>` and nothing else, so the
    # shape is stated rather than a character class: `us-east4`,
    # `europe-west1`, `northamerica-northeast1`.
    condition     = can(regex("^[a-z]+-[a-z]+[0-9]$", var.region))
    error_message = "The region must be a Google Cloud region such as us-east4 or europe-west1 — lower-case letters, one hyphen, letters, one digit. The value is written verbatim into the node's systemd EnvironmentFile and into the Ops Agent's YAML, so anything else is an injection into a file that runs as root at boot."
  }
}

variable "zone" {
  description = <<-EOT
    The zone the node's managed instance group and its placement policy live in.

    Zonal rather than regional, and that is the whole point of the machine: a
    compact placement policy is a statement about physical proximity inside one
    zone, and a regional group would spread the replacements of a single node
    across failure domains whose inter-zone latency is the number the node
    exists to avoid.
  EOT

  type = string

  validation {
    condition     = startswith(var.zone, "${var.region}-")
    error_message = "The zone must be in the region: a node in ${var.region} with a zone elsewhere is a node whose subnet and instance group are in different places, and the apply fails after the subnet exists."
  }
}

variable "network_id" {
  type = string
}

variable "subnet_cidr" {
  description = <<-EOT
    The node's own range. Must not overlap a trust zone's, another node's or
    the primary subnet's.

    A range of its own rather than a share of the primary, for the reason
    every trust-zone subnet has one (`modules/trust-zones`): the firewall
    rules that decide what may reach this machine target a subnet and a tag,
    and a node drawn from a range something else also allocates from is a
    node those rules describe only by accident. The cluster this range once
    had to avoid colliding with is gone (ADR 0024); the reason to keep the
    range separate is not.
  EOT

  type = string
}

variable "machine_type" {
  description = <<-EOT
    The machine shape, chosen by venue count. No default, deliberately.

    R12-REFLEX-8002 (GCP v3.0 §1): the Reflex plane runs on dedicated
    C4D/C4-class machines, and "a C3 or N2 shape must be refused at plan". The
    blueprint this module was first written against (§41.4: C3 high-CPU from
    eight to twenty-two vCPU by venue count) admitted C3; that is superseded, and the C3/C3D
    shapes are refused here rather than kept as a fallback nobody chose. Which
    shape is a choice somebody makes with the venue list in front of them; a
    default here would be that choice made by whoever wrote this file.

    The permitted set is the C4 and C4D high-CPU shapes from 8 to 16 vCPU and
    nothing else: §41.3 assigns threads to cores 2–15, which sixteen fit, and
    an eight-vCPU shape is the smallest that leaves isolated cores at all.
    `c4-highcpu-22` was listed until 2026-10-11 and is not a shape Google
    offers (C4 high-CPU is 2, 4, 8, 16, 32 … vCPU), so it is gone rather than
    corrected. Every other family — C3, N2, C2, E2 — is refused.

    Note what the small shapes cost you: §41.3 assigns threads to cores 2–15,
    which needs sixteen. On an eight-vCPU shape this module isolates cores 2–7
    and the assignment does not fit; see `isolated_cpus` in the outputs and the
    "What this module cannot enforce" section of the README.
  EOT

  type = string

  validation {
    condition = contains([
      "c4-highcpu-8",
      "c4-highcpu-16",
      "c4d-highcpu-8",
      "c4d-highcpu-16",
    ], var.machine_type)
    error_message = "The machine type must be one of c4-highcpu-8, c4-highcpu-16, c4d-highcpu-8, c4d-highcpu-16 — the C4/C4D high-CPU shapes R12-REFLEX-8002 requires for the Reflex plane. C3, C3D, N2 and every other family are refused."
  }
}

variable "boot_disk_type" {
  description = <<-EOT
    The boot disk type, which is also the journal's disk (modules/backup
    snapshots it by label).

    C4 and C4D machines attach Hyperdisk only: Compute Engine refuses an
    instance template that boots them from `pd-balanced`, and it refuses it at
    apply, in the one environment that builds a node, after the reservation has
    been created and billed. The check below moves that refusal to plan. A
    persistent-disk type stays admissible for a shape outside the C4 family so
    that a future machine-type change is one edit rather than two, and the
    machine-type validation above is what keeps today's set all-C4.
  EOT
  type        = string
  default     = "hyperdisk-balanced"

  validation {
    condition     = contains(["hyperdisk-balanced", "pd-balanced"], var.boot_disk_type)
    error_message = "The boot disk type must be hyperdisk-balanced or pd-balanced."
  }

  validation {
    condition     = !can(regex("^c4d?-", var.machine_type)) || startswith(var.boot_disk_type, "hyperdisk-")
    error_message = "A C4 or C4D machine boots from a Hyperdisk only; ${var.boot_disk_type} is refused by Compute Engine at apply. Use hyperdisk-balanced."
  }
}

variable "journal_snapshot_policy" {
  description = <<-EOT
    The self-link of the disk snapshot schedule (`modules/backup`'s
    `snapshot_schedule_id`) attached to the node's journal disk when the group
    creates it.

    R12-FINOPS-8040: the schedule used to be attached by a command an operator
    ran after every first boot and every replacement
    (`snapshot_attachment_command`), and "until it has been run for a given
    disk, that disk is covered by nothing". The template's disk block takes
    `resource_policies`, so the group attaches the schedule when it creates the
    disk and a replaced node is covered from its first second. Null attaches
    nothing, which is the state of a node whose region holds no schedule: a
    resource policy is regional, and a policy in another region is refused at
    apply, so the caller passes null rather than a policy that cannot attach.
  EOT
  type        = string
  default     = null

  validation {
    condition     = var.journal_snapshot_policy == null || can(regex("^projects/[^/]+/regions/[^/]+/resourcePolicies/[^/]+$", coalesce(var.journal_snapshot_policy, "-")))
    error_message = "journal_snapshot_policy must be a resource policy id of the form projects/<project>/regions/<region>/resourcePolicies/<name>, or null."
  }

  validation {
    condition     = var.journal_snapshot_policy == null || can(regex("/regions/${var.region}/", coalesce(var.journal_snapshot_policy, "-")))
    error_message = "journal_snapshot_policy is in a different region from the node. A snapshot schedule attaches only to a disk in its own region, and the refusal would arrive at apply; pass null, or the schedule of ${var.region}."
  }
}

variable "boot_image" {
  description = <<-EOT
    The self-link of the image the node boots, pinned to one image.

    Named exactly, never through a family. A family is a moving pointer, and a
    deployment that trusts one trusts whoever last pushed to it — the same
    argument the registry makes for `immutable_tags` and Binary Authorization
    makes for digests. Here it is stronger, because there is no container
    runtime and therefore no admission controller between this value and a
    process on the hot path.

    The image is the other half of this module. Everything in §41.4 that lives
    below the kernel command line — isolcpus, huge pages, no swap, no container
    runtime — is built into it, and the startup script verifies rather than
    creates them. See README.md.
  EOT

  type = string

  validation {
    condition     = !can(regex("/family/", var.boot_image))
    error_message = "An image family is a moving pointer, not an immutable image. Name the image itself."
  }

  # The family check was the only one, and it admitted every short form
  # Compute Engine also accepts: `debian-12`, `debian-cloud/debian-12`,
  # `global/images/whatever`. Those resolve against a project the plan never
  # names — the *provider's* project for a bare name — so the value in the
  # tfvars stops identifying the image, and a node booting a general-purpose
  # image is caught only at boot, by the startup script finding a container
  # runtime. That is a refusal after the subnet, the identity and four IAM
  # bindings exist. This moves it to plan time, where the operator reads the
  # mistake instead of a node that came up quiet.
  #
  # Both spellings of a full self-link are admitted, because both are what the
  # API and `gcloud` hand back and refusing one would refuse a legitimate
  # value. The project segment is Google's own 6-30 rule and the image segment
  # is its RFC 1035 name rule.
  validation {
    condition     = can(regex("^(https://www\\.googleapis\\.com/compute/v1/)?projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/global/images/[a-z]([a-z0-9-]{0,61}[a-z0-9])?$", var.boot_image))
    error_message = <<-EOT
      boot_image must be a full image self-link — `projects/<project>/global/images/<image>`,
      optionally prefixed with `https://www.googleapis.com/compute/v1/`. A bare
      name or a partial URL resolves against a project this configuration never
      states, so it names a different image depending on who plans it; and this
      node has no admission controller between the image and the kernel, so the
      image reference is the whole of the identity check.
    EOT
  }
}

variable "node_count" {
  description = <<-EOT
    How many instances the group holds. Zero or one, per §41.4 — a single
    dedicated machine per region, or none while the node is only provisioned.

    Blue-green replacement does not need a second permanent instance: the
    update policy below surges one, proves it, and retires the old one. A
    standing pair is two machines holding venue sessions for the same cell,
    which is a duplicate-order problem rather than redundancy.
  EOT

  type    = number
  default = 1

  validation {
    # Zero is "provisioned, not running", and it was previously refused. That
    # refusal made a reviewable node and a billing node the same act: the only
    # way to see a node's real surface in a plan — subnet, identity, four IAM
    # bindings, template, health check, five firewall rules — was to start a
    # machine that then runs continuously whether or not anyone is reading it.
    # The `ignore_changes = [target_size]` below is what makes zero stable: an
    # operator's resize to one for a bounded soak is a deployment decision, not
    # drift for the next apply to undo.
    condition     = var.node_count >= 0 && var.node_count <= 2
    error_message = "An execution node group holds zero instances (provisioned, not running), one, or two only while a replacement is being observed."
  }
}

variable "shadow_mode" {
  description = <<-EOT
    Whether the node runs in shadow mode. True by default, and the default is
    the safe one.

    ADR 0020 step 3 requires a node to be observed before it takes sessions:
    "a node that takes venue sessions before it has been observed is the failure
    this whole ordering exists to avoid."

    Shadow mode here is not a flag the binary reads and could ignore. With it
    on, this module creates no venue egress rule and no venue-credential
    binding, so the node cannot open a venue session at all — it can reach the
    central plane and Google APIs and nothing else. Turning it off is what
    creates the path, which makes taking venue sessions a reviewed diff rather
    than a value in a config map.
  EOT

  type    = bool
  default = true
}

variable "venues" {
  description = <<-EOT
    The venues this node is configured for, keyed by venue identifier.

    Empty is not permitted and there is no default: `qip-edge-node` refuses to
    start with an empty `QIP_VENUES`, so a node deployed without this would
    boot, fail its preflight and restart for ever. The precondition in main.tf
    moves that to plan time.

    In shadow mode the node is configured for these venues and can reach none of
    them. That is the intended asymmetry: the deployment states what it would
    connect to, and the firewall still says no.

    The address ranges are not guessed here. They come from the venue's own
    connectivity documentation or from the extranet provider.
  EOT

  type = map(object({
    cidr = string
    port = number
  }))

  validation {
    condition = alltrue([
      for venue in var.venues : venue.cidr != "0.0.0.0/0" && venue.cidr != "::/0"
    ])
    error_message = "A venue range of the whole internet is not a venue range. Name the ranges the venue publishes."
  }

  validation {
    condition = alltrue([
      for venue in var.venues : venue.port > 0 && venue.port <= 65535
    ])
    error_message = "A venue port must be a port."
  }

  # The *keys* reach the node's init. `local.venue_ids` joins them with commas
  # and the template writes `QIP_VENUES=${venue_ids}` into an unquoted heredoc,
  # so a key carrying a newline writes a second environment entry into the
  # systemd EnvironmentFile and a key carrying `$(…)` runs as root at boot.
  # Nothing checked the keys until now: only `cidr` and `port` were, and the
  # key is the half that leaves Terraform's own type system. A comma is refused
  # too, because a key containing one splits into two venue ids the binary
  # believes were configured and this map never named.
  validation {
    condition = alltrue([
      for id in keys(var.venues) : can(regex("^[a-z0-9][a-z0-9-]{0,30}[a-z0-9]$", id))
    ])
    error_message = "A venue id is 2-32 characters of lower-case letters, digits and hyphens, starting and ending with a letter or digit. The ids are joined with commas into QIP_VENUES by an unquoted heredoc that writes the node's systemd EnvironmentFile, so a newline, a comma or a shell metacharacter in one is an injection into a file read as root."
  }
}

variable "central_plane_ranges" {
  description = <<-EOT
    Where the central plane is.

    Empty by default: a node that cannot reach the centre keeps working inside
    the envelope it already holds (ADR 0008), so a missing value here degrades
    the deployment rather than opening it.
  EOT

  type    = list(string)
  default = []

  validation {
    condition = alltrue([
      for range in var.central_plane_ranges : range != "0.0.0.0/0"
    ])
    error_message = "The central plane is not the whole internet."
  }
}

variable "google_apis_range" {
  description = <<-EOT
    The range the node reaches Google APIs on, for the one egress rule that
    permits it.

    The restricted VIP (199.36.153.4/30) by default — the same range the trust
    zones' Google-API egress rules name (`modules/trust-zones`), reached
    through the subnet's private Google access; the NetworkPolicies that once
    named it left with the chart (ADR 0024). Where a Private Service Connect endpoint
    exists instead (`modules/connectivity`), this is that endpoint's address as
    a /32, and the far end resolves Google API hostnames to it.
  EOT

  type    = string
  default = "199.36.153.4/30"

  validation {
    condition     = var.google_apis_range != "0.0.0.0/0"
    error_message = "Google's APIs are not the whole internet."
  }
}

variable "egress_bootstrap" {
  description = <<-EOT
    The Envoy bootstrap the node's proxy unit runs, as text: `modules/egress-proxy`
    publishes the one committed file for the Cloud Run sidecars and the root
    passes the same content here, so the node and the services cannot carry
    different allowlists.

    The dependency policy permits `serde` and `serde_json`, so
    `qip_transport::http` has no TLS stack and refuses the `https` scheme by
    name. Every outbound adapter in the binary therefore speaks to
    `http://127.0.0.1:910x`, and this bootstrap is what answers there. It
    must be a *reverse* proxy: `HttpRequest::encode` emits an origin-form
    request line and never `CONNECT`, so the destination is chosen by which
    listener the client connects to and cannot be named in the request.

    Required, with no default. A node with no proxy has no outbound HTTPS at
    all, and this module does not and must not solve that by adding TLS —
    that is a crypto dependency and an ADR, neither of which belongs here.
  EOT

  type = string

  validation {
    condition     = length(var.egress_bootstrap) > 1000 && strcontains(var.egress_bootstrap, "static_resources:")
    error_message = "The egress bootstrap is not an Envoy configuration. Pass `file(\"../egress/envoy.yaml\")` — the one committed bootstrap — not a path to it."
  }

  # This is the one template value that is *supposed* to be many lines, so no
  # character class can bound it and the heredoc that carries it is quoted
  # (`<<'QIP_EGRESS_BOOTSTRAP_EOF'`) precisely so the shell expands nothing
  # inside. What a quoted heredoc still cannot survive is its own terminator:
  # a bootstrap containing a line reading QIP_EGRESS_BOOTSTRAP_EOF ends the
  # `cat` early and everything after it is script, executed as root. So the
  # constraint that is expressible is the one that matters — the payload may
  # not name the delimiter — and it is checked as a substring rather than as a
  # line, because a delimiter reached by any spelling is a delimiter.
  validation {
    condition     = !strcontains(var.egress_bootstrap, "QIP_EGRESS_BOOTSTRAP_EOF")
    error_message = "The egress bootstrap contains the string QIP_EGRESS_BOOTSTRAP_EOF, which is the heredoc delimiter templates/startup.sh.tftpl writes it inside. A line matching the delimiter closes the heredoc, and everything after it is executed as root at boot instead of being written to envoy.yaml."
  }

  # `health` is the one listener that binds 0.0.0.0, so that Cloud Run's
  # sidecar startup probe — issued from outside the container's network
  # namespace — can reach it; a loopback bind there answers nothing and the
  # instance never starts. This one bootstrap is shared by both renderings
  # (this module's own doc comment above says so), so the node inherits that
  # bind whether or not its own check needs it.
  #
  # It does not need it, and is not weakened by carrying it. The node's
  # proxy unit is checked locally — "on the execution node the unit's health
  # check does the same", i.e. systemd on the same host — and
  # `google_compute_firewall.deny_ingress` in `main.tf` denies all inbound
  # from `0.0.0.0/0` except `var.health_port` (the binary's own health
  # endpoint, checked from Google's health-check ranges). Port 9900 is on no
  # allow list, so what stops a neighbour in the subnet reaching the wide
  # bind is the firewall, not the socket. Any listener other than `health`
  # binding wide would still be a mistake this validation exists to catch.
  validation {
    condition = alltrue([
      for line in regexall("- name: ([a-z-]+)\n\\s+address:\n\\s+socket_address: \\{ address: ([0-9.]+),", var.egress_bootstrap) :
      line[1] == "127.0.0.1" || line[0] == "health"
    ])
    error_message = "The egress bootstrap binds a listener other than `health` to something other than loopback. On the node every traffic listener must stay loopback: a proxy reachable from the network is a proxy every neighbour can reach. `health` is the sole named exception, and it is covered by the firewall instead."
  }
}

variable "egress_endpoints" {
  description = <<-EOT
    The addresses the binary's outbound adapters are configured with, keyed
    by listener name, from `modules/egress-proxy`. Every value is
    `http://127.0.0.1:<port>`, and the validation refuses anything else: an
    `https` endpoint is an adapter that refuses at construction, and an
    address off the machine is a proxy this node was never given a rule to
    reach.
  EOT

  type = map(string)

  validation {
    condition     = alltrue([for endpoint in values(var.egress_endpoints) : startswith(endpoint, "http://127.0.0.1:")])
    error_message = "Every egress endpoint is http://127.0.0.1:<port>. `qip_transport::http` refuses https by name, and the proxy lives on this machine."
  }

  # A second block rather than a conjunct, for the reason `boot_image`'s two
  # blocks are two: the check above should keep saying what it says — the
  # scheme and the host are wrong — and this should say what it says, which is
  # about a value that has the right prefix and is still not an address.
  #
  # The prefix was the whole check, and a prefix bounds nothing after it. The
  # `gcp` entry is interpolated into the script's closing
  # `log "… egress on ${egress_endpoint} …"`, a double-quoted shell word that
  # still expands `$(…)`, so `http://127.0.0.1:9101$(id > /tmp/x)` passed and
  # ran as root at boot. Anchoring the far end is what makes the prefix a
  # check. The port is bounded rather than free because `[0-9]*` would admit
  # the empty string and `[0-9]+` the whole of a numeric injection.
  validation {
    condition     = alltrue([for endpoint in values(var.egress_endpoints) : can(regex("^http://127\\.0\\.0\\.1:[0-9]{1,5}$", endpoint))])
    error_message = "Every egress endpoint is exactly http://127.0.0.1:<port> with nothing after the port. The value is interpolated into a shell command in the node's startup script, so a trailing command substitution is a root shell rather than an address."
  }

  validation {
    condition     = contains(keys(var.egress_endpoints), "gcp")
    error_message = "The egress endpoints name no `gcp` listener, which is the one QIP_GCP_ENDPOINT is configured from."
  }
}

# There is no `capital_envelope_secret_id` any more. The node verifies what
# the centre signs against the trust bundle (ADR 0110), and `qip-edge-node`
# refuses to start holding the shared HMAC key beside it.

variable "trust_bundle_path" {
  description = <<-EOT
    Where the node's boot image carries the committed trust bundle (ADR 0110):
    `/etc/qip/trust/<file>`, from `infrastructure/trust/` by way of the
    attested qip-edge-node image. Required: the node verifies policy frames,
    halts and grants against nothing else.
  EOT

  type     = string
  nullable = false

  validation {
    # Unquoted into node.env and quoted into a `[ -r … ]` test: a fixed
    # directory and a file name of the bundle's own character set.
    condition     = can(regex("^/etc/qip/trust/[a-z0-9-]+\\.json$", var.trust_bundle_path))
    error_message = "trust_bundle_path is /etc/qip/trust/<name>.json, the directory the image carries infrastructure/trust/ at."
  }
}

variable "google_tls_roots_path" {
  description = "Where the boot image carries the pinned Google roots the node authenticates CA Service against (ADR 0112): `/etc/qip/trust/<file>.pem`."
  type        = string
  nullable    = false

  validation {
    condition     = can(regex("^/etc/qip/trust/[a-z0-9-]+\\.pem$", var.google_tls_roots_path))
    error_message = "google_tls_roots_path is /etc/qip/trust/<name>.pem."
  }
}

variable "workload_certificates" {
  description = <<-EOT
    The CA Service pool and template the node requests its mTLS workload
    certificate from (ADR 0112 §2), the lifetime it asks for, and the pool's
    CA certificates it verifies peers against. Required: every link the node
    owns is mutual TLS and there is no plaintext mode to fall back to.
    `ca_pool` and `certificate_template` are full resource names, by project
    id — the form the requester grant's IAM condition matches.
  EOT

  type = object({
    ca_pool              = string
    certificate_template = string
    lifetime_secs        = number
    trust_roots_pem      = string
  })
  nullable = false

  validation {
    condition = (
      can(regex("^projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/locations/[a-z0-9-]+/caPools/[A-Za-z0-9_-]+$", var.workload_certificates.ca_pool))
      && can(regex("^projects/[a-z][a-z0-9-]{4,28}[a-z0-9]/locations/[a-z0-9-]+/certificateTemplates/[A-Za-z0-9_-]+$", var.workload_certificates.certificate_template))
    )
    error_message = "workload_certificates names the CA pool and the certificate template by full resource name with a project id: projects/<id>/locations/<region>/caPools/<pool> and …/certificateTemplates/<template>. Both are written unquoted into node.env."
  }

  validation {
    condition     = var.workload_certificates.lifetime_secs >= 3600 && var.workload_certificates.lifetime_secs <= 86400 && floor(var.workload_certificates.lifetime_secs) == var.workload_certificates.lifetime_secs
    error_message = "workload_certificates.lifetime_secs is a whole number of seconds from an hour to a day (ADR 0112 §2: hours, not months)."
  }

  # Unknown until the CA exists, and then checked: the PEM reaches the script
  # base64-encoded, so its content cannot be shell syntax whatever it holds;
  # this refuses a value that is not a certificate at all.
  validation {
    condition     = strcontains(var.workload_certificates.trust_roots_pem, "-----BEGIN CERTIFICATE-----")
    error_message = "workload_certificates.trust_roots_pem is the CA pool's PEM certificates."
  }
}

variable "fencing_lease_path" {
  description = <<-EOT
    The fencing lease file the primary and the standby hold (`QIP_FENCING_LEASE`),
    or empty for a node with no standby. Required when `standby_enabled`: a
    standby with no lease is a second primary.

    What this is not, said because the variable reads as more than it is:
    `qip-edge-node`'s only lease store is a file, and its own start-up message
    says the file store is correct on one host only — a standby in another
    zone needs a store with a conditional write, which the tree does not have.
    ADR 0111's Spanner lease belongs to the fabric broker and this binary has
    no client for it. So a primary and a standby on two machines each hold a
    lease on their own disk, and this gate refuses the configuration that is
    certainly wrong (no lease) without making the one it admits safe. No
    environment enables a standby, and none should until the binary has a
    shared store this variable can name.
  EOT

  type     = string
  default  = ""
  nullable = false

  validation {
    condition     = var.fencing_lease_path == "" || can(regex("^/var/lib/qip/[a-z0-9_-]+(/[a-z0-9_-]+)*\\.json$", var.fencing_lease_path))
    error_message = "fencing_lease_path is a file under /var/lib/qip such as /var/lib/qip/fencing/lease.json, or empty."
  }

  validation {
    condition     = !var.standby_enabled || var.fencing_lease_path != ""
    error_message = "standby_enabled is true and fencing_lease_path is empty. A standby with no fencing lease boots as a second primary and both trade the cell; name the lease both nodes hold."
  }
}

variable "venue_credential_secret_id" {
  description = <<-EOT
    The Secret Manager secret holding the venue credential, when the deployment
    has one at all.

    Null by default, which is a node that is granted nothing. Naming it is not
    enough to make it readable — see `venue_credential_readable`.
  EOT

  type    = string
  default = null

  validation {
    # Null is the default and means "granted nothing"; the template renders the
    # empty string in that case and the `%{ if }` arm around the fetch is not
    # taken. Any other value is the second argument of a root-shell command
    # beside `project_id`, so it is bounded to Secret Manager's own name rule,
    # which holds no shell metacharacter. Refused
    # here rather than only where `venue_credential_bound` is true, because a
    # value that is safe only under a condition computed elsewhere is a value
    # nobody rechecks when the condition moves.
    condition     = var.venue_credential_secret_id == null || can(regex("^[A-Za-z0-9_-]{1,255}$", var.venue_credential_secret_id))
    error_message = "A Secret Manager secret id is 1-255 characters of letters, digits, underscore and hyphen, or null for a node that is granted none. It is passed to a command running as root in the node's startup script."
  }
}

variable "venue_credential_readable" {
  description = <<-EOT
    Whether the venue credential may be read at all in this environment.

    True only where the environment's ceiling could actually use the
    credential. False by default, and the root module computes it as a
    membership test over the three live rungs — never as a negation of
    `paper_trading`, which is true for `observation` and `advisory` too and so
    grants the credential to precisely the ceilings that are furthest from
    needing it. The root passes the same value to `modules/secrets`.

    This module deliberately does not accept the ceiling itself: an
    execution node that could name its own autonomy level would be a fourth
    place the paper-trading boundary is decided, and the boundary is worth more
    with three places than with four.

    The binding this gates additionally requires `shadow_mode = false`. A node
    nobody has observed yet has no business holding a credential it could
    authenticate with, whatever the environment's ceiling says.
  EOT

  type    = bool
  default = false
}

variable "evidence_bucket" {
  description = <<-EOT
    The write-once evidence bucket, when this node writes to it. Null by
    default, which grants nothing.

    Where it is set the node is granted object creation and nothing else — the
    same narrow role every other writer holds, for the reason `modules/evidence`
    gives: an append-only store whose writer can delete is a store nobody has
    deleted from yet.
  EOT

  type    = string
  default = null
}

variable "health_port" {
  description = "The port `qip-edge-node` serves its health surface on, and the only port anything may open to the node."
  type        = number
  default     = 8080

  validation {
    condition     = var.health_port > 0 && var.health_port <= 65535
    error_message = "A health port must be a port."
  }
}

variable "watchdog_seconds" {
  description = <<-EOT
    The systemd watchdog interval, or zero for no watchdog. Zero by default,
    and the default is an honest one rather than a cautious one.

    §41.4 asks for a watchdog. A watchdog is a contract with the supervised
    process: systemd expects `sd_notify(WATCHDOG=1)` within the interval and
    kills the process when it does not arrive. `qip-edge-node` sends no such
    notification today, so setting this against the current binary produces a
    kill and a restart every interval for ever — a supervision setting that
    turns a healthy process into a crash loop, which is worse than no watchdog
    because the console shows a unit systemd is diligently restarting.

    Set it when the image ships a binary that pings. Until then this module
    provides `Restart=always`, which is the half of §41.4's supervision line the
    current binary can actually honour.
  EOT

  type    = number
  default = 0

  validation {
    condition     = var.watchdog_seconds >= 0 && var.watchdog_seconds <= 300
    error_message = "A watchdog interval is between zero (off) and 300 seconds."
  }
}

variable "required_hugepages_gb" {
  description = <<-EOT
    How many gigabytes of huge pages the image must have preallocated before
    the node is allowed to serve.

    §41.4 requires preallocated huge pages and `mlockall`. Terraform cannot
    allocate a huge page; the kernel command line in the image does, and the
    startup script here refuses to start the unit when the machine came up
    without them. One gigabyte by default because that is the smallest amount
    that proves the image was built for this rather than picked up from a
    catalogue.
  EOT

  type    = number
  default = 1

  validation {
    condition     = var.required_hugepages_gb >= 1
    error_message = "Requiring zero huge pages is not a requirement. If the image genuinely does not preallocate them, that is an image to fix, not a check to disable."
  }
}

variable "create_egress_nat" {
  description = <<-EOT
    Whether this module creates the Cloud Router and NAT the node's egress
    leaves through. False by default.

    No other gateway carries this node, in the primary region or any other.
    `modules/network` has no NAT at all, and the one `modules/trust-zones`
    creates lists the zone subnetworks that declared external egress and
    nothing else, so it never translates this node's subnetwork. With this
    false the node therefore has no translated route to the internet: its
    venue rules permit a destination nothing can reach. That is right for the
    in-process simulated venue, which is the only venue a node runs today, and
    it is the thing to change — deliberately, here — for a venue that is on
    the public internet. The gateway this creates lists this node's
    subnetwork alone, so the venue path and the zones' controlled-egress path
    stay two gateways (SEC-016); `qip-acceptance`'s `security_controls` suite
    refuses a gateway that names a subnetwork its own module does not declare.

    This description said until 2026-10-04 that `modules/network` already
    provisioned a NAT covering the primary region and that a second one there
    would be refused at apply. `modules/network`'s own header says it has
    none, so a primary-region node configured as that sentence advised had no
    gateway and no route to any venue, and the description told its operator
    it had both.

    False is also the closed default. With no NAT and no external address, the
    node's only routes off the machine are the ones the firewall rules below
    name explicitly, and everything else fails to connect rather than leaving.
  EOT

  type    = bool
  default = false
}

variable "labels" {
  type    = map(string)
  default = {}
}

variable "default_pricing" {
  description = <<-EOT
    How every strategy this node deploys prices its intents, written into
    `node.env` as `QIP_DEFAULT_PRICING`.

    Two forms and no others: `marketable`, which prices at the touch, and
    `rest-at-mid:<seconds>`, which rests at mid and withdraws after that many
    seconds. Empty is the default and is the same as unset — the node deploys
    no strategy and says so at start-up.

    Written even when empty, on purpose. An optional variable no deployment
    sets is a capability no environment can select: the binary takes its
    fallback, the node is healthy, and nothing anywhere says the feature is
    off. The key being present with an empty value is what makes the choice
    reviewable in the tfvars rather than invisible.
  EOT

  type    = string
  default = ""

  validation {
    condition = var.default_pricing == "" || var.default_pricing == "marketable" || (
      startswith(var.default_pricing, "rest-at-mid:")
      && can(tonumber(trimprefix(var.default_pricing, "rest-at-mid:")))
    )
    error_message = <<-EOT
      default_pricing must be "", "marketable", or "rest-at-mid:<seconds>"
      with a whole number of seconds — `rest-at-mid:30`, not `rest-at-mid:30s`.
      The node refuses anything else at start-up; refusing it here means the
      operator reads the mistake instead of a node that came up quiet.
    EOT
  }
}

variable "venue_quote_limits" {
  description = <<-EOT
    Each venue's own message limits, written into `node.env` as
    `QIP_VENUE_QUOTE_LIMITS` (R12-EXEC-5075, owner decision 33.113):
    `<venue>=<burst>:<per second>:<withdrawal reserve>:<narrowed reserve>:<messages per trade>:<window>:<ratio interval ms>`,
    comma-separated, the form `qip_edge_node::quote_limits` reads.

    Empty is the default and the same as unset: every venue keeps the cell's
    fallback ceiling, and the message-to-trade ratio narrows quoting and
    refuses nothing, which the node says at start-up ("awaiting
    QIP_VENUE_QUOTE_LIMITS"). Stated, both limits refuse before the gateway
    is called. Written even when empty, for the reason `default_pricing`
    gives. The figures themselves live in the environment's tfvars.
  EOT

  type    = string
  default = ""

  validation {
    # Interpolated into the unquoted heredoc that writes node.env, so the
    # character class is the injection guard as well as the form check, as
    # `strategy_plan_path` explains.
    condition = var.venue_quote_limits == "" || alltrue([
      for entry in split(",", var.venue_quote_limits) :
      can(regex("^[A-Za-z0-9._-]+=[0-9]+(:[0-9]+){6}$", entry))
    ])
    error_message = <<-EOT
      venue_quote_limits must be "" or comma-separated
      `<venue>=<burst>:<per second>:<withdrawal reserve>:<narrowed reserve>:<messages per trade>:<window>:<ratio interval ms>`
      entries of whole numbers, with no spaces — for example
      `simulated-1=2048:1024:256:1024:32:256:60000`. The node refuses anything
      else at start-up; refusing it here puts the mistake in the plan.
    EOT
  }

  validation {
    condition = var.venue_quote_limits == "" || alltrue([
      for entry in split(",", var.venue_quote_limits) :
      contains(keys(var.venues), split("=", entry)[0])
    ])
    error_message = <<-EOT
      venue_quote_limits names a venue that is not a key of `venues`. The
      binary refuses a limit that would bind nothing while reading as one;
      name the venue in `venues` or remove the entry.
    EOT
  }

  validation {
    # Owner decision 33.113: the ratio interval is never below 1,000 ms. A
    # shorter interval forgets a burst of untraded messages sooner, so the
    # ratio refuses less; the floor keeps a typo from easing the limit.
    condition = var.venue_quote_limits == "" || alltrue([
      for entry in split(",", var.venue_quote_limits) :
      try(tonumber(element(split(":", entry), 6)) >= 1000, false)
    ])
    error_message = "venue_quote_limits states a ratio interval below 1000 ms, which owner decision 33.113 refuses."
  }
}

variable "strategy_plan_path" {
  description = <<-EOT
    The file the node reads its compiled strategy plan from, written into
    `node.env` as `QIP_STRATEGY_PLAN_PATH`.

    Empty is the default and the same as unset: the payload names a plan by
    digest and the node has no bytes to check it against, so it deploys
    nothing. Written even when empty, for the reason `default_pricing` gives.
  EOT

  type    = string
  default = ""

  validation {
    # The path is interpolated into the unquoted heredoc that writes node.env
    # (`grep -n 'QIP_STRATEGY_PLAN_PATH' templates/startup.sh.tftpl`; this
    # comment gave line numbers until 2026-09-06 and they were five lines stale
    # by then). `startswith("/")` alone
    # admitted a value containing a newline, which writes a second variable
    # nobody reviewed, and one containing $(...) or a backtick, which the shell
    # expands as root at boot. A character class, not just a prefix.
    condition     = var.strategy_plan_path == "" || can(regex("^/[A-Za-z0-9._/-]*$", var.strategy_plan_path))
    error_message = <<-EOT
      strategy_plan_path must be absolute and may contain only letters, digits,
      dot, underscore, dash and slash. The node's working directory is
      systemd's, so a relative path resolves somewhere nobody chose; and the
      value is written verbatim into node.env by an unquoted heredoc, so a
      newline or a command substitution in it is an injection, not a path.
    EOT
  }
}

variable "strategy_plan_content" {
  description = <<-EOT
    The compiled strategy plan's bytes, written at boot to
    `strategy_plan_path` (mode 0444) before the node starts, so the path
    `QIP_STRATEGY_PLAN_PATH` names is a file that exists (decisions 33.203 and
    33.487). Empty is the default: no file is written and the node reads
    whatever is already at the path, which on a node that sets no path is
    nothing. Passed base64, so no character of it reaches the shell as
    syntax. Set, it needs `strategy_plan_path`: a plan with nowhere to be
    written is refused rather than dropped.
  EOT

  type    = string
  default = ""

  validation {
    condition     = var.strategy_plan_content == "" || var.strategy_plan_path != ""
    error_message = "strategy_plan_content is set and strategy_plan_path is empty; the plan has nowhere to be written, and the node would deploy nothing while the plan reads as shipped. Name the path or drop the content."
  }

  validation {
    # The startup script rides in instance metadata, which is bounded; a plan
    # past this is a different delivery, not a larger value.
    condition     = length(var.strategy_plan_content) <= 65536
    error_message = "strategy_plan_content is longer than 65536 bytes; a plan that large cannot ride the startup script."
  }
}

variable "venue_tape_path" {
  description = <<-EOT
    The file the node reads its committed simulated-venue tape from, written
    into `node.env` as `QIP_VENUE_TAPE_PATH` (R12-MESH-1166). Empty is the
    default and the same as unset: the simulated venue rests no book beyond
    what its own tests seed. Written even when empty, for the reason
    `default_pricing` gives.
  EOT

  type    = string
  default = ""

  validation {
    condition     = var.venue_tape_path == "" || can(regex("^/[A-Za-z0-9._/-]*$", var.venue_tape_path))
    error_message = "venue_tape_path must be absolute and may contain only letters, digits, dot, underscore, dash and slash; it is written verbatim into node.env by an unquoted heredoc, so a newline or a command substitution in it is an injection, not a path."
  }
}

variable "venue_tape_content" {
  description = <<-EOT
    The committed venue tape's bytes, written at boot to `venue_tape_path`
    (mode 0444) before the node starts, so the path `QIP_VENUE_TAPE_PATH`
    names exists (R12-MESH-1166). Empty writes nothing. Passed base64, so no
    character of it reaches the shell as syntax. Set, it needs
    `venue_tape_path`: a tape with nowhere to be written is refused.
  EOT

  type    = string
  default = ""

  validation {
    condition     = var.venue_tape_content == "" || var.venue_tape_path != ""
    error_message = "venue_tape_content is set and venue_tape_path is empty; the tape has nowhere to be written, and the node would run with no market source while the tape reads as shipped. Name the path or drop the content."
  }

  validation {
    condition     = length(var.venue_tape_content) <= 65536
    error_message = "venue_tape_content is longer than 65536 bytes; a tape that large cannot ride the startup script."
  }
}

variable "listing_register_path" {
  description = <<-EOT
    The file the node reads its opt-in listing register from, written into
    `node.env` as `QIP_LISTING_REGISTER_PATH` (ADR 0220 decision 3,
    R12-MESH-1166). Empty is the fail-closed gateway that admits no listing.
  EOT

  type    = string
  default = ""

  validation {
    condition     = var.listing_register_path == "" || can(regex("^/[A-Za-z0-9._/-]*$", var.listing_register_path))
    error_message = "listing_register_path must be absolute and may contain only letters, digits, dot, underscore, dash and slash; it is written verbatim into node.env by an unquoted heredoc, so a newline or a command substitution in it is an injection, not a path."
  }
}

variable "listing_register_content" {
  description = <<-EOT
    The committed listing register's bytes, written at boot to
    `listing_register_path` (mode 0444) before the node starts (ADR 0220
    decision 3, R12-MESH-1166). Empty writes nothing. Passed base64, so no
    character of it reaches the shell as syntax. Set, it needs
    `listing_register_path`: a register with nowhere to be written is refused.
  EOT

  type    = string
  default = ""

  validation {
    condition     = var.listing_register_content == "" || var.listing_register_path != ""
    error_message = "listing_register_content is set and listing_register_path is empty; the register has nowhere to be written, and the node would list nothing while the register reads as shipped. Name the path or drop the content."
  }

  validation {
    condition     = length(var.listing_register_content) <= 65536
    error_message = "listing_register_content is longer than 65536 bytes; a register that large cannot ride the startup script."
  }
}

variable "cross_region_mirror_path" {
  description = <<-EOT
    The file the node reads its §31.1 cross-region mirror declaration from,
    written into `node.env` as `QIP_CROSS_REGION_MIRROR_PATH`.

    Empty is the default and the same as unset: every venue this node trades
    sits in the node's own region, every hop composes a transport edge, and a
    cycle crossing a region boundary would be refused whole. That is the state
    every node has run in. Written even when empty, for the reason
    `default_pricing` gives.

    Set, the file names which of the node's venues are abroad, the measured
    round trip to each region it names, and the inventory band and dislocation
    threshold this region mirrors each instrument under. The binary refuses it
    at start-up — before a port is bound — if it places a venue the node may
    not trade, places one in the node's own region, places a venue in a region
    it measures no round trip to, or measures a round trip to a region holding
    no venue. It can never widen what the node reaches: `venues` is the only
    list that decides that.
  EOT

  type    = string
  default = ""

  validation {
    # Same heredoc-injection reasoning as `strategy_plan_path`: the value is
    # interpolated unquoted into node.env, so a newline writes a second
    # variable nobody reviewed and a `$(...)` or a backtick is expanded as root
    # at boot. A character class, not just a prefix.
    condition     = var.cross_region_mirror_path == "" || can(regex("^/[A-Za-z0-9._/-]*$", var.cross_region_mirror_path))
    error_message = <<-EOT
      cross_region_mirror_path must be absolute and may contain only letters,
      digits, dot, underscore, dash and slash. The node's working directory is
      systemd's, so a relative path resolves somewhere nobody chose; and the
      value is written verbatim into node.env by an unquoted heredoc, so a
      newline or a command substitution in it is an injection, not a path.
    EOT
  }
}

variable "peer_mesh" {
  description = <<-EOT
    The peer Reflex Mesh this node joins (ADR 0116), written into `node.env`
    as `QIP_PEER_MESH_LISTEN`, `QIP_PEER_MESH_PEERS` and, when stated,
    `QIP_PEER_MESH_CLOCK_BOUND_MS`.

    Null is the default and the same as unset: the binary announces that it
    coordinates with no other cell directly, a cross-region cycle reaches it
    only through the centre, and the peer saga (origination, reservation,
    FIRE, fill and unwind — R12-MESH-5063, 5065, 5070, 10112) runs on no
    deployed node. Null rather than an empty map, because `qip-peer-link`
    refuses a mesh naming no peer and a map that renders the variables empty
    would stop the node at start rather than leave the mesh off.

    Set, `peers` names every other node this one coordinates with, each by
    its cell id — the peer's own `node_id`, which its frames carry — and the
    module binds that cell to the DNS name of the certificate CA Service
    issues the peer's node (its `qip-exec-<cell>-<environment>` service
    account as a DNS name, ADR 0112: the link is mutual TLS off-host, and
    the binary refuses a plaintext mesh anywhere but loopback in a `local`
    deployment), and by a **stable** internal
    address and port. Stable is the word that keeps this null today: a
    managed instance group's machine has no fixed address — the update
    policy surges a replacement beside the old machine, so a reserved
    `network_ip` on the template would refuse the surge — and this module
    creates nothing that fronts a node with one. A deployment that joins two
    nodes states here the address of whatever fronts each peer, and that is
    billed infrastructure the owner declined for now (decision 5 of
    2026-10-25). The module opens the firewall both ways for exactly the
    peers named and nothing else.

    `listen_port` is the port this node accepts peers on, bound on every
    interface — the node has no external address, so "every interface" is
    its own subnet. `clock_bound_ms` is the widest clock disagreement at
    which the node joins an epoch with a peer, offset plus half the measured
    round trip; null leaves the binary's own default, which is tight enough
    for one metro and refuses a cross-region pair until a wider bound is
    stated out loud here.
  EOT

  type = object({
    listen_port    = number
    clock_bound_ms = optional(number)
    # R12-MESH-1073: this node's own stable internal address, the one every
    # peer names it by. Null fronts nothing and the node is reachable only
    # at whatever address its group's machine was handed.
    front_address = optional(string)
    peers = map(object({
      address = string
      port    = number
    }))
  })

  default = null

  # Every condition below is a conditional and not `null || ...`: Terraform's
  # `||` evaluates both operands, so the attribute read on the right would
  # fail on the null default before the left could excuse it.
  validation {
    # Between one and qip_peer::MAX_EDGE_PEERS (64) peers, as the binary's
    # own `PeerSettings::validate` demands; refused here so that a mesh the
    # node would refuse at start is refused at plan.
    condition     = var.peer_mesh == null ? true : (length(var.peer_mesh.peers) >= 1 && length(var.peer_mesh.peers) <= 64)
    error_message = "peer_mesh.peers must name between one and 64 peers; a mesh naming none coordinates nothing and the node refuses it at start. Leave peer_mesh null for a node with no peers."
  }

  validation {
    # A node is not its own peer. The binary refuses the entry; this moves
    # the refusal to plan time, where the map is written.
    condition     = var.peer_mesh == null ? true : !contains(keys(var.peer_mesh.peers), var.node_id)
    error_message = "peer_mesh.peers names this node (node_id) as its own peer. A node is not its own peer; name the other nodes only."
  }

  validation {
    # Each peer key is a cell id — the peer node's own node_id, held to the
    # same shape as `node_id` above — because the module binds it to the
    # certificate its node's service account is issued
    # (`qip-exec-<cell>-<environment>`, lane B108) and the frames that peer
    # sends name it. Every value here is interpolated unquoted into node.env,
    # so the character class is also the control against a second line or a
    # command substitution as root. The length bound is the service account
    # id's: a key longer than that names a peer whose node could never exist.
    condition = var.peer_mesh == null ? true : alltrue([
      for cell in keys(var.peer_mesh.peers) :
      can(regex("^[a-z][a-z0-9-]{1,26}[a-z0-9]$", cell)) && length("qip-exec-${cell}-${var.environment}") <= 30
    ])
    error_message = "Each peer_mesh.peers key must be the peer node's cell id, shaped like node_id (lower case, starting with a letter, letters, digits and hyphens), short enough that qip-exec-<cell>-<environment> is a service account id of at most 30 characters: the module binds the cell to that account's certificate name."
  }

  validation {
    # The binary parses `host:port` as an ip:port socket address and
    # refuses a hostname, so the module refuses one too rather than
    # rendering a line the node cannot read.
    condition = var.peer_mesh == null ? true : alltrue([
      for peer in values(var.peer_mesh.peers) :
      can(cidrnetmask("${peer.address}/32")) && peer.port >= 1 && peer.port <= 65535 && floor(peer.port) == peer.port
    ])
    error_message = "Each peer_mesh.peers entry needs an IPv4 address literal and a port in 1..65535; the binary reads the peer as ip:port and refuses a hostname."
  }

  validation {
    # A peer is another execution node in this platform's own network, so
    # its address is private (RFC 1918) by construction, and the module
    # refuses any other. This is what keeps the egress rule the mesh opens
    # inside the proxy's control: a public peer address would be a route to
    # the internet that bypasses the proxy, which `qip-acceptance`'s egress
    # suite forbids every node rule — and the suite admits the mesh rule's
    # destination shape on the strength of this check.
    condition = var.peer_mesh == null ? true : alltrue([
      for peer in values(var.peer_mesh.peers) :
      can(regex("^(10\\.|192\\.168\\.|172\\.(1[6-9]|2[0-9]|3[01])\\.)", peer.address))
    ])
    error_message = "Each peer_mesh.peers address must be a private IPv4 address (10/8, 172.16/12 or 192.168/16): a peer is another execution node in this network, and a public address would open an egress route around the proxy."
  }

  validation {
    # The front address is rendered into a forwarding rule and named by every
    # peer as ip:port, so it is an IPv4 literal; its place in this node's own
    # subnet is a precondition on the reservation, where the subnet is known.
    condition     = var.peer_mesh == null ? true : var.peer_mesh.front_address == null ? true : can(regex("^(10|172|192)\\.[0-9]{1,3}\\.[0-9]{1,3}\\.[0-9]{1,3}$", var.peer_mesh.front_address)) && can(cidrnetmask("${var.peer_mesh.front_address}/32"))
    error_message = "peer_mesh.front_address must be a private IPv4 address literal inside this node's subnet, or null to front nothing."
  }

  validation {
    condition     = var.peer_mesh == null ? true : (var.peer_mesh.listen_port >= 1 && var.peer_mesh.listen_port <= 65535 && floor(var.peer_mesh.listen_port) == var.peer_mesh.listen_port)
    error_message = "peer_mesh.listen_port must be a whole number in 1..65535."
  }

  validation {
    # SEC-019: the mesh opens its listen port inbound and the peers' ports
    # outbound, and neither may be a remote-administration port. The
    # acceptance suite reads every allow rule for 22 and 3389; a mesh on one
    # of them would be a shell port open to a peer address.
    condition     = var.peer_mesh == null ? true : (!contains([22, 3389], var.peer_mesh.listen_port) && alltrue([for peer in values(var.peer_mesh.peers) : !contains([22, 3389], peer.port)]))
    error_message = "peer_mesh may not use port 22 or 3389 for the listen port or a peer: those are remote-administration ports, and the mesh is not an administration path."
  }

  validation {
    # The binary's own bounds (qip_peer_link::MAX_CLOCK_BOUND): zero joins
    # nothing and a bound past a second lets two regions disagree about
    # whether an epoch is live for a material fraction of it.
    condition     = var.peer_mesh == null ? true : var.peer_mesh.clock_bound_ms == null ? true : (var.peer_mesh.clock_bound_ms >= 1 && var.peer_mesh.clock_bound_ms <= 1000 && floor(var.peer_mesh.clock_bound_ms) == var.peer_mesh.clock_bound_ms)
    error_message = "peer_mesh.clock_bound_ms must be a whole number of milliseconds in 1..1000, or null for the binary's default; the node refuses anything else at start."
  }
}

variable "region_allocation" {
  description = <<-EOT
    The ceiling on the capital this node may hold in reservation across all
    its strategies, written into `node.env` as `QIP_REGION_ALLOCATION`. The
    node opens unfunded under it and funds its region table only from the
    share the centre ships (ADR 0039); the ceiling bounds the share.

    Required, with no default, because a default is a number nobody chose.
    `qip-edge-node` refuses to start without it (ADR 0008: a cell that has
    lost the centre still refuses its own second proposal, and it can only do
    that against a per-region allocation it was given at assembly). Zero is
    refused by the binary as well: "send nothing" is what the halt flag is
    for, and an allocation of zero that starts a node is a control that reads
    as protection and is not.
  EOT

  type = string

  validation {
    # Same heredoc-injection reasoning as `strategy_plan_path`: this is
    # interpolated unquoted into node.env, so the shape is a character class,
    # not a parse. A plain decimal with an optional fraction and nothing else.
    condition     = can(regex("^[0-9]+(\\.[0-9]+)?$", var.region_allocation)) && var.region_allocation != "0" && !can(regex("^0+(\\.0+)?$", var.region_allocation))
    error_message = <<-EOT
      region_allocation must be a positive decimal such as "250000.50" — digits,
      an optional fraction, nothing else. It is written verbatim into node.env by
      an unquoted heredoc, so any other character is an injection rather than a
      number; and zero is refused because a node that can reserve nothing should
      be halted, not started.
    EOT
  }
}

variable "standby_enabled" {
  description = <<-EOT
    Whether a standby node is provisioned in a different zone for reflex
    promotion (GCP-043).

    False by default. When true, this module creates a standby instance group
    manager in a different zone within the same region, configured with
    identical machine type, boot image, and firewall posture as the primary,
    and both nodes are started holding `fencing_lease_path` under their own
    role (`QIP_NODE_ROLE`) and name. Promotion is `qip-edge-node`'s
    `standby.rs`: the standby promotes only when the holder's lease has lapsed
    by a margin, every venue reports the old session ended, and its swap to the
    next epoch lands. Nothing listens on port 9443 and nothing monitors the
    primary over the network; the lease record is the only signal. Its store
    is a file, correct on one host only — see `fencing_lease_path`.
  EOT

  type    = bool
  default = false
}

variable "standby_zone" {
  description = <<-EOT
    The zone the standby node runs in, used only when standby_enabled is true.

    Must be in the same region as var.zone but in a different zone for
    geographic diversity. This supports the reflex standby promotion described
    in GCP-043.
  EOT

  # Null unless a standby is enabled. It was required with no default, which
  # made every caller that never enables a standby (the root module among
  # them) fail `terraform validate` on an input it would never read.
  type    = string
  default = null

  validation {
    condition     = !var.standby_enabled || var.standby_zone != null
    error_message = "standby_zone is required when standby_enabled is true: a standby with no zone has nowhere to run."
  }

  # `try`, not a conditional, around the function: `qip-acceptance`'s
  # terraform_plan suite refuses a null-guarded validation that hands the
  # value whole to an unwrapped function, because the `||` form of that guard
  # killed `modules/network`'s plan in three environments. `false` on error
  # keeps the refusal closed.
  validation {
    condition     = var.standby_zone == null || try(startswith(var.standby_zone, "${var.region}-"), false)
    error_message = "The standby zone must be in the region: a standby in ${var.region} with a zone elsewhere is a node whose subnet and instance group are in different places."
  }

  validation {
    # No null guard needed: `null != var.zone` is true, and `!=` takes a null.
    condition     = var.standby_zone != var.zone
    error_message = "The standby zone must differ from the primary zone for geographic diversity."
  }
}

variable "standby_subnet_cidr" {
  description = <<-EOT
    The standby node's own subnet range, used only when standby_enabled is true.

    Must not overlap the primary node's subnet, any trust zone's range, or
    another region's node subnet. Like subnet_cidr, this provides a separate
    range so firewall rules targeting a subnet and tag describe the standby
    unambiguously.
  EOT

  # Null unless a standby is enabled, for the same reason as standby_zone.
  type    = string
  default = null

  validation {
    condition     = !var.standby_enabled || var.standby_subnet_cidr != null
    error_message = "standby_subnet_cidr is required when standby_enabled is true: the standby's subnet is created from it."
  }

  validation {
    condition     = var.standby_subnet_cidr == null ? true : can(cidrhost(var.standby_subnet_cidr, 0))
    error_message = "The standby subnet CIDR must be a valid CIDR block such as 10.41.1.0/24."
  }
}

variable "ledger_read_address" {
  description = <<-EOT
    The ledger's read API address, or null for no path to it (decisions 33.517,
    33.518 and 33.523). When set, one egress rule admits TCP to this single
    address on `ledger_read_port` from this node's tag and nothing wider: the
    node's `qip-edge-node ledger-read` is how a person reads the ledger without a
    key on their machine, and the node's egress is otherwise denied, so without
    this rule that read times out. A /32 by construction: the address is one
    IPv4 address, and an address with a prefix length is refused.
  EOT
  type        = string
  default     = null

  validation {
    condition     = var.ledger_read_address == null ? true : can(regex("^(10\\.[0-9]{1,3}|192\\.168|172\\.(1[6-9]|2[0-9]|3[01]))\\.[0-9]{1,3}\\.[0-9]{1,3}$", var.ledger_read_address)) && !strcontains(var.ledger_read_address, "/")
    error_message = "ledger_read_address is one private IPv4 address (10/8, 172.16/12 or 192.168/16) with no prefix length: the rule admits that machine alone, and a range would admit whatever else is in it."
  }
}

variable "ledger_read_port" {
  description = "The ledger read API's port (qip-ledgerd's listen_port, 8090 by default). Used only when ledger_read_address is set."
  type        = number
  default     = 8090
  nullable    = false

  validation {
    condition     = var.ledger_read_port == floor(var.ledger_read_port) && var.ledger_read_port > 1024 && var.ledger_read_port < 65536
    error_message = "ledger_read_port is a whole port from 1025 to 65535."
  }
}

variable "fabric_token_secret_id" {
  description = <<-EOT
    The node's fabric token secret (R12-SEC-9128, decision 33.331),
    `qip-fabric-token-<node_id>-<environment>`, which `modules/secrets`
    creates, or null for none. This module grants `secretAccessor` on it to
    this node's service account and to nothing else, and the startup script
    fetches it to the tmpfs at 0400. The secret's first version is a release
    act; until it exists the fetch fails and the node does not start.

    Separate from `fabric` on purpose (decision 33.338): the token, its grant
    and its fetch are provisioned while the node has no routable path to the
    broker, so `fabric` stays null and no `QIP_FABRIC_*` line points the node
    at an address it cannot reach.
  EOT
  type        = string
  default     = null

  validation {
    condition     = var.fabric_token_secret_id == null ? true : can(regex("^qip-fabric-token-[a-z0-9-]{1,200}$", var.fabric_token_secret_id))
    error_message = "fabric_token_secret_id names the node's own qip-fabric-token-<node> secret; it is substituted into a root-run startup script, so nothing else is admitted."
  }
}

variable "mesh_token_secret_id" {
  description = <<-EOT
    The node's mesh token secret (decision 33.343),
    `qip-mesh-token-<node_id>-<environment>`, which `modules/secrets`
    creates, or null for none. This module grants `secretAccessor` on it to
    this node's service account and to nothing else. qip-api holds only the
    token's sha256 and refuses a lane request whose token is not the one for
    the path's cell, so the token is what binds this node's lane to its
    cell; the IAM invoker check admits the node to Cloud Run and says nothing
    about which cell is asking. The secret's first version is a release act.

    Not yet fetched by the startup script. The fetch line and
    `QIP_MESH_TOKEN_FILE` arrive with the release patch that points the node
    at the centre, because `node.env` is read literally by the manifest
    checks and a file named there with no centre to present it to is a
    setting nothing reads.
  EOT
  type        = string
  default     = null

  # Exactly this node's own name, not a prefix. A node granted a neighbour's
  # token could poll that neighbour's lane and acknowledge its inbox past
  # grants the neighbour never applied, which is the one thing the token
  # exists to stop. The try() keeps the comparison from being read as a
  # function handed the null this guards against.
  validation {
    condition     = var.mesh_token_secret_id == null ? true : try(var.mesh_token_secret_id == "qip-mesh-token-${var.node_id}-${var.environment}", false)
    error_message = "mesh_token_secret_id names this node's own qip-mesh-token-<node_id>-<environment> secret and no other; a node holding another cell's mesh token could read and acknowledge that cell's lane."
  }
}

variable "fabric" {
  description = <<-EOT
    The event-fabric broker this node produces to, or null for none. Set only
    where the node has a routable path to the broker (decision 33.338: the
    node is on the Reflex VPC, the broker on Fabric, and nothing joins them
    until the broker's Reflex interface exists). When set, node.env names the
    broker, the partition and the token's file as `QIP_FABRIC_TOKEN_FILE` --
    never the value -- and `fabric_token_secret_id` must be set too. The link
    is mutual TLS as well (ADR 0112): the token does not replace the
    certificate and the certificate does not replace it.
  EOT

  type = object({
    url       = string
    partition = optional(number, 0)
  })
  default = null

  validation {
    condition     = var.fabric == null ? true : can(regex("^https://([0-9]{1,3}\\.){3}[0-9]{1,3}:[0-9]{2,5}$", try(var.fabric.url, "")))
    error_message = "fabric.url is https://<IPv4 address>:<port> with no path: the broker's Reflex address (decision 33.338), which the node's egress rule admits as a /32. The node refuses anything else at start, and a plaintext fabric link is refused outside a developer's machine."
  }

  # The node's egress rule to the broker is this address as a /32, so the
  # address is held to the private network here, as a peer's is: a public
  # one would be a route out of the machine that holds the hot path.
  validation {
    condition     = var.fabric == null ? true : can(regex("^https://(10\\.|192\\.168\\.|172\\.(1[6-9]|2[0-9]|3[01])\\.)", try(var.fabric.url, "")))
    error_message = "fabric.url names a private IPv4 address (10/8, 172.16/12 or 192.168/16): the broker's Reflex interface. A public address would open an egress route around the proxy."
  }

  validation {
    condition     = var.fabric == null ? true : var.fabric_token_secret_id != null
    error_message = "fabric is set and fabric_token_secret_id is null; the node would name a broker with no token to present, and qip-edge-node refuses a fabric URL without one."
  }

  validation {
    condition     = var.fabric == null ? true : (try(var.fabric.partition, -1) >= 0 && floor(try(var.fabric.partition, -1)) == try(var.fabric.partition, -1))
    error_message = "fabric.partition is a whole, non-negative partition number."
  }
}

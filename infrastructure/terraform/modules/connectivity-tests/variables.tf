variable "project_id" {
  type = string
}

variable "environment" {
  type = string
}

variable "labels" {
  type    = map(string)
  default = {}
}

# The paths Network Intelligence Center checks (R12-GCP-10060). Each names
# its source and destination by instance self-link or IP address, the
# protocol and port, and what the platform intends: `reachable` for a path a
# workload needs, `unreachable` for a path the design forbids. The intent is
# carried as a label so a test whose result disagrees with it is visible in
# the console and to anything that reads the results.
variable "tests" {
  description = "Connectivity tests by name: source and destination (instance self-link or IP), protocol, destination port, and expect = reachable | unreachable."
  type = map(object({
    source_instance      = optional(string)
    source_ip            = optional(string)
    source_network       = optional(string)
    destination_instance = optional(string)
    destination_ip       = optional(string)
    destination_network  = optional(string)
    protocol             = string
    port                 = number
    expect               = string
    # `governed` when the source is what the rules under test govern: a tagged
    # instance, or a Cloud Run revision on Direct VPC egress. `advisory` when
    # it is only an address in a subnet (a reserved probe address), which no
    # tag-based firewall rule governs. Decision 33.452.
    evidence = optional(string, "governed")
  }))
  default  = {}
  nullable = false

  validation {
    condition     = alltrue([for t in values(var.tests) : contains(["reachable", "unreachable"], t.expect)])
    error_message = "Every connectivity test states expect = reachable or unreachable. A test with no intent reports a path and says nothing about whether it should exist."
  }

  validation {
    condition     = alltrue([for t in values(var.tests) : contains(["TCP", "UDP", "ICMP"], t.protocol)])
    error_message = "protocol is TCP, UDP or ICMP."
  }

  validation {
    condition     = alltrue([for t in values(var.tests) : t.port >= 1 && t.port <= 65535])
    error_message = "port is between 1 and 65535."
  }

  validation {
    # R12-GCP-10060 (decision 33.150): a source named by address alone is
    # ambiguous in a project with several VPCs, and Google analyses the path
    # from whichever network the address happens to resolve in, or refuses it.
    # An address names its network; an instance does not need to.
    condition     = alltrue([for t in values(var.tests) : t.source_ip == null || t.source_network != null])
    error_message = "A connectivity test whose source is an IP address names the source's network too (decision 33.150): source_ip needs source_network."
  }

  validation {
    condition     = alltrue([for t in values(var.tests) : t.destination_network == null || t.destination_ip != null])
    error_message = "destination_network qualifies destination_ip; it means nothing beside a destination instance."
  }

  validation {
    condition = alltrue([for t in values(var.tests) :
      (t.source_instance != null || t.source_ip != null) && (t.destination_instance != null || t.destination_ip != null)
    ])
    error_message = "Every connectivity test names a source and a destination, by instance or by IP."
  }

  validation {
    condition     = alltrue([for t in values(var.tests) : contains(["governed", "advisory"], t.evidence)])
    error_message = "evidence is `governed` or `advisory`."
  }

  validation {
    # Decision 33.452: a forbidden-path test is evidence only when its source
    # is what the rules govern. A test sourced from a bare address in a subnet
    # that expects `unreachable` would read as the rules holding when no tag
    # governs that address, and an answer of UNREACHABLE would be true whatever
    # the rules said. So an advisory source may only be expected to reach.
    condition     = alltrue([for t in values(var.tests) : !(t.evidence == "advisory" && t.expect == "unreachable")])
    error_message = "An advisory source cannot carry expect = unreachable (decision 33.452): a forbidden-path test is evidence only when its source is what the rules govern, a tagged instance or a Cloud Run revision on Direct VPC egress."
  }

  validation {
    # A set of tests that only proves what should work never notices a path
    # that opened which should not: at least one governed forbidden path is
    # checked whenever any governed test is declared. A suite made only of
    # advisory tests claims nothing about forbidden paths and is admitted as
    # what it is.
    condition = (
      length(var.tests) == 0
      || alltrue([for t in values(var.tests) : t.evidence == "advisory"])
      || anytrue([for t in values(var.tests) : t.expect == "unreachable" && t.evidence == "governed"])
    )
    error_message = "Declare at least one governed forbidden path (expect = unreachable, evidence = governed) beside the intended ones; a suite of only reachable paths cannot notice a path that should not exist."
  }
}

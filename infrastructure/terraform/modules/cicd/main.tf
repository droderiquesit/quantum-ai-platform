# The pipeline's identity.
#
# The pipeline needs to push images and move Cloud Run services, which means
# it needs credentials, which is the part that usually goes wrong. A service-account key
# in a repository secret is a credential that lives forever, is copied by
# anyone who can read the secret, and leaves no trace of which run used it.
#
# Workload identity federation replaces it with a token GitHub mints for a
# single job, exchanged for a short-lived Google credential. Nothing is stored
# and nothing outlives the run.
#
# The condition below is what makes that safe. Without an attribute condition,
# *any* GitHub repository in the world can present a valid GitHub OIDC token to
# this pool. The issuer proves the token came from GitHub Actions; it does not
# prove which repository ran.

resource "google_service_account" "ci" {
  project      = var.project_id
  account_id   = "qip-ci-${var.environment}"
  display_name = "qip pipeline (${var.environment})"
  description  = "Builds, pushes and deploys. Impersonated through workload identity federation; it has no key."
}

resource "google_iam_workload_identity_pool" "github" {
  project                   = var.project_id
  workload_identity_pool_id = "qip-github-${var.environment}"
  display_name              = "GitHub Actions (${var.environment})"
  description               = "Federates GitHub Actions OIDC tokens for the qip repository."
}

resource "google_iam_workload_identity_pool_provider" "github" {
  project                            = var.project_id
  workload_identity_pool_id          = google_iam_workload_identity_pool.github.workload_identity_pool_id
  workload_identity_pool_provider_id = "github"
  display_name                       = "GitHub OIDC"

  # Only this repository, and only from a branch of it.
  #
  # The comment here used to claim "only on a branch the deployment is allowed
  # from" beside a condition with no ref term in it at all — a control a
  # reviewer reads, believes, and therefore never checks. Worse, it claimed a
  # fork's pull request is refused because `assertion.repository` names the
  # fork: it does not. A pull request runs in *this* repository's context, so
  # the repository claim is this repository whoever opened it; what identifies
  # it is the ref, `refs/pull/<n>/merge`.
  #
  # So the ref term is real now, and it bounds the class of ref rather than
  # naming branches. `refs/heads/` admits every branch and refuses the two ref
  # classes nobody here authenticates from: `refs/pull/<n>/merge`, which is how
  # a pull request from anywhere reaches this pool, and `refs/tags/<t>`, which
  # anyone who can push a tag controls.
  #
  # It deliberately does not pin the default branch (`main` since
  # 2026-09-13; before that a `claude/...` branch, which is why this once
  # said "`main` and the default branch" as two things). deploy.yml's
  # automatic path is a `workflow_run`, whose token carries the default
  # branch, and would survive that — but infra.yml is `workflow_dispatch`,
  # dispatched against whatever branch the change being applied lives on, and a
  # two-branch allowlist would refuse every one of those with an audience error
  # naming neither the branch nor the list. Locking the pipeline out of GCP to
  # narrow a bound the block below already describes as intentionally wide is a
  # bad trade: `google_service_account.infra`'s comment states plainly that
  # anyone who can push a workflow file here can reshape dev, test and stage,
  # and prod is not applied from this pool at all.
  #
  # `attribute.ref` must stay in `attribute_mapping` below; a condition naming
  # an attribute the provider does not map is rejected at apply time.
  #
  # The actor terms (ADR 0718 decision 2, R12-SEC-10201) refuse a token whose
  # `actor` — the account that triggered the run — matches any of
  # `agent_markers.actor_patterns` in scripts/agent-policy.json, the same
  # patterns the workflows' guard step refuses. The guard is the first line
  # and can be edited out of a workflow by whoever can push one; this is the
  # second, which holds against an edited workflow. An agent that pushes as
  # its person carries that person's login and no marker, and is not refused
  # here or anywhere else in this repository: ADR 0718 decision 5 names that
  # as a residual rather than claiming to close it.
  attribute_condition = join(" && ", concat(
    [
      "attribute.repository == '${var.github_repository}'",
      "attribute.ref.startsWith('refs/heads/')",
    ],
    local.agent_actor_terms,
  ))

  # `attribute.workflow_file` is what every impersonation member below is
  # keyed on (decision 33.321). It is the workflow file the token's job ran,
  # read from `job_workflow_ref` (`<owner>/<repo>/.github/workflows/<file>@<ref>`),
  # and only when that is one of the bound files of this repository at
  # `refs/heads/<default_branch>`; any other token maps to `none`, which no
  # member names. The `workflow` claim is the file's `name:` line, which
  # whoever pushes a file chooses: until 2026-12-12 the members were keyed on
  # it, so a branch push of a new file declaring `name: infra` and
  # `id-token: write` minted the infrastructure account, guard or no guard.
  # It is no longer mapped, so nothing here can be keyed on it.
  attribute_mapping = {
    "google.subject"             = "assertion.sub"
    "attribute.repository"       = "assertion.repository"
    "attribute.ref"              = "assertion.ref"
    "attribute.job_workflow_ref" = "assertion.job_workflow_ref"
    "attribute.workflow_file"    = local.workflow_file_mapping
    "attribute.actor"            = "assertion.actor"
  }

  oidc {
    issuer_uri = "https://token.actions.githubusercontent.com"
  }
}

# The agent-actor refusal and the workflows each write-capable account may be
# reached from (ADR 0718 decisions 2 and 3, R12-SEC-10201), read from the one
# policy file the workflows' guard step reads, so the federation and the guard
# cannot name different agents.
locals {
  agent_policy = jsondecode(file("${path.module}/../../../../scripts/agent-policy.json"))

  # Each actor pattern as an RE2 match, case-insensitive like the guard's:
  # `*` is any run of characters and every other character is matched
  # literally (a bracket inside a class of its own, other punctuation inside
  # `[...]`), so `*[bot]` refuses `dependabot[bot]` and nothing that merely
  # contains `bot`.
  agent_actor_terms = [
    for pattern in local.agent_policy.agent_markers.actor_patterns :
    "!attribute.actor.matches('(?i)^${join("", [
      for character in regexall(".", pattern) :
      character == "*" ? ".*" : (
        can(regex("^[A-Za-z0-9_-]$", character)) ? character : (
          character == "]" ? "[]]" : "[${character}]"
        )
      )
    ])}$')"
  ]

  # The workflow files that impersonate each account, by path under
  # .github/workflows/ at the default branch (decision 33.321). Every
  # write-capable one is a workflow `dispatch_refused_for_agents` lists, so it
  # runs the guard step that refuses an agent before anything authenticates;
  # the preconditions below refuse a file the policy does not list.
  ci_workflows    = ["deploy.yml", "vendor.yml"]
  infra_workflows = ["drift.yml", "fleet.yml", "image.yml", "infra.yml"]
  plan_workflows  = ["plan.yml"]
  bound_workflows = concat(local.ci_workflows, local.infra_workflows, local.plan_workflows)

  # The CEL the provider maps `attribute.workflow_file` with: the bound file a
  # token's `job_workflow_ref` names exactly, at the default branch, else
  # `none`. A branch's own copy of a workflow, a new file carrying a bound
  # file's `name:`, and a bound file run from any other ref all map to
  # `none`. The repository and branch are validated to characters that
  # cannot close the quoted literal.
  workflow_file_mapping = join("", concat(
    [for file in local.bound_workflows : "assertion.job_workflow_ref == '${var.github_repository}/.github/workflows/${file}@refs/heads/${var.default_branch}' ? '${file}' : "],
    ["'none'"],
  ))

  judged_workflows = local.agent_policy.dispatch_refused_for_agents.workflows

  # What each impersonation member is keyed on, one key per bound file. The
  # members below are this key after the pool's name; the key is built here
  # so a plan can read it (the pool's name is unknown until apply), and
  # `terraform_data.impersonation_is_judged` carries it for the module's own
  # test.
  member_keys = {
    ci    = { for file in local.ci_workflows : file => "attribute.workflow_file/${file}" }
    infra = { for file in local.infra_workflows : file => "attribute.workflow_file/${file}" }
    plan  = "attribute.workflow_file/plan.yml"
  }
}

resource "terraform_data" "impersonation_is_judged" {
  input = local.member_keys

  lifecycle {
    precondition {
      condition     = alltrue([for workflow in concat(local.ci_workflows, local.infra_workflows) : contains(local.judged_workflows, workflow)])
      error_message = "A write-capable account is bound to a workflow that scripts/agent-policy.json dispatch_refused_for_agents does not list, so nothing refuses an agent that starts it (ADR 0718 decision 3). List the workflow there, with its guard step, or do not bind it."
    }
    # The plan account is read-only, and plan.yml joins the refused list with
    # the patch that gives it its guard step (decision 33.319). Until that
    # file exists its member names a file no token can carry.
    precondition {
      condition     = contains(local.judged_workflows, "plan.yml") || !fileexists("${path.module}/../../../../.github/workflows/plan.yml")
      error_message = ".github/workflows/plan.yml exists and scripts/agent-policy.json dispatch_refused_for_agents does not list it, so nothing refuses an agent that starts it before it authenticates as the plan account (decision 33.319)."
    }
    precondition {
      condition     = length(local.agent_actor_terms) > 0
      error_message = "scripts/agent-policy.json names no agent actor pattern, so the federation would refuse no agent (ADR 0718 decision 2)."
    }
  }
}

# Which federated principals may impersonate the pipeline account: the two
# workflow files that deploy or vendor, as the default branch holds them, each
# of which runs the dispatch judge, and nothing else in the pool (ADR 0718
# decision 3; decision 33.321 keyed them on the file, not the `name:`). Until 2026-12-10 the member
# was every token from this repository, so any workflow anyone pushed could
# act as the account that deploys.
resource "google_service_account_iam_member" "github_impersonation" {
  for_each = toset(local.ci_workflows)

  service_account_id = google_service_account.ci.name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/${google_iam_workload_identity_pool.github.name}/${local.member_keys.ci[each.value]}"
}

# Deploying means moving a Cloud Run service to a new image and reading it
# back. `run.developer` is the narrowest predefined role that does it: it can
# update a service and describe its revisions, and it cannot set a service's
# IAM policy — so the pipeline can change what runs and cannot change who may
# call it. Deploying a revision also needs `actAs` on the service's own
# identity, which `modules/cloudrun` grants per workload on that one account
# rather than project-wide here.
resource "google_project_iam_member" "deploy" {
  project = var.project_id
  role    = "roles/run.developer"
  member  = "serviceAccount:${google_service_account.ci.email}"
}

# Reading back why a revision refused to start, and nothing else.
#
# `gcloud run services update` fails a bad rollout with one sentence — "the
# user-provided container failed the configured startup probe checks" — and a
# console URL. The cause is in the revision's own log, and without this the
# pipeline answers `PERMISSION_DENIED: Permission denied for all log views`
# and the run ends stating that something failed and never what.
#
# `logging.viewer` is the narrowest predefined role that reads log entries.
# It writes nothing, and it deliberately excludes the data-access logs, which
# are `logging.privateLogViewer` — the pipeline has no business reading who
# called what. What it can see is what an operator sees, and this platform
# already refuses to log a token, key or account identifier
# (.claude/rules/00-enterprise-governance.md), so a log the pipeline may read
# is a log with nothing in it to leak.
resource "google_project_iam_member" "read_deployment_logs" {
  project = var.project_id
  role    = "roles/logging.viewer"
  member  = "serviceAccount:${google_service_account.ci.email}"
}

# The same role, the same reason, for the identity that runs `infra.yml`.
#
# The grant above was written for `deploy.yml`, which moved services with
# `gcloud run services update`. ADR 0036 moved that to Config Connector, so
# the sentence it was written about — "the user-provided container failed the
# configured startup probe checks" — is now printed by `infra.yml`'s `apps`
# stage instead, and by the identity below, which did not hold the role.
#
# `qip-dev-fastbrain-00002-n4c` and `qip-dev-deepbrain-00002-hlh` report
# exactly that condition today. Five runs established what is *not* wrong —
# not the image, not the pull grant, not the digests, not the secrets for
# these two, not the probe path, not the egress sidecar — by asking every
# controller in the path. The one thing none of them holds is what the
# process printed before it stopped, and these composition roots refuse by
# design: an unwritable journal, a trust root they will not run on, a ceiling
# they will not accept, each with its reason on stdout.
#
# Everything the comment above argues about scope applies unchanged:
# `logging.viewer` writes nothing, excludes the data-access logs that are
# `logging.privateLogViewer`, and this platform already refuses to log a
# token, key or account identifier.
resource "google_project_iam_member" "infra_reads_deployment_logs" {
  project = var.project_id
  role    = "roles/logging.viewer"
  member  = "serviceAccount:${google_service_account.infra.email}"
}

# The execution node's rolling replacement, and nothing else about compute.
#
# `deploy.yml` asks each node's managed instance group to replace its
# instance under the group's own update policy. That is one verb on one
# resource type — `instanceGroupManagers.update`, plus the get and list to
# find the group — and every predefined role that carries it carries
# instance creation, deletion and metadata too. A custom role with the three
# permissions is the whole grant, and the group's own service agent, not the
# pipeline, is what creates the replacement machine.
resource "google_project_iam_custom_role" "deploy_nodes" {
  project     = var.project_id
  role_id     = "qipDeployNodes_${var.environment}"
  title       = "qip execution-node rolling replacement (${var.environment})"
  description = "Ask a managed instance group to replace its instances under its own policy. No instance creation, deletion or metadata."

  permissions = [
    "compute.instanceGroupManagers.get",
    "compute.instanceGroupManagers.list",
    "compute.instanceGroupManagers.update",
  ]
}

resource "google_project_iam_member" "deploy_nodes" {
  project = var.project_id
  role    = google_project_iam_custom_role.deploy_nodes.id
  member  = "serviceAccount:${google_service_account.ci.email}"
}

# The infrastructure account: what lets an agent iterate the whole stack.
#
# The deploy account above deliberately cannot create or destroy
# infrastructure; that refusal is most of its value. But this platform is
# operated by agents that build the stack, test against it and tear the
# expensive parts down again to stop the meter — and the only key-free way to
# hand them that power is a second federated identity that holds it.
#
# Not owner, although `claude-builder` holds owner and this account applies
# the same configuration. Owner carries `storage.objects.delete`, and the
# acceptance suite refuses any Terraform-granted role that can delete from the
# evidence bucket — an append-only store whose writer can delete is a store
# nobody has deleted from yet. So the account holds the per-service admin
# roles the configuration actually exercises, plus a custom storage role that
# can manage buckets and read objects and cannot delete one.
#
# Two honest caveats, stated rather than discovered:
#
#   * This list is curated, so a module that starts using a new service fails
#     mid-apply with a permissions error naming a role to add here. That is
#     the accepted price of the evidence guarantee.
#   * `projectIamAdmin` + `roleAdmin` mean this account could grant itself
#     what it lacks — IAM admin is inherently self-escalating. The curated
#     list is defence in depth against mistakes, not a boundary against the
#     account itself; the boundary for evidence is the bucket's locked
#     retention policy, which no IAM role can undo.
#
# `serviceusage.serviceUsageAdmin` is deliberately absent, as it is for the
# deploy account: enabling an API widens the project's attack surface, so
# infra.yml operates environments a person has already bootstrapped.
#
# The remaining bound is the access path: no key, only this repository's
# GitHub OIDC tokens can impersonate it, and the one workflow that uses it —
# infra.yml — runs on manual dispatch only and refuses prod outright. The
# honest cost: anyone who can push a workflow file to this repository can
# reshape dev, test and stage. For a repository whose pushes are the
# platform's own agents acting for its owner, that is the intended
# arrangement, and prod stays behind the human-run bootstrap script.
resource "google_service_account" "infra" {
  project      = var.project_id
  account_id   = "qip-infra-${var.environment}"
  display_name = "qip infrastructure (${var.environment})"
  description  = "Applies and tears down Terraform from infra.yml. Impersonated through workload identity federation; it has no key."
}

# The workflow files that apply, plan for drift, build images or dispatch the
# fleet, as the default branch holds them, each judged before it
# authenticates (ADR 0718 decision 3; decision 33.321).
resource "google_service_account_iam_member" "infra_impersonation" {
  for_each = toset(local.infra_workflows)

  service_account_id = google_service_account.infra.name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/${google_iam_workload_identity_pool.github.name}/${local.member_keys.infra[each.value]}"
}

resource "google_project_iam_member" "infra_roles" {
  for_each = toset([
    "roles/compute.admin",
    # The catalogue's services and, when there are any, jobs.
    "roles/run.admin",
    # The private zone that sends every Google API to the restricted VIP.
    "roles/dns.admin",
    "roles/iam.serviceAccountAdmin",
    "roles/iam.serviceAccountUser",
    "roles/iam.workloadIdentityPoolAdmin",
    "roles/iam.roleAdmin",
    "roles/resourcemanager.projectIamAdmin",
    "roles/cloudkms.admin",
    # admin manages keys and their IAM and deliberately excludes the crypto
    # operations themselves. One of those is needed read-only:
    # modules/binaryauthorization reads the attestor's public key at plan
    # time, and the first infra run died on exactly
    # `cloudkms.cryptoKeyVersions.viewPublicKey`. Viewer grants that and
    # nothing that signs, encrypts or decrypts.
    "roles/cloudkms.publicKeyViewer",
    "roles/secretmanager.admin",
    "roles/pubsub.admin",
    "roles/monitoring.admin",
    "roles/logging.admin",
    "roles/artifactregistry.admin",
    "roles/binaryauthorization.policyAdmin",
    # policyAdmin manages the admission *policy* — the rule that says which
    # images run — and is a distinct role from the attestor resource itself.
    # `google_binary_authorization_attestor.build` needs create/get/update on
    # the attestor, and the fourth infra run died reading it back:
    # `binaryauthorization.attestors.get` denied, right after a plan that
    # otherwise succeeded cleanly. Same curated-list gap as the KMS grant
    # before it — a role named for the wrong half of the same product.
    "roles/binaryauthorization.attestorsAdmin",
    "roles/containeranalysis.admin",
  ])

  project = var.project_id
  role    = each.value
  member  = "serviceAccount:${google_service_account.infra.email}"
}

# Buckets, but not their objects' lives. Bucket delete is safe to hold: a
# bucket must be empty to be deleted, and the evidence bucket's locked
# retention policy means it cannot be emptied. Object delete is the one
# permission this role exists to not have — the exception is the Terraform
# state bucket, where overwriting state genuinely requires it, and that grant
# is made by `bootstrap-deploy.sh`, scoped to that bucket alone.
resource "google_project_iam_custom_role" "infra_storage" {
  project     = var.project_id
  role_id     = "qipInfraStorage_${var.environment}"
  title       = "qip infrastructure storage (${var.environment})"
  description = "Bucket administration and object reads for the infra account. Deliberately no storage.objects.delete."

  permissions = [
    "storage.buckets.create",
    "storage.buckets.delete",
    "storage.buckets.get",
    "storage.buckets.getIamPolicy",
    "storage.buckets.list",
    "storage.buckets.setIamPolicy",
    "storage.buckets.update",
    # Create, for the one object Terraform writes: the egress proxy's
    # bootstrap in modules/egress-proxy. Named by its content's hash, so a
    # changed allowlist is a new object beside the old one and nothing ever
    # needs the delete this role still does not carry.
    "storage.objects.create",
    "storage.objects.get",
    "storage.objects.list",
  ]
}

resource "google_project_iam_member" "infra_storage" {
  project = var.project_id
  role    = google_project_iam_custom_role.infra_storage.id
  member  = "serviceAccount:${google_service_account.infra.email}"
}

# The two services the configuration started using after the last apply
# (run 118): modules/data's `research` dataset and its access list, and the
# root's asset-change feeds in audit-logs.tf. Nothing above carries a
# `bigquery.*` or `cloudasset.*` permission, so the next `up` would stop
# mid-apply on the first of them — the curated-list price stated above.
#
# A custom role rather than `roles/bigquery.dataOwner` or
# `roles/cloudasset.owner`: the first reads and writes every table's rows,
# the second runs exports and queries over the project's whole inventory,
# and Terraform needs neither. The set is the verbs the resources it manages
# call — dataset create, read, update and delete, and its IAM policy read
# and set; feed create, read, list, update and delete — and no table, job,
# data or asset-search permission.
#
# Checked against a live project once, by the first apply that used it (infra
# run 127, dev, 2026-11-14), which was refused three times:
#
#   Error creating ProjectFeed: googleapi: Error 403: Request denied by Cloud
#   IAM. Missing required IAM permission on requested scope.   (both feeds)
#
#   Error when reading or editing Project "..." BigQuery service account:
#   googleapi: Error 403: Access Denied: ... User does not have
#   bigquery.jobs.create permission in project ...
#
# The second names its permission. `projects.getServiceAccount`, which
# modules/data's `google_bigquery_default_service_account` calls to learn
# which account the warehouse key must be granted to, is authorised by
# `bigquery.jobs.create` and nothing narrower. The first does not name one;
# Cloud Asset Inventory's access-control page does: creating a feed needs
# `cloudasset.feeds.create` and, beside it, `cloudasset.assets.exportResource`
# for a RESOURCE feed and `cloudasset.assets.exportIamPolicy` for an
# IAM_POLICY one. That half is from the documentation and is proven only when
# the next apply creates the feeds: the same refusal is also what a binding
# seconds old looks like, and this role was bound by that same apply.
#
# So the three are added here, one permission each and no predefined role.
# What they widen, said plainly: the account may now start a BigQuery job,
# which reads nothing without a table-data permission it still lacks; and it
# may export this project's resource metadata and IAM policies, both of which
# it could already read one service at a time through the admin roles above.
# Whether the feed's `billing_project` needs `serviceusage.services.use`
# granted here is still unverified; the refusal above came from Cloud Asset
# Inventory, past the point where a missing quota-project permission stops a
# call, so nothing is added for it.
resource "google_project_iam_custom_role" "infra_warehouse_and_feeds" {
  project     = var.project_id
  role_id     = "qipInfraWarehouseFeeds_${var.environment}"
  title       = "qip infrastructure warehouse and asset feeds (${var.environment})"
  description = "Manage the research dataset, its access list and the asset-change feeds, with the three permissions those calls demand beside their own. No table data and no asset search."

  permissions = [
    "bigquery.datasets.create",
    "bigquery.datasets.delete",
    "bigquery.datasets.get",
    "bigquery.datasets.getIamPolicy",
    "bigquery.datasets.setIamPolicy",
    "bigquery.datasets.update",
    # `projects.getServiceAccount`, the read that names BigQuery's encryption
    # account. Not a licence to query: no table permission is held.
    "bigquery.jobs.create",
    # Demanded of whoever creates a feed, by the feed's content type.
    "cloudasset.assets.exportIamPolicy",
    "cloudasset.assets.exportResource",
    "cloudasset.feeds.create",
    "cloudasset.feeds.delete",
    "cloudasset.feeds.get",
    "cloudasset.feeds.list",
    "cloudasset.feeds.update",
  ]
}

resource "google_project_iam_member" "infra_warehouse_and_feeds" {
  project = var.project_id
  role    = google_project_iam_custom_role.infra_warehouse_and_feeds.id
  member  = "serviceAccount:${google_service_account.infra.email}"
}

# The Privileged Access Manager entitlements the root's security.tf declares
# (R12-GOV-10005, owner decision 33.312). Dev's `pam_entitlements` makes it
# the first environment with one, and nothing above carries a
# `privilegedaccessmanager.*` permission, so `up` would stop at the
# entitlement's create with a 403, the way run 127 stopped at the feeds.
#
# A custom role rather than `roles/privilegedaccessmanager.admin`: admin
# also holds `entitlements.setIamPolicy` (who may manage an entitlement),
# `grants.*` (including revoking a person's approved grant) and the
# `settings.*` and `locations.*` reads, none of which a plan of
# `google_privileged_access_manager_entitlement` calls. The set is the verbs
# that resource calls, each named with the call:
#
# - `entitlements.create`, `.get`, `.update`, `.delete`: the resource's
#   create, read (every refresh), update and delete calls.
# - `entitlements.list`: what the resource's import and the post-deploy
#   check's `gcloud pam entitlements` listing read.
# - `operations.get`: create, update and delete are long-running operations
#   the provider polls by GET on `.../locations/global/operations/<id>`
#   until done; without it the call succeeds and the apply still fails.
#
# Two permissions PAM's create page also lists for "create entitlements for
# a project" are not added, because the account already holds both through
# `roles/resourcemanager.projectIamAdmin` above:
# `resourcemanager.projects.get` and `resourcemanager.projects.setIamPolicy`.
#
# What this widens, said plainly: the account may now create an entitlement
# naming any requester, approver and role. That is escalation in waiting,
# so the root refuses, at plan, every requester or approver that is not
# written `user:` or `group:`, every one at a `gserviceaccount.com` address
# however it is prefixed (the GOV-10005 release patch), and every
# self-approval; qip-acceptance's
# `no_service_account_can_ever_request_or_approve_an_entitlement` pins those
# refusals. Through Terraform, then, the account cannot name itself. Two
# things that bounds and two it does not. A `group:` is as people-only as
# its membership, which nothing here manages: keeping accounts out of the
# foundation's security groups is an operating rule. And the account could
# already rewrite project IAM outright (projectIamAdmin, roleAdmin; see the
# infra account's comment above), so this role adds a slower door beside an
# open one, not a new class of power, and the guard is a tripwire against a
# reviewed change, not a boundary against the account itself.
resource "google_project_iam_custom_role" "infra_entitlements" {
  project     = var.project_id
  role_id     = "qipInfraEntitlements_${var.environment}"
  title       = "qip infrastructure PAM entitlements (${var.environment})"
  description = "Create, read, update and delete the Privileged Access Manager entitlements the root declares, and poll their operations. No grant, IAM-policy or settings permission."

  permissions = [
    "privilegedaccessmanager.entitlements.create",
    "privilegedaccessmanager.entitlements.delete",
    "privilegedaccessmanager.entitlements.get",
    "privilegedaccessmanager.entitlements.list",
    "privilegedaccessmanager.entitlements.update",
    "privilegedaccessmanager.operations.get",
  ]
}

resource "google_project_iam_member" "infra_entitlements" {
  project = var.project_id
  role    = google_project_iam_custom_role.infra_entitlements.id
  member  = "serviceAccount:${google_service_account.infra.email}"
}

# The plan-only identity (R12-CICD-9103, ADR 0231).
#
# CI planned nothing real: `terraform fmt`, `validate` and mocked `terraform
# test` all pass for a configuration whose real plan refuses, and the first
# real plan was the apply an operator dispatched. This account lets plan.yml,
# dispatched from the default branch, run a real `terraform plan`, and it
# cannot change anything the plan describes. It is not reached from a branch
# push: under decision 33.321 its only member is
# `attribute.workflow_file/plan.yml` (`local.member_keys.plan`), the workflow
# file as the default branch holds it, so a pushed branch carrying its own
# plan.yml mints nothing here.
#
# The pool's `refs/heads/` bound stays exactly as it was: a pull request's
# ref (`refs/pull/...`) still never authenticates, because widening the bound
# for a plan would hand a Google credential to any pull request, including
# one from a fork. The binding is to the workflow file, not to the pool: the
# pool still admits a token from any branch of this repository, and what such
# a token may impersonate is decided account by account by each
# impersonation member, which qip-acceptance's workload_identity.rs holds.
#
# What it holds is the read side of what the infra account administers, one
# viewer role for each admin role there, and no basic role: `roles/viewer`
# would read every service the project ever enables, and this list is the
# reviewed set. A permission a real plan finds missing is added one at a time,
# as the infra account's were.
#   * `roles/iam.securityReviewer` reads IAM policies and custom roles.
#   * `roles/cloudkms.publicKeyViewer` is the one read
#     modules/binaryauthorization makes at plan time.
#   * `plan_reads`, a custom role, carries the five permissions no predefined
#     viewer here covers: bucket metadata (get, list), asset feeds (get, list)
#     and `bigquery.jobs.create`, which is a create and not a read: it starts
#     the job a dataset read runs under and writes no table. The set is pinned
#     whole in qip-acceptance's infrastructure.rs.
# The state bucket's read grant is made by `scripts/bootstrap-deploy.sh`,
# scoped to that bucket. It is a read of everything in state, and state holds
# values Terraform generated (a Redis auth string, interconnect pairing keys,
# and the pre-shared key a configured HA VPN reads through a data source), so
# the plan account can read those. Every one is off in every committed
# environment today; enabling one makes this a secrets read.
#
# Nothing here may name an admin, editor, owner, writer, user, accessor,
# signer or creator role: a plan that needed one would be an apply.
# modules/cicd/tests/plan-identity.tftest.hcl holds that for the role names;
# the impersonation member (built from the pool's name, which a plan cannot
# see) is held by qip-acceptance's workload_identity.rs, which pins it to the
# CI account's.
resource "google_service_account" "plan" {
  project      = var.project_id
  account_id   = "qip-plan-${var.environment}"
  display_name = "qip infrastructure plan (${var.environment})"
  description  = "Runs terraform plan from plan.yml, dispatched from the default branch. Read-only; impersonated through workload identity federation; it has no key."
}

# The plan account is reached from plan.yml as the default branch holds it,
# and from nothing else (decision 33.321). Until 2026-12-12 its member was
# every token from this repository, so any branch push could read the state
# bucket through it.
resource "google_service_account_iam_member" "plan_impersonation" {
  service_account_id = google_service_account.plan.name
  role               = "roles/iam.workloadIdentityUser"
  member             = "principalSet://iam.googleapis.com/${google_iam_workload_identity_pool.github.name}/${local.member_keys.plan}"
}

resource "google_project_iam_member" "plan_roles" {
  for_each = toset([
    "roles/artifactregistry.reader",
    "roles/binaryauthorization.attestorsViewer",
    "roles/binaryauthorization.policyViewer",
    "roles/cloudkms.publicKeyViewer",
    "roles/cloudkms.viewer",
    "roles/compute.viewer",
    "roles/containeranalysis.notes.viewer",
    "roles/dns.reader",
    "roles/iam.roleViewer",
    "roles/iam.securityReviewer",
    "roles/iam.serviceAccountViewer",
    "roles/iam.workloadIdentityPoolViewer",
    "roles/logging.viewer",
    "roles/monitoring.viewer",
    "roles/pubsub.viewer",
    "roles/run.viewer",
    "roles/secretmanager.viewer",
    "roles/bigquery.metadataViewer",
  ])

  project = var.project_id
  role    = each.value
  member  = "serviceAccount:${google_service_account.plan.email}"
}

resource "google_project_iam_custom_role" "plan_reads" {
  project     = var.project_id
  role_id     = "qipPlanReads_${var.environment}"
  title       = "qip plan reads (${var.environment})"
  description = "The reads a plan makes that no predefined viewer here covers, and the BigQuery job create a dataset read starts. No table, object or log payload."

  permissions = [
    "storage.buckets.get",
    "storage.buckets.list",
    # Starts the job a dataset read runs under; it creates no table and reads no row.
    "bigquery.jobs.create",
    "cloudasset.feeds.get",
    "cloudasset.feeds.list",
  ]
}

resource "google_project_iam_member" "plan_reads" {
  project = var.project_id
  role    = google_project_iam_custom_role.plan_reads.id
  member  = "serviceAccount:${google_service_account.plan.email}"
}

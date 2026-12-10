#!/usr/bin/env bash
# The whole first deployment, as one command.
#
# Run this from Google Cloud Shell (https://shell.cloud.google.com), where
# gcloud and terraform are preinstalled and you are already authenticated, or
# from any machine that has both. It performs, in order, the manual
# flow documented in docs/security/credentials.md:
#
#   1. checks the tools and the authenticated identity
#   2. enables the project APIs the configuration needs
#   3. creates the bootstrap service account if it does not exist, and lets
#      the current user impersonate it
#   4. creates the Terraform state bucket if it does not exist
#   5. terraform init + apply, impersonating claude-builder — apply shows its
#      plan and asks before changing anything; this script never auto-approves
#   6. grants the infra account the one object-delete right it needs, on the
#      state bucket alone
#   7. seeds the six generated secrets with random values, if they are empty
#
# What it deliberately never does: create, download or read a service-account
# key. Authentication is your own identity impersonating the bootstrap
# account, so credentials are short-lived and the audit log names a person.
# There is no secret anywhere in this flow, and nothing is set on GitHub:
# deploy.yml and infra.yml derive every identity value they need from the
# committed tfvars, so a bootstrap has nothing to paste anywhere
# (docs/security/credentials.md says why that used to go wrong).
#
# Idempotent: every step either detects its work is already done or is safe
# to repeat, so rerunning after a partial failure is the intended recovery.
set -euo pipefail

# The four names are the ones `var.environment` validates, and they are short
# on purpose: they are interpolated into Google resource ids with hard length
# limits, and `qip-edge-frankfurt-1-production` is 31 characters against a
# service account's limit of 30. Naming the directory after the value keeps the
# thing you type and the thing that lands in resource names the same string.
readonly ENVIRONMENT="${1:-dev}"
case "${ENVIRONMENT}" in
  dev | test | stage | prod) ;;
  *)
    echo "usage: $0 [dev|test|stage|prod]" >&2
    exit 64
    ;;
esac

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
readonly REPO_ROOT
readonly TFVARS="${REPO_ROOT}/infrastructure/environments/${ENVIRONMENT}/terraform.tfvars"
readonly TF_DIR="${REPO_ROOT}/infrastructure/terraform"

[[ -f "${TFVARS}" ]] || {
  echo "no tfvars at ${TFVARS}" >&2
  exit 66
}

# Identity values come from the tfvars, so this script cannot disagree with
# the configuration it applies.
tfvar() {
  sed -n "s/^${1}[[:space:]]*=[[:space:]]*\"\(.*\)\"/\1/p" "${TFVARS}" | head -1
}
PROJECT="$(tfvar project_id)"
readonly PROJECT
# Shape-checked before anything is derived from it, for the same reason the
# `infra_sa` output is shape-checked at step 6 rather than only tested for
# emptiness — and that reason started here. `tfvar` is a `sed` over a file, so
# what it returns is whatever the file held: nothing, one word, or several
# lines. There was no check at all on this one, and it is the value that
# becomes the bootstrap account's domain, the state bucket's name, and the
# positional argument of `gcloud projects add-iam-policy-binding … --role
# roles/owner`. Empty, the first thing that notices is `gcloud services enable`
# in step 2, which reports a project problem rather than a configuration one —
# and the operator is by then reading gcloud's output for an answer that is in
# a file two directories away.
#
# Google's own rule: 6-30 characters, a lowercase letter first, lowercase
# letters, digits and hyphens after, and never a trailing hyphen. Refused
# rather than corrected — a project id quietly repaired is an apply against a
# project nobody named.
#
# The pattern is the one `infrastructure/terraform/variables.tf` already uses
# on `var.project_id`, deliberately character-for-character, and the split into
# a shape rule and a marker rule below is that file's split for that file's
# stated reason. This admits exactly what a plan admits: anything narrower here
# would refuse an id the apply would take, and anything wider would let this
# script spend twenty minutes creating an account, a bucket and two IAM
# bindings before terraform refused the same value.
#
# This is not a shell-injection guard and should not be read as one. Every use
# of ${PROJECT} below is quoted, and a quoted expansion in bash is data: unlike
# a `${{ … }}` expression in a workflow, which the runner pastes into the
# script before bash parses a byte of it, nothing here re-parses the value as
# source. What this stops is an apply pointed somewhere nobody chose.
if [[ ! "${PROJECT}" =~ ^[a-z][a-z0-9-]{4,28}[a-z0-9]$ ]]; then
  echo "project_id in ${TFVARS} is not a Google Cloud project id: '${PROJECT}'" >&2
  echo "Expected 6-30 characters, starting with a lowercase letter, then lowercase letters," >&2
  echo "digits and hyphens, not ending in a hyphen. Record the real project id there." >&2
  exit 65
fi
# The marker is a valid project-id *shape*, so the check above admits it and
# this one has to be separate. Every environment except dev carries it today,
# and this script is the path both environments/README.md and infra.yml's own
# refusal name for clearing it — so this is the message an operator provisioning
# test, stage or prod actually reaches, and it should say what to do.
#
# Without it the run proceeds to `gcloud config set project unprovisioned`,
# which sets a local configuration value without checking anything, and then
# fails at `gcloud services enable` with a permission error about a project id
# — a message about access, for a project that was never created. It is also
# not a state this script can resolve on its own: it creates a service account,
# a bucket and IAM bindings *in* a project, and it never creates the project,
# which is an act against an organisation or a billing account and a person's
# to perform.
if [[ "${PROJECT}" == "unprovisioned" ]]; then
  echo "environment '${ENVIRONMENT}' is not provisioned: ${TFVARS} carries the 'unprovisioned' marker." >&2
  echo "This script provisions resources inside a project; it does not create the project." >&2
  echo "Create one for this environment (its own, never one another environment uses), then" >&2
  echo "record its id and number in that file and run this again:" >&2
  echo "  gcloud projects create <id> --name=<name>          # and attach billing" >&2
  echo "  gcloud projects describe <id> --format='value(projectNumber)'" >&2
  exit 65
fi
GITHUB_REPOSITORY="$(tfvar github_repository)"
readonly GITHUB_REPOSITORY
REGION="$(tfvar region)"
[[ -n "${REGION}" ]] || REGION="europe-west2" # the variable's default
readonly REGION
readonly BOOTSTRAP_SA="claude-builder@${PROJECT}.iam.gserviceaccount.com"
# Project ids are globally unique, so this name is too. Not configurable:
# a state bucket nobody can guess the name of is a state bucket the next
# operator cannot find.
readonly STATE_BUCKET="${PROJECT}-qip-tfstate"

echo "environment:   ${ENVIRONMENT}"
echo "project:       ${PROJECT}"
echo "region:        ${REGION}"
echo "impersonating: ${BOOTSTRAP_SA}"
echo

# --- 1. tools and identity ---------------------------------------------------

missing=()
for tool in gcloud terraform openssl; do
  command -v "${tool}" >/dev/null 2>&1 || missing+=("${tool}")
done
if ((${#missing[@]} > 0)); then
  echo "missing: ${missing[*]}" >&2
  # Cloud Shell resets /usr when its VM recycles — the home directory
  # survives, installed packages do not. So "it worked this morning" and
  # "terraform: command not found" are both true, and the fix is to install
  # again (Cloud Shell prints the commands when you run the missing tool) or
  # to persist it via $HOME/.customize_environment:
  # https://cloud.google.com/shell/docs/configuring-cloud-shell
  echo "on Cloud Shell a recycled VM loses installed packages; reinstall the" >&2
  echo "missing tool (running it prints the install commands) and rerun this." >&2
  exit 69
fi

# `command -v` is not enough for terraform: Cloud Shell ships a stub that
# passes the check and prints apt install instructions instead of running.
# One bootstrap trusted it, captured several lines of that advisory from
# `terraform output`, and set them as the pipeline's workload-identity
# value — which passed a non-empty check and failed authentication with an
# error naming an invalid audience. The pipeline now derives that value from
# the tfvars and reads nothing this script sets, but the stub still cannot
# apply anything. Ask the binary what it is before believing it.
if ! terraform version 2>/dev/null | head -1 | grep -q '^Terraform v'; then
  echo "the 'terraform' on PATH is not terraform (Cloud Shell installs a stub" >&2
  echo "that prints install instructions). Install the real one and rerun:" >&2
  echo "  sudo apt update && sudo apt install -y terraform" >&2
  exit 69
fi

ACCOUNT="$(gcloud config get-value account 2>/dev/null || true)"
if [[ -z "${ACCOUNT}" ]]; then
  echo "gcloud is not authenticated. Run: gcloud auth login" >&2
  exit 77
fi
echo "authenticated as ${ACCOUNT}"
gcloud config set project "${PROJECT}" --quiet

# --- 2. project APIs ---------------------------------------------------------

# The `always` set in infrastructure/terraform/modules/services/main.tf, in
# its order, and nothing else. That module is the authoritative list — it
# names, per API, the resource that cannot be created without it — and the
# apply below adopts each of these without a call once they are on. This
# list used to enable `container.googleapis.com` for a GKE cluster that has
# left the tree and left out `run.googleapis.com`, so a first apply reached
# the catalogue and stopped on `SERVICE_DISABLED`. The flagged APIs
# (BigQuery, AlloyDB, Vertex AI, …) are not here: the module enables each
# when its flag is set, and enabling one for a service nothing uses is a
# quota surface and an audit-log stream nobody reads.
echo "enabling APIs (idempotent, may take a minute on first run)…"
gcloud services enable \
  serviceusage.googleapis.com cloudresourcemanager.googleapis.com \
  iam.googleapis.com iamcredentials.googleapis.com \
  sts.googleapis.com compute.googleapis.com \
  run.googleapis.com dns.googleapis.com \
  cloudkms.googleapis.com secretmanager.googleapis.com \
  pubsub.googleapis.com artifactregistry.googleapis.com \
  storage.googleapis.com monitoring.googleapis.com \
  logging.googleapis.com binaryauthorization.googleapis.com \
  containeranalysis.googleapis.com

# --- 3. the bootstrap account ------------------------------------------------

# Created here if it does not exist. The account is defined in
# docs/security/credentials.md as the project-admin identity that applies
# Terraform — so its role is owner, and the safety of that is not the role but
# the access path: nobody holds a key to this account, and using it means
# being someone the audit log names, impersonating it for an hour.
#
# Owner rather than a hand-picked list, deliberately. The configuration
# creates IAM bindings, service accounts, a workload identity pool, KMS keys,
# Cloud Run services, instance templates and buckets; a curated role list
# that misses one permission fails in the middle of an apply with an error
# naming a permission rather than a decision, which is exactly the failure
# this script exists to prevent.
if ! gcloud iam service-accounts describe "${BOOTSTRAP_SA}" >/dev/null 2>&1; then
  echo "creating bootstrap service account ${BOOTSTRAP_SA}…"
  if ! gcloud iam service-accounts create claude-builder \
    --display-name="qip bootstrap: applies Terraform, used via impersonation only"; then
    echo >&2
    echo "could not create ${BOOTSTRAP_SA}; a project owner must create it:" >&2
    echo "  gcloud iam service-accounts create claude-builder" >&2
    exit 77
  fi
fi

# A freshly created account is not immediately visible to the IAM APIs:
# creation returns success and the next call answers "does not exist". That is
# Google's documented eventual consistency, not a fault, so wait for the
# account to become describable before granting anything to or on it.
visible=false
for _ in $(seq 1 18); do
  if gcloud iam service-accounts describe "${BOOTSTRAP_SA}" >/dev/null 2>&1; then
    visible=true
    break
  fi
  echo "waiting for ${BOOTSTRAP_SA} to become visible…"
  sleep 5
done
if [[ "${visible}" != true ]]; then
  echo "${BOOTSTRAP_SA} was created but has not become visible after 90s; rerun this script" >&2
  exit 75
fi

# The owner grant sits outside the creation branch on purpose. A previous run
# that created the account and then failed here would otherwise leave an
# account with no roles that every rerun skips past — an apply that fails
# twenty minutes later, on the first resource, with a permissions error naming
# nothing useful. Re-adding an existing binding is a no-op, so this costs an
# already-correct project nothing. Retried, because the same propagation delay
# that affects describe can refuse the first grant.
granted=false
for _ in $(seq 1 6); do
  if gcloud projects add-iam-policy-binding "${PROJECT}" \
    --member="serviceAccount:${BOOTSTRAP_SA}" \
    --role="roles/owner" --condition=None --quiet >/dev/null 2>&1; then
    granted=true
    break
  fi
  echo "granting roles/owner to ${BOOTSTRAP_SA} failed; retrying in 10s…"
  sleep 10
done
if [[ "${granted}" != true ]]; then
  echo >&2
  echo "could not grant roles/owner on ${PROJECT} to ${BOOTSTRAP_SA}." >&2
  echo "a project owner must run:" >&2
  echo "  gcloud projects add-iam-policy-binding ${PROJECT} \\" >&2
  echo "    --member=\"serviceAccount:${BOOTSTRAP_SA}\" --role=\"roles/owner\"" >&2
  exit 77
fi

# Grant yourself token-creator on the bootstrap account. Needs to succeed only
# once; if you lack the authority to grant it, the error below says who to
# ask. Retried for the same propagation reason as the grant above.
impersonation=false
for _ in $(seq 1 6); do
  if gcloud iam service-accounts add-iam-policy-binding "${BOOTSTRAP_SA}" \
    --member="user:${ACCOUNT}" \
    --role="roles/iam.serviceAccountTokenCreator" \
    --condition=None --quiet >/dev/null 2>&1; then
    impersonation=true
    break
  fi
  echo "granting impersonation failed; retrying in 10s…"
  sleep 10
done
if [[ "${impersonation}" != true ]]; then
  echo >&2
  echo "could not grant impersonation of ${BOOTSTRAP_SA} to ${ACCOUNT}." >&2
  echo "a project owner must run:" >&2
  echo "  gcloud iam service-accounts add-iam-policy-binding ${BOOTSTRAP_SA} \\" >&2
  echo "    --member=\"user:${ACCOUNT}\" --role=\"roles/iam.serviceAccountTokenCreator\"" >&2
  exit 77
fi
# IAM grants propagate asynchronously; a fresh one can take ~1 minute to bite.
# If the apply below fails with 403 on generateAccessToken, just rerun.

# --- 4. the state bucket -----------------------------------------------------

# Created here and not by Terraform, because state cannot bootstrap itself.
# Versioned, so a corrupted state file has a history to recover from.
if ! gcloud storage buckets describe "gs://${STATE_BUCKET}" >/dev/null 2>&1; then
  echo "creating state bucket gs://${STATE_BUCKET} in ${REGION}…"
  gcloud storage buckets create "gs://${STATE_BUCKET}" \
    --location="${REGION}" --uniform-bucket-level-access
  gcloud storage buckets update "gs://${STATE_BUCKET}" --versioning
else
  echo "state bucket gs://${STATE_BUCKET} already exists"
fi

# --- 5. terraform ------------------------------------------------------------

export GOOGLE_IMPERSONATE_SERVICE_ACCOUNT="${BOOTSTRAP_SA}"

terraform -chdir="${TF_DIR}" init -backend-config="bucket=${STATE_BUCKET}"

# No -auto-approve, deliberately. The plan terraform prints and the yes you
# type are the review; a bootstrap script that skips them is a script one bad
# tfvars away from applying the wrong environment.
#
# One var-file: the reviewed configuration. There used to be a second,
# images.tfvars, holding the digests deploy.yml last moved the services to,
# passed here so the apply could create a service at attested bytes. Under
# ADR 0036 Terraform creates no Cloud Run service at all — the service is a
# Config Connector manifest under infrastructure/gitops/envs/<env>/, and
# the digest lives in that directory's kustomization.yaml — so there is no
# digest to hand this apply and no deadlock for a second file to break.
tf_var_files=(-var-file="${TFVARS}")
echo "[5/7] applying ${TFVARS}; the Cloud Run services are Config Connector's and are not created here (ADR 0036)"

terraform -chdir="${TF_DIR}" apply "${tf_var_files[@]}"

# --- 6. the infra account's state-bucket grant -------------------------------

# What infra.yml impersonates to plan, apply and tear down the stack from the
# repository; modules/cicd says what bounds it. Read from the apply that just
# finished rather than typed, so this script cannot disagree with it.
infra_sa="$(terraform -chdir="${TF_DIR}" output -raw infra_service_account)"

# Shape-checked, not just non-empty. Cloud Shell's terraform stub prints an
# apt install advisory where terraform would print an output, and a check
# that only asked "is it set" once let several lines of that through as a
# pipeline value. This script sets nothing on GitHub any more — deploy.yml and
# infra.yml construct every identity value from the committed tfvars, and the
# acceptance suite refuses a workflow that reads a repository variable — but a
# grant to a member named by an advisory would fail no more usefully.
[[ "${infra_sa}" =~ ^[a-z][a-z0-9-]*@[a-z0-9-]+\.iam\.gserviceaccount\.com$ ]] || {
  echo "infra_service_account is not a service-account email; refusing to grant on it:" >&2
  echo "${infra_sa}" >&2
  exit 65
}

# The infra account's one object-delete grant, scoped to the state bucket.
# Overwriting Terraform state requires storage.objects.delete, and the
# project-level role the account holds deliberately lacks it so nothing it
# runs can delete from the evidence bucket. Here rather than in Terraform:
# the state bucket is created by this script (state cannot bootstrap itself),
# and the acceptance suite refuses delete-capable storage roles in any .tf.
gcloud storage buckets add-iam-policy-binding "gs://${STATE_BUCKET}" \
  --member="serviceAccount:${infra_sa}" \
  --role="roles/storage.objectAdmin" --quiet >/dev/null
echo "granted ${infra_sa} object administration on gs://${STATE_BUCKET}"

# The plan-only account's read of the same bucket (R12-CICD-9103, ADR 0231).
# A plan reads state and writes none, so it gets the viewer role and not the
# administration the infra account needs. It plans with -lock=false, because
# taking the lock writes an object.
plan_sa="$(terraform -chdir="${TF_DIR}" output -raw plan_service_account)"
[[ "${plan_sa}" =~ ^[a-z][a-z0-9-]*@[a-z0-9-]+\.iam\.gserviceaccount\.com$ ]] || {
  echo "plan_service_account is not a service-account email; refusing to grant on it:" >&2
  echo "${plan_sa}" >&2
  exit 65
}
gcloud storage buckets add-iam-policy-binding "gs://${STATE_BUCKET}" \
  --member="serviceAccount:${plan_sa}" \
  --role="roles/storage.objectViewer" --quiet >/dev/null
echo "granted ${plan_sa} read access on gs://${STATE_BUCKET}"

# --- 7. the generated secrets ------------------------------------------------

# Terraform creates the secret containers empty — their values are never in
# Terraform, so a leaked state file leaks no credential. Five of them are
# self-generated random values with no external party involved, and a secret
# with no version fails the Cloud Run volume mount, so the revision that
# needs it never becomes Ready and the pipeline's rollout proof fails.
# So the five are seeded here, once: an existing value is never overwritten,
# because replacing the capital-envelope key mid-flight would strand every
# grant signed under the old one. Rotation is a deliberate act — add a version
# and restart the workloads.
#
# The vendor credentials — qip-market-data-key, qip-venue-credential,
# qip-quantum-token — are deliberately not here. They come from a data vendor,
# a broker and a quantum provider respectively; a random value would not be a
# credential, and the venue credential is unreadable under paper trading
# anyway.
#
# There were six because there were five bearer tokens; there are five because
# the approver role was removed from qip-api. Seeding qip-token-approver now
# would call `gcloud secrets versions add` on a container `main.tf` no longer
# creates, so the loop would fail on a secret nothing mounts.
for secret in qip-token-operator qip-token-analyst \
  qip-token-viewer qip-token-monitor qip-capital-envelope-key; do
  qualified="${secret}-${ENVIRONMENT}"
  if [[ -z "$(gcloud secrets versions list "${qualified}" --limit=1 --format='value(name)' 2>/dev/null)" ]]; then
    openssl rand -base64 48 | gcloud secrets versions add "${qualified}" --data-file=- >/dev/null
    echo "seeded ${qualified}"
  else
    echo "${qualified} already has a value; left as it is"
  fi
done

echo
echo "done. The infrastructure is applied and the pipeline can authenticate."
echo
echo "images deploy automatically when ci passes on the default branch, or on demand with:"
echo "  gh workflow run deploy --repo ${GITHUB_REPOSITORY} -f environment=${ENVIRONMENT}"
echo
echo "the environment's autonomy ceiling is $(tfvar autonomy_ceiling): supplying a"
echo "venue credential does not enable live trading, and nothing in this script"
echo "can raise the ceiling."

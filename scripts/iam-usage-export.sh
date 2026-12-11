#!/usr/bin/env bash
# R12-SEC-10050: "every workload has ... only the grants it uses". What a
# workload *uses* is not in Terraform; it is in Google's IAM Recommender,
# which watches each principal's permission use over its observation window
# (90 days) and recommends removing or replacing a role it has not used.
# This script exports those findings per service account into
# docs/ops/iam-usage/<env>.json, where qip-acceptance's iam_usage suite holds
# every unused role to a committed disposition: removed from the Terraform
# file that grants it, or kept with a stated reason.
#
# Run by a person after the owner's dev deploy (decision 33.265), with
# read-only rights on the project (roles/recommender.iamViewer and
# roles/iam.securityReviewer suffice). Never run by CI or an agent: it needs a
# deployed project and a person's credential. It makes only read calls.
#
#   scripts/iam-usage-export.sh dev            # live project, writes the file
#   scripts/iam-usage-export.sh dev --offline DIR
#       # reads DIR/policy.json and DIR/recommendations.json instead of
#       # calling gcloud, and prints the export to stdout; this is the form
#       # the acceptance suite runs against a committed fixture.
#
# What it does not see, stated so nobody reads the export as more: the
# recommender covers project-level bindings only. Grants made on a single
# resource (a key, a secret, a bucket, a service account) are not observed,
# and an account younger than the observation window has no recommendation
# yet, which is an absence of evidence and not evidence of use. An account
# with an empty `unused` list is therefore "no finding", never "uses all".
set -euo pipefail

env="${1:-}"
case "$env" in
  dev | test | stage | prod) ;;
  *)
    echo "usage: $0 <dev|test|stage|prod> [--offline DIR]" >&2
    exit 2
    ;;
esac
shift

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tfvars="$root/infrastructure/environments/$env/terraform.tfvars"
# The project is read from the committed tfvars, as the workflows derive
# their identity: a project typed on the command line is the one place a
# wrong environment's findings could be committed under this one's name.
project="$(sed -n 's/^project_id[[:space:]]*=[[:space:]]*"\([a-z][a-z0-9-]*\)"[[:space:]]*$/\1/p' "$tfvars")"
if [ -z "$project" ] || [ "$project" = "unprovisioned" ]; then
  echo "$env has no provisioned project_id in $tfvars; nothing to export" >&2
  exit 1
fi

offline=""
if [ "${1:-}" = "--offline" ]; then
  offline="${2:?--offline needs a directory}"
fi

if [ -n "$offline" ]; then
  dir="$offline"
else
  dir="$(mktemp -d)"
  trap 'rm -rf "$dir"' EXIT
  gcloud projects get-iam-policy "$project" --format=json >"$dir/policy.json"
  gcloud recommender recommendations list \
    --project="$project" --location=global \
    --recommender=google.iam.policy.Recommender \
    --format=json >"$dir/recommendations.json"
fi

render() {
  python3 -I - "$dir/policy.json" "$dir/recommendations.json" "$env" "$project" <<'PY'
import json, sys

policy_path, recs_path, env, project = sys.argv[1:5]
policy = json.load(open(policy_path))
recs = json.load(open(recs_path))

accounts = {}
def account(member):
    email = member.split(":", 1)[1]
    return accounts.setdefault(email, {"granted": set(), "unused": set(), "replacement": set()})

for binding in policy.get("bindings", []):
    for member in binding.get("members", []):
        if member.startswith("serviceAccount:"):
            account(member)["granted"].add(binding["role"])

for rec in recs:
    if rec.get("stateInfo", {}).get("state", "ACTIVE") != "ACTIVE":
        continue
    for group in rec.get("content", {}).get("operationGroups", []):
        for op in group.get("operations", []):
            filters = op.get("pathFilters", {})
            value = op.get("value")
            # An operation names its member and role in one of two ways: by
            # path filters, with `value` the member string (adding a member
            # to an existing binding), or with `value` a whole binding object
            # {"role", "members"} (adding a new binding). Both occur in the
            # recommender's REPLACE_ROLE output; reading only the first made
            # the second either crash the export or vanish from it.
            if isinstance(value, dict):
                role = value.get("role", "")
                members = value.get("members", [])
            else:
                role = filters.get("/iamPolicy/bindings/*/role", "")
                members = [filters.get("/iamPolicy/bindings/*/members/*") or value]
            if not isinstance(role, str) or not role.startswith("roles/"):
                continue
            if not isinstance(members, list):
                continue
            for member in members:
                # A member that is not a string is a shape this script does
                # not know; skipping it is safe because a skipped finding is
                # an absence, which the README already says is not evidence
                # of use.
                if not isinstance(member, str) or not member.startswith("serviceAccount:"):
                    continue
                entry = account(member)
                if op.get("action") == "remove":
                    entry["unused"].add(role)
                elif op.get("action") == "add":
                    entry["replacement"].add(role)

out = {
    "environment": env,
    "project": project,
    "source": "google.iam.policy.Recommender, project-level bindings only",
    # The day the findings were read, so the suite can tell an export taken
    # before the observation window closed from one taken after it.
    "exported_on": __import__("datetime").date.today().isoformat(),
    "accounts": {
        email: {
            "granted": sorted(e["granted"]),
            "unused": sorted(e["unused"]),
            "replacement": sorted(e["replacement"]),
        }
        for email, e in sorted(accounts.items())
    },
}
print(json.dumps(out, indent=2, sort_keys=True))
PY
}

if [ -n "$offline" ]; then
  render
else
  render >"$root/docs/ops/iam-usage/$env.json"
  echo "wrote docs/ops/iam-usage/$env.json; commit it with a disposition for every unused role" >&2
fi

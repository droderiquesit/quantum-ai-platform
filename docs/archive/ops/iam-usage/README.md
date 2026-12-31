# IAM usage, per workload identity (R12-SEC-10050)

The row asks that every workload hold "only the grants it uses". Terraform
says what is granted; only a deployed project says what is used. This
directory is where the second half lands.

- `<env>.json` — written by `scripts/iam-usage-export.sh <env>` after a
  deploy (decision 33.265: it rides the owner's single dev deploy). One entry
  per service account bound at project level: the roles granted, the roles
  the IAM Recommender found unused over its observation window, and the
  roles it suggests in their place. None is committed yet: dev is not
  deployed.
- `dispositions.txt` — one line for every unused role in every export, saying
  what was done about it: `removed <terraform file>` (the role is gone from
  the file that granted it) or `kept <reason>`. qip-acceptance's `iam_usage`
  suite fails while any unused role has no line, while a `removed` role is
  still in its file, or while a `kept` line gives no reason.
- `fixture/` — recorded gcloud output the suite runs the script against, so
  the export's shape is proven without a project.

What the export cannot see: grants made on a single resource (a key, a
secret, a bucket) are outside the recommender, and an account younger than
the observation window has no finding yet. The infra identity stays
admin-wide by design (decision 33.265); its roles are expected here as
`kept` lines naming that decision.

## What rides the deploy, and what follows it

The release step carries only the export's preconditions: the Recommender
API on (`modules/services`), the script, and the disposition check in CI.
Removing a role the export finds unused is **not** part of the release step.
It is a follow-up change, made after the recommender's observation window
has passed on the deployed project, one reviewed Terraform diff per finding,
each recorded here as a `removed` line; and a role kept is a `kept` line with
its reason. Until the first export lands, "only the grants it uses" is
measured by nobody, and that is stated rather than implied.

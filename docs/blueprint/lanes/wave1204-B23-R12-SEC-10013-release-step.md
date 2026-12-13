# R12-SEC-10013 — release step: apply the egress paths and run the crawler probe

**Folded into `wave1210-release-step.md` as the R12-SEC-10013 section
(decision 33.352).** That section is the one to follow; this file is the
lane record it came from.

Lane B23, wave 1204. This is release text for the orchestrator to fold into the
release-step register. It is not run by this lane. Every step below is an
owner act: an apply, a dispatch, or the creation of resources in a project.

## What is already in the tree

- `infrastructure/fleet` declares the agent fleet's deny-all egress, its Google
  API allow (both logged), and two connectivity tests from the fleet subnet:
  Google APIs, expected reachable, and a public address, expected unreachable.
  Its output `egress_probes` reports them after apply.
- The platform root renders the Envoy egress sidecar (`qip-egress`) beside
  qip-api and qip-deepbrain (ADR 0024). Every zone's egress rule writes a
  firewall log.
- The crawler half, new in this lane:
  - **Root output `crawler_egress_probe`.** It holds the Google APIs address
    and the forbidden address the root's own connectivity tests use, on 443.
    `tests/connectivity-tests.tftest.hcl` pins it with the run
    `the_crawler_probe_is_handed_the_destinations_the_planned_tests_use`.
  - **`scripts/probe-crawler-egress.sh`.** It reads every RunService that
    carries the `qip-egress` sidecar from `infrastructure/gitops/envs/<env>/`.
    It asks the live service for its latest ready revision. It then creates
    two connectivity tests from each revision and fails on any answer but the
    expected one.
  - **`qip-acceptance`'s `crawler_egress_probe` suite.** It runs the script
    against a fake `gcloud`.

The crawler probe cannot be a Terraform connectivity test. A Cloud Run revision
is no module output: the manifests own the services, and Config Connector names
the revisions. See `infrastructure/terraform/main.tf` above
`local.connectivity_tests`.

## Preconditions

1. The Network Management API is on in the target project. The root enables
   it only where a broker or a ledger machine is declared (`module "services"`,
   `enable_connectivity_tests`). Where neither is, the owner enables it once:
   `gcloud services enable networkmanagement.googleapis.com --project <project>`.
2. The person running the probe holds `roles/networkmanagement.admin` on the
   project, and `roles/run.viewer` to read the revisions.

## Steps

1. **Fleet root.** Owner apply of `infrastructure/fleet`, after a reviewed plan.
   Record the run URL. Read `terraform -chdir=infrastructure/fleet output -json
   egress_probes`. Then read both tests' results with `gcloud network-management
   connectivity-tests describe <name> --format 'value(reachabilityDetails.result)'`.
   Expect `REACHABLE` for Google APIs and `UNREACHABLE` for the public address.
2. **Platform root.** Run `infra.yml` `up` for the environment, after a
   reviewed plan, then `deploy.yml` and `apps`, as the infrastructure README
   orders them. The Envoy sidecar reaches a running revision only through
   `apps`. Record each run URL.
3. **Crawler probe.** Run this from a checkout at the deployed commit:

   ```
   terraform -chdir=infrastructure/terraform output -json crawler_egress_probe \
     > /tmp/crawler-egress-probe.json
   scripts/probe-crawler-egress.sh dev /tmp/crawler-egress-probe.json
   ```

   Commit its output with the run URLs. It has one line per test and then
   `probe passed: ...`. The record of the refused direct route is each
   `<service>-to-internet-<run>` line reading `expected=UNREACHABLE
   result=UNREACHABLE`.
4. **Allowed-host evidence.** From the same window, commit the firewall log
   entries for one crawler's allowed Google API call and its refused direct
   attempt. Both rules write `INCLUDE_ALL_METADATA`.

The script refuses prod. A person runs that check there by hand, if ever.

## Cost, named before it is spent

- **Connectivity tests.** Each create runs one analysis, billed per analysis
  under Network Intelligence Center's pricing. The probe creates two per
  crawling service: four in dev today, for qip-api and qip-deepbrain. The
  tests stay as records until the owner deletes them. Read the current price
  before running.
- **Applies.** The fleet and platform applies bill what they create. Their own
  plans name it, and this step adds nothing to them.

## What closes R12-SEC-10013

Close it when all of these are committed against the traceability row:

- the fleet probe's two results;
- the crawler probe's output;
- the run URLs of both applies and the sidecar's `apps` dispatch;
- one allowed and one refused log entry.

## Paper boundary

Intact. This step changes no autonomy setting and no order path. All three
layers stand:

1. `infrastructure/terraform/variables.tf` refuses the three live ceilings.
2. `AutonomyLevel::deployable` refuses them in qip-api, qip-fastbrain and
   qip-deepbrain.
3. The qip-edge `Cell` constructor and qip-cost-router's
   `Determinism::Required` arm hold it in the type system.

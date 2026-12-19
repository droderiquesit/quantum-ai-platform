# Provenance notes: creating the two Container Analysis notes once

The deploy pipeline attaches build provenance and an SBOM reference to every
digest it pushes (`.github/workflows/deploy.yml`, step "attach build
provenance and SBOM to the pushed digest and read them back"; scripts in
`.github/provenance/`; R12-CICD-10088). Both are **occurrences** on **notes**
that **a person creates once**, in the build environment's project (dev). The
pipeline creates no note (owner decisions 33.372, 33.384): an identity that can
create notes can invent the thing it then attests, so the CI account holds
`notes.attacher` and `notes.viewer` on these two notes and nothing that creates
one (`modules/binaryauthorization`, flag `provenance_notes_exist`).

| Note id | Kind | What is attached to it |
|---|---|---|
| `qip-build-provenance` | `BUILD` | an in-toto SLSA v1 provenance statement per pushed digest |
| `qip-build-sbom` | `SBOM_REFERENCE` | a reference to the SBOM (its sha256 and where it is kept) per pushed digest |

## Who and where

A person, with their own identity, in the **build project** (the project named
by `project_id` in `infrastructure/environments/dev/terraform.tfvars`). The
identity needs `containeranalysis.notes.create`, which `roles/containeranalysis.notes.editor`
carries. It is not the CI account and must not become it: no key, no
impersonation of `qip-ci-dev`. Do this from your own shell with
`gcloud auth login`.

## Create the notes

```bash
PROJECT=<the build project's id>          # project_id in environments/dev/terraform.tfvars
TOKEN="$(gcloud auth print-access-token)"
API="https://containeranalysis.googleapis.com/v1/projects/${PROJECT}"

# kind BUILD: the provenance note. `build.builderVersion` is required and
# immutable; it names the builder as the pipeline's workflow, not a version
# of any tool.
curl -fsS -X POST -H "Authorization: Bearer ${TOKEN}" -H "Content-Type: application/json" \
  "${API}/notes?noteId=qip-build-provenance" \
  -d '{"shortDescription":"qip build provenance (SLSA v1)","build":{"builderVersion":"qip-deploy-workflow-v1"}}'

# kind SBOM_REFERENCE: the SBOM reference note, for SPDX 2.3, the format
# trivy writes in the deploy step.
curl -fsS -X POST -H "Authorization: Bearer ${TOKEN}" -H "Content-Type: application/json" \
  "${API}/notes?noteId=qip-build-sbom" \
  -d '{"shortDescription":"qip SBOM reference","sbomReference":{"format":"SPDX","version":"2.3"}}'
```

The note's `kind` is output only: it is set by which detail the body carries
(`build` gives `BUILD`, `sbomReference` gives `SBOM_REFERENCE`), so the bodies
above name no `kind`. Read each back and check it:

```bash
curl -fsS -H "Authorization: Bearer ${TOKEN}" "${API}/notes/qip-build-provenance" | jq '{name, kind}'
curl -fsS -H "Authorization: Bearer ${TOKEN}" "${API}/notes/qip-build-sbom" | jq '{name, kind}'
```

Expected: `projects/<project>/notes/qip-build-provenance` with `"kind": "BUILD"`, and
`projects/<project>/notes/qip-build-sbom` with `"kind": "SBOM_REFERENCE"`. A
create that answers 409 means the note already exists; read it and stop.

## Where this sits in the release

The order is fixed, and the second step fails if the first has not happened:

1. **Create the two notes** (this page).
2. **Apply the flag patch**
   `docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-notes-flag.patch`
   (dev `provenance_notes_exist = true`). Terraform then binds the pipeline's
   account on those two notes; a binding on a note that does not exist fails at
   apply, which is why the flag is false until a person says the notes exist.
3. **`infra.yml` `up`**, with its plan shown first.
4. **`deploy.yml`** on dev. The attach step runs only on the build
   environment's own run.

After a deploy, `.github/provenance/verify-attached.sh IMAGE@DIGEST PROJECT`
reads the provenance and the SBOM reference back from the registry. It writes
nothing and is the post-deploy check.

## What this page does not cover

The SBOM file itself is kept as the deploy run's artifact for 90 days; the
reference records its sha256 and the run's address. Keeping it longer is a
separate decision with its own storage and its own grant.

## Where the shapes come from

The note and occurrence bodies follow the Grafeas protos the Artifact Analysis
API serves (`proto/v1/sbom.proto`, `grafeas.proto`, `build.proto` and
`intoto_statement.proto` in `github.com/grafeas/grafeas`, read from
`raw.githubusercontent.com` on 2026-12-19). The Google-rendered REST reference
on cloud.google.com was not readable when this was written (the Occurrence
page answered 404 at the addresses tried) and no real response has been seen,
so the first deploy's `verify-attached.sh` is the proof, and a difference
between a real response and these shapes is fixed in the scripts, not here.

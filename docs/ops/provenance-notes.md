# Provenance notes: creating the three Container Analysis notes once

The deploy pipeline attaches build provenance, an SBOM reference and the image
scan result to every digest it pushes (`.github/workflows/deploy.yml`, step
"attach build provenance, SBOM and scan result to the pushed digest and read
them back"; scripts in `.github/provenance/`; R12-CICD-10088, R12-CICD-9108).
Each is an **occurrence** on a **note** that **a person creates once**, in the
build environment's project (dev). The pipeline creates no note (owner
decisions 33.372, 33.384): an identity that can create notes can invent the
thing it then attests, so the CI account holds `notes.attacher` and
`notes.viewer` on these three notes and nothing that creates one
(`modules/binaryauthorization`, flag `provenance_notes_exist`).

| Note id | Kind | What is attached to it |
|---|---|---|
| `qip-build-provenance` | `BUILD` | an in-toto SLSA v1 provenance statement per pushed digest |
| `qip-build-sbom` | `SBOM_REFERENCE` | a reference to the SBOM (its sha256 and where it is kept) per pushed digest |
| `qip-build-scan` | `DSSE_ATTESTATION` | an in-toto vulnerability attestation of the Trivy scan of that digest (counts, the severity bar, the result's sha256 and where it is kept) |

## Who and where

A person, with their own identity, in the **build project** (the project named
by `project_id` in `infrastructure/environments/dev/terraform.tfvars`). The
identity needs `containeranalysis.notes.create`, which `roles/containeranalysis.notes.editor`
carries. It is not the CI account and must not become it: no key, no
impersonation of `qip-ci-dev`. Do this from your own shell with
`gcloud auth login`.

## Create the notes

Terraform cannot declare these notes: the provider's
`google_container_analysis_note` (v6.12) takes an attestation authority and
nothing else, so there is no resource that makes a `BUILD` or an
`SBOM_REFERENCE` or `DSSE_ATTESTATION` note. A committed script creates them
from committed note files (`infrastructure/provenance/notes/qip-build-provenance.json`,
`qip-build-sbom.json` and `qip-build-scan.json`):

```bash
gcloud auth login                              # your own identity, not the CI account
scripts/create-provenance-notes.sh <the build project's id>   # project_id in environments/dev/terraform.tfvars
```

The script reads each note first and leaves one that exists alone, creates the
rest with `POST .../notes?noteId=<id>`, reads each back, and refuses unless the
service reports the kind the note's name promises. A note's `kind` is output
only: it is set by which detail the body carries (`build` gives `BUILD`,
`sbomReference` gives `SBOM_REFERENCE`, `dsseAttestation` gives
`DSSE_ATTESTATION`), so the note files name no `kind`.
Expected output ends `all three notes exist with their kinds.` A note of the wrong
kind is refused, not repaired: delete it by hand and run the script again.

## Where this sits in the release

The order is fixed, and the second step fails if the first has not happened:

1. **Create the three notes** (this page).
2. **Apply the flag patch**
   `docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-provenance-notes-flag.patch`
   (dev `provenance_notes_exist = true`). Terraform then binds the pipeline's
   account on those three notes; a binding on a note that does not exist fails at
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

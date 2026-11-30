# Argo CD v3.5.4 — provenance

`upstream/install.yaml` is the non-HA install manifest at tag v3.5.4, copied
byte for byte on 2026-11-29:

```
https://raw.githubusercontent.com/argoproj/argo-cd/v3.5.4/manifests/install.yaml
(version read from https://raw.githubusercontent.com/argoproj/argo-cd/v3.5.4/VERSION → 3.5.4)
sha256  1feb02cc7bacf3a379da58b0ca8c6f07d18288cd04d531dabd08816375e5e010
34050 lines; 3 CRDs, 6 Deployments, 1 StatefulSet, 8 Services, 7 NetworkPolicies, 2 empty Secrets; no Job
```

**Why v3.5.4 and not `stable`.** This file used to vendor whatever `stable`
named (3.5.2 on 2026-09-04). On 2026-11-29 `stable` names 3.6.3, a minor
release this platform has not reviewed. v3.5.4 is chosen instead because it is
the first 3.5 release fixing CVE-2026-77459, the CRITICAL in Argo CD's own
binary that `vendor.yml` run 32 (`39087301496`, 2026-10-18) refused the
derived image on (`fixed │ v3.5.2+dirty │ 3.3.15, 3.4.10, 3.5.4, 3.6.0-rc2`),
and a patch release on the line already reviewed is the smallest move that
clears it. Against the v3.5.2 file (sha256 `9a87f2b3…85a5c5`), `diff` shows
exactly eight changed lines, each `quay.io/argoproj/argocd:v3.5.2` becoming
`:v3.5.4`; no CRD, RBAC rule, NetworkPolicy or other image changed. Whether
v3.5.4 carries any other CRITICAL is not known here: no scanner ran in this
session. `vendor.yml` decides that when the owner dispatches it.

Images it names, and their index digests as resolved from each registry's
v2 API (`docker-content-digest` of the tag's manifest list):

| upstream | digest | in the bootstrap? |
|---|---|---|
| `quay.io/argoproj/argocd:v3.5.4` (8 containers) | `sha256:49dff79439bb38b1b942b19a113fe1fec7e6b6c671ddf9fe6a4a7c46bde0b77b` | yes |
| `public.ecr.aws/docker/library/redis:8.2.3-alpine` | `sha256:08ad0b1d280850169a790dba1393ff7a90aef951fc19632cf4d3ce4f78e679ba` | yes |
| `ghcr.io/dexidp/dex:v2.45.1` | `sha256:8499afd690c437f52301efd2b05b2455da5bd2dfc20332cd697dc9937f808462` | **no** — Dex is deleted by `base/kustomization.yaml`; the digest is recorded so a reviewer who re-enables SSO knows what the upstream file names |

The redis row is what `install.yaml` names, and the bootstrap does not run
those bytes: the dev overlay replaces the reference with `vendor/redis` at
`sha256:e957842a3e7962bfe3e5ab9814eab06e029a2f0d7b0f5d74178af12713b9ab4d`,
the `8.2.9-alpine` line in `infrastructure/egress/vendored-images.txt`. Read
2026-10-24 at public.ecr.aws: `8.2.3-alpine` still names `08ad0b1d…`, the
pinned `e957842a…` still resolves, and the tag `8.2.9-alpine` now names
`sha256:5f2e6a105b2a8cc721911d5d29aadb032c25fe55b43e829e3d03413753ff47c2`
(rebuilt upstream). The pin is by digest, so nothing it deploys moved.

`upstream/kustomization.yaml` is the one file beside it that is not
upstream's: a kustomization naming `install.yaml`, because kustomize refuses
a base that references a file outside its own directory and admits a
directory. Recorded here so this note covers every byte under `upstream/`:

```
sha256  b748b7715b56a19f4b19c07cf31b98dfee4380d6533b6c12ca1bd15392aeaa3b  upstream/kustomization.yaml
```

## What actually runs is a patched Argo CD, not this digest

`vendored-images.txt` names `quay.io/argoproj/argocd@sha256:49dff794...`
(v3.5.4; it named v3.5.2's `e2aadfa...` until 2026-11-29) and that line is
the reviewed base — but the overlays do not point at it. They point at
`vendor/argocd-patched`, built by `vendor.yml` from that base, because the
upstream image fails the platform's own CRITICAL gate on CVE-2025-68121 and no
upstream release fixes it. The bump to v3.5.4 answers a second, different
finding (CVE-2026-77459, in Argo CD's own binary, fixed upstream); it does not
answer this one, so the derived image is still needed.

The finding is in two third-party binaries Argo CD *downloads* rather than
builds: `hack/installers/install-kustomize.sh` fetches the prebuilt kustomize
release tarball, which is why a go1.24.0 binary sits inside an image whose own
builder stage is far newer. `git-lfs` is deleted in the derived image (nothing
here uses Git LFS) and `kustomize` is rebuilt from its own tagged source at the
same v5.8.1 on a patched toolchain. `infrastructure/docker/argocd-patched.Dockerfile`
carries the argument and the build-time assertions.

**The derived digest is per-environment**, and that is a property of the build
rather than a choice: a container build is not reproducible byte-for-byte, so
each environment's `vendor.yml` run produces its own. Only `dev` has one that
was actually built —
`sha256:d0c2521327609c71da266792ccf3118f39df71e74205695d518bcedebce63f49`,
from run 31 on 2026-10-12, the first vendor run into `algorik-qip-dev`.
It replaced run 26's `sha256:04fbf149…` (2026-09-20), which was built into
the project the 2026-09-13 teardown left behind and is not in this
project's registry: `infra.yml` run 109 found `argocd-redis` at
`Init:ImagePullBackOff` on exactly that pin. The value in the `test`, `stage` and `prod`
overlays is run 26's string standing in for one nothing has produced, which
is safe only because those three environments carry `project_id =
"unprovisioned"` and their registry paths say so on their face. Provisioning
any of them means running `vendor.yml` for it and pinning the digest that run
prints.

**The dev pin above is stale by design until the owner dispatches
`vendor.yml`.** `d0c25213…` was built from the v3.5.2 base, and `vendor.yml`
run 32 refused exactly those bytes on CVE-2026-77459. No digest for a v3.5.4
derived image exists yet, because only a `vendor.yml` run can produce one, and
agents may not dispatch it. So `overlays/dev/kustomization.yaml` still names
`d0c25213…`, and that is a known-refused image, not a reviewed one: after the
owner's dispatch, take the digest from the run's
`::notice title=derived image ready::vendor/argocd-patched = sha256:…` line
and replace it there, in its own commit. Writing a guessed digest instead
would name an image nothing built.

The two images that run are in `infrastructure/egress/vendored-images.txt`;
`overlays/<env>/kustomization.yaml` moves them to the environment's registry
at those digests. Dex is not vendored because nothing configures it: the
admin account is off and there is no SSO connector, so the identity that
operates Argo CD is the Kubernetes one.

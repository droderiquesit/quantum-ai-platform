# Creating the `qip-release-standing` Secret (R12-OBS-9156, decisions 33.205, 33.386)

The release-standing verification Job (`infrastructure/gitops/kargo/overlays/dev/release-verify.yaml`)
mounts a Kubernetes Secret named `qip-release-standing`, key `token`, as a
file. Its value is the Monitor credential qip-api already accepts in
`QIP_TOKEN_MONITOR_FILE`; no second credential exists. The Secret's source of
truth is Secret Manager, created by the deploy identity in the owner's project
(33.205). No committed ExternalSecret carries it: the external-secrets operator
is not installed on the control plane, and a manifest for a CRD that is not
there fails the sync. This step is the glue, and
`qip-acceptance`'s `gitops` suite pins the secret name, the key and the mount.

1. Read the Monitor credential from the secret qip-api mounts, as the deploy
   identity (never paste it into a shell history or a ticket):

   ```
   gcloud secrets versions access latest --secret=qip-token-monitor-dev \
     --project=algorik-qip-dev > /dev/shm/monitor.token
   ```

2. Create the Kubernetes Secret on the Kargo control plane, from the file:

   ```
   kubectl -n qip create secret generic qip-release-standing \
     --from-file=token=/dev/shm/monitor.token
   shred -u /dev/shm/monitor.token
   ```

3. Run `scripts/post-deploy/release-standing.sh` once qip-api is deployed.

Rotating the Monitor credential means repeating steps 1 and 2.

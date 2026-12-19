# The ledger writer's boot image

`provision.sh` and `qip-ledgerd.service` are the two source-tree members
`.github/workflows/image-ledger.yml` bakes into the ledger's boot image
(R12-LEDGER-10179, R12-LEDGER-7009, decision 33.169), beside the attested
`qip-ledgerd` binary, the attested vendored Envoy (the ledger's one-host
Spanner proxy, `infrastructure/egress/envoy-ledgerd.yaml`), the reviewed
`qip-fetch-secret` helper and the trust files out of the same attested image.
The workflow takes the two members from the default branch, never from the
dispatched tree, for the reason `infrastructure/images/execution-node/README.md`
gives for the node's.

What `modules/ledgerd/startup.sh.tftpl` requires of the image, and so what
`provision.sh` creates and checks: `/usr/local/bin/qip-ledgerd`,
`qip-ledgerd.service`, the `qip-ledger` user the unit runs as,
`/usr/local/bin/envoy`, `/usr/local/bin/qip-fetch-secret` and the pinned
Google roots under `/etc/qip/trust`.

The workflow is a protected patch until the release step applies it:
`docs/blueprint/lanes/wave1204-B135-R12-LEDGER-10179-image-ledger-protected.patch`.

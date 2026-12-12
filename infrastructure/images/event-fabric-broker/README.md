# The event-fabric broker's boot image

`provision.sh` and `qip-fabricd.service` are the two source-tree members
`.github/workflows/image-broker.yml` bakes into the broker's boot image
(R12-SEC-9128, decision 33.14), beside the attested `qip-fabricd` binary and
the trust files out of the same attested image. The workflow takes both from
the default branch, never from the dispatched tree, for the reason
`infrastructure/images/execution-node/README.md` gives for the node's.

The workflow is a protected patch until the release step applies it:
`docs/blueprint/lanes/wave1204-B23-R12-SEC-9128-broker-bake-protected.patch`.

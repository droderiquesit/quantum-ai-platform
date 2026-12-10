# ADR (draft, number to be assigned): The gateway sends only approved provider-model pairs

Status: Proposed

Row: R12-SEC-9078. Ruling: `owner-decisions-2026-11-29.md`, decision 13 (agent fleet custody).

## Context

`scripts/model-gateway.mjs` defaulted a provider to `custom`, so any base URL
somebody typed received repository source, and any model id the provider
accepted was billed. "Approved models only" held for no host and no model.

## Decision

1. `scripts/fleet/approved-models.json` lists the approved providers and, per
   provider, the approved model ids. It lists the `vertex` preset and no model
   id. A model id enters it by a reviewed commit after ADR 0102 gate 4 has
   observed that model.
2. `chatCompletion` (the one function that sends) refuses before the token is
   fetched and before any byte leaves when the configuration's provider is
   `custom`, is not a preset, is not on the list, or names a model the list
   does not hold. A list that cannot be read approves nothing.
3. The fleet worker refuses the same way before it writes a ledger
   reservation, so a refused pair is neither a call nor a billed transport
   failure.

## Consequences

The fleet does not run until a reviewed commit adds a model id. The
`huggingface` preset is no longer sendable from the committed configuration.

## Not decided here

Moving `roles/aiplatform.user` from the worker's identity to a separate
gateway identity (the second half of the ruling) needs a gateway service the
worker calls; the worker is the gateway today. That is a design with a cost
and an apply, and it waits on the owner.

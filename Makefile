# The gates, runnable locally.
#
# Every target here has a counterpart job in .github/workflows/algorik-ci.yml, and the
# command is the same command. That is the whole point: a contributor who runs
# `make` and sees green should not then be surprised by CI, and a CI failure
# should be reproducible in one line rather than by reading YAML.
#
# Ordered cheapest-first, same as CI. A formatting mistake fails in seconds
# instead of after the test suite.
#
# `make` with no target runs the gates that need no network. `make all` adds
# the ones that do (the advisory database, the Terraform provider schema).

SHELL := /usr/bin/env bash
.SHELLFLAGS := -euo pipefail -c
.DEFAULT_GOAL := check

# CI fails on any warning. Locally it does too, so the two agree.
export RUSTFLAGS ?= -D warnings
export CARGO_TERM_COLOR ?= always

TERRAFORM_DIR := infrastructure/terraform
ENVIRONMENTS_DIR := infrastructure/environments

.PHONY: check all fmt fmt-check lint test test-release build release \
        deps secrets audit deny sbom tf-fmt tf-tfvars tf-validate infra e2e acceptance \
        count doc clean help

# ---------------------------------------------------------------------------
# The offline gate set. This is what `make` runs, and what must pass before a
# push. Nothing here reaches the network beyond the toolchain.
# ---------------------------------------------------------------------------

check: fmt-check lint test deps secrets hooks
	@echo "offline gates: all passed"

# Everything, including the gates that need a network.
all: check build audit deny sbom infra
	@echo "all gates: all passed"

# ---------------------------------------------------------------------------
# Rust
# ---------------------------------------------------------------------------

fmt:
	cd backend && cargo fmt --all

fmt-check:
	cd backend && cargo fmt --all --check

lint:
	cd backend && cargo clippy --workspace --all-targets --all-features

test:
	cd backend && cargo test --workspace --all-features

# The same suite, reported honestly.
#
# Summing `test result: ok. N passed` misses a failing binary entirely — it
# prints `FAILED` instead and contributes nothing — so the count comes back
# lower and still looks clean. This target counts both columns and exits
# non-zero if anything failed. Quote its output, not a grep.
count:
	./scripts/count-tests.sh

# A green debug test suite that cannot be released is not a green build. The
# release profile also catches the optimisation-dependent problems debug hides.
build release:
	cd backend && cargo build --workspace --release --locked

# The two suites worth naming separately, because they are the ones that answer
# "does the platform work" rather than "does this function work".
#
# `e2e` is the single automated run through all seven layers, from a discovered
# source to a realised fill to a counterfactual to a model update.
e2e:
	cd backend && cargo test -p qip-acceptance --test e2e -- --nocapture

acceptance:
	cd backend && cargo test -p qip-acceptance

doc:
	cd backend && cargo doc --workspace --no-deps

# ---------------------------------------------------------------------------
# Policy
# ---------------------------------------------------------------------------

# The dependency policy. See docs/adr/0009-tiered-dependency-policy.md: the
# decision core keeps serde and serde_json and nothing else.
deps:
	./scripts/check-dependencies.sh

# The tree, then every line any commit added. This comment said "runs on the
# diff, not the history" while the target read the tree, so a credential
# committed and later deleted passed it. A finding in an old commit that has
# been read and rotated is recorded in scripts/secrets-reviewed.txt, which is
# what keeps the history scan from failing for ever on it.
secrets:
	./scripts/check-secrets.sh
	./scripts/check-secrets.sh --history

# The repository's change-management hooks: the guard refuses destructive
# commands before Bash executes them, the formatter runs after edits.
# Both have been broken in ways that were invisible until exercised.
hooks:
	python3 .claude/hooks/test_hooks.py

# Needs the advisory database, so it is not in the offline set.
audit:
	cd backend && cargo audit --deny warnings

# The name-list and the advisory database are two different checks: `deps`
# above holds `Cargo.lock` to the eleven permitted package *names*;
# `backend/deny.toml` holds the versions and licences behind those names —
# no duplicate version of a permitted crate, no licence outside the observed
# set, no advisory, no registry but crates.io. Same reason as `audit`, and the
# same database: this fetches from the network, so it is not in the offline
# set either.
deny:
	cd backend && cargo deny check

sbom:
	cd backend && cargo cyclonedx --format json --all

# ---------------------------------------------------------------------------
# Infrastructure
#
# `tf-validate` needs `terraform init`, which downloads the provider schema.
# The structural properties that a plan would *not* catch — the execution
# node having no external address, every Cloud Run service opting into the
# admission policy, no workload identity holding delete on the evidence
# bucket — are asserted by Rust tests in `make test`, and those need no
# network at all.
# ---------------------------------------------------------------------------

infra: tf-fmt tf-tfvars tf-manifests tf-validate

tf-fmt:
	terraform -chdir=$(TERRAFORM_DIR) fmt -check -recursive

# The per-environment inputs, which neither target around this one reads.
#
# `tf-fmt` recurses under `infrastructure/terraform` and `infrastructure/
# environments` is its sibling; `terraform validate` never opens a `.tfvars`
# at all, because it checks the configuration rather than the values handed to
# it. So a `terraform.tfvars` that was not parseable HCL passed `make all` and
# the first thing to notice would have been an operator's apply.
#
# `ci.yml`'s infrastructure job has run exactly this since a100d9a. It is here
# so the local gate and CI agree: `make all` green while CI is red is worse
# than no local gate, because it teaches people the local gate is the one that
# counts.
#
# Exit 3 is valid HCL in non-canonical layout and prints only a file name;
# exit 2 is a parse error and prints terraform's own diagnostic. Neither is a
# value check — a project id carrying `$(…)` is perfectly valid HCL. What
# refuses that is the validation on each variable and the charset guard each
# workflow runs over what its own `sed` pulled out.
tf-tfvars:
	terraform fmt -check -recursive $(ENVIRONMENTS_DIR)

# The manifests Argo CD renders, which none of the three targets around this
# one opens. `terraform fmt` recurses over HCL and stops at the directory
# boundary; `validate` checks the configuration. The Rust suites do read these
# files, and read them as *text* — `gitops.rs` counts the ones whose bytes
# contain a principal — which cannot tell a well-formed document from a
# broken one. So a malformed `invokers.yaml` passed `make check`, passed CI,
# and was found by Argo CD ten minutes into an `apps` dispatch, reported as a
# sync timeout rather than as a file that would not parse.
tf-manifests:
	./scripts/check-manifests.py

tf-validate:
	terraform -chdir=$(TERRAFORM_DIR) init -backend=false
	terraform -chdir=$(TERRAFORM_DIR) validate

# Deliberately absent: an `apply` target, and any deploy target.
#
# `terraform apply` against this configuration creates Cloud Run services, a
# KMS keyring, a workload identity pool and a set of service accounts in a
# real project, and a Makefile target is exactly the wrong affordance for
# that — too close to `make test` on the keyboard and in the mind. There is
# one deployment path and it is not here: docs/operations/deployment-path.md
# names it (infra.yml for dev/test/stage, scripts/bootstrap-deploy.sh for
# the first apply and for prod, deploy.yml for every image).

clean:
	cd backend && cargo clean

help:
	@echo "check      the offline gates; this is the default and what CI runs first"
	@echo "all        check, plus release build, audit, sbom, terraform validate"
	@echo "fmt        rewrite formatting; fmt-check only reports"
	@echo "lint       clippy across the workspace, all targets, warnings are errors"
	@echo "test       the whole test suite"
	@echo "count      the suite's passing AND failing counts; red exits non-zero"
	@echo "e2e        the single end-to-end run through all seven layers"
	@echo "acceptance the workspace-level acceptance suite"
	@echo "build      release build, locked"
	@echo "deps       the dependency policy"
	@echo "secrets    secret scan over the tree and over the whole history"
	@echo "audit      cargo audit; needs the advisory database"
	@echo "deny       cargo deny; licences, duplicate versions, sources; needs the advisory database"
	@echo "sbom       cyclonedx bill of materials"
	@echo "infra      terraform fmt and validate; needs the provider schema"
	@echo "doc        rustdoc for the workspace"

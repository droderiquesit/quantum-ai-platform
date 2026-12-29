//! The Deep Brain node's parts, separated from the process that runs them.
//!
//! `main.rs` is a composition root and nothing else, for the same reason it is
//! one in `qip-fastbrain`: a rule buried in `fn main` can only be checked by
//! starting a process and watching it. The cadence arithmetic, the readiness
//! decision an operator reads at three in the morning, and the environment
//! parsing that decides what this node will do are each reachable from a test
//! that asserts the property directly.
//!
//! # Why this node is not the fast brain with different numbers
//!
//! The two nodes share a shape — bounded run loop, blocking health surface,
//! loopback quiesce, documented flush — and share almost none of their
//! reasoning, because they are answerable for opposite things.
//!
//! The fast brain's whole guarantee is a *ceiling*: a cycle that takes too long
//! has failed at the thing it exists to do, so its budget may be tightened by
//! configuration and never raised, and a run of breaches takes it out of
//! rotation.
//!
//! The deep brain has no such ceiling and must not pretend to. Research, causal
//! reasoning, simulation and optimisation take as long as they take, and a
//! cycle here may legitimately call a language model and block for minutes. So
//! the one-directional guard runs the *other way*: [`config`] enforces a floor
//! under the cycle interval, because the failure mode worth refusing at
//! start-up is a deep brain configured with a fast brain's cadence — a loop
//! that spins, bills for model calls and finishes nothing.
//!
//! That difference propagates into readiness. In [`status`] a slow cycle is
//! never a reason to report unready and never a reason to fail liveness; the
//! reasons are that the node is stopping, halted, has not finished a first
//! cycle yet, has stopped finishing cycles at all, or keeps failing them. See
//! [`status::Unready`], where each is written down next to why.
//!
//! The rule this node exists to enforce — that nothing it hosts can reach a
//! venue — is in [`roster`], and it is checked before anything in [`node`] is
//! allowed to run.
//!
//! # The one hosted model, and what stands in front of it
//!
//! This is also the only binary that may construct a hosted language model
//! (ADR 0037, decision 4), and the three preconditions it constructs one
//! behind are in [`attestation`] and [`language`] rather than in `main`: a
//! credential
//! resolved through the `_FILE` indirection, a committed attestation that a
//! named operator read the provider's terms, and that attestation naming the
//! provider the chosen model pins. A missing precondition withholds the
//! adapter, names itself and its variable on the banner, and leaves the
//! deterministic templates narrating — which is what every deployment does
//! today.

pub mod acquisition_dispatch;
pub mod ambient_agency;
pub mod ambient_coverage;
pub mod ambient_journal;
pub mod ambient_models;
pub mod ambient_tasks;
pub mod artifacts;
pub mod assembly;
pub mod attestation;
pub mod brains;
pub mod breadth;
pub mod campaign;
pub mod cognition;
pub mod config;
pub mod connectors;
pub mod discovery;
pub mod evolution;
pub mod features;
pub mod fusion_clock;
pub mod health;
pub mod language;
pub mod learning;
pub mod manifest_registry;
pub mod market_state_route;
pub mod node;
pub mod now;
pub mod openobserve;
pub mod operations;
pub mod reference;
pub mod reflex_consumer;
pub mod research;
pub mod research_plan;
pub mod roster;
pub mod scout;
pub mod scout_records;
pub mod signal_mapper;
pub mod source_alpha;
pub mod status;
pub mod succession;
pub mod tick_book;
pub mod tick_desk;
pub mod trust;
pub mod warehouse;

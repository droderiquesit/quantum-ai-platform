//! `qip-quantum-profit` — the v13.0 Quantum for Profit controls.
//!
//! Every quantum or quantum-inspired candidate is benchmarked against a
//! classical solver on the same instance. Hardware is admitted only through
//! the measured benchmark protocol, QPU work is asynchronous and costed, and
//! no result enters a decision without classical verification. This crate is
//! paper and simulation only: it submits no hardware job and moves no money.

pub mod benchmark;
pub mod job;
pub mod portfolio;
pub mod pqc;
pub mod qml;
pub mod routing;

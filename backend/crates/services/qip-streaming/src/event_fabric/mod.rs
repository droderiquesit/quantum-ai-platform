//! Broker core: partitions, producer table, groups, QoS admission — ADR 0100 §1.
//!
//! Scaffolded by SLICE-50.

pub mod acl;
pub mod admission;
pub mod broker;
pub mod group;
pub mod managed;
pub mod mirror;
pub mod mirror_checkpoint;
pub mod partition;
pub mod peer_accounts;
pub mod producer;
pub mod service;
pub mod sink;

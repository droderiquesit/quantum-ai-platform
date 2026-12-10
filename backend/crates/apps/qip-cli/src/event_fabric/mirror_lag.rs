//! ADR 0119 §2: `qip event-fabric mirror-lag`, how far one mirrored
//! partition is behind its source region (R12-FABRIC-7042).
//!
//! It reads the mirror's durable checkpoint file the way [`super::lag`] reads
//! a group's committed offset: from the record the mirror itself wrote, not
//! from the source region. The file carries the position the target
//! acknowledged and the committed bound the source last answered, so the
//! figure is the one the `qip_fabric_mirror_lag_records` gauge was set from,
//! and it can be read while the source is the thing that is unreachable.
//!
//! A partition with no checkpoint file is refused, not reported as a lag of
//! zero: a mirror that never ran is not caught up. A file that does not parse
//! is refused for the same reason the mirror refuses to start on it.
//!
//! The figure is as old as the mirror's last measured pass. It says so by
//! naming the committed bound it was computed against, so an operator can
//! tell a stale bound from a current one.

use std::collections::BTreeMap;
use std::path::Path;

use qip_core::error::{Error, Result};
use qip_streaming::event_fabric::mirror::SourcePartition;
use qip_streaming::event_fabric::mirror_checkpoint::read_checkpoint;

use super::{Environment, Outcome};

/// `qip event-fabric mirror-lag`.
pub const SUBCOMMAND: &str = "mirror-lag";

const USAGE: &str = "usage: qip event-fabric mirror-lag --checkpoint-dir <directory> \
                     --source-region <region> --stream <name> --partition <number>";

/// What the subcommand takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorLagArguments {
    pub checkpoint_dir: String,
    pub source_region: String,
    pub stream: String,
    pub partition: u32,
}

/// Parse the arguments after `mirror-lag`, refusing an unknown or repeated
/// flag, a missing one, and a partition that is not a number.
pub fn parse_arguments(arguments: &[String]) -> Result<MirrorLagArguments> {
    const FLAGS: [&str; 4] = [
        "--checkpoint-dir",
        "--source-region",
        "--stream",
        "--partition",
    ];
    let mut found: BTreeMap<&str, &str> = BTreeMap::new();
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let Some(flag) = FLAGS.iter().find(|flag| **flag == argument.as_str()) else {
            return Err(Error::invalid(format!(
                "unknown argument {argument:?}; {USAGE}"
            )));
        };
        let Some(value) = rest.next() else {
            return Err(Error::invalid(format!("{flag} needs a value; {USAGE}")));
        };
        if found.insert(flag, value.as_str()).is_some() {
            return Err(Error::invalid(format!("{flag} was given twice; {USAGE}")));
        }
    }
    let required = |flag: &str| {
        found
            .get(flag)
            .filter(|value| !value.trim().is_empty())
            .map(|value| (*value).to_string())
            .ok_or_else(|| Error::invalid(format!("{flag} is required; {USAGE}")))
    };
    let partition_text = required("--partition")?;
    let partition = partition_text.parse::<u32>().map_err(|_| {
        Error::invalid(format!(
            "--partition must be a partition number, not {partition_text:?}; {USAGE}"
        ))
    })?;
    Ok(MirrorLagArguments {
        checkpoint_dir: required("--checkpoint-dir")?,
        source_region: required("--source-region")?,
        stream: required("--stream")?,
        partition,
    })
}

pub fn run(arguments: &[String], _environment: &Environment) -> Result<Outcome> {
    let arguments = parse_arguments(arguments)?;
    let source = SourcePartition {
        region: arguments.source_region.clone(),
        stream: arguments.stream.clone(),
        partition: arguments.partition,
    };
    let at = format!(
        "{}.{}:{}",
        arguments.source_region, arguments.stream, arguments.partition
    );
    let Some(record) = read_checkpoint(Path::new(&arguments.checkpoint_dir), &source)? else {
        return Err(Error::invalid(format!(
            "no mirror checkpoint for {at} under {}: a mirror that never ran is not caught up, \
             so there is no lag to report. Check the directory the mirror was started with",
            arguments.checkpoint_dir
        )));
    };
    Ok(Outcome {
        lines: vec![format!(
            "MIRROR LAG {at}: {} (next offset {}, source committed {})",
            record.lag_records()?,
            record.checkpoint.next_offset,
            record.source_committed
        )],
        code: 0,
    })
}

//! The cross-region mirror's copy-and-checkpoint logic, as a function over
//! committed source batches and a checkpoint (ADR 0119 §1, "Dependency
//! direction").
//!
//! No socket and no clock is here. The mTLS client to the source fabric, the
//! producer into the target and the durable checkpoint are composed in the
//! binary that runs the mirror; this module is the part whose mistakes lose or
//! invent records, so it is the part that is tested without a network.
//!
//! # What [`plan_copy`] promises, and why each promise is the mirror's
//!
//! * **Only committed records are copied.** A row at or above the source's
//!   committed bound is refused, not skipped: it is a fetch that read past
//!   what the source acknowledged, and a copy of an unacknowledged record is
//!   a fact the source region does not hold (ADR 0119 "what would make this
//!   wrong": a mirror writing what the source did not commit).
//! * **Idempotence is by source position.** A row below the checkpoint is a
//!   duplicate and is dropped and counted, so a restart that re-fetches from
//!   an earlier offset copies nothing twice.
//! * **A missing source offset is a gap, never a skip.** The plan carries a
//!   [`MirrorGap`] naming the offsets, for the caller to journal as an
//!   `EventFabricGap` in the target stream. The row after a gap cannot be
//!   chained to its predecessor, which the mirror does not hold, so that one
//!   link is taken on the row's own hash; every later link is verified.
//! * **The batch chain is verified before anything is produced** (ADR 0104):
//!   the bytes must hash to the hash the row carries, decode complete at the
//!   offset the row claims, and name the previous batch's hash the mirror
//!   last copied. A plan with a broken chain is an error and copies nothing,
//!   so the target never holds a prefix of a poisoned run.
//! * **Rows arrive in strictly ascending offset order.** Anything else is a
//!   fetch the mirror cannot reason about, and is refused.

use qip_core::error::{Error, Result};
use qip_events::event_fabric::codec::{Batch, ContentHash, DecodeOutcome};

use super::managed::CommittedBatch;

/// The source partition a mirror reads: where its records are a fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourcePartition {
    pub region: String,
    pub stream: String,
    pub partition: u32,
}

impl SourcePartition {
    /// The stream the copies are produced into in the target region:
    /// `<source-region>.<stream>`. Nothing but the mirror may write to it
    /// (ADR 0119 §1), which is what keeps a copy from becoming a new fact.
    pub fn target_stream(&self) -> Result<String> {
        region_qualified(&self.region, &self.stream)
    }
}

/// `<region>.<stream>`, refusing a region that is not a lowercase DNS-style
/// label and a stream that is empty. A region containing a dot would make
/// `a.b` + `c` and `a` + `b.c` the same target stream.
pub fn region_qualified(region: &str, stream: &str) -> Result<String> {
    let label = !region.is_empty()
        && region
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    if !label {
        return Err(Error::invalid(format!(
            "mirror source region `{region}` is not a lowercase label of letters, digits and \
             hyphens; a dot in it would make two different sources one target stream"
        )));
    }
    if stream.trim().is_empty() {
        return Err(Error::invalid(
            "a mirror needs the source stream's name to qualify it",
        ));
    }
    Ok(format!("{region}.{stream}"))
}

/// How far the mirror has had copies acknowledged by the target: the next
/// source offset it needs and the hash of the last batch it copied.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MirrorCheckpoint {
    pub next_offset: u64,
    pub last_batch_hash: Option<String>,
}

impl MirrorCheckpoint {
    fn validate(&self) -> Result<()> {
        if self.next_offset == 0 && self.last_batch_hash.is_some() {
            return Err(Error::invalid(
                "a mirror checkpoint at offset zero cannot name a last batch hash",
            ));
        }
        Ok(())
    }
}

/// One source batch to produce into the target stream, with the position it
/// came from so the copy can be told apart from a new fact.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorCopy {
    pub region: String,
    pub stream: String,
    pub partition: u32,
    pub offset: u64,
    pub batch_hash: String,
    pub bytes: Vec<u8>,
}

/// Source offsets `[from, to)` the mirror was offered a row after but never a
/// row for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorGap {
    pub from_offset: u64,
    pub to_offset: u64,
}

/// What one fetch asks the mirror to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorPlan {
    pub copies: Vec<MirrorCopy>,
    pub gaps: Vec<MirrorGap>,
    /// Rows at or below the checkpoint, dropped.
    pub duplicates: u64,
    /// The checkpoint once the target has acknowledged every copy.
    pub checkpoint: MirrorCheckpoint,
}

fn hex_of(hash: &ContentHash) -> Option<String> {
    match hash {
        ContentHash::Sha256(digest) => Some(qip_core::hash::to_hex(digest)),
        ContentHash::Blake3(_) => None,
    }
}

/// Plan the copies for `rows`, fetched from `source` up to its committed
/// bound `committed_through` (one past the last committed offset).
pub fn plan_copy(
    source: &SourcePartition,
    checkpoint: &MirrorCheckpoint,
    committed_through: u64,
    rows: Vec<CommittedBatch>,
) -> Result<MirrorPlan> {
    checkpoint.validate()?;
    let label = format!("{}/{}:{}", source.region, source.stream, source.partition);
    let mut plan = MirrorPlan {
        copies: Vec::new(),
        gaps: Vec::new(),
        duplicates: 0,
        checkpoint: checkpoint.clone(),
    };
    let mut previous_offset: Option<u64> = None;
    // The link a row must name: the hash of the batch the mirror copied last,
    // or `None` when the previous offset was never held (a gap) or this is
    // offset zero, in which case the chain starts afresh at this row.
    let mut chain_known = true;
    for row in rows {
        if let Some(previous) = previous_offset
            && row.offset <= previous
        {
            return Err(Error::invalid(format!(
                "{label}: rows arrived at offset {} after {previous}; the mirror reads strictly \
                 ascending offsets",
                row.offset
            )));
        }
        previous_offset = Some(row.offset);
        if row.offset >= committed_through {
            return Err(Error::invalid(format!(
                "{label}: offset {} is not committed (committed through {committed_through}); \
                 refusing to copy a record the source region has not acknowledged",
                row.offset
            )));
        }
        if row.offset < plan.checkpoint.next_offset {
            plan.duplicates += 1;
            continue;
        }
        row.verify()?;
        let batch = match Batch::decode(&row.bytes)? {
            DecodeOutcome::Complete(batch) => batch,
            DecodeOutcome::Torn => {
                return Err(Error::io(format!(
                    "{label}: offset {} does not decode as a complete batch",
                    row.offset
                )));
            }
        };
        if batch.base_offset != row.offset {
            return Err(Error::invalid(format!(
                "{label}: the row at offset {} holds a batch stamped offset {}",
                row.offset, batch.base_offset
            )));
        }
        let embedded = batch.previous_batch_hash.as_ref().and_then(hex_of);
        if embedded != row.previous_batch_hash {
            return Err(Error::invalid(format!(
                "{label}: offset {} carries a chain link that its own bytes do not name",
                row.offset
            )));
        }
        if row.offset > plan.checkpoint.next_offset {
            plan.gaps.push(MirrorGap {
                from_offset: plan.checkpoint.next_offset,
                to_offset: row.offset,
            });
            chain_known = false;
        }
        if chain_known && embedded != plan.checkpoint.last_batch_hash {
            return Err(Error::invalid(format!(
                "{label}: offset {} does not chain to the batch the mirror copied before it \
                 (ADR 0104); refusing to produce a broken chain",
                row.offset
            )));
        }
        plan.checkpoint = MirrorCheckpoint {
            next_offset: row.offset + 1,
            last_batch_hash: Some(row.batch_hash.clone()),
        };
        chain_known = true;
        plan.copies.push(MirrorCopy {
            region: source.region.clone(),
            stream: source.stream.clone(),
            partition: source.partition,
            offset: row.offset,
            batch_hash: row.batch_hash,
            bytes: row.bytes,
        });
    }
    Ok(plan)
}

/// One lane's durable checkpoint: what the target acknowledged, and the
/// source's committed bound the mirror last read, so a reader that holds only
/// this file (`qip event-fabric mirror-lag`) can state the lag in records
/// without reaching the source region, which is exactly the thing that is
/// down when the lag matters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DurableCheckpoint {
    pub checkpoint: MirrorCheckpoint,
    /// One past the last committed source offset, as of the last pass.
    pub source_committed: u64,
}

impl DurableCheckpoint {
    /// Records behind: the source's committed bound less the next offset
    /// needed. A checkpoint ahead of the bound is refused, not shown as zero.
    pub fn lag_records(&self) -> Result<u64> {
        self.source_committed
            .checked_sub(self.checkpoint.next_offset)
            .ok_or_else(|| {
                Error::invalid(format!(
                    "the checkpoint needs offset {} and the source was last read committed \
                     through {}; a source that lost committed records is not a lag of zero",
                    self.checkpoint.next_offset, self.source_committed
                ))
            })
    }

    fn encode(&self) -> String {
        format!(
            "qip-mirror-checkpoint v1 next_offset={} source_committed={} last_batch_hash={}\n",
            self.checkpoint.next_offset,
            self.source_committed,
            self.checkpoint.last_batch_hash.as_deref().unwrap_or("-")
        )
    }

    fn decode(text: &str) -> Result<Self> {
        let bad = |why: &str| Error::invalid(format!("mirror checkpoint file refused: {why}"));
        let mut lines = text.lines();
        let line = lines.next().ok_or_else(|| bad("it is empty"))?;
        if lines.next().is_some() || !text.ends_with('\n') {
            return Err(bad("it is not exactly one complete line"));
        }
        let mut parts = line.split(' ');
        if parts.next() != Some("qip-mirror-checkpoint") || parts.next() != Some("v1") {
            return Err(bad("the header is not `qip-mirror-checkpoint v1`"));
        }
        let mut field = |name: &str| -> Result<&str> {
            parts
                .next()
                .and_then(|part| part.strip_prefix(name))
                .and_then(|rest| rest.strip_prefix('='))
                .ok_or_else(|| bad(&format!("`{name}` is missing or out of order")))
        };
        let number = |text: &str| {
            if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
                return Err(bad("a number is not plain decimal digits"));
            }
            text.parse::<u64>()
                .map_err(|_| bad("a number overflows u64"))
        };
        let next_offset = number(field("next_offset")?)?;
        let source_committed = number(field("source_committed")?)?;
        let hash = field("last_batch_hash")?;
        if parts.next().is_some() {
            return Err(bad("it has trailing fields"));
        }
        let last_batch_hash = if hash == "-" {
            None
        } else if hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            Some(hash.to_string())
        } else {
            return Err(bad("the batch hash is not 64 lowercase hex digits or `-`"));
        };
        let checkpoint = MirrorCheckpoint {
            next_offset,
            last_batch_hash,
        };
        checkpoint.validate()?;
        Ok(Self {
            checkpoint,
            source_committed,
        })
    }
}

/// The checkpoint file's path under `dir`. The name is derived from values
/// that are bounded characters only, so no stream name can climb out of
/// `dir`.
pub fn checkpoint_path(
    dir: &std::path::Path,
    source: &SourcePartition,
) -> Result<std::path::PathBuf> {
    let target = source.target_stream()?;
    if !target
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
        || target.contains("..")
    {
        return Err(Error::invalid(format!(
            "stream `{target}` cannot name a checkpoint file: only letters, digits, `.`, `-` \
             and `_`, and no `..`"
        )));
    }
    Ok(dir.join(format!("{target}.p{}.checkpoint", source.partition)))
}

/// Read a lane's durable checkpoint. `Ok(None)` only when the file does not
/// exist; a file that exists and does not parse is an error, because
/// restarting from zero over a corrupt position would re-copy history the
/// target already holds.
pub fn read_checkpoint(
    dir: &std::path::Path,
    source: &SourcePartition,
) -> Result<Option<DurableCheckpoint>> {
    let path = checkpoint_path(dir, source)?;
    match std::fs::read_to_string(&path) {
        Ok(text) => DurableCheckpoint::decode(&text).map(Some),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io(format!("{}: {error}", path.display()))),
    }
}

/// Write a lane's durable checkpoint: a temporary file in the same directory,
/// synced, then renamed over the old one, so a crash leaves the previous
/// position or this one and never half of either.
pub fn write_checkpoint(
    dir: &std::path::Path,
    source: &SourcePartition,
    record: &DurableCheckpoint,
) -> Result<()> {
    use std::io::Write;
    record.checkpoint.validate()?;
    let path = checkpoint_path(dir, source)?;
    std::fs::create_dir_all(dir).map_err(|e| Error::io(format!("{}: {e}", dir.display())))?;
    let temporary = path.with_extension("checkpoint.tmp");
    let mut file = std::fs::File::create(&temporary)
        .map_err(|e| Error::io(format!("{}: {e}", temporary.display())))?;
    file.write_all(record.encode().as_bytes())
        .and_then(|()| file.sync_all())
        .map_err(|e| Error::io(format!("{}: {e}", temporary.display())))?;
    std::fs::rename(&temporary, &path).map_err(|e| Error::io(format!("{}: {e}", path.display())))
}

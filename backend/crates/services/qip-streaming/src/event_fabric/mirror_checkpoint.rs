//! The mirror's durable checkpoint file (ADR 0119 slice 4, local double of the
//! regional Spanner row). It lives apart from [`super::mirror`] on purpose:
//! that module is pinned by `event_fabric_wire_format` to build a mirrored
//! copy from the source batch's own encoded bytes and nothing else, and a
//! text checkpoint written to a local file is not a copy.

use qip_core::error::{Error, Result};

use super::mirror::{MirrorCheckpoint, SourcePartition};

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

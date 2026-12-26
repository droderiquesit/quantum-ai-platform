//! Regional episode artifacts (EXPAND-009, R12-EXPAND-6038): typed events
//! recorded by edge cells.
//!
//! Each reflex cell records local episodes as typed artifacts, naming the cell
//! and region where the event occurred. Episodes include latency spikes,
//! fill/slippage events, anomalies, failures, microstructure observations,
//! and venue-behaviour changes.
//!
//! Episodes are held in the cell's memory, bounded, and are **not** journaled:
//! the facts they classify (fills, breaks) are in the cell's hash-chained
//! journal, but the classification itself is lost when the process stops.
//! Since 2026-12-26 every episode is validated before it is stored or sent,
//! and it may carry the journal position (sequence and digest) the cell's
//! chain stood at when it was recorded. The lineage is an optional, defaulted
//! wire field so a delta or report sealed before it existed still decodes.
//!
//! The row's `ReflexDelta` — what the cell changed in response to an episode
//! — has no type here, because nothing in the cell yet decides anything from
//! an episode, and a type nobody constructs would read as a control.

use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};

/// The category of a regional episode, identifying what event was observed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EpisodeKind {
    /// A fill arrived slower than expected or expected latency was exceeded.
    /// `detail` names the venue and measured latency in milliseconds.
    LatencySpike,

    /// A fill executed at a worse price than expected, or unexpected slippage
    /// was observed. `detail` names the venue, expected price, and actual price.
    FillSlippage,

    /// An anomalous market condition or data integrity issue was detected.
    /// `detail` describes the anomaly and impact on the cell's sizing.
    Anomaly,

    /// A critical failure occurred (venue down, feed stall, reconciliation
    /// break). `detail` names the failure, affected venue(s), and recovery action.
    Failure,

    /// Microstructure observation: order book imbalance, layer imbalance,
    /// or spread widening. `detail` contains the observation and timing.
    Microstructure,

    /// Venue behaviour change detected: new latency profile, new fees,
    /// new order validation rules. `detail` names the venue and change.
    VenueBehaviour,
}

impl EpisodeKind {
    /// The string representation of this episode kind.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::LatencySpike => "latency_spike",
            Self::FillSlippage => "fill_slippage",
            Self::Anomaly => "anomaly",
            Self::Failure => "failure",
            Self::Microstructure => "microstructure",
            Self::VenueBehaviour => "venue_behaviour",
        }
    }
}

/// The cell journal's position when an episode was recorded
/// (R12-EXPAND-6038): the sequence and digest of the last entry on the cell's
/// hash chain at that instant. Episodes are still not journaled themselves;
/// this is the link back to the chain they were classified beside.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EpisodeLineage {
    /// The journal entry's sequence on the cell's chain.
    pub journal_sequence: u64,
    /// The journal entry's digest on the cell's chain.
    pub journal_digest: String,
}

impl EpisodeLineage {
    /// Refuse a lineage that names no digest: a sequence with an empty digest
    /// cannot be checked against the cell's chain.
    pub fn validate(&self) -> Result<()> {
        if self.journal_digest.trim().is_empty() {
            return Err(Error::invalid(format!(
                "episode lineage names journal sequence {} with no digest; a journal position \
                 must carry the digest of the entry it places the episode beside",
                self.journal_sequence
            )));
        }
        Ok(())
    }
}

/// One typed episode a regional cell observed and recorded.
///
/// Each episode names the cell and region where it occurred, along with the
/// kind of event and structured details that allow replay and analysis.
/// Episodes are recorded at the moment the event becomes known, so they can
/// be used to explain decisions made in the same pass. Construction and
/// deserialisation validate the episode; [`Self::validate_for_cell`] also
/// refuses an episode that names any cell but the reporting one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "RegionalEpisodeWire")]
pub struct RegionalEpisode {
    /// The cell that recorded this episode (e.g., "london-1", "tokyo-2").
    pub cell: String,

    /// The region the cell belongs to (e.g., "emea", "apac").
    pub region: String,

    /// What kind of episode this is.
    pub kind: EpisodeKind,

    /// When the episode was recorded (the instant it became known).
    pub recorded_at: Timestamp,

    /// The instant the event itself occurred, which may differ from recording
    /// time (e.g., a delayed fill report). `None` for events with no clear
    /// occurrence time.
    pub occurred_at: Option<Timestamp>,

    /// Details structured by episode kind:
    /// - LatencySpike: venue name, measured latency in ms
    /// - FillSlippage: venue name, expected price, actual price, quantity
    /// - Anomaly: description of anomaly, impact on sizing
    /// - Failure: failure name, affected venue(s), recovery action
    /// - Microstructure: observation type, venue, levels affected
    /// - VenueBehaviour: venue name, behaviour change description
    pub detail: String,

    /// The cell journal's position when the episode was recorded, or `None`
    /// where the cell's chain was empty or the record predates this field.
    /// Defaulted on the wire so a delta or report sealed before lineage
    /// existed still decodes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lineage: Option<EpisodeLineage>,
}

/// The wire form of [`RegionalEpisode`], field for field, decoded back
/// through validation so a malformed episode cannot enter on the wire.
#[derive(Deserialize)]
struct RegionalEpisodeWire {
    cell: String,
    region: String,
    kind: EpisodeKind,
    recorded_at: Timestamp,
    #[serde(default)]
    occurred_at: Option<Timestamp>,
    detail: String,
    #[serde(default)]
    lineage: Option<EpisodeLineage>,
}

impl TryFrom<RegionalEpisodeWire> for RegionalEpisode {
    type Error = Error;

    fn try_from(wire: RegionalEpisodeWire) -> Result<Self> {
        let mut episode = Self::new(
            wire.cell,
            wire.region,
            wire.kind,
            wire.recorded_at,
            wire.detail,
        )?;
        episode.occurred_at = wire.occurred_at;
        episode.lineage = wire.lineage;
        episode.validate()?;
        Ok(episode)
    }
}

impl RegionalEpisode {
    /// Create a validated regional episode.
    ///
    /// Refuses a blank cell, region or detail: an episode must name the cell
    /// and region that recorded it and say what happened. [`Self::lineage`]
    /// starts absent and can be set with [`Self::with_lineage`].
    pub fn new(
        cell: String,
        region: String,
        kind: EpisodeKind,
        recorded_at: Timestamp,
        detail: String,
    ) -> Result<Self> {
        let episode = Self {
            cell,
            region,
            kind,
            recorded_at,
            occurred_at: None,
            detail,
            lineage: None,
        };
        episode.validate()?;
        Ok(episode)
    }

    /// Refuse an episode that names no cell, region or detail, or whose
    /// lineage carries an empty digest. This is the check construction,
    /// wire decoding and the centre's store share, so a record made by a
    /// literal or a mutated fixture cannot pass a boundary unvalidated.
    pub fn validate(&self) -> Result<()> {
        if self.cell.trim().is_empty() {
            return Err(Error::invalid(
                "a regional episode must name the cell that recorded it; the cell field is blank",
            ));
        }
        if self.region.trim().is_empty() {
            return Err(Error::invalid(format!(
                "the regional episode from cell `{}` names no region; an episode is attributed \
                 by region",
                self.cell
            )));
        }
        if self.detail.trim().is_empty() {
            return Err(Error::invalid(format!(
                "the regional episode from cell `{}` has no detail; an episode that says nothing \
                 happened cannot explain a decision",
                self.cell
            )));
        }
        if let Some(lineage) = &self.lineage {
            lineage.validate()?;
        }
        Ok(())
    }

    /// Validate the episode and check it names the cell that reported it.
    /// The centre calls this on every reported episode before storing it.
    pub fn validate_for_cell(&self, reporting_cell: &str) -> Result<()> {
        self.validate()?;
        if self.cell != reporting_cell {
            return Err(Error::invalid(format!(
                "the report from cell `{reporting_cell}` carries a regional episode recorded by \
                 `{}`; a report carries only its own cell's episodes",
                self.cell
            )));
        }
        Ok(())
    }

    /// Set the occurrence time (when the event actually happened, if known).
    pub fn with_occurred_at(mut self, occurred_at: Timestamp) -> Self {
        self.occurred_at = Some(occurred_at);
        self
    }

    /// Attach the cell journal's position when the episode was recorded.
    pub fn with_lineage(mut self, lineage: EpisodeLineage) -> Self {
        self.lineage = Some(lineage);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> RegionalEpisode {
        RegionalEpisode::new(
            "london-1".to_string(),
            "emea".to_string(),
            EpisodeKind::LatencySpike,
            Timestamp::from_secs(1_700_000_000),
            "XLON: 145ms".to_string(),
        )
        .expect("a valid episode")
    }

    #[test]
    fn a_regional_episode_has_cell_and_region() {
        let episode = valid();

        assert_eq!(episode.cell, "london-1");
        assert_eq!(episode.region, "emea");
        assert_eq!(episode.kind, EpisodeKind::LatencySpike);
        assert!(episode.lineage.is_none());
    }

    #[test]
    fn an_episode_can_have_an_occurrence_time() {
        let episode = valid().with_occurred_at(Timestamp::from_secs(1_700_000_050));

        assert_eq!(
            episode.occurred_at,
            Some(Timestamp::from_secs(1_700_000_050))
        );
    }

    #[test]
    fn construction_refuses_a_blank_cell_region_or_detail_and_a_digestless_lineage() {
        let blank = |cell: &str, region: &str, detail: &str| {
            RegionalEpisode::new(
                cell.to_string(),
                region.to_string(),
                EpisodeKind::Anomaly,
                Timestamp::from_secs(1),
                detail.to_string(),
            )
        };
        assert!(blank(" ", "emea", "detail").is_err(), "blank cell accepted");
        assert!(
            blank("london-1", "", "detail").is_err(),
            "blank region accepted"
        );
        assert!(
            blank("london-1", "emea", "  ").is_err(),
            "blank detail accepted"
        );
        let mut episode = valid();
        episode.lineage = Some(EpisodeLineage {
            journal_sequence: 4,
            journal_digest: " ".to_string(),
        });
        assert!(episode.validate().is_err(), "digestless lineage accepted");
        episode.lineage = Some(EpisodeLineage {
            journal_sequence: 4,
            journal_digest: "abc123".to_string(),
        });
        assert!(episode.validate().is_ok());
    }

    #[test]
    fn deserialisation_validates_and_a_missing_lineage_decodes_as_none() {
        let mut wire = serde_json::to_value(valid()).expect("serialises");
        let object = wire.as_object_mut().expect("an object");
        assert!(
            object.get("lineage").is_none(),
            "absent lineage must not serialize"
        );
        let old: RegionalEpisode = serde_json::from_value(wire.clone()).expect("old wire decodes");
        assert!(old.lineage.is_none());

        // A serialized lineage round-trips.
        let mut with = valid().with_lineage(EpisodeLineage {
            journal_sequence: 9,
            journal_digest: "deadbeef".to_string(),
        });
        let round: RegionalEpisode =
            serde_json::from_value(serde_json::to_value(&with).expect("serialises"))
                .expect("lineage round-trips");
        assert_eq!(round, with);

        // Blank fields are refused on the wire; a mutation that removes
        // `validate` from `TryFrom` lets these through.
        wire["detail"] = serde_json::json!(" ");
        assert!(serde_json::from_value::<RegionalEpisode>(wire).is_err());
        let mut bad_lineage = serde_json::to_value(&with).expect("serialises");
        bad_lineage["lineage"]["journal_digest"] = serde_json::json!("");
        assert!(serde_json::from_value::<RegionalEpisode>(bad_lineage).is_err());
        with.lineage = None;
    }

    #[test]
    fn validation_for_the_reporting_cell_refuses_another_cells_episode() {
        let episode = valid();
        assert!(episode.validate_for_cell("london-1").is_ok());
        let error = episode
            .validate_for_cell("tokyo-2")
            .expect_err("another cell's episode was accepted");
        assert!(error.message().contains("tokyo-2"), "{}", error.message());
        assert!(error.message().contains("london-1"), "{}", error.message());
    }

    #[test]
    fn each_episode_kind_s_label_is_the_name_it_serialises_under() {
        // `as_str` and the serde rename are two spellings of one fact; a
        // label that drifts from the wire name would chart one kind under
        // a name the journal never carries.
        for kind in [
            EpisodeKind::LatencySpike,
            EpisodeKind::FillSlippage,
            EpisodeKind::Anomaly,
            EpisodeKind::Failure,
            EpisodeKind::Microstructure,
            EpisodeKind::VenueBehaviour,
        ] {
            let wire = match serde_json::to_string(&kind) {
                Ok(wire) => wire,
                Err(e) => panic!("{kind:?} did not serialise: {e}"),
            };
            assert_eq!(wire, format!("\"{}\"", kind.as_str()), "{kind:?}");
        }
    }
}

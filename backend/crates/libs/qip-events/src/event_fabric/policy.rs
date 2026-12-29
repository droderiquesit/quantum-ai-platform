//! `StreamPolicy` and the quality-of-service classes for event fabric streams.
//!
//! See ADR 0100 §5 for QoS class definitions and §1 for the event fabric's
//! architecture. CONTRACT-037 lists the fields a `StreamPolicy` must carry;
//! FABRIC-057 requires every one of them to be an explicit declaration, never
//! a broker default, and FABRIC-049 adds the per-producer quotas and lag
//! limit. `StreamPolicy` has no `Default` and its only constructor,
//! [`StreamPolicy::new`], refuses a value that is present but wrong — a
//! replication claim no mechanism honours (anything but RF1, except a P0 or
//! P1 stream committed to the managed consensus at RF3, ADR 0111), a
//! mirroring policy besides none, an
//! acknowledgement profile weaker than its class's floor — rather than a
//! value that is merely absent, which is [`crate::event_fabric::catalogue`]'s
//! job: it parses a committed catalogue's text form, where a field can be
//! missing from the document in a way no Rust struct field can be.

use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};

use crate::retention::RetentionClass;

/// ADR 0100 §5's five durability classes, in the table's own order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QosClass {
    /// Capital grants, policy, halt, package announcements, signed ledger
    /// watermarks. Never dropped; the producer is refused and narrows.
    P0Control,
    /// Fills, cancels, settlement records, `ChainSpan` continuity records.
    /// Never dropped; the producer is refused and narrows.
    P1Outcomes,
    /// Every reflex journal entry. Throttled; an explicit `Gap` if shed.
    P2MarketJournal,
    /// Episodes, knowledge deltas. Backlog allowed.
    P3Research,
    /// Derived telemetry events. Sampled or shed first.
    P4Telemetry,
}

impl QosClass {
    pub const ALL: [Self; 5] = [
        Self::P0Control,
        Self::P1Outcomes,
        Self::P2MarketJournal,
        Self::P3Research,
        Self::P4Telemetry,
    ];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::P0Control => "p0_control",
            Self::P1Outcomes => "p1_outcomes",
            Self::P2MarketJournal => "p2_market_journal",
            Self::P3Research => "p3_research",
            Self::P4Telemetry => "p4_telemetry",
        }
    }

    /// Whether a topic ADR 0089 marks lossy-tolerable
    /// (`RetentionClass::is_replaceable`, e.g. raw ticks) may be admitted to
    /// a stream of this class.
    ///
    /// Only research and telemetry may (M18): a control, outcome or journal
    /// stream that admitted one would be a firehose reaching a stream ADR
    /// 0100 §5 says is never dropped, for records the platform has already
    /// decided are cheap to lose.
    pub const fn admits_lossy_tolerable_topics(&self) -> bool {
        matches!(self, Self::P3Research | Self::P4Telemetry)
    }

    /// The weakest [`AckProfile`] this class tolerates (FABRIC-067).
    ///
    /// P0 and P1 are "never dropped" in ADR 0100 §5's own words, so they wait
    /// for the strongest acknowledgement this build can honestly give:
    /// [`AckProfile::Archived`], the batch's segment sealed and copied to the
    /// archive. That is not a replica majority — see the variant's own
    /// documentation — and the floor will become one only when replication
    /// exists to back it. P2 and P3 still commit to the leader before
    /// acknowledging. P4 may run with none at all — FABRIC-041 permits
    /// at-most-once delivery for telemetry alone.
    pub const fn ack_floor(&self) -> AckProfile {
        match self {
            Self::P0Control | Self::P1Outcomes => AckProfile::Archived,
            Self::P2MarketJournal | Self::P3Research => AckProfile::LeaderOnly,
            Self::P4Telemetry => AckProfile::None,
        }
    }

    /// The only [`OverloadPolicy`] this class may be declared with, where
    /// the class fixes it; `None` where ADR 0100 §5 leaves a choice.
    ///
    /// P0 and P1 are "never dropped": under overload the producer is refused,
    /// visibly, and narrows. A P1 stream declared `sample_or_shed` would have
    /// let the broker shed a fill and answer the producer that it had — an
    /// accounting hole with an acknowledgement on it (FABRIC-7056). Until this
    /// existed nothing stopped a catalogue declaring exactly that.
    pub const fn required_overload_policy(&self) -> Option<OverloadPolicy> {
        match self {
            Self::P0Control | Self::P1Outcomes => Some(OverloadPolicy::RefuseProducer),
            Self::P2MarketJournal | Self::P3Research | Self::P4Telemetry => None,
        }
    }

    /// Whether a stream of this class may be declared with `overload`.
    ///
    /// The class's [`Self::required_overload_policy`] where it has one; and
    /// shedding is telemetry's alone ("sampled or shed first") — a P2
    /// journal stream that shed would lose an entry with no `Gap` written,
    /// and a P3 research stream is declared to back up, not to lose.
    pub const fn permits_overload_policy(&self, overload: OverloadPolicy) -> bool {
        if let Some(required) = self.required_overload_policy() {
            return matches!(
                (required, overload),
                (
                    OverloadPolicy::RefuseProducer,
                    OverloadPolicy::RefuseProducer
                )
            );
        }
        match overload {
            OverloadPolicy::SampleOrShed => matches!(self, Self::P4Telemetry),
            OverloadPolicy::RefuseProducer
            | OverloadPolicy::ThrottleWithGap
            | OverloadPolicy::AllowBacklog => true,
        }
    }

    /// The numeric schema id a batch bound for a stream of this class
    /// carries in its header: the class's position in ADR 0100 §5's table.
    ///
    /// Defined here, once, because three places need the same number and had
    /// each written their own: the node's spool writer stamps it, the grant
    /// command stamps it, and the broker registers it per declared stream and
    /// refuses a batch naming any other (FABRIC-024). When the broker first
    /// enforced that refusal behind a real listener, a writer whose constant
    /// had drifted from the broker's table would have had every batch refused
    /// with nothing near the writer saying why.
    pub const fn batch_schema_id(&self) -> u32 {
        match self {
            Self::P0Control => 0,
            Self::P1Outcomes => 1,
            Self::P2MarketJournal => 2,
            Self::P3Research => 3,
            Self::P4Telemetry => 4,
        }
    }
}

/// The only batch schema version this build writes or registers, for every
/// class. Each record's own `AnyEvent` names its topic and body version; this
/// is the version of the batch header's declaration, not of any body.
pub const BATCH_SCHEMA_VERSION: u32 = 1;

/// CONTRACT-044/FABRIC-067: the acknowledgement a producer requires before it
/// considers a record durable.
///
/// Ordered weakest first, so a stream's floor can be compared with `<`
/// without a hand-written table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AckProfile {
    /// No acknowledgement: at-most-once, telemetry only (FABRIC-041).
    None,
    /// The single broker has appended and fsynced the batch.
    LeaderOnly,
    /// The batch's segment has been sealed and archived: the producer is
    /// answered only once the broker's `archived_through` has passed the
    /// batch's offset.
    ///
    /// This variant was called `Quorum` until FABRIC-086 was assessed
    /// INCORRECT. The blueprint defines a quorum acknowledgement as "the
    /// record survived on a majority of replicas", and this build has one
    /// broker at replication factor one (ADR 0100 §3, C2); what the variant
    /// actually waited for was the archive copy — which, with the default
    /// local archive directory, can be a second file on the same machine. A
    /// name that promised a majority while delivering one disk is the
    /// failure the rename removes: a reader of a P1 policy saw "quorum" and
    /// reasoned about surviving a broker loss that nothing guarded against.
    ///
    /// Serialised as `archived`. The old spelling `quorum` is **not** read as
    /// this variant any more (FABRIC-8086, R2.9): reading a word that promises
    /// a replica majority as one disk and an archive copy was the INCORRECT
    /// verdict itself, carried forward by a compatibility alias. `quorum` now
    /// means what it says and is read as [`Self::ManagedMajority`], which
    /// [`StreamPolicy::new`] admits only on a stream whose replication can
    /// honour a majority — so an old catalogue that wrote `quorum` on a
    /// replication-factor-one stream is refused by name rather than loaded
    /// as something weaker than it claims.
    Archived,
    /// ADR 0111 §1: the batch was committed by a Spanner read-write
    /// transaction, under the partition's leadership lease, before the
    /// producer was answered. A Spanner commit is a Paxos write acknowledged
    /// by a majority of a regional instance's three read-write replicas in
    /// three zones, so an acknowledged record survives the loss of a broker,
    /// a disk or a zone. That is the property FABRIC-7035 and FABRIC-8086
    /// name, bought rather than built (ADR 0100's refusal of in-tree
    /// replication stands).
    ///
    /// Admitted only for P0 and P1 at [`MANAGED_REPLICATION_FACTOR`]
    /// (ADR 0111 §3). Above [`Self::Archived`] in the order: an answer that
    /// survives a zone is stronger than one that survives the broker's own
    /// disk via an archive copy. Serialised `managed_majority`; the
    /// pre-rename `quorum` is read as this variant and nothing else.
    #[serde(alias = "quorum")]
    ManagedMajority,
}

impl AckProfile {
    /// Whether this acknowledgement is a replicated (majority) one, so a
    /// stream declaring it must declare the replication that backs it.
    pub const fn is_replicated(&self) -> bool {
        matches!(self, Self::ManagedMajority)
    }
}

/// The replication factor a [`AckProfile::ManagedMajority`] stream declares:
/// a regional Spanner instance's three read-write replicas, one per zone
/// (ADR 0111 §1). A managed stream declaring any other number is refused —
/// the declaration is a claim about where the record lives, and a claim the
/// mechanism does not match is FABRIC-8086's INCORRECT verdict again.
pub const MANAGED_REPLICATION_FACTOR: u32 = 3;

/// FABRIC-057's declared ordering semantics.
///
/// One variant today, because ADR 0100 §4 claims no ordering but
/// per-partition. Declaring it is still mandatory — leaving it out is
/// exactly the broker default FABRIC-057 refuses — and a second ordering
/// mode gets a second variant here when the platform gains one, rather than
/// this field being a `bool` that would need renaming to hold it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ordering {
    PerPartition,
}

/// ADR 0119 §1's stream-policy mirroring selection (R12-FABRIC-7142).
///
/// `Async { targets }` is the in-tree asynchronous fabric-mirror arm. It is
/// admitted only for P0 control and P1 outcome streams: those are the first
/// set the owner ruled for mirroring, while P2-P4 stay regional (P2 journals
/// are refused until a consumer in another region needs one, and P3/P4 are
/// never mirrored). The legacy `Selective` and `Full` spellings remain in the
/// type so a catalogue or policy that names them is refused by name rather
/// than silently accepted as the asynchronous arm; they do not describe a
/// synchronous mode this build implements.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mirroring {
    None,
    /// ADR 0119 §1: an asynchronous mirror copies this stream to `targets`.
    Async {
        targets: Vec<String>,
    },
    Selective,
    Full,
}

impl Mirroring {
    /// Whether this policy selects the asynchronous mirror (ADR 0119 §1).
    pub const fn is_async(&self) -> bool {
        matches!(self, Self::Async { .. })
    }
}

/// FABRIC-049/057's declared overload behaviour, matching ADR 0100 §5's
/// "overload behaviour" column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OverloadPolicy {
    /// P0/P1: never dropped; the producer is refused and narrows.
    RefuseProducer,
    /// P2: throttled; an explicit `Gap` if shed.
    ThrottleWithGap,
    /// P3: backlog allowed.
    AllowBacklog,
    /// P4: sampled or shed first.
    SampleOrShed,
}

/// The closed set of usage words, matching
/// `qip_contracts::governance::Usage::as_str` exactly.
///
/// Duplicated as text rather than imported: `qip-events` depends on
/// `qip-core` alone, and naming `qip_contracts::governance::Usage` here would
/// add an unowned manifest edge for one field. A divergence between the two
/// lists has to be caught by a person rather than the compiler, which is the
/// price of not taking the dependency — see [`Entitlement`]'s own doc
/// comment.
const USAGE_WORDS: [&str; 4] = ["research", "derive", "trade", "redistribute"];

/// CONTRACT-037's `entitlement` field, carried as validated text rather than
/// `qip_contracts::governance::Entitlement`.
///
/// `qip-events` is a lib beneath `qip-contracts` in the dependency order
/// (`libs` do not depend on one another's domain types) and its own
/// `Cargo.toml` is not touched by this packet, so the catalogue cannot name
/// that type. Carrying the same two facts — a dataset id and a usage word
/// from the same closed set `Usage::as_str` produces — as validated `String`s
/// keeps the two agreeing in fact without agreeing in type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entitlement {
    dataset: String,
    usage: String,
}

impl Entitlement {
    /// Refuses an empty dataset id and a usage word outside
    /// [`USAGE_WORDS`] — a typo here would otherwise silently license
    /// nothing, or license everything, depending on how the broker later
    /// chose to read a word it did not recognise.
    pub fn new(dataset: impl Into<String>, usage: impl Into<String>) -> Result<Self> {
        let dataset = dataset.into();
        let usage = usage.into();
        if dataset.trim().is_empty() {
            return Err(Error::invalid(
                "an entitlement must name a non-empty dataset",
            ));
        }
        if !USAGE_WORDS.contains(&usage.as_str()) {
            return Err(Error::invalid(format!(
                "entitlement usage '{usage}' is not one of {USAGE_WORDS:?}"
            )));
        }
        Ok(Self { dataset, usage })
    }

    pub fn dataset(&self) -> &str {
        &self.dataset
    }

    pub fn usage(&self) -> &str {
        &self.usage
    }
}

/// Whether a record filed under this retention class must survive to an
/// archive before its spool can release it, rather than being allowed to
/// roll by age inside the log's own working set.
///
/// SLICE-53's catalogue suite found the stream schema carries no
/// `archive_required` field and derived the answer locally as
/// `!retention.is_replaceable()`; SLICE-38's broker needs the identical
/// answer for the same retention class, and a rule stated twice drifts one
/// edit at a time — the same shape of defect as
/// `RiskState::expected_shortfall` being always empty while
/// `MaxExpectedShortfall` shipped as though it could fire (see
/// `.claude/rules/domains/risk-and-execution.md`). So the rule lives once,
/// here, and both callers read it.
///
/// [`RetentionClass::is_replaceable`] names the two rows whose retaining
/// structure is bounded by something other than the log — a bounded ring, a
/// fixed in-memory size — and every other row is archive-required because
/// nothing else bounds it: `retain_before` (SLICE-16) trusts the caller's
/// flag, and a stream wrongly judged replaceable would let retention delete
/// history nothing has archived yet.
///
/// Matched with every variant named and no wildcard arm, so a tenth
/// retention class added to §22.1's table is a compile error here until
/// someone decides which way it goes, rather than silently inheriting
/// `false`.
impl RetentionClass {
    pub const fn archive_required(&self) -> bool {
        match self {
            Self::Transient | Self::DerivedState => false,
            Self::Irreplaceable
            | Self::CompactDerived
            | Self::Episodic
            | Self::Semantic
            | Self::EventAnchored
            | Self::FallbackSeries
            | Self::Referenced => true,
        }
    }
}

/// Every value a [`StreamPolicy`] needs, gathered so [`StreamPolicy::new`]
/// takes one argument that names its fields rather than fourteen positional
/// ones two of which would eventually be swapped.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamPolicySpec {
    pub qos_class: QosClass,
    pub partition_key: String,
    pub ordering: Ordering,
    pub retention: RetentionClass,
    pub replication_factor: u32,
    pub mirroring: Mirroring,
    pub overload_policy: OverloadPolicy,
    pub ack_profile: AckProfile,
    pub byte_quota_per_producer: u64,
    pub message_quota_per_producer: u64,
    pub lag_limit: u64,
    pub entitlement: Entitlement,
    pub seal_age_ms: u64,
    pub peak_bytes_per_second: u64,
}

/// CONTRACT-037's stream policy.
///
/// Every field is mandatory and there is no `Default`. [`StreamPolicy::new`]
/// is the only constructor, and it is where a value that is present but
/// wrong is refused: a replication factor besides one unless the stream is a
/// P0 or P1 stream acknowledged `managed_majority` at RF3 (ADR 0111 §3),
/// mirroring other than [`Mirroring::None`] except ADR 0119's asynchronous
/// arm on P0/P1, and an acknowledgement profile weaker than the class's floor
/// (FABRIC-067). `seal_age_ms` and `peak_bytes_per_second` are the single
/// source of seal cadence and peak byte rate for the broker (SLICE-38) and
/// the node's sizing refusal (SLICE-36); neither has a fallback value here or
/// anywhere else.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamPolicy {
    qos_class: QosClass,
    partition_key: String,
    ordering: Ordering,
    retention: RetentionClass,
    replication_factor: u32,
    mirroring: Mirroring,
    overload_policy: OverloadPolicy,
    ack_profile: AckProfile,
    byte_quota_per_producer: u64,
    message_quota_per_producer: u64,
    lag_limit: u64,
    entitlement: Entitlement,
    seal_age_ms: u64,
    peak_bytes_per_second: u64,
}

impl StreamPolicy {
    pub fn new(spec: StreamPolicySpec) -> Result<Self> {
        if spec.partition_key.trim().is_empty() {
            return Err(Error::invalid(
                "a stream policy must name a non-empty partition key",
            ));
        }
        // ADR 0111 §3 resolves C2 for P0 and P1 only: their batches may be
        // committed to Spanner before acknowledgement, and that — and only
        // that — is what a replication factor above one may claim. Every
        // other stream stays RF1: ADR 0100 §3's refusal of in-tree
        // replication is kept, and a policy that said RF3 while one disk held
        // the data is FABRIC-8086's INCORRECT verdict.
        if spec.ack_profile.is_replicated() {
            if !matches!(spec.qos_class, QosClass::P0Control | QosClass::P1Outcomes) {
                return Err(Error::denied(format!(
                    "ack profile {:?} is refused for {} (ADR 0111 §2): only P0 control and P1 \
                     outcomes are committed to the managed consensus; P2 to P4 stay at \
                     replication factor one and no mechanism honours a replicated \
                     acknowledgement for them",
                    spec.ack_profile,
                    spec.qos_class.as_str()
                )));
            }
            if spec.replication_factor != MANAGED_REPLICATION_FACTOR {
                return Err(Error::denied(format!(
                    "replication factor {} is refused for a managed_majority stream: the \
                     managed consensus is a regional Spanner instance's \
                     {MANAGED_REPLICATION_FACTOR} read-write replicas, so declare \
                     {MANAGED_REPLICATION_FACTOR} (ADR 0111 §1)",
                    spec.replication_factor
                )));
            }
        } else if spec.replication_factor != 1 {
            return Err(Error::denied(format!(
                "replication factor {} is refused (C2): only a P0 or P1 stream acknowledged \
                 managed_majority is replicated (ADR 0111); every other stream runs on one \
                 broker at replication factor one",
                spec.replication_factor
            )));
        }
        // ADR 0119 §1 admits the asynchronous mirror arm on the first set:
        // P0 control and P1 outcomes. P2-P4 stay regional; the legacy
        // Selective/Full spellings are refused because they do not name the
        // asynchronous arm this build has (C8).
        match &spec.mirroring {
            Mirroring::None => {}
            Mirroring::Async { .. } => {
                if !matches!(spec.qos_class, QosClass::P0Control | QosClass::P1Outcomes) {
                    return Err(Error::denied(format!(
                        "mirroring policy {:?} is refused for {}: ADR 0119 admits asynchronous \
                         mirroring only for P0 control and P1 outcome streams; P2-P4 stay \
                         regional",
                        spec.mirroring,
                        spec.qos_class.as_str()
                    )));
                }
            }
            Mirroring::Selective | Mirroring::Full => {
                return Err(Error::denied(format!(
                    "mirroring policy {:?} is refused (C8): only ADR 0119's asynchronous \
                     mirroring arm on P0 control and P1 outcomes is admitted",
                    spec.mirroring
                )));
            }
        }
        if !spec.qos_class.permits_overload_policy(spec.overload_policy) {
            return Err(Error::denied(format!(
                "overload policy {:?} is refused for {}: P0 and P1 are never dropped and must \
                 refuse the producer, and only P4 telemetry may be shed",
                spec.overload_policy,
                spec.qos_class.as_str()
            )));
        }
        let floor = spec.qos_class.ack_floor();
        if spec.ack_profile < floor {
            return Err(Error::denied(format!(
                "ack profile {:?} is weaker than {} requires ({floor:?})",
                spec.ack_profile,
                spec.qos_class.as_str()
            )));
        }
        Ok(Self {
            qos_class: spec.qos_class,
            partition_key: spec.partition_key,
            ordering: spec.ordering,
            retention: spec.retention,
            replication_factor: spec.replication_factor,
            mirroring: spec.mirroring,
            overload_policy: spec.overload_policy,
            ack_profile: spec.ack_profile,
            byte_quota_per_producer: spec.byte_quota_per_producer,
            message_quota_per_producer: spec.message_quota_per_producer,
            lag_limit: spec.lag_limit,
            entitlement: spec.entitlement,
            seal_age_ms: spec.seal_age_ms,
            peak_bytes_per_second: spec.peak_bytes_per_second,
        })
    }

    pub fn qos_class(&self) -> QosClass {
        self.qos_class
    }
    pub fn partition_key(&self) -> &str {
        &self.partition_key
    }
    pub fn ordering(&self) -> Ordering {
        self.ordering
    }
    pub fn retention(&self) -> RetentionClass {
        self.retention
    }
    pub fn replication_factor(&self) -> u32 {
        self.replication_factor
    }
    pub fn mirroring(&self) -> Mirroring {
        self.mirroring.clone()
    }
    pub fn overload_policy(&self) -> OverloadPolicy {
        self.overload_policy
    }
    pub fn ack_profile(&self) -> AckProfile {
        self.ack_profile
    }
    pub fn byte_quota_per_producer(&self) -> u64 {
        self.byte_quota_per_producer
    }
    pub fn message_quota_per_producer(&self) -> u64 {
        self.message_quota_per_producer
    }
    pub fn lag_limit(&self) -> u64 {
        self.lag_limit
    }
    pub fn entitlement(&self) -> &Entitlement {
        &self.entitlement
    }
    pub fn seal_age_ms(&self) -> u64 {
        self.seal_age_ms
    }
    pub fn peak_bytes_per_second(&self) -> u64 {
        self.peak_bytes_per_second
    }

    /// [`RetentionClass::archive_required`] of this stream's declared
    /// retention — the single rule the broker (SLICE-38) and the catalogue
    /// acceptance suite both read, rather than each deriving its own answer
    /// from [`Self::retention`].
    pub const fn archive_required(&self) -> bool {
        self.retention.archive_required()
    }

    /// Whether this stream's batches are committed to the managed consensus
    /// before a producer is answered (ADR 0111 §1). Derived from the
    /// acknowledgement profile rather than carried as a second field: two
    /// declarations of one fact are two claims that can disagree.
    pub const fn is_managed(&self) -> bool {
        self.ack_profile.is_replicated()
    }
}

//! Stream catalogue: the committed stream declarations and the grant schema.
//!
//! See ADR 0100 §5 for the catalogue's role in fixing QoS classes (defined in
//! [`super::policy`], not here) and §1 for the event fabric's architecture.
//!
//! [`Catalogue::parse`] reads a committed catalogue document — bytes the
//! caller already read, so this stays a pure lib function with no I/O of its
//! own — and refuses, by name, everything FABRIC-057 and CONTRACT-037
//! require a stream to declare: a missing field, a replication claim no
//! mechanism honours (ADR 0111 §3), a `quorum` acknowledgement on a stream
//! with one replica (FABRIC-8086), mirroring other than ADR 0119's
//! asynchronous arm on P0/P1 (and the legacy C8 spellings anywhere), an
//! acknowledgement
//! profile weaker than the stream's class, and a stream admitting a topic
//! ADR 0089 marks lossy-tolerable outside the two classes allowed to lose
//! one. It also parses and validates the [`Grant`] schema that
//! `qip-streaming` (SLICE-35) and `qip-transport` (SLICE-53) read: this is
//! the one place that schema is defined, because the red team found the
//! committed catalogue once wrote grant fields the broker read with no
//! shared type between them.

use std::collections::BTreeMap;

use qip_core::error::{Error, Result};
use serde::Deserialize;

use crate::retention::RetentionClass;
use crate::topic::Topic;

use super::policy::{
    AckProfile, Entitlement, MANAGED_REPLICATION_FACTOR, Mirroring, Ordering, OverloadPolicy,
    QosClass, StreamPolicy, StreamPolicySpec,
};

/// Prefixes reserved for control surfaces the platform already names
/// elsewhere: an autonomy ceiling change, the live-trading toggle, and the
/// ceiling a limit is measured against. A stream in one of these namespaces
/// could otherwise be mistaken — by an operator reading a stream list, or by
/// a future consumer pattern-matching on names — for the control itself.
///
/// Matched with the trailing delimiter (`"live."`, not `"live"`), so a
/// stream about something else that merely starts with the same letters —
/// `livestock.x` — is not caught by a prefix check that forgot where the
/// reserved word ends and the rest of the name begins.
const RESERVED_STREAM_PREFIXES: [&str; 3] = ["autonomy.", "live.", "ceiling."];

/// The prefix an ambient or development agent's identity carries, as
/// `reflex:` is a cell's. A grant to an identity under it is held to
/// FABRIC-110 by [`Catalogue::parse`]: produce and admin on research and
/// telemetry streams only.
pub const AGENT_IDENTITY_PREFIX: &str = "agent:";

fn validate_stream_name(name: &str) -> Result<()> {
    if name.trim().is_empty() {
        return Err(Error::invalid("a stream must be named"));
    }
    if let Some(prefix) = RESERVED_STREAM_PREFIXES
        .iter()
        .find(|prefix| name.starts_with(*prefix))
    {
        return Err(Error::denied(format!(
            "stream name '{name}' begins with the reserved prefix '{prefix}'"
        )));
    }
    Ok(())
}

/// One declared stream: its policy, and the topics it carries.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamDeclaration {
    pub name: String,
    pub policy: StreamPolicy,
    pub topics: Vec<Topic>,
    /// How many partitions the stream is declared with, when the catalogue
    /// states it (decision 33.138, R12-FABRIC-9182). Optional here because
    /// the broker still takes one global count; the committed catalogue
    /// declares it on every stream, and infrastructure reads the P1 stream's
    /// so that the broker and the ledger are told the same number.
    pub partitions: Option<u32>,
}

/// The permission a [`Grant`] confers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    Produce,
    Consume,
    Admin,
}

impl Permission {
    fn parse(raw: &str) -> Result<Self> {
        match raw {
            "produce" => Ok(Self::Produce),
            "consume" => Ok(Self::Consume),
            "admin" => Ok(Self::Admin),
            other => Err(Error::invalid(format!(
                "unknown grant permission '{other}'"
            ))),
        }
    }
}

/// Which key an identity may act under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyScope {
    OwnKey,
    Any,
}

impl KeyScope {
    fn parse(raw: &str) -> Result<Self> {
        match raw {
            "own_key" => Ok(Self::OwnKey),
            "any" => Ok(Self::Any),
            other => Err(Error::invalid(format!("unknown grant key scope '{other}'"))),
        }
    }
}

/// The grant schema, defined once here and read by `qip-streaming` (SLICE-35)
/// and `qip-transport` (SLICE-53): an identity's permission on a declared
/// stream, and the key scope it may act under.
#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub identity: String,
    pub stream: String,
    pub permission: Permission,
    pub key_scope: KeyScope,
}

/// Which way a spine frame travels (ADR 0128 decision 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameDirection {
    /// Centre to cell: signed control.
    Down,
    /// Cell to centre: state.
    Up,
}

impl FrameDirection {
    fn parse(raw: &str, frame: &str) -> Result<Self> {
        match raw {
            "down" => Ok(Self::Down),
            "up" => Ok(Self::Up),
            other => Err(Error::invalid(format!(
                "spine frame '{frame}' declares unknown direction '{other}'; it is 'down' or 'up'"
            ))),
        }
    }
}

/// What authenticates a spine frame at the receiver, beyond the mutual-TLS
/// session every frame travels in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameSigning {
    /// The capital envelope's own signature, verified by the cell.
    EnvelopeSignature,
    /// The policy payload's signature over its signed bytes.
    PayloadSignature,
    /// The halt command's MAC over its signing payload.
    CommandMac,
    /// The session alone: the frame carries no signature of its own.
    Session,
}

impl FrameSigning {
    fn parse(raw: &str, frame: &str) -> Result<Self> {
        match raw {
            "envelope_signature" => Ok(Self::EnvelopeSignature),
            "payload_signature" => Ok(Self::PayloadSignature),
            "command_mac" => Ok(Self::CommandMac),
            "session" => Ok(Self::Session),
            other => Err(Error::invalid(format!(
                "spine frame '{frame}' declares unknown signing class '{other}'"
            ))),
        }
    }
}

/// How a spine frame survives the link being down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameDurability {
    /// Spooled at the sender and delivered in order: an instruction that
    /// must arrive, and arrive after the one before it.
    DurableOrdered,
    /// The next frame supersedes this one: state, where the latest is what
    /// matters and a missed one is replaced rather than replayed.
    Superseding,
}

impl FrameDurability {
    fn parse(raw: &str, frame: &str) -> Result<Self> {
        match raw {
            "durable_ordered" => Ok(Self::DurableOrdered),
            "superseding" => Ok(Self::Superseding),
            other => Err(Error::invalid(format!(
                "spine frame '{frame}' declares unknown durability '{other}'"
            ))),
        }
    }
}

/// One frame the mesh spine carries, catalogued beside the fabric's streams
/// (ADR 0128 decision 5, R12-FABRIC-10077): so "every internal asynchronous
/// contract" has one place a person reads, the control half included. The
/// spine's frame types live in `qip-mesh`, which this crate may not name;
/// `qip-acceptance` holds the two to each other.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpineFrame {
    /// The frame type's name in `qip_mesh::spine`, or the delta's body type.
    pub name: String,
    /// The topic the frame travels under.
    pub topic: Topic,
    pub direction: FrameDirection,
    pub signing: FrameSigning,
    pub durability: FrameDurability,
}

/// A catalogue document as committed: streams and their policies, the
/// grants issued against them, and the spine's frames beside them.
#[derive(Clone, Debug, PartialEq)]
pub struct Catalogue {
    streams: BTreeMap<String, StreamDeclaration>,
    grants: Vec<Grant>,
    spine_frames: Vec<SpineFrame>,
}

#[derive(Deserialize)]
struct RawCatalogue {
    streams: Vec<RawStream>,
    #[serde(default)]
    grants: Vec<RawGrant>,
    #[serde(default)]
    spine_frames: Vec<RawSpineFrame>,
}

#[derive(Deserialize)]
struct RawSpineFrame {
    name: String,
    topic: String,
    direction: String,
    signing: String,
    durability: String,
}

/// The catalogue's wire shape for one stream. Every field beside `name` and
/// `topics` is optional here and required by [`Catalogue::parse`] — that gap
/// is the whole mechanism: a Rust struct field cannot be "missing" the way a
/// JSON key can, so the presence check has to happen on this type rather
/// than on [`super::policy::StreamPolicy`] itself.
#[derive(Deserialize)]
struct RawStream {
    name: String,
    qos_class: Option<String>,
    partition_key: Option<String>,
    ordering: Option<String>,
    retention: Option<String>,
    replication_factor: Option<u32>,
    mirroring: Option<String>,
    overload_policy: Option<String>,
    ack_profile: Option<String>,
    byte_quota_per_producer: Option<u64>,
    message_quota_per_producer: Option<u64>,
    lag_limit: Option<u64>,
    entitlement_dataset: Option<String>,
    entitlement_usage: Option<String>,
    seal_age_ms: Option<u64>,
    peak_bytes_per_second: Option<u64>,
    partitions: Option<u32>,
    #[serde(default)]
    topics: Vec<String>,
}

#[derive(Deserialize)]
struct RawGrant {
    identity: Option<String>,
    stream: Option<String>,
    permission: Option<String>,
    key_scope: Option<String>,
}

fn required<T>(value: Option<T>, stream: &str, field: &str) -> Result<T> {
    value.ok_or_else(|| Error::invalid(format!("stream '{stream}' is missing '{field}'")))
}

fn parse_qos_class(raw: &str) -> Result<QosClass> {
    QosClass::ALL
        .into_iter()
        .find(|class| class.as_str() == raw)
        .ok_or_else(|| Error::invalid(format!("unknown qos class '{raw}'")))
}

fn parse_retention(raw: &str) -> Result<RetentionClass> {
    RetentionClass::ALL
        .into_iter()
        .find(|class| class.as_str() == raw)
        .ok_or_else(|| Error::invalid(format!("unknown retention class '{raw}'")))
}

fn parse_mirroring(raw: &str) -> Result<Mirroring> {
    match raw {
        "none" => Ok(Mirroring::None),
        // ADR 0119 §1: the asynchronous arm. StreamPolicy::new admits it on
        // P0 control and P1 outcomes only; targets are empty in the compact
        // catalogue spelling and are fixed by the committed mirror config.
        "async" => Ok(Mirroring::Async {
            targets: Vec::new(),
        }),
        "selective" => Ok(Mirroring::Selective),
        "full" => Ok(Mirroring::Full),
        other => Err(Error::invalid(format!(
            "unknown mirroring policy '{other}'"
        ))),
    }
}

fn parse_ordering(raw: &str) -> Result<Ordering> {
    match raw {
        "per_partition" => Ok(Ordering::PerPartition),
        other => Err(Error::invalid(format!(
            "unknown ordering semantics '{other}'"
        ))),
    }
}

fn parse_overload_policy(raw: &str) -> Result<OverloadPolicy> {
    match raw {
        "refuse_producer" => Ok(OverloadPolicy::RefuseProducer),
        "throttle_with_gap" => Ok(OverloadPolicy::ThrottleWithGap),
        "allow_backlog" => Ok(OverloadPolicy::AllowBacklog),
        "sample_or_shed" => Ok(OverloadPolicy::SampleOrShed),
        other => Err(Error::invalid(format!("unknown overload policy '{other}'"))),
    }
}

/// Read a stream's declared acknowledgement profile.
///
/// `quorum` is the spelling committed before FABRIC-086's rename. It was
/// read, silently, as [`AckProfile::Archived`] — one broker's fsync plus an
/// archive copy that can sit on the same machine — and the register kept
/// FABRIC-8086 INCORRECT because of exactly that alias: a committed file said
/// "quorum" and the platform delivered single-broker durability. It is now
/// read only where it can be true: on a stream declaring the managed
/// consensus's replication factor, where it means
/// [`AckProfile::ManagedMajority`] (ADR 0111). Anywhere else it is refused by
/// name, naming the two honest spellings, so a stale catalogue stops a broker
/// at start rather than loading as something weaker than it says.
fn parse_ack_profile(raw: &str, stream: &str, replication_factor: u32) -> Result<AckProfile> {
    match raw {
        "none" => Ok(AckProfile::None),
        "leader_only" => Ok(AckProfile::LeaderOnly),
        "archived" => Ok(AckProfile::Archived),
        "managed_majority" => Ok(AckProfile::ManagedMajority),
        "quorum" if replication_factor == MANAGED_REPLICATION_FACTOR => {
            Ok(AckProfile::ManagedMajority)
        }
        "quorum" => Err(Error::denied(format!(
            "stream '{stream}' declares ack_profile 'quorum' at replication factor \
             {replication_factor}; a quorum acknowledgement means a majority of replicas and \
             this stream has none to be a majority of. Declare 'archived' for the single-broker \
             archive acknowledgement, or 'managed_majority' at replication factor \
             {MANAGED_REPLICATION_FACTOR} for a P0/P1 stream committed to the managed consensus \
             (ADR 0111)"
        ))),
        other => Err(Error::invalid(format!("unknown ack profile '{other}'"))),
    }
}

impl Catalogue {
    /// Parse a committed catalogue document.
    ///
    /// Pure: `bytes` is whatever the caller already read, so this function
    /// performs no I/O of its own.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let raw: RawCatalogue = serde_json::from_slice(bytes)?;
        let mut streams = BTreeMap::new();
        for raw_stream in raw.streams {
            let declaration = Self::declaration_from_raw(raw_stream)?;
            streams.insert(declaration.name.clone(), declaration);
        }
        let mut grants = Vec::with_capacity(raw.grants.len());
        for raw_grant in raw.grants {
            grants.push(Self::grant_from_raw(raw_grant, &streams)?);
        }
        let mut spine_frames: Vec<SpineFrame> = Vec::with_capacity(raw.spine_frames.len());
        for raw_frame in raw.spine_frames {
            let frame = Self::spine_frame_from_raw(raw_frame)?;
            if spine_frames.iter().any(|known| known.name == frame.name) {
                return Err(Error::invalid(format!(
                    "spine frame '{}' is catalogued twice",
                    frame.name
                )));
            }
            spine_frames.push(frame);
        }
        Ok(Self {
            streams,
            grants,
            spine_frames,
        })
    }

    fn spine_frame_from_raw(raw: RawSpineFrame) -> Result<SpineFrame> {
        let name = raw.name.trim().to_string();
        if name.is_empty() {
            return Err(Error::invalid(
                "a spine frame entry names no frame type".to_string(),
            ));
        }
        let topic = Topic::from_name(&raw.topic).ok_or_else(|| {
            Error::invalid(format!(
                "spine frame '{name}' names unknown topic '{}'",
                raw.topic
            ))
        })?;
        Ok(SpineFrame {
            direction: FrameDirection::parse(&raw.direction, &name)?,
            signing: FrameSigning::parse(&raw.signing, &name)?,
            durability: FrameDurability::parse(&raw.durability, &name)?,
            name,
            topic,
        })
    }

    fn declaration_from_raw(raw: RawStream) -> Result<StreamDeclaration> {
        let name = raw.name;
        validate_stream_name(&name)?;

        let qos_class = parse_qos_class(&required(raw.qos_class, &name, "qos_class")?)?;
        let partition_key = required(raw.partition_key, &name, "partition_key")?;
        let ordering = parse_ordering(&required(raw.ordering, &name, "ordering")?)?;
        let retention = parse_retention(&required(raw.retention, &name, "retention")?)?;
        let replication_factor = required(raw.replication_factor, &name, "replication_factor")?;
        let mirroring = parse_mirroring(&required(raw.mirroring, &name, "mirroring")?)?;
        let overload_policy =
            parse_overload_policy(&required(raw.overload_policy, &name, "overload_policy")?)?;
        let ack_profile = parse_ack_profile(
            &required(raw.ack_profile, &name, "ack_profile")?,
            &name,
            replication_factor,
        )?;
        let byte_quota_per_producer = required(
            raw.byte_quota_per_producer,
            &name,
            "byte_quota_per_producer",
        )?;
        let message_quota_per_producer = required(
            raw.message_quota_per_producer,
            &name,
            "message_quota_per_producer",
        )?;
        let lag_limit = required(raw.lag_limit, &name, "lag_limit")?;
        let entitlement_dataset = required(raw.entitlement_dataset, &name, "entitlement_dataset")?;
        let entitlement_usage = required(raw.entitlement_usage, &name, "entitlement_usage")?;
        let entitlement = Entitlement::new(entitlement_dataset, entitlement_usage)?;
        let seal_age_ms = required(raw.seal_age_ms, &name, "seal_age_ms")?;
        let peak_bytes_per_second =
            required(raw.peak_bytes_per_second, &name, "peak_bytes_per_second")?;

        let policy = StreamPolicy::new(StreamPolicySpec {
            qos_class,
            partition_key,
            ordering,
            retention,
            replication_factor,
            mirroring,
            overload_policy,
            ack_profile,
            byte_quota_per_producer,
            message_quota_per_producer,
            lag_limit,
            entitlement,
            seal_age_ms,
            peak_bytes_per_second,
        })?;

        let mut topics = Vec::with_capacity(raw.topics.len());
        for topic_name in &raw.topics {
            let topic = Topic::from_name(topic_name).ok_or_else(|| {
                Error::invalid(format!(
                    "stream '{name}' names unknown topic '{topic_name}'"
                ))
            })?;
            // ADR 0089 / M18: raw ticks and the rest of ADR 0089's
            // `Transient` class stay lossy-tolerable and never reach a
            // stream that ADR 0100 §5 says is never dropped or merely
            // throttled with a gap on loss.
            if !qos_class.admits_lossy_tolerable_topics() && topic.is_lossy_tolerable() {
                return Err(Error::denied(format!(
                    "stream '{name}' is {} and cannot admit '{topic_name}', which ADR 0089 marks lossy-tolerable",
                    qos_class.as_str()
                )));
            }
            topics.push(topic);
        }

        // A stated count is refused when it is zero or past the most a
        // broker accepts, rather than carried to a process that refuses it.
        if let Some(partitions) = raw.partitions
            && !(1..=1024).contains(&partitions)
        {
            return Err(Error::invalid(format!(
                "stream '{name}' declares {partitions} partitions; a stream has from 1 to 1024"
            )));
        }
        Ok(StreamDeclaration {
            name,
            policy,
            topics,
            partitions: raw.partitions,
        })
    }

    fn grant_from_raw(
        raw: RawGrant,
        streams: &BTreeMap<String, StreamDeclaration>,
    ) -> Result<Grant> {
        let identity = raw
            .identity
            .ok_or_else(|| Error::invalid("a grant must name an identity"))?;
        if identity.trim().is_empty() {
            return Err(Error::invalid("a grant must name a non-empty identity"));
        }
        let stream = raw
            .stream
            .ok_or_else(|| Error::invalid("a grant must name a stream"))?;
        let declaration = streams
            .get(&stream)
            .ok_or_else(|| Error::invalid(format!("grant names undeclared stream '{stream}'")))?;
        let permission_raw = raw
            .permission
            .ok_or_else(|| Error::invalid("a grant must name a permission"))?;
        let permission = Permission::parse(&permission_raw)?;
        let key_scope_raw = raw
            .key_scope
            .ok_or_else(|| Error::invalid("a grant must name a key scope"))?;
        let key_scope = KeyScope::parse(&key_scope_raw)?;

        // A reflex cell may only ever hold its own key. A cell scoped to
        // `any` could read or forge another cell's partition, which is
        // exactly the key-scoped produce ACL ADR 0100 §7 exists to prevent —
        // whatever permission the grant names.
        if identity.starts_with("reflex:") && key_scope != KeyScope::OwnKey {
            return Err(Error::denied(format!(
                "'{identity}' is a cell identity and must be scoped to its own key, not '{key_scope_raw}'"
            )));
        }

        // FABRIC-110: an ambient or development agent publishes research and
        // telemetry and nothing else. Without this rule the only thing
        // keeping an agent off an outcome or journal stream was nobody
        // having written the grant yet, and a grant is one line in a file a
        // well-meaning change can add. Here the catalogue that carries such
        // a line does not parse, so no broker starts on it and a running
        // broker keeps the grants it had. `admin` is refused with `produce`:
        // an agent that cannot write a control stream must not be able to
        // park one either. `consume` is left alone — reading outcomes is
        // what research is for.
        let class = declaration.policy.qos_class();
        if identity.starts_with(AGENT_IDENTITY_PREFIX)
            && matches!(permission, Permission::Produce | Permission::Admin)
            && !matches!(class, QosClass::P3Research | QosClass::P4Telemetry)
        {
            return Err(Error::denied(format!(
                "'{identity}' is an agent identity and may hold '{permission_raw}' only on a \
                 p3_research or p4_telemetry stream, not on the {} stream '{stream}'; an agent's \
                 output reaches anything above research by being promoted, never by being \
                 published there",
                class.as_str()
            )));
        }

        // A P0 control stream carries capital grants, policy and halts.
        // ADR 0100 §7's HMAC only signs the watermark's bytes; it says
        // nothing about who was allowed to write them. If any identity but
        // the release controller could produce here, that signature would
        // be authenticating the wrong question.
        if permission == Permission::Produce
            && declaration.policy.qos_class() == QosClass::P0Control
            && identity != "release-controller"
        {
            return Err(Error::denied(format!(
                "only 'release-controller' may produce to the P0 stream '{stream}', not '{identity}'"
            )));
        }

        Ok(Grant {
            identity,
            stream,
            permission,
            key_scope,
        })
    }

    pub fn streams(&self) -> &BTreeMap<String, StreamDeclaration> {
        &self.streams
    }

    pub fn stream(&self, name: &str) -> Option<&StreamDeclaration> {
        self.streams.get(name)
    }

    pub fn grants(&self) -> &[Grant] {
        &self.grants
    }

    /// The mesh spine's frames, catalogued beside the streams (ADR 0128
    /// decision 5). Empty for a catalogue that lists none.
    pub fn spine_frames(&self) -> &[SpineFrame] {
        &self.spine_frames
    }
}

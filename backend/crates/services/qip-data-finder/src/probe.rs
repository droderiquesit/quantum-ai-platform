//! The port through which the finder touches the outside world.
//!
//! Every network fact the lifecycle needs arrives through [`SourceProbe`]:
//! the robots.txt body, a HEAD of the candidate, a payload sample, and how
//! long each took. Nothing else in this crate opens a socket, which is what
//! makes the whole lifecycle testable against scripted responses and
//! replayable from a log.
//!
//! Latency is *returned by the probe* rather than measured by the caller
//! around the call. A caller timing the call would be reading a clock, and
//! this crate has none; a scripted probe would then report the test harness's
//! speed instead of the source's.
//!
//! Two implementations ship: [`InMemoryProbe`], which answers from a script
//! and refuses to invent anything it was not given, and [`NetworkProbe`],
//! which reports [`qip_core::Error::Unavailable`] naming exactly what
//! production has to supply. There is deliberately no third implementation
//! that "tries the network and falls back" — `qip-storage` calls that hazard
//! out and this crate honours it. A probe that quietly returned a stub would
//! let a legality assessment be made against a robots.txt nobody fetched.

use crate::endpoint::SourceEndpoint;
use crate::legal::Legality;
use crate::robots::{PathVerdict, RobotsPolicy};
use crate::schema::SourceSchema;
use qip_core::error::{Error, Result};
use qip_core::untrusted::Untrusted;
use qip_core::{Duration, Timestamp};
use qip_transport::http::{ClientLimits, HttpClient, HttpRequest, HttpResponse, Method};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// The result of asking a host for its robots.txt.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "robots", rename_all = "snake_case")]
pub enum RobotsFetch {
    /// The host served a robots.txt.
    Served { body: String, latency: Duration },
    /// The host answered and has no robots.txt.
    ///
    /// Not the same as permission. The status is kept because a 404 and a 403
    /// mean different things about a publisher's intent.
    Absent { status: u16, latency: Duration },
    /// The host could not be asked.
    Unreachable { reason: String },
}

impl RobotsFetch {
    pub fn policy(&self) -> Option<RobotsPolicy> {
        match self {
            Self::Served { body, .. } => Some(RobotsPolicy::parse(body)),
            Self::Absent { .. } | Self::Unreachable { .. } => None,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Served { body, .. } => format!("robots.txt served, {} bytes", body.len()),
            Self::Absent { status, .. } => format!("no robots.txt (HTTP {status})"),
            Self::Unreachable { reason } => format!("robots.txt could not be fetched: {reason}"),
        }
    }
}

/// What a catalogue keeps of a robots.txt answer: its size and hash, never
/// the text (R12-SEC-9065, ADR 0158 decision 16).
///
/// [`RobotsFetch::Served`] carries the publisher's body so the policy can be
/// parsed, but [`ProbeEvidence`] is serialised into every registered source,
/// so holding the fetch there put the publisher's text in the catalogue. The
/// parsed [`RobotsPolicy`] is kept beside this record; the text is not.
/// Old snapshots that still carry a `body` field load with it dropped.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "robots", rename_all = "snake_case")]
pub enum RobotsRecord {
    Served {
        bytes: usize,
        content_hash: String,
        latency: Duration,
    },
    Absent {
        status: u16,
        latency: Duration,
    },
    Unreachable {
        reason: String,
    },
}

impl RobotsRecord {
    /// Narrow a fetch to what may be kept.
    pub fn retain(fetch: &RobotsFetch) -> Self {
        match fetch {
            RobotsFetch::Served { body, latency } => Self::Served {
                bytes: body.len(),
                content_hash: qip_core::hash::sha256_hex(body.as_bytes()),
                latency: *latency,
            },
            RobotsFetch::Absent { status, latency } => Self::Absent {
                status: *status,
                latency: *latency,
            },
            RobotsFetch::Unreachable { reason } => Self::Unreachable {
                reason: reason.clone(),
            },
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Self::Served { bytes, .. } => format!("robots.txt served, {bytes} bytes"),
            Self::Absent { status, .. } => format!("no robots.txt (HTTP {status})"),
            Self::Unreachable { reason } => format!("robots.txt could not be fetched: {reason}"),
        }
    }
}

/// The answer to a HEAD of a candidate endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub content_length: Option<u64>,
    /// What the source says about when its content last changed.
    pub last_modified: Option<Timestamp>,
    pub latency: Duration,
}

impl HeadResponse {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// A body actually read from the candidate.
///
/// The body is [`Untrusted`] (ADR 0158 decision 16, R12-SEC-9065): it is
/// the publisher's own text, and until 2026-10-25 it was a `String` on a
/// public field, one `.clone()` from a brief, a prompt or a tool argument.
/// It now leaves only through `validate` — [`ProbeEvidence::gather`]
/// narrows it to a schema fingerprint — and is measured and hashed for the
/// [`SampleManifest`] without being read. For the same reason the type no
/// longer derives `Serialize`, `Deserialize` or `PartialEq`: nothing
/// wrote a sample out, and nothing should be able to.
#[derive(Clone, Debug)]
pub struct PayloadSample {
    pub body: Untrusted<String>,
    pub media_type: String,
    /// When the newest record in the body was true in the world, where the
    /// payload says. `None` means the payload carries no time of its own,
    /// which is a freshness finding rather than a parse failure.
    pub payload_at: Option<Timestamp>,
    pub latency: Duration,
}

impl PayloadSample {
    /// What may be kept of this sample once its shape has been read.
    ///
    /// See [`SampleManifest`]. The body is not carried across; the hash is
    /// taken over the bytes as served, so two probes of an unchanged endpoint
    /// agree without either keeping the text.
    pub fn manifest(&self) -> SampleManifest {
        SampleManifest {
            media_type: self.media_type.clone(),
            payload_at: self.payload_at,
            bytes: self.body.len(),
            content_hash: self.body.sha256_hex(),
            latency: self.latency,
        }
    }
}

/// What the finder retains of a sampled payload: a manifest, never the text.
///
/// **Registration is not ingestion** (§7.6.6). The crawler samples enough to
/// register a feed and its schema; the feed then flows through the ingestion
/// path, and the sample's job is finished the moment the shape has been read
/// off it. §56.4's rule 36 says the same thing from the other side: ingested
/// source text is not retained — facts, entity links and a manifest with a
/// hash are.
///
/// Until 2026-09-19 nothing enforced either sentence here, and the rule was
/// broken in the one place it most matters. [`ProbeEvidence`] held the whole
/// [`PayloadSample`], body included; [`crate::source::Source`] holds a
/// `ProbeEvidence`; [`crate::decision::RegisteredSource`] holds a `Source`;
/// and all three derive `Serialize`. So every source the finder registered
/// carried a verbatim copy of the publisher's own text into the catalogue,
/// and into any journal, status body or snapshot that wrote a registered
/// source out. That is ingestion under registration's name — the publisher's
/// content retained, on a path licensed only to record that a feed exists.
///
/// The refusal is structural rather than a check: there is no field here a
/// body can be put in, and `PayloadSample` reaches no type that outlives one
/// call to [`ProbeEvidence::gather`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleManifest {
    media_type: String,
    payload_at: Option<Timestamp>,
    bytes: usize,
    content_hash: String,
    latency: Duration,
}

impl SampleManifest {
    /// What the source said it was serving.
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// When the newest record in the sampled body was true in the world,
    /// where the payload said. `None` means the payload carried no time of
    /// its own, which is a freshness finding rather than a parse failure.
    pub fn payload_at(&self) -> Option<Timestamp> {
        self.payload_at
    }

    /// How many bytes were served, kept because "the endpoint answered with
    /// nothing" and "the endpoint answered" are different findings and the
    /// body is gone.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// SHA-256 of the sampled bytes, lower-case hex. A later probe of the
    /// same endpoint can be compared against this without either sample
    /// being kept.
    pub fn content_hash(&self) -> &str {
        &self.content_hash
    }

    pub fn latency(&self) -> Duration {
        self.latency
    }
}

/// The port. Four questions, no state, no clock of its own.
pub trait SourceProbe: std::fmt::Debug {
    /// Fetch `host`'s robots.txt.
    fn robots(&mut self, host: &str, at: Timestamp) -> Result<RobotsFetch>;

    /// Ask whether the endpoint is there and what it would serve.
    fn head(&mut self, endpoint: &SourceEndpoint, at: Timestamp) -> Result<HeadResponse>;

    /// Read one payload, so its shape can be fingerprinted.
    fn sample(&mut self, endpoint: &SourceEndpoint, at: Timestamp) -> Result<PayloadSample>;
}

/// What robots.txt answered for one endpoint, and whether that lets it be read.
///
/// The only way to one is [`Self::ask`], and [`ProbeEvidence::gather`] will
/// not read a page without one that permits it. The two used to be a single
/// call that fetched robots.txt and then read the page whatever it said.
#[derive(Clone, Debug, PartialEq)]
pub struct RobotsPermission {
    url: String,
    record: RobotsRecord,
    policy: Option<RobotsPolicy>,
    legality: Legality,
}

impl RobotsPermission {
    /// Ask the host, for a mechanism robots.txt governs, and read the answer
    /// for this user agent and path.
    ///
    /// A file whose rules permit or forbid is an answer. Anything else —
    /// absent, unreachable, unparsed — is undetermined, which does not permit:
    /// a 404 on robots.txt is the most common way a source has no stated
    /// position, and reading "no prohibition" as "permission" is the inference
    /// this crate refuses to make.
    pub fn ask(
        probe: &mut dyn SourceProbe,
        endpoint: &SourceEndpoint,
        user_agent: &str,
        at: Timestamp,
    ) -> Result<Self> {
        let host = endpoint.host();
        if !endpoint.mechanism().is_governed_by_robots() {
            return Ok(Self {
                url: endpoint.url(),
                record: RobotsRecord::Absent {
                    status: 0,
                    latency: Duration::ZERO,
                },
                policy: None,
                legality: Legality::permitted(format!(
                    "robots.txt does not govern a {} source; its terms are settled by its licence",
                    endpoint.mechanism().kind()
                )),
            });
        }
        let fetched = probe.robots(host, at)?;
        let policy = fetched.policy();
        let record = RobotsRecord::retain(&fetched);
        let legality = match policy
            .as_ref()
            .map(|policy| policy.verdict(user_agent, endpoint.path()))
        {
            None => Legality::unknown(format!(
                "{} for `{host}`; the absence of a robots.txt is not a permission to crawl it",
                record.describe()
            )),
            Some(PathVerdict::NoApplicableGroup) => Legality::permitted(format!(
                "robots.txt for `{host}` was served and {}",
                PathVerdict::NoApplicableGroup.describe()
            )),
            Some(verdict) => {
                let finding = format!(
                    "robots.txt for `{host}` {} for `{}`",
                    verdict.describe(),
                    endpoint.path()
                );
                if verdict.permits() {
                    Legality::permitted(finding)
                } else {
                    Legality::forbidden(finding)
                }
            }
        };
        Ok(Self {
            url: endpoint.url(),
            record,
            policy,
            legality,
        })
    }

    pub fn legality(&self) -> &Legality {
        &self.legality
    }
}

/// Everything one probing of a candidate produced.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbeEvidence {
    robots: RobotsRecord,
    robots_policy: Option<RobotsPolicy>,
    head: HeadResponse,
    sample: SampleManifest,
    schema: SourceSchema,
    observed_at: Timestamp,
}

impl ProbeEvidence {
    /// Read one endpoint, under the permission robots.txt gave for it.
    ///
    /// Refuses a permission that does not permit, or one given for another
    /// address, before any request is made.
    pub fn gather(
        probe: &mut dyn SourceProbe,
        endpoint: &SourceEndpoint,
        permission: RobotsPermission,
        at: Timestamp,
    ) -> Result<Self> {
        let url = endpoint.url();
        if permission.url != url {
            return Err(Error::denied(format!(
                "permission to read `{}` is not permission to read `{url}`; ask robots.txt \
                 about the address being read",
                permission.url
            )));
        }
        permission.legality.require_permitted(&url)?;
        let RobotsPermission {
            record: robots,
            policy: robots_policy,
            ..
        } = permission;
        let head = probe.head(endpoint, at)?;
        let sample = probe.sample(endpoint, at)?;
        // Measured and hashed before the body is consumed, without reading
        // it.
        let manifest = sample.manifest();
        // The validator: the body narrows to its shape — field names and
        // types — and nothing else of it survives. The field names are still
        // the publisher's words; they are bounded by being JSON keys of a
        // payload this probe was pointed at, and they reach a fingerprint
        // and a schema comparison, not a tool, a brief or a prompt.
        let schema = sample.body.validate(|body| {
            Ok(SourceSchema::parse(&body).unwrap_or_else(|_| {
                // A payload that is not JSON still has a shape; recording it
                // as an empty schema keeps the source assessable and makes
                // the absence visible in the fingerprint rather than aborting
                // the lifecycle over a format this phase cannot parse.
                SourceSchema::from_fields([])
            }))
        })?;
        // The shape has been read; the text's job is over. The body was
        // consumed by `validate`, so it cannot reach the catalogue through
        // any field of this type.
        let sample = manifest;
        Ok(Self {
            robots,
            robots_policy,
            head,
            sample,
            schema,
            observed_at: at,
        })
    }

    pub fn robots(&self) -> &RobotsRecord {
        &self.robots
    }

    pub fn robots_policy(&self) -> Option<&RobotsPolicy> {
        self.robots_policy.as_ref()
    }

    pub fn head(&self) -> &HeadResponse {
        &self.head
    }

    /// The manifest of what was sampled. Deliberately not the body: see
    /// [`SampleManifest`].
    pub fn sample(&self) -> &SampleManifest {
        &self.sample
    }

    pub fn schema(&self) -> &SourceSchema {
        &self.schema
    }

    pub fn observed_at(&self) -> Timestamp {
        self.observed_at
    }

    /// The slower of the two measured round trips, used as the source's
    /// expected latency.
    pub fn observed_latency(&self) -> Duration {
        self.head.latency.max(self.sample.latency)
    }
}

/// A probe that answers from a script.
///
/// Successive responses for the same key are consumed in order until one
/// remains, which then repeats. That is what lets a test express "this source
/// served shape A and then shape B" without the probe having to model time.
#[derive(Debug, Default)]
pub struct InMemoryProbe {
    robots: BTreeMap<String, VecDeque<RobotsFetch>>,
    heads: BTreeMap<String, VecDeque<HeadResponse>>,
    samples: BTreeMap<String, VecDeque<PayloadSample>>,
    calls: Vec<String>,
}

impl InMemoryProbe {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_robots(mut self, host: &str, fetch: RobotsFetch) -> Self {
        self.robots
            .entry(host.to_ascii_lowercase())
            .or_default()
            .push_back(fetch);
        self
    }

    pub fn with_head(mut self, url: &str, response: HeadResponse) -> Self {
        self.heads
            .entry(url.to_string())
            .or_default()
            .push_back(response);
        self
    }

    pub fn with_sample(mut self, url: &str, sample: PayloadSample) -> Self {
        self.samples
            .entry(url.to_string())
            .or_default()
            .push_back(sample);
        self
    }

    /// Every call made, in order. A test asserting that a denylisted host was
    /// never contacted reads this.
    pub fn calls(&self) -> &[String] {
        &self.calls
    }

    fn take<T: Clone>(queue: &mut VecDeque<T>) -> Option<T> {
        if queue.len() > 1 {
            queue.pop_front()
        } else {
            queue.front().cloned()
        }
    }
}

impl SourceProbe for InMemoryProbe {
    fn robots(&mut self, host: &str, _at: Timestamp) -> Result<RobotsFetch> {
        let host = host.to_ascii_lowercase();
        self.calls.push(format!("robots {host}"));
        let Some(queue) = self.robots.get_mut(&host) else {
            return Err(Error::not_found(format!(
                "the scripted probe has no robots.txt for `{host}`; it will not invent one, \
                 because a legality verdict against an invented robots.txt is worse than no \
                 verdict"
            )));
        };
        Self::take(queue).ok_or_else(|| {
            Error::not_found(format!("the scripted robots.txt for `{host}` is exhausted"))
        })
    }

    fn head(&mut self, endpoint: &SourceEndpoint, _at: Timestamp) -> Result<HeadResponse> {
        let url = endpoint.url();
        self.calls.push(format!("head {url}"));
        let Some(queue) = self.heads.get_mut(&url) else {
            return Err(Error::not_found(format!(
                "the scripted probe has no HEAD response for `{url}`"
            )));
        };
        Self::take(queue).ok_or_else(|| {
            Error::not_found(format!(
                "the scripted HEAD responses for `{url}` are exhausted"
            ))
        })
    }

    fn sample(&mut self, endpoint: &SourceEndpoint, _at: Timestamp) -> Result<PayloadSample> {
        let url = endpoint.url();
        self.calls.push(format!("sample {url}"));
        let Some(queue) = self.samples.get_mut(&url) else {
            return Err(Error::not_found(format!(
                "the scripted probe has no payload sample for `{url}`"
            )));
        };
        Self::take(queue).ok_or_else(|| {
            Error::not_found(format!("the scripted samples for `{url}` are exhausted"))
        })
    }
}

/// The probe a deployment uses, reaching one source through one egress route.
///
/// # How it reaches anything (ADR 0060)
///
/// **Not by naming a host.** [`qip_transport::http`] emits an origin-form
/// request line and a `host:` header carrying whatever authority its base URL
/// had; it never emits `CONNECT` and never an absolute-form URI. The egress
/// proxy in front of it is a *reverse* proxy whose listeners each bind a
/// loopback port meaning exactly one upstream, so the destination is a property
/// of the socket rather than a value this process supplies. A probe cannot
/// reach a host by asking for it, because the request has no field in which a
/// host can be asked for.
///
/// So this type is constructed with the **base URL of the egress route** for
/// one source, exactly as `qip_storage::gcp` and the Frankfurter connector are.
/// It is not a crawler and cannot become one: pointing it at a host with no
/// reviewed route produces a connection refused on loopback, not a fetch.
///
/// # What it still refuses
///
/// Every method needs a user agent, because a publisher's only way to say no is
/// to block one, and an anonymous crawler is one that cannot be told no. That
/// refusal is a construction-time check rather than a per-call one, so a
/// misconfigured deployment fails at assembly rather than at the first source.
///
/// It carries no credential. The `Registered` and `Licensed` access modes
/// `tier.rs` models therefore stay unreachable, and that is deliberate: a
/// credential in a discovery path is a credential in a process whose whole job
/// is to touch things nobody has vetted.
#[derive(Debug)]
pub struct NetworkProbe {
    /// The loopback base URL of this source's reviewed egress route, without a
    /// trailing slash.
    base_url: String,
    user_agent: String,
    client: HttpClient,
}

impl NetworkProbe {
    /// Build a probe against one reviewed egress route.
    ///
    /// Refuses an `https` base URL by name rather than downgrading it. The
    /// client has no TLS stack; the proxy originates TLS upstream. A caller
    /// handing an `https` URL has confused the route with the destination, and
    /// the two are the whole distinction this type rests on.
    pub fn through(base_url: impl Into<String>, user_agent: impl Into<String>) -> Result<Self> {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let user_agent = user_agent.into();
        if user_agent.trim().is_empty() {
            return Err(Error::invalid(
                "a source probe needs a user agent: a publisher's only means of asking this \
                 platform to stop is to block one, so an anonymous probe is one that cannot be \
                 told no",
            ));
        }
        if base_url.starts_with("https://") {
            return Err(Error::invalid(format!(
                "the probe base URL `{base_url}` is https, and this client has no TLS stack. It \
                 addresses the loopback egress route for one source; the proxy behind that route \
                 originates TLS upstream. See ADR 0060"
            )));
        }
        if !base_url.starts_with("http://") {
            return Err(Error::invalid(format!(
                "the probe base URL `{base_url}` names no scheme this client speaks; it must be \
                 the `http://` address of a reviewed egress route"
            )));
        }
        Ok(Self {
            base_url,
            user_agent,
            client: HttpClient::new(ClientLimits::default()),
        })
    }

    /// The route this probe is bound to.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Send one request through the route, carrying the user agent.
    ///
    /// The whole answer comes back [`Untrusted`] — status, headers and body
    /// alike are what a publisher nobody has vetted chose to send — and each
    /// probe question below reaches its typed answer through `validate`
    /// (R12-SEC-9065).
    fn fetch(
        &self,
        method: Method,
        path: &str,
    ) -> std::result::Result<Untrusted<HttpResponse>, String> {
        let url = format!("{}{}", self.base_url, path);
        let request = HttpRequest::new(method, &url)
            .map_err(|error| error.to_string())?
            .with_header("user-agent", &self.user_agent)
            // Named so a publisher reading its own logs can tell a discovery
            // probe from an ingestion poll without correlating timestamps.
            .with_header("accept", "*/*");
        self.client
            .send(&request)
            .map(|response| Untrusted::new(url, response))
            .map_err(|error| error.to_string())
    }
}

impl SourceProbe for NetworkProbe {
    /// Ask the route's host for its robots.txt.
    ///
    /// `host` is not used to choose a destination — it cannot be; see the type
    /// documentation — and a mismatch between it and the route is a
    /// configuration error the catalogue is responsible for refusing. It is
    /// carried into the refusal text so that error names the source rather than
    /// a port number.
    fn robots(&mut self, host: &str, _at: Timestamp) -> Result<RobotsFetch> {
        let started = std::time::Instant::now();
        match self.fetch(Method::Get, "/robots.txt") {
            // The validator: a 2xx UTF-8 body is a robots.txt, which
            // `RobotsPolicy::parse` then narrows to allow and disallow rules.
            Ok(response) => response.validate(|response| {
                if !response.is_success() {
                    return Ok(RobotsFetch::Absent {
                        status: response.status,
                        latency: elapsed(started),
                    });
                }
                Ok(match String::from_utf8(response.body) {
                    Ok(body) => RobotsFetch::Served {
                        body,
                        latency: elapsed(started),
                    },
                    // A robots.txt that is not UTF-8 is not a robots.txt.
                    // Treated as unreachable rather than as absent: absent
                    // means the host answered and has no policy, and this host
                    // answered with something nobody can read, which is a
                    // different fact.
                    Err(error) => RobotsFetch::Unreachable {
                        reason: format!(
                            "{host} served an undecodable robots.txt: {}",
                            error.utf8_error()
                        ),
                    },
                })
            }),
            Err(reason) => Ok(RobotsFetch::Unreachable {
                reason: format!("{host} via {}: {reason}", self.base_url),
            }),
        }
    }

    fn head(&mut self, endpoint: &SourceEndpoint, _at: Timestamp) -> Result<HeadResponse> {
        let started = std::time::Instant::now();
        let response = self
            .fetch(Method::Head, endpoint.path())
            .map_err(|reason| {
                Error::unavailable(format!(
                    "HEAD {} through {} failed: {reason}",
                    endpoint.url(),
                    self.base_url
                ))
            })?;
        response.validate(|response| {
            Ok(HeadResponse {
                status: response.status,
                content_type: response.header("content-type").map(str::to_string),
                content_length: response
                    .header("content-length")
                    .and_then(|value| value.parse().ok()),
                // Deliberately not parsed. `Last-Modified` is an RFC 7231 date
                // and this crate has no date parser; inventing one to fill a
                // field whose `None` already means "the source said nothing
                // about when its content changed" would trade a known gap for
                // a guess. The freshness finding comes from the payload's own
                // timestamp.
                last_modified: None,
                latency: elapsed(started),
            })
        })
    }

    fn sample(&mut self, endpoint: &SourceEndpoint, _at: Timestamp) -> Result<PayloadSample> {
        let started = std::time::Instant::now();
        let response = self.fetch(Method::Get, endpoint.path()).map_err(|reason| {
            Error::unavailable(format!(
                "sampling {} through {} failed: {reason}",
                endpoint.url(),
                self.base_url
            ))
        })?;
        // The validator: a 2xx answer with a UTF-8 body is a sample, which
        // `ProbeEvidence::gather` then narrows to a schema fingerprint and a
        // manifest and drops.
        let origin = response.origin().to_string();
        response.validate(|response| {
            if !response.is_success() {
                return Err(Error::unavailable(format!(
                    "sampling {} through {} answered HTTP {}: a non-2xx body is not a payload, \
                     and fingerprinting an error page as a schema is how a source is admitted on \
                     the shape of its own 404",
                    endpoint.url(),
                    self.base_url,
                    response.status
                )));
            }
            let media_type = response
                .header("content-type")
                // The bare type, without the charset parameter: the schema
                // fingerprint keys on `application/json`, and
                // `application/json; charset=utf-8` is the same media type
                // wearing a parameter.
                .and_then(|value| value.split(';').next())
                .unwrap_or("application/octet-stream")
                .trim()
                .to_string();
            let body = String::from_utf8(response.body).map_err(|error| {
                Error::invalid(format!(
                    "the payload from {} is not valid UTF-8: {}",
                    endpoint.url(),
                    error.utf8_error()
                ))
            })?;
            Ok(PayloadSample {
                media_type,
                // Wrapped again under the same origin: the status and headers
                // have been validated into the media type and the 2xx check,
                // and the body is still exactly what the publisher sent.
                body: Untrusted::new(origin, body),
                // As with `last_modified`: the payload's own instant needs a
                // parser that knows this source's shape, which is the
                // adapter's job and not the probe's. `None` is a freshness
                // finding, and `assess` treats it as one.
                payload_at: None,
                latency: elapsed(started),
            })
        })
    }
}

/// Wall-clock elapsed since `started`, as the platform's own `Duration`.
///
/// A measurement rather than a clock reading: the probe is handed the
/// simulation instant for everything it *records*, and latency is the one thing
/// only the wall clock can answer.
fn elapsed(started: std::time::Instant) -> Duration {
    Duration::from_nanos(started.elapsed().as_nanos().min(i64::MAX as u128) as i64)
}

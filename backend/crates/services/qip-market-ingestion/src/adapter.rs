//! Provider adapter ports.
//!
//! An adapter converts whatever a source publishes into [`SensedRecord`]s. It
//! does not decide what the record means, does not touch the event bus, and
//! does not hold platform state — that keeps a new provider to one small,
//! testable unit.

use qip_core::error::Result;
use qip_core::{Duration, Timestamp};
use qip_events::bus::EventBus;
use qip_events::{EventBody, Topic};
use qip_financial::intelligence::{
    AlternativeDataPoint, DataQualityFailure, FundamentalUpdate, MacroObservation, NewsItem,
    ReferenceDataUpdate,
};
use qip_financial::quality::LicensingClass;
use qip_market::bar::Bar;
use qip_market::book::OrderBook;
use qip_market::corporate_action::CorporateAction;
use qip_market::quote::{Quote, Tick, Trade};
use serde::{Deserialize, Serialize};

/// The longest a record's own subject key may be, in characters.
///
/// A series id is an *identifier*, and in this platform an identifier is
/// permanent: it keys a feature-store series, it is written into the
/// hash-chained event log, and it is interpolated into the operator prose the
/// UNDERSTAND stage renders. The longest one this build mints is
/// `FX.{base}.{quote}` — eleven characters — and the vocabulary's
/// `{region}.{code}` is not much longer, so sixty-four is several times any
/// legitimate key and still far too small to be an allocation.
///
/// The failure is not hypothetical. A rate table answering with sixty-four
/// sixty-kilobyte currency codes produced 3,840,704 bytes of permanent key
/// from one poll, and nothing between the socket and the feature store
/// refused it: `max_events_per_batch` bounds the *number* of events, and
/// nothing bounded their size.
pub const MAX_SUBJECT_KEY_CHARS: usize = 64;

/// The largest magnitude a statistic may carry into the platform.
///
/// Not a judgement about what any particular series may plausibly print —
/// that belongs to the connector, which knows what its source publishes. This
/// is the arithmetic bound underneath every such judgement: the statistics
/// here are `f64` and second-moment statistics square their inputs. The
/// deepest feature series the world model retains is 512 values, so a variance
/// over a full series sums 512 squares, and that sum overflows to `inf` above
/// about `5.9e152` — `sqrt(f64::MAX / 512)`. At `1e150` the same sum is
/// `5.1e302` and finite, with two and a half decades still in hand for a
/// covariance or a longer window. Past the overflow point the sum is `inf`,
/// and `inf - inf` is `NaN`, whose comparisons answer `false` in both
/// directions — a limit check that neither passes nor fails. `1e300`, the
/// value that arrived through a rate table and was admitted end to end, is
/// a hundred and fifty decades past it.
///
/// Nothing legitimate is anywhere near this: world GDP expressed in yen is
/// about `6e14`, and the largest exchange rate the ECB has ever published is
/// about `1.8e6`.
///
/// Refused rather than clamped: a reading this large is not a measurement that
/// needs correcting, it is a measurement that never happened.
pub const MAX_STATISTIC_MAGNITUDE: f64 = 1e150;

/// A bounded, escaped rendering of text a vendor chose.
///
/// Every refusal below quotes the thing it refused, and the thing it refused
/// may be sixty kilobytes of a hostile response with an escape sequence in it.
/// The message travels into a quarantine entry, a `DataQualityFailure` on the
/// bus, the event log and an operator's terminal, so it carries at most the
/// first sixteen characters, `Debug`-escaped — which renders a newline as
/// `\n` and an ANSI introducer as `\u{1b}` — plus the length, which is the
/// part that actually tells an operator what happened.
pub(crate) fn bounded_excerpt(text: &str) -> String {
    const KEEP: usize = 16;
    let head: String = text.chars().take(KEEP).collect();
    if text.chars().nth(KEEP).is_some() {
        format!("{head:?}… ({} characters)", text.chars().count())
    } else {
        format!("{head:?}")
    }
}

/// Problems with a key a record will be stored and journalled under.
///
/// The character set is the one [`crate::narrative`] already holds a
/// configured series id to; the reason is different — that one keeps a
/// vendor's identifier from splitting a request line, this one keeps it from
/// becoming a permanent store key — and both refuse rather than sanitise,
/// because a key silently rewritten is a series nobody can find again.
fn subject_key_issues(kind: &str, key: &str) -> Vec<String> {
    if key.trim().is_empty() {
        return vec![format!(
            "an empty {kind}; a record with no subject cannot be read back under any key"
        )];
    }
    let length = key.chars().count();
    if length > MAX_SUBJECT_KEY_CHARS {
        return vec![format!(
            "the {kind} {} is {length} characters and the bound is {MAX_SUBJECT_KEY_CHARS}: a key \
             this long is not an identifier, and it would be permanent in the feature store and \
             in the event log",
            bounded_excerpt(key)
        )];
    }
    match key
        .chars()
        .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':')))
    {
        Some(offending) => vec![format!(
            "the {kind} {} contains {offending:?}: a subject key is ASCII letters, digits and \
             . - _ : only, because it is rendered into operator prose and into a request line \
             built by hand",
            bounded_excerpt(key)
        )],
        None => Vec::new(),
    }
}

/// Problems with a value that will be read as a statistic.
///
/// Finiteness was the whole of this check until a rate of `1e300` was shown to
/// travel from a response body to a `FeatureValue` untouched. Finite is not
/// the same as usable: see [`MAX_STATISTIC_MAGNITUDE`].
fn statistic_issues(kind: &str, subject: &str, value: f64) -> Vec<String> {
    if !value.is_finite() {
        return vec![format!(
            "non-finite {kind} for {}",
            bounded_excerpt(subject)
        )];
    }
    if value.abs() > MAX_STATISTIC_MAGNITUDE {
        return vec![format!(
            "the {kind} for {} is {value:e}, past the {MAX_STATISTIC_MAGNITUDE:e} beyond which a \
             second-moment statistic over this series overflows to infinity and every comparison \
             drawn from it answers false in both directions",
            bounded_excerpt(subject)
        )];
    }
    Vec::new()
}

/// One record produced by an adapter.
///
/// A single enum rather than a trait object per type: the ingestion service
/// needs to validate, meter and publish each kind slightly differently, and an
/// exhaustive match makes adding a record type a compile error everywhere it
/// has to be handled.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "record", rename_all = "snake_case")]
pub enum SensedRecord {
    Tick(Tick),
    Quote(Quote),
    Trade(Trade),
    Book(Box<OrderBook>),
    /// A venue trading-state change (R12-TICK-2053, [`crate::session`]).
    Status(Box<crate::session::VenueStatusUpdate>),
    /// An auction's indicative price and imbalance.
    Auction(Box<crate::session::AuctionIndication>),
    /// The end of a book's lifecycle: discard and rebuild.
    Reset(Box<crate::session::BookReset>),
    Bar(Box<Bar>),
    CorporateAction(Box<CorporateAction>),
    News(Box<NewsItem>),
    Fundamental(Box<FundamentalUpdate>),
    Macro(Box<MacroObservation>),
    AlternativeData(Box<AlternativeDataPoint>),
    ReferenceData(Box<ReferenceDataUpdate>),
}

impl qip_contracts::admission::Admissible for SensedRecord {
    /// The instants a sensed record states about itself (ADR 0132). A tick,
    /// quote or trade carries both the instant it happened and the instant
    /// it was captured; a bar's event instant is its close and it carries no
    /// capture instant; a news item carries the instant it was published; a
    /// corporate action the instant it was announced. A record that states
    /// neither is admitted on its header alone.
    fn own_times(&self) -> qip_contracts::admission::OwnTimes {
        use qip_contracts::admission::OwnTimes;
        match self {
            Self::Tick(tick) => OwnTimes {
                event_time: Some(tick.at),
                receive_time: Some(tick.capture_time),
            },
            Self::Quote(quote) => OwnTimes {
                event_time: Some(quote.at),
                receive_time: Some(quote.capture_time),
            },
            Self::Trade(trade) => OwnTimes {
                event_time: Some(trade.at),
                receive_time: Some(trade.capture_time),
            },
            Self::Book(book) => OwnTimes {
                event_time: Some(book.at),
                receive_time: None,
            },
            Self::Status(status) => OwnTimes {
                event_time: Some(status.at),
                receive_time: Some(status.capture_time),
            },
            Self::Auction(auction) => OwnTimes {
                event_time: Some(auction.at),
                receive_time: Some(auction.capture_time),
            },
            Self::Reset(reset) => OwnTimes {
                event_time: Some(reset.at),
                receive_time: Some(reset.capture_time),
            },
            Self::Bar(bar) => OwnTimes {
                event_time: Some(bar.close_time()),
                receive_time: None,
            },
            Self::CorporateAction(action) => OwnTimes {
                event_time: Some(action.announced_at),
                receive_time: None,
            },
            Self::News(news) => OwnTimes {
                event_time: Some(news.published_at),
                receive_time: None,
            },
            // A macro observation carries the period it describes, which is
            // not the instant it happened or was released; a fundamental, an
            // alternative-data point and a reference update likewise state no
            // instant of their own. Admitted on their header alone.
            Self::Macro(_)
            | Self::Fundamental(_)
            | Self::AlternativeData(_)
            | Self::ReferenceData(_) => OwnTimes::default(),
        }
    }
}

impl SensedRecord {
    /// The topic this record publishes on.
    pub fn topic(&self) -> Topic {
        match self {
            Self::Tick(_) => Topic::MarketTick,
            Self::Quote(_) => Topic::MarketQuote,
            Self::Trade(_) => Topic::MarketTrade,
            Self::Book(_) => Topic::MarketOrderBook,
            Self::Status(_) | Self::Auction(_) | Self::Reset(_) => Topic::MarketSession,
            Self::Bar(_) => Topic::MarketBar,
            Self::CorporateAction(_) => Topic::MarketCorporateAction,
            Self::News(_) => Topic::NewsReceived,
            Self::Fundamental(_) => Topic::FundamentalUpdated,
            Self::Macro(_) => Topic::MacroUpdated,
            Self::AlternativeData(_) => Topic::AlternativeDataReceived,
            Self::ReferenceData(_) => Topic::ReferenceDataUpdated,
        }
    }

    /// When the fact was true in the world.
    pub fn occurred_at(&self) -> Timestamp {
        match self {
            Self::Tick(t) => t.at,
            Self::Quote(q) => q.at,
            Self::Trade(t) => t.at,
            Self::Book(b) => b.at,
            Self::Status(s) => s.at,
            Self::Auction(a) => a.at,
            Self::Reset(r) => r.at,
            Self::Bar(b) => b.close_time(),
            Self::CorporateAction(a) => a.ex_date,
            Self::News(n) => n.published_at,
            Self::Fundamental(f) => f.period_end,
            Self::Macro(m) => m.reference_date,
            Self::AlternativeData(a) => a.observed_at,
            Self::ReferenceData(r) => r.effective_from,
        }
    }

    /// The identifier this platform files the record under — the key a
    /// research campaign, a feature store or a reference ledger joins on.
    ///
    /// This is the platform's own id for the thing the record is about (an
    /// `ObjectId`, a macro series id, an entity id), and deliberately not the
    /// source's key for the event: a trade id, `EUR/USD@2026-09-04` or a
    /// Kalshi ticker names the vendor's row, and nothing downstream ever
    /// queries by it. A reference ledger keyed on the vendor's keys held
    /// references no campaign could find, because the campaign asks by
    /// `ObjectId` — which is how a revision to a connector's extent came to
    /// flag nothing. `None` for a news item, which is about entities rather
    /// than one subject and carries none.
    pub fn subject_id(&self) -> Option<&str> {
        match self {
            Self::Tick(t) => Some(t.object_id.as_str()),
            Self::Quote(q) => Some(q.object_id.as_str()),
            Self::Trade(t) => Some(t.object_id.as_str()),
            Self::Book(b) => Some(b.object_id.as_str()),
            Self::Status(s) => Some(s.object_id.as_str()),
            Self::Auction(a) => Some(a.object_id.as_str()),
            Self::Reset(r) => Some(r.object_id.as_str()),
            Self::Bar(b) => Some(b.object_id.as_str()),
            Self::CorporateAction(a) => Some(a.object_id.as_str()),
            Self::News(_) => None,
            Self::Fundamental(f) => Some(&f.entity_id),
            Self::Macro(m) => Some(&m.series_id),
            Self::AlternativeData(a) => Some(&a.subject_id),
            Self::ReferenceData(r) => Some(&r.object_id),
        }
    }

    /// Subject of the record, for logging and metrics.
    pub fn subject(&self) -> String {
        match self {
            Self::Tick(t) => t.object_id.to_string(),
            Self::Quote(q) => q.object_id.to_string(),
            Self::Trade(t) => t.object_id.to_string(),
            Self::Book(b) => b.object_id.to_string(),
            Self::Status(s) => s.object_id.to_string(),
            Self::Auction(a) => a.object_id.to_string(),
            Self::Reset(r) => r.object_id.to_string(),
            Self::Bar(b) => b.object_id.to_string(),
            Self::CorporateAction(a) => a.object_id.to_string(),
            Self::News(n) => n.item_id.clone(),
            Self::Fundamental(f) => format!("{}:{}", f.entity_id, f.metric),
            Self::Macro(m) => m.series_id.clone(),
            Self::AlternativeData(a) => format!("{}:{}", a.dataset, a.subject_id),
            Self::ReferenceData(r) => format!("{}:{}", r.object_id, r.field),
        }
    }

    /// Structural problems with the record. Empty means publishable.
    pub fn validate(&self) -> Vec<String> {
        let mut issues = Vec::new();

        match self {
            Self::Quote(q) => {
                issues.extend(q.validate());
                issues
            }
            Self::Book(b) => {
                issues.extend(
                    b.validate()
                        .err()
                        .map(|e| vec![e.to_string()])
                        .unwrap_or_default(),
                );
                issues
            }
            Self::Bar(b) => {
                if !b.is_coherent() {
                    issues.push(format!(
                        "incoherent bar: open {} high {} low {} close {}",
                        b.open, b.high, b.low, b.close
                    ));
                }
                issues
            }
            Self::Trade(t) => {
                if !t.price.is_positive() {
                    issues.push(format!("non-positive trade price {}", t.price));
                }
                if t.size.is_negative() {
                    issues.push(format!("negative trade size {}", t.size));
                }
                issues.extend(t.validate());
                issues
            }
            Self::Tick(t) => {
                if !t.price.is_positive() {
                    issues.push(format!("non-positive tick price {}", t.price));
                }
                issues.extend(t.validate());
                issues
            }
            Self::News(n) => {
                if n.headline.trim().is_empty() {
                    issues.push("empty headline".into());
                }
                if !(-1.0..=1.0).contains(&n.sentiment.polarity) {
                    issues.push(format!(
                        "sentiment polarity {} out of range",
                        n.sentiment.polarity
                    ));
                }
                issues
            }
            Self::Fundamental(f) => {
                if f.metric.trim().is_empty() {
                    issues.push("empty metric name".into());
                }
                issues
            }
            Self::Macro(m) => {
                issues.extend(subject_key_issues("macro series id", &m.series_id));
                issues.extend(statistic_issues("macro value", &m.series_id, m.value));
                issues
            }
            Self::AlternativeData(a) => {
                issues.extend(statistic_issues(
                    "alternative data value",
                    &a.dataset,
                    a.value,
                ));
                issues
            }
            Self::Status(s) => {
                issues.extend(s.validate());
                issues
            }
            Self::Auction(a) => {
                issues.extend(a.validate());
                issues
            }
            Self::Reset(r) => {
                issues.extend(r.validate());
                issues
            }
            Self::CorporateAction(_) | Self::ReferenceData(_) => issues,
        }
    }

    /// The [`Topic::MarketSession`] body for a session record; `None` for
    /// every other kind.
    pub fn session_record(&self) -> Option<crate::session::SessionRecord> {
        use crate::session::SessionRecord;
        match self {
            Self::Status(s) => Some(SessionRecord::Status((**s).clone())),
            Self::Auction(a) => Some(SessionRecord::Auction((**a).clone())),
            Self::Reset(r) => Some(SessionRecord::Reset((**r).clone())),
            Self::Tick(_)
            | Self::Quote(_)
            | Self::Trade(_)
            | Self::Book(_)
            | Self::Bar(_)
            | Self::CorporateAction(_)
            | Self::News(_)
            | Self::Fundamental(_)
            | Self::Macro(_)
            | Self::AlternativeData(_)
            | Self::ReferenceData(_) => None,
        }
    }

    /// Publish directly onto a bus, outside handler dispatch.
    pub fn publish_to(
        &self,
        bus: &mut EventBus,
        context: &qip_core::Context,
        lineage: qip_core::Lineage,
    ) -> Result<()> {
        let at = self.occurred_at();
        match self {
            Self::Tick(t) => bus.publish(context, lineage, at, t.clone()).map(|_| ()),
            Self::Quote(q) => bus.publish(context, lineage, at, q.clone()).map(|_| ()),
            Self::Trade(t) => bus.publish(context, lineage, at, t.clone()).map(|_| ()),
            Self::Book(b) => bus.publish(context, lineage, at, (**b).clone()).map(|_| ()),
            Self::Status(_) | Self::Auction(_) | Self::Reset(_) => {
                let body = self.session_record().ok_or_else(|| {
                    qip_core::error::Error::invalid("a session record lost its kind")
                })?;
                bus.publish(context, lineage, at, body).map(|_| ())
            }
            Self::Bar(b) => bus.publish(context, lineage, at, (**b).clone()).map(|_| ()),
            Self::CorporateAction(a) => {
                bus.publish(context, lineage, at, (**a).clone()).map(|_| ())
            }
            Self::News(n) => bus.publish(context, lineage, at, (**n).clone()).map(|_| ()),
            Self::Fundamental(f) => bus.publish(context, lineage, at, (**f).clone()).map(|_| ()),
            Self::Macro(m) => bus.publish(context, lineage, at, (**m).clone()).map(|_| ()),
            Self::AlternativeData(a) => {
                bus.publish(context, lineage, at, (**a).clone()).map(|_| ())
            }
            Self::ReferenceData(r) => bus.publish(context, lineage, at, (**r).clone()).map(|_| ()),
        }
    }

    /// The topics a [`SensedRecord`] can arrive on, in declaration order.
    ///
    /// One list so a subscriber that must see every kind (the platform's bus
    /// bridge) and the decoder below cannot disagree about what a sensed
    /// record is. `a_sensed_record_round_trips_through_its_event_and_a_foreign_topic_is_refused`
    /// pins the two: every topic listed here must reach a decoder in
    /// `from_event`, never its refusal arm.
    pub const TOPICS: [Topic; 12] = [
        Topic::MarketTick,
        Topic::MarketQuote,
        Topic::MarketTrade,
        Topic::MarketOrderBook,
        Topic::MarketSession,
        Topic::MarketBar,
        Topic::MarketCorporateAction,
        Topic::NewsReceived,
        Topic::FundamentalUpdated,
        Topic::MacroUpdated,
        Topic::AlternativeDataReceived,
        Topic::ReferenceDataUpdated,
    ];

    /// Recover the record a bus event carries.
    ///
    /// The inverse of [`Self::publish_to`]. A topic that is not a sensed one,
    /// or a payload that is not that topic's body, is refused with the reason
    /// rather than skipped: a subscriber that silently dropped what it could
    /// not read would look exactly like a feed that had gone quiet.
    pub fn from_event(event: &qip_events::AnyEvent) -> Result<Self> {
        Ok(match event.topic {
            Topic::MarketTick => Self::Tick(event.decode::<Tick>()?.body),
            Topic::MarketQuote => Self::Quote(event.decode::<Quote>()?.body),
            Topic::MarketTrade => Self::Trade(event.decode::<Trade>()?.body),
            Topic::MarketOrderBook => Self::Book(Box::new(event.decode::<OrderBook>()?.body)),
            Topic::MarketSession => event
                .decode::<crate::session::SessionRecord>()?
                .body
                .into_sensed(),
            Topic::MarketBar => Self::Bar(Box::new(event.decode::<Bar>()?.body)),
            Topic::MarketCorporateAction => {
                Self::CorporateAction(Box::new(event.decode::<CorporateAction>()?.body))
            }
            Topic::NewsReceived => Self::News(Box::new(event.decode::<NewsItem>()?.body)),
            Topic::FundamentalUpdated => {
                Self::Fundamental(Box::new(event.decode::<FundamentalUpdate>()?.body))
            }
            Topic::MacroUpdated => Self::Macro(Box::new(event.decode::<MacroObservation>()?.body)),
            Topic::AlternativeDataReceived => {
                Self::AlternativeData(Box::new(event.decode::<AlternativeDataPoint>()?.body))
            }
            Topic::ReferenceDataUpdated => {
                Self::ReferenceData(Box::new(event.decode::<ReferenceDataUpdate>()?.body))
            }
            other => {
                return Err(qip_core::error::Error::schema(format!(
                    "topic {other} does not carry a sensed record; subscribe the bridge to \
                     SensedRecord::TOPICS only"
                )));
            }
        })
    }

    /// This record as an erased event under `lineage`, for a log that records
    /// what it was handed rather than publishing it.
    ///
    /// `recorded_at` is when the holder learned it; `occurred_at` is the
    /// record's own instant. The platform logs what it absorbed through this,
    /// so the event it writes is byte-for-byte the shape the bus carried.
    pub fn to_event(
        &self,
        event_id: qip_core::EventId,
        recorded_at: Timestamp,
        lineage: qip_core::Lineage,
    ) -> Result<qip_events::AnyEvent> {
        use qip_events::Envelope;
        let at = self.occurred_at();
        match self {
            Self::Tick(t) => Envelope::new(event_id, at, recorded_at, lineage, t.clone()).erase(),
            Self::Quote(q) => Envelope::new(event_id, at, recorded_at, lineage, q.clone()).erase(),
            Self::Trade(t) => Envelope::new(event_id, at, recorded_at, lineage, t.clone()).erase(),
            Self::Book(b) => {
                Envelope::new(event_id, at, recorded_at, lineage, (**b).clone()).erase()
            }
            Self::Status(_) | Self::Auction(_) | Self::Reset(_) => {
                let body = self.session_record().ok_or_else(|| {
                    qip_core::error::Error::invalid("a session record lost its kind")
                })?;
                Envelope::new(event_id, at, recorded_at, lineage, body).erase()
            }
            Self::Bar(b) => {
                Envelope::new(event_id, at, recorded_at, lineage, (**b).clone()).erase()
            }
            Self::CorporateAction(a) => {
                Envelope::new(event_id, at, recorded_at, lineage, (**a).clone()).erase()
            }
            Self::News(n) => {
                Envelope::new(event_id, at, recorded_at, lineage, (**n).clone()).erase()
            }
            Self::Fundamental(f) => {
                Envelope::new(event_id, at, recorded_at, lineage, (**f).clone()).erase()
            }
            Self::Macro(m) => {
                Envelope::new(event_id, at, recorded_at, lineage, (**m).clone()).erase()
            }
            Self::AlternativeData(a) => {
                Envelope::new(event_id, at, recorded_at, lineage, (**a).clone()).erase()
            }
            Self::ReferenceData(r) => {
                Envelope::new(event_id, at, recorded_at, lineage, (**r).clone()).erase()
            }
        }
    }
}

/// What an adapter is and what it may be trusted with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceDescriptor {
    /// Stable adapter name, recorded as the provenance source.
    pub name: String,
    /// Human-readable description of the upstream provider.
    pub provider: String,
    pub licensing: LicensingClass,
    /// Topics this adapter can produce.
    pub topics: Vec<Topic>,
    /// Expected delay between an event and the adapter reporting it.
    pub expected_latency: Duration,
    /// What a production deployment must supply, when the adapter is a stand-in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub production_requirement: Option<String>,
}

impl SourceDescriptor {
    /// Whether records from this source may drive a real capital decision.
    pub fn is_production_grade(&self) -> bool {
        self.licensing.allows_production_decisions()
    }
}

/// The common adapter contract.
pub trait DataAdapter: std::fmt::Debug {
    fn descriptor(&self) -> SourceDescriptor;

    /// Produce every record available up to and including `until`.
    ///
    /// Pull rather than push: the caller owns the clock, which is what lets the
    /// same adapter drive a live run, a backtest and a replay.
    fn poll(&mut self, until: Timestamp) -> Result<Vec<SensedRecord>>;

    /// Produce every record available up to and including `until`, paired
    /// with the instant the source released it when that is later than the
    /// record's own event time (R12-TICK-2073). A tape's `known_at` is such
    /// an instant: a bar whose close is in the past but whose publication is
    /// not due yet is not released and stays on the tape.
    ///
    /// Defaults to [`Self::poll`] with no release instant, keeping every
    /// adapter that states none admitted at its event time.
    fn poll_released(
        &mut self,
        until: Timestamp,
    ) -> Result<Vec<(SensedRecord, Option<Timestamp>)>> {
        Ok(self
            .poll(until)?
            .into_iter()
            .map(|record| (record, None))
            .collect())
    }

    /// Called once before the first poll.
    fn start(&mut self, _at: Timestamp) -> Result<()> {
        Ok(())
    }

    /// Called when ingestion stops, so the adapter can release resources.
    fn stop(&mut self) -> Result<()> {
        Ok(())
    }

    /// For a source that owns time, move to the next instant at which
    /// something becomes knowable and return it.
    ///
    /// `None` is the answer for every source that does not — a venue, a
    /// vendor, the synthetic exchange — and for a tape that is spent. A caller
    /// that gets `None` runs on its own clock; one that gets an instant runs
    /// the next cycle at it, which is what lets a recorded tape drive a
    /// platform through tape time rather than being swallowed in one poll.
    fn advance(&mut self) -> Option<Timestamp> {
        None
    }

    /// Whether this source owns time — whether [`Self::advance`] is the
    /// clock rather than a question with no answer.
    ///
    /// Distinct from `advance` returning `None`, which a spent tape also
    /// does: a loop has to tell "this source runs on the wall clock" from
    /// "this source ran out", because the first keeps cycling and the second
    /// stops, and a tape that fell back to the wall clock when it ran out
    /// would cycle forever on an empty feed while looking busy.
    fn owns_time(&self) -> bool {
        false
    }

    /// Where this adapter's bytes come from: produced or fetched by this
    /// process, or read back from a recording somebody made.
    ///
    /// A property of the adapter, because only the adapter knows whether it
    /// is a file. The descriptor cannot say — a replay given a connector's
    /// name carries that connector's descriptor — and until 2026-09-12 the
    /// deep brain inferred it from whether a standing admission was
    /// attached, which was a fact about the configuration and not about the
    /// bytes: nothing pinned the inference, a replay with no admission read
    /// as live, and a mutation to "always live" was caught by no test. The
    /// default is `Live` because every adapter that opens a socket or
    /// generates its own records is; the two that read a file override it.
    fn provenance(&self) -> StreamProvenance {
        StreamProvenance::Live
    }
}

/// Where a stream's bytes come from, as the adapter that holds them knows
/// it. See [`DataAdapter::provenance`].
///
/// Replayed bytes are never a vendor's: a file's header names a source, and
/// the licensing gate may admit that source, but the bytes are the file's
/// author's word, and a reference ledger that could not tell a replay from
/// a fetch would credit a hand-written file with a vendor's standing. The
/// research campaign resolves a `Replayed` stream to its own door for that
/// reason (ADR 0057).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamProvenance {
    /// This process produced or fetched the bytes itself.
    Live,
    /// The bytes were read back from a recording somebody made.
    Replayed,
}

/// Marker for adapters producing market data.
pub trait MarketDataAdapter: DataAdapter {
    /// Instruments this adapter covers.
    fn instruments(&self) -> Vec<qip_core::ObjectId>;
}

/// Marker for adapters producing textual intelligence.
pub trait NewsAdapter: DataAdapter {}

/// Marker for adapters producing company fundamentals.
pub trait FundamentalsAdapter: DataAdapter {}

/// Marker for adapters producing macroeconomic series.
pub trait MacroAdapter: DataAdapter {
    fn series(&self) -> Vec<String>;
}

/// Marker for adapters producing alternative data.
pub trait AlternativeDataAdapter: DataAdapter {
    fn datasets(&self) -> Vec<String>;
}

/// A quality failure, ready to publish.
pub fn quality_failure(
    record: &SensedRecord,
    source: &str,
    issues: Vec<String>,
    at: Timestamp,
) -> DataQualityFailure {
    DataQualityFailure {
        source: source.to_string(),
        intended_topic: record.topic().name().to_string(),
        subject_id: Some(record.subject()),
        issues,
        detected_at: at,
        rejected: true,
    }
}

/// Compile-time proof that every SENSE topic has a body type behind it.
pub fn sense_topics() -> Vec<Topic> {
    vec![
        Tick::TOPIC,
        Quote::TOPIC,
        Trade::TOPIC,
        OrderBook::TOPIC,
        Bar::TOPIC,
        CorporateAction::TOPIC,
        NewsItem::TOPIC,
        FundamentalUpdate::TOPIC,
        MacroObservation::TOPIC,
        AlternativeDataPoint::TOPIC,
        ReferenceDataUpdate::TOPIC,
        DataQualityFailure::TOPIC,
    ]
}

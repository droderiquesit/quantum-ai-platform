//! What the platform keeps instead of a document it ingested.
//!
//! Blueprint §7.2 divides an ingested document in two. Retained: the entities
//! it named, the facts it established, the causal edges its evidence supported,
//! and "a manifest pointing at the original, with a content hash". Discarded:
//! the article text itself. §56.4 states the same rule twice as a numbered
//! constraint — rule 34, "external history is referenced by manifest with a
//! content hash, never copied into permanent storage", and rule 36, "ingested
//! source text is not retained. Facts, entity links and a manifest with a hash
//! are."
//!
//! Until this type existed the platform had the first half of that discipline
//! for exactly one artefact — [`crate::catalogue::CatalogueManifest`] hashes
//! the instrument catalogue — and none of it for documents. A
//! [`crate::intelligence::NewsItem`] is an [`qip_events::EventBody`]: every
//! news item this platform ingested was copied verbatim into the hash-chained
//! event log, which is permanent by construction and sealed against edit. A
//! vendor's `Restricted` text — licensed, non-displayable, somebody else's
//! copyrighted expression — went in with it and could never come out.
//!
//! # Why the hash and not just the address
//!
//! An address alone makes the reference unfalsifiable. A vendor that edits a
//! filing in place, keeps its id and keeps its timestamp is indistinguishable
//! from one that never edited it — the failure
//! [`crate::intelligence::FundamentalUpdate::is_restatement`] exists to make
//! *stated* revisions visible, and which no stated field can catch when the
//! vendor says nothing. The hash is what turns "we saw this document" into a
//! claim a re-fetch can contradict. Without it a manifest asserts only that
//! something once lived at a URL.
//!
//! # What a manifest deliberately cannot do
//!
//! It does not fetch. `qip-financial` is a library and performs no I/O; a
//! manifest is a record, and re-reading the original is the caller's business
//! and the vendor's terms'. It also does not carry a byte offset: the extent
//! this platform references is always a whole document, because a partial
//! fetch of a filing is not a shorter filing, it is a different one — the same
//! argument the narrative adapter's per-document cap makes when it refuses an
//! oversized document rather than truncating it.

use qip_contracts::governance::Entitlement;
use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};

/// The source a manifest names when the text was generated in this process.
///
/// A distinct constant rather than the generator's own name, so that nothing
/// downstream can mistake a synthetic extent for one a vendor could be asked
/// to serve again. [`crate::quality::LicensingClass::Synthetic`] already keeps
/// these records out of production decisions; this keeps them out of the set
/// of things a re-fetch could check.
pub const GENERATED_SOURCE: &str = "generated";

/// "Never", as far as a manifest's wire form can say it: `Timestamp::MAX`
/// floored to the millisecond.
///
/// A timestamp is written to the log at millisecond precision, and
/// `Timestamp::MAX` is not a whole millisecond, so a generated manifest that
/// held it decoded to a value 775,807 ns earlier than the one that was
/// sealed: the record replayed from the log was not equal to the record that
/// wrote it. Found on 2026-12-04 by the round-trip assertion R12-DATA-8013
/// asks for. This instant encodes to the same bytes `Timestamp::MAX` did, so
/// no sealed record changes, and it reads back as itself.
const NEVER_STALE: Timestamp = Timestamp::from_millis(i64::MAX / 1_000_000);

/// A pointer to an original this platform read and did not keep.
///
/// Fields are private and every constructor takes the version-2 fields, so a
/// manifest cannot be assembled in this process with a hash that does not
/// belong to the bytes it claims to describe, nor without the descriptor
/// R12-DATA-8013 requires. Deserialization is the exception and is
/// deliberate: a manifest read back out of the event log is a record of what
/// was sealed, and re-deriving it would be inventing a fact rather than
/// replaying one.
///
/// **Version 1 is decode-only.** Until 2026-12-04 `of` and `from_hash` built
/// a version-1 record and `with_v2` was a second step a caller could leave
/// out; one caller that did would have sealed a manifest with no entitlement,
/// freshness bound, parser lineage or re-fetch instruction, reading
/// downstream like any other reference. A version-1 record now exists only
/// where one was sealed before the six fields did, and is read back as what
/// it is. Decoding checks the one thing that makes that reading safe: the
/// stated version and the presence of the six fields agree
/// ([`ManifestWire`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ManifestWire")]
pub struct SourceManifest {
    /// The feed that served the original, spelled as
    /// [`crate::quality::Provenance::source`] spells it, so a record and its
    /// manifest cannot name two different origins.
    source: String,
    /// Where the original stays addressable. Opaque to this type: only the
    /// feed that wrote it knows how to resolve it.
    locator: String,
    /// Length of the referenced extent, in bytes.
    bytes: u64,
    /// SHA-256 of exactly those bytes, lowercase hex.
    sha256: String,
    /// When those bytes were read — not when the document was published. A
    /// re-fetch that disagrees disagrees as of this instant.
    retrieved_at: Timestamp,
    /// Which shape this record was written in. A sealed version-1 record has
    /// no such field, so it is read back as 1 and, being 1, is written back
    /// without it: replaying a v1 manifest reproduces the bytes that were
    /// sealed, which a field added unconditionally would not.
    #[serde(default = "version_one", skip_serializing_if = "is_version_one")]
    schema_version: u8,
    /// The six fields version 2 adds. `None` is *not recorded* — what every
    /// sealed v1 record reads as — and is a different statement from a field
    /// that was recorded and empty, which [`ManifestV2::new`] refuses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    v2: Option<ManifestV2>,
}

const fn version_one() -> u8 {
    1
}

/// A manifest as the log holds it, before the version is checked against the
/// fields. Decode goes through this so a record that states version 2 and
/// carries no version-2 fields, or carries them under version 1 or under a
/// version this build does not know, is refused at the read instead of
/// restored as a reference whose descriptor nobody can account for.
#[derive(Deserialize)]
struct ManifestWire {
    source: String,
    locator: String,
    bytes: u64,
    sha256: String,
    retrieved_at: Timestamp,
    #[serde(default = "version_one")]
    schema_version: u8,
    #[serde(default)]
    v2: Option<ManifestV2>,
}

impl TryFrom<ManifestWire> for SourceManifest {
    type Error = Error;

    fn try_from(wire: ManifestWire) -> Result<Self> {
        match (wire.schema_version, wire.v2.is_some()) {
            (1, false) | (2, true) => {}
            (1, true) => {
                return Err(Error::invalid(format!(
                    "the manifest for {} states version 1 and carries the version-2 fields; a \
                     version-1 record was sealed before they existed, so this is not one",
                    wire.locator
                )));
            }
            (2, false) => {
                return Err(Error::invalid(format!(
                    "the manifest for {} states version 2 and carries none of the six \
                     version-2 fields; a record that claims the full descriptor must hold it",
                    wire.locator
                )));
            }
            (other, _) => {
                return Err(Error::invalid(format!(
                    "the manifest for {} states version {other}; this build reads versions 1 \
                     and 2",
                    wire.locator
                )));
            }
        }
        Ok(Self {
            source: wire.source,
            locator: wire.locator,
            bytes: wire.bytes,
            sha256: wire.sha256,
            retrieved_at: wire.retrieved_at,
            schema_version: wire.schema_version,
            v2: wire.v2,
        })
    }
}

/// Decode an optional field whose key must be present. `Option` alone lets
/// serde read a missing key as `None`, which is the wrong reading for the
/// etag and the cursor: `null` says the source has none, and a missing key
/// says the field was dropped from the record.
fn present<'de, D, T>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

const fn is_version_one(version: &u8) -> bool {
    *version == 1
}

/// How a re-fetch of the original is to be made, as a typed instruction
/// rather than a URL template a caller would have to interpret.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Refetch {
    /// Read the manifest's own locator again and compare hashes.
    Locator,
    /// Resume the feed from [`ManifestV2::cursor`]. Only constructible with a
    /// cursor present, because a resume with nowhere to resume from is a full
    /// re-read wearing a cheaper name.
    FromCursor,
    /// The original cannot be served again, and the record says why instead
    /// of leaving a later reader to assume it can.
    NotRefetchable { reason: String },
}

/// The fields ADR 0132 decision 3 adds in manifest version 2.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManifestV2 {
    /// The source's own version tag. Absent where the source has none; never
    /// derived from the hash, which would pass this platform's fact off as the
    /// source's.
    #[serde(deserialize_with = "present")]
    etag: Option<String>,
    /// What the licence says this platform may do with the bytes.
    entitlement: Entitlement,
    /// The opaque position the feed resumes from.
    #[serde(deserialize_with = "present")]
    cursor: Option<String>,
    /// The instant after which the bytes must not be served without a re-fetch.
    fresh_until: Timestamp,
    /// Name and version of the code that parsed the bytes.
    parser_name: String,
    parser_version: String,
    /// How to read the original again.
    refetch: Refetch,
}

impl ManifestV2 {
    /// The six fields for text this platform generated.
    ///
    /// Infallible for the reason [`SourceManifest::generated`] is: no argument
    /// reaches a refusal. Each field is stated as what it truly is for
    /// generated text and none is a stand-in: there is no vendor etag or feed
    /// cursor, so both are `None`; the licence is this platform's own for
    /// research use and does not lapse; the bytes are reproducible and so are
    /// never stale ([`NEVER_STALE`]); the parser is the generator named by
    /// the caller; and the re-fetch instruction says plainly that nothing can
    /// serve the original again, with the generator and seed as the way to
    /// reproduce it.
    fn generated(generator: &str) -> Self {
        Self {
            etag: None,
            entitlement: Entitlement::Granted {
                dataset: GENERATED_SOURCE.to_string(),
                usage: qip_contracts::governance::Usage::Research,
                expires_at: NEVER_STALE,
            },
            cursor: None,
            fresh_until: NEVER_STALE,
            parser_name: format!("{GENERATED_SOURCE}:{generator}"),
            parser_version: env!("CARGO_PKG_VERSION").to_string(),
            refetch: Refetch::NotRefetchable {
                reason: "generated text: no vendor serves it again; the generator and its seed \
                         reproduce it"
                    .to_string(),
            },
        }
    }

    /// Assemble the six fields, refusing each that would read as recorded and
    /// say nothing: a blank etag or cursor (absence is `None`), a parser with
    /// no name or version (lineage nobody can replay), a freshness bound that
    /// is not after `retrieved_at` (bytes born stale), a resume instruction
    /// with no cursor, a `NotRefetchable` with no reason, and an entitlement
    /// that grants nothing — a denial, or a grant naming no dataset. The last
    /// was missing until 2026-12-05: a manifest could record a refused
    /// licence as the licence the bytes were read under and still read as a
    /// full descriptor, and bytes read under a denial should not have been
    /// read at all.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        etag: Option<String>,
        entitlement: Entitlement,
        cursor: Option<String>,
        fresh_until: Timestamp,
        parser_name: impl Into<String>,
        parser_version: impl Into<String>,
        refetch: Refetch,
    ) -> Result<Self> {
        let parser_name = parser_name.into();
        let parser_version = parser_version.into();
        match &entitlement {
            Entitlement::Granted { dataset, .. } if !dataset.trim().is_empty() => {}
            Entitlement::Granted { .. } => {
                return Err(Error::invalid(
                    "the entitlement grants use of no dataset; name the dataset the licence \
                     covers, or the manifest records a right over nothing",
                ));
            }
            Entitlement::Denied {
                dataset, reason, ..
            } => {
                return Err(Error::invalid(format!(
                    "the entitlement for `{dataset}` is a denial ({reason}); a manifest records \
                     the licence bytes were read under, and bytes a licence denies are not \
                     ingested"
                )));
            }
        }
        if etag.as_deref().is_some_and(|e| e.trim().is_empty()) {
            return Err(Error::invalid(
                "a blank etag is a version tag nobody issued; pass None when the source has none",
            ));
        }
        if cursor.as_deref().is_some_and(|c| c.trim().is_empty()) {
            return Err(Error::invalid(
                "a blank cursor resumes from nowhere; pass None when the feed has no position",
            ));
        }
        if parser_name.trim().is_empty() || parser_version.trim().is_empty() {
            return Err(Error::invalid(
                "parser lineage needs both the parser's name and its version, or a replay cannot                  tell which code read these bytes",
            ));
        }
        match &refetch {
            Refetch::FromCursor if cursor.is_none() => {
                return Err(Error::invalid(
                    "a FromCursor re-fetch needs the cursor it resumes from; use Locator to read                      the whole original again",
                ));
            }
            Refetch::NotRefetchable { reason } if reason.trim().is_empty() => {
                return Err(Error::invalid(
                    "a NotRefetchable manifest must say why, so no one assumes it can be served                      again",
                ));
            }
            _ => {}
        }
        Ok(Self {
            etag,
            entitlement,
            cursor,
            fresh_until,
            parser_name,
            parser_version,
            refetch,
        })
    }

    /// The source's version tag, when it has one.
    pub fn etag(&self) -> Option<&str> {
        self.etag.as_deref()
    }

    /// The licence the bytes were read under.
    pub fn entitlement(&self) -> &Entitlement {
        &self.entitlement
    }

    /// The feed's resume position, when it has one.
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }

    /// The instant after which the bytes must be re-fetched before use.
    pub fn fresh_until(&self) -> Timestamp {
        self.fresh_until
    }

    /// The parser's name and version.
    pub fn parser(&self) -> (&str, &str) {
        (&self.parser_name, &self.parser_version)
    }

    /// How to read the original again.
    pub fn refetch(&self) -> &Refetch {
        &self.refetch
    }
}

impl SourceManifest {
    /// Describe `bytes` as read from `source` at `locator`.
    ///
    /// Refuses rather than defaults on all three inputs, because each empty
    /// value produces a manifest that reads as a reference and is not one: no
    /// source means nothing can be asked to serve it again, no locator means
    /// there is no original to point at, and no bytes means the hash is
    /// `e3b0c442...` — the SHA-256 of the empty input, which is the same for
    /// every document nobody read and would make "we hold a manifest for it"
    /// true of a document that never arrived.
    ///
    /// `v2` is an argument and not a later step, so no manifest built here
    /// lacks the six fields; and a freshness bound that is not after
    /// `retrieved_at` is refused, which needs both halves and so cannot live
    /// in [`ManifestV2::new`].
    pub fn of(
        source: impl Into<String>,
        locator: impl Into<String>,
        retrieved_at: Timestamp,
        bytes: &[u8],
        v2: ManifestV2,
    ) -> Result<Self> {
        let source = source.into();
        let locator = locator.into();
        if source.trim().is_empty() {
            return Err(Error::invalid(
                "a source manifest with no source names nothing that could serve the original \
                 again; give it the feed's provenance source",
            ));
        }
        if locator.trim().is_empty() {
            return Err(Error::invalid(format!(
                "the manifest for a document from {source} has no locator, so the original is not \
                 addressable and referencing it instead of copying it would lose it; state where \
                 the document stays retrievable"
            )));
        }
        if bytes.is_empty() {
            return Err(Error::invalid(format!(
                "the manifest for {locator} covers no bytes; the SHA-256 of nothing is the same \
                 for every document that never arrived, so an empty extent is refused rather \
                 than hashed"
            )));
        }
        Self::fresh_at(&v2, retrieved_at)?;
        Ok(Self {
            source,
            locator,
            bytes: bytes.len() as u64,
            sha256: qip_core::sha256_hex(bytes),
            retrieved_at,
            schema_version: 2,
            v2: Some(v2),
        })
    }

    /// Bytes that are stale at the instant they were read are not a fresh
    /// extent, and a manifest saying otherwise would let them be served.
    fn fresh_at(v2: &ManifestV2, retrieved_at: Timestamp) -> Result<()> {
        if v2.fresh_until <= retrieved_at {
            return Err(Error::invalid(
                "fresh_until must be after retrieved_at; bytes that are stale when read are not \
                 a fresh extent",
            ));
        }
        Ok(())
    }

    /// Describe an extent whose hash was already taken where its bytes were
    /// in hand, as a connector's fetch digest does. Refuses what [`Self::of`]
    /// refuses, and a hash that is not 64 lowercase hex digits or a zero
    /// length: the hash is taken on trust here, so the shape is the only
    /// thing left to check, and a malformed one would let a later re-fetch
    /// "match" nothing.
    pub fn from_hash(
        source: impl Into<String>,
        locator: impl Into<String>,
        retrieved_at: Timestamp,
        bytes: u64,
        sha256: impl Into<String>,
        v2: ManifestV2,
    ) -> Result<Self> {
        let (source, locator, sha256) = (source.into(), locator.into(), sha256.into());
        if source.trim().is_empty() || locator.trim().is_empty() {
            return Err(Error::invalid(
                "a manifest from a digest needs the source and an addressable locator",
            ));
        }
        if bytes == 0 {
            return Err(Error::invalid(
                "a manifest from a digest covers no bytes; the hash of nothing is the same for \
                 every extent that never arrived",
            ));
        }
        if sha256.len() != 64
            || !sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::invalid(
                "the content hash is not 64 lowercase hex digits; a manifest must hold a SHA-256",
            ));
        }
        Self::fresh_at(&v2, retrieved_at)?;
        Ok(Self {
            source,
            locator,
            bytes,
            sha256,
            retrieved_at,
            schema_version: 2,
            v2: Some(v2),
        })
    }

    /// The manifest for text this platform generated rather than fetched.
    ///
    /// The synthetic streams exist to exercise the pipeline end to end, and a
    /// generated story written into the event log is exactly as permanent as a
    /// vendor's. So generated text is referenced on the same terms, with the
    /// one real difference stated in the record instead of left for a reader
    /// to infer: the source is [`GENERATED_SOURCE`] and not a feed, because
    /// there is no vendor to ask for it again. What reproduces it is the
    /// generator and its seed, which is what the locator names.
    ///
    /// Infallible where [`SourceManifest::of`] refuses, and structurally so
    /// rather than by assertion: the source is a constant, the locator carries
    /// a constant prefix, and the hashed extent carries two separators, so
    /// none of the three empty inputs `of` refuses is reachable from any
    /// argument. That matters because the synthetic generator's `step` is
    /// infallible by design — a `Result` here would be unwrapped, or would
    /// make a generated story silently droppable, and both are worse than a
    /// constructor that cannot fail.
    pub fn generated(generator: &str, item_id: &str, at: Timestamp, text: &str) -> Self {
        let extent = format!("{generator}\n{item_id}\n{text}");
        Self {
            source: GENERATED_SOURCE.to_string(),
            locator: format!("{GENERATED_SOURCE}:{generator}#{item_id}"),
            bytes: extent.len() as u64,
            sha256: qip_core::sha256_hex(extent.as_bytes()),
            retrieved_at: at,
            schema_version: 2,
            v2: Some(ManifestV2::generated(generator)),
        }
    }

    /// Whether the record states every one of the nine fields of
    /// R12-DATA-8013 (source, locator, retrieval time, version/etag, content
    /// hash, entitlement, cursor, freshness, parser lineage and re-fetch
    /// instructions, with the source and locator standing for the URI or
    /// provider id). A version-1 record cannot: the six version-2 fields read
    /// as not recorded. A version-2 record can say a field is absent only by
    /// the typed `None` of the etag and cursor, which the source may genuinely
    /// lack; everything else is mandatory in [`ManifestV2::new`].
    pub fn records_the_full_descriptor(&self) -> bool {
        self.v2.is_some()
            && !self.source.trim().is_empty()
            && !self.locator.trim().is_empty()
            && self.sha256.len() == 64
    }

    /// 1 for a record written before the six fields existed, 2 after.
    pub fn schema_version(&self) -> u8 {
        self.schema_version
    }

    /// The six version-2 fields; `None` means *not recorded*, as every v1
    /// record reads, and never means empty.
    pub fn v2(&self) -> Option<&ManifestV2> {
        self.v2.as_ref()
    }

    /// The feed that served the original.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Where the original stays addressable.
    pub fn locator(&self) -> &str {
        &self.locator
    }

    /// Length of the referenced extent, in bytes.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// SHA-256 of the referenced extent, lowercase hex.
    pub fn sha256(&self) -> &str {
        &self.sha256
    }

    /// When the extent was read.
    pub fn retrieved_at(&self) -> Timestamp {
        self.retrieved_at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at() -> Timestamp {
        Timestamp::from_millis(1_700_000_000_000)
    }

    #[test]
    fn the_hash_is_of_the_bytes_that_were_read() {
        let manifest =
            SourceManifest::of("wire", "https://vendor/doc/1", at(), b"abc", v2_fields())
                .expect("three bytes from a named feed is a manifest");
        assert_eq!(
            manifest.sha256(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            "FIPS 180-4's own \"abc\" vector; a hash of anything else is a hash of the wrong bytes"
        );
        assert_eq!(manifest.bytes(), 3);
        assert_ne!(
            manifest.sha256(),
            qip_core::sha256_hex(b"abd"),
            "a document edited in place must not hash to what the manifest recorded, or the \
             manifest would make an edit unfalsifiable"
        );
    }

    /// An empty extent is refused rather than hashed.
    ///
    /// The SHA-256 of nothing is `e3b0c442…` for every input, so a manifest
    /// over zero bytes is the same manifest for a document that arrived and
    /// one that never did — and it reads downstream as a reference either way.
    /// This is the arm most likely to be "fixed" by someone who meets a feed
    /// that serves empty documents; it must stay a refusal.
    #[test]
    fn a_manifest_over_no_bytes_is_refused_because_the_hash_of_nothing_says_nothing() {
        let error = SourceManifest::of("wire", "http://vendor/doc/1", at(), b"", v2_fields())
            .expect_err("a manifest was built over an empty extent");
        assert_eq!(error.code(), "invalid", "got {error:?}");
        assert!(
            error.message().contains("never arrived"),
            "the refusal must say what an empty hash would claim: {error}"
        );
    }

    /// A manifest with no locator is a reference to nothing.
    ///
    /// Discarding the text is only safe because the original stays
    /// addressable. A manifest that hashes bytes and names nowhere to find
    /// them again is not a reference; it is a deletion with a receipt.
    #[test]
    fn a_manifest_with_no_locator_is_refused_because_referencing_would_then_be_deleting() {
        let error = SourceManifest::of("wire", "   ", at(), b"abc", v2_fields())
            .expect_err("a manifest was built with a blank locator");
        assert_eq!(error.code(), "invalid", "got {error:?}");
        assert!(
            error.message().contains("addressable"),
            "the refusal must name what is missing: {error}"
        );

        let no_source = SourceManifest::of(" ", "http://vendor/doc/1", at(), b"abc", v2_fields())
            .expect_err("a manifest was built with a blank source");
        assert_eq!(no_source.code(), "invalid", "got {no_source:?}");
    }

    /// Generated text is referenced on the same terms, and says so.
    ///
    /// The synthetic streams write `NewsItem`s into the same event log, so a
    /// generated story is as permanent as a vendor's. What must differ is the
    /// claim: `GENERATED_SOURCE` and not a feed name, because nothing can be
    /// asked to serve it again, and a re-fetch check against it would be
    /// checking a fetch that cannot happen.
    #[test]
    fn a_generated_manifest_names_the_generator_and_never_a_feed_that_could_be_re_fetched() {
        let manifest = SourceManifest::generated("synthetic-news", "routine-1", at(), "text");
        assert_eq!(manifest.source(), GENERATED_SOURCE);
        assert_ne!(
            manifest.source(),
            "synthetic-news",
            "the generator's name belongs in the locator; putting it in `source` would make a \
             generated extent look like a vendor's"
        );
        assert_eq!(manifest.locator(), "generated:synthetic-news#routine-1");
        assert!(
            manifest.bytes() > 0 && manifest.sha256().len() == 64,
            "the three empty cases `of` refuses must be unreachable here, whatever the arguments"
        );

        // The arm that keeps it infallible: even with everything blank the
        // separators make the extent non-empty and the constant makes the
        // locator non-empty, so there is no argument for which this
        // constructor would need to refuse.
        let degenerate = SourceManifest::generated("", "", at(), "");
        assert_eq!(degenerate.bytes(), 2, "two separators and nothing else");
        assert_eq!(degenerate.source(), GENERATED_SOURCE);
    }

    fn v2_fields() -> ManifestV2 {
        ManifestV2::new(
            Some("W/\"v7\"".to_string()),
            Entitlement::Granted {
                dataset: "wire".to_string(),
                usage: qip_contracts::governance::Usage::Research,
                expires_at: Timestamp::from_millis(1_800_000_000_000),
            },
            Some("page-42".to_string()),
            Timestamp::from_millis(1_700_000_060_000),
            "wire-parser",
            "3.1.0",
            Refetch::FromCursor,
        )
        .expect("six well-formed fields are a version-2 record")
    }

    fn v2_manifest() -> SourceManifest {
        SourceManifest::of("wire", "https://vendor/doc/1", at(), b"abc", v2_fields())
            .expect("a manifest with fresh bytes and the six fields")
    }

    /// The bytes a version-1 writer sealed for the same extent: the five
    /// original fields and neither later key. Cut from the version-2
    /// encoding rather than typed out, so the timestamp's wire form is the
    /// codec's own; the two later keys are the last two the struct writes.
    fn sealed_v1() -> String {
        let v2 = serde_json::to_string(&v2_manifest()).expect("serializes");
        let cut = v2
            .find(",\"schema_version\"")
            .expect("premise: a v2 record writes its version after the five original fields");
        format!("{}}}", &v2[..cut])
    }

    /// A round trip that drops any of the six fields must fail here.
    ///
    /// Each field is compared individually after the trip, so a serde
    /// attribute that skips one (the way `skip_serializing_if` skips the
    /// whole block on v1) reads as a named field gone and not as a vague
    /// inequality.
    #[test]
    fn a_version_two_manifest_round_trips_with_every_one_of_its_six_fields() {
        let manifest = v2_manifest();
        assert_eq!(manifest.schema_version(), 2, "premise: this is a v2 record");
        let json = serde_json::to_string(&manifest).expect("a manifest serializes");
        let back: SourceManifest = serde_json::from_str(&json).expect("and reads back");
        let (before, after) = (
            manifest.v2().expect("premise: v2 fields present"),
            back.v2().expect("the v2 block survived the trip"),
        );
        assert_eq!(after.etag(), before.etag(), "etag dropped");
        assert_eq!(
            after.entitlement(),
            before.entitlement(),
            "entitlement dropped"
        );
        assert_eq!(after.cursor(), before.cursor(), "cursor dropped");
        assert_eq!(
            after.fresh_until(),
            before.fresh_until(),
            "fresh_until dropped"
        );
        assert_eq!(
            after.parser(),
            ("wire-parser", "3.1.0"),
            "parser lineage dropped"
        );
        assert_eq!(after.refetch(), &Refetch::FromCursor, "refetch dropped");
        assert_eq!(back, manifest);
    }

    /// A manifest sealed before version 2 existed stays readable and says
    /// *not recorded* — and writes back as the bytes that were sealed.
    #[test]
    fn a_sealed_version_one_manifest_still_decodes_reads_the_six_as_not_recorded_and_re_encodes_identically()
     {
        let sealed = sealed_v1();
        assert!(
            !sealed.contains("schema_version") && !sealed.contains("v2"),
            "premise: a v1 record carries neither new key, as one sealed before them would: {sealed}"
        );
        let decoded: SourceManifest = serde_json::from_str(&sealed).expect("v1 stays readable");
        assert_eq!(decoded.schema_version(), 1);
        assert!(
            decoded.v2().is_none(),
            "not recorded is None, never an empty field set"
        );
        assert_eq!(
            serde_json::to_string(&decoded).expect("re-encodes"),
            sealed,
            "replaying a sealed record must not change its bytes"
        );
    }

    #[test]
    fn a_version_two_field_that_would_read_as_recorded_and_say_nothing_is_refused() {
        let granted = || Entitlement::Granted {
            dataset: "wire".to_string(),
            usage: qip_contracts::governance::Usage::Research,
            expires_at: Timestamp::from_millis(1_800_000_000_000),
        };
        let fresh = Timestamp::from_millis(1_700_000_060_000);
        let new = |etag: Option<&str>, cursor: Option<&str>, name: &str, version: &str, refetch| {
            ManifestV2::new(
                etag.map(str::to_string),
                granted(),
                cursor.map(str::to_string),
                fresh,
                name,
                version,
                refetch,
            )
        };
        assert!(
            new(Some(" "), None, "p", "1", Refetch::Locator).is_err(),
            "blank etag"
        );
        assert!(
            new(None, Some(""), "p", "1", Refetch::Locator).is_err(),
            "blank cursor"
        );
        assert!(
            new(None, None, "", "1", Refetch::Locator).is_err(),
            "no parser name"
        );
        assert!(
            new(None, None, "p", " ", Refetch::Locator).is_err(),
            "no parser version"
        );
        assert!(
            new(None, None, "p", "1", Refetch::FromCursor).is_err(),
            "resume with no cursor"
        );
        assert!(
            new(
                None,
                None,
                "p",
                "1",
                Refetch::NotRefetchable { reason: " ".into() }
            )
            .is_err(),
            "unexplained NotRefetchable"
        );
        assert!(
            new(None, None, "p", "1", Refetch::Locator).is_ok(),
            "premise: the same call with honest inputs is admitted, so the refusals above are about the inputs"
        );
        // An entitlement that grants nothing: a denial, and a grant over no
        // dataset. Mutation: delete the entitlement match in `new`.
        let with_entitlement = |entitlement| {
            ManifestV2::new(None, entitlement, None, fresh, "p", "1", Refetch::Locator)
        };
        let denied = with_entitlement(Entitlement::Denied {
            dataset: "wire".to_string(),
            usage: qip_contracts::governance::Usage::Research,
            reason: "the licence lapsed".to_string(),
        })
        .expect_err("a denial was recorded as the licence the bytes were read under");
        assert!(denied.message().contains("denial"), "{denied}");
        let nameless = with_entitlement(Entitlement::Granted {
            dataset: "  ".to_string(),
            usage: qip_contracts::governance::Usage::Research,
            expires_at: Timestamp::from_millis(1_800_000_000_000),
        })
        .expect_err("a grant over no dataset was recorded");
        assert!(nameless.message().contains("no dataset"), "{nameless}");

        let stale = ManifestV2::new(None, granted(), None, at(), "p", "1", Refetch::Locator)
            .expect("fields alone are well-formed");
        let error = SourceManifest::of("wire", "https://vendor/doc/1", at(), b"abc", stale)
            .expect_err("bytes fresh only until the instant they were read are stale");
        assert_eq!(error.code(), "invalid", "got {error:?}");
    }

    /// R12-DATA-8013: generated text carries a version-2 manifest, so no
    /// ingested-source path writes a bare version-1 record. Mutation: set
    /// `v2: None` and `schema_version: 1` in `generated` — both assertions
    /// fail.
    #[test]
    fn a_generated_manifest_is_version_two_and_records_the_full_descriptor() {
        let manifest = SourceManifest::generated("synthetic-news", "routine-1", at(), "text");
        assert_eq!(manifest.schema_version(), 2);
        assert!(manifest.records_the_full_descriptor());
        let v2 = manifest.v2().expect("version two");
        assert!(matches!(v2.refetch(), Refetch::NotRefetchable { reason } if !reason.is_empty()));
        assert_eq!(v2.parser().0, "generated:synthetic-news");
        assert!(v2.fresh_until() > manifest.retrieved_at());
        // The licence a generated manifest states is this platform's own
        // research grant over the generated source, and it does not lapse
        // before the bytes do. Mutation: make it a denial, or blank the
        // dataset, in `ManifestV2::generated`.
        let Entitlement::Granted {
            dataset,
            usage,
            expires_at,
        } = v2.entitlement()
        else {
            panic!(
                "a generated manifest records a denial: {:?}",
                v2.entitlement()
            );
        };
        assert_eq!(dataset, GENERATED_SOURCE);
        assert_eq!(*usage, qip_contracts::governance::Usage::Research);
        assert_eq!(*expires_at, v2.fresh_until());
    }

    /// A sealed version-1 manifest does not record the full descriptor.
    #[test]
    fn a_version_one_manifest_does_not_record_the_full_descriptor() {
        let manifest: SourceManifest =
            serde_json::from_str(&sealed_v1()).expect("a sealed v1 record decodes");
        assert_eq!(manifest.schema_version(), 1, "premise: this is a v1 record");
        assert!(!manifest.records_the_full_descriptor());
    }

    /// A manifest from a connector's digest keeps the hash and refuses a
    /// malformed one. Mutation: delete the 64-digit check in `from_hash` —
    /// the second assertion fails.
    #[test]
    fn a_manifest_from_a_digest_keeps_the_hash_and_refuses_a_malformed_one() {
        let hash = qip_core::sha256_hex(b"abc");
        let manifest =
            SourceManifest::from_hash("wire", "/doc/1", at(), 3, hash.clone(), v2_fields())
                .expect("well formed");
        assert_eq!(manifest.sha256(), hash);
        assert_eq!(manifest.bytes(), 3);
        assert!(SourceManifest::from_hash("wire", "/doc/1", at(), 3, "XYZ", v2_fields()).is_err());
        // The right length and not hex: uppercase digits, and a letter past
        // `f`. The length check alone admitted both.
        for malformed in [hash.to_uppercase(), format!("g{}", &hash[1..])] {
            assert_eq!(malformed.len(), 64, "premise: only the digits are wrong");
            assert!(
                SourceManifest::from_hash(
                    "wire",
                    "/doc/1",
                    at(),
                    3,
                    malformed.clone(),
                    v2_fields()
                )
                .is_err(),
                "{malformed} was taken for a SHA-256"
            );
        }
        assert!(SourceManifest::from_hash("wire", "/doc/1", at(), 0, hash, v2_fields()).is_err());
    }

    /// R12-DATA-8013's check, construction half: no constructor yields a
    /// manifest without the nine fields. `of` and `from_hash` built a
    /// version-1 record until 2026-12-04, and attaching the six later fields
    /// was a second call a caller could leave out. Both now take them, so the
    /// absence is unrepresentable; what remains reachable is a field present
    /// and saying nothing, and each such input is refused.
    ///
    /// Mutations: write `schema_version: 1, v2: None` in `of`, or in
    /// `from_hash`, and the descriptor assertion fails; delete `fresh_at`
    /// from either and the stale case is admitted.
    #[test]
    fn every_constructor_yields_the_nine_fields_and_refuses_each_one_given_empty() {
        let hash = qip_core::sha256_hex(b"abc");
        let built = [
            SourceManifest::of("wire", "https://vendor/doc/1", at(), b"abc", v2_fields())
                .expect("premise: honest inputs are admitted by `of`"),
            SourceManifest::from_hash("wire", "/doc/1", at(), 3, hash.clone(), v2_fields())
                .expect("premise: honest inputs are admitted by `from_hash`"),
            SourceManifest::generated("synthetic-news", "routine-1", at(), "text"),
        ];
        for manifest in &built {
            assert_eq!(manifest.schema_version(), 2, "{manifest:?}");
            assert!(manifest.records_the_full_descriptor(), "{manifest:?}");
            let v2 = manifest.v2().expect("the six fields are there");
            // URI/provider id, retrieval time, content hash.
            assert!(!manifest.source().is_empty() && !manifest.locator().is_empty());
            assert_eq!(manifest.retrieved_at(), at());
            assert_eq!(manifest.sha256().len(), 64);
            // Freshness, parser lineage, re-fetch; entitlement, etag and
            // cursor are typed and cannot be left out of a `ManifestV2`.
            assert!(v2.fresh_until() > manifest.retrieved_at());
            assert!(!v2.parser().0.is_empty() && !v2.parser().1.is_empty());
            assert!(
                !matches!(v2.refetch(), Refetch::NotRefetchable { reason } if reason.is_empty())
            );
            // And the record the log would hold reads back as this one.
            let sealed = serde_json::to_string(manifest).expect("serializes");
            let back: SourceManifest = serde_json::from_str(&sealed).expect("reads back");
            assert_eq!(&back, manifest, "a round trip changed a field: {sealed}");
        }

        // The cases a field can be handed in empty, one per constructor.
        let stale = || {
            ManifestV2::new(
                None,
                Entitlement::Granted {
                    dataset: "wire".to_string(),
                    usage: qip_contracts::governance::Usage::Research,
                    expires_at: Timestamp::from_millis(1_800_000_000_000),
                },
                None,
                at(),
                "p",
                "1",
                Refetch::Locator,
            )
            .expect("the fields alone are well formed")
        };
        let refused: [(&str, Result<SourceManifest>); 9] = [
            (
                "of: no source",
                SourceManifest::of("", "/doc/1", at(), b"abc", v2_fields()),
            ),
            (
                "of: no locator",
                SourceManifest::of("wire", "", at(), b"abc", v2_fields()),
            ),
            (
                "of: no bytes to hash",
                SourceManifest::of("wire", "/doc/1", at(), b"", v2_fields()),
            ),
            (
                "of: not fresh when read",
                SourceManifest::of("wire", "/doc/1", at(), b"abc", stale()),
            ),
            (
                "from_hash: no source",
                SourceManifest::from_hash("", "/doc/1", at(), 3, hash.clone(), v2_fields()),
            ),
            (
                "from_hash: no locator",
                SourceManifest::from_hash("wire", " ", at(), 3, hash.clone(), v2_fields()),
            ),
            (
                "from_hash: no bytes",
                SourceManifest::from_hash("wire", "/doc/1", at(), 0, hash.clone(), v2_fields()),
            ),
            (
                "from_hash: no hash",
                SourceManifest::from_hash("wire", "/doc/1", at(), 3, "", v2_fields()),
            ),
            (
                "from_hash: not fresh when read",
                SourceManifest::from_hash("wire", "/doc/1", at(), 3, hash, stale()),
            ),
        ];
        for (case, result) in refused {
            let error = result.expect_err(case);
            assert_eq!(error.code(), "invalid", "{case}: {error:?}");
        }
    }

    /// R12-DATA-8013's check, type half: a version-2 record with any one of
    /// its keys gone is refused on decode, naming the key. `Option` fields
    /// are the trap: serde reads a missing `etag` or `cursor` as `None`, so a
    /// field dropped from the type would decode as "the source has none".
    ///
    /// Mutations: remove `deserialize_with = "present"` from `etag` or
    /// `cursor` and that key's case decodes; add `#[serde(default)]` to
    /// `refetch` and its case decodes.
    #[test]
    fn a_version_two_manifest_missing_any_one_of_its_fields_is_refused_on_decode() {
        let intact = serde_json::to_value(v2_manifest()).expect("serializes");
        serde_json::from_value::<SourceManifest>(intact.clone())
            .expect("premise: the intact record decodes");
        let top = intact.as_object().expect("an object");
        let inner = top["v2"]
            .as_object()
            .expect("premise: the v2 block is an object");
        assert_eq!(
            top.len(),
            7,
            "premise: five original fields, the version, v2"
        );
        assert_eq!(
            inner.len(),
            7,
            "premise: six fields, the parser being two keys"
        );

        for key in ["source", "locator", "bytes", "sha256", "retrieved_at"] {
            let mut missing = top.clone();
            assert!(missing.remove(key).is_some(), "premise: `{key}` was there");
            let refusal =
                serde_json::from_value::<SourceManifest>(serde_json::Value::Object(missing))
                    .expect_err(&format!("decoded without `{key}`"));
            assert!(
                refusal.to_string().contains(&format!("`{key}`")),
                "the refusal for `{key}` names something else: {refusal}"
            );
        }
        for key in inner.keys() {
            let mut block = inner.clone();
            block.remove(key);
            let mut missing = top.clone();
            missing.insert("v2".to_string(), serde_json::Value::Object(block));
            let refusal =
                serde_json::from_value::<SourceManifest>(serde_json::Value::Object(missing))
                    .expect_err(&format!("decoded without v2 `{key}`"));
            assert!(
                refusal.to_string().contains(&format!("`{key}`")),
                "the refusal for v2 `{key}` names something else: {refusal}"
            );
        }
    }

    /// Version 1 is decode-only, and a record cannot claim a version its
    /// fields do not bear out: version 2 with no six fields would read as a
    /// full descriptor holding none, and the six fields under version 1 or
    /// with the version key gone are not something any writer sealed.
    ///
    /// Mutation: admit `(2, false)` in `TryFrom<ManifestWire>` and the first
    /// case decodes.
    #[test]
    fn a_manifest_whose_stated_version_and_fields_disagree_is_refused_on_decode() {
        let intact = serde_json::to_value(v2_manifest()).expect("serializes");
        let top = intact.as_object().expect("an object");
        serde_json::from_str::<SourceManifest>(&sealed_v1())
            .expect("premise: version 1 with no later field decodes");

        let mut bare_two = top.clone();
        bare_two.remove("v2");
        let mut unversioned = top.clone();
        unversioned.remove("schema_version");
        let mut relabelled = top.clone();
        relabelled.insert("schema_version".to_string(), serde_json::json!(1));
        let mut unknown = top.clone();
        unknown.insert("schema_version".to_string(), serde_json::json!(3));
        for (case, record, names) in [
            ("version 2, no six fields", bare_two, "version 2"),
            ("six fields, no version key", unversioned, "version 1"),
            ("six fields under version 1", relabelled, "version 1"),
            ("a version this build does not read", unknown, "version 3"),
        ] {
            let refusal =
                serde_json::from_value::<SourceManifest>(serde_json::Value::Object(record))
                    .expect_err(case);
            assert!(
                refusal.to_string().contains(names),
                "{case}: the refusal does not name the version: {refusal}"
            );
        }
    }
}

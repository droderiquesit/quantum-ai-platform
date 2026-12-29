//! Multilingual extraction with translation provenance (R13-WORLD-11017).
//!
//! A translation silently treated as the original loses nuance and hides
//! translation error. The fabric detects language and script, records a
//! translation as a derived representation with its engine and version, keeps
//! the original language in the evidence, and resolves entities across
//! languages, scripts and aliases.

use qip_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Writing systems the detector recognises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Script {
    Latin,
    Han,
    Hiragana,
    Katakana,
    Hangul,
    Cyrillic,
    Arabic,
    Devanagari,
    Greek,
    Hebrew,
    Thai,
    Other,
}

impl Script {
    pub fn label(self) -> &'static str {
        match self {
            Self::Latin => "Latin",
            Self::Han => "Han",
            Self::Hiragana => "Hiragana",
            Self::Katakana => "Katakana",
            Self::Hangul => "Hangul",
            Self::Cyrillic => "Cyrillic",
            Self::Arabic => "Arabic",
            Self::Devanagari => "Devanagari",
            Self::Greek => "Greek",
            Self::Hebrew => "Hebrew",
            Self::Thai => "Thai",
            Self::Other => "Other",
        }
    }
}

fn script_of(c: char) -> Option<Script> {
    match c {
        'a'..='z' | 'A'..='Z' | '\u{00C0}'..='\u{024F}' => Some(Script::Latin),
        '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' => Some(Script::Han),
        '\u{3040}'..='\u{309F}' => Some(Script::Hiragana),
        '\u{30A0}'..='\u{30FF}' => Some(Script::Katakana),
        '\u{AC00}'..='\u{D7AF}' => Some(Script::Hangul),
        '\u{0400}'..='\u{04FF}' => Some(Script::Cyrillic),
        '\u{0600}'..='\u{06FF}' => Some(Script::Arabic),
        '\u{0900}'..='\u{097F}' => Some(Script::Devanagari),
        '\u{0370}'..='\u{03FF}' => Some(Script::Greek),
        '\u{0590}'..='\u{05FF}' => Some(Script::Hebrew),
        '\u{0E00}'..='\u{0E7F}' => Some(Script::Thai),
        _ => None,
    }
}

/// Detect the dominant script of a text.
pub fn detect_script(text: &str) -> Result<Script> {
    let mut counts: BTreeMap<Script, usize> = BTreeMap::new();
    for c in text.chars() {
        if let Some(script) = script_of(c) {
            *counts.entry(script).or_default() += 1;
        }
    }
    let Some((script, _)) = counts
        .into_iter()
        .max_by_key(|(script, count)| (*count, std::cmp::Reverse(*script as u8)))
    else {
        return Err(Error::invalid(
            "no script could be detected from the supplied text",
        ));
    };
    Ok(script)
}

fn stopwords(code: &str) -> &'static [&'static str] {
    match code {
        "en" => &[
            "the", "and", "with", "for", "from", "that", "this", "was", "were", "has", "have",
            "its", "annual", "company", "reported", "revenue",
        ],
        "fr" => &[
            "la",
            "le",
            "les",
            "des",
            "une",
            "du",
            "est",
            "avec",
            "pour",
            "dans",
            "ses",
            "sur",
            "aux",
            "et",
            "annuels",
            "resultats",
            "résultats",
            "société",
            "chiffre",
        ],
        "es" => &[
            "la",
            "el",
            "los",
            "las",
            "de",
            "del",
            "una",
            "un",
            "con",
            "para",
            "por",
            "que",
            "sus",
            "resultados",
            "anuales",
            "empresa",
        ],
        "de" => &[
            "der",
            "die",
            "das",
            "und",
            "mit",
            "für",
            "von",
            "den",
            "dem",
            "des",
            "im",
            "ist",
            "hat",
            "unternehmen",
            "ergebnisse",
        ],
        "pt" => &[
            "a",
            "o",
            "os",
            "as",
            "de",
            "do",
            "da",
            "com",
            "para",
            "por",
            "que",
            "sua",
            "seus",
            "resultados",
            "empresa",
        ],
        "it" => &[
            "il",
            "lo",
            "la",
            "gli",
            "le",
            "di",
            "del",
            "della",
            "con",
            "per",
            "che",
            "una",
            "un",
            "società",
            "risultati",
        ],
        "nl" => &[
            "de",
            "het",
            "een",
            "van",
            "en",
            "met",
            "voor",
            "op",
            "dat",
            "bedrijf",
            "resultaten",
        ],
        _ => &[],
    }
}

/// The detected language and script of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageDetection {
    pub language_code: String,
    pub language_name: String,
    pub script: Script,
    pub matched_terms: usize,
}

fn language_name(code: &str) -> &'static str {
    match code {
        "en" => "English",
        "fr" => "French",
        "es" => "Spanish",
        "de" => "German",
        "pt" => "Portuguese",
        "it" => "Italian",
        "nl" => "Dutch",
        "zh" => "Mandarin Chinese",
        "ja" => "Japanese",
        "ko" => "Korean",
        "ru" => "Russian",
        "ar" => "Arabic",
        "hi" => "Hindi",
        "el" => "Greek",
        "he" => "Hebrew",
        "th" => "Thai",
        _ => "Unknown",
    }
}

/// Detect language and script. Scripts with a single dominant language in the
/// declared set resolve directly; Latin-script text is scored on function
/// words, and zero matches is a refusal rather than a guess.
pub fn detect_language(text: &str) -> Result<LanguageDetection> {
    if text.trim().is_empty() {
        return Err(Error::invalid("cannot detect the language of empty text"));
    }
    let script = detect_script(text)?;
    let direct = match script {
        Script::Han => {
            if text.chars().any(|c| script_of(c) == Some(Script::Hiragana))
                || text.chars().any(|c| script_of(c) == Some(Script::Katakana))
            {
                Some("ja")
            } else {
                Some("zh")
            }
        }
        Script::Hangul => Some("ko"),
        Script::Cyrillic => Some("ru"),
        Script::Arabic => Some("ar"),
        Script::Devanagari => Some("hi"),
        Script::Greek => Some("el"),
        Script::Hebrew => Some("he"),
        Script::Thai => Some("th"),
        _ => None,
    };
    if let Some(code) = direct {
        return Ok(LanguageDetection {
            language_code: code.to_string(),
            language_name: language_name(code).to_string(),
            script,
            matched_terms: 1,
        });
    }
    if script != Script::Latin {
        return Err(Error::invalid(format!(
            "no language table for script {}",
            script.label()
        )));
    }
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect();
    let mut best: Option<(&'static str, usize)> = None;
    for code in ["en", "fr", "es", "de", "pt", "it", "nl"] {
        let matched = words
            .iter()
            .filter(|word| stopwords(code).iter().any(|stop| stop == word))
            .count();
        if matched > 0 && best.is_none_or(|(_, top)| matched > top) {
            best = Some((code, matched));
        }
    }
    let Some((code, matched_terms)) = best else {
        return Err(Error::invalid(
            "language could not be detected from the text's function words",
        ));
    };
    Ok(LanguageDetection {
        language_code: code.to_string(),
        language_name: language_name(code).to_string(),
        script,
        matched_terms,
    })
}

/// Provenance of a translation: a derived representation, never the
/// original. Engine and version are required and `derived` is always true.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationProvenance {
    pub engine: String,
    pub version: String,
    pub derived: bool,
}

impl TranslationProvenance {
    pub fn new(engine: &str, version: &str) -> Result<Self> {
        if engine.trim().is_empty() || version.trim().is_empty() {
            return Err(Error::invalid(
                "a translation record needs its engine and version",
            ));
        }
        Ok(Self {
            engine: engine.to_string(),
            version: version.to_string(),
            derived: true,
        })
    }

    pub fn is_valid(&self) -> bool {
        self.derived && !self.engine.trim().is_empty() && !self.version.trim().is_empty()
    }
}

/// Evidence carrying the original language and, when translated, the
/// translation provenance. No translation is silently treated as the original.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimEvidence {
    pub claim_id: String,
    pub text: String,
    pub original_language: String,
    pub original_script: Script,
    pub representation_language: String,
    pub translation: Option<TranslationProvenance>,
}

/// Evidence from an untranslated original-language claim.
pub fn evidence_from_original(
    claim_id: &str,
    text: &str,
    detection: &LanguageDetection,
) -> Result<ClaimEvidence> {
    if claim_id.trim().is_empty() || text.trim().is_empty() {
        return Err(Error::invalid("evidence needs a claim id and text"));
    }
    Ok(ClaimEvidence {
        claim_id: claim_id.to_string(),
        text: text.to_string(),
        original_language: detection.language_code.clone(),
        original_script: detection.script,
        representation_language: detection.language_code.clone(),
        translation: None,
    })
}

/// Evidence from a translated representation. The original language and
/// script stay on the record and the translation is marked derived.
pub fn evidence_from_translation(
    claim_id: &str,
    translated_text: &str,
    original: &LanguageDetection,
    target_language: &str,
    translation: TranslationProvenance,
) -> Result<ClaimEvidence> {
    if claim_id.trim().is_empty() || translated_text.trim().is_empty() {
        return Err(Error::invalid("evidence needs a claim id and text"));
    }
    if target_language.trim().is_empty() {
        return Err(Error::invalid("a translation needs a target language"));
    }
    if !translation.is_valid() {
        return Err(Error::invalid(
            "a translation record must name its engine and version and be derived",
        ));
    }
    Ok(ClaimEvidence {
        claim_id: claim_id.to_string(),
        text: translated_text.to_string(),
        original_language: original.language_code.clone(),
        original_script: original.script,
        representation_language: target_language.to_string(),
        translation: Some(translation),
    })
}

/// A world-model entity with its aliases in several languages and scripts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entity {
    pub id: String,
    pub canonical_name: String,
    pub aliases: BTreeSet<String>,
    pub languages: BTreeSet<String>,
}

impl Entity {
    pub fn new(id: &str, canonical_name: &str) -> Result<Self> {
        if id.trim().is_empty() || canonical_name.trim().is_empty() {
            return Err(Error::invalid("an entity needs an id and canonical name"));
        }
        let mut aliases = BTreeSet::new();
        aliases.insert(canonical_name.to_string());
        Ok(Self {
            id: id.to_string(),
            canonical_name: canonical_name.to_string(),
            aliases,
            languages: BTreeSet::new(),
        })
    }

    pub fn with_alias(mut self, alias: &str) -> Self {
        if !alias.trim().is_empty() {
            self.aliases.insert(alias.to_string());
        }
        self
    }

    pub fn with_language(mut self, code: &str) -> Self {
        if !code.trim().is_empty() {
            self.languages.insert(code.to_string());
        }
        self
    }
}

fn normalize(text: &str) -> String {
    let mut out = String::new();
    let mut last_space = true;
    for c in text.chars().flat_map(char::to_lowercase) {
        if c.is_alphanumeric() {
            out.push(c);
            last_space = false;
        } else if !last_space {
            out.push(' ');
            last_space = true;
        }
    }
    out.trim().to_string()
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            script_of(c),
            Some(Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul)
        )
    })
}

/// Resolves person, company, asset, venue, location and product mentions
/// across languages, scripts and aliases.
#[derive(Debug, Clone, Default)]
pub struct EntityResolver {
    entities: BTreeMap<String, Entity>,
}

impl EntityResolver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, entity: Entity) -> Result<()> {
        if self.entities.contains_key(&entity.id) {
            return Err(Error::invalid(format!(
                "entity {} is already registered",
                entity.id
            )));
        }
        self.entities.insert(entity.id.clone(), entity);
        Ok(())
    }

    pub fn resolve(&self, mention: &str) -> Option<&Entity> {
        let needle = normalize(mention);
        if needle.is_empty() {
            return None;
        }
        let tokens: BTreeSet<&str> = needle.split_whitespace().collect();
        for entity in self.entities.values() {
            for alias in &entity.aliases {
                let candidate = normalize(alias);
                if candidate.is_empty() {
                    continue;
                }
                if needle == candidate
                    || tokens.contains(candidate.as_str())
                    || (has_cjk(&candidate) && needle.contains(candidate.as_str()))
                {
                    return Some(entity);
                }
            }
        }
        None
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }
}

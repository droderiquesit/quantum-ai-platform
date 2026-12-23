//! Worldwide coverage matrix (R13-DATA-11012).
//!
//! The matrix enumerates every region the fabric must sense — the 193 UN
//! member states, the UN observer states, major territories and offshore
//! financial centres — the declared language set of at least sixty languages,
//! and the nine source classes of blueprint §35.1. A cell with no registered
//! source is a recorded gap ranked by value of information. It is never
//! silently treated as covered, because coverage that is claimed but not
//! measured leaves whole regions and languages invisible.

use qip_core::{Decimal, Error, Result, sha256_hex};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The world region a geography belongs to, used for coverage reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Region {
    Africa,
    Americas,
    Asia,
    Europe,
    Oceania,
}

impl Region {
    pub const ALL: [Region; 5] = [
        Region::Africa,
        Region::Americas,
        Region::Asia,
        Region::Europe,
        Region::Oceania,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Africa => "africa",
            Self::Americas => "americas",
            Self::Asia => "asia",
            Self::Europe => "europe",
            Self::Oceania => "oceania",
        }
    }
}

/// How a geography is classified in the coverage matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GeographyClass {
    UnMember,
    UnObserver,
    Territory,
    OffshoreFinancialCentre,
}

impl GeographyClass {
    pub fn label(self) -> &'static str {
        match self {
            Self::UnMember => "un_member",
            Self::UnObserver => "un_observer",
            Self::Territory => "territory",
            Self::OffshoreFinancialCentre => "offshore_financial_centre",
        }
    }
}

/// One geography on the coverage axis, with every class it carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Geography {
    pub name: String,
    pub region: Region,
    pub classes: Vec<GeographyClass>,
}

impl Geography {
    pub fn has_class(&self, class: GeographyClass) -> bool {
        self.classes.contains(&class)
    }
}

/// The nine source classes named in blueprint §35.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SourceClass {
    MarketAndReference,
    MacroAndOfficialStatistics,
    CorporateAndLegal,
    NewsAndResearch,
    PublicWebAndCommunities,
    Commerce,
    PhysicalWorld,
    CryptoAndOnChain,
    LicensedAlternative,
}

impl SourceClass {
    pub const ALL: [SourceClass; 9] = [
        Self::MarketAndReference,
        Self::MacroAndOfficialStatistics,
        Self::CorporateAndLegal,
        Self::NewsAndResearch,
        Self::PublicWebAndCommunities,
        Self::Commerce,
        Self::PhysicalWorld,
        Self::CryptoAndOnChain,
        Self::LicensedAlternative,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::MarketAndReference => "market_and_reference",
            Self::MacroAndOfficialStatistics => "macro_and_official_statistics",
            Self::CorporateAndLegal => "corporate_and_legal",
            Self::NewsAndResearch => "news_and_research",
            Self::PublicWebAndCommunities => "public_web_and_communities",
            Self::Commerce => "commerce",
            Self::PhysicalWorld => "physical_world",
            Self::CryptoAndOnChain => "crypto_and_on_chain",
            Self::LicensedAlternative => "licensed_alternative",
        }
    }

    /// Relative value of closing a gap in this class, used as a tie-breaker
    /// when a cell has no more specific value-of-information signal.
    pub fn weight(self) -> i64 {
        match self {
            Self::MarketAndReference => 9,
            Self::MacroAndOfficialStatistics => 8,
            Self::CorporateAndLegal => 8,
            Self::CryptoAndOnChain => 7,
            Self::NewsAndResearch => 7,
            Self::PhysicalWorld => 6,
            Self::Commerce => 6,
            Self::LicensedAlternative => 5,
            Self::PublicWebAndCommunities => 4,
        }
    }
}

/// A declared language and its primary script.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    pub script: &'static str,
}

/// The 193 UN member states and their world region, in alphabetical order.
pub const UN_MEMBERS: [(&str, Region); 193] = [
    ("Afghanistan", Region::Asia),
    ("Albania", Region::Europe),
    ("Algeria", Region::Africa),
    ("Andorra", Region::Europe),
    ("Angola", Region::Africa),
    ("Antigua and Barbuda", Region::Americas),
    ("Argentina", Region::Americas),
    ("Armenia", Region::Asia),
    ("Australia", Region::Oceania),
    ("Austria", Region::Europe),
    ("Azerbaijan", Region::Asia),
    ("Bahamas", Region::Americas),
    ("Bahrain", Region::Asia),
    ("Bangladesh", Region::Asia),
    ("Barbados", Region::Americas),
    ("Belarus", Region::Europe),
    ("Belgium", Region::Europe),
    ("Belize", Region::Americas),
    ("Benin", Region::Africa),
    ("Bhutan", Region::Asia),
    ("Bolivia", Region::Americas),
    ("Bosnia and Herzegovina", Region::Europe),
    ("Botswana", Region::Africa),
    ("Brazil", Region::Americas),
    ("Brunei Darussalam", Region::Asia),
    ("Bulgaria", Region::Europe),
    ("Burkina Faso", Region::Africa),
    ("Burundi", Region::Africa),
    ("Cabo Verde", Region::Africa),
    ("Cambodia", Region::Asia),
    ("Cameroon", Region::Africa),
    ("Canada", Region::Americas),
    ("Central African Republic", Region::Africa),
    ("Chad", Region::Africa),
    ("Chile", Region::Americas),
    ("China", Region::Asia),
    ("Colombia", Region::Americas),
    ("Comoros", Region::Africa),
    ("Congo", Region::Africa),
    ("Costa Rica", Region::Americas),
    ("Côte d'Ivoire", Region::Africa),
    ("Croatia", Region::Europe),
    ("Cuba", Region::Americas),
    ("Cyprus", Region::Asia),
    ("Czechia", Region::Europe),
    ("Democratic People's Republic of Korea", Region::Asia),
    ("Democratic Republic of the Congo", Region::Africa),
    ("Denmark", Region::Europe),
    ("Djibouti", Region::Africa),
    ("Dominica", Region::Americas),
    ("Dominican Republic", Region::Americas),
    ("Ecuador", Region::Americas),
    ("Egypt", Region::Africa),
    ("El Salvador", Region::Americas),
    ("Equatorial Guinea", Region::Africa),
    ("Eritrea", Region::Africa),
    ("Estonia", Region::Europe),
    ("Eswatini", Region::Africa),
    ("Ethiopia", Region::Africa),
    ("Fiji", Region::Oceania),
    ("Finland", Region::Europe),
    ("France", Region::Europe),
    ("Gabon", Region::Africa),
    ("Gambia", Region::Africa),
    ("Georgia", Region::Asia),
    ("Germany", Region::Europe),
    ("Ghana", Region::Africa),
    ("Greece", Region::Europe),
    ("Grenada", Region::Americas),
    ("Guatemala", Region::Americas),
    ("Guinea", Region::Africa),
    ("Guinea-Bissau", Region::Africa),
    ("Guyana", Region::Americas),
    ("Haiti", Region::Americas),
    ("Honduras", Region::Americas),
    ("Hungary", Region::Europe),
    ("Iceland", Region::Europe),
    ("India", Region::Asia),
    ("Indonesia", Region::Asia),
    ("Iran", Region::Asia),
    ("Iraq", Region::Asia),
    ("Ireland", Region::Europe),
    ("Israel", Region::Asia),
    ("Italy", Region::Europe),
    ("Jamaica", Region::Americas),
    ("Japan", Region::Asia),
    ("Jordan", Region::Asia),
    ("Kazakhstan", Region::Asia),
    ("Kenya", Region::Africa),
    ("Kiribati", Region::Oceania),
    ("Kuwait", Region::Asia),
    ("Kyrgyzstan", Region::Asia),
    ("Lao People's Democratic Republic", Region::Asia),
    ("Latvia", Region::Europe),
    ("Lebanon", Region::Asia),
    ("Lesotho", Region::Africa),
    ("Liberia", Region::Africa),
    ("Libya", Region::Africa),
    ("Liechtenstein", Region::Europe),
    ("Lithuania", Region::Europe),
    ("Luxembourg", Region::Europe),
    ("Madagascar", Region::Africa),
    ("Malawi", Region::Africa),
    ("Malaysia", Region::Asia),
    ("Maldives", Region::Asia),
    ("Mali", Region::Africa),
    ("Malta", Region::Europe),
    ("Marshall Islands", Region::Oceania),
    ("Mauritania", Region::Africa),
    ("Mauritius", Region::Africa),
    ("Mexico", Region::Americas),
    ("Micronesia (Federated States of)", Region::Oceania),
    ("Monaco", Region::Europe),
    ("Mongolia", Region::Asia),
    ("Montenegro", Region::Europe),
    ("Morocco", Region::Africa),
    ("Mozambique", Region::Africa),
    ("Myanmar", Region::Asia),
    ("Namibia", Region::Africa),
    ("Nauru", Region::Oceania),
    ("Nepal", Region::Asia),
    ("Netherlands", Region::Europe),
    ("New Zealand", Region::Oceania),
    ("Nicaragua", Region::Americas),
    ("Niger", Region::Africa),
    ("Nigeria", Region::Africa),
    ("North Macedonia", Region::Europe),
    ("Norway", Region::Europe),
    ("Oman", Region::Asia),
    ("Pakistan", Region::Asia),
    ("Palau", Region::Oceania),
    ("Panama", Region::Americas),
    ("Papua New Guinea", Region::Oceania),
    ("Paraguay", Region::Americas),
    ("Peru", Region::Americas),
    ("Philippines", Region::Asia),
    ("Poland", Region::Europe),
    ("Portugal", Region::Europe),
    ("Qatar", Region::Asia),
    ("Republic of Korea", Region::Asia),
    ("Republic of Moldova", Region::Europe),
    ("Romania", Region::Europe),
    ("Russian Federation", Region::Europe),
    ("Rwanda", Region::Africa),
    ("Saint Kitts and Nevis", Region::Americas),
    ("Saint Lucia", Region::Americas),
    ("Saint Vincent and the Grenadines", Region::Americas),
    ("Samoa", Region::Oceania),
    ("San Marino", Region::Europe),
    ("Sao Tome and Principe", Region::Africa),
    ("Saudi Arabia", Region::Asia),
    ("Senegal", Region::Africa),
    ("Serbia", Region::Europe),
    ("Seychelles", Region::Africa),
    ("Sierra Leone", Region::Africa),
    ("Singapore", Region::Asia),
    ("Slovakia", Region::Europe),
    ("Slovenia", Region::Europe),
    ("Solomon Islands", Region::Oceania),
    ("Somalia", Region::Africa),
    ("South Africa", Region::Africa),
    ("South Sudan", Region::Africa),
    ("Spain", Region::Europe),
    ("Sri Lanka", Region::Asia),
    ("Sudan", Region::Africa),
    ("Suriname", Region::Americas),
    ("Sweden", Region::Europe),
    ("Switzerland", Region::Europe),
    ("Syrian Arab Republic", Region::Asia),
    ("Tajikistan", Region::Asia),
    ("Thailand", Region::Asia),
    ("Timor-Leste", Region::Asia),
    ("Togo", Region::Africa),
    ("Tonga", Region::Oceania),
    ("Trinidad and Tobago", Region::Americas),
    ("Tunisia", Region::Africa),
    ("Türkiye", Region::Asia),
    ("Turkmenistan", Region::Asia),
    ("Tuvalu", Region::Oceania),
    ("Uganda", Region::Africa),
    ("Ukraine", Region::Europe),
    ("United Arab Emirates", Region::Asia),
    (
        "United Kingdom of Great Britain and Northern Ireland",
        Region::Europe,
    ),
    ("United Republic of Tanzania", Region::Africa),
    ("United States of America", Region::Americas),
    ("Uruguay", Region::Americas),
    ("Uzbekistan", Region::Asia),
    ("Vanuatu", Region::Oceania),
    ("Venezuela", Region::Americas),
    ("Viet Nam", Region::Asia),
    ("Yemen", Region::Asia),
    ("Zambia", Region::Africa),
    ("Zimbabwe", Region::Africa),
];

/// The two UN observer states.
pub const UN_OBSERVERS: [(&str, Region); 2] = [
    ("Holy See", Region::Europe),
    ("State of Palestine", Region::Asia),
];

/// Major territories that are not UN members.
pub const TERRITORIES: [(&str, Region); 48] = [
    ("American Samoa", Region::Oceania),
    ("Anguilla", Region::Americas),
    ("Aruba", Region::Americas),
    ("Bermuda", Region::Americas),
    ("Bonaire, Sint Eustatius and Saba", Region::Americas),
    ("British Virgin Islands", Region::Americas),
    ("Cayman Islands", Region::Americas),
    ("Christmas Island", Region::Oceania),
    ("Cocos (Keeling) Islands", Region::Oceania),
    ("Cook Islands", Region::Oceania),
    ("Curaçao", Region::Americas),
    ("Falkland Islands", Region::Americas),
    ("Faroe Islands", Region::Europe),
    ("French Guiana", Region::Americas),
    ("French Polynesia", Region::Oceania),
    ("Gibraltar", Region::Europe),
    ("Greenland", Region::Americas),
    ("Guadeloupe", Region::Americas),
    ("Guam", Region::Oceania),
    ("Guernsey", Region::Europe),
    ("Hong Kong", Region::Asia),
    ("Isle of Man", Region::Europe),
    ("Jersey", Region::Europe),
    ("Macao", Region::Asia),
    ("Martinique", Region::Americas),
    ("Mayotte", Region::Africa),
    ("Montserrat", Region::Americas),
    ("New Caledonia", Region::Oceania),
    ("Niue", Region::Oceania),
    ("Norfolk Island", Region::Oceania),
    ("Northern Mariana Islands", Region::Oceania),
    ("Pitcairn Islands", Region::Oceania),
    ("Puerto Rico", Region::Americas),
    ("Réunion", Region::Africa),
    ("Saint Barthélemy", Region::Americas),
    ("Saint Helena", Region::Africa),
    ("Saint Martin", Region::Americas),
    ("Saint Pierre and Miquelon", Region::Americas),
    ("Sint Maarten", Region::Americas),
    (
        "South Georgia and the South Sandwich Islands",
        Region::Americas,
    ),
    ("Svalbard and Jan Mayen", Region::Europe),
    ("Taiwan", Region::Asia),
    ("Tokelau", Region::Oceania),
    ("Turks and Caicos Islands", Region::Americas),
    ("United States Minor Outlying Islands", Region::Oceania),
    ("United States Virgin Islands", Region::Americas),
    ("Wallis and Futuna", Region::Oceania),
    ("Western Sahara", Region::Africa),
];

/// Major offshore financial centres. Names that are also UN members or
/// territories keep both classes in the merged geography entry.
pub const OFFSHORE_FINANCIAL_CENTRES: [&str; 38] = [
    "Andorra",
    "Anguilla",
    "Antigua and Barbuda",
    "Aruba",
    "Bahamas",
    "Bahrain",
    "Barbados",
    "Belize",
    "Bermuda",
    "British Virgin Islands",
    "Cayman Islands",
    "Cook Islands",
    "Curaçao",
    "Cyprus",
    "Dominica",
    "Gibraltar",
    "Grenada",
    "Guernsey",
    "Hong Kong",
    "Ireland",
    "Isle of Man",
    "Jersey",
    "Liechtenstein",
    "Luxembourg",
    "Macao",
    "Malta",
    "Marshall Islands",
    "Mauritius",
    "Monaco",
    "Montserrat",
    "Nauru",
    "Niue",
    "Panama",
    "Saint Kitts and Nevis",
    "Saint Lucia",
    "Samoa",
    "Seychelles",
    "Singapore",
];

/// The declared language set: more than sixty languages with their script.
pub const LANGUAGES: [Language; 72] = [
    Language {
        code: "en",
        name: "English",
        script: "Latin",
    },
    Language {
        code: "zh",
        name: "Mandarin Chinese",
        script: "Han",
    },
    Language {
        code: "hi",
        name: "Hindi",
        script: "Devanagari",
    },
    Language {
        code: "es",
        name: "Spanish",
        script: "Latin",
    },
    Language {
        code: "fr",
        name: "French",
        script: "Latin",
    },
    Language {
        code: "ar",
        name: "Arabic",
        script: "Arabic",
    },
    Language {
        code: "bn",
        name: "Bengali",
        script: "Bengali",
    },
    Language {
        code: "pt",
        name: "Portuguese",
        script: "Latin",
    },
    Language {
        code: "ru",
        name: "Russian",
        script: "Cyrillic",
    },
    Language {
        code: "ur",
        name: "Urdu",
        script: "Arabic",
    },
    Language {
        code: "id",
        name: "Indonesian",
        script: "Latin",
    },
    Language {
        code: "de",
        name: "German",
        script: "Latin",
    },
    Language {
        code: "ja",
        name: "Japanese",
        script: "Japanese",
    },
    Language {
        code: "sw",
        name: "Swahili",
        script: "Latin",
    },
    Language {
        code: "mr",
        name: "Marathi",
        script: "Devanagari",
    },
    Language {
        code: "te",
        name: "Telugu",
        script: "Telugu",
    },
    Language {
        code: "tr",
        name: "Turkish",
        script: "Latin",
    },
    Language {
        code: "ta",
        name: "Tamil",
        script: "Tamil",
    },
    Language {
        code: "vi",
        name: "Vietnamese",
        script: "Latin",
    },
    Language {
        code: "ko",
        name: "Korean",
        script: "Hangul",
    },
    Language {
        code: "it",
        name: "Italian",
        script: "Latin",
    },
    Language {
        code: "fa",
        name: "Persian",
        script: "Arabic",
    },
    Language {
        code: "ms",
        name: "Malay",
        script: "Latin",
    },
    Language {
        code: "th",
        name: "Thai",
        script: "Thai",
    },
    Language {
        code: "gu",
        name: "Gujarati",
        script: "Gujarati",
    },
    Language {
        code: "pl",
        name: "Polish",
        script: "Latin",
    },
    Language {
        code: "uk",
        name: "Ukrainian",
        script: "Cyrillic",
    },
    Language {
        code: "nl",
        name: "Dutch",
        script: "Latin",
    },
    Language {
        code: "ro",
        name: "Romanian",
        script: "Latin",
    },
    Language {
        code: "el",
        name: "Greek",
        script: "Greek",
    },
    Language {
        code: "cs",
        name: "Czech",
        script: "Latin",
    },
    Language {
        code: "sv",
        name: "Swedish",
        script: "Latin",
    },
    Language {
        code: "hu",
        name: "Hungarian",
        script: "Latin",
    },
    Language {
        code: "he",
        name: "Hebrew",
        script: "Hebrew",
    },
    Language {
        code: "da",
        name: "Danish",
        script: "Latin",
    },
    Language {
        code: "fi",
        name: "Finnish",
        script: "Latin",
    },
    Language {
        code: "no",
        name: "Norwegian",
        script: "Latin",
    },
    Language {
        code: "sk",
        name: "Slovak",
        script: "Latin",
    },
    Language {
        code: "hr",
        name: "Croatian",
        script: "Latin",
    },
    Language {
        code: "sr",
        name: "Serbian",
        script: "Cyrillic",
    },
    Language {
        code: "bg",
        name: "Bulgarian",
        script: "Cyrillic",
    },
    Language {
        code: "lt",
        name: "Lithuanian",
        script: "Latin",
    },
    Language {
        code: "lv",
        name: "Latvian",
        script: "Latin",
    },
    Language {
        code: "et",
        name: "Estonian",
        script: "Latin",
    },
    Language {
        code: "sl",
        name: "Slovenian",
        script: "Latin",
    },
    Language {
        code: "ca",
        name: "Catalan",
        script: "Latin",
    },
    Language {
        code: "ga",
        name: "Irish",
        script: "Latin",
    },
    Language {
        code: "cy",
        name: "Welsh",
        script: "Latin",
    },
    Language {
        code: "eu",
        name: "Basque",
        script: "Latin",
    },
    Language {
        code: "is",
        name: "Icelandic",
        script: "Latin",
    },
    Language {
        code: "mt",
        name: "Maltese",
        script: "Latin",
    },
    Language {
        code: "sq",
        name: "Albanian",
        script: "Latin",
    },
    Language {
        code: "mk",
        name: "Macedonian",
        script: "Cyrillic",
    },
    Language {
        code: "bs",
        name: "Bosnian",
        script: "Latin",
    },
    Language {
        code: "ka",
        name: "Georgian",
        script: "Georgian",
    },
    Language {
        code: "hy",
        name: "Armenian",
        script: "Armenian",
    },
    Language {
        code: "az",
        name: "Azerbaijani",
        script: "Latin",
    },
    Language {
        code: "kk",
        name: "Kazakh",
        script: "Cyrillic",
    },
    Language {
        code: "uz",
        name: "Uzbek",
        script: "Latin",
    },
    Language {
        code: "km",
        name: "Khmer",
        script: "Khmer",
    },
    Language {
        code: "lo",
        name: "Lao",
        script: "Lao",
    },
    Language {
        code: "my",
        name: "Burmese",
        script: "Myanmar",
    },
    Language {
        code: "si",
        name: "Sinhala",
        script: "Sinhala",
    },
    Language {
        code: "ne",
        name: "Nepali",
        script: "Devanagari",
    },
    Language {
        code: "ps",
        name: "Pashto",
        script: "Arabic",
    },
    Language {
        code: "am",
        name: "Amharic",
        script: "Ethiopic",
    },
    Language {
        code: "so",
        name: "Somali",
        script: "Latin",
    },
    Language {
        code: "ha",
        name: "Hausa",
        script: "Latin",
    },
    Language {
        code: "yo",
        name: "Yoruba",
        script: "Latin",
    },
    Language {
        code: "zu",
        name: "Zulu",
        script: "Latin",
    },
    Language {
        code: "af",
        name: "Afrikaans",
        script: "Latin",
    },
    Language {
        code: "tl",
        name: "Tagalog",
        script: "Latin",
    },
];

/// Build the merged, deterministically ordered geography axis.
pub fn geographies() -> Vec<Geography> {
    let mut merged: BTreeMap<String, Geography> = BTreeMap::new();
    let mut add = |name: &str, region: Region, class: GeographyClass| {
        merged
            .entry(name.to_string())
            .and_modify(|existing| {
                if !existing.classes.contains(&class) {
                    existing.classes.push(class);
                }
            })
            .or_insert_with(|| Geography {
                name: name.to_string(),
                region,
                classes: vec![class],
            });
    };
    for (name, region) in UN_MEMBERS {
        add(name, region, GeographyClass::UnMember);
    }
    for (name, region) in UN_OBSERVERS {
        add(name, region, GeographyClass::UnObserver);
    }
    for (name, region) in TERRITORIES {
        add(name, region, GeographyClass::Territory);
    }
    for name in OFFSHORE_FINANCIAL_CENTRES {
        let region = UN_MEMBERS
            .iter()
            .find(|(candidate, _)| *candidate == name)
            .map(|(_, region)| *region)
            .or_else(|| {
                UN_OBSERVERS
                    .iter()
                    .find(|(candidate, _)| *candidate == name)
                    .map(|(_, region)| *region)
            })
            .or_else(|| {
                TERRITORIES
                    .iter()
                    .find(|(candidate, _)| *candidate == name)
                    .map(|(_, region)| *region)
            })
            .unwrap_or(Region::Americas);
        add(name, region, GeographyClass::OffshoreFinancialCentre);
    }
    for geography in merged.values_mut() {
        geography.classes.sort();
    }
    merged.into_values().collect()
}

/// The languages on the coverage axis.
pub fn languages() -> Vec<Language> {
    LANGUAGES.to_vec()
}

/// A single cell of the matrix.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CellKey {
    pub geography: String,
    pub language: String,
    pub class: SourceClass,
}

/// An uncovered cell, ranked by value of information.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gap {
    pub region: Region,
    pub geography: String,
    pub language: String,
    pub class: SourceClass,
    pub value_of_information: Decimal,
}

/// The measured coverage matrix. Sources are registered against cells; a cell
/// with no registered source is a gap.
#[derive(Debug, Clone)]
pub struct CoverageMatrix {
    geographies: Vec<Geography>,
    languages: Vec<Language>,
    covered: BTreeMap<CellKey, Vec<String>>,
}

impl Default for CoverageMatrix {
    fn default() -> Self {
        Self::new()
    }
}

impl CoverageMatrix {
    /// A matrix over the complete worldwide axes with no source yet registered.
    pub fn new() -> Self {
        Self {
            geographies: geographies(),
            languages: languages(),
            covered: BTreeMap::new(),
        }
    }

    pub fn geography_axis(&self) -> &[Geography] {
        &self.geographies
    }

    pub fn language_axis(&self) -> &[Language] {
        &self.languages
    }

    pub fn source_classes(&self) -> [SourceClass; 9] {
        SourceClass::ALL
    }

    pub fn total_cells(&self) -> usize {
        self.geographies.len() * self.languages.len() * SourceClass::ALL.len()
    }

    fn region_of(&self, geography: &str) -> Result<Region> {
        self.geographies
            .iter()
            .find(|g| g.name == geography)
            .map(|g| g.region)
            .ok_or_else(|| {
                Error::not_found(format!("coverage matrix has no geography {geography}"))
            })
    }

    fn has_language(&self, language: &str) -> bool {
        self.languages.iter().any(|l| l.code == language)
    }

    /// Register a source against one cell. An unknown geography or language is
    /// refused rather than creating a cell outside the measured matrix.
    pub fn register_source(
        &mut self,
        source_id: &str,
        geography: &str,
        language: &str,
        class: SourceClass,
    ) -> Result<()> {
        if source_id.trim().is_empty() {
            return Err(Error::invalid(
                "a source registered in the matrix needs an id",
            ));
        }
        self.region_of(geography)?;
        if !self.has_language(language) {
            return Err(Error::invalid(format!(
                "language {language} is not in the declared language set"
            )));
        }
        let key = CellKey {
            geography: geography.to_string(),
            language: language.to_string(),
            class,
        };
        let sources = self.covered.entry(key).or_default();
        if !sources.iter().any(|existing| existing == source_id) {
            sources.push(source_id.to_string());
        }
        Ok(())
    }

    pub fn is_covered(&self, geography: &str, language: &str, class: SourceClass) -> bool {
        self.covered.iter().any(|(key, sources)| {
            key.geography == geography
                && key.language == language
                && key.class == class
                && !sources.is_empty()
        })
    }

    pub fn sources_for(&self, geography: &str, language: &str, class: SourceClass) -> &[String] {
        self.covered
            .iter()
            .find(|(key, _)| {
                key.geography == geography && key.language == language && key.class == class
            })
            .map(|(_, sources)| sources.as_slice())
            .unwrap_or(&[])
    }

    pub fn covered_cells(&self) -> usize {
        self.covered.len()
    }

    /// Value of information of a cell: a deterministic function of the cell's
    /// geography, language and class, so ranking is reproducible.
    pub fn value_of_information(
        &self,
        geography: &str,
        language: &str,
        class: SourceClass,
    ) -> Result<Decimal> {
        self.region_of(geography)?;
        if !self.has_language(language) {
            return Err(Error::invalid(format!(
                "language {language} is not in the declared language set"
            )));
        }
        let digest = sha256_hex(format!("{geography}|{language}|{}", class.label()).as_bytes());
        let byte = u8::from_str_radix(digest.get(..2).unwrap_or("00"), 16).unwrap_or(0);
        let base = i64::from(byte) + 1;
        Ok(Decimal::from_int(base * class.weight()))
    }

    /// Every cell with no source, ranked from highest to lowest value of
    /// information. Deterministic ties break by geography, language and class.
    pub fn ranked_gaps(&self) -> Vec<Gap> {
        let mut gaps = Vec::new();
        for geography in &self.geographies {
            for language in &self.languages {
                for class in SourceClass::ALL {
                    if self.is_covered(&geography.name, language.code, class) {
                        continue;
                    }
                    let value = self
                        .value_of_information(&geography.name, language.code, class)
                        .unwrap_or(Decimal::ZERO);
                    gaps.push(Gap {
                        region: geography.region,
                        geography: geography.name.clone(),
                        language: language.code.to_string(),
                        class,
                        value_of_information: value,
                    });
                }
            }
        }
        gaps.sort_by(|a, b| {
            b.value_of_information
                .cmp(&a.value_of_information)
                .then_with(|| a.geography.cmp(&b.geography))
                .then_with(|| a.language.cmp(&b.language))
                .then_with(|| a.class.label().cmp(b.class.label()))
        });
        gaps
    }

    /// Count covered cells grouped by `(region, language, class)`.
    pub fn covered_by_region_language_class(
        &self,
    ) -> BTreeMap<(Region, String, SourceClass), usize> {
        let mut counts: BTreeMap<(Region, String, SourceClass), usize> = BTreeMap::new();
        for key in self.covered.keys() {
            let Ok(region) = self.region_of(&key.geography) else {
                continue;
            };
            *counts
                .entry((region, key.language.clone(), key.class))
                .or_default() += 1;
        }
        counts
    }

    /// The set of source classes that have at least one source in any cell.
    pub fn classes_with_sources(&self) -> BTreeSet<SourceClass> {
        self.covered.keys().map(|key| key.class).collect()
    }
}

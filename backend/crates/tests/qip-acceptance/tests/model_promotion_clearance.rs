//! R12-MODEL-4021 (blueprint §10.1): a model reaches production only on a
//! promotion clearance its adversarial perturbation suite was measured for,
//! or on the log's record of a promotion that spent one.
//!
//! `qip_ai::registry::PromotionClearance` and `JournaledAdmission` have
//! private fields and no `Deserialize`, `Default` or `Clone`. The registry
//! moves a card into production only through `promote_artifact` (which spends
//! a clearance), `readmit_on_journaled_admission` (which spends an admission) and the rollback and
//! reactivation of bytes it admitted; `promote` and `get_mut` are private and
//! `register` refuses an unadmitted production card. Rust cannot restrict a
//! public constructor to one other crate, so this scan is what makes each
//! proof mean what its name says: a clearance is minted only where the
//! kernel has just run every promotion test, the attack included; an
//! admission only where the kernel has just found the promotion on its log;
//! and the provider a clearance names is one of the providers production
//! code can serve through. It follows the pattern ADR 0430 set for
//! `qip_risk::gate::DeterministicGate`.
//!
//! Matching is by delimited token over every occurrence, on production text
//! with comments, string literals and `#[cfg(test)]` items removed, so a
//! name quoted in prose or in an error message neither satisfies nor trips a
//! check, and a second call site is counted rather than hidden behind the
//! first. Tests (`tests/` directories and `#[cfg(test)]` items) may mint
//! either proof: a test is not a path a model reaches production by.

/// The one production source that may mint a clearance.
const CLEARANCE_MINTER: &str = "backend/crates/runtime/qip-kernel/src/central/models.rs";
/// The one production source that may mint an admission from the log.
const ADMISSION_MINTER: &str = "backend/crates/runtime/qip-kernel/src/model_serving.rs";
/// Where both proof types, their constructors and the demands live.
const REGISTRY: &str = "backend/crates/libs/qip-ai/src/registry.rs";
/// The production sources that may implement `ModelProvider`: the interface's
/// own `NoProvider` and the in-tree provider the two central roots serve by.
const PROVIDERS: [&str; 2] = [
    "backend/crates/libs/qip-ai/src/serving.rs",
    "backend/crates/services/qip-training/src/serve.rs",
];
const DEEP_BRAIN: &str = "backend/crates/apps/qip-deepbrain/src/learning.rs";

fn relative(path: &std::path::Path) -> String {
    let display = path.display().to_string();
    display
        .rsplit_once("backend/crates/")
        .map_or(display.clone(), |(_, tail)| {
            format!("backend/crates/{tail}")
        })
}

/// Production text with trailing `//` comments and the contents of string
/// and character literals blanked, so only code is left to match.
fn code(source: &str) -> String {
    let production = qip_acceptance::production_text(source);
    let mut out = String::with_capacity(production.len());
    for line in production.lines() {
        let mut in_string = false;
        let mut escaped = false;
        let mut previous = '\0';
        for character in line.chars() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if character == '\\' {
                    escaped = true;
                } else if character == '"' {
                    in_string = false;
                    out.push('"');
                }
                previous = character;
                continue;
            }
            if character == '/' && previous == '/' {
                out.pop();
                break;
            }
            if character == '"' {
                in_string = true;
            }
            out.push(character);
            previous = character;
        }
        out.push('\n');
    }
    out
}

/// Every offset where `token` begins as a whole identifier.
fn token_offsets(text: &str, token: &str) -> Vec<usize> {
    let is_ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(token)
        .filter(|(at, _)| {
            let before = text[..*at].chars().next_back();
            let after = text[at + token.len()..].chars().next();
            !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
        })
        .map(|(at, _)| at)
        .collect()
}

/// Every mention of `name` in code that is not its definition: a call, a
/// path handed on as a function value (`let mint = Type::name;`), a `use` of
/// it — anything that is a route to it.
///
/// The minter scan once counted only `name` followed by `(` (round-81
/// review), so `.map(PromotionClearance::minted_by_measured_promotion_tests)`
/// or a `use` that renamed it minted a proof outside the one allowed file and
/// passed. A proof's constructor has no business being named anywhere else.
fn mentions(text: &str, name: &str) -> usize {
    token_offsets(text, name)
        .into_iter()
        .filter(|at| !text[..*at].trim_end().ends_with("fn"))
        .count()
}

/// Where `name` is mentioned in production code, by file, with the count.
fn mention_sites(sources: &[(String, String)], name: &str) -> Vec<(String, usize)> {
    sources
        .iter()
        .filter_map(|(path, text)| {
            let count = mentions(text, name);
            (count > 0).then(|| (path.clone(), count))
        })
        .collect()
}

/// Calls of `name` — the token followed by `(` — that are not its definition.
fn calls(text: &str, name: &str) -> usize {
    token_offsets(text, name)
        .into_iter()
        .filter(|at| text[at + name.len()..].trim_start().starts_with('('))
        .filter(|at| !text[..*at].trim_end().ends_with("fn"))
        .count()
}

/// The production sources of the workspace, read once.
fn production_sources() -> Vec<(String, String)> {
    let mut sources = Vec::new();
    for path in qip_acceptance::files_with_extension("backend/crates", "rs") {
        let relative = relative(&path);
        if !relative.contains("/src/") {
            continue;
        }
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {relative}: {error}"));
        sources.push((relative, code(&source)));
    }
    assert!(
        sources.len() > 100,
        "premise: the scan read the workspace's production sources, and it read {}",
        sources.len()
    );
    sources
}

/// Where `name` is called in production code, by file, with the count.
fn call_sites(sources: &[(String, String)], name: &str) -> Vec<(String, usize)> {
    sources
        .iter()
        .filter_map(|(path, text)| {
            let count = calls(text, name);
            (count > 0).then(|| (path.clone(), count))
        })
        .collect()
}

/// The body of the one `fn name(` in `text`, through its balanced braces.
fn function_body<'a>(text: &'a str, name: &str) -> &'a str {
    let definitions: Vec<usize> = token_offsets(text, name)
        .into_iter()
        .filter(|at| text[..*at].trim_end().ends_with("fn"))
        .collect();
    assert_eq!(
        definitions.len(),
        1,
        "premise: exactly one `fn {name}` is defined in the file scanned"
    );
    let start = definitions[0];
    let open = start
        + text[start..]
            .find('{')
            .unwrap_or_else(|| panic!("`fn {name}` has no body"));
    let mut depth = 0usize;
    for (offset, character) in text[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &text[open..=open + offset];
                }
            }
            _ => {}
        }
    }
    panic!("`fn {name}` never closes")
}

/// Mutations: call `PromotionClearance::minted_by_measured_promotion_tests`
/// in `qip-kernel/src/model_serving.rs` — that file is named as an offender;
/// call `JournaledAdmission::minted_from_the_promotion_log` in the deep
/// brain's `learning.rs` — the same; add a second mint in `central/models.rs`
/// — the count fires; name a minter without calling it
/// (`let mint = JournaledAdmission::minted_from_the_promotion_log;`) outside
/// its file — named as an offender.
#[test]
fn each_promotion_proof_is_minted_at_one_production_site_and_nowhere_else() {
    let sources = production_sources();
    for (name, minter) in [
        ("minted_by_measured_promotion_tests", CLEARANCE_MINTER),
        ("minted_from_the_promotion_log", ADMISSION_MINTER),
    ] {
        let sites = mention_sites(&sources, name);
        let offenders: Vec<&(String, usize)> =
            sites.iter().filter(|(path, _)| path != minter).collect();
        assert!(
            offenders.is_empty(),
            "`{name}` is named in production code outside {minter}: {offenders:?}. Each \
             promotion proof is the measurement or the log record itself; obtain one through \
             the kernel (R12-MODEL-4021)"
        );
        assert_eq!(
            sites,
            vec![(minter.to_string(), 1)],
            "`{name}` must be named exactly once in production, by its call in {minter}; with none, \
             nothing could ever be promoted or restored"
        );
    }
}

/// The reader's provider finding: a clearance names the provider whose
/// arithmetic it measured and `promote_model_from` refuses any other name,
/// which holds only while no production code can implement a provider that
/// borrows a served provider's name. So production implementations of
/// `ModelProvider` are confined to the two files that hold them today.
///
/// Mutation: add `impl ModelProvider for` a lenient type in
/// `qip-kernel/src/model_serving.rs` — that file is named as an offender.
#[test]
fn production_code_serves_models_through_the_known_providers_alone() {
    let sources = production_sources();
    let mut implementors = Vec::new();
    for (path, text) in &sources {
        for at in token_offsets(text, "ModelProvider") {
            let after = text[at + "ModelProvider".len()..].trim_start();
            let line_start = text[..at].rfind('\n').map_or(0, |n| n + 1);
            let before = &text[line_start..at];
            if after.starts_with("for ") && before.trim_start().starts_with("impl") {
                implementors.push(path.clone());
            }
        }
    }
    assert!(
        PROVIDERS
            .iter()
            .all(|provider| implementors.iter().any(|path| path == provider)),
        "premise: the scan found both known providers, and it found {implementors:?}"
    );
    let offenders: Vec<&String> = implementors
        .iter()
        .filter(|path| !PROVIDERS.contains(&path.as_str()))
        .collect();
    assert!(
        offenders.is_empty(),
        "production code implements `ModelProvider` outside {PROVIDERS:?}: {offenders:?}; a \
         provider whose name a clearance can carry is a provider every clearance check trusts"
    );
}

/// The readers' first two findings, as regressions: `ModelRegistry::promote`
/// and `get_mut` were public, so any holder of a registry could set a card's
/// stage. Both are private now; a `pub` on either is the door reopened. And
/// the registry's restart door is `readmit_on_journaled_admission`, called in
/// production only by
/// the kernel's log-backed readmission.
///
/// Mutations: make `fn promote` or `fn get_mut` `pub` again — the visibility
/// assertion fires; call `.readmit_on_journaled_admission(` in the deep
/// brain — it is named.
#[test]
fn no_public_registry_door_moves_a_card_into_production() {
    let registry = code(&qip_acceptance::read(REGISTRY));
    for name in ["promote", "get_mut"] {
        let definitions: Vec<usize> = token_offsets(&registry, name)
            .into_iter()
            .filter(|at| registry[..*at].trim_end().ends_with("fn"))
            .collect();
        assert_eq!(
            definitions.len(),
            1,
            "premise: the registry defines `fn {name}` once"
        );
        let line_start = registry[..definitions[0]].rfind('\n').map_or(0, |n| n + 1);
        let declaration = registry[line_start..definitions[0]].trim();
        assert_eq!(
            declaration, "fn",
            "`ModelRegistry::{name}` is declared `{declaration} {name}`: a visible `{name}` \
             lets any holder of a registry put a card into production with no clearance"
        );
    }
    let sources = production_sources();
    let readmitters: Vec<(String, usize)> = call_sites(&sources, "readmit_on_journaled_admission")
        .into_iter()
        .filter(|(path, _)| path != REGISTRY)
        .collect();
    assert_eq!(
        readmitters,
        vec![(ADMISSION_MINTER.to_string(), 1)],
        "`ModelRegistry::readmit_on_journaled_admission` is called in production code outside the kernel's \
         log-backed readmission"
    );
}

/// The vacuity guards: a proof nothing demands, or one a caller can obtain
/// without the constructor, protects nothing. The behavioural half is in
/// `qip-ai/tests/model_infrastructure.rs` and
/// `qip-kernel/tests/promotion_tests.rs`; this half holds the shapes those
/// tests cannot see — derives, field visibility, and the deep brain's order.
///
/// Mutations: derive `Clone` on either proof — the derive assertion fires,
/// and a `#[derive(Clone)]` line above the existing one fires the
/// every-attribute assertion that the nearest-line one passes;
/// make a field `pub` — the field assertion fires; promote in the deep brain
/// before testing — the order assertion fires; restore through
/// `self.registry.register(` — the restore assertion fires.
#[test]
fn the_proofs_cannot_be_copied_or_decoded_and_the_deep_brain_obtains_them() {
    let source = qip_acceptance::read(REGISTRY);
    let production = qip_acceptance::production_text(&source);
    for declaration in [
        "pub struct PromotionClearance {",
        "pub struct JournaledAdmission {",
    ] {
        let at = production
            .find(declaration)
            .unwrap_or_else(|| panic!("premise: the registry declares `{declaration}`"));
        let derive = production[..at]
            .lines()
            .rev()
            .find(|line| line.trim_start().starts_with("#[derive("))
            .expect("premise: the proof carries a derive");
        assert_eq!(
            derive.trim(),
            "#[derive(Debug, PartialEq, Eq)]",
            "`{declaration}` must not derive Clone, Default, Serialize or Deserialize: each \
             is a way to hold one the constructor did not hand out"
        );
        // The line above is the nearest `#[derive]` only. A second one, or
        // a `cfg_attr` derive, anywhere on the item derives as surely.
        let derived = derived_on_item(&source, declaration);
        assert_eq!(
            derived, PROOF_DERIVES,
            "`{declaration}` derives {derived:?} across all its attributes: anything beyond \
             Debug, PartialEq and Eq is a way to hold one the constructor did not hand out"
        );
        let body = at + declaration.len();
        let fields =
            &production[body..body + production[body..].find('}').expect("premise: a body")];
        assert!(
            fields.contains("artifact_digest: String"),
            "premise: the field list was read: {fields}"
        );
        assert!(
            token_offsets(fields, "pub").is_empty(),
            "a public field on a proof lets a caller relabel one: {fields}"
        );
    }

    let registry = code(&source);
    let promote = function_body(&registry, "promote_artifact");
    let demanded = token_offsets(promote, "clearances")
        .first()
        .copied()
        .expect("`promote_artifact` no longer reads the clearance it demands");
    let moved = promote
        .find("self.promote(")
        .expect("premise: `promote_artifact` moves the card through `promote`");
    assert!(
        demanded < moved,
        "`promote_artifact` moves the card before it reads the clearance"
    );

    let desk = code(&qip_acceptance::read(DEEP_BRAIN));
    let round = function_body(&desk, "shadow_round");
    let tested = round
        .find("test_model_and_student_for_promotion(")
        .expect("the deep brain no longer runs the promotion tests with the student");
    let promoted = round
        .find("promote_model_from(")
        .expect("the deep brain no longer promotes through the kernel");
    assert!(
        tested < promoted,
        "the deep brain promotes before it runs the promotion tests"
    );
    assert_eq!(
        calls(&desk, "promote_model_from"),
        1,
        "the deep brain promotes at a second site that this order check does not read"
    );
    let restore = function_body(&desk, "restore_registry");
    assert_eq!(
        calls(restore, "readmit_promoted_card"),
        1,
        "the deep brain's restore no longer readmits through the log"
    );
    assert!(
        !restore.contains("self.registry.register("),
        "the deep brain's restore registers a card without the log's admission"
    );
}

/// The trait each hand-written `impl … for <ty>` in `text` implements, by
/// its last path segment with generics stripped, for every `impl` whose
/// self type's last segment is `ty`; and how many trait impls were read.
fn trait_impls_for(text: &str, ty: &str) -> (Vec<String>, usize) {
    let last_segment = |path: &str| -> String {
        let path = path.split('<').next().unwrap_or(path);
        path.rsplit("::").next().unwrap_or(path).trim().to_string()
    };
    let mut found = Vec::new();
    let mut read = 0;
    for at in token_offsets(text, "impl") {
        let Some(open) = text[at..].find('{') else {
            continue;
        };
        let header = text[at + "impl".len()..at + open]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let header = header.split(" where ").next().unwrap_or(&header);
        let Some((implemented, self_type)) = header.rsplit_once(" for ") else {
            continue;
        };
        read += 1;
        if last_segment(self_type) != ty {
            continue;
        }
        let implemented = implemented.trim();
        // `impl<'de> Deserialize<'de> for …`: drop the impl's own generics.
        let implemented = if implemented.starts_with('<') {
            let mut depth = 0usize;
            let mut end = implemented.len();
            for (index, character) in implemented.char_indices() {
                match character {
                    '<' => depth += 1,
                    '>' => {
                        depth -= 1;
                        if depth == 0 {
                            end = index + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            implemented[end..].trim()
        } else {
            implemented
        };
        found.push(last_segment(implemented));
    }
    (found, read)
}

/// R12-MODEL-4021: the derive check above reads the nearest `#[derive]`
/// only, so a hand-written `impl Clone for PromotionClearance` or
/// `impl<'de> Deserialize<'de> for JournaledAdmission` anywhere in
/// production code would hand out a proof the constructor never minted and
/// pass it. Every trait implemented by hand for either proof, in any
/// production source, must be one that neither copies, defaults, converts
/// nor decodes one.
///
/// Mutations: add `impl Clone for PromotionClearance { … }` to the registry
/// — the allow-list assertion fires; add
/// `impl<'de> serde::Deserialize<'de> for JournaledAdmission` — likewise.
#[test]
fn no_hand_written_impl_copies_converts_or_decodes_a_proof() {
    const HARMLESS: [&str; 4] = ["Debug", "Display", "PartialEq", "Eq"];
    // Premise: the reader sees the shapes it must refuse.
    let fixture = "impl Clone for PromotionClearance {\n}\nimpl<'de> serde::Deserialize<'de> \
                   for qip_ai::registry::JournaledAdmission where X: Y {\n}\n";
    assert_eq!(
        trait_impls_for(fixture, "PromotionClearance").0,
        vec!["Clone".to_string()]
    );
    assert_eq!(
        trait_impls_for(fixture, "JournaledAdmission").0,
        vec!["Deserialize".to_string()]
    );
    let sources = production_sources();
    let mut read = 0;
    for ty in ["PromotionClearance", "JournaledAdmission"] {
        for (path, text) in &sources {
            let (traits, seen) = trait_impls_for(text, ty);
            read += seen;
            for implemented in traits {
                assert!(
                    HARMLESS.contains(&implemented.as_str()),
                    "{path} implements `{implemented}` for `{ty}` by hand; a proof that can be \
                     copied, defaulted, converted or decoded is held without the constructor"
                );
            }
        }
    }
    assert!(
        read > 100,
        "premise: the scan read the workspace's trait impls, and it read {read}"
    );
}

/// The traits a `#[derive(..)]` line names, each by its last path segment:
/// `#[derive(Clone, serde::Deserialize)]` names `Clone` and `Deserialize`.
fn derived_traits(derive: &str) -> Vec<String> {
    let inner = derive
        .trim()
        .strip_prefix("#[derive(")
        .and_then(|rest| rest.strip_suffix(")]"))
        .unwrap_or_else(|| panic!("not a derive line: {derive}"));
    inner
        .split(',')
        .map(|name| name.trim().rsplit("::").next().unwrap_or(name).to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

/// `text` split at its outermost commas, each part trimmed, empty parts
/// (a trailing comma) dropped.
fn top_level_parts(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (at, character) in text.char_indices() {
        match character {
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(text[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    parts.push(text[start..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

/// The arguments of `attribute` if it is `name(..)`: `derive(Clone, Debug)`
/// is `derive` with `Clone, Debug`. The attribute's path is compared by its
/// last segment, because `#[::core::prelude::v1::derive(Clone)]` derives as
/// surely as `#[derive(Clone)]`; `derive_more(..)` is not `derive`.
fn attribute_arguments<'a>(attribute: &'a str, name: &str) -> Option<&'a str> {
    let attribute = attribute.trim();
    let open = attribute.find('(')?;
    let path: String = attribute[..open].split_whitespace().collect();
    if path.rsplit("::").next() != Some(name) {
        return None;
    }
    attribute[open + 1..].trim_end().strip_suffix(')')
}

/// The traits one attribute derives, each by its last path segment: a
/// `derive(..)`, or a `cfg_attr(predicate, ..)` whose attributes derive —
/// read through, however deeply `cfg_attr` nests.
fn attribute_derives(attribute: &str) -> Vec<String> {
    if let Some(list) = attribute_arguments(attribute, "derive") {
        return top_level_parts(list)
            .into_iter()
            .map(|name| name.rsplit("::").next().unwrap_or(name).trim().to_string())
            .collect();
    }
    if let Some(arguments) = attribute_arguments(attribute, "cfg_attr") {
        return top_level_parts(arguments)
            .into_iter()
            .skip(1)
            .flat_map(attribute_derives)
            .collect();
    }
    Vec::new()
}

/// Every outer attribute on the item whose declaration begins at `at` in
/// `text`, in source order, each as written inside its `#[..]`. Read
/// backwards from the declaration over attributes, doc comments and block
/// comments, and stopped at anything else, so the previous item's
/// attributes are never read as this one's. Assumes
/// [`code`] text, so `//` comments are already gone and no bracket sits
/// inside a string literal.
fn outer_attributes(text: &str, at: usize) -> Vec<String> {
    let mut attributes = Vec::new();
    let mut rest = text[..at].trim_end();
    loop {
        if let Some(before) = rest.strip_suffix("*/") {
            let Some(open) = before.rfind("/*") else {
                break;
            };
            rest = before[..open].trim_end();
            continue;
        }
        if !rest.ends_with(']') {
            break;
        }
        let bytes = rest.as_bytes();
        let mut depth = 0usize;
        let mut open = None;
        for index in (0..bytes.len()).rev() {
            match bytes[index] {
                b']' => depth += 1,
                b'[' => {
                    depth -= 1;
                    if depth == 0 {
                        open = Some(index);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(open) = open.filter(|&open| open > 0 && bytes[open - 1] == b'#') else {
            break;
        };
        attributes.push(rest[open + 1..rest.len() - 1].to_string());
        rest = rest[..open - 1].trim_end();
    }
    attributes.reverse();
    attributes
}

/// Every trait derived on the item `declaration` opens in `source`: each
/// `#[derive(..)]` on it, however many and however spread among its other
/// attributes and doc comments, and each derive inside a `#[cfg_attr(..)]`.
fn derived_on_item(source: &str, declaration: &str) -> Vec<String> {
    let text = code(source);
    let at = text
        .find(declaration)
        .unwrap_or_else(|| panic!("premise: the source declares `{declaration}`"));
    outer_attributes(&text, at)
        .iter()
        .flat_map(|attribute| attribute_derives(attribute))
        .collect()
}

/// The whole derive list either promotion proof may carry.
const PROOF_DERIVES: [&str; 3] = ["Debug", "PartialEq", "Eq"];

/// The derives a deterministic witness, or a type holding one, may not
/// carry: each is a way to hold a witness the cost router did not hand out.
const WITNESS_FORBIDDEN_DERIVES: [&str; 4] = ["Clone", "Copy", "Default", "Deserialize"];

/// The members of `derived` in [`WITNESS_FORBIDDEN_DERIVES`].
fn forbidden_witness_derives(derived: &[String]) -> Vec<&String> {
    derived
        .iter()
        .filter(|name| WITNESS_FORBIDDEN_DERIVES.contains(&name.as_str()))
        .collect()
}

/// The `#[derive(..)]` line nearest above `at` among the attribute lines
/// directly above it in `production` — the read the witness check made
/// before [`derived_on_item`], kept so the fixtures can show it passing
/// what the item reader refuses.
fn nearest_derive_line(production: &str, at: usize) -> Option<&str> {
    production[..at]
        .lines()
        .rev()
        .take_while(|line| line.trim_start().starts_with("#["))
        .find(|line| line.trim_start().starts_with("#[derive("))
}

/// The derive reader on the shapes the nearest-`#[derive]` read missed:
/// a second `#[derive]` above the first, one above a doc comment, a
/// `cfg_attr` derive (nested, too), a derive named by its full path, and a
/// derive rustfmt wrapped across lines; and the previous item's derive,
/// which is not this item's. Then the refusal itself, on all six types the
/// two derive checks hold: a second `#[derive(Clone)]` line and a
/// `#[cfg_attr(.., derive(serde::Deserialize))]` on each, which the nearest
/// line passes and the item reader refuses.
///
/// The failure this prevents: the witness check read the one `#[derive]`
/// nearest the declaration, so `#[derive(Clone)]` written on its own line
/// above the existing derive, or `#[cfg_attr(feature = "x",
/// derive(Deserialize))]` anywhere on the item, made a gate that could be
/// copied or decoded and passed.
///
/// Mutations: read only the nearest `derive` attribute in
/// [`derived_on_item`] — the several-derives case and every refusal fixture
/// fail; drop the `cfg_attr` arm of [`attribute_derives`] — the `cfg_attr`
/// case loses `Default`; compare the attribute path whole in
/// [`attribute_arguments`] — the full-path case loses `Clone`.
#[test]
fn the_derive_reader_reads_every_derive_attribute_on_the_item() {
    // Each type the derive checks hold, with its real attribute stack.
    const HELD: [(&str, &str); 6] = [
        (
            "#[derive(Debug, PartialEq, Eq)]",
            "pub struct PromotionClearance {",
        ),
        (
            "#[derive(Debug, PartialEq, Eq)]",
            "pub struct JournaledAdmission {",
        ),
        (
            "#[derive(Debug, PartialEq, Serialize)]",
            "pub struct DeterministicRouting {",
        ),
        (
            "#[derive(Debug, PartialEq, Serialize)]\n#[serde(rename_all = \"snake_case\")]",
            "pub enum Routing {",
        ),
        (
            "#[derive(Debug, PartialEq, Serialize)]",
            "pub struct ReasonRouting {",
        ),
        (
            "#[derive(Debug, PartialEq, Eq)]",
            "pub struct DeterministicGate {",
        ),
    ];
    let shapes = [
        ("#[derive(Clone)]", "Clone"),
        (
            "#[cfg_attr(feature = \"serde\", derive(serde::Deserialize))]",
            "Deserialize",
        ),
    ];
    for (stack, declaration) in HELD {
        for (added, refused) in shapes {
            let fixture = format!("/// The type.\n{added}\n{stack}\n{declaration}\n}}\n");
            let production = qip_acceptance::production_text(&fixture);
            let at = production.find(declaration).expect("premise: declared");
            let nearest = nearest_derive_line(&production, at)
                .unwrap_or_else(|| panic!("premise: a derive above `{declaration}`"));
            let passed = derived_traits(nearest);
            assert!(
                forbidden_witness_derives(&passed).is_empty(),
                "premise: the nearest-derive read passed `{added}` on `{declaration}`: {passed:?}"
            );
            let derived = derived_on_item(&fixture, declaration);
            assert_eq!(
                forbidden_witness_derives(&derived),
                [refused],
                "`{added}` on `{declaration}` was not refused: {derived:?}"
            );
            assert_ne!(
                derived, PROOF_DERIVES,
                "`{added}` on `{declaration}` read as the proofs' allowed list"
            );
        }
    }

    let pathed = "#[::core::prelude::v1::derive(Clone)]\n#[derive(Debug)]\n\
                  pub struct DeterministicGate {\n}\n";
    assert_eq!(
        derived_on_item(pathed, "pub struct DeterministicGate {"),
        ["Clone", "Debug"]
    );
    assert!(
        derived_on_item(
            "#[derive_more(Clone)]\npub struct DeterministicGate {\n}\n",
            "pub struct DeterministicGate {"
        )
        .is_empty(),
        "an attribute whose name begins with `derive` was read as a derive"
    );
    let several = "#[derive(serde::Deserialize)]\n#[must_use]\n#[derive(Debug, PartialEq)]\n\
                   pub struct DeterministicGate {\n}\n";
    assert_eq!(
        derived_on_item(several, "pub struct DeterministicGate {"),
        ["Deserialize", "Debug", "PartialEq"]
    );
    let documented = "/// The witness.\n#[derive(Clone)]\n/// More on it.\n/* note */\n\
                      #[derive(Debug)]\npub struct DeterministicGate {\n}\n";
    assert_eq!(
        derived_on_item(documented, "pub struct DeterministicGate {"),
        ["Clone", "Debug"]
    );
    let conditional = "#[cfg_attr(feature = \"serde\", derive(serde::Deserialize, Default))]\n\
                       #[cfg_attr(test, cfg_attr(all(unix, not(miri)), derive(Clone)))]\n\
                       #[derive(Debug)]\npub struct DeterministicRouting {\n}\n";
    assert_eq!(
        derived_on_item(conditional, "pub struct DeterministicRouting {"),
        ["Deserialize", "Default", "Clone", "Debug"]
    );
    let wrapped = "#[derive(\n    Debug,\n    PartialEq,\n    Clone,\n)]\npub struct DeterministicGate {\n}\n";
    assert_eq!(
        derived_on_item(wrapped, "pub struct DeterministicGate {"),
        ["Debug", "PartialEq", "Clone"]
    );
    let neighbour = "#[derive(Clone, Default)]\npub struct Record;\n\n#[derive(Debug)]\n\
                     pub struct DeterministicGate {\n}\n";
    assert_eq!(
        derived_on_item(neighbour, "pub struct DeterministicGate {"),
        ["Debug"],
        "the previous item's derive was read as this one's"
    );
}

/// R12-RISK-3022 (e), ADR 0430: the deterministic gate every hard-limit
/// decision demands, and the routing whose `gate()` mints one, can be neither
/// decoded nor copied — not by derive, and not by a hand-written impl in any
/// production source — nor defaulted or converted into.
///
/// The failure this prevents: `qip_cost_router::DeterministicRouting`
/// derived `Deserialize` and `Clone`. A routing read off a wire or a journal
/// yielded `gate()` without `Router::determine` ever running, and the
/// one-minter scan (`architecture.rs`'s
/// `only_the_cost_router_mints_a_deterministic_gate`) could not see it,
/// because the mint it counts is the one inside `gate()`. Nothing in the
/// workspace decoded or copied one, so both derives were dropped rather than
/// split into a record.
///
/// Mutations: put `Deserialize` back on `DeterministicRouting`'s derive —
/// the derive assertion fires; add `impl Clone for DeterministicGate` to
/// `gate.rs` — the hand-impl assertion fires; add `#[derive(Clone)]` on its
/// own line above `DeterministicGate`'s derive, or
/// `#[cfg_attr(test, derive(Clone))]` above `DeterministicRouting`'s — the
/// derive assertion fires, where the nearest-derive read passed both; add
/// `#[derive(Clone)]` above `Routing`'s derive or `ReasonRouting`'s — the
/// derive assertion fires, where neither type was read before.
///
/// `Routing` and `ReasonRouting` hold a `DeterministicRouting` in a field or
/// an arm, so a derived `Clone` or `Deserialize` on either copies or decodes
/// the routing inside it; `rustc` refuses that while `DeterministicRouting`
/// itself has neither, which is why the derive half of this check holds all
/// four and the hand-impl half the two.
#[test]
fn the_deterministic_routing_and_its_gate_cannot_be_decoded_or_copied() {
    const WITNESSES: [(&str, &str, &str); 2] = [
        (
            "backend/crates/services/qip-cost-router/src/router.rs",
            "DeterministicRouting",
            "pub struct DeterministicRouting {",
        ),
        (
            "backend/crates/libs/qip-risk/src/gate.rs",
            "DeterministicGate",
            "pub struct DeterministicGate {",
        ),
    ];
    /// The types holding a `DeterministicRouting`, held to the same derives.
    const HOLDERS: [(&str, &str, &str); 2] = [
        (
            "backend/crates/services/qip-cost-router/src/router.rs",
            "Routing",
            "pub enum Routing {",
        ),
        (
            "backend/crates/runtime/qip-kernel/src/platform.rs",
            "ReasonRouting",
            "pub struct ReasonRouting {",
        ),
    ];
    /// The traits a hand-written impl may implement for either: none of them
    /// produces a value.
    const HARMLESS: [&str; 5] = ["Debug", "Display", "PartialEq", "Eq", "Serialize"];

    // Premise: the readers see the shapes they must refuse.
    assert_eq!(
        derived_traits("#[derive(Clone, Debug, serde::Deserialize)]"),
        ["Clone", "Debug", "Deserialize"]
    );
    let fixture = "impl Clone for DeterministicGate {\n}\nimpl<'de> serde::Deserialize<'de> \
                   for qip_cost_router::DeterministicRouting {\n}\n";
    assert_eq!(trait_impls_for(fixture, "DeterministicGate").0, ["Clone"]);
    assert_eq!(
        trait_impls_for(fixture, "DeterministicRouting").0,
        ["Deserialize"]
    );

    for (file, ty, declaration) in WITNESSES.into_iter().chain(HOLDERS) {
        let source = qip_acceptance::read(file);
        let production = qip_acceptance::production_text(&source);
        let at = production
            .find(declaration)
            .unwrap_or_else(|| panic!("premise: {file} declares `{declaration}`"));
        let derive = nearest_derive_line(&production, at)
            .unwrap_or_else(|| panic!("premise: `{ty}` carries a derive directly above it"));
        // Every derive on the item, not the nearest one alone: a second
        // `#[derive]` line or a `cfg_attr` derive was invisible to the read
        // above, which is kept as the premise that the item reader reads at
        // least what it did.
        let nearest = derived_traits(derive);
        let derived = derived_on_item(&source, declaration);
        assert!(
            nearest.iter().all(|name| derived.contains(name)),
            "premise: the item's derives {derived:?} hold the nearest derive's {nearest:?}"
        );
        assert!(
            derived.iter().any(|name| name == "Debug"),
            "premise: the derive was read: {derived:?}"
        );
        let refused = forbidden_witness_derives(&derived);
        assert!(
            refused.is_empty(),
            "`{ty}` derives {refused:?}: a {ty} that can be decoded, copied or defaulted is a \
             deterministic gate the cost router never determined (ADR 0430)"
        );
    }

    let sources = production_sources();
    let mut read = 0;
    for (_, ty, _) in WITNESSES {
        for (path, text) in &sources {
            let (traits, seen) = trait_impls_for(text, ty);
            read += seen;
            for implemented in traits {
                assert!(
                    HARMLESS.contains(&implemented.as_str()),
                    "{path} implements `{implemented}` for `{ty}` by hand; a witness that can be \
                     copied, defaulted, converted or decoded is held without the cost router"
                );
            }
        }
    }
    assert!(
        read > 100,
        "premise: the scan read the workspace's trait impls, and it read {read}"
    );
}

/// The crate a workspace source belongs to, from its path
/// (`backend/crates/<group>/<crate>/src/..`), or the path itself for a
/// fixture.
fn crate_of(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').collect();
    parts
        .iter()
        .position(|part| *part == "src")
        .and_then(|at| at.checked_sub(1))
        .map_or_else(|| path.to_string(), |at| parts[at].to_string())
}

/// Every production type that holds a deterministic witness, directly or
/// through another holder: a struct field, a tuple field or an enum arm
/// naming `DeterministicGate`, `DeterministicRouting` or a holder already
/// found, read to a fixed point. Each as `(name, path, offset of the item's
/// first token in that source's code text)`.
///
/// A holder is matched with its crate, not by its name alone: four crates
/// declare a `Routing`, and a name-only match read every type naming any of
/// them, and every type naming those, until most of the workspace was a
/// "holder". A body names a holder when the token appears and the body's
/// source is in the holder's crate or names that crate by path
/// (`qip_cost_router::`, or a `use` of it). The two witnesses are each
/// declared once, so they match by name.
fn witness_holders(sources: &[(String, String)]) -> Vec<(String, String, usize)> {
    // (name, crate) of every witness and holder found so far.
    let mut known: Vec<(String, Option<String>)> = vec![
        ("DeterministicGate".into(), None),
        ("DeterministicRouting".into(), None),
    ];
    let mut found: Vec<(String, String, usize)> = Vec::new();
    loop {
        let before = found.len();
        for (path, text) in sources {
            let here = crate_of(path);
            for keyword in ["struct", "enum"] {
                for at in token_offsets(text, keyword) {
                    let after = &text[at + keyword.len()..];
                    let name: String = after
                        .trim_start()
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if name.is_empty() || found.iter().any(|(n, p, _)| *n == name && p == path) {
                        continue;
                    }
                    // The body: from the first `{` or `(` to its match, or
                    // nothing for a unit struct ending at `;`.
                    let Some(open) = after.find(['{', '(', ';']) else {
                        continue;
                    };
                    if after.as_bytes()[open] == b';' {
                        continue;
                    }
                    let mut depth = 0usize;
                    let mut end = after.len();
                    for (index, character) in after[open..].char_indices() {
                        match character {
                            '{' | '(' => depth += 1,
                            '}' | ')' => {
                                depth = depth.saturating_sub(1);
                                if depth == 0 {
                                    end = open + index;
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    let body = &after[open..end];
                    let holds = known.iter().any(|(witness, owner)| {
                        !token_offsets(body, witness).is_empty()
                            && owner.as_ref().is_none_or(|owner| {
                                *owner == here
                                    || text.contains(&format!("{}::", owner.replace('-', "_")))
                            })
                    });
                    if !holds {
                        continue;
                    }
                    // Walk back over a visibility to the item's start, so the
                    // attributes read are the ones on this item.
                    let mut start = at;
                    let head = text[..start].trim_end();
                    if head.ends_with("pub") {
                        start = head.len() - "pub".len();
                    } else if head.ends_with(')')
                        && let Some(open) = head.rfind("pub(")
                    {
                        start = open;
                    }
                    found.push((name.clone(), path.clone(), start));
                    if !known.iter().any(|(n, _)| *n == name) {
                        known.push((name, Some(here.clone())));
                    }
                }
            }
        }
        if found.len() == before {
            break;
        }
    }
    found
}

/// R12-RISK-3022 (e): the copy-and-decode refusal for every type that holds
/// a witness, found by what it holds rather than from a hand-kept list.
///
/// The failure this prevents: `the_deterministic_routing_and_its_gate_cannot_be_decoded_or_copied`
/// reads the derives of four named types and the hand-written impls of two.
/// A hand-written `impl Clone for Routing`, or for `ReasonRouting`, in the
/// crate that can see the routing's fields, builds a second routing the
/// cost router never determined, and nothing read it; nor would a new
/// struct holding a gate be read until somebody added its name to the list
/// (round-82 note on the register: "the hand-impl scan covers only
/// DeterministicGate and DeterministicRouting").
///
/// Mutations: `impl Clone for Routing` in router.rs, `impl Default for
/// ReasonRouting` in platform.rs, and a new `pub struct Held { gate:
/// DeterministicGate }` deriving `Clone` — each fires.
#[test]
fn no_type_holding_a_deterministic_witness_can_be_copied_defaulted_or_decoded() {
    /// The traits that make a second value of a type: a copy, a default, a
    /// conversion or a decode. A holder is an ordinary type that implements
    /// behaviour (`Handler`, `Drop`, `Display`), so the witnesses' allow-list
    /// would refuse what is harmless; a deny-list of every trait that
    /// produces a `Self` is the property instead.
    const VALUE_PRODUCING: [&str; 9] = [
        "Clone",
        "Copy",
        "Default",
        "Deserialize",
        "DeserializeOwned",
        "From",
        "TryFrom",
        "FromStr",
        "FromIterator",
    ];

    // Premise: the discovery reads a field, a tuple arm and a holder of a
    // holder, and not a type that merely names one in a method.
    let fixture = vec![(
        "fixture.rs".to_string(),
        "pub struct A { gate: DeterministicGate }\n\
         pub enum B { Routed(DeterministicRouting), None }\n\
         pub(crate) struct C { inner: Option<B> }\n\
         struct D { name: String }\n\
         impl D { fn f(&self, g: &DeterministicGate) {} }\n"
            .to_string(),
    )];
    let names: Vec<String> = witness_holders(&fixture)
        .into_iter()
        .map(|(n, _, _)| n)
        .collect();
    assert_eq!(names, ["A", "B", "C"], "premise: the holder discovery");

    let sources = production_sources();
    let holders = witness_holders(&sources);
    let names: std::collections::BTreeSet<&str> =
        holders.iter().map(|(n, _, _)| n.as_str()).collect();
    // The two witnesses themselves are held by
    // `the_deterministic_routing_and_its_gate_cannot_be_decoded_or_copied`;
    // this test reads what holds them.
    for expected in ["Routing", "ReasonRouting", "Platform"] {
        assert!(
            names.contains(expected),
            "premise: `{expected}` is found as a holder of a witness; found {names:?}"
        );
    }

    for (name, path, start) in &holders {
        let text = &sources
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, t)| t)
            .unwrap_or_else(|| panic!("premise: {path} was read"));
        let derived: Vec<String> = outer_attributes(text, *start)
            .iter()
            .flat_map(|attribute| attribute_derives(attribute))
            .collect();
        let refused = forbidden_witness_derives(&derived);
        assert!(
            refused.is_empty(),
            "{path}: `{name}` holds a deterministic witness and derives {refused:?}; a copy, \
             default or decode of it is a gate the cost router never determined (ADR 0430)"
        );
    }
    let mut read = 0;
    for (name, home, _) in &holders {
        let owner = crate_of(home);
        for (path, text) in &sources {
            // An impl for a holder can only be written in its own crate
            // (the orphan rule refuses a foreign impl of a foreign trait,
            // and every trait refused here is foreign), so an impl in
            // another crate is for a different type of the same name.
            if crate_of(path) != owner {
                continue;
            }
            let (traits, seen) = trait_impls_for(text, name);
            read += seen;
            for implemented in traits {
                assert!(
                    !VALUE_PRODUCING.contains(&implemented.as_str()),
                    "{path} implements `{implemented}` for `{name}` by hand, and `{name}` holds \
                     a deterministic witness; a copy, default, conversion or decode of it is a \
                     gate the cost router never determined (ADR 0430)"
                );
            }
        }
    }
    assert!(
        read > 100,
        "premise: the scan read the workspace's trait impls, and it read {read}"
    );
}

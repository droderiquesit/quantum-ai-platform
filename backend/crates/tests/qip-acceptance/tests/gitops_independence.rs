//! R12-RES-9176: running workloads outlive the GitOps management plane.
//!
//! On the loss of Argo CD, Kargo or the control-plane cluster a Cloud Run
//! service keeps serving only if nothing in its own configuration reaches
//! those controllers. A service whose env, label, mount or image names the
//! plane, or a Terraform module block that makes the service depend on the
//! cluster, turns "reconciliation pauses" into "the service breaks".
//!
//! The first version of this suite was a token list over four hand-picked
//! spellings, and two readers broke it in minutes: `gitops-gateway`, a `#`
//! that leads a line *inside* a YAML block scalar (a value, not a comment),
//! a `.tpl` file, and `infrastructure/terraform/catalogue.tf`, where
//! `module "cloud_run"` is wired and a `depends_on` on the control-plane
//! module passed. So the scan is now structural:
//!
//! * YAML is read for what is a comment and what is a value (block scalars
//!   keep every line), split into documents, and classified by `kind`. A
//!   kind this suite has not classified refuses, so a new Cloud Run kind
//!   cannot be added unread. Cloud Run kinds and every Kustomization are
//!   scanned.
//! * HCL is lexed, not grepped: comments are dropped, interpolation is code,
//!   and every reference chain and string literal in a Cloud Run module's
//!   files, and in the attributes of every root `module` block that
//!   instantiates one (followed through `local.*`), is tested. The plane's
//!   modules are *derived* from `source` (any module whose source directory
//!   starts with `gitops`), so a renamed instance is still the plane.
//! * Every file under a Cloud Run module directory is read, whatever its
//!   extension; a file kind this suite cannot parse is read raw, which can
//!   only over-refuse. Markdown is prose and is skipped.
//! * What names the plane is a word rule (a word that starts `argo`,
//!   `kargo`, `gitops`, `kcc`, `gke`, ...; `control plane`; the Google
//!   container and fleet APIs), not a list of spellings.
//!
//! The one sanctioned reference is the reconciler's service account as the
//! deployer: `deployer_present` and `deployer_service_account` on the
//! `cloud_run` module. That is an IAM `actAs` grant at create time; the
//! account is a Terraform resource, not the cluster, and the service keeps
//! serving without it. The exception is exact, and the suite asserts it is
//! still live so a stale exemption cannot linger.
//!
//! What this does not prove: that a service serves while Argo is scaled to
//! zero. That is `scripts/game-day/gitops-plane-loss.mjs`, specified in
//! `docs/ops/game-days/gitops-plane-loss.md`, which needs a deployment.

use qip_acceptance::{files_with_extension, read, repository_root};
use std::collections::{BTreeMap, BTreeSet};

const ENVIRONMENTS: [&str; 4] = ["dev", "test", "stage", "prod"];
const TERRAFORM_ROOT: &str = "infrastructure/terraform";

/// The only attributes of a root module block allowed to reach the plane.
const SANCTIONED: [&str; 2] = ["deployer_present", "deployer_service_account"];

// ---------------------------------------------------------------- the word rule

/// The plane word in `text`, if any. A word rule, not a spelling list: the
/// text is split on everything that is not a letter or digit, and a word
/// that *starts* with a plane stem is the plane (`gitops-gateway`,
/// `argocd`, `kargo`, `KCC_...`).
fn plane_word(text: &str) -> Option<String> {
    let lowered = text.to_lowercase();
    for fragment in [
        "google_container_",
        "google_gke",
        "container.googleapis.com",
        "gkehub",
        "connectgateway",
        "control-plane",
        "control_plane",
        "controlplane",
    ] {
        if lowered.contains(fragment) {
            return Some(fragment.to_string());
        }
    }
    let words: Vec<&str> = lowered
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    for (index, word) in words.iter().enumerate() {
        for stem in ["argo", "kargo", "gitops", "kcc", "gke", "cnrm"] {
            if word.starts_with(stem) {
                return Some((*word).to_string());
            }
        }
        if *word == "control" && words.get(index + 1) == Some(&"plane") {
            return Some("control plane".to_string());
        }
    }
    None
}

// ---------------------------------------------------------------- YAML

fn is_block_header(line: &str) -> bool {
    let Some(last) = line.split_whitespace().last() else {
        return false;
    };
    let mut chars = last.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if first != '|' && first != '>' {
        return false;
    }
    let rest: Vec<char> = chars.collect();
    rest.len() <= 2 && rest.iter().all(|c| matches!(c, '+' | '-' | '0'..='9'))
}

/// `line` without a trailing ` # comment`. A quote that is never closed keeps
/// the rest of the line, which can only over-read.
fn strip_trailing_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    let mut previous = ' ';
    for (at, c) in line.char_indices() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None => {
                if (c == '"' || c == '\'') && matches!(previous, ' ' | ':' | '-' | '[' | ',' | '{')
                {
                    quote = Some(c);
                } else if c == '#' && (previous == ' ' || previous == '\t') {
                    return line[..at].trim_end();
                }
            }
        }
        previous = c;
    }
    line
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The text of a YAML file with comments removed and every value kept. A
/// line that begins `#` is a comment, except inside a block scalar, where it
/// is a value and is the reason this exists.
fn yaml_live_text(text: &str) -> String {
    let mut out = Vec::new();
    let mut block_indent: Option<usize> = None;
    for line in text.lines() {
        if let Some(header) = block_indent {
            if line.trim().is_empty() || indent_of(line) > header {
                out.push(line.to_string());
                continue;
            }
            block_indent = None;
        }
        if line.trim_start().starts_with('#') {
            continue;
        }
        let live = strip_trailing_comment(line);
        if is_block_header(live) {
            block_indent = Some(indent_of(live));
        }
        out.push(live.to_string());
    }
    out.join("\n")
}

fn yaml_documents(live: &str) -> Vec<String> {
    let mut documents = vec![String::new()];
    for line in live.lines() {
        if line.trim_end() == "---" {
            documents.push(String::new());
        } else if let Some(current) = documents.last_mut() {
            current.push_str(line);
            current.push('\n');
        }
    }
    documents
        .into_iter()
        .filter(|d| !d.trim().is_empty())
        .collect()
}

fn unquote(value: &str) -> String {
    value
        .trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .to_string()
}

/// A top-level scalar of a document: `kind`, `apiVersion`.
fn yaml_top(document: &str, key: &str) -> Option<String> {
    let prefix = format!("{key}:");
    document
        .lines()
        .find_map(|line| line.strip_prefix(&prefix).map(unquote))
}

/// What a Cloud Run service's own configuration is: the document less the
/// reconciler directives. `cnrm.cloud.google.com/...` annotations and the
/// `*.cnrm.cloud.google.com` apiVersion tell Config Connector what to do with
/// the object; they are not carried to the service.
fn service_configuration(document: &str) -> String {
    document
        .replace("cnrm.cloud.google.com/", "")
        .replace(".cnrm.cloud.google.com", "")
}

/// Kinds under `gitops/envs` that run in the cluster or configure the
/// control plane's own hooks. They name Argo on purpose and are not Cloud Run.
const CLUSTER_KINDS: [&str; 6] = [
    "Job",
    "ServiceAccount",
    "Role",
    "RoleBinding",
    "ConfigMap",
    "IAMPolicyMember",
];
const CLOUD_RUN_KINDS: [&str; 2] = ["RunService", "RunJob"];
const DELETION_POLICY: &str = "cnrm.cloud.google.com/deletion-policy";

struct Manifest {
    path: String,
    kind: String,
    document: String,
}

fn read_absolute(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|error| panic!("cannot read {path}: {error}"))
}

/// Every document under `gitops/envs/<env>/`, any YAML extension, comment-free.
fn env_documents() -> Vec<Manifest> {
    let mut found = Vec::new();
    for environment in ENVIRONMENTS {
        let directory = format!("infrastructure/gitops/envs/{environment}");
        for extension in ["yaml", "yml"] {
            for path in files_with_extension(&directory, extension) {
                let relative = path.display().to_string();
                let live = yaml_live_text(&read_absolute(&relative));
                for document in yaml_documents(&live) {
                    let kind = yaml_top(&document, "kind").unwrap_or_default();
                    found.push(Manifest {
                        path: relative.clone(),
                        kind,
                        document,
                    });
                }
            }
        }
    }
    found
}

fn kustomization_without_resources(document: &str) -> String {
    let mut out = Vec::new();
    let mut in_resources = false;
    for line in document.lines() {
        if let Some(rest) = line.strip_prefix("resources:") {
            // Only a block list swallows the lines after the header. A flow
            // list or scalar is refused by `resources_inline_findings`, and
            // must not hide the lines below it from the plane-word scan.
            in_resources = rest.trim().is_empty();
            continue;
        }
        if in_resources && (line.starts_with('-') || line.starts_with(' ')) {
            continue;
        }
        in_resources = false;
        out.push(line);
    }
    out.join("\n")
}

/// A `resources:` line with an inline value, such as a flow list
/// (`resources: [a.yaml, b.yaml]`) or a scalar. The scan reads only the block
/// list form, so any other value is refused rather than parsed by rules that
/// could disagree with the cluster. A flow list holding a remote or `../`
/// base is the same refusal: no such document passes as clean.
fn resources_inline_findings(document: &str) -> Vec<String> {
    document
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("resources:")?.trim();
            (!rest.is_empty()).then(|| {
                format!(
                    "lists `resources:` with an inline value `{rest}`; only a block list of sibling \
                     .yaml/.yml files is admitted"
                )
            })
        })
        .collect()
}

/// Every file under `gitops/envs/<env>/`, whatever its extension, relative to
/// the repository. `files_with_extension` cannot be used to enumerate: a
/// reader put a `.json` RunService in the directory, listed it under the
/// Kustomization's `resources` (kustomize loads JSON), and every scan here
/// passed because only `.yaml` and `.yml` were ever opened.
fn env_files(environment: &str) -> Vec<String> {
    let root = repository_root();
    let mut found = Vec::new();
    let mut stack = vec![root.join(format!("infrastructure/gitops/envs/{environment}"))];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                found.push(
                    path.strip_prefix(&root)
                        .unwrap_or(&path)
                        .display()
                        .to_string(),
                );
            }
        }
    }
    found.sort();
    found
}

/// Files this suite cannot read as YAML. An environment directory holds
/// manifests only; a file of any other kind is refused rather than skipped,
/// because a skipped file is a document no scan here ever saw.
fn unreadable_env_files(files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|f| !(f.ends_with(".yaml") || f.ends_with(".yml")))
        .map(|f| format!("{f} is not a .yaml or .yml file, so no scan here reads it"))
        .collect()
}

/// The block-list `resources:` entries of a Kustomization document.
fn kustomization_resources(document: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut in_resources = false;
    for line in document.lines() {
        if line.starts_with("resources:") {
            in_resources = true;
            continue;
        }
        if in_resources {
            if let Some(entry) = line.trim_start().strip_prefix('-') {
                found.push(unquote(entry));
                continue;
            }
            if line.starts_with(' ') || line.trim().is_empty() {
                continue;
            }
            in_resources = false;
        }
    }
    found
}

/// A Kustomization may list only sibling YAML files. A directory, a remote
/// base, a `../` path or a non-YAML file would pull in documents this suite
/// never opened.
fn resource_findings(manifest: &Manifest) -> Vec<String> {
    let mut findings: Vec<String> = resources_inline_findings(&manifest.document)
        .into_iter()
        .map(|why| format!("{} {why}", manifest.path))
        .collect();
    findings.extend(
        kustomization_resources(&manifest.document)
            .into_iter()
            .filter(|r| {
                r.contains('/')
                    || r.contains(':')
                    || !(r.ends_with(".yaml") || r.ends_with(".yml"))
            })
            .map(|r| {
                format!(
                    "{} lists resource `{r}`, which is not a sibling .yaml/.yml file this suite reads",
                    manifest.path
                )
            }),
    );
    findings
}

/// The values of annotation `key` under the document's own
/// `metadata.annotations`, read by indentation. A text search for the line
/// cannot tell the real annotation from a block scalar, another key or a
/// second copy that merely contains it; a reader masked a real `delete`
/// behind a decoy `abandon` that way. More than one value is returned as
/// more than one, so a duplicated key or a second `annotations:` block is
/// not read as its first copy, and the caller's exact `["abandon"]` check
/// refuses it. A nested `metadata:` or a nested `annotations:` belongs to
/// another object, not to this document's metadata, and is not read: a
/// service whose only policy sits in such a place reads as having none and
/// fails closed.
fn metadata_annotation(document: &str, key: &str) -> Vec<String> {
    let lines: Vec<&str> = document.lines().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if lines[at].trim_end() != "metadata:" {
            at += 1;
            continue;
        }
        // The block ends at the next non-empty line at column 0.
        let start = at + 1;
        let mut end = start;
        while end < lines.len() {
            if !lines[end].trim().is_empty() && indent_of(lines[end]) == 0 {
                break;
            }
            end += 1;
        }
        // A direct child of this metadata block sits at the first non-empty
        // line's indent. Any `annotations:` at that same indent is the
        // document's own; one indented deeper is a nested object's and is
        // deliberately not read.
        if let Some(child_indent) = lines[start..end]
            .iter()
            .find(|line| !line.trim().is_empty())
            .map(|line| indent_of(line))
        {
            let mut index = start;
            while index < end {
                let line = lines[index];
                if indent_of(line) == child_indent && line.trim() == "annotations:" {
                    let mut entry_indent = None;
                    for entry in &lines[index + 1..end] {
                        if entry.trim().is_empty() {
                            continue;
                        }
                        let indent = indent_of(entry);
                        if indent <= child_indent {
                            break;
                        }
                        let expected = *entry_indent.get_or_insert(indent);
                        if indent != expected {
                            continue;
                        }
                        if let Some((name, value)) = entry.trim().split_once(':')
                            && unquote(name) == key
                        {
                            found.push(unquote(value));
                        }
                    }
                }
                index += 1;
            }
        }
        at = end;
    }
    found
}

/// Findings in one environment document, by its kind.
/// Any backslash in the live text of a Cloud Run service or of what a
/// kustomization adds to one. A YAML double-quoted scalar decodes `\x61`,
/// `\u0061`, `\U00000061` and a backslash before a line break into the
/// characters they name, so `"\x61rgocd"` is `argocd` to the cluster and a
/// run of letters the word rule never sees in the file. Decoding every form
/// correctly is wider than it looks (the three code-point widths, the
/// single-letter escapes, `\N`, `\_`, and the folding of a continued line),
/// and a decoder that is wrong in one form reopens the hole. No committed
/// service needs a backslash, so none is admitted: the scan refuses the
/// escape rather than reading it. Block scalars, where a backslash is a
/// literal, are refused too, which can only over-refuse.
fn escape_finding(manifest: &Manifest, text: &str) -> Option<String> {
    text.contains('\\').then(|| {
        format!(
            "{} ({}) holds a backslash; a YAML escape can spell a plane word the word rule does \
             not see, so no backslash is admitted in what a Cloud Run service is configured with",
            manifest.path, manifest.kind
        )
    })
}

fn manifest_findings(manifest: &Manifest) -> Vec<String> {
    if CLOUD_RUN_KINDS.contains(&manifest.kind.as_str()) {
        let configuration = service_configuration(&manifest.document);
        let mut findings: Vec<String> = escape_finding(manifest, &configuration)
            .into_iter()
            .collect();
        findings.extend(
            plane_word(&configuration)
                .map(|word| format!("{} ({}) names `{word}`", manifest.path, manifest.kind)),
        );
        return findings;
    }
    if manifest.kind == "Kustomization" {
        // A `commonLabels`, `labels` or `patches` entry here lands on every
        // RunService it builds. Only `resources` names the hook files, which
        // are the plane's by design.
        let rest = kustomization_without_resources(&manifest.document);
        let mut findings: Vec<String> = plane_word(&rest)
            .map(|word| format!("{} (Kustomization) names `{word}`", manifest.path))
            .into_iter()
            .collect();
        findings.extend(escape_finding(manifest, &rest));
        findings.extend(resource_findings(manifest));
        return findings;
    }
    if CLUSTER_KINDS.contains(&manifest.kind.as_str()) {
        return Vec::new();
    }
    vec![format!(
        "{} holds a document of kind `{}` this suite has not classified as a cluster kind or a Cloud Run kind",
        manifest.path, manifest.kind
    )]
}

// ---------------------------------------------------------------- HCL

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Punct(char),
    Newline,
}

struct Lexer {
    chars: Vec<char>,
    at: usize,
    out: Vec<Tok>,
}

impl Lexer {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.at + offset).copied()
    }

    /// Lex code. Inside an interpolation (`stop_at_close`) it returns at the
    /// `}` that closes it; tokens are emitted inline either way.
    fn code(&mut self, stop_at_close: bool) {
        let mut depth = 0usize;
        while let Some(c) = self.peek(0) {
            match c {
                '\n' => {
                    self.at += 1;
                    if !stop_at_close {
                        self.out.push(Tok::Newline);
                    }
                }
                ' ' | '\t' | '\r' => self.at += 1,
                '#' => self.skip_line(),
                '/' if self.peek(1) == Some('/') => self.skip_line(),
                '/' if self.peek(1) == Some('*') => {
                    self.at += 2;
                    while self.at < self.chars.len()
                        && !(self.peek(0) == Some('*') && self.peek(1) == Some('/'))
                    {
                        self.at += 1;
                    }
                    self.at += 2;
                }
                '"' => {
                    self.at += 1;
                    self.template(Some('"'), None);
                }
                '<' if self.peek(1) == Some('<') => self.heredoc(),
                '{' => {
                    depth += 1;
                    self.out.push(Tok::Punct('{'));
                    self.at += 1;
                }
                '}' => {
                    if stop_at_close && depth == 0 {
                        self.at += 1;
                        return;
                    }
                    depth = depth.saturating_sub(1);
                    self.out.push(Tok::Punct('}'));
                    self.at += 1;
                }
                c if c.is_ascii_alphanumeric() || c == '_' => {
                    let start = self.at;
                    while self
                        .peek(0)
                        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
                    {
                        self.at += 1;
                    }
                    let word: String = self.chars[start..self.at].iter().collect();
                    self.out.push(Tok::Ident(word));
                }
                other => {
                    self.out.push(Tok::Punct(other));
                    self.at += 1;
                }
            }
        }
    }

    fn skip_line(&mut self) {
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.at += 1;
        }
    }

    /// A quoted string or heredoc body: literal text becomes one `Str`,
    /// `${...}` and `%{...}` become code tokens in place.
    fn template(&mut self, quote: Option<char>, terminator: Option<&str>) {
        let mut literal = String::new();
        while let Some(c) = self.peek(0) {
            if let Some(q) = quote {
                if c == q {
                    self.at += 1;
                    break;
                }
                if c == '\\' {
                    self.at += 2;
                    continue;
                }
            }
            if let Some(end) = terminator {
                let at_line_start = self.at == 0 || self.chars[self.at - 1] == '\n';
                if at_line_start {
                    let rest: String = self.chars[self.at..]
                        .iter()
                        .take_while(|c| **c != '\n')
                        .collect();
                    if rest.trim() == end {
                        self.at += rest.chars().count();
                        break;
                    }
                }
            }
            if (c == '$' || c == '%') && self.peek(1) == Some('{') {
                if !literal.is_empty() {
                    self.out.push(Tok::Str(std::mem::take(&mut literal)));
                }
                self.at += 2;
                self.code(true);
                continue;
            }
            literal.push(c);
            self.at += 1;
        }
        if !literal.is_empty() {
            self.out.push(Tok::Str(literal));
        }
    }

    fn heredoc(&mut self) {
        self.at += 2;
        if self.peek(0) == Some('-') {
            self.at += 1;
        }
        let start = self.at;
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.at += 1;
        }
        let marker: String = self.chars[start..self.at].iter().collect();
        self.at += 1;
        let marker = marker.trim().to_string();
        self.template(None, Some(&marker));
    }
}

fn lex(text: &str) -> Vec<Tok> {
    let mut lexer = Lexer {
        chars: text.chars().collect(),
        at: 0,
        out: Vec::new(),
    };
    lexer.code(false);
    lexer.out
}

/// Every reference chain, with its attributes: `module.gitops_control_plane.kcc_...`.
/// Index brackets are skipped over. A bare identifier that is an attribute
/// name (`name = ...`) is not a reference.
fn chains(tokens: &[Tok]) -> Vec<String> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let preceded_by_dot = i > 0 && tokens[i - 1] == Tok::Punct('.');
        let Tok::Ident(root) = &tokens[i] else {
            i += 1;
            continue;
        };
        if preceded_by_dot {
            i += 1;
            continue;
        }
        let mut text = root.clone();
        let mut j = i + 1;
        loop {
            match (tokens.get(j), tokens.get(j + 1)) {
                (Some(Tok::Punct('.')), Some(Tok::Ident(next))) => {
                    text.push('.');
                    text.push_str(next);
                    j += 2;
                }
                (Some(Tok::Punct('[')), _) => {
                    let mut depth = 0;
                    while let Some(token) = tokens.get(j) {
                        match token {
                            Tok::Punct('[') => depth += 1,
                            Tok::Punct(']') => {
                                depth -= 1;
                                if depth == 0 {
                                    j += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                        j += 1;
                    }
                }
                _ => break,
            }
        }
        let is_key =
            tokens.get(j) == Some(&Tok::Punct('=')) && tokens.get(j + 1) != Some(&Tok::Punct('='));
        if !is_key && text.contains('.') {
            found.push(text);
        }
        i = j.max(i + 1);
    }
    found
}

fn strings(tokens: &[Tok]) -> Vec<&str> {
    tokens
        .iter()
        .filter_map(|t| match t {
            Tok::Str(s) => Some(s.as_str()),
            _ => None,
        })
        .collect()
}

#[derive(Debug)]
struct Block {
    kind: String,
    labels: Vec<String>,
    body: Vec<Tok>,
}

/// The blocks at depth zero of a file: `module "x" { ... }`.
fn blocks(tokens: &[Tok]) -> Vec<Block> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if let Tok::Ident(kind) = &tokens[i] {
            let mut j = i + 1;
            let mut labels = Vec::new();
            while let Some(Tok::Str(s)) = tokens.get(j) {
                labels.push(s.clone());
                j += 1;
            }
            if tokens.get(j) == Some(&Tok::Punct('{')) {
                let mut depth = 0;
                let start = j + 1;
                while let Some(token) = tokens.get(j) {
                    match token {
                        Tok::Punct('{') => depth += 1,
                        Tok::Punct('}') => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    j += 1;
                }
                found.push(Block {
                    kind: kind.clone(),
                    labels,
                    body: tokens[start..j.min(tokens.len())].to_vec(),
                });
                i = j + 1;
                continue;
            }
        }
        while i < tokens.len() && tokens[i] != Tok::Newline {
            i += 1;
        }
        i += 1;
    }
    found
}

/// A block body's top-level items as (attribute name or `(x block)`, tokens).
fn attributes(body: &[Tok]) -> Vec<(String, Vec<Tok>)> {
    let mut items: Vec<Vec<Tok>> = Vec::new();
    let mut current: Vec<Tok> = Vec::new();
    let mut depth = 0i32;
    for token in body {
        match token {
            Tok::Punct('{' | '[' | '(') => depth += 1,
            Tok::Punct('}' | ']' | ')') => depth -= 1,
            _ => {}
        }
        if *token == Tok::Newline && depth <= 0 {
            if !current.is_empty() {
                items.push(std::mem::take(&mut current));
            }
        } else if *token != Tok::Newline {
            current.push(token.clone());
        }
    }
    if !current.is_empty() {
        items.push(current);
    }
    items
        .into_iter()
        .map(|item| match (item.first(), item.get(1)) {
            (Some(Tok::Ident(name)), Some(Tok::Punct('='))) => (name.clone(), item[2..].to_vec()),
            (Some(Tok::Ident(name)), _) => (format!("({name} block)"), item.clone()),
            _ => ("(expression)".to_string(), item.clone()),
        })
        .collect()
}

/// Findings in a token stream wherever it is read in full: every string
/// literal and every reference chain, tested by the word rule and against the
/// plane modules derived from `source`.
fn hcl_findings(tokens: &[Tok], plane_modules: &BTreeSet<String>) -> Vec<String> {
    let mut found = Vec::new();
    for literal in strings(tokens) {
        if let Some(word) = plane_word(literal) {
            found.push(format!("string `{}` names `{word}`", literal.trim()));
        }
    }
    for chain in chains(tokens) {
        let module_hit = chain
            .strip_prefix("module.")
            .map(|rest| rest.split('.').next().unwrap_or(""))
            .is_some_and(|m| plane_modules.contains(m));
        if let Some(word) = plane_word(&chain) {
            found.push(format!("reference `{chain}` names `{word}`"));
        } else if module_hit {
            found.push(format!("reference `{chain}` reaches a plane module"));
        }
    }
    found
}

// ---------------------------------------------------------------- the tree

type Attributes = Vec<(String, Vec<Tok>)>;

fn root_terraform() -> Vec<(String, Vec<Tok>)> {
    files_with_extension(TERRAFORM_ROOT, "tf")
        .into_iter()
        .filter(|p| p.parent().is_some_and(|d| d.ends_with("terraform")))
        .map(|p| {
            let path = p.display().to_string();
            let tokens = lex(&read_absolute(&path));
            (path, tokens)
        })
        .collect()
}

fn source_directory(tokens: &[Tok]) -> Option<String> {
    strings(tokens)
        .first()
        .and_then(|s| s.trim_end_matches('/').rsplit('/').next())
        .map(str::to_string)
}

/// The module that holds the Cloud Run workload catalogue's identity and
/// grants. It no longer declares the service (ADR 0036 decision 5: the
/// service is a `RunService` manifest), so it cannot be found by what it
/// declares and is named.
const WORKLOAD_MODULE: &str = "cloudrun";

/// Resource types that *are* a Cloud Run service or job. `iap-run` declares
/// only `google_cloud_run_v2_service_iam_member`, the invoker binding for the
/// IAP door in front of a service; it is that door, not the service's own
/// configuration, and is not matched.
const CLOUD_RUN_RESOURCES: [&str; 3] = [
    "google_cloud_run_v2_service",
    "google_cloud_run_v2_job",
    "google_cloud_run_service",
];

/// `modules/cloudrun` plus every module that declares a Cloud Run service or job.
fn cloud_run_module_directories() -> Vec<String> {
    let mut found = BTreeSet::new();
    found.insert(format!("{TERRAFORM_ROOT}/modules/{WORKLOAD_MODULE}"));
    let root = repository_root();
    for path in files_with_extension(&format!("{TERRAFORM_ROOT}/modules"), "tf") {
        let display = path.display().to_string();
        if display.contains("/.terraform/") {
            continue;
        }
        let declares = blocks(&lex(&read_absolute(&display))).iter().any(|b| {
            b.kind == "resource"
                && b.labels
                    .first()
                    .is_some_and(|l| CLOUD_RUN_RESOURCES.contains(&l.as_str()))
        });
        if declares {
            let relative = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .display()
                .to_string();
            let module_dir: Vec<&str> = relative.split('/').take(4).collect();
            found.insert(module_dir.join("/"));
        }
    }
    found.into_iter().collect()
}

/// Module label -> (source directory name, attributes), for every root `module` block.
fn root_modules(files: &[(String, Vec<Tok>)]) -> BTreeMap<String, (String, Attributes)> {
    let mut modules = BTreeMap::new();
    for (_, tokens) in files {
        for block in blocks(tokens) {
            if block.kind != "module" {
                continue;
            }
            let items = attributes(&block.body);
            let source = items
                .iter()
                .find(|(n, _)| n == "source")
                .and_then(|(_, t)| source_directory(t))
                .unwrap_or_default();
            if let Some(name) = block.labels.first() {
                modules.insert(name.clone(), (source, items));
            }
        }
    }
    modules
}

fn root_locals(files: &[(String, Vec<Tok>)]) -> BTreeMap<String, Vec<Tok>> {
    let mut locals = BTreeMap::new();
    for (_, tokens) in files {
        for block in blocks(tokens) {
            if block.kind == "locals" {
                for (name, expression) in attributes(&block.body) {
                    locals.insert(name, expression);
                }
            }
        }
    }
    locals
}

fn plane_modules_in(files: &[(String, Vec<Tok>)]) -> BTreeSet<String> {
    root_modules(files)
        .into_iter()
        .filter(|(_, (source, _))| source.starts_with("gitops"))
        .map(|(name, _)| name)
        .collect()
}

/// Findings in one module-block attribute, following `local.*` to its
/// definition transitively.
fn attribute_findings(
    expression: &[Tok],
    locals: &BTreeMap<String, Vec<Tok>>,
    plane_modules: &BTreeSet<String>,
) -> Vec<String> {
    let mut found = Vec::new();
    let mut visited = BTreeSet::new();
    let mut queue = vec![expression.to_vec()];
    while let Some(tokens) = queue.pop() {
        found.extend(hcl_findings(&tokens, plane_modules));
        for chain in chains(&tokens) {
            if let Some(rest) = chain.strip_prefix("local.") {
                let name = rest.split('.').next().unwrap_or("").to_string();
                if visited.insert(name.clone())
                    && let Some(definition) = locals.get(&name)
                {
                    queue.push(definition.clone());
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// Findings in the root module blocks that instantiate a Cloud Run module.
/// `SANCTIONED` attributes are exempt; everything else, `depends_on`,
/// `for_each` and `count` included, is read. Returns the findings, which
/// sanctioned attributes really reach the plane, and the instance count.
fn root_instantiation_findings(
    files: &[(String, Vec<Tok>)],
    cloud_run_sources: &BTreeSet<String>,
) -> (Vec<String>, BTreeSet<String>, usize) {
    let modules = root_modules(files);
    let plane_modules = plane_modules_in(files);
    let locals = root_locals(files);
    let mut findings = Vec::new();
    let mut instances = 0;
    let mut sanctioned_live = BTreeSet::new();
    for (name, (source, items)) in &modules {
        if !cloud_run_sources.contains(source) {
            continue;
        }
        instances += 1;
        for (attribute_name, expression) in items {
            let hits = attribute_findings(expression, &locals, &plane_modules);
            if SANCTIONED.contains(&attribute_name.as_str()) {
                if !hits.is_empty() {
                    sanctioned_live.insert(attribute_name.clone());
                }
                continue;
            }
            for hit in hits {
                findings.push(format!(
                    "module \"{name}\" ({source}) attribute `{attribute_name}`: {hit}"
                ));
            }
        }
    }
    (findings, sanctioned_live, instances)
}

/// The tokens less every `description = ...` attribute. A description is
/// documentation of a variable or output and reaches no running service; the
/// cloudrun module's own describe the GKE substrate they replaced. Every
/// other string, `default`, `error_message` and `validation` included, is
/// still read.
fn without_descriptions(tokens: &[Tok]) -> Vec<Tok> {
    let mut kept = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if matches!(&tokens[i], Tok::Ident(n) if n == "description")
            && tokens.get(i + 1) == Some(&Tok::Punct('='))
        {
            while i < tokens.len() && tokens[i] != Tok::Newline {
                i += 1;
            }
            continue;
        }
        kept.push(tokens[i].clone());
        i += 1;
    }
    kept
}

/// Findings in one file of a Cloud Run module, by what the file is. An
/// unknown kind is read raw, comments included, which can only over-refuse.
fn file_findings(name: &str, text: &str, plane_modules: &BTreeSet<String>) -> Vec<String> {
    if name.ends_with(".tf") || name.ends_with(".hcl") {
        hcl_findings(&without_descriptions(&lex(text)), plane_modules)
    } else if name.ends_with(".yaml") || name.ends_with(".yml") {
        plane_word(&yaml_live_text(text))
            .map(|w| format!("names `{w}`"))
            .into_iter()
            .collect()
    } else {
        plane_word(text)
            .map(|w| format!("raw text names `{w}`"))
            .into_iter()
            .collect()
    }
}

/// Every file under a Cloud Run module directory: (files read, findings).
fn module_directory_findings(
    directory: &str,
    plane_modules: &BTreeSet<String>,
) -> (usize, Vec<String>) {
    let mut findings = Vec::new();
    let mut read_files = 0;
    let mut stack = vec![repository_root().join(directory)];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if name != ".terraform" {
                    stack.push(path);
                }
                continue;
            }
            if name == ".terraform.lock.hcl" || name.ends_with(".md") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                findings.push(format!(
                    "{} is not readable text; the scan cannot clear it",
                    path.display()
                ));
                continue;
            };
            read_files += 1;
            let display = path.display().to_string();
            findings.extend(
                file_findings(&name, &text, plane_modules)
                    .into_iter()
                    .map(|h| format!("{display}: {h}")),
            );
        }
    }
    (read_files, findings)
}

// ---------------------------------------------------------------- the tests

/// The suite reads files through `qip_acceptance::repository_root`, whose
/// path is fixed when that library is compiled. Where several checkouts share
/// one target directory the library can be one built from another checkout,
/// and every scan below would read that tree and report on it as this one.
fn assert_this_checkout_is_the_one_read() {
    let compiled_here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(4)
        .map(std::path::Path::to_path_buf);
    assert!(
        compiled_here.as_deref() == Some(repository_root().as_path()),
        "repository_root() is {:?} but this test was compiled in {:?}; touch qip-acceptance/src/lib.rs and rerun",
        repository_root(),
        compiled_here
    );
}

/// Mutation: add `GITOPS_ENDPOINT` or an `argocd.argoproj.io/` label to a
/// RunService; put `# argo` as a line of a `|` block scalar; quote its
/// `kind`; add a `commonLabels` to a kustomization: fails at "names".
/// Mutation: delete one `kind: RunService` line: fails at the count.
#[test]
fn no_cloud_run_manifest_names_the_gitops_management_plane() {
    assert_this_checkout_is_the_one_read();
    let documents = env_documents();
    let run_services: Vec<&Manifest> = documents
        .iter()
        .filter(|m| m.kind == "RunService")
        .collect();
    assert!(
        run_services.len() == 14,
        "found {} RunService documents; the scan would pass over a service it never read",
        run_services.len()
    );
    for environment in ENVIRONMENTS {
        assert!(
            run_services
                .iter()
                .any(|m| m.path.contains(&format!("/envs/{environment}/"))),
            "no RunService was read under envs/{environment}"
        );
    }
    let kustomizations = documents
        .iter()
        .filter(|m| m.kind == "Kustomization")
        .count();
    assert!(
        kustomizations == ENVIRONMENTS.len(),
        "found {kustomizations} Kustomizations"
    );
    for environment in ENVIRONMENTS {
        let files = env_files(environment);
        assert!(
            files.iter().any(|f| f.ends_with("/kustomization.yaml")),
            "premise: envs/{environment} was listed ({files:?})"
        );
        let unread = unreadable_env_files(&files);
        assert!(unread.is_empty(), "{unread:#?}");
    }
    let findings: Vec<String> = documents.iter().flat_map(manifest_findings).collect();
    assert!(
        findings.is_empty(),
        "a service that depends on Argo CD, Kargo or the control-plane cluster stops serving when they are lost: {findings:#?}"
    );
}

/// The positive half of "workloads keep running": every RunService is
/// `abandon`, so deleting its Config Connector object (the cluster, Argo, a
/// namespace) leaves the Cloud Run service in place instead of deleting it.
///
/// Mutation: change one manifest's `deletion-policy` to `delete`; or change
/// it and add a top-level block scalar that contains an `abandon` line.
#[test]
fn every_run_service_is_abandoned_not_deleted_when_its_object_goes() {
    assert_this_checkout_is_the_one_read();
    let documents = env_documents();
    let run_services: Vec<&Manifest> = documents
        .iter()
        .filter(|m| m.kind == "RunService")
        .collect();
    assert!(!run_services.is_empty());
    for manifest in run_services {
        let policy = metadata_annotation(&manifest.document, DELETION_POLICY);
        assert!(
            policy == ["abandon"],
            "{} has deletion-policy {policy:?} in metadata.annotations; losing the plane's object would delete the service",
            manifest.path
        );
    }
}

/// Mutation: add `depends_on = [module.gitops_control_plane]` to
/// `module "cloud_run"` in `catalogue.tf`; or a local that reads the plane
/// into one of its inputs; or drop a `.tpl` naming the plane into
/// `modules/cloudrun/`: fails at "reaches a plane module" / "names".
#[test]
fn no_terraform_cloud_run_module_or_its_instantiation_reaches_the_plane() {
    assert_this_checkout_is_the_one_read();
    let files = root_terraform();
    assert!(
        files
            .iter()
            .any(|(p, _)| p.ends_with("terraform/catalogue.tf")),
        "catalogue.tf, where module cloud_run is wired, was not read"
    );
    let directories = cloud_run_module_directories();
    assert!(
        directories.iter().any(|d| d.ends_with("modules/cloudrun")),
        "the workload module was not among {directories:?}"
    );
    let sources: BTreeSet<String> = directories
        .iter()
        .map(|d| d.rsplit('/').next().unwrap_or("").to_string())
        .collect();
    let plane_modules = plane_modules_in(&files);
    assert!(
        plane_modules.contains("gitops_control_plane"),
        "the plane's module was not derived from `source`: {plane_modules:?}"
    );

    let (findings, sanctioned_live, instances) = root_instantiation_findings(&files, &sources);
    assert!(
        instances >= 2,
        "found {instances} instantiations of a Cloud Run module"
    );
    assert!(
        findings.is_empty(),
        "a Cloud Run module's inputs reach the plane: {findings:#?}"
    );
    let expected: BTreeSet<String> = SANCTIONED.iter().map(|s| (*s).to_string()).collect();
    assert!(
        sanctioned_live == expected,
        "the sanctioned deployer inputs reaching the plane are {sanctioned_live:?}, expected {expected:?}; a stale exemption would hide a future reference"
    );

    let mut files_read = 0;
    for directory in &directories {
        let (count, hits) = module_directory_findings(directory, &plane_modules);
        files_read += count;
        assert!(hits.is_empty(), "{directory}: {hits:#?}");
    }
    assert!(files_read >= 4, "only {files_read} module files were read");
}

// ---------------------------------------------------------------- the scan's own premise

fn fixture_manifest(body: &str) -> Manifest {
    let live = yaml_live_text(body);
    let document = yaml_documents(&live).into_iter().next().unwrap_or_default();
    Manifest {
        path: "fixture.yaml".into(),
        kind: yaml_top(&document, "kind").unwrap_or_default(),
        document,
    }
}

/// Each evasion the readers found, and the ones this lane tried, is seen.
#[test]
fn the_manifest_scan_sees_every_evasion_and_ignores_a_comment() {
    let head = "apiVersion: run.cnrm.cloud.google.com/v1beta1\nkind: RunService\nmetadata:\n  annotations:\n    cnrm.cloud.google.com/deletion-policy: abandon\nspec:\n";
    // The clean control: comments name the plane, values do not.
    let clean = format!(
        "# reconciled by Argo CD\n{head}  # Kargo promotes this\n  name: api # control plane note\n"
    );
    let control = fixture_manifest(&clean);
    assert!(
        control.kind == "RunService",
        "premise: the control is a RunService"
    );
    assert!(manifest_findings(&control).is_empty());
    for (what, spec) in [
        ("env name", "  env:\n  - name: ARGOCD_SERVER\n"),
        (
            "gitops-gateway spelling",
            "  env:\n  - name: ENDPOINT\n    value: gitops-gateway\n",
        ),
        (
            "label",
            "  labels:\n    app.kubernetes.io/managed-by: argocd\n",
        ),
        (
            "hash-led block-scalar value",
            "  command: |\n    # argo sync\n    run\n",
        ),
        ("folded block-scalar value", "  command: >-\n    # kargo\n"),
        ("quoted hash", "  env:\n  - value: \"# argo\"\n"),
        (
            "hostname",
            "  env:\n  - value: https://container.googleapis.com/v1\n",
        ),
        (
            "control plane phrase",
            "  description: the Control Plane cluster\n",
        ),
    ] {
        let manifest = fixture_manifest(&format!("{head}{spec}"));
        assert!(
            !manifest_findings(&manifest).is_empty(),
            "{what} was not seen"
        );
    }
    // The kind cannot be disguised: quoted, trailing comment, second document.
    for kind_line in [
        "kind: \"RunService\"",
        "kind: RunService # a service",
        "kind: 'RunService'",
    ] {
        let text = format!("apiVersion: v1\n{kind_line}\nspec:\n  env:\n  - name: ARGOCD_SERVER\n");
        let manifest = fixture_manifest(&text);
        assert!(
            manifest.kind == "RunService",
            "kind read as {:?} from {kind_line}",
            manifest.kind
        );
        assert!(!manifest_findings(&manifest).is_empty());
    }
    let two = "kind: ConfigMap\n---\nkind: RunService\nspec:\n  env:\n  - name: ARGOCD_SERVER\n";
    let documents = yaml_documents(&yaml_live_text(two));
    assert!(
        documents.len() == 2,
        "split into {} documents",
        documents.len()
    );
    assert!(yaml_top(&documents[1], "kind").as_deref() == Some("RunService"));
    // An unclassified kind is refused rather than skipped.
    assert!(!manifest_findings(&fixture_manifest("kind: CloudRunThing\n")).is_empty());
    // A kustomization's labels land on every service it builds; its resource list is not scanned.
    let listed = fixture_manifest(
        "kind: Kustomization\nresources:\n- prove-serving.yaml\n- argo-hook.yaml\n",
    );
    assert!(listed.kind == "Kustomization");
    assert!(manifest_findings(&listed).is_empty());
    let labelled = fixture_manifest(
        "kind: Kustomization\ncommonLabels:\n  argocd.argoproj.io/instance: x\nresources:\n- a.yaml\n",
    );
    assert!(!manifest_findings(&labelled).is_empty());
}

/// R12-RES-9176, readers' second read: `"argocd-server"` written through a
/// YAML escape decodes to the plane's name and passed the scan, because the
/// scan reads text and not decoded scalars. The scan refuses a backslash
/// instead of decoding it (see `escape_finding`). What it catches, exactly:
///
/// * a plane word written plainly, in any value, key, label or annotation of a
///   RunService, RunJob or a kustomization's own keys, by the word rule;
/// * the same word spelled through a double-quoted escape, whichever it is
///   (`\x`, `\u`, `\U`, a backslash before a line break), because any backslash
///   in that text is refused;
/// * a backslash anywhere else in that text, benign or not (over-refusal).
///
/// What it does not catch, and does not claim: a plane word assembled by
/// something other than the manifest's own text (an environment variable
/// the service reads at start, a value fetched at run time, a name built in
/// the container's code), and a plane word in a document kind the suite
/// classifies as a cluster kind (`Job`, `ConfigMap` and the rest, which name
/// Argo on purpose).
#[test]
fn a_yaml_escape_cannot_spell_the_plane_past_the_scan() {
    let head = "apiVersion: run.cnrm.cloud.google.com/v1beta1\nkind: RunService\nspec:\n  env:\n";
    let control = fixture_manifest(&format!("{head}  - name: QIP_X\n    value: \"serve\"\n"));
    assert!(
        control.kind == "RunService",
        "premise: the control is a RunService"
    );
    assert!(
        manifest_findings(&control).is_empty(),
        "premise: a service with no plane word and no backslash is clean"
    );
    let mut missed: Vec<&str> = Vec::new();
    for (form, value) in [
        ("plain argocd", "argocd-server".to_string()),
        ("\\x escape", "\"\\x61rgocd-server\"".to_string()),
        ("\\u escape", "\"\\u0061rgocd-server\"".to_string()),
        ("\\U escape", "\"\\U00000061rgocd-server\"".to_string()),
        (
            "line continuation",
            "\"arg\\\n      ocd-server\"".to_string(),
        ),
    ] {
        let manifest = fixture_manifest(&format!("{head}  - name: QIP_X\n    value: {value}\n"));
        let findings = manifest_findings(&manifest);
        if findings.is_empty() {
            missed.push(form);
        }
        // A plain spelling is refused for naming the plane; an escaped one for
        // the backslash, which is the reason the refusal stands in for a decoder.
        if form == "plain argocd" {
            assert!(
                findings.iter().any(|f| f.contains("names `argocd`")),
                "{findings:?}"
            );
        } else if !findings.is_empty() {
            assert!(
                findings.iter().any(|f| f.contains("holds a backslash")),
                "{form}: {findings:?}"
            );
        }
    }
    assert!(
        missed.is_empty(),
        "spellings of argocd the scan did not see: {missed:?}"
    );

    // A kustomization's labels land on every service it builds, so an escape
    // there is refused as well; its resource list is still not read.
    let label = "kind: Kustomization\ncommonLabels:\n  app: \"\\x61rgocd\"\nresources:\n- a.yaml\n";
    assert!(
        !manifest_findings(&fixture_manifest(label)).is_empty(),
        "an escaped kustomization label was not seen"
    );
    // A backslash in a comment is not a value.
    let commented =
        format!("{head}  # \\x61rgocd is only a comment\n  - name: QIP_X\n    value: serve\n");
    assert!(
        manifest_findings(&fixture_manifest(&commented)).is_empty(),
        "a comment was read as a value"
    );
}

/// The quoted strings of one array in `fixtures/plane-words.json`. The file
/// holds plain strings without escapes, so no JSON parser is needed.
fn fixture_list(text: &str, key: &str) -> Vec<String> {
    let start = text
        .find(&format!("\"{key}\": ["))
        .unwrap_or_else(|| panic!("no `{key}` list in plane-words.json"));
    let rest = &text[start..];
    let body = &rest[rest.find('[').unwrap_or(0) + 1..rest.find(']').unwrap_or(rest.len())];
    body.split('"')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, word)| word.to_string())
        .collect()
}

/// A plane stem is a word start, not a substring, so ordinary words pass.
/// The list is shared with `scripts/game-day/gitops-plane-loss.spec.mjs`,
/// whose `planeWord` reads the deployed service by the same rule.
#[test]
fn the_plane_word_rule_matches_word_starts_and_nothing_inside_a_word() {
    let shared = read("scripts/game-day/fixtures/plane-words.json");
    let plane = fixture_list(&shared, "plane");
    let not_plane = fixture_list(&shared, "not_plane");
    assert!(
        plane.len() > 5 && not_plane.len() > 5,
        "premise: both lists were read"
    );
    for text in &plane {
        assert!(plane_word(text).is_some(), "{text} was not seen");
    }
    for text in &not_plane {
        assert!(plane_word(text).is_none(), "{text} was refused");
    }
}

fn root_fixture(cloud_run_extra: &str, local_extra: &str) -> Vec<(String, Vec<Tok>)> {
    let text = format!(
        r#"
locals {{
  catalogue = {{ api = {{ env = {{}} }} }}
  {local_extra}
}}
module "gitops_control_plane" {{
  source = "./modules/gitops-control-plane"
}}
module "renamed_plane" {{
  source = "./modules/gitops-gateway"
}}
module "cloud_run" {{
  source   = "./modules/cloudrun"
  for_each = local.catalogue
  # depends_on = [module.gitops_control_plane]
  name     = each.key
  deployer_present         = var.gitops_enabled
  deployer_service_account = var.gitops_enabled ? module.gitops_control_plane[0].kcc_service_account_email : null
  {cloud_run_extra}
}}
"#
    );
    vec![("fixture.tf".into(), lex(&text))]
}

fn cloud_run_sources() -> BTreeSet<String> {
    ["cloudrun".to_string()].into_iter().collect()
}

#[test]
fn the_terraform_scan_sees_every_way_a_module_can_reach_the_plane() {
    // The clean control: the commented-out depends_on and the sanctioned inputs do not count.
    let (clean, live, instances) =
        root_instantiation_findings(&root_fixture("", ""), &cloud_run_sources());
    assert!(
        instances == 1,
        "premise: one instantiation, found {instances}"
    );
    assert!(
        live.len() == 2,
        "premise: both sanctioned inputs are live: {live:?}"
    );
    assert!(clean.is_empty(), "{clean:?}");
    for (what, extra, local) in [
        (
            "depends_on",
            "depends_on = [module.gitops_control_plane]",
            "",
        ),
        (
            "depends_on on a renamed plane module",
            "depends_on = [module.renamed_plane]",
            "",
        ),
        (
            "input from the plane",
            "reconciler = module.gitops_control_plane[0].service_account_email",
            "",
        ),
        (
            "input from a plane variable",
            "enabled = var.gitops_portal_hostname",
            "",
        ),
        ("string value", "endpoint = \"gitops-gateway\"", ""),
        (
            "interpolated reference",
            "endpoint = \"https://${module.renamed_plane.hostname}/x\"",
            "",
        ),
        (
            "the cluster resource",
            "wait_for = google_container_cluster.cluster.id",
            "",
        ),
        (
            "a local that reads the plane",
            "labels = local.laundered",
            "laundered = { a = module.gitops_control_plane[0].name }",
        ),
        (
            "a local two hops away",
            "labels = local.hop1",
            "hop1 = local.hop2\n  hop2 = module.renamed_plane.x",
        ),
        (
            "a conditional",
            "x = var.flag ? module.gitops_control_plane[0].id : null",
            "",
        ),
        ("a heredoc", "script = <<EOT\nrun argocd app sync\nEOT", ""),
    ] {
        let (findings, _, _) =
            root_instantiation_findings(&root_fixture(extra, local), &cloud_run_sources());
        assert!(!findings.is_empty(), "{what} was not seen");
    }
    // A sanctioned input that stops reaching the plane is reported by the live set.
    let text = "module \"gitops_control_plane\" {\n source = \"./modules/gitops-control-plane\"\n}\nmodule \"cloud_run\" {\n source = \"./modules/cloudrun\"\n deployer_present = false\n deployer_service_account = null\n}\n";
    let (_, live, _) =
        root_instantiation_findings(&[("f.tf".into(), lex(text))], &cloud_run_sources());
    assert!(live.is_empty());
}

#[test]
fn a_module_file_is_read_whatever_its_extension_and_a_comment_is_not_a_value() {
    let none = BTreeSet::new();
    assert!(
        file_findings(
            "main.tf",
            "# argocd\n// kargo\n/* gitops */\nresource \"x\" \"y\" {}\n",
            &none
        )
        .is_empty()
    );
    for (name, text) in [
        ("main.tf", "resource \"x\" \"y\" { a = \"argocd\" }\n"),
        (
            "main.tf",
            "resource \"x\" \"y\" { a = \"${var.x}-gitops-gateway\" }\n",
        ),
        (
            "main.tf",
            "resource \"x\" \"y\" { depends_on = [google_container_cluster.c] }\n",
        ),
        ("startup.sh.tpl", "echo hi\n# kargo\n"),
        ("x.tpl", "argocd"),
        ("config.json", "{\"a\": \"argo\"}"),
        ("x.yml", "run: |\n  # argo\n"),
        (
            "t.tftest.hcl",
            "run \"r\" {\n  variables {\n    x = \"argocd\"\n  }\n}\n",
        ),
    ] {
        assert!(
            !file_findings(name, text, &none).is_empty(),
            "{name} was not seen"
        );
    }
    assert!(file_findings("x.yml", "# argo\nrun: ok\n", &none).is_empty());
    // A description is documentation; a default or an error message is not.
    assert!(file_findings("v.tf", "variable \"a\" {\n  description = <<-EOT\n    kept off GKE\n  EOT\n  type = string\n}\n", &none).is_empty());
    assert!(
        file_findings(
            "v.tf",
            "variable \"a\" {\n  description = \"argo\"\n}\n",
            &none
        )
        .is_empty()
    );
    assert!(
        !file_findings("v.tf", "variable \"a\" {\n  default = \"argo\"\n}\n", &none).is_empty()
    );
    assert!(
        !file_findings(
            "v.tf",
            "variable \"a\" {\n  validation {\n    error_message = \"argo\"\n  }\n}\n",
            &none
        )
        .is_empty()
    );
}

/// A reader's two evasions, each of which passed all seven tests: a `.json`
/// RunService listed under `resources`, and a real `delete` hidden behind a
/// decoy `abandon` inside a block scalar. Both are now seen.
#[test]
fn a_file_kustomize_loads_but_no_scan_reads_is_refused_and_a_decoy_policy_is_not_the_policy() {
    // Premise: the clean listing and the clean annotation are accepted.
    let clean_files = vec![
        "infrastructure/gitops/envs/dev/api.yaml".to_string(),
        "infrastructure/gitops/envs/dev/kustomization.yml".to_string(),
    ];
    assert!(unreadable_env_files(&clean_files).is_empty());
    let clean = fixture_manifest("kind: Kustomization\nresources:\n- api.yaml\n- 'b.yml'\n");
    assert!(
        kustomization_resources(&clean.document) == ["api.yaml", "b.yml"],
        "premise: resources read as {:?}",
        kustomization_resources(&clean.document)
    );
    assert!(manifest_findings(&clean).is_empty());
    // Indented, quoted entries with trailing comments are still a block list
    // of sibling YAML files.
    let indented = fixture_manifest(
        "kind: Kustomization\nresources:\n  - \"api.yaml\" # sibling service\n  - 'b.yml'\n",
    );
    assert!(
        kustomization_resources(&indented.document) == ["api.yaml", "b.yml"],
        "premise: indented quoted resources read as {:?}",
        kustomization_resources(&indented.document)
    );
    assert!(manifest_findings(&indented).is_empty());
    let head = "kind: RunService\nmetadata:\n  name: x\n  annotations:\n    cnrm.cloud.google.com/deletion-policy: abandon\n    other: y\nspec:\n  a: b\n";
    assert!(
        metadata_annotation(&fixture_manifest(head).document, DELETION_POLICY) == ["abandon"],
        "premise: the real annotation is read"
    );

    // A file of another kind in an environment directory.
    for extra in ["zz.json", "x.yaml.bak", "sub/y.tpl", "README.md"] {
        let mut files = clean_files.clone();
        files.push(format!("infrastructure/gitops/envs/dev/{extra}"));
        assert!(
            !unreadable_env_files(&files).is_empty(),
            "{extra} was not refused"
        );
    }
    // A resource the suite would never open.
    for entry in [
        "zz.json",
        "../base",
        "https://example.invalid/x.yaml",
        "sub/y.yaml",
        "dir",
    ] {
        let manifest = fixture_manifest(&format!(
            "kind: Kustomization\nresources:\n- api.yaml\n- {entry}\n"
        ));
        assert!(
            !manifest_findings(&manifest).is_empty(),
            "resource {entry} was not refused"
        );
    }

    // A flow-style `resources:` list, or a scalar in its place, is not a block
    // list this scan can prove names only sibling YAML files: refuse every
    // inline value, including a flow list holding a remote or `../` base.
    for (what, line) in [
        ("flow list with ../ base", "resources: [api.yaml, ../base]"),
        (
            "flow list with remote",
            "resources: [api.yaml, https://example.invalid/x.yaml]",
        ),
        ("flow list of siblings", "resources: [api.yaml, b.yml]"),
        ("quoted scalar", "resources: 'api.yaml'"),
    ] {
        let manifest = fixture_manifest(&format!("kind: Kustomization\n{line}\n"));
        assert!(
            !manifest_findings(&manifest).is_empty(),
            "{what} was not refused"
        );
    }

    // The real policy is `delete`; a decoy says `abandon` elsewhere.
    for (what, body) in [
        (
            "top-level block scalar",
            "kind: RunService\ndecoy: |\n  cnrm.cloud.google.com/deletion-policy: abandon\nmetadata:\n  annotations:\n    cnrm.cloud.google.com/deletion-policy: delete\n",
        ),
        (
            "deeper block scalar inside annotations",
            "kind: RunService\nmetadata:\n  annotations:\n    note: |\n      cnrm.cloud.google.com/deletion-policy: abandon\n    cnrm.cloud.google.com/deletion-policy: delete\n",
        ),
        (
            "label instead of annotation",
            "kind: RunService\nmetadata:\n  labels:\n    cnrm.cloud.google.com/deletion-policy: abandon\n  annotations:\n    cnrm.cloud.google.com/deletion-policy: delete\n",
        ),
        (
            "spec copy before the real one",
            "kind: RunService\nspec:\n  cnrm.cloud.google.com/deletion-policy: abandon\nmetadata:\n  annotations:\n    cnrm.cloud.google.com/deletion-policy: delete\n",
        ),
        (
            "duplicated key",
            "kind: RunService\nmetadata:\n  annotations:\n    cnrm.cloud.google.com/deletion-policy: abandon\n    cnrm.cloud.google.com/deletion-policy: delete\n",
        ),
        (
            "no annotation at all",
            "kind: RunService\nmetadata:\n  name: x\nnote: cnrm.cloud.google.com/deletion-policy: abandon\n",
        ),
        (
            "second annotations block",
            "kind: RunService\nmetadata:\n  annotations:\n    cnrm.cloud.google.com/deletion-policy: abandon\n  labels:\n    x: y\n  annotations:\n    cnrm.cloud.google.com/deletion-policy: delete\n",
        ),
        (
            "nested metadata",
            "kind: RunService\nspec:\n  metadata:\n    annotations:\n      cnrm.cloud.google.com/deletion-policy: abandon\n",
        ),
        (
            "annotations nested under metadata",
            "kind: RunService\nmetadata:\n  spec:\n    annotations:\n      cnrm.cloud.google.com/deletion-policy: abandon\n",
        ),
    ] {
        let policy = metadata_annotation(&fixture_manifest(body).document, DELETION_POLICY);
        let real: &[&str] = match what {
            "no annotation at all" | "nested metadata" | "annotations nested under metadata" => &[],
            "duplicated key" | "second annotations block" => &["abandon", "delete"],
            _ => &["delete"],
        };
        assert!(
            policy == real,
            "{what}: read as {policy:?}, wanted {real:?}"
        );
    }
}

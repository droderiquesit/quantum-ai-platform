//! The recorded Container Analysis v1 schema, as a checker (decision 33.418).
//!
//! `docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-containeranalysis-v1-schema.json`
//! is a trimmed copy of Google's published discovery document (source URL, read
//! date and revision inside it). No lane calls a cloud API, so every shape the
//! provenance scripts write or read is checked against that copy and nothing
//! typed by hand stands in for it:
//!
//! * `undeclared` lists every problem a JSON value has against the named
//!   root: a field the schema does not declare, and a value whose JSON type,
//!   `format` or `enum` is not the one the schema states for that property
//!   (an object where a string belongs, an int64 as a number, bytes that are
//!   not base64, a `kind` outside its enum). The name predates the second half;
//!   it is kept so the callers read as they did;
//! * `build` makes a value from the schema, setting only paths the schema
//!   declares (a path it does not hold stops the test naming it);
//! * `path_problem` checks a jq-style path (`.build.inTotoSlsaProvenanceV1…`)
//!   against the schema.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::{Map, Value};

pub(crate) const SCHEMA_FILE: &str =
    "docs/archive/blueprint/lanes/wave1204-B131-R12-CICD-10088-containeranalysis-v1-schema.json";

/// The sha256 of the committed copy, recorded when it was fetched and trimmed
/// (source URL and read date are inside the file: the document is
/// `https://containeranalysis.googleapis.com/$discovery/rest?version=v1`, read
/// 2026-12-19, revision 20261210). `load` refuses a copy whose bytes are
/// anything else, so a hand edit that makes a fixture pass fails every test
/// that reads the schema. A re-trim from a new fetch changes this digest in
/// the same reviewed diff, which is the point: the change is then visible.
pub(crate) const SCHEMA_SHA256: &str =
    "253b4db24769e8d7299fb85f253e49fbacd72b71624425de11ebf316480dc849";

/// What a property is, as far as checking goes.
enum Node {
    /// An object with declared properties: a schema by name.
    Named(String),
    /// An array of nodes.
    Array(Box<Node>),
    /// An object whose keys are free (`additionalProperties`), values a node.
    Map(Box<Node>),
    /// A scalar or free-form value, with the property that describes it
    /// (`type`, `format`, `enum`); `Null` where the schema states none.
    Leaf(Value),
}

pub(crate) struct Schema {
    doc: Value,
}

impl Schema {
    pub(crate) fn load() -> Schema {
        let text = qip_acceptance::read(SCHEMA_FILE);
        assert_eq!(
            qip_core::hash::sha256_hex(text.as_bytes()),
            SCHEMA_SHA256,
            "the recorded Container Analysis schema is not the copy that was fetched: it was \
             edited by hand, or re-trimmed without updating SCHEMA_SHA256 in the same change"
        );
        let doc: Value = serde_json::from_str(&text).expect("the recorded schema is JSON");
        assert!(
            doc["schemas"].as_object().is_some_and(|s| s.len() > 100),
            "premise: the recorded schema holds its schemas"
        );
        Schema { doc }
    }

    /// The discovery document's revision, which every fixture records.
    pub(crate) fn revision(&self) -> &str {
        self.doc["revision"].as_str().expect("a revision")
    }

    fn node(&self, property: &Value) -> Node {
        if let Some(name) = property["$ref"].as_str() {
            return Node::Named(name.to_string());
        }
        match property["type"].as_str() {
            Some("array") => Node::Array(Box::new(self.node(&property["items"]))),
            Some("object") => match property.get("additionalProperties") {
                Some(inner) => Node::Map(Box::new(self.node(inner))),
                None => Node::Leaf(property.clone()),
            },
            _ => Node::Leaf(property.clone()),
        }
    }

    fn properties(&self, schema: &str) -> &Map<String, Value> {
        self.doc["schemas"][schema]["properties"]
            .as_object()
            .unwrap_or_else(|| panic!("the recorded schema has no schema {schema} with properties"))
    }

    fn check(&self, node: &Node, value: &Value, path: &str, out: &mut Vec<String>) {
        match (node, value) {
            (Node::Named(name), Value::Object(fields)) => {
                let declared = self.properties(name);
                for (key, inner) in fields {
                    match declared.get(key) {
                        Some(property) => {
                            self.check(&self.node(property), inner, &format!("{path}.{key}"), out);
                        }
                        None => out.push(format!("{path}.{key} (not a field of {name})")),
                    }
                }
            }
            (Node::Array(item), Value::Array(items)) => {
                for (index, inner) in items.iter().enumerate() {
                    self.check(item, inner, &format!("{path}[{index}]"), out);
                }
            }
            (Node::Map(item), Value::Object(fields)) => {
                for (key, inner) in fields {
                    self.check(item, inner, &format!("{path}.{key}"), out);
                }
            }
            (Node::Leaf(property), value) => {
                if let Some(problem) = leaf_problem(property, value) {
                    out.push(format!("{path} ({problem})"));
                }
            }
            (Node::Named(name), other) => {
                out.push(format!(
                    "{path} (expected an object of {name}, got {})",
                    kind_of(other)
                ));
            }
            (Node::Array(_), other) => {
                out.push(format!(
                    "{path} (expected an array, got {})",
                    kind_of(other)
                ));
            }
            (Node::Map(_), other) => {
                out.push(format!(
                    "{path} (expected an object, got {})",
                    kind_of(other)
                ));
            }
        }
    }

    /// Every problem `value` has against `root`, as paths with the reason.
    pub(crate) fn undeclared(&self, root: &str, value: &Value) -> Vec<String> {
        let mut out = Vec::new();
        self.check(&Node::Named(root.to_string()), value, root, &mut out);
        out
    }

    /// A value of schema `root` with the given leaf paths set. Every segment
    /// must be declared; `[0]` selects the first element of an array.
    pub(crate) fn build(&self, root: &str, leaves: &[(&str, Value)]) -> Value {
        let mut value = Value::Object(Map::new());
        for (path, leaf) in leaves {
            let mut node = Node::Named(root.to_string());
            let mut at = &mut value;
            for segment in path.split('.') {
                let (name, index) = match segment.strip_suffix("[0]") {
                    Some(name) => (name, true),
                    None => (segment, false),
                };
                node = match node {
                    Node::Named(schema) => {
                        let property = self
                            .properties(&schema)
                            .get(name)
                            .unwrap_or_else(|| {
                                panic!("{path}: `{name}` is not a field of {schema} in the recorded schema")
                            })
                            .clone();
                        self.node(&property)
                    }
                    Node::Map(item) => *item,
                    other => other,
                };
                let object = at
                    .as_object_mut()
                    .unwrap_or_else(|| panic!("{path}: `{name}` is set under a non-object"));
                at = object.entry(name.to_string()).or_insert_with(|| {
                    if index {
                        Value::Array(Vec::new())
                    } else {
                        Value::Object(Map::new())
                    }
                });
                if index {
                    node = match node {
                        Node::Array(item) => *item,
                        _ => panic!("{path}: `{name}[0]` indexes something that is not an array"),
                    };
                    let items = at.as_array_mut().expect("an array");
                    if items.is_empty() {
                        items.push(Value::Object(Map::new()));
                    }
                    at = &mut items[0];
                }
            }
            *at = leaf.clone();
        }
        value
    }

    /// Why a jq-style path does not resolve under `root`, or `None` when it
    /// does. `[]`, `[0]` and `?` are read as array steps and ignored.
    pub(crate) fn path_problem(&self, root: &str, path: &str) -> Option<String> {
        let mut node = Node::Named(root.to_string());
        for segment in path.trim_start_matches('.').split('.') {
            let name = segment.split(['[', '?']).next().unwrap_or(segment);
            if name.is_empty() {
                continue;
            }
            let steps_into_array = segment.contains('[');
            node = match node {
                Node::Named(schema) => match self.properties(&schema).get(name) {
                    Some(property) => self.node(property),
                    None => {
                        return Some(format!("`{name}` is not a field of {schema}"));
                    }
                },
                Node::Map(item) => *item,
                Node::Leaf(_) => return None,
                Node::Array(_) => return Some(format!("`{name}` follows an array without a step")),
            };
            if steps_into_array {
                node = match node {
                    Node::Array(item) => *item,
                    Node::Leaf(inner) => Node::Leaf(inner),
                    _ => {
                        return Some(format!(
                            "`{name}[..]` indexes something that is not an array"
                        ));
                    }
                };
            }
        }
        None
    }

    /// Whether the path resolves under any of `roots`.
    pub(crate) fn path_resolves_under_any(&self, roots: &[&str], path: &str) -> bool {
        roots
            .iter()
            .any(|root| self.path_problem(root, path).is_none())
    }
}

fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

/// Standard base64 with padding, which is what the discovery document's
/// `format: byte` means for a JSON string.
fn is_base64(text: &str) -> bool {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return false;
    }
    let body = bytes
        .iter()
        .rposition(|b| *b != b'=')
        .map_or(0, |at| at + 1);
    bytes.len() - body <= 2
        && bytes[..body]
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || *b == b'+' || *b == b'/')
}

/// Why `value` is not what the schema states for this leaf property, or
/// `None`. A property that states no `type` is free-form and admits anything;
/// a stated `type`, `format` or `enum` is held.
fn leaf_problem(property: &Value, value: &Value) -> Option<String> {
    let format = property["format"].as_str();
    let wanted = property["type"].as_str()?;
    match (wanted, value) {
        ("string", Value::String(text)) => {
            if let Some(allowed) = property["enum"].as_array()
                && !allowed.iter().any(|a| a.as_str() == Some(text.as_str()))
            {
                return Some(format!("`{text}` is not in the enum"));
            }
            match format {
                Some("byte") if !is_base64(text) => Some("format byte: not base64".into()),
                Some("int64" | "uint64") if text.parse::<i128>().is_err() => Some(format!(
                    "format {}: not an integer string",
                    format.unwrap_or_default()
                )),
                _ => None,
            }
        }
        ("string", other) => Some(format!("expected a string, got {}", kind_of(other))),
        ("integer", Value::Number(number)) if number.is_i64() || number.is_u64() => None,
        ("integer", other) => Some(format!("expected an integer, got {}", kind_of(other))),
        ("number", Value::Number(_)) | ("boolean", Value::Bool(_)) => None,
        ("number", other) => Some(format!("expected a number, got {}", kind_of(other))),
        ("boolean", other) => Some(format!("expected a boolean, got {}", kind_of(other))),
        ("object", Value::Object(_)) | ("array", Value::Array(_)) => None,
        ("object", other) => Some(format!("expected an object, got {}", kind_of(other))),
        ("array", other) => Some(format!("expected an array, got {}", kind_of(other))),
        _ => None,
    }
}

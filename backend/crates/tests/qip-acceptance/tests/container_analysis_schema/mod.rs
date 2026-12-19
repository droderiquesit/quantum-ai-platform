//! The recorded Container Analysis v1 schema, as a checker (decision 33.418).
//!
//! `docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-containeranalysis-v1-schema.json`
//! is a trimmed copy of Google's published discovery document (source URL, read
//! date and revision inside it). No lane calls a cloud API, so every shape the
//! provenance scripts write or read is checked against that copy and nothing
//! typed by hand stands in for it:
//!
//! * `undeclared` lists every field of a JSON value the schema does not
//!   declare for the named root;
//! * `build` makes a value from the schema, setting only paths the schema
//!   declares (a path it does not hold stops the test naming it);
//! * `path_problem` checks a jq-style path (`.build.inTotoSlsaProvenanceV1…`)
//!   against the schema.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use serde_json::{Map, Value};

pub(crate) const SCHEMA_FILE: &str =
    "docs/blueprint/lanes/wave1204-B131-R12-CICD-10088-containeranalysis-v1-schema.json";

/// What a property is, as far as checking goes.
enum Node {
    /// An object with declared properties: a schema by name.
    Named(String),
    /// An array of nodes.
    Array(Box<Node>),
    /// An object whose keys are free (`additionalProperties`), values a node.
    Map(Box<Node>),
    /// Anything: a string, a number, a free-form value.
    Leaf,
}

pub(crate) struct Schema {
    doc: Value,
}

impl Schema {
    pub(crate) fn load() -> Schema {
        let text = qip_acceptance::read(SCHEMA_FILE);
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
                None => Node::Leaf,
            },
            _ => Node::Leaf,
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
            _ => {}
        }
    }

    /// Every field of `value` that `root` does not declare, as paths.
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
                Node::Leaf => return None,
                Node::Array(_) => return Some(format!("`{name}` follows an array without a step")),
            };
            if steps_into_array {
                node = match node {
                    Node::Array(item) => *item,
                    Node::Leaf => Node::Leaf,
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

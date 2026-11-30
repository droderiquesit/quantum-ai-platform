//! The bytes `canonical_json` produces are an identity: every content hash in
//! the platform is taken over them, so a change here silently re-keys every
//! stored digest. These tests pin the bytes rather than properties of them.
//!
//! The first version of this file asserted that keys come out sorted, and
//! passed with the sort deleted — in this build `serde_json::Map` already
//! iterates in key order, so no input could tell the difference. A test that
//! survives the deletion of the thing it names guards nothing. What follows
//! pins what *can* change, and a sentinel for the day the sort starts to
//! matter.

use qip_core::canonical::canonical_json;
use serde_json::json;

#[test]
fn a_key_that_needs_escaping_is_written_as_a_json_string() {
    // A key formatted without escaping would emit `{"a"b":1}` — invalid JSON,
    // and a digest over bytes no reader can parse back to the value hashed.
    let value = json!({"a\"b": 1, "line\nbreak": 2});
    let canonical = canonical_json(&value);

    assert_eq!(canonical, r#"{"a\"b":1,"line\nbreak":2}"#);
    let reparsed: serde_json::Value = serde_json::from_str(&canonical).unwrap();
    assert_eq!(reparsed, value);
}

#[test]
fn array_order_is_kept_and_every_nested_value_is_written_compactly() {
    // Arrays are sequences, not sets: reordering one changes the value, so
    // canonicalising must not sort them. Separators are part of the identity
    // too; one extra space re-keys every digest.
    let value = json!({"b": {"c": "d"}, "a": [3, 1, {"y": [true, null], "x": 1.5}]});

    assert_eq!(
        canonical_json(&value),
        r#"{"a":[3,1,{"x":1.5,"y":[true,null]}],"b":{"c":"d"}}"#
    );
}

#[test]
fn serde_json_map_does_not_preserve_insertion_order_in_this_build() {
    // Sentinel, not a test of canonical_json. While this holds, the explicit
    // key sort in canonical_json changes no output and no test can kill its
    // deletion. If this fails, serde_json's `preserve_order` feature has been
    // switched on somewhere in the build graph (cargo unifies features): the
    // sort is now load-bearing. Add a test that builds an object in reverse
    // key order and pins sorted bytes, prove it fails with the sort deleted,
    // and only then adjust this sentinel.
    let mut map = serde_json::Map::new();
    map.insert("z".to_owned(), json!(1));
    map.insert("a".to_owned(), json!(2));

    let keys: Vec<&str> = map.keys().map(String::as_str).collect();
    assert_eq!(keys, ["a", "z"]);
}

/// The nested form `canonical_json` had until 2026-11-30, kept as the
/// reference its single-buffer rewrite must match byte for byte. Each level
/// built its own string from its children's; the bytes it produced are the
/// ones every stored digest was taken over.
fn nested_reference(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .iter()
                .map(|k| {
                    format!(
                        "{}:{}",
                        serde_json::Value::String((*k).clone()),
                        nested_reference(&map[*k])
                    )
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        serde_json::Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(nested_reference).collect();
            format!("[{}]", parts.join(","))
        }
        other => other.to_string(),
    }
}

/// A rewrite that changed one byte would re-key every content hash and
/// every hash-chained record already sealed, and the first anyone would
/// learn of it is a replay that no longer verifies. So the rewrite is held
/// to the old bytes on values built to reach every branch: empty and nested
/// objects and arrays, keys needing escapes and outside ASCII, every scalar
/// kind including negative, fractional and large numbers, and nesting
/// deeper than any record the platform writes.
#[test]
fn the_single_buffer_writer_produces_the_bytes_the_nested_form_produced() {
    let mut state: u64 = 0x853c_49e6_748f_ea9b;
    let mut next = move |bound: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) % bound
    };
    let keys = [
        "a",
        "b",
        "z",
        "A",
        "",
        "key with space",
        "quote\"inside",
        "back\\slash",
        "new\nline",
        "tab\t",
        "ctrl\u{1}",
        "émoji 🙂",
        "数字",
        "10",
        "2",
    ];
    fn build(depth: u32, next: &mut dyn FnMut(u64) -> u64, keys: &[&str]) -> serde_json::Value {
        let pick = if depth == 0 { next(6) } else { next(8) };
        match pick {
            0 => serde_json::Value::Null,
            1 => serde_json::Value::Bool(next(2) == 0),
            2 => json!(next(1_000_000) as i64 - 500_000),
            3 => json!((next(1_000_000) as f64 - 500_000.0) / 7.0),
            4 => json!(u64::MAX - next(1000)),
            5 => serde_json::Value::String(keys[next(keys.len() as u64) as usize].to_string()),
            6 => serde_json::Value::Array(
                (0..next(5)).map(|_| build(depth - 1, next, keys)).collect(),
            ),
            _ => {
                let mut map = serde_json::Map::new();
                for _ in 0..next(6) {
                    let key = keys[next(keys.len() as u64) as usize].to_string();
                    map.insert(key, build(depth - 1, next, keys));
                }
                serde_json::Value::Object(map)
            }
        }
    }
    let mut nested_objects = 0usize;
    for _ in 0..2_000 {
        let value = build(6, &mut next, &keys);
        let written = canonical_json(&value);
        let reference = nested_reference(&value);
        assert_eq!(written, reference, "the bytes differ for {value:?}");
        if written.matches('{').count() > 1 {
            nested_objects += 1;
        }
    }
    // Premise: the generator reached nested objects, where the old form's
    // per-level copying and the new form's single buffer differ in shape.
    assert!(
        nested_objects > 100,
        "only {nested_objects} values held a nested object"
    );
    assert_eq!(canonical_json(&json!({})), "{}");
    assert_eq!(canonical_json(&json!([])), "[]");
}

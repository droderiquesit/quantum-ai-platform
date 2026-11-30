//! Canonical JSON: the one serialisation every content hash in the platform
//! is taken over.
//!
//! It lives in the foundation crate because `qip-contracts` must hash
//! canonical JSON (the reflex chain digest) and may depend on nothing but
//! `qip-core`; a second copy there would be two definitions of one identity,
//! free to drift apart one edit at a time.
//!
//! **Why sort explicitly when the map already sorts.** In this build
//! `serde_json::Map` is a `BTreeMap`, so its keys already iterate in order and
//! the sort below changes no output. That is a property of the build graph,
//! not of this crate: `serde_json`'s `preserve_order` feature swaps the map
//! for an insertion-ordered one, and cargo unifies features, so any crate
//! anywhere in the graph could turn it on. Every stored digest would then
//! depend on the order a caller happened to build its fields in. The explicit
//! sort keeps the identity independent of that switch;
//! `qip-core/tests/canonical.rs` carries a sentinel that fails the moment the
//! switch flips, because that is when the sort starts carrying weight and
//! needs a test that can kill it.

/// Serialise a JSON value with object keys sorted at every depth and array
/// order kept, so two logically identical values give identical bytes.
///
/// Written into one buffer. Until 2026-11-30 every object and array built
/// its own `String` from its children's and returned it to be copied again
/// by its parent, so a value was copied once per level of nesting. Every
/// journaled record passes through here to be hashed, and on the committed
/// fast brain that copying was a fifth of each cycle. The bytes are
/// unchanged: keys and scalars are still written by the same `Display`
/// calls as before, and `qip-core/tests/canonical.rs` compares this with the
/// nested form it replaced.
pub fn canonical_json(value: &serde_json::Value) -> String {
    let mut out = String::new();
    write_canonical(value, &mut out);
    out
}

fn write_canonical(value: &serde_json::Value, out: &mut String) {
    match value {
        serde_json::Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            out.push('{');
            for (index, key) in keys.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                // `Value::String`'s `Display` is the escaping every stored
                // digest was taken over; writing the key any other way would
                // be a second definition of the identity.
                out.push_str(&serde_json::Value::String((*key).clone()).to_string());
                out.push(':');
                write_canonical(&map[*key], out);
            }
            out.push('}');
        }
        serde_json::Value::Array(items) => {
            out.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_canonical(item, out);
            }
            out.push(']');
        }
        other => out.push_str(&other.to_string()),
    }
}

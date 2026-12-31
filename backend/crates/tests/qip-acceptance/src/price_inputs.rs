//! Where a price history could reach qip-api's cycle (R12-RISK-4112 and
//! R12-RISK-4114; decisions 33.441 and 33.444).
//!
//! A deployed qip-api that is given no price input measures no distribution
//! and no per-instrument spread, and the grants it issues say so. That posture
//! is accepted in writing, and these helpers are what the tests holding it read
//! with: the names of the three settings that give qip-api a price history, a
//! catalogue stripped of the two brains that legitimately set them, a scan for
//! an assignment of one, and a scan for a call that observes records into the
//! platform.

/// The three settings that give qip-api a price history, from the binary's own
/// constants so the list tracks the source.
pub fn names() -> Vec<String> {
    let source = crate::read("backend/crates/apps/qip-api/src/feed.rs");
    [
        "TAPE_PATH_VARIABLE",
        "CONNECTOR_SOURCE_VARIABLE",
        "CONNECTOR_BASE_URL_VARIABLE",
    ]
    .iter()
    .map(|name| {
        let at = source
            .find(&format!("pub const {name}: &str = \""))
            .unwrap_or_else(|| panic!("feed.rs declares {name}"));
        let rest = &source[at..];
        let start = rest.find('"').unwrap_or(0) + 1;
        let end = start + rest[start..].find('"').unwrap_or(0);
        rest[start..end].to_string()
    })
    .collect()
}

/// `catalogue` with the fast brain's and the deep brain's entries blanked,
/// newlines kept. Those two legitimately set the connector's source and base
/// URL for their own streams, so they are excluded **by their entry markers**,
/// not by skipping the file: every other line, `locals` and the api entry
/// included, is still read. An entry runs from its marker to the next entry's
/// marker, and the last one to the closing brace of the catalogue.
pub fn outside_the_brains(catalogue: &str) -> String {
    let mut text = catalogue.to_string();
    for (marker, next) in [
        ("\n    fastbrain = {", "\n    deepbrain = {"),
        ("\n    deepbrain = {", "\n  }\n"),
    ] {
        let Some(start) = text.find(marker) else {
            continue;
        };
        let end = text[start + marker.len()..]
            .find(next)
            .map_or(text.len(), |at| start + marker.len() + at);
        let blank: String = text[start..end]
            .chars()
            .map(|c| if c == '\n' { '\n' } else { ' ' })
            .collect();
        text.replace_range(start..end, &blank);
    }
    text
}

/// Whether `text` assigns one of `names`, and the offending line. An
/// assignment is the name followed by `=` or `:` (HCL, YAML, shell, JSON), or
/// the name as a quoted string, which is how an environment entry is written
/// as `{ name = "..." }`. A name in prose, a description or an error message
/// is not one, and a comment line says why a thing is off rather than setting
/// it.
pub fn assignment_of(text: &str, names: &[String]) -> Option<(String, String)> {
    text.lines().find_map(|line| {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') || trimmed.starts_with("//") {
            return None;
        }
        names.iter().find_map(|name| {
            // A name given as the *value* of a `name:` key, the way a container
            // env list or a manifest names a variable: `- name: X`,
            // `name: "X"`, `"name": "X"`, and the flow forms
            // `{ name: X, value: y }` and `[{name: X}]`. Every `name:` in the
            // line is read, not only the one a line starts with, and the value
            // stops at a trailing comment or a closing `,`/`}`/`]`, so a
            // commented or flow-style assignment is the same assignment.
            if names_value_of_a_name_key(line, name) {
                return Some((line.trim().to_string(), name.clone()));
            }
            let mut from = 0;
            while let Some(found) = line[from..].find(name.as_str()) {
                let at = from + found;
                let end = at + name.len();
                from = end;
                let before = line[..at].chars().next_back();
                let after = line[end..].chars().next();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                    || after.is_some_and(|c| c.is_alphanumeric() || c == '_')
                {
                    continue; // a longer identifier that contains this one
                }
                let quoted = matches!(before, Some('"' | '\''))
                    && matches!(after, Some('"' | '\''))
                    && before == after;
                let rest = line[end..].trim_start_matches(['"', '\'']).trim_start();
                let sets =
                    rest.starts_with(':') || (rest.starts_with('=') && !rest.starts_with("=="));
                if quoted || sets {
                    return Some((line.trim().to_string(), name.clone()));
                }
            }
            None
        })
    })
}

/// `source` with comments (line and block, nested), string literals (plain
/// and raw) and character literals replaced by spaces, newlines kept, and
/// every `#[cfg(test)]` **item** blanked: what the compiler would run in a
/// deployed binary, read as text.
///
/// This used to cut the text at the first `#[cfg(test)]`, so a test-only
/// method standing among the shipped ones (`desk_ledger_mut`, reader r113)
/// hid every writer below it from every scan that reads this. It now blanks
/// the attributed item alone, so a shipped function after a test seam is still
/// read, and [`shipped_function_after_a_test_item`] names the placement that
/// used to hide one.
pub fn code_above_the_tests(source: &str) -> String {
    without_test_items(&blanked(source))
}

/// `code` with every item under `#[cfg(test)]` replaced by spaces, newlines
/// kept: the attribute and any further attributes, then the item up to its
/// `;` or its brace-matched `}`. `code` must already be [`blanked`], so a brace
/// in a string or comment cannot move an item's end.
fn without_test_items(code: &str) -> String {
    const ATTRIBUTE: &str = "#[cfg(test)]";
    let mut out: Vec<char> = code.chars().collect();
    let mut from = 0;
    while let Some(at) = code[from..].find(ATTRIBUTE) {
        let start = from + at;
        let body = start + ATTRIBUTE.len();
        let mut end = code.len();
        let mut depth = 0_i32;
        let mut opened = false;
        let mut nest = 0_i32; // `(`/`[` depth: a `;` in `[u8; 4]` does not end the item
        for (offset, c) in code[body..].char_indices() {
            match c {
                '(' | '[' => nest += 1,
                ')' | ']' => nest -= 1,
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' => {
                    depth -= 1;
                    if opened && depth == 0 {
                        end = body + offset + 1;
                        break;
                    }
                }
                ';' if !opened && depth == 0 && nest <= 0 => {
                    end = body + offset + 1;
                    break;
                }
                _ => {}
            }
        }
        let first = code[..start].chars().count();
        let last = code[..end].chars().count();
        for slot in &mut out[first..last] {
            if *slot != '\n' {
                *slot = ' ';
            }
        }
        from = end;
    }
    out.into_iter().collect()
}

/// The name of the first shipped function that stands after a `#[cfg(test)]`
/// item and is not under one, or `None`. A test seam among the shipped methods
/// is how `desk_ledger_mut` once hid everything below it, and a scan that has
/// since been fixed to read past it still should not be relied on to: the seam
/// belongs in the one test block after every shipped method.
pub fn shipped_function_after_a_test_item(source: &str) -> Option<String> {
    let code = blanked(source);
    let first = code.find("#[cfg(test)]")?;
    let shipped = without_test_items(&code);
    let tail: Vec<char> = shipped[first..].chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    // Any indent: a column-0 `fn` or one in a nested module is shipped code too.
    (0..tail.len().saturating_sub(3)).find_map(|at| {
        let starts = tail[at] == 'f'
            && tail[at + 1] == 'n'
            && tail[at + 2].is_whitespace()
            && (at == 0 || !is_word(tail[at - 1]));
        if !starts {
            return None;
        }
        let name: String = tail[at + 3..]
            .iter()
            .skip_while(|c| c.is_whitespace())
            .take_while(|c| is_word(**c))
            .collect();
        (!name.is_empty()).then_some(name)
    })
}

/// [`code_above_the_tests`]' first half: comments, strings and character
/// literals blanked, nothing cut.
fn blanked(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
    let mut out = String::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c == '/' && next == Some('/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(' ');
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            let mut depth = 0;
            while i < chars.len() {
                if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                    depth += 1;
                    out.push_str("  ");
                    i += 2;
                } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    out.push_str("  ");
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    out.push(blank(chars[i]));
                    i += 1;
                }
            }
        } else if c == 'r' && matches!(next, Some('"' | '#')) && {
            let mut j = i + 1;
            while chars.get(j) == Some(&'#') {
                j += 1;
            }
            chars.get(j) == Some(&'"')
        } {
            let mut hashes = 0;
            let mut j = i + 1;
            while chars.get(j) == Some(&'#') {
                hashes += 1;
                j += 1;
            }
            j += 1;
            let closing: Vec<char> = std::iter::once('"')
                .chain(std::iter::repeat_n('#', hashes))
                .collect();
            while j < chars.len() && chars[j..].iter().take(closing.len()).ne(closing.iter()) {
                j += 1;
            }
            let end = (j + closing.len()).min(chars.len());
            for &c in &chars[i..end] {
                out.push(blank(c));
            }
            i = end;
        } else if c == '"' {
            out.push(' ');
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' {
                    out.push(' ');
                    i += 1;
                }
                if i < chars.len() {
                    out.push(blank(chars[i]));
                    i += 1;
                }
            }
            out.push(' ');
            i += 1;
        } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
            out.push_str("   ");
            i += 3;
        } else if c == '\'' && next == Some('\\') {
            let mut j = i + 2;
            while j < chars.len() && chars[j] != '\'' {
                j += 1;
            }
            for &c in &chars[i..(j + 1).min(chars.len())] {
                out.push(blank(c));
            }
            i = (j + 1).min(chars.len());
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// One call to something named `observe...`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservingCall {
    /// The method or function name, `observe` and everything that continues it.
    pub method: String,
    /// The text immediately before the call's name: the receiver of a method
    /// call, or the path of an associated call (`Platform::`).
    pub receiver: String,
    /// The function the call sits in, the nearest `fn` above it.
    pub function: String,
    /// The text of the function above the call, comments and strings blanked.
    pub before: String,
}

/// Every call in `source`'s non-test code to anything whose name begins
/// `observe`, **whatever its receiver** (decision 33.450: every call). A
/// method call (`platform.observe(`, `self.platform.lock().unwrap().observe_fresh(`,
/// a dot on the next line), an associated call (`Platform::observe(&mut p, r)`),
/// and a bare call all count, so an alias (`let p = &mut platform; p.observe(r)`)
/// is seen; a function *declaration* (`fn observe_into(`) is not a call. The
/// prefix rather than a list of methods means `observe_statement`,
/// `observe_chain` and a method added tomorrow are covered the day they exist.
/// Which calls are acceptable is the caller's allow-list, by file and function.
pub fn observing_calls(source: &str) -> Vec<ObservingCall> {
    calls_matching(source, &|name| name.starts_with("observe"))
}

/// [`observing_calls`] for any set of names: every call in `source`'s non-test
/// code to a function `matches` accepts, on any receiver (decision 33.450),
/// with the same receiver, function and preceding-text fields. The scan over
/// the platform's writers uses it with the names of the public functions that
/// reach the price history, whatever they are called (decision 33.508).
pub fn calls_matching(source: &str, matches: &dyn Fn(&str) -> bool) -> Vec<ObservingCall> {
    let code = code_above_the_tests(source);
    let mut found = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let rest = &code[at..];
        let Some(offset) = rest.find(|c: char| c.is_alphabetic() || c == '_') else {
            break;
        };
        let start = at + offset;
        let name: String = code[start..]
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        at = start + name.len();
        // The name must begin here: `parse_observed(` and `unobserved(` are
        // other names, and `at` has moved past each whole identifier so a
        // name is never read from the middle of one.
        if !matches(&name) {
            continue;
        }
        let after = &code[start + name.len()..];
        let head = code[..start].trim_end();
        // A call, or a bare path reference to the name (`Platform::observe`
        // handed to `.map(..)`, or bound with `let f = Platform::observe`):
        // a reference is a call somebody else makes (reader r117), so it is
        // reported as one. A module segment (`observe::x`) is neither.
        let called = after.trim_start().starts_with('(');
        let path_reference =
            !called && head.ends_with("::") && !after.trim_start().starts_with("::");
        if !called && !path_reference {
            continue;
        }
        if head.ends_with("fn")
            && head[..head.len() - 2]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_')
        {
            continue; // a declaration
        }
        // The receiver: what stands before the `.` or `::` that leads to this
        // name, to the start of its expression, capped to a readable length.
        let lead = head.trim_end_matches('.').trim_end_matches(':');
        let receiver: String = lead
            .chars()
            .rev()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '(' | ')' | ':' | '&'))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let function_at = code[..start].rfind("fn ");
        let function = function_at
            .map(|f| {
                code[f + 3..]
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect::<String>()
            })
            .unwrap_or_default();
        found.push(ObservingCall {
            method: name,
            receiver,
            function,
            before: code[function_at.unwrap_or(0)..start].to_string(),
        });
    }
    found
}

/// Every `.rs` file under `root`, recursively: a call in `src/sub/mod.rs` or a
/// nested module is as much qip-api as one in `src/routes.rs`.
pub fn rust_sources_under(root: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// Whether any `name:` key in `line` has `wanted` as its whole value.
fn names_value_of_a_name_key(line: &str, wanted: &str) -> bool {
    for key in ["name", "\"name\"", "'name'"] {
        let mut from = 0;
        while let Some(found) = line[from..].find(key) {
            let at = from + found;
            let end = at + key.len();
            from = end;
            // `rename:` or `hostname:` is another key, not this one.
            if line[..at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-')
            {
                continue;
            }
            let Some(rest) = line[end..].trim_start().strip_prefix(':') else {
                continue;
            };
            let value_end = rest.find([',', '}', ']', '#']).unwrap_or(rest.len());
            let mut value = &rest[..value_end];
            if let Some(slashes) = value.find("//") {
                value = &value[..slashes];
            }
            if value.trim().trim_matches(['"', '\'']) == wanted {
                return true;
            }
        }
    }
    false
}

/// Every function of `source`'s non-test code, at **any** indent: name, whether
/// it is `pub` (any `pub` before the `fn` on its line, `pub(crate)` included),
/// and its body, brace-matched on the blanked text so comments, strings and
/// nested blocks cannot end it early. A declaration with no body (a trait
/// method ending in `;`) has an empty one.
///
/// This used to open a function only at exactly four spaces and run its body to
/// the next such line, so a column-0 `fn`, or an eight-space `fn` in a nested
/// `mod`, standing right after a reviewed writer was counted into that writer's
/// body and never named (reader r117). A function nested inside another is its
/// own entry and also part of the outer one's body, which can only make the
/// outer look worse, never hide the inner.
fn functions_of(source: &str) -> Vec<(String, bool, String)> {
    let code = code_above_the_tests(source);
    let bytes: Vec<char> = code.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut functions = Vec::new();
    let mut at = 0;
    while at + 2 < bytes.len() {
        let starts_fn = bytes[at] == 'f'
            && bytes[at + 1] == 'n'
            && bytes[at + 2].is_whitespace()
            && (at == 0 || !is_word(bytes[at - 1]));
        if !starts_fn {
            at += 1;
            continue;
        }
        let mut name_at = at + 3;
        while name_at < bytes.len() && bytes[name_at].is_whitespace() {
            name_at += 1;
        }
        let name: String = bytes[name_at..]
            .iter()
            .take_while(|c| is_word(**c))
            .collect();
        if name.is_empty() {
            at += 3;
            continue;
        }
        let line_start = bytes[..at]
            .iter()
            .rposition(|c| *c == '\n')
            .map_or(0, |newline| newline + 1);
        let prefix: String = bytes[line_start..at].iter().collect();
        let public = prefix
            .split(|c: char| !is_word(c))
            .any(|word| word == "pub");
        // The body: the first `{` outside parentheses and angle-free
        // signature text, brace-matched; a `;` first means no body.
        let mut cursor = name_at + name.len();
        let mut nest = 0_i32;
        let mut body = String::new();
        while cursor < bytes.len() {
            match bytes[cursor] {
                '(' | '[' => nest += 1,
                ')' | ']' => nest -= 1,
                ';' if nest <= 0 => break,
                '{' if nest <= 0 => {
                    let mut depth = 0_i32;
                    let mut end = cursor;
                    while end < bytes.len() {
                        match bytes[end] {
                            '{' => depth += 1,
                            '}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            _ => {}
                        }
                        end += 1;
                    }
                    body = bytes[cursor..(end + 1).min(bytes.len())].iter().collect();
                    break;
                }
                _ => {}
            }
            cursor += 1;
        }
        functions.push((name, public, body));
        at = name_at + 1;
    }
    functions
}

/// Whether the text before a `price_history` mention is a `&mut` borrow of
/// that field, with any receiver (`&mut self.price_history`,
/// `&mut p.price_history`, `&mut self\n    .price_history`, or a grouped
/// receiver such as `&mut (p.price_history)`). A `&mut` elsewhere in the body
/// is not a borrow of the field: the place expression between the token and
/// the field may hold only identifiers, paths, `*`, whitespace and, when the
/// borrow starts with one, parentheses.
fn mut_borrow_before(before: &str) -> bool {
    let trimmed = before.trim_end();
    let receiver = trimmed.strip_suffix('.').map_or(trimmed, str::trim_end);
    let Some(at) = receiver.rfind("&mut") else {
        return false;
    };
    if receiver[..at]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
    {
        return false;
    }
    let after = receiver[at + 4..].trim_start();
    if after.is_empty() {
        return true;
    }
    let place = after.strip_prefix('(').unwrap_or(after);
    place.chars().all(|c| {
        c.is_alphanumeric()
            || matches!(c, '_' | '.' | '*')
            || c.is_whitespace()
            || (after.starts_with('(') && c == ')')
    })
}

/// The `{` that encloses the byte `at`, scanning back over balanced braces.
fn enclosing_open_brace(body: &str, at: usize) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut depth = 0_i32;
    let mut index = at;
    while index > 0 {
        index -= 1;
        match bytes[index] {
            b'}' => depth += 1,
            b'{' => {
                if depth == 0 {
                    return Some(index);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// The `}` matching the `{` at `open`.
fn matching_close_brace(body: &str, open: usize) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut depth = 0_i32;
    for (offset, byte) in bytes[open..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether the `price_history` field at `start..end` is destructured by a
/// pattern, which binds a mutable or owned view of the field: a field name
/// inside a pattern, explicit (`price_history: ph`) or in shorthand
/// (`price_history,`), or a `ref mut price_history` binding. A struct literal in
/// expression position also names the field, so both field forms count only when
/// the enclosing `{ .. }` is followed by something that follows a pattern (`=`,
/// `=>`, `:` or `in`). The shorthand was read as nothing until 2026-12-31:
/// `let Self { price_history, .. } = self` hands out the same alias as the
/// explicit form, and a writer using it passed the scan.
fn destructured(body: &str, start: usize, end: usize) -> bool {
    let before = body[..start].trim_end();
    let mut words = before.rsplit(|c: char| !(c.is_alphanumeric() || c == '_'));
    if words.next() == Some("mut") && words.next() == Some("ref") {
        return true;
    }
    if !body[end..].trim_start().starts_with([':', ',', '}']) {
        return false;
    }
    let Some(open) = enclosing_open_brace(body, start) else {
        return false;
    };
    let Some(close) = matching_close_brace(body, open) else {
        return false;
    };
    let after = body[close + 1..].trim_start();
    (after.starts_with('=') && !after.starts_with("=="))
        || after.starts_with("=>")
        || after.starts_with(':')
        || after == "in"
        || after
            .strip_prefix("in")
            .is_some_and(|rest| rest.chars().next().is_some_and(char::is_whitespace))
}

/// The functions in `source`'s non-test code whose body writes the price
/// history. The methods a body may call on `price_history` are an allow-list
/// of read-only `BTreeMap` methods (`len`, `get`, `keys`, `values`, `iter`,
/// `contains_key`, `range`, `first_key_value`, `last_key_value`, `is_empty`):
/// every other method (`.insert(`, `.entry(`, `.range_mut(`, `.first_entry(`,
/// `.iter_mut(` and the rest) is a write, as are an assignment, an indexed
/// assignment (`price_history[k] = ..`), a `&mut` borrow with any receiver or
/// split across a line, and a destructuring pattern binding the field
/// (`price_history: ..`, the shorthand `price_history, ..`,
/// `ref mut price_history`). Decision 33.508: the set the reach scan and the
/// qip-api call scan start from is read off the source, not named by hand.
pub fn price_history_writers(source: &str) -> std::collections::BTreeSet<String> {
    const READ_ONLY: [&str; 10] = [
        "len",
        "get",
        "keys",
        "values",
        "iter",
        "contains_key",
        "range",
        "first_key_value",
        "last_key_value",
        "is_empty",
    ];
    let writes = |body: &str| {
        let mut from = 0;
        while let Some(at) = body[from..].find("price_history") {
            let start = from + at;
            let end = start + "price_history".len();
            from = end;
            let after = body[end..].trim_start();
            let assigns = after.starts_with('=') && !after.starts_with("==");
            if assigns || mut_borrow_before(&body[..start]) || destructured(body, start, end) {
                return true;
            }
            if let Some(rest) = after.strip_prefix('.') {
                let method: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !READ_ONLY.contains(&method.as_str()) {
                    return true;
                }
            } else if after.starts_with('[') {
                // `self.price_history[key] = ..` writes through `IndexMut`; a
                // plain `self.price_history[key]` reads.
                let mut depth = 0_i32;
                let mut index_end = None;
                for (offset, c) in after.char_indices() {
                    match c {
                        '[' => depth += 1,
                        ']' => {
                            depth -= 1;
                            if depth == 0 {
                                index_end = Some(offset + 1);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if index_end.is_some_and(|at| {
                    let next = after[at..].trim_start();
                    next.starts_with('=') && !next.starts_with("==")
                }) {
                    return true;
                }
            }
        }
        false
    };
    functions_of(source)
        .into_iter()
        .filter(|(_, _, body)| writes(body))
        .map(|(name, _, _)| name)
        .collect()
}

/// The public functions in `source`'s non-test code that reach `root` through
/// calls or path references, transitively, by name. Functions are read at any
/// indent with brace-matched bodies ([`functions_of`]). A call is `.name(`, a
/// `<Type>::name(` with any path prefix (`Self::`, `Platform::`), or a bare
/// path reference `::name` not followed by `(` or `::` (a function value
/// handed to a combinator, which somebody else calls). Comments and strings
/// are blanked first, so prose naming a function is not a call.
///
/// Used to enumerate every public way into a private writer, so a method that
/// feeds the platform a price without carrying `observe` in its name is found
/// the day it is added (R12-RISK-4112, decision 33.505). The reach passes
/// through private helpers only, so a public function is reported when it
/// reaches the root, and a function that calls that public one is not. It
/// still matches by name: a method calling an unrelated one of the same name
/// is reported, and a reported method is then reviewed, not assumed guilty.
pub fn public_functions_reaching(source: &str, root: &str) -> std::collections::BTreeSet<String> {
    let functions = functions_of(source);
    let calls = |body: &str, name: &str| {
        if body.contains(&format!(".{name}(")) {
            return true;
        }
        let needle = format!("::{name}");
        let mut from = 0;
        while let Some(found) = body[from..].find(&needle) {
            let at = from + found;
            let end = at + needle.len();
            from = end;
            let after = &body[end..];
            if after
                .chars()
                .next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                continue; // a longer name
            }
            if after.trim_start().starts_with("::") {
                continue; // a module segment, not this function
            }
            return true;
        }
        false
    };
    // Only the root and private helpers carry the reach onward: a public
    // function that reaches it is itself the finding, and letting it carry the
    // reach on would report every function that merely calls it by a name
    // another type shares (`.observe(` on a metrics registry, say).
    let mut carrying: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    carrying.insert(root.to_string());
    let mut found = std::collections::BTreeSet::new();
    loop {
        let before = (carrying.len(), found.len());
        for (name, public, body) in &functions {
            if !carrying.contains(name)
                && !found.contains(name)
                && carrying.iter().any(|known| calls(body, known))
            {
                if *public {
                    found.insert(name.clone());
                } else {
                    carrying.insert(name.clone());
                }
            }
        }
        if (carrying.len(), found.len()) == before {
            break;
        }
    }
    found
}

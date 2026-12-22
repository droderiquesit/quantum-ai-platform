//! What the pool's front-end builds fetch at build time (R12-CICD-10045,
//! decision 33.524, reader r120).
//!
//! A pool worker with no public address reaches only the hosts
//! `modules/build-pool/egress.tf` names, and a font host is not among them.
//! `frontend/landing/lib/font.js` uses `next/font/google`, which downloads its
//! fonts while Next builds, so the landing must not be built in the pool until
//! that is resolved; it is not today (`scripts/deploy-frontends.sh` submits it
//! without a worker pool, and `deploy.yml` pools only the portal). The portal had
//! one remote font, an `@import url(https://fonts.googleapis.com/...)` in a
//! stylesheet; a real `next build` of the portal (2026-12-20, Next 16.4.1) made
//! no fetch for it and its optimizer dropped it from the output, so the portal
//! rendered without those fonts. Decision 33.525 removed the dead line and kept
//! the family names with system fallbacks. This suite holds three things: the
//! landing stays out of the pool while it fetches fonts at build; no front end
//! the pool builds imports a font from Google at build time; and no stylesheet
//! of a pooled front end imports a remote URL, which a build step or a browser
//! would have to fetch and a pool worker could not.

use qip_acceptance::{files_with_extension, read, repository_root};

const DEPLOY_FRONTENDS: &str = "scripts/deploy-frontends.sh";
const DEPLOY: &str = ".github/workflows/deploy.yml";

/// Source files whose text may import a font Next fetches at build time.
const SOURCE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts"];

/// Whether a source file's code (comments dropped) names a Google font module:
/// `next/font/google` or the older `@next/font/google`, as a static import, an
/// aliased import, a `require`, a dynamic `import()`, or the loader's
/// `target.css` form. The module path is the thing, whatever surrounds it. A
/// path assembled from pieces at run time is not caught, and the corpus test
/// says so.
fn imports_a_google_font(source: &str) -> bool {
    without_js_comments(source)
        .lines()
        .any(|l| l.contains("font/google"))
}

/// `source` with its comments replaced by a space, a comment being recognised
/// only where it starts outside a string or a template literal. Cutting each
/// line at its first `//` read `const u = 'https://x'; import ... from
/// 'next/font/google'` as ending inside the string and admitted the import
/// (reader r122). A quote opened and not closed on its line ends with the line,
/// so a stray quote in a regular expression cannot hide the rest of the file;
/// a template literal runs to its closing backtick, `${}` included, which keeps
/// more text than strictly code and so errs toward a finding.
fn without_js_comments(source: &str) -> String {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::with_capacity(source.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match (c, next) {
            ('/', Some('/')) => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                i += 2;
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    if chars[i] == '\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
                i += 2;
                out.push(' ');
            }
            ('\'' | '"' | '`', _) => {
                let quote = c;
                out.push(c);
                i += 1;
                while i < chars.len() {
                    let d = chars[i];
                    if d == '\\' {
                        out.push(d);
                        if let Some(&e) = chars.get(i + 1) {
                            out.push(e);
                        }
                        i += 2;
                        continue;
                    }
                    if d == '\n' && quote != '`' {
                        break;
                    }
                    out.push(d);
                    i += 1;
                    if d == quote {
                        break;
                    }
                }
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Every remote `@import` in a stylesheet, comments dropped: the statement runs
/// to its `;`, and it is remote when it names an `http://` or `https://` URL or
/// a protocol-relative `//host` one, in `url(...)` or a quoted string, with or
/// without a `layer()` or media suffix. A relative path is local and is not a
/// finding.
fn remote_css_imports(css: &str) -> Vec<String> {
    let mut code = String::new();
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        code.push_str(&rest[..at]);
        match rest[at + 2..].find("*/") {
            Some(end) => rest = &rest[at + 2 + end + 2..],
            None => {
                rest = "";
                break;
            }
        }
    }
    code.push_str(rest);
    let mut found = Vec::new();
    // At-rule names and `url` ignore ASCII case in CSS, so `@IMPORT URL(...)`
    // loads in a browser as `@import url(...)` does. Lowercasing ASCII keeps
    // every byte offset, so the statement is read from the original text.
    let lower = code.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find("@import") {
        let begin = from + at + "@import".len();
        let end = lower[begin..].find(';').map_or(lower.len(), |i| begin + i);
        let statement = code[begin..end].trim();
        let folded = lower[begin..end].trim();
        let target = folded
            .trim_start_matches(|c: char| c == '(' || c.is_whitespace())
            .trim_start_matches("url")
            .trim_start_matches(|c: char| c == '(' || c == '"' || c == '\'' || c.is_whitespace());
        if target.starts_with("http://")
            || target.starts_with("https://")
            || target.starts_with("//")
        {
            found.push(statement.to_string());
        }
        from = begin;
    }
    found
}

/// Source text of a front end the pool builds, its own tree and the workspace
/// packages it bundles, as (path, text) pairs.
fn front_end_sources(directory: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for extension in SOURCE_EXTENSIONS {
        for path in files_with_extension(directory, extension) {
            let name = path.to_string_lossy().into_owned();
            if name.contains("node_modules") || name.contains("/.next/") {
                continue;
            }
            found.push((name, std::fs::read_to_string(&path).unwrap_or_default()));
        }
    }
    found
}

/// The front ends `deploy.yml` builds through the pool, from the matrix's
/// `dockerfile:` entries: each is (name, the directories Next builds from, which
/// are the app's own and the workspace packages it bundles).
fn pooled_front_ends(deploy: &str) -> Vec<(&'static str, Vec<&'static str>)> {
    let mut found = Vec::new();
    for line in deploy
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
    {
        if line == "dockerfile: infrastructure/docker/portal.Dockerfile" {
            found.push(("portal", vec!["frontend/portal", "frontend/packages"]));
        }
        if line == "dockerfile: infrastructure/docker/landing.Dockerfile" {
            found.push(("landing", vec!["frontend/landing"]));
        }
    }
    found
}

/// The landing fetches fonts at build time, so it is built outside the pool, in
/// `scripts/deploy-frontends.sh`'s own Cloud Build submit with no `--worker-pool`
/// and not in `deploy.yml`'s matrix. Moving it into the pool, by either route,
/// fails here until its font fetch is resolved, at which point the first
/// assertion no longer holds and the landing may move. The failure this
/// prevents: a landing that builds on the default pool today and fails at
/// `next build` the first time it is pooled with private egress on, naming a
/// font host nobody can see in the egress rules.
///
/// Mutation: add `--worker-pool` to the landing's submit (or any submit in the
/// script); add the landing's Dockerfile to `deploy.yml`'s matrix; each fails.
#[test]
fn the_landing_is_built_outside_the_pool_while_it_fetches_fonts_at_build_time() {
    let font = read("frontend/landing/lib/font.js");
    let fetches_fonts = imports_a_google_font(&font);
    assert!(
        fetches_fonts,
        "premise: the landing still imports a Google font at build time; if this fails the \
         landing's font fetch is resolved and this test and its sibling may be retired"
    );
    let script = read(DEPLOY_FRONTENDS);
    let code: Vec<&str> = script
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    let landing_at = code
        .iter()
        .position(|l| l.contains("algorik-landing") && l.contains("building landing image"))
        .expect("premise: the script has a landing section");
    let submits = code
        .iter()
        .enumerate()
        .filter(|(_, l)| l.contains("gcloud builds submit"))
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    assert!(
        submits.iter().any(|i| *i > landing_at),
        "premise: the landing is built by a Cloud Build submit after its heading"
    );
    assert!(
        !code.iter().any(|l| l.contains("--worker-pool")),
        "scripts/deploy-frontends.sh passes --worker-pool, which would build the landing in the \
         pool, where its build-time font fetch has no route"
    );
    let deploy = read(DEPLOY);
    assert!(
        !pooled_front_ends(&deploy)
            .iter()
            .any(|(name, _)| *name == "landing"),
        "deploy.yml's matrix builds the landing, which would put it in the pool"
    );
    assert!(
        pooled_front_ends(&deploy)
            .iter()
            .any(|(name, _)| *name == "portal"),
        "premise: deploy.yml pools the portal"
    );
}

/// No front end the pool builds imports a font from Google at build time. The
/// portal today: its source and the workspace packages Next bundles into it.
/// Its one remote font, `@import url(https://fonts.googleapis.com/...)` in
/// `signalaix.css`, is a stylesheet import and not a module Next resolves: a
/// real build made no fetch for it and dropped it from the output (see the lane
/// JSON), so it is not a build-time fetch either way.
///
/// Mutation: plant `import { Inter } from "next/font/google"` in the portal's
/// source or in a workspace package; each fails naming the file.
#[test]
fn no_front_end_the_pool_builds_imports_a_google_font_at_build_time() {
    let deploy = read(DEPLOY);
    let pooled = pooled_front_ends(&deploy);
    assert!(
        !pooled.is_empty(),
        "premise: deploy.yml pools at least the portal"
    );
    let mut scanned = 0;
    for (name, directories) in pooled {
        for directory in directories {
            let sources = front_end_sources(directory);
            scanned += sources.len();
            for (path, text) in sources {
                assert!(
                    !imports_a_google_font(&text),
                    "{name}'s build imports a Google font at build time, which the pool cannot \
                     fetch: {path}"
                );
            }
        }
    }
    assert!(
        scanned > 50,
        "premise: the portal's and the packages' sources were read, scanned {scanned}"
    );
    // No stylesheet of a pooled front end imports a remote URL (decision
    // 33.525 removed the portal's: a pool worker could not fetch it, and a
    // browser was never given it).
    let mut sheets = 0;
    for (name, directories) in pooled_front_ends(&deploy) {
        for directory in directories {
            for path in files_with_extension(directory, "css") {
                let text = std::fs::read_to_string(&path).unwrap_or_default();
                if path.to_string_lossy().contains("node_modules")
                    || path.to_string_lossy().contains("/.next/")
                {
                    continue;
                }
                sheets += 1;
                assert_eq!(
                    remote_css_imports(&text),
                    Vec::<String>::new(),
                    "{name}: {} imports a remote stylesheet",
                    path.display()
                );
            }
        }
    }
    assert!(
        sheets >= 2,
        "premise: the portal's stylesheets were read, read {sheets}"
    );
    assert!(repository_root().join("frontend/portal").exists());
}

/// The scan, against the forms a careless one would pass: an aliased import, a
/// dynamic `import()`, a `require`, the older package name, the loader's
/// `target.css` path, and a double-quoted and single-quoted form; and the forms
/// that must pass: a comment that names the module, and `next/font/local`. A
/// path built from pieces at run time (`"next/font/" + "google"`) is not read
/// and is not claimed to be.
///
/// Mutation: make the scan read only `import ... from` lines, or only
/// double-quoted paths, or keep comment lines; each fails a case here.
#[test]
fn the_google_font_scan_refuses_every_import_form_and_admits_the_local_one() {
    for (name, source) in [
        ("an import", "import { Inter } from \"next/font/google\";\n"),
        (
            "an aliased import",
            "import { Inter as Body } from 'next/font/google'\n",
        ),
        (
            "a dynamic import",
            "const f = await import('next/font/google');\n",
        ),
        (
            "a require",
            "const { Inter } = require(\"next/font/google\");\n",
        ),
        (
            "the older package",
            "import { Inter } from \"@next/font/google\";\n",
        ),
        (
            "the loader's target.css",
            "import f from 'next/font/google/target.css?{\"path\":\"a.js\"}';\n",
        ),
        (
            "a url in a string before the import on one line",
            "const u = 'https://x'; import { Inter } from 'next/font/google'\n",
        ),
        (
            "a block comment before the import on one line",
            "/* x */ import { Inter } from 'next/font/google'\n",
        ),
        (
            "a block comment closed before the import on a later line",
            "/* one\n two */\nimport { Inter } from 'next/font/google'\n",
        ),
        (
            "a stray quote in a regular expression on an earlier line",
            "const r = /'/;\nimport { Inter } from 'next/font/google'\n",
        ),
        (
            "an import after code on the line",
            "export const x = 1; import { Roboto } from 'next/font/google';\n",
        ),
    ] {
        assert!(
            imports_a_google_font(source),
            "the scan admitted {name}: {source}"
        );
    }
    for (name, source) in [
        (
            "a line comment",
            "// we used to import from next/font/google\n",
        ),
        (
            "a block comment",
            "/*\n * next/font/google is not used here\n */\nconst a = 1;\n",
        ),
        (
            "a trailing comment after a local font import",
            "import localFont from 'next/font/local' // not next/font/google\n",
        ),
        (
            "a comment opened after a url string",
            "const u = 'https://x'; // next/font/google was removed\n",
        ),
        (
            "a local font",
            "import localFont from \"next/font/local\";\n",
        ),
        (
            "a stylesheet import",
            "@import url(\"https://fonts.googleapis.com/css2?family=Inter\");\n",
        ),
    ] {
        assert!(
            !imports_a_google_font(source),
            "the scan refused {name}: {source}"
        );
    }
}

/// The remote-import scan, against the forms a careless one would pass: a quoted
/// and a `url()` import, a protocol-relative one, `http://`, a `layer()` suffix,
/// one after other rules, and several in a row; and it must admit a relative
/// import, a data URL, and an import inside a comment.
///
/// Mutation: make the scan read only `https://`, only `url(` forms, or keep
/// comments; each fails a case here.
#[test]
fn the_remote_css_import_scan_refuses_every_remote_form_and_admits_the_local_ones() {
    for (name, css) in [
        (
            "a url() import",
            "@import url(\"https://fonts.googleapis.com/css2?family=Inter\");\n",
        ),
        (
            "an unquoted url()",
            "@import url(https://fonts.googleapis.com/css2);\n",
        ),
        (
            "a quoted string",
            "@import \"https://example.org/a.css\";\n",
        ),
        (
            "a single-quoted string",
            "@import 'https://example.org/a.css';\n",
        ),
        (
            "a protocol-relative url",
            "@import url(//fonts.googleapis.com/css2);\n",
        ),
        ("plain http", "@import url('http://example.org/a.css');\n"),
        (
            "an upper-case at-rule",
            "@IMPORT url(\"https://fonts.googleapis.com/css2\");\n",
        ),
        (
            "a mixed-case at-rule",
            "@Import url(\"https://fonts.googleapis.com/css2\");\n",
        ),
        (
            "an upper-case url()",
            "@import URL(https://fonts.googleapis.com/css2);\n",
        ),
        (
            "an upper-case scheme",
            "@import \"HTTPS://example.org/a.css\";\n",
        ),
        (
            "an import split across lines",
            "@import\n  url(\"https://fonts.googleapis.com/css2\")\n  layer(base);\n",
        ),
        (
            "a quote with no space",
            "@import\"https://example.org/a.css\";\n",
        ),
        (
            "a layer suffix",
            "@import url(\"https://example.org/a.css\") layer(base);\n",
        ),
        (
            "one after other rules",
            "a { color: red; }\n@import url(\"https://example.org/a.css\");\n",
        ),
        (
            "a second one after a local one",
            "@import \"./a.css\";\n@import url(\"https://example.org/b.css\");\n",
        ),
    ] {
        assert!(
            !remote_css_imports(css).is_empty(),
            "the scan admitted {name}: {css}"
        );
    }
    for (name, css) in [
        ("a relative import", "@import \"./local.css\";\n"),
        ("a relative url()", "@import url(\"../local.css\");\n"),
        (
            "a commented-out import",
            "/* @import url(\"https://example.org/a.css\"); */\na { color: red; }\n",
        ),
        (
            "a font-family that names a family",
            "a { font-family: \"Inter\", system-ui, sans-serif; }\n",
        ),
    ] {
        assert_eq!(
            remote_css_imports(css),
            Vec::<String>::new(),
            "the scan refused {name}: {css}"
        );
    }
}

/// The portal keeps the family names `Rajdhani` and `Inter` and each is followed
/// by an explicit system stack ending in a generic family, so the rendering is
/// what users see without the fonts (decision 33.525) and nothing depends on a
/// font the page no longer fetches. A `font-family` that names either and stops
/// at `sans-serif` alone is the form that was removed.
///
/// Mutation: restore `font-family: "Inter", sans-serif;`; fails.
#[test]
fn the_portals_named_font_families_keep_an_explicit_system_stack() {
    let css = read("frontend/portal/src/app/signalaix.css");
    let mut named = 0;
    for line in css
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("font-family:"))
    {
        if line.contains("\"Rajdhani\"") || line.contains("\"Inter\"") {
            named += 1;
            assert!(
                line.contains("system-ui")
                    && line.contains("sans-serif")
                    && line.matches(',').count() >= 3,
                "{line} names a font the page no longer fetches without a system stack"
            );
        }
    }
    assert_eq!(
        named, 2,
        "premise: the two named families are still declared"
    );
    assert_eq!(
        remote_css_imports(&css),
        Vec::<String>::new(),
        "the dead remote @import is back in signalaix.css"
    );
    assert!(
        !css.lines()
            .map(str::trim)
            .any(|l| l.to_ascii_lowercase().starts_with("@import")),
        "an @import statement is back in signalaix.css"
    );
}

/// A module with an `.mts` or `.cts` extension is read like any other source
/// file of a pooled front end. The scan listed six extensions and a Google font
/// import in either of these two was never looked at (reader r122).
///
/// Mutation: drop `mts` and `cts` from `SOURCE_EXTENSIONS`; this fails.
#[test]
fn the_source_scan_reads_mts_and_cts_modules() {
    let dir = std::env::temp_dir().join(format!("qip-frontend-sources-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    for name in ["a.mts", "b.cts"] {
        std::fs::write(dir.join(name), "import { Inter } from 'next/font/google'\n")
            .expect("write the planted module");
    }
    let sources = front_end_sources(&dir.to_string_lossy());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        sources.len(),
        2,
        "premise: both planted modules were read: {sources:?}"
    );
    assert!(
        sources.iter().all(|(_, text)| imports_a_google_font(text)),
        "a planted Google font import in an .mts or .cts file was not seen"
    );
}

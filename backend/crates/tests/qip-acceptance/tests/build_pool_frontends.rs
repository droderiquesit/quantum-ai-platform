//! What the pool's front-end builds fetch at build time (R12-CICD-10045,
//! decision 33.524, reader r120).
//!
//! A pool worker with no public address reaches only the hosts
//! `modules/build-pool/egress.tf` names, and a font host is not among them.
//! `frontend/landing/lib/font.js` uses `next/font/google`, which downloads its
//! fonts while Next builds, so the landing must not be built in the pool until
//! that is resolved; it is not today (`scripts/deploy-frontends.sh` submits it
//! without a worker pool, and `deploy.yml` pools only the portal). The portal's
//! one remote font is an `@import url(https://fonts.googleapis.com/...)` in a
//! stylesheet; a real `next build` of the portal (2026-12-20, Next 16.4.1) shows
//! no build-time fetch for it, and shows more: the optimizer warns the import is
//! not first in its rule list and DROPS it, so the compiled CSS holds no font URL
//! at all. That is outside this suite's question (the pool never needs a font
//! host for it) and is recorded in the lane JSON as a separate defect. This suite
//! holds two halves: the landing stays out of the pool while it fetches fonts at
//! build, and no front end the pool builds imports a font from Google at build
//! time.

use qip_acceptance::{files_with_extension, read, repository_root};

const DEPLOY_FRONTENDS: &str = "scripts/deploy-frontends.sh";
const DEPLOY: &str = ".github/workflows/deploy.yml";

/// Source files whose text may import a font Next fetches at build time.
const SOURCE_EXTENSIONS: [&str; 6] = ["ts", "tsx", "js", "jsx", "mjs", "cjs"];

/// Whether a source file's code (comments dropped) names a Google font module:
/// `next/font/google` or the older `@next/font/google`, as a static import, an
/// aliased import, a `require`, a dynamic `import()`, or the loader's
/// `target.css` form. The module path is the thing, whatever surrounds it. A
/// path assembled from pieces at run time is not caught, and the corpus test
/// says so.
fn imports_a_google_font(source: &str) -> bool {
    source
        .lines()
        .map(|l| l.split("//").next().unwrap_or_default())
        .any(|l| !l.trim_start().starts_with('*') && l.contains("font/google"))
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
    // The remote font is a stylesheet @import of a URL, not a module Next
    // resolves, so the module scan above cannot see it and need not.
    let css = read("frontend/portal/src/app/signalaix.css");
    assert!(
        css.contains("@import url(\"https://fonts.googleapis.com/"),
        "premise: the portal's remote font is a stylesheet import"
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

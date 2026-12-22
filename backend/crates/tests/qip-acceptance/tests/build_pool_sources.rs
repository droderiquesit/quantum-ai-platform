//! What the private build pool's build may pull (R12-CICD-10045; decision
//! 33.466): nothing from Docker Hub by a direct reference, and no crate from
//! anywhere but crates.io, under `--locked`.
//!
//! A worker with no public address reaches Docker Hub through the one remote
//! repository `modules/build-pool` creates and crates.io through two hostnames
//! the egress rule allows. Artifact Registry has no Cargo remote, so crates.io
//! is reached directly, and a crate source anywhere else would be a host the
//! rule does not allow and a supply chain nobody reviewed. The base images
//! still come from Docker Hub by digest today; moving them onto the remote is a
//! release act, because a build must show the image id still agrees, so the
//! two implicit Docker Hub references that exist are pinned here and a third
//! is refused.

use qip_acceptance::read;

/// The Dockerfiles the pool's build path covers: the workspace binaries' own and
/// the two front ends'. `deploy.yml` pools the portal; the landing stays in the
/// list for strictness although `scripts/deploy-frontends.sh` builds it outside
/// the pool today (decision 33.524), so moving it in later meets the rules here.
const POOL_DOCKERFILES: [&str; 3] = [
    "infrastructure/docker/Dockerfile",
    "infrastructure/docker/portal.Dockerfile",
    "infrastructure/docker/landing.Dockerfile",
];

/// The implicit Docker Hub references the build path holds today, each pinned
/// by digest. Moving one onto the remote removes it from here in the same
/// reviewed change; adding one is refused.
const IMPLICIT_DOCKER_HUB_BASES: [&str; 2] = [
    "rust:1.94-alpine@sha256:77237dd363a0b127bb5ef532c2d64c0deb380b738e43a9c4bdac73398d6d0a08",
    "node:22-alpine@sha256:c610fcdfb1d5b4740dd70c284ed3cb16bb857e0f7166196e36a5501df7a3aa32",
];

const DOCKER_HUB_HOSTS: [&str; 4] = [
    "docker.io",
    "index.docker.io",
    "registry-1.docker.io",
    "registry.hub.docker.com",
];

/// The image a `FROM` line names, or `None` for a line that is not one.
fn from_image(line: &str) -> Option<&str> {
    line.trim_start()
        .strip_prefix("FROM ")
        .and_then(|rest| rest.split_whitespace().next())
}

/// Whether `image` has no registry host: its first path component is not a
/// host (no `.` or `:`, and not `localhost`), so Docker resolves it on Hub.
fn is_implicit_hub(image: &str) -> bool {
    match image.split_once('/') {
        None => true,
        Some((first, _)) => !(first.contains('.') || first.contains(':') || first == "localhost"),
    }
}

/// Mutation: write `docker.io/` before a base image; add a third implicit
/// Hub `FROM`; change a pinned digest; or name Hub in the Cloud Build recipe.
/// Each fails naming the file and the line.
#[test]
fn no_dockerfile_or_recipe_in_the_pools_build_path_pulls_from_docker_hub_directly() {
    let mut implicit: Vec<String> = Vec::new();
    for path in POOL_DOCKERFILES {
        let text = read(path);
        let mut froms = 0;
        for line in text.lines() {
            let code = line.split('#').next().unwrap_or_default();
            for host in DOCKER_HUB_HOSTS {
                assert!(
                    !code.contains(host),
                    "{path}: `{line}` names Docker Hub's host {host} directly"
                );
            }
            let Some(image) = from_image(code) else {
                continue;
            };
            froms += 1;
            if image == "scratch" || image.starts_with("${") {
                continue;
            }
            if is_implicit_hub(image) {
                implicit.push(image.to_string());
            }
        }
        assert!(
            froms >= 2,
            "premise: {path} has its FROM lines, read {froms}"
        );
    }
    let recipe = read("infrastructure/cloudbuild/build-image.yaml");
    for host in DOCKER_HUB_HOSTS {
        assert!(
            !recipe.contains(host),
            "the Cloud Build recipe names Docker Hub's host {host} directly"
        );
    }
    implicit.sort();
    implicit.dedup();
    let mut pinned: Vec<String> = IMPLICIT_DOCKER_HUB_BASES
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    pinned.sort();
    assert_eq!(
        implicit, pinned,
        "the build path's implicit Docker Hub references are not the two pinned ones; moving one \
         onto the remote, or adding one, is a reviewed change to this list"
    );
}

/// Every crate in the lockfile comes from crates.io, no manifest or cargo
/// configuration redirects a source, and the Dockerfile's cargo build is
/// `--locked`. The failure this prevents: a git dependency or a `replace-with`
/// that reaches a host the pool's egress rule does not allow, or one that is
/// allowed to and nobody reviewed.
///
/// Mutation: change one lockfile source to a `git+` URL; add a `[source]`
/// table or `replace-with` to the cargo configuration; add a `git =`
/// dependency to a manifest; take `--locked` off the Dockerfile's build. Each
/// fails.
#[test]
fn every_crate_comes_from_crates_io_and_the_pools_cargo_build_is_locked() {
    let lock = read("backend/Cargo.lock");
    let sources: Vec<&str> = lock
        .lines()
        .filter_map(|line| line.strip_prefix("source = "))
        .collect();
    assert!(
        sources.len() > 20,
        "premise: the lockfile's third-party sources were read, read {}",
        sources.len()
    );
    for source in &sources {
        assert_eq!(
            *source, "\"registry+https://github.com/rust-lang/crates.io-index\"",
            "a crate comes from somewhere other than crates.io"
        );
    }
    let mut manifests = qip_acceptance::files_with_extension("backend", "toml");
    // Cargo's own files only: `deny.toml` is cargo-deny's, whose `[sources]`
    // table is a policy and not a redirect.
    manifests.retain(|path| {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        !path.to_string_lossy().contains("/target/")
            && matches!(name.as_deref(), Some("Cargo.toml" | "config.toml"))
    });
    assert!(
        manifests.len() > 40,
        "premise: the workspace's manifests were found"
    );
    for path in manifests {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
            for needle in ["replace-with", "[source", "[patch", "[registries", "git = "] {
                assert!(
                    !line.contains(needle),
                    "{}: `{line}` redirects or adds a crate source",
                    path.display()
                );
            }
            assert!(
                !line.contains("registry = "),
                "{}: `{line}` names a registry other than crates.io",
                path.display()
            );
        }
    }
    let dockerfile = read("infrastructure/docker/Dockerfile");
    let builds: Vec<&str> = dockerfile
        .lines()
        .filter(|line| line.contains("cargo build"))
        .collect();
    assert!(
        !builds.is_empty(),
        "premise: the Dockerfile builds with cargo"
    );
    for line in builds {
        assert!(
            line.contains("--locked"),
            "`{line}` builds without --locked"
        );
    }
}

//! R12-SEC-9128 (decision 33.307 c): the post-deploy evidence check,
//! `scripts/cas-leaf-evidence.sh`, held to the template `security.tf`
//! declares, and proven to tell a good leaf from a bad one before any
//! deployment exists to run it against.
//!
//! Two halves. The script's figures are pinned to the Terraform: its default
//! lifetime is `variables.tf`'s `max_certificate_lifetime_hours` default, and
//! the pool and template both issue client- and server-auth leaves that are
//! not CAs, which is what the script asserts. Then the script runs on
//! certificates generated here with openssl: a leaf shaped as the template
//! issues it passes and writes an evidence file saying so; a leaf missing
//! clientAuth, a leaf from another root, and a leaf living thirty days each
//! fail, and each failure is named in the evidence file.
//!
//! Mutations: delete the clientAuth check from the script (the
//! missing-clientAuth leaf passes); drop the `openssl verify` refusal (the
//! foreign leaf's failure no longer names the pool root); drop the lifetime
//! ceiling (the thirty-day leaf passes); raise `DEFAULT_LIFETIME_SECS` (the
//! pin to `variables.tf` fails); compare the issuer against itself (the
//! second test's leaf, which `openssl verify` admits, passes).

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    qip_acceptance::repository_root()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// A whole `KEY=value` line of the script, so a substring of another
/// variable's name cannot satisfy it.
fn script_constant(script: &str, key: &str) -> u64 {
    script
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}=")))
        .unwrap_or_else(|| panic!("the script declares no {key}"))
        .trim()
        .parse()
        .unwrap_or_else(|error| panic!("{key} is not a number: {error}"))
}

#[test]
fn the_evidence_check_holds_the_templates_lifetime_and_key_usage() {
    let script = read("scripts/cas-leaf-evidence.sh");
    let variables = read("infrastructure/terraform/variables.tf");
    let security = read("infrastructure/terraform/security.tf");

    let hours: u64 = variables
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_prefix("max_certificate_lifetime_hours = optional(number, ")
                .and_then(|rest| rest.strip_suffix(')'))
        })
        .expect("variables.tf states the lifetime default")
        .parse()
        .expect("a whole number of hours");
    assert_eq!(
        script_constant(&script, "DEFAULT_LIFETIME_SECS"),
        hours * 3600,
        "the evidence check's default lifetime is not the template's"
    );

    // The template issues what the script asserts: client and server auth,
    // never a CA, at the pool's lifetime.
    let template = &security[security
        .find("resource \"google_privateca_certificate_template\" \"workload\"")
        .expect("the workload template")..];
    for property in ["server_auth = true", "client_auth = true", "is_ca = false"] {
        assert!(template.contains(property), "the template lost {property}");
    }
    assert!(template.contains("maximum_lifetime = local.cas_maximum_lifetime"));
    for check in [
        "TLS Web Server Authentication",
        "TLS Web Client Authentication",
        "CA:FALSE",
        "openssl verify -CAfile",
    ] {
        assert!(script.contains(check), "the script does not check {check}");
    }
    assert!(
        !Path::new("scripts")
            .join("check-cas-leaf-evidence.sh")
            .exists(),
        "the check must not sit on a protected scripts/check-*.sh path"
    );
}

/// openssl, run in `dir`, refusing quietly-wrong runs.
fn openssl(dir: &Path, args: &[&str]) {
    let status = Command::new("openssl")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("openssl runs");
    assert!(
        status.status.success(),
        "openssl {args:?}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

/// A self-signed P-256 root named `name` in `dir`.
fn root_ca(dir: &Path, name: &str) {
    openssl(
        dir,
        &[
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
            "-nodes",
            "-keyout",
            &format!("{name}.key"),
            "-out",
            &format!("{name}.pem"),
            "-days",
            "30",
            "-subj",
            &format!("/O=Algorik/CN={name}"),
            "-addext",
            "basicConstraints=critical,CA:TRUE,pathlen:0",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
        ],
    );
}

/// A leaf signed by root `by`, living `days`, with extended key usage `eku`.
fn leaf(dir: &Path, name: &str, by: &str, days: &str, eku: &str) {
    openssl(
        dir,
        &[
            "req",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
            "-nodes",
            "-keyout",
            &format!("{name}.key"),
            "-out",
            &format!("{name}.csr"),
            "-subj",
            "/CN=leaf",
        ],
    );
    std::fs::write(
        dir.join(format!("{name}.ext")),
        format!(
            "basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage={eku}\nsubjectAltName=DNS:qip-edge-dev.project.iam.gserviceaccount.com\n"
        ),
    )
    .unwrap();
    openssl(
        dir,
        &[
            "x509",
            "-req",
            "-in",
            &format!("{name}.csr"),
            "-CA",
            &format!("{by}.pem"),
            "-CAkey",
            &format!("{by}.key"),
            "-CAcreateserial",
            "-out",
            &format!("{name}.pem"),
            "-days",
            days,
            "-extfile",
            &format!("{name}.ext"),
        ],
    );
}

/// Run the script on `name.pem` against `pool.pem`; the exit code and the
/// evidence file it wrote.
fn evidence(dir: &Path, name: &str) -> (Option<i32>, serde_json::Value) {
    let out = dir.join(format!("{name}.json"));
    let status = Command::new("bash")
        .arg(root().join("scripts/cas-leaf-evidence.sh"))
        .args(["--leaf"])
        .arg(dir.join(format!("{name}.pem")))
        .arg("--root-pem")
        .arg(dir.join("pool.pem"))
        .arg("--out")
        .arg(&out)
        .output()
        .expect("the script runs");
    let text = std::fs::read_to_string(&out).unwrap_or_else(|error| {
        panic!(
            "no evidence file for {name}: {error}; stderr: {}",
            String::from_utf8_lossy(&status.stderr)
        )
    });
    (status.status.code(), serde_json::from_str(&text).unwrap())
}

#[test]
fn the_evidence_check_passes_a_template_shaped_leaf_and_names_each_fault() {
    let dir = std::env::temp_dir().join(format!("qip-cas-evidence-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    root_ca(&dir, "pool");
    root_ca(&dir, "elsewhere");
    leaf(&dir, "good", "pool", "1", "serverAuth,clientAuth");
    leaf(&dir, "server_only", "pool", "1", "serverAuth");
    leaf(&dir, "foreign", "elsewhere", "1", "serverAuth,clientAuth");
    leaf(&dir, "month", "pool", "30", "serverAuth,clientAuth");

    let (code, good) = evidence(&dir, "good");
    assert_eq!(code, Some(0), "{good}");
    assert_eq!(good["passed"], true);
    assert_eq!(good["lifetime_secs"], 86_400);
    assert_eq!(good["server_auth"], true);
    assert_eq!(good["client_auth"], true);
    assert_eq!(good["is_ca"], false);
    assert_eq!(good["issuer"], good["pool_root"]);

    for (name, fault) in [
        ("server_only", "lacks clientAuth"),
        ("foreign", "does not verify against the pool root"),
        ("month", "the leaf lives 2592000s"),
    ] {
        let (code, found) = evidence(&dir, name);
        assert_eq!(code, Some(1), "{name} passed: {found}");
        assert_eq!(found["passed"], false);
        let failures = found["failures"].as_array().unwrap();
        assert!(
            failures
                .iter()
                .any(|failure| failure.as_str().unwrap_or("").contains(fault)),
            "{name}: {failures:?}"
        );
    }
    let _removed = std::fs::remove_dir_all(&dir);
}

/// The issuer check is not a second copy of `openssl verify`. `--root-pem`
/// may hold more than one certificate — `pemCaCertificates` is a list, and a
/// pool mid-rotation answers with two — and `openssl verify -CAfile` trusts
/// every one of them, while the script names the *first* as the pool root.
/// So a leaf a second certificate in the bundle issued verifies and is
/// still not the pool root's. The second certificate here carries the pool
/// root's own key under another subject, so the leaf is signed by the pool's
/// key and names a different issuer: the one shape `openssl verify` admits
/// and the issuer comparison exists to refuse. An earlier version of this
/// suite recorded the comparison as a survivor, because its only foreign
/// leaf came from a root outside the bundle, which `openssl verify` already
/// refused.
///
/// Mutation: compare the issuer against itself in the script (this leaf
/// passes).
#[test]
fn a_leaf_another_certificate_in_the_root_bundle_issued_is_not_the_pool_roots() {
    let dir = std::env::temp_dir().join(format!("qip-cas-renamed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    root_ca(&dir, "pool");
    // The pool root's key under another subject.
    openssl(
        &dir,
        &[
            "req",
            "-x509",
            "-key",
            "pool.key",
            "-out",
            "renamed.pem",
            "-days",
            "30",
            "-subj",
            "/O=Algorik/CN=renamed",
            "-addext",
            "basicConstraints=critical,CA:TRUE,pathlen:0",
            "-addext",
            "keyUsage=critical,keyCertSign,cRLSign",
        ],
    );
    std::fs::copy(dir.join("pool.key"), dir.join("renamed.key")).unwrap();
    leaf(
        &dir,
        "renamed_leaf",
        "renamed",
        "1",
        "serverAuth,clientAuth",
    );
    leaf(&dir, "good", "pool", "1", "serverAuth,clientAuth");
    // The bundle the script is handed: the pool root first, then the other.
    let bundle = format!(
        "{}{}",
        std::fs::read_to_string(dir.join("pool.pem")).unwrap(),
        std::fs::read_to_string(dir.join("renamed.pem")).unwrap()
    );
    std::fs::write(dir.join("pool.pem"), bundle).unwrap();

    // Premise: `openssl verify` admits the leaf against the bundle, so only
    // the issuer comparison stands between it and a pass.
    let verified = Command::new("openssl")
        .args(["verify", "-CAfile", "pool.pem", "renamed_leaf.pem"])
        .current_dir(&dir)
        .output()
        .expect("openssl runs");
    assert!(
        verified.status.success(),
        "premise: openssl verify admits the leaf: {}",
        String::from_utf8_lossy(&verified.stdout)
    );
    // And the bundle still passes the pool root's own leaf.
    let (code, good) = evidence(&dir, "good");
    assert_eq!(code, Some(0), "{good}");

    let (code, found) = evidence(&dir, "renamed_leaf");
    assert_eq!(
        code,
        Some(1),
        "a leaf the renamed certificate issued passed: {found}"
    );
    let failures = found["failures"].as_array().unwrap();
    assert!(
        failures.iter().any(|failure| failure
            .as_str()
            .unwrap_or("")
            .contains("is not the pool root")),
        "{failures:?}"
    );
    let _removed = std::fs::remove_dir_all(&dir);
}

/// The evidence run executes on the execution node, so the script may call
/// only what the node's image carries: bash and openssl (with coreutils,
/// grep, sed and tr). A reader found it needed jq, and the release step
/// fetched the root with gcloud, neither of which the node is known to
/// carry. The step now hands the script the roots the node's startup script
/// already wrote, and this holds the two together: no `jq` or `gcloud`
/// command in the script outside its comments, and the step's `--root-pem`
/// is the file the node template writes.
///
/// Mutations: restore a `jq -n` writer in the script (the first assertion
/// fails); point the step's `--root-pem` back at `root.pem` (the second
/// fails).
#[test]
fn the_evidence_run_needs_only_what_the_node_carries_and_reads_the_roots_the_node_wrote() {
    let script = read("scripts/cas-leaf-evidence.sh");
    for line in script.lines() {
        let code = line.split('#').next().unwrap_or("");
        let words: Vec<&str> = code
            .split(|c: char| c.is_whitespace() || c == '(' || c == '|' || c == ';')
            .collect();
        for tool in ["jq", "gcloud"] {
            assert!(
                !words.contains(&tool),
                "the evidence script calls {tool}, which the execution node's image does not \
                 carry: {line}"
            );
        }
    }
    let template =
        read("infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl");
    let conf_dir = template
        .lines()
        .find_map(|line| line.trim().strip_prefix("readonly CONF_DIR="))
        .expect("the node template names its configuration directory")
        .to_string();
    assert!(
        template.contains("\"$CONF_DIR/tls-trust-roots.pem\""),
        "premise: the node template writes the pool's roots under CONF_DIR"
    );
    let roots = format!("{conf_dir}/tls-trust-roots.pem");
    let step = read("docs/archive/blueprint/lanes/wave1210-release-step.md");
    let section = step
        .split("## R12-SEC-9128")
        .nth(1)
        .expect("premise: the release step has the R12-SEC-9128 section");
    let named: Vec<&str> = section
        .split("--root-pem ")
        .skip(1)
        .map(|rest| rest.split_whitespace().next().unwrap_or(""))
        .collect();
    assert!(
        !named.is_empty(),
        "premise: the step runs the evidence script"
    );
    for path in named {
        assert_eq!(
            path, roots,
            "the evidence run reads roots the node never wrote"
        );
    }
}

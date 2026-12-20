//! What the egress proxy is allowed to reach, and what it is not.
//!
//! `infrastructure/egress/envoy.yaml` is the only thing in this repository
//! that describes a path from a workload to the public internet. The adapters
//! that need it — `qip_storage::gcp`, `qip_training::vertex`,
//! `qip_quantum::provider` — refuse `https` by name and therefore hand a
//! plaintext credential to whatever that file points them at. Everything below
//! is a check on the one file that decides where that goes, and on the two
//! places it is rendered: the Envoy sidecar `modules/cloudrun` attaches beside
//! a service, and the `qip-egress.service` unit `modules/execution-node`
//! installs beside the binary.
//!
//! These are string checks on YAML and HCL rather than a parse, matching the
//! idiom in `infrastructure.rs`: they cannot understand the configuration, so
//! they can be fooled by somebody rewriting it. What they can do is fail when a
//! security property is deleted, which is the change that actually happens.
//!
//! Every test asserts its own premise before its conclusion. A check that reads
//! a file, filters it to nothing and then finds no violation is a check that
//! passes after somebody deletes the thing it was checking, and this file
//! covers a control whose absence is silent — a proxy that reaches one host too
//! many produces no error anywhere.
//!
//! That is not a hypothetical warning here; it is this file's own history. Six
//! of these checks were wrong the first time they were run, and every one of
//! them was wrong about how to read the bootstrap rather than about the
//! bootstrap: four read only the block form `key: value` while every socket
//! address is written in the flow form `{ key: value }`, one scraped the
//! `node:` block's own statistics name as a route, and one could not tell a
//! sentence about an annotation from the annotation. And for a year the
//! previous version of this suite asserted the shape of a proxy that was
//! committed commented out and never ran — a green run was evidence about a
//! design document. `values_of`, `key_count` and the premise assertions below
//! are the fix for the first; the tests at the foot of the file, which fire
//! when the proxy is detached from a workload that needs it, are the fix for
//! the second.

use qip_acceptance::{files_with_extension, read};

/// The one committed bootstrap.
const BOOTSTRAP: &str = "infrastructure/egress/envoy.yaml";
/// The ledger machine's own one-host bootstrap (R12-LEDGER-10041).
const LEDGER_BOOTSTRAP: &str = "infrastructure/egress/envoy-ledgerd.yaml";

/// The list the pipeline mirrors and attests from, and the module reads the
/// proxy image out of.
const VENDORED: &str = "infrastructure/egress/vendored-images.txt";

const CATALOGUE: &str = "infrastructure/terraform/catalogue.tf";
const PROXY_MODULE: &str = "infrastructure/terraform/modules/egress-proxy/main.tf";
const PROXY_VARIABLES: &str = "infrastructure/terraform/modules/egress-proxy/variables.tf";
const PROXY_OUTPUTS: &str = "infrastructure/terraform/modules/egress-proxy/outputs.tf";
const CLOUD_RUN_MODULE: &str = "infrastructure/terraform/modules/cloudrun/main.tf";
const NODE_MODULE: &str = "infrastructure/terraform/modules/execution-node/main.tf";
const NODE_VARIABLES: &str = "infrastructure/terraform/modules/execution-node/variables.tf";
const NODE_STARTUP: &str =
    "infrastructure/terraform/modules/execution-node/templates/startup.sh.tftpl";
const TRUST_ZONES_MODULE: &str = "infrastructure/terraform/modules/trust-zones/main.tf";
const ROOT: &str = "infrastructure/terraform/main.tf";
const ROOT_VARIABLES: &str = "infrastructure/terraform/variables.tf";

/// Where every listener binds, and the only address a co-located adapter is
/// ever configured with.
const LOOPBACK: &str = "127.0.0.1";
/// The one address the bootstrap opens wider, and only for `health`.
const WILDCARD: &str = "0.0.0.0";

/// The trust store every upstream is verified against.
///
/// The path the distroless Envoy image carries. A `validation_context` naming
/// a file that is not in the image fails closed — Envoy refuses to start — so
/// this is checked for drift rather than for danger.
const CA_BUNDLE: &str = "/etc/ssl/certs/ca-certificates.crt";

/// The vendor hosts the proxy may reach, and the adapter each was derived from.
///
/// Written here as a second copy of the bootstrap's list on purpose. The point
/// of an allowlist is that widening it is deliberate, and a test that read the
/// list out of the file it is checking would agree with every widening. Adding
/// a destination is therefore three edits — the bootstrap, the root's
/// `egress_allowed_upstreams`, and this — and a reviewer who sees all of them.
///
/// Each entry names where it came from, because "why is this host here" is the
/// question a reviewer of the *next* entry will need answered by example.
const ALLOWED_UPSTREAMS: [(&str, &str); 7] = [
    (
        "storage.googleapis.com",
        "qip_storage::gcp::storage — its own requirement string names the host, \
         and it is reached through QIP_GCP_ENDPOINT",
    ),
    (
        "bigquery.googleapis.com",
        "qip_mesh::bigquery — same requirement string, same variable, \
         distinguished from Cloud Storage by path",
    ),
    (
        "europe-west2-aiplatform.googleapis.com",
        "qip_training::vertex documents {region}-aiplatform.googleapis.com; one \
         region, deliberately not a wildcard",
    ),
    (
        "quantum.cloud.ibm.com",
        "the HostedConfig in crates/libs/qip-quantum/tests/hosted.rs",
    ),
    (
        "api.quantum.ibm.com",
        "the HostedConfig in crates/libs/qip-quantum/tests/quantum.rs and in \
         crates/services/qip-optimization-engine/tests/optimization.rs",
    ),
    (
        "api.frankfurter.dev",
        "the shipped manifest of frankfurter-ecb-reference-rates, in \
         crates/services/qip-market-ingestion/src/connectors/manifests/, and \
         FrankfurterRatesConnector::UPSTREAM_HOST, which connector_feed.rs's \
         bridge opens by name; licensing class `public`, evaluated in \
         qip-data-finder/src/admission.rs before the source can open",
    ),
    (
        "router.huggingface.co",
        "HuggingFaceModel::UPSTREAM_HOST in \
         crates/services/qip-language-providers/src/huggingface.rs, the \
         hosted language-model adapter ADR 0037 decides on; constructed by the \
         deep brain alone, reached on POST /v1/chat/completions and nothing \
         else, and dark until an environment sets the variables and mounts the \
         secret, which none does",
    ),
];

/// The hosted language-model listener (ADR 0037). Restated rather than read
/// from the adapter, for the same reason as `ALLOWED_UPSTREAMS`; the test that
/// holds the adapter's own constant, the bootstrap and the root variable to
/// one value is
/// `the_hugging_face_host_is_one_value_in_the_adapter_the_bootstrap_and_the_allowlist`.
const HUGGING_FACE_LISTENER: &str = "huggingface";
const HUGGING_FACE_HOST: &str = "router.huggingface.co";
const HUGGING_FACE_CLUSTER: &str = "router_huggingface_co";
const HUGGING_FACE_ADAPTER: &str =
    "backend/crates/services/qip-language-providers/src/huggingface.rs";

/// The shipped manifest the market-data listener is derived from.
///
/// Read rather than restated: a route checked against a literal this test
/// carried itself would agree with a connector that had been repointed.
const FRANKFURTER_MANIFEST: &str = "backend/crates/services/qip-market-ingestion/src/\
                                    connectors/manifests/frankfurter-ecb-reference-rates.json";
const FRANKFURTER_TRANSPORT: &str =
    "backend/crates/services/qip-market-ingestion/src/connector/transport.rs";
const FRANKFURTER_LICENSING: &str = "backend/crates/services/qip-data-finder/src/admission.rs";
const FRANKFURTER_LISTENER: &str = "frankfurter";
/// Restated rather than read from the connector, for the same reason as
/// `ALLOWED_UPSTREAMS`: this file's checks are the reviewer's copy. The test
/// that holds the connector's own constant, the manifest, the bootstrap and
/// the root variable to one value is
/// `the_frankfurter_host_is_one_value_in_the_manifest_the_bootstrap_and_the_allowlist`.
const FRANKFURTER_HOST: &str = "api.frankfurter.dev";
const FRANKFURTER_CLUSTER: &str = "api_frankfurter_dev";

/// Whether a configuration sets a setting to a value.
///
/// Compares with whitespace collapsed, so a `terraform fmt` that realigns the
/// equals signs does not break a check reading this. Matches
/// `infrastructure.rs`'s own `sets` exactly; each test binary in this suite
/// reads Terraform as text independently, and duplicating the four-line
/// helper is cheaper than a shared dependency between two acceptance suites
/// that otherwise have nothing to say to each other.
fn sets(content: &str, setting: &str, value: &str) -> bool {
    content.lines().any(|line| {
        let collapsed: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
        collapsed == format!("{setting} = {value}")
    })
}

/// A configuration with its comments removed.
///
/// A comment naming a host is not a route to it, and a check that cannot tell
/// the difference makes it impossible to write down why a host was refused.
fn without_comments(content: &str) -> String {
    content
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Every place a key appears in mapping position, as the text following it.
///
/// Two forms are matched because the bootstrap uses both: the block form
/// `key: value`, and the flow form `socket_address: { address: X, port_value:
/// N }` that every address, port and certificate matcher is written in. The
/// key is matched with its delimiter: what precedes it must be a mapping or
/// list boundary, so `address` does not match inside `socket_address` and
/// `port` does not match inside `targetPort`; what follows the value ends it.
fn occurrences_of(text: &str, key: &str) -> Vec<String> {
    let needle = format!("{key}:");
    let mut found = Vec::new();
    for line in without_comments(text).lines() {
        for (index, _) in line.match_indices(needle.as_str()) {
            let boundary = line[..index]
                .chars()
                .next_back()
                .is_none_or(|previous| matches!(previous, ' ' | '{' | ','));
            if !boundary {
                continue;
            }
            let tail = &line[index + needle.len()..];
            let value = tail.split([',', '}']).next().unwrap_or(tail);
            found.push(value.trim().trim_matches('"').trim().to_string());
        }
    }
    found
}

/// The values of every `key:` in a block of configuration, comments excluded.
fn values_of(text: &str, key: &str) -> Vec<String> {
    occurrences_of(text, key)
        .into_iter()
        .filter(|value| !value.is_empty())
        .collect()
}

/// How many times a key appears, whatever it carries.
fn key_count(text: &str, key: &str) -> usize {
    occurrences_of(text, key).len()
}

/// Text between a `# BEGIN <name>` and a `# END <name>` marker line, markers
/// included, and nothing else.
fn marked_section(body: &str, name: &str) -> String {
    let begin = format!("# BEGIN {name}");
    let end = format!("# END {name}");
    let mut inside = false;
    let mut out = Vec::new();
    for line in body.lines() {
        if line.trim() == begin {
            inside = true;
        }
        if inside {
            out.push(line);
        }
        if line.trim() == end {
            inside = false;
        }
    }
    out.join("\n")
}

/// The committed bootstrap with its two collector sections removed: the vendor
/// bootstrap every check below was written against (decision 33.468). The
/// collector's listener and cluster carry a token for a host this file cannot
/// spell, and have their own tests, `the_collector_*`.
fn bootstrap() -> String {
    let full = read(BOOTSTRAP);
    let mut body = full.clone();
    for name in ["collector-listener", "collector-cluster"] {
        let section = marked_section(&full, name);
        assert!(!section.is_empty(), "the bootstrap has no {name} section");
        body = body.replace(&section, "");
    }
    assert!(
        body.lines().count() > 100,
        "only {} lines of bootstrap were read; the file has been reshaped and \
         every check in this file is now looking at nothing",
        body.lines().count()
    );
    assert!(
        body.contains("\nstatic_resources:\n"),
        "{BOOTSTRAP} is not an Envoy bootstrap any more"
    );
    body
}

/// One block of the bootstrap, bounded by the block that follows it.
///
/// Bounded rather than open-ended, and the difference is not cosmetic: a check
/// reading "the listeners" that ran on past `clusters:` would read the six
/// upstream port 443s as listener ports. Both ends must be found, so a
/// reshaped bootstrap fails here rather than quietly widening what a caller is
/// looking at.
fn section(bootstrap: &str, opening: &str, closing: Option<&str>) -> String {
    let body = bootstrap.split(opening).nth(1).unwrap_or_else(|| {
        panic!(
            "the bootstrap has no `{}` block, so every check reading it is \
             reading nothing at all",
            opening.trim()
        )
    });
    match closing {
        None => body.to_string(),
        Some(end) => {
            let (block, _) = body.split_once(end).unwrap_or_else(|| {
                panic!(
                    "the `{}` block is not followed by `{}`; the bootstrap has \
                     been reshaped and this block now runs into the next",
                    opening.trim(),
                    end.trim()
                )
            });
            block.to_string()
        }
    }
}

fn admin_block(bootstrap: &str) -> String {
    section(bootstrap, "\nadmin:\n", Some("\nstatic_resources:"))
}

fn listeners_block(bootstrap: &str) -> String {
    section(bootstrap, "\n  listeners:\n", Some("\n  clusters:"))
}

fn clusters_block(bootstrap: &str) -> String {
    section(bootstrap, "\n  clusters:\n", None)
}

/// The top-level entries of a `listeners:` or `clusters:` block, as name and
/// body.
///
/// Split on the four-space `- name:` that a top-level entry is indented with,
/// which is the only place that indent occurs: a network filter's `name:` sits
/// at twelve and a transport socket's at eight.
fn entries_of(block: &str) -> Vec<(String, String)> {
    let padded = format!("\n{block}");
    padded
        .split("\n    - name: ")
        .skip(1)
        .map(|entry| {
            let (name, body) = entry.split_once('\n').unwrap_or((entry, ""));
            (name.trim().to_string(), body.to_string())
        })
        .collect()
}

/// The listeners as name and bound port, asserting one bind each.
fn listener_ports() -> Vec<(String, String)> {
    let bootstrap = bootstrap();
    let listeners = entries_of(&listeners_block(&bootstrap));
    assert_eq!(
        listeners.len(),
        7,
        "{:?} listeners were read; there are six destination listeners and \
         the health listener, and a listener this check cannot see is a port \
         nothing below constrains",
        listeners.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );
    listeners
        .into_iter()
        .map(|(name, body)| {
            let ports = values_of(&body, "port_value");
            assert_eq!(
                ports.len(),
                1,
                "the listener {name} binds {ports:?}; one listener, one port is \
                 what makes the port a destination selector"
            );
            (name, ports[0].clone())
        })
        .collect()
}

/// The `vendor/envoy` line of the vendored-images list, as source and digest.
///
/// Selects by destination rather than by position: a second entry
/// (`vendor/openobserve`, mirrored so its reviewed bytes exist in the
/// registry but not yet deployed — see the file's own comment on the two
/// decisions still outstanding before it can be) means "exactly one line"
/// stopped being a fact about this file the moment it was reviewed, but
/// "the envoy line is still the distroless proxy image" has to remain true
/// regardless of how many other images this platform goes on to adopt.
fn vendored_envoy() -> (String, String) {
    let list = read(VENDORED);
    let entries: Vec<&str> = list
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert!(
        !entries.is_empty(),
        "{VENDORED} carries no entries; the egress proxy has to be vendored from somewhere"
    );
    let envoy_lines: Vec<&&str> = entries
        .iter()
        .filter(|line| line.split_whitespace().nth(1) == Some("vendor/envoy"))
        .collect();
    assert_eq!(
        envoy_lines.len(),
        1,
        "{VENDORED} carries {entries:?}; expected exactly one vendor/envoy line"
    );
    let fields: Vec<&str> = envoy_lines[0].split_whitespace().collect();
    assert_eq!(
        fields.len(),
        3,
        "{VENDORED} line is not `<source@digest> <dest> <tag>`: {entries:?}"
    );
    let (repository, digest) = fields[0]
        .split_once("@sha256:")
        .unwrap_or_else(|| panic!("{} is not pinned by digest", fields[0]));
    (repository.to_string(), digest.to_string())
}

/// The vendored OpenObserve line is well-formed and pinned by digest, and the
/// two decisions the vendoring comment once named as still needing a human —
/// a new top-level workload category, and how storage is authenticated
/// without a static key — are visibly made rather than defaulted past:
/// `modules/cloudrun` carries the `image_source = "vendored"` branch ADR 0028
/// decision 3 describes, and `catalogue.tf` wires it up on ephemeral,
/// ZO_S3_*-free storage per decision 4, gated on
/// `vendored_openobserve_image_digest` naming a digest.
///
/// This test used to assert the opposite of its second half — that nothing
/// in `infrastructure/terraform/**` referenced `vendor/openobserve` at all —
/// as a deliberate tripwire for the day OpenObserve stopped being merely
/// mirrored. That day is this commit, and the honest update named by the old
/// test's own comment is this one: assert the wiring is real and correct
/// instead of asserting its absence.
#[test]
fn the_vendored_openobserve_image_is_pinned_and_every_environment_that_names_it_names_the_reviewed_digest()
 {
    let list = read(VENDORED);
    let entries: Vec<&str> = list
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let openobserve_lines: Vec<&&str> = entries
        .iter()
        .filter(|line| line.split_whitespace().nth(1) == Some("vendor/openobserve"))
        .collect();
    assert_eq!(
        openobserve_lines.len(),
        1,
        "{VENDORED} carries {entries:?}; expected exactly one vendor/openobserve line"
    );
    let fields: Vec<&str> = openobserve_lines[0].split_whitespace().collect();
    assert_eq!(
        fields.len(),
        3,
        "{VENDORED} line is not `<source@digest> <dest> <tag>`: {entries:?}"
    );
    fields[0]
        .split_once("@sha256:")
        .unwrap_or_else(|| panic!("{} is not pinned by digest", fields[0]));

    // The image, the posture and the storage are the manifest's since ADR
    // 0036: gitops.rs's OpenObserve test asserts the mirrored image at this
    // reviewed digest, ADR 0033's authenticated ingress with no anonymous
    // principal in any manifest, and ephemeral storage, on every
    // environment's RunService. The posture itself is decided by
    // `module "openobserve_access"`, a separate block the split below does
    // not reach, and `infrastructure.rs` holds that call. What Terraform
    // still holds is the identity and its grants, gated on the same root
    // variable that gates the deployment, and the ADR 0031 root login as
    // `secret_env` — the grant for which the module keys on that input.
    let catalogue = without_comments(&read(CATALOGUE));
    let openobserve_block = catalogue
        .split("module \"openobserve\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect(
            "catalogue.tf declares module \"openobserve\" with a closing brace on its own line",
        );
    assert!(
        openobserve_block
            .lines()
            .any(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")
                == "count = var.vendored_openobserve_image_digest != null ? 1 : 0"),
        "OpenObserve's identity is no longer gated on the root's digest variable, so an \
         environment that deploys nothing carries a principal for it"
    );
    assert!(
        openobserve_block.contains("ZO_ROOT_USER_EMAIL")
            && openobserve_block.contains("ZO_ROOT_USER_PASSWORD")
            && !openobserve_block.contains("image_source")
            && !openobserve_block.contains("ingress_posture"),
        "OpenObserve's catalogue block no longer names the ADR 0031 root login as secret_env, \
         or names an image or posture again: {openobserve_block}"
    );

    // The root's digest variable stays closed by default: setting it is what
    // creates the service, and no environment forces it.
    let root_variables = without_comments(&read(ROOT_VARIABLES));
    assert!(
        root_variables.contains("variable \"vendored_openobserve_image_digest\"")
            && sets(&root_variables, "default", "null"),
        "the root no longer declares vendored_openobserve_image_digest with a null default"
    );
    // An environment may pin one, and if it does it must be the digest this
    // repository reviewed. This used to assert that no environment pinned
    // anything at all, which was true until dev did, and was a tripwire for
    // exactly this moment rather than a rule. The rule it becomes is the
    // stronger half: `vendored-images.txt` is the review surface — its git
    // history is the answer to "which foreign code runs here" — so a digest
    // in a tfvars that appears nowhere in that file is bytes nobody read,
    // and Binary Authorization would refuse them at apply having already
    // let them through review.
    let vendored = read(VENDORED);
    let reviewed: Vec<String> = vendored
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter(|line| line.split_whitespace().nth(1) == Some("vendor/openobserve"))
        .filter_map(|line| line.split_whitespace().next())
        .filter_map(|source| source.split_once("@").map(|(_, digest)| digest.to_string()))
        .collect();

    for environment in ["dev", "test", "stage", "prod"] {
        let tfvars = read(&format!(
            "infrastructure/environments/{environment}/terraform.tfvars"
        ));
        let Some(pinned) = tfvars
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("vendored_openobserve_image_digest"))
        else {
            continue;
        };
        // The premise, asserted before the property: a review surface with no
        // OpenObserve line would make every pin below unreviewable, and an
        // empty `reviewed` would otherwise fail each one with a message about
        // the wrong file.
        assert!(
            !reviewed.is_empty(),
            "{VENDORED} carries no active vendor/openobserve line, so {environment}'s pinned \
             digest cannot be checked against anything: {pinned}"
        );
        assert!(
            reviewed
                .iter()
                .any(|digest| pinned.contains(digest.as_str())),
            "{environment} pins an OpenObserve digest that {VENDORED} has not reviewed. The \
             reviewed digests are {reviewed:?} and the pin is: {pinned}"
        );
    }
}

// ---------------------------------------------------------------------------
// The bootstrap
// ---------------------------------------------------------------------------

#[test]
fn the_egress_proxy_dials_only_the_vendor_hosts_the_adapters_named() {
    // The exfiltration question. A forward proxy that will connect anywhere is
    // a route out of a process holding trading credentials, and the thing that
    // makes this one not that is the set of clusters declared in its bootstrap.
    let bootstrap = bootstrap();

    // Premise. Every address in this file is written inside a flow mapping;
    // eight binds and seven upstreams is fifteen, and fewer than fourteen
    // means the socket addresses have moved and this check is looking at
    // nothing.
    let addresses = values_of(&bootstrap, "address");
    assert!(
        addresses.len() >= 14,
        "only {addresses:?} were read out of the bootstrap; the socket_address \
         blocks have been reshaped and this check is filtering an empty list"
    );

    // `socket_address` carries both the listener binds and the upstream dials.
    // The binds are loopback and nothing else — an interface bind is asserted
    // against below — so everything that is not loopback is somewhere this
    // proxy will connect out to.
    let (bound, dialled): (Vec<String>, Vec<String>) = addresses
        .into_iter()
        .partition(|address| address == LOOPBACK || address == WILDCARD);

    assert!(
        bound.len() >= 6,
        "only {bound:?} bind addresses were found beside {dialled:?}; the rule \
         that tells a bind from a dial has stopped telling them apart"
    );
    assert_eq!(
        dialled.len(),
        ALLOWED_UPSTREAMS.len(),
        "the bootstrap dials {dialled:?}; the allowlist this test carries is \
         {:?}. A destination added in one place and not the other is a \
         destination nobody reviewed.",
        ALLOWED_UPSTREAMS.map(|(host, _)| host)
    );

    for upstream in &dialled {
        assert!(
            ALLOWED_UPSTREAMS.iter().any(|(host, _)| host == upstream),
            "the proxy dials {upstream}, which no adapter in this workspace \
             names. An allowlist entry that was guessed is an allowlist entry \
             that is wrong, and this one is a route to the internet."
        );
        assert!(
            !upstream.contains('*'),
            "{upstream} carries a wildcard; the destination list stops being a \
             list the moment one entry matches a family of hosts"
        );
    }
    for (host, provenance) in ALLOWED_UPSTREAMS {
        assert!(
            dialled.iter().any(|upstream| upstream == host),
            "{host} is on this test's allowlist ({provenance}) and the \
             bootstrap does not dial it. Either the adapter stopped needing it \
             — in which case delete both — or the destination was dropped and \
             that adapter now fails with a 404 from a proxy nobody suspects."
        );
    }

    // And the root declares the same set, which the module's plan-time gate
    // compares against the file. Three copies, each a reviewer sees.
    let declared: Vec<String> = read(ROOT_VARIABLES)
        .split("variable \"egress_allowed_upstreams\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("the root declares egress_allowed_upstreams")
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect();
    let mut declared_sorted = declared.clone();
    declared_sorted.sort();
    let mut allowed_sorted: Vec<String> = ALLOWED_UPSTREAMS
        .iter()
        .map(|(host, _)| (*host).to_string())
        .collect();
    allowed_sorted.sort();
    assert_eq!(
        declared_sorted, allowed_sorted,
        "the root's egress_allowed_upstreams default and this allowlist disagree"
    );
    let module = without_comments(&read(PROXY_MODULE));
    assert!(
        module.contains("toset(local.dialled) == toset(concat(var.allowed_upstreams, var.collector_host == null ? [] : [var.collector_host]))"),
        "the proxy module no longer refuses a bootstrap that dials a host the deployment did not declare"
    );
}

#[test]
fn the_market_data_listener_reaches_one_vendor_on_one_path_and_widening_it_fails_here() {
    // The first market-data egress path this platform has had, and the first
    // destination in this bootstrap that is neither Google nor IBM. The risk
    // it carries is not that it is wrong today; it is that "we already have a
    // vendor listener" is the sentence that precedes a second route on it, a
    // catch-all prefix, or a SAN matcher widened to a suffix. Each of those is
    // a separate assertion below, and each is a route to the internet out of a
    // process that holds trading state.
    //
    // Everything is derived from the shipped manifest rather than restated, so
    // a connector repointed at another path or another host fails here instead
    // of being agreed with.
    let manifest: serde_json::Value = serde_json::from_str(&read(FRANKFURTER_MANIFEST))
        .expect("the frankfurter manifest is JSON");
    let manifest_host = manifest["provider"]
        .as_str()
        .expect("the manifest names its provider");
    let manifest_path = manifest["endpoint"]["path"]
        .as_str()
        .expect("the manifest names the path it requests");

    // Premise, twice over. A manifest whose path were "/" or empty would make
    // the prefix comparison below vacuous — it would admit the catch-all this
    // test exists to refuse — and a manifest that stopped naming the host
    // would leave the allowlist entry with no provenance.
    assert!(
        manifest_path.starts_with('/') && manifest_path.len() > 1,
        "the manifest requests {manifest_path:?}; a path that is empty or a \
         bare `/` cannot distinguish a narrow route from a catch-all, and \
         every check below would pass on a proxy that forwards everything"
    );
    assert!(
        manifest_host.contains(FRANKFURTER_HOST),
        "the manifest's provider no longer names {FRANKFURTER_HOST}; the \
         allowlist entry for that host has lost the source it was derived from"
    );

    let bootstrap = bootstrap();
    let listeners = entries_of(&listeners_block(&bootstrap));
    let (_, listener) = listeners
        .iter()
        .find(|(name, _)| name == FRANKFURTER_LISTENER)
        .unwrap_or_else(|| {
            panic!(
                "no `{FRANKFURTER_LISTENER}` listener in the bootstrap, but \
                 {FRANKFURTER_HOST} is on the allowlist. An upstream declared \
                 with no listener in front of it is a host the proxy may dial \
                 and no reviewed route reaches — the widening without the use."
            )
        });

    // Loopback, and one port. The port is the whole destination selector here:
    // there is no host header a caller controls, so a wider bind is a route
    // anything on the network can take to a rewritten authority.
    assert_eq!(
        values_of(listener, "address"),
        vec![LOOPBACK.to_string()],
        "the {FRANKFURTER_LISTENER} listener does not bind {LOOPBACK} alone"
    );
    let ports = values_of(listener, "port_value");
    assert_eq!(
        ports.len(),
        1,
        "the {FRANKFURTER_LISTENER} listener binds {ports:?}; one listener, \
         one port is what makes the port a destination selector"
    );

    // One route. Not "every route points at Frankfurter" — one. A second route
    // on this listener is a second thing reachable through an address whose
    // whole review was "it is the rates feed".
    let routed = values_of(listener, "cluster");
    assert_eq!(
        routed,
        vec![FRANKFURTER_CLUSTER.to_string()],
        "the {FRANKFURTER_LISTENER} listener routes to {routed:?}. One vendor, \
         one cluster: this listener was reviewed as a path to the ECB's \
         reference rates and to nothing else."
    );
    assert_eq!(
        values_of(listener, "host_rewrite_literal"),
        vec![FRANKFURTER_HOST.to_string()],
        "the {FRANKFURTER_LISTENER} listener rewrites the authority to \
         something other than {FRANKFURTER_HOST}"
    );

    // One prefix, and it is the one the connector actually builds. This is the
    // assertion that refuses `prefix: "/"`: a catch-all makes the listener a
    // forward proxy to whatever the rewritten authority serves, which for a
    // vendor with more than one product is a different API entirely.
    assert_eq!(
        values_of(listener, "prefix"),
        vec![manifest_path.to_string()],
        "the {FRANKFURTER_LISTENER} listener's routes do not match exactly \
         {manifest_path:?}, the one path the shipped manifest requests. A \
         prefix wider than the manifest is a route nothing in this workspace \
         asks for."
    );
    assert!(
        !without_comments(listener).contains("regex"),
        "the {FRANKFURTER_LISTENER} listener matches with a regex; a route \
         whose extent a reviewer has to simulate is not a reviewed route"
    );

    // GET and only GET. Asserting the method at the proxy is what makes "this
    // path cannot carry an order" a property of the boundary rather than of
    // the vendor's product range: an order is a POST, and a POST to this port
    // gets a 404 before a socket is opened upstream.
    assert_eq!(
        values_of(listener, "exact"),
        vec!["GET".to_string()],
        "the {FRANKFURTER_LISTENER} listener no longer restricts the method to \
         GET. The connector transport issues Method::Get and only that; a \
         listener that forwards a POST forwards something this platform does \
         not send."
    );
    let transport = read(FRANKFURTER_TRANSPORT);
    assert!(
        transport.contains("Method::Get"),
        "{FRANKFURTER_TRANSPORT} no longer issues Method::Get, so the route's \
         method matcher above now describes a request nobody makes"
    );
    for method in [
        "Method::Post",
        "Method::Put",
        "Method::Delete",
        "Method::Patch",
    ] {
        assert!(
            !transport.contains(method),
            "{FRANKFURTER_TRANSPORT} issues {method}; the connector transport \
             has gained a write path, and a write path to a market-data vendor \
             is a decision nobody recorded"
        );
    }

    // The converse. Without this, a route added to the `gcp` listener naming
    // this cluster passes every check above, because every check above reads
    // only this listener.
    for (name, body) in &listeners {
        if name == FRANKFURTER_LISTENER {
            continue;
        }
        assert!(
            !values_of(body, "cluster").contains(&FRANKFURTER_CLUSTER.to_string()),
            "the {name} listener routes to {FRANKFURTER_CLUSTER}. The vendor is \
             reachable from one reviewed port, or it is reachable from anywhere \
             a route was added without one."
        );
        assert!(
            !values_of(body, "host_rewrite_literal").contains(&FRANKFURTER_HOST.to_string()),
            "the {name} listener rewrites the authority to {FRANKFURTER_HOST}"
        );
    }

    // The cluster: one host, one certificate name, matched exactly. A matcher
    // widened from `exact` to `suffix` accepts any certificate under the
    // domain, which on a proxy that terminates TLS means a DNS answer is
    // enough to redirect the request.
    let clusters = entries_of(&clusters_block(&bootstrap));
    let (_, cluster) = clusters
        .iter()
        .find(|(name, _)| name == FRANKFURTER_CLUSTER)
        .unwrap_or_else(|| panic!("no `{FRANKFURTER_CLUSTER}` cluster is declared"));
    assert_eq!(
        values_of(cluster, "address"),
        vec![FRANKFURTER_HOST.to_string()],
        "{FRANKFURTER_CLUSTER} dials somewhere other than {FRANKFURTER_HOST}"
    );
    assert_eq!(
        values_of(cluster, "sni"),
        vec![FRANKFURTER_HOST.to_string()],
        "{FRANKFURTER_CLUSTER}'s SNI is not {FRANKFURTER_HOST}"
    );
    assert_eq!(
        values_of(cluster, "exact"),
        vec![FRANKFURTER_HOST.to_string()],
        "{FRANKFURTER_CLUSTER} does not match the certificate name exactly"
    );
    for loose in ["suffix", "contains", "safe_regex", "ignore_case"] {
        assert_eq!(
            key_count(cluster, loose),
            0,
            "{FRANKFURTER_CLUSTER}'s certificate matcher carries `{loose}`. A \
             name matched loosely is every host that can obtain a certificate \
             under it, and this connection carries a request the platform acts \
             on."
        );
    }
    assert_eq!(
        values_of(cluster, "filename"),
        vec![CA_BUNDLE.to_string()],
        "{FRANKFURTER_CLUSTER} verifies against a trust store other than {CA_BUNDLE}"
    );

    // The manifest's own two claims first, then the cross-file drift check.
    // The order is deliberate: these two are self-contained, and putting the
    // check that reads another crate's source ahead of them would mean a
    // catalogue that had not been written yet masked a manifest that had
    // silently changed class.
    assert_eq!(
        manifest["licensing"].as_str(),
        Some("public"),
        "the manifest's licensing class is no longer `public`; the argument \
         for admitting this host ahead of every other candidate was that \
         `public` is the one posture already evaluated"
    );
    assert_eq!(
        manifest["auth"]["scheme"].as_str(),
        Some("none"),
        "the frankfurter connector now authenticates. This proxy terminates \
         TLS and its clients speak plaintext to it, so a credential on this \
         path is a credential in the sidecar's clear text — a different review \
         from the one this listener had."
    );

    // Licensing was evaluated before the source became reachable, which is the
    // ordering .claude/rules/domains/data-and-streaming.md requires. This is a
    // drift check on the catalogue's text, not a proof that admit() runs —
    // that proof lives in the data finder's own tests and in each root's.
    // What it catches is a listener landing here for a source the catalogue
    // never grew an entry for.
    let licensing = read(FRANKFURTER_LICENSING);
    let source_id = manifest["source_id"]
        .as_str()
        .expect("the manifest has a source_id");
    assert!(
        licensing.contains(source_id),
        "{FRANKFURTER_LICENSING} carries no entry for {source_id}, so the \
         bootstrap reaches a vendor whose terms nobody wrote down. \
         admission::admit refuses an uncatalogued source, so this listener \
         would be a route both roots are denied — the widening without the \
         use, again."
    );
}

#[test]
fn the_frankfurter_host_is_one_value_in_the_manifest_the_bootstrap_and_the_allowlist() {
    // ADR 0034 requires a vendor host to move in the manifest, the Envoy
    // cluster and the Terraform allowlist in one commit. On 2026-09-04 the
    // vendor moved from `api.frankfurter.app` to `api.frankfurter.dev`, the
    // old host began answering 301, and the transport — which never follows
    // a redirect — refused the source. The three files then had to change
    // together, and nothing named which of them disagreed with which: the
    // earlier test above checks each against a literal of its own, so a host
    // changed in two places and not the third failed with "does not dial",
    // which is true and unhelpful. This test takes the connector's own
    // constant as the one value and reports every place that differs from
    // it, by name.
    use qip_market_ingestion::connectors::FrankfurterRatesConnector;
    let host = FrankfurterRatesConnector::UPSTREAM_HOST;

    // Premise: the constant is a bare hostname. A URL or a path here would
    // never equal an Envoy `address:` and every mismatch below would fire
    // for the wrong reason.
    assert!(
        host.contains('.') && !host.contains('/') && !host.contains(':'),
        "UPSTREAM_HOST is {host:?}, which is not a bare hostname"
    );

    // The manifest, in the parentheses the provider convention uses. Matched
    // delimited: the host is a substring of longer names.
    let manifest: serde_json::Value = serde_json::from_str(&read(FRANKFURTER_MANIFEST))
        .expect("the frankfurter manifest is JSON");
    let provider = manifest["provider"]
        .as_str()
        .expect("the manifest names its provider");
    let manifest_host = provider
        .split('(')
        .nth(1)
        .and_then(|rest| rest.split(')').next())
        .expect("the manifest's provider names its host in parentheses");

    // The bootstrap: the cluster that dials the host, its SNI, its
    // certificate name, and the route's rewritten authority. Four places
    // because Envoy reads four; a cluster dialling the new host with the old
    // SNI is a TLS handshake the vendor refuses.
    let bootstrap = bootstrap();
    let clusters = entries_of(&clusters_block(&bootstrap));
    let (_, cluster) = clusters
        .iter()
        .find(|(name, _)| name == FRANKFURTER_CLUSTER)
        .unwrap_or_else(|| panic!("no `{FRANKFURTER_CLUSTER}` cluster is declared"));
    let listeners = entries_of(&listeners_block(&bootstrap));
    let (_, listener) = listeners
        .iter()
        .find(|(name, _)| name == FRANKFURTER_LISTENER)
        .unwrap_or_else(|| panic!("no `{FRANKFURTER_LISTENER}` listener is declared"));

    // The root variable's default: the entry that names frankfurter, and
    // exactly one of them, because two entries would be the old and the new
    // host both allowed.
    let declared: Vec<String> = read(ROOT_VARIABLES)
        .split("variable \"egress_allowed_upstreams\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("the root declares egress_allowed_upstreams")
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .filter(|entry| entry.contains("frankfurter"))
        .map(str::to_string)
        .collect();
    assert_eq!(
        declared.len(),
        1,
        "{ROOT_VARIABLES} allows {declared:?}; exactly one frankfurter host is \
         the vendor, and two is the old one still reachable"
    );

    let claims: [(&str, Vec<String>); 6] = [
        ("the manifest's provider", vec![manifest_host.to_string()]),
        ("the Envoy cluster's address", values_of(cluster, "address")),
        ("the Envoy cluster's SNI", values_of(cluster, "sni")),
        (
            "the Envoy cluster's certificate name",
            values_of(cluster, "exact"),
        ),
        (
            "the frankfurter listener's rewritten authority",
            values_of(listener, "host_rewrite_literal"),
        ),
        ("the Terraform allowlist entry", declared),
    ];
    let disagreeing: Vec<String> = claims
        .iter()
        .filter(|(_, found)| found.as_slice() != [host.to_string()])
        .map(|(place, found)| format!("{place} says {found:?}"))
        .collect();
    assert!(
        disagreeing.is_empty(),
        "FrankfurterRatesConnector::UPSTREAM_HOST is {host:?} and {} disagree(s): {}. ADR 0034: \
         the manifest, the bootstrap and the allowlist move in one commit, and a host \
         changed in one of them is a 301 — or a certificate the proxy refuses — in the \
         others",
        disagreeing.len(),
        disagreeing.join("; ")
    );
}

#[test]
fn the_hugging_face_host_is_one_value_in_the_adapter_the_bootstrap_and_the_allowlist() {
    // ADR 0037 adds the first model vendor to this bootstrap and ADR 0034
    // requires the adapter's constant, the Envoy cluster and the Terraform
    // allowlist to move in one commit. The failure this prevents is the
    // Frankfurter one, one vendor later: a host changed in two places and not
    // the third, failing as "does not dial" with nothing naming which of the
    // three disagreed. The adapter's constant is the one value; every place
    // that differs is reported by name. And because this is the first
    // listener whose requests carry a credential, the route is held to one
    // exact path and one method: a second route on this port is a second
    // thing the bearer token is sent to.
    use qip_language_providers::huggingface::{CHAT_COMPLETIONS_PATH, HuggingFaceModel};
    let host = HuggingFaceModel::UPSTREAM_HOST;

    // Premise: the constant is a bare hostname. A URL or a path here would
    // never equal an Envoy `address:` and every mismatch below would fire
    // for the wrong reason. And the adapter really does build the path this
    // listener admits, or the route describes a request nobody makes.
    assert!(
        host.contains('.') && !host.contains('/') && !host.contains(':'),
        "UPSTREAM_HOST is {host:?}, which is not a bare hostname"
    );
    assert_eq!(
        host, HUGGING_FACE_HOST,
        "this file's copy of the host has drifted"
    );
    assert!(
        CHAT_COMPLETIONS_PATH.starts_with('/') && CHAT_COMPLETIONS_PATH.len() > 1,
        "CHAT_COMPLETIONS_PATH is {CHAT_COMPLETIONS_PATH:?}; a bare `/` cannot \
         distinguish a narrow route from a catch-all"
    );
    let adapter = read(HUGGING_FACE_ADAPTER);
    assert!(
        adapter.contains("Method::Post"),
        "{HUGGING_FACE_ADAPTER} no longer issues Method::Post, so the route's method \
         matcher describes a request nobody makes"
    );
    for method in [
        "Method::Get",
        "Method::Put",
        "Method::Delete",
        "Method::Head",
    ] {
        assert!(
            !adapter.contains(method),
            "{HUGGING_FACE_ADAPTER} issues {method}; the adapter has gained a request the \
             listener was not reviewed to carry"
        );
    }

    let bootstrap = bootstrap();
    let clusters = entries_of(&clusters_block(&bootstrap));
    let (_, cluster) = clusters
        .iter()
        .find(|(name, _)| name == HUGGING_FACE_CLUSTER)
        .unwrap_or_else(|| panic!("no `{HUGGING_FACE_CLUSTER}` cluster is declared"));
    let listeners = entries_of(&listeners_block(&bootstrap));
    let (_, listener) = listeners
        .iter()
        .find(|(name, _)| name == HUGGING_FACE_LISTENER)
        .unwrap_or_else(|| {
            panic!(
                "no `{HUGGING_FACE_LISTENER}` listener in the bootstrap, but {host} is on \
                 the allowlist. An upstream declared with no listener in front of it is a \
                 host the proxy may dial and no reviewed route reaches."
            )
        });

    // The root variable's default: exactly one entry names the vendor.
    let declared: Vec<String> = read(ROOT_VARIABLES)
        .split("variable \"egress_allowed_upstreams\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("the root declares egress_allowed_upstreams")
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .filter(|entry| entry.contains("huggingface"))
        .map(str::to_string)
        .collect();
    assert_eq!(
        declared.len(),
        1,
        "{ROOT_VARIABLES} allows {declared:?}; exactly one Hugging Face host is the vendor"
    );

    let claims: [(&str, Vec<String>); 5] = [
        ("the Envoy cluster's address", values_of(cluster, "address")),
        ("the Envoy cluster's SNI", values_of(cluster, "sni")),
        (
            "the Envoy cluster's certificate name",
            values_of(cluster, "exact"),
        ),
        (
            "the huggingface listener's rewritten authority",
            values_of(listener, "host_rewrite_literal"),
        ),
        ("the Terraform allowlist entry", declared),
    ];
    let disagreeing: Vec<String> = claims
        .iter()
        .filter(|(_, found)| found.as_slice() != [host.to_string()])
        .map(|(place, found)| format!("{place} says {found:?}"))
        .collect();
    assert!(
        disagreeing.is_empty(),
        "HuggingFaceModel::UPSTREAM_HOST is {host:?} and {} disagree(s): {}. ADR 0034: the \
         adapter, the bootstrap and the allowlist move in one commit",
        disagreeing.len(),
        disagreeing.join("; ")
    );

    // The listener: loopback, one port, one cluster, one exact path, POST
    // and only POST. `path` rather than `prefix`, because a prefix admits
    // everything under it and the router serves more than one thing under
    // `/v1/`.
    assert_eq!(
        values_of(listener, "address"),
        vec![LOOPBACK.to_string()],
        "the {HUGGING_FACE_LISTENER} listener does not bind {LOOPBACK} alone"
    );
    assert_eq!(values_of(listener, "port_value").len(), 1);
    assert_eq!(
        values_of(listener, "cluster"),
        vec![HUGGING_FACE_CLUSTER.to_string()],
        "the {HUGGING_FACE_LISTENER} listener routes to more than one cluster, or to another"
    );
    assert_eq!(
        values_of(listener, "path"),
        vec![CHAT_COMPLETIONS_PATH.to_string()],
        "the {HUGGING_FACE_LISTENER} listener's routes do not match exactly the one path \
         the adapter builds"
    );
    assert_eq!(
        key_count(listener, "prefix"),
        0,
        "the {HUGGING_FACE_LISTENER} listener matches a prefix; the rest of the router's \
         surface under it is then reachable through a port reviewed for one call"
    );
    assert!(
        !without_comments(listener).contains("regex"),
        "the {HUGGING_FACE_LISTENER} listener matches with a regex"
    );
    assert_eq!(
        values_of(listener, "exact"),
        vec!["POST".to_string()],
        "the {HUGGING_FACE_LISTENER} listener no longer restricts the method to POST alone"
    );
    // The converse: no other listener reaches the vendor.
    for (name, body) in &listeners {
        if name == HUGGING_FACE_LISTENER {
            continue;
        }
        assert!(
            !values_of(body, "cluster").contains(&HUGGING_FACE_CLUSTER.to_string())
                && !values_of(body, "host_rewrite_literal").contains(&host.to_string()),
            "the {name} listener reaches {host}; the vendor is reachable from one reviewed \
             port or from anywhere a route was added without one"
        );
    }
    // The cluster's certificate name is matched exactly and against the
    // system trust store — a loose matcher on a proxy carrying a bearer
    // token means a DNS answer is enough to redirect the credential.
    for loose in ["suffix", "contains", "safe_regex", "ignore_case"] {
        assert_eq!(
            key_count(cluster, loose),
            0,
            "{HUGGING_FACE_CLUSTER}'s certificate matcher carries `{loose}`"
        );
    }
    assert_eq!(values_of(cluster, "filename"), vec![CA_BUNDLE.to_string()]);
}

#[test]
fn the_proxy_rewrites_the_authority_to_a_host_on_the_same_allowlist() {
    // The clients send an origin-form request line with `host:` naming
    // loopback, so every request has to have its authority rewritten before it
    // leaves. That rewrite is a second, independent place a host is written
    // down, and a host that appears there and in no cluster is a route to
    // somewhere the previous test would not have seen.
    let bootstrap = bootstrap();
    let rewrites = values_of(&bootstrap, "host_rewrite_literal");
    assert!(
        rewrites.len() >= ALLOWED_UPSTREAMS.len(),
        "only {rewrites:?} routes rewrite the authority, for {} upstreams",
        ALLOWED_UPSTREAMS.len()
    );
    for rewrite in &rewrites {
        assert!(
            ALLOWED_UPSTREAMS.iter().any(|(host, _)| host == rewrite),
            "a route rewrites the authority to {rewrite}, which is not on the \
             allowlist. The rewrite decides which vendor believes it was \
             addressed."
        );
    }
    for (host, provenance) in ALLOWED_UPSTREAMS {
        assert!(
            rewrites.iter().any(|rewrite| rewrite == host),
            "no route rewrites the authority to {host} ({provenance}), so \
             whatever reaches it is addressed to loopback and answered with a \
             404 the operator will read as the vendor's"
        );
    }
}

#[test]
fn every_route_names_a_cluster_the_bootstrap_actually_declares() {
    // An Envoy route pointing at an undeclared cluster is a 503 at run time,
    // not a configuration error at load time, so a typo here is a destination
    // that silently stops working — which on this path reads as the vendor
    // being down.
    let bootstrap = bootstrap();
    let listeners = listeners_block(&bootstrap);
    let clusters = clusters_block(&bootstrap);

    let routed = values_of(&listeners, "cluster");
    assert!(
        routed.len() >= 6,
        "only {routed:?} routes were read; the route blocks have been reshaped"
    );
    assert!(
        !routed.iter().any(|cluster| cluster == "qip-egress"),
        "the routes read as {routed:?}, which includes the proxy's own node \
         name; the listeners block now contains the `node:` block and this \
         check is reading a statistics prefix as a destination"
    );

    let declared: Vec<String> = entries_of(&clusters)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        declared.len(),
        ALLOWED_UPSTREAMS.len(),
        "{declared:?} clusters were read, for {} allowlisted upstreams; the \
         cluster list has been reshaped and this check has stopped checking",
        ALLOWED_UPSTREAMS.len()
    );
    let assigned = values_of(&clusters, "cluster_name");
    assert_eq!(
        assigned, declared,
        "the clusters are named {declared:?} and their load assignments are \
         filed under {assigned:?}. Envoy resolves a route against the first and \
         finds its endpoints under the second."
    );

    for cluster in &routed {
        assert!(
            declared.contains(cluster),
            "a route sends traffic to {cluster}, which no cluster declares. \
             Envoy answers 503 for this rather than refusing to load."
        );
    }
    for cluster in &declared {
        assert!(
            routed.contains(cluster),
            "{cluster} is declared and no route reaches it. An unreachable \
             upstream is a destination somebody believes is in use, and the \
             first sign otherwise is that it has been in use all along."
        );
    }
}

#[test]
fn every_upstream_is_verified_against_a_named_certificate_and_not_merely_a_trusted_one() {
    // The failure this prevents: `validation_context` with a `trusted_ca` and
    // no name matcher checks that the peer holds *a* publicly-trusted
    // certificate, not that it is the vendor. On a proxy whose job is to carry
    // a bearer token onwards, a DNS answer would then be enough to redirect
    // that credential to anyone who can obtain a certificate for a host of
    // their own — which is everyone.
    let bootstrap = bootstrap();
    let clusters = entries_of(&clusters_block(&bootstrap));
    assert_eq!(
        clusters.len(),
        ALLOWED_UPSTREAMS.len(),
        "{:?} clusters were read, for {} allowlisted upstreams; a cluster this \
         check cannot see is a cluster whose certificate it cannot check",
        clusters.iter().map(|(name, _)| name).collect::<Vec<_>>(),
        ALLOWED_UPSTREAMS.len()
    );

    for (name, body) in &clusters {
        let dialled = values_of(body, "address");
        assert_eq!(
            dialled.len(),
            1,
            "the cluster {name} dials {dialled:?}. One cluster, one upstream \
             host: a second endpoint here is a destination that inherits the \
             first one's certificate matcher and is not the host it names."
        );
        let host = dialled[0].as_str();

        assert_eq!(
            key_count(body, "transport_socket"),
            1,
            "the cluster {name} has no upstream TLS context, so it speaks \
             plaintext to a port that expects TLS"
        );
        assert_eq!(
            values_of(body, "sni"),
            vec![host.to_string()],
            "the cluster {name} dials {host} and offers SNI {:?}",
            values_of(body, "sni")
        );
        assert_eq!(
            key_count(body, "validation_context"),
            1,
            "the cluster {name} verifies nothing at all: there is no \
             validation context under its TLS context"
        );
        assert_eq!(
            values_of(body, "filename"),
            vec![CA_BUNDLE.to_string()],
            "the cluster {name} trusts {:?} rather than the image's CA bundle",
            values_of(body, "filename")
        );
        assert_eq!(
            key_count(body, "match_typed_subject_alt_names"),
            1,
            "the cluster {name} has no subject-alternative-name matcher. It \
             now accepts any certificate that chains to a public root, so a DNS \
             answer is enough to redirect the token it carries."
        );
        assert_eq!(
            values_of(body, "san_type"),
            vec!["DNS".to_string()],
            "the cluster {name} matches {:?} rather than a DNS name",
            values_of(body, "san_type")
        );
        assert_eq!(
            values_of(body, "exact"),
            vec![host.to_string()],
            "the cluster {name} dials {host} and accepts a certificate for \
             {:?}. A matcher that names another host is the same hole as no \
             matcher, with a line in the diff saying otherwise.",
            values_of(body, "exact")
        );
        assert!(
            ALLOWED_UPSTREAMS
                .iter()
                .any(|(allowed, _)| *allowed == host),
            "the cluster {name} pins a certificate for {host}, which is not on \
             the allowlist"
        );
        assert_eq!(
            values_of(body, "tls_minimum_protocol_version"),
            vec!["TLSv1_2".to_string()],
            "the cluster {name} accepts {:?}",
            values_of(body, "tls_minimum_protocol_version")
        );
    }
}

#[test]
fn the_proxy_image_is_pinned_by_digest_and_attested_rather_than_exempted() {
    // An admission policy that trusts a tag trusts whoever can push it. This
    // one runs a third-party image, so the tag is documentation and the digest
    // is the only part that names particular bytes — and the digest is what
    // vendor.yml mirrors into the platform's own registry and signs, so the
    // policy keeps one rule and no exemption.
    let (repository, digest) = vendored_envoy();
    assert!(
        repository.contains('/'),
        "{repository} names no registry; an unqualified name resolves to \
         whatever the default registry is"
    );
    assert_eq!(
        digest.len(),
        64,
        "{digest} is {} characters, not the 64 of a sha256 digest — which is \
         what a placeholder nobody replaced looks like",
        digest.len()
    );
    assert!(
        digest.chars().all(|c| c.is_ascii_hexdigit()),
        "{digest} is not hexadecimal, so it is a placeholder rather than a pin"
    );

    // The module runs the mirrored copy at that digest, read from the same
    // file, and never the upstream repository.
    let module = without_comments(&read(PROXY_MODULE));
    assert!(
        module.contains("egress/vendored-images.txt")
            && module.contains("entry[1] == \"vendor/envoy\""),
        "the proxy module no longer reads its image out of {VENDORED}"
    );
    assert!(
        module
            .contains("image         = \"${var.image_prefix}/vendor/envoy@${local.envoy_digest}\""),
        "the proxy module runs an image from somewhere other than the environment's own registry"
    );
    assert!(
        !module.contains("docker.io"),
        "the proxy module names the upstream registry, which Binary Authorization would refuse"
    );

    // No exemption pattern anywhere: the image is admitted because it was
    // signed, not because the policy stopped looking.
    let root = without_comments(&read(ROOT));
    assert!(
        !root.contains("exempt_image_patterns"),
        "the root passes an exemption to Binary Authorization; the proxy is vendored and attested instead"
    );
    let vendor = read(".github/workflows/vendor.yml");
    assert!(
        vendor.contains(VENDORED) && vendor.contains("sign-and-create"),
        "vendor.yml no longer mirrors and attests from {VENDORED}"
    );
}

// ---------------------------------------------------------------------------
// The renderings: where the proxy is, and where it is not
// ---------------------------------------------------------------------------

#[test]
fn every_listener_binds_loopback_and_only_the_destination_listeners_are_exposed() {
    // The port is the destination selector in this design: a process
    // permitted to reach one port has no way to express a wish to reach
    // another upstream. On loopback that only holds if every listener binds
    // loopback — an interface bind is an address every neighbour can reach —
    // and if the ports the module exposes to a workload are exactly the
    // destination listeners, with the health listener kept for the probe.
    let ports = listener_ports();
    let bootstrap = bootstrap();
    for (name, body) in entries_of(&listeners_block(&bootstrap)) {
        // `health` is the one exception and it is named, not matched by a
        // predicate: Cloud Run issues the sidecar's startup probe from
        // outside the container's network namespace, so a loopback bind
        // answers nothing at all and the instance never starts —
        // "STARTUP HTTP probe failed 15 times consecutively ...
        // ERROR_CONNECTION_FAILED", with Envoy up and this file loaded.
        // Every listener that carries traffic still binds loopback.
        let expected = if name == "health" { WILDCARD } else { LOOPBACK };
        assert_eq!(
            values_of(&body, "address"),
            vec![expected.to_string()],
            "the listener {name} binds {:?} and should bind {expected}. A \
             traffic listener on anything but loopback is reachable by \
             whatever shares the network, which on the node is everything in \
             the subnet.",
            values_of(&body, "address")
        );
    }
    let (_, health) = ports
        .iter()
        .find(|(name, _)| name == "health")
        .expect("the bootstrap has a listener named `health`");
    assert_eq!(health, "9900", "the health listener has moved to {health}");

    // The module's own gate says the same, at plan time.
    let module = without_comments(&read(PROXY_MODULE));
    assert!(
        module.contains("listener.address == (name == \"health\" ? \"0.0.0.0\" : \"127.0.0.1\")"),
        "the proxy module no longer refuses, at plan time, a traffic listener \
         bound to an interface address — or it no longer names `health` as \
         the single exception, which is how a second wide bind would arrive \
         without a reviewer seeing it"
    );

    // And what it exposes to a workload is every listener but the health one.
    let outputs = without_comments(&read(PROXY_OUTPUTS));
    assert!(
        outputs.contains("ports            = sort([for listener in values(local.destination_listeners) : tostring(listener.port)])"),
        "the proxy module's sidecar output no longer lists the destination listeners' ports"
    );
    assert!(
        module.contains("if name != \"health\""),
        "the destination listeners include the health listener, so the probe port is published as a destination"
    );

    // The admin interface, which serves /quitquitquit and a config dump, is
    // bound to loopback and is not a listener at all.
    let admin = values_of(&admin_block(&bootstrap), "port_value");
    assert_eq!(
        admin,
        vec!["9901".to_string()],
        "the admin interface binds {admin:?}"
    );
    assert!(
        !ports.iter().any(|(_, port)| port == &admin[0]),
        "a listener shares the admin interface's port"
    );
}

#[test]
fn the_admin_interface_is_bound_to_loopback_and_nothing_else() {
    // `/quitquitquit` needs no authentication, `/config_dump` prints every
    // upstream this proxy knows about, and `/logging` can turn on a log level
    // that prints request headers.
    let bootstrap = bootstrap();
    let admin = admin_block(&bootstrap);
    assert_eq!(
        key_count(&admin, "socket_address"),
        1,
        "the admin block binds {} socket addresses; it is not the block this \
         check thinks it is",
        key_count(&admin, "socket_address")
    );
    let addresses = values_of(&admin, "address");
    assert_eq!(
        addresses,
        vec![LOOPBACK.to_string()],
        "the admin interface binds {addresses:?}"
    );
    let module = without_comments(&read(PROXY_MODULE));
    assert!(
        module.contains("local.admin_binds[0] == \"127.0.0.1\""),
        "the proxy module no longer refuses an admin interface bound off loopback"
    );
}

#[test]
fn no_workload_is_configured_with_an_address_that_leaves_the_instance_except_through_the_proxy() {
    // The whole point of the proxy is defeated by one configuration that sets
    // an adapter's base URL to the vendor. Both failure shapes are checked:
    // an `https` address, which the transport refuses at construction and is
    // therefore merely an outage; and a plaintext address off the instance,
    // which is the one that silently sends a credential across the network in
    // clear text. Every outbound address any workload is configured with must
    // be one of the proxy's own loopback listeners.
    let ports: Vec<String> = listener_ports()
        .into_iter()
        .filter(|(name, _)| name != "health")
        .map(|(_, port)| port)
        .collect();
    assert_eq!(
        ports.len(),
        6,
        "six destination listeners were expected, found {ports:?}"
    );

    let mut checked = 0usize;

    // The catalogue's environment values.
    let catalogue = without_comments(&read(CATALOGUE));
    for line in catalogue.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if !key.starts_with("QIP_") {
            continue;
        }
        let value = value.trim().trim_matches('"');
        if !value.starts_with("http://") && !value.starts_with("https://") {
            continue;
        }
        // Decision 33.342: qip-api's read of qip-ledgerd is the one address
        // a workload is given that is not the proxy's, because it never
        // leaves the platform's own network: a mutual-TLS hop to the ledger's
        // listener on the Service VPC, named by the host the ledger's
        // certificate carries, which a private zone visible on that VPC alone
        // answers. Admitted in exactly that shape, and only while the module
        // that builds it keeps the name private and service-account-shaped.
        if key == "QIP_LEDGERD_URL"
            && value
                == "https://${local.ledger_san_host}:${split(\":\", module.ledgerd[0].read_api)[1]}"
        {
            let reads = without_comments(&read("infrastructure/terraform/api-ledger-reads.tf"));
            assert!(
                reads.contains("visibility  = \"private\"")
                    && reads.contains("network_url = module.network.service_network_id")
                    && reads.contains(".iam.gserviceaccount.com\" : \"\""),
                "QIP_LEDGERD_URL is admitted as an internal hop only while its host is the \
                 ledger's service-account-shaped name, answered by a private zone on the \
                 Service VPC; api-ledger-reads.tf no longer says so"
            );
            checked += 1;
            continue;
        }
        assert!(
            value.starts_with("http://127.0.0.1:")
                && ports
                    .iter()
                    .any(|port| value == format!("http://127.0.0.1:{port}")),
            "catalogue.tf sets {key} to {value}, which is not one of the proxy's loopback listeners"
        );
        checked += 1;
    }

    // The proxy module's own endpoints, which every consumer takes.
    let outputs = without_comments(&read(PROXY_OUTPUTS));
    assert!(
        outputs.contains("name => \"http://127.0.0.1:${listener.port}\""),
        "the proxy module's endpoints are not the loopback listeners"
    );
    checked += 1;

    // The node: its endpoint comes from those outputs, and its module refuses
    // anything that is not loopback.
    let node_variables = read(NODE_VARIABLES);
    assert!(
        node_variables.contains("startswith(endpoint, \"http://127.0.0.1:\")"),
        "the execution node accepts an egress endpoint off the machine"
    );
    // The node is handed the listener's address and, for now, does not write
    // it into node.env: `qip-edge-node` constructs no GCP client, and
    // `manifest_wiring` refuses a variable nothing reads. What is asserted is
    // that the address the script knows is the module's, so the day the line
    // is added it can only name the loopback proxy.
    let startup = read(NODE_STARTUP);
    assert!(
        startup.contains("${egress_endpoint}"),
        "the node's startup script no longer receives the module's egress endpoint"
    );
    assert!(
        !startup.contains("QIP_GCP_ENDPOINT="),
        "node.env sets QIP_GCP_ENDPOINT; if qip-edge-node now reads it, delete this assertion \
         and the comment above the heredoc that says it does not"
    );
    let root = without_comments(&read(ROOT));
    assert!(
        root.contains("egress_endpoints = module.egress_proxy.endpoints"),
        "the root hands the node endpoints from somewhere other than the proxy module"
    );
    checked += 1;

    // The one operator-settable outbound address, the market-data connector,
    // is refused unless it is a loopback listener.
    let root_variables = read(ROOT_VARIABLES);
    assert!(
        root_variables
            .contains("startswith(var.market_data_connector.base_url, \"http://127.0.0.1:\")"),
        "the market-data connector's base URL may point off the instance"
    );
    checked += 1;

    assert!(
        checked >= 3,
        "only {checked} outbound addresses were checked; the scan is not reaching the configuration"
    );
}

#[test]
fn the_egress_proxy_is_attached_to_the_workloads_that_need_it_and_to_nothing_else() {
    // The test that fires when the deployment state changes, in either
    // direction. The previous suite asserted the shape of a proxy committed
    // commented out and never ran; a green run was evidence about a design
    // document. This asserts where the proxy actually is: beside the API and
    // the deep brain, beside the execution node, and — deliberately — not
    // beside the fast brain, for which port 9102 is a route to a model API.
    let catalogue = without_comments(&read(CATALOGUE));
    let entry = |name: &str| -> String {
        let opening = format!("    {name} = {{");
        let start = catalogue
            .find(&opening)
            .unwrap_or_else(|| panic!("catalogue.tf has no `{name}` entry"));
        catalogue[start..]
            .split("\n    }\n")
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let attached = |body: &str| -> bool {
        body.lines().any(|line| {
            let (key, value) = line.split_once('=').unwrap_or(("", ""));
            key.trim() == "egress_proxy" && value.trim() == "true"
        })
    };
    for name in ["api", "deepbrain"] {
        assert!(
            attached(&entry(name)),
            "{name} no longer carries the egress proxy. Its outbound adapters — the audit \
             chain's Cloud Storage writer, the research workload's Vertex and IBM ports — \
             refuse at construction with no address to reach."
        );
    }
    assert!(
        !attached(&entry("fastbrain")),
        "the fast brain carries the egress proxy, which is a route to a language model API"
    );

    // The container is the manifest's since ADR 0036 — gitops.rs's parity
    // test asserts a `qip-egress` sidecar on exactly the workloads whose
    // entry says so, and its own test asserts the workload waits for it and
    // the sidecar probes its health listener. What the module still turns
    // the flag into is the grant that lets the sidecar read its bootstrap.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        sets(&module, "has_egress_sidecar", "var.egress_sidecar != null"),
        "the Cloud Run module no longer keys anything on egress_sidecar"
    );
    let grant = module
        .split("resource \"google_storage_bucket_iam_member\" \"egress_bootstrap\" {")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .expect("the Cloud Run module grants the workload its proxy's bootstrap bucket");
    assert!(
        grant.lines().any(|line| {
            line.split_whitespace().collect::<Vec<_>>().join(" ")
                == "count = local.has_egress_sidecar ? 1 : 0"
        }),
        "the bootstrap-bucket grant is not keyed on the workload carrying the proxy"
    );
    assert!(
        catalogue.contains(
            "egress_sidecar = each.value.egress_proxy ? module.egress_proxy.sidecar : null"
        ),
        "the catalogue no longer passes the proxy module's sidecar to the workloads that asked for it"
    );

    // And the node carries it as a unit the binary's unit requires.
    let startup = read(NODE_STARTUP);
    assert!(
        startup.contains("ExecStart=/usr/local/bin/envoy -c $EGRESS_DIR/envoy.yaml"),
        "the node no longer runs the proxy as a unit"
    );
    assert!(
        startup.contains("Requires=qip-egress.service"),
        "the node's unit no longer requires the proxy, so a node with no outbound path comes up healthy"
    );
    assert!(
        startup.contains("[ -x /usr/local/bin/envoy ] || fail"),
        "the node's image contract no longer includes the proxy binary"
    );
}

#[test]
fn neither_the_fast_path_nor_an_execution_node_can_reach_a_proxy_that_is_not_its_own() {
    // ADR 0008, consequence 3: nothing on the hot path consults a model. The
    // fast brain links `qip-ai` transitively, so what actually stops it
    // calling one is its start-up roster check and the fact that it can reach
    // nothing that serves one. On this runtime the proxy has no network
    // address at all — it is a loopback sidecar or a loopback unit — so the
    // question "who may reach the proxy" is answered by topology: only the
    // workload it is attached to, and the fast brain has none attached.
    let catalogue = without_comments(&read(CATALOGUE));
    assert!(
        catalogue.contains("condition     = !local.cloud_run_catalogue.fastbrain.egress_proxy"),
        "nothing at plan time refuses attaching the proxy to the fast brain"
    );

    // No address. The proxy module creates no service, no load balancer and
    // no endpoint group; a proxy with an address is a proxy something else
    // can be pointed at.
    let module = without_comments(&read(PROXY_MODULE));
    for resource in [
        "google_cloud_run_v2_service",
        "google_compute_forwarding_rule",
        "google_compute_region_network_endpoint_group",
        "google_compute_backend_service",
        "google_compute_address",
    ] {
        assert!(
            !module.contains(resource),
            "the proxy module creates a {resource}, which gives the proxy an address something else can reach"
        );
    }

    // The node's proxy is its own: no firewall rule to a proxy exists,
    // because there is no address to permit, and the endpoint must be loopback.
    let node = without_comments(&read(NODE_MODULE));
    assert!(
        !node.contains("resource \"google_compute_firewall\" \"egress_proxy\""),
        "the execution node has an egress rule to a proxy, which means the proxy has an address off the machine"
    );
    assert!(
        read(NODE_VARIABLES).contains("startswith(endpoint, \"http://127.0.0.1:\")"),
        "the node accepts an egress endpoint that is not on the machine"
    );
}

#[test]
fn the_proxy_offers_no_route_to_a_venue_and_cannot_carry_an_order() {
    // The shipped autonomy ceiling is paper trading, and a route from this
    // platform to a venue is a live-order submission path whatever the ceiling
    // says. `qip_brokers::rest` asks for a TLS-terminating proxy in the same
    // words every other adapter does, and it deliberately does not get one.
    let edge = read("backend/crates/apps/qip-edge-node/src/main.rs");
    for variable in ["QIP_VENUE_FEED_ENDPOINT", "QIP_DROP_COPY_ENDPOINT"] {
        assert!(
            edge.contains(variable),
            "{variable} is not named by the edge node any more, so this test is \
             checking for a venue path that has been renamed"
        );
    }

    let bootstrap = without_comments(&bootstrap());
    for variable in [
        "QIP_VENUE_FEED_ENDPOINT",
        "QIP_DROP_COPY_ENDPOINT",
        "QIP_SANDBOX_VENUE_ENDPOINT",
    ] {
        assert!(
            !bootstrap.contains(variable),
            "the egress proxy configures {variable}. Adding a venue to this \
             file is a decision for whoever owns the execution path, taken \
             with docs/operations/enabling-live-trading.md open."
        );
    }
    for (host, _) in ALLOWED_UPSTREAMS {
        assert!(
            !host.contains("venue") && !host.contains("broker") && !host.contains("exchange"),
            "{host} is on the allowlist and names a venue"
        );
    }
    // And the module refuses one at plan time, before a bootstrap can be
    // widened to match.
    let variables = read(PROXY_VARIABLES);
    assert!(
        variables.contains("!strcontains(host, \"venue\") && !strcontains(host, \"broker\") && !strcontains(host, \"exchange\")"),
        "the proxy module no longer refuses an allowlist entry naming a venue"
    );
}

#[test]
fn the_proxy_holds_no_credential_and_no_identity_of_its_own() {
    // This process terminates TLS, so every token its clients send passes
    // through it in clear text. That makes it the highest-value target on the
    // instance, and the mitigation is that compromising it yields nothing but
    // the traffic already flowing: no mounted secret, no environment, no
    // service account of its own, and no shell.
    // The Cloud Run sidecar is the manifest's since ADR 0036, and gitops.rs's
    // `the_egress_sidecar_in_every_manifest_holds_no_credential_and_the_workload_waits_for_it`
    // asserts, on every RunService that carries one, no environment, no
    // mount but its bootstrap, and the vendored image. Here: the module
    // renders no sidecar of its own, so there is no second copy to drift.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        !module.contains("containers {"),
        "modules/cloudrun renders a container again; the manifest is the one place the \
         sidecar is declared"
    );

    // No identity in the proxy module either.
    let proxy = without_comments(&read(PROXY_MODULE));
    assert!(
        !proxy.contains("google_service_account"),
        "the proxy module creates an identity"
    );

    // The node's unit: its own unprivileged user, no environment file, no
    // secret path.
    let startup = read(NODE_STARTUP);
    let unit = startup
        .split("cat >\"$EGRESS_UNIT\" <<EOF")
        .nth(1)
        .and_then(|rest| rest.split("\nEOF\n").next())
        .expect("the startup script writes the proxy unit");
    assert!(
        unit.contains("User=qip-egress"),
        "the proxy unit runs as something other than its own user"
    );
    assert!(
        !unit.contains("EnvironmentFile") && !unit.contains("$RUN_DIR"),
        "the proxy unit is given the node's configuration or its secrets"
    );
    assert!(
        unit.contains("NoNewPrivileges=yes"),
        "the proxy unit may gain privileges"
    );

    // And the image has no shell: the vendored line is the distroless one.
    let (repository, _) = vendored_envoy();
    let list = read(VENDORED);
    assert!(
        list.lines()
            .any(|line| line.contains(&repository) && line.contains("distroless")),
        "the vendored Envoy is not the distroless image; a shell on the most exposed process is a shell"
    );
}

#[test]
fn no_zone_or_node_has_an_egress_rule_that_bypasses_the_proxy() {
    // The proxy is only a control if it is the only way out. Every egress
    // allow rule the trust zones and the node write is therefore checked
    // against the shapes this platform permits: the restricted Google API
    // range, a declared zone's range, the central plane, a node's own venue
    // range, and an allowlist entry whose purpose its zone may hold. A rule
    // naming anything else is a route to the internet that does not pass
    // through the proxy.
    let permitted_destinations = [
        "[var.google_apis_range]",
        "[lookup(local.zone_cidr, each.value.to, \"192.0.2.0/32\")]",
        "[each.value.cidr]",
        "var.central_plane_ranges",
        // The peer mesh (ADR 0116): the other execution nodes, each at the
        // /32 the operator declared. Admitted only because the module
        // refuses a non-private address at plan — asserted below — so the
        // shape cannot name anything outside the platform's own network.
        "distinct([for peer in values(var.peer_mesh.peers) : \"${peer.address}/32\"])",
        // The event-fabric broker's Reflex address (decision 33.338), as a
        // /32, admitted on the same terms as a peer: the module refuses a
        // non-private fabric address at plan, asserted below.
        "[\"${local.fabric_host}/32\"]",
        // The ledger read address (decision 33.523), one /32; the module
        // refuses a non-private or prefixed address at plan, asserted below.
        "[\"${var.ledger_read_address}/32\"]",
    ];
    let node_variables = without_comments(&read(
        "infrastructure/terraform/modules/execution-node/variables.tf",
    ));
    assert!(
        node_variables.contains(
            "can(regex(\"^(10\\\\.|192\\\\.168\\\\.|172\\\\.(1[6-9]|2[0-9]|3[01])\\\\.)\", peer.address))"
        ),
        "the execution-node module no longer refuses a public peer address at plan, so the \
         peer-mesh egress rule's destination shape is no longer bounded to the private \
         network and must come out of the permitted list"
    );
    assert!(
        node_variables.contains(
            "can(regex(\"^https://(10\\\\.|192\\\\.168\\\\.|172\\\\.(1[6-9]|2[0-9]|3[01])\\\\.)\", try(var.fabric.url, \"\")))"
        ),
        "the execution-node module no longer refuses a public fabric address at plan, so the \
         fabric egress rule's destination shape is no longer bounded to the private network and \
         must come out of the permitted list"
    );
    assert!(
        node_variables.contains("^(10\\\\.[0-9]{1,3}|192\\\\.168|172\\\\.(1[6-9]|2[0-9]|3[01]))\\\\.[0-9]{1,3}\\\\.[0-9]{1,3}$"),
        "the execution-node module no longer refuses a public ledger read address at plan, so \
         the ledger-read egress rule is no longer bounded to the private network"
    );
    let mut allows = 0usize;
    for path in [TRUST_ZONES_MODULE, NODE_MODULE] {
        let module = without_comments(&read(path));
        for block in module
            .split("resource \"google_compute_firewall\" \"")
            .skip(1)
        {
            let (name, body) = block.split_once('"').unwrap_or((block, ""));
            let body = body.split("\nresource ").next().unwrap_or(body);
            if !body.contains("direction = \"EGRESS\"") || !body.contains("allow {") {
                continue;
            }
            allows += 1;
            let destination = body
                .lines()
                .find_map(|line| line.trim().strip_prefix("destination_ranges = "))
                .unwrap_or_else(|| panic!("{path}: the egress rule `{name}` names no destination"));
            assert!(
                permitted_destinations.contains(&destination),
                "{path}: the egress rule `{name}` permits {destination}, which is not one of the \
                 shapes this platform allows out. A workload that can reach the internet can \
                 exfiltrate the position history it was trained on."
            );
        }
    }
    assert!(
        allows >= 5,
        "only {allows} egress allow rules were read; the walk is not reaching the modules"
    );

    // The external allowlist is bounded by zone and purpose at plan time.
    let zones = without_comments(&read(TRUST_ZONES_MODULE));
    assert!(
        zones.contains("contains(lookup(local.sanctioned_egress_purposes, each.value.zone, []), each.value.purpose)"),
        "an external-egress entry may name a purpose its zone does not hold"
    );
}

/// Decision 33.468: the collector's listener and cluster are the one part of the
/// bootstrap whose host is a token. Hold what they may do, not only that they
/// exist: loopback only, the metrics path only, POST only, one token everywhere
/// a host would be spelled, and nothing else in the file naming that token.
///
/// Mutation: bind the listener to 0.0.0.0; route a prefix instead of the
/// metrics path; drop the POST header match; spell a literal host in the cluster.
#[test]
fn the_collector_sections_reach_one_host_by_token_and_route_only_the_metrics_push() {
    let full = read(BOOTSTRAP);
    let listener = marked_section(&full, "collector-listener");
    let cluster = marked_section(&full, "collector-cluster");
    assert!(
        !listener.is_empty() && !cluster.is_empty(),
        "premise: the bootstrap has both collector sections"
    );
    assert!(
        listener.contains("socket_address: { address: 127.0.0.1, port_value: 9107 }"),
        "the collector listener is not bound to loopback port 9107"
    );
    assert!(
        listener.contains("safe_regex: { regex: \"^/api/[A-Za-z0-9_-]+/v1/metrics$\" }")
            && listener.contains("string_match: { exact: POST }"),
        "the collector listener routes something other than a POST to the metrics path"
    );
    assert!(
        !listener.contains("{ prefix:") && !listener.contains("/traces"),
        "the collector listener routes a prefix or the trace path; a trace export is OBS-025's to keep off the node"
    );
    assert_eq!(
        listener
            .matches("host_rewrite_literal: __QIP_COLLECTOR_HOST__")
            .count(),
        1,
        "the listener's authority rewrite is not the token"
    );
    // The cluster spells the host three times (address, SNI, certificate
    // matcher), always as the token.
    assert_eq!(
        cluster.matches("__QIP_COLLECTOR_HOST__").count(),
        3,
        "the cluster's address, SNI and certificate matcher are not all the token"
    );
    assert!(
        cluster.contains("matcher: { exact: __QIP_COLLECTOR_HOST__ }"),
        "the collector cluster does not verify the certificate against the host's own name"
    );
    // Nothing outside the two sections names the token or the cluster.
    let rest = full.replace(&listener, "").replace(&cluster, "");
    let rest = without_comments(&rest);
    assert!(
        !rest.contains("__QIP_COLLECTOR_HOST__") && !rest.contains("collector_run_app"),
        "something outside the marked sections names the collector, so stripping them would leave a dangling reference"
    );
}

#[test]
fn every_rendering_derives_from_the_single_committed_bootstrap() {
    // One file, every rendering. A sidecar per workload and a unit per node
    // is N copies of the allowlist and N places for one to drift; the
    // mitigation is that none of them is a copy — each is the committed file,
    // read at plan time — and this is the check that it stays that way.
    let proxy = without_comments(&read(PROXY_MODULE));
    assert!(
        proxy.contains("committed = file(\"${path.module}/../../../egress/envoy.yaml\")"),
        "the proxy module no longer reads the committed bootstrap"
    );
    let root = without_comments(&read(ROOT));
    assert!(
        root.contains("egress_bootstrap = module.egress_proxy.bootstrap"),
        "the root hands the node a bootstrap from somewhere other than the committed file"
    );
    let startup = read(NODE_STARTUP);
    assert!(
        startup.contains("${egress_bootstrap}"),
        "the node's startup script no longer renders the bootstrap it was given"
    );

    // And there is no second bootstrap anywhere under infrastructure/.
    let mut bootstraps = Vec::new();
    for extension in ["yaml", "yml", "tf", "tftpl"] {
        for path in files_with_extension("infrastructure", extension) {
            let content = std::fs::read_to_string(&path).expect("readable");
            if content.contains("\nstatic_resources:\n")
                || content.contains("\n    static_resources:\n")
            {
                bootstraps.push(path.display().to_string());
            }
        }
    }
    // The one named exception is the ledger machine's own bootstrap
    // (decision 33.130's per-instance shape, R12-LEDGER-10041): it carries one
    // listener and one upstream, spanner.googleapis.com, so that route is the
    // ledger's alone and not every sidecar's. It is held to that here rather
    // than excused: a second upstream in it is a second allowlist.
    let ledger_bootstrap = qip_acceptance::repository_root().join(LEDGER_BOOTSTRAP);
    let mut expected = vec![
        ledger_bootstrap.display().to_string(),
        qip_acceptance::repository_root()
            .join(BOOTSTRAP)
            .display()
            .to_string(),
    ];
    expected.sort();
    bootstraps.sort();
    assert_eq!(
        bootstraps, expected,
        "the set of Envoy bootstraps under infrastructure/ changed: {bootstraps:?}. Two copies of an allowlist is two allowlists; a per-instance bootstrap is admitted only by name, here."
    );
    let ledger = std::fs::read_to_string(&ledger_bootstrap).expect("the ledger's bootstrap");
    let dialled: Vec<&str> = ledger
        .lines()
        .filter(|line| line.contains("port_value: 443"))
        .collect();
    assert_eq!(
        dialled.len(),
        1,
        "the ledger's bootstrap dials more than one upstream: {dialled:?}"
    );
    assert!(
        dialled[0].contains("address: spanner.googleapis.com,"),
        "the ledger's bootstrap dials something other than Spanner: {}",
        dialled[0]
    );
}

#[test]
fn the_vendor_workflow_attests_every_platform_manifest_and_not_only_the_index() {
    // Cloud Run resolves a multi-arch index to the manifest for the platform
    // it runs and asks Binary Authorization about *that* digest. GKE asked
    // about the digest in the pod spec, which is the index, so attesting the
    // index alone was enough there and is not enough here. The first Cloud
    // Run apply of the migration was refused on it:
    //
    //   Image .../vendor/envoy@sha256:c8fecdf5... denied by attestor
    //   qip-dev-build: No attestations found that were valid and signed by a
    //   key trusted by the attestor
    //
    // — a digest that appears in no committed file, because it is the
    // linux/amd64 child of the index digest that does. A workflow that signs
    // only the index leaves the platform admitting nothing it vendored, and
    // the failure surfaces at apply rather than at review.
    let vendor = read(".github/workflows/vendor.yml");

    // Premise: the workflow still mirrors by digest and still signs. Without
    // both, what follows is a test about a workflow that does nothing.
    assert!(
        vendor.contains("crane copy") && vendor.contains("binauthz attestations sign-and-create"),
        "vendor.yml no longer mirrors and signs, so this guards nothing"
    );

    // The children are read from the mirrored image's own manifest rather
    // than from a list, and the index is signed alongside them.
    assert!(
        vendor.contains("crane manifest") && vendor.contains(".manifests[]?.digest"),
        "vendor.yml does not read the platform manifests out of the index, so \
         a multi-arch image is attested only at its index digest and Cloud \
         Run refuses every revision that runs it"
    );

    // And the signing call must be inside the loop over those digests, not
    // beside it: a loop that computes the children and then signs one fixed
    // reference is the same gap wearing a for statement.
    let signing = vendor
        .split_once("for digest in")
        .expect("vendor.yml signs inside a loop over the digests")
        .1;
    let sign_at = signing
        .find("sign-and-create")
        .expect("the loop body signs");
    let loop_end = signing.find("\n            done").unwrap_or(signing.len());
    assert!(
        sign_at < loop_end,
        "vendor.yml signs outside the loop over the index and its platform \
         manifests, so only one of them is attested"
    );
    // Read from the signing call itself, not from the loop body around it.
    // The first draft asserted over the whole body and a mutation that made
    // sign-and-create name the fixed index reference passed anyway, because
    // the idempotency lookup two lines above still named the loop variable.
    assert!(
        signing[sign_at..loop_end].contains("--artifact-url \"${artifact}\""),
        "sign-and-create names something other than the digest the loop is \
         on, so every iteration attests the same reference"
    );
}

#[test]
fn one_image_the_critical_gate_refuses_fails_the_run_and_starves_no_other_line() {
    // This has already cost a day, and the shape of the cost is the point.
    //
    // The blocking scan is `--exit-code 1` inside a `set -euo pipefail`
    // script, so the first refused image ended the *whole* step. Argo CD is
    // the first control-plane line in `vendored-images.txt`, and it fails on
    // CVE-2025-68121 in two bundled third-party binaries — so redis, Kargo,
    // cert-manager's three images, the Config Connector operator and the
    // google-cloud-cli were never copied at all. The registry held no
    // cert-manager images, and `infra.yml`'s bootstrap then died on
    // `deployment "cert-manager-webhook" exceeded its progress deadline`:
    // a failure three steps downstream of its cause, naming a component
    // that was never the problem.
    //
    // A gate that also decides which *other* images exist is two controls
    // wearing one name. This pins the separation — and pins, just as hard,
    // that the gate itself did not get softer in the process.
    let vendor = read(".github/workflows/vendor.yml");

    // Premise first. If the blocking scan has stopped blocking, everything
    // below is a test about a gate that no longer gates, and it would pass.
    let blocking = vendor
        .split_once("--severity CRITICAL \\")
        .expect("vendor.yml still runs a CRITICAL-only scan")
        .1;
    let blocking_end = blocking
        .find("\"$image\"")
        .expect("the CRITICAL scan names the image");
    assert!(
        blocking[..blocking_end].contains("--exit-code 1"),
        "vendor.yml's CRITICAL scan no longer exits non-zero on a finding; the gate has been \
         softened, which is the one change this test exists to refuse"
    );

    // The refusal is collected and the run fails on it after the loop.
    assert!(
        vendor.contains("if ! trivy image") && vendor.contains("refused=\"${refused} ${dest}\""),
        "vendor.yml no longer collects a refused image; the first finding ends the step again \
         and every later line in the list goes unmirrored"
    );
    // The verdict is carried to a later step and taken there, after the
    // derive step has had its chance: a base image this pipeline patches is
    // *expected* to fail the gate, and failing the job the moment it does
    // would mean the remedy could never run. Later is not softer — the
    // verdict step refuses anything the derive step did not resolve, and it
    // runs on `always()` so a derive step that dies cannot take the one
    // check that would have refused its base down with it.
    assert!(
        vendor.contains("refused.txt") && vendor.contains("resolved.txt"),
        "vendor.yml no longer carries the refusal list to a verdict step; refusals are \
         collected and then nothing judges them"
    );
    let verdict = vendor
        .split_once("- name: the gate's verdict")
        .expect("vendor.yml has no verdict step, so a refusal is recorded and the run passes")
        .1;
    assert!(
        verdict.contains("if: always()"),
        "the verdict step does not run on `always()`; a failing derive step would skip the \
         judgement of the base it was supposed to remedy"
    );
    assert!(
        verdict.contains("exit 1"),
        "the verdict step cannot fail the run, so an image that failed the CRITICAL gate with \
         no remedy is reported and admitted — worse than the behaviour this replaced"
    );

    // A refused image must not be attested. The `continue` is what holds
    // that, and without it the loop falls through to sign-and-create.
    let refusal = vendor
        .split_once("if ! trivy image")
        .expect("the guarded scan exists")
        .1;
    let branch_end = refusal
        .find("\n            fi")
        .expect("the refusal branch closes");
    assert!(
        refusal[..branch_end].contains("continue"),
        "vendor.yml records a refused image and then carries on into the attestation; a \
         refused image signed is a refused image admitted, which is the whole gate undone"
    );

    // And no suppression has crept in beside the separation. These are the
    // spellings that would turn this from a fix into a blindfold, and
    // `vendor.yml`'s own header records that an acknowledgement file once
    // existed and covered exactly the findings still open today.
    //
    // Read from the commands, not the file: the first draft asserted over
    // the whole text and failed on `acknowledgement` in the very paragraph
    // explaining that the acknowledgement file had been *removed*. A check
    // that matches its own documentation reports a violation nobody
    // committed, and the obvious repair — deleting the word from the prose —
    // would have paid for the test by making the file explain itself less.
    let commands = without_comments(&vendor);
    for blindfold in [
        ".trivyignore",
        "--ignorefile",
        "--ignore-policy",
        "--skip-files",
        "--skip-dirs",
        "acknowledge",
    ] {
        assert!(
            !commands.contains(blindfold),
            "vendor.yml names `{blindfold}`; a finding is resolved by removing the vulnerable \
             bytes — a newer upstream digest, or a derived image this pipeline builds and \
             attests — never by telling the scanner to look away"
        );
    }
}

#[test]
fn only_an_attestation_conflict_is_absorbed_and_every_other_signing_failure_is_fatal() {
    // An occurrence id is a deterministic function of the attestor and the
    // artifact, so `sign-and-create` returning "subject of a conflict" means
    // an attestation for these exact bytes by this exact attestor already
    // exists — which the step's own idempotency comment already calls
    // success. Run 19 hit it: the `attestations list` lookup returned
    // nothing for a cert-manager-cainjector child and the create then
    // collided, because the two are separate Container Analysis paths to one
    // fact and are eventually consistent with each other.
    //
    // The danger is in how wide the absorption is. A denied key, a missing
    // attestor or a refused artifact each mean *nothing was signed*, and
    // swallowing those would mirror an unattested image and report success —
    // Binary Authorization would then deny it at apply, hours later, with
    // the pipeline claiming the image was signed. So the narrowness is the
    // property, not the absorption.
    let vendor = read(".github/workflows/vendor.yml");
    let commands = without_comments(&vendor);

    // Premise: the step still signs, and still looks before it signs.
    assert!(
        commands.contains("binauthz attestations sign-and-create")
            && commands.contains("binauthz attestations list"),
        "vendor.yml no longer looks up an existing attestation before signing, so there is no \
         conflict path left for this test to be about"
    );

    // Absorbed by matching the message, and only these two spellings.
    assert!(
        commands.contains("*\"subject of a conflict\"*|*\"ALREADY_EXISTS\"*"),
        "vendor.yml no longer absorbs exactly an attestation conflict; either it fails a run \
         for bytes that are already signed, or it has widened to swallow failures that mean \
         nothing was signed"
    );

    // And the other arm must exit. A `case` whose default arm falls through
    // is the same bug with a different shape.
    let absorbed = commands
        .split_once("*\"subject of a conflict\"*|*\"ALREADY_EXISTS\"*")
        .expect("the conflict arm exists")
        .1;
    let esac = absorbed.find("esac").unwrap_or(absorbed.len());
    assert!(
        absorbed[..esac].contains("exit 1"),
        "vendor.yml absorbs an attestation conflict and does not fail on any other signing \
         error; a denied key would then be reported as a signed image"
    );
}

#[test]
fn the_health_listener_is_the_only_wide_bind_and_it_forwards_nowhere() {
    // The trade this file makes, held in one place. `health` binds 0.0.0.0
    // because Cloud Run probes it from outside the container's namespace, and
    // that is the only listener here reachable by anything but the co-located
    // workload. What it may answer with is therefore the whole of the
    // exposure: a constant, and no route out.
    //
    // `modules/egress-proxy` cannot check this — it parses each listener's
    // name, address and port and never sees a body — so the property lives
    // here rather than as an unvalidatable regex in the plan path.
    let bootstrap = bootstrap();
    let listeners = entries_of(&listeners_block(&bootstrap));

    // Premise: there are several listeners and one is `health`, so what
    // follows compares a real exception against real neighbours.
    assert!(
        listeners.len() >= 6,
        "only {} listener(s) were read out of the bootstrap; the block has \
         been reshaped and this test is comparing nothing",
        listeners.len()
    );
    let (_, health) = listeners
        .iter()
        .find(|(name, _)| name == "health")
        .expect("the bootstrap has a listener named `health`");

    // Exactly one wide bind, and it is this one.
    let wide: Vec<&String> = listeners
        .iter()
        .filter(|(_, body)| values_of(body, "address") == vec![WILDCARD.to_string()])
        .map(|(name, _)| name)
        .collect();
    assert_eq!(
        wide,
        vec!["health"],
        "the listeners bound to {WILDCARD} are {wide:?}. Exactly one may be, \
         and it is the one that answers a probe with a constant."
    );

    // And it forwards to nothing. A `cluster` here would be an
    // unauthenticated way out of the network at the one address opened wider.
    // Comments stripped first: an entry's body runs to the next `- name:`,
    // so it carries the prose introducing the listener after it — and the
    // paragraph above `gcp` explains that it is "the only listener here with
    // more than one cluster behind it". Reading that as configuration failed
    // this assertion on a bootstrap that was correct.
    let configured = without_comments(health);
    assert!(
        !configured.contains("cluster"),
        "the health listener names a cluster: it is the only listener bound \
         to an interface address, and it may answer with a constant and \
         nothing else.\n{configured}"
    );
    assert!(
        health.contains("direct_response"),
        "the health listener no longer answers with a direct response, so \
         what the wide bind reaches is no longer a fixed reply.\n{health}"
    );
}

#[test]
fn the_node_module_admits_the_same_named_exception_it_shares_the_bootstrap_with() {
    // Run 23 of infra.yml found this the hard way: fixing
    // `modules/egress-proxy`'s bind gate was not enough, because
    // `modules/execution-node` reads the same committed bootstrap and
    // carried its own validation refusing any 0.0.0.0 listener outright —
    //
    //   Error: Invalid value for variable
    //   The egress bootstrap binds a listener to 0.0.0.0. On the node every
    //   listener is loopback...
    //   This was checked by the validation rule at
    //   modules/execution-node/variables.tf:276,3-13.
    //
    // — on `main.tf line 506`, which passes this same file to both modules.
    // One file, two independent gates; fixing one and not the other still
    // refuses the plan.
    let node_variables = read(NODE_VARIABLES);

    // Premise: the module still takes the bootstrap as a string variable
    // with validations on it, so this is a test about which validations.
    assert!(
        node_variables.contains("variable \"egress_bootstrap\""),
        "modules/execution-node no longer declares egress_bootstrap; this \
         test's premise needs rewriting"
    );

    // It no longer refuses 0.0.0.0 outright...
    assert!(
        !node_variables.contains("!strcontains(var.egress_bootstrap, \"address: 0.0.0.0\")"),
        "the node module still refuses any 0.0.0.0 listener outright, which \
         refuses the health listener's own bootstrap and blocks every apply"
    );
    // ...and the replacement names `health` as the one exception, matching
    // the shape `modules/egress-proxy` uses for the same file.
    assert!(
        node_variables.contains("line[0] == \"health\""),
        "the node module's replacement validation does not name `health` as \
         the exception, so either nothing is admitted (blocking every \
         apply) or every listener is (admitting a real mistake)"
    );
}

#[test]
fn the_node_variable_s_regex_uses_escapes_hcl_actually_accepts() {
    // Run 24 of infra.yml found this: the fix above swapped a blanket
    // refusal for a `regexall` over the bootstrap text, but HCL's own
    // string-escaping rules are not the regex engine's. `\n` is a real HCL
    // escape (a literal newline) and passed straight through, but `\s` and
    // `\{` are not on HCL's short list of valid escapes — `terraform init`
    // refused the module outright:
    //
    //   Error: Invalid escape sequence
    //   The symbol "s" is not a valid escape sequence selector.
    //
    // A backslash meant to reach the regex engine has to survive HCL's own
    // parse first, which means writing it doubled (`\\s`, `\\{`) so HCL
    // emits one literal backslash for `regexall` to see. A parenthesised
    // capture (`\(`) is not this class — the fixture below asserts on the
    // two cases the previous fix actually broke, not on every metacharacter.
    let node_variables = read(NODE_VARIABLES);
    let regexall_line = node_variables
        .lines()
        .find(|line| line.contains("for line in regexall("))
        .expect(
            "the validation's regexall call moved or was rewritten; this \
             test's premise needs rewriting",
        );

    assert!(
        regexall_line.contains("\\\\s+address"),
        "the regex uses a bare \\s for whitespace, which HCL parses as an \
         invalid escape sequence and refuses at `terraform init` before any \
         plan runs — every apply is blocked, not just a bad value admitted.\n\
         {regexall_line}"
    );
    assert!(
        regexall_line.contains("\\\\{ address"),
        "the regex uses a bare \\{{ for the literal brace, which HCL parses \
         as an invalid escape sequence for the same reason.\n{regexall_line}"
    );
}

/// `ignore_changes` names a static list, and nothing computed from an input.
///
/// This is not hypothetical. ADR 0028 decision 3 said a vendored workload
/// would skip the rule, and the module was written to do exactly that:
///
///   ignore_changes = var.source == "vendored" ? [] : [template[0].containers[0].image]
///
/// Terraform refuses that outright — "A static list expression is required" —
/// so `terraform validate` failed on every commit carrying it, the deploy
/// gate correctly refused to ship an unvalidated tree, and nothing reached
/// dev until it was made uniform. The rule is now the same for both sources
/// and the cost to a vendored workload is written at the rule itself.
///
/// A whole-file scan, not a scan of one known line: a second `lifecycle`
/// block added later with the same conditional shape would break the plan the
/// same way, and this test is the thing that has to notice.
#[test]
fn no_terraform_lifecycle_rule_ignores_an_image_because_terraform_no_longer_names_one() {
    // `modules/cloudrun` once ignored `template[0].containers[0].image` so an
    // apply would not roll a service back to the digest tfvars still named,
    // and this test kept that rule a static list terraform would accept.
    // ADR 0036 takes the service, and with it the image, out of Terraform:
    // the manifest names the digest and Kargo moves it. The property that
    // survives is the one the rule existed for — no Terraform resource names
    // an image a promotion also moves — and its shape now is that no
    // lifecycle rule anywhere ignores an image, because nothing declares one
    // to ignore. A rule reappearing is the first sign a service has come
    // back into Terraform beside its manifest.
    let module = without_comments(&read(CLOUD_RUN_MODULE));
    assert!(
        !module.contains("google_cloud_run_v2_service") && !module.contains("ignore_changes"),
        "{CLOUD_RUN_MODULE} declares a Cloud Run service or a lifecycle rule again; the \
         manifest is the one writer of the image"
    );
    let mut scanned = 0usize;
    for path in qip_acceptance::files_with_extension("infrastructure/terraform", "tf") {
        let content = without_comments(&std::fs::read_to_string(&path).expect("readable"));
        scanned += 1;
        for line in content
            .lines()
            .filter(|line| line.trim_start().starts_with("ignore_changes"))
        {
            assert!(
                !line.contains("image"),
                "{} ignores changes to an image, so a Terraform resource names one a promotion \
                 also moves:\n{line}",
                path.display()
            );
        }
    }
    assert!(scanned >= 20, "only {scanned} Terraform files were scanned");
}

/// The service account each RunService manifest in one environment runs as,
/// by manifest file name, and whether it carries the `qip-egress` sidecar.
fn workload_identities(environment_files: &[(String, String)]) -> Vec<(String, String, bool)> {
    environment_files
        .iter()
        .filter(|(_, text)| text.lines().any(|line| line == "kind: RunService"))
        .map(|(file, text)| {
            let account = text
                .lines()
                .skip_while(|line| line.trim() != "serviceAccountRef:")
                .find_map(|line| line.trim().strip_prefix("external: "))
                .unwrap_or_else(|| panic!("{file} runs as no named service account"))
                .to_string();
            let sidecar = text.lines().any(|line| line.trim() == "- name: qip-egress");
            (file.clone(), account, sidecar)
        })
        .collect()
}

#[test]
fn the_workload_that_can_reach_a_vendor_egresses_only_through_the_proxy_under_an_identity_no_other_workload_shares()
 {
    // R12-GCP-8061: crawler and agent internet egress needs a static identity
    // of its own, with domain control. The workload that can reach a vendor is
    // the deep brain (source discovery and the catalogued connectors); the
    // fast brain deliberately cannot (port 9102 would be a route to a model
    // API). The domain control is the proxy's allow-list, held by the other
    // tests in this file. This pins the two halves left: the deep brain
    // carries the proxy sidecar in every environment's manifest, and the
    // service account it runs as is its own, so an egress audit entry or a
    // Cloud NAT log line attributed to it cannot belong to anything else.
    let mut environments: std::collections::BTreeMap<String, Vec<(String, String)>> =
        std::collections::BTreeMap::new();
    for file in files_with_extension("infrastructure/gitops/envs", "yaml") {
        let environment = file
            .parent()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", file.display()));
        environments
            .entry(environment)
            .or_default()
            .push((name, text));
    }
    let mut deep_brains = 0usize;
    for (environment, files) in &environments {
        let identities = workload_identities(files);
        if !identities
            .iter()
            .any(|(file, _, _)| file == "deepbrain.yaml")
        {
            continue;
        }
        deep_brains += 1;
        let accounts: Vec<&String> = identities.iter().map(|(_, account, _)| account).collect();
        let distinct: std::collections::BTreeSet<&String> = accounts.iter().copied().collect();
        assert_eq!(
            distinct.len(),
            accounts.len(),
            "two workloads in {environment} run as one service account"
        );
        for (file, account, sidecar) in &identities {
            match file.as_str() {
                "deepbrain.yaml" => {
                    assert!(
                        *sidecar,
                        "{environment}'s deep brain has no qip-egress sidecar, so a vendor call \
                         would leave the instance without the allow-list"
                    );
                    assert!(
                        account.starts_with("qip-deepbrain-"),
                        "{environment}'s deep brain does not run under its own account"
                    );
                }
                "fastbrain.yaml" => assert!(
                    !*sidecar,
                    "{environment}'s fast brain carries the egress sidecar"
                ),
                _ => {}
            }
        }
    }
    assert!(deep_brains > 0, "no environment carries a deep brain");

    // The Terraform half: the module mints one account per workload name, so
    // two catalogue entries cannot share one.
    let module = without_comments(&read("infrastructure/terraform/modules/cloudrun/main.tf"));
    assert!(
        module.contains("account_id   = \"qip-${var.name}-${var.environment}\""),
        "the workload account is no longer derived from the workload's own name"
    );

    // The detector sees a shared account and a missing sidecar.
    let shared = vec![
        (
            "a.yaml".to_string(),
            "kind: RunService\nspec:\n    serviceAccountRef:\n      external: same@p.iam".to_string(),
        ),
        (
            "b.yaml".to_string(),
            "kind: RunService\nspec:\n    serviceAccountRef:\n      external: same@p.iam\n    - name: qip-egress"
                .to_string(),
        ),
    ];
    let found = workload_identities(&shared);
    assert_eq!(found[0].1, found[1].1);
    assert_eq!((found[0].2, found[1].2), (false, true));
}

#[test]
fn the_crawler_zone_leaves_from_an_address_and_gateway_no_other_zone_shares_and_only_it_holds_information_source()
 {
    // R12-SEC-9064 (owner decision 36): the scouts' own project waits for the
    // second region (ADR 0113 section 4), but their network and egress identity
    // are hardened now. Two ways that regresses while every plan stays green:
    //
    //   * the zone NAT goes back to one shared address and gateway, so crawler
    //     traffic and any other zone's leave from one outbound identity and a
    //     counterparty's allow-list for one is an allow-list for both;
    //   * a second zone is given the `information-source` purpose, so the
    //     crawler zone is no longer the only one that may visit sources.
    let module = without_comments(&read(
        "infrastructure/terraform/modules/trust-zones/main.tf",
    ));
    assert!(
        module.contains("resource \"google_compute_address\" \"nat\" {"),
        "premise: the zone module no longer reserves a NAT address, so this reads nothing"
    );

    let address = module
        .split("resource \"google_compute_address\" \"nat\" {")
        .nth(1)
        .and_then(|rest| rest.split("\nresource ").next())
        .expect("the address resource has a body");
    let gateway = module
        .split("resource \"google_compute_router_nat\" \"egress\" {")
        .nth(1)
        .and_then(|rest| rest.split("\nresource ").next())
        .expect("the gateway resource has a body");
    for (what, body) in [("address", address), ("gateway", gateway)] {
        assert!(
            sets(body, "for_each", "toset(local.egress_zones)"),
            "the zone NAT {what} is not one per egress zone; zones would share an outbound identity"
        );
    }
    assert!(
        sets(
            gateway,
            "nat_ips",
            "[google_compute_address.nat[each.key].self_link]"
        ),
        "a gateway translates to an address not keyed by its own zone"
    );

    // Only the crawler zone holds the purpose: exactly one zone's purpose list
    // names it, and that zone is ingestion-discovery.
    let purposes = module
        .split("sanctioned_egress_purposes = {")
        .nth(1)
        .and_then(|rest| rest.split("\n  }\n").next())
        .expect("the sanctioned egress purposes map has a body");
    let holders: Vec<&str> = purposes
        .lines()
        .filter(|line| line.contains("\"information-source\""))
        .collect();
    assert_eq!(
        holders.len(),
        1,
        "information-source is held by {} zones: {holders:?}",
        holders.len()
    );
    assert!(
        holders[0]
            .trim_start()
            .starts_with("\"ingestion-discovery\""),
        "information-source is held by a zone other than ingestion-discovery: {holders:?}"
    );

    // The detector refuses the shared shape.
    let shared = "resource \"google_compute_address\" \"nat\" {\n  count = 1\n}";
    assert!(
        !sets(shared, "for_each", "toset(local.egress_zones)"),
        "the detector accepts a single shared address"
    );
}

/// Every `resource "<type>" "<name>"` block in an HCL file, as
/// `(type, name, body)`, with comments removed and the body found by matching
/// braces rather than by the next line that starts `resource`.
///
/// Brace matching is the point: a rule written on one line, or followed by a
/// `locals` block, or the last block in its file, is still one block, which a
/// split on `\nresource ` gets wrong in all three cases.
fn resource_blocks(text: &str) -> Vec<(String, String, String)> {
    let text = without_comments(text);
    let mut blocks = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("resource \"") {
        let header = &rest[start + "resource \"".len()..];
        let (kind, after_kind) = header.split_once('"').unwrap_or((header, ""));
        let name = after_kind
            .trim_start()
            .strip_prefix('"')
            .and_then(|tail| tail.split_once('"'))
            .map_or("", |(name, _)| name);
        let Some(open) = header.find('{') else { break };
        let mut depth = 0usize;
        let mut end = header.len();
        for (index, character) in header[open..].char_indices() {
            match character {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + index + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        blocks.push((
            kind.to_string(),
            name.to_string(),
            header[open..end].to_string(),
        ));
        rest = &header[end..];
    }
    blocks
}

#[test]
fn every_egress_rule_an_agent_or_crawler_leaves_through_is_audited_allowed_or_denied() {
    // R12-SEC-10013: "every outbound destination is allowed by policy and
    // logged". The agent fleet leaves through `infrastructure/fleet`'s VPC and
    // the crawler leaves through its trust zone, so every egress rule either
    // declares — allow or deny — must write a firewall log. Until 2026-12-10
    // the zones' Google-API allow and their zone-to-zone path rules wrote
    // none, so a crawler's allowed calls were the one class of its outbound
    // traffic nothing recorded; and the fleet's check named its two rules by
    // hand, so a third, unlogged egress rule passed it (wave 1204 B08 reader).
    //
    // Read over every `.tf` file under each directory, not one named file, so
    // a rule moved into a second file is still read. A rule whose direction is
    // not the literal `INGRESS` is treated as egress: a direction computed
    // from a variable could be either. A `dynamic "log_config"` does not
    // count: its `for_each` can be empty.
    let roots = [
        ("infrastructure/fleet", 2usize),
        ("infrastructure/terraform/modules/trust-zones", 4usize),
    ];
    for (root, floor) in roots {
        let mut egress_rules = 0usize;
        for path in files_with_extension(root, "tf") {
            if path
                .components()
                .any(|part| part.as_os_str() == ".terraform")
            {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
            for (kind, name, body) in resource_blocks(&text) {
                let flat: String = body.split_whitespace().collect();
                let is_policy_rule = kind.ends_with("firewall_policy_rule");
                if kind != "google_compute_firewall" && !is_policy_rule {
                    continue;
                }
                // Lower-cased for the direction only: the provider accepts the
                // value in either case, and `"egress"` is still egress.
                let lowered = flat.to_ascii_lowercase();
                let ingress = lowered.contains("direction=\"ingress\"");
                if ingress || (!is_policy_rule && !lowered.contains("direction=")) {
                    // A google_compute_firewall with no direction is ingress
                    // by the provider's default.
                    continue;
                }
                egress_rules += 1;
                let audited = if is_policy_rule {
                    flat.contains("enable_logging=true")
                } else {
                    flat.contains("log_config{metadata=\"INCLUDE_ALL_METADATA\"}")
                };
                assert!(
                    audited,
                    "{}: the egress rule `{kind}.{name}` writes no firewall log with \
                     INCLUDE_ALL_METADATA. Agent and crawler egress must be audited whether it \
                     is allowed or denied (R12-SEC-10013); add a static log_config block.",
                    path.display()
                );
            }
        }
        assert!(
            egress_rules >= floor,
            "only {egress_rules} egress rules were read under {root}, fewer than the {floor} \
             committed there; the walk is not reaching the rules it is meant to audit"
        );
    }
}

const FOUNDATION_MAIN: &str = "infrastructure/foundation/main.tf";
const FOUNDATION_TFVARS: &str = "infrastructure/foundation/terraform.tfvars";
const TRUST_ZONES_VARIABLES: &str = "infrastructure/terraform/modules/trust-zones/variables.tf";
const PRIVATE_SPACE: [&str; 4] = [
    "10.0.0.0/8",
    "172.16.0.0/12",
    "192.168.0.0/16",
    "100.64.0.0/10",
];

/// Every double-quoted string between the first `opening` after `anchor` and
/// the `closing` that follows it, comments stripped. `None` when the anchor or
/// either delimiter is missing, so a renamed block fails the premise instead
/// of reading as an empty list.
fn quoted_between(text: &str, anchor: &str, opening: char, closing: char) -> Option<Vec<String>> {
    let text = without_comments(text);
    let from = text.find(anchor)?;
    let open = from + text[from..].find(opening)?;
    let close = open + text[open..].find(closing)?;
    Some(
        text[open + 1..close]
            .split('"')
            .skip(1)
            .step_by(2)
            .map(str::to_string)
            .collect(),
    )
}

/// The `cidr = "..."` values of the `external_egress` entries `text` (a
/// tfvars file) declares, and `None` when the variable is not assigned.
fn external_egress_cidrs(text: &str) -> Option<Vec<String>> {
    variable_cidrs(text, "external_egress")
}

/// The foundation's own list, `hierarchical_firewall_egress_allowed_cidrs`,
/// read by its real name: reading the platform's name here made the list
/// invisible to the comparison below (reader round 80).
fn foundation_egress_cidrs(text: &str) -> Option<Vec<String>> {
    variable_cidrs(text, "hierarchical_firewall_egress_allowed_cidrs")
}

/// The brace body of the map `name` assigns in `text` (a tfvars file), comments
/// stripped, and `None` when the variable is not assigned.
fn variable_body(text: &str, name: &str) -> Option<String> {
    let text = without_comments(text);
    let from = text.find(name)?;
    let open = from + text[from..].find('{')?;
    let mut depth = 0usize;
    for (offset, byte) in text[open..].bytes().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(text[open..=open + offset].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

/// Every `cidr = "..."` in `body`, found by scanning for the token, not by
/// reading line starts: `{ zone = "x", cidr = "203.0.113.0/24", port = 443 }`
/// on one line, or two entries on one line, carry the same ranges as the
/// block form, and a line-start reader dropped them (reader round 87). A
/// `subnet_cidr` is not the token: what precedes `cidr` must not be part of
/// an identifier.
fn scanned_cidrs(body: &str) -> Vec<String> {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = body[from..].find("cidr") {
        let start = from + at;
        from = start + "cidr".len();
        if body[..start].chars().next_back().is_some_and(ident)
            || body[from..].chars().next().is_some_and(ident)
        {
            continue;
        }
        let Some(rest) = body[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        if rest.starts_with('=') {
            continue;
        }
        let Some(value) = rest.trim_start().strip_prefix('"') else {
            continue;
        };
        if let Some((cidr, _)) = value.split_once('"') {
            found.push(cidr.to_string());
        }
    }
    found
}

/// How many `cidr` tokens `body` holds, counted by splitting on everything
/// that is not part of an identifier: a second method, so a premise comparing
/// it with [`scanned_cidrs`] catches a form the scan does not read.
fn cidr_token_count(body: &str) -> usize {
    body.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .filter(|token| *token == "cidr")
        .count()
}

/// The `cidr = "..."` values of the map `name` assigns in `text`, and `None`
/// when the variable is not assigned.
fn variable_cidrs(text: &str, name: &str) -> Option<Vec<String>> {
    variable_body(text, name).map(|body| scanned_cidrs(&body))
}

/// The platform destinations in `platform` that the foundation floor does not
/// delegate: the ranges a project permits and the folder would deny.
fn denied_by_the_floor(platform: &[String], floor: &[String]) -> Vec<String> {
    platform
        .iter()
        .filter(|cidr| !floor.contains(cidr))
        .cloned()
        .collect()
}

/// Where the platform's `external_egress` ranges and the foundation's
/// recorded list disagree (decision 33.390): a platform range the folder
/// would deny, and a foundation range no platform entry names (width nothing
/// uses). `fixed` is the floor's own ranges, which need no recording.
fn egress_range_gaps(
    platform: &[(String, Vec<String>)],
    foundation: &[String],
    fixed: &[String],
) -> Vec<String> {
    let mut gaps = Vec::new();
    for (place, ranges) in platform {
        for range in ranges {
            if !fixed.contains(range) && !foundation.contains(range) {
                gaps.push(format!(
                    "{place} permits {range}, which the foundation list does not record"
                ));
            }
        }
    }
    for range in foundation {
        if !platform.iter().any(|(_, ranges)| ranges.contains(range)) {
            gaps.push(format!(
                "the foundation list records {range}, which no environment's external_egress names"
            ));
        }
    }
    gaps
}

/// R12-SEC-9131: the folder's egress floor is the platform's own allowlist.
/// The folder denies before any project rule is read, so a range the platform
/// permits and the floor omits is a path the platform uses and no longer has,
/// found by the first deploy that needed it; a range the floor adds that no
/// platform rule permits is dead width. Held equal on GitHub's published
/// blocks (the root's `local.github_ranges` against the foundation's copy),
/// the Google API range (`modules/trust-zones` `google_apis_range` default),
/// private space, and the committed environments' `external_egress`.
///
/// Mutations, each failing here: drop a GitHub block from the foundation's
/// `firewall_github_ranges`; add one the root does not carry; change the VIP
/// in the foundation list; delete `100.64.0.0/10` from it; and, in the
/// fixture below, an `external_egress` entry the floor omits.
#[test]
fn the_foundation_egress_floor_equals_the_platform_allowlist() {
    let foundation = read(FOUNDATION_MAIN);
    let mut floor = quoted_between(&foundation, "firewall_egress_delegated_ranges", '[', ']')
        .unwrap_or_default();
    assert!(
        without_comments(&foundation).contains("local.firewall_github_ranges,"),
        "premise: the delegated egress list no longer includes the GitHub blocks by name"
    );
    assert!(
        floor.len() >= 5,
        "premise: the foundation's delegated egress list was not read: {floor:?}"
    );
    for private in PRIVATE_SPACE {
        assert!(
            floor.iter().any(|range| range == private),
            "the egress floor does not delegate private space {private}; the folder would deny \
             every zone's own traffic"
        );
    }

    let foundation_github: std::collections::BTreeSet<String> =
        quoted_between(&foundation, "firewall_github_ranges = [", '[', ']')
            .unwrap_or_default()
            .into_iter()
            .collect();
    let platform_github: std::collections::BTreeSet<String> =
        quoted_between(&read(ROOT), "github_ranges = {", '{', '}')
            .unwrap_or_default()
            .into_iter()
            .collect();
    assert!(
        platform_github.len() >= 4,
        "premise: the root's github_ranges were not read: {platform_github:?}"
    );
    assert_eq!(
        foundation_github, platform_github,
        "the foundation's GitHub egress blocks and the platform root's local.github_ranges differ"
    );
    floor.extend(foundation_github.iter().cloned());

    let variables = read(TRUST_ZONES_VARIABLES);
    let declared = variables
        .split("variable \"google_apis_range\"")
        .nth(1)
        .and_then(|rest| {
            rest.lines()
                .find(|line| line.trim_start().starts_with("default"))
        })
        .map(|line| line.split('"').nth(1).unwrap_or_default().to_string())
        .unwrap_or_default();
    assert!(
        !declared.is_empty(),
        "premise: the google_apis_range default was not read"
    );
    assert!(
        floor.contains(&declared),
        "the foundation egress floor does not delegate the platform's Google API range `{declared}`"
    );

    // Premise: every committed environment assigns external_egress, so the
    // loop below reads something rather than nothing.
    let foundation_vars = read(FOUNDATION_TFVARS);
    let recorded = foundation_egress_cidrs(&foundation_vars).unwrap_or_default();
    let mut platform = Vec::new();
    for environment in ["dev", "test", "stage", "prod"] {
        let path = format!("infrastructure/environments/{environment}/terraform.tfvars");
        let text = read(&path);
        let Some(cidrs) = external_egress_cidrs(&text) else {
            panic!("premise: {path} does not assign external_egress");
        };
        // Premise: every `cidr` token in the map was read as a range, so a
        // form the scan does not understand cannot be silently dropped.
        let body = variable_body(&text, "external_egress").unwrap_or_default();
        assert_eq!(
            cidr_token_count(&body),
            cidrs.len(),
            "{path}: a `cidr` token in external_egress was not read as a range"
        );
        platform.push((path, cidrs));
    }
    assert_eq!(
        egress_range_gaps(&platform, &recorded, &floor),
        Vec::<String>::new(),
        "the platform's external_egress and the foundation's recorded list disagree"
    );
}

#[test]
fn the_floor_comparison_names_an_external_destination_the_folder_would_deny() {
    let environment = "external_egress = {\n  \"venue-feed\" = {\n    zone = \"x\"\n    cidr = \"203.0.113.16/28\"\n  }\n}\n";
    let cidrs = external_egress_cidrs(environment).unwrap_or_default();
    assert_eq!(
        cidrs,
        vec!["203.0.113.16/28".to_string()],
        "premise: the entry was read"
    );
    let floor = vec!["10.0.0.0/8".to_string()];
    assert_eq!(
        denied_by_the_floor(&cidrs, &floor),
        vec!["203.0.113.16/28".to_string()],
        "an unrecorded external destination was not reported"
    );
    let recorded = vec!["10.0.0.0/8".to_string(), "203.0.113.16/28".to_string()];
    assert!(denied_by_the_floor(&cidrs, &recorded).is_empty());
    assert_eq!(
        external_egress_cidrs("external_egress = {}\n"),
        Some(Vec::new())
    );
    assert_eq!(external_egress_cidrs("nothing = 1\n"), None);
}

#[test]
fn a_range_recorded_in_both_lists_is_admitted_and_in_one_list_is_refused() {
    let environment = "external_egress = {\n  \"venue-feed\" = {\n    zone = \"x\"\n    cidr = \"203.0.113.16/28\"\n  }\n}\n";
    let foundation_both = "hierarchical_firewall_egress_allowed_cidrs = {\n  \"venue-feed\" = {\n    cidr = \"203.0.113.16/28\"\n    note = \"n\"\n  }\n}\n";
    let platform = vec![(
        "dev".to_string(),
        external_egress_cidrs(environment).unwrap_or_default(),
    )];
    let fixed = vec!["10.0.0.0/8".to_string()];
    let both = foundation_egress_cidrs(foundation_both).unwrap_or_default();
    assert_eq!(
        both,
        vec!["203.0.113.16/28".to_string()],
        "premise: the foundation list was read by its own name"
    );
    assert!(
        egress_range_gaps(&platform, &both, &fixed).is_empty(),
        "a range recorded in both lists was refused"
    );
    // Platform only: the folder would deny what the project permits.
    let platform_only = egress_range_gaps(&platform, &[], &fixed);
    assert_eq!(platform_only.len(), 1, "{platform_only:?}");
    assert!(platform_only[0].contains("does not record"));
    // Foundation only: a recorded range nothing uses is dead width.
    let foundation_only = egress_range_gaps(&[("dev".to_string(), Vec::new())], &both, &fixed);
    assert_eq!(foundation_only.len(), 1, "{foundation_only:?}");
    assert!(foundation_only[0].contains("no environment's external_egress names"));
    // The real variable name is the key: the platform's name finds nothing.
    assert_eq!(external_egress_cidrs(foundation_both), None);
}

const NETWORK_MODULE: &str = "infrastructure/terraform/modules/network/main.tf";
const NETWORK_VARIABLES: &str = "infrastructure/terraform/modules/network/variables.tf";

/// The resource kinds that can join one VPC to another or give it a route
/// out of its own table. The scout VPC's isolation is the absence of every
/// one of these naming it (R12-SEC-9064, decision 33.391).
const NETWORK_JOINS: [&str; 10] = [
    "google_compute_network_peering",
    "google_compute_network_peering_routes_config",
    "google_compute_vpn_gateway",
    "google_compute_ha_vpn_gateway",
    "google_compute_vpn_tunnel",
    "google_compute_route",
    "google_network_connectivity_hub",
    "google_network_connectivity_spoke",
    "google_compute_router_interface",
    "google_service_networking_connection",
];

/// The joins in `blocks` (as [`resource_blocks`] reads them) that name the
/// scout network, as `kind.name`.
fn joins_naming_the_scout(blocks: &[(String, String, String)]) -> Vec<String> {
    blocks
        .iter()
        .filter(|(kind, _, body)| NETWORK_JOINS.contains(&kind.as_str()) && body.contains("scout"))
        .map(|(kind, name, _)| format!("{kind}.{name}"))
        .collect()
}

/// R12-SEC-9064: nothing in the Terraform tree peers, tunnels, routes or
/// spokes the scout VPC to another network. Read over every `.tf` file under
/// `infrastructure/terraform`, so a join moved into a new file is still seen.
/// Premises: the scout VPC exists in the network module (the walk is looking
/// at something), the walk read a floor of resource blocks, and the matcher
/// reports a peering that names the scout on a fixture.
///
/// Mutations, each failing here: add a `google_compute_network_peering` whose
/// body names `google_compute_network.scout_vpc` to the network module; add a
/// `google_compute_route` naming the scout; in the matcher, drop
/// `google_compute_network_peering` from [`NETWORK_JOINS`] (the fixture test
/// fails).
#[test]
fn the_scout_vpc_is_peered_tunnelled_routed_and_spoked_to_nothing() {
    let network = read(NETWORK_MODULE);
    assert!(
        resource_blocks(&network)
            .iter()
            .any(|(kind, name, _)| kind == "google_compute_network" && name == "scout_vpc"),
        "premise: the network module declares the scout VPC"
    );
    let mut blocks = Vec::new();
    for path in files_with_extension("infrastructure/terraform", "tf") {
        if path
            .components()
            .any(|part| part.as_os_str() == ".terraform")
        {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
        blocks.extend(resource_blocks(&text));
    }
    assert!(
        blocks.len() > 100,
        "premise: the walk read only {} resource blocks",
        blocks.len()
    );
    assert_eq!(
        joins_naming_the_scout(&blocks),
        Vec::<String>::new(),
        "a peering, tunnel, route or spoke names the scout VPC"
    );
}

#[test]
fn the_join_matcher_reports_a_peering_route_or_spoke_that_names_the_scout() {
    let fixture = "resource \"google_compute_network_peering\" \"leak\" {\n  network = google_compute_network.scout_vpc[0].id\n}\nresource \"google_compute_route\" \"other\" {\n  network = google_compute_network.vpc[\"service\"].id\n}\n";
    let blocks = resource_blocks(fixture);
    assert_eq!(blocks.len(), 2, "premise: both blocks were read");
    assert_eq!(
        joins_naming_the_scout(&blocks),
        vec!["google_compute_network_peering.leak".to_string()],
        "a peering naming the scout was not reported, or an unrelated route was"
    );
}

/// The scout VPC is off by default and the baseline policy, its deny rule and
/// its private Google APIs zone are gated on the same flag, so a flag turned
/// on cannot leave the network without its controls, nor off leave them
/// behind.
///
/// Mutations, each failing here: default `scout_vpc_enabled` to true;
/// un-gate the deny-ingress firewall; associate the baseline policy with a
/// different network.
#[test]
fn the_scout_vpc_and_each_of_its_controls_hang_on_one_default_off_flag() {
    let variables = read(NETWORK_VARIABLES);
    let flag = variables
        .split("variable \"scout_vpc_enabled\"")
        .nth(1)
        .unwrap_or_default();
    assert!(
        flag.contains("default  = false") || flag.contains("default = false"),
        "scout_vpc_enabled does not default to false"
    );
    let network = read(NETWORK_MODULE);
    let blocks = resource_blocks(&network);
    for (kind, name) in [
        ("google_compute_network", "scout_vpc"),
        ("google_compute_firewall", "scout_vpc_deny_ingress"),
        ("google_dns_managed_zone", "scout_googleapis"),
        ("google_dns_record_set", "scout_restricted_vip"),
        ("google_dns_record_set", "scout_googleapis_wildcard"),
        (
            "google_compute_network_firewall_policy_association",
            "baseline_scout",
        ),
    ] {
        let body = blocks
            .iter()
            .find(|(k, n, _)| k == kind && n == name)
            .map(|(_, _, body)| body.as_str())
            .unwrap_or_else(|| panic!("premise: {kind}.{name} is declared"));
        assert!(
            body.contains("count = var.scout_vpc_enabled ? 1 : 0"),
            "{kind}.{name} is not gated on scout_vpc_enabled"
        );
    }
    let association = blocks
        .iter()
        .find(|(_, name, _)| name == "baseline_scout")
        .map(|(_, _, body)| body.as_str())
        .unwrap_or_default();
    assert!(
        association.contains("attachment_target = google_compute_network.scout_vpc[0].id"),
        "the baseline policy is not associated with the scout VPC"
    );
    let zones = read("infrastructure/terraform/modules/trust-zones/main.tf");
    assert!(
        zones.contains(
            "\"ingestion-discovery\"  = coalesce(var.scout_network_id, var.service_network_id)"
        ),
        "trust-zones does not place ingestion-discovery on the scout network when one is given"
    );
    let root = read(ROOT);
    assert!(
        root.contains("scout_network_id = module.network.scout_vpc_id"),
        "the root does not hand the scout network to trust-zones"
    );
}

#[test]
fn external_egress_one_line_entries_are_read_and_compared() {
    let one_line = "external_egress = {\n  \"venue-feed\" = { zone = \"x\", cidr = \"203.0.113.16/28\", port = 443 }\n}\n";
    let cidrs = external_egress_cidrs(one_line).unwrap_or_default();
    assert_eq!(
        cidrs,
        vec!["203.0.113.16/28".to_string()],
        "premise: the one-line entry was read as one range"
    );
    assert_eq!(
        cidr_token_count(&variable_body(one_line, "external_egress").unwrap_or_default()),
        1,
        "premise: the token count agrees"
    );
    let platform = vec![("dev".to_string(), cidrs)];
    let gaps = egress_range_gaps(&platform, &[], &["10.0.0.0/8".to_string()]);
    assert_eq!(gaps.len(), 1, "{gaps:?}");
    assert!(
        gaps[0].contains("does not record"),
        "the unrecorded one-line range was not reported: {gaps:?}"
    );
}

#[test]
fn two_entries_on_one_line_and_a_subnet_cidr_are_read_by_token() {
    let text = "external_egress = {\n  \"a\" = { cidr = \"203.0.113.0/28\" }, \"b\" = { zone = \"y\", cidr=\"198.51.100.0/28\" }\n  subnet_cidr = \"10.1.0.0/24\"\n}\n";
    let cidrs = external_egress_cidrs(text).unwrap_or_default();
    assert_eq!(
        cidrs,
        vec!["203.0.113.0/28".to_string(), "198.51.100.0/28".to_string()],
        "two entries on one line, one without spaces around `=`, are two ranges and a subnet_cidr is none"
    );
    assert_eq!(
        cidr_token_count(&variable_body(text, "external_egress").unwrap_or_default()),
        cidrs.len(),
        "the token count and the scan disagree on the two-entry line"
    );
}

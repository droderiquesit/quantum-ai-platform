//! Do the broker and the ledger read one partition count, from one place?
//!
//! `qip-fabricd` requires `QIP_EVENT_FABRIC_PARTITIONS` and `qip-ledgerd`
//! requires `QIP_LEDGER_FABRIC_PARTITIONS`, and a ledger reading fewer
//! partitions than the broker writes never books the rest. For a while the
//! ledger's count was a constant of its own in `fabric.tf` and the broker's
//! was not written at all, so the broker could not start and the two could
//! have been given different numbers. They are now both the catalogue's
//! `partitions` for the P1 outcomes stream, through one root local. This
//! holds that, on the text, since Terraform is not run by this suite.

#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests may unwrap: a panic is the failure report

use std::fs;

const CATALOGUE: &str = "infrastructure/event-fabric/streams.local.json";
const ROOT: &str = "infrastructure/terraform/fabric.tf";
const BROKER_TEMPLATE: &str =
    "infrastructure/terraform/modules/event-fabric-broker/startup.sh.tftpl";
const BROKER_VARIABLES: &str = "infrastructure/terraform/modules/event-fabric-broker/variables.tf";
const BROKER_MACHINE_TESTS: &str =
    "infrastructure/terraform/modules/event-fabric-broker/tests/machine.tftest.hcl";
const BROKER_MODULE: &str = "infrastructure/terraform/modules/event-fabric-broker/main.tf";
const FABRICD_CONFIG: &str = "backend/crates/apps/qip-fabricd/src/config.rs";
const LEDGERD_CONFIG: &str = "backend/crates/apps/qip-ledgerd/src/config.rs";

fn read(relative: &str) -> String {
    fs::read_to_string(qip_acceptance::repository_root().join(relative))
        .unwrap_or_else(|error| panic!("could not read {relative}: {error}"))
}

/// The root with its comments removed, so a sentence about the rule is not
/// mistaken for the rule.
fn code(text: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Mutations (fired 2026-12-19, reader r105 asked for them written down):
/// the P1 stream's `partitions` set to 0 in streams.local.json fails the
/// range assertion; the `if stream.qos_class == "p1_outcomes"` filter deleted
/// from fabric.tf's `fabric_partitions` block fails the last assertion (it
/// survived the earlier whole-file form of that assertion).
#[test]
fn the_p1_stream_declares_the_count_the_broker_and_ledger_share() {
    let catalogue: serde_json::Value =
        serde_json::from_str(&read(CATALOGUE)).expect("the catalogue is JSON");
    let streams = catalogue["streams"].as_array().expect("streams");
    let p1: Vec<_> = streams
        .iter()
        .filter(|stream| stream["qos_class"] == "p1_outcomes")
        .collect();
    assert_eq!(p1.len(), 1, "premise: exactly one P1 outcomes stream");
    let count = p1[0]["partitions"]
        .as_u64()
        .expect("the P1 stream declares its partitions");
    let ceiling = daemon_partition_ceiling(FABRICD_CONFIG);
    assert!(
        (1..=ceiling).contains(&count),
        "{count} is outside 1 to {ceiling}, what qip-fabricd and qip-ledgerd accept"
    );
    // Only the P1 stream's count is shared with the ledger. Every other
    // stream's count is its own (decision 33.429: the broker opens each stream
    // with `declaration.partitions`, proved in qip-streaming's
    // event_fabric_partitions), so none is required to equal this one. What is
    // required is that the root takes the shared value from the P1 entry and
    // from no other.
    // The filter is read inside the `fabric_partitions` block itself. The same
    // filter text also appears in `ledger_fabric_stream`, so a whole-file
    // `contains` stayed true with this block's filter deleted: the mutation
    // this test's doc comment names survived that form of the assertion.
    let root = code(&read(ROOT));
    let start = root
        .find("fabric_partitions = one([")
        .expect("premise: the root declares the shared count as one([...])");
    let block = &root[start..];
    let block = &block[..block.find("])").expect("the one([...]) block closes") + 2];
    assert!(
        block.contains("stream.partitions"),
        "premise: the block read is the partition count's own"
    );
    assert!(
        block.contains("if stream.qos_class == \"p1_outcomes\""),
        "the shared count is not filtered to the P1 stream, so another stream's count could reach the ledger"
    );
}

/// `MAXIMUM_PARTITIONS` as a daemon's configuration declares it. Read from
/// the source text because the acceptance suite does not link the apps.
fn daemon_partition_ceiling(relative: &str) -> u64 {
    let source = read(relative);
    let line = source
        .lines()
        .find(|line| {
            line.trim_start()
                .starts_with("pub const MAXIMUM_PARTITIONS: u32 =")
        })
        .unwrap_or_else(|| panic!("{relative} declares no MAXIMUM_PARTITIONS"));
    line.split('=')
        .nth(1)
        .and_then(|value| value.trim().trim_end_matches(';').trim().parse().ok())
        .unwrap_or_else(|| panic!("{relative}'s MAXIMUM_PARTITIONS is not a number: {line}"))
}

/// The upper bound of the broker module's `partitions` validation: the `N` in
/// `var.partitions <= N`.
fn module_partition_ceiling() -> u64 {
    let variables = read(BROKER_VARIABLES);
    let start = variables
        .find("variable \"partitions\" {")
        .expect("the partitions variable");
    let block = &variables[start..];
    let block = &block[..block
        .find("\n}\n")
        .expect("the end of the partitions block")];
    let condition = block
        .lines()
        .find(|line| line.trim_start().starts_with("condition"))
        .expect("the partitions validation's condition");
    assert!(
        condition.contains("var.partitions"),
        "premise: the condition read is the partitions validation: {condition}"
    );
    let bound = condition
        .split("var.partitions <=")
        .nth(1)
        .unwrap_or_else(|| panic!("the partitions condition states no upper bound: {condition}"));
    bound
        .trim()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|digits| digits.parse().ok())
        .unwrap_or_else(|| panic!("the partitions upper bound is not a number: {condition}"))
}

/// Reader r110: the module refused counts past 1024 and both daemons refuse
/// them too, but nothing held the three figures together. A module ceiling
/// above the daemons' admits a plan whose broker or ledger then refuses to
/// start; one below them refuses a count the daemons would run. Both are
/// silent until the release plan, so the three are read and compared here.
///
/// Mutations (fired 2026-12-20, reader r110): the module's `<= 1024` changed
/// to `<= 2048`, qip-fabricd's `MAXIMUM_PARTITIONS` changed to 2048, and
/// qip-ledgerd's changed to 2048, each fail this test.
#[test]
fn the_module_partition_ceiling_is_the_one_fabricd_and_ledgerd_enforce() {
    let module = module_partition_ceiling();
    let fabricd = daemon_partition_ceiling(FABRICD_CONFIG);
    let ledgerd = daemon_partition_ceiling(LEDGERD_CONFIG);
    assert!(module > 0, "premise: the module states a positive ceiling");
    assert_eq!(
        module, fabricd,
        "the broker module admits up to {module} partitions and qip-fabricd up to {fabricd}"
    );
    assert_eq!(
        fabricd, ledgerd,
        "qip-fabricd admits up to {fabricd} partitions and qip-ledgerd up to {ledgerd}"
    );
}

/// Decision 33.137 as the broker module states it: any single broker carries
/// the region's full sustained peak at or below 50% utilisation, the ceiling
/// being the journal's provisioned throughput. The broker count is not an
/// input: it does not raise the ceiling, because a zone loss during
/// maintenance leaves one broker carrying everything (decision 33.479), and
/// zero brokers are refused by the address list's own validation, which
/// Terraform evaluates instead of this one (reader r105).
///
/// This is a transcription of `HEADROOM_CONDITION`, and
/// `the_rust_headroom_model_is_the_condition_the_broker_module_carries` pins
/// the module to that exact text. Without the pin the two could drift: a
/// module that admitted a zero peak, or used a different factor, would still
/// pass every assertion below, because they test this function and not the
/// module (reader r109).
fn headroom_holds(peak_bytes_per_second: u64, throughput_mibps: u64) -> bool {
    peak_bytes_per_second > 0 && peak_bytes_per_second * 2 <= throughput_mibps * 1_048_576
}

/// The broker module's headroom condition, whitespace collapsed, as
/// `headroom_holds` encodes it clause for clause.
const HEADROOM_CONDITION: &str = "var.sustained_peak_bytes_per_second > 0 && var.sustained_peak_bytes_per_second * 2 <= var.journal_provisioned_throughput_mibps * 1048576";

/// The `condition` of the `sustained_peak_bytes_per_second` validation in the
/// broker module's variables, with the surrounding parentheses removed and
/// whitespace collapsed to single spaces.
fn module_headroom_condition() -> String {
    let variables = read(BROKER_VARIABLES);
    let start = variables
        .find("variable \"sustained_peak_bytes_per_second\" {")
        .expect("the sustained peak variable");
    let block = &variables[start..];
    let end = block.find("\n}\n").expect("the end of the variable block");
    let block = &block[..end];
    let opening = block
        .find("condition = (")
        .expect("a parenthesised headroom condition");
    let body = &block[opening + "condition = (".len()..];
    let closing = body
        .find("\n    )\n")
        .expect("the closing parenthesis of the headroom condition");
    body[..closing]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Mutations (fired 2026-12-20, reader r109): `> 0` changed to `>= 0` in the
/// module's headroom condition, and `* 2 <=` changed to `* 3 <=`, each fail
/// the equality below. The first is also caught by the broker module's
/// `a_zero_peak_is_refused_rather_than_read_as_unlimited_headroom` run
/// (re-fired for reader r110: "Missing expected failure"). Commit 4733e8c3a
/// said this pin was the only check on that clause, which was wrong; the
/// Terraform run was not executed under the mutation then.
#[test]
fn the_rust_headroom_model_is_the_condition_the_broker_module_carries() {
    let condition = module_headroom_condition();
    assert!(
        condition.contains("var.sustained_peak_bytes_per_second"),
        "premise: the extracted text is the headroom condition, not something else: {condition}"
    );
    assert_eq!(
        condition, HEADROOM_CONDITION,
        "the broker module's headroom condition is no longer the one headroom_holds models; change both together"
    );
}

fn catalogue_peak() -> u64 {
    let catalogue: serde_json::Value =
        serde_json::from_str(&read(CATALOGUE)).expect("the catalogue is JSON");
    let streams = catalogue["streams"].as_array().expect("streams");
    assert!(
        !streams.is_empty(),
        "premise: the catalogue declares streams"
    );
    streams
        .iter()
        .map(|s| s["peak_bytes_per_second"].as_u64().expect("peak"))
        .sum()
}

fn default_journal_throughput() -> u64 {
    let variables = read(BROKER_VARIABLES);
    let start = variables
        .find("variable \"journal_provisioned_throughput_mibps\"")
        .expect("the throughput variable");
    let block = &variables[start..];
    let default = block
        .lines()
        .find(|line| line.trim_start().starts_with("default"))
        .expect("the throughput default");
    default
        .split('=')
        .nth(1)
        .and_then(|value| value.trim().parse().ok())
        .expect("a numeric default")
}

#[test]
fn the_committed_catalogue_leaves_a_single_broker_under_half_the_default_journal_throughput() {
    let peak = catalogue_peak();
    assert!(peak > 0, "premise: a non-zero peak");
    assert!(
        headroom_holds(peak, default_journal_throughput()),
        "{peak} B/s is over 50% of the broker's default journal throughput (decision 33.137)"
    );
    // The checker itself: a peak just over half is refused, a peak at half is
    // admitted, so the predicate is not one that admits everything.
    assert!(headroom_holds(73_400_320, 140));
    assert!(!headroom_holds(73_400_321, 140));
    assert!(!headroom_holds(0, 140));
    // Decision 33.479, withdrawing 33.471's division: the ceiling is one
    // survivor's, so a peak three brokers could share is still refused, and
    // doubling the journal is what admits it.
    assert!(!headroom_holds(100_000_000, 140));
    assert!(headroom_holds(100_000_000, 280));
}

#[test]
fn the_broker_module_refuses_an_under_provisioned_plan_and_the_root_feeds_it_the_catalogue_sum() {
    let variables = read(BROKER_VARIABLES);
    assert!(
        variables.contains(
            "&& var.sustained_peak_bytes_per_second * 2 <= var.journal_provisioned_throughput_mibps * 1048576\n"
        ),
        "the module no longer holds a single broker to 50% of the journal throughput (decision 33.137)"
    );
    assert!(
        !variables.contains("1048576 * length(var.broker_internal_addresses)"),
        "the headroom check divides by the broker count again, which admits a peak one surviving broker cannot carry (decision 33.479)"
    );
    let root = code(&read(ROOT));
    assert!(
        root.contains(
            "sustained_peak_bytes_per_second = local.fabric_sustained_peak_bytes_per_second"
        ),
        "the root does not give the broker the region's sustained peak"
    );
    assert!(
        root.contains("stream.peak_bytes_per_second"),
        "the sustained peak is not summed from the catalogue's own figures"
    );
    let tests = read(BROKER_MACHINE_TESTS);
    assert!(
        tests.contains("a_peak_over_half_the_journal_throughput_is_refused")
            && tests.contains("a_peak_within_half_the_journal_throughput_is_admitted"),
        "the Terraform test no longer rejects a bad plan and admits a good one"
    );
}

/// Mutation (fired 2026-12-19, reader r105 asked for it written down): the
/// broker module's argument `partitions = local.fabric_partitions` in
/// fabric.tf replaced by `partitions = 1` fails the broker assertion.
#[test]
fn broker_and_ledger_are_given_the_count_from_one_root_local() {
    let root = code(&read(ROOT));
    let source = "stream.partitions";
    assert_eq!(
        root.matches(source).count(),
        1,
        "the count must be read from the catalogue exactly once"
    );
    assert!(
        root.contains("partitions = local.fabric_partitions"),
        "the broker is not given local.fabric_partitions"
    );
    assert!(
        root.contains("ledger_fabric_partitions        = local.fabric_partitions"),
        "the ledger is not given local.fabric_partitions"
    );
    assert!(
        !root.contains("ledger_fabric_partitions        = 1")
            && !root.contains("fabric_partitions = 1"),
        "a literal partition count has come back"
    );
    let template = read(BROKER_TEMPLATE);
    assert!(
        template.contains("\nQIP_EVENT_FABRIC_PARTITIONS=${partitions}\n"),
        "the broker's environment file does not state its partition count"
    );
    assert!(
        read(BROKER_MODULE).contains("partitions                 = var.partitions"),
        "the broker module does not pass its partitions to the template"
    );
}

/// The text of the block that opens with `header`, braces matched, or `None`
/// when no such block exists.
fn block_opening(text: &str, header: &str) -> Option<String> {
    let start = text.find(header)?;
    let mut depth = 0usize;
    for (offset, character) in text[start..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(text[start..=start + offset].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

/// Reader r104 (R12-FABRIC-9182): the root's aggregation of the catalogue's
/// peaks was pinned only by the substring `stream.peak_bytes_per_second`, so a
/// `max` in place of the `sum`, or an `if` that drops a stream, passed every
/// test while the broker was sized for less than the region carries. The
/// local is pinned whole, whitespace aside, and the catalogue's peaks are read
/// exactly once.
///
/// Mutation (fired 2026-12-19): `sum([` to `max([` in fabric.tf — the
/// whole-expression assertion fails. Mutation (fired 2026-12-19): add
/// `if stream.qos_class == "p1_outcomes"` inside the `for` — it fails too.
#[test]
fn the_root_sizes_the_broker_by_the_sum_of_every_streams_peak() {
    let root = code(&read(ROOT));
    let name = "fabric_sustained_peak_bytes_per_second = sum([";
    let start = root
        .find(name)
        .or_else(|| root.find("fabric_sustained_peak_bytes_per_second ="))
        .expect("premise: the root declares the local the broker is sized by");
    let end = root[start..]
        .find("])")
        .map(|offset| start + offset + 2)
        .expect("premise: the local's list closes");
    let expression = root[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        expression,
        "fabric_sustained_peak_bytes_per_second = sum([ for stream in \
         jsondecode(file(\"${path.module}/../event-fabric/streams.local.json\")).streams : \
         stream.peak_bytes_per_second ])",
        "the broker is no longer sized by the sum of every stream's peak in the committed catalogue"
    );
    assert_eq!(
        root.matches("stream.peak_bytes_per_second").count(),
        1,
        "the catalogue's peaks are read in more than one place, so the broker and another reader can be told different figures"
    );
}

/// Reader r104 (R12-FABRIC-9182): the guard on decision 33.479 matched one
/// spelling of the withdrawn broker-count factor, so `length(...) *` in front,
/// a local holding the count, or a second check elsewhere in the module
/// combining the peak with the count all evaded it. This reads the headroom
/// check's own block with its comments removed and refuses any mention of
/// the brokers in it; and it refuses any reference to the peak outside that
/// block, where a second check could reintroduce the division. Until reader
/// r105 the block kept one clause naming the broker list on purpose (refusing
/// zero brokers) and this test took it out before looking; that clause could
/// never fire, and it is gone from the module and from here.
///
/// Mutation (fired 2026-12-19): write the factor as
/// `length(var.broker_internal_addresses) * var.journal_provisioned_throughput_mibps`
/// — the block assertion fails. Mutation (fired 2026-12-19): add a
/// `precondition` in main.tf naming `var.sustained_peak_bytes_per_second` —
/// the elsewhere assertion fails.
#[test]
fn no_broker_count_reaches_the_headroom_check_in_any_spelling() {
    let module = qip_acceptance::repository_root()
        .join("infrastructure/terraform/modules/event-fabric-broker");
    let mut files: Vec<_> = fs::read_dir(&module)
        .expect("the broker module directory")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "tf"))
        .collect();
    files.sort();
    assert!(
        files.iter().any(|path| path.ends_with("variables.tf"))
            && files.iter().any(|path| path.ends_with("main.tf")),
        "premise: the walk reads the module's own files: {files:?}"
    );

    let variables = code(&read(BROKER_VARIABLES));
    let check = block_opening(&variables, "variable \"sustained_peak_bytes_per_second\" {")
        .expect("premise: the headroom variable exists");
    assert!(
        check.contains("var.sustained_peak_bytes_per_second * 2"),
        "premise: the block read is the headroom check: {check}"
    );
    // Since reader r105 the block names no broker at all: the clause that
    // refused zero brokers here could never be evaluated, and the address
    // list's own validation holds that refusal.
    for broker in [
        "broker_internal_addresses",
        "local.brokers",
        "broker_zones",
        "length(",
    ] {
        assert!(
            !check.contains(broker),
            "the headroom check names `{broker}`, which can put the broker count back into the ceiling (decision 33.479): {check}"
        );
    }

    for path in &files {
        let text = code(&fs::read_to_string(path).expect("a module file"));
        let outside = if path.ends_with("variables.tf") {
            text.replace(&check, "")
        } else {
            text
        };
        assert!(
            !outside.contains("var.sustained_peak_bytes_per_second"),
            "{} names the sustained peak outside its own headroom check, where a second check could divide it by the broker count (decision 33.479)",
            path.display()
        );
    }
}

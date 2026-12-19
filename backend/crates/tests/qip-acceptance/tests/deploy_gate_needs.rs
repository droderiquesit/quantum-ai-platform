//! R12-CICD-7116, the row's own acceptance, named: a deploy builds nothing
//! unless the simulation gate has passed.
//!
//! The row asks for a simulation gate that stops a deploy. Two things carry
//! it in `deploy.yml`: the `images` job `needs` the `simulation-gate` job (and
//! `gate`, which reads the named ci jobs), and `simulation-gate` runs the two
//! simulation suites. Remove the dependency and `images` starts without the
//! gate's verdict; the workflow still parses, the gate job still runs and
//! passes, and nothing says the gate no longer gates anything.

use qip_acceptance::read;

/// The lines of the job named `job` under `jobs:`, up to the next job.
fn job_block(text: &str, job: &str) -> Vec<String> {
    let header = format!("  {job}:");
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| *line == header)
        .unwrap_or_else(|| panic!("deploy.yml has no job `{job}`"));
    lines[start + 1..]
        .iter()
        .take_while(|line| {
            line.is_empty() || line.starts_with("    ") || line.trim_start().starts_with('#')
        })
        .map(|line| (*line).to_string())
        .collect()
}

/// The jobs a job lists in its one-line `needs: [a, b]`.
fn needs(block: &[String]) -> Vec<String> {
    let line = block
        .iter()
        .find(|line| line.trim_start().starts_with("needs:"))
        .unwrap_or_else(|| panic!("the job has no `needs:` line"));
    line.split_once('[')
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(list, _)| {
            list.split(',')
                .map(|name| name.trim().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// Mutation: remove `simulation-gate` from the `images` job's `needs`; drop
/// `gate`; or take the simulation suites out of the gate job. Each fails.
#[test]
fn the_deploys_images_job_needs_the_simulation_gate_and_the_gate_job_runs_the_simulation_suites() {
    let deploy = read(".github/workflows/deploy.yml");
    let images = job_block(&deploy, "images");
    assert!(
        images.iter().any(|line| line.contains("runs-on:")),
        "premise: the block read is the images job"
    );
    let listed = needs(&images);
    for needed in ["gate", "simulation-gate"] {
        assert!(
            listed.iter().any(|name| name == needed),
            "the images job no longer needs `{needed}`: {listed:?}"
        );
    }
    let simulation = job_block(&deploy, "simulation-gate");
    let text = simulation.join("\n");
    for suite in ["arch_056_simulation_engine", "arch_042_twin_simulation"] {
        assert!(
            text.contains(&format!("--test {suite}")),
            "the simulation gate job no longer runs {suite}"
        );
    }
}

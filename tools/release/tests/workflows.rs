use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

const RELEASE_WORKFLOWS: [&str; 4] =
    ["release.yml", "release-gate.yml", "release-verify.yml", "ci.yml"];

fn workflow(name: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows").join(name);
    let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{name}: {error}"));
    serde_saphyr::from_str(&text).unwrap()
}

fn jobs(workflow: &Value) -> impl Iterator<Item = (&String, &Value)> {
    workflow["jobs"].as_object().unwrap().iter()
}

fn run_scripts(workflow: &Value) -> String {
    jobs(workflow)
        .flat_map(|(_, job)| job["steps"].as_array().into_iter().flatten())
        .filter_map(|step| step["run"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn only_the_publishing_job_may_write() {
    let release = workflow("release.yml");
    assert_eq!(release["permissions"], json!({ "contents": "read" }));
    for (name, job) in jobs(&release) {
        let expected = if name == "host" { json!({ "contents": "write" }) } else { Value::Null };
        assert_eq!(job["permissions"], expected, "job {name}");
    }
    for name in RELEASE_WORKFLOWS.into_iter().skip(1) {
        let other = workflow(name);
        assert_eq!(other["permissions"], json!({ "contents": "read" }), "{name}");
        assert!(jobs(&other).all(|(_, job)| job["permissions"].is_null()), "{name}");
    }
}

#[test]
fn nothing_is_published_unless_the_gate_and_every_build_succeed() {
    let release = workflow("release.yml");
    let host = &release["jobs"]["host"];
    let condition = host["if"].as_str().unwrap();
    for job in ["custom-release-gate", "build-local-artifacts", "build-global-artifacts"] {
        assert!(host["needs"].as_array().unwrap().contains(&json!(job)), "{job}");
        assert!(condition.contains(&format!("needs.{job}.result == 'success'")), "{job}");
    }
    assert!(!condition.contains("skipped"));
    let build_needs = release["jobs"]["build-local-artifacts"]["needs"].as_array().unwrap();
    assert!(build_needs.contains(&json!("custom-release-gate")));
}

#[test]
fn the_gate_checks_the_tag_and_runs_the_ci_of_that_commit() {
    let gate = workflow("release-gate.yml");
    let scripts = run_scripts(&gate);
    assert!(scripts.contains("git merge-base --is-ancestor \"$GITHUB_SHA\" origin/main"));
    assert!(scripts.contains("docbinder-release -- check --tag \"$GITHUB_REF_NAME\""));
    assert!(jobs(&gate).any(|(_, job)| job["uses"] == json!("$/.github/workflows/ci.yml")));
    assert!(workflow("ci.yml")["on"].as_object().unwrap().contains_key("workflow_call"));
}

#[test]
fn outside_actions_are_pinned_to_a_commit() {
    for name in RELEASE_WORKFLOWS {
        let workflow = workflow(name);
        let used = jobs(&workflow).flat_map(|(_, job)| {
            let steps = job["steps"].as_array().into_iter().flatten();
            steps.map(|step| &step["uses"]).chain([&job["uses"]]).filter_map(Value::as_str)
        });
        for action in used.filter(|action| !action.starts_with("$/")) {
            let commit = action.split_once('@').map_or("", |(_, commit)| commit);
            let pinned = commit.len() == 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit());
            assert!(pinned, "{name}: {action}");
        }
    }
}

#[test]
fn dist_is_only_installed_after_its_checksum_is_checked() {
    let scripts = run_scripts(&workflow("release.yml"));
    assert!(!scripts.contains("cargo-dist-installer"), "{scripts}");
    assert!(!scripts.contains("matrix.install_dist"), "{scripts}");
    assert_eq!(scripts.matches("bash tools/release/install-dist.sh").count(), 2);
}

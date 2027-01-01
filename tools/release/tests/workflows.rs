use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

const RELEASE_WORKFLOWS: [&str; 5] =
    ["release.yml", "release-gate.yml", "release-verify.yml", "ci.yml", "release-tag.yml"];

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
    for name in ["release-gate.yml", "release-verify.yml", "ci.yml"] {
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

#[test]
fn a_rerun_job_can_upload_its_artifacts_again() {
    let release = workflow("release.yml");
    let uploads: Vec<&Value> = jobs(&release)
        .flat_map(|(_, job)| job["steps"].as_array().into_iter().flatten())
        .filter(|step| {
            step["uses"].as_str().is_some_and(|used| used.starts_with("actions/upload-artifact@"))
        })
        .collect();
    assert!(!uploads.is_empty());
    for step in uploads {
        assert_eq!(step["with"]["overwrite"], json!(true), "{step}");
    }
}

#[test]
fn the_required_check_covers_every_ci_job() {
    let ci = workflow("ci.yml");
    let gathered = &ci["jobs"]["ci-ok"];
    assert_eq!(gathered["if"], json!("always()"));
    let mut needed: Vec<&str> =
        gathered["needs"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    let mut others: Vec<&str> =
        jobs(&ci).map(|(name, _)| name.as_str()).filter(|name| *name != "ci-ok").collect();
    needed.sort_unstable();
    others.sort_unstable();
    assert_eq!(needed, others);
}

#[test]
fn a_later_push_does_not_drop_the_ci_run_of_an_earlier_commit() {
    let group = workflow("ci.yml")["concurrency"]["group"].clone();
    assert!(group.as_str().unwrap().contains("github.sha"), "{group}");
}

#[test]
fn a_tag_is_only_made_for_a_push_to_main_that_passed_ci() {
    let tagging = workflow("release-tag.yml");
    assert_eq!(
        tagging["on"],
        json!({ "workflow_run": {
            "workflows": [workflow("ci.yml")["name"]],
            "types": ["completed"],
            "branches": ["main"],
        } })
    );
    let condition = tagging["jobs"]["find"]["if"].as_str().unwrap();
    assert!(condition.contains("github.event.workflow_run.event == 'push'"), "{condition}");
    assert!(condition.contains("github.event.workflow_run.conclusion == 'success'"));
    assert!(run_scripts(&tagging).contains("docbinder-release -- tag --previous"));
}

#[test]
fn the_token_that_can_write_never_runs_code_from_the_repository() {
    let tagging = workflow("release-tag.yml");
    assert_eq!(tagging["permissions"], json!({ "contents": "read" }));
    assert!(tagging["jobs"]["find"]["permissions"].is_null());
    let create = &tagging["jobs"]["create"];
    assert_eq!(create["permissions"], json!({ "contents": "write", "actions": "write" }));
    for step in create["steps"].as_array().unwrap() {
        assert!(step["uses"].is_null(), "{step}");
        assert!(!step["run"].as_str().unwrap().contains("cargo"), "{step}");
    }
}

#[test]
fn the_new_tag_starts_the_release_because_its_creation_does_not() {
    let scripts = run_scripts(&workflow("release-tag.yml"));
    assert!(scripts.contains("gh workflow run release.yml"));
    assert!(scripts.contains("--ref \"$TAG\""));
    assert!(workflow("release.yml")["on"].as_object().unwrap().contains_key("workflow_dispatch"));
}

#[test]
fn a_release_started_by_hand_on_a_branch_is_refused() {
    let gate = workflow("release-gate.yml");
    for (name, job) in jobs(&gate) {
        assert_eq!(job["if"], json!("github.event_name != 'pull_request'"), "{name}");
    }
    assert!(run_scripts(&gate).contains("\"$GITHUB_REF_TYPE\" != tag"));
}

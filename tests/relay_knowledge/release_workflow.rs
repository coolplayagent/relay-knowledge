use serde_norway::Value;
use std::collections::BTreeSet;

fn prerequisites(job: &Value) -> BTreeSet<&str> {
    match &job["needs"] {
        Value::String(id) => BTreeSet::from([id.as_str()]),
        Value::Sequence(ids) => ids
            .iter()
            .map(|id| id.as_str().expect("workflow dependency name"))
            .collect(),
        value => panic!("expected explicit release dependencies, got {value:?}"),
    }
}

#[test]
fn release_checks_and_platform_builds_can_overlap_without_early_publication() {
    let workflow: Value =
        serde_norway::from_str(include_str!("../../.github/workflows/release.yml"))
            .expect("valid release workflow");
    let jobs = &workflow["jobs"];
    let inputs = BTreeSet::from(["preflight"]);
    assert_eq!(prerequisites(&jobs["verify"]), inputs);
    assert_eq!(prerequisites(&jobs["build"]), inputs);
    assert_eq!(
        prerequisites(&jobs["skill"]),
        BTreeSet::from(["preflight", "build"])
    );

    let mut prerequisites_to_publish = BTreeSet::from(["preflight", "verify", "build", "skill"]);
    assert_eq!(
        prerequisites(&jobs["publish-crate"]),
        prerequisites_to_publish
    );
    prerequisites_to_publish.insert("publish-crate");
    assert_eq!(prerequisites(&jobs["release"]), prerequisites_to_publish);
    assert_eq!(
        prerequisites(&jobs["publish-skill"]),
        BTreeSet::from(["preflight", "release"])
    );
    for id in ["publish-crate", "release", "publish-skill"] {
        let condition = jobs[id]["if"].as_str().expect("tag push condition");
        assert!(condition.contains("github.event_name == 'push'"), "{id}");
    }
    let release = jobs["release"]["if"].as_str().expect("release condition");
    for id in ["preflight", "verify", "build", "skill"] {
        assert!(release.contains(&format!("needs.{id}.result == 'success'")));
    }
    assert!(release.contains("!cancelled()"));
    assert!(release.contains(
        "needs.preflight.outputs.publish_crate == 'true' && needs.publish-crate.result == 'success'"
    ));
    assert!(release.contains(
        "needs.preflight.outputs.prerelease == 'true' && needs.publish-crate.result == 'skipped'"
    ));
}

#[test]
fn release_verifies_locked_sources_once_and_keeps_all_six_targets() {
    let workflow: Value =
        serde_norway::from_str(include_str!("../../.github/workflows/release.yml"))
            .expect("valid release workflow");
    assert_eq!(
        workflow["on"]["workflow_dispatch"]["inputs"]["dry_run_tag"]["default"],
        format!("v{}", env!("CARGO_PKG_VERSION"))
    );
    let jobs = &workflow["jobs"];
    let steps = jobs["verify"]["steps"]
        .as_sequence()
        .expect("verification steps");
    let commands: Vec<_> = steps
        .iter()
        .filter_map(|step| step["run"].as_str())
        .collect();
    assert_eq!(
        commands
            .iter()
            .copied()
            .filter(|command| command.contains("cargo publish"))
            .collect::<Vec<_>>(),
        ["cargo publish --dry-run --locked"]
    );
    for gate in [
        "cargo fmt --all -- --check",
        "cargo clippy --locked --all-targets --all-features -- -D warnings",
        "cargo test --locked --jobs 1 --all-targets --all-features",
        "cargo package --locked",
    ] {
        assert!(commands.contains(&gate), "missing quality gate {gate}");
    }
    let targets: BTreeSet<_> = jobs["build"]["strategy"]["matrix"]["include"]
        .as_sequence()
        .expect("platform matrix")
        .iter()
        .map(|entry| entry["target"].as_str().expect("target triple"))
        .collect();
    assert_eq!(
        targets,
        BTreeSet::from([
            "x86_64-unknown-linux-gnu",
            "aarch64-unknown-linux-gnu",
            "x86_64-apple-darwin",
            "aarch64-apple-darwin",
            "x86_64-pc-windows-msvc",
            "aarch64-pc-windows-msvc",
        ])
    );
}

#[test]
fn pages_retries_only_deploy_the_artifact_uploaded_in_the_current_attempt() {
    let workflow: Value = serde_norway::from_str(include_str!("../../.github/workflows/pages.yml"))
        .expect("valid Pages workflow");
    let deploy = &workflow["jobs"]["deploy"];
    let template = deploy["env"]["PAGES_ARTIFACT"]
        .as_str()
        .expect("attempt-specific artifact name");
    assert!(template.contains("${{ github.run_attempt }}"));
    let steps = deploy["steps"].as_sequence().expect("Pages steps");
    let upload = steps
        .iter()
        .position(|step| step["id"] == "upload")
        .expect("Pages upload step");
    let publish = steps
        .iter()
        .position(|step| step["id"] == "deployment")
        .expect("Pages deployment step");
    let name = "${{ env.PAGES_ARTIFACT }}";
    assert_eq!(steps[upload]["with"]["name"], name);
    assert_eq!(steps[publish]["with"]["artifact_name"], name);
    assert!(steps[upload + 1..publish].iter().any(|step| {
        step["env"]["UPLOAD_ID"] == "${{ steps.upload.outputs.artifact_id }}"
            && step["run"].as_str().is_some_and(|script| {
                script.contains("$UPLOAD_ID") && script.contains("$PAGES_ARTIFACT")
            })
    }));
}

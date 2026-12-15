use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::domain::CodeRepositoryRegistration;

use super::load_business_knowledge_projection;

#[test]
fn loads_only_route_authorized_glossary_from_fixed_commit() {
    let repository = git_repository(
        r#"schema_version: 1
map_version: 1
updated_at: "2026-08-26T00:00:00Z"
topics:
  - id: business-knowledge
    title: Business knowledge
    description: Authored glossary
sources:
  - id: repository-business-glossary
    topic: business-knowledge
    kind: file
    uri: .knowledge/business-glossary.yaml
    read_policy: direct
    write_policy: manual-review
    status: active
    version: 1
    source_scope: repo
routes:
  - topic: business-knowledge
    source_order:
      - repository-business-glossary
history:
  - version: 1
    action: map.init
    actor: test
    summary: Initialized business knowledge
"#,
        r#"schema_version: 1
domains:
  - id: sales
    name: Sales
  - id: support
    name: Support
terms:
  - id: conversion
    domain: sales
    canonical_name: Conversion
    definition: Completed purchase ratio
    aliases:
      - value: CVR
        kind: abbreviation
    mappings:
      - relation: represented_by
        target_kind: file
        target: src/sales.rs
  - id: conversion
    domain: support
    canonical_name: Conversion
    definition: Ticket converted to escalation
"#,
    );
    let commit = git(&repository, &["rev-parse", "HEAD"]);
    let registration = registration(&repository);

    let projection = load_business_knowledge_projection(&registration, "scope-1", &commit)
        .expect("projection should load");

    assert_eq!(projection.resolved_commit_sha, commit);
    assert_eq!(projection.sources.len(), 1);
    assert_eq!(projection.sources[0].glossary.terms.len(), 2);
    assert_eq!(
        projection.sources[0].glossary.terms[0].aliases[0].value,
        "CVR"
    );
}

#[test]
fn loads_the_canonical_glossary_uri_from_a_legacy_map_root() {
    let repository = TestRepository::new();
    fs::create_dir_all(repository.path().join(".knowledge")).expect("legacy root should create");
    fs::create_dir_all(repository.path().join("knowledge/glossary"))
        .expect("canonical glossary directory should create");
    fs::write(
        repository.path().join(".knowledge/knowledge-map.yaml"),
        r#"schema_version: 1
map_version: 1
updated_at: "2026-08-26T00:00:00Z"
topics:
  - id: business-knowledge
    title: Business knowledge
    description: Authored glossary
sources:
  - id: repository-business-glossary
    topic: business-knowledge
    kind: file
    uri: knowledge/glossary/business-glossary.yaml
    read_policy: direct
    write_policy: manual-review
    status: active
    version: 1
    source_scope: repo
routes:
  - topic: business-knowledge
    source_order: [repository-business-glossary]
history:
  - version: 1
    action: map.init
    actor: test
    summary: Initialized business knowledge
"#,
    )
    .expect("legacy map should write");
    fs::write(
        repository
            .path()
            .join("knowledge/glossary/business-glossary.yaml"),
        "schema_version: 1\ndomains: []\nterms: []\n",
    )
    .expect("canonical glossary should write");
    git(&repository, &["init"]);
    git(
        &repository,
        &["config", "user.email", "tests@example.invalid"],
    );
    git(
        &repository,
        &["config", "user.name", "Relay Knowledge Tests"],
    );
    git(&repository, &["add", "."]);
    git(
        &repository,
        &["commit", "-m", "Add legacy map with canonical glossary"],
    );
    let commit = git(&repository, &["rev-parse", "HEAD"]);

    let projection =
        load_business_knowledge_projection(&registration(&repository), "scope-1", &commit)
            .expect("canonical URI should remain readable from a legacy root");

    assert_eq!(projection.sources.len(), 1);
    assert_eq!(
        projection.sources[0].source_path,
        "knowledge/glossary/business-glossary.yaml"
    );
}

#[test]
fn ignores_ordinary_business_route_sources_when_projecting_glossaries() {
    let repository = git_repository(
        r#"schema_version: 1
map_version: 1
updated_at: "2026-08-26T00:00:00Z"
topics:
  - id: business-knowledge
    title: Business knowledge
    description: Authored glossary
sources:
  - id: business-notes
    topic: business-knowledge
    kind: doc
    uri: docs/business-notes.md
    read_policy: direct
    write_policy: manual-review
    status: active
    version: 1
    source_scope: repo
  - id: repository-business-glossary
    topic: business-knowledge
    kind: file
    uri: .knowledge/business-glossary.yaml
    read_policy: direct
    write_policy: manual-review
    status: active
    version: 1
    source_scope: repo
routes:
  - topic: business-knowledge
    source_order: [business-notes, repository-business-glossary]
history:
  - version: 1
    action: map.init
    actor: test
    summary: Initialized business knowledge
"#,
        "schema_version: 1\ndomains: []\nterms: []\n",
    );
    let commit = git(&repository, &["rev-parse", "HEAD"]);

    let projection =
        load_business_knowledge_projection(&registration(&repository), "scope-1", &commit)
            .expect("ordinary business sources should not block glossary projection");

    assert_eq!(projection.sources.len(), 1);
    assert_eq!(
        projection.sources[0].source_id,
        "repository-business-glossary"
    );
    assert_eq!(projection.sources[0].authority_rank, 0);
}

#[test]
fn rejects_route_path_escape_before_reading_source() {
    let repository = git_repository(
        r#"schema_version: 1
map_version: 1
updated_at: "2026-08-26T00:00:00Z"
topics:
  - id: business-knowledge
    title: Business knowledge
    description: Authored glossary
sources:
  - id: repository-business-glossary
    topic: business-knowledge
    kind: file
    uri: ../business-glossary.yaml
    read_policy: direct
    write_policy: manual-review
    status: active
    version: 1
    source_scope: repo
routes:
  - topic: business-knowledge
    source_order: [repository-business-glossary]
history:
  - version: 1
    action: map.init
    actor: test
    summary: Initialized business knowledge
"#,
        "schema_version: 1\ndomains: []\nterms: []\n",
    );
    let commit = git(&repository, &["rev-parse", "HEAD"]);

    let error = load_business_knowledge_projection(&registration(&repository), "scope-1", &commit)
        .expect_err("unsafe source must fail");

    let message = error.to_string();
    assert!(message.contains("reserved source 'repository-business-glossary'"));
    assert!(message.contains("uri 'knowledge/glossary/business-glossary.yaml'"));
}

#[test]
fn rejects_a_v4_reserved_glossary_source_with_a_noncanonical_uri() {
    let repository = TestRepository::new();
    fs::create_dir_all(repository.path().join("knowledge/topics"))
        .expect("topic directory should create");
    fs::create_dir_all(repository.path().join("docs")).expect("docs directory should create");
    fs::write(
        repository.path().join("docs/glossary.yaml"),
        "schema_version: 1\ndomains: []\nterms: []\n",
    )
    .expect("noncanonical glossary should write");
    let shard = business_shard("docs/glossary.yaml");
    let digest = super::sha256(shard.as_bytes());
    let shard_ref = format!("topics/topic-business-knowledge-{digest}.yaml");
    let manifest = format!(
        "schema_version: 4\nmap_version: 1\nupdated_at: unix:1\ntopics:\n  - id: business-knowledge\n    title: Business knowledge\n    description: Authored glossary\n    source_ids: [repository-business-glossary]\n    ref: {shard_ref}\n    digest: {digest}\nhistory:\n  omitted_through: 0\n  recent: []\n"
    );
    fs::write(
        repository.path().join("knowledge/knowledge-map.yaml"),
        manifest,
    )
    .expect("v4 manifest should write");
    fs::write(repository.path().join("knowledge").join(&shard_ref), &shard)
        .expect("v4 topic shard should write");
    git(&repository, &["init"]);
    git(
        &repository,
        &["config", "user.email", "tests@example.invalid"],
    );
    git(
        &repository,
        &["config", "user.name", "Relay Knowledge Tests"],
    );
    git(&repository, &["add", "knowledge", "docs"]);
    git(
        &repository,
        &["commit", "-m", "Add noncanonical v4 business source"],
    );
    let commit = git(&repository, &["rev-parse", "HEAD"]);

    let error = load_business_knowledge_projection(&registration(&repository), "scope-1", &commit)
        .expect_err("v4 reserved glossary URI must remain canonical");

    assert!(
        error
            .to_string()
            .contains("uri 'knowledge/glossary/business-glossary.yaml'")
    );
}

#[test]
fn rejects_v2_route_with_a_dangling_non_glossary_source() {
    let repository = TestRepository::new();
    fs::create_dir_all(repository.path().join(".knowledge/topics"))
        .expect("topic directory should create");
    let shard = concat!(
        "schema_version: 2\n",
        "topic:\n",
        "  id: business-knowledge\n",
        "  title: Business knowledge\n",
        "  description: Authored glossary\n",
        "sources:\n",
        "  - id: repository-business-glossary\n",
        "    topic: business-knowledge\n",
        "    kind: file\n",
        "    uri: .knowledge/business-glossary.yaml\n",
        "    read_policy: direct\n",
        "    write_policy: manual-review\n",
        "    status: active\n",
        "    version: 1\n",
        "    source_scope: repo\n",
        "route:\n",
        "  topic: business-knowledge\n",
        "  source_order: [missing-source, repository-business-glossary]\n",
    );
    let digest = super::sha256(shard.as_bytes());
    let shard_ref = format!("topics/topic-business-knowledge-{digest}.yaml");
    let manifest = format!(
        "schema_version: 2\nmap_version: 1\nupdated_at: unix:1\ntopics:\n  - id: business-knowledge\n    title: Business knowledge\n    description: Authored glossary\n    source_ids: [repository-business-glossary]\n    ref: {shard_ref}\n    digest: {digest}\nhistory:\n  recent: []\n  archived_through: 0\n"
    );
    fs::write(
        repository.path().join(".knowledge/knowledge-map.yaml"),
        manifest,
    )
    .expect("manifest should write");
    fs::write(repository.path().join(".knowledge").join(&shard_ref), shard)
        .expect("topic shard should write");
    git(&repository, &["init"]);
    git(
        &repository,
        &["config", "user.email", "tests@example.invalid"],
    );
    git(
        &repository,
        &["config", "user.name", "Relay Knowledge Tests"],
    );
    git(&repository, &["add", ".knowledge"]);
    git(
        &repository,
        &["commit", "-m", "Add malformed business route"],
    );
    let commit = git(&repository, &["rev-parse", "HEAD"]);

    let error = load_business_knowledge_projection(&registration(&repository), "scope-1", &commit)
        .expect_err("a dangling v2 route source must fail before filtering");

    assert!(error.to_string().contains("has an invalid route"));
}

#[test]
fn rejects_v2_business_route_that_omits_the_reserved_glossary_source() {
    let repository = TestRepository::new();
    fs::create_dir_all(repository.path().join(".knowledge/topics"))
        .expect("topic directory should create");
    let shard = concat!(
        "schema_version: 2\n",
        "topic:\n",
        "  id: business-knowledge\n",
        "  title: Business knowledge\n",
        "  description: Authored glossary\n",
        "sources:\n",
        "  - id: business-notes\n",
        "    topic: business-knowledge\n",
        "    kind: file\n",
        "    uri: docs/business-notes.md\n",
        "    read_policy: direct\n",
        "    write_policy: manual-review\n",
        "    status: active\n",
        "    version: 1\n",
        "    source_scope: repo\n",
        "route:\n",
        "  topic: business-knowledge\n",
        "  source_order: [business-notes]\n",
    );
    let digest = super::sha256(shard.as_bytes());
    let shard_ref = format!("topics/topic-business-knowledge-{digest}.yaml");
    let manifest = format!(
        "schema_version: 2\nmap_version: 1\nupdated_at: unix:1\ntopics:\n  - id: business-knowledge\n    title: Business knowledge\n    description: Authored glossary\n    source_ids: [business-notes]\n    ref: {shard_ref}\n    digest: {digest}\nhistory:\n  recent: []\n  archived_through: 0\n"
    );
    fs::write(
        repository.path().join(".knowledge/knowledge-map.yaml"),
        manifest,
    )
    .expect("manifest should write");
    fs::write(repository.path().join(".knowledge").join(&shard_ref), shard)
        .expect("topic shard should write");
    git(&repository, &["init"]);
    git(
        &repository,
        &["config", "user.email", "tests@example.invalid"],
    );
    git(
        &repository,
        &["config", "user.name", "Relay Knowledge Tests"],
    );
    git(&repository, &["add", ".knowledge"]);
    git(
        &repository,
        &[
            "commit",
            "-m",
            "Add business route without reserved glossary",
        ],
    );
    let commit = git(&repository, &["rev-parse", "HEAD"]);

    let error = load_business_knowledge_projection(&registration(&repository), "scope-1", &commit)
        .expect_err("a v2 business route without the reserved glossary must fail");

    assert!(
        error
            .to_string()
            .contains("must include reserved source 'repository-business-glossary'")
    );
}

fn git_repository(map: &str, glossary: &str) -> TestRepository {
    let repository = TestRepository::new();
    fs::create_dir_all(repository.path().join(".knowledge")).expect("knowledge directory");
    fs::write(repository.path().join(".knowledge/knowledge-map.yaml"), map).expect("write map");
    fs::write(
        repository.path().join(".knowledge/business-glossary.yaml"),
        glossary,
    )
    .expect("write glossary");
    git(&repository, &["init"]);
    git(
        &repository,
        &["config", "user.email", "tests@example.invalid"],
    );
    git(
        &repository,
        &["config", "user.name", "Relay Knowledge Tests"],
    );
    git(&repository, &["add", ".knowledge"]);
    git(&repository, &["commit", "-m", "Add business knowledge"]);
    repository
}

fn registration(repository: &TestRepository) -> CodeRepositoryRegistration {
    CodeRepositoryRegistration::new(
        "repository-1",
        "fixture",
        repository.path().to_string_lossy(),
        Vec::new(),
        Vec::new(),
    )
    .expect("registration")
}

fn git(repository: &TestRepository, arguments: &[&str]) -> String {
    git_path(repository.path(), arguments)
}

struct TestRepository(PathBuf);

impl TestRepository {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "relay-knowledge-business-glossary-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("temporary repository");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestRepository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn git_path(repository: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(repository)
        .output()
        .expect("git command");
    assert!(
        output.status.success(),
        "git {:?} failed: {}",
        arguments,
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("UTF-8 git output")
        .trim()
        .to_owned()
}

fn business_shard(uri: &str) -> String {
    concat!(
        "schema_version: 4\n",
        "topic:\n",
        "  id: business-knowledge\n",
        "  title: Business knowledge\n",
        "  description: Authored glossary\n",
        "sources:\n",
        "  - id: repository-business-glossary\n",
        "    topic: business-knowledge\n",
        "    kind: file\n",
        "    uri: docs/glossary.yaml\n",
        "    read_policy: direct\n",
        "    write_policy: manual-review\n",
        "    status: active\n",
        "    version: 1\n",
        "    source_scope: repo\n",
        "route:\n",
        "  topic: business-knowledge\n",
        "  source_order: [repository-business-glossary]\n",
    )
    .replace("docs/glossary.yaml", uri)
}

#[test]
fn only_a_reviewed_bundle_owner_can_supply_a_snapshot_bound_glossary() {
    let repository = TestRepository::new();
    let root = repository.path().join("knowledge");
    fs::create_dir_all(root.join("topics")).unwrap();
    fs::create_dir_all(root.join("operations/terms")).unwrap();
    fs::write(root.join("operations/index.md"), "# Operations").unwrap();
    let uri = "knowledge/operations/terms/business-glossary.yaml";
    let shard = business_shard(uri);
    let digest = super::sha256(shard.as_bytes());
    let shard_ref = format!("topics/topic-business-knowledge-{digest}.yaml");
    fs::write(root.join(&shard_ref), &shard).unwrap();
    let manifest = format!(
        r#"schema_version: 4
artifact_kind: map
map_type: knowledge
directories:
  - directory: operations
    purpose: Reviewed operational terms
    content_scope: [knowledge/operations/**]
    key_files: [knowledge/operations/index.md]
    load_hint: task_match
    relations: []
    update_rule: reviewed
topics:
  - id: business-knowledge
    title: Business knowledge
    description: Authored glossary
    source_ids: [repository-business-glossary]
    ref: {shard_ref}
    digest: {digest}
"#
    );
    let manifest_path = root.join("knowledge-map.yaml");
    fs::write(&manifest_path, &manifest).unwrap();
    fs::write(
        repository.path().join(uri),
        "schema_version: 1\ndomains: [{id: ops, name: Operations}]\nterms: []\n",
    )
    .unwrap();
    git(&repository, &["init"]);
    git(
        &repository,
        &["config", "user.email", "test@example.invalid"],
    );
    git(&repository, &["config", "user.name", "Test"]);
    git(&repository, &["add", "knowledge"]);
    git(&repository, &["commit", "-m", "Declare bundle"]);
    let commit = git(&repository, &["rev-parse", "HEAD"]);
    fs::write(repository.path().join(uri), "invalid").unwrap();
    let loaded =
        load_business_knowledge_projection(&registration(&repository), "snapshot", &commit)
            .unwrap();
    assert_eq!(loaded.sources.len(), 1);
    assert_eq!(loaded.sources[0].source_path, uri);
    assert_eq!(loaded.sources[0].glossary.domains[0].id, "ops");
    fs::write(&manifest_path, manifest.replace("operations", "operation")).unwrap();
    git(&repository, &["add", "knowledge/knowledge-map.yaml"]);
    git(&repository, &["commit", "-m", "Move owner only"]);
    let mismatch = git(&repository, &["rev-parse", "HEAD"]);
    let error = load_business_knowledge_projection(&registration(&repository), "moved", &mismatch)
        .unwrap_err();
    assert!(error.to_string().contains("reviewed bundle"), "{error}");
}

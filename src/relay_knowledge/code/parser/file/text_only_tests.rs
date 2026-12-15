//! Text-only topic extraction tests.

use crate::{
    code::SnapshotBuild,
    domain::{CodeIndexSnapshot, CodeParseStatus, CodeRepositoryRegistration},
};

use super::super::super::text::MAX_TEXT_FILE_BYTES;
use super::super::parse_indexed_file;

#[test]
fn oversized_markdown_text_only_files_keep_late_heading_symbols() {
    let padding = "x".repeat(MAX_TEXT_FILE_BYTES + 128);
    let source = format!("# Intro\n\n{padding}\n## Late Heading\n");
    let snapshot = parse_source_snapshot("docs/spec.md", source.as_bytes());

    assert_eq!(snapshot.files[0].parse_status, CodeParseStatus::TextOnly);
    assert!(
        snapshot
            .symbols
            .iter()
            .any(|symbol| symbol.kind == "heading" && symbol.name == "Late Heading")
    );
    assert!(
        !snapshot
            .chunks
            .iter()
            .any(|chunk| chunk.content.contains("Late Heading")),
        "late heading coverage must not rely on the truncated text chunk"
    );
}

#[test]
fn code_index_persistence_performance_suite_markdown_covers_links_beyond_the_lexical_window() {
    let source = format!(
        "---\ntype: Runbook\n---\n{}\n\n```md\n[skip](skip.md)\n```\n\n[late](late.md)\n",
        "言".repeat(MAX_TEXT_FILE_BYTES / 3 + 1)
    );
    let snapshot = parse_source_snapshot("docs/spec.md", source.as_bytes());
    let file = &snapshot.files[0];
    assert_eq!(file.parse_status, CodeParseStatus::TextOnly);
    assert_eq!(file.byte_len, source.len());
    assert!(file.degraded_reason.as_deref().unwrap().contains("budget"));
    assert!(
        snapshot
            .chunks
            .iter()
            .all(|c| !c.content.contains("late.md"))
    );
    let facts: serde_json::Value =
        serde_json::from_str(file.okf_projection_v1.as_deref().unwrap()).unwrap();
    assert_eq!(facts["links"], serde_json::json!(["late.md"]));
    assert_eq!(facts["truncated"], false);
}

#[test]
fn incomplete_or_lossy_markdown_cannot_publish_a_prefix_projection() {
    let invalid = b"---\ntype: Guide\n---\n[bad](\xff.md)";
    let snapshot = parse_source_snapshot("doc.md", invalid);
    assert_eq!(snapshot.files[0].parse_status, CodeParseStatus::TextOnly);
    assert!(snapshot.files[0].okf_projection_v1.is_none());
    let huge_header = format!(
        "---\ntype: Guide\n# {}\n---\n[target](late.md)",
        "x".repeat(MAX_TEXT_FILE_BYTES)
    );
    let snapshot = parse_source_snapshot("doc.md", huge_header.as_bytes());
    assert!(snapshot.files[0].okf_projection_v1.is_none());
    let limit = crate::domain::IndexedRepositoryGraphInput::MAX_DOCUMENT_BYTES;
    let mut oversized = b"---\ntype: Guide\n---\n".to_vec();
    oversized.resize(limit + 1, b' ');
    let snapshot = parse_source_snapshot("doc.md", &oversized);
    assert!(snapshot.files[0].okf_projection_v1.is_none());
    oversized.truncate(limit);
    let snapshot = parse_source_snapshot("doc.md", &oversized);
    assert!(snapshot.files[0].okf_projection_v1.is_some());
}

#[test]
fn oversized_knowledge_map_text_only_files_keep_late_topic_symbols() {
    let padding = "x".repeat(MAX_TEXT_FILE_BYTES + 128);
    let source = format!("schema_version: 1\ntopics:\n  # {padding}\n  - id: oversized-topic\n");
    let snapshot = parse_source_snapshot(".knowledge/knowledge-map.yaml", source.as_bytes());

    assert_eq!(snapshot.files[0].parse_status, CodeParseStatus::TextOnly);
    assert!(snapshot.symbols.iter().any(|symbol| {
        symbol.kind == "knowledge_map_topic" && symbol.name == "oversized-topic"
    }));
    assert!(
        !snapshot
            .chunks
            .iter()
            .any(|chunk| chunk.content.contains("oversized-topic")),
        "late topic coverage must not rely on the truncated text chunk"
    );
}

#[test]
fn oversized_knowledge_map_text_only_files_ignore_nested_sequence_ids() {
    let padding = "x".repeat(MAX_TEXT_FILE_BYTES + 128);
    let source = format!(
        "schema_version: 1\ntopics:\n  - id: real-topic\n    related:\n      # {padding}\n      - id: nested-topic\n"
    );
    let snapshot = parse_source_snapshot(".knowledge/knowledge-map.yaml", source.as_bytes());

    assert_eq!(snapshot.files[0].parse_status, CodeParseStatus::TextOnly);
    assert!(
        snapshot
            .symbols
            .iter()
            .any(|symbol| symbol.kind == "knowledge_map_topic" && symbol.name == "real-topic")
    );
    assert!(
        !snapshot
            .symbols
            .iter()
            .any(|symbol| symbol.kind == "knowledge_map_topic" && symbol.name == "nested-topic")
    );
}

#[test]
fn text_only_topic_scan_preserves_valid_lines_after_invalid_utf8() {
    let snapshot = parse_source_snapshot("docs/spec.md", b"\xFF\n## Late Heading\n");

    assert_eq!(snapshot.files[0].parse_status, CodeParseStatus::TextOnly);
    assert!(
        snapshot
            .symbols
            .iter()
            .any(|symbol| symbol.kind == "heading" && symbol.name == "Late Heading")
    );
}

#[test]
fn knowledge_map_scan_preserves_facts_after_an_invalid_utf8_line() {
    let snapshot = parse_source_snapshot(
        ".knowledge/knowledge-map.yaml",
        b"schema_version: 1\n# \xFF\ntopics:\n  - id: retained-topic\n",
    );

    assert!(
        snapshot.symbols.iter().any(|symbol| {
            symbol.kind == "knowledge_map_topic" && symbol.name == "retained-topic"
        })
    );
}

#[test]
fn knowledge_map_scan_isolates_a_syntactically_significant_invalid_utf8_line() {
    let snapshot = parse_source_snapshot(
        ".knowledge/knowledge-map.yaml",
        b"schema_version: 1\n\xFF: [\ntopics:\n  - id: retained-topic\n",
    );

    assert!(
        snapshot.symbols.iter().any(|symbol| {
            symbol.kind == "knowledge_map_topic" && symbol.name == "retained-topic"
        })
    );
}

fn parse_source_snapshot(path: &str, source: &[u8]) -> CodeIndexSnapshot {
    let registration =
        CodeRepositoryRegistration::new("repo", "alias", "/tmp/repo", Vec::new(), Vec::new())
            .expect("registration should validate");
    let mut build = SnapshotBuild::new(
        &registration,
        "commit".to_owned(),
        "tree".to_owned(),
        true,
        1,
        0,
    );
    parse_indexed_file(&mut build, path, source).expect("file should parse");
    build.finish()
}

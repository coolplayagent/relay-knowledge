use super::{
    IndexedRepositoryDocument, RepositoryGraphNeighborhoodRequest,
    okf::{MAX_CONCEPT_LINKS, MAX_CONCEPT_SOURCES, parse_concept},
    project_okf_neighborhood, selected_concepts,
};
use crate::domain::CodeRepositorySelector;
use std::collections::BTreeMap;

#[test]
fn projects_okf_sources_and_links_into_a_bounded_neighborhood() {
    let request = RepositoryGraphNeighborhoodRequest::new(
        CodeRepositorySelector::new(
            "stone-star",
            "0123456789012345678901234567890123456789",
            vec!["knowledge/investment-research".to_owned()],
            Vec::new(),
        )
        .expect("selector"),
        "knowledge/investment-research/rates.md",
        1,
        100,
        200,
    )
    .expect("request");
    let documents = vec![
        document(
            "knowledge/investment-research/rates.md",
            r#"---
type: Research Claim
title: 政策利率
status: stable
sources:
  - id: pbc
    resource: https://www.pbc.gov.cn/rates
    title: 中国人民银行政策利率
---

政策利率保持稳定。[^pbc]
参见[收益率曲线](curves.md)。

[^pbc]: 中国人民银行政策利率
"#,
        ),
        document(
            "knowledge/investment-research/curves.md",
            r#"---
type: Research Claim
title: 收益率曲线
status: draft
---

曲线概念。
"#,
        ),
    ];

    let graph = project_okf_neighborhood(&documents, &request).expect("neighborhood");

    assert_eq!(graph.nodes.len(), 3);
    assert!(graph.nodes.iter().any(|node| {
        node.kind == "okf_concept"
            && node.path.as_deref() == Some("knowledge/investment-research/rates.md")
            && node.details.get("status").map(String::as_str) == Some("stable")
    }));
    assert!(graph.nodes.iter().any(|node| {
        node.kind == "external_source"
            && node.resource.as_deref() == Some("https://www.pbc.gov.cn/rates")
    }));
    assert!(graph.edges.iter().any(|edge| edge.kind == "cites_source"));
    assert!(graph.edges.iter().any(|edge| edge.kind == "concept_link"));
    assert!(!graph.truncated);
}

#[test]
fn rejects_unbounded_or_out_of_scope_graph_requests() {
    let selector = CodeRepositorySelector::new(
        "stone-star",
        "HEAD",
        vec!["knowledge/investment-research".to_owned()],
        Vec::new(),
    )
    .expect("selector");

    assert!(
        RepositoryGraphNeighborhoodRequest::new(selector.clone(), "docs/outside.md", 1, 100, 200,)
            .is_err()
    );
    assert!(
        RepositoryGraphNeighborhoodRequest::new(
            selector,
            "knowledge/investment-research/rates.md",
            3,
            100,
            200,
        )
        .is_err()
    );
}

#[test]
fn root_scope_preserves_internal_external_and_unresolved_sources() {
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec![".".to_owned()]),
        "bundle/focus.md",
        1,
        100,
        200,
    )
    .expect("repository root is a valid scope");
    let documents = vec![
        document(
            "bundle/focus.md",
            r#"---
type: Research Claim
sources:
  - resource: ./relative.md
  - resource: /root-target.md
  - resource: https://example.com/evidence
  - resource: all rows in dataset alpha
  - resource: projects/acme/queries
  - resource: references/source.pdf
  - resource: ../../outside.md
---
"#,
        ),
        document("bundle/relative.md", "---\ntype: Research Claim\n---\n"),
        document("root-target.md", "---\ntype: Research Claim\n---\n"),
    ];

    let graph = project_okf_neighborhood(&documents, &request).expect("neighborhood");

    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == "okf_concept")
            .count(),
        3
    );
    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == "external_source")
            .count(),
        3
    );
    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == "unresolved_source")
            .count(),
        2
    );
    assert!(graph.edges.iter().any(|edge| {
        edge.kind == "cites_source" && edge.target == "okf-concept:bundle/relative.md"
    }));
    assert!(graph.edges.iter().any(|edge| {
        edge.kind == "cites_source" && edge.target == "okf-concept:root-target.md"
    }));
    assert!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind != "okf_concept")
            .all(|node| { graph.edges.iter().any(|edge| edge.target == node.id) })
    );
}

#[test]
fn selects_the_most_specific_matching_bundle_root() {
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec!["knowledge".to_owned(), "knowledge/bundle".to_owned()]),
        "knowledge/bundle/focus.md",
        1,
        100,
        200,
    )
    .expect("request");
    let documents = vec![
        document(
            "knowledge/bundle/focus.md",
            "---\ntype: Research Claim\nsources:\n  - resource: /target.md\n---\n",
        ),
        document(
            "knowledge/bundle/target.md",
            "---\ntype: Research Claim\n---\n",
        ),
        document("knowledge/target.md", "---\ntype: Research Claim\n---\n"),
    ];

    let graph = project_okf_neighborhood(&documents, &request).expect("neighborhood");

    assert!(
        graph
            .nodes
            .iter()
            .any(|node| { node.path.as_deref() == Some("knowledge/bundle/target.md") })
    );
    assert!(
        !graph
            .nodes
            .iter()
            .any(|node| node.path.as_deref() == Some("knowledge/target.md"))
    );
}

#[test]
fn node_limit_one_always_retains_the_focus_concept() {
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec!["knowledge".to_owned()]),
        "knowledge/z-focus.md",
        1,
        1,
        200,
    )
    .expect("request");
    let documents = vec![
        document(
            "knowledge/z-focus.md",
            "---\ntype: Research Claim\n---\n[neighbor](a-neighbor.md)\n",
        ),
        document(
            "knowledge/a-neighbor.md",
            "---\ntype: Research Claim\n---\n",
        ),
    ];

    let graph = project_okf_neighborhood(&documents, &request).expect("neighborhood");

    assert_eq!(graph.nodes.len(), 1);
    assert_eq!(graph.nodes[0].path.as_deref(), Some("knowledge/z-focus.md"));
    assert!(graph.edges.is_empty());
    assert!(graph.truncated);
}

#[test]
fn duplicate_source_ids_do_not_collapse_distinct_resources() {
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec![".".to_owned()]),
        "focus.md",
        1,
        100,
        200,
    )
    .expect("request");
    let documents = vec![document(
        "focus.md",
        r#"---
type: Research Claim
sources:
  - id: evidence
    resource: https://example.com/first
  - id: evidence
    resource: https://example.com/second
---
"#,
    )];

    let graph = project_okf_neighborhood(&documents, &request).expect("neighborhood");
    let source_edges = graph
        .edges
        .iter()
        .filter(|edge| edge.kind == "cites_source")
        .collect::<Vec<_>>();

    assert_eq!(source_edges.len(), 2);
    assert_ne!(source_edges[0].id, source_edges[1].id);
    assert_eq!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == "external_source")
            .count(),
        2
    );
    assert!(
        graph
            .nodes
            .iter()
            .filter(|node| node.kind == "external_source")
            .all(|node| { source_edges.iter().any(|edge| edge.target == node.id) })
    );
}

#[test]
fn concept_link_extraction_budget_marks_the_neighborhood_truncated() {
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec!["knowledge".to_owned()]),
        "knowledge/focus.md",
        1,
        100,
        200,
    )
    .expect("request");
    let body = (0..=MAX_CONCEPT_LINKS)
        .map(|index| format!("[concept {index}](concept-{index}.md)\n"))
        .collect::<String>();
    let documents = vec![document(
        "knowledge/focus.md",
        &format!("---\ntype: Research Claim\n---\n\n{body}"),
    )];

    let graph = project_okf_neighborhood(&documents, &request).expect("neighborhood");

    assert!(graph.truncated);
    assert_eq!(
        graph.nodes[0]
            .details
            .get("link_extraction_truncated")
            .map(String::as_str),
        Some("true")
    );
}

#[test]
fn omitted_reverse_link_from_an_unselected_concept_marks_truncation() {
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec!["knowledge".to_owned()]),
        "knowledge/focus.md",
        1,
        100,
        200,
    )
    .expect("request");
    let preceding_links = (0..MAX_CONCEPT_LINKS)
        .map(|index| format!("[concept {index}](concept-{index}.md)\n"))
        .collect::<String>();
    let documents = vec![
        document("knowledge/focus.md", "---\ntype: Research Claim\n---\n"),
        document(
            "knowledge/candidate.md",
            &format!("---\ntype: Research Claim\n---\n\n{preceding_links}[focus](focus.md)\n"),
        ),
    ];

    let graph = project_okf_neighborhood(&documents, &request).expect("neighborhood");

    assert_eq!(graph.nodes.len(), 1);
    assert!(graph.truncated);
}

#[test]
fn oversized_source_graph_bounds_parsing_selection_and_response_assembly() {
    let source_count = MAX_CONCEPT_SOURCES + 32;
    let sources = (0..source_count)
        .map(|index| format!("  - resource: ./target-{index:03}.md\n"))
        .collect::<String>();
    let mut documents = vec![document(
        "focus.md",
        &format!("---\ntype: Research Claim\nsources:\n{sources}---\n"),
    )];
    documents.extend((0..source_count).map(|index| {
        document(
            &format!("target-{index:03}.md"),
            "---\ntype: Research Claim\n---\n",
        )
    }));

    let concepts = documents
        .iter()
        .filter_map(|document| parse_concept(document, "."))
        .map(|concept| (concept.path.clone(), concept))
        .collect::<BTreeMap<_, _>>();
    let focus = &concepts["focus.md"];
    let selection = selected_concepts(&concepts, "focus.md", 1, 3);
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec![".".to_owned()]),
        "focus.md",
        1,
        3,
        2,
    )
    .expect("request");
    let graph = project_okf_neighborhood(&documents, &request).expect("neighborhood");

    assert_eq!(focus.sources.len(), MAX_CONCEPT_SOURCES);
    assert!(focus.truncated);
    assert_eq!(selection.paths.len(), 3);
    assert!(selection.truncated);
    assert_eq!(graph.nodes.len(), 3);
    assert_eq!(graph.edges.len(), 2);
    assert!(graph.truncated);
    assert_eq!(
        graph.nodes[0]
            .details
            .get("source_extraction_truncated")
            .map(String::as_str),
        Some("true")
    );
}

fn selector(path_filters: Vec<String>) -> CodeRepositorySelector {
    CodeRepositorySelector::new("stone-star", "HEAD", path_filters, Vec::new()).expect("selector")
}

fn document(path: &str, content: &str) -> IndexedRepositoryDocument {
    IndexedRepositoryDocument {
        path: path.to_owned(),
        language_id: "markdown".to_owned(),
        content: content.to_owned(),
    }
}

#[test]
fn tight_edges_keep_shortest_paths_with_backlinks_cycles_and_shared_citations() {
    let mut documents = vec![
        document(
            "kb/z.md",
            "---\ntype: Page\nsources: [{resource: https://example.org/x}]\n---\n[A](a.md)",
        ),
        document(
            "kb/a.md",
            "---\ntype: Page\nsources: [{resource: https://example.org/x}]\n---\n[Z](z.md) [self](a.md) [C](c.md)",
        ),
        document("kb/b.md", "---\ntype: Page\n---\n[Z](z.md) [A](a.md)"),
        document("kb/c.md", "---\ntype: Page\n---\n[B](b.md)"),
    ];
    for edge_limit in 1..=9 {
        let request = RepositoryGraphNeighborhoodRequest::new(
            selector(vec!["kb".into()]),
            "kb/z.md",
            2,
            100,
            edge_limit,
        )
        .unwrap();
        let graph = project_okf_neighborhood(&documents, &request).unwrap();
        documents.reverse();
        assert_eq!(
            graph,
            project_okf_neighborhood(&documents, &request).unwrap()
        );
        assert_eq!(graph.nodes.len(), 5.min(edge_limit + 1));
        assert_eq!(graph.edges.len(), 9.min(edge_limit));
        assert_eq!(graph.truncated, edge_limit < 9);
        let distance = graph
            .nodes
            .iter()
            .map(|node| {
                (
                    &node.id,
                    node.details["hop_distance"].parse::<u8>().unwrap(),
                )
            })
            .collect::<BTreeMap<_, _>>();
        assert_eq!(distance[&graph.nodes[0].id], 0);
        for node in &graph.nodes[1..] {
            assert!(
                graph.edges.iter().any(|edge| {
                    (edge.source == node.id && distance[&edge.target] + 1 == distance[&node.id])
                        || (edge.target == node.id
                            && distance[&edge.source] + 1 == distance[&node.id])
                }),
                "orphan {node:?}"
            );
        }
        if edge_limit >= 2 {
            assert!(
                graph.edges.iter().any(
                    |edge| edge.source.ends_with("kb/b.md") && edge.target.ends_with("kb/z.md")
                )
            );
        }
    }
}

#[test]
fn projected_facts_match_lossless_markdown_in_each_requested_bundle() {
    use super::{IndexedRepositoryGraphInput, index_okf_document};
    let documents = [
        document(
            "kb/a/focus.md",
            "\u{feff}---\r\ntype: Claim\r\ntitle: 结论\r\nsources: [{resource: /root.md, id: root}, {resource: https://example.org/source}]\r\n---\r\n[Primary](/root.md) [local][ref] [parent](../source.md)\n\n[ref]: detail%20page.md#text\n\n`[code](ignored.md)`\n\n~~~\n[code](ignored.md)\n~~~",
        ),
        document("kb/a/detail page.md", "---\ntype: Detail\n---\n"),
        document("kb/root.md", "---\ntype: Parent\n---\n"),
        document("kb/a/root.md", "---\ntype: Nested\n---\n"),
        document("kb/source.md", "---\ntype: Parent\n---\n"),
        document(
            "kb/a/inbound.md",
            "---\ntype: Evidence\n---\n[claim](focus.md)",
        ),
        document("kb/a/ignored.md", "---\ntype: Page\n---\n"),
        document("kb/a/plain.md", "no frontmatter"),
        document(
            "kb/a/index.md",
            "---\ntype: Index\n---\n[reserved](focus.md)",
        ),
        document(
            "kb/a/log.md",
            "---\ntype: Journal\n---\n[reserved](focus.md)",
        ),
        document("kb/a/invalid.md", "---\ntype: [broken\n---\n[x](focus.md)"),
    ];
    let facts = documents
        .iter()
        .map(|doc| {
            (
                doc.path.clone(),
                index_okf_document(&doc.path, &doc.content, None).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    for (paths, root) in [
        (vec!["kb".into()], "kb"),
        (vec!["kb".into(), "kb/a".into()], "kb/a"),
    ] {
        let request =
            RepositoryGraphNeighborhoodRequest::new(selector(paths), "kb/a/focus.md", 1, 100, 200)
                .unwrap();
        let graph = IndexedRepositoryGraphInput::Projections(facts.clone())
            .project(&request)
            .unwrap();
        let source = project_okf_neighborhood(&documents, &request).unwrap();
        assert_eq!(source, graph);
        let paths = graph
            .nodes
            .iter()
            .filter_map(|node| node.path.as_deref())
            .collect::<Vec<_>>();
        assert!(paths.contains(&format!("{root}/root.md").as_str()));
        assert!(paths.contains(&"kb/a/inbound.md"));
        assert!(paths.contains(&"kb/a/detail page.md"));
        assert_eq!(paths.contains(&"kb/source.md"), root == "kb");
        assert!(!paths.contains(&"kb/a/ignored.md"));
        assert!(!paths.contains(&"kb/a/log.md"));
        assert!(!paths.contains(&"kb/a/index.md"));
    }
}

#[test]
fn malformed_and_oversized_projection_facts_cannot_become_negative_evidence() {
    use super::{IndexedRepositoryGraphInput, MAX_OKF_PROJECTION_BYTES, index_okf_document};
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec!["kb".into()]),
        "kb/a.md",
        1,
        100,
        200,
    )
    .unwrap();
    let valid = index_okf_document("kb/a.md", "---\ntype: A\n---", None).unwrap();
    assert_eq!(
        index_okf_document("kb/b.md", "text", None).as_deref(),
        Some("null")
    );
    for bad in ["{".to_owned(), r#"{"details":{},"sources":[],"links":[],"truncated":false}"#.into(),
        " ".repeat(MAX_OKF_PROJECTION_BYTES + 1),
        serde_json::json!({"details":{"type":"Claim"},"sources":[],"links":vec!["a.md"; MAX_CONCEPT_LINKS+1],"truncated":false}).to_string(),
        serde_json::json!({"details":{"type":"Claim"},"sources":[{"resource":"","title":"bad"}],"links":[],"truncated":false}).to_string()
    ] {
        let rows = vec![("kb/a.md".to_owned(),valid.clone()),("kb/b.md".to_owned(),bad)];
        let error = IndexedRepositoryGraphInput::Projections(rows).project(&request).unwrap_err();
        assert!(error.to_string().contains("kb/b.md"), "{error}");
    }
}

#[test]
fn reused_blocks_preserve_source_only_link_semantics_including_header_boundaries() {
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_md::LANGUAGE.into())
        .unwrap();
    for header in [
        "---\ntype: Page\ntitle: '[skip](bad.md)'\n---\n",
        "\u{feff}---\r\ntype: Page\r\n---\r\n",
    ] {
        for body in [
            "[a](ok.md)",
            "\n## Heading\n\nSee [more][r].\n\n[r]: detail.md",
            "~~~\n[a](code.md)\n~~~",
            "---\n[secondary](meta.md)\n---\n[b](body.md)",
            "+++\n[a](meta.md)\n+++\n",
            "| Data |\n| --- |\n| [a](ok.md) |",
            "No links",
        ] {
            let content = format!("{header}{body}");
            let tree = parser.parse(&content, None).unwrap();
            let encoded =
                super::index_okf_document("bundle/claim.md", &content, Some(&tree)).unwrap();
            let baseline = super::index_okf_document("bundle/claim.md", &content, None).unwrap();
            assert_eq!(encoded, baseline, "{content}");
            let facts: serde_json::Value = serde_json::from_str(&encoded).unwrap();
            assert!(
                !facts["links"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|item| item == "bad.md")
            );
        }
    }
}

#[test]
fn bundle_root_and_resolved_relationship_budgets_apply_to_both_inputs() {
    use super::{ConceptBundle, IndexedRepositoryGraphInput, MAX_RESOLVED_RELATIONSHIP_BYTES};
    let request = RepositoryGraphNeighborhoodRequest::new(
        selector(vec!["./kb//nested/".into(), "./".into()]),
        "kb/nested/focus.md",
        1,
        10,
        9,
    )
    .unwrap();
    assert_eq!(request.bundle_root().unwrap(), "kb/nested");
    for paths in [
        vec!["kb/../kb".into()],
        vec!["a".repeat(4097)],
        (0..=IndexedRepositoryGraphInput::MAX_PATH_FILTERS)
            .map(|i| format!("kb/{i}"))
            .collect(),
    ] {
        assert!(
            RepositoryGraphNeighborhoodRequest::new(selector(paths), "kb/2/page.md", 1, 10, 9)
                .is_err()
        );
    }
    let mut bundle = ConceptBundle::default();
    assert!(bundle.admits(&"x".repeat(4097), ".").is_err());
    assert!(!bundle.admits("kb/index.md", "kb").unwrap());
    let doc = document("kb/nested/focus.md", "---\ntype: A\n---\n[page](page.md)");
    let concept = parse_concept(&doc, "kb/nested").unwrap();
    let reference_cost = size_of::<String>() + "kb/nested/page.md".len();
    bundle.relationship_bytes = MAX_RESOLVED_RELATIONSHIP_BYTES - reference_cost;
    bundle.insert(concept).unwrap();
    assert!(bundle.admits(&doc.path, "kb/nested").is_err());
    let next = document(
        "kb/nested/second.md",
        "---\ntype: B\nsources:\n  - resource: page.md\n---\n",
    );
    let error = bundle
        .insert(parse_concept(&next, "kb/nested").unwrap())
        .unwrap_err();
    assert!(error.to_string().contains("relationship byte budget"));
    assert_eq!(bundle.concepts.len(), 1);
}

#[test]
fn direct_and_deserialized_graph_reads_recheck_traversal_limits_and_roots() {
    use super::IndexedRepositoryGraphInput;
    let valid = RepositoryGraphNeighborhoodRequest::new(
        selector(vec!["x".into(), ".".into()]),
        "x/focus.md",
        1,
        100,
        200,
    )
    .unwrap();
    assert_eq!(valid.bundle_root().unwrap(), "x");
    let doc = document("x/focus.md", "---\ntype: A\n---\n");
    let encoded = super::index_okf_document(&doc.path, &doc.content, None).unwrap();
    for (pointer, value) in [
        ("/depth", serde_json::json!(0)),
        ("/node_limit", serde_json::json!(usize::MAX)),
        ("/edge_limit", serde_json::json!(usize::MAX)),
        ("/focus_path", serde_json::json!("x/../other.md")),
        ("/repository/path_filters", serde_json::json!(["x/", "."])),
        ("/repository/path_filters", serde_json::json!(["other"])),
        ("/repository/language_filters", serde_json::json!(["rust"])),
    ] {
        let mut wire = serde_json::to_value(&valid).unwrap();
        *wire.pointer_mut(pointer).unwrap() = value;
        let request = serde_json::from_value(wire).unwrap();
        assert!(
            project_okf_neighborhood(std::slice::from_ref(&doc), &request).is_err(),
            "{pointer}"
        );
        let projected =
            IndexedRepositoryGraphInput::Projections(vec![(doc.path.clone(), encoded.clone())]);
        assert!(projected.project(&request).is_err(), "{pointer}");
    }
    let mut modified = valid;
    modified.node_limit = 0;
    assert!(project_okf_neighborhood(&[doc], &modified).is_err());
}

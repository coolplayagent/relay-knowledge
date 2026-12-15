use super::*;

#[test]
fn local_targets_normalize_wrappers_escapes_queries_and_percent_encoding() {
    assert_eq!(
        local_markdown_target("<docs/My%20Guide.md?view=full#intro>"),
        Some("docs/My Guide.md".to_owned())
    );
    assert_eq!(
        local_markdown_target(r"docs/name\#part.md"),
        Some("docs/name#part.md".to_owned())
    );
}

#[test]
fn local_targets_reject_fragments_protocol_relative_and_uri_schemes() {
    for target in [
        "",
        "#section",
        "//cdn.example.test/file.md",
        "https://example.test/file.md",
        "mailto:user@example.test",
        "https%3A%2F%2Fexample.test/file.md",
        "%2f%2fcdn.example.test/file.md",
        "%00.md",
    ] {
        assert_eq!(local_markdown_target(target), None);
    }
}

#[test]
fn reparsing_amounts_preserves_inline_ranges_in_the_original_utf8_document() {
    let source = "Intro\n\n价格 $3 [page](docs/price.md) then $8\n";
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_md::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let start = source.find("价格").unwrap();
    let inline = tree
        .root_node()
        .named_descendant_for_byte_range(start, source.len() - 1)
        .unwrap();
    assert_eq!(inline.kind(), "inline");
    let result = imports(source, inline);
    assert_eq!(result.len(), 1);
    let (target, range) = &result[0];
    assert_eq!(target, "docs/price.md");
    assert_eq!(&source[range.byte_start..range.byte_end], target);
    assert_eq!((range.line_start, range.line_end), (3, 3));
}

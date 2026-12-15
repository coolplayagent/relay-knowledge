use super::{
    CodeQueryKind, CodeRepositorySelector, CodeRetrievalRequest, FreshnessPolicy,
    parse_field_qualifiers,
};

#[test]
fn rust_member_queries_require_a_specific_language_type_and_member() {
    for kind in [
        CodeQueryKind::Symbol,
        CodeQueryKind::Definition,
        CodeQueryKind::Hybrid,
        CodeQueryKind::Callers,
    ] {
        for (query, languages, exact) in [
            ("lang:rust path:transport Frame2::open_stream", vec![], true),
            ("Frame2::open_stream", vec!["rust".to_owned()], true),
            ("Frame2::open_stream", vec![], false),
            ("lang:rust,cpp Frame2::open_stream", vec![], false),
            ("lang:python Frame2::open_stream", vec![], false),
            ("lang:rust Frame2.open_stream", vec![], false),
            ("lang:rust Self::open_stream", vec![], false),
            ("lang:rust module::open_stream", vec![], false),
            ("lang:rust crate::Frame2::open_stream", vec![], false),
            ("lang:rust Frame2::open_stream::nested", vec![], false),
            ("lang:rust Frame2::", vec![], false),
            ("lang:rust Frame2::open_stream extra", vec![], false),
            ("lang:rust Frame-2::open_stream", vec![], false),
        ] {
            let selector =
                CodeRepositorySelector::new("repo", "commit", vec![], languages).unwrap();
            let request =
                CodeRetrievalRequest::new(query, selector, kind, 1, FreshnessPolicy::AllowStale)
                    .unwrap();
            let expected = (exact
                && matches!(kind, CodeQueryKind::Symbol | CodeQueryKind::Definition))
            .then_some(("Frame2", "open_stream"));
            assert_eq!(request.rust_type_member(), expected, "{kind:?} {query}");
        }
    }
}

#[test]
fn field_qualifiers_strip_known_tags_and_keep_search_text() {
    let parsed = parse_field_qualifiers(
        "kind:function,method lang:rust path:storage name:query search_code",
    )
    .unwrap();

    assert_eq!(parsed.search_text, "search_code");
    assert_eq!(parsed.kind_filters, ["function", "method"]);
    assert_eq!(parsed.language_filters, ["rust"]);
    assert_eq!(parsed.path_substrings, ["storage"]);
    assert_eq!(parsed.name_substrings, ["query"]);
}

#[test]
fn field_qualifiers_keep_unknown_tags_as_plain_text() {
    let parsed = parse_field_qualifiers("owner:runtime lang:rust refresh").unwrap();

    assert_eq!(parsed.search_text, "owner:runtime refresh");
    assert_eq!(parsed.language_filters, ["rust"]);
}

#[test]
fn field_qualifiers_keep_double_colon_paths_as_plain_text() {
    let parsed =
        parse_field_qualifiers("path:storage path::normalize_filter name::Worker").unwrap();

    assert_eq!(parsed.search_text, "path::normalize_filter name::Worker");
    assert_eq!(parsed.path_substrings, ["storage"]);
    assert!(parsed.name_substrings.is_empty());
}

#[test]
fn retrieval_request_carries_inline_filters_from_query_text() {
    let request = CodeRetrievalRequest::new(
        "language:Rust kind:Function path:storage name:query search_code",
        CodeRepositorySelector::new("repo", "HEAD", Vec::new(), Vec::new())
            .expect("selector validates"),
        CodeQueryKind::Hybrid,
        10,
        FreshnessPolicy::AllowStale,
    )
    .expect("request validates");

    assert_eq!(request.query, "search_code");
    assert_eq!(request.query_language_filters, ["rust"]);
    assert_eq!(request.query_kind_filters, ["function"]);
    assert_eq!(request.query_path_substrings, ["storage"]);
    assert_eq!(request.query_name_substrings, ["query"]);
}

#[test]
fn serialized_qualifiers_survive_validation_without_widening_the_query() {
    let raw = "kind:Method,Function lang:Rust path:Src name:Thing Thing::start";
    let mut expected = CodeRetrievalRequest::new(
        raw,
        CodeRepositorySelector::new(
            "repo",
            "HEAD",
            vec!["Src/file.rs".into()],
            vec!["rust".into(), "python".into()],
        )
        .unwrap(),
        CodeQueryKind::Definition,
        4,
        FreshnessPolicy::WaitUntilFresh,
    )
    .unwrap();
    expected.exclude_generated = true;
    let bytes = serde_json::to_vec(&expected).unwrap();
    let mut typed: CodeRetrievalRequest = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(typed.clone().revalidate().unwrap(), expected);
    typed.query = raw.to_owned();
    typed.query_kind_filters = vec!["Function".into(), "METHOD".into(), "function".into()];
    typed.query_language_filters = vec!["RUST".into()];
    assert_eq!(typed.clone().revalidate().unwrap(), expected);
    for raw in [
        "kind:method Thing::start",
        "lang:rust,python Thing::start",
        "path:src Thing::start",
        "name:Other Thing::start",
    ] {
        typed.query = raw.to_owned();
        let error = typed.clone().revalidate().unwrap_err();
        assert!(error.to_string().contains("conflicts"), "{raw}");
    }
    typed.query = "lang:Rust Thing::start".into();
    typed.query_kind_filters = expected.query_kind_filters.clone();
    assert_eq!(typed.clone().revalidate().unwrap(), expected);
    typed.query_path_substrings = vec![" ".into()];
    assert!(typed.revalidate().is_err());
    expected.query_language_filters = vec!["__RELAY_PRIVATE".into()];
    assert!(expected.revalidate().is_err());
}

#[test]
fn filter_limits_apply_before_storage_to_inline_and_structured_requests() {
    let make = |query: &str| {
        CodeRetrievalRequest::new(
            query,
            CodeRepositorySelector::new("repo", "HEAD", vec![], vec![]).unwrap(),
            CodeQueryKind::Symbol,
            1,
            FreshnessPolicy::AllowStale,
        )
    };
    let values = (0..256).map(|n| n.to_string()).collect::<Vec<_>>();
    let exact = "é".repeat(8192);
    for label in ["kind", "lang", "path", "name"] {
        let query = format!("{label}:{} start", values.join(","));
        let parsed = make(&query).unwrap();
        assert_eq!(parsed.clone().revalidate().unwrap(), parsed);
        assert!(make(&format!("{query} {label}:extra")).is_err());
        assert!(make(&format!("{label}:{exact} start")).is_ok());
        assert!(make(&format!("{label}:{exact}x start")).is_err());
    }
    let mut structured = make("start").unwrap();
    structured.query_path_substrings = values;
    structured.query_path_substrings.push("extra".into());
    assert!(structured.clone().revalidate().is_err());
    structured.query_path_substrings.clear();
    structured.query_name_substrings = vec![exact, "x".into()];
    assert!(structured.revalidate().is_err());
    let only_tags = make("path:src kind:function").unwrap();
    assert_eq!(only_tags.clone().revalidate().unwrap(), only_tags);
}

#[test]
fn retrieval_request_rejects_unbounded_limits() {
    let selector = CodeRepositorySelector::new("repo", "HEAD", Vec::new(), Vec::new())
        .expect("selector should validate");
    let error = CodeRetrievalRequest::new(
        "symbol",
        selector,
        CodeQueryKind::Hybrid,
        51,
        FreshnessPolicy::AllowStale,
    )
    .expect_err("large limit should fail");

    assert_eq!(error.field, "limit");
}

use super::*;
use crate::domain::{CodeRepositorySelector, FreshnessPolicy};
use crate::storage::sqlite::code::query::api_identities::hybrid_api_symbol_identities;

#[test]
fn api_dense_hybrid_query_skips_broad_symbol_fts_when_identities_cover() {
    let request = make_request(
        "worker.New RegisterWorkflow RegisterActivity InterruptCh task queue",
        CodeQueryKind::Hybrid,
    );
    let identities = hybrid_api_symbol_identities(&request.query, &request);
    let rows = ApiIdentityRows {
        rows: Vec::new(),
        matched_identity_count: identities.len(),
        saturated: false,
    };

    assert!(api_identity_rows_can_answer_without_fts(
        &request,
        &identities,
        &rows
    ));
}

#[test]
fn api_dense_symbol_query_still_requires_closed_identity_terms() {
    let request = make_request(
        "worker.New RegisterWorkflow RegisterActivity InterruptCh task queue",
        CodeQueryKind::Symbol,
    );
    let identities = hybrid_api_symbol_identities(&request.query, &request);
    let rows = ApiIdentityRows {
        rows: Vec::new(),
        matched_identity_count: identities.len(),
        saturated: false,
    };

    assert!(!api_identity_rows_can_answer_without_fts(
        &request,
        &identities,
        &rows
    ));

    let closed_request = make_request(
        "worker.New RegisterWorkflow RegisterActivity InterruptCh",
        CodeQueryKind::Symbol,
    );
    let closed_identities = hybrid_api_symbol_identities(&closed_request.query, &closed_request);
    let closed_rows = ApiIdentityRows {
        rows: Vec::new(),
        matched_identity_count: closed_identities.len(),
        saturated: false,
    };

    assert!(api_identity_rows_can_answer_without_fts(
        &closed_request,
        &closed_identities,
        &closed_rows
    ));
}

#[test]
fn api_dense_hybrid_query_keeps_broad_symbol_fts_for_incomplete_identity_lookup() {
    let request = make_request(
        "worker.New RegisterWorkflow RegisterActivity InterruptCh task queue",
        CodeQueryKind::Hybrid,
    );
    let identities = hybrid_api_symbol_identities(&request.query, &request);
    for rows in [
        ApiIdentityRows {
            rows: Vec::new(),
            matched_identity_count: identities.len() - 1,
            saturated: false,
        },
        ApiIdentityRows {
            rows: Vec::new(),
            matched_identity_count: 0,
            saturated: false,
        },
        ApiIdentityRows {
            rows: Vec::new(),
            matched_identity_count: identities.len(),
            saturated: true,
        },
    ] {
        assert!(!api_identity_rows_can_answer_without_fts(
            &request,
            &identities,
            &rows
        ));
    }
}

#[test]
fn single_symbol_identity_miss_skips_broad_fts_for_exact_symbol_kinds() {
    let symbol = make_request("MissingPolicy", CodeQueryKind::Symbol);
    let definition = make_request("MissingPolicy", CodeQueryKind::Definition);
    let hybrid = make_request("MissingPolicy", CodeQueryKind::Hybrid);
    let multi_term = make_request("MissingPolicy handler", CodeQueryKind::Symbol);
    let lower = make_request("missingpolicy", CodeQueryKind::Symbol);
    let exact_identity =
        SymbolIdentityQuery::from_query("MissingPolicy").expect("identity should parse");
    let lower_identity =
        SymbolIdentityQuery::from_query("missingpolicy").expect("identity should parse");

    assert!(identity_miss_can_answer_without_fts(
        &symbol,
        false,
        &exact_identity
    ));
    assert!(identity_miss_can_answer_without_fts(
        &definition,
        false,
        &exact_identity
    ));
    assert!(!identity_miss_can_answer_without_fts(
        &symbol,
        true,
        &exact_identity
    ));
    assert!(!identity_miss_can_answer_without_fts(
        &hybrid,
        false,
        &exact_identity
    ));
    assert!(!identity_miss_can_answer_without_fts(
        &multi_term,
        false,
        &exact_identity
    ));
    assert!(!identity_miss_can_answer_without_fts(
        &lower,
        false,
        &lower_identity
    ));
}

#[test]
fn exact_typed_names_skip_fts_only_for_nonempty_complete_candidate_windows() {
    for name in ["BuildLayer", "run_action"] {
        let identity = SymbolIdentityQuery::from_query(name).unwrap();
        for kind in [CodeQueryKind::Symbol, CodeQueryKind::Definition] {
            let request = make_request(name, kind);
            let hits = request.limit + 1;
            assert!(identity_hits_can_answer_without_fts(
                &request, &identity, hits, false
            ));
            assert!(!identity_hits_can_answer_without_fts(
                &request, &identity, 0, false
            ));
            assert!(!identity_hits_can_answer_without_fts(
                &request, &identity, hits, true
            ));
        }
        let hybrid = make_request(name, CodeQueryKind::Hybrid);
        assert!(!identity_hits_can_answer_without_fts(
            &hybrid,
            &identity,
            hybrid.limit + 1,
            false
        ));
    }
    let lower = make_request("build", CodeQueryKind::Symbol);
    let identity = SymbolIdentityQuery::from_query("build").unwrap();
    assert!(!identity_hits_can_answer_without_fts(
        &lower,
        &identity,
        lower.limit + 1,
        false
    ));
}

#[test]
fn multiword_names_only_shortcut_complete_explicit_symbol_matches() {
    let name = "Index source configuration";
    let request = make_request(name, CodeQueryKind::Symbol);
    let identity = SymbolIdentityQuery::for_symbol_search(&request).unwrap();
    assert_eq!(identity.leaf_name(), name);
    assert!(identity_hits_can_answer_without_fts(
        &request, &identity, 1, false
    ));
    assert!(!identity_hits_can_answer_without_fts(
        &request,
        &identity,
        request.limit + 1,
        false
    ));
    assert!(!identity_hits_can_answer_without_fts(
        &request, &identity, 1, true
    ));
    assert!(!identity_hits_can_answer_without_fts(
        &request, &identity, 0, false
    ));
    assert!(!identity_miss_can_answer_without_fts(
        &request, false, &identity
    ));
    for kind in [CodeQueryKind::Hybrid, CodeQueryKind::Definition] {
        assert!(SymbolIdentityQuery::for_symbol_search(&make_request(name, kind)).is_none());
    }
    let scoped = make_request("Processor::run usage", CodeQueryKind::Symbol);
    assert_eq!(
        SymbolIdentityQuery::for_symbol_search(&scoped)
            .unwrap()
            .leaf_name(),
        "run"
    );
}

fn make_request(query: &str, kind: CodeQueryKind) -> CodeRetrievalRequest {
    CodeRetrievalRequest::new(
        query,
        CodeRepositorySelector::new("repo", "HEAD", Vec::new(), vec!["go".to_owned()])
            .expect("selector should validate"),
        kind,
        10,
        FreshnessPolicy::AllowStale,
    )
    .expect("request should validate")
}

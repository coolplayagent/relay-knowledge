//! Regression tests for retrieval-hit projection and consolidation.

use super::*;
use crate::domain::{CodeRetrievalLayer, RepositoryCodeRange, StalenessHint};

fn make_hit(staleness_hint: Option<StalenessHint>) -> CodeRetrievalHit {
    let r = RepositoryCodeRange { start: 0, end: 1 };
    CodeRetrievalHit {
        query_degraded: false,
        repository_id: String::new(),
        scope_id: String::new(),
        resolved_commit_sha: String::new(),
        tree_hash: String::new(),
        path: String::new(),
        language_id: String::new(),
        byte_range: r.clone(),
        line_range: r,
        symbol_snapshot_id: None,
        canonical_symbol_id: None,
        file_id: None,
        retrieval_layers: vec![CodeRetrievalLayer::Lexical],
        index_versions: vec![],
        stale: staleness_hint
            .as_ref()
            .is_some_and(StalenessHint::requires_source_verification),
        staleness_hint,
        degraded_reason: None,
        edge_kind: None,
        edge_resolution_state: None,
        edge_target_hint: None,
        edge_confidence_basis_points: None,
        edge_confidence_tier: None,
        score: 1.0,
        excerpt: String::new(),
    }
}

#[test]
fn merge_prefers_stale_over_fresh() {
    let fresh_hit = make_hit(Some(StalenessHint::Fresh));
    let stale_hit = make_hit(Some(StalenessHint::Stale {}));
    let mut target = fresh_hit.clone();
    merge_hit_provenance(&mut target, &stale_hit);
    assert_eq!(target.staleness_hint, Some(StalenessHint::Stale {}));
    assert!(target.stale);
}

#[test]
fn merge_keeps_stale_when_source_is_fresh() {
    let stale_hit = make_hit(Some(StalenessHint::Stale {}));
    let fresh_hit = make_hit(Some(StalenessHint::Fresh));
    let mut target = stale_hit.clone();
    merge_hit_provenance(&mut target, &fresh_hit);
    assert_eq!(target.staleness_hint, Some(StalenessHint::Stale {}));
    assert!(target.stale);
}

#[test]
fn merge_fills_none_from_source() {
    let no_hint = make_hit(None);
    let fresh_hit = make_hit(Some(StalenessHint::Fresh));
    let mut target = no_hint.clone();
    merge_hit_provenance(&mut target, &fresh_hit);
    assert_eq!(target.staleness_hint, Some(StalenessHint::Fresh));
    assert!(!target.stale);
}

#[test]
fn merge_preserves_none_when_both_none() {
    let a = make_hit(None);
    let b = make_hit(None);
    let mut target = a.clone();
    merge_hit_provenance(&mut target, &b);
    assert_eq!(target.staleness_hint, None);
    assert!(!target.stale);
}

#[test]
fn merge_stale_bool_ors() {
    let fresh_hit = make_hit(Some(StalenessHint::Fresh));
    let stale_hit = make_hit(Some(StalenessHint::Stale {}));
    let mut target = fresh_hit.clone();
    assert!(!target.stale);
    merge_hit_provenance(&mut target, &stale_hit);
    assert!(target.stale);
}

#[test]
fn merge_prefers_pending_index_over_stale() {
    let stale_hit = make_hit(Some(StalenessHint::Stale {}));
    let pending_hit = make_hit(Some(StalenessHint::PendingIndex {}));
    let mut target = stale_hit.clone();
    merge_hit_provenance(&mut target, &pending_hit);
    assert_eq!(target.staleness_hint, Some(StalenessHint::PendingIndex {}));
    assert!(target.stale);
}

#[test]
fn query_degradation_survives_file_diagnostics_and_hit_consolidation() {
    let mut hit = make_hit(Some(StalenessHint::Fresh));
    hit.degraded_reason = Some("file parsing is partial".into());
    assert!(!hit.query_degraded);
    mark_hits_degraded(std::slice::from_mut(&mut hit), "read model unavailable");
    assert!(hit.query_degraded);
    assert_eq!(
        hit.degraded_reason.as_deref(),
        Some("file parsing is partial")
    );

    let mut target = make_hit(Some(StalenessHint::Fresh));
    merge_hit_provenance(&mut target, &hit);
    assert!(target.query_degraded);
    merge_hit_provenance(&mut target, &make_hit(Some(StalenessHint::Fresh)));
    assert!(target.query_degraded);

    let mut legacy = serde_json::to_value(target).unwrap();
    legacy.as_object_mut().unwrap().remove("query_degraded");
    let legacy: CodeRetrievalHit = serde_json::from_value(legacy).unwrap();
    assert!(!legacy.query_degraded);
}

#[test]
fn typed_calls_keep_distinct_windows_then_sites_and_merge_only_matching_provenance() {
    for (kind, layer) in [
        (CodeQueryKind::Callers, CodeRetrievalLayer::CallGraph),
        (CodeQueryKind::Callees, CodeRetrievalLayer::CallGraph),
        (CodeQueryKind::References, CodeRetrievalLayer::Reference),
    ] {
        let mut first = make_hit(Some(StalenessHint::Fresh));
        first.retrieval_layers = vec![layer];
        first.edge_kind = Some("call".into());
        first.path = "src/a.rs".into();
        first.score = 7.0;
        let mut second = first.clone();
        second.byte_range = RepositoryCodeRange { start: 12, end: 13 };
        second.score = 6.0;
        let mut copy = second.clone();
        copy.query_degraded = true;
        copy.score = 1.0;
        let mut neighbor = first.clone();
        neighbor.path = "src/b.rs".into();
        neighbor.score = 5.0;
        let candidates = vec![copy, neighbor.clone(), second.clone(), first.clone()];
        let mut compact = candidates.clone();
        dedupe_sort_truncate(&mut compact, kind, 2);
        assert_eq!(compact, [first.clone(), neighbor.clone()]);
        let mut detailed = candidates.clone();
        dedupe_sort_truncate(&mut detailed, kind, 8);
        second.query_degraded = true;
        assert_eq!(detailed, [first, neighbor, second]);
        let mut hybrid = candidates;
        dedupe_sort_truncate(&mut hybrid, CodeQueryKind::Hybrid, 8);
        assert_eq!(hybrid.len(), 2);
    }
}

#[test]
fn reference_completion_cannot_displace_a_call_when_the_limit_grows() {
    let mut rows = Vec::new();
    for path in ["src/a.rs", "src/b.rs"] {
        for start in [3, 13] {
            let mut site = make_hit(None);
            site.path = path.into();
            site.retrieval_layers = vec![CodeRetrievalLayer::Reference];
            site.edge_kind = Some("call".into());
            site.byte_range = RepositoryCodeRange {
                start,
                end: start + 4,
            };
            site.score = 9.0;
            rows.push(site);
        }
    }
    let mut small = rows.clone();
    dedupe_sort_truncate(&mut small, CodeQueryKind::References, 4);
    assert_eq!(small.len(), 4);
    for number in 0..5 {
        let mut extra = make_hit(None);
        extra
            .retrieval_layers
            .push(CodeRetrievalLayer::TextFallback);
        extra.path = format!("other-{number}.rs");
        rows.push(extra);
    }
    dedupe_sort_truncate(&mut rows, CodeQueryKind::References, 5);
    assert_eq!(rows.len(), 5);
    assert_eq!(&rows[..4], small);
}

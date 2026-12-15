//! Check the real context response, including evidence beyond the scoring prefix.

use serde_json::{Map, Value};

use crate::cases::{number_or, string_vec};

pub(super) fn check_context(
    payload: &Value,
    step: &Value,
    hits: &[Value],
) -> Result<(), &'static str> {
    let scope = &payload["repository_scope"];
    for key in [
        "repository_id",
        "scope_id",
        "resolved_commit_sha",
        "tree_hash",
    ] {
        if scope[key].as_str().is_none_or(str::is_empty)
            || hits.iter().any(|hit| hit[key] != scope[key])
        {
            return Err("context evidence crossed a repository snapshot boundary");
        }
    }
    let mut pack = Map::new();
    for key in [
        "entry_points",
        "related_symbols",
        "graph_paths",
        "impact_hints",
        "code_excerpts",
        "business_context",
    ] {
        if key == "business_context" && payload.get(key).is_none() {
            continue;
        }
        if !payload[key].is_array() {
            return Err("context evidence family missing");
        }
        pack.insert(key.into(), payload[key].clone());
    }
    let actual = serde_json::to_vec(&pack)
        .map_err(|_| "invalid context pack")?
        .len() as u64;
    let limit = number_or(step, "max_context_bytes", 16384);
    if payload["budget"]["max_context_bytes"].as_u64() != Some(limit)
        || payload["budget"]["context_bytes"].as_u64() != Some(actual)
        || actual > limit
    {
        return Err("context pack exceeded its budget or reported the wrong byte count");
    }
    if step["include_code"] == false
        && (!pack["code_excerpts"].as_array().unwrap().is_empty()
            || hits
                .iter()
                .any(|hit| hit["excerpt"].as_str().is_some_and(|s| !s.is_empty())))
    {
        return Err("source excerpt was returned for --no-code");
    }
    let paths = pack["graph_paths"].as_array().unwrap();
    let hints = pack["impact_hints"].as_array().unwrap();
    if paths.len() != hints.len()
        || paths.iter().zip(hints).any(|(path, hint)| {
            [
                "path",
                "line_range",
                "symbol_snapshot_id",
                "retrieval_layers",
            ]
            .iter()
            .any(|key| path[key] != hint[key])
        })
    {
        return Err("context impact hints lost their corresponding graph evidence");
    }
    for role in string_vec(step, "required_relationships") {
        if !hints.iter().any(|hint| hint["relationship"] == role) {
            return Err("context lost a required relationship direction");
        }
    }
    if let Some(site) = step.get("required_call_site")
        && !paths.iter().zip(hints).any(|(path, hint)| {
            matches_call_site(
                site,
                path,
                hint,
                pack["related_symbols"].as_array().unwrap(),
            )
        })
    {
        return Err("context lost the precise source lines for the required incoming call");
    }
    Ok(())
}

/// Accept either a folded call site or its standalone reference when both fit.
fn matches_call_site(site: &Value, path: &Value, hint: &Value, references: &[Value]) -> bool {
    let lines = &site["line_range"];
    let inside = matches!(
        (
            path["line_range"]["start"].as_u64(),
            lines["start"].as_u64(),
            lines["end"].as_u64(),
            path["line_range"]["end"].as_u64()
        ),
        (Some(first), Some(start), Some(end), Some(last))
            if first > 0 && first <= start && start <= end && end <= last
    );
    inside
        && hint["relationship"] == "caller"
        && path["path"] == site["path"]
        && path["edge_kind"] == "call"
        && path["edge_resolution_state"] == "resolved"
        && path["edge_target_hint"] == site["target"]
        && matches!(
            (path["byte_range"]["start"].as_u64(), path["byte_range"]["end"].as_u64()),
            (Some(start), Some(end)) if start < end
        )
        && (hint["call_site_line_range"] == *lines
            || references.iter().any(|reference| {
                reference["line_range"] == *lines
                    && reference["retrieval_layers"] == serde_json::json!(["reference"])
                    && [
                        "path",
                        "file_id",
                        "byte_range",
                        "edge_target_hint",
                        "edge_kind",
                        "edge_resolution_state",
                    ]
                    .iter()
                    .all(|key| reference[key] == path[key])
            }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exact_caller_lines_must_be_attached_to_the_expected_call_site() {
        let site = json!({"path":"src/main.rs", "target":"work", "line_range":{"start":5,"end":5}});
        let path = json!({
            "path":"src/main.rs", "edge_kind":"call", "edge_resolution_state":"resolved",
            "edge_target_hint":"work", "file_id":"main", "line_range":{"start":3,"end":7},
            "byte_range":{"start":90,"end":94}
        });
        let hint = json!({"relationship":"caller", "call_site_line_range":site["line_range"]});
        assert!(matches_call_site(&site, &path, &hint, &[]));
        let mut reference = path.clone();
        reference["line_range"] = site["line_range"].clone();
        reference["retrieval_layers"] = json!(["reference"]);
        let plain = json!({"relationship":"caller"});
        assert!(!matches_call_site(&site, &path, &plain, &[]));
        assert!(matches_call_site(
            &site,
            &path,
            &plain,
            std::slice::from_ref(&reference)
        ));
        reference["byte_range"]["start"] = json!(91);
        assert!(!matches_call_site(&site, &path, &plain, &[reference]));
        for part in [
            "path",
            "line_range",
            "edge_target_hint",
            "edge_resolution_state",
            "byte_range",
        ] {
            let mut wrong = path.clone();
            wrong[part] = Value::Null;
            assert!(!matches_call_site(&site, &wrong, &hint, &[]), "{part}");
        }
    }

    #[test]
    fn rejects_cross_revision_stranded_overflowing_and_disclosed_context() {
        let scope = json!({"repository_id":"r","scope_id":"s","tree_hash":"t","resolved_commit_sha":"revision"});
        let mut hit = scope.clone();
        hit["path"] = json!("src/lib.rs");
        hit["line_range"] = json!({"start":1,"end":3});
        hit["retrieval_layers"] = json!(["call_graph"]);
        hit["excerpt"] = json!("");
        let mut hint = hit.clone();
        hint["relationship"] = json!("caller");
        let step = json!({"include_code":false, "max_context_bytes":4096,"required_relationships":["caller"]});
        let mut payload = json!({"entry_points":[], "related_symbols":[], "graph_paths":[hit],
            "impact_hints":[hint], "code_excerpts":[], "business_context":[{"label":"领域"}]});
        let bytes = serde_json::to_vec(&payload).unwrap().len();
        payload["budget"] = json!({"context_bytes":bytes,"max_context_bytes":4096});
        payload["repository_scope"] = scope;
        let check = |v: &Value| check_context(v, &step, v["graph_paths"].as_array().unwrap());
        check(&payload).unwrap();
        for pointer in [
            "/repository_scope/resolved_commit_sha",
            "/impact_hints/0/path",
            "/impact_hints/0/relationship",
            "/budget/context_bytes",
            "/graph_paths/0/excerpt",
        ] {
            let mut bad = payload.clone();
            let replacement = match pointer {
                "/impact_hints/0/path" => json!("src/mod.rs"),
                "/impact_hints/0/relationship" => json!("callee"),
                "/graph_paths/0/excerpt" => {
                    bad["budget"]["context_bytes"] = json!(bytes + 1);
                    json!("x")
                }
                _ => Value::Null,
            };
            *bad.pointer_mut(pointer).unwrap() = replacement;
            assert!(check(&bad).is_err(), "{pointer}");
        }
        payload.as_object_mut().unwrap().remove("impact_hints");
        assert!(check(&payload).is_err());
    }
}
